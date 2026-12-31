//! Methods given to built-in types by `X.prototype.m = function (this: T,
//! ...) { ... };` (`FnDecl::proto`). Only the prelude may do this: built-in
//! types are not extended or patched by programs (a function taking the
//! value does the same without changing every program's strings).
//!
//! The assignment is a declaration: `x.m(args)` on a value of the type `X`
//! denotes is a direct call of the function with `x` as its first argument
//! (the receiver, parameter `this`), so it is inlined like any other call.

use crate::{
    diagnostics::{codes, names::MemberName, Span},
    hir::{self as hir, ExprKind, FuncId, Ty},
    syntax::ast,
    types::{
        destructure::name_expr,
        generics::GenericSig,
        hir_build::{error_expr, mk},
        synth::{return_call, Params, SynthFunc},
        Binding, Checker, FnCtx, FuncSource, RetMode,
    },
};

/// The built-in constructors whose prototypes can be given methods
/// (`Object`'s: all values have them, see `object_proto_call`). Those of a
/// class are found after its own ([`Checker::class_proto_call`]): only
/// programs using them have them.
pub(crate) const PROTO_CLASSES: [&str; 12] = [
    "String",
    "Number",
    "Boolean",
    "Array",
    "Object",
    "Set",
    "Generator",
    "Map",
    "WeakMap",
    "Uint8Array",
    "DataView",
    "__bigint",
];

/// The methods of arrays and strings that the compiler knows, the others being
/// the prelude's.
pub(crate) const COMPILER_METHODS: [(&str, &[&str]); 2] = [
    ("Array", &["push", "pop"]),
    (
        "String",
        &["split", "replace", "replaceAll", "match", "search"],
    ),
];

/// The constructor whose prototype has the methods of values of type `ty`.
pub(crate) fn proto_class(ty: Ty) -> Option<&'static str> {
    if ty == Ty::Str {
        Some("String")
    } else if ty.is_numeric() {
        Some("Number")
    } else if ty == Ty::Bool {
        Some("Boolean")
    } else if ty.elem().is_some() {
        Some("Array")
    } else {
        None
    }
}

/// Whether values of type `ty` are built-in values that may be interface
/// values, their methods being those of their prototype: strings and
/// arrays.
pub(crate) fn is_builtin_impl(ty: Ty) -> bool {
    ty == Ty::Str || (ty.elem().is_some() && !ty.is_union())
}

impl Checker<'_> {
    /// The prototype method `name` of built-in values of type `recv`
    /// (strings and arrays), instantiated for `recv`: what implements
    /// interface method `name` for such values. Overloaded methods are not
    /// considered.
    pub(crate) fn proto_method_for(&mut self, recv: Ty, name: &str) -> Option<FuncId> {
        if !is_builtin_impl(recv) {
            return None;
        }
        match name {
            "get#length" => return Some(self.length_thunk(recv, false)),
            "set#length" => return Some(self.length_thunk(recv, true)),
            _ => {}
        }
        let class = proto_class(recv)?;
        let template = *self
            .proto_methods
            .get(&(class.to_string(), name.to_string()))?;
        if self.funcs[template.0 as usize].type_params.is_empty() {
            return Some(template);
        }
        let FuncSource::Function(item) = self.funcs[template.0 as usize].source else {
            return None;
        };
        let module = self.module;
        let ast::Item::Function(decl) = &module.items[item] else {
            return None;
        };
        if !decl.overloads.is_empty() {
            return None;
        }
        // The type arguments from the receiver (parameter `this`).
        let vars: crate::diagnostics::map::HashSet<String> = decl
            .type_params
            .iter()
            .map(|p| p.name.name.clone())
            .collect();
        let mut bindings = crate::diagnostics::map::HashMap::default();
        let this = self.arg_type_expr(&decl.params, 0)?;
        let ns = self.item_ns(item);
        self.with_ns(ns, |c| c.unify_te(this, recv, &vars, &mut bindings));
        let tys = decl
            .type_params
            .iter()
            .map(|p| bindings.get(&p.name.name).copied())
            .collect::<Option<Vec<_>>>()?;
        self.instantiate_fn(template, tys, Span::default())
    }

    /// Whether built-in values of type `recv` have method `name`.
    pub(crate) fn has_builtin_method(&self, recv: Ty, name: &str) -> bool {
        let known = match recv.elem() {
            Some(_) => &COMPILER_METHODS[0],
            None => &COMPILER_METHODS[1],
        };
        let class = proto_class(recv).unwrap_or("Array");
        let key = (class.to_string(), name.to_string());
        known.1.contains(&name) || self.proto_methods.contains_key(&key)
    }

    /// What implements member `name` of an interface, of parameters `params`
    /// and result `ret`, for built-in values of type `recv`: the method of
    /// that name, called through a conversion when its signature is another
    /// one TypeScript allows (`push(...items)` for `push(item: T)`), or bound
    /// when `name` is the getter of a function property.
    pub(crate) fn builtin_entry(
        &mut self,
        recv: Ty,
        name: &str,
        params: &[Ty],
        ret: Ty,
    ) -> Option<FuncId> {
        if let Some(f) = self.proto_method_for(recv, name) {
            if self.funcs[f.0 as usize].ret.is_none() {
                self.ensure_checked(f, None);
            }
            // (The first parameter is `this`.)
            let f_info = &self.funcs[f.0 as usize];
            let same = f_info.params.len() == params.len() + 1 && f_info.params[1..] == *params;
            if same && f_info.ret == Some(ret) {
                return Some(f);
            }
            if name.is_accessor() {
                return None;
            }
        }
        let key = (recv, name.to_string(), params.to_vec(), ret);
        if let Some(&f) = self.builtin_entries.get(&key) {
            return f;
        }
        let made = self.make_builtin_entry(recv, name, params, ret);
        self.builtin_entries.insert(key, made);
        made
    }

    fn make_builtin_entry(
        &mut self,
        recv: Ty,
        name: &str,
        params: &[Ty],
        ret: Ty,
    ) -> Option<FuncId> {
        let span = Span::default();
        let of = proto_class(recv).unwrap_or("Array");
        let of_name = name.accessor_of().unwrap_or(name);
        let mut ctx = FnCtx::new(RetMode::Known(ret), false, self.globals.len());
        let mut names = Vec::new();
        for (i, &ty) in [recv].iter().chain(params).enumerate() {
            let name = ast::Ident {
                name: format!("#p{i}"),
                span,
            };
            let id = ctx.add_local(&name.name, ty);
            self.declare_local(&mut ctx, &name, Binding::Local { id, mutable: false });
            names.push(name_expr(&name.name, span));
        }
        let args = names.split_off(1);
        let expr = |kind| ast::Expr { kind, span };
        let member = expr(ast::ExprKind::Member {
            object: Box::new(names.remove(0)),
            property: ast::Ident {
                name: of_name.to_string(),
                span,
            },
            optional: false,
        });
        let ret = if name.is_setter() { Ty::Void } else { ret };
        let body = if name.is_setter() {
            params[0].non_null().signature()?;
            let what = format!("{of_name} of [object {of}]");
            let what = vec![Self::str_const(&what, span)];
            let no_setter = crate::types::prelude::PreludeFn::NoSetter;
            let fail = self.call_prelude_fn_hir(no_setter, &[], what, span);
            vec![hir::Stmt::Expr(fail)]
        } else {
            if name.is_getter() {
                ret.non_null().signature()?;
            }
            // (`this.m`, or `this.m(...)`.)
            let value = match name.is_getter() {
                true => member,
                false => expr(ast::ExprKind::Call {
                    callee: Box::new(member),
                    type_args: Vec::new(),
                    args,
                    optional: false,
                }),
            };
            let (value, diags) = self.speculate(|c| match ret {
                Ty::Void => c.check_expr(&mut ctx, &value, None),
                _ => c.check_expr_coerce(&mut ctx, &value, ret),
            });
            if diags.has_errors() || value.ty == Ty::Error {
                return None;
            }
            return_call(value, ret)
        };
        let name = format!("{of}.prototype.{name}");
        Some(self.push_synth_func(SynthFunc {
            name: name.clone(),
            params: [recv].iter().chain(params).copied().collect(),
            ret: Some(ret),
            hir: Some(hir::Function {
                name,
                params: (0..=params.len() as u32).map(hir::LocalId).collect(),
                ret,
                locals: ctx.locals,
                body,
                span,
                captures: None,
            }),
            this_class: None,
            class_scope: None,
        }))
    }

    /// The accessor of property `length` of built-in values of type `recv`
    /// (a string or an array) for interface values: the getter gives the
    /// length as a `number`; the setter assigns it (`Intrinsic::SetLength`:
    /// shortens an array, throws for a string).
    fn length_thunk(&mut self, recv: Ty, setter: bool) -> FuncId {
        if let Some(&id) = self.length_thunks.get(&(recv, setter)) {
            return id;
        }
        let span = Span::default();
        let written = if setter { &[Ty::F64][..] } else { &[] };
        let params = Params::proto_method(recv, written);
        let (ret, body) = if setter {
            let set = ExprKind::Intrinsic {
                op: hir::Intrinsic::SetLength,
                args: params.args(),
            };
            (Ty::Void, return_call(mk(set, Ty::Void, span), Ty::Void))
        } else {
            let of = Box::new(params.arg(0));
            let len = if recv == Ty::Str {
                ExprKind::StrLen(of)
            } else {
                ExprKind::ArrayLen(of)
            };
            let len = ExprKind::Convert(Box::new(mk(len, Ty::I32, span)));
            (Ty::F64, return_call(mk(len, Ty::F64, span), Ty::F64))
        };
        let name = format!(
            "{}.prototype.{}#length",
            proto_class(recv).unwrap_or("Array"),
            if setter { "set" } else { "get" }
        );
        let id = self.build_func(name, params, ret, body, &[]);
        self.length_thunks.insert((recv, setter), id);
        id
    }

    /// Records the prototype method `f` declared as `id`.
    pub(crate) fn declare_proto(&mut self, f: &ast::FnDecl, id: FuncId) {
        let Some((class, method)) = &f.proto else {
            return;
        };
        if !self.in_prelude(f.span) {
            self.diags.push(
                crate::diagnostics::Diagnostic::error(
                    codes::PROTOTYPE,
                    "modifying a prototype at run time is not supported",
                )
                .with_span(f.name.span)
                .with_help(format!(
                    "write a function taking the value instead, e.g. `function {method}(x: ...)`"
                )),
            );
            return;
        }
        if !PROTO_CLASSES.contains(&class.as_str()) {
            self.error(
                codes::NOT_IMPLEMENTED,
                format!(
                    "methods can be added only to the prototypes of {}, not `{class}`",
                    PROTO_CLASSES.join(", ")
                ),
                f.name.span,
            );
            return;
        }
        self.funcs[id.0 as usize].name = format!("{class}.prototype.{method}");
        // A later declaration replaces an earlier one (as an assignment
        // would).
        self.proto_methods
            .insert((class.clone(), method.clone()), id);
    }

    /// `obj.method(args)` for a method added to the prototype of `obj`'s
    /// type; `Err` gives the receiver back when there is none.
    pub(crate) fn proto_call(
        &mut self,
        ctx: &mut FnCtx,
        obj: hir::Expr,
        method: &ast::Ident,
        type_args: &[ast::TypeExpr],
        args: &[ast::Expr],
        span: Span,
    ) -> Result<hir::Expr, hir::Expr> {
        match proto_class(obj.ty) {
            Some(class) => self.proto_call_of(ctx, class, obj, method, type_args, args, span),
            None => Err(obj),
        }
    }

    /// `obj.method(args)` for a method the prelude gave to the prototype of
    /// `obj`'s class (`Set`), or of one it extends.
    pub(crate) fn class_proto_call(
        &mut self,
        ctx: &mut FnCtx,
        obj: hir::Expr,
        method: &ast::Ident,
        type_args: &[ast::TypeExpr],
        args: &[ast::Expr],
        span: Span,
    ) -> Result<hir::Expr, hir::Expr> {
        let of = self.class_index(obj.ty);
        let class = std::iter::successors(of, |&c| self.classes[c].parent).find_map(|c| {
            let template = self.classes[c].template.unwrap_or(c);
            let class = PROTO_CLASSES.iter().find(
                |name| matches!(self.prelude_get(name), Some(Binding::Class(t)) if t == template),
            )?;
            Some((self.classes[c].ty, *class))
        });
        let Some((ty, class)) = class else {
            return Err(obj);
        };
        let key = (class.to_string(), method.name.clone());
        if !self.proto_methods.contains_key(&key) {
            return Err(obj);
        }
        let obj = self.coerce(obj, ty);
        self.proto_call_of(ctx, class, obj, method, type_args, args, span)
    }

    /// `obj.method(args)` for a method every object has (`hasOwnProperty`),
    /// of an object whose type has none of that name.
    pub(crate) fn object_proto_call(
        &mut self,
        ctx: &mut FnCtx,
        obj: hir::Expr,
        method: &ast::Ident,
        args: &[ast::Expr],
        span: Span,
    ) -> Result<hir::Expr, hir::Expr> {
        let is_object = |m: &Ty| m.is_reference() && !m.is_nullish() && m.signature().is_none();
        if !obj.ty.members().iter().all(is_object) || !self.has_object_method(&method.name) {
            return Err(obj);
        }
        let obj = self.coerce(obj, Ty::Unknown);
        self.proto_call_of(ctx, "Object", obj, method, &[], args, span)
    }

    /// Whether every object has method `name`.
    pub(crate) fn has_object_method(&self, name: &str) -> bool {
        let key = ("Object".to_string(), name.to_string());
        self.proto_methods.contains_key(&key)
    }

    /// [`Self::proto_call`] of a method of `class`'s prototype.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn proto_call_of(
        &mut self,
        ctx: &mut FnCtx,
        class: &str,
        obj: hir::Expr,
        method: &ast::Ident,
        type_args: &[ast::TypeExpr],
        args: &[ast::Expr],
        span: Span,
    ) -> Result<hir::Expr, hir::Expr> {
        let Some(&template) = self
            .proto_methods
            .get(&(class.to_string(), method.name.clone()))
        else {
            return Err(obj);
        };
        let name = format!("{class}.prototype.{}", method.name);
        let FuncSource::Function(item) = self.funcs[template.0 as usize].source else {
            unreachable!("prototype methods are top-level functions")
        };
        let module = self.module;
        let ast::Item::Function(decl) = &module.items[item] else {
            unreachable!()
        };
        let generic = !self.funcs[template.0 as usize].type_params.is_empty();
        let mut overload_ret = None;
        let (func, checked) = if !decl.overloads.is_empty() {
            let ns = self.item_ns(item);
            let Some(mut m) = self.match_generic_overload(
                ctx,
                &name,
                &decl.overloads,
                &[],
                type_args,
                args,
                span,
                Some(obj.ty),
                &ns,
            ) else {
                return Ok(error_expr(span));
            };
            let checked = m.given();
            let (env, ret) = (m.env, m.ret);
            overload_ret = Some(ret);
            let func = if generic {
                let mut all = vec![Some(obj.clone())];
                all.extend(checked.iter().cloned());
                let tys = self.infer_impl_type_args(
                    &decl.type_params,
                    &decl.params,
                    decl.ret.as_ref(),
                    &[],
                    &env,
                    ret,
                    &all,
                );
                match self.instantiate_fn(template, tys, span) {
                    Some(f) => f,
                    None => return Ok(error_expr(span)),
                }
            } else {
                template
            };
            (func, checked)
        } else if generic {
            let sig = GenericSig {
                type_params: &decl.type_params,
                params: &decl.params,
                ret: decl.ret.as_ref(),
                outer: Vec::new(),
                ns: self.item_ns(item),
            };
            let Some((tys, checked)) =
                self.infer_call_with_first(ctx, &sig, obj.ty, type_args, args, span)
            else {
                return Ok(error_expr(span));
            };
            if tys.contains(&Ty::Error) {
                return Ok(error_expr(span));
            }
            let Some(func) = self.instantiate_fn(template, tys, span) else {
                return Ok(error_expr(span));
            };
            (func, checked)
        } else {
            (template, Vec::new())
        };
        // A version for this number of rest arguments, if any.
        let spread = args
            .iter()
            .any(|a| matches!(a.kind, ast::ExprKind::Spread(_)));
        let func = self
            .rest_spec_n(func, args.len() + 1, spread)
            .unwrap_or(func);
        let ret = self.method_ret(func, span);
        let (callee, all) = self.finish_call_with_first(ctx, &name, func, obj, args, checked, span);
        let call = hir::Expr {
            kind: ExprKind::Call {
                func: callee,
                args: all,
            },
            ty: ret,
            span,
        };
        // The type the matching overload signature gives.
        Ok(match overload_ret {
            Some(t) if t != ret => self.coerce(call, t),
            _ => call,
        })
    }
}
