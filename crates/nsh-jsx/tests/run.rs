//! Compiled JSX run against a stand-in renderer (`tests/rt.ts`, which
//! builds a tree of plain nodes), its result printed.

use std::{cell::RefCell, rc::Rc, sync::Arc};

use nsh_jsx::{Global, Mentioned, Moved, NshJsx};
use ts_lite::{Project, Transforms, Vm};

/// Runs `app` (a `.tsx` module) and returns what it logs.
fn run(app: &str) -> Result<String, String> {
    run_in(app, None)
}

/// [`run`] in an app whose directory is `app_root`.
fn run_in(app: &str, app_root: Option<&str>) -> Result<String, String> {
    run_with(
        app,
        NshJsx {
            app_root: app_root.map(str::to_owned),
            ..Default::default()
        },
    )
}

/// [`run`] with what `jsx` adds to its modules.
fn run_with(app: &str, jsx: NshJsx) -> Result<String, String> {
    let dir = env!("CARGO_MANIFEST_DIR").replace('\\', "/");
    let mut vm = Vm::new();
    vm.set_project(Project {
        paths: vec![
            ("nsh".into(), vec![format!("{dir}/tests/nsh.ts")]),
            ("nsh-rt".into(), vec![format!("{dir}/tests/rt.ts")]),
            ("nsh/base".into(), vec![format!("{dir}/tests/base.ts")]),
            ("web".into(), vec![format!("{dir}/tests/web.ts")]),
        ],
        transforms: Transforms(vec![Arc::new(NshJsx {
            runtime: "nsh-rt".into(),
            ..jsx
        })]),
        ..Default::default()
    });
    let out = Rc::new(RefCell::new(String::new()));
    let sink = out.clone();
    vm.set_console(move |_, line| {
        sink.borrow_mut().push_str(line);
        sink.borrow_mut().push('\n');
    });
    vm.load("/app/src/app.tsx", app)
        .map_err(|e| e.to_string())?;
    let s = out.borrow().clone();
    Ok(s)
}

const HEAD: &str = r#"import { View, Text, List } from "nsh";
import { dump, Node } from "nsh-rt";
"#;

fn check(body: &str, want: &str) {
    match run(&format!("{HEAD}{body}")) {
        Ok(got) => assert_eq!(got.trim_end(), want, "for:\n{body}"),
        Err(e) => panic!("{e}\nfor:\n{body}"),
    }
}

#[test]
fn host_elements_props_and_children() {
    check(
        r#"
let n = 0;
const root: Node = <View id="a" flag count={n} label={String(n)} onPress={() => n + 1}>
  <Text>hi {n}</Text>
</View>;
console.log(dump(root));
"#,
        r#"<view id="a" flag=true count=0 label=bound:"0" onPress=fn:1><text>"hi "{0}</text></view>"#,
    );
}

#[test]
fn objects_made_each_time_are_not_kept() {
    check(
        r#"
const c = { on: true };
const kept = { flex: 1 };
const all = { kept: kept };
console.log(dump(<View style={{ flex: Number(c.on) }} />));
console.log(dump(<View style={c.on ? { flex: 2 } : ({ flex: 3 })} />));
console.log(dump(<View style={all.kept} />));
"#,
        "<view style=made:{\"flex\":1}></view>\n<view style=made:{\"flex\":2}></view>\n<view style=bound:{\"flex\":1}></view>",
    );
}

#[test]
fn components_get_getters_and_children() {
    check(
        r#"
function Card(props: { title: string; n: number; children?: any }): Node {
  const out = new Node("card");
  out.props.push(props.title + ":" + props.n);
  return out;
}
const t = { s: "x" };
let k = 2;
const c: Node = <Card title={t.s} n={k}>a</Card>;
console.log(dump(c));
const v: Node = <View><Card title="y" n={1} /><Text>z</Text></View>;
console.log(dump(v));
"#,
        "<card x:2></card>\n<view><card y:1></card>template:[\"text\",null,\"z\"]</view>",
    );
}

#[test]
fn control_flow() {
    check(
        r#"
const items = ["a", "b"];
let on = true;
const v: Node = <View>
  <Each of={items}>{(item: string) => <Text>{item}</Text>}</Each>
  <If when={on} else={<Text>no</Text>}><Text>yes</Text></If>
  <If when={!on}><Text>hidden</Text></If>
</View>;
console.log(dump(v));
"#,
        // (One insert for the run of three; `undefined` shows as nothing.)
        "<view>{[[<text>{\"a\"}</text>, <text>{\"b\"}</text>], template:[\"text\",null,\"yes\"], ]}</view>",
    );
}

#[test]
fn static_subtrees_become_templates() {
    check(
        r#"
const v: Node = <View><View style={{ flex: 1 }}><Text>hi</Text></View></View>;
console.log(dump(v));
"#,
        r#"template:["view",null,["view",{"style":{"flex":1}},["text",null,"hi"]]]"#,
    );
}

/// A variable gets the node, a parameter's function is called with it.
#[test]
fn refs_are_assigned_or_called() {
    check(
        r#"
let kept!: Node;
const stop = (id: string, ref?: (n: Node) => void): Node => <View id={id} ref={ref} />;
<View id="a" ref={kept} />;
stop("b");
stop("c", (n) => console.log("got", dump(n)));
console.log("kept", dump(kept));
"#,
        "got <view id=\"c\"></view>\nkept <view id=\"a\"></view>",
    );
}

#[test]
fn local_bindings_shadow_tags() {
    check(
        r#"
function Item(props: { n: number }): Node {
  return new Node("item" + props.n);
}
function wrap(View: (props: { n: number }) => Node): Node {
  return <View n={3} />;
}
console.log(dump(wrap(Item)), dump(<Item n={1} />));
"#,
        "<item3></item3> <item1></item1>",
    );
}

#[test]
fn props_keep_the_narrowing_around_them() {
    // (`p.icon` is narrowed in the getter the prop becomes, as tsc reads
    // the source.)
    check(
        r#"
function Label(props: { name: string; size: "s" | "l" }): Node {
  const out = new Node("label");
  out.props.push(props.name + ":" + props.size);
  return out;
}
const SIZES = { small: "s", large: "l" } as const;
function Row(p: { icon?: string; size: "small" | "large" | "none" }): Node {
  return (
    <View>
      {p.icon && p.size !== "none" ? <Label name={p.icon} size={SIZES[p.size]} /> : null}
    </View>
  );
}
console.log(dump(Row({ icon: "x", size: "large" })), dump(Row({ size: "small" })));
"#,
        "<view>{fn:<label x:l></label>}</view> <view>{fn:null}</view>",
    );
}

#[test]
fn if_function_child_gets_when_type() {
    // (`entry` is `() => Entry`: `when`'s value without `null`.)
    check(
        r#"
interface Entry { emoji: string }
function Preview(p: { entry: Entry | null }): any {
  return <If when={p.entry} else={"none"}>{(entry) => entry().emoji}</If>;
}
console.log(Preview({ entry: { emoji: "x" } }), Preview({ entry: null }));
"#,
        "x none",
    );
}

#[test]
fn elements_in_braces_are_expressions() {
    check(
        r#"
const plain: Node = <View><View id={String(1)} /></View>;
const braces: Node = <View>{<View id={String(1)} />}</View>;
console.log(dump(plain), dump(braces));
let made = 0;
function Slot(p: { icon: any; again: any }): Node {
  const out = new Node("slot");
  out.kids.push(p.icon, p.icon);
  return out;
}
function Icon(p: { n: number }): Node { made++; return new Node("icon"); }
const slot: Node = <Slot icon=<Icon n={1} /> again={<Icon n={2} />} />;
console.log(dump(slot), made);
const flow: any = <If when={false} else={<Icon n={3} />}>x</If>;
console.log(dump(flow), made);
"#,
        "<view><view id=bound:\"1\"></view></view> <view>{fn:<view id=bound:\"1\"></view>}</view>\n\
         <slot><icon></icon><icon></icon></slot> 2\n\
         <icon></icon> 3",
    );
}

#[test]
fn import_meta_url_is_the_modules() {
    let app = "const here = import.meta.url;\nconsole.log(here, typeof import.meta);";
    assert_eq!(run(app).unwrap(), "file:///app/src/app.tsx object\n");
    assert_eq!(
        run_in(app, Some("/app/")).unwrap(),
        "app:/src/app.tsx object\n"
    );
    assert_eq!(
        run_in(app, Some("/other")).unwrap(),
        "file:///app/src/app.tsx object\n"
    );
}

/// Modules get the imports of the globals they use, unless they declare
/// them; of what they mention; and exports from where they are.
#[test]
fn imports_are_added() {
    let jsx = || NshJsx {
        app_root: Some("/app".into()),
        globals: vec![
            Global::named("Blob", "web"),
            Global {
                name: "started".into(),
                module: "web".into(),
                export: "ready".into(),
            },
        ],
        mentions: vec![Mentioned {
            texts: vec!["nativeModule".into(), "web".into()],
            module: "web".into(),
        }],
        moved: vec![Moved {
            module: "nsh/base".into(),
            names: vec!["Blob".into()],
            to: "web".into(),
        }],
        ..Default::default()
    };
    let run = |app: &str| run_with(app, jsx()).unwrap();
    let web = "web runs\n";
    assert_eq!(
        run("const b: Blob = new Blob(3);\nconsole.log(b.size, started, new globalThis.Blob(1).size);"),
        format!("{web}3 true 1\n")
    );
    assert_eq!(
        run("class Blob { size = 7; }\nconst started = 1;\nconsole.log(new Blob().size, started);"),
        "7 1\n"
    );
    // (`nativeModule` and `web`.)
    assert_eq!(
        run("console.log(\"nativeModule\", \"web\");"),
        format!("{web}nativeModule web\n")
    );
    assert_eq!(run("console.log(\"nativeModule\");"), "nativeModule\n");
    assert_eq!(
        run("import { Blob as B } from \"nsh/base\";\nconsole.log(new B(2).size);"),
        format!("{web}2\n")
    );
    // (What declares the globals' types for modules outside of the app.)
    let types = nsh_jsx::type_imports(&jsx().globals, "let b: Blob;");
    assert_eq!(types, "import type { Blob as Blob } from \"web\";\n");
}

fn error(body: &str) -> String {
    run(&format!("{HEAD}{body}")).unwrap_err()
}

#[test]
fn reports_what_is_wrong() {
    let e = error("const v = <view />;");
    assert!(
        e.contains("lowercase tag <view>") && e.contains("write <View>"),
        "{e}"
    );
    let e = error("const v = <Missing />;");
    assert!(e.contains("<Missing> names nothing in scope"), "{e}");
    let e = error("const v = <View>hello</View>;");
    assert!(e.contains("text in <View> is not shown"), "{e}");
    let e = error("const v = <Each of={[1]} />;");
    assert!(e.contains("<Each> takes one child"), "{e}");
}

#[test]
fn errors_in_attribute_types_point_at_the_attribute() {
    // (The checks of the props' types are generated code: their errors
    // point into the element, so a `typeof` of a constant naming the
    // function is not left unknown and the error is not lost.)
    let e = error(
        r#"import { Input } from "nsh/base";
function Find() {
  const q = () => "x";
  return <Input testID={q()} missing={q()} />;
}
const TABS = [{ value: "x", body: Find }] as const;
type Tab = (typeof TABS)[number]["value"];
function demo(): string {
  let t: Tab = "x";
  return t;
}
console.log(demo());
"#,
    );
    assert!(e.contains("no property `missing`"), "{e}");
    assert!(e.contains("app.tsx:6:"), "{e}");
    assert!(!e.contains("not known yet"), "{e}");
}
