//! Functions: parameters, bodies, and the generic ones.

use oxc_ast::ast as o;

use super::{locals::OUTER_THIS, names::access, IntoOxcSpan, Lowerer};
use crate::{
    diagnostics::{codes, Span},
    syntax::{
        ast::*,
        visit::{walk_expr, walk_lambda, walk_stmt, VisitMut},
    },
};

/// Whether the rest parameter `name` is used in `body` only as `for (... of
/// name)` (at least once) and `name.length`, at the top function level (not
/// in a nested function), and is never assigned or shadowed (see
/// [`FnDecl::rest_unrollable`]).
pub(super) fn rest_unrollable(name: &str, body: &o::FunctionBody<'_>) -> bool {
    use oxc_ast_visit::Visit;
    struct Uses<'n> {
        name: &'n str,
        refs: usize,
        ok: usize,
        loops: usize,
        bad: bool,
        depth: usize,
    }
    impl<'a> Visit<'a> for Uses<'_> {
        fn visit_identifier_reference(&mut self, it: &o::IdentifierReference<'a>) {
            if it.name == self.name {
                self.refs += 1;
                if self.depth > 0 {
                    self.bad = true;
                }
            }
        }
        fn visit_binding_identifier(&mut self, it: &o::BindingIdentifier<'a>) {
            if it.name == self.name {
                self.bad = true;
            }
        }
        fn visit_simple_assignment_target(&mut self, it: &o::SimpleAssignmentTarget<'a>) {
            if let o::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = it {
                if id.name == self.name {
                    self.bad = true;
                }
            }
            oxc_ast_visit::walk::walk_simple_assignment_target(self, it);
        }
        fn visit_for_of_statement(&mut self, it: &o::ForOfStatement<'a>) {
            if let o::Expression::Identifier(id) = &it.right {
                if id.name == self.name {
                    if it.r#await {
                        self.bad = true;
                    }
                    self.ok += 1;
                    self.loops += 1;
                }
            }
            oxc_ast_visit::walk::walk_for_of_statement(self, it);
        }
        fn visit_static_member_expression(&mut self, it: &o::StaticMemberExpression<'a>) {
            if let o::Expression::Identifier(id) = &it.object {
                if id.name == self.name && it.property.name == "length" {
                    self.ok += 1;
                }
            }
            oxc_ast_visit::walk::walk_static_member_expression(self, it);
        }
        // Nested functions and arrow functions (the top body is walked
        // directly).
        fn visit_function_body(&mut self, it: &o::FunctionBody<'a>) {
            self.depth += 1;
            oxc_ast_visit::walk::walk_function_body(self, it);
            self.depth -= 1;
        }
        fn visit_class(&mut self, it: &o::Class<'a>) {
            self.depth += 1;
            oxc_ast_visit::walk::walk_class(self, it);
            self.depth -= 1;
        }
    }
    let mut u = Uses {
        name,
        refs: 0,
        ok: 0,
        loops: 0,
        bad: false,
        depth: 0,
    };
    oxc_ast_visit::walk::walk_function_body(&mut u, body);
    !u.bad && u.loops > 0 && u.refs == u.ok
}

impl Lowerer {
    pub(super) fn function(&mut self, f: &o::Function<'_>, exported: bool) -> Option<FnDecl> {
        self.function_named(f, exported, None)
    }

    /// A function declared inside a function.
    pub(super) fn local_function(&mut self, f: &o::Function<'_>) -> Option<FnDecl> {
        self.local_fn = f.this_param.is_some();
        let f = self.function(f, false);
        self.local_fn = false;
        f
    }

    pub(super) fn function_named(
        &mut self,
        f: &o::Function<'_>,
        exported: bool,
        override_name: Option<Ident>,
    ) -> Option<FnDecl> {
        let type_params = self.type_params(f.type_parameters.as_deref())?;
        let name = match (&f.id, override_name) {
            (Some(id), _) => self.ident(id.name.as_str(), id.span),
            (None, Some(name)) => name,
            (None, None) => {
                self.not_implemented("anonymous function declarations", f.span);
                return None;
            }
        };
        let Some(body) = &f.body else {
            // An overload signature: kept for the implementation that
            // follows (or, if ambient, for `flush_ambient_fns`).
            let ambient = self.is_ambient(f.declare);
            let mut params = self.params(&f.params)?;
            if let Some(this) = self.this_param(f)? {
                params.insert(0, this);
            }
            if let Some(p) = params.iter().find(|p| p.default.is_some()) {
                self.not_implemented(
                    "default parameters in overload signatures",
                    p.span.into_oxc(),
                );
                return None;
            }
            let Some(ret) = &f.return_type else {
                self.unsupported(
                    codes::IMPLICIT_ANY,
                    "an overload signature needs a return type",
                    "write the return type, e.g. `: void`",
                    f.span,
                );
                return None;
            };
            let ret = self.ret_type(&params, &ret.type_annotation)?;
            let sig = OverloadSig {
                type_params,
                params,
                ret,
                span: self.span(f.span),
            };
            if ambient {
                self.ambient_fns.push((name, exported, sig));
            } else {
                self.overloads.push((name.name, sig));
            }
            return None;
        };
        let overloads: Vec<OverloadSig> = {
            let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.overloads)
                .into_iter()
                .partition(|(n, _)| *n == name.name);
            self.overloads = rest;
            mine.into_iter().map(|(_, s)| s).collect()
        };
        let mut params = self.params(&f.params)?;
        let this = self.this_param(f)?;
        let local = std::mem::take(&mut self.local_fn);
        let (this, receiver) = match local {
            true => (None, this.and_then(|p| p.ty)),
            false => (this, None),
        };
        let has_this = this.is_some();
        if let Some(this) = this {
            params.insert(0, this);
        }
        let ret = f
            .return_type
            .as_ref()
            .and_then(|t| self.ret_type(&params, &t.type_annotation));
        let ret = self.resumable_ret(ret, f.generator, f.r#async, f.span)?;
        let rest_unrollable = !f.generator
            && !f.r#async
            && params.last().is_some_and(|p| {
                p.rest && p.pattern.is_none() && rest_unrollable(&p.name.name, body)
            });
        let body = match has_this {
            true => self.body_with_this(body, true),
            false => self.body_with_receiver(body, receiver, false),
        };
        Some(FnDecl {
            name,
            type_params,
            params,
            ret,
            overloads,
            body,
            exported,
            generator: f.generator,
            is_async: f.r#async,
            rest_unrollable,
            native: None,
            proto: None,
            span: self.span(f.span),
        })
    }

    /// The return type of a generator (`Generator<T, TReturn, TNext>`, also
    /// written `Iterable<T>`, `Iterator<T>` or `IterableIterator<T>`), async
    /// generator (`AsyncGenerator<T, TReturn, TNext>`, etc.), or async
    /// function (`Promise<T>`).
    pub(super) fn resumable_ret(
        &mut self,
        ret: Option<TypeExpr>,
        generator: bool,
        is_async: bool,
        span: oxc_span::Span,
    ) -> Option<Option<TypeExpr>> {
        if generator {
            // `Generator<T>`, `Iterable<T>`, `Iterator<T>` or
            // `IterableIterator<T>`: all are `Generator<T, ...>`.
            let (class, message, help) = match is_async {
                true => (
                    "AsyncGenerator",
                    "the return type of an `async` generator function must be an `AsyncGenerator`",
                    "write the type of the values it yields, e.g. `: AsyncGenerator<number>`",
                ),
                false => (
                    "Generator",
                    "the return type of a generator function must be a `Generator`",
                    "write the type of the values it yields, e.g. `: Generator<number>`",
                ),
            };
            let is_one = |name: &str| {
                let name = match is_async {
                    true => name.strip_prefix("Async"),
                    false => Some(name),
                };
                let names = ["Generator", "Iterable", "Iterator", "IterableIterator"];
                name.is_some_and(|n| names.contains(&n))
            };
            let args = match &ret {
                None => return Some(None),
                Some(TypeExpr::Generic { name, args, .. })
                    if is_one(&name.name) && (1..=3).contains(&args.len()) =>
                {
                    args.clone()
                }
                // (A generator of any values.)
                Some(TypeExpr::Named(id)) if matches!(&id.name[..], "any" | "unknown") => {
                    let any = super::class::named("any", id.span);
                    vec![any.clone(), any.clone(), any]
                }
                _ => {
                    self.unsupported(codes::TYPE_MISMATCH, message, help, span);
                    return None;
                }
            };
            let span = ret.expect("a type").span();
            return Some(Some(TypeExpr::Generic {
                name: Ident::prelude(class, span),
                args,
                span,
            }));
        }
        // Without a return type, an async function's result type is
        // inferred (`Promise<T>`, see the checker).
        if is_async
            && ret.is_some()
            && !matches!(&ret, Some(TypeExpr::Generic { name, args, .. })
                if name.name == "Promise" && args.len() == 1)
        {
            self.unsupported(
                codes::IMPLICIT_ANY,
                "an `async` function needs a return type annotation",
                "write the type of its result, e.g. `: Promise<number>` or `: Promise<void>`",
                span,
            );
            return None;
        }
        Some(ret)
    }

    pub(super) fn params(&mut self, params: &o::FormalParameters<'_>) -> Option<Vec<Param>> {
        let with_props = self.params_with_properties(params, false)?;
        Some(with_props.into_iter().map(|p| p.param).collect())
    }

    /// Parameters, optionally allowing parameter properties
    /// (`public x: number` in constructors).
    pub(super) fn params_with_properties(
        &mut self,
        params: &o::FormalParameters<'_>,
        allow_properties: bool,
    ) -> Option<Vec<CtorParam>> {
        let outer = self.param_types.len();
        let out = self.params_in_scope(params, allow_properties);
        self.param_types.truncate(outer);
        out
    }

    /// The return type `ret` of a function with parameters `params`, which
    /// it may name (`typeof p`).
    pub(super) fn ret_type(&mut self, params: &[Param], ret: &o::TSType<'_>) -> Option<TypeExpr> {
        let outer = self.param_types.len();
        params.iter().for_each(|p| self.note_param_type(p));
        let ret = self.type_expr(ret);
        self.param_types.truncate(outer);
        ret
    }

    /// Notes what `typeof p` is in the rest of a signature.
    fn note_param_type(&mut self, p: &Param) {
        let Some(ty) = p.ty.clone() else {
            return;
        };
        let ty = if p.optional {
            let undefined = Ident {
                name: "undefined".into(),
                span: p.span,
            };
            TypeExpr::Union(vec![ty, TypeExpr::Named(undefined)], p.span)
        } else {
            ty
        };
        self.param_types.push((p.name.name.clone(), ty));
    }

    /// [`Self::params_with_properties`], each parameter's type kept in
    /// `param_types` for those after it.
    fn params_in_scope(
        &mut self,
        params: &o::FormalParameters<'_>,
        allow_properties: bool,
    ) -> Option<Vec<CtorParam>> {
        let mut out: Vec<CtorParam> = Vec::new();
        for p in &params.items {
            if !p.decorators.is_empty() {
                self.unsupported(
                    codes::DECORATOR,
                    "decorators are not supported",
                    "call a wrapper function explicitly instead",
                    p.span,
                );
                return None;
            }
            let default = match &p.initializer {
                Some(e) => Some(self.expr(e)?),
                None => None,
            };
            let property = if p.accessibility.is_some() || p.readonly {
                if !allow_properties {
                    self.not_implemented("parameter properties outside constructors", p.span);
                    return None;
                }
                Some((access(p.accessibility), p.readonly))
            } else {
                None
            };
            let (name, pattern) = match &p.pattern {
                o::BindingPattern::BindingIdentifier(id) => {
                    if id.name.as_str() == "arguments" {
                        self.arguments(id.span);
                    }
                    (self.ident(id.name.as_str(), id.span), None)
                }
                other => {
                    if property.is_some() {
                        self.not_implemented("destructuring parameter properties", p.span);
                        return None;
                    }
                    let pattern = self.binding_pattern(other)?;
                    (
                        self.ident(&format!("#param{}", out.len()), p.span),
                        Some(pattern),
                    )
                }
            };
            let ty = p
                .type_annotation
                .as_ref()
                .and_then(|t| self.type_expr(&t.type_annotation));
            out.push(CtorParam {
                param: Param {
                    name,
                    ty,
                    optional: p.optional,
                    default,
                    rest: false,
                    pattern,
                    span: self.span(p.span),
                },
                property,
            });
            self.note_param_type(&out[out.len() - 1].param);
        }
        if let Some(rest) = &params.rest {
            let (name, pattern) = match &rest.rest.argument {
                o::BindingPattern::BindingIdentifier(id) => {
                    if id.name.as_str() == "arguments" {
                        self.arguments(id.span);
                    }
                    (self.ident(id.name.as_str(), id.span), None)
                }
                other => {
                    let pattern = self.binding_pattern(other)?;
                    (
                        self.ident(&format!("#rest{}", out.len()), rest.span),
                        Some(pattern),
                    )
                }
            };
            let ty = rest
                .type_annotation
                .as_ref()
                .and_then(|t| self.type_expr(&t.type_annotation));
            out.push(CtorParam {
                param: Param {
                    name,
                    ty,
                    optional: false,
                    default: None,
                    rest: true,
                    pattern,
                    span: self.span(rest.span),
                },
                property: None,
            });
        }
        Some(out)
    }

    /// Type parameters of a declaration (an empty list for none).
    pub(super) fn type_params(
        &mut self,
        decl: Option<&o::TSTypeParameterDeclaration<'_>>,
    ) -> Option<Vec<TypeParam>> {
        let Some(decl) = decl else {
            return Some(Vec::new());
        };
        let mut out = Vec::new();
        for p in &decl.params {
            // `in`, `out`, `in out` variance annotations and `const` type
            // parameters are accepted (generics are monomorphized).
            let constraint = match &p.constraint {
                Some(c) => Some(self.type_expr(c)?),
                None => None,
            };
            let default = match &p.default {
                Some(d) => Some(self.type_expr(d)?),
                None => None,
            };
            out.push(TypeParam {
                name: self.ident(p.name.name.as_str(), p.name.span),
                constraint,
                default,
                implicit: false,
            });
        }
        Some(out)
    }

    pub(super) fn type_args(
        &mut self,
        args: Option<&o::TSTypeParameterInstantiation<'_>>,
    ) -> Option<Vec<TypeExpr>> {
        let Some(args) = args else {
            return Some(Vec::new());
        };
        let mut out = Vec::new();
        for a in &args.params {
            out.push(self.type_expr(a)?);
        }
        Some(out)
    }

    /// `const name = <T>(...) => ...` or `const name = function<T>(...) { ...
    /// }`.
    pub(super) fn has_generic_fn_binding(&self, d: &o::VariableDeclaration<'_>) -> bool {
        if self.ambient_generic_fn_type(d).is_some() {
            return true;
        }
        generic_fn_binding(d)
    }

    pub(super) fn lower_generic_fn_binding(
        &mut self,
        d: &o::VariableDeclaration<'_>,
        exported: bool,
    ) -> Option<FnDecl> {
        if let Some((id, f)) = self.ambient_generic_fn_type(d) {
            let name = self.ident(id.name.as_str(), id.span);
            let type_params = self.type_params(f.type_parameters.as_deref())?;
            let params = self.params(&f.params)?;
            let ret = self.ret_type(&params, &f.return_type.type_annotation)?;
            let sig = OverloadSig {
                type_params,
                params,
                ret,
                span: self.span(f.span),
            };
            self.ambient_fns.push((name, exported, sig));
            return None;
        }
        let [decl] = d.declarations.as_slice() else {
            return None;
        };
        let o::BindingPattern::BindingIdentifier(id) = &decl.id else {
            return None;
        };
        let name = self.ident(id.name.as_str(), id.span);
        match decl.init.as_ref()?.without_parentheses() {
            o::Expression::ArrowFunctionExpression(a) => {
                self.lower_generic_arrow(name, a, exported)
            }
            o::Expression::FunctionExpression(f) => self.lower_generic_fn_expr(name, f, exported),
            _ => None,
        }
    }

    pub(super) fn lower_generic_arrow(
        &mut self,
        name: Ident,
        a: &o::ArrowFunctionExpression<'_>,
        exported: bool,
    ) -> Option<FnDecl> {
        let type_params = self.type_params(a.type_parameters.as_deref())?;
        let params = self.params(&a.params)?;
        let ret = match &a.return_type {
            Some(t) => Some(self.ret_type(&params, &t.type_annotation)?),
            None => None,
        };
        let ret = self.resumable_ret(ret, false, a.r#async, a.span)?;
        let body = match &a.body {
            o::ArrowFunctionBody::FunctionBody(b) => self.function_body(b),
            other => {
                let expr = self.expr(other.to_expression())?;
                let es = expr.span;
                Block {
                    stmts: vec![Stmt {
                        kind: StmtKind::Return(Some(expr)),
                        span: es,
                    }]
                    .into(),
                    span: es,
                }
            }
        };
        Some(FnDecl {
            name,
            type_params,
            params,
            ret,
            overloads: Vec::new(),
            body,
            exported,
            generator: false,
            is_async: a.r#async,
            rest_unrollable: false,
            native: None,
            proto: None,
            span: self.span(a.span),
        })
    }

    pub(super) fn lower_generic_fn_expr(
        &mut self,
        name: Ident,
        f: &o::Function<'_>,
        exported: bool,
    ) -> Option<FnDecl> {
        let type_params = self.type_params(f.type_parameters.as_deref())?;
        let params = self.params(&f.params)?;
        let ret = match &f.return_type {
            Some(t) => Some(self.ret_type(&params, &t.type_annotation)?),
            None => None,
        };
        let ret = self.resumable_ret(ret, f.generator, f.r#async, f.span)?;
        let Some(body) = &f.body else {
            self.not_implemented("function expressions without a body", f.span);
            return None;
        };
        Some(FnDecl {
            name,
            type_params,
            params,
            ret,
            overloads: Vec::new(),
            body: self.function_body(body),
            exported,
            generator: f.generator,
            is_async: f.r#async,
            rest_unrollable: false,
            native: None,
            proto: None,
            span: self.span(f.span),
        })
    }

    /// A local generic function: hoisted to a module item, that the
    /// statement binds its name to. One that captures variables is the
    /// method [`CALL_METHOD`] of an object of a local class, which captures
    /// them (its name is then a variable holding the object).
    pub(super) fn local_generic_fn(&mut self, mut decl: FnDecl, out: &mut Vec<Stmt>) -> StmtKind {
        let key = decl.type_params.first().map_or(0, |p| p.name.span.start);
        let (reference, qualified) = self.local_names(&decl.name);
        if self.locals.is_capturing_fn(decl.name.span.start) {
            return self.capturing_fn(decl, key, reference, qualified, out);
        }
        let name = std::mem::replace(
            &mut decl.name,
            Ident {
                name: qualified.clone(),
                span: reference.span,
            },
        );
        decl.exported = false;
        decl.type_params = self.with_outer_type_params(decl.type_params, key, name.span);
        self.hoisted.push(Item::Function(decl));
        StmtKind::LocalGenericFn { name, qualified }
    }

    /// A generic function expression, or generic method of an object literal.
    pub(super) fn generic_fn_value(&mut self, f: &o::Function<'_>) -> Option<ExprKind> {
        let name = match &f.id {
            Some(id) => self.ident(id.name.as_str(), id.span),
            None => self.ident(GENERIC_VALUE, f.span),
        };
        let decl = self.lower_generic_fn_expr(name, f, false)?;
        Some(self.generic_value(decl))
    }

    /// A generic function that is a value: `(() => { const f = ...; return f;
    /// })()`.
    fn generic_value(&mut self, decl: FnDecl) -> ExprKind {
        let (span, name) = (decl.span, decl.name.clone());
        let mut stmts = Vec::new();
        let kind = self.local_generic_fn(decl, &mut stmts);
        stmts.push(Stmt { kind, span });
        let kind = ExprKind::Ident(name);
        let kind = StmtKind::Return(Some(Expr { kind, span }));
        stmts.push(Stmt { kind, span });
        let stmts = stmts.into();
        let mut value = super::class::run(Block { stmts, span }, None).kind;
        // (The checker knows it by this name.)
        if let ExprKind::Call { callee, .. } = &mut value {
            if let ExprKind::Lambda(l) = &mut callee.kind {
                l.inferred_name = Some(GENERIC_VALUE.into());
            }
        }
        value
    }

    fn capturing_fn(
        &mut self,
        decl: FnDecl,
        key: u32,
        class: Ident,
        qualified: String,
        out: &mut Vec<Stmt>,
    ) -> StmtKind {
        let mut decl = decl;
        let span = decl.span;
        let uses = self.locals.class_uses(key);
        let this = uses.captures.iter().any(|c| c == OUTER_THIS);
        if this {
            OuterThis.visit_fn(&mut decl);
        }
        let name = decl.name;
        let stmt = |kind| Stmt { kind, span };
        let expr = |kind| Expr { kind, span };
        let let_ = |name: &Ident, init: Expr| StmtKind::Let {
            kind: LetKind::Const,
            name: name.clone(),
            ty: None,
            init: Some(init),
        };
        // (Its own name, for calls of itself.)
        let mut body = vec![stmt(let_(&name, expr(ExprKind::This)))];
        body.extend(decl.body.stmts.iter().cloned());
        let type_params = self.with_outer_type_params(Vec::new(), key, span);
        let mut method = MethodDecl {
            name: Ident {
                name: CALL_METHOD.into(),
                span: name.span,
            },
            type_params: decl.type_params,
            params: decl.params,
            ret: decl.ret,
            overloads: decl.overloads,
            body: Some(Block {
                stmts: body.into(),
                span: decl.body.span,
            }),
            is_static: false,
            access: Access::Public,
            generator: decl.generator,
            is_async: decl.is_async,
            static_this: false,
            decorators: Vec::new(),
            span,
        };
        super::class::name_this(&mut method);
        self.hoisted.push(Item::Class(ClassDecl {
            name: Ident {
                name: qualified.clone(),
                span: name.span,
            },
            type_params,
            extends: None,
            implements: Vec::new(),
            is_abstract: false,
            fields: Vec::new(),
            methods: vec![method],
            index: None,
            ctor: None,
            static_blocks: Vec::new(),
            exported: false,
            captures: uses.captures.clone(),
            reassigned: uses.reassigned,
            statics: None,
            span,
        }));
        if this {
            let name = Ident {
                name: OUTER_THIS.into(),
                span,
            };
            out.push(stmt(let_(&name, expr(ExprKind::This))));
        }
        out.push(stmt(StmtKind::LocalClass {
            name: class.clone(),
            qualified,
            uses: [uses.captures, uses.decls].concat(),
            extends: None,
            assigns: uses.assigns,
        }));
        let_(
            &name,
            expr(ExprKind::New {
                class,
                type_args: Vec::new(),
                args: Vec::new(),
            }),
        )
    }

    /// The body of a function with its own `this` (not an arrow function).
    pub(super) fn function_body(&mut self, body: &o::FunctionBody<'_>) -> Block {
        self.body_with_receiver(body, None, false)
    }

    /// The body of a function whose `this` parameter, if it has one, is of
    /// type `this`: what the call left for it (see `Module::receivers`), else
    /// the object literal it is in (`of_object`).
    fn body_with_receiver(
        &mut self,
        body: &o::FunctionBody<'_>,
        this: Option<TypeExpr>,
        of_object: bool,
    ) -> Block {
        let outer = std::mem::take(&mut self.static_this);
        let describes = std::mem::take(&mut self.describes);
        let outer_this = std::mem::replace(&mut self.fn_this, this.map(|t| (t, false)));
        let of_ctor = self.ctor_body.take();
        let outer_ctor = std::mem::replace(&mut self.in_ctor, of_ctor);
        let mut block = self.body_with_this(body, false);
        self.in_ctor = outer_ctor;
        self.static_this = outer;
        self.describes = describes;
        let this = std::mem::replace(&mut self.fn_this, outer_this);
        let uses_this = matches!(this, Some((_, true)));
        // (`this` is the object described, a variable around it.)
        self.described |= uses_this && describes;
        if uses_this && !describes {
            self.receivers = true;
            let span = self.span(oxc_span::Span::empty(body.span.start));
            let e = |kind| Expr { kind, span };
            let take = e(ExprKind::Ident(Ident::prelude("__takeReceiver", span)));
            let mut init = e(ExprKind::Call {
                callee: Box::new(take),
                type_args: Vec::new(),
                args: Vec::new(),
                optional: false,
            });
            if of_object {
                init = e(ExprKind::Logical {
                    op: LogicalOp::Coalesce,
                    lhs: Box::new(init),
                    rhs: Box::new(e(ExprKind::This)),
                });
            }
            let kind = StmtKind::Let {
                name: Ident {
                    name: "#this".into(),
                    span,
                },
                ty: None,
                init: Some(init),
                kind: LetKind::Const,
            };
            let first = Stmt { kind, span };
            block.stmts = [vec![first], block.stmts.to_vec()].concat().into();
        }
        block
    }

    /// The body of an arrow function (the `this` of the enclosing code).
    fn arrow_body(&mut self, body: &o::FunctionBody<'_>) -> Block {
        self.body_with_this(body, self.this_param)
    }

    pub(super) fn body_with_this(&mut self, body: &o::FunctionBody<'_>, this_param: bool) -> Block {
        let mut stmts = self.early_vars(Some(body.span.start), &body.statements);
        let saved_this = std::mem::replace(&mut self.this_param, this_param);
        for s in &body.statements {
            self.stmt_into(s, &mut stmts);
        }
        hoist_capturing(&mut stmts, |name| self.early.contains(name));
        self.this_param = saved_this;
        Block {
            stmts: stmts.into(),
            span: self.span(body.span),
        }
    }

    /// Lowers an arrow function.
    pub(super) fn lower_arrow(
        &mut self,
        a: &o::ArrowFunctionExpression<'_>,
        span: Span,
    ) -> Option<ExprKind> {
        if a.type_parameters.is_some() {
            let name = self.ident(GENERIC_VALUE, a.span);
            let decl = self.lower_generic_arrow(name, a, false)?;
            return Some(self.generic_value(decl));
        }
        let params = self.params(&a.params)?;
        let ret = match &a.return_type {
            Some(t) => Some(self.ret_type(&params, &t.type_annotation)?),
            None => None,
        };
        if a.r#async {
            self.resumable_ret(ret.clone(), false, true, a.span)?;
        }
        let body = match &a.body {
            o::ArrowFunctionBody::FunctionBody(b) => LambdaBody::Block(self.arrow_body(b)),
            other => LambdaBody::Expr(Box::new(self.expr(other.to_expression())?)),
        };
        Some(ExprKind::Lambda(Box::new(Lambda {
            name: None,
            inferred_name: None,
            params,
            ret,
            body,
            is_arrow: true,
            is_async: a.r#async,
            is_generator: false,
            span,
        })))
    }

    /// Lowers a function expression.
    pub(super) fn lower_function_expr(
        &mut self,
        f: &o::Function<'_>,
        span: Span,
    ) -> Option<ExprKind> {
        if f.type_parameters.is_some() {
            return self.generic_fn_value(f);
        }
        let of_object = std::mem::take(&mut self.of_object);
        let given = self.given_this.take().filter(|_| f.this_param.is_none());
        let this = match given {
            Some(this) => Some(this),
            None => self.this_param(f)?.and_then(|p| p.ty),
        };
        // (Else that of the function type expected, if any: see
        // `Checker::check_lambda`.)
        let contextual = this.is_none() && f.this_param.is_none() && !of_object && !self.describes;
        let this = match contextual {
            true => Some(super::class::named("any", span)),
            false => this,
        };
        let params = self.params(&f.params)?;
        let mut ret = match &f.return_type {
            Some(t) => Some(self.ret_type(&params, &t.type_annotation)?),
            None => None,
        };
        let Some(body) = &f.body else {
            self.not_implemented("function expressions without a body", f.span);
            return None;
        };
        if (f.r#async || f.generator) && ret.is_some() {
            ret = self.resumable_ret(ret, f.generator, f.r#async, f.span)?;
        }
        let mut body = self.body_with_receiver(body, this, of_object);
        if let (true, Some(StmtKind::Let { name, ty, .. })) =
            (contextual, body.stmts.first().map(|s| s.kind.clone()))
        {
            if name.name == "#this" && ty.is_none() {
                let mut stmts = body.stmts.to_vec();
                if let StmtKind::Let { ty, .. } = &mut stmts[0].kind {
                    *ty = Some(super::class::named("any", name.span));
                }
                body.stmts = stmts.into();
            }
        }
        // (The body of a generator runs later than its call, which is when
        // `this` is given: `function (…) { const #this = …; return (function*
        // () { … })(); }`.)
        let given = f.generator
            && matches!(body.stmts.first().map(|s| &s.kind),
                Some(StmtKind::Let { name, .. }) if name.name == "#this");
        if given {
            let mut stmts = body.stmts.to_vec();
            let first = stmts.remove(0);
            let e = |kind| Expr { kind, span };
            let generator = Lambda {
                name: None,
                inferred_name: None,
                params: Vec::new(),
                ret: ret.clone(),
                body: LambdaBody::Block(Block {
                    stmts: stmts.into(),
                    span: body.span,
                }),
                is_arrow: true,
                is_async: f.r#async,
                is_generator: true,
                span,
            };
            let call = e(ExprKind::Call {
                callee: Box::new(e(ExprKind::Lambda(Box::new(generator)))),
                type_args: Vec::new(),
                args: Vec::new(),
                optional: false,
            });
            let kind = StmtKind::Return(Some(call));
            body.stmts = vec![first, Stmt { kind, span }].into();
        }
        Some(ExprKind::Lambda(Box::new(Lambda {
            name: f
                .id
                .as_ref()
                .map(|id| self.ident(id.name.as_str(), id.span)),
            inferred_name: None,
            params,
            ret,
            body: LambdaBody::Block(body),
            is_arrow: false,
            is_async: f.r#async && !given,
            is_generator: f.generator && !given,
            span,
        })))
    }

    pub(super) fn arguments(&mut self, s: oxc_span::Span) {
        self.unsupported(
            codes::ARGUMENTS,
            "`arguments` is not supported",
            "use a rest parameter such as `...args: number[]`",
            s,
        );
    }
}

/// The value of `f`, a function declared with a `this` parameter (see
/// [`THIS_VALUE`]).
pub(super) fn value_of_this_function(f: &FnDecl) -> Option<FnDecl> {
    let (first, params) = f.params.split_first()?;
    if first.name.name != "#this" || f.proto.is_some() || f.native.is_some() {
        return None;
    }
    let span = f.name.span;
    let e = |kind| Expr { kind, span };
    let call = |callee, args| {
        e(ExprKind::Call {
            callee: Box::new(callee),
            type_args: Vec::new(),
            args,
            optional: false,
        })
    };
    let mut params = params.to_vec();
    let take = e(ExprKind::Ident(Ident::prelude("__takeReceiver", span)));
    let mut args = vec![call(take, Vec::new())];
    for (i, p) in params.iter_mut().enumerate() {
        if p.pattern.take().is_some() {
            p.name.name = format!("#p{i}");
        }
        let value = e(ExprKind::Ident(p.name.clone()));
        args.push(match p.rest {
            true => e(ExprKind::Spread(Box::new(value))),
            false => value,
        });
    }
    let on = e(ExprKind::Member {
        object: Box::new(e(ExprKind::Ident(f.name.clone()))),
        property: Ident {
            name: "call".into(),
            span,
        },
        optional: false,
    });
    let result = Stmt {
        kind: StmtKind::Return(Some(call(on, args))),
        span,
    };
    let overloads = f.overloads.iter().map(|o| OverloadSig {
        params: o.params[1..].to_vec(),
        ..o.clone()
    });
    Some(FnDecl {
        name: Ident {
            name: format!("{}{THIS_VALUE}", f.name.name),
            span,
        },
        params,
        overloads: overloads.collect(),
        body: Block {
            stmts: vec![result].into(),
            span,
        },
        exported: false,
        generator: false,
        is_async: false,
        rest_unrollable: false,
        ..f.clone()
    })
}

/// Puts the variables of the static members of classes in a case of a `switch`
/// first (what another case declares may use them). How many they are.
pub(super) fn hoist_statics(stmts: &mut [Stmt]) -> usize {
    let mut count = 0;
    for i in 0..stmts.len() {
        let of_class = |name: &str| super::locals::is_statics(name);
        if matches!(&stmts[i].kind, StmtKind::Let { name, .. } if of_class(&name.name)) {
            stmts[count..=i].rotate_right(1);
            count += 1;
        }
    }
    count
}

/// Moves the generic functions `declared` (by the names of their classes, see
/// `Lowerer::local_generic_fn`), which may be called before they are
/// written, to after the last statement declaring a variable they capture.
pub(super) fn hoist_capturing(stmts: &mut [Stmt], declared: impl Fn(&str) -> bool) {
    let mut at = 0;
    while at < stmts.len() {
        let StmtKind::LocalClass {
            qualified, uses, ..
        } = &stmts[at].kind
        else {
            at += 1;
            continue;
        };
        if declared(qualified) {
            let declares = |s: &Stmt| match &s.kind {
                StmtKind::Let { name, .. } | StmtKind::LocalClass { name, .. } => {
                    uses.contains(&name.name)
                }
                StmtKind::LetPattern { pattern, .. } => pattern_declares(pattern, uses),
                _ => false,
            };
            let to = stmts[..at].iter().rposition(declares).map_or(0, |i| i + 1);
            // (The class, then the variable.)
            stmts[to..at + 2].rotate_right(2);
            at += 1;
        }
        at += 1;
    }
}

fn pattern_declares(p: &Pattern, names: &[String]) -> bool {
    let rest = |r: &Option<Box<Pattern>>| r.as_ref().is_some_and(|r| pattern_declares(r, names));
    match p {
        Pattern::Target(t) => matches!(&t.kind, ExprKind::Ident(i) if names.contains(&i.name)),
        Pattern::Array { elems, rest: r, .. } => {
            let mut parts = elems.iter().flatten();
            parts.any(|e| pattern_declares(&e.pattern, names)) || rest(r)
        }
        Pattern::Object { props, rest: r, .. } => {
            let mut parts = props.iter();
            parts.any(|(_, e)| pattern_declares(&e.pattern, names)) || rest(r)
        }
    }
}

/// Makes the `this` of arrow functions the constant [`OUTER_THIS`].
struct OuterThis;

impl VisitMut for OuterThis {
    fn visit_stmt(&mut self, s: &mut Stmt) {
        match &s.kind {
            // (Of a generic arrow function in this one: the same.)
            StmtKind::Let { name, .. } if name.name == OUTER_THIS => s.kind = StmtKind::Empty,
            StmtKind::Function(_) => {}
            _ => walk_stmt(self, s),
        }
    }
    fn visit_expr(&mut self, e: &mut Expr) {
        if matches!(e.kind, ExprKind::This) {
            e.kind = ExprKind::Ident(Ident {
                name: OUTER_THIS.into(),
                span: e.span,
            });
        }
        walk_expr(self, e);
    }
    fn visit_lambda(&mut self, l: &mut Lambda) {
        if l.is_arrow {
            walk_lambda(self, l);
        }
    }
}

/// `const f = <T>(x: T) => x;`: a constant that is a generic function.
pub(super) fn generic_fn_binding(d: &o::VariableDeclaration<'_>) -> bool {
    let [decl] = d.declarations.as_slice() else {
        return false;
    };
    if d.kind != o::VariableDeclarationKind::Const || decl.type_annotation.is_some() {
        return false;
    }
    if !matches!(decl.id, o::BindingPattern::BindingIdentifier(_)) {
        return false;
    }
    match decl.init.as_ref().map(|e| e.without_parentheses()) {
        Some(o::Expression::ArrowFunctionExpression(a)) => a.type_parameters.is_some(),
        Some(o::Expression::FunctionExpression(f)) => {
            f.type_parameters.is_some() && f.this_param.is_none()
        }
        _ => false,
    }
}
