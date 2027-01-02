//! Syntax transforms of the embedder (`Project::transforms`): run on each
//! source file's AST, before the default JSX transform.

use std::sync::Arc;

use nshs::{
    syntax::{
        ast::{Expr, ExprKind, JsxAttr, JsxName, Module},
        parse_expr, set_spans,
        visit::{walk_expr, VisitMut},
        SyntaxTransform,
    },
    Diagnostics, Error, FileId, Project, Transforms, Vm,
};

/// Compiles `<Shout text={e} />` to `(e).toUpperCase() + "!"`: the code is
/// parsed with a hole, given the element's span, and the app's own
/// expression is moved into the hole (keeping its span). Other elements are
/// left to the default transform.
struct Shout;

impl SyntaxTransform for Shout {
    fn transform(&self, _path: &str, _text: &str, module: &mut Module) -> Diagnostics {
        struct V(FileId);
        impl VisitMut for V {
            fn visit_expr(&mut self, e: &mut Expr) {
                walk_expr(self, e);
                let ExprKind::JsxElement(el) = &mut e.kind else {
                    return;
                };
                if !matches!(&el.name, Some(JsxName::Ident(i)) if i.name == "Shout") {
                    return;
                }
                let Some(JsxAttr::Named {
                    value: Some(text), ..
                }) = el.attrs.pop()
                else {
                    return;
                };
                let mut out = parse_expr(self.0, "(__hole).toUpperCase() + \"!\"").unwrap();
                set_spans(&mut out, el.span);
                let mut fill = Fill(Some(text));
                fill.visit_expr(&mut out);
                *e = out;
            }
        }
        struct Fill(Option<Expr>);
        impl VisitMut for Fill {
            fn visit_expr(&mut self, e: &mut Expr) {
                if matches!(&e.kind, ExprKind::Ident(i) if i.name == "__hole") {
                    if let Some(x) = self.0.take() {
                        *e = x;
                    }
                    return;
                }
                walk_expr(self, e);
            }
        }
        V(module.file).visit_module(module);
        Diagnostics::new()
    }
}

fn vm() -> Vm {
    let mut vm = Vm::new();
    vm.set_project(Project {
        transforms: Transforms(vec![Arc::new(Shout)]),
        ..Default::default()
    });
    vm
}

const PRELUDE: &str = r#"
declare namespace JSX {
  type Element = string;
}
function Box(props: { n: number }): JSX.Element {
  return "box" + props.n;
}
"#;

#[test]
fn transforms_elements_and_leaves_the_rest_to_the_default() {
    let mut vm = vm();
    let src = format!(
        "{PRELUDE}\nexport function render(name: string): string {{\n  return <Shout text={{name + \"?\"}} /> + \" \" + <Box n={{2}} />;\n}}\n"
    );
    vm.load("app.tsx", &src).unwrap();
    let render = vm.get_func::<(String,), String>("render").unwrap();
    assert_eq!(render.call(&mut vm, ("hi".into(),)).unwrap(), "HI?! box2");
}

#[test]
fn errors_in_moved_code_point_at_the_source() {
    let mut vm = vm();
    let src = format!("{PRELUDE}\nexport const s: string = <Shout text={{1 - true}} />;\n");
    let Err(Error::Compile { rendered, .. }) = vm.load("app.tsx", &src) else {
        panic!("expected a compile error");
    };
    assert!(rendered.contains("1 - true"), "{rendered}");
}

/// Lists every getter among those made for an expression of the source (see
/// `Module::narrowing_fns`), as a JSX transform that turns props into getters
/// does.
struct GeneratedGetters;

impl SyntaxTransform for GeneratedGetters {
    fn transform(&self, _path: &str, _text: &str, module: &mut Module) -> Diagnostics {
        struct V(Vec<nshs::Span>);
        impl VisitMut for V {
            fn visit_expr(&mut self, e: &mut Expr) {
                walk_expr(self, e);
                let ExprKind::Object(props) = &e.kind else {
                    return;
                };
                for (_, value) in props {
                    if let ExprKind::Lambda(f) = &value.kind {
                        if f.params.iter().all(|p| p.name.name == "this") {
                            self.0.push(f.span);
                        }
                    }
                }
            }
        }
        let mut v = V(Vec::new());
        v.visit_module(module);
        module.narrowing_fns.extend(v.0);
        Diagnostics::new()
    }
}

const PICK: &str = r#"
function pick<T extends string>(p: { value: T; items: { value: T }[]; onPick: (v: T) => void }): void {
  p.onPick(p.items[1].value);
}
let picked: "a" | "b" = "a";
const value = (): "a" | "b" => picked;
pick({
  value: value(),
  get items() {
    return [{ value: "a" }, { value: "b" }];
  },
  onPick: (v) => { picked = v; },
});
export function result(): string {
  return picked;
}
"#;

#[test]
fn generated_getters_keep_literals_for_type_arguments() {
    let mut vm = Vm::new();
    vm.set_project(Project {
        transforms: Transforms(vec![Arc::new(GeneratedGetters)]),
        ..Default::default()
    });
    vm.load("app.ts", PICK).unwrap();
    let result = vm.get_func::<(), String>("result").unwrap();
    assert_eq!(result.call(&mut vm, ()).unwrap(), "b");
    // (One written by hand widens them, as in TypeScript.)
    assert!(Vm::new().load("app.ts", PICK).is_err());
}
