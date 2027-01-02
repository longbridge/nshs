//! The embedder's modules for imported files that are not TypeScript
//! (`Project::file_modules`): assets, as a bundler gives them.

use std::sync::Arc;

use nshs::{FileModules, Project, Vm};

#[test]
fn entry_cycle_uses_the_original_source() {
    for (entry, init) in [
        ("./app.ts", "init.ts"),
        ("/src/app.ts", "/src/init.ts"),
        (r"C:\src\app.ts", "C:/src/init.ts"),
        (r"\\?\C:\src\app.ts", "C:/src/init.ts"),
    ] {
        let mut vm = Vm::new();
        vm.add_source(init, r#"export * from "./app";"#).unwrap();
        vm.load(
            entry,
            r#"import { value as imported } from "./init";
               export function value(): number { return 42; }
               export function read(): number { return imported(); }"#,
        )
        .unwrap();
        let read = vm.get_func::<(), f64>("read").unwrap();
        assert_eq!(read.call(&mut vm, ()).unwrap(), 42.0);
    }
}

#[test]
fn entry_cycle_does_not_alias_a_distinct_module() {
    let mut vm = Vm::new();
    vm.add_source("app.ts", "export function value(): number { return 42; }")
        .unwrap();
    vm.load(
        "app",
        r#"export import other = require("./app");
           export function value(): number { return other.value(); }"#,
    )
    .unwrap();
    let value = vm.get_func::<(), f64>("value").unwrap();
    assert_eq!(value.call(&mut vm, ()).unwrap(), 42.0);
}

#[test]
fn imported_assets_are_the_embedders_modules() {
    let dir = std::env::temp_dir().join("nshs-file-modules");
    std::fs::create_dir_all(&dir).unwrap();
    // Not TypeScript: read as a module, it would not parse.
    std::fs::write(dir.join("icon.svg"), "<svg width=\"16\" height=\"8\"/>").unwrap();
    let mut vm = Vm::new();
    vm.set_project(Project {
        file_modules: FileModules(Some(Arc::new(|path: &str| {
            path.ends_with(".svg").then(|| {
                let text = std::fs::read_to_string(path).unwrap();
                format!("const url: string = \"asset:/icon.svg\";\nexport default url;\nexport const size: number = {};\n", text.len())
            })
        }))),
        ..Default::default()
    });
    let app = dir.join("app.ts").to_string_lossy().replace('\\', "/");
    let src = "import icon, { size } from \"./icon.svg\";\nexport function describe(): string {\n  return icon + \" \" + size;\n}\n";
    vm.load(&app, src).unwrap();
    let describe = vm.get_func::<(), String>("describe").unwrap();
    assert_eq!(describe.call(&mut vm, ()).unwrap(), "asset:/icon.svg 28");
}
