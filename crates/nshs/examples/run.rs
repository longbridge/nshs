//! Runs a program with the whole standard library, as the simplest host does
//! (the benchmarks use it):
//!
//! `cargo run -p nshs --example run --features std-all -- [options] file.ts
//! [args]`
//!
//! `--check` only checks it (with the performance notes), `--no-jit`
//! interprets everything, `--eager` compiles every function before it runs,
//! `--gc-stw` collects without incremental marking, `--gc-stress` at every
//! safepoint (to find values without a root), `--gc-small` in a tiny heap,
//! `--gc-verify` checks the marking,
//! `--native` only makes the native code of every function;
//! `--time`, `--jit-report` and `--heap-dump` tell about the run.

use std::{io::Write, process::ExitCode, time::Instant};

use nshs::{modules, Error, ErrorKind, RuntimeError, Type, Vm, VmConfig};

/// Stack size of the thread that runs programs: native code recurses on the
/// machine stack (only what is used of it takes memory).
const STACK_SIZE: usize = 256 << 20;

fn main() -> ExitCode {
    let thread = std::thread::Builder::new().stack_size(STACK_SIZE);
    let run = || {
        real_main().unwrap_or_else(|e| {
            eprintln!("{e}");
            ExitCode::FAILURE
        })
    };
    let thread = thread.spawn(run).expect("start the main thread");
    thread.join().unwrap_or(ExitCode::FAILURE)
}

fn real_main() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1).peekable();
    let mut options = Vec::new();
    while let Some(option) = args.next_if(|a| a.starts_with("--")) {
        options.push(option);
    }
    let on = |name: &str| options.iter().any(|o| o == name);
    let path = args.next().ok_or("usage: run [options] file.ts [args]")?;
    let source = std::fs::read_to_string(&path)?;

    // (Collections run all the time, with the program between their steps.)
    let small = nshs::GcConfig {
        gc_percent: 25,
        min_heap: 16 << 10,
        start_heap: 0,
        burst_heap: 0,
        ..Default::default()
    };
    let mut vm = Vm::with_config(VmConfig {
        jit: !on("--no-jit"),
        jit_lazy: !on("--eager"),
        gc_stress: on("--gc-stress"),
        jit_loop_rounds: match on("--gc-stress") {
            true => 1,
            false => VmConfig::default().jit_loop_rounds,
        },
        gc: nshs::GcConfig {
            incremental: !on("--gc-stw"),
            verify: on("--gc-verify"),
            ..if on("--gc-small") {
                small
            } else {
                Default::default()
            }
        },
        ..Default::default()
    });
    for entry in [
        modules::path::entry,
        modules::os::entry,
        modules::fs::entry,
        modules::process::entry,
        modules::crypto::entry,
        modules::zlib::entry,
        modules::net::entry,
    ] {
        vm.register_extension(entry)?;
    }
    vm.register_fn("print", &[Type::Str], Type::Void, |cx, args| {
        // (A closed pipe is ignored.)
        let _ = writeln!(std::io::stdout().lock(), "{}", cx.str(args[0]));
        Ok(0)
    })?;
    vm.set_args(
        ["nshs".into(), path.clone()]
            .into_iter()
            .chain(args)
            .collect(),
    );

    if on("--check") {
        let result = vm.check(&path, &source, &[])?;
        eprint!("{}{}", result.perf_report, vm.render(&result.diagnostics));
        return Ok(match result.diagnostics.has_errors() {
            true => ExitCode::FAILURE,
            false => ExitCode::SUCCESS,
        });
    }
    if on("--native") {
        let mut module = vm.compile(&path, &source)?;
        vm.make_native(&mut module, usize::MAX, &|_| 0)?;
        return Ok(ExitCode::SUCCESS);
    }
    let mut idle = Default::default();
    let result = vm.load(&path, &source).and_then(|()| {
        let start = Instant::now();
        let result = vm.block_on_idle();
        idle = start.elapsed();
        result
    });
    if on("--time") {
        let (t, gc) = (vm.load_timings(), vm.gc_stats());
        let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
        eprintln!(
            "compile {:.2} ms, jit {:.2} ms ({} functions), run {:.2} ms",
            ms(t.compile),
            ms(t.jit),
            vm.native_functions(),
            ms(t.init + idle)
        );
        eprintln!(
            "gc {} collections ({} incremental), {} pauses: max {:.0} µs, p99 <= {} µs, total {:.2} ms",
            gc.collections,
            gc.incremental_collections,
            gc.pauses,
            gc.pause_max_ns as f64 / 1000.0,
            gc.pause_quantile_us(0.99),
            gc.pause_total_ns as f64 / 1e6
        );
    }
    if on("--jit-report") {
        let (native, interpreted) = vm.function_tiers();
        eprintln!("native ({}): {}", native.len(), native.join(", "));
        eprintln!(
            "interpreted ({}): {}",
            interpreted.len(),
            interpreted.join(", ")
        );
    }
    if on("--heap-dump") {
        for t in vm.heap_dump() {
            eprintln!("  {:>8}  {:>10} B  {}", t.count, t.bytes, t.name);
        }
    }
    match result {
        Ok(()) => Ok(ExitCode::from(modules::process::exit_code() as u8)),
        Err(Error::Runtime(RuntimeError {
            kind: ErrorKind::Exit(code),
            ..
        })) => Ok(ExitCode::from(code as u8)),
        Err(e @ Error::Compile { .. }) => Err(e.into()),
        Err(e) => Err(format!("uncaught {e}").into()),
    }
}
