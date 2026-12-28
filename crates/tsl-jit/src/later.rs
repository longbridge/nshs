//! Making the code generator when there is something to compile: it takes some
//! hundred kilobytes and the first milliseconds of its thread, which short
//! and small programs do without.

use tsl_runtime::native::{Compiler, Finished};

use crate::{Jit, Setup};

pub(crate) struct Later {
    /// Until there is a `jit`.
    setup: Option<Setup>,
    /// Neither: it could not be made, and everything stays interpreted.
    jit: Option<Box<Jit>>,
    /// The answers to requests without one.
    done: Vec<Finished>,
}

impl Later {
    pub fn new(setup: Setup) -> Self {
        Self {
            setup: Some(setup),
            jit: None,
            done: Vec::new(),
        }
    }

    fn request(&mut self, func: u32, block: Option<u32>, ask: impl FnOnce(&mut Jit)) {
        if let Some(setup) = self.setup.take() {
            self.jit = Jit::new(setup).ok().map(Box::new);
        }
        match &mut self.jit {
            Some(jit) => ask(jit),
            None => self.done.push(Finished {
                func,
                block,
                codes: Vec::new(),
            }),
        }
    }
}

impl Compiler for Later {
    fn compile(&mut self, func: u32) {
        self.request(func, None, |jit| jit.compile(func));
    }

    fn compile_from(&mut self, func: u32, block: u32, live: &[u32]) {
        self.request(func, Some(block), |jit| jit.compile_from(func, block, live));
    }

    fn finished(&mut self) -> Vec<Finished> {
        let mut done = std::mem::take(&mut self.done);
        if let Some(jit) = &mut self.jit {
            done.append(&mut jit.finished());
        }
        done
    }
}
