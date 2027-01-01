//! Generic methods of interfaces: what implements them. A class has a generic
//! method of its own; an object literal a property that is a generic function
//! (`{ m: <T>(x: T) => x }`, `{ m<T>(x: T) { ... } }`), or one written without
//! types (`{ m: (x) => x }`), which is one function for all type arguments:
//! what the type parameters are part of is `any` to it.
//!
//! A call names an instance (`IfaceInfo::generic_instances`); each class gets
//! the function that stands for its method there.

use super::Members;
use crate::{
    diagnostics::Span,
    hir::{self as hir, ExprKind, FuncId, Place, Ty},
    syntax::ast,
    types::{
        class::{GenericMethod, MethodInfo},
        generics::{mentions, GenericSig},
        hir_build::{error_expr, mk},
        prelude::PreludeFn,
        signature::Signature,
        synth::{return_call, Params},
        Checker, FnCtx,
    },
};

/// What a class has for a generic method.
pub(super) enum Source {
    /// A generic method of its own.
    Method(GenericMethod),
    /// Field `.0` with generic functions: values of class `.1`, with method
    /// `.2`.
    Generic(usize, usize, GenericMethod),
    /// A method without type parameters.
    Plain(MethodInfo),
    /// The function it is the class of (see
    /// [`Checker::named_function_value`]).
    Named(FuncId),
    /// Field `.0` with functions of type `.1` (see
    /// [`Checker::contextual_type`]).
    Function(usize, Ty),
}

/// A method of an interface that is an instance of a generic one.
struct InstanceCall {
    iface: hir::IfaceId,
    method: u32,
    params: Vec<Ty>,
    ret: Ty,
}

impl InstanceCall {
    /// The call with `args`, the object first.
    fn on(self, args: Vec<hir::Expr>, span: Span) -> hir::Expr {
        let kind = ExprKind::CallIface {
            iface: self.iface,
            method: self.method,
            args,
        };
        mk(kind, self.ret, span)
    }
}

/// What an interface declares: the interface and the index of the signature.
type Sig = (usize, usize);

impl Checker<'_> {
    /// `obj.m<T>(args)` for generic method `name` of interface type `obj.ty`:
    /// a call of the interface method for the instance.
    pub(crate) fn generic_iface_call(
        &mut self,
        ctx: &mut FnCtx,
        obj: hir::Expr,
        name: &str,
        type_args: &[ast::TypeExpr],
        args: &[ast::Expr],
        span: Span,
    ) -> hir::Expr {
        let Some((of, type_params, params, ret)) = self.generic_member_sig(obj.ty, name) else {
            return error_expr(span);
        };
        let outer = self.ifaces[of.0].type_args.clone();
        let sig = GenericSig {
            type_params: &type_params,
            params: &params,
            ret: Some(&ret),
            outer: outer.clone(),
            ns: self.iface_ns(of.0),
        };
        let Some((tys, checked)) = self.infer_call(ctx, &sig, type_args, args, span) else {
            return error_expr(span);
        };
        // (The signature's types resolve where the interface is declared.)
        let tys = self.with_ns(sig.ns.clone(), |this| {
            this.with_defaults(&type_params, tys, &outer)
        });
        let Some(call) = self.iface_instance(obj.ty, name, &sig, tys, span) else {
            return error_expr(span);
        };
        let mut all = vec![obj];
        all.extend(match params.last().is_some_and(|p| p.rest) {
            true => self.check_rest_args(ctx, name, &call.params, args, span),
            false => self.instance_args(ctx, name, &call.params, args, checked, span),
        });
        call.on(all, span)
    }

    /// Generic method `name` of `obj`, a value of an interface type, as a
    /// function: of the type arguments given, or those the function type
    /// expected gives.
    pub(crate) fn generic_iface_value(
        &mut self,
        obj: hir::Expr,
        name: &str,
        type_args: Result<Vec<Ty>, Option<Ty>>,
        span: Span,
    ) -> hir::Expr {
        let Some((of, type_params, params, ret)) = self.generic_member_sig(obj.ty, name) else {
            return error_expr(span);
        };
        let sig = GenericSig {
            type_params: &type_params,
            params: &params,
            ret: Some(&ret),
            outer: self.ifaces[of.0].type_args.clone(),
            ns: self.iface_ns(of.0),
        };
        let tys = match type_args {
            Ok(tys) => tys,
            Err(expected) => self.value_type_args(&sig, expected),
        };
        let Some(call) = self.iface_instance(obj.ty, name, &sig, tys, span) else {
            return error_expr(span);
        };
        let rest = params.last().is_some_and(|p| p.rest);
        let fty = Ty::func_rest(call.params.clone(), call.ret, rest);
        let params = Params::closure(fty, span);
        let mut args = vec![params.captured(obj.ty)];
        args.extend(params.args());
        let ret = call.ret;
        let body = return_call(call.on(args, span), ret);
        self.build_closure(&format!("<bound {name}>"), params, obj, body)
    }

    /// The signature of generic method `name` of interface type `ty`.
    #[allow(clippy::type_complexity)]
    fn generic_member_sig(
        &mut self,
        ty: Ty,
        name: &str,
    ) -> Option<(Sig, Vec<ast::TypeParam>, Vec<ast::Param>, ast::TypeExpr)> {
        let members = self.members_of(ty)?;
        let of = members.generic.iter().find(|g| g.0 == name)?;
        let sig = (of.1, of.2);
        let (type_params, params, ret) = self.generic_sig(sig)?;
        Some((sig, type_params, params, ret))
    }

    /// The instance for `tys` of generic method `name`, declared as `sig`, of
    /// interface type `ty`.
    fn iface_instance(
        &mut self,
        ty: Ty,
        name: &str,
        sig: &GenericSig,
        tys: Vec<Ty>,
        span: Span,
    ) -> Option<InstanceCall> {
        let env = self.with_ns(sig.ns.clone(), |this| {
            this.with_type_env(&sig.outer, |this| {
                this.type_arguments(sig.type_params, &tys, name, span)
            })
        })?;
        let full = [sig.outer.clone(), env].concat();
        let (params, ret) = self.with_ns(sig.ns.clone(), |this| {
            this.with_type_env(&full, |this| {
                // (An optional parameter's type with `undefined`.)
                let of = |p: &ast::Param| match &p.ty {
                    Some(t) if p.optional => Ty::union([this.resolve_type(t), Ty::Undefined]),
                    Some(t) => this.resolve_type(t),
                    None => Ty::Error,
                };
                let params: Vec<Ty> = sig.params.iter().map(of).collect();
                (params, this.resolve_type(sig.ret.expect("declared")))
            })
        });
        let owner = self.iface_index(ty)?;
        let methods = self.members_of(ty)?.methods.len();
        let known = &mut self.ifaces[owner].generic_instances;
        let k = match known.iter().position(|x| x.0 == name && x.1 == tys) {
            Some(k) => k,
            None => {
                known.push((name.to_string(), tys, params.clone(), ret));
                known.len() - 1
            }
        };
        Some(InstanceCall {
            iface: self.iface_id(ty),
            method: (methods + k) as u32,
            params,
            ret,
        })
    }

    /// Whether `ty` is a type of generic functions.
    pub(crate) fn is_generic_function_type(&self, ty: Ty) -> bool {
        let of = self.iface_index(ty).map(|i| &self.ifaces[i].members);
        of.is_some_and(|m| m.generic.iter().any(|g| g.0 == ast::CALL_METHOD))
    }

    /// The type of the functions without type parameters that are values of
    /// the type `to` of generic functions.
    pub(crate) fn generic_context(&mut self, to: Ty) -> Option<Ty> {
        self.iface_index(to)?;
        let members = self.members_of(to)?;
        let of = members.generic.iter().find(|g| g.0 == ast::CALL_METHOD)?;
        self.contextual_type((of.1, of.2))
    }

    /// Generic function `template` as a value for all type arguments: an
    /// object of a class of its own.
    pub(crate) fn named_function_value(&mut self, template: FuncId, span: Span) -> hir::Expr {
        let known = self.named_functions.iter().find(|f| *f.1 == template);
        let class = match known {
            Some((&class, _)) => class,
            None => {
                let name = self.funcs[template.0 as usize].name.clone();
                let ty = Ty::new_class(&name);
                let class = self.anonymous_class(name, ty, Vec::new(), hir::ClassKind::Function);
                self.named_functions.insert(class, template);
                class
            }
        };
        let literal = ExprKind::ObjectLit {
            class: hir::ClassId(class as u32),
            fields: Vec::new(),
            own: Vec::new(),
        };
        mk(literal, self.classes[class].ty, span)
    }

    pub(super) fn generic_source(&self, class: usize, name: &str) -> Option<Source> {
        let c = &self.classes[class];
        let mut methods = c.generic_methods.iter();
        if let Some(g) = methods.find(|g| g.name == name && !g.is_static) {
            return Some(Source::Method(g.clone()));
        }
        if let Some(m) = c.method(name) {
            return Some(Source::Plain(m.clone()));
        }
        if let Some(&template) = self.named_functions.get(&class) {
            return Some(Source::Named(template));
        }
        let name = match name {
            ast::CALL_METHOD => ast::CALL_MEMBER,
            _ => name,
        };
        let (field, f) = c.field(name)?;
        if let Some((of, g)) = self.generic_function(f.ty) {
            return Some(Source::Generic(field, of, g.clone()));
        }
        f.ty.signature()?;
        Some(Source::Function(field, f.ty))
    }

    /// The parts of signature `sig`, a generic method's.
    #[allow(clippy::type_complexity)]
    fn generic_sig(
        &self,
        (decl, i): Sig,
    ) -> Option<(Vec<ast::TypeParam>, Vec<ast::Param>, ast::TypeExpr)> {
        match &self.ifaces[decl].sigs[i] {
            ast::MemberSig::Method {
                type_params,
                params,
                ret,
                ..
            } => Some((type_params.clone(), params.clone(), ret.clone())),
            _ => None,
        }
    }

    /// The type of a function without type parameters that implements the
    /// generic signature `sig`: `any` for what a type parameter is part of.
    pub(super) fn contextual_type(&mut self, sig: Sig) -> Option<Ty> {
        if let Some(&ty) = self.contextual_types.get(&sig) {
            return ty;
        }
        let ty = self.contextual_type_(sig);
        self.contextual_types.insert(sig, ty);
        ty
    }

    fn contextual_type_(&mut self, sig: Sig) -> Option<Ty> {
        let (type_params, params, ret) = self.generic_sig(sig)?;
        let env = self.ifaces[sig.0].type_args.clone();
        let ns = self.iface_ns(sig.0);
        let rest = params.last().is_some_and(|p| p.rest);
        self.with_ns(ns, |this| {
            this.with_type_env(&env, |this| {
                let mut of = |ty: &ast::TypeExpr| match mentions(ty, &type_params) {
                    true => Ty::Any,
                    false => this.resolve_type(ty),
                };
                let mut types = Vec::with_capacity(params.len());
                for p in &params {
                    let ty = of(p.ty.as_ref()?);
                    if p.rest && ty == Ty::Any {
                        return None;
                    }
                    types.push(match p.optional && ty != Ty::Any {
                        true => Ty::union([ty, Ty::Undefined]),
                        false => ty,
                    });
                }
                let ret = of(&ret);
                Some(Ty::func_rest(types, ret, rest))
            })
        })
    }

    /// Why what class `class` has for the generic method `sig`, `name`, does
    /// not implement it, if it does not.
    pub(super) fn generic_mismatch(
        &mut self,
        class: usize,
        name: &str,
        sig: Sig,
    ) -> Option<String> {
        // (Its types may refer to the class and the interface: they fit
        // unless something else does not.)
        let pair = (class, sig);
        if self.generic_fits_assumed.contains(&pair) {
            return None;
        }
        self.generic_fits_assumed.push(pair);
        let why = self.generic_mismatch_(class, name, sig);
        self.generic_fits_assumed.pop();
        why
    }

    fn generic_mismatch_(&mut self, class: usize, name: &str, sig: Sig) -> Option<String> {
        let different = || Some(format!("generic method `{name}` has a different signature"));
        let Some(source) = self.generic_source(class, name) else {
            return Some(format!("generic method `{name}` is missing"));
        };
        let (of, ns, outer) = match source {
            Source::Function(_, ty) => {
                let fits = self.contextual_type(sig) == Some(ty);
                return if fits { None } else { different() };
            }
            Source::Plain(m) => {
                let have = self.func_signature(m.func);
                let have = Ty::func_rest(have.params, have.ret, have.rest);
                let want = self.contextual_type(sig);
                let fits = want.is_some_and(|want| self.can_coerce_to(have, want));
                return if fits { None } else { different() };
            }
            Source::Named(f) => {
                let ns = self.function_ns(f);
                let decl = self.function_generic(f).expect("a generic function");
                let of = (
                    decl.type_params.clone(),
                    decl.params.clone(),
                    decl.ret.clone(),
                );
                (of, ns, Vec::new())
            }
            Source::Method(g) | Source::Generic(_, _, g) => {
                let m = &self.class_decl(g.owner).methods[g.mi];
                if !m.overloads.is_empty() {
                    return None;
                }
                let of = (m.type_params.clone(), m.params.clone(), m.ret.clone());
                let outer = self.classes[g.owner].type_args.clone();
                (of, self.class_ns(g.owner), outer)
            }
        };
        let of = GenericSig {
            type_params: &of.0,
            params: &of.1,
            ret: of.2.as_ref(),
            outer,
            ns,
        };
        if self.generic_params_fit(&of, sig) {
            return None;
        }
        different()
    }

    /// Whether a generic function `m` takes the arguments of `sig`, the type
    /// parameters any types. (Those of the calls made are converted, see
    /// [`Self::generic_entry`].)
    fn generic_params_fit(&mut self, m: &GenericSig, sig: Sig) -> bool {
        let Some((type_params, wanted, ret)) = self.generic_sig(sig) else {
            return true;
        };
        let required = |p: &&ast::Param| p.default.is_none() && !p.optional && !p.rest;
        let has_rest = |params: &[ast::Param]| params.last().is_some_and(|p| p.rest);
        if m.params.iter().filter(required).count() > wanted.len() && !has_rest(&wanted) {
            return false;
        }
        if has_rest(m.params) || has_rest(&wanted) {
            return true;
        }
        // (A type parameter is only itself; types it is part of are compared
        // when the calls are known.)
        let concrete = |this: &mut Self, env: &[(String, Ty)], ns: String, ty: &ast::TypeExpr| {
            this.with_ns(ns, |this| {
                this.with_type_env(env, |this| this.resolve_type(ty))
            })
        };
        let is_param = |ty: &ast::TypeExpr, of: &[ast::TypeParam]| matches!(ty, ast::TypeExpr::Named(id) if of.iter().any(|p| p.name.name == id.name));
        let (want_env, want_ns) = (self.ifaces[sig.0].type_args.clone(), self.iface_ns(sig.0));
        let params = (wanted.iter().zip(m.params)).map(|(w, h)| (w.ty.as_ref(), h.ty.as_ref()));
        for (i, pair) in [(Some(&ret), m.ret)].into_iter().chain(params).enumerate() {
            let (Some(want), Some(have)) = pair else {
                continue;
            };
            let known = (
                !mentions(want, &type_params),
                !mentions(have, m.type_params),
            );
            let of_have = |this: &mut Self| concrete(this, &m.outer, m.ns.clone(), have);
            let of_want = |this: &mut Self| concrete(this, &want_env, want_ns.clone(), want);
            let fits = match known {
                (true, true) => {
                    let (want, have) = (of_want(self), of_have(self));
                    [want, have].contains(&Ty::Error)
                        || want == Ty::Void
                        || self.can_coerce_to(want, have)
                        || self.can_coerce_to(have, want)
                }
                (false, true) if is_param(want, &type_params) => {
                    let have = of_have(self);
                    have.is_dynamic() || i == 0 && have == Ty::Never
                }
                _ => true,
            };
            if !fits {
                return false;
            }
        }
        true
    }

    /// Whether the last parameter of generic method `name` of an interface is
    /// a rest parameter.
    fn generic_rest(&self, members: &Members, name: &str) -> bool {
        let of = members.generic.iter().find(|g| g.0 == name);
        let sig = of.and_then(|g| self.generic_sig((g.1, g.2)));
        sig.is_some_and(|(_, params, _)| params.last().is_some_and(|p| p.rest))
    }

    /// The function of `class` for a call of a generic method of an interface
    /// with `members`: `None` for a class that has a method of that name by
    /// chance (none of its objects is used as the interface).
    pub(super) fn generic_entry(
        &mut self,
        class: usize,
        members: &Members,
        (name, tys, params, ret): &(String, Vec<Ty>, Vec<Ty>, Ty),
    ) -> Option<FuncId> {
        let want = Signature {
            params: params.clone(),
            rest: self.generic_rest(members, name),
            ret: *ret,
        };
        let key = (class, name.clone(), want.clone());
        if let Some(&entry) = self.generic_entries.get(&key) {
            return entry;
        }
        let entry = match self.generic_source(class, name)? {
            Source::Method(g) => self.generic_instance(class, &g, tys, &want),
            Source::Generic(field, of, g) => {
                let inner = self.generic_instance(of, &g, tys, &want)?;
                let params = Params::method(class, self.classes[class].ty, &want.params);
                let mut args = vec![self.field_of_this(class, field, &params)];
                args.extend(params.args());
                let call = mk(
                    ExprKind::Call { func: inner, args },
                    want.ret,
                    Span::default(),
                );
                let name = format!("{}.{name}#as", self.classes[class].name);
                let body = return_call(call, want.ret);
                Some(self.build_func(name, params, want.ret, body, &[]))
            }
            Source::Plain(m) => {
                let have = self.func_signature(m.func);
                let fits = self.signature_fits(&have, &want, Some((class, &m)));
                fits.then(|| self.method_thunk(class, &m, &want))
            }
            Source::Named(template) => self.named_entry(class, template, tys, &want),
            Source::Function(field, ty) => self.function_entry(class, name, (field, ty), &want),
        };
        self.generic_entries.insert(key, entry);
        entry
    }

    fn field_of_this(&self, class: usize, field: usize, params: &Params) -> hir::Expr {
        let place = Place::Field {
            object: Box::new(params.this()),
            class: hir::ClassId(class as u32),
            field: field as u32,
        };
        let ty = self.classes[class].fields[field].ty;
        mk(ExprKind::Load(place), ty, Span::default())
    }

    /// The instance for `tys` of generic function `template`, whose class
    /// `class` is, for calls made with the signature `want`.
    fn named_entry(
        &mut self,
        class: usize,
        template: FuncId,
        tys: &[Ty],
        want: &Signature,
    ) -> Option<FuncId> {
        let to = Ty::func_rest(want.params.clone(), want.ret, want.rest);
        let (f, diags) = self.speculate(|this| {
            let same = this.function_generic(template)?.type_params.len() == tys.len();
            let of = |t: &Ty| ast::TypeExpr::Internal(t.to_raw(), Span::default());
            let given: Vec<ast::TypeExpr> = tys.iter().filter(|_| same).map(of).collect();
            let f = this.generic_value(template, &given, Some(to), Span::default());
            Some(this.coerce(f, to))
        });
        let callee = Box::new(f.filter(|f| !diags.has_errors() && f.ty == to)?);
        let params = Params::method(class, self.classes[class].ty, &want.params);
        let args = params.args();
        let call = mk(
            ExprKind::CallClosure { callee, args },
            want.ret,
            Span::default(),
        );
        let name = format!("{}#as", self.classes[class].name);
        let body = return_call(call, want.ret);
        Some(self.build_func(name, params, want.ret, body, &[]))
    }

    /// The instance for `tys` of generic method `g` of `class`, for calls
    /// made with the signature `want`.
    fn generic_instance(
        &mut self,
        class: usize,
        g: &GenericMethod,
        tys: &[Ty],
        want: &Signature,
    ) -> Option<FuncId> {
        let m = &self.class_decl(g.owner).methods[g.mi];
        let span = m.name.span;
        let tys = match m.type_params.len() == tys.len() {
            true => tys.to_vec(),
            // (Another number of type parameters: those the call gives.)
            false => {
                let sig = GenericSig {
                    type_params: &m.type_params,
                    params: &m.params,
                    ret: m.ret.as_ref(),
                    outer: self.classes[g.owner].type_args.clone(),
                    ns: self.class_ns(g.owner),
                };
                let of = Ty::func_rest(want.params.clone(), want.ret, want.rest);
                self.value_type_args(&sig, Some(of))
            }
        };
        let m = MethodInfo {
            name: g.name.clone(),
            func: self.instantiate_method(g.owner, g.mi, tys.clone(), span)?,
            slot: u32::MAX,
            owner: g.owner,
            access: g.access,
            is_abstract: false,
            type_args: Some(tys),
        };
        let have = self.func_signature(m.func);
        let fits = have == *want || self.signature_fits(&have, want, Some((class, &m)));
        fits.then(|| self.method_thunk(class, &m, want))
    }

    /// What calls the function of type `ty` in field `field` (see
    /// [`Self::contextual_type`]) for calls made with the signature `want`.
    fn function_entry(
        &mut self,
        class: usize,
        name: &str,
        (field, ty): (usize, Ty),
        want: &Signature,
    ) -> Option<FuncId> {
        let (tys, ret) = ty.signature()?;
        if tys.len() != want.params.len() {
            return None;
        }
        let params = Params::method(class, self.classes[class].ty, &want.params);
        let args = (params.args().into_iter().zip(tys)).map(|(a, &t)| self.coerce(a, t));
        let args = args.collect();
        let callee = Box::new(self.field_of_this(class, field, &params));
        let call = mk(ExprKind::CallClosure { callee, args }, ret, Span::default());
        let body = match want.ret {
            Ty::Void => return_call(call, Ty::Void),
            to => return_call(self.narrowed_result(call, to), to),
        };
        let name = format!("{}.{name}#as", self.classes[class].name);
        Some(self.build_func(name, params, want.ret, body, &[]))
    }

    /// The body of a function standing for method `name` of another
    /// signature, which cannot be called: a `TypeError`.
    pub(super) fn mismatch(&mut self, name: &str) -> Vec<hir::Stmt> {
        let span = Span::default();
        let message = Self::str_const(&format!("`{name}` has a different signature"), span);
        let fail = self.call_prelude_fn_hir(PreludeFn::SignatureMismatch, &[], vec![message], span);
        vec![hir::Stmt::Expr(fail), hir::Stmt::Return(None)]
    }

    /// The entry of a class with another generic method of that name.
    pub(super) fn mismatch_entry(&mut self, name: &str) -> FuncId {
        if let Some(&entry) = self.mismatch_entries.get(name) {
            return entry;
        }
        let body = self.mismatch(name);
        let params = Params::function(&[], Span::default());
        let entry = self.build_func("<mismatch>".into(), params, Ty::Void, body, &[]);
        self.mismatch_entries.insert(name.to_string(), entry);
        entry
    }
}
