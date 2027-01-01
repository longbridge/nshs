//! Evolving arrays: `const a = [];` without a type annotation.
//!
//! As in TypeScript, the element type comes from what is later put into
//! the array: `a.push(x)`, `a.unshift(x)`, `a[i] = x` and `a = [...]`
//! (the common type of all of them, see `typeops::common_type`). The
//! statements from the declaration to the end of its block are checked
//! twice. The first pass (a *probe*, on a copy of the function's state)
//! starts the array as `never[]` and widens its element type at each of
//! these writes; its code and errors inside the probed statements are
//! discarded. The second pass checks the statements again with the
//! learned type as if it had been written as an annotation. One probe
//! covers all evolving arrays declared in the probed statements, including
//! nested blocks; functions inside them run their own probes.
//!
//! Unlike TypeScript, a read sees the final element type even before the
//! later writes (TypeScript narrows the type at each point). An array
//! nothing is put into is an error.

use crate::{
    diagnostics::Span,
    hir::{GlobalId, LocalId, Ty},
    syntax::ast,
    types::{Binding, Checker, FnCtx},
};

/// A variable holding an evolving array.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Slot {
    Local(LocalId),
    Global(GlobalId),
}

/// Whether `stmt` declares an evolving array: `let a = [];` without a
/// type annotation, or an evolving variable: `let x;` (its type is the
/// common type of the values assigned to it). The span identifies it.
pub(crate) fn evolving_decl(stmt: &ast::Stmt) -> Option<Span> {
    match &stmt.kind {
        ast::StmtKind::Let {
            ty: None,
            init: None,
            name,
            ..
        } => Some(name.span),
        ast::StmtKind::Let {
            ty: None,
            init: Some(init),
            ..
        } => match &init.kind {
            ast::ExprKind::Array(items) if items.is_empty() => Some(init.span),
            _ => None,
        },
        _ => None,
    }
}

/// The span covered by `stmts`.
fn range(stmts: &[ast::Stmt]) -> Option<Span> {
    Some(stmts.first()?.span.to(stmts.last()?.span))
}

impl Checker<'_> {
    /// Checks a statement list, probing evolving arrays first.
    pub(crate) fn check_stmts(
        &mut self,
        ctx: &mut FnCtx,
        stmts: &[ast::Stmt],
        out: &mut Vec<crate::types::hir::Stmt>,
    ) {
        // Function declarations are hoisted.
        let reordered: Vec<ast::Stmt>;
        let stmts = match crate::types::closure::hoist_order(stmts) {
            Some(order) => {
                reordered = order.into_iter().map(|i| stmts[i].clone()).collect();
                &reordered[..]
            }
            None => stmts,
        };
        let forward = crate::types::closure::forward_refs(stmts);
        for (i, s) in stmts.iter().enumerate() {
            if let ast::StmtKind::Using {
                name,
                ty,
                init,
                is_async,
            } = &s.kind
            {
                self.check_using_chain(
                    ctx,
                    name,
                    ty.as_ref(),
                    init,
                    *is_async,
                    s.span,
                    &stmts[i + 1..],
                    out,
                );
                return;
            }
            if !forward.first.is_empty() {
                for j in forward.before(stmts, i) {
                    if !ctx.forward.contains_key(&stmts[j].span) {
                        self.forward_declare(ctx, &stmts[j], out);
                    }
                }
            }
            self.probe_evolving(ctx, s, &stmts[i..]);
            // (The class of an object of static members is at the same place.)
            let declares = matches!(
                s.kind,
                ast::StmtKind::Let { .. }
                    | ast::StmtKind::LetPattern { .. }
                    | ast::StmtKind::Function(_)
            );
            match ctx.forward.get(&s.span).filter(|_| declares).cloned() {
                Some(locals) => self.forward_define(ctx, s, &locals, out),
                None => self.check_stmt(ctx, s, out),
            }
        }
    }

    /// The first pass for `decl`, when it declares an evolving array or
    /// variable: over `stmts`, those that may use it, with it.
    pub(crate) fn probe_evolving(
        &mut self,
        ctx: &mut FnCtx,
        decl: &ast::Stmt,
        stmts: &[ast::Stmt],
    ) {
        let Some(at) = evolving_decl(decl) else {
            return;
        };
        if ctx.probing || ctx.evolved.contains_key(&at) {
            return;
        }
        self.probe(ctx, range(stmts), |this, ctx| {
            let mut scratch = Vec::new();
            for s in stmts {
                this.check_stmt(ctx, s, &mut scratch);
            }
        });
    }

    /// Declares the variable or function of declaration `decl` before it,
    /// for a nested function in the statement being checked that refers to
    /// it: a boxed local of the type its declaration gives it (its
    /// annotations, or found by a probe), assigned at the declaration
    /// (unlike JavaScript, a function declaration referring to variables
    /// of its block cannot be called before it).
    /// Left undeclared (an error at the reference) when the type is not
    /// known there.
    fn forward_declare(
        &mut self,
        ctx: &mut FnCtx,
        decl: &ast::Stmt,
        out: &mut Vec<crate::types::hir::Stmt>,
    ) {
        let (kind, name, ty) = match &decl.kind {
            ast::StmtKind::Let {
                kind,
                name,
                ty,
                init: Some(init),
            } => {
                let ty = match ty {
                    Some(t) => Some(self.resolve_type_in(ctx, t)),
                    None => match &init.kind {
                        // (`new C()`, of a class that may use the variable.)
                        ast::ExprKind::New {
                            class, type_args, ..
                        } if type_args.is_empty() && self.is_plain_class(ctx, class) => {
                            let class = ast::TypeExpr::Named(class.clone());
                            Some(self.resolve_type_in(ctx, &class))
                        }
                        _ => self.self_referring_type(ctx, name, init),
                    },
                };
                (*kind, name, ty)
            }
            ast::StmtKind::Let {
                kind,
                name,
                ty: Some(ty),
                init: None,
            } => (*kind, name, Some(self.resolve_type_in(ctx, ty))),
            ast::StmtKind::Function(f) => {
                let ty = match &f.ret {
                    Some(r) if f.params.iter().all(|p| p.ty.is_some()) => {
                        let (params, _) = self.closure_param_types(&f.params, None);
                        let rest = f.params.last().is_some_and(|p| p.rest);
                        Some(Ty::func_rest(params, self.resolve_type(r), rest))
                    }
                    _ => {
                        let mut ty = None;
                        self.probe(ctx, Some(f.span), |this, ctx| {
                            let mut scratch = Vec::new();
                            this.check_nested_fn(ctx, f, &mut scratch);
                            if let Some(crate::types::hir::Stmt::Let { init, .. }) = scratch.last()
                            {
                                ty = Some(init.ty);
                            }
                        });
                        ty
                    }
                };
                (ast::LetKind::Const, &f.name, ty)
            }
            ast::StmtKind::LetPattern { kind, pattern, .. } => {
                let mut found = Vec::new();
                self.probe(ctx, Some(decl.span), |this, ctx| {
                    ctx.scopes.push(Default::default());
                    this.check_stmt(ctx, decl, &mut Vec::new());
                    let scope = ctx.scopes.pop().expect("a scope");
                    pattern.each_name(&mut |name| {
                        if let Some(Binding::Local { id, .. }) = scope.get(&name.name) {
                            found.push((name.clone(), ctx.locals[id.0 as usize].ty));
                        }
                    });
                });
                if found.iter().any(|(_, ty)| *ty == Ty::Error) {
                    return;
                }
                let mut locals = Vec::new();
                for (name, ty) in found {
                    let local = self.declare_missing(ctx, *kind, &name, ty, out);
                    locals.push((name, local));
                }
                ctx.forward.insert(decl.span, locals);
                return;
            }
            _ => return,
        };
        let Some(ty) = ty.filter(|t| {
            *t != Ty::Error
                && t.signature()
                    .is_none_or(|(_, r)| r != Ty::Error && r != Ty::Never)
        }) else {
            return;
        };
        let local = self.declare_missing(ctx, kind, name, ty, out);
        if let ast::StmtKind::Function(f) = &decl.kind {
            if !f.overloads.is_empty() {
                let sigs = self.resolve_overloads(&f.overloads);
                ctx.local_overloads.insert(local, sigs);
            }
            if let Some(p) = self.resolve_predicate(&f.params, f.ret.as_ref()) {
                ctx.local_predicates.insert(local, p);
            }
        }
        ctx.forward.insert(decl.span, vec![(name.clone(), local)]);
    }

    /// Declares `name` of type `ty`, `undefined` until its declaration runs,
    /// as `let x!: T`: a call before it is a `TypeError`.
    fn declare_missing(
        &mut self,
        ctx: &mut FnCtx,
        kind: ast::LetKind,
        name: &ast::Ident,
        ty: Ty,
        out: &mut Vec<crate::types::hir::Stmt>,
    ) -> LocalId {
        let local = ctx.add_local(&name.name, ty);
        self.declare_let(ctx, kind, name, local);
        let init = self.missing_value(ty, name.span);
        out.push(crate::types::hir::Stmt::Let { local, init });
        local
    }

    /// Whether `name` is a class without type parameters.
    fn is_plain_class(&mut self, ctx: &mut FnCtx, name: &ast::Ident) -> bool {
        match self.resolve_name(ctx, &name.name) {
            Some(Binding::Class(c)) => self.classes[c].type_params.is_empty(),
            _ => false,
        }
    }

    /// Checks declaration `decl` of names declared before it as `locals` (see
    /// [`Self::forward_declare`]): as written, then assigned to them.
    fn forward_define(
        &mut self,
        ctx: &mut FnCtx,
        decl: &ast::Stmt,
        locals: &[(ast::Ident, LocalId)],
        out: &mut Vec<crate::types::hir::Stmt>,
    ) {
        use crate::types::hir::{Expr, ExprKind, Place, Stmt};
        let mutable = match &decl.kind {
            // (Nothing more: it is set later.)
            ast::StmtKind::Let { init: None, .. } => return,
            ast::StmtKind::Let { kind, .. } | ast::StmtKind::LetPattern { kind, .. } => {
                *kind == ast::LetKind::Let
            }
            _ => false,
        };
        // (What it is initialized with may use the variable: found around it.)
        let scope = ctx.scopes.last_mut().expect("a scope");
        let around = (locals.iter())
            .filter_map(|(name, _)| Some((name.name.clone(), scope.remove(&name.name)?)))
            .collect();
        let at = ctx.scopes.len() - 1;
        ctx.scopes.insert(at, around);
        self.check_stmt(ctx, decl, out);
        ctx.scopes.remove(at);
        for (name, local) in locals {
            let scope = ctx.scopes.last().expect("a scope");
            let Some(Binding::Local { id, .. }) = scope.get(&name.name).copied() else {
                continue;
            };
            let local = *local;
            let ty = ctx.locals[local.0 as usize].ty;
            let value = Expr {
                kind: ExprKind::Load(Place::Local(id)),
                ty: ctx.locals[id.0 as usize].ty,
                span: name.span,
            };
            let value = self.coerce_value(ctx, value, ty);
            out.push(Stmt::Expr(Expr {
                kind: ExprKind::Assign {
                    place: Place::Local(local),
                    value: Box::new(value),
                },
                ty,
                span: decl.span,
            }));
            // (One variable: the functions before may set it.)
            if let Some(scope) = ctx.scopes.last_mut() {
                scope.insert(name.name.clone(), Binding::Local { id: local, mutable });
            }
        }
    }

    /// Runs the first pass `check` over the statements in `probed` on a
    /// copy of `ctx`, and records the element types it found in
    /// `ctx.evolved`.
    pub(crate) fn probe(
        &mut self,
        ctx: &mut FnCtx,
        probed: Option<Span>,
        check: impl FnOnce(&mut Self, &mut FnCtx),
    ) {
        crate::types::prof("evolve probe", || self.probe_(ctx, probed, check))
    }

    fn probe_(
        &mut self,
        ctx: &mut FnCtx,
        probed: Option<Span>,
        check: impl FnOnce(&mut Self, &mut FnCtx),
    ) {
        let snapshot = std::time::Instant::now();
        let mut copy = ctx.clone();
        copy.probing = true;
        copy.evolving.clear();
        copy.evolve_uses.clear();
        let before = self.before_check();
        crate::diagnostics::timing::add("evolve probe: snapshot", snapshot.elapsed());
        check(self, &mut copy);
        for &(slot, at) in &copy.evolving {
            let ty = match slot {
                Slot::Local(id) => Some(copy.locals[id.0 as usize].ty),
                Slot::Global(id) => self.globals[id.0 as usize].ty,
            };
            let Some(mut ty) = ty.filter(|t| *t != Ty::Never && t.elem() != Some(Ty::Never)) else {
                continue;
            };
            // (Used as an array type it does not convert to, `const ds =
            // []; ds.push({ ... }); f(ds)` with `f(ds: D[])`: that type, so
            // the values put into it are made as its elements; TypeScript
            // checks the array's type against it structurally.)
            if let Some(&(_, used)) = copy.evolve_uses.iter().find(|(s, _)| *s == slot) {
                if ty.elem().is_some() && !self.can_coerce_to(ty, used) {
                    ty = used;
                }
            }
            ctx.evolved.insert(at, ty);
        }
        let restore = std::time::Instant::now();
        self.undo_check(&before, probed);
        crate::diagnostics::timing::add("evolve probe: restore", restore.elapsed());
    }

    /// Drops the diagnostics added since `before` that are inside `range`
    /// (those of a first pass whose code is checked again); others (in
    /// generic instances it created) stay.
    pub(crate) fn drop_diags(&mut self, before: usize, range: Option<Span>) {
        let mut i = 0;
        self.diags.retain(|d| {
            i += 1;
            i <= before
                || match (d.span, range) {
                    (Some(s), Some(r)) => s.file != r.file || s.end <= r.start || s.start >= r.end,
                    _ => true,
                }
        });
    }

    /// The type of an evolving array or variable (`scalar`) identified by
    /// `at`: the learned type, `never[]` / `never` while probing, or `None`
    /// (not evolving).
    pub(crate) fn evolving_type(&mut self, ctx: &mut FnCtx, at: Span, scalar: bool) -> Option<Ty> {
        match ctx.evolved.remove(&at) {
            Some(t) => Some(t),
            None if ctx.probing && scalar => Some(Ty::Never),
            None if ctx.probing => Some(Ty::array(Ty::Never)),
            None => None,
        }
    }

    /// Whether `slot`, read before it is assigned, is a variable whose type
    /// is being found: `undefined` is of that type then.
    pub(crate) fn evolving_unset(&mut self, ctx: &mut FnCtx, slot: Slot) -> bool {
        if !ctx.evolving.iter().any(|(s, _)| *s == slot) {
            return false;
        }
        let ty = match slot {
            Slot::Local(id) => Some(&mut ctx.locals[id.0 as usize].ty),
            Slot::Global(id) => self.globals[id.0 as usize].ty.as_mut(),
        };
        if let Some(ty) = ty {
            *ty = match *ty {
                Ty::Never => Ty::Undefined,
                t => Ty::union([t, Ty::Undefined]),
            };
        }
        true
    }

    /// While probing: notes that `x`, if an evolving array, is used as the
    /// array type `target` (the first such use counts).
    pub(crate) fn note_evolving_use(
        &mut self,
        ctx: &mut FnCtx,
        x: &crate::types::hir::Expr,
        target: Ty,
    ) {
        if !ctx.probing || target.elem().is_none() || x.ty == target {
            return;
        }
        let slot = match &x.kind {
            crate::types::hir::ExprKind::Load(crate::types::hir::Place::Local(id)) => {
                Slot::Local(*id)
            }
            crate::types::hir::ExprKind::Load(crate::types::hir::Place::Global(id)) => {
                Slot::Global(*id)
            }
            _ => return,
        };
        if ctx.evolving.iter().any(|(s, _)| *s == slot)
            && !ctx.evolve_uses.iter().any(|(s, _)| *s == slot)
        {
            ctx.evolve_uses.push((slot, target));
        }
    }

    /// While probing: widens the element type of an evolving array that
    /// `e` puts values into.
    pub(crate) fn evolve(&mut self, ctx: &mut FnCtx, e: &ast::Expr) {
        // The target variable, and the values: elements, or whole arrays
        // (`true`).
        let (target, values): (&ast::Expr, Vec<(&ast::Expr, bool)>) = match &e.kind {
            ast::ExprKind::Call { callee, args, .. } => match &callee.kind {
                ast::ExprKind::Member {
                    object, property, ..
                } if property.name == "push" || property.name == "unshift" => (
                    object,
                    args.iter()
                        .map(|a| match &a.kind {
                            ast::ExprKind::Spread(inner) => (&**inner, true),
                            _ => (a, false),
                        })
                        .collect(),
                ),
                _ => return,
            },
            ast::ExprKind::Assign {
                op: None,
                target,
                value,
            } => match &target.kind {
                ast::ExprKind::Index { object, .. } => (object, vec![(&**value, false)]),
                _ => (target, vec![(&**value, true)]),
            },
            _ => return,
        };
        let ast::ExprKind::Ident(name) = &target.kind else {
            return;
        };
        let slot = match self.lookup(ctx, &name.name) {
            Some(Binding::Local { id, .. }) => Slot::Local(id),
            Some(Binding::Global { id, .. }) => Slot::Global(id),
            _ => return,
        };
        if !ctx.evolving.iter().any(|(s, _)| *s == slot) {
            return;
        }
        let current = match slot {
            Slot::Local(id) => ctx.locals[id.0 as usize].ty,
            Slot::Global(id) => self.globals[id.0 as usize].ty.unwrap_or(Ty::Error),
        };
        let Some(mut elem) = current.elem() else {
            // `let x;`: widened by assignments.
            let mut ty = current;
            for (v, whole) in values {
                if !whole {
                    continue;
                }
                let t = self.check_expr(ctx, v, None).ty;
                if t.is_value() {
                    ty = if ty == Ty::Never {
                        t
                    } else {
                        crate::types::typeops::common_type(ty, t)
                    };
                }
            }
            if ty != Ty::Error {
                match slot {
                    Slot::Local(id) => ctx.locals[id.0 as usize].ty = ty,
                    Slot::Global(id) => self.globals[id.0 as usize].ty = Some(ty),
                }
            }
            return;
        };
        for (v, whole) in values {
            let t = self.check_expr(ctx, v, None).ty;
            let t = if whole {
                match t.elem().or_else(|| crate::types::typeops::tuple_union(t)) {
                    Some(x) => x,
                    None => continue,
                }
            } else {
                t
            };
            if t.is_value() {
                elem = crate::types::typeops::common_type(elem, t);
            }
        }
        if elem == Ty::Error {
            return;
        }
        match slot {
            Slot::Local(id) => ctx.locals[id.0 as usize].ty = Ty::array(elem),
            Slot::Global(id) => self.globals[id.0 as usize].ty = Some(Ty::array(elem)),
        }
    }
}
