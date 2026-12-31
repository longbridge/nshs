//! Methods the program gives a class in place of those it declares:
//!
//! ```ts
//! const { save } = Store.prototype;
//! Store.prototype.save = function (name) { log(name); return save.call(this, name); };
//! ```
//!
//! Such a method `m` becomes the method as written (`m#code0`), a static field
//! with the function given (`#proto#m`), `undefined` until there is one, and
//! a method `m` that calls either:
//!
//! ```ts
//! static #proto#m = false ? C.prototype.m#code0 : undefined;
//! m#code0(x: X): R { … }
//! m(x: X): R {
//!   const #f = C.#proto#m;
//!   if (#f !== undefined) return #f.call(this, x);
//!   return this.m#code0(x);
//! }
//! ```
//!
//! `C.prototype.m = f` sets the field, and `C.prototype.m` elsewhere is
//! `C.#proto#m ?? C.prototype.m#code0`. Classes of libraries have their
//! methods replaced so, too. Only the methods a class declares itself can be
//! replaced; not generic or overloaded ones, nor those of a generic class.

use std::collections::{HashMap, HashSet};

use crate::{
    diagnostics::{
        names::{replaced_method, replacement_field, MemberName},
        Span,
    },
    driver::names::{item_name, namespace, Names},
    syntax::{
        ast::*,
        visit::{self, VisitMut},
    },
};

/// Splits the methods of the classes in `module` that the program replaces.
/// Returns where it sets a member of a prototype that cannot be.
pub(crate) fn expand(module: &mut Module) -> Vec<Span> {
    let mut found = Found::default();
    let stmt_ns: HashMap<usize, String> = module.stmt_ns.iter().cloned().collect();
    let ns_of = |i: usize, item: &Item| match stmt_ns.get(&i) {
        Some(ns) => ns.clone(),
        None => namespace(item_name(item).unwrap_or("")).to_owned(),
    };
    for (i, item) in module.items.iter_mut().enumerate() {
        found.ns = ns_of(i, item);
        found.visit_item(item);
    }
    if found.set.is_empty() {
        return Vec::new();
    }
    let mut classes = Classes {
        names: Names::of(module),
        methods: HashMap::new(),
        base: HashMap::new(),
        replaced: HashSet::new(),
    };
    for item in &module.items {
        let Item::Class(c) = item else { continue };
        let name = &c.name.name;
        if let Some((base, _)) = &c.extends {
            let base = classes.names.find(namespace(name), &base.name);
            classes.base.extend(base.map(|b| (name.clone(), b)));
        }
        let methods = c.methods.iter().filter(|m| !m.is_static);
        let methods = methods.map(|m| {
            let can_be = c.type_params.is_empty() && replaceable(m);
            (m.name.name.clone(), can_be)
        });
        classes.methods.insert(name.clone(), methods.collect());
    }
    let mut refused = Vec::new();
    for set in found.set {
        let class = classes.names.find(&set.ns, &set.class);
        let methods = class.as_ref().and_then(|c| classes.methods.get(c));
        match (class, methods.and_then(|m| m.get(&set.method))) {
            (Some(class), Some(true)) => {
                classes.replaced.insert((class, set.method));
            }
            // (Found when it runs.)
            _ if set.asserted => {}
            _ => refused.push(set.span),
        }
    }
    if classes.replaced.is_empty() {
        return refused;
    }
    let mut split = Split {
        classes,
        ns: String::new(),
    };
    for (i, item) in module.items.iter_mut().enumerate() {
        split.ns = ns_of(i, item);
        split.visit_item(item);
    }
    refused
}

/// Whether a function can take the place of method `m`.
fn replaceable(m: &MethodDecl) -> bool {
    m.body.is_some()
        && m.type_params.is_empty()
        && m.overloads.is_empty()
        && m.decorators.is_empty()
        && !m.name.name.is_accessor()
        && !m.name.name.starts_with(['#', '@'])
        && !m
            .params
            .iter()
            .any(|p| p.name.name == "this" || p.name.name == "#this")
}

/// `e` without the assertions around it, and whether there were some.
fn asserted(mut e: &Expr) -> (&Expr, bool) {
    let mut any = false;
    while let ExprKind::NonNull(inner) | ExprKind::As { expr: inner, .. } = &e.kind {
        e = inner;
        any = true;
    }
    (e, any)
}

/// The name in `C.prototype`, and whether its type is asserted.
fn prototype_of(e: &Expr) -> Option<(&Ident, bool)> {
    let (e, asserted) = asserted(e);
    match &e.kind {
        ExprKind::Member {
            object,
            property,
            optional: false,
        } if property.name == "prototype" => match &object.kind {
            ExprKind::Ident(class) => Some((class, asserted)),
            _ => None,
        },
        _ => None,
    }
}

/// `C.prototype.m = f` somewhere in the program.
struct Set {
    /// Where the names are looked up.
    ns: String,
    class: String,
    method: String,
    /// Whether the prototype is written as of another type (`any`).
    asserted: bool,
    span: Span,
}

/// Finds what the program sets of prototypes.
#[derive(Default)]
struct Found {
    ns: String,
    set: Vec<Set>,
}

impl Found {
    fn note(&mut self, target: &Expr) {
        let ExprKind::Member {
            object, property, ..
        } = &target.kind
        else {
            return;
        };
        if let Some((class, asserted)) = prototype_of(object) {
            self.set.push(Set {
                ns: self.ns.clone(),
                class: class.name.clone(),
                method: property.name.clone(),
                asserted,
                span: target.span,
            });
        }
    }
}

impl VisitMut for Found {
    fn visit_pattern(&mut self, p: &mut Pattern) {
        if let Pattern::Target(target) = p {
            self.note(target);
        }
        visit::walk_pattern(self, p);
    }

    fn visit_expr(&mut self, e: &mut Expr) {
        if let ExprKind::Assign { target, .. } = &e.kind {
            self.note(target);
        }
        visit::walk_expr(self, e);
    }
}

struct Classes {
    names: Names,
    /// By class, its methods and whether they can be replaced.
    methods: HashMap<String, HashMap<String, bool>>,
    /// The base classes, by class.
    base: HashMap<String, String>,
    replaced: HashSet<(String, String)>,
}

impl Classes {
    /// `class` and those it extends.
    fn line<'a>(&'a self, class: &'a str) -> impl Iterator<Item = &'a str> {
        let mut seen = HashSet::from([class]);
        std::iter::successors(Some(class), move |c| {
            let base = self.base.get(*c).map(String::as_str);
            base.filter(|b| seen.insert(b))
        })
    }

    /// The name of method `method` as written, when it is one of the class
    /// named `class` in `ns` (its own if `own`) that is replaced.
    fn written(&self, ns: &str, class: &str, method: &str, own: bool) -> Option<String> {
        let named = self.names.find(ns, class)?;
        let has = |c: &&str| self.methods.get(*c).is_some_and(|m| m.contains_key(method));
        let of = self.line(&named).find(has)?;
        let replaced = self.replaced.contains(&(of.to_owned(), method.to_owned()));
        (replaced && !(own && of != named)).then(|| self.written_in(of, method))
    }

    /// The name of method `method` as written, of `class`, which declares it.
    fn written_in(&self, class: &str, method: &str) -> String {
        replaced_method(method, self.line(class).count() - 1)
    }
}

/// Splits the methods found.
struct Split {
    classes: Classes,
    ns: String,
}

impl Split {
    /// `C.prototype.m`, read: the function given, or the method as written.
    fn read(&self, e: &Expr) -> Option<Expr> {
        let ExprKind::Member {
            object,
            property,
            optional,
        } = &e.kind
        else {
            return None;
        };
        let (class, _) = prototype_of(object)?;
        let name = (self.classes).written(&self.ns, &class.name, &property.name, false)?;
        let span = e.span;
        let written = ExprKind::Member {
            object: object.clone(),
            property: ident(&name, property.span),
            optional: *optional,
        };
        let given = field(class.clone(), &property.name, span);
        let kind = ExprKind::Logical {
            op: LogicalOp::Coalesce,
            lhs: Box::new(given),
            rhs: Box::new(expr(written, span)),
        };
        Some(expr(kind, span))
    }

    /// `C.prototype.m`, set: the field with the function given.
    fn target(&self, e: &Expr) -> Option<Expr> {
        let ExprKind::Member {
            object, property, ..
        } = &e.kind
        else {
            return None;
        };
        let (class, _) = prototype_of(object)?;
        (self.classes).written(&self.ns, &class.name, &property.name, true)?;
        Some(field(class.clone(), &property.name, e.span))
    }

    /// `{ a: C.prototype.a, … }` for `C.prototype` taken apart by `pattern`,
    /// when one of its methods is replaced.
    fn taken_apart(&self, pattern: &Pattern, value: &Expr) -> Option<Expr> {
        let Pattern::Object {
            props, rest: None, ..
        } = pattern
        else {
            return None;
        };
        let (class, _) = prototype_of(value)?;
        let replaced = |p: &(Ident, PatElem)| {
            let name = &p.0.name;
            (self.classes.written(&self.ns, &class.name, name, false)).is_some()
        };
        if !props.iter().any(replaced) {
            return None;
        }
        let read = |p: &(Ident, PatElem)| {
            let member = ExprKind::Member {
                object: Box::new(value.clone()),
                property: p.0.clone(),
                optional: false,
            };
            (p.0.clone(), expr(member, p.0.span))
        };
        let props = props.iter().map(read).collect();
        Some(expr(ExprKind::Object(props), value.span))
    }
}

impl VisitMut for Split {
    fn visit_class(&mut self, c: &mut ClassDecl) {
        visit::walk_class(self, c);
        let name = c.name.name.clone();
        let mut made = Vec::new();
        for m in c.methods.iter_mut().filter(|m| !m.is_static) {
            let key = (name.clone(), m.name.name.clone());
            if !self.classes.replaced.contains(&key) {
                continue;
            }
            let written = self.classes.written_in(&name, &m.name.name);
            made.push(entry(&name, m, &written));
            // (Before the fields that may use it, as they are set.)
            c.fields.insert(0, given(&name, m, &written));
            c.static_blocks.iter_mut().for_each(|b| b.0 += 1);
            m.name.name = written;
        }
        c.methods.extend(made);
    }

    fn visit_stmt(&mut self, s: &mut Stmt) {
        if let StmtKind::LetPattern { pattern, init, .. } = &mut s.kind {
            if let Some(value) = self.taken_apart(pattern, init) {
                *init = value;
            }
        }
        visit::walk_stmt(self, s);
    }

    fn visit_pattern(&mut self, p: &mut Pattern) {
        if let Pattern::Target(target) = p {
            if let Some(field) = self.target(target) {
                *target = field;
                return;
            }
        }
        visit::walk_pattern(self, p);
    }

    fn visit_expr(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Assign { target, value, .. } => {
                if let Some(field) = self.target(target) {
                    **target = field;
                    return self.visit_expr(value);
                }
            }
            ExprKind::AssignPattern { pattern, value } => {
                if let Some(parts) = self.taken_apart(pattern, value) {
                    **value = parts;
                }
            }
            _ => {
                if let Some(read) = self.read(e) {
                    *e = read;
                    return;
                }
            }
        }
        visit::walk_expr(self, e);
    }
}

fn expr(kind: ExprKind, span: Span) -> Expr {
    Expr { kind, span }
}

fn ident(name: &str, span: Span) -> Ident {
    let name = name.to_owned();
    Ident { name, span }
}

fn name_of(name: &str, span: Span) -> Expr {
    expr(ExprKind::Ident(ident(name, span)), span)
}

fn member(object: Expr, name: &str, span: Span) -> Expr {
    let member = ExprKind::Member {
        object: Box::new(object),
        property: ident(name, span),
        optional: false,
    };
    expr(member, span)
}

fn call(callee: Expr, args: Vec<Expr>, span: Span) -> Expr {
    let call = ExprKind::Call {
        optional: false,
        callee: Box::new(callee),
        type_args: Vec::new(),
        args,
    };
    expr(call, span)
}

/// The class `name` in its own members.
fn itself(name: &str, span: Span) -> Expr {
    name_of(name.rsplit('.').next().unwrap_or(name), span)
}

/// `C.#proto#m`.
fn field(class: Ident, method: &str, span: Span) -> Expr {
    let class = expr(ExprKind::Ident(class), span);
    member(class, &replacement_field(method), span)
}

/// The static field with the function given in place of method `m` of
/// `class` (not renamed yet, to `written`): of the type of the method.
fn given(class: &str, m: &MethodDecl, written: &str) -> FieldDecl {
    let span = m.name.span;
    let prototype = member(itself(class, span), "prototype", span);
    let init = ExprKind::Cond {
        cond: Box::new(expr(ExprKind::Bool(false), span)),
        then: Box::new(member(prototype, written, span)),
        else_: Box::new(name_of("undefined", span)),
    };
    FieldDecl {
        name: ident(&replacement_field(&m.name.name), span),
        ty: None,
        init: Some(expr(init, span)),
        is_static: true,
        readonly: false,
        optional: false,
        definite: false,
        declared: false,
        access: Access::Public,
        span,
    }
}

/// What calls of method `m` of `class` (not renamed yet, to `written`) call:
/// see the module's documentation.
fn entry(class: &str, m: &MethodDecl, written: &str) -> MethodDecl {
    let span = m.name.span;
    let mut params = Vec::with_capacity(m.params.len());
    let mut args = Vec::with_capacity(m.params.len());
    for (i, p) in m.params.iter().enumerate() {
        let name = format!("#arg{i}");
        let arg = name_of(&name, span);
        args.push(match p.rest {
            true => expr(ExprKind::Spread(Box::new(arg)), span),
            false => arg,
        });
        // (A default value without a type says the type.)
        let default = p.default.clone().filter(|_| p.ty.is_none());
        params.push(Param {
            name: ident(&name, span),
            ty: p.ty.clone(),
            optional: p.optional || p.default.is_some() && default.is_none(),
            default,
            rest: p.rest,
            pattern: None,
            span: p.span,
        });
    }
    let stmt = |kind| Stmt { kind, span };
    let this = || expr(ExprKind::This, span);
    let class = itself(class, span);
    let let_given = StmtKind::Let {
        kind: LetKind::Const,
        name: ident("#f", span),
        ty: None,
        init: Some(member(class, &replacement_field(&m.name.name), span)),
    };
    let is_given = ExprKind::Binary {
        op: BinaryOp::Ne,
        lhs: Box::new(name_of("#f", span)),
        rhs: Box::new(name_of("undefined", span)),
    };
    let on_this = std::iter::once(this()).chain(args.iter().cloned());
    let call_given = call(
        member(name_of("#f", span), "call", span),
        on_this.collect(),
        span,
    );
    let written = member(this(), written, span);
    let stmts = vec![
        stmt(let_given),
        stmt(StmtKind::If {
            cond: expr(is_given, span),
            then: Box::new(stmt(StmtKind::Return(Some(call_given)))),
            else_: None,
        }),
        stmt(StmtKind::Return(Some(call(written, args, span)))),
    ];
    MethodDecl {
        params,
        body: Some(Block {
            stmts: stmts.into(),
            span,
        }),
        generator: false,
        is_async: false,
        static_this: false,
        ..m.clone()
    }
}
