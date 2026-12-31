//! Accessors and methods as values (M7.5).
//!
//! `get x()` / `set x(v)` are methods named `get#x` / `set#x`. Reading
//! `o.x` calls the getter; assigning calls the setter, with the receiver
//! and the new value held in temporaries (compound assignment and `++`
//! read through the getter first). Reading a method without calling it
//! creates a closure capturing the receiver.

use crate::{
    diagnostics::{
        codes,
        map::HashMap,
        names::{getter, setter},
        Span,
    },
    hir::{self as hir, ExprKind, FuncId, Ty},
    syntax::ast,
    types::{
        class::{GenericMethod, MethodInfo, StaticMember},
        defaults::Given,
        destructure::{e, ident, member, name_expr},
        generics::GenericSig,
        hir_build::{error_expr, mk, seq},
        overriding::MethodRef,
        synth::{return_call, Params},
        Binding, Checker, FnCtx,
    },
};

/// A write to a place that is no variable or field: through an accessor or
/// an index operator, or to a property of an `any`.
#[derive(Clone, Copy)]
pub(crate) enum Write<'e> {
    /// `o.x = v` or `o.x op= v`.
    Assign(Option<ast::BinaryOp>, &'e ast::Expr),
    /// `o.x++` and friends.
    Update { increment: bool, prefix: bool },
}

/// Bound-method adapters, by class, method name and type arguments.
pub(crate) type BoundMethods = HashMap<(usize, String, Option<Vec<Ty>>), FuncId>;

impl Checker<'_> {
    /// Whether `class` reads `name` through an accessor (it has a getter or
    /// a setter and no field of that name).
    pub(crate) fn has_accessor(&self, class: usize, name: &str) -> bool {
        let c = &self.classes[class];
        c.field(name).is_none()
            && (c.method(&getter(name)).is_some() || c.method(&setter(name)).is_some())
    }

    /// `o.x` through a getter.
    pub(crate) fn getter_read(
        &mut self,
        ctx: &mut FnCtx,
        obj: hir::Expr,
        class: usize,
        property: &ast::Ident,
        span: Span,
    ) -> hir::Expr {
        let name = getter(&property.name);
        if self.classes[class].method(&name).is_none() {
            self.error(
                codes::NO_PROPERTY,
                format!("property `{}` has a setter but no getter", property.name),
                property.span,
            );
            return error_expr(span);
        }
        let id = ident(&name, property.span);
        let e = self.instance_call(ctx, obj, class, &id, &[], span);
        self.as_receiver(class, class, &name, e)
    }

    /// A new constant temporary holding `value`, declared in the current
    /// scope; returns a reference to it.
    pub(crate) fn bind_temp(
        &mut self,
        ctx: &mut FnCtx,
        value: hir::Expr,
        out: &mut Vec<hir::Stmt>,
    ) -> ast::Expr {
        self.temps += 1;
        let name = format!("#tmp{}", self.temps);
        let span = value.span;
        let local = ctx.add_local(&name, value.ty);
        ctx.scopes.last_mut().expect("scope").insert(
            name.clone(),
            Binding::Local {
                id: local,
                mutable: false,
            },
        );
        out.push(hir::Stmt::Let { local, init: value });
        name_expr(&name, span)
    }

    /// Assignments (and `++` / `--`) to a property that is an accessor;
    /// `None` when `target` is something else.
    pub(crate) fn accessor_write(
        &mut self,
        ctx: &mut FnCtx,
        target: &ast::Expr,
        write: Write,
        span: Span,
    ) -> Option<hir::Expr> {
        // (`o[KEY]` with a constant `KEY`.)
        let named;
        let mut target = target;
        if let ast::ExprKind::Index { object, index, .. } = &target.kind {
            let property = ast::Ident {
                name: self.static_prop_key(ctx, index)?,
                span: index.span,
            };
            let object = object.clone();
            named = ast::Expr {
                kind: ast::ExprKind::Member {
                    object,
                    property,
                    optional: false,
                },
                span: target.span,
            };
            target = &named;
        }
        let ast::ExprKind::Member {
            object,
            property,
            optional: false,
        } = &target.kind
        else {
            // (`o[key]` where the key is known: `o.key`.)
            let ast::ExprKind::Index {
                object,
                index,
                optional: false,
            } = &target.kind
            else {
                return None;
            };
            let name = self.static_prop_key(ctx, index)?;
            if !self.accessors.any(&name) {
                return None;
            }
            let named = member(object, &name, target.span);
            return self.accessor_write(ctx, &named, write, span);
        };
        if !self.accessors.any(&property.name) {
            return None;
        }
        let mut stmts = Vec::new();
        // `C.x = v`: a static accessor.
        if let ast::ExprKind::Ident(id) = &object.kind {
            if let Some(Binding::Class(c)) = self.lookup(ctx, &id.name) {
                let statics = &self.classes[c].statics;
                let own = statics.get(&property.name);
                if matches!(own, Some(StaticMember::Field { .. }))
                    || !(statics.contains_key(&getter(&property.name))
                        || statics.contains_key(&setter(&property.name)))
                {
                    return None;
                }
                let setter_param = match statics.get(&setter(&property.name)) {
                    Some(&crate::types::class::StaticMember::Method { func, .. }) => {
                        Some(self.setter_param(func, span))
                    }
                    _ => None,
                };
                let recv = (**object).clone();
                return Some(self.write_accessor(
                    ctx,
                    recv,
                    property,
                    setter_param,
                    write,
                    stmts,
                    span,
                ));
            }
        }
        // `super.x = v`: the base class's setter, called on `this`.
        if matches!(object.kind, ast::ExprKind::Super) {
            let parent = self.super_object(ctx, span)?.0;
            let set = self.classes[parent].method(&setter(&property.name));
            let set = set.map(|m| m.func);
            let param = set.map(|f| self.setter_param(f, span));
            let recv = (**object).clone();
            return Some(self.write_accessor(ctx, recv, property, param, write, stmts, span));
        }
        // An instance accessor: the receiver's type is needed first. Paths
        // (`a.b.c`) are typed without evaluating them; anything else goes to
        // a temporary.
        let ty = match self.path_of(ctx, object) {
            Some((_, t)) => t,
            // `this` (kept as is: a constructor assigns its readonly
            // fields through it).
            None if matches!(object.kind, ast::ExprKind::This) => {
                self.check_expr(ctx, object, None).ty
            }
            None => {
                let obj = self.check_expr(ctx, object, None);
                if obj.ty == Ty::Error {
                    if let Write::Assign(_, v) = write {
                        self.check_expr(ctx, v, None);
                    }
                    return Some(error_expr(span));
                }
                let tmp = self.bind_temp(ctx, obj, &mut stmts);
                let target = e(
                    ast::ExprKind::Member {
                        object: Box::new(tmp),
                        property: property.clone(),
                        optional: false,
                    },
                    target.span,
                );
                let value = match self.accessor_write(ctx, &target, write, span) {
                    Some(v) => v,
                    None => match write {
                        Write::Assign(op, v) => {
                            self.assign(ctx, op.map(ast::AssignOp::Binary), &target, v, span)
                        }
                        Write::Update { increment, prefix } => {
                            self.update(ctx, &target, increment, prefix, span)
                        }
                    },
                };
                let ty = value.ty;
                return Some(seq(stmts, value, ty, span));
            }
        };
        // `length` of a string (read-only) or an array (shortens it).
        if property.name == "length" && crate::types::proto::is_builtin_impl(ty) {
            let set_param = (ty != Ty::Str && !ty.is_readonly_array()).then_some((Ty::F64, false));
            let obj = self.check_expr(ctx, object, None);
            let recv = self.bind_temp(ctx, obj, &mut stmts);
            return Some(self.write_accessor(ctx, recv, property, set_param, write, stmts, span));
        }
        if let Some(members) = self.members_of(ty) {
            let ty_of = ty;
            let gname = getter(&property.name);
            let sname = setter(&property.name);
            let has_get = members.methods.iter().any(|m| m.0 == gname);
            let set_param = members
                .methods
                .iter()
                .find(|m| m.0 == sname)
                .map(|m| m.1.first().copied().unwrap_or(Ty::Error))
                .map(|ty| (ty, self.iface_converts(ty_of, &sname, span)));
            if has_get || set_param.is_some() {
                let obj = self.check_expr(ctx, object, None);
                let recv = self.bind_temp(ctx, obj, &mut stmts);
                return Some(
                    self.write_accessor(ctx, recv, property, set_param, write, stmts, span),
                );
            }
            return None;
        }
        let class = self.class_index(ty)?;
        if !self.has_accessor(class, &property.name) {
            return None;
        }
        let set_param = self.classes[class]
            .method(&setter(&property.name))
            .map(|m| m.func);
        let set_param = set_param.map(|f| self.setter_param(f, span));
        let obj = self.check_expr(ctx, object, None);
        let recv = self.bind_temp(ctx, obj, &mut stmts);
        Some(self.write_accessor(ctx, recv, property, set_param, write, stmts, span))
    }

    /// The type of the parameter of setter `func`, and whether an `any`
    /// assigned at `span` is converted to it.
    fn setter_param(&mut self, func: hir::FuncId, span: Span) -> (Ty, bool) {
        let params = self.funcs[func.0 as usize].params.clone();
        let decls = self.param_decls(func);
        let converts = self.converting_params(func, &decls, &params, span);
        let converts = converts.first().is_some_and(|c| *c);
        (params.first().copied().unwrap_or(Ty::Error), converts)
    }

    /// Calls the setter of `recv.property` (`recv` may be evaluated more
    /// than once) with the new value; the result is the value assigned, or
    /// for postfix `++` / `--` the old value.
    #[allow(clippy::too_many_arguments)]
    fn write_accessor(
        &mut self,
        ctx: &mut FnCtx,
        recv: ast::Expr,
        property: &ast::Ident,
        set_param: Option<(Ty, bool)>,
        write: Write,
        mut stmts: Vec<hir::Stmt>,
        span: Span,
    ) -> hir::Expr {
        let Some((param, converts)) = set_param else {
            self.readonly(property);
            if let Write::Assign(_, v) = write {
                self.check_expr(ctx, v, None);
            }
            return error_expr(span);
        };
        let read = member(&recv, &property.name, property.span);
        let binary = |op, lhs: ast::Expr, rhs: ast::Expr| {
            e(
                ast::ExprKind::Binary {
                    op,
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                },
                span,
            )
        };
        let (new, old) = match write {
            Write::Assign(None, v) => (v.clone(), None),
            Write::Assign(Some(op), v) => (binary(op, read, v.clone()), None),
            Write::Update { increment, prefix } => {
                let current = self.check_expr(ctx, &read, None);
                let ty = current.ty;
                let old = self.bind_temp(ctx, current, &mut stmts);
                let Some(new) = self.step_expr(&old, ty, increment, span) else {
                    return error_expr(span);
                };
                (new, (!prefix).then_some(old))
            }
        };
        let value = self.converting(converts, |c| c.check_expr_for(ctx, &new, param));
        let nullish = [Ty::Null, Ty::Undefined].into_iter();
        let not_given = Ty::union(nullish.filter(|&t| !value.ty.has_member(t)));
        let mut value = self.converting(converts, |c| c.coerce_value(ctx, value, param));
        // (As it is known to be after the assignment, as in TypeScript.)
        let known = param.without(not_given);
        if known != param && known != Ty::Never {
            value = self.narrow_expr(value, known);
        }
        let value = self.bind_temp(ctx, value, &mut stmts);
        let builtin = property.name == "length"
            && self
                .path_of(ctx, &recv)
                .is_some_and(|(_, t)| crate::types::proto::is_builtin_impl(t));
        let call = if builtin {
            let target = self.check_expr(ctx, &recv, None);
            let v = self.check_expr(ctx, &value, None);
            mk(
                ExprKind::Intrinsic {
                    op: hir::Intrinsic::SetLength,
                    args: vec![target, v],
                },
                Ty::Void,
                span,
            )
        } else {
            let call = e(
                ast::ExprKind::Call {
                    optional: false,
                    callee: Box::new(member(&recv, &setter(&property.name), property.span)),
                    type_args: Vec::new(),
                    args: vec![value.clone()],
                },
                span,
            );
            self.check_expr(ctx, &call, None)
        };
        stmts.push(hir::Stmt::Expr(call));
        let result = self.check_expr(ctx, &old.unwrap_or(value), None);
        let ty = result.ty;
        seq(stmts, result, ty, span)
    }

    /// `o.method` without a call: a closure capturing `o` that calls the
    /// method (through the vtable when it may be overridden).
    pub(crate) fn bound_method(
        &mut self,
        obj: hir::Expr,
        class: usize,
        m: MethodRef,
        span: Span,
    ) -> hir::Expr {
        let ret = self.method_ret(m.func, span);
        let (params, given) = self.value_params(m.func);
        let (fty, tuple) = Self::value_type(params, ret, self.func_shape(m.func).rest);
        let key = (class, m.name.to_string(), m.type_args.map(<[Ty]>::to_vec));
        let w = match self.bound_methods.get(&key) {
            Some(&w) => w,
            None => {
                let w = self.bound_adapter(class, m, given, (fty, tuple), span);
                self.bound_methods.insert(key, w);
                w
            }
        };
        mk(
            ExprKind::Closure {
                func: w,
                captures: vec![obj],
            },
            fty,
            span,
        )
    }

    /// `o.method` without a call for generic method `g`: of the type
    /// arguments the function type expected gives (of their constraints, or
    /// `unknown`, where it gives none: `typeof p.then`).
    pub(crate) fn generic_method_value(
        &mut self,
        ctx: &mut FnCtx,
        obj: hir::Expr,
        class: usize,
        g: &GenericMethod,
        span: Span,
    ) -> hir::Expr {
        let expected = self.call_expected.filter(|e| e.0 == span).map(|e| e.1);
        let m = &self.class_decl(g.owner).methods[g.mi];
        self.check_access(ctx, g.access, g.owner, &m.name.name, span);
        // (A generic function: the object itself, until it is converted.)
        let is_function = |t: Ty| t.non_null().signature().is_some();
        if g.name == ast::CALL_METHOD && !expected.is_some_and(is_function) {
            return obj;
        }
        self.generic_method_of(obj, (class, g), Err(expected), span)
    }

    /// [`Self::generic_method_value`] of method `g` of `class`, of the type
    /// arguments given, or those the function type expected gives.
    pub(crate) fn generic_method_of(
        &mut self,
        obj: hir::Expr,
        (class, g): (usize, &GenericMethod),
        type_args: Result<Vec<Ty>, Option<Ty>>,
        span: Span,
    ) -> hir::Expr {
        let m = &self.class_decl(g.owner).methods[g.mi];
        let sig = GenericSig {
            type_params: &m.type_params,
            params: &m.params,
            ret: m.ret.as_ref(),
            outer: self.classes[g.owner].type_args.clone(),
            ns: self.class_ns(g.owner),
        };
        let tys = match type_args {
            Ok(tys) => tys,
            Err(expected) => self.value_type_args(&sig, expected),
        };
        let instance = self.instantiate_method(g.owner, g.mi, tys.clone(), span);
        let slot = self.generic_slot(class, &g.name, &tys);
        let func = self.classes[class].vtable.get(slot as usize).copied();
        let (Some(_), Some(func)) = (instance, func) else {
            return error_expr(span);
        };
        let method = MethodRef {
            name: &g.name,
            type_args: Some(&tys),
            slot,
            func,
        };
        self.bound_method(obj, class, method, span)
    }

    /// `super.method` without a call: a closure capturing `this` that calls
    /// the base class's method itself.
    pub(crate) fn super_method_value(
        &mut self,
        this: hir::Expr,
        m: &MethodInfo,
        span: Span,
    ) -> hir::Expr {
        let ret = self.method_ret(m.func, span);
        let (params, given) = self.value_params(m.func);
        let (fty, tuple) = Self::value_type(params, ret, self.func_shape(m.func).rest);
        let params = Params::closure(fty, span);
        let mut args = vec![params.captured(this.ty)];
        args.extend(self.with_tuple(params.args(), tuple, span));
        let func = self.given_callee(m.func, given);
        let body = return_call(mk(ExprKind::Call { func, args }, ret, span), ret);
        self.build_closure(&format!("<super.{}>", m.name), params, this, body)
    }

    /// The function of closures of type `fty` that call method `m` of the
    /// object of `class` they capture, passing `given`.
    fn bound_adapter(
        &mut self,
        class: usize,
        method: MethodRef,
        given: Given,
        (fty, tuple): (Ty, Option<Ty>),
        span: Span,
    ) -> FuncId {
        let (_, ret) = fty.signature().expect("a function type");
        let recv_ty = self.classes[class].ty;
        let params = Params::closure(fty, span);
        let mut args = vec![params.captured(recv_ty)];
        args.extend(self.with_tuple(params.args(), tuple, span));
        let (name, func) = (method.name.to_string(), method.func);
        let callee = self.given_callee(func, given);
        let kind = self.virtual_call(class, method, callee, args);
        let body = return_call(mk(kind, ret, span), ret);
        let shown = format!("<bound {}.{name}>", self.classes[class].name);
        let w = self.build_func(shown, params, ret, body, &[recv_ty]);
        self.note_function_value(w, func, &name);
        self.note_method_value(w, &name);
        w
    }
}
