//! Enums (M7.6).
//!
//! Every member is a compile-time constant: `E.A` is replaced by its value,
//! and the enum type is `number` (numeric enums) or `string` (string
//! enums). The reverse mapping of a numeric enum, `E[n]`, reads a constant
//! array of the member names. There is an enum object at run time only for
//! an enum used as a value (`Object.values(E)`, [`Checker::enum_value`]).

use crate::{
    diagnostics::{
        codes,
        map::HashMap,
        names::{array_index, number_text},
        Span,
    },
    hir::{self as hir, Const, ExprKind, GlobalId, Place, Ty},
    syntax::{
        ast,
        visit::{walk_expr, VisitMut},
    },
    types::{
        constants::Constants,
        hir_build::{error_expr, mk},
        Binding, Checker, FnCtx, GlobalInfo,
    },
};

pub(crate) struct EnumInfo {
    pub name: String,
    pub ty: Ty,
    /// The members and their values (`None`: computed at run time, the
    /// value of the constant [`computed_name`]).
    pub members: Vec<(String, Option<Const>)>,
}

/// The constant with the value of member `member` of enum `of`, whose
/// initializer is computed at run time.
fn computed_name(of: &str, member: &str) -> String {
    format!("{of}#{member}")
}

/// `e as ty`.
fn cast(e: ast::Expr, ty: Ty) -> ast::Expr {
    let span = e.span;
    let kind = ast::ExprKind::As {
        expr: Box::new(e),
        ty: ast::TypeExpr::Internal(ty.to_raw(), span),
    };
    ast::Expr { kind, span }
}

/// Notes that statement `at` is in the namespace of enum `of`.
fn note_namespace(module: &mut ast::Module, at: usize, of: &str) {
    if let Some((ns, _)) = of.rsplit_once('.') {
        module.stmt_ns.push((at, ns.to_owned()));
    }
}

/// The constant after enum `d` with its object, `is_number` telling which
/// members are numbers: `const E# = { [E.A]: "A", A: E.A, ... }`.
fn object_constant(d: &ast::EnumDecl, is_number: &[bool]) -> ast::Stmt {
    let span = d.name.span;
    let e = |kind| ast::Expr { kind, span };
    let ident = |name: &str| ast::Ident {
        name: name.into(),
        span,
    };
    let own = ast::Ident {
        name: d.name.name.rsplit('.').next().unwrap_or_default().into(),
        span,
    };
    let mut entries = Vec::new();
    for ((name, _), &is_number) in d.members.iter().zip(is_number) {
        let value = e(ast::ExprKind::Member {
            object: Box::new(e(ast::ExprKind::Ident(own.clone()))),
            property: name.clone(),
            optional: false,
        });
        entries.push(ast::ObjEntry::Named(name.clone(), value.clone()));
        if is_number {
            let name = e(ast::ExprKind::Str(name.name.clone()));
            entries.push(ast::ObjEntry::Computed(value, name, ast::EntryKind::Value));
        }
    }
    let cast = |value, ty| {
        e(ast::ExprKind::As {
            expr: Box::new(value),
            ty,
        })
    };
    let object = e(ast::ExprKind::ObjectComputed(entries));
    let object = cast(object, ast::TypeExpr::Named(ident("any")));
    ast::Stmt {
        kind: ast::StmtKind::Let {
            kind: ast::LetKind::Const,
            name: ident(&computed_name(&d.name.name, "")),
            ty: None,
            init: Some(cast(object, ast::TypeExpr::TypeOf(own))),
        },
        span,
    }
}

/// `module` with a constant before each enum for every member that has no
/// constant value (`enum E { A = text.length }`) and one after it for its
/// object, or `None` when all have.
pub(crate) fn lift_computed(module: &ast::Module) -> Option<ast::Module> {
    let is_literal = |e: &ast::Expr| {
        let literal =
            |k: &ast::ExprKind| matches!(k, ast::ExprKind::Number { .. } | ast::ExprKind::Str(_));
        match &e.kind {
            ast::ExprKind::Unary {
                op: ast::UnaryOp::Neg,
                expr,
            } => literal(&expr.kind),
            kind => literal(kind),
        }
    };
    let written = |d: &ast::EnumDecl| {
        (d.members.iter()).any(|m| m.1.as_ref().is_some_and(|e| !is_literal(e)))
    };
    if !(module.items.iter()).any(|i| matches!(i, ast::Item::Enum(d) if written(d))) {
        return None;
    }
    let constants = Constants::of(module);
    let mut lifted: HashMap<usize, (Vec<usize>, ast::Stmt)> = HashMap::default();
    for (i, item) in module.items.iter().enumerate() {
        let ast::Item::Enum(d) = item else { continue };
        let value = |at| constants.member(&d.name.name, &d.members, at, 0);
        let computed: Vec<usize> = (0..d.members.len())
            .filter(|&at| {
                let init = d.members[at].1.as_ref();
                init.is_some_and(|e| !is_computed(e)) && value(at).is_none()
            })
            .collect();
        if !computed.is_empty() {
            let is_number = (0..d.members.len())
                .map(|at| match (value(at), &d.members[at].1) {
                    (Some(v), _) => matches!(v, Const::F64(_)),
                    (None, Some(e)) => !matches!(e.kind, ast::ExprKind::Template { .. }),
                    (None, None) => true,
                })
                .collect::<Vec<bool>>();
            lifted.insert(i, (computed, object_constant(d, &is_number)));
        }
    }
    if lifted.is_empty() {
        return None;
    }
    let mut out = module.clone();
    let mut namespaces: HashMap<usize, String> = out.stmt_ns.drain(..).collect();
    let mut at = 0;
    for (i, item) in module.items.iter().enumerate() {
        let ns = namespaces.remove(&i);
        let (members, object) = match lifted.remove(&i) {
            Some((members, object)) => {
                let ast::Item::Enum(d) = item else {
                    unreachable!("an enum")
                };
                (members, Some((d.name.name.clone(), object)))
            }
            None => (Vec::new(), None),
        };
        for member in members {
            let ast::Item::Enum(d) = &mut out.items[at] else {
                unreachable!("an enum")
            };
            let names: Vec<String> = d.members.iter().map(|m| m.0.name.clone()).collect();
            let enum_name = d.name.name.clone();
            let (name, init) = &mut d.members[member];
            let span = name.span;
            let ident = |name: String| ast::Ident { name, span };
            let constant = ident(computed_name(&enum_name, &name.name));
            // (Read by the enum's checker: see `declare_enum`.)
            let read = ast::Expr {
                kind: ast::ExprKind::Ident(ident(COMPUTED.into())),
                span,
            };
            let mut value = init.replace(read).expect("an initializer");
            let of = enum_name.rsplit('.').next().unwrap_or(&enum_name);
            OwnMembers { of, names: &names }.visit_expr(&mut value);
            let ty = match &value.kind {
                ast::ExprKind::Template { .. } => "string",
                _ => "number",
            };
            let stmt = ast::Stmt {
                kind: ast::StmtKind::Let {
                    kind: ast::LetKind::Const,
                    name: constant,
                    ty: Some(ast::TypeExpr::Named(ident(ty.into()))),
                    init: Some(value),
                },
                span,
            };
            note_namespace(&mut out, at, &enum_name);
            out.items.insert(at, ast::Item::Stmt(stmt));
            at += 1;
        }
        out.stmt_ns.extend(ns.map(|ns| (at, ns)));
        at += 1;
        if let Some((name, object)) = object {
            note_namespace(&mut out, at, &name);
            out.items.insert(at, ast::Item::Stmt(object));
            at += 1;
        }
    }
    Some(out)
}

/// The initializer of a member computed at run time.
const COMPUTED: &str = "#computed";

fn is_computed(init: &ast::Expr) -> bool {
    matches!(&init.kind, ast::ExprKind::Ident(id) if id.name == COMPUTED)
}

/// Reads members of enum `of` by their names alone, as its initializers do,
/// as `of.name`.
struct OwnMembers<'a> {
    of: &'a str,
    names: &'a [String],
}

impl VisitMut for OwnMembers<'_> {
    fn visit_expr(&mut self, e: &mut ast::Expr) {
        let span = e.span;
        match &e.kind {
            ast::ExprKind::Ident(id) if self.names.contains(&id.name) => {
                let of = ast::ExprKind::Ident(ast::Ident {
                    name: self.of.into(),
                    span,
                });
                e.kind = ast::ExprKind::Member {
                    object: Box::new(ast::Expr { kind: of, span }),
                    property: id.clone(),
                    optional: false,
                };
            }
            _ => walk_expr(self, e),
        }
    }
}

impl Checker<'_> {
    pub(crate) fn declare_enum(&mut self, d: &ast::EnumDecl) {
        let constants = Constants::of(self.module);
        let mut members: Vec<(String, Option<Const>)> = Vec::new();
        for (i, (name, init)) in d.members.iter().enumerate() {
            if members.iter().any(|m| m.0 == name.name) {
                self.error(
                    codes::DUPLICATE,
                    format!("enum member `{}` is declared more than once", name.name),
                    name.span,
                );
                continue;
            }
            let computed = init.as_ref().is_some_and(is_computed);
            let value = constants.member(&d.name.name, &d.members, i, 0);
            if value.is_none() && !computed {
                self.error(
                    codes::TYPE_MISMATCH,
                    format!("enum member `{}` needs an initializer", name.name),
                    name.span,
                );
                continue;
            }
            members.push((name.name.clone(), value));
        }
        let numeric = members.iter().all(|m| !matches!(m.1, Some(Const::Str(_))));
        let textual = members.iter().all(|m| matches!(m.1, Some(Const::Str(_))));
        let ty = if numeric {
            Ty::F64
        } else if textual {
            Ty::Str
        } else {
            Ty::union([Ty::F64, Ty::Str])
        };
        let idx = self.enums.len();
        self.enums.push(EnumInfo {
            name: d.name.name.clone(),
            ty,
            members,
        });
        self.declare_module_name(&d.name, Binding::Enum(idx));
    }

    /// `E.A`: the member's value.
    pub(crate) fn enum_member(
        &mut self,
        idx: usize,
        property: &ast::Ident,
        span: Span,
    ) -> hir::Expr {
        let info = &self.enums[idx];
        match info.members.iter().find(|m| m.0 == property.name) {
            Some((_, None)) => {
                let name = computed_name(&info.name, &property.name);
                let Some(Binding::Global { id, .. }) = self.module_get(&name) else {
                    return error_expr(span);
                };
                let ty = self.globals[id.0 as usize].ty.unwrap_or(Ty::Error);
                mk(ExprKind::Load(Place::Global(id)), ty, span)
            }
            Some((_, Some(c))) => {
                let ty = match c {
                    Const::F64(_) => Ty::F64,
                    Const::Str(_) => Ty::Str,
                    _ => info.ty,
                };
                hir::Expr {
                    kind: ExprKind::Const(c.clone()),
                    ty,
                    span,
                }
            }
            None => {
                let msg = format!("enum `{}` has no member `{}`", info.name, property.name);
                self.error(codes::NO_PROPERTY, msg, property.span);
                error_expr(span)
            }
        }
    }

    /// The type of enum `e` itself (`typeof E`): an object of its members,
    /// a string's of its literal type.
    pub(crate) fn enum_object_type(&mut self, e: usize, span: Span) -> Ty {
        let ident = |name: &str| ast::Ident {
            name: name.into(),
            span,
        };
        let members = (self.enums[e].members.iter())
            .map(|(name, value)| ast::MemberSig::Property {
                name: ident(name),
                ty: match value {
                    Some(Const::Str(s)) => {
                        ast::TypeExpr::Literal(ast::LitType::Str(s.to_string()), span)
                    }
                    _ => ast::TypeExpr::Named(ident("number")),
                },
                readonly: true,
                optional: false,
            })
            .collect();
        let ty = self.resolve_type(&ast::TypeExpr::Object(members, span));
        self.enum_types.insert(ty);
        ty
    }

    /// Enum `e` itself as a value: an object with its members and, as in
    /// JavaScript, the names of its numbers (which its type does not have).
    /// It is made once, before the program starts, if something uses it.
    pub(crate) fn enum_value(&mut self, ctx: &mut FnCtx, e: usize, span: Span) -> hir::Expr {
        let ty = self.enum_object_type(e, span);
        let info = &self.enums[e];
        if info.members.iter().any(|m| m.1.is_none()) {
            // (See `object_constant`.)
            let name = computed_name(&info.name, "");
            let Some(Binding::Global { id, .. }) = self.module_get(&name) else {
                return error_expr(span);
            };
            return mk(ExprKind::Load(Place::Global(id)), ty, span);
        }
        let global = match self.enum_values.get(&e) {
            Some(&(global, _)) => global,
            None => {
                let global = GlobalId(self.globals.len() as u32);
                self.globals.push(GlobalInfo {
                    name: self.enums[e].name.clone(),
                    ty: Some(ty),
                    span,
                    maybe_unset: false,
                });
                let mk_ast = |kind| ast::Expr { kind, span };
                let ident = |name: &str| ast::Ident {
                    name: name.into(),
                    span,
                };
                let info = &self.enums[e];
                let own = ast::Expr {
                    kind: ast::ExprKind::Ident(ident(&info.name)),
                    span,
                };
                let mut entries: Vec<(ast::Ident, ast::Expr)> = Vec::new();
                for (name, value) in &info.members {
                    let read = ast::ExprKind::Member {
                        object: Box::new(own.clone()),
                        property: ident(name),
                        optional: false,
                    };
                    entries.push((ident(name), mk_ast(read)));
                    let Some(Const::F64(v)) = value else { continue };
                    // (A later member of the same number names it.)
                    let number = number_text(*v);
                    let name = mk_ast(ast::ExprKind::Str(name.clone()));
                    match entries.iter_mut().find(|n| n.0.name == number) {
                        Some(named) => named.1 = name,
                        None => entries.push((ident(&number), name)),
                    }
                }
                // (Those that are indices come first.)
                let is_index = |e: &(ast::Ident, ast::Expr)| array_index(&e.0.name);
                entries.sort_by_key(|e| is_index(e).map_or((true, 0), |i| (false, i)));
                let object = mk_ast(ast::ExprKind::Object(entries));
                // (In a function of its own: it is made elsewhere.)
                let make = ast::Lambda {
                    name: None,
                    inferred_name: None,
                    params: Vec::new(),
                    ret: None,
                    body: ast::LambdaBody::Expr(Box::new(mk_ast(ast::ExprKind::As {
                        expr: Box::new(object),
                        ty: ast::TypeExpr::Internal(ty.to_raw(), span),
                    }))),
                    is_arrow: true,
                    is_async: false,
                    is_generator: false,
                    span,
                };
                let call = mk_ast(ast::ExprKind::Call {
                    optional: false,
                    callee: Box::new(mk_ast(ast::ExprKind::Lambda(Box::new(make)))),
                    type_args: Vec::new(),
                    args: Vec::new(),
                });
                let value = self.check_expr_coerce(ctx, &call, ty);
                let set = mk(
                    ExprKind::Assign {
                        place: Place::Global(global),
                        value: Box::new(value),
                    },
                    ty,
                    span,
                );
                self.enum_values.insert(e, (global, set));
                global
            }
        };
        mk(ExprKind::Load(Place::Global(global)), ty, span)
    }

    /// Whether `ty` is that of an enum itself with members that are numbers:
    /// its object has their names too, which the type does not.
    pub(crate) fn is_numeric_enum(&mut self, ty: Ty) -> bool {
        self.enum_types.contains(&ty)
            && (self.fields_of(ty)).is_some_and(|fs| fs.iter().any(|f| f.1.widened() == Ty::F64))
    }

    /// `arg`, an enum with numbers, in `Object.values(arg)` or
    /// `Object.entries(arg)`: as the record it is, the names of its numbers
    /// among them.
    pub(crate) fn enum_as_dict(
        &mut self,
        ctx: &mut FnCtx,
        function: &ast::Ident,
        arg: &ast::Expr,
    ) -> Option<ast::Expr> {
        let of_object = matches!(function.name.as_str(), "Object.values" | "Object.entries")
            && matches!(
                arg.kind,
                ast::ExprKind::Ident(_) | ast::ExprKind::Member { .. }
            );
        if !of_object || self.enums.is_empty() {
            return None;
        }
        let (ty, _) = self.speculate(|c| c.check_expr(ctx, arg, None).ty);
        self.is_numeric_enum(ty).then(|| {
            let record = Ty::dict(Ty::union([Ty::Str, Ty::F64]));
            cast(cast(arg.clone(), Ty::Any), record)
        })
    }

    /// The statements making the enums' objects ([`Checker::enum_value`]).
    pub(crate) fn make_enum_values(&mut self) {
        let mut made: Vec<(GlobalId, hir::Expr)> = std::mem::take(&mut self.enum_values)
            .into_values()
            .collect();
        made.sort_by_key(|m| m.0 .0);
        if let Some(init) = &mut self.init {
            let made = made.into_iter().map(|(_, set)| hir::Stmt::Expr(set));
            init.body.splice(0..0, made);
        }
    }

    /// `E[i]` on enum `E`: `E["A"]` is the member `A`; `E[n]` on a numeric
    /// enum is the reverse mapping, rewritten to a read of the array of
    /// member names by value (with `undefined` for values without a
    /// member, then asserted non-null: `E[n]` is a `string`). `None` when
    /// `e` is not such an expression.
    pub(crate) fn enum_index(&mut self, ctx: &mut FnCtx, e: &ast::Expr) -> Option<ast::Expr> {
        let ast::ExprKind::Index {
            object,
            index,
            optional: false,
        } = &e.kind
        else {
            return None;
        };
        let ast::ExprKind::Ident(id) = &object.kind else {
            return None;
        };
        let Some(Binding::Enum(idx)) = self.resolve_name(ctx, &id.name) else {
            return None;
        };
        let span = e.span;
        if let ast::ExprKind::Str(name) = &index.kind {
            return Some(ast::Expr {
                kind: ast::ExprKind::Member {
                    object: object.clone(),
                    property: ast::Ident {
                        name: name.clone(),
                        span: index.span,
                    },
                    optional: false,
                },
                span,
            });
        }
        // (By the name of a member: a property of the enum's object.)
        let (key, _) = self.speculate(|c| c.check_expr(ctx, index, None));
        if key.ty.widened() == Ty::Str {
            return None;
        }
        let info = &self.enums[idx];
        let mut names: Vec<Option<String>> = Vec::new();
        let mut dense = info.ty == Ty::F64;
        // (`None`: computed at run time.)
        let mut numeric_pairs: Vec<(Option<f64>, String)> = Vec::new();
        for (name, value) in &info.members {
            if value.is_none() {
                numeric_pairs.push((None, name.clone()));
                dense = false;
            } else if let Some(Const::F64(v)) = value {
                numeric_pairs.push((Some(*v), name.clone()));
                if v.fract() == 0.0 && *v >= 0.0 && *v < 4096.0 {
                    let v = *v as usize;
                    if names.len() <= v {
                        names.resize(v + 1, None);
                    }
                    // A later member with the same value wins, as in
                    // JavaScript.
                    names[v] = Some(name.clone());
                } else {
                    dense = false;
                }
            } else {
                dense = false;
            }
        }
        if numeric_pairs.is_empty() {
            self.error(
                codes::NOT_IMPLEMENTED,
                format!("string enum `{}` has no reverse mapping", id.name),
                span,
            );
            return Some(ast::Expr {
                kind: ast::ExprKind::Str(String::new()),
                span,
            });
        }
        if !dense {
            // Arbitrary numeric values (negative, large, sparse, or
            // heterogeneous numeric members): evaluate `index` once in an IIFE
            // matching numeric members in reverse order (later duplicate wins).
            let k_ident = ast::Ident {
                name: "#ek".into(),
                span,
            };
            let k_ref = ast::Expr {
                kind: ast::ExprKind::Ident(k_ident.clone()),
                span,
            };
            // (No member of that number.)
            let missing = ast::Expr {
                kind: ast::ExprKind::Ident(ast::Ident {
                    name: "undefined".into(),
                    span,
                }),
                span,
            };
            let mut body = cast(cast(missing, Ty::Any), Ty::Str);
            // Deduplicate keeping the LAST member for each value (JS
            // semantics).
            let mut dedup: Vec<(Option<f64>, String)> = Vec::new();
            for (v, n) in numeric_pairs {
                if v.is_some() {
                    dedup.retain(|(x, _)| *x != v);
                }
                dedup.push((v, n));
            }
            for (v, n) in dedup {
                body = ast::Expr {
                    kind: ast::ExprKind::Cond {
                        cond: Box::new(ast::Expr {
                            kind: ast::ExprKind::Binary {
                                op: ast::BinaryOp::Eq,
                                lhs: Box::new(k_ref.clone()),
                                rhs: Box::new(ast::Expr {
                                    kind: match v {
                                        Some(value) => ast::ExprKind::Number {
                                            value,
                                            is_int: false,
                                        },
                                        None => ast::ExprKind::Member {
                                            object: object.clone(),
                                            property: ast::Ident {
                                                name: n.clone(),
                                                span,
                                            },
                                            optional: false,
                                        },
                                    },
                                    span,
                                }),
                            },
                            span,
                        }),
                        then: Box::new(ast::Expr {
                            kind: ast::ExprKind::Str(n),
                            span,
                        }),
                        else_: Box::new(body),
                    },
                    span,
                };
            }
            let lam = ast::Expr {
                kind: ast::ExprKind::Lambda(Box::new(ast::Lambda {
                    name: None,
                    inferred_name: None,
                    params: vec![ast::Param {
                        name: k_ident,
                        ty: Some(ast::TypeExpr::Named(ast::Ident {
                            name: "number".into(),
                            span,
                        })),
                        optional: false,
                        default: None,
                        rest: false,
                        pattern: None,
                        span,
                    }],
                    ret: Some(ast::TypeExpr::Named(ast::Ident {
                        name: "string".into(),
                        span,
                    })),
                    body: ast::LambdaBody::Expr(Box::new(body)),
                    is_arrow: true,
                    is_async: false,
                    is_generator: false,
                    span,
                })),
                span,
            };
            return Some(ast::Expr {
                kind: ast::ExprKind::Call {
                    optional: false,
                    callee: Box::new(lam),
                    type_args: Vec::new(),
                    args: vec![(**index).clone()],
                },
                span,
            });
        }
        let holes = names.iter().any(|n| n.is_none());
        let items = names
            .into_iter()
            .map(|n| ast::Expr {
                kind: match n {
                    Some(n) => ast::ExprKind::Str(n),
                    None => ast::ExprKind::Ident(ast::Ident {
                        name: "undefined".into(),
                        span,
                    }),
                },
                span,
            })
            .collect();
        let read = ast::Expr {
            kind: ast::ExprKind::Index {
                object: Box::new(ast::Expr {
                    kind: ast::ExprKind::Array(items),
                    span: object.span,
                }),
                index: index.clone(),
                optional: false,
            },
            span,
        };
        Some(if holes {
            ast::Expr {
                kind: ast::ExprKind::NonNull(Box::new(read)),
                span,
            }
        } else {
            read
        })
    }
}
