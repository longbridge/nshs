//! Going on with another program (`Vm::replace`): the values of the running
//! one live on in one compiled again with more modules, or other versions of
//! them.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

use nshs::{CompiledModule, Error, ExecMode, FileModules, Linking, Project, Vm, VmConfig};

/// The files of a project, by name.
type Files = Arc<Mutex<HashMap<String, String>>>;

struct App {
    vm: Vm,
    files: Files,
    running: Option<CompiledModule>,
    /// By importing module and imported one: the version it uses.
    versions: Linking,
}

impl App {
    fn new(config: VmConfig, files: &[(&str, &str)]) -> Self {
        let map = files.iter().map(|(n, t)| (n.to_string(), t.to_string()));
        Self {
            vm: Vm::with_config(config),
            files: Arc::new(Mutex::new(map.collect())),
            running: None,
            versions: Linking::default(),
        }
    }

    fn compile(&mut self, imports: &[&str]) -> CompiledModule {
        let mut link = (self.running.as_ref()).map_or(Linking::default(), |m| {
            m.linking().expect("a program others can go on from")
        });
        link.versions = self.versions.versions.clone();
        let files = self.files.clone();
        self.vm.set_project(Project {
            file_modules: FileModules(Some(Arc::new(move |path: &str| {
                files.lock().unwrap().get(path).cloned()
            }))),
            link: Some(link.into()),
            ..Default::default()
        });
        let root: String = (imports.iter())
            .map(|i| format!("import \"./{i}\";\n"))
            .collect();
        self.vm.compile("/app/$root.ts", &root).unwrap()
    }

    fn start(&mut self, imports: &[&str]) {
        let module = self.compile(imports);
        // (As from a file.)
        let module = CompiledModule::from_bytes(&module.to_bytes().unwrap()).unwrap();
        self.vm.load_compiled(&module).unwrap();
        self.running = Some(module);
    }

    fn go_on(&mut self, imports: &[&str]) -> Result<(), Error> {
        let module = self.compile(imports);
        self.vm.replace(&module, &[])?;
        self.running = Some(module);
        Ok(())
    }

    fn version(&mut self, importer: &str, module: &str, version: &str) {
        (self.versions.versions.entry(importer.into()).or_default())
            .insert(module.into(), version.into());
    }
}

/// Each way of running the code.
fn configs() -> Vec<VmConfig> {
    let interpreter = VmConfig {
        exec_mode: ExecMode::Interpreter,
        ..Default::default()
    };
    let stress = VmConfig {
        gc_stress: true,
        ..interpreter
    };
    vec![interpreter, VmConfig::default(), stress]
}

/// What the program printed.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<String>>>);

impl Log {
    fn of(app: &mut App) -> Self {
        let log = Self::default();
        let lines = log.0.clone();
        (app.vm).set_console(move |_, line| lines.lock().unwrap().push(line.to_string()));
        log
    }

    /// The lines since the last call.
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }
}

const STATE: &str = r#"
export class Point {
  constructor(public x: number, public y: number) {}
  sum(): number { return this.x + this.y; }
}
export class Named extends Point {
  static made = 0;
  constructor(readonly name: string) { super(1, 2); Named.made++; }
  sum(): number { return super.sum() * 10; }
}
export interface Shape { area(): number }
export type Item = { id: number; label: string; tags?: string[] };

let count = 0;
export function next(): number { return ++count; }

export const points: Point[] = [new Point(3, 4), new Named("a")];
export const items: Item[] = [{ label: "one", id: 1 }, { id: 2, label: "two", tags: ["x"] }];
export const handlers = new Map<string, () => string>();
export const shapes: Shape[] = [{ area: () => 7 }];

const seen = new Set<() => number>();
export function mark(f: () => number): boolean {
  if (seen.has(f)) return true;
  seen.add(f);
  return false;
}

function box<T>(value: T): { get(): T; set(v: T): void } {
  return { get: () => value, set: v => { value = v; } };
}
export const text = box("start");
export const num = box(1);

export function* counter(): Generator<number, void, number> {
  let total = 0;
  while (true) total += yield total;
}
export const running = counter();
running.next(0);
running.next(5);

let resolve: ((v: number) => void) | undefined;
export const later = new Promise<number>(r => { resolve = r; });
export async function wait(): Promise<void> {
  const v = await later;
  console.log("waited", v, count);
}
export function finish(v: number): void { resolve?.(v); }
wait();
console.log("state runs");
"#;

const FIRST: &str = r#"
import { points, items, handlers, next, mark, text, num, running } from "./state";
let calls = 0;
handlers.set("first", () => `first ${++calls} ${next()}`);
mark(next);
items.push({ id: 3, label: "three" });
text.set("changed");
num.set(41);
console.log("first runs", points.length, [...handlers.values()].map(h => h()).join());
"#;

const SECOND: &str = r#"
import { points, items, handlers, next, mark, text, num, running, finish, shapes, Named, Point } from "./state";
class Third extends Point { sum(): number { return -1; } }
let calls = 100;
handlers.set("second", () => `second ${++calls} ${next()}`);
points.push(new Third(0, 0));
console.log(points.map(p => p.sum()).join(), points[1] instanceof Named, Named.made);
console.log(points[0], JSON.stringify(items), Object.keys(items[0]).join());
console.log([...handlers.values()].map(h => h()).join());
console.log(mark(next), mark(() => 1), text.get(), num.get(), running.next(6).value, shapes[0].area());
finish(8);
"#;

#[test]
fn values_live_on_in_a_program_with_another_module() {
    for config in configs() {
        let files = [
            ("/app/state.ts", STATE),
            ("/app/first.ts", FIRST),
            ("/app/second.ts", SECOND),
        ];
        let mut app = App::new(config, &files);
        let log = Log::of(&mut app);
        app.start(&["first"]);
        assert_eq!(log.take(), ["state runs", "first runs 2 first 1 1"]);
        app.go_on(&["first", "second"]).unwrap();
        assert_eq!(
            log.take(),
            [
                "7,30,-1 true 1",
                "Point { x: 3, y: 4 } [{\"label\":\"one\",\"id\":1},{\"id\":2,\"label\":\"two\",\"tags\":[\"x\"]},{\"id\":3,\"label\":\"three\"}] label,id",
                "first 2 2,second 101 3",
                "true false changed 41 11 7",
                "waited 8 3",
            ],
        );
        app.vm.collect_gc();
        // The same modules again: nothing runs.
        app.go_on(&["first", "second"]).unwrap();
        assert!(log.take().is_empty());
    }
}

#[test]
fn a_module_goes_on_beside_its_old_version() {
    let view = |text: &str| {
        format!(
            "import {{ views, next }} from \"./state\";\nlet own = 0;\nexport function view(): string {{ return `{text} ${{++own}} ${{next()}}`; }}\nviews.push(view);\n"
        )
    };
    for config in configs() {
        let state = "let n = 0;\nexport function next(): number { return ++n; }\nexport const views: (() => string)[] = [];\n";
        let main = "import \"./view\";\nimport { views } from \"./state\";\nexport function all(): string { return views.map(v => v()).join(); }\nconsole.log(all());\n";
        let mut app = App::new(
            config,
            &[
                ("/app/state.ts", state),
                ("/app/view.ts", &view("old")),
                ("/app/view?2.ts", &view("new")),
                ("/app/main.ts", main),
                ("/app/main?2.ts", main),
            ],
        );
        let log = Log::of(&mut app);
        app.start(&["main"]);
        assert_eq!(log.take(), ["old 1 1"]);
        app.version("/app/$root.ts", "/app/main.ts", "/app/main.ts");
        app.version("/app/main?2.ts", "/app/view.ts", "/app/view?2.ts");
        app.go_on(&["main", "main?2"]).unwrap();
        assert_eq!(log.take(), ["old 2 2,new 1 3"]);
    }
}

#[test]
fn a_program_without_a_place_for_a_value_is_refused() {
    let state = "export const kept: object[] = [];\n";
    let first = "import { kept } from \"./state\";\nclass Only { a = 1; }\nkept.push(new Only());\nconsole.log(\"first\");\n";
    let second = "import { kept } from \"./state\";\nconsole.log(\"second\", kept.length);\n";
    for config in configs() {
        let mut app = App::new(
            config,
            &[
                ("/app/state.ts", state),
                ("/app/first.ts", first),
                ("/app/second.ts", second),
            ],
        );
        let log = Log::of(&mut app);
        app.start(&["first"]);
        let error = app.go_on(&["second"]).unwrap_err().to_string();
        assert!(error.contains("Only"), "{error}");
        // The VM goes on as before.
        app.go_on(&["first", "second"]).unwrap();
        assert_eq!(log.take(), ["first", "second 1"]);
    }
}

/// A function lives on where the other program reads the same property by an
/// accessor of a class of its own.
#[test]
fn a_function_reading_what_becomes_an_accessor_lives_on() {
    let state = "export interface Info { id: string; state?: string }\nexport const infos: Info[] = [{ id: \"a\", state: \"up\" }];\nlet go = () => {};\nexport const waited = new Promise<void>((r) => { go = () => r(); });\nexport function resume(): void { go(); }\n";
    let first = "import { infos, waited } from \"./state\";\n(async () => {\n  const names = infos.map((e) => `${e.id}:${e.state}`).join();\n  await waited;\n  console.log(names, infos.map((e) => `${e.id}:${e.state}`).join());\n})().catch((e) => { console.log(`${e}`); });\n";
    let second = "import { infos, resume, type Info } from \"./state\";\nclass Made implements Info {\n  id = \"b\";\n  get state(): string { return this.id + \"!\"; }\n}\ninfos.push(new Made());\nresume();\n";
    for config in configs() {
        let mut app = App::new(
            config,
            &[
                ("/app/state.ts", state),
                ("/app/first.ts", first),
                ("/app/second.ts", second),
            ],
        );
        let log = Log::of(&mut app);
        app.start(&["first"]);
        app.go_on(&["first", "second"]).unwrap();
        assert_eq!(log.take(), ["a:up a:up,b:b!"]);
    }
}

#[test]
fn a_module_that_does_not_run_leaves_the_others_theirs() {
    let old = "console.log(\"old\");\nexport const name = \"old\";\n";
    let new = "console.log(\"new\");\nexport const name = \"new\";\n";
    let main = "import { name } from \"./name\";\nconsole.log(\"main\", name);\n";
    for config in configs() {
        let files = [
            ("/app/name.ts", old),
            ("/app/name?2.ts", new),
            ("/app/main.ts", main),
            ("/app/main?2.ts", main),
        ];
        let mut app = App::new(config, &files);
        let log = Log::of(&mut app);
        app.version("/app/main?2.ts", "/app/name.ts", "/app/name?2.ts");
        let module = app.compile(&["main", "main?2"]);
        let imports = |name: &str| {
            let module = module.modules().iter().find(|m| m.name == name).unwrap();
            module.imports.clone()
        };
        assert_eq!(imports("/app/main?2.ts"), ["/app/name?2.ts"]);
        assert_eq!(imports("/app/main.ts"), ["/app/name.ts"]);
        let old = ["/app/name.ts".to_owned(), "/app/main.ts".to_owned()];
        app.vm.load_compiled_without(&module, &old).unwrap();
        assert_eq!(log.take(), ["new", "main new"]);
    }
}

/// Modules known by name only: none is on disk.
struct Known(HashMap<String, String>);

impl nshs::Resolve for Known {
    fn resolve(&self, importer: &str, specifier: &str) -> Option<String> {
        (specifier == "api").then(|| importer.replace("tool.ts", "types/api.ts"))
    }

    fn has(&self, path: &str) -> bool {
        self.0.contains_key(path)
    }
}

/// Modules that a program was loaded without run when they are asked to,
/// one that fails apart from the others.
#[test]
fn modules_run_later() {
    for config in configs() {
        let files = Known(
            [
                ("/app/main.ts", "export const log: string[] = [];\nexport function said(): string { return log.join(\",\"); }\n"),
                ("/app/x/index.tsx", "import { log } from \"../main\";\nlog.push(\"x\");\nlog.push(await later());\nasync function later(): Promise<string> { await null; return \"x later\"; }\n"),
                ("/app/tool.ts", "import type { Api } from \"api\";\nimport { log } from \"./main\";\nimport \"./x\";\nclass Tool { static made = log.push(\"static\"); constructor(readonly api: Api) {} }\nlog.push(new Tool({ name: \"tool\" }).api.name);\n"),
                ("/app/types/api.ts", "export interface Api { name: string }\n"),
                ("/app/bad.ts", "import { log } from \"./main\";\nlog.push(\"bad\");\nthrow new Error(\"no\");\n"),
            ]
            .map(|(n, t)| (n.to_owned(), t.to_owned()))
            .into(),
        );
        let files = Arc::new(files);
        let mut vm = Vm::with_config(config);
        let texts = files.clone();
        vm.set_project(Project {
            file_modules: FileModules(Some(Arc::new(move |path: &str| texts.0.get(path).cloned()))),
            resolver: nshs::Resolver(Some(files)),
            link: Some(Linking::default().into()),
            ..Default::default()
        });
        let root = "import \"./main\";\nimport \"./bad\";\nimport \"./tool\";\nexport { said } from \"./main\";\n";
        let module = vm.compile("/app/$root.ts", root).unwrap();
        let of = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        let tool = of(&["/app/x/index.tsx", "/app/tool.ts"]);
        let bad = of(&["/app/bad.ts"]);
        vm.load_compiled_without(&module, &[tool.clone(), bad.clone()].concat())
            .unwrap();
        let said = |vm: &mut Vm| {
            let said = vm.get_func::<(), String>("said").unwrap();
            said.call(vm, ()).unwrap()
        };
        assert_eq!(said(&mut vm), "");
        let error = vm.run_modules(&bad).unwrap_err();
        assert!(error.to_string().contains("no"), "{error}");
        assert_eq!(said(&mut vm), "bad");
        vm.run_modules(&tool).unwrap();
        assert_eq!(said(&mut vm), "bad,x,x later,static,tool");
        vm.run_modules(&[]).unwrap();
        assert_eq!(said(&mut vm), "bad,x,x later,static,tool");
    }
}

/// The global object of a program that others go on from has the globals of
/// each, and what they add.
#[test]
fn the_global_object_lives_on() {
    for config in configs() {
        let files = [
            (
                "/app/a.ts",
                "const g = globalThis as any;\n\
                 g.shared = { n: 1 };\n\
                 console.log(typeof g.parseInt, g.Math.max(1, 2), \"Map\" in g);\n",
            ),
            (
                "/app/b.ts",
                "const h = globalThis as any;\n\
                 h.shared.n++;\n\
                 console.log(h.shared.n, typeof h.Map, h.parseInt(\"4\"), h.nothing);\n\
                 const old = Math.random; Math.random = () => 3; console.log(Math.random());\n\
                 Math.random = old; console.log(Math.random() < 1);\n",
            ),
        ];
        let mut app = App::new(config, &files);
        let log = Log::of(&mut app);
        app.start(&["a"]);
        assert_eq!(log.take(), ["function 2 true"]);
        app.go_on(&["a", "b"]).unwrap();
        assert_eq!(log.take(), ["2 function 4 undefined", "3", "true"]);
    }
}
