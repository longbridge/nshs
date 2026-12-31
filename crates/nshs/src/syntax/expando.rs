//! Properties assigned to a function in the statements after its declaration
//! (TypeScript's "expando" functions):
//!
//! ```ts
//! const read = (): T => value;
//! read.set = (v: T): void => { value = v; };
//! ```
//!
//! make `read` a function with properties, of type `{ (): T; set: (v: T)
//! => void }` as in tsc. nshs builds such a value as one object whose
//! function is the hidden member `#call` ([`CALL_MEMBER`]), so the
//! declaration becomes `const read = { #call: () => value, set: ... }`.
//!
//! Function expressions assigned directly after the declaration, and
//! values not reading the function, are moved into it (moving a closure up
//! does not change what it sees then, and nothing runs between). The other
//! assignments stay where they are, and the object is made with a place for
//! the property ([`ExprKind::Later`]).
//!
//! A function declaration `function f() {}` with properties stays a
//! function, called as such, of a hidden name; `f` is an object of it and
//! the properties, made before the other statements. (In a block it becomes a
//! `const`.)

use crate::{
    diagnostics::names::EXPANDO_NS,
    syntax::{
        ast::*,
        visit::{walk_block, walk_expr, walk_lambda, walk_module, VisitMut},
    },
};

/// The prefix of the name the functions of an expando refer to it by (the
/// checker binds it to the object being made, as `this` in an object
/// literal's methods).
pub const SELF_PREFIX: &str = "#self:";

/// Renames the references to `from` (not shadowed by a parameter) to `to`.
struct Rename<'a> {
    from: &'a str,
    to: &'a str,
}

impl VisitMut for Rename<'_> {
    fn visit_expr(&mut self, e: &mut Expr) {
        if let ExprKind::Ident(id) = &mut e.kind {
            if id.name == self.from {
                id.name = self.to.to_string();
            }
            return;
        }
        walk_expr(self, e);
    }
    fn visit_lambda(&mut self, l: &mut Lambda) {
        let shadowed = l.params.iter().any(|p| p.name.name == self.from);
        if !shadowed {
            walk_lambda(self, l);
        }
    }
}

/// Whether an expression reads `name`.
struct Refers<'a> {
    name: &'a str,
    found: bool,
}

impl VisitMut for Refers<'_> {
    fn visit_expr(&mut self, e: &mut Expr) {
        if let ExprKind::Ident(id) = &e.kind {
            self.found |= id.name == self.name;
            return;
        }
        walk_expr(self, e);
    }
}

/// Rewrites the expando functions of `m` (see the module documentation).
pub fn rewrite(m: &mut Module) {
    let mut spaces = vec![None; m.items.len()];
    for (i, ns) in &m.stmt_ns {
        spaces[*i] = Some(ns.clone());
    }
    let list = std::mem::take(&mut m.items)
        .into_iter()
        .zip(spaces)
        .map(|(item, ns)| Entry::of_item(item, ns))
        .collect();
    m.stmt_ns.clear();
    for entry in rewrite_list(list) {
        let (item, ns) = entry.into_item();
        m.stmt_ns.extend(ns.map(|ns| (m.items.len(), ns)));
        m.items.push(item);
    }
    walk_module(&mut Expando, m);
}

struct Expando;

impl VisitMut for Expando {
    fn visit_block(&mut self, b: &mut Block) {
        if b.stmts.iter().any(|s| property_assignment(s).is_some()) {
            let list = std::mem::take(&mut b.stmts)
                .into_iter()
                .map(Entry::of_stmt)
                .collect();
            let stmts: Vec<Stmt> = rewrite_list(list)
                .into_iter()
                .map(Entry::into_stmt)
                .collect();
            b.stmts = stmts.into();
        }
        walk_block(self, b);
    }
}

/// A statement of a block or module, or a declaration of a module.
enum Entry {
    Stmt {
        stmt: Stmt,
        /// Of a block, not of a module.
        block: bool,
        /// The namespace of a statement of a module, which qualifies the
        /// name it declares.
        ns: Option<String>,
    },
    /// A function declaration of a module.
    Function(FnDecl),
    Other(Item),
}

impl Entry {
    fn of_item(item: Item, ns: Option<String>) -> Self {
        match item {
            Item::Stmt(stmt) => Entry::Stmt {
                stmt,
                block: false,
                ns,
            },
            Item::Function(f) => Entry::Function(f),
            item => Entry::Other(item),
        }
    }

    fn into_item(self) -> (Item, Option<String>) {
        match self {
            Entry::Stmt { stmt, ns, .. } => (Item::Stmt(stmt), ns),
            Entry::Function(f) => (Item::Function(f), None),
            Entry::Other(item) => (item, None),
        }
    }

    fn of_stmt(stmt: Stmt) -> Self {
        Entry::Stmt {
            stmt,
            block: true,
            ns: None,
        }
    }

    fn into_stmt(self) -> Stmt {
        match self {
            Entry::Stmt { stmt, .. } => stmt,
            Entry::Function(_) | Entry::Other(_) => unreachable!("an item in a block"),
        }
    }

    fn ns(&self) -> &str {
        match self {
            Entry::Stmt { ns, .. } => ns.as_deref().unwrap_or(""),
            Entry::Function(f) => split_name(&f.name.name).0,
            Entry::Other(_) => "",
        }
    }

    /// The variable declared by a statement of a block (those of a module
    /// have types known before).
    fn block_variable(&self) -> Option<&str> {
        match self {
            Entry::Stmt {
                stmt, block: true, ..
            } => match &stmt.kind {
                StmtKind::Let { name, .. } => Some(&name.name),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether this only counts what runs (see [`COUNTER`]).
    fn is_counter(&self) -> bool {
        let Entry::Stmt { stmt, .. } = self else {
            return false;
        };
        let StmtKind::Expr(e) = &stmt.kind else {
            return false;
        };
        matches!(&e.kind, ExprKind::Call { callee, .. }
            if matches!(&callee.kind, ExprKind::Ident(id) if id.name == COUNTER))
    }

    fn assigns_property(&self) -> bool {
        matches!(self, Entry::Stmt { stmt, .. } if property_assignment(stmt).is_some())
    }

    /// `const f = (() => ...) as F;` followed by an assignment is `const f: F
    /// = () => ...`, which must then have the properties that says.
    fn type_of_function(&mut self) {
        let Entry::Stmt { stmt, .. } = self else {
            return;
        };
        let StmtKind::Let {
            kind: LetKind::Const,
            ty: ty @ None,
            init: Some(init),
            ..
        } = &mut stmt.kind
        else {
            return;
        };
        let null = Expr {
            kind: ExprKind::Null,
            span: init.span,
        };
        match std::mem::replace(init, null) {
            Expr {
                kind:
                    ExprKind::As {
                        expr,
                        ty: function_type,
                    },
                ..
            } if matches!(expr.kind, ExprKind::Lambda(_)) => {
                *init = *expr;
                *ty = Some(function_type);
            }
            other => *init = other,
        }
    }

    /// The name of the function declared, without its namespace: a `const`
    /// or a declaration that may have properties.
    fn function_name(&self) -> Option<&str> {
        let name = match self {
            Entry::Stmt { stmt, .. } => match &stmt.kind {
                StmtKind::Let {
                    kind: LetKind::Const,
                    name,
                    init:
                        Some(Expr {
                            kind: ExprKind::Lambda(_),
                            ..
                        }),
                    ..
                } => name,
                StmtKind::Function(f) if is_plain(f) => &f.name,
                _ => return None,
            },
            Entry::Function(f) if f.native.is_none() && f.proto.is_none() => &f.name,
            _ => return None,
        };
        Some(split_name(&name.name).1)
    }
}

/// Whether `f` may be the function of an object.
fn is_plain(f: &FnDecl) -> bool {
    f.type_params.is_empty() && f.overloads.is_empty() && f.native.is_none() && f.proto.is_none()
}

/// The namespace of a qualified name and the name in it.
fn split_name(name: &str) -> (&str, &str) {
    name.rsplit_once('.').unwrap_or(("", name))
}

/// `name.property = value`.
struct Property<'a> {
    object: &'a str,
    name: &'a Ident,
    value: &'a Expr,
}

fn property_assignment(s: &Stmt) -> Option<Property<'_>> {
    let StmtKind::Expr(Expr {
        kind:
            ExprKind::Assign {
                op: None,
                target,
                value,
            },
        ..
    }) = &s.kind
    else {
        return None;
    };
    let ExprKind::Member {
        object,
        property,
        optional: false,
    } = &target.kind
    else {
        return None;
    };
    match &object.kind {
        ExprKind::Ident(object) if property.name != CALL_MEMBER => Some(Property {
            object: &object.name,
            name: property,
            value,
        }),
        _ => None,
    }
}

/// The properties a function gets, and the assignments (their places in the
/// list) moved into its declaration.
#[derive(Default)]
struct Properties {
    list: Vec<(Ident, Expr)>,
    moved: Vec<usize>,
}

impl Properties {
    /// Those of the function declared by `list[at]`.
    fn of(list: &[Entry], at: usize) -> Self {
        let mut out = Self::default();
        let Some(name) = list[at].function_name() else {
            return out;
        };
        let declared = match &list[at] {
            Entry::Stmt { stmt, .. } => matches!(stmt.kind, StmtKind::Function(_)),
            _ => true,
        };
        // (With a type of its own, it has the properties that says.)
        let typed = matches!(
            &list[at],
            Entry::Stmt { stmt, .. } if matches!(stmt.kind, StmtKind::Let { ty: Some(_), .. })
        );
        let mut adjacent = !declared;
        // The variables of a block declared since.
        let mut since: Vec<&str> = Vec::new();
        for (i, e) in list.iter().enumerate().skip(at + 1) {
            let assigned = match e {
                Entry::Stmt { stmt, .. } => property_assignment(stmt)
                    .filter(|p| p.object == name && e.ns() == list[at].ns()),
                _ => None,
            };
            let Some(p) = assigned else {
                adjacent &= e.is_counter();
                since.extend(e.block_variable());
                continue;
            };
            if since.iter().any(|name| refers(p.value, name)) {
                continue;
            }
            let known = out.list.iter_mut().find(|(n, _)| n.name == p.name.name);
            adjacent &= known.is_none()
                && (matches!(p.value.kind, ExprKind::Lambda(_)) || !refers(p.value, name));
            match known {
                _ if adjacent => {
                    out.list.push((p.name.clone(), p.value.clone()));
                    out.moved.push(i);
                }
                _ if typed => {}
                Some((_, later)) => {
                    if let ExprKind::Later(values) = &mut later.kind {
                        values.push(p.value.clone());
                    }
                }
                None => {
                    let later = Expr {
                        kind: ExprKind::Later(vec![p.value.clone()]),
                        span: p.value.span,
                    };
                    out.list.push((p.name.clone(), later));
                }
            }
        }
        out
    }
}

/// Whether `e` reads `name`.
fn refers(e: &Expr, name: &str) -> bool {
    let mut refers = Refers { name, found: false };
    refers.visit_expr(&mut e.clone());
    refers.found
}

fn rewrite_list(mut list: Vec<Entry>) -> Vec<Entry> {
    let mut moved = Vec::new();
    let mut objects = Vec::new();
    for at in 0..list.len() {
        let mut after = list[at + 1..].iter().skip_while(|e| e.is_counter());
        if after.next().is_some_and(Entry::assigns_property) {
            list[at].type_of_function();
        }
        let props = Properties::of(&list, at);
        if props.list.is_empty() {
            continue;
        }
        moved.extend(props.moved);
        match &mut list[at] {
            Entry::Stmt { stmt, .. } => match &mut stmt.kind {
                StmtKind::Let {
                    name,
                    init: Some(init),
                    ..
                } => {
                    let name = split_name(&name.name).1;
                    let null = Expr {
                        kind: ExprKind::Null,
                        span: init.span,
                    };
                    let function = std::mem::replace(init, null);
                    *init = function_object(name, function, props.list);
                }
                StmtKind::Function(f) => {
                    let init = function_object(&f.name.name, expression(f), props.list);
                    stmt.kind = StmtKind::Let {
                        kind: LetKind::Const,
                        name: f.name.clone(),
                        ty: None,
                        init: Some(init),
                    };
                }
                _ => {}
            },
            Entry::Function(f) => objects.push(declared_object(f, props.list)),
            Entry::Other(_) => {}
        }
    }
    let mut at = 0;
    list.retain(|_| {
        at += 1;
        !moved.contains(&(at - 1))
    });
    // (Function declarations are hoisted: so are the objects of them.)
    let first = list
        .iter()
        .position(|e| matches!(e, Entry::Stmt { .. }))
        .unwrap_or(list.len());
    list.splice(first..first, objects);
    list
}

/// Function declaration `f` as a function expression.
fn expression(f: &FnDecl) -> Expr {
    let lambda = Lambda {
        name: None,
        inferred_name: None,
        params: f.params.clone(),
        ret: f.ret.clone(),
        body: LambdaBody::Block(f.body.clone()),
        is_arrow: false,
        is_async: f.is_async,
        is_generator: f.generator,
        span: f.span,
    };
    Expr {
        kind: ExprKind::Lambda(Box::new(lambda)),
        span: f.span,
    }
}

/// The object of function declaration `f` and its properties, named as `f`,
/// which gets a hidden name.
fn declared_object(f: &mut FnDecl, props: Vec<(Ident, Expr)>) -> Entry {
    let (ns, name) = split_name(&f.name.name);
    let hidden = format!("{EXPANDO_NS}.{name}");
    let qualified = match ns {
        "" => hidden.clone(),
        ns => format!("{ns}.{hidden}"),
    };
    let span = f.name.span;
    let function = Expr {
        kind: ExprKind::Ident(Ident { name: hidden, span }),
        span,
    };
    let init = function_object(name, function, props);
    let ns = (!ns.is_empty()).then(|| ns.to_string());
    let function_name = Ident {
        name: qualified,
        span,
    };
    let object = std::mem::replace(&mut f.name, function_name);
    Entry::Stmt {
        stmt: Stmt {
            span,
            kind: StmtKind::Let {
                kind: LetKind::Const,
                name: object,
                ty: None,
                init: Some(init),
            },
        },
        block: false,
        ns,
    }
}

/// The hidden name of the function when `init` is the object of a function
/// declaration with properties.
pub fn declared(init: &Expr) -> Option<&str> {
    match &init.kind {
        ExprKind::Object(props) => match props.first()? {
            (key, call) if key.name == CALL_MEMBER => match &call.kind {
                ExprKind::Ident(f) if f.name.starts_with(EXPANDO_NS) => Some(&f.name),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}

/// `{ #call: function, ...props }`, the functions in it referring to it as
/// `name`.
fn function_object(name: &str, function: Expr, props: Vec<(Ident, Expr)>) -> Expr {
    let span = function.span;
    let call = Ident {
        name: CALL_MEMBER.into(),
        span,
    };
    let mut props: Vec<(Ident, Expr)> = std::iter::once((call, function)).chain(props).collect();
    let self_name = format!("{SELF_PREFIX}{name}");
    let mut rename = Rename {
        from: name,
        to: &self_name,
    };
    for (_, value) in &mut props {
        rename.visit_expr(value);
    }
    Expr {
        kind: ExprKind::Object(props),
        span,
    }
}
