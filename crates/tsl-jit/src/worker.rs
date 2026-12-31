//! The thread that makes machine code while the program goes on
//! interpreted: one for all programs of the process, there while there is
//! something to compile.

use std::{
    sync::{
        mpsc::{channel, Receiver, RecvTimeoutError, Sender},
        Mutex, PoisonError,
    },
    thread,
    time::Duration,
};

/// How long the thread waits for more before it ends (and gives back the
/// memory it worked with).
const IDLE: Duration = Duration::from_secs(2);

/// Something to do there (which does not panic).
type Job = Box<dyn FnOnce() + Send>;

/// Where the thread takes its jobs from, while there is one.
static JOBS: Mutex<Option<Sender<Job>>> = Mutex::new(None);

fn jobs() -> std::sync::MutexGuard<'static, Option<Sender<Job>>> {
    JOBS.lock().unwrap_or_else(PoisonError::into_inner)
}

fn work(from: Receiver<Job>) {
    loop {
        match from.recv_timeout(IDLE) {
            Ok(job) => job(),
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                // (Jobs are sent under the lock: none can come between.)
                let mut jobs = jobs();
                match from.try_recv() {
                    Ok(job) => {
                        drop(jobs);
                        job();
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

/// Has `job` done, after those given before.
pub(crate) fn run(job: Job) {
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
        Err(_) => job(),
    }
}
