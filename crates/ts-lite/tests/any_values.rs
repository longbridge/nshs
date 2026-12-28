//! Tests of values of type `any` that host functions make, look into and
//! call (`AnyValue`).

use ts_lite::{AnyValue, HostCx, HostError, HostModule, Root, ValueView, Vm, VmConfig};

fn configs() -> Vec<VmConfig> {
    vec![
        VmConfig {
            jit: false,
            ..VmConfig::default()
        },
        VmConfig::default(),
        VmConfig {
            gc_stress: true,
            ..VmConfig::default()
        },
    ]
}

fn show(cx: &mut HostCx, v: AnyValue) -> String {
    if let Some(bytes) = v.read(cx).bytes() {
        return format!("bytes {bytes:?}");
    }
    if let Some(ms) = v.read(cx).date() {
        return format!("date {ms}");
    }
    if v.read(cx).is_function() {
        return "function".into();
    }
    let class = v.read(cx).class_name().map(str::to_owned);
    match v.read(cx).view() {
        ValueView::Undefined => "undefined".into(),
        ValueView::Null => "null".into(),
        ValueView::Bool(b) => b.to_string(),
        ValueView::Number(n) => n.to_string(),
        ValueView::Str(s) => format!("{s:?}"),
        ValueView::Array => {
            let n = v.read(cx).len();
            let items: Vec<String> = (0..n)
                .map(|i| {
                    let item = v.item(cx, i);
                    show(cx, item)
                })
                .collect();
            format!("[{}]", items.join(", "))
        }
        ValueView::Object => {
            let mut out = Vec::new();
            for key in v.keys(cx) {
                let data = v.field(cx, &key).is_some();
                let value = match v.get(cx, &key) {
                    Ok(value) => show(cx, value),
                    Err(e) => {
                        let m = e.get(cx, "message").unwrap_or(AnyValue::UNDEFINED);
                        format!("threw {}", show(cx, m))
                    }
                };
                let get = if data { "" } else { "get " };
                out.push(format!("{get}{key}: {value}"));
            }
            let class = class.filter(|c| !c.contains('#') && !c.contains('{'));
            format!("{}{{{}}}", class.unwrap_or_default(), out.join(", "))
        }
        ValueView::Other => "other".into(),
    }
}

fn module() -> HostModule {
    HostModule::new("host:any")
        .func("show", |cx: &mut HostCx, v: AnyValue| {
            let _v = Root::new(cx, &v);
            show(cx, v)
        })
        .func("make", |cx: &mut HostCx| {
            let list = [
                AnyValue::number(cx, 1.5),
                AnyValue::bool(cx, true),
                AnyValue::string(cx, "é"),
                AnyValue::NULL,
                AnyValue::UNDEFINED,
            ];
            let list = AnyValue::array(cx, &list);
            let bytes = AnyValue::from(cx, vec![1u8, 2, 3]);
            AnyValue::object(cx, &[("list", list), ("bytes", bytes)])
        })
        // What `f` throws, or its result.
        .func(
            "attempt",
            |cx: &mut HostCx, f: AnyValue, args: AnyValue| -> AnyValue {
                let n = args.read(cx).len();
                let args: Vec<AnyValue> = (0..n).map(|i| args.item(cx, i)).collect();
                let _roots: Vec<_> = args.iter().map(|a| Root::new(cx, a)).collect();
                match f.call(cx, &args) {
                    Ok(v) => v,
                    Err(e) => {
                        let _e = Root::new(cx, &e);
                        let key = AnyValue::string(cx, "seen");
                        e.set(cx, "note", key).expect("set");
                        e
                    }
                }
            },
        )
        // Calls `f`, throwing what it throws.
        .func(
            "pass",
            |cx: &mut HostCx, f: AnyValue| -> Result<AnyValue, HostError> {
                f.call(cx, &[]).map_err(|e| HostError::thrown(cx, &e))
            },
        )
        .func("same", |_: &mut HostCx, a: AnyValue, b: AnyValue| a.is(&b))
}

const SRC: &str = r#"
import { show, make, attempt, pass, same } from "host:any";

class Point {
  constructor(public x: number, public label?: string) {}
  get double(): number { return this.x * 2; }
}

class Failed extends Error {
  code = 7;
}

export function run(): string {
  const out: string[] = [];
  out.push(show({ a: 1, b: "x", c: [true, null, undefined], get d() { return this.a + 1; } }));
  out.push(show(new Uint8Array([1, 2, 300])), show(new Uint8Array([1, 2, 3]).subarray(1)));
  out.push(show(new Uint8Array([1, 2]).buffer), show(new Date(5)), show(() => 1), show(Point));
  out.push(show(new Point(3)), show([1, 2]), show(["a"]), show(new Map([["k", 1]]) === undefined));
  const bad: any = { get e(): number { throw new Failed("no"); } };
  out.push(show(bad));
  const made: any = make();
  const bytes: any = made.bytes;
  out.push(JSON.stringify(made.list), String(bytes.length), String(made.list[4] === undefined));
  const sum = (a: number, b: string): string => b + a;
  out.push(attempt(sum, [1, "n"]));
  const e: any = attempt((): void => { throw new Failed("bad"); }, []);
  out.push(e.message, String(e.code), e.note, String(e instanceof Failed));
  const wrong: any = attempt(sum, ["x", 1]);
  out.push(String(wrong instanceof TypeError));
  const kept = new Failed("kept");
  for (let i = 0; i < 3; i++) {
    try {
      pass((): any => pass((): void => { throw kept; }));
    } catch (e) {
      out.push(String(e === kept), String(e instanceof Failed && e.code === 7));
    }
  }
  const p = new Point(1);
  out.push(String(same(p, p)), String(same(p, new Point(1))));
  return out.join("\n");
}
"#;

#[test]
fn values_cross_both_ways() {
    let want = [
        r#"{a: 1, b: "x", c: [true, null, undefined], get d: 2}"#,
        "bytes [1, 2, 44]",
        "bytes [2, 3]",
        "bytes [1, 2]",
        "date 5",
        "function",
        "function",
        "Point{x: 3, label: undefined}",
        "[1, 2]",
        r#"["a"]"#,
        "false",
        r#"{get e: threw "no"}"#,
        r#"[1.5,true,"é",null,null]"#,
        "3",
        "true",
        "n1",
        "bad",
        "7",
        "seen",
        "true",
        "true",
        "true",
        "true",
        "true",
        "true",
        "true",
        "true",
        "true",
        "false",
    ];
    for config in configs() {
        let mut vm = Vm::with_config(config);
        vm.register_module(module()).unwrap();
        vm.load("any.ts", SRC).unwrap_or_else(|e| panic!("{e}"));
        let run = vm.get_func::<(), String>("run").unwrap();
        let got = run.call(&mut vm, ()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(got.lines().collect::<Vec<_>>(), want);
    }
}

/// A function kept in a [`Root`] is called from outside the VM with values
/// made there, and, through the current context, from code without one.
#[test]
fn functions_are_called_from_outside() {
    #[derive(Default)]
    struct Kept(Option<Root<AnyValue>>);
    let module = || {
        HostModule::new("host:keep")
            .func("keep", |cx: &mut HostCx, f: AnyValue| {
                let root = Root::new(cx, &f);
                cx.data::<Kept>().expect("kept").0 = Some(root);
            })
            // Calls the kept function through the current context.
            .func("again", |cx: &mut HostCx, n: f64| -> f64 {
                assert!(HostCx::current(|_| ()).is_none());
                let f = cx.data::<Kept>().unwrap().0.as_ref().unwrap().get();
                cx.as_current(|| {
                    HostCx::current(|cx| {
                        assert!(HostCx::current(|_| ()).is_none());
                        let arg = AnyValue::number(cx, n);
                        let out = f.call(cx, &[arg]).unwrap();
                        match out.read(cx).view() {
                            ValueView::Number(n) => n,
                            other => panic!("{other:?}"),
                        }
                    })
                    .expect("a current context")
                })
            })
    };
    let src = r#"
import { keep, again } from "host:keep";
let calls = 0;
keep((n: number): number => {
  calls++;
  if (n < 0) throw new RangeError("negative");
  const text: string[] = [];
  for (let i = 0; i < 100; i++) text.push("x" + i);
  return n === 0 ? text.length : again(n - 1) + 1;
});
export function count(): number { return calls; }
"#;
    for config in configs() {
        let mut vm = Vm::with_config(config);
        vm.set_data(Kept::default());
        vm.register_module(module()).unwrap();
        vm.load("keep.ts", src).unwrap_or_else(|e| panic!("{e}"));
        let call = |vm: &mut Vm, n: f64| {
            vm.enter(|cx| {
                let f = cx.data::<Kept>().unwrap().0.as_ref().unwrap().get();
                let arg = AnyValue::number(cx, n);
                match f.call(cx, &[arg]) {
                    Ok(v) => show(cx, v),
                    Err(e) => {
                        let m = e.get(cx, "message").unwrap();
                        let class = e.read(cx).class_name().unwrap().to_owned();
                        format!("{class}: {}", show(cx, m))
                    }
                }
            })
            .unwrap()
        };
        assert_eq!(call(&mut vm, 0.0), "100");
        assert_eq!(call(&mut vm, 3.0), "103");
        assert_eq!(call(&mut vm, -1.0), "RangeError: \"negative\"");
        let count = vm.get_func::<(), f64>("count").unwrap();
        assert_eq!(count.call(&mut vm, ()).unwrap(), 6.0);
    }
}
