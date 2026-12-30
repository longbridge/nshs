//! Host functions and classes.

use nshs_diagnostics::{codes, map::HashMap, Diagnostic, Diagnostics};
use nshs_hir as hir;
use nshs_hir::{HostFnId, HostSig, Ty};
use nshs_syntax::ast;

use super::Checker;

/// The types with a name of their own that host functions can use.
fn named(name: &str) -> Option<Ty> {
    Some(match name {
        "number" | "f64" => Ty::F64,
        "f32" => Ty::F32,
        "i32" => Ty::I32,
        "i64" => Ty::I64,
        "u8" => Ty::U8,
        "boolean" => Ty::Bool,
        "string" => Ty::Str,
        "void" => Ty::Void,
        "null" => Ty::Null,
        "undefined" => Ty::Undefined,
        _ => return None,
    })
}

/// The type `text` of a host function's parameter or result, when it is one
/// of the named ones, or made of them with `[]`, `|` and parentheses. It is
/// what [`host_sigs`] makes of it, without the parser.
pub fn simple_host_type(text: &str) -> Option<Ty> {
    fn union(text: &str) -> Option<(Ty, &str)> {
        let (first, mut rest) = array(text)?;
        let mut members = vec![first];
        while let Some(more) = rest.strip_prefix('|') {
            let (member, after) = array(more)?;
            members.push(member);
            rest = after;
        }
        let ty = if members.len() == 1 {
            first
        } else {
            Ty::union(members)
        };
        Some((ty, rest))
    }
    fn array(text: &str) -> Option<(Ty, &str)> {
        let text = text.trim_start();
        let (mut ty, mut rest) = match text.strip_prefix('(') {
            Some(inner) => {
                let (ty, rest) = union(inner)?;
                (ty, rest.strip_prefix(')')?)
            }
            None => {
                let end = text
                    .find(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '$')
                    .unwrap_or(text.len());
                (named(&text[..end])?, &text[end..])
            }
        };
        while let Some(after) = rest.strip_prefix("[]") {
            ty = Ty::array(ty);
            rest = after;
        }
        Some((ty, rest.trim_start()))
    }
    let (ty, rest) = union(text)?;
    rest.is_empty().then_some(ty)
}

/// Host function signatures from a declaration file. Only types that host
/// functions can use are accepted: primitives, `string`, `void`, arrays and
/// unions with `null`.
pub fn host_sigs(decls: &[ast::Declared]) -> (Vec<HostSig>, Diagnostics) {
    type Classes = HashMap<(Option<String>, String), Ty>;
    fn resolve(
        t: &ast::TypeExpr,
        module: &Option<String>,
        classes: &Classes,
        diags: &mut Diagnostics,
    ) -> Option<Ty> {
        Some(match t {
            ast::TypeExpr::Named(n) => match n.name.as_str() {
                name if named(name).is_some() => named(name)?,
                other if classes.contains_key(&(module.clone(), other.to_string())) => {
                    classes[&(module.clone(), other.to_string())]
                }
                other => {
                    diags.push(
                        Diagnostic::error(
                            codes::UNKNOWN_TYPE,
                            format!("`{other}` cannot be used in a host function declaration"),
                        )
                        .with_span(n.span),
                    );
                    return None;
                }
            },
            ast::TypeExpr::Array(e, _) => Ty::array(resolve(e, module, classes, diags)?),
            ast::TypeExpr::ReadonlyArray(e, _) => {
                Ty::readonly_array(resolve(e, module, classes, diags)?)
            }
            ast::TypeExpr::Func {
                params, ret, rest, ..
            } => {
                let mut ps = Vec::new();
                for p in params {
                    ps.push(resolve(p, module, classes, diags)?);
                }
                Ty::func_rest(ps, resolve(ret, module, classes, diags)?, *rest)
            }
            ast::TypeExpr::Union(members, _) => {
                let mut tys = Vec::new();
                for m in members {
                    tys.push(resolve(m, module, classes, diags)?);
                }
                Ty::union(tys)
            }
            other => {
                diags.push(
                    Diagnostic::error(
                        codes::UNKNOWN_TYPE,
                        "this type cannot be used in a host function declaration",
                    )
                    .with_span(other.span()),
                );
                return None;
            }
        })
    }
    fn params(
        ps: &[ast::Param],
        module: &Option<String>,
        classes: &Classes,
        diags: &mut Diagnostics,
    ) -> Option<Vec<Ty>> {
        let mut out = Vec::new();
        for p in ps {
            let Some(t) = &p.ty else {
                diags.push(
                    Diagnostic::error(codes::IMPLICIT_ANY, "parameters need a type")
                        .with_span(p.span),
                );
                return None;
            };
            let t = resolve(t, module, classes, diags)?;
            out.push(if p.optional {
                Ty::union([t, Ty::Undefined])
            } else {
                t
            });
        }
        Some(out)
    }
    let mut diags = Diagnostics::new();
    let mut sigs = Vec::new();
    // Class types first, so that signatures can mention any class.
    let mut classes = Classes::default();
    for d in decls {
        if let ast::Declared::Class(c) = d {
            classes.insert(
                (c.module.clone(), c.name.name.clone()),
                Ty::new_class(&c.name.name),
            );
        }
    }
    for d in decls {
        match d {
            ast::Declared::Class(c) => {
                let ty = classes[&(c.module.clone(), c.name.name.clone())];
                let index = sigs.len() as u32;
                sigs.push(HostSig {
                    module: c.module.clone(),
                    name: c.name.name.clone(),
                    kind: hir::HostKind::Class,
                    params: Vec::new(),
                    ret: ty,
                    allowed_importers: None,
                    prim: None,
                });
                if let Some(ps) = &c.ctor {
                    if let Some(ps) = params(ps, &c.module, &classes, &mut diags) {
                        sigs.push(HostSig {
                            module: c.module.clone(),
                            name: "constructor".into(),
                            kind: hir::HostKind::Constructor(index),
                            params: ps,
                            ret: ty,
                            allowed_importers: None,
                            prim: None,
                        });
                    }
                }
                for m in &c.methods {
                    let Some(ps) = params(&m.params, &c.module, &classes, &mut diags) else {
                        continue;
                    };
                    let Some(ret) = resolve(&m.ret, &c.module, &classes, &mut diags) else {
                        continue;
                    };
                    let mut all = vec![ty];
                    all.extend(ps);
                    sigs.push(HostSig {
                        module: c.module.clone(),
                        name: m.name.name.clone(),
                        kind: hir::HostKind::Method(index),
                        params: all,
                        ret,
                        allowed_importers: None,
                        prim: None,
                    });
                }
            }
            ast::Declared::Fn(f) => {
                let Some(ps) = params(&f.params, &f.module, &classes, &mut diags) else {
                    continue;
                };
                // `Promise<T>`: an async host function.
                let (ret_te, kind) = match &f.ret {
                    ast::TypeExpr::Generic { name, args, .. }
                        if name.name == "Promise" && args.len() == 1 =>
                    {
                        (&args[0], hir::HostKind::AsyncFunction)
                    }
                    t => (t, hir::HostKind::Function),
                };
                let Some(ret) = resolve(ret_te, &f.module, &classes, &mut diags) else {
                    continue;
                };
                sigs.push(HostSig {
                    module: f.module.clone(),
                    name: f.name.name.clone(),
                    kind,
                    params: ps,
                    ret,
                    allowed_importers: None,
                    prim: None,
                });
            }
        }
    }
    (sigs, diags)
}

impl<'a> Checker<'a> {
    /// The `HostKind::Class` entry of a host class type.
    pub(crate) fn host_class_of(&self, ty: Ty) -> Option<u32> {
        if !matches!(ty.kind_ref(), hir::TyKind::Class(_)) {
            return None;
        }
        self.hosts
            .iter()
            .position(|h| h.kind == hir::HostKind::Class && h.ret == ty)
            .map(|i| i as u32)
    }

    /// The host entry of a constructor or method of host class `class`.
    pub(crate) fn host_member(&self, class: u32, name: Option<&str>) -> Option<HostFnId> {
        self.hosts
            .iter()
            .position(|h| match (h.kind, name) {
                (hir::HostKind::Constructor(c), None) => c == class,
                (hir::HostKind::Method(c), Some(n)) => c == class && h.name == n,
                _ => false,
            })
            .map(|i| HostFnId(i as u32))
    }
}
