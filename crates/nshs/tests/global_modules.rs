//! Global files the embedder registers as TypeScript modules
//! (`Project::global_files` naming a `Vm::register_ts_module`): their
//! declarations are global, and their code runs (a host's web globals,
//! `requestAnimationFrame`).

use std::{cell::RefCell, rc::Rc};

use nshs::{Project, Type, Vm};

#[test]
fn registered_global_module() {
    let mut vm = Vm::new();
    vm.register_ts_module(
        "host:globals",
        "let frames: (() => void)[] = [];\n\
         function requestFrame(f: () => void): number { frames.push(f); return frames.length; }\n\
         function runFrames(): void { const fs = frames; frames = []; for (const f of fs) f(); }\n",
    )
    .unwrap();
    vm.set_project(Project {
        global_files: vec!["host:globals".into()],
        ..Default::default()
    });
    let out = Rc::new(RefCell::new(Vec::<String>::new()));
    let sink = out.clone();
    vm.set_console(move |_, line| sink.borrow_mut().push(line.to_owned()));
    vm.load(
        "main.ts",
        "const a = requestFrame(() => console.log(\"one\"));\n\
         const b = requestFrame(() => console.log(\"two\"));\n\
         console.log(a, b);\n\
         runFrames();\n",
    )
    .unwrap();
    assert_eq!(*out.borrow(), ["1 2", "one", "two"]);
}

/// What `source` writes in a program with global functions of a file
/// (`fetch`, `Client`, `version`) and one of the host's.
fn run_with_globals(source: &str) -> Vec<String> {
    let mut vm = Vm::new();
    vm.register_ts_module(
        "host:web",
        "function fetch(url: string): string { return `real ${url}`; }\n\
         const version = \"1\";\n\
         let count = 0;\n\
         function bump(): number { return ++count; }\n\
         class Client { get(): string { return fetch(\"client\"); } }\n\
         function dice(): number { return Math.random(); }\n\
         function unseen(): number { return 1; }\n",
    )
    .unwrap();
    vm.register_fn("hostAdd", &[Type::F64, Type::F64], Type::F64, |_, args| {
        Ok((f64::from_bits(args[0]) + f64::from_bits(args[1])).to_bits())
    })
    .unwrap();
    vm.set_project(Project {
        global_files: vec!["host:web".into()],
        ..Default::default()
    });
    let out = Rc::new(RefCell::new(Vec::<String>::new()));
    let sink = out.clone();
    vm.set_console(move |_, line| sink.borrow_mut().push(line.to_owned()));
    vm.load("main.ts", source).unwrap();
    let lines = out.borrow().clone();
    lines
}

/// The global object has what global files and the host declare.
#[test]
fn the_global_object_has_the_hosts_globals() {
    let out = run_with_globals(
        "const g = globalThis as any;\n\
         console.log(g.fetch(\"a\"), g.fetch === fetch, typeof g[\"Client\"], g.version);\n\
         bump(); console.log(g.count, g.hostAdd(1, 2), new g.Client().get());\n\
         g.count = 5; console.log(bump());\n\
         console.log(\"unseen\" in g, \"fetch\" in globalThis, \"nothing\" in globalThis);\n\
         console.log(Object.keys(g).includes(\"fetch\"));\n\
         const name = \"un\" + \"known\"; console.log(g[name]);\n",
    );
    assert_eq!(
        out,
        [
            "real a true function 1",
            "1 3 real client",
            "6",
            "true true false",
            "true",
            "undefined",
        ]
    );
}

/// A function of a global file that the program replaces is another one for
/// the file's code too.
#[test]
fn a_function_of_a_global_file_is_replaced() {
    for set in [
        "globalThis.fetch = f",
        "(globalThis as any).fetch = f",
        "const g: any = globalThis; g[\"fetch\"] = f",
        "Object.defineProperty(globalThis, \"fetch\", { value: f, writable: true, configurable: true })",
    ] {
        let out = run_with_globals(&format!(
            "const old = fetch;\n\
             const f = (url: string): string => `fake ${{url}}`;\n\
             {set};\n\
             console.log(fetch(\"a\"), new Client().get());\n\
             globalThis.fetch = old;\n\
             console.log(fetch(\"b\"), fetch === old, fetch.name);\n",
        ));
        assert_eq!(out, ["fake a fake client", "real b true fetch"], "{set}");
    }
}

/// So are a constant and an object of a global file, as nsh's `console`.
#[test]
fn a_constant_of_a_global_file_is_replaced() {
    let out = run_with_globals(
        "const g = globalThis as any;\n\
         g.version = \"2\"; console.log(version, g.version);\n\
         const old = Math.random; Math.random = () => 7; console.log(Math.random(), dice());\n\
         Math.random = old; console.log(dice() < 1);\n",
    );
    assert_eq!(out, ["2 2", "7 7", "true"]);
}

/// A module registered under a built-in standard module's name takes its
/// place; one registered twice is refused.
#[test]
fn a_registered_module_replaces_a_builtin_one() {
    let mut vm = nshs::Vm::new();
    vm.register_ts_module("console", "export default console;\n")
        .unwrap();
    vm.register_ts_module("mine", "export const n = 1;")
        .unwrap();
    assert!(vm
        .register_ts_module("mine", "export const n = 2;")
        .is_err());
    vm.load(
        "main.ts",
        r#"
import logger from "console";
import { n } from "mine";
export function same(): boolean { return logger === console && n === 1; }
"#,
    )
    .unwrap();
    let same = vm.get_func::<(), bool>("same").unwrap();
    assert!(same.call(&mut vm, ()).unwrap());
}
