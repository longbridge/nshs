//! Overload resolution for functions, instance methods, static methods, and
//! generic functions/methods.

use std::rc::Rc;

use crate::{
    diagnostics::{
        codes,
        map::{HashMap, HashSet},
        Diagnostic, Severity, Span,
    },
    hir::{self as hir, ExprKind, FuncId, Ty, TyKind},
    syntax::ast,
    types::{
        class::{GenericMethod, MethodInfo},
        closure::Context,
        generics::GenericSig,
        hir_build::{error_expr, mk},
        overriding::MethodRef,
        typeops, Checker, FnCtx, FuncSource,
    },
};

/// A resolved non-generic overload signature of a function or method.
#[derive(Debug, Clone)]
pub(crate) struct Overload {
    pub params: Vec<Ty>,
    pub has_rest: bool,
    /// The values of parameters of literal types (`kind: "a" | "b"`),
    /// which select the signature for literal arguments.
    pub literals: Vec<Option<Vec<hir::Const>>>,
    pub ret: Ty,
    /// As written, where one of a nested function's signatures is generic:
    /// their types are those of each call.
    pub written: Option<Rc<ast::OverloadSig>>,
}

impl Overload {
    pub(crate) fn of(sig: &MethodSig) -> Self {
        Overload {
            params: sig.params.clone(),
            has_rest: sig.has_rest,
            literals: Vec::new(),
            ret: sig.ret,
            written: None,
        }
    }
}

/// One of the signatures of an interface's overloaded method, or of a
/// function type with several.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct MethodSig {
    pub params: Vec<Ty>,
    pub ret: Ty,
    /// The last parameter takes the arguments from its place on.
    pub has_rest: bool,
}

/// Non-generic function/method whose overload signatures contain type params.
#[derive(Clone)]
pub(crate) struct GenericOverloads {
    pub outer: Vec<(String, Ty)>,
    pub sigs: Vec<ast::OverloadSig>,
    /// The namespace the signatures are declared in.
    pub ns: String,
}

/// How an overloaded call invokes its implementation.
pub(crate) enum OverloadTarget<'a> {
    /// Top-level function or static method (no receiver).
    Direct,
    /// Instance method on `obj` of `class` (supports virtual dispatch &
    /// fillers).
    Instance {
        obj: hir::Expr,
        class: usize,
        method: &'a MethodInfo,
    },
    /// `super.method(...)` (direct call with `this` as receiver).
    Super { this: hir::Expr },
    /// `new Class(...)` constructor call.
    New { class: hir::ClassId, ty: Ty },
}

/// The `any` values that the arguments of a call use as of other types, when
/// checked as an overload's parameters. (TypeScript takes the first overload
/// that needs none of them, `computed(() => state.a)` for `fn: () => T` and
/// not `fn: () => Promise<T>`, and only without one the first that `any` fits.)
#[derive(Debug, Clone, Default)]
pub(crate) struct AnyUses {
    /// The expressions of type `any` (or holding one, `any[]`).
    used: Vec<Span>,
    /// Functions checked without a result type, with the type they have.
    own: Vec<(Span, Ty)>,
}

/// The overload a call matches.
pub(crate) struct Matched {
    /// Its type arguments.
    pub env: Vec<(String, Ty)>,
    pub ret: Ty,
    /// The arguments, as its parameters.
    pub checked: Vec<Option<hir::Expr>>,
    /// Those with `any` values it uses as of other types, by their index: of
    /// their own types. (The implementation is given these: it decides by the
    /// value, which may be of a type another overload takes.)
    pub own: Vec<(usize, hir::Expr)>,
    /// What it reported.
    warnings: Vec<Diagnostic>,
}

impl Matched {
    /// The arguments, as the implementation is given them.
    pub(crate) fn given(&mut self) -> Vec<Option<hir::Expr>> {
        let mut given = std::mem::take(&mut self.checked);
        for (i, e) in self.own.drain(..) {
            given[i] = Some(e);
        }
        given
    }
}

/// A function's predicate and overloads, resolved before its `FuncId` is
/// taken (resolving them may instantiate generics, which add functions).
pub(crate) struct PendingSigs {
    predicate: Option<crate::types::ResolvedPredicate>,
    overloads: Option<PendingOverloads>,
}

enum PendingOverloads {
    Generic(GenericOverloads),
    Plain(Vec<Overload>),
}

impl Checker<'_> {
    /// Resolves the predicate (`params`, `ret`) and the overloads of a
    /// function; `outer` are the type arguments of its class.
    pub(crate) fn pending_sigs(
        &mut self,
        params: &[ast::Param],
        ret: Option<&ast::TypeExpr>,
        overloads: &[ast::OverloadSig],
        outer: Vec<(String, Ty)>,
    ) -> PendingSigs {
        let predicate = self.resolve_predicate(params, ret);
        let overloads = if overloads.is_empty() {
            None
        } else if overloads.iter().any(|o| !o.type_params.is_empty()) {
            Some(PendingOverloads::Generic(GenericOverloads {
                outer,
                sigs: overloads.to_vec(),
                ns: self.ns.clone(),
            }))
        } else {
            Some(PendingOverloads::Plain(self.resolve_overloads(overloads)))
        };
        PendingSigs {
            predicate,
            overloads,
        }
    }

    /// Records `sigs` for the function `id`.
    pub(crate) fn register_sigs(&mut self, id: FuncId, sigs: PendingSigs) {
        if let Some(pred) = sigs.predicate {
            self.predicates.insert(id, pred);
        }
        match sigs.overloads {
            Some(PendingOverloads::Generic(g)) => {
                self.generic_overloads.insert(id, g);
            }
            Some(PendingOverloads::Plain(o)) => {
                self.overloads.insert(id, o);
            }
            None => {}
        }
    }

    /// Gives `func` the overloads and the type predicate of `of`.
    pub(crate) fn same_signatures(&mut self, func: FuncId, of: FuncId) {
        if let Some(p) = self.predicates.get(&of).cloned() {
            self.predicates.insert(func, p);
        }
        if let Some(g) = self.generic_overloads.get(&of).cloned() {
            self.generic_overloads.insert(func, g);
        }
        if let Some(o) = self.overloads.get(&of).cloned() {
            self.overloads.insert(func, o);
        }
    }

    /// Resolves non-generic overload signatures in the current `type_env`.
    pub(crate) fn resolve_overloads(&mut self, sigs: &[ast::OverloadSig]) -> Vec<Overload> {
        if sigs.iter().any(|o| !o.type_params.is_empty()) {
            let written = |o: &ast::OverloadSig| Overload {
                params: Vec::new(),
                has_rest: false,
                literals: Vec::new(),
                ret: Ty::Error,
                written: Some(Rc::new(o.clone())),
            };
            return sigs.iter().map(written).collect();
        }
        sigs.iter()
            .map(|o| {
                let mut params = self.param_list_types(&o.params);
                for (p, ty) in o.params.iter().zip(params.iter_mut()) {
                    if p.default.is_some() && *ty != Ty::Error {
                        *ty = Ty::union([*ty, Ty::Undefined]);
                    }
                }
                Overload {
                    params,
                    has_rest: o.params.last().is_some_and(|p| p.rest),
                    literals: o
                        .params
                        .iter()
                        .map(|p| p.ty.as_ref().and_then(typeops::literal_values))
                        .collect(),
                    ret: self.resolve_type(&o.ret),
                    written: None,
                }
            })
            .collect()
    }

    /// The signature a function with all of `sigs` is called with: each
    /// parameter the union of theirs (`undefined` where one has fewer), the
    /// result the union of theirs. With a rest parameter in one, it takes
    /// what the others have from its place on too.
    pub(crate) fn dispatch_sig(&mut self, sigs: &[MethodSig], span: Span) -> MethodSig {
        let has_rest = sigs.iter().any(|s| s.has_rest);
        let rests = sigs.iter().filter(|s| s.has_rest);
        let fixed = match has_rest {
            true => rests.map(|s| s.params.len() - 1).min().unwrap_or(0),
            false => sigs.iter().map(|s| s.params.len()).max().unwrap_or(0),
        };
        let at = |s: &MethodSig, i: usize| match s.has_rest && i + 1 >= s.params.len() {
            true => s.params.last().and_then(|t| t.elem()).unwrap_or(Ty::Any),
            false => s.params.get(i).copied().unwrap_or(Ty::Undefined),
        };
        let mut params: Vec<Ty> = (0..fixed)
            .map(|i| Ty::union(sigs.iter().map(|s| at(s, i))))
            .collect();
        if has_rest {
            let beyond = sigs
                .iter()
                .flat_map(|s| (fixed..s.params.len()).map(|i| at(s, i)));
            params.push(Ty::array(Ty::union(beyond)));
        }
        let mut ret = Ty::union(sigs.iter().map(|s| s.ret));
        if ret.is_union() {
            // (Promises of different values, `Promise<Dirent[]>` and
            // `Promise<string[]>`: a `Promise<unknown>`, retyped as each
            // overload's promise, as a union of promises is no promise.)
            if sigs.iter().all(|s| self.promise_elem(s.ret).is_some()) {
                ret = self.promise_of(Ty::Unknown, span);
            } else if sigs.iter().any(|s| s.ret == Ty::Void) {
                // (`void` for one, a value for another: `unknown`, converted
                // to each overload's result, as a union with `void` holds no
                // value.)
                ret = Ty::Unknown;
            }
        }
        MethodSig {
            params,
            ret,
            has_rest,
        }
    }

    /// The function type of several call signatures: called as one of the
    /// first its arguments match, and otherwise a function of their
    /// dispatch signature.
    pub(crate) fn overloaded_type(&mut self, sigs: &[ast::TypeExpr]) -> Ty {
        let mut all: Vec<MethodSig> = Vec::new();
        for sig in sigs {
            let ty = self.resolve_type(sig);
            // (A generic one, for any type arguments.)
            let ty = self.function_type(ty).unwrap_or(ty);
            let Some((params, ret)) = ty.signature() else {
                return Ty::Error;
            };
            all.push(MethodSig {
                params,
                ret,
                has_rest: ty.has_rest(),
            });
        }
        if let Some((&ty, _)) = self.overloaded_types.iter().find(|(_, s)| **s == all) {
            return ty;
        }
        let span = sigs.first().map_or(Span::default(), ast::TypeExpr::span);
        let of = self.dispatch_sig(&all, span);
        let shown: Vec<String> = sigs
            .iter()
            .map(|s| self.resolve_type(s).to_string())
            .collect();
        let body = Ty::func_rest(of.params, of.ret, of.has_rest);
        let ty = Ty::named(&format!("({})", shown.join(" & ")), body);
        self.overloaded_types.insert(ty, all);
        ty
    }

    /// The signatures of `ty`, a function type of several.
    pub(crate) fn overloads_of_type(&self, ty: Ty) -> Option<Vec<Overload>> {
        let sigs = self.overloaded_types.get(&ty)?;
        Some(sigs.iter().map(Overload::of).collect())
    }

    /// Notes that `e`, an expression of type `from`, is used as a `to`.
    pub(crate) fn note_any_use(&mut self, e: Span, from: Ty, to: Ty) {
        if self.any_uses.is_none() || self.any_fits(from, to, 4) != Some(false) {
            return;
        }
        if let Some(uses) = &mut self.any_uses {
            uses.used.push(e);
        }
    }

    /// Notes that the function `e` is of type `ty` of its own.
    pub(crate) fn note_own_type(&mut self, e: Span, ty: Ty) {
        if let Some(uses) = &mut self.any_uses {
            uses.own.push((e, ty));
        }
    }

    /// Whether the `any` values of a `from` are such ones in a `to` too;
    /// `None` for types of different kinds. (Of the types in them, `depth`
    /// levels.)
    fn any_fits(&self, from: Ty, to: Ty, depth: u32) -> Option<bool> {
        if from == to || matches!(to, Ty::Any | Ty::Unknown) || depth == 0 {
            return Some(true);
        }
        if from == Ty::Any {
            return Some(false);
        }
        let fits = |a: Ty, b: Ty| self.any_fits(a, b, depth - 1);
        if from.is_union() {
            let mut of = from.members().into_iter().filter_map(|m| fits(m, to));
            return Some(of.all(|fit| fit));
        }
        if to.is_union() {
            let mut of = (to.members().into_iter())
                .filter_map(|m| fits(from, m))
                .peekable();
            of.peek()?;
            return Some(of.any(|fit| fit));
        }
        let each = |mut pairs: Vec<(Ty, Ty)>| {
            pairs.retain(|&(a, b)| fits(a, b) == Some(false));
            Some(pairs.is_empty())
        };
        if let (Some((_, a)), Some((_, b))) = (from.signature(), to.signature()) {
            return Some(b == Ty::Void || fits(a, b) != Some(false));
        }
        if let (Some(a), Some(b)) = (typeops::tuple_elems(from), typeops::tuple_elems(to)) {
            return (a.len() == b.len())
                .then(|| each(a.into_iter().zip(b).collect()))
                .flatten();
        }
        if let (Some(a), Some(b)) = (from.elem(), to.elem()) {
            return Some(fits(a, b) != Some(false));
        }
        if let (Some(a), Some(b)) = (typeops::tuple_elems(from), to.elem()) {
            return each(a.into_iter().map(|a| (a, b)).collect());
        }
        if let (Some(a), Some(b)) = (from.dict_value(), to.dict_value()) {
            return Some(fits(a, b) != Some(false));
        }
        if let (TyKind::Object(a, _), TyKind::Object(b, _)) = (from.kind(), to.kind()) {
            let same = |(name, t): (String, Ty)| Some((t, b.iter().find(|f| f.0 == name)?.1));
            return each(a.into_iter().filter_map(same).collect());
        }
        if let (Some(a), Some(b)) = (self.class_index(from), self.class_index(to)) {
            let (a, b) = (&self.classes[a], &self.classes[b]);
            if a.template.is_some() && a.template == b.template {
                let args = a.type_args.iter().zip(&b.type_args);
                return each(args.map(|(a, b)| (a.1, b.1)).collect());
            }
        }
        None
    }

    /// The arguments with `any` values used as of other types when `args`
    /// were checked as `params`.
    fn any_arguments(&self, args: &[ast::Expr], params: &[Ty], has_rest: bool) -> Vec<usize> {
        let Some(uses) = &self.any_uses else {
            return Vec::new();
        };
        let param = |i: usize| match has_rest && i + 1 >= params.len() {
            true => params.last().and_then(|p| p.elem()),
            false => params.get(i).copied(),
        };
        let uses_any = |(i, a): &(usize, &ast::Expr)| {
            let mut own = uses.own.iter().filter(|(e, _)| *e == a.span);
            own.any(|&(_, ty)| param(*i).is_some_and(|p| self.any_fits(ty, p, 4) == Some(false)))
                || !uses.used.is_empty() && gives(a, &|e| uses.used.contains(&e))
        };
        let found = args.iter().enumerate().filter(uses_any);
        found.map(|(i, _)| i).collect()
    }

    /// Arguments `which`, checked as `checked` for an overload, of their own
    /// types. (A function's parameters are those of the overload's.)
    fn own_arguments(
        &mut self,
        ctx: &mut FnCtx,
        args: &[ast::Expr],
        which: &[usize],
        checked: &[Option<hir::Expr>],
    ) -> Vec<(usize, hir::Expr)> {
        let context = |i: usize| {
            let ty = checked[i].as_ref()?.ty;
            Some(Context {
                params: ty.signature()?.0,
                rest: ty.has_rest(),
                ret: None,
            })
        };
        let own = |&i: &usize| Some((i, self.own_argument(ctx, &args[i], context(i))?));
        which.iter().filter_map(own).collect()
    }

    /// Argument `a` of its own type, a function in `context`; `None` for one
    /// that has none without the type of its parameter.
    fn own_argument(
        &mut self,
        ctx: &mut FnCtx,
        a: &ast::Expr,
        context: Option<Context>,
    ) -> Option<hir::Expr> {
        let (e, d) = self.speculate(|c| match &a.kind {
            ast::ExprKind::Spread(_) => None,
            ast::ExprKind::Lambda(lam) => Some(c.check_lambda_in(ctx, lam, context)),
            _ => Some(c.check_expr(ctx, a, None)),
        });
        e.filter(|_| !d.has_errors())
    }

    /// The functions among `args` whose parameters are of the types of an
    /// overload that an `any` value was taken for: taking `any`, as the
    /// value may be for another overload (`each(rows, (row, key) => ...)`).
    fn any_functions(
        &mut self,
        ctx: &mut FnCtx,
        args: &[ast::Expr],
        checked: &[Option<hir::Expr>],
    ) -> Vec<(usize, hir::Expr)> {
        let mut own = Vec::new();
        for (i, a) in args.iter().enumerate() {
            let ast::ExprKind::Lambda(lam) = &a.kind else {
                continue;
            };
            let ty = checked[i].as_ref().map(|e| e.ty);
            let params = ty.filter(|t| !t.has_rest()).and_then(Ty::signature);
            let Some((params, _)) = params else {
                continue;
            };
            if lam.params.iter().any(|p| p.ty.is_none() && !p.rest) {
                let context = Context {
                    params: vec![Ty::Any; params.len()],
                    rest: false,
                    ret: None,
                };
                own.extend(self.own_argument(ctx, a, Some(context)).map(|e| (i, e)));
            }
        }
        own
    }

    /// The overload of `sigs`, of the standard library with `prelude`, that a
    /// call with `args` matches, or the errors of
    /// the last tried.
    pub(crate) fn match_overload(
        &mut self,
        ctx: &mut FnCtx,
        sigs: &[Overload],
        args: &[ast::Expr],
        prelude: bool,
    ) -> Result<Matched, Vec<Diagnostic>> {
        let outer = self.any_uses.take();
        let mut last: Vec<Diagnostic> = Vec::new();
        let mut found: Option<(Matched, Vec<usize>)> = None;
        for sig in sigs {
            let literal_mismatch = args.iter().zip(&sig.literals).any(|(a, lits)| {
                lits.as_ref()
                    .is_some_and(|vs| self.const_of(ctx, a).is_some_and(|c| !vs.contains(&c)))
            });
            if literal_mismatch {
                continue;
            }
            let mark = self.diags.len();
            self.any_uses = Some(AnyUses::default());
            let checked =
                self.check_overload_args(ctx, &sig.params, sig.has_rest, args, Vec::new());
            let reported = self.diags.split_off(mark);
            let Some(checked) = checked else {
                keep_errors(&mut last, reported);
                continue;
            };
            let uses = self.any_arguments(args, &sig.params, sig.has_rest);
            let exact = uses.is_empty();
            if exact || found.is_none() {
                let matched = Matched {
                    env: Vec::new(),
                    ret: sig.ret,
                    checked,
                    own: Vec::new(),
                    warnings: reported,
                };
                found = Some((matched, uses));
            }
            if exact {
                break;
            }
        }
        self.any_uses = outer;
        let Some((mut matched, uses)) = found else {
            return Err(last);
        };
        for d in matched.warnings.drain(..) {
            self.diags.push(d);
        }
        if !uses.is_empty() && !prelude {
            matched.own = self.own_arguments(ctx, args, &uses, &matched.checked);
            let functions = self.any_functions(ctx, args, &matched.checked);
            matched.own.extend(functions);
        }
        Ok(matched)
    }

    /// Checks `args` against a candidate overload's `(params, has_rest)`,
    /// reusing any expressions already checked in `checked`. Returns the
    /// updated `checked` vector (indexed by AST argument position) on success.
    pub(crate) fn check_overload_args(
        &mut self,
        ctx: &mut FnCtx,
        params: &[Ty],
        has_rest: bool,
        args: &[ast::Expr],
        mut checked: Vec<Option<hir::Expr>>,
    ) -> Option<Vec<Option<hir::Expr>>> {
        if checked.len() != args.len() {
            checked = vec![None; args.len()];
        }
        let fixed = if has_rest {
            params.len().saturating_sub(1)
        } else {
            params.len()
        };
        if !has_rest && args.len() > fixed {
            return None;
        }
        if args.len() < fixed
            && !params[args.len()..fixed]
                .iter()
                .all(|t| t.is_nullable() || t.is_dynamic())
        {
            return None;
        }
        let mark = self.diags.len();
        for (i, a) in args.iter().enumerate().take(fixed) {
            if matches!(a.kind, ast::ExprKind::Spread(_)) {
                return None;
            }
            // (An `any` that is converted is given to the implementation as
            // it is: which of the overloads it is for, it says itself.)
            if self.converts_any {
                let ty = self.speculate(|c| c.check_expr(ctx, a, None).ty).0;
                if ty == Ty::Any {
                    self.note_any_use(a.span, ty, params[i]);
                    checked[i] = Some(self.check_expr(ctx, a, None));
                    continue;
                }
            }
            let e = match checked[i].take() {
                Some(e) => {
                    self.note_any_use(a.span, e.ty, params[i]);
                    self.coerce(e, params[i])
                }
                None => self.check_expr_coerce(ctx, a, params[i]),
            };
            checked[i] = Some(e);
        }
        if has_rest && args.len() > fixed {
            let rest_ty = params[fixed];
            let tail = &args[fixed..];
            if let Some(tuple_es) = crate::types::typeops::tuple_elems(rest_ty) {
                if !tuple_es.is_empty() {
                    if tail.len() == 1 {
                        if let ast::ExprKind::Spread(inner) = &tail[0].kind {
                            let _ = self.check_expr_coerce(ctx, inner, rest_ty);
                        } else if tuple_es.len() == 1 {
                            let e = match checked[fixed].take() {
                                Some(e) => {
                                    self.note_any_use(tail[0].span, e.ty, tuple_es[0]);
                                    self.coerce(e, tuple_es[0])
                                }
                                None => self.check_expr_coerce(ctx, &tail[0], tuple_es[0]),
                            };
                            checked[fixed] = Some(e);
                        } else {
                            return None;
                        }
                    } else if tail.len() == tuple_es.len() {
                        for (offset, (a, &et)) in tail.iter().zip(&tuple_es).enumerate() {
                            if matches!(a.kind, ast::ExprKind::Spread(_)) {
                                return None;
                            }
                            let idx = fixed + offset;
                            let e = match checked[idx].take() {
                                Some(e) => {
                                    self.note_any_use(a.span, e.ty, et);
                                    self.coerce(e, et)
                                }
                                None => self.check_expr_coerce(ctx, a, et),
                            };
                            checked[idx] = Some(e);
                        }
                    } else {
                        return None;
                    }
                }
            } else {
                let elem_ty = rest_ty.elem().unwrap_or(Ty::Error);
                for (offset, a) in tail.iter().enumerate() {
                    if let ast::ExprKind::Spread(inner) = &a.kind {
                        if !self.spread_copies(ctx, inner, rest_ty) {
                            let _ = self.check_expr_coerce(ctx, inner, rest_ty);
                        }
                    } else {
                        let idx = fixed + offset;
                        let e = match checked[idx].take() {
                            Some(e) => {
                                self.note_any_use(a.span, e.ty, elem_ty);
                                self.coerce(e, elem_ty)
                            }
                            None => self.check_expr_coerce(ctx, a, elem_ty),
                        };
                        checked[idx] = Some(e);
                    }
                }
            }
        }
        if self.has_errors_since(mark) {
            // (The errors are left for the caller: it reports the last
            // overload's with the mismatch.)
            return None;
        }
        Some(checked)
    }

    /// Converts an implementation's return value to the selected overload's
    /// return type, checking at run time when narrowing is required.
    pub(crate) fn convert_overload_ret(
        &mut self,
        call: hir::Expr,
        impl_ret: Ty,
        ov_ret: Ty,
    ) -> hir::Expr {
        if impl_ret == ov_ret || impl_ret == Ty::Error || ov_ret == Ty::Error {
            return call;
        }
        // (`Object.assign(o, null)`: an `& null` that says nothing.)
        if impl_ret == Ty::Any && matches!(ov_ret, Ty::Null | Ty::Never) {
            return call;
        }
        // (An `unknown` result, an interface's overloads' dispatch for
        // `void` and a value: converted as `any` is, the same value.)
        let mut call = call;
        if call.ty == Ty::Unknown && !ov_ret.is_dynamic() {
            call.ty = Ty::Any;
        }
        let mark = self.diags.len();
        let y = self.coerce(call.clone(), ov_ret);
        if !self.has_errors_since(mark) {
            return y;
        }
        self.diags.truncate(mark);
        if let Some(y) = self.narrow_struct(call.clone(), ov_ret) {
            return y;
        }
        // (`Promise<A | B>` for an overload's `Promise<A>`.)
        match self.cast_view(call, ov_ret) {
            Ok(viewed) => viewed,
            Err(call) => self.narrow_checked(call, ov_ret),
        }
    }

    /// Arguments checked against the selected overload signature that do not
    /// convert to the implementation's parameter type (as an object literal
    /// typed by the signature, `{ encoding: string }`, does not convert to
    /// `EncodingOptions`) are checked again from the source against the
    /// implementation's parameter (as in TypeScript, the implementation only
    /// has to be compatible with its overloads). Lambdas keep the signature's
    /// contextual types unless they do not convert (a lambda returning
    /// `boolean` for a signature's `=> boolean` and an implementation's
    /// `=> unknown`: checked again with the implementation's).
    fn recheck_for_impl(
        &mut self,
        ctx: &mut FnCtx,
        id: FuncId,
        args: &[ast::Expr],
        mut checked: Vec<Option<hir::Expr>>,
    ) -> Vec<Option<hir::Expr>> {
        let params = self.funcs[id.0 as usize].params.clone();
        // (Arguments for a rest parameter are its elements.)
        let rest = self.param_decls(id).last().is_some_and(|p| p.rest) && !params.is_empty();
        let fixed = if rest { params.len() - 1 } else { params.len() };
        if checked.len() != args.len() || (!rest && args.len() > params.len()) {
            return checked;
        }
        for (i, a) in args.iter().enumerate() {
            if matches!(a.kind, ast::ExprKind::Spread(_)) {
                continue;
            }
            let Some(e) = checked[i].clone() else {
                continue;
            };
            let param = if i < fixed {
                params[i]
            } else {
                params[fixed].elem().unwrap_or(Ty::Error)
            };
            let own = match (&a.kind, e.ty.signature(), param.non_null().signature()) {
                // (What a function given for a `() => void` gives, where the
                // implementation reads it.)
                (ast::ExprKind::Lambda(_), Some((_, Ty::Void)), to) => {
                    to.is_none_or(|(_, ret)| ret != Ty::Void)
                }
                // (A function takes what it says itself, not what the
                // signature does: `(v: any) => ...` for a `(v: string) =>
                // void`, of an implementation that gives it any value.)
                (
                    ast::ExprKind::Ident(_) | ast::ExprKind::Member { .. },
                    Some((of, _)),
                    Some((to, _)),
                ) => of != to,
                _ => false,
            };
            if own {
                let own = self.own_arguments(ctx, args, &[i], &checked).pop();
                if let Some((_, own)) = own.filter(|(_, own)| self.can_coerce_to(own.ty, param)) {
                    checked[i] = Some(own);
                    continue;
                }
            }
            let of_impl = match (&a.kind, e.ty.signature(), param.non_null().signature()) {
                (ast::ExprKind::Lambda(lam), Some((of, _)), Some((to, _)))
                    if !e.ty.has_rest() && !lam.params.iter().any(|p| p.rest) =>
                {
                    // (Nothing uses what it is given for parameters it does
                    // not have.)
                    let own = |i: usize| lam.params.get(i).is_none_or(|p| p.ty.is_some());
                    let mut differ = (of.iter().zip(&to).enumerate())
                        .filter(|(_, (a, b))| a != b)
                        .peekable();
                    differ.peek().is_some() && differ.all(|(i, _)| own(i))
                }
                _ => false,
            };
            let mark = self.diags.len();
            let _ = self.coerce(e, param);
            let failed = self.has_errors_since(mark);
            self.diags.truncate(mark);
            if failed || of_impl {
                checked[i] = None;
            }
        }
        checked
    }

    /// Emits a call to concrete implementation `id` with `target` and converts
    /// its result to `ov_ret`.
    #[allow(clippy::too_many_arguments)]
    fn emit_concrete_overload(
        &mut self,
        ctx: &mut FnCtx,
        target: OverloadTarget<'_>,
        id: FuncId,
        name: &str,
        args: &[ast::Expr],
        checked: Vec<Option<hir::Expr>>,
        ov_ret: Ty,
        span: Span,
    ) -> hir::Expr {
        if self.funcs[id.0 as usize].ret.is_none() {
            self.ensure_checked(id, Some(span));
        }
        let checked = self.recheck_for_impl(ctx, id, args, checked);
        let (callee, rest) = self.finish_call(ctx, name, id, args, checked, span);
        let impl_ret = self.funcs[id.0 as usize].ret.unwrap_or(Ty::Error);
        let call = match target {
            OverloadTarget::Direct => mk(
                ExprKind::Call {
                    func: callee,
                    args: rest,
                },
                impl_ret,
                span,
            ),
            OverloadTarget::Super { this } => {
                let mut all = vec![this];
                all.extend(rest);
                mk(
                    ExprKind::Call {
                        func: callee,
                        args: all,
                    },
                    impl_ret,
                    span,
                )
            }
            OverloadTarget::Instance { obj, class, method } => {
                let mut all = vec![obj];
                all.extend(rest);
                let kind = self.virtual_call(class, method.as_ref(), callee, all);
                mk(kind, impl_ret, span)
            }
            OverloadTarget::New { class, ty } => {
                return mk(
                    ExprKind::New {
                        class,
                        ctor: callee,
                        args: rest,
                    },
                    ty,
                    span,
                );
            }
        };
        self.convert_overload_ret(call, impl_ret, ov_ret)
    }

    /// A call of a non-generic function or method with non-generic overload
    /// signatures (`self.overloads[&id]`).
    pub(crate) fn overload_call_with(
        &mut self,
        ctx: &mut FnCtx,
        target: OverloadTarget<'_>,
        id: FuncId,
        name: &str,
        args: &[ast::Expr],
        span: Span,
    ) -> hir::Expr {
        let sigs = self.overloads[&id].clone();
        let decl = self.param_decls(id).first().map(|p| p.span);
        let prelude = decl.is_some_and(|decl| self.in_prelude(decl));
        let converts = decl.is_some_and(|decl| self.converts_for(id, decl, span));
        let matched = self.converting(converts, |c| c.match_overload(ctx, &sigs, args, prelude));
        let last = match matched {
            Ok(mut m) => {
                let given = m.given();
                return self
                    .emit_concrete_overload(ctx, target, id, name, args, given, m.ret, span);
            }
            Err(last) => last,
        };
        for a in args {
            let mark = self.diags.len();
            self.check_expr(ctx, a, None);
            self.diags.truncate(mark);
        }
        let list: Vec<String> = sigs
            .iter()
            .map(|o| {
                let ps: Vec<String> = o.params.iter().map(|t| t.to_string()).collect();
                format!("`{name}({}): {}`", ps.join(", "), o.ret)
            })
            .collect();
        self.diags.push(
            Diagnostic::error(
                codes::TYPE_MISMATCH,
                format!("no overload of `{name}` matches this call"),
            )
            .with_span(span)
            .with_note(format!("the overloads are {}", list.join(", "))),
        );
        for d in last {
            if d.severity == Severity::Error {
                self.diags.push(d);
            }
        }
        error_expr(span)
    }

    /// Calls a nested overloaded function value (`local_overloads`), selecting
    /// the matching overload signature and narrowing the implementation's
    /// return type to that signature's return type.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn overload_call_value(
        &mut self,
        ctx: &mut FnCtx,
        callee: hir::Expr,
        sigs: Vec<Overload>,
        name: &str,
        type_args: &[ast::TypeExpr],
        args: &[ast::Expr],
        span: Span,
    ) -> hir::Expr {
        let written: Vec<ast::OverloadSig> = (sigs.iter())
            .filter_map(|o| o.written.as_deref().cloned())
            .collect();
        if !written.is_empty() {
            let ns = self.ns.clone();
            let matched = self.match_generic_overload(
                ctx,
                name,
                &written,
                &[],
                type_args,
                args,
                span,
                None,
                &ns,
            );
            let Some(matched) = matched else {
                return error_expr(span);
            };
            let call = self.call_value(ctx, callee, args, span);
            let impl_ret = call.ty;
            return self.convert_overload_ret(call, impl_ret, matched.ret);
        }
        let last = match self.match_overload(ctx, &sigs, args, false) {
            Ok(m) => {
                let call = self.call_value(ctx, callee, args, span);
                let impl_ret = call.ty;
                return self.convert_overload_ret(call, impl_ret, m.ret);
            }
            Err(last) => last,
        };
        for a in args {
            let mark = self.diags.len();
            self.check_expr(ctx, a, None);
            self.diags.truncate(mark);
        }
        let list: Vec<String> = sigs
            .iter()
            .map(|o| {
                let ps: Vec<String> = o.params.iter().map(|t| t.to_string()).collect();
                format!("`{name}({}): {}`", ps.join(", "), o.ret)
            })
            .collect();
        self.diags.push(
            Diagnostic::error(
                codes::TYPE_MISMATCH,
                format!("no overload of `{name}` matches this call"),
            )
            .with_span(span)
            .with_note(format!("the overloads are {}", list.join(", "))),
        );
        for d in last {
            if d.severity == Severity::Error {
                self.diags.push(d);
            }
        }
        error_expr(span)
    }

    /// Matches a call against AST overload signatures where one or more
    /// signatures (or the implementation) may be generic: the first of
    /// `overloads` matching a call with `args` (after a receiver of type
    /// `first`, checked already, for parameter 0); `ns` is the namespace the
    /// signatures are declared in.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn match_generic_overload(
        &mut self,
        ctx: &mut FnCtx,
        name: &str,
        overloads: &[ast::OverloadSig],
        outer: &[(String, Ty)],
        type_args: &[ast::TypeExpr],
        args: &[ast::Expr],
        span: Span,
        first: Option<Ty>,
        ns: &str,
    ) -> Option<Matched> {
        let outer_uses = self.any_uses.take();
        let found = self.find_generic_overload(
            ctx, name, overloads, outer, type_args, args, span, first, ns,
        );
        self.any_uses = outer_uses;
        let (mut matched, uses) = found?;
        for d in matched.warnings.drain(..) {
            self.diags.push(d);
        }
        // (What is generic in the standard library counts on the types of
        // its signatures; but an `any` for one of several collections it
        // takes, `Object.fromEntries(x)`: which it is, that says.)
        let library = self.in_prelude(overloads[0].span);
        if !library && !uses.is_empty() {
            matched.own = self.own_arguments(ctx, args, &uses, &matched.checked);
            let functions = self.any_functions(ctx, args, &matched.checked);
            matched.own.extend(functions);
        } else if library && !self.in_prelude(span) && overloads.len() > 1 {
            for i in uses {
                let collection = |e: &hir::Expr| self.iterates(e.ty);
                if matched.checked[i].as_ref().is_some_and(collection) {
                    let own = self.own_argument(ctx, &args[i], None);
                    matched
                        .own
                        .extend(own.filter(|e| e.ty == Ty::Any).map(|e| (i, e)));
                }
            }
        }
        Some(matched)
    }

    /// [`Self::match_generic_overload`], with the arguments that have `any`
    /// values used as of other types.
    #[allow(clippy::too_many_arguments)]
    fn find_generic_overload(
        &mut self,
        ctx: &mut FnCtx,
        name: &str,
        overloads: &[ast::OverloadSig],
        outer: &[(String, Ty)],
        type_args: &[ast::TypeExpr],
        args: &[ast::Expr],
        span: Span,
        first: Option<Ty>,
        ns: &str,
    ) -> Option<(Matched, Vec<usize>)> {
        let saved_expected = self.call_expected;
        // (The errors of the last overload tried, reported with the
        // mismatch, as TypeScript does.)
        let mut last: Vec<Diagnostic> = Vec::new();
        // (The errors every overload tried gave: an argument's own, `<If
        // when={c}>{<V bad={1} />}</If>`, reported alone.)
        let mut common: Option<Vec<Diagnostic>> = None;
        let mut by_any: Option<(Matched, Vec<usize>)> = None;
        for ov in overloads {
            // Check explicit type argument arity against this overload.
            if !type_args.is_empty() {
                let req = ov
                    .type_params
                    .iter()
                    .filter(|p| p.default.is_none())
                    .count();
                // (With a receiver, the type parameters it gives take none;
                // see `infer_call_inner`.)
                if (type_args.len() < req && first.is_none())
                    || type_args.len() > ov.type_params.len()
                {
                    continue;
                }
            }
            // Quick literal-type mismatch check.
            let literal_mismatch = args.iter().zip(&ov.params).any(|(a, p)| {
                p.ty.as_ref()
                    .and_then(typeops::literal_values)
                    .is_some_and(|vs| self.const_of(ctx, a).is_some_and(|c| !vs.contains(&c)))
            });
            if literal_mismatch {
                continue;
            }
            let mark = self.diags.len();
            self.call_expected = saved_expected;
            self.any_uses = Some(AnyUses::default());
            let (ov_env, pre_checked) = if !ov.type_params.is_empty() {
                let ov_sig = GenericSig {
                    type_params: &ov.type_params,
                    params: &ov.params,
                    ret: Some(&ov.ret),
                    outer: outer.to_vec(),
                    ns: ns.to_string(),
                };
                let outer_call = std::mem::replace(&mut self.of_overloads, overloads.len() > 1);
                let inferred = match first {
                    Some(t) => self.infer_call_with_first(ctx, &ov_sig, t, type_args, args, span),
                    None => self.infer_call(ctx, &ov_sig, type_args, args, span),
                };
                self.of_overloads = outer_call;
                let Some((ov_tys, checked)) = inferred else {
                    let found = self.diags.split_off(mark);
                    intersect_errors(&mut common, &found);
                    keep_errors(&mut last, found);
                    continue;
                };
                // (The constraints are resolved where the overload is
                // declared.)
                let env = self.with_ns(ns.to_string(), |this| {
                    this.type_arguments(&ov.type_params, &ov_tys, name, span)
                });
                let Some(env) = env else {
                    let found = self.diags.split_off(mark);
                    intersect_errors(&mut common, &found);
                    keep_errors(&mut last, found);
                    continue;
                };
                (env, checked)
            } else {
                (Vec::new(), vec![None; args.len()])
            };
            if self.has_errors_since(mark) {
                let found = self.diags.split_off(mark);
                intersect_errors(&mut common, &found);
                keep_errors(&mut last, found);
                continue;
            }
            let mut full_env = outer.to_vec();
            full_env.extend(ov_env.iter().cloned());
            // (The signature's types are resolved where it is declared.)
            let (ov_params, ov_ret) = self.with_ns(ns.to_string(), |this| {
                this.with_type_env(&full_env, |this| {
                    let ps = this.param_list_types(&ov.params);
                    let ret = this.resolve_type(&ov.ret);
                    (ps, ret)
                })
            });
            let ov_has_rest = ov.params.last().is_some_and(|p| p.rest);
            let ov_params = match first {
                Some(t) => match ov_params.split_first() {
                    Some((&p0, rest)) if self.can_coerce_to(t, p0) => rest.to_vec(),
                    _ => {
                        let found = self.diags.split_off(mark);
                        intersect_errors(&mut common, &found);
                        keep_errors(&mut last, found);
                        continue;
                    }
                },
                None => ov_params,
            };
            let Some(checked) =
                self.check_overload_args(ctx, &ov_params, ov_has_rest, args, pre_checked)
            else {
                let found = self.diags.split_off(mark);
                intersect_errors(&mut common, &found);
                keep_errors(&mut last, found);
                continue;
            };
            if self.has_errors_since(mark) {
                let found = self.diags.split_off(mark);
                intersect_errors(&mut common, &found);
                keep_errors(&mut last, found);
                continue;
            }
            let mut uses = self.any_arguments(args, &ov_params, ov_has_rest);
            // (`const n: () => number = computed(() => state.n)`: `any` is
            // used as the `T` expected only, being one of its own.)
            let expected = saved_expected.is_some_and(|(s, _)| s == span);
            if !uses.is_empty() && expected && !ov.type_params.is_empty() {
                let before = std::mem::take(&mut self.call_expected);
                let one = std::slice::from_ref(ov);
                let (own, _) = self.speculate(|c| {
                    c.find_generic_overload(ctx, name, one, outer, type_args, args, span, first, ns)
                });
                self.call_expected = before;
                if own.is_some_and(|(_, own)| own.is_empty()) {
                    uses.clear();
                }
            }
            let matched = Matched {
                env: ov_env,
                ret: ov_ret,
                checked,
                own: Vec::new(),
                warnings: self.diags.split_off(mark),
            };
            if uses.is_empty() {
                return Some((matched, uses));
            }
            by_any.get_or_insert((matched, uses));
        }
        if by_any.is_some() {
            return by_any;
        }
        self.call_expected = saved_expected;
        if let Some(c) = common.filter(|c| !c.is_empty()) {
            for d in c {
                self.diags.push(d);
            }
            return None;
        }
        for a in args {
            let mark = self.diags.len();
            self.check_expr(ctx, a, None);
            self.diags.truncate(mark);
        }
        self.diags.push(
            Diagnostic::error(
                codes::TYPE_MISMATCH,
                format!("no overload of `{name}` matches this call"),
            )
            .with_span(span),
        );
        for d in last {
            if d.severity == Severity::Error {
                self.diags.push(d);
            }
        }
        None
    }

    /// Computes type arguments for a generic implementation after an overload
    /// signature has matched.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn infer_impl_type_args(
        &mut self,
        impl_type_params: &[ast::TypeParam],
        impl_params: &[ast::Param],
        impl_ret: Option<&ast::TypeExpr>,
        outer: &[(String, Ty)],
        ov_env: &[(String, Ty)],
        ov_ret: Ty,
        checked: &[Option<hir::Expr>],
    ) -> Vec<Ty> {
        let vars: HashSet<String> = impl_type_params
            .iter()
            .map(|p| p.name.name.clone())
            .collect();
        let mut bindings: HashMap<String, Ty> = HashMap::default();
        for (n, t) in ov_env {
            if vars.contains(n) {
                bindings.insert(n.clone(), *t);
            }
        }
        for (i, p) in impl_params.iter().enumerate() {
            let Some(te) = &p.ty else {
                continue;
            };
            if p.rest {
                if let Some(Some(e)) = checked.get(i) {
                    self.unify_te(te, Ty::array(e.ty), &vars, &mut bindings);
                }
            } else if let Some(Some(e)) = checked.get(i) {
                self.unify_te(te, e.ty, &vars, &mut bindings);
            }
        }
        if let Some(ret_te) = impl_ret {
            self.unify_te(ret_te, ov_ret, &vars, &mut bindings);
            // (A wider one gives the overload's result: `Signal<T>` of
            // `signal<T>(): Signal<T | undefined>`.)
            let mut of_ret = HashMap::default();
            self.unify_te(ret_te, ov_ret, &vars, &mut of_ret);
            for (n, t) in of_ret {
                let wider =
                    |b: &Ty| b.within(t) || b.members().into_iter().all(|m| t.has_member(m));
                if bindings.get(&n).is_some_and(wider) {
                    bindings.insert(n, t);
                }
            }
        }
        let mut env = outer.to_vec();
        let mut out = Vec::with_capacity(impl_type_params.len());
        for p in impl_type_params {
            let t = if let Some(&t) = bindings.get(&p.name.name) {
                t
            } else if let Some(d) = &p.default {
                self.with_type_env(&env, |this| this.resolve_type(d))
            } else {
                Ty::Unknown
            };
            env.push((p.name.name.clone(), t));
            out.push(t);
        }
        out
    }

    /// Calls a concrete (non-generic) function or method whose overload
    /// signatures contain type parameters (`self.generic_overloads[&id]`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn concrete_generic_overload_call(
        &mut self,
        ctx: &mut FnCtx,
        target: OverloadTarget<'_>,
        id: FuncId,
        name: &str,
        type_args: &[ast::TypeExpr],
        args: &[ast::Expr],
        span: Span,
    ) -> hir::Expr {
        let GenericOverloads { outer, sigs, ns } = self.generic_overloads[&id].clone();
        let Some(mut m) =
            self.match_generic_overload(ctx, name, &sigs, &outer, type_args, args, span, None, &ns)
        else {
            return error_expr(span);
        };
        let given = m.given();
        self.emit_concrete_overload(ctx, target, id, name, args, given, m.ret, span)
    }

    /// Calls a generic top-level function that has overload signatures.
    pub(crate) fn generic_fn_overload_call(
        &mut self,
        ctx: &mut FnCtx,
        template: FuncId,
        type_args: &[ast::TypeExpr],
        args: &[ast::Expr],
        span: Span,
    ) -> hir::Expr {
        let FuncSource::Function(item) = self.funcs[template.0 as usize].source else {
            unreachable!()
        };
        let module = self.module;
        let decl = match &module.items[item] {
            ast::Item::Function(d) => d,
            _ => unreachable!(),
        };
        let ns = self.item_ns(item);
        let Some(mut matched) = self.match_generic_overload(
            ctx,
            &decl.name.name,
            &decl.overloads,
            &[],
            type_args,
            args,
            span,
            None,
            &ns,
        ) else {
            return error_expr(span);
        };
        let checked = matched.given();
        let (ov_env, ov_ret) = (matched.env, matched.ret);
        // (The implementation's types are those of its module.)
        let impl_tys = self.with_ns(ns.clone(), |c| {
            c.infer_impl_type_args(
                &decl.type_params,
                &decl.params,
                decl.ret.as_ref(),
                &[],
                &ov_env,
                ov_ret,
                &checked,
            )
        });
        let Some(func) = self.instantiate_fn(template, impl_tys, span) else {
            return error_expr(span);
        };
        self.emit_concrete_overload(
            ctx,
            OverloadTarget::Direct,
            func,
            &decl.name.name,
            args,
            checked,
            ov_ret,
            span,
        )
    }

    /// Calls a generic instance method with overload signatures.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn generic_method_overload_call(
        &mut self,
        ctx: &mut FnCtx,
        obj: hir::Expr,
        class: usize,
        g: GenericMethod,
        type_args: &[ast::TypeExpr],
        args: &[ast::Expr],
        span: Span,
    ) -> hir::Expr {
        let decl = self.class_decl(g.owner);
        let m = &decl.methods[g.mi];
        self.check_access(ctx, g.access, g.owner, &m.name.name, span);
        let outer = self.classes[g.owner].type_args.clone();
        let ns = self.class_ns(g.owner);
        let Some(mut matched) = self.match_generic_overload(
            ctx,
            &m.name.name,
            &m.overloads,
            &outer,
            type_args,
            args,
            span,
            None,
            &ns,
        ) else {
            return error_expr(span);
        };
        let checked = matched.given();
        let (ov_env, ov_ret) = (matched.env, matched.ret);
        // (The implementation's types are those of its module.)
        let impl_tys = self.with_ns(ns.clone(), |c| {
            c.infer_impl_type_args(
                &m.type_params,
                &m.params,
                m.ret.as_ref(),
                &outer,
                &ov_env,
                ov_ret,
                &checked,
            )
        });
        if self
            .instantiate_method(g.owner, g.mi, impl_tys.clone(), span)
            .is_none()
        {
            return error_expr(span);
        }
        let slot = self.generic_slot(class, &g.name, &impl_tys);
        let Some(&func) = self.classes[class].vtable.get(slot as usize) else {
            return error_expr(span);
        };
        let impl_ret = self.method_ret(func, span);
        let (callee, rest) = self.finish_call(ctx, &g.name, func, args, checked, span);
        let mut all = vec![obj];
        all.extend(rest);
        let method = MethodRef {
            name: &g.name,
            type_args: Some(&impl_tys),
            slot,
            func,
        };
        let kind = self.virtual_call(class, method, callee, all);
        let call = mk(kind, impl_ret, span);
        self.convert_overload_ret(call, impl_ret, ov_ret)
    }

    /// Calls a generic static or `super` method with overload signatures.
    pub(crate) fn generic_direct_overload_call(
        &mut self,
        ctx: &mut FnCtx,
        this: Option<hir::Expr>,
        g: GenericMethod,
        type_args: &[ast::TypeExpr],
        args: &[ast::Expr],
        span: Span,
    ) -> hir::Expr {
        let decl = self.class_decl(g.owner);
        let m = &decl.methods[g.mi];
        self.check_access(ctx, g.access, g.owner, &m.name.name, span);
        let outer = self.classes[g.owner].type_args.clone();
        let ns = self.class_ns(g.owner);
        let Some(mut matched) = self.match_generic_overload(
            ctx,
            &m.name.name,
            &m.overloads,
            &outer,
            type_args,
            args,
            span,
            None,
            &ns,
        ) else {
            return error_expr(span);
        };
        let checked = matched.given();
        let (ov_env, ov_ret) = (matched.env, matched.ret);
        // (The implementation's types are those of its module.)
        let impl_tys = self.with_ns(ns.clone(), |c| {
            c.infer_impl_type_args(
                &m.type_params,
                &m.params,
                m.ret.as_ref(),
                &outer,
                &ov_env,
                ov_ret,
                &checked,
            )
        });
        let Some(func) = self.instantiate_method(g.owner, g.mi, impl_tys, span) else {
            return error_expr(span);
        };
        let target = match this {
            Some(this) => OverloadTarget::Super { this },
            None => OverloadTarget::Direct,
        };
        self.emit_concrete_overload(ctx, target, func, &g.name, args, checked, ov_ret, span)
    }
}

/// Whether `is` holds for an expression that gives the value of `e`: itself, a
/// branch of it, an element or property, or what a function returns.
fn gives(e: &ast::Expr, is: &dyn Fn(Span) -> bool) -> bool {
    use ast::ExprKind as E;
    is(e.span)
        || match &e.kind {
            E::Cond { then, else_, .. } => gives(then, is) || gives(else_, is),
            E::Logical { lhs, rhs, .. } => gives(lhs, is) || gives(rhs, is),
            E::Comma(items) => items.last().is_some_and(|e| gives(e, is)),
            E::NonNull(e) | E::Satisfies { expr: e, .. } | E::Spread(e) => gives(e, is),
            E::Array(items) => items.iter().any(|e| gives(e, is)),
            E::Object(props) => props.iter().any(|(_, e)| gives(e, is)),
            // (One with a result type gives that.)
            E::Lambda(lam) if lam.ret.is_none() => match &lam.body {
                ast::LambdaBody::Expr(e) => gives(e, is),
                ast::LambdaBody::Block(b) => b.stmts.iter().any(|s| returns(s, is)),
            },
            _ => false,
        }
}

/// Whether [`gives`] holds for what a `return` in `s` returns.
fn returns(s: &ast::Stmt, is: &dyn Fn(Span) -> bool) -> bool {
    use ast::StmtKind as S;
    let any = |stmts: &[ast::Stmt]| stmts.iter().any(|s| returns(s, is));
    match &s.kind {
        S::Return(Some(e)) => gives(e, is),
        S::If { then, else_, .. } => {
            returns(then, is) || else_.as_ref().is_some_and(|s| returns(s, is))
        }
        S::While { body, .. }
        | S::DoWhile { body, .. }
        | S::For { body, .. }
        | S::ForIn { body, .. }
        | S::ForOf { body, .. }
        | S::Labeled { body, .. } => returns(body, is),
        S::Block(b) => any(&b.stmts),
        S::Try {
            body,
            catch,
            finally,
        } => {
            any(&body.stmts)
                || catch.as_ref().is_some_and(|c| any(&c.body.stmts))
                || finally.as_ref().is_some_and(|b| any(&b.stmts))
        }
        S::Switch { cases, .. } => cases.iter().any(|c| any(&c.body)),
        _ => false,
    }
}

/// Keeps in `common` the errors of `found` it has (all of them for the
/// first overload tried).
pub(crate) fn intersect_errors(common: &mut Option<Vec<Diagnostic>>, found: &[Diagnostic]) {
    let errors = found.iter().filter(|d| d.severity == Severity::Error);
    match common {
        None => *common = Some(errors.cloned().collect()),
        Some(c) => {
            let errors: Vec<&Diagnostic> = errors.collect();
            c.retain(|d| {
                errors
                    .iter()
                    .any(|e| e.span == d.span && e.message == d.message)
            });
        }
    }
}

/// Keeps `found` as the errors of the last overload tried that had any.
pub(crate) fn keep_errors(last: &mut Vec<Diagnostic>, found: Vec<Diagnostic>) {
    if found.iter().any(|d| d.severity == Severity::Error) {
        *last = found;
    }
}
