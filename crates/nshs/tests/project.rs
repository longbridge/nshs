//! Project loading: tsconfig `paths` mapping, global declaration files and
//! `/// <reference path>` directives (design doc 11.16 stage 2).

use nshs::{diagnostics::SourceMap, driver::Project};

/// A fresh directory with the given files; returns its path (with `/`).
fn tree(name: &str, files: &[(&str, &str)]) -> String {
    let dir = std::env::temp_dir().join(format!("nshs-project-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    dir.to_string_lossy().replace('\\', "/")
}

fn check(dir: &str, main: &str, project: &Project) -> Vec<String> {
    let path = format!("{dir}/main.ts");
    let mut sources = SourceMap::new();
    let file = sources.add(path, main.to_owned());
    let diags =
        nshs::driver::check_project(&mut sources, file, &nshs::driver::builtin_hosts(), project);
    diags.iter().map(|d| d.message.clone()).collect()
}

#[test]
fn paths_map_bare_modules() {
    let dir = tree(
        "paths",
        &[
            (
                "lib/core/index.ts",
                "export function one(): number { return 1; }",
            ),
            ("lib/extra.tsx", "export const two: number = 2;"),
        ],
    );
    let project = Project {
        paths: vec![
            ("core".into(), vec![format!("{dir}/lib/core")]),
            ("core/*".into(), vec![format!("{dir}/lib/*")]),
        ],
        global_files: vec![],
        ..Default::default()
    };
    let main = r#"
import { one } from "core";
import { two } from "core/extra";
const n: number = one() + two;
"#;
    assert_eq!(check(&dir, main, &project), Vec::<String>::new());
    let errs = check(&dir, r#"import { one } from "nope";"#, &project);
    assert_eq!(errs.len(), 1, "{errs:?}");
}

#[test]
fn global_files_and_references() {
    let dir = tree(
        "globals",
        &[
            (
                "types/a.ts",
                "/// <reference path=\"./b.ts\" />\nfunction fromA(): number { return fromB() + 1; }",
            ),
            ("types/b.ts", "function fromB(): number { return 1; }"),
        ],
    );
    let project = Project {
        paths: vec![],
        global_files: vec![format!("{dir}/types/a.ts")],
        ..Default::default()
    };
    let main = "const n: number = fromA() + fromB();";
    assert_eq!(check(&dir, main, &project), Vec::<String>::new());
    let missing = Project {
        paths: vec![],
        global_files: vec![format!("{dir}/types/missing.ts")],
        ..Default::default()
    };
    assert_eq!(check(&dir, "const n = 1;", &missing).len(), 1);
}

#[test]
fn ambient_declarations() {
    let decls = r#"
declare function hello(name: string): string;
declare function over(a: number): number;
declare function over(a: string): string;
declare const VERSION: string;
declare class Widget {
  constructor(id: number);
  constructor(name: string);
  readonly id: number;
  get label(): string;
  set label(v: string);
  render(): void;
  static create(): Widget;
}
declare namespace util {
  function twice(n: number): number;
  const pi: number;
}
declare module "*.png" {
  const src: string;
  export default src;
}
declare module "lib" {
  export function add(a: number, b: number): number;
  export interface Point { x: number; y: number }
}
interface Loose { id: number; [key: string]: unknown }
declare const loose: Loose;
declare function untyped(x: any, ...rest: any[]): any;
declare class Phase {
  static readonly NONE: 0;
  static level: number;
  readonly NONE: 0;
}
interface Tagged extends Phase {
  tag: string;
}
declare const tagged: Tagged;
declare class Failure extends Error {
  constructor(message?: string);
  readonly name: string;
  readonly code: number;
}
"#;
    let dir = tree(
        "ambient",
        &[
            ("types/g.d.ts", decls),
            ("types/m.d.ts", "export declare function m(): number;"),
        ],
    );
    let project = Project {
        paths: vec![("m".into(), vec![format!("{dir}/types/m.d.ts")])],
        global_files: vec![format!("{dir}/types/g.d.ts")],
        ..Default::default()
    };
    let main = r#"
import logo from "./logo.png";
import { add, type Point } from "lib";
import { m } from "m";
const s: string = hello("x");
const n: number = over(1) + m();
const t: string = over("a");
const w: Widget = Widget.create();
const l: string = w.label;
const v: string = VERSION;
const k: number = util.twice(2) + util.pi;
const p: Point = { x: add(1, 2), y: 0 };
const img: string = logo;
const id: number = loose.id;
const u: unknown = untyped(1, "a", [2]);
const none: 0 = Phase.NONE;
Phase.level = 2;
const f: Error = new Failure("x");
const code: number = new Failure().code + new Phase().NONE;
const tag: string = tagged.tag;
const tagNone: 0 = tagged.NONE;
"#;
    assert_eq!(check(&dir, main, &project), Vec::<String>::new());
    let errs = check(
        &dir,
        "const a: number = hello(\"x\");\nconst w = new Widget(1);\nw.id = 2;",
        &project,
    );
    assert_eq!(errs.len(), 2, "{errs:?}");
}

#[test]
fn class_interface_merging() {
    let decls = r#"
interface PathMethods {
  moveTo(x: number, y: number): void;
}
interface Path extends PathMethods {
  closePath(): void;
}
export declare class Context {
  #private;
  readonly width: number;
}
export interface Context extends Path {
  lineWidth: number;
  arc(x: number, y: number, r: number): void;
  arc(x: number, y: number, r: number, ccw: boolean): void;
}
"#;
    let dir = tree("class_iface", &[("types/c.d.ts", decls)]);
    let project = Project {
        paths: vec![("c".into(), vec![format!("{dir}/types/c.d.ts")])],
        ..Default::default()
    };
    let main = r#"
import type { Context } from "c";
function draw(cx: Context): number {
  cx.moveTo(0, 0);
  cx.arc(1, 2, 3);
  cx.arc(1, 2, 3, true);
  cx.closePath();
  cx.lineWidth = 2;
  return cx.width + cx.lineWidth;
}
"#;
    assert_eq!(check(&dir, main, &project), Vec::<String>::new());
    let errs = check(
        &dir,
        "import type { Context } from \"c\";
function f(cx: Context): void { cx.moveTo(\"a\", 0); cx.lineTo(1, 2); }",
        &project,
    );
    assert_eq!(errs.len(), 2, "{errs:?}");
}

#[test]
fn typeof_imports() {
    // `typeof import("m").x` naming a declaration that comes later, a
    // property of an `export =` value, and a variable merged with a
    // namespace of types.
    let decls = r#"
declare module "buffer" {
  export { atob } from "@x/plain";
  const d: {
    atob: typeof import("buffer").atob;
    base: typeof import("@x/path").basename;
  };
  export default d;
}
declare module "@x/plain" {
  function atob(s: string): string;
  export { atob };
}
declare module "@x/path" {
  namespace path {
    interface PlatformPath {
      basename(p: string): string;
      sep: string;
    }
  }
  const path: path.PlatformPath;
  export = path;
}
declare module "pathx" {
  export type { PlatformPath } from "@x/path";
}
declare module "bytes" {
  export { Bytes } from "@x/bytes";
  const d: { Bytes: typeof import("bytes").Bytes };
  export default d;
}
declare module "@x/bytes" {
  interface Bytes { size: number }
  interface BytesConstructor { alloc(n: number): Bytes }
  var Bytes: BytesConstructor;
  export { Bytes };
}
"#;
    let dir = tree("typeof_imports", &[("types/g.d.ts", decls)]);
    let project = Project {
        global_files: vec![format!("{dir}/types/g.d.ts")],
        ..Default::default()
    };
    let main = r#"
import d from "buffer";
import path from "@x/path";
const s: string = d.atob("x") + d.base("y") + path.sep;
import bytes, { Bytes } from "bytes";
const b: Bytes = bytes.Bytes.alloc(1);
const n: number = Bytes.alloc(2).size + b.size;
import type { PlatformPath } from "pathx";
const pp: PlatformPath = path;
"#;
    assert_eq!(check(&dir, main, &project), Vec::<String>::new());
}

#[test]
fn import_types() {
    let dir = tree(
        "import-types",
        &[
            (
                "types/a.ts",
                "export interface Point { x: number; y: number }\n\
                 export namespace Shapes { export interface Circle { r: number } }\n\
                 export function area(r: number): number { return r * r * 3; }\n\
                 export interface Box<T> { v: T }",
            ),
            (
                "types/g.d.ts",
                "declare const origin: import(\"./a\").Point;\n\
                 declare namespace J { type Elem = import(\"./a\").Shapes.Circle; }\n\
                 declare module \"lib2\" {\n\
                   export const f: typeof import(\"./a\").area;\n\
                   export const b: import(\"./a\").Box<string>;\n\
                 }",
            ),
        ],
    );
    let project = Project {
        paths: vec![],
        global_files: vec![format!("{dir}/types/g.d.ts")],
        ..Default::default()
    };
    let main = r#"
import { f, b } from "lib2";
const p: import("./types/a").Point = { x: origin.x, y: 1 };
const c: J.Elem = { r: 2 };
const n: number = f(2);
const s: string = b.v;
"#;
    assert_eq!(check(&dir, main, &project), Vec::<String>::new());
    let errs = check(&dir, "const s: string = origin.x;", &project);
    assert_eq!(errs.len(), 1, "{errs:?}");
}

#[test]
fn reexports_in_import_types() {
    let decls = r#"
declare module "inner" {
  function createHash(a: string): number;
  interface Opts { x: number }
}
declare module "outer" {
  export { createHash } from "inner";
  export type * from "inner";
}
declare const h: typeof import("outer").createHash;
"#;
    let dir = tree("reexports", &[("types/g.d.ts", decls)]);
    let project = Project {
        paths: vec![],
        global_files: vec![format!("{dir}/types/g.d.ts")],
        ..Default::default()
    };
    let main = r#"
import { createHash, type Opts } from "outer";
const n: number = createHash("x") + h("y");
const o: Opts = { x: 1 };
"#;
    assert_eq!(check(&dir, main, &project), Vec::<String>::new());
}

#[test]
fn skip_lib_check() {
    let dir = tree(
        "skip_lib_check",
        &[(
            "types/g.d.ts",
            "declare const broken: Missing;\ndeclare const fine: number;\n",
        )],
    );
    let mut project = Project {
        global_files: vec![format!("{dir}/types/g.d.ts")],
        ..Default::default()
    };
    let main = "const n: number = fine;\n";
    assert_eq!(check(&dir, main, &project).len(), 1);
    project.skip_lib_check = true;
    assert_eq!(check(&dir, main, &project), Vec::<String>::new());
    // Errors in the program itself are still reported.
    assert_eq!(check(&dir, "const s: string = fine;\n", &project).len(), 1);
}

#[test]
fn typeof_imported_function_in_signatures() {
    let dir = tree(
        "typeof_imported_fn",
        &[(
            "types/t.d.ts",
            "export declare function open(entry: string): Promise<number>;\n",
        )],
    );
    let project = Project {
        paths: vec![("t".into(), vec![format!("{dir}/types/t.d.ts")])],
        ..Default::default()
    };
    // `App` is resolved while functions are declared, before imported
    // functions are otherwise linked.
    let main = r#"
import { open } from "t";
type App = Awaited<ReturnType<typeof open>>;
function twice(app: App): number {
  return app * 2;
}
"#;
    assert_eq!(check(&dir, main, &project), Vec::<String>::new());
}

#[test]
fn imports_hide_globals() {
    let dir = tree(
        "imports_hide_globals",
        &[
            ("types/g.d.ts", "declare var proc: { pid: number };\n"),
            (
                "types/proc.d.ts",
                "declare const p: { run(cmd: string): string };\nexport default p;\n",
            ),
        ],
    );
    let project = Project {
        paths: vec![("proc".into(), vec![format!("{dir}/types/proc.d.ts")])],
        global_files: vec![format!("{dir}/types/g.d.ts")],
        ..Default::default()
    };
    let main = "import proc from \"proc\";\nconst out: string = proc.run(\"ls\");\n";
    assert_eq!(check(&dir, main, &project), Vec::<String>::new());
}

#[test]
fn directory_imports() {
    let dir = tree(
        "directory_imports",
        &[("index.ts", "export const answer: number = 42;\n")],
    );
    std::fs::create_dir_all(format!("{dir}/sub")).unwrap();
    let main = "import { answer } from \"..\";\nimport { answer as again } from \"../\";\nconst n: number = answer + again;\n";
    let sub = format!("{dir}/sub");
    assert_eq!(check(&sub, main, &Project::default()), Vec::<String>::new());
}

#[test]
fn module_declarations_hide_globals() {
    let dir = tree(
        "module_hides_globals",
        &[(
            "types/g.d.ts",
            "declare class Thing {\n  constructor(s: string);\n}\n",
        )],
    );
    let project = Project {
        global_files: vec![format!("{dir}/types/g.d.ts")],
        ..Default::default()
    };
    let main = "export {};\nconst Thing = \"https://example.com\";\nconst t: string = Thing;\n";
    assert_eq!(check(&dir, main, &project), Vec::<String>::new());
}

/// A signature naming `typeof f` of a function without a declared result
/// whose body uses imports and module variables: resolved once they are
/// known.
#[test]
fn typeof_inferred_function_in_signature() {
    let dir = tree(
        "typeof_inferred_sig",
        &[(
            "lib.ts",
            "export class App { texts(): string[] { return [\"a\", \"bb\"]; } }\nexport async function open(path: string): Promise<App> { return new App(); }\n",
        )],
    );
    let main = "import { open } from \"./lib\";\nconst ITEM = \"item\";\nasync function openDemo(desktop = false) {\n  const app = await open(desktop ? ITEM : \"x\");\n  return app;\n}\nasync function count(app: Awaited<ReturnType<typeof openDemo>>) {\n  return app.texts().filter((t) => t.length > 1).length;\n}\nopenDemo().then(async (a) => console.log(await count(a)));\n";
    assert_eq!(check(&dir, main, &Project::default()), Vec::<String>::new());
}

/// The type of what a function of a later module returns, named by several
/// signatures of functions before it, in an alias and in an interface.
#[test]
fn return_types_of_later_modules() {
    let dir = tree(
        "return-types",
        &[
            (
                "view.ts",
                "import type { Model } from \"./model\";\n\
                 export interface Props { model: Model; scale: number }\n\
                 export function twice(model: Model, more: Props & { bold?: boolean }): number {\n\
                   return model.value() + more.model.value();\n\
                 }\n\
                 export function total(props: Props): number {\n\
                   const list = props.model.list();\n\
                   return list[0].n * props.scale + twice(props.model, { ...props, bold: true });\n\
                 }\n",
            ),
            (
                "model.ts",
                "export type Model = ReturnType<typeof make>;\n\
                 export function make(n: number) {\n\
                   return { value: () => n, list: () => [{ n }] };\n\
                 }\n",
            ),
        ],
    );
    let main = r#"
import { total } from "./view";
import { make } from "./model";
console.log(total({ model: make(3), scale: 2 }));
"#;
    let none = Vec::<String>::new();
    assert_eq!(check(&dir, main, &Project::default()), none);
}

/// A machine with a module `native:log` whose `line` keeps what it is given.
fn logging() -> (nshs::Vm, std::rc::Rc<std::cell::RefCell<Vec<String>>>) {
    let lines = std::rc::Rc::<std::cell::RefCell<Vec<String>>>::default();
    let sink = lines.clone();
    let mut vm = nshs::Vm::new();
    let module = nshs::HostModule::new("native:log");
    vm.register_module(module.func("line", move |s: String| sink.borrow_mut().push(s)))
        .unwrap();
    (vm, lines)
}

/// A global file's code runs before that of the modules that use what it
/// declares, and after that of those it imports.
#[test]
fn a_global_file_runs_before_the_modules() {
    let (mut vm, lines) = logging();
    let globals = r#"
import { line } from "native:log";
import { mark } from "before";
type Log = (...args: unknown[]) => void;
const console: { log: Log } = {
  log: (...args) => line(`${mark} ${args.join(" ")}`),
};
"#;
    for (name, text) in [
        ("globals", globals),
        ("before", "export const mark: string = \">\";"),
        ("used", "console.log(\"used\"); export const x = 1;"),
    ] {
        vm.register_ts_module(name, text).unwrap();
    }
    vm.set_project(Project {
        global_files: vec!["globals".into()],
        ..Default::default()
    });
    let main = r#"
import { x } from "used";
console.log("main", x);
const log = console.log;
console.log = (...args) => log("replaced", ...args);
console.log(1);
"#;
    vm.load("main.ts", main).unwrap();
    assert_eq!(*lines.borrow(), ["> used", "> main 1", "> replaced 1"]);
}

/// A global file the host registers is library code, as its modules: what
/// its classes keep, and the properties of web interfaces, are none that
/// JavaScript lists.
#[test]
fn what_the_classes_of_the_host_keep_is_not_listed() {
    let (mut vm, lines) = logging();
    let globals = r#"
class Event {
  readonly timeStamp = 1;
  __type: string;
  constructor(type: string) { this.__type = type; }
  get type(): string { return this.__type; }
  get [Symbol.toStringTag](): string { return "Event"; }
}
class Options {
  __kept = 1;
  shown = 2;
}
"#;
    vm.register_ts_module("globals", globals).unwrap();
    vm.set_project(Project {
        global_files: vec!["globals".into()],
        ..Default::default()
    });
    let main = r#"
import { line } from "native:log";
const e = new Event("x");
class Own extends Event { more = 3; }
const o: any = e;
line(JSON.stringify([
  Object.keys(e), e, { ...e }, "timeStamp" in e, o.timeStamp, e.type, String(e),
  new Own("y"), new Options(),
]));
"#;
    vm.load("main.ts", main).unwrap();
    assert_eq!(
        *lines.borrow(),
        [r#"[[],{},{},true,1,"x","[object Event]",{"more":3},{"shown":2}]"#]
    );
}

/// A module of the program adds to the interfaces of a module of the host
/// (`declare module "…"`), with types of its own too.
#[test]
fn a_module_adds_to_the_interfaces_of_a_host_module() {
    let (mut vm, lines) = logging();
    let i18n = r#"
export interface Translations {}
export interface Options { locale?: string }
export function t(key: keyof Translations extends never ? string : keyof Translations, options?: Options): string {
  return `${key} ${JSON.stringify(options)}`;
}
"#;
    vm.register_ts_module("app/i18n", i18n).unwrap();
    let main = r#"
import { line } from "native:log";
import { t, type Options } from "app/i18n";
interface Extra { n: number }
declare module "app/i18n" {
  interface Translations {
    "bar.save": Record<never, never>;
    "bar.at": { time: string | number };
  }
  interface Options { extra?: Extra }
}
const given: Options = { locale: "en", extra: { n: 2 } };
line(t("bar.save") + "; " + t("bar.at", given) + "; " + given.extra!.n);
"#;
    vm.load("main.ts", main).unwrap();
    assert_eq!(
        *lines.borrow(),
        [r#"bar.save undefined; bar.at {"locale":"en","extra":{"n":2}}; 2"#]
    );
}

/// The functions of a global file the host registers convert an `any`, as
/// those of its web modules do.
#[test]
fn a_global_file_of_the_host_converts_an_any() {
    let (mut vm, lines) = logging();
    let globals = r#"
class Tag {
  private kept: string;
  constructor(name: string, readonly size: number = 0) { this.kept = typeof name + name; }
  get name(): string { return this.kept; }
  set name(to: string) { this.kept = typeof to + to; }
  join(names: string[]): string { return names.map((n) => typeof n + n).join(); }
}
function label(of: string): string { return typeof of + of; }
"#;
    vm.register_ts_module("globals", globals).unwrap();
    vm.set_project(Project {
        global_files: vec!["globals".into()],
        ..Default::default()
    });
    let main = r#"
import { line } from "native:log";
const o: any = JSON.parse('{"n":3,"names":["x",1]}');
const tag = new Tag(o.n, "5" as any);
line(`${tag.name} ${typeof tag.size} ${tag.join(o.names)} ${label(o.n)}`);
tag.name = o.n;
line(tag.name);
"#;
    vm.load("main.ts", main).unwrap();
    assert_eq!(
        *lines.borrow(),
        ["string3 number stringx,string1 string3", "string3"]
    );
}

/// The functions of a module of the host throw for an `any` of another type
/// than they take, as its own code in Rust does.
#[test]
fn a_module_of_the_host_checks_an_any() {
    let (mut vm, lines) = logging();
    let host = r#"
export interface Options { tag?: string; size?: number }
export class Item {
  constructor(private kept: string) {}
  get name(): string { return this.kept; }
  set name(to: string) { this.kept = to; }
  rename(to: string): string { return to; }
  static of(names: string[]): string { return names.join(); }
}
export function call(name: string, options: Options = {}): string { return name + ((options.size ?? 0) + 1); }
"#;
    vm.register_ts_module("host", host).unwrap();
    let main = r#"
import { line } from "native:log";
import { call, Item } from "host";
const o: any = JSON.parse('{"n":3,"s":"x","names":["x",1],"options":{"size":"5"}}');
const attempt = (f: () => unknown): void => {
  try {
    line(String(f()));
  } catch (e) {
    line(String(e));
  }
};
attempt(() => call(o.s, { size: o.n }));
attempt(() => call(o.n));
attempt(() => call("a", { size: o.s }));
attempt(() => call("a", o.options));
attempt(() => new Item(o.n));
const item = new Item("a");
attempt(() => { item.name = o.n; });
attempt(() => item.rename(o.n));
attempt(() => Item.of(o.names));
"#;
    vm.load("main.ts", main).unwrap();
    let lines = lines.borrow();
    assert_eq!(lines[0], "x4");
    assert_eq!(lines.len(), 8, "{lines:?}");
    assert!(
        lines[1..].iter().all(|l| l.starts_with("TypeError: ")),
        "{lines:?}"
    );
}

/// The functions of a module the host says is the web's convert an `any`
/// given for a text, a number or a condition, as those of the language do; a
/// function of the program does not.
#[test]
fn a_web_module_of_the_host_converts_an_any() {
    let (mut vm, lines) = logging();
    let web = r#"
export type Init = Bag | Record<string, string> | Iterable<[string, string]>;
export interface Options { tag?: string; size?: number; on?: boolean }
export interface Named { rename(to: string, times?: number): string }

const kind = (x: unknown): string => typeof x;

export class Bag {
  items: [string, string][] = [];
  title: string = "";
  constructor(init?: Init, name: string = "none") {
    this.title = name;
    if (init === undefined) return;
    if (init instanceof Bag) {
      this.items = init.items;
    } else if (Symbol.iterator in init) {
      for (const [k, v] of init as Iterable<[string, string]>) this.items.push([k, v]);
    } else {
      const record = init as Record<string, string>;
      for (const k of Object.keys(record)) this.items.push([k, record[k]]);
    }
  }
  put(name: string, value: string | null, last?: string): string {
    return `${kind(name)} ${kind(value)} ${kind(last)}`;
  }
  scale(by: number, on: boolean): string {
    return `${kind(by)} ${by} ${on}`;
  }
  get label(): string { return this.title; }
  set label(to: string) { this.title = `${kind(to)} ${to}`; }
  rename(to: string, times?: number): string {
    return `${kind(to)} ${kind(times)}`;
  }
  static of(names: string[]): string { return names.map((n) => kind(n) + n).join(); }
  keep<T>(value: T, name: string): string { return `${kind(value)} ${kind(name)}`; }
}
export function send(to: string, options: Options = {}): string {
  return `${kind(to)} ${kind(options.tag)} ${kind(options.size)}`;
}
export function open(path: string): string;
export function open(path: string, body: string | Bag): string;
export function open(path: string, body?: string | Bag): string {
  return `${kind(path)} ${body instanceof Bag ? "bag" : kind(body)}`;
}
export function named(): Named { return new Bag(undefined, "bag"); }
export function values(...texts: string[]): string { return texts.map(kind).join(); }
export function each(f: (name: string) => string, name: string): string { return f(name); }
"#;
    vm.register_ts_module("web", web).unwrap();
    vm.set_project(Project {
        web_modules: vec!["web".into()],
        ..Default::default()
    });
    let main = r#"
import { line } from "native:log";
import { Bag, each, named, open, send, values } from "web";
const o: any = JSON.parse(
  '{"n":3,"on":true,"z":null,"pairs":[["a",1],[2,"b"]],"record":{"a":1,"b":null},"names":["x",1]}',
);
const bag = (init: any): string => {
  const items = new Bag(init).items;
  return items.map(([k, v]) => `${typeof k} ${k} ${typeof v} ${v}`).join("|");
};
line(bag(o.pairs));
line(bag(o.record));
line(bag(new Map<any, any>([[1, 2]])));
line(bag(new Bag({ k: "v" })));
line(bag(undefined));
line(new Bag({ a: o.n }, o.n).items[0][1] + new Bag([["b", o.on]]).items[0][1]);
line(new Bag(o.record, o.on).title + new Bag(undefined, o.missing).title);
const b = new Bag();
line(b.put(o.n, o.z, o.missing) + "; " + b.put(o.on, o.n, o.n));
line(b.scale("4" as any, o.n) + "; " + b.scale(o.on, o.z));
b.label = o.n;
line(b.label);
const i = named();
line(i.rename(o.n, "2" as any) + "; " + i.rename(o.on));
line(Bag.of(o.names) + b.keep(o.n, o.n));
line(send(o.n, { tag: o.n, size: "5" as any }));
line(open(o.n) + "; " + open(o.n, o.n) + "; " + open("a", b as any));
line(values(o.n, ...o.names, "a"));
line(each((name) => typeof name + typeof o.n, o.n));
const own = (text: string): string => text;
try {
  line(own(o.n));
} catch (e) {
  line(String(e));
}
"#;
    vm.load("main.ts", main).unwrap();
    let expected = [
        "string a string 1|string 2 string b",
        "string a string 1|string b string null",
        "string 1 string 2",
        "string k string v",
        "",
        "3true",
        "truenone",
        "string object undefined; string string string",
        "number 4 true; number 1 false",
        "string 3",
        "string number; string undefined",
        "stringx,string1number string",
        "string string number",
        "string undefined; string string; string bag",
        "string,string,string,string",
        "stringnumber",
        "TypeError: cannot convert a number to `string`",
    ];
    assert_eq!(*lines.borrow(), expected);
}
