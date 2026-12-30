//! The requests for native code while the program runs, answered at once or
//! once another thread ([`crate::jit::worker`]) has made the code.

use std::{
    collections::VecDeque,
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc, Mutex, MutexGuard, PoisonError, TryLockError,
    },
    time::Instant,
};

use crate::{
    jit::{ready::Ready, worker, Generated, Jit, Setup},
    mir,
    runtime::native::{Compiler, Finished},
};

/// What is to be compiled: a function, or the rest of it from a loop on.
pub(crate) struct Request {
    pub func: u32,
    /// The block to start at, and the variables live there.
    pub rest: Option<(u32, Vec<mir::Var>)>,
}

impl Request {
    /// What it comes to: `codes`, or nothing when it stays interpreted.
    fn answer(&self, codes: Option<Vec<crate::runtime::native::Compiled>>) -> Finished {
        Finished {
            func: self.func,
            block: self.rest.as_ref().map(|(block, _)| *block),
            codes: codes.unwrap_or_default(),
        }
    }
}

/// The code generator, made when there is something to compile: it takes some
/// hundred kilobytes and its thread's first milliseconds, which short and
/// small programs do without.
struct Generator {
    /// Until there is a `jit`.
    setup: Option<Setup>,
    /// Neither: it could not be made, and everything stays interpreted.
    jit: Option<Jit>,
}

impl Generator {
    fn jit(&mut self) -> Option<&mut Jit> {
        if let Some(setup) = self.setup.take() {
            self.jit = (crate::jit::native_isa().ok()).and_then(|isa| Jit::new(setup, isa).ok());
        }
        self.jit.as_mut()
    }
}

/// The machine code for a request, if any was made.
type Made = (Request, Option<Generated>);

/// Where another thread's answers come from.
struct Background {
    to: Sender<Made>,
    from: Receiver<Made>,
    /// Whether there may be some: asked for by every call of a function that
    /// is being compiled.
    some: Arc<AtomicBool>,
    /// Those that came while the generator was in use.
    waiting: VecDeque<Made>,
    /// See [`crate::jit::Config::made`].
    made: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Requests are `held` until then ([`crate::jit::Config::hold`]).
    hold: Option<Instant>,
    held: Vec<Request>,
    /// How often [`Background::holds`] was asked.
    asked: u32,
}

impl Background {
    /// Has the other thread answer `request`.
    fn give(&self, generator: &Arc<Mutex<Generator>>, request: Request) {
        let (to, some, tell) = (self.to.clone(), self.some.clone(), self.made.clone());
        // (Gone when nobody waits for the code any more.)
        let generator = Arc::downgrade(generator);
        worker::run(Box::new(move || {
            let Some(generator) = generator.upgrade() else {
                return;
            };
            // (Whoever waits must hear of a failure.)
            let make = || make(&generator, &request);
            let made = catch_unwind(AssertUnwindSafe(make)).unwrap_or_else(|_| {
                if let Some(jit) = &mut lock(&generator).jit {
                    jit.stop();
                }
                None
            });
            let _ = to.send((request, made));
            some.store(true, Ordering::Release);
            if let Some(tell) = tell {
                tell();
            }
        }));
    }

    /// Whether requests are to wait. When no longer, gives those that did.
    fn holds(&mut self, generator: &Arc<Mutex<Generator>>) -> bool {
        let Some(until) = self.hold else {
            return false;
        };
        // (The clock is not looked at each time, as a call takes less.)
        self.asked = self.asked.wrapping_add(1);
        if !self.asked.is_multiple_of(4) || Instant::now() < until {
            return true;
        }
        self.hold = None;
        for request in std::mem::take(&mut self.held) {
            self.give(generator, request);
        }
        false
    }
}

/// The [`Compiler`] of one program.
pub(crate) struct Requests {
    /// Locked by the other thread only while it translates (not while it
    /// makes the machine code of that), and here never waited for.
    generator: Arc<Mutex<Generator>>,
    /// `None`: requests are answered at once.
    background: Option<Background>,
    done: Vec<Finished>,
    /// What needs no generator.
    ready: Option<Ready>,
}

impl Requests {
    /// The generator is made for the first request.
    pub fn later(
        setup: Setup,
        background: bool,
        made: Option<Arc<dyn Fn() + Send + Sync>>,
        hold: Option<Instant>,
        ready: Option<Ready>,
    ) -> Self {
        let generator = Generator {
            setup: Some(setup),
            jit: None,
        };
        let background = background.then(|| {
            let (to, from) = channel();
            Background {
                to,
                from,
                some: Arc::default(),
                waiting: VecDeque::new(),
                made,
                hold,
                held: Vec::new(),
                asked: 0,
            }
        });
        Self::new(generator, background, ready)
    }

    /// More of the program `jit` has compiled.
    pub fn now(jit: Jit) -> Self {
        let generator = Generator {
            setup: None,
            jit: Some(jit),
        };
        Self::new(generator, None, None)
    }

    fn new(generator: Generator, background: Option<Background>, ready: Option<Ready>) -> Self {
        Self {
            generator: Arc::new(Mutex::new(generator)),
            background,
            done: Vec::new(),
            ready,
        }
    }

    fn request(&mut self, request: Request) {
        let Some(background) = &mut self.background else {
            let mut generator = lock(&self.generator);
            let codes = generator.jit().and_then(|jit| {
                let translated = jit.translate(&request)?;
                let codes = jit.generate_and_place(translated);
                jit.or_stop(codes)
            });
            self.done.push(request.answer(codes));
            return;
        };
        if background.holds(&self.generator) {
            background.held.push(request);
        } else {
            background.give(&self.generator, request);
        }
    }
}

/// Makes the machine code `request` asks for, on the other thread.
fn make(generator: &Mutex<Generator>, request: &Request) -> Option<Generated> {
    let (translated, isa) = {
        let mut generator = lock(generator);
        let jit = generator.jit()?;
        (jit.translate(request)?, jit.isa())
    };
    let made = translated.generate(&*isa);
    if made.is_err() {
        // (Code made later may call these functions.)
        lock(generator).jit()?.stop();
    }
    made.ok()
}

fn lock(generator: &Mutex<Generator>) -> MutexGuard<'_, Generator> {
    // (What panicked is stopped: see `request`.)
    generator.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Compiler for Requests {
    fn is_ready(&mut self, func: u32) -> bool {
        let placer = self.ready.as_mut().and_then(Ready::placer);
        placer.is_some_and(|placer| placer.has(func))
    }

    fn is_ready_loop(&mut self, func: u32) -> bool {
        let placer = self.ready.as_mut().and_then(Ready::placer);
        placer.is_some_and(|placer| placer.loops(func))
    }

    fn compile(&mut self, func: u32) {
        let request = Request { func, rest: None };
        let placer = self.ready.as_mut().and_then(Ready::placer);
        match placer.and_then(|placer| placer.place(func)) {
            Some(codes) => self.done.push(request.answer(Some(codes))),
            None => self.request(request),
        }
    }

    fn compile_from(&mut self, func: u32, block: u32, live: &[u32]) {
        let live = live.iter().map(|v| mir::Var(*v)).collect();
        self.request(Request {
            func,
            rest: Some((block, live)),
        });
    }

    fn forget_held(&mut self) -> Vec<(u32, Option<u32>)> {
        let Some(background) = &mut self.background else {
            return Vec::new();
        };
        background.hold = None;
        (background.held.drain(..))
            .map(|r| (r.func, r.rest.map(|(block, _)| block)))
            .collect()
    }

    fn finished(&mut self) -> Vec<Finished> {
        if let Some(background) = &mut self.background {
            if background.holds(&self.generator) {
                return std::mem::take(&mut self.done);
            }
            let Background {
                from,
                some,
                waiting,
                ..
            } = background;
            if waiting.is_empty() && !some.load(Ordering::Relaxed) {
                return std::mem::take(&mut self.done);
            }
            some.store(false, Ordering::Relaxed);
            std::sync::atomic::fence(Ordering::Acquire);
            waiting.extend(from.try_iter());
            if waiting.is_empty() {
                return std::mem::take(&mut self.done);
            }
            let mut generator = match self.generator.try_lock() {
                Ok(generator) => generator,
                Err(TryLockError::Poisoned(e)) => e.into_inner(),
                // (It translates something: next time.)
                Err(TryLockError::WouldBlock) => return std::mem::take(&mut self.done),
            };
            for (request, generated) in waiting.drain(..) {
                let codes = generated.and_then(|generated| {
                    let jit = generator.jit()?;
                    let codes = jit.place(generated);
                    jit.or_stop(codes)
                });
                self.done.push(request.answer(codes));
            }
            if let Some(jit) = &generator.jit {
                jit.finish_code();
            }
        } else if let Some(jit) = &lock(&self.generator).jit {
            jit.finish_code();
        }
        std::mem::take(&mut self.done)
    }
}
