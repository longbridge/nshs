//! Tests of the embedding API.

use nshs::{Error, RuntimeError, Type, Vm};

const SRC: &str = r#"
export function add(a: number, b: number): number { return a + b; }
export function scale(x: number, k: number): number { return x * k; }
export function greet(name: string): string { return "hello, " + name; }
export function isBig(n: number): boolean { return n > 1000; }
export function nothing(): void {}
function hidden(): number { return 1; }
"#;

fn vm() -> Vm {
    let mut vm = Vm::new();
    vm.load("api.ts", SRC).unwrap();
    vm
}

#[test]
fn calls_exported_functions_with_typed_signatures() {
    let mut vm = vm();
    let add = vm.get_func::<(i32, i32), i32>("add").unwrap();
    assert_eq!(add.call(&mut vm, (40, 2)).unwrap(), 42);
    assert_eq!(add.call(&mut vm, (i32::MAX, 1)).unwrap(), i32::MIN);

    let scale = vm.get_func::<(f64, f32), f64>("scale").unwrap();
    assert_eq!(scale.call(&mut vm, (1.5, 2.0)).unwrap(), 3.0);

    let greet = vm.get_func::<(String,), String>("greet").unwrap();
    assert_eq!(greet.call(&mut vm, ("ts".into(),)).unwrap(), "hello, ts");

    let is_big = vm.get_func::<(i64,), bool>("isBig").unwrap();
    assert!(is_big.call(&mut vm, (5000,)).unwrap());
    assert!(!is_big.call(&mut vm, (5,)).unwrap());

    let nothing = vm.get_func::<(), ()>("nothing").unwrap();
    nothing.call(&mut vm, ()).unwrap();
}

#[test]
fn rejects_wrong_signatures_and_unknown_names() {
    let vm = vm();
    match vm.get_func::<(String, f64), f64>("add") {
        Err(Error::Signature(msg)) => {
            assert!(msg.contains("(number, number) => number"), "{msg}");
        }
        other => panic!("expected a signature error, got {:?}", other.err()),
    }
    assert!(matches!(
        vm.get_func::<(), i32>("hidden"),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn host_functions_receive_and_return_values() {
    let mut vm = Vm::new();
    vm.register_fn("twice", &[Type::Str], Type::Str, |cx, args| {
        let s = cx.str(args[0]).repeat(2);
        Ok(cx.alloc_str(s))
    })
    .unwrap();
    vm.register_fn("fail", &[], Type::Void, |_, _| {
        Err(RuntimeError::host("boom"))
    })
    .unwrap();
    vm.load(
        "host.ts",
        "export function run(): string { return twice(\"ab\"); }\nexport function bad(): void \
         { fail(); }",
    )
    .unwrap();
    let run = vm.get_func::<(), String>("run").unwrap();
    assert_eq!(run.call(&mut vm, ()).unwrap(), "abab");
    let bad = vm.get_func::<(), ()>("bad").unwrap();
    match bad.call(&mut vm, ()) {
        Err(Error::Runtime(e)) => {
            assert_eq!(e.message, "boom");
            assert_eq!(e.stack, vec!["bad (host.ts:2:31)".to_string()]);
        }
        other => panic!("expected a runtime error, got {other:?}"),
    }
}

#[test]
fn compile_errors_are_rendered() {
    let mut vm = Vm::new();
    match vm.load("bad.ts", "let x: number = \"a\";") {
        Err(Error::Compile { rendered, .. }) => {
            assert!(rendered.contains("error[NSHS2001]"), "{rendered}");
            assert!(rendered.contains("bad.ts:1:17"), "{rendered}");
        }
        other => panic!("expected a compile error, got {:?}", other.err()),
    }
}

#[test]
fn deep_recursion_reports_range_error() {
    let mut vm = Vm::new();
    vm.load(
        "deep.ts",
        "export function down(n: number): number { return down(n + 1); }",
    )
    .unwrap();
    let down = vm.get_func::<(f64,), f64>("down").unwrap();
    match down.call(&mut vm, (0.0,)) {
        Err(Error::Runtime(e)) => assert!(e.message.contains("call stack"), "{e}"),
        other => panic!("expected stack overflow error, got {other:?}"),
    }
}

/// The interpreter's instructions go on with the next by tail calls: they must
/// be jumps, or each takes some of the stack.
#[test]
fn long_loops_keep_the_stack() {
    let run = || {
        let mut vm = Vm::with_config(nshs::VmConfig {
            jit: false,
            ..nshs::VmConfig::default()
        });
        vm.load(
            "loop.ts",
            r#"
class Item {
  next: Item | null = null;
  on = false;
  constructor(public n: number, public name: string) {}
  get twice(): number { return this.n * 2; }
}
interface Named { name: string }
let total = 0;
function add(n: number): number { total += n; return total; }
export function run(rounds: number): string {
  const list: Item[] = [], names: Named[] = [];
  const later = (k: number): number => add(k) % 7;
  for (let i = 0; i < rounds; i++) {
    const item = new Item(i, i % 2 === 0 ? "even" : "odd");
    const last = list[i % 10];
    if (list.length < 10) { list.push(item); names.push(item); } else list[i % 10] = item;
    if (last !== undefined && last.name === item.name) { item.on = !last.on; item.next = null; }
    const any: string | Item = i % 3 === 0 ? item.name : item;
    if (any instanceof Item) total -= any.twice & 3; else total += any.length;
    total += later(names[i % 5 % names.length].name.length) + Math.max(i / 2, 1);
    const made = [i, i + 1].map((v) => v + 1);
    if (made[1] !== i + 2) return "wrong";
  }
  return `${list.length} ${list[3].name} ${list[4].on} ${total}`;
}
"#,
        )
        .unwrap();
        let run = vm.get_func::<(f64,), String>("run").unwrap();
        run.call(&mut vm, (200_000.0,)).unwrap()
    };
    let small = std::thread::Builder::new().stack_size(1 << 20);
    let said = small.spawn(run).unwrap().join().unwrap();
    assert_eq!(said, "10 odd true 10000699997.5");
}

#[test]
fn deep_recursion_with_references_reports_range_error() {
    // Native frames keep references on the shadow stack; running out of it
    // is a stack overflow too.
    let mut vm = Vm::new();
    vm.load(
        "deep.ts",
        r#"
export function down(s: string, n: number): number {
  const a = s + "x";
  const b: string[] = [a, s];
  return down(b[1], n + 1);
}
export function twice(s: string): string { const t = s + s; return t; }
"#,
    )
    .unwrap();
    let down = vm.get_func::<(String, i32), i32>("down").unwrap();
    match down.call(&mut vm, ("".into(), 0)) {
        Err(Error::Runtime(e)) => assert!(e.message.contains("call stack"), "{e}"),
        other => panic!("expected stack overflow error, got {other:?}"),
    }
    // The shadow stack was unwound: the VM stays usable.
    let twice = vm.get_func::<(String,), String>("twice").unwrap();
    assert_eq!(twice.call(&mut vm, ("ab".into(),)).unwrap(), "abab");
}

#[test]
fn garbage_is_collected_and_memory_stays_bounded() {
    let mut vm = Vm::with_config(nshs::VmConfig {
        gc: nshs::GcConfig {
            gc_percent: 100,
            min_heap: 256 << 10,
            start_heap: 0,
            burst_heap: 0,
            incremental: true,
            memory_limit: 0,
            verify: false,
        },
        ..nshs::VmConfig::default()
    });
    vm.load(
        "churn.ts",
        r#"
export function churn(n: number): number {
  let keep = "";
  let total: number = 0;
  for (let i: number = 0; i < n; i++) {
    const s = "value " + i + " " + i * 2;
    total += s.length;
    if (i % 10000 == 0) {
      keep += s[0];
    }
  }
  return total + keep.length;
}
"#,
    )
    .unwrap();
    let churn = vm.get_func::<(i32,), i32>("churn").unwrap();
    let total = churn.call(&mut vm, (200_000,)).unwrap();
    assert!(total > 200_000 * 10, "{total}");
    let stats = vm.gc_stats();
    assert!(stats.collections > 10, "{stats:?}");
    // About 1.2 million short strings were allocated; the heap holds only
    // a few hundred kilobytes.
    assert!(stats.arena_bytes <= 2 << 20, "{stats:?}");
}

#[test]
fn array_reads_past_the_end() {
    let mut vm = Vm::new();
    vm.load(
        "arr.ts",
        r#"
export function popEmpty(): string { const e: string[] = []; return e.pop()!; }
export function fractional(): number { const a = [1, 2]; return a[0.5]; }
export function negative(i: number): number { const a = [1, 2]; return a[i]; }
"#,
    )
    .unwrap();
    // (Reads past the end give `undefined`, as in JavaScript; a host
    // `String` sees its text and an `f64` the NaN that holds it.)
    let pop = vm.get_func::<(), String>("popEmpty").unwrap();
    assert_eq!(pop.call(&mut vm, ()).unwrap(), "undefined");
    let frac = vm.get_func::<(), f64>("fractional").unwrap();
    assert!(frac.call(&mut vm, ()).unwrap().is_nan());
    let neg = vm.get_func::<(i32,), f64>("negative").unwrap();
    assert!(neg.call(&mut vm, (-1,)).unwrap().is_nan());
    assert_eq!(neg.call(&mut vm, (1,)).unwrap(), 2.0);
}

#[cfg(feature = "jit")]
#[test]
fn jit_compiles_functions_and_matches_the_interpreter() {
    let src = r#"
export function fib(n: number): number { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
export function hypot(x: number, y: number): number { return (x * x + y * y) ** 0.5; }
export function label(n: number): string { return "n=" + n; }
export function div(a: number, b: number): number {
  if (b === 0) throw new RangeError("division by zero");
  return a / b;
}
export function apply(n: number): number { const f = (x: number): number => x + n; return f(1); }
function safeDiv(a: number, b: number): number {
  try { return div(a, b); } catch (e) { return -1; }
}
export function viaInterp(a: number, b: number): number { return safeDiv(a, b) * 10; }
export function trace(): string {
  try { div(1, 0); } catch (e) { return e.stack; }
  return "";
}
"#;
    let run = |jit: bool| {
        let mut vm = Vm::with_config(nshs::VmConfig {
            jit,
            // Interpret two functions to test calls between native and
            // interpreted code; compile the others when loading.
            jit_select: Some(|_, name| name != "safeDiv" && name != "trace"),
            jit_lazy: false,
            ..nshs::VmConfig::default()
        });
        vm.load("jit.ts", src).unwrap();
        let fib = vm.get_func::<(i32,), i32>("fib").unwrap();
        let hypot = vm.get_func::<(f64, f64), f64>("hypot").unwrap();
        let label = vm.get_func::<(i32,), String>("label").unwrap();
        let div = vm.get_func::<(i32, i32), i32>("div").unwrap();
        let apply = vm.get_func::<(i32,), i32>("apply").unwrap();
        let via = vm.get_func::<(i32, i32), i32>("viaInterp").unwrap();
        let trace = vm.get_func::<(), String>("trace").unwrap();
        let out = (
            fib.call(&mut vm, (20,)).unwrap(),
            hypot.call(&mut vm, (3.0, 4.0)).unwrap(),
            label.call(&mut vm, (7,)).unwrap(),
            div.call(&mut vm, (i32::MIN, -1)).unwrap(),
            div.call(&mut vm, (1, 0)).unwrap_err().to_string(),
            apply.call(&mut vm, (41,)).unwrap(),
            (
                via.call(&mut vm, (7, 2)).unwrap(),
                via.call(&mut vm, (7, 0)).unwrap(),
            ),
            trace.call(&mut vm, ()).unwrap(),
        );
        let (native, interpreted) = vm.function_tiers();
        let native: Vec<String> = native.into_iter().map(String::from).collect();
        let interpreted: Vec<String> = interpreted.into_iter().map(String::from).collect();
        (out, native, interpreted)
    };
    let (interp, n0, _) = run(false);
    let (jit, n1, i1) = run(true);
    assert!(n0.is_empty());
    for f in [
        "fib",
        "hypot",
        "label",
        "div",
        "apply",
        "<lambda>",
        "viaInterp",
    ] {
        assert!(n1.iter().any(|n| n == f), "{f} is not compiled: {n1:?}");
    }
    assert_eq!(i1, ["safeDiv", "trace"]);
    assert_eq!(interp, jit);
    assert_eq!(jit.0, 6765);
    assert_eq!(jit.1, 5.0);
    assert_eq!(jit.2, "n=7");
    assert_eq!(jit.3, i32::MIN);
    assert_eq!(jit.5, 42);
    assert_eq!(jit.6, (35, -10));
    assert_eq!(
        jit.7,
        "RangeError: division by zero\n    at div (jit.ts:6:22)\n    at trace (jit.ts:15:9)"
    );
}

#[cfg(feature = "jit")]
#[test]
fn lazy_jit_compiles_functions_on_first_call() {
    let src = r#"
export function fib(n: number): number { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
export function twice(n: number): number { return double(n); }
function double(n: number): number {
  let r: number = 0;
  for (let i: number = 0; i < 2; i++) r += n;
  return r;
}
export function never(): number { return 0; }
export function small(n: number): number { return triple(n) + 1; }
function triple(n: number): number { return n * 3; }
"#;
    // Without tiering: every function is compiled on its first call.
    let mut vm = Vm::with_config(nshs::VmConfig {
        jit_tier_calls: 0,
        ..nshs::VmConfig::default()
    });
    vm.load("lazy.ts", src).unwrap();
    let native = |vm: &Vm| -> Vec<String> {
        let mut v: Vec<String> = vm
            .function_tiers()
            .0
            .into_iter()
            .map(String::from)
            .collect();
        v.sort();
        v
    };
    // Loading ran the module's top-level code only.
    assert_eq!(native(&vm), ["<module>"]);
    let fib = vm.get_func::<(i32,), i32>("fib").unwrap();
    assert_eq!(fib.call(&mut vm, (20,)).unwrap(), 6765);
    assert_eq!(native(&vm), ["<module>", "fib"]);
    // A function is compiled with the functions it calls directly.
    let twice = vm.get_func::<(i32,), i32>("twice").unwrap();
    assert_eq!(twice.call(&mut vm, (21,)).unwrap(), 42);
    assert_eq!(native(&vm), ["<module>", "double", "fib", "twice"]);
    // Small functions that cannot fail are inlined instead.
    let small = vm.get_func::<(i32,), i32>("small").unwrap();
    assert_eq!(small.call(&mut vm, (5,)).unwrap(), 16);
    assert_eq!(native(&vm), ["<module>", "double", "fib", "small", "twice"]);
}

#[cfg(feature = "jit")]
#[test]
fn tiered_jit_interprets_until_functions_are_called_often() {
    let src = r#"
export function add(a: number, b: number): number { return a + b + 1; }
export function sum(n: number): number {
  let s: number = 0;
  for (let i: number = 0; i < n; i++) s += i;
  return s;
}
const once: number = add(1, 2);
"#;
    let mut vm = Vm::with_config(nshs::VmConfig {
        jit_tier_calls: 3,
        jit_background: false,
        ..nshs::VmConfig::default()
    });
    vm.load("tier.ts", src).unwrap();
    let native = |vm: &Vm| -> Vec<String> {
        let mut v: Vec<String> = vm
            .function_tiers()
            .0
            .into_iter()
            .map(String::from)
            .collect();
        v.sort();
        v
    };
    // The top-level code has no loop and ran once: interpreted.
    assert!(native(&vm).is_empty(), "{:?}", native(&vm));
    // A function whose loop goes round often goes on in native code there,
    // and is compiled when it is called again.
    let sum = vm.get_func::<(i32,), i32>("sum").unwrap();
    assert_eq!(sum.call(&mut vm, (10,)).unwrap(), 45);
    assert_eq!(sum.call(&mut vm, (3000,)).unwrap(), 4498500);
    assert!(native(&vm).is_empty(), "{:?}", native(&vm));
    assert_eq!(sum.call(&mut vm, (10,)).unwrap(), 45);
    assert_eq!(native(&vm), ["sum"]);
    // `add` is compiled on its fourth call (the top-level call was
    // inlined).
    let add = vm.get_func::<(i32, i32), i32>("add").unwrap();
    for _ in 0..3 {
        assert_eq!(add.call(&mut vm, (1, 2)).unwrap(), 4);
        assert_eq!(native(&vm), ["sum"]);
    }
    assert_eq!(add.call(&mut vm, (1, 2)).unwrap(), 4);
    assert_eq!(native(&vm), ["add", "sum"]);
}

#[cfg(feature = "jit")]
#[test]
fn calls_are_counted_anew_once_a_program_has_started() {
    let mut vm = Vm::with_config(nshs::VmConfig {
        jit_tier_calls: 100,
        jit_background: false,
        ..nshs::VmConfig::default()
    });
    let src = "export function next(n: number): number { return n + 1; }";
    vm.load("started.ts", src).unwrap();
    let next = vm.get_func::<(i32,), i32>("next").unwrap();
    let call = |vm: &mut Vm, times: i32| {
        for i in 0..times {
            assert_eq!(next.call(vm, (i,)).unwrap(), i + 1);
        }
        vm.function_tiers().0.len()
    };
    assert_eq!(call(&mut vm, 50), 0);
    vm.compile_after(5, 5);
    assert_eq!(call(&mut vm, 5), 0);
    assert_eq!(call(&mut vm, 1), 1);
}

/// Native code made ahead of time is written with the program, and used after
/// few calls; without it nothing changes.
#[cfg(feature = "jit")]
#[test]
fn native_code_is_made_ahead_of_time() {
    let src = r#"
function twice(n: number): number { return n * 2; }
export function next(n: number): number { return twice(n) + (n % 3) ** 2; }
export function fail(n: number): number { if (n > 0) throw new Error("no " + n); return 0; }"#;
    let config = nshs::VmConfig {
        jit_tier_calls: 1000,
        jit_ready_calls: 3,
        ..nshs::VmConfig::default()
    };
    let mut maker = Vm::with_config(config);
    let mut module = maker.compile("ahead.ts", src).unwrap();
    let without = module.to_bytes().unwrap();
    maker.make_native(&mut module, usize::MAX, &|_| 0).unwrap();
    let with = module.to_bytes().unwrap();
    assert!(with.len() > without.len());
    // (It is the same each time.)
    maker.make_native(&mut module, usize::MAX, &|_| 0).unwrap();
    assert!(with == module.to_bytes().unwrap());

    let run = |bytes: &[u8], config: nshs::VmConfig| {
        let mut vm = Vm::with_config(config);
        vm.load_bytes(bytes).unwrap();
        let next = vm.get_func::<(f64,), f64>("next").unwrap();
        let fail = vm.get_func::<(f64,), f64>("fail").unwrap();
        for i in 0..3 {
            let n = f64::from(i);
            assert_eq!(next.call(&mut vm, (n,)).unwrap(), n * 2.0 + n * n);
            assert_eq!(fail.call(&mut vm, (0.0,)).unwrap(), 0.0);
        }
        assert_eq!(vm.function_tiers().0.len(), 0);
        assert_eq!(next.call(&mut vm, (4.0,)).unwrap(), 9.0);
        let error = fail.call(&mut vm, (4.0,)).unwrap_err().to_string();
        assert!(
            error.contains("no 4") && error.contains("ahead.ts:4:"),
            "{error}"
        );
        let native = vm.function_tiers().0.into_iter();
        native.map(str::to_owned).collect::<Vec<_>>()
    };
    let native = run(&with, config);
    assert!(native.iter().any(|f| f.contains("next")), "{native:?}");
    assert!(native.iter().any(|f| f.contains("fail")), "{native:?}");
    assert_eq!(run(&without, config).len(), 0);
    // Made without checks for interrupts, it is of no use with them.
    let interruptible = nshs::VmConfig {
        interruptible: true,
        ..config
    };
    assert_eq!(run(&with, interruptible).len(), 0);
}

/// Once a program has started, a function with a loop uses the native code
/// made ahead of time at its first call: that may be a long one.
#[cfg(feature = "jit")]
#[test]
fn loops_run_at_once_in_code_made_ahead_of_time() {
    let src = r#"
export function next(n: number): number { return n + 1; }
export function sum(n: number): number {
  let s = 0;
  for (let i = 0; i < n; i++) s += i;
  return s;
}"#;
    let config = nshs::VmConfig {
        jit_tier_calls: 1000,
        jit_ready_calls: 1000,
        ..nshs::VmConfig::default()
    };
    let mut maker = Vm::with_config(config);
    let mut module = maker.compile("loops.ts", src).unwrap();
    maker.make_native(&mut module, usize::MAX, &|_| 0).unwrap();
    let mut vm = Vm::with_config(config);
    vm.load_bytes(&module.to_bytes().unwrap()).unwrap();
    let next = vm.get_func::<(f64,), f64>("next").unwrap();
    let sum = vm.get_func::<(f64,), f64>("sum").unwrap();
    let call = |vm: &mut Vm| {
        assert_eq!(next.call(vm, (4.0,)).unwrap(), 5.0);
        assert_eq!(sum.call(vm, (4.0,)).unwrap(), 6.0);
        vm.function_tiers().0.len()
    };
    assert_eq!(call(&mut vm), 0);
    vm.compile_after(1000, 2);
    assert_eq!(call(&mut vm), 1);
    assert_eq!(call(&mut vm), 1);
    assert_eq!(call(&mut vm), 2);
}

/// What asked to be compiled while the program started is forgotten once it
/// has, and compiled when that takes longer than expected.
#[cfg(feature = "jit")]
#[test]
fn nothing_is_compiled_while_a_program_starts() {
    let src = r#"
export function next(n: number): number { return n + 1; }
export function sum(n: number): number {
  let s = 0;
  for (let i = 0; i < n; i++) s = (s + i) % 1000;
  return s;
}
"#;
    let start = |hold| {
        let mut vm = Vm::with_config(nshs::VmConfig {
            jit_tier_calls: 10,
            jit_loop_rounds: 100,
            jit_hold: hold,
            ..nshs::VmConfig::default()
        });
        vm.load("held.ts", src).unwrap();
        vm
    };
    let run = |vm: &mut Vm, times: i32| {
        let next = vm.get_func::<(i32,), i32>("next").unwrap();
        for i in 0..times {
            assert_eq!(next.call(vm, (i,)).unwrap(), i + 1);
        }
        let sum = vm.get_func::<(i32,), i32>("sum").unwrap();
        assert_eq!(sum.call(vm, (1000,)).unwrap(), 500);
    };
    let wait = |vm: &mut Vm, functions: usize| {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while vm.function_tiers().0.len() < functions {
            assert!(std::time::Instant::now() < until, "not compiled");
            std::thread::sleep(std::time::Duration::from_millis(1));
            run(vm, 1);
        }
    };

    let mut vm = start(std::time::Duration::from_secs(1000));
    run(&mut vm, 100);
    std::thread::sleep(std::time::Duration::from_millis(50));
    run(&mut vm, 100);
    assert_eq!(vm.native_functions(), 0);
    vm.compile_after(5, 5);
    run(&mut vm, 5);
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert!(!vm.function_tiers().0.contains(&"next"));
    run(&mut vm, 10);
    wait(&mut vm, 2);

    // (It takes long to start: nobody says that it has.)
    let mut vm = start(std::time::Duration::from_millis(20));
    run(&mut vm, 100);
    std::thread::sleep(std::time::Duration::from_millis(30));
    wait(&mut vm, 2);
}

#[cfg(feature = "jit")]
#[test]
fn functions_go_on_interpreted_while_they_are_compiled() {
    let src = r#"
class Node { constructor(public value: number, public next: Node | null) {} }
function push(list: Node | null, n: number): Node { return new Node(n, list); }
function total(list: Node | null): number {
  let sum = 0;
  for (let at = list; at !== null; at = at.next) sum += at.value;
  return sum;
}
export function run(n: number): number {
  let list: Node | null = null;
  for (let i = 1; i <= n; i++) list = push(list, i);
  return total(list);
}
"#;
    // (Each on a thread of its own: they share the compiling one.)
    let programs = (0..4).map(|i| {
        std::thread::spawn(move || {
            let mut vm = Vm::with_config(nshs::VmConfig {
                jit_tier_calls: 3,
                jit_loop_rounds: 16,
                ..nshs::VmConfig::default()
            });
            vm.load("background.ts", src).unwrap();
            let run = vm.get_func::<(i32,), i32>("run").unwrap();
            let mut calls = 0;
            // (Dropped with functions still being compiled.)
            let enough = if i == 0 { 0 } else { 2 };
            while vm.function_tiers().0.len() < enough || calls < 10 {
                assert_eq!(run.call(&mut vm, (100,)).unwrap(), 5050);
                calls += 1;
                assert!(calls < 1_000_000, "nothing is compiled");
            }
            for _ in 0..100 {
                assert_eq!(run.call(&mut vm, (100,)).unwrap(), 5050);
            }
        })
    });
    for program in programs.collect::<Vec<_>>() {
        program.join().unwrap();
    }
}

#[test]
fn async_work_runs_when_microtasks_run() {
    let src = r#"
let result: number = 0;
async function work(n: number): Promise<void> {
  const v = await Promise.resolve(n);
  result = v * 2;
}
export function start(n: number): void { work(n); }
export function get(): number { return result; }
"#;
    let mut vm = Vm::new();
    vm.load("async.ts", src).unwrap();
    let start = vm.get_func::<(i32,), ()>("start").unwrap();
    let get = vm.get_func::<(), i32>("get").unwrap();
    start.call(&mut vm, (21,)).unwrap();
    // The function is suspended at `await` until the host runs the queue.
    assert_eq!(get.call(&mut vm, ()).unwrap(), 0);
    vm.run_microtasks().unwrap();
    assert_eq!(get.call(&mut vm, ()).unwrap(), 42);
}

#[test]
fn reexported_and_aliased_host_exports() {
    let mut vm = Vm::new();
    vm.add_source(
        "lib.ts",
        r#"
function add(a: number, b: number): number { return a + b; }
export { add as sum };
export function triple(x: number): number { return x * 3; }
"#,
    )
    .unwrap();
    vm.load(
        "main.ts",
        r#"
function inc(x: number): number { return x + 1; }
export { inc as bump };
export { sum as total } from "./lib";
export * from "./lib";
export default function (x: number): number { return x * 2; }
"#,
    )
    .unwrap();
    let bump = vm.get_func::<(i32,), i32>("bump").unwrap();
    let total = vm.get_func::<(i32, i32), i32>("total").unwrap();
    let triple = vm.get_func::<(i32,), i32>("triple").unwrap();
    let def = vm.get_func::<(i32,), i32>("default").unwrap();
    assert_eq!(bump.call(&mut vm, (4,)).unwrap(), 5);
    assert_eq!(total.call(&mut vm, (3, 7)).unwrap(), 10);
    assert_eq!(triple.call(&mut vm, (6,)).unwrap(), 18);
    assert_eq!(def.call(&mut vm, (9,)).unwrap(), 18);
}

#[test]
fn typed_funcs_belong_to_their_vm_and_module() {
    let mut a = vm();
    let mut b = vm();
    let add = a.get_func::<(i32, i32), i32>("add").unwrap();
    assert_eq!(add.call(&mut a, (1, 2)).unwrap(), 3);
    // Another VM, even with the same module, is rejected.
    assert!(matches!(add.call(&mut b, (1, 2)), Err(Error::State(_))));
}

#[test]
fn json_modules_with_non_ascii_and_trailing_whitespace() {
    // Line-1 error after multi-byte UTF-8 reports the column in the JSON file.
    let mut vm = Vm::new();
    vm.add_source("bad1.json", r#"{"a": "师师", "b": ???}"#)
        .unwrap();
    let res = vm
        .check("main.ts", r#"import x from "./bad1.json"; x;"#, &[])
        .unwrap();
    assert!(res.diagnostics.has_errors());
    let rendered = vm.render(&res.diagnostics);
    assert!(rendered.contains("bad1.json:1:18"), "{rendered}");

    // The parser sees the wrapper's semicolon where the value is missing.
    // Report it at the end of the original JSON.
    let mut vm = Vm::new();
    vm.add_source("short.json", r#"{"师":"#).unwrap();
    let res = vm
        .check("main.ts", r#"import x from "./short.json"; x;"#, &[])
        .unwrap();
    assert!(res.diagnostics.has_errors());
    let rendered = vm.render(&res.diagnostics);
    assert!(rendered.contains("short.json:1:6"), "{rendered}");

    // The trailing ideographic space counts as one column before EOF.
    let mut vm = Vm::new();
    vm.add_source("space.json", "{\"a\":\u{3000}").unwrap();
    let res = vm
        .check("main.ts", r#"import x from "./space.json"; x;"#, &[])
        .unwrap();
    assert!(res.diagnostics.has_errors());
    let rendered = vm.render(&res.diagnostics);
    assert!(rendered.contains("space.json:1:7"), "{rendered}");
}
