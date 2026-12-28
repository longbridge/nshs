//! The thread that makes machine code while the program goes on
//! interpreted: one for all programs of the process, there while there is
//! something to compile.

use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{
        mpsc::{channel, Receiver, RecvTimeoutError, Sender},
        Arc, Mutex, PoisonError, Weak,
    },
    thread,
    time::Duration,
};

use cranelift_codegen::isa::TargetIsa;

use crate::{
    generate::{generate, Body, Code},
    JitError,
};

/// How long the thread waits for more before it ends (and gives back the
/// memory it worked with).
const IDLE: Duration = Duration::from_secs(2);

/// The code of a job's functions.
pub(crate) type Made = Result<Vec<Code>, JitError>;

struct Job {
    isa: Arc<dyn TargetIsa>,
    bodies: Vec<Body>,
    to: Sender<Made>,
    /// Gone when nobody waits for the code any more.
    wanted: Weak<()>,
}

impl Job {
    fn run(self) {
        if self.wanted.strong_count() == 0 {
            return;
        }
        let Self {
            isa, bodies, to, ..
        } = self;
        let make = || bodies.into_iter().map(|b| generate(&*isa, b)).collect();
        // (Whoever waits must hear of a failure: code made later may call
        // the functions.)
        let made = catch_unwind(AssertUnwindSafe(make))
            .unwrap_or_else(|_| Err(JitError("the code generator panicked".into())));
        let _ = to.send(made);
    }
}

/// Where the thread takes its jobs from, while there is one.
static JOBS: Mutex<Option<Sender<Job>>> = Mutex::new(None);

fn jobs() -> std::sync::MutexGuard<'static, Option<Sender<Job>>> {
    JOBS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn work(from: Receiver<Job>) {
    loop {
        match from.recv_timeout(IDLE) {
            Ok(job) => job.run(),
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                // (Jobs are sent under the lock: none can come between.)
                let mut jobs = jobs();
                match from.try_recv() {
                    Ok(job) => {
                        drop(jobs);
                        job.run();
                    }
                    Err(_) => {
                        *jobs = None;
                        drop(jobs);
                        // (The code generator took a lot, for a moment.)
                        tsl_mem::trim_allocator();
                        return;
                    }
                }
            }
        }
    }
}

fn send(job: Job) {
    let mut jobs = jobs();
    let job = match &*jobs {
        Some(thread) => match thread.send(job) {
            Ok(()) => return,
            Err(e) => e.0,
        },
        None => job,
    };
    let (to, from) = channel();
    let thread = thread::Builder::new().name("ts-lite-jit".into());
    match thread.spawn(move || work(from)) {
        Ok(_) => {
            let _ = to.send(job);
            *jobs = Some(to);
        }
        // Without threads: now.
        Err(_) => job.run(),
    }
}

/// The jobs of one program, answered in the order they are given.
pub(crate) struct Worker {
    to: Sender<Made>,
    from: Receiver<Made>,
    alive: Arc<()>,
}

impl Worker {
    pub fn new() -> Self {
        let (to, from) = channel();
        Self {
            to,
            from,
            alive: Arc::new(()),
        }
    }

    /// Has the code of `bodies` made.
    pub fn make(&self, isa: &Arc<dyn TargetIsa>, bodies: Vec<Body>) {
        send(Job {
            isa: isa.clone(),
            bodies,
            to: self.to.clone(),
            wanted: Arc::downgrade(&self.alive),
        });
    }

    /// The code of the next job, if it is done.
    pub fn made(&self) -> Option<Made> {
        self.from.try_recv().ok()
    }
}
