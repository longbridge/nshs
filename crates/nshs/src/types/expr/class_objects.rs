//! What JavaScript finds through the prototypes of objects: `C.prototype`,
//! `x.constructor`, and methods called on another object
//! (`C.prototype.m.call(x, ...)`, bound at compile time). The objects
//! themselves are the prelude's (`__ClassObject`, `prelude/object.ts`), one
//! per class, made when first asked for.

use crate::{
    diagnostics::{
        names::{getter, setter, MemberName, ITSELF},
        Span,
    },
    hir::{self as hir, Ty},
    syntax::ast,
    types::{
        hir_build::{error_expr, mk, seq},
        narrow::PropPresence,
        prelude::PreludeFn,
        Binding, Checker, FnCtx, GlobalInfo, RetMode,
    },
};

/// The built-in classes the prelude has no class of the same name for.
pub(crate) const BUILTIN_CLASSES: [&str; 8] = [
    "Array", "Object", "String", "Number", "Boolean", "Function", "BigInt", "Symbol",
];

/// The name of a class without its type arguments: all instances of a
/// generic class are one class at run time.
fn untyped_name(name: &str) -> String {
    name.split('<').next().unwrap_or(name).to_string()
}

/// `...e` in an object literal.
fn spread(e: &ast::Expr) -> (ast::Ident, ast::Expr) {
    let name = "...".to_string();
    (ast::Ident { name, span: e.span }, e.clone())
}

impl Checker<'_> {
    /// The names of the class expression `e` names and of its base classes
    /// (as `Intrinsic::ClassNames` gives those of an object), if it names
    /// one.
    fn named_class(&mut self, ctx: &FnCtx, e: &ast::Expr) -> Option<Vec<String>> {
        let ast::ExprKind::Ident(id) = &e.kind else {
            return None;
        };
        let class = match self.lookup(ctx, &id.name) {
            Some(Binding::Class(c)) => Some(c),
            // (Not a declaration of the program of that name.)
            b if BUILTIN_CLASSES.contains(&id.name.as_str())
                && (b.is_none() || b == self.prelude_get(&id.name)) =>
            {
                None
            }
            _ => return None,
        };
        let mut names = match class {
            None => vec![id.name.clone()],
            some => self.class_names(some),
        };
        if id.name != "Object" {
            names.push("Object".into());
        }
        Some(names)
    }

    /// The names of `class` and those it extends.
    pub(super) fn class_names(&mut self, mut class: Option<usize>) -> Vec<String> {
        let mut names = Vec::new();
        while let Some(c) = class {
            names.push(untyped_name(&self.classes[c].name));
            class = match self.classes[c].parent {
                None => self.declared_base(c),
                parent => parent,
            };
        }
        names
    }

    /// The base class class `c` (perhaps a generic one, without a resolved
    /// base) declares.
    fn declared_base(&mut self, c: usize) -> Option<usize> {
        if self.classes[c].item == usize::MAX {
            return None;
        }
        let (base, _) = self.class_decl(c).extends.as_ref()?;
        let ns = self.class_ns(c);
        match self.with_ns(ns, |c| c.module_get(&base.name)) {
            Some(Binding::Class(b)) => Some(b),
            _ => None,
        }
    }

    /// The prelude's object of the class `e` names (see [`Self::named_class`]).
    fn class_object(&mut self, ctx: &mut FnCtx, e: &ast::Expr) -> Option<hir::Expr> {
        let names = self.named_class(ctx, e)?;
        let ex = |kind| ast::Expr { kind, span: e.span };
        let names = names.into_iter().map(|n| ex(ast::ExprKind::Str(n)));
        let names = ex(ast::ExprKind::Array(names.collect()));
        let names = self.check_expr(ctx, &names, Some(Ty::array(Ty::Str)));
        Some(self.call_prelude_fn_hir(PreludeFn::ClassNamed, &[], vec![names], e.span))
    }

    /// `C.prototype`, unless `C` is no class.
    pub(super) fn class_prototype(
        &mut self,
        ctx: &mut FnCtx,
        class: &ast::Expr,
        property: &ast::Ident,
        span: Span,
    ) -> Option<hir::Expr> {
        // (`Object.prototype` is a constant of the prelude.)
        let is_object = matches!(&class.kind, ast::ExprKind::Ident(id) if id.name == "Object");
        if property.name != "prototype" || is_object {
            return None;
        }
        let object = self.class_object(ctx, class)?;
        Some(self.prototype_of(object, span))
    }

    /// The prototype of `class`, a class object, whose methods may be asked
    /// for by any name.
    pub(super) fn prototype_of(&mut self, class: hir::Expr, span: Span) -> hir::Expr {
        self.any_called_by_key |= !self.in_prelude(span);
        self.call_prelude_fn_hir(PreludeFn::PrototypeOf, &[], vec![class], span)
    }

    /// The names of the class `C` (see [`Self::named_class`]) of `prototype`,
    /// `C.prototype`, a class other than `Object`: its is a constant of the
    /// prelude.
    pub(crate) fn prototype_class(
        &mut self,
        ctx: &FnCtx,
        prototype: &ast::Expr,
    ) -> Option<Vec<String>> {
        let ast::ExprKind::Member {
            object, property, ..
        } = &prototype.kind
        else {
            return None;
        };
        if property.name != "prototype" {
            return None;
        }
        self.named_class(ctx, object)
            .filter(|names| names.len() > 1)
    }

    /// Whether `object.name` is one of the methods of `Object.prototype`.
    pub(super) fn is_object_method(&self, ctx: &FnCtx, object: &ast::Expr, name: &str) -> bool {
        let ast::ExprKind::Member {
            object, property, ..
        } = &uncast(object).kind
        else {
            return matches!(&object.kind, ast::ExprKind::Ident(id) if id.name == "Object.prototype")
                && object_method(name);
        };
        let is_object = matches!(&object.kind, ast::ExprKind::Ident(id)
            if id.name == "Object" && self.lookup(ctx, "Object") == self.prelude_get("Object"));
        is_object && property.name == "prototype" && object_method(name)
    }

    /// Whether `C.prototype`, `prototype`, has the property `name`.
    pub(super) fn prototype_has(
        &mut self,
        ctx: &mut FnCtx,
        prototype: &ast::Expr,
        name: &ast::Ident,
    ) -> Option<bool> {
        let prototype = uncast(prototype);
        let names = self.prototype_class(ctx, prototype)?;
        if name.name == "constructor" || object_method(&name.name) {
            return Some(true);
        }
        if (self.prototype_method(ctx, prototype, name, name.span)).is_some() {
            return Some(true);
        }
        // (An accessor's.)
        let ast::ExprKind::Member { object: class, .. } = &prototype.kind else {
            unreachable!("a prototype");
        };
        let class = match &class.kind {
            ast::ExprKind::Ident(id) => match self.lookup(ctx, &id.name) {
                Some(Binding::Class(c)) => Some(c),
                _ => None,
            },
            _ => None,
        };
        let accessor = [getter(&name.name), setter(&name.name)]
            .iter()
            .any(|m| self.declares_method(class, m));
        let length = name.name == "length" && matches!(names[0].as_str(), "Array" | "String");
        Some(accessor || length)
    }

    /// `C.prototype.m` without a call: a function calling the method `m` of
    /// the object it is called on.
    pub(super) fn prototype_method(
        &mut self,
        ctx: &mut FnCtx,
        prototype: &ast::Expr,
        method: &ast::Ident,
        span: Span,
    ) -> Option<hir::Expr> {
        let prototype = uncast(prototype);
        let names = self.prototype_class(ctx, prototype)?;
        let ast::ExprKind::Member { object: class, .. } = &prototype.kind else {
            unreachable!("a prototype");
        };
        let class = match &class.kind {
            ast::ExprKind::Ident(id) => match self.lookup(ctx, &id.name) {
                Some(Binding::Class(c)) => Some(c),
                _ => None,
            },
            _ => None,
        };
        let key = (class, names[0].clone(), method.name.clone());
        if let Some(value) = self.prototype_values.get(&key) {
            return Some(hir::Expr {
                span,
                ..value.clone()
            });
        }
        // (Of a class of the program, with its types.)
        if let Some(c) = class.filter(|&c| self.classes[c].type_params.is_empty()) {
            self.resolve_class(c);
            if let Some(func) = self.classes[c].method(&method.name).map(|m| m.func) {
                let of = self.func_signature(func);
                let this = self.classes[c].ty;
                // (One with a default value may be left out.)
                let decls = self.param_decls(func);
                let given = |i: usize| decls.get(i).is_some_and(|p| p.default.is_some());
                let params = of.params.into_iter().enumerate();
                let params = params.map(|(i, ty)| (ty, given(i))).collect();
                let function = super::fn_methods::method_function(
                    prototype,
                    method,
                    (this, params, of.rest),
                    span,
                );
                self.any_called.insert(method.name.clone());
                return Some(self.prototype_value(ctx, key, &function, Some(func)));
            }
        }
        let known = names.iter().any(|n| {
            let key = (n.clone(), method.name.clone());
            self.proto_methods.contains_key(&key)
        });
        let known = known
            || self.declares_method(class, &method.name)
            || match names[0].as_str() {
                "Array" => matches!(method.name.as_str(), "push" | "pop"),
                "String" => matches!(
                    method.name.as_str(),
                    "split" | "replace" | "replaceAll" | "match" | "search"
                ),
                "Function" => matches!(method.name.as_str(), "call" | "apply" | "bind"),
                _ => false,
            };
        if !known {
            return None;
        }
        let function = match names[0].as_str() {
            "Array" => super::fn_methods::array_method(method, span),
            _ => super::fn_methods::method_by_name(method, None, span),
        };
        Some(self.prototype_value(ctx, key, &function, None))
    }

    /// `function`, which calls the method `func` of a prototype, as the value
    /// of `key` from now on.
    fn prototype_value(
        &mut self,
        ctx: &mut FnCtx,
        key: (Option<usize>, String, String),
        function: &ast::Expr,
        func: Option<hir::FuncId>,
    ) -> hir::Expr {
        let value = self.check_expr(ctx, function, None);
        if let hir::ExprKind::Closure { func: f, captures } = &value.kind {
            if captures.is_empty() {
                self.note_prototype_method(*f, func);
                self.prototype_values.insert(key, value.clone());
            }
        }
        value
    }

    /// Whether `class`, or one it extends, declares a method `name`.
    fn declares_method(&mut self, mut class: Option<usize>, name: &str) -> bool {
        while let Some(c) = class {
            if self.classes[c].item == usize::MAX {
                return false;
            }
            let methods = &self.class_decl(c).methods;
            if methods.iter().any(|m| !m.is_static && m.name.name == name) {
                return true;
            }
            class = self.declared_base(c);
        }
        false
    }

    /// `obj.constructor`, unless the type of `obj` has such a property.
    pub(super) fn constructor_of(
        &mut self,
        obj: &hir::Expr,
        property: &ast::Ident,
        span: Span,
    ) -> Option<hir::Expr> {
        if property.name != "constructor" || obj.ty == Ty::Error {
            return None;
        }
        let which = if obj.ty == Ty::Any || obj.ty == Ty::AnyObject {
            self.perf(
                crate::diagnostics::codes::PERF_ANY_ACCESS,
                "property `constructor` of an `any` value read at run time".into(),
                span,
                "give the value a type",
            );
            self.constructors_of_any += usize::from(!self.in_prelude(span));
            PreludeFn::AnyConstructorValue
        } else if obj.ty == Ty::Unknown
            || self.type_has_prop(obj.ty, "constructor") != PropPresence::Never
        {
            return None;
        } else {
            PreludeFn::ConstructorValue
        };
        let args = vec![obj.clone(), self.classes_used(span)];
        Some(self.call_prelude_fn_hir(which, &[], args, span))
    }

    /// The array with the classes that are values, for the prelude
    /// (`__useClasses`): made at the start of the program, when all are known.
    fn classes_used(&mut self, span: Span) -> hir::Expr {
        let ty = Ty::array(Ty::Unknown);
        let global = match self.classes_used {
            Some((global, _)) => global,
            None => {
                self.globals.push(GlobalInfo {
                    name: "#classes".into(),
                    ty: Some(ty),
                    span: Span::default(),
                    maybe_unset: false,
                });
                let global = hir::GlobalId(self.globals.len() as u32 - 1);
                // (`Boolean`, no namespace as `Number` is, but a function.)
                let of = ast::Ident::prelude("Boolean", Span::default());
                let of = ast::Expr {
                    kind: ast::ExprKind::Ident(of),
                    span: Span::default(),
                };
                let mut ctx = FnCtx::new(RetMode::Known(Ty::Any), false, self.globals.len());
                let boolean = self.check_expr(&mut ctx, &of, Some(Ty::Any));
                self.classes_used = Some((global, boolean));
                global
            }
        };
        mk(hir::ExprKind::Load(hir::Place::Global(global)), ty, span)
    }

    /// Whether class `class` uses variables of the function around it.
    pub(crate) fn captures(&self, class: usize) -> bool {
        let captured = self.class_captures.get(&class);
        self.has_captured_fields(class) || captured.is_some_and(|c| !c.is_empty())
    }

    /// The statement that makes the array of [`Self::classes_used`], if
    /// something asks for it.
    pub(crate) fn init_classes_used(&mut self) -> Option<hir::Stmt> {
        let (global, boolean) = self.classes_used.take()?;
        let span = Span::default();
        let mut values: Vec<(usize, hir::GlobalId)> = (self.class_values.iter())
            .map(|(&class, &(_, value))| (class, value))
            .collect();
        values.sort_unstable();
        let names = |c: &mut Self, names: &[String]| {
            let names = names.iter().map(|n| Self::str_const(n, span)).collect();
            let names = mk(hir::ExprKind::ArrayLit(names), Ty::array(Ty::Str), span);
            c.coerce(names, Ty::Unknown)
        };
        let of_boolean = names(self, &["Boolean".into(), "Object".into()]);
        let boolean = self.coerce(boolean, Ty::Unknown);
        let one = mk(
            hir::ExprKind::Const(hir::Const::Bool(false)),
            Ty::Bool,
            span,
        );
        let mut items = vec![of_boolean, boolean, self.coerce(one, Ty::Unknown)];
        for (class, value) in values {
            let mut of = self.class_names(Some(class));
            of.push("Object".into());
            let ty = self.globals[value.0 as usize].ty.unwrap_or(Ty::Error);
            let value = mk(hir::ExprKind::Load(hir::Place::Global(value)), ty, span);
            items.push(names(self, &of));
            let value = self.coerce(value, Ty::Unknown);
            items.push(value);
            let several = hir::Const::Bool(self.classes[class].method(ITSELF).is_some());
            let several = mk(hir::ExprKind::Const(several), Ty::Bool, span);
            items.push(self.coerce(several, Ty::Unknown));
        }
        let init = mk(hir::ExprKind::ArrayLit(items), Ty::array(Ty::Unknown), span);
        Some(hir::Stmt::InitGlobal { global, init })
    }

    /// Makes values of the program's classes when it takes the constructor of
    /// an `any` value, to call it or to read its static members: it may be of
    /// any of them. Whether there were new ones.
    pub(crate) fn value_constructors_of_any(&mut self) -> bool {
        if self.constructors_of_any == 0 {
            return false;
        }
        let mut made = false;
        for class in 0..self.classes.len() {
            let c = &self.classes[class];
            if c.item == usize::MAX
                || !c.type_params.is_empty()
                || c.template.is_some()
                || self.class_values.contains_key(&class)
            {
                continue;
            }
            let span = self.class_decl(class).name.span;
            if self.in_prelude(span) || self.captures(class) {
                continue;
            }
            self.resolve_class(class);
            self.ensure_class_value(class, span);
            made = true;
        }
        made
    }

    /// `obj`, whose `property` is read or which is compared with a class:
    /// what `x.constructor` gives as the prelude's object, for which the class
    /// need not be a value.
    pub(super) fn as_class_object(&mut self, obj: hir::Expr) -> hir::Expr {
        let hir::ExprKind::Call { func, args } = &obj.kind else {
            return obj;
        };
        let is = |c: &Self, which: PreludeFn| {
            c.prelude_get(which.symbol()) == Some(Binding::Func(*func))
        };
        let which = if is(self, PreludeFn::ConstructorValue) {
            PreludeFn::ConstructorOf
        } else if is(self, PreludeFn::AnyConstructorValue) {
            self.constructors_of_any -= usize::from(!self.in_prelude(obj.span));
            PreludeFn::AnyConstructor
        } else {
            return obj;
        };
        let args = args[..1].to_vec();
        self.call_prelude_fn_hir(which, &[], args, obj.span)
    }

    /// Whether `ty` is that of the prelude's objects of classes.
    pub(super) fn is_class_object(&self, ty: Ty) -> bool {
        self.class_index(ty).is_some_and(|c| {
            crate::types::classval::short_class_name(&self.classes[c].name) == "__ClassObject"
        })
    }

    /// `prototype` of `obj`, an `any` value that may be a class.
    pub(super) fn any_prototype(&mut self, obj: hir::Expr, span: Span) -> hir::Expr {
        self.any_called_by_key = true;
        let args = vec![obj, self.classes_used(span)];
        self.call_prelude_fn_hir(PreludeFn::AnyPrototype, &[], args, span)
    }

    /// `x.constructor as typeof C` (or as any type with a constructor, or
    /// `any`), to make another instance with: the class itself, of those that
    /// `x` may be an instance of. `None`: when these are not known here.
    pub(crate) fn constructor_as(
        &mut self,
        ctx: &mut FnCtx,
        constructor: &ast::Expr,
        target: Ty,
    ) -> Option<hir::Expr> {
        let ast::ExprKind::Member {
            object,
            property,
            optional: false,
        } = &constructor.kind
        else {
            return None;
        };
        if property.name != "constructor" {
            return None;
        }
        let makes = target == Ty::Any
            || self.is_ctor_type(target)
            || self.class_typeofs.values().any(|&t| t == target);
        if !makes {
            return None;
        }
        let (ty, _) = self.speculate(|c| c.check_expr(ctx, object, None).ty);
        let of = self.class_index(ty)?;
        // The classes with their numbers of base classes.
        let mut classes = Vec::new();
        for class in 0..self.classes.len() {
            let bases = std::iter::successors(Some(class), |&c| self.declared_base(c));
            let bases: Vec<usize> = bases.collect();
            if !bases.contains(&of) {
                continue;
            }
            if self.classes[class].item == usize::MAX {
                return None;
            }
            self.resolve_class(class);
            let c = &self.classes[class];
            let generic = !c.type_params.is_empty() || c.template.is_some();
            if generic || self.has_captured_fields(class) {
                return None;
            }
            if !c.is_abstract {
                classes.push((bases.len(), class));
            }
        }
        classes.sort();
        let span = constructor.span;
        let mut stmts = Vec::new();
        let x = self.check_expr(ctx, object, None);
        let x = self.bind_temp(ctx, x, &mut stmts);
        let mut value: Option<hir::Expr> = None;
        for (_, class) in classes {
            let itself = self.class_as_value(ctx, class, span);
            let itself = self.coerce(itself, Ty::Any);
            value = Some(match value {
                None => itself,
                Some(other) => {
                    let instance = hir::ExprKind::InstanceOf {
                        expr: Box::new(self.check_expr(ctx, &x, None)),
                        class: hir::ClassId(class as u32),
                    };
                    let kind = hir::ExprKind::Cond {
                        cond: Box::new(mk(instance, Ty::Bool, span)),
                        then: Box::new(itself),
                        else_: Box::new(other),
                    };
                    mk(kind, Ty::Any, span)
                }
            });
        }
        Some(seq(stmts, value?, Ty::Any, span))
    }

    /// `x.constructor === C`: `C` as the object `x.constructor` gives. The
    /// operands of an equality with a class name on one side and such an
    /// object (or an `any` value) on the other.
    pub(super) fn constructor_equality(
        &mut self,
        ctx: &mut FnCtx,
        lhs: &ast::Expr,
        rhs: &ast::Expr,
        span: Span,
    ) -> Option<hir::Expr> {
        let (value, class) = if self.named_class(ctx, rhs).is_some() {
            (lhs, rhs)
        } else if self.named_class(ctx, lhs).is_some() {
            (rhs, lhs)
        } else {
            return None;
        };
        let (ty, _) = self.speculate(|c| {
            let value = c.check_expr(ctx, value, None);
            c.as_class_object(value).ty
        });
        let is_object = self.is_class_object(ty);
        if ty != Ty::Any && !is_object {
            return None;
        }
        let value = self.check_expr(ctx, value, None);
        let value = self.as_class_object(value);
        let object = self.class_object(ctx, class)?;
        // (An `any` value may also be the class itself.)
        let as_any = ast::Expr {
            kind: ast::ExprKind::As {
                expr: Box::new(class.clone()),
                ty: ast::TypeExpr::Internal(Ty::Any.to_raw(), class.span),
            },
            span: class.span,
        };
        let itself = match self.speculate(|c| c.check_expr(ctx, &as_any, None)) {
            (e, diags) if ty == Ty::Any && !diags.has_errors() => e,
            _ => object.clone(),
        };
        let args = vec![value, object, itself];
        Some(self.call_prelude_fn_hir(PreludeFn::IsClass, &[], args, span))
    }

    /// `A.isPrototypeOf(B)` of two classes: whether `B` extends `A`.
    pub(super) fn is_base_class(
        &mut self,
        ctx: &FnCtx,
        class: usize,
        method: &ast::Ident,
        args: &[ast::Expr],
        span: Span,
    ) -> Option<hir::Expr> {
        let [ast::Expr {
            kind: ast::ExprKind::Ident(of),
            ..
        }] = args
        else {
            return None;
        };
        let Some(Binding::Class(of)) = self.lookup(ctx, &of.name) else {
            return None;
        };
        if method.name != "isPrototypeOf" {
            return None;
        }
        self.resolve_class(of);
        let extends = of != class && self.is_subclass(of, class);
        Some(crate::types::hir_build::mk(
            hir::ExprKind::Const(hir::Const::Bool(extends)),
            Ty::Bool,
            span,
        ))
    }

    /// `Object.assign({ ... }, a, ...)` where a class type is expected:
    /// `{ ..., ...a, ... }`, an object literal of that type.
    pub(super) fn assigned_literal(
        &mut self,
        ctx: &mut FnCtx,
        function: &ast::Ident,
        args: &[ast::Expr],
        span: Span,
    ) -> Option<hir::Expr> {
        let (_, expected) = self.call_expected.filter(|(at, _)| *at == span)?;
        self.class_index(expected.non_null())?;
        let [ast::Expr {
            kind: ast::ExprKind::Object(props),
            ..
        }, sources @ ..] = args
        else {
            return None;
        };
        let spreads = |e: &ast::Expr| matches!(e.kind, ast::ExprKind::Spread(_));
        let is_assign = function.name == "Object.assign" && !self.in_prelude(span);
        if !is_assign
            || sources.iter().any(spreads)
            || props.iter().any(|(k, _)| k.name.accessor_of().is_some())
        {
            return None;
        }
        let mut props = props.clone();
        props.extend(sources.iter().map(spread));
        let kind = ast::ExprKind::Object(props);
        Some(self.check_expr(ctx, &ast::Expr { kind, span }, Some(expected)))
    }

    /// `Object.assign(target, a, ...)`, `a` an instance of a class `target` is
    /// not of: `Object.assign(target, { ...a }, ...)`. (The type of `a` stands
    /// for more than its properties, which `target` does not get.)
    pub(super) fn assign_instances(
        &mut self,
        ctx: &mut FnCtx,
        function: &ast::Ident,
        args: &[ast::Expr],
        span: Span,
    ) -> Option<Vec<ast::Expr>> {
        let [target, sources @ ..] = args else {
            return None;
        };
        if function.name != "Object.assign" || self.in_prelude(span) {
            return None;
        }
        let mut class_of = |c: &mut Self, e: &ast::Expr| {
            if matches!(e.kind, ast::ExprKind::Spread(_) | ast::ExprKind::Object(_)) {
                return None;
            }
            let ty = c.speculate(|c| c.check_expr(ctx, e, None).ty).0;
            (c.class_index(ty)).filter(|&k| !c.classes[k].anonymous)
        };
        let of_target = class_of(self, target);
        let mut args = vec![target.clone()];
        let mut changed = false;
        for e in sources {
            let class = class_of(self, e);
            if class.is_none() || class == of_target {
                args.push(e.clone());
                continue;
            }
            changed = true;
            args.push(ast::Expr {
                kind: ast::ExprKind::Object(vec![spread(e)]),
                span: e.span,
            });
        }
        changed.then_some(args)
    }

    /// `C.prototype.isPrototypeOf(x)`: `x instanceof C`.
    pub(super) fn is_prototype_of(
        &mut self,
        ctx: &mut FnCtx,
        prototype: &ast::Expr,
        method: &ast::Ident,
        args: &[ast::Expr],
        span: Span,
    ) -> Option<hir::Expr> {
        let [x] = args else { return None };
        if method.name != "isPrototypeOf" {
            return None;
        }
        let class = match &prototype.kind {
            // (A name of the prelude's namespace.)
            ast::ExprKind::Ident(id) if id.name == "Object.prototype" => ast::Ident {
                name: "Object".into(),
                span: id.span,
            },
            ast::ExprKind::Member {
                object, property, ..
            } if property.name == "prototype" => {
                self.named_class(ctx, object)?;
                let ast::ExprKind::Ident(class) = &object.kind else {
                    return None;
                };
                class.clone()
            }
            _ => return None,
        };
        let kind = ast::ExprKind::InstanceOf {
            expr: Box::new(x.clone()),
            class,
        };
        Some(self.check_expr(ctx, &ast::Expr { kind, span }, None))
    }

    /// `C.prototype.m.call(x, ...)` / `.apply(x, [...])`: the method `m` of
    /// `C` itself (not one `x`'s class overrides it with) called on `x`.
    pub(super) fn prototype_method_call(
        &mut self,
        ctx: &mut FnCtx,
        function: &ast::Expr,
        how: &ast::Ident,
        args: &[ast::Expr],
        span: Span,
    ) -> Option<hir::Expr> {
        let ast::ExprKind::Member {
            object,
            property: method,
            ..
        } = &function.kind
        else {
            return None;
        };
        let ast::ExprKind::Member {
            object: class,
            property,
            ..
        } = &object.kind
        else {
            return None;
        };
        if property.name != "prototype" || !matches!(how.name.as_str(), "call" | "apply") {
            return None;
        }
        let names = self.named_class(ctx, class)?;
        // (`Object`'s are functions of the prelude's `Object.prototype`.)
        if names.len() == 1 {
            return None;
        }
        let (this, rest) = args.split_first()?;
        let args = match rest {
            [list] if how.name == "apply" => super::fn_methods::applied(list),
            _ => rest.to_vec(),
        };
        Some(self.class_method_on(ctx, &names, method, this, &args, span))
    }

    /// Method `method` of a class, called on `this`: `names` the class and
    /// those it extends.
    pub(super) fn class_method_on(
        &mut self,
        ctx: &mut FnCtx,
        names: &[String],
        method: &ast::Ident,
        this: &ast::Expr,
        args: &[ast::Expr],
        span: Span,
    ) -> hir::Expr {
        let mut this = self.check_expr(ctx, this, None);
        if this.ty == Ty::Error {
            return self.failed_call(ctx, args, span);
        }
        if crate::types::proto::proto_class(this.ty) == Some(names[0].as_str()) {
            return self.method_call_on(ctx, this, method, &[], args, span);
        }
        // (A method that only reads takes what is like an array.)
        if names[0] == "Array" && !super::fn_methods::changes_array(&method.name) {
            let literal = |kind| ast::Expr { kind, span };
            let name = literal(ast::ExprKind::Str(method.name.clone()));
            let name = self.check_expr(ctx, &name, Some(Ty::Str));
            let changes = self.check_expr(ctx, &literal(ast::ExprKind::Bool(false)), None);
            let on = vec![self.coerce(this, Ty::Any), name, changes];
            let array = self.call_prelude_fn_hir(PreludeFn::Borrower, &[], on, span);
            let array = self.cast_dynamic(array, Ty::array(Ty::Any));
            return self.method_call_on(ctx, array, method, &[], args, span);
        }
        // (Whether it is one is known at run time.)
        if this.ty == Ty::Any {
            let of = (0..self.classes.len()).find(|&c| {
                self.classes[c].type_params.is_empty() && self.classes[c].name == names[0]
            });
            if let Some(c) = of {
                this = self.cast_dynamic(this, self.classes[c].ty);
            }
        }
        // The class of `x` or the base of it that is `C`.
        let mut found = self.class_index(this.ty);
        while let Some(c) = found.filter(|c| untyped_name(&self.classes[*c].name) != names[0]) {
            found = self.classes[c].parent;
        }
        let Some(class) = found else {
            self.error(
                crate::diagnostics::codes::TYPE_MISMATCH,
                format!(
                    "`{}.prototype.{}` needs an instance of `{0}`, found `{}`",
                    crate::types::classval::short_class_name(&names[0]),
                    method.name,
                    this.ty
                ),
                this.span,
            );
            self.check_args_only(ctx, args);
            return error_expr(span);
        };
        this.ty = self.classes[class].ty;
        self.direct_method_call(ctx, class, this, method, &[], args, span)
    }
}

/// `e` without the casts around it (`C.prototype as any`).
fn uncast(mut e: &ast::Expr) -> &ast::Expr {
    while let ast::ExprKind::As { expr, .. } | ast::ExprKind::NonNull(expr) = &e.kind {
        e = expr;
    }
    e
}

/// Whether every object has a method `name`, from `Object.prototype`.
fn object_method(name: &str) -> bool {
    matches!(
        name,
        "hasOwnProperty"
            | "isPrototypeOf"
            | "propertyIsEnumerable"
            | "toLocaleString"
            | "toString"
            | "valueOf"
    )
}
