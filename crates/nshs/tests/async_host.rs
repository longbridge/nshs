//! Async host functions and driving the VM's promises from Rust (M6.2).

use std::{
    cell::RefCell,
    future::Future,
    pin::Pin,
    rc::Rc,
    task::{Context, Poll},
};

use nshs::{HostError, HostModule, Vm};

/// Ready after being polled `n` times (waking itself each time).
struct Later<T> {
    n: u32,
    value: Option<T>,
}

impl<T: Unpin> Future for Later<T> {
    type Output = T;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        if self.n == 0 {
            return Poll::Ready(self.value.take().expect("polled after completion"));
        }
        self.n -= 1;
        cx.waker().wake_by_ref();
        Poll::Pending
    }
}

fn later<T: Unpin>(n: u32, value: T) -> Later<T> {
    Later {
        n,
        value: Some(value),
    }
}

fn vm_with_host(log: Rc<RefCell<Vec<String>>>) -> Vm {
    vm_with(log, nshs::VmConfig::default())
}

fn vm_with(log: Rc<RefCell<Vec<String>>>, config: nshs::VmConfig) -> Vm {
    let mut vm = Vm::with_config(config);
    let sink = log.clone();
    vm.register_module(
        HostModule::new("host:io")
            .async_func("slowDouble", |x: i32, polls: i32| {
                later(polls as u32, Ok::<i32, HostError>(x * 2))
            })
            .async_func("readText", |name: String| async move {
                if name == "missing" {
                    Err(HostError::msg(format!("no file {name}")))
                } else {
                    Ok(format!("contents of {name}"))
                }
            })
            .async_func("sleep", |polls: i32| later(polls as u32, ()))
            .func("log", move |s: String| sink.borrow_mut().push(s)),
    )
    .unwrap();
    vm
}

#[test]
fn async_host_functions_settle_promises() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut vm = vm_with_host(log.clone());
    vm.load(
        "io.ts",
        r#"
import { slowDouble, readText, sleep, log } from "host:io";
async function main(): Promise<void> {
  log("start");
  // Both calls run concurrently; the faster one finishes first.
  const a = slowDouble(10, 3);
  const b = slowDouble(1, 1);
  b.then((v: number): void => log("b first " + v));
  const x = await a;
  log("a " + x);
  log(await readText("notes.txt"));
  try {
    await readText("missing");
  } catch (e) {
    log("caught " + e.message);
  }
  await sleep(2);
  log("slept");
}
main().then((x: undefined): void => log("done"));
log("loaded");
"#,
    )
    .unwrap();
    // `load` ran the code up to the first host future.
    assert_eq!(*log.borrow(), ["start", "loaded"]);
    vm.block_on_idle().unwrap();
    assert_eq!(
        *log.borrow(),
        [
            "start",
            "loaded",
            "b first 2",
            "a 20",
            "contents of notes.txt",
            "caught no file missing",
            "slept",
            "done"
        ]
    );
}

#[test]
fn an_embedder_runs_the_timers() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut vm = vm_with_host(log.clone());
    let start = std::time::Instant::now();
    vm.load(
        "timers.ts",
        r#"
import { log } from "host:io";
let n = 0;
const id = setInterval((): void => {
  n++;
  log("tick " + n);
  if (n === 3) clearInterval(id);
}, 1000);
setTimeout((): void => log("once"), 1500);
const gone = setTimeout((): void => log("never"), 500);
clearTimeout(gone);
"#,
    )
    .unwrap();
    // No tokio runtime: the embedder asks when, then runs what is due.
    let first = vm.next_timer().expect("a timer");
    assert!(first >= start + std::time::Duration::from_millis(1000));
    vm.run_timers(start).unwrap();
    assert!(log.borrow().is_empty());
    // From when the program set its timers, not from before `load` (which
    // a slow machine may take over 500 ms to compile): 1 ms before, as on a
    // fast one.
    let mut at = first - std::time::Duration::from_millis(1001);
    for _ in 0..5 {
        at += std::time::Duration::from_millis(1000);
        vm.run_timers(at).unwrap();
    }
    assert_eq!(*log.borrow(), ["tick 1", "once", "tick 2", "tick 3"]);
    assert_eq!(vm.next_timer(), None);
}

/// A timer that throws leaves those after it due, and what a timer rejects
/// is the host's to ask for.
#[test]
fn a_throwing_timer_leaves_the_others_due() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut vm = vm_with_host(log.clone());
    vm.load(
        "timers.ts",
        r#"
        import { log } from "host:io";
        setTimeout(() => { throw new Error("first"); }, 1);
        const cleared = setTimeout(() => log("cleared"), 3);
        setTimeout(() => {
            log("second");
            clearTimeout(cleared);
            Promise.reject(new Error("nobody"));
        }, 2);
        setTimeout(() => log("third"), 4);
        "#,
    )
    .unwrap();
    let at = std::time::Instant::now() + std::time::Duration::from_millis(10);
    let error = vm.run_timers(at).unwrap_err().to_string();
    assert!(error.contains("first"), "{error}");
    assert!(log.borrow().is_empty());
    vm.run_timers(at).unwrap();
    assert_eq!(*log.borrow(), ["second", "third"]);
    assert_eq!(vm.next_timer(), None);
    let rejected = vm.unhandled_rejection().expect("a rejection").to_string();
    assert!(rejected.starts_with("Error: nobody"), "{rejected}");
    assert!(vm.unhandled_rejection().is_none());
}

#[test]
fn run_until_idle_is_a_future() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut vm = vm_with_host(log.clone());
    vm.load(
        "io.ts",
        r#"
import { slowDouble, log } from "host:io";
async function go(): Promise<void> {
  log("got " + (await slowDouble(21, 2)));
}
go();
"#,
    )
    .unwrap();
    // Drive it with a hand-written executor loop over `poll_pending`.
    let waker = std::task::Waker::noop();
    let mut cx = Context::from_waker(waker);
    let mut fut = std::pin::pin!(vm.run_until_idle());
    let mut polls = 0;
    let result = loop {
        polls += 1;
        if let Poll::Ready(r) = fut.as_mut().poll(&mut cx) {
            break r;
        }
    };
    result.unwrap();
    assert!(polls >= 3, "the host future needed several polls");
    assert_eq!(*log.borrow(), ["got 42"]);
}

#[test]
fn declarations_show_promises() {
    let vm = vm_with_host(Rc::new(RefCell::new(Vec::new())));
    let decl = vm.host_declarations();
    assert!(
        decl.contains("export function slowDouble(arg0: number, arg1: number): Promise<number>;"),
        "{decl}"
    );
    assert!(
        decl.contains("export function sleep(arg0: number): Promise<void>;"),
        "{decl}"
    );
}

/// An embedder without `tokio` drives host futures and timers itself.
#[test]
fn an_embedder_polls_host_futures_itself() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut vm = vm_with_host(log.clone());
    vm.load(
        "io.ts",
        r#"
import { slowDouble, readText, log } from "host:io";
setTimeout(() => log("timer"), 0);
slowDouble(4, 2).then((v: number): void => log("doubled " + v));
readText("missing").catch((e: Error): void => log("caught " + e.message));
log("loaded");
"#,
    )
    .unwrap();
    let mut cx = Context::from_waker(std::task::Waker::noop());
    let mut settled = 0;
    for _ in 0..5 {
        vm.run_microtasks().unwrap();
        settled += u32::from(vm.poll_async(&mut cx).unwrap());
    }
    assert_eq!(settled, 2);
    assert_eq!(
        *log.borrow(),
        ["loaded", "caught no file missing", "doubled 8"]
    );
    assert!(vm.next_timer().is_some());
    vm.run_timers(std::time::Instant::now() + std::time::Duration::from_secs(1))
        .unwrap();
    assert_eq!(log.borrow().last().unwrap(), "timer");
}

/// A host that runs the microtasks itself: what they throw or reject is no
/// failure to load the program.
#[test]
fn a_host_runs_the_microtasks_after_loading() {
    let log = Rc::new(RefCell::new(Vec::new()));
    let mut vm = vm_with(
        log.clone(),
        nshs::VmConfig {
            host_runs_jobs: true,
            ..Default::default()
        },
    );
    vm.load(
        "jobs.ts",
        r#"
        import { log } from "host:io";
        Promise.reject(new Error("nobody"));
        Promise.resolve(1).then(() => log("job"));
        log("loaded");
        await null;
        throw new Error("the module");
        "#,
    )
    .unwrap();
    assert_eq!(*log.borrow(), ["loaded"]);
    let error = vm.run_jobs().unwrap_err().to_string();
    assert!(error.contains("the module"), "{error}");
    vm.run_jobs().unwrap();
    assert_eq!(*log.borrow(), ["loaded", "job"]);
    let rejected = vm.unhandled_rejection().expect("a rejection").to_string();
    assert!(rejected.starts_with("Error: nobody"), "{rejected}");
}

/// A reason that is no error reads as it, without a name or a stack.
#[test]
fn an_unhandled_reason_that_is_no_error() {
    let mut vm = Vm::with_config(nshs::VmConfig {
        host_runs_jobs: true,
        ..Default::default()
    });
    let main = r#"
Promise.reject("a text");
Promise.reject({ code: 5, on: [1, "b"] });
Promise.reject(undefined);
"#;
    vm.load("main.ts", main).unwrap();
    vm.run_jobs().unwrap();
    let mut reasons = Vec::new();
    while let Some(e) = vm.unhandled_rejection() {
        reasons.push(e.to_string());
    }
    assert_eq!(
        reasons,
        ["a text", r#"{"code":5,"on":[1,"b"]}"#, "undefined"]
    );
}

/// An object nobody catches is described as an unhandled reason is; nothing
/// of the program's is called for one that is caught.
#[test]
fn an_uncaught_value_that_is_no_error() {
    let uncaught = |main: &str| {
        let mut vm = Vm::with_config(nshs::VmConfig::default());
        vm.load("main.ts", main).unwrap_err().to_string()
    };
    assert_eq!(uncaught("throw { a: 1, on: [1] };"), r#"{"a":1,"on":[1]}"#);
    assert_eq!(uncaught("throw 12n;"), "12");
    assert_eq!(uncaught("throw Symbol(\"s\");"), "Symbol(s)");
    // (No JSON form: its tag.)
    let cyclic = "const o: { self?: object } = {}; o.self = o; throw o;";
    assert_eq!(uncaught(cyclic), "[object Object]");
    let caught = r#"
let calls = 0;
class Reason {
  toString() { calls++; return "r"; }
  toJSON() { calls++; return "j"; }
}
try { throw new Reason(); } catch (e) { if (!(e instanceof Reason)) throw new Error("another"); }
throw new Error("calls " + calls);
"#;
    let text = uncaught(caught);
    assert!(text.contains("calls 0"), "{text}");
}
