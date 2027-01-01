//! A typed package graph and a host driving one VM per view.
//!
//! `cargo run -p nshs --example host_views --no-default-features --features vm`

use std::collections::VecDeque;

use nshs::{
    AnyValue, CompiledModule, Error, HostCx, HostError, HostModule, Linking, Project, Result, Root,
    TsFunc, Vm, VmConfig,
};

// Register sources before loading. The entry only connects named modules.
fn packages() -> Result<()> {
    let mut vm = Vm::new();
    vm.register_ts_module(
        "pkg",
        "let n = 0; export function add(by: number): number { n += by; return n; }",
    )?;
    vm.register_ts_module("late", r#"import { add } from "pkg"; add(40);"#)?;
    vm.register_ts_module(
        "broken",
        r#"import { add } from "pkg"; add(1); throw new Error("initializer failed");"#,
    )?;
    vm.set_project(Project {
        link: Some(Linking::default().into()),
        ..Default::default()
    });
    let entry = r#"export { add } from "pkg"; import "late";"#;
    let first = vm.compile("entry.ts", entry)?;
    let late = ["late".to_owned()];
    vm.load_compiled_without(&first, &late)?;
    let add = vm.get_func::<(i32,), i32>("add")?;
    assert_eq!(add.call(&mut vm, (2,))?, 2);
    // Give run_modules each deferred name just once: it enables it again.
    vm.run_modules(&late)?;
    assert_eq!(add.call(&mut vm, (0,))?, 42);

    vm.set_project(Project {
        link: first.linking().map(Into::into),
        ..Default::default()
    });
    let next = vm.compile("entry.ts", &format!(r#"{entry} import "broken";"#))?;
    let broken = ["broken".to_owned()];
    vm.replace(&next, &broken)?;
    assert!(matches!(add.call(&mut vm, (0,)), Err(Error::State(_))));
    let add = vm.get_func::<(i32,), i32>("add")?;
    assert_eq!(add.call(&mut vm, (0,))?, 42);

    // The initializer changes state before throwing. Propagate its error
    // and discard this VM instead of retrying the initializer in it.
    vm.run_modules(&broken)
}

type Task = TsFunc<(), ()>;

#[derive(Default)]
struct View {
    ready: VecDeque<Root<Task>>,
    frames: VecDeque<Root<Task>>,
    staged: Vec<i32>,
    upload: Vec<u8>,
}

fn upload(cx: &mut HostCx, data: AnyValue) -> Result<f64, HostError> {
    let bytes = data
        .read(cx)
        .bytes()
        .ok_or_else(|| HostError::type_error("expected a buffer or byte view"))?;
    // The sum borrows only the visible range. Copy only to keep it after return.
    let sum = bytes.iter().map(|&b| f64::from(b)).sum();
    let saved = bytes.to_vec();
    cx.data::<View>().unwrap().upload = saved;
    Ok(sum)
}

const TURN_FUEL: u64 = 20_000;

fn host() -> Result<Vm> {
    let mut vm = Vm::with_config(VmConfig {
        host_runs_jobs: true,
        fuel: Some(TURN_FUEL),
        ..Default::default()
    });
    vm.register_module(
        HostModule::new("host:view")
            .func("post", |cx: &mut HostCx, f: Task| {
                let task = Root::new(cx, &f);
                cx.data::<View>().unwrap().ready.push_back(task);
            })
            .func("onFrame", |cx: &mut HostCx, f: Task| {
                let task = Root::new(cx, &f);
                cx.data::<View>().unwrap().frames.push_back(task);
            })
            .func("stage", |cx: &mut HostCx, n: i32| {
                cx.data::<View>().unwrap().staged.push(n);
            })
            .func("upload", upload),
    )?;
    Ok(vm)
}

fn open(code: &CompiledModule) -> Result<Vm> {
    let mut vm = host()?;
    vm.set_data(View::default());
    vm.load_compiled(code)?;
    vm.run_microtasks()?;
    Ok(vm)
}

enum Tick {
    Ready,
    Frame,
}

// Unlike run_timers, dispatch at most one ready task. Only a display tick
// takes a frame callback. Both share their fuel budget with their microtasks.
fn turn(vm: &mut Vm, tick: Tick, published: &mut Vec<i32>) -> Result<()> {
    let view = vm.data::<View>().unwrap();
    let task = match tick {
        Tick::Ready => view.ready.pop_front(),
        Tick::Frame => view.frames.pop_front(),
    };
    if let Some(task) = task {
        vm.set_fuel(TURN_FUEL);
        task.call(vm, ())?;
        vm.run_microtasks()?;
        published.append(&mut vm.data::<View>().unwrap().staged);
    }
    Ok(())
}

fn drive(code: &CompiledModule, published: &mut Vec<i32>) -> Result<()> {
    let mut old = open(code)?;
    let mut vm = open(code)?;
    let read = vm.get_func::<(), i32>("read")?;
    assert!(matches!(read.call(&mut old, ()), Err(Error::State(_))));
    turn(&mut old, Tick::Ready, published)?;
    assert_eq!(read.call(&mut vm, ())?, 0);
    drop(old); // Retires this owner, including its second task and frame.

    turn(&mut vm, Tick::Ready, published)?;
    assert_eq!(read.call(&mut vm, ())?, 1);
    turn(&mut vm, Tick::Ready, published)?;
    turn(&mut vm, Tick::Ready, published)?;
    assert_eq!(read.call(&mut vm, ())?, 12);
    turn(&mut vm, Tick::Frame, published)?;
    assert_eq!(read.call(&mut vm, ())?, 123);

    vm.set_fuel(TURN_FUEL);
    let send = vm.get_func::<(i32,), i32>("send")?;
    assert_eq!(send.call(&mut vm, (3,))?, 42);
    assert_eq!(vm.data::<View>().unwrap().upload, [2, 40]);
    assert_eq!(send.call(&mut vm, (1,))?, 0);
    assert!(vm.data::<View>().unwrap().upload.is_empty());

    // Unhandled rejections yield diagnostics, not guest identities.
    vm.set_fuel(TURN_FUEL);
    let reject = vm.get_func::<(bool,), ()>("reject")?;
    reject.call(&mut vm, (false,))?;
    vm.run_jobs()?;
    let error = vm.unhandled_rejection().expect("one unhandled rejection");
    assert!(matches!(error, Error::Runtime(e) if e.message == "same"));
    assert!(vm.unhandled_rejection().is_none());

    // The opt-in catch keeps both guest objects in a rooted callback.
    vm.set_fuel(TURN_FUEL);
    reject.call(&mut vm, (true,))?;
    vm.run_microtasks()?;
    assert_eq!(read.call(&mut vm, ())?, 123);
    turn(&mut vm, Tick::Ready, published)?;
    assert_eq!(read.call(&mut vm, ())?, 1234);

    // On failure this scope drops the VM, including all jobs and drafts.
    vm.set_fuel(TURN_FUEL);
    vm.get_func::<(), ()>("overrun")?.call(&mut vm, ())?;
    turn(&mut vm, Tick::Ready, published)
}

fn main() -> Result<()> {
    let error = packages().unwrap_err();
    assert!(
        matches!(&error, Error::Runtime(e) if e.message == "initializer failed"),
        "{error}"
    );

    let code = host()?.compile("view.ts", include_str!("view.ts"))?;
    let mut published = Vec::new();
    let error = drive(&code, &mut published).unwrap_err();
    assert!(error.is_interrupt(), "{error}");
    assert_eq!(published, [1, 1, 12, 123, 1234]);

    // Start clean, never drain the interrupted queue into the next view.
    let mut fresh = open(&code)?;
    turn(&mut fresh, Tick::Ready, &mut published)?;
    assert_eq!(published, [1, 1, 12, 123, 1234, 1]);
    Ok(())
}
