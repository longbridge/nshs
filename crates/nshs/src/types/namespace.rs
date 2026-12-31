//! Namespaces (M7.6).
//!
//! The syntax layer flattens `namespace N { ... }` into module items named
//! `N.x`. Names are looked up from the innermost enclosing namespace
//! outwards (`self.ns` is the namespace of the code being checked), and a
//! member access whose object names a namespace (`N.x`, `A.B.f(...)`) is
//! rewritten into the qualified name before checking.

use crate::{
    diagnostics::{codes, map::HashMap, names, Span},
    hir::{self, ExprKind, Place, Ty},
    syntax::ast,
    types::{
        destructure::prelude_call,
        expr::class_objects::BUILTIN_CLASSES,
        hir_build::{error_expr, mk, seq},
        prelude::PreludeFn,
        Binding, Checker, FnCtx, FuncId, FuncSource, GlobalInfo,
    },
};

/// The namespace of a qualified declaration name (`"A.B"` for `"A.B.f"`
/// or `"A.B.Box<A.T>"`).
pub(crate) fn ns_of(name: &str) -> String {
    let base = name.split('<').next().unwrap_or(name);
    base.rsplit_once('.')
        .map(|(ns, _)| ns.to_string())
        .unwrap_or_default()
}

/// The lookup namespace of top-level prelude code.
///
/// Prelude declarations keep their plain names (`Map`, `isNaN`, ...), so a
/// user declaration of the same name shadows them for user code: the
/// prelude's binding then moves to `#prelude.<name>`. Prelude code is
/// checked with this namespace, so its own references still find the
/// prelude's declarations first (see `declare_module_name`).
pub(crate) const PRELUDE_NS: &str = "#prelude";

pub(crate) use crate::syntax::ast::GLOBAL_NS;
use crate::syntax::ast::{GLOBAL_REF, PRELUDE_REF, ROOT_REF};

/// An identifier for the prelude's top-level declaration `name`, for code
/// the compiler synthesizes (user code may shadow `name`).
pub(crate) fn prelude_ident(name: &str, span: Span) -> ast::Ident {
    ast::Ident::prelude(name, span)
}

/// The lookup namespace of prelude code in namespace `ns`: [`PRELUDE_NS`]
/// at the top level, `#prelude:N` in namespace `N`. Lookups from it try
/// `N.x` first, then the prelude's shadowed `#prelude.x`, then `x` (never a
/// user declaration). Extension wrapper modules (`#mK`, also prelude files
/// for diagnostics) keep their own namespace.
fn prelude_scoped(ns: String) -> String {
    if ns.is_empty() {
        PRELUDE_NS.to_string()
    } else if ns.starts_with('#') {
        ns
    } else {
        format!("#prelude:{ns}")
    }
}

/// The name span of a declaration item.
pub(crate) fn item_name_span(item: &ast::Item) -> Option<Span> {
    match item {
        ast::Item::Function(f) => Some(f.name.span),
        ast::Item::Class(c) => Some(c.name.span),
        ast::Item::Interface(i) => Some(i.name.span),
        ast::Item::TypeAlias { name, .. } => Some(name.span),
        ast::Item::Enum(d) => Some(d.name.span),
        ast::Item::Stmt(s) => Some(s.span),
        ast::Item::Import(_) | ast::Item::Export(_) => None,
    }
}

/// The first name of a dotted one, and the rest. A local declaration's
/// (`#local3.E`) is one name.
fn split_head(name: &str) -> Option<(&str, &str)> {
    let (head, tail) = name.split_once('.')?;
    if !head.starts_with(names::LOCAL_NS) {
        return Some((head, tail));
    }
    let end = tail.find('.')?;
    let at = head.len() + 1 + end;
    Some((&name[..at], &name[at + 1..]))
}

/// Whether an object type with the members `wanted` has property `name`, as a
/// field or through accessors.
fn is_wanted(wanted: &[String], name: &str) -> bool {
    let accessor = names::getter(name);
    wanted.iter().any(|w| w == name || *w == accessor)
}

/// The accessors of an object literal's property `name` that is variable
/// `variable` of type `ty`, or a function (`constant`), which it refuses to
/// set.
fn accessors(
    name: &str,
    variable: &str,
    ty: Ty,
    constant: bool,
    span: Span,
) -> [(ast::Ident, ast::Expr); 2] {
    let ident = |name: String| ast::Ident { name, span };
    let expr = |kind| ast::Expr { kind, span };
    let named = |name: &str| Box::new(expr(ast::ExprKind::Ident(ident(name.to_owned()))));
    let lambda = |params, ret, body| {
        expr(ast::ExprKind::Lambda(Box::new(ast::Lambda {
            name: None,
            inferred_name: None,
            params,
            ret,
            body,
            is_arrow: true,
            is_async: false,
            is_generator: false,
            span,
        })))
    };
    let ty = ast::TypeExpr::Internal(ty.to_raw(), span);
    let value = ast::Param {
        name: ident("value".into()),
        ty: Some(ty.clone()),
        optional: false,
        default: None,
        rest: false,
        pattern: None,
        span,
    };
    let set = match constant {
        true => {
            let name = expr(ast::ExprKind::Str(variable.to_owned()));
            prelude_call("__refuseWrite", vec![name], span)
        }
        false => expr(ast::ExprKind::Assign {
            op: None,
            target: named(variable),
            value: named("value"),
        }),
    };
    let set = ast::Stmt {
        kind: ast::StmtKind::Expr(set),
        span,
    };
    let set = ast::LambdaBody::Block(ast::Block {
        stmts: vec![set].into(),
        span,
    });
    [
        (
            ident(names::getter(name)),
            lambda(Vec::new(), Some(ty), ast::LambdaBody::Expr(named(variable))),
        ),
        (ident(names::setter(name)), lambda(vec![value], None, set)),
    ]
}

/// What a module declares in its namespaces.
#[derive(Default)]
pub(crate) struct Declared {
    /// By statement (an index of the module's items), the one it is in.
    pub(crate) stmts: HashMap<usize, String>,
    of: HashMap<String, InNamespace>,
}

/// What is declared in a namespace.
#[derive(Default)]
struct InNamespace {
    /// The first declaration, also of those nested in it.
    first: Option<Span>,
    /// The first value of its own.
    first_value: Option<Span>,
    /// Whether it or one nested in it declares any value.
    has_values: bool,
}

impl Declared {
    pub(crate) fn of(module: &ast::Module) -> Self {
        let mut declared = Self::default();
        for (index, ns) in &module.stmt_ns {
            if let Some(item @ ast::Item::Stmt(_)) = module.items.get(*index) {
                declared.add(ns, item_name_span(item), true);
            }
            let known = declared.stmts.entry(*index);
            known.or_insert_with(|| ns.clone());
        }
        for item in &module.items {
            let is_value = matches!(
                item,
                ast::Item::Function(_) | ast::Item::Class(_) | ast::Item::Enum(_)
            );
            let ns = item_decl_ns(item);
            if !ns.is_empty() {
                declared.add(&ns, item_name_span(item), is_value);
            }
        }
        declared
    }

    /// Something, a value if `is_value`, is declared in `ns`.
    fn add(&mut self, ns: &str, span: Option<Span>, is_value: bool) {
        let first = |a: Option<Span>| a.into_iter().chain(span).min_by_key(|s| (s.file, s.start));
        let of = self.of.entry(ns.to_string()).or_default();
        if is_value {
            let all = of.first_value.into_iter().chain(span);
            of.first_value = all.min_by_key(|s| s.start);
        }
        let mut at = ns;
        loop {
            let of = self.of.entry(at.to_string()).or_default();
            of.first = first(of.first);
            of.has_values |= is_value;
            match at.rfind('.') {
                Some(i) => at = &at[..i],
                None => break,
            }
        }
    }
}

/// The namespace part of a declaration item's name.
fn item_decl_ns(item: &ast::Item) -> String {
    match item {
        ast::Item::Function(f) => ns_of(&f.name.name),
        ast::Item::Class(c) => ns_of(&c.name.name),
        ast::Item::Interface(i) => ns_of(&i.name.name),
        ast::Item::TypeAlias { name, .. } => ns_of(&name.name),
        ast::Item::Enum(d) => ns_of(&d.name.name),
        _ => String::new(),
    }
}

/// `f` of `ns.name`, a name looked up for almost every one in the program:
/// it is mostly made without allocating.
fn with_joined<R>(ns: &str, name: &str, f: impl FnOnce(&str) -> R) -> R {
    let mut buffer = [0; 128];
    let len = ns.len() + 1 + name.len();
    let Some(full) = buffer.get_mut(..len) else {
        return f(&format!("{ns}.{name}"));
    };
    full[..ns.len()].copy_from_slice(ns.as_bytes());
    full[ns.len()] = b'.';
    full[ns.len() + 1..].copy_from_slice(name.as_bytes());
    f(std::str::from_utf8(full).expect("made of two strings"))
}

impl Checker<'_> {
    /// What module `target` re-exports as `name` (`export { name } from`,
    /// `export * from`), followed through further re-exports: for names
    /// looked up before the re-exports are linked (types referring to
    /// them, `typeof import("m").f`).
    fn reexported(&self, target: &str, name: &str, depth: u32) -> Option<Binding> {
        if depth == 0 {
            return None;
        }
        for d in &self.ts_exports {
            if d.ns != target {
                continue;
            }
            let Some(src) = &d.module_ns else { continue };
            let local = match &d.all {
                None => match d.names.iter().find(|n| n.exported.name == name) {
                    Some(n) => n.local.name.as_str(),
                    None => continue,
                },
                Some(None) => name,
                Some(Some(_)) => continue,
            };
            let found = self
                .resolve_export(src, local)
                .or_else(|| self.reexported(src, local, depth - 1));
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// A module-level name: in `type_scope` first when looking up a type
    /// (`type_get`).
    fn scope_get(&self, key: &str) -> Option<&Binding> {
        if self.type_lookup.get() {
            if let Some(b) = self.type_scope.get(key) {
                return Some(b);
            }
        }
        self.module_scope.get(key)
    }

    /// [`Self::scope_get`] of `name` in namespace `ns`.
    fn scope_get_in(&self, ns: &str, name: &str) -> Option<&Binding> {
        with_joined(ns, name, |full| self.scope_get(full))
    }

    /// `name` as a type: as [`Self::module_get`], but a type that shares its
    /// name with a value (`interface Buffer` and `var Buffer`) is found.
    pub(crate) fn type_get(&self, name: &str) -> Option<Binding> {
        self.type_lookup.set(true);
        let b = self.module_get(name);
        self.type_lookup.set(false);
        b
    }

    /// Looks `name` up in the module scope, from the current namespace
    /// outwards.
    pub(crate) fn module_get(&self, name: &str) -> Option<Binding> {
        match self.module_binding(name)? {
            Binding::Class(c) => Some(Binding::Class(self.local_instance(c).unwrap_or(c))),
            b => Some(b),
        }
    }

    fn module_binding(&self, name: &str) -> Option<Binding> {
        // The compiler's own references to the prelude (`prelude_ident`).
        if let Some(rest) = name.strip_prefix(ROOT_REF) {
            return self.scope_get(rest).copied();
        }
        if let Some(rest) = name.strip_prefix(GLOBAL_REF) {
            return self.global_binding(rest);
        }
        if let Some(rest) = name.strip_prefix(PRELUDE_REF) {
            if let Some(b) = self.own_builtin("", rest) {
                return Some(b);
            }
            // Only a prelude declaration (never a user one of that name).
            return self
                .scope_get_in(PRELUDE_NS, rest)
                .or_else(|| {
                    self.prelude_names
                        .contains(rest)
                        .then(|| self.scope_get(rest))
                        .flatten()
                })
                .copied();
        }
        let (prelude, mut ns) = self.split_ns();
        if prelude {
            if let Some(b) = self.own_builtin(ns, name) {
                return Some(b);
            }
        }
        while !ns.is_empty() {
            if let Some(b) = self.scope_get_in(ns, name) {
                return Some(*b);
            }
            ns = ns.rsplit_once('.').map(|(p, _)| p).unwrap_or("");
        }
        if prelude {
            if let Some(b) = self.scope_get_in(PRELUDE_NS, name) {
                return Some(*b);
            }
        }
        if let Some(rest) = name.strip_prefix("#host#") {
            if let Some((idx_str, member)) = rest.split_once('.') {
                if !member.contains('.') {
                    if let Ok(i) = idx_str.parse::<usize>() {
                        return self.host_member_in(&self.host_namespaces[i], member);
                    }
                }
            }
            return None;
        }
        if let Some((head, tail)) = split_head(name) {
            // `#mK.prop` from outside `#mK` (produced by `ns_rewrite`)
            // resolves against module exports first (aliases, re-exports,
            // `default`).
            if !tail.contains('.') && self.ns != head {
                if let Some(b) = self.resolve_export(head, tail) {
                    return Some(b);
                }
            }
            if let Some(b) = self.scope_get(name) {
                return Some(*b);
            }
            // Resolve through namespace aliases (`M.Type`, `B.sub.Type`,
            // `new M.Vec()`, or host module namespace `fs.Stats`).
            // (Not a type that has the name of the namespace.)
            let of_type = self.type_lookup.replace(false);
            let head_binding = self.module_get(head);
            self.type_lookup.set(of_type);
            let head_ns = head_binding.and_then(|b| match b {
                Binding::Namespace(i) => Some(Binding::Namespace(i)),
                b => self.merged_ns(b).map(Binding::Namespace),
            });
            match head_ns.or_else(|| self.module_get(head)) {
                Some(Binding::Namespace(i)) => {
                    let mut cur = self.module.namespaces[i].clone();
                    let mut parts = tail.split('.').peekable();
                    while let Some(seg) = parts.next() {
                        let b = self
                            .resolve_export(&cur, seg)
                            .or_else(|| self.reexported(&cur, seg, 8))?;
                        if parts.peek().is_none() {
                            return Some(b);
                        }
                        match b {
                            Binding::Namespace(j) => cur = self.module.namespaces[j].clone(),
                            Binding::HostNamespace(j) => {
                                let rest: Vec<&str> = parts.collect();
                                if rest.len() == 1 {
                                    return self.host_member_in(&self.host_namespaces[j], rest[0]);
                                }
                                return None;
                            }
                            _ => return None,
                        }
                    }
                }
                Some(Binding::HostNamespace(i)) if !tail.contains('.') => {
                    return self.host_member_in(&self.host_namespaces[i], tail);
                }
                _ => {}
            }
            return None;
        }
        // The root module's own names are not the other files': these see
        // the global (or the prelude's) of that name.
        // (What its functions declare, `#local…`, is its own.)
        let elsewhere = self.ns.starts_with('#') && !self.ns.starts_with(names::LOCAL_NS);
        if !prelude && elsewhere && self.root_names.contains(name) {
            return self
                .scope_get_in(GLOBAL_NS, name)
                .or_else(|| self.scope_get_in(PRELUDE_NS, name))
                .copied();
        }
        let b = self.scope_get(name).copied();
        // Prelude code never sees user declarations (only its own and the
        // host's globals), so built-in names it relies on stay built in.
        if prelude && !self.prelude_names.contains(name) && !matches!(b, Some(Binding::Host(_))) {
            return None;
        }
        b
    }

    /// The function `name` is for the prelude's code in namespace `ns`, one
    /// that is a variable for the program ([`ast::Module::replaced`]).
    fn own_builtin(&self, mut ns: &str, name: &str) -> Option<Binding> {
        if self.module.replaced.is_empty() {
            return None;
        }
        loop {
            let full = match ns.is_empty() {
                true => name.to_owned(),
                false => format!("{ns}.{name}"),
            };
            if self.module.replaced.contains(&full) {
                return self.scope_get(&names::builtin(&full)).copied();
            }
            if ns.is_empty() {
                return None;
            }
            ns = ns.rsplit_once('.').map(|(p, _)| p).unwrap_or("");
        }
    }

    /// The value that property `name` of the global object is, one known
    /// when the program is compiled.
    fn global_binding(&self, name: &str) -> Option<Binding> {
        let of = |ns: &str| self.scope_get_in(ns, name);
        // (What the root module declares or imports is its own.)
        let own = self.root_names.contains(name) || self.imported_locals.contains(name);
        let b = match own {
            true => of(GLOBAL_NS).or_else(|| of(PRELUDE_NS))?,
            false => self.scope_get(name)?,
        };
        let internal = name.starts_with("__") && self.prelude_names.contains(name);
        let value = !matches!(
            b,
            Binding::Interface(_) | Binding::Alias(_) | Binding::HostClass(_)
        );
        (value && !internal).then_some(*b)
    }

    /// Whether `span` lies in a prelude source file.
    pub(crate) fn in_prelude(&self, span: Span) -> bool {
        self.module.prelude_files.contains(&span.file)
    }

    /// Whether `span` lies in the prelude, a module of the embedder's or a
    /// global file of its own.
    pub(crate) fn in_library(&self, span: Span) -> bool {
        self.in_prelude(span) || self.module.host_globals.contains(&span.file)
    }

    /// Whether the code being checked is prelude code, and its namespace
    /// proper (see [`prelude_scoped`]).
    fn split_ns(&self) -> (bool, &str) {
        if self.ns == PRELUDE_NS {
            (true, "")
        } else if let Some(ns) = self.ns.strip_prefix("#prelude:") {
            (true, ns)
        } else {
            (false, self.ns.as_str())
        }
    }

    /// The lookup namespace of a declaration named `name` at `span`
    /// (prelude declarations are marked, see [`prelude_scoped`]).
    pub(crate) fn decl_ns(&self, name: &str, span: Option<Span>) -> String {
        let mut ns = ns_of(name);
        // (What a function with properties refers to by its name is not
        // itself, but the object.)
        if ns == names::EXPANDO_NS || ns.ends_with(&format!(".{}", names::EXPANDO_NS)) {
            ns = ns_of(&ns);
        }
        self.scoped_ns(ns, span)
    }

    /// `ns`, marked as prelude code if `span` is in the prelude.
    fn scoped_ns(&self, ns: String, span: Option<Span>) -> String {
        if span.is_some_and(|s| self.in_prelude(s)) {
            prelude_scoped(ns)
        } else if ns.is_empty() && span.is_some_and(|s| self.module.global_files.contains(&s.file))
        {
            GLOBAL_NS.to_string()
        } else {
            ns
        }
    }

    /// Looks a top-level prelude declaration up by name, even when user code
    /// shadows it (for the compiler's own references to the prelude).
    pub(crate) fn prelude_get(&self, name: &str) -> Option<Binding> {
        with_joined(PRELUDE_NS, name, |full| self.module_scope.get(full))
            .or_else(|| self.module_scope.get(name))
            .copied()
    }

    /// The binding of a top-level declaration by its own name identifier.
    pub(crate) fn decl_binding(&self, name: &ast::Ident) -> Option<Binding> {
        if self.in_prelude(name.span) {
            self.prelude_get(&name.name)
        } else if self.module.global_files.contains(&name.span.file) {
            with_joined(GLOBAL_NS, &name.name, |full| self.module_scope.get(full))
                .or_else(|| self.module_scope.get(&name.name))
                .copied()
        } else {
            self.module_scope.get(&name.name).copied()
        }
    }

    /// The lookup namespace of class `idx`'s code.
    pub(crate) fn class_ns(&self, idx: usize) -> String {
        let item = self.classes[idx].item;
        self.decl_ns(
            &self.classes[idx].name,
            self.module.items.get(item).and_then(item_name_span),
        )
    }

    /// The lookup namespace of interface `idx`'s code.
    pub(crate) fn iface_ns(&self, idx: usize) -> String {
        if let Some(ns) = self.anon_iface_ns.get(&idx) {
            return ns.clone();
        }
        let root = self.ifaces[idx].template.unwrap_or(idx);
        let ns = ns_of(&self.ifaces[idx].name);
        if self.prelude_ifaces.contains(&root) {
            prelude_scoped(ns)
        } else {
            ns
        }
    }

    /// The namespace what is at `span` is looked up in, if it is not the
    /// current one's module: that of a module adding to an interface of
    /// another (`declare module "x" { interface I { ... } }`).
    pub(crate) fn augmenting_ns(&self, span: Span) -> Option<String> {
        let (_, ns) = (self.module.augmenting.iter()).find(|(file, _)| *file == span.file)?;
        let current = self.ns.split('.').next().unwrap_or_default();
        (current.starts_with("#m") && current != ns).then(|| ns.clone())
    }

    /// Runs `f` with `ns` as the current namespace.
    pub(crate) fn with_ns<R>(&mut self, ns: String, f: impl FnOnce(&mut Self) -> R) -> R {
        let saved = std::mem::replace(&mut self.ns, ns);
        let r = f(self);
        self.ns = saved;
        r
    }

    /// The namespace a function was declared in.
    pub(crate) fn func_ns(&self, id: FuncId) -> String {
        match self.funcs[id.0 as usize].source {
            FuncSource::Function(i) => match &self.module.items[i] {
                ast::Item::Function(_) => self.item_ns(i),
                _ => String::new(),
            },
            FuncSource::Method { class, .. }
            | FuncSource::AbstractMethod { class, .. }
            | FuncSource::Ctor { class } => self.class_ns(class),
            FuncSource::Defaults { target, .. } => self.func_ns(target),
            FuncSource::Synthesized => self.ns.clone(),
        }
    }

    /// The namespace of the module item `index`.
    pub(crate) fn item_ns(&self, index: usize) -> String {
        let module = self.module;
        let item = &module.items[index];
        let span = item_name_span(item);
        match item {
            ast::Item::Function(f) => self.decl_ns(&f.name.name, span),
            ast::Item::Class(c) => self.decl_ns(&c.name.name, span),
            ast::Item::Interface(i) => self.decl_ns(&i.name.name, span),
            ast::Item::TypeAlias { name, .. } => self.decl_ns(&name.name, span),
            ast::Item::Enum(d) => self.decl_ns(&d.name.name, span),
            ast::Item::Stmt(_) => {
                let ns = self.declared_in.stmts.get(&index);
                self.scoped_ns(ns.cloned().unwrap_or_default(), span)
            }
            ast::Item::Import(_) | ast::Item::Export(_) => String::new(),
        }
    }

    /// Namespace `i` used as a value (`const m = N`): an object of the
    /// values it exports, `{ f: N.f, x: N.x, Inner: N.Inner }` (functions,
    /// variables, classes and nested namespaces; a new object each time).
    pub(crate) fn namespace_value(
        &mut self,
        ctx: &mut FnCtx,
        i: usize,
        expected: Option<Ty>,
        span: Span,
    ) -> hir::Expr {
        let ns = &self.module.namespaces[i];
        let whole = expected.is_none_or(|t| t.is_dynamic());
        // (As a type with some of its functions: a new object, unless these
        // are variables.)
        let prefix = format!("{ns}.");
        let of_prelude = self.prelude_get(ns) == Some(Binding::Namespace(i));
        let mut variables = self.module.replaced.iter().chain(&self.module.refused);
        let one = match of_prelude {
            true => whole || variables.any(|q| q.starts_with(&prefix)),
            false => whole && self.ns_instantiated(ns),
        };
        if one {
            let mut value = self.prelude_object(ctx, i, span);
            if !whole {
                value = self.coerce(value, Ty::Any);
            }
            return match expected {
                Some(t) => self.coerce(value, t),
                None => value,
            };
        }
        self.namespace_object(ctx, i, expected, span)
    }

    /// The namespace of the prelude that is a function too (`String`), if
    /// `name` is one's.
    pub(crate) fn function_namespace(&mut self, ctx: &FnCtx, name: &str) -> Option<usize> {
        let own = matches!(self.lookup(ctx, name), Some(f @ Binding::Func(_)) if self.prelude_get(name) == Some(f));
        let mut all = self.module.namespaces.iter();
        own.then(|| all.position(|ns| ns == name))?
    }

    /// Namespace `i` of the prelude as a value: one object, made where it is
    /// used first.
    pub(crate) fn prelude_object(&mut self, ctx: &mut FnCtx, i: usize, span: Span) -> hir::Expr {
        let object = self.namespace_object(ctx, i, None, span);
        self.one_object(i, object, span)
    }

    /// `object`, that of namespace `i`: made where it is used first.
    fn one_object(&mut self, i: usize, object: hir::Expr, span: Span) -> hir::Expr {
        let ty = object.ty;
        if ty == Ty::Error {
            return object;
        }
        let (made, global) = match self.namespace_objects.get(&i) {
            Some(&globals) => globals,
            None => {
                let ns = self.module.namespaces[i].clone();
                let mut add = |what: &str, ty: Ty| {
                    self.globals.push(GlobalInfo {
                        name: format!("#{what}#{ns}"),
                        ty: Some(ty),
                        span: Span::default(),
                        maybe_unset: false,
                    });
                    hir::GlobalId(self.globals.len() as u32 - 1)
                };
                let globals = (add("made", Ty::Bool), add("object", ty));
                self.namespace_objects.insert(i, globals);
                globals
            }
        };
        let load = |g, ty| mk(ExprKind::Load(Place::Global(g)), ty, span);
        let init = |global, init| hir::Stmt::InitGlobal { global, init };
        let yes = mk(ExprKind::Const(hir::Const::Bool(true)), Ty::Bool, span);
        let object = self.coerce(object, self.globals[global.0 as usize].ty.unwrap_or(ty));
        let ty = object.ty;
        let mut first = vec![init(global, object), init(made, yes)];
        let ns = self.module.namespaces[i].clone();
        if BUILTIN_CLASSES.contains(&ns.as_str()) {
            let args = vec![Self::str_const(&ns, span), load(global, ty)];
            let noted = self.call_prelude_fn_hir(PreludeFn::UseBuiltin, &[], args, span);
            first.push(hir::Stmt::Expr(noted));
        }
        let kind = ExprKind::Cond {
            cond: Box::new(load(made, Ty::Bool)),
            then: Box::new(load(global, ty)),
            else_: Box::new(seq(first, load(global, ty), ty, span)),
        };
        mk(kind, ty, span)
    }

    /// An object of the values namespace `i` exports.
    fn namespace_object(
        &mut self,
        ctx: &mut FnCtx,
        i: usize,
        expected: Option<Ty>,
        span: Span,
    ) -> hir::Expr {
        let ns = self.module.namespaces[i].clone();
        // As in TypeScript (TS2708), a namespace with only types is no value.
        if !self.ns_instantiated(&ns) {
            self.error(
                codes::UNRESOLVED_NAME,
                format!("namespace `{ns}` has only types and cannot be used as a value"),
                span,
            );
            return error_expr(span);
        }
        let prefix = format!("{ns}.");
        // (`String`, `Array`: functions too, and what `new` calls.)
        let mut props = Vec::new();
        let whole = expected.is_none_or(|t| t.is_dynamic());
        let builtin = self.prelude_get(&ns) == self.module_get(&ns);
        let marker = |name: &str, value| {
            let name = name.to_owned();
            (ast::Ident { name, span }, ast::Expr { kind: value, span })
        };
        if whole && self.is_prelude_namespace(&ns) {
            props.push(marker(names::BUILTIN_MEMBER, ast::ExprKind::Bool(true)));
            if self.prelude_get(&names::builtin(&ns)).is_none() {
                props.push(marker("@@toStringTag", ast::ExprKind::Str(ns.clone())));
            }
        }
        if whole && builtin {
            for (member, function) in [
                (ast::CALL_MEMBER, names::builtin(&ns)),
                (names::NEW_MEMBER, format!("__new{ns}")),
                ("#hasInstance", format!("__instanceOf{ns}")),
            ] {
                if self.prelude_get(&function).is_some() {
                    let name = member.to_owned();
                    let function = ast::Ident::prelude(&function, span);
                    props.push((
                        ast::Ident { name, span },
                        ast::Expr {
                            kind: ast::ExprKind::Ident(function),
                            span,
                        },
                    ));
                }
            }
            props.push(marker(names::NAMESPACE_MEMBER, ast::ExprKind::Bool(true)));
        }
        let members: Vec<String> = self
            .module
            .ns_exports
            .iter()
            .filter_map(|q| q.strip_prefix(&prefix))
            .filter(|m| !m.contains('.'))
            .map(str::to_string)
            .collect();
        // Against an expected object type, only the members it has (a
        // namespace is not a fresh object literal: no excess properties).
        let wanted: Option<Vec<String>> =
            expected
                .and_then(|t| self.members_of(t.non_null()))
                .map(|ms| {
                    ms.fields
                        .iter()
                        .map(|f| f.0.clone())
                        .chain(ms.methods.iter().map(|m| m.0.clone()))
                        .collect()
                });
        for m in members {
            if wanted.as_ref().is_some_and(|w| !is_wanted(w, &m)) {
                continue;
            }
            let q = format!("{prefix}{m}");
            let Some(found) = self.module_get(&q) else {
                continue;
            };
            let ident = |name: String| ast::Ident { name, span };
            // (A variable in the place of one of the prelude's functions, or
            // one that cannot have a variable.)
            let replaced = self.module.replaced.contains(&q);
            if let Binding::Global { id, mutable: true } = found {
                if !self.in_prelude(self.globals[id.0 as usize].span) {
                    props.extend(self.variable_accessors(ctx, &m, &q, span));
                    continue;
                }
            }
            if replaced || whole && self.module.refused.contains(&q) {
                let ty = match found {
                    Binding::Global { id, .. } => self.globals[id.0 as usize].ty,
                    _ => None,
                };
                props.extend(accessors(&m, &q, ty.unwrap_or(Ty::Any), !replaced, span));
                continue;
            }
            // (A generic function of the one object it is for all: of any
            // type.)
            let generic = match found {
                Binding::Func(f) => !self.funcs[f.0 as usize].type_params.is_empty(),
                _ => false,
            };
            let mut value = ast::Expr {
                kind: ast::ExprKind::Ident(ident(q)),
                span,
            };
            if whole && builtin && generic {
                value.kind = ast::ExprKind::As {
                    expr: Box::new(value.clone()),
                    ty: ast::TypeExpr::Internal(Ty::Any.to_raw(), span),
                };
            }
            props.push((ident(m), value));
        }
        let obj = ast::Expr {
            kind: ast::ExprKind::Object(props),
            span,
        };
        self.check_expr(ctx, &obj, expected)
    }

    /// The accessors of property `name` of the object of a namespace, whose
    /// variable `variable` it is.
    fn variable_accessors(
        &mut self,
        ctx: &mut FnCtx,
        name: &str,
        variable: &str,
        span: Span,
    ) -> [(ast::Ident, ast::Expr); 2] {
        let read = ast::Expr {
            kind: ast::ExprKind::Ident(ast::Ident {
                name: variable.to_owned(),
                span,
            }),
            span,
        };
        let (value, _) = self.speculate(|c| c.check_expr(ctx, &read, None));
        accessors(name, variable, value.ty, false, span)
    }

    /// Module namespace `ns` (`import * as m`, `import("./m")`) used as a
    /// value: an object of the values the module gives (its top-level
    /// variables, functions and classes, its export aliases and default),
    /// only those an expected object type has.
    pub(crate) fn module_namespace_value(
        &mut self,
        ctx: &mut FnCtx,
        ns: &str,
        expected: Option<crate::hir::Ty>,
        span: Span,
    ) -> hir::Expr {
        // (One object of all its values.)
        let index = (self.module.namespaces.iter()).position(|n| n == ns);
        let whole = expected.is_none_or(|t| t.is_dynamic());
        if let Some(i) = index.filter(|_| whole) {
            let object = self.module_object(ctx, ns, None, span);
            if object.ty == Ty::Error {
                return object;
            }
            let object = self.one_object(i, object, span);
            return match expected {
                Some(t) => self.coerce(object, t),
                None => object,
            };
        }
        self.module_object(ctx, ns, expected, span)
    }

    fn module_object(
        &mut self,
        ctx: &mut FnCtx,
        ns: &str,
        expected: Option<crate::hir::Ty>,
        span: Span,
    ) -> hir::Expr {
        let prefix = format!("{ns}.");
        let mut members: Vec<String> = self
            .module_scope
            .keys()
            .filter_map(|k| k.strip_prefix(&prefix))
            .filter(|m| !m.contains('.') && !m.starts_with('#'))
            // (Nor what a module of the standard library keeps to itself.)
            .filter(|m| ns.starts_with("#m") || !m.starts_with('_'))
            .filter(|m| {
                let q = format!("{prefix}{m}");
                !self.imported_locals.contains(&q)
                    && (self.module_scope.get(&q)).is_none_or(|&b| self.is_exported(ns, &q, b))
            })
            .map(str::to_string)
            .collect();
        for (t, n) in self.module_exports.keys() {
            if t == ns && !members.contains(n) {
                members.push(n.clone());
            }
        }
        if self.module.default_exports.iter().any(|(t, _)| t == ns)
            && !members.iter().any(|m| m == "default")
        {
            members.push("default".into());
        }
        members.sort();
        let wanted: Option<Vec<String>> =
            expected
                .and_then(|t| self.members_of(t.non_null()))
                .map(|ms| {
                    ms.fields
                        .iter()
                        .map(|f| f.0.clone())
                        .chain(ms.methods.iter().map(|m| m.0.clone()))
                        .collect()
                });
        let mut props = Vec::new();
        for m in members {
            if wanted.as_ref().is_some_and(|w| !is_wanted(w, &m)) {
                continue;
            }
            let q = format!("{prefix}{m}");
            // Values only.
            let value = matches!(
                self.module_get(&q),
                Some(
                    Binding::Global { .. }
                        | Binding::Class(_)
                        | Binding::Host(_)
                        | Binding::Enum(_)
                        | Binding::Func(_),
                )
            );
            if !value {
                continue;
            }
            let ident = |name: String| ast::Ident { name, span };
            // (Not those with errors, reported where they are declared: the
            // others still read from the namespace.)
            let read = ast::Expr {
                kind: ast::ExprKind::Ident(ident(q.clone())),
                span,
            };
            let (x, d) = self.speculate(|c| c.check_expr(ctx, &read, None));
            let here = d
                .iter()
                .any(|e| e.severity == crate::diagnostics::Severity::Error && e.span == Some(span));
            if here || x.ty == crate::hir::Ty::Error {
                continue;
            }
            if let Some(Binding::Global { mutable: true, .. }) = self.module_get(&q) {
                props.extend(self.variable_accessors(ctx, &m, &q, span));
                continue;
            }
            props.push((
                ident(m),
                ast::Expr {
                    kind: ast::ExprKind::Ident(ident(q)),
                    span,
                },
            ));
        }
        let obj = ast::Expr {
            kind: ast::ExprKind::Object(props),
            span,
        };
        self.check_expr(ctx, &obj, expected)
    }

    /// The type of namespace `b`, `name`, itself (`typeof N`): that of the
    /// object it is as a value.
    pub(crate) fn namespace_type(&mut self, b: Binding, name: &ast::Ident) -> crate::hir::Ty {
        let Binding::Namespace(i) = b else {
            return crate::hir::Ty::Error;
        };
        let span = name.span;
        // (Named by a type of its own members: not known then.)
        let found = match self.namespace_types.get(&i) {
            Some(&t) => t,
            None => {
                self.namespace_types.insert(i, None);
                let ns = self.module.namespaces[i].clone();
                let found = self.type_in_module(|this, ctx| {
                    let value = match ns.starts_with('#') {
                        true => this.module_namespace_value(ctx, &ns, None, span),
                        false => this.namespace_value(ctx, i, None, span),
                    };
                    value.ty
                });
                self.namespace_types.insert(i, found);
                found
            }
        };
        found.unwrap_or_else(|| {
            let what = format!("`typeof {}`, which its own members use", name.name);
            self.error(codes::NOT_IMPLEMENTED, what, span);
            crate::hir::Ty::Error
        })
    }

    /// Whether the standard library declares namespace `ns`.
    fn is_prelude_namespace(&self, ns: &str) -> bool {
        let of = |item: &&ast::Item| item_decl_ns(item) == ns;
        let first = self.module.items.iter().find(of);
        first
            .and_then(item_name_span)
            .is_some_and(|span| self.in_prelude(span))
    }

    /// Whether namespace `ns` (or a nested one) declares any value.
    fn ns_instantiated(&self, ns: &str) -> bool {
        self.declared_in.of.get(ns).is_some_and(|d| d.has_values)
    }

    /// The namespace merged with function, class or enum `b`, if any.
    pub(crate) fn merged_ns(&self, b: Binding) -> Option<usize> {
        self.ns_merges
            .iter()
            .find(|(m, _)| *m == b)
            .map(|(_, i)| *i)
    }

    /// Declaration merging: binds `name` to a function, class or enum and
    /// the namespace of the same name together. Returns whether `binding`
    /// was merged (and so declared).
    pub(crate) fn merge_namespace(&mut self, name: &ast::Ident, binding: Binding) -> bool {
        let Some(Binding::Namespace(i)) = self.module_scope.get(&name.name).copied() else {
            return false;
        };
        // Only the namespace declared with this very name (not a module
        // namespace import `import * as f from ...`).
        // A variable merges with a namespace that declares only types (as
        // in TypeScript, where such a namespace is no value).
        let type_only_with_var = matches!(binding, Binding::Global { .. })
            && self.first_ns_value_span(&name.name).is_none();
        if self.module.namespaces[i] != name.name
            || !(type_only_with_var
                || matches!(
                    binding,
                    Binding::Func(_) | Binding::Class(_) | Binding::Enum(_)
                ))
        {
            return false;
        }
        // As in TypeScript, a namespace with values must come after the
        // function or class it is merged with (TS2434).
        if !matches!(binding, Binding::Enum(_)) {
            if let Some(first) = self.first_ns_value_span(&name.name) {
                if first.file == name.span.file && first.start < name.span.start {
                    self.error(
                        codes::DUPLICATE,
                        format!("a namespace merged with `{}` must come after it", name.name),
                        first,
                    );
                }
            }
        }
        self.module_scope.insert(name.name.clone(), binding);
        self.ns_merges.push((binding, i));
        // Imports and re-exports linked before the function was declared
        // refer to the namespace alone.
        let ns = Binding::Namespace(i);
        for b in self
            .module_scope
            .values_mut()
            .chain(self.module_exports.values_mut())
        {
            if *b == ns {
                *b = binding;
            }
        }
        true
    }

    /// A namespace merged with a class or enum may not declare a member
    /// with the name of a static member / enum member (TS2300).
    pub(crate) fn check_ns_merge_clashes(&mut self) {
        let mut clashes = Vec::new();
        for &(b, i) in &self.ns_merges {
            let ns = &self.module.namespaces[i];
            let names: Vec<ast::Ident> = match b {
                Binding::Class(c) => {
                    let d = self.class_decl(c);
                    d.fields
                        .iter()
                        .filter(|f| f.is_static)
                        .map(|f| f.name.clone())
                        .chain(
                            d.methods
                                .iter()
                                .filter(|m| m.is_static)
                                .map(|m| m.name.clone()),
                        )
                        .collect()
                }
                Binding::Enum(e) => {
                    let name = &self.enums[e].name;
                    let module = self.module;
                    module
                        .items
                        .iter()
                        .find_map(|item| match item {
                            ast::Item::Enum(d) if d.name.name == *name => {
                                Some(d.members.iter().map(|(m, _)| m.clone()).collect())
                            }
                            _ => None,
                        })
                        .unwrap_or_default()
                }
                _ => Vec::new(),
            };
            for m in names {
                if self.module_scope.contains_key(&format!("{ns}.{}", m.name)) {
                    clashes.push(m);
                }
            }
        }
        for m in clashes {
            self.error(
                codes::DUPLICATE,
                format!("`{}` is declared more than once", m.name),
                m.span,
            );
        }
    }

    /// The span of the first declaration in namespace `ns` (or a nested
    /// one).
    pub(crate) fn first_ns_member_span(&self, ns: &str) -> Option<Span> {
        self.declared_in.of.get(ns)?.first
    }

    /// The span of the first value declared directly in namespace `ns`.
    fn first_ns_value_span(&self, ns: &str) -> Option<Span> {
        self.declared_in.of.get(ns)?.first_value
    }

    /// The qualified name of the namespace `e` refers to, if any; `true`
    /// when `e` names a function, class or enum merged with it.
    fn ns_path_merged(&mut self, ctx: &mut FnCtx, e: &ast::Expr) -> Option<(String, bool)> {
        if let ast::ExprKind::Ident(id) = &e.kind {
            let b = self.lookup(ctx, &id.name)?;
            if let Some(i) = self.merged_ns(b) {
                return Some((self.module.namespaces[i].clone(), true));
            }
        }
        self.ns_path(ctx, e).map(|ns| (ns, false))
    }

    /// The qualified name of the namespace `e` refers to, if any.
    fn ns_path(&mut self, ctx: &mut FnCtx, e: &ast::Expr) -> Option<String> {
        match &e.kind {
            ast::ExprKind::Ident(id) => match self.lookup(ctx, &id.name)? {
                Binding::Namespace(i) => Some(self.module.namespaces[i].clone()),
                Binding::HostNamespace(i) => Some(format!("#host#{i}")),
                b => self.merged_ns(b).map(|i| self.module.namespaces[i].clone()),
            },
            ast::ExprKind::Member {
                object,
                property,
                optional: false,
            } => {
                let outer = self.ns_path(ctx, object)?;
                match self.resolve_export(&outer, &property.name) {
                    Some(Binding::Namespace(i)) => Some(self.module.namespaces[i].clone()),
                    Some(Binding::HostNamespace(i)) => Some(format!("#host#{i}")),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// `N.x` (also as the callee of a call) with `N` a namespace: the same
    /// expression with `N.x` as a qualified name.
    pub(crate) fn ns_rewrite(&mut self, ctx: &mut FnCtx, e: &ast::Expr) -> Option<ast::Expr> {
        if let Some(member) = self.member_of_statics(ctx, e) {
            return Some(member);
        }
        if self.static_index {
            if let Some(entry) = self.static_index_entry(ctx, e) {
                return Some(entry);
            }
        }
        if self.module.namespaces.is_empty() && self.host_namespaces.is_empty() {
            return None;
        }
        let kind = match &e.kind {
            ast::ExprKind::Member {
                object,
                property,
                optional,
            } => match self.ns_path_merged(ctx, object).filter(|(ns, merged)| {
                // (`Array.prototype`: of the class, not the prelude's
                // functions of that name.)
                if property.name == "prototype" && self.resolve_export(ns, "prototype").is_none() {
                    return false;
                }
                // `f.x` on a merged function / class / enum is a namespace
                // member only if the namespace has `x` (else e.g. a static
                // member or an enum member); on a function, any `x` but the
                // function object's own properties (reported as missing
                // from the namespace).
                !*merged
                    || self.resolve_export(ns, &property.name).is_some()
                    || (matches!(self.module_get(ns), Some(Binding::Func(_)))
                        && !matches!(
                            property.name.as_str(),
                            "name" | "length" | "call" | "apply" | "bind" | "toString"
                        ))
            }) {
                Some((ns, _)) => ast::ExprKind::Ident(ast::Ident {
                    name: format!("{ns}.{}", property.name),
                    span: e.span,
                }),
                None => ast::ExprKind::Member {
                    object: Box::new(self.ns_rewrite(ctx, object)?),
                    property: property.clone(),
                    optional: *optional,
                },
            },
            ast::ExprKind::Call {
                optional,
                callee,
                type_args,
                args,
            } => ast::ExprKind::Call {
                optional: *optional,
                callee: Box::new(self.ns_rewrite(ctx, callee)?),
                type_args: type_args.clone(),
                args: args.clone(),
            },
            _ => return None,
        };
        Some(ast::Expr { kind, span: e.span })
    }
}
