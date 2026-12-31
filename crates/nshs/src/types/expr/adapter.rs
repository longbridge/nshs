//! Functions made of others, to be used as ones of another type.

use crate::{
    diagnostics::{names::MemberName, Span},
    hir,
    hir::{ExprKind, Place, Ty},
    syntax::ast,
    types::{
        hir_build::{mk, seq},
        synth::{return_call, Params},
        Checker, FnCtx,
    },
};

/// The name of the object of a method used as a value, in the function that
/// calls it.
pub(super) const BOUND_OBJECT: &str = "#bound object";

impl Checker<'_> {
    /// Whether values of type `t` can be called (functions, functions with
    /// properties).
    pub(super) fn callable_ty(&mut self, t: Ty) -> bool {
        if t.signature().is_some() {
            return true;
        }
        if let Some(class) = self.class_index(t) {
            return self.classes[class].field(ast::CALL_MEMBER).is_some()
                || self.generic_function(t).is_some();
        }
        if self.is_generic_function_type(t) {
            return true;
        }
        self.members_of(t)
            .is_some_and(|m| m.fields.iter().any(|f| f.0 == ast::CALL_MEMBER))
    }

    /// Method `name` of `obj` as a function value: a closure calling it on
    /// `obj` (evaluated once), as `obj.name.bind(obj)`.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn bound_iface_method(
        &mut self,
        ctx: &mut FnCtx,
        obj: hir::Expr,
        name: &ast::Ident,
        params: Vec<Ty>,
        ret: Ty,
        rest: bool,
        span: Span,
    ) -> hir::Expr {
        let mut stmts = Vec::new();
        let tmp = self.bind_temp(ctx, obj, &mut stmts);
        let ex = |kind| ast::Expr { kind, span };
        // (What this function is called on, `o.f = a.m; o.f()`, is left for
        // the method.)
        let scope = ctx.scopes.last_mut().expect("scope");
        let bound = match &tmp.kind {
            ast::ExprKind::Ident(id) => scope.get(&id.name).cloned(),
            _ => None,
        };
        scope.extend(bound.map(|b| (BOUND_OBJECT.to_string(), b)));
        let tmp = crate::types::destructure::name_expr(BOUND_OBJECT, span);
        let arg = |i: usize| ast::Ident {
            name: format!("#arg{i}"),
            span,
        };
        let n = params.len();
        let call = ex(ast::ExprKind::Call {
            optional: false,
            callee: Box::new(ex(ast::ExprKind::Member {
                object: Box::new(tmp),
                property: name.clone(),
                optional: false,
            })),
            type_args: Vec::new(),
            args: (0..n)
                .map(|i| {
                    let a = ex(ast::ExprKind::Ident(arg(i)));
                    if rest && i + 1 == n {
                        ex(ast::ExprKind::Spread(Box::new(a)))
                    } else {
                        a
                    }
                })
                .collect(),
        });
        let lam = ast::Lambda {
            name: None,
            inferred_name: None,
            params: (0..n)
                .map(|i| ast::Param {
                    name: arg(i),
                    ty: None,
                    optional: false,
                    default: None,
                    rest: rest && i + 1 == n,
                    pattern: None,
                    span,
                })
                .collect(),
            ret: None,
            body: ast::LambdaBody::Expr(Box::new(call)),
            is_arrow: true,
            is_async: false,
            is_generator: false,
            span,
        };
        let value = self.check_lambda_with(ctx, &lam, Some(params), Some(ret));
        if let ExprKind::Closure { func, .. } = &value.kind {
            self.note_method_value(*func, &name.name);
        }
        let ty = value.ty;
        seq(stmts, value, ty, span)
    }

    /// The dictionary type of `t`: itself, or its one dictionary member
    /// (`Record<string, V> | null`) with no other object types.
    pub(crate) fn dict_member(t: Ty) -> Option<Ty> {
        let dicts: Vec<Ty> = t
            .members()
            .into_iter()
            .filter(|m| m.dict_value().is_some())
            .collect();
        match dicts[..] {
            [d] if !t.members().iter().any(|m| m.is_structural()) => Some(d),
            _ => None,
        }
    }

    /// The one dictionary type among the members of `target` when `from`, an
    /// object type, is none of its other object types.
    pub(crate) fn dict_for(&mut self, from: Ty, target: Ty) -> Option<Ty> {
        let members = target.members();
        let mut dicts = members.iter().filter(|m| m.dict_value().is_some());
        let (Some(&dict), None) = (dicts.next(), dicts.next()) else {
            return None;
        };
        let other = (members.iter())
            .any(|&m| m.is_structural() && self.conversion_mismatch(from, m) == Some(None));
        (!other).then_some(dict)
    }

    /// Whether an object may be used as a dictionary with values of type
    /// `value` as it is: what is read of it by name converts to the type.
    pub(crate) fn used_as_dict(&self, value: Ty) -> bool {
        value.is_dynamic() || self.castable(value) || value.non_null().signature().is_some()
    }

    /// Whether `from`, an object or dictionary type, is used as a dictionary
    /// of type `to`: the same object (see [`ExprKind::DictGet`]).
    pub(crate) fn dict_view(&mut self, from: Ty, to: Ty) -> bool {
        let Some(want) = to.dict_value().filter(|&v| self.used_as_dict(v)) else {
            return false;
        };
        if let Some(have) = from.dict_value() {
            return self.can_coerce_to(have, want);
        }
        if want.is_dynamic() {
            return self.is_non_primitive(from);
        }
        let Some(members) = self.members_of(from) else {
            return false;
        };
        if members.methods.iter().any(|m| !m.0.is_accessor()) {
            return false;
        }
        let Some(fields) = self.fields_of(from) else {
            return false;
        };
        let types: Vec<Ty> = (fields.iter().map(|f| f.1)).chain(members.index).collect();
        types.into_iter().all(|t| self.can_coerce_to(t, want))
    }

    /// `x`, of an object type whose properties all convert to `dict`'s
    /// value type, as a new dictionary of them (by a synthesized function
    /// `<dictionary of>(o)`).
    pub(super) fn dict_copy(&mut self, x: &hir::Expr, dict: Ty) -> Option<hir::Expr> {
        let v = dict.dict_value()?;
        let from = x.ty;
        let members = self.members_of(from)?;
        if members.methods.iter().any(|m| !m.0.is_accessor()) {
            return None;
        }
        let fields = self.fields_of(from)?;
        let types = fields.iter().map(|f| f.1).chain(members.index);
        if !types
            .collect::<Vec<_>>()
            .into_iter()
            .all(|t| self.can_coerce_to(t, v))
        {
            return None;
        }
        let span = x.span;
        // (With other properties: as an `any` value is.)
        if members.index.is_some() {
            let value = self.coerce(x.clone(), Ty::Any);
            return Some(self.coerce(value, dict));
        }
        let params = Params::function(&[from], span);
        let mut entries = Vec::new();
        for (n, _) in &fields {
            let name = ast::Ident {
                name: n.clone(),
                span,
            };
            let read = self.iface_field_read(params.arg(0), &name, span)?;
            let (r, d) = self.speculate(|c| c.coerce(read, v));
            if d.has_errors() {
                return None;
            }
            entries.push((n.clone(), r));
        }
        let copy = mk(ExprKind::DictNew(entries), dict, span);
        let body = vec![hir::Stmt::Return(Some(copy))];
        let func = self.build_func("<dictionary of>".into(), params, dict, body, &[]);
        let args = vec![x.clone()];
        Some(mk(ExprKind::Call { func, args }, dict, span))
    }

    /// The function converting an `any` value to `target`, a function type
    /// or a union with function members whose other members `any` converts
    /// to: a function value becomes a closure of the type calling it at run
    /// time (its arguments as `any`, its result checked), unless it was made
    /// as one of them; other values convert to the other members (a
    /// `TypeError` when none fits).
    /// `None` when they do not convert.
    pub(crate) fn any_to_callable(&mut self, target: Ty) -> Option<hir::FuncId> {
        if let Some(&f) = self.any_casts.get(&target) {
            return f;
        }
        let members = target.flat().members();
        let (fns, rest): (Vec<Ty>, Vec<Ty>) = members
            .into_iter()
            .partition(|m| m.signature().is_some() && !m.is_structural());
        // (A parameter of `never` is no value: nothing calls the function. One
        // of no known type is of a lambda in a call that is being inferred.)
        for f in &fns {
            let (params, ret) = f.signature()?;
            let no_value = |&p: &Ty| matches!(p, Ty::Never | Ty::Void | Ty::Error);
            if params.iter().any(no_value) || ret == Ty::Error {
                return None;
            }
        }
        // (A closure of a type without a result would lose it.)
        let has_result = |f: &&Ty| f.signature().is_some_and(|(_, ret)| ret != Ty::Void);
        let called_as = *fns.iter().find(has_result).or(fns.first())?;
        let fty = Ty::union(fns.iter().copied());
        let rest = Ty::union(rest);
        if rest != Ty::Never && !(self.castable(rest) || rest.non_null().is_structural()) {
            return None;
        }
        let span = Span::default();
        let name = format!("<any as {target}>");
        // Reserved first: the result of the function type may be `target`.
        let id = self.push_synth_func(crate::types::synth::SynthFunc {
            name: name.clone(),
            params: vec![Ty::Any],
            ret: Some(target),
            hir: None,
            this_class: None,
            class_scope: None,
        });
        self.any_casts.insert(target, Some(id));
        let opened_before = self.opened_ifaces.len();
        let mark = self.diags.len();
        let value = || mk(ExprKind::Load(Place::Local(hir::LocalId(0))), Ty::Any, span);
        let adapter = self.any_fn_adapter(value(), called_as);
        let adapter = seq(Vec::new(), adapter, fty, span);
        let test = |test| {
            let expr = Box::new(value());
            Box::new(mk(ExprKind::TypeTest { expr, test }, Ty::Bool, span))
        };
        // (A function made as one of the type is itself.)
        let adapter = fns.iter().rfold(adapter, |adapter, f| {
            let kind = ExprKind::Cond {
                cond: test(hir::TypeTest::FnType(*f)),
                then: Box::new(seq(Vec::new(), value(), fty, span)),
                else_: Box::new(adapter),
            };
            mk(kind, fty, span)
        });
        let result = if rest == Ty::Never {
            // `undefined` stays that, as an unset variable of the type
            // has it; other values are a `TypeError`, as for other types.
            let unset = seq(Vec::new(), value(), fty, span);
            let cast = mk(ExprKind::CheckedCast(Box::new(value())), fty, span);
            let other = ExprKind::Cond {
                cond: test(hir::TypeTest::Nullish),
                then: Box::new(unset),
                else_: Box::new(cast),
            };
            mk(
                ExprKind::Cond {
                    cond: test(hir::TypeTest::Function),
                    then: Box::new(adapter),
                    else_: Box::new(mk(other, fty, span)),
                },
                target,
                span,
            )
        } else {
            let other = self.cast_dynamic(value(), rest);
            // (Wrapped: a conversion that only retypes keeps the cast's own
            // type.)
            let ty = other.ty;
            let other = seq(Vec::new(), other, ty, span);
            let other = self.coerce(other, target);
            let adapter = self.coerce(adapter, target);
            mk(
                ExprKind::Cond {
                    cond: test(hir::TypeTest::Function),
                    then: Box::new(adapter),
                    else_: Box::new(other),
                },
                target,
                span,
            )
        };
        if self.has_errors_since(mark) {
            self.diags.truncate(mark);
            self.any_casts.insert(target, None);
            return None;
        }
        self.funcs[id.0 as usize].hir = Some(hir::Function {
            name,
            params: vec![hir::LocalId(0)],
            ret: target,
            locals: vec![hir::Local {
                name: "<value>".into(),
                ty: Ty::Any,
                boxed: false,
            }],
            body: vec![hir::Stmt::Return(Some(result))],
            span,
            captures: None,
        });
        let opened: Vec<Ty> =
            self.opened_ifaces[opened_before.min(self.opened_ifaces.len())..].to_vec();
        self.sticky_opened.extend(opened);
        Some(id)
    }

    /// The function converting an `any` value to `target`, a promise or a
    /// union with one (`string | Promise<string>`) whose other members `any`
    /// converts to: a promise of another type argument becomes one settled
    /// as it is, its value checked.
    pub(super) fn any_to_promise_or(&mut self, target: Ty) -> Option<hir::FuncId> {
        let members = target.flat().members();
        let (promises, rest): (Vec<Ty>, Vec<Ty>) =
            (members.into_iter()).partition(|&m| self.promise_elem(m).is_some());
        let [promise] = promises[..] else {
            return None;
        };
        if let Some(&Some(f)) = self.any_casts.get(&target) {
            return Some(f);
        }
        let rest = Ty::union(rest);
        let elem = self.promise_elem(promise)?;
        if elem.is_dynamic() && rest == Ty::Never {
            return None;
        }
        let class = self.class_index(promise)?;
        let base = self.classes[class].parent?;
        let converts = self.castable(target)
            || self.castable(rest)
            || rest.non_null().is_structural()
            || self.any_to_callable(rest).is_some();
        if !converts {
            return None;
        }
        let span = Span::default();
        let params = Params::function(&[Ty::Any], span);
        let value = params.arg(0);
        let test = |class: usize| {
            let expr = Box::new(value.clone());
            let test = hir::TypeTest::Class(hir::ClassId(class as u32));
            Box::new(mk(ExprKind::TypeTest { expr, test }, Ty::Bool, span))
        };
        let same = seq(Vec::new(), value.clone(), promise, span);
        let same = self.coerce(same, target);
        let which = crate::types::prelude::PreludeClass::Promise;
        let args = vec![value.clone()];
        let settled = self.call_prelude_static_hir(which, "retype", &[elem], args, span);
        let settled = self.coerce(settled, target);
        let other = if (elem, rest) == (Ty::Undefined, Ty::Undefined) {
            // (`void | Promise<void>`: as any value is a `void`.)
            mk(ExprKind::Const(hir::Const::Undefined), Ty::Undefined, span)
        } else if self.castable(target) {
            // (No promise: it is not to be seen as one of the type.)
            self.register_cast_target(target);
            mk(ExprKind::CheckedCast(Box::new(value.clone())), target, span)
        } else {
            self.cast_dynamic(value.clone(), rest)
        };
        let ty = other.ty;
        let other = self.coerce(seq(Vec::new(), other, ty, span), target);
        let choose = |cond, then, else_| {
            let (then, else_) = (Box::new(then), Box::new(else_));
            mk(ExprKind::Cond { cond, then, else_ }, target, span)
        };
        // (Only a promise: also an object with a `then` of its own, see
        // `Promise.retype`.)
        let result = match rest {
            Ty::Never => choose(test(class), same, settled),
            _ => choose(test(class), same, choose(test(base), settled, other)),
        };
        let body = vec![hir::Stmt::Return(Some(result))];
        let id = self.build_func(format!("<any as {target}>"), params, target, body, &[]);
        self.views.tests_exactly(id);
        self.any_casts.insert(target, Some(id));
        Some(id)
    }

    /// The function converting a value of `from`, a function type and other
    /// types (`null`, `undefined`), to `target`, another function type
    /// (adapted, see `coerce`) and those: `None` when `from` is not such a
    /// union or the function does not convert.
    pub(super) fn optional_callback_adapter(
        &mut self,
        from: Ty,
        target: Ty,
    ) -> Option<hir::FuncId> {
        if !from.is_union() || target.is_dynamic() || from == target {
            return None;
        }
        let members = from.members();
        let (fns, rest): (Vec<Ty>, Vec<Ty>) = members.iter().partition(|m| m.signature().is_some());
        let [f] = fns[..] else {
            return None;
        };
        let targets = target.members();
        if targets.contains(&f)
            || !targets.iter().any(|m| m.signature().is_some())
            || !(rest.iter().all(|m| targets.contains(m))
                || self.can_coerce_to(Ty::union(rest.iter().copied()), target))
        {
            return None;
        }
        let span = Span::default();
        let params = Params::function(&[from], span);
        let value = |ty| params.arg_as(0, ty);
        let (then, diags) = self.speculate(|c| c.coerce(value(f), target));
        if diags.has_errors() {
            return None;
        }
        let rest = Ty::union(rest);
        let other = seq(Vec::new(), value(from), from, span);
        let other = self.narrow_expr(other, rest);
        let other = self.coerce(other, target);
        let body = mk(
            ExprKind::Cond {
                cond: Box::new(mk(
                    ExprKind::TypeTest {
                        expr: Box::new(value(from)),
                        test: hir::TypeTest::Function,
                    },
                    Ty::Bool,
                    span,
                )),
                then: Box::new(then),
                else_: Box::new(other),
            },
            target,
            span,
        );
        let name = format!("<{from} as {target}>");
        let body = vec![hir::Stmt::Return(Some(body))];
        Some(self.build_func(name, params, target, body, &[]))
    }

    /// An array of elements of type `elem` is made: code that has it as `any`
    /// may add functions called in another way than those of `elem` are.
    pub(crate) fn elements_adapted(&mut self, elem: Ty) {
        for m in elem.flat().members() {
            if m.signature().is_some() && !m.is_structural() {
                self.any_to_callable(m);
            }
        }
    }

    /// A closure of function type `fty` calling `f` (an `any` value) at
    /// run time: its arguments as `any`, its result converted to the
    /// type's.
    fn any_fn_adapter(&mut self, f: hir::Expr, fty: Ty) -> hir::Expr {
        let (_, ret) = fty.signature().expect("a function type");
        let params = Params::closure(fty, f.span);
        let mut args = vec![params.captured(Ty::Any)];
        let op = if fty.has_rest() {
            args.push(mk(
                ExprKind::Const(hir::Const::Undefined),
                Ty::Undefined,
                f.span,
            ));
            hir::InstPrim::ReflectSpread
        } else {
            hir::InstPrim::ReflectApply
        };
        args.extend(params.args());
        let call = self.any_prim(op, args, f.span);
        let body = if ret == Ty::Never {
            // (As in `return_converted`.)
            vec![hir::Stmt::Expr(call)]
        } else if ret == Ty::Void || ret == Ty::Undefined {
            let none = mk(
                ExprKind::Const(hir::Const::Undefined),
                Ty::Undefined,
                f.span,
            );
            let value = (ret == Ty::Undefined).then_some(none);
            vec![hir::Stmt::Expr(call), hir::Stmt::Return(value)]
        } else {
            let result = if ret == Ty::Any || ret == Ty::Unknown {
                self.coerce(call, ret)
            } else {
                self.convert_result(call, ret)
            };
            vec![hir::Stmt::Return(Some(result))]
        };
        let adapter = self.build_closure(&format!("<any as {fty}>"), params, f, body);
        if let ExprKind::Closure { func, .. } = &adapter.kind {
            self.note_adapter(*func);
            self.any_adapters.entry(fty).or_insert(*func);
        }
        adapter
    }

    /// A function as one returning a narrower type (`item as () => User`
    /// for `() => Row`, `User` a member of `Row`), with the same parameters
    /// or subtypes of them with the same representation: a function calling
    /// it whose result is checked at run time (the narrowing `as` of the
    /// result, a `TypeError` when it is not of the type).
    pub(crate) fn fn_downcast(
        &mut self,
        x: &hir::Expr,
        target: Ty,
        span: Span,
    ) -> Option<hir::Expr> {
        let (hp, hr) = x.ty.signature()?;
        let (wp, wr) = target.signature()?;
        if hp.len() != wp.len()
            || x.ty.has_rest() != target.has_rest()
            || hr == wr
            || !self.params_accept(&hp, &wp)
        {
            return None;
        }
        let params = Params::closure(target, span);
        let call = params.call_captured(x.ty, params.args_as(&hp));
        let (y, d) = self.speculate(|c| c.narrow_checked(call, wr));
        let checked = match &y.kind {
            ExprKind::UnboxValue(inner) => matches!(inner.kind, ExprKind::NonNull(_)),
            kind => matches!(kind, ExprKind::CheckedCast(_) | ExprKind::NonNull(_)),
        };
        if d.has_errors() || y.ty != wr || !checked {
            return None;
        }
        let body = return_call(y, wr);
        Some(self.build_closure("<as>", params, x.clone(), body))
    }
}
