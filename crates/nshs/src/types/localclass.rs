//! Local classes using variables of their function (C5b).
//!
//! A class declared inside a function is a module item; the variables of
//! the function it refers to (`ClassDecl::captures`, found syntactically)
//! are hidden instance fields `name#cap`, the first fields the class
//! initializes. Each such field has a staging global: `new K(...)` stores
//! the variables' current values there, and the constructor copies them
//! into the object. Inside the class, a name that is not otherwise visible
//! reads the field of `this`.
//!
//! The values are copied; of a variable that is reassigned, or declared after
//! the class, functions reading and setting it are (see
//! [`ClassCapture::by_function`]).

use crate::{
    diagnostics::{
        codes,
        map::HashSet,
        names::{captured_field, captured_setter, getter, setter, MemberName, LOCAL_NS},
        Span,
    },
    hir::{self as hir, ExprKind, FuncId, GlobalId, Place, Ty},
    syntax::ast,
    types::{
        class::{FieldInfo, MethodInfo},
        classval::short_class_name,
        overload::Overload,
        Binding, Checker, FnCtx, GlobalInfo, ResolvedPredicate,
    },
};

/// A variable of a function that a local class captures.
#[derive(Debug, Clone)]
pub(crate) struct OuterVar {
    name: String,
    ty: Ty,
    /// See [`ClassCapture::by_function`].
    boxed: bool,
    /// See [`ClassCapture::widens`].
    widens: bool,
    function: LocalFunction,
}

/// What the type of a variable that is a function does not say.
#[derive(Debug, Clone, Default)]
pub(crate) struct LocalFunction {
    pub overloads: Option<Vec<Overload>>,
    pub predicate: Option<ResolvedPredicate>,
}

/// A variable captured by a local class.
#[derive(Debug, Clone)]
pub(crate) struct ClassCapture {
    pub name: String,
    pub field: u32,
    pub global: GlobalId,
    /// `field` holds a function giving the variable, `() => x`, not its value:
    /// of a `boxed` one, which is set after the class is declared.
    pub by_function: bool,
    /// Of one that is reassigned: holds `(v: T) => { x = v; }`, sharing the
    /// heap cell of the function around the class.
    pub set_field: Option<u32>,
    pub set_global: Option<GlobalId>,
    pub elem_ty: Ty,
    /// Whether its literal type widens where no literal type is expected.
    pub widens: bool,
    pub function: LocalFunction,
}

impl Checker<'_> {
    /// The hidden fields of class `idx` (see the module documentation):
    /// those of its captures (variables of enclosing functions, found by the
    /// parser) that are not inherited.
    pub(crate) fn captured_fields(
        &self,
        decl: &ast::ClassDecl,
        inherited: &[crate::types::class::FieldInfo],
    ) -> Vec<String> {
        let getters = decl.captures.iter().map(|n| captured_field(n));
        let setters = decl.reassigned.iter().map(|n| captured_setter(n));
        getters
            .chain(setters)
            .filter(|f| !inherited.iter().any(|g| &g.name == f))
            .collect()
    }

    /// At the declaration of local class `class` in a function: binds its
    /// hidden fields to the function's variables and checks its field
    /// initializers (which may use them). One with type parameters has them
    /// bound in each of its instances ([`Checker::bind_instance_captures`]);
    /// the instance for the type arguments of the function around it is made
    /// here (see [`Checker::local_instance`]).
    pub(crate) fn bind_class_captures(&mut self, ctx: &mut FnCtx, class: usize) {
        let decl = self.class_decl(class);
        // (The object with the static members of a class: their initializers
        // may make instances of that, `static RED = new Color()`.)
        let of = decl.name.name.strip_suffix(ast::STATICS_CLASS);
        if let Some(&Binding::Class(of)) = of.and_then(|of| self.module_scope.get(of)) {
            let of_decl = self.class_decl(of);
            if of_decl.type_params.is_empty() && !of_decl.captures.is_empty() {
                let vars = self.captured_vars(ctx, of_decl);
                self.bind_captures(of, &vars);
            }
        }
        self.note_typeof_params(ctx, &decl.type_params);
        let vars = self.captured_vars(ctx, decl);
        if decl.type_params.is_empty() {
            if !decl.captures.is_empty() {
                self.bind_captures(class, &vars);
                self.settle_captures(class);
                self.check_class_implements(class);
            }
            return;
        }
        if let Some(key) = self.implicit_args(class) {
            self.template_captures.insert((class, key), vars);
        }
        // (Those named before its declaration, as the class another one
        // extends.)
        for made in 0..self.classes.len() {
            let of_it = self.classes[made].template == Some(class);
            if of_it && !self.class_captures.contains_key(&made) && self.has_captured_fields(made) {
                self.bind_instance_captures(made, class);
            }
        }
        if decl.type_params.iter().all(|p| p.implicit) {
            self.instantiate_class(class, Vec::new(), decl.name.span);
        }
    }

    /// The variables that the local class `decl` captures, where it is
    /// declared.
    fn captured_vars(&mut self, ctx: &mut FnCtx, decl: &ast::ClassDecl) -> Vec<OuterVar> {
        decl.captures
            .iter()
            .filter_map(|name| {
                let (ty, boxed, function) = match self.resolve_name(ctx, name)? {
                    Binding::Local { id, .. } => {
                        let l = &ctx.locals[id.0 as usize];
                        let function = LocalFunction {
                            overloads: ctx.local_overloads.get(&id).cloned(),
                            predicate: ctx.local_predicates.get(&id).cloned(),
                        };
                        (l.ty, l.boxed, function)
                    }
                    Binding::Captured(i) => {
                        let c = &ctx.captures[i as usize];
                        let function = LocalFunction {
                            overloads: self.captured_overloads(ctx, i),
                            predicate: self.captured_predicate(ctx, i),
                        };
                        (c.ty, c.boxed, function)
                    }
                    // (The function around it, by its own name.)
                    Binding::SelfFn => {
                        let ty = ctx.self_name.as_ref()?.1?;
                        (ty, false, LocalFunction::default())
                    }
                    _ => return None,
                };
                let read = ast::Expr {
                    kind: ast::ExprKind::Ident(ast::Ident {
                        name: name.clone(),
                        span: Span::default(),
                    }),
                    span: Span::default(),
                };
                Some(OuterVar {
                    name: name.clone(),
                    ty,
                    boxed,
                    widens: self.fresh_literal(ctx, &read),
                    function,
                })
            })
            .collect()
    }

    /// Notes the types of the variables that the implicit type parameters
    /// `params` of a local declaration are of (see [`ast::TYPEOF`]).
    pub(crate) fn note_typeof_params(&mut self, ctx: &mut FnCtx, params: &[ast::TypeParam]) {
        for p in params.iter().filter(|p| p.implicit) {
            let name = &p.name.name;
            let variable = name.strip_prefix(ast::TYPEOF);
            let Some((variable, _)) = variable.and_then(|v| v.rsplit_once('#')) else {
                continue;
            };
            let ty = match self.resolve_name(ctx, variable) {
                Some(Binding::Local { id, .. }) => ctx.locals[id.0 as usize].ty,
                Some(Binding::Captured(i)) => ctx.captures[i as usize].ty,
                _ => continue,
            };
            self.typeof_params.insert(name.clone(), ty);
        }
    }

    /// The arguments of the implicit type parameters of `template` where the
    /// code being checked is.
    fn implicit_args(&self, template: usize) -> Option<Vec<Ty>> {
        let params = &self.classes[template].type_params;
        let implicit = params.iter().filter(|p| p.implicit);
        implicit.map(|p| self.type_param(&p.name.name)).collect()
    }

    /// A local class whose only type parameters are those of the generic
    /// function or class around it is not generic to the code there: its
    /// name is the instance for their arguments.
    pub(crate) fn local_instance(&self, class: usize) -> Option<usize> {
        let params = &self.classes[class].type_params;
        if params.is_empty() || !params.iter().all(|p| p.implicit) {
            return None;
        }
        let key = (class, self.implicit_args(class)?);
        self.class_instances.get(&key).copied()
    }

    /// Binds the captured variables of `class`, an instance of `template`.
    pub(crate) fn bind_instance_captures(&mut self, class: usize, template: usize) {
        let env = self.classes[class].type_args.clone();
        let key = self.with_type_env(&env, |this| this.implicit_args(template));
        let vars = key.and_then(|k| self.template_captures.get(&(template, k)).cloned());
        if let Some(vars) = vars {
            self.bind_captures(class, &vars);
            self.settle_captures(class);
        }
    }

    fn bind_captures(&mut self, class: usize, vars: &[OuterVar]) {
        let decl = self.class_decl(class);
        self.resolve_class(class);
        let mut bound = Vec::new();
        for var in vars {
            let (name, ty, boxed) = (&var.name, var.ty, var.boxed);
            let field = captured_field(name);
            let Some((fi, f)) = self.classes[class].field(&field) else {
                continue;
            };
            if f.owner != class {
                continue;
            }
            let stored_ty = if boxed { Ty::func(Vec::new(), ty) } else { ty };
            let existing = self
                .class_captures
                .get(&class)
                .and_then(|cs| cs.iter().find(|c| c.name == *name))
                .cloned();
            let global = match &existing {
                Some(c) => {
                    self.globals[c.global.0 as usize].ty = Some(stored_ty);
                    c.global
                }
                None => {
                    self.globals.push(GlobalInfo {
                        name: format!("{}.{field}", self.classes[class].name),
                        ty: Some(stored_ty),
                        span: decl.name.span,
                        maybe_unset: false,
                    });
                    GlobalId(self.globals.len() as u32 - 1)
                }
            };
            self.classes[class].fields[fi].ty = stored_ty;
            self.classes[class].fields[fi].init = Some(hir::Expr {
                kind: ExprKind::Load(Place::Global(global)),
                ty: stored_ty,
                span: decl.name.span,
            });
            let (set_field, set_global) = if boxed && decl.reassigned.contains(name) {
                let sname = captured_setter(name);
                let set_ty = Ty::func(vec![ty], Ty::Void);
                let sg = match existing.as_ref().and_then(|c| c.set_global) {
                    Some(g) => {
                        self.globals[g.0 as usize].ty = Some(set_ty);
                        g
                    }
                    None => {
                        self.globals.push(GlobalInfo {
                            name: format!("{}.{sname}", self.classes[class].name),
                            ty: Some(set_ty),
                            span: decl.name.span,
                            maybe_unset: false,
                        });
                        GlobalId(self.globals.len() as u32 - 1)
                    }
                };
                let sfi = match self.classes[class].field(&sname) {
                    Some((i, _)) => i,
                    None => {
                        let i = self.classes[class].fields.len();
                        self.classes[class]
                            .fields
                            .push(crate::types::class::FieldInfo {
                                name: sname,
                                ty: set_ty,
                                readonly: true,
                                access: ast::Access::Private,
                                owner: class,
                                set_by: class,
                                narrowed: None,
                                span: decl.name.span,
                                init: None,
                                param: None,
                            });
                        i
                    }
                };
                self.classes[class].fields[sfi].ty = set_ty;
                self.classes[class].fields[sfi].init = Some(hir::Expr {
                    kind: ExprKind::Load(Place::Global(sg)),
                    ty: set_ty,
                    span: decl.name.span,
                });
                (Some(sfi as u32), Some(sg))
            } else {
                (None, None)
            };
            bound.push(ClassCapture {
                name: name.to_owned(),
                field: fi as u32,
                global,
                by_function: boxed,
                set_field,
                set_global,
                elem_ty: ty,
                widens: var.widens,
                function: var.function.clone(),
            });
        }
        self.class_captures.insert(class, bound);
    }

    /// Checks what of `class` may use its captured variables.
    fn settle_captures(&mut self, class: usize) {
        // (A default value may use a field: they are inferred by then.)
        self.fields_inferred.remove(&class);
        self.settle_defaults(Some(class));
        if self.fields_inferred.insert(class) {
            self.check_class_initializers(class);
        }
        self.refresh_subclass_fields(class);
        self.settle_setters(Some(class));
    }

    /// At the declaration of a type in a function, or of a variable of a
    /// local class: notes the types of the variables its `typeof x` are of.
    pub(crate) fn note_local_type(&mut self, ctx: &mut FnCtx, name: &ast::Ident) {
        let module = self.module;
        let params = match self.type_get(&name.name) {
            Some(Binding::Alias(item)) => match &module.items[item] {
                ast::Item::TypeAlias { type_params, .. } => type_params,
                _ => return,
            },
            Some(Binding::Interface(i)) => &self.ifaces[i].type_params,
            Some(Binding::Class(c)) => &self.class_decl(c).type_params,
            _ => return,
        };
        self.note_typeof_params(ctx, &params.clone());
    }

    /// Adds to `holder`, the class of the object with the static members of a
    /// local class, the static methods that this inherits from the class of a
    /// module and that use `this`: a version each, a method of the object.
    pub(crate) fn inherit_into_statics(
        &mut self,
        holder: usize,
        fields: &[FieldInfo],
        methods: &mut Vec<MethodInfo>,
        vtable: &mut Vec<FuncId>,
    ) {
        let name = &self.class_decl(holder).name;
        let Some(of) = name.name.strip_suffix(ast::STATICS_CLASS) else {
            return;
        };
        let name = ast::Ident {
            name: of.to_owned(),
            span: name.span,
        };
        let class = match self.type_get(&name.name) {
            // (A generic one: as a value.)
            Some(Binding::Class(c))
                if !crate::types::all_defaulted(&self.classes[c].type_params) =>
            {
                self.typeof_class_instance(c, name.span)
            }
            _ => {
                let class = self.resolve_type(&ast::TypeExpr::Named(name));
                self.class_index(class)
            }
        };
        let Some(class) = class else {
            return;
        };
        self.resolve_class(class);
        let property = |name: &str| name.accessor_of().unwrap_or(name).to_owned();
        let mut own: HashSet<String> = fields.iter().map(|f| f.name.clone()).collect();
        own.extend(methods.iter().map(|m| property(&m.name)));
        for (name, _, of) in self.statics_of_this(class) {
            if own.contains(&property(&name)) {
                continue;
            }
            let func = self.new_static_version(of, class, Some(holder));
            let slot = vtable.len() as u32;
            vtable.push(func);
            methods.push(MethodInfo {
                name,
                func,
                slot,
                owner: holder,
                access: ast::Access::Public,
                is_abstract: false,
                type_args: None,
            });
        }
    }

    /// `C.m` (or `this.m` in a static method) of local class `C` when `m` is
    /// one of its object of static members: as a member of that.
    pub(crate) fn member_of_statics(&mut self, ctx: &FnCtx, e: &ast::Expr) -> Option<ast::Expr> {
        let ast::ExprKind::Member {
            object,
            property,
            optional,
        } = &e.kind
        else {
            return None;
        };
        let ast::ExprKind::Ident(id) = &object.kind else {
            return None;
        };
        if id.name != ast::STATIC_THIS && !id.name.starts_with(LOCAL_NS) {
            return None;
        }
        let Some(Binding::Class(class)) = self.lookup(ctx, &id.name) else {
            return None;
        };
        let statics = self.class_decl(class).statics.as_ref()?;
        let holder = self.statics_holder(class)?;
        let has = |name: &str| {
            let holder = &self.classes[holder];
            holder.method(name).is_some() || holder.field(name).is_some()
        };
        let name = &property.name;
        if !has(name) && !has(&getter(name)) && !has(&setter(name)) {
            return None;
        }
        let object = ast::Ident {
            name: statics.object.clone(),
            span: id.span,
        };
        let kind = ast::ExprKind::Member {
            object: Box::new(ast::Expr {
                kind: ast::ExprKind::Ident(object),
                span: id.span,
            }),
            property: property.clone(),
            optional: *optional,
        };
        Some(ast::Expr { kind, span: e.span })
    }

    /// The class of the object with the static members of local class
    /// `class`.
    pub(crate) fn statics_holder(&mut self, class: usize) -> Option<usize> {
        let statics = self.class_decl(class).statics.as_ref()?;
        let ns = self.class_ns(class);
        let env = self.classes[class].type_args.clone();
        let object = self.with_ns(ns, |this| {
            this.with_type_env(&env, |this| {
                this.resolve_type(&ast::TypeExpr::Named(statics.class.clone()))
            })
        });
        let holder = self.class_index(object)?;
        self.resolve_class(holder);
        Some(holder)
    }

    /// Copies the field types of `class` into its subclasses.
    fn refresh_subclass_fields(&mut self, class: usize) {
        let tys: Vec<Ty> = self.classes[class].fields.iter().map(|f| f.ty).collect();
        for j in 0..self.classes.len() {
            if j == class || !self.is_subclass(j, class) {
                continue;
            }
            for (i, &t) in tys.iter().enumerate() {
                let f = &mut self.classes[j].fields[i];
                f.ty = t;
                // (Declared again there, with a value of its own.)
                if let Some(init) = f.init.take() {
                    self.classes[j].fields[i].init = Some(self.coerce(init, t));
                }
            }
        }
    }

    /// Whether the instance field initializers of `class` are checked when
    /// its declaration is reached (it captures variables).
    pub(crate) fn has_captured_fields(&self, class: usize) -> bool {
        let c = &self.classes[class];
        // (Also variables whose fields it inherits.)
        c.fields.iter().any(|f| f.name.is_captured()) && !self.class_decl(class).captures.is_empty()
    }

    /// Whether `name` is a variable of the function enclosing the local
    /// class whose code is being checked (it hides module names).
    pub(crate) fn is_class_capture(&self, ctx: &FnCtx, name: &str) -> bool {
        let Some(class) = ctx.this_class else {
            return false;
        };
        let Some((fi, f)) = self.classes[class].field(&captured_field(name)) else {
            return false;
        };
        self.class_captures
            .get(&f.owner)
            .is_some_and(|caps| caps.iter().any(|c| c.field as usize == fi))
    }

    /// Whether variable `name` around the local class whose code is being
    /// checked has a literal type that widens; `None` if it is none of that.
    pub(crate) fn widens_around_class(&self, ctx: &FnCtx, name: &str) -> Option<bool> {
        let (fi, f) = self.classes[ctx.this_class?].field(&captured_field(name))?;
        let mut captures = self.class_captures.get(&f.owner)?.iter();
        let capture = captures.find(|c| c.field as usize == fi)?;
        Some(capture.widens)
    }

    /// The object of a local class whose hidden field `field` holds a captured
    /// variable: `this`, or in a function of a method with its own `this` the
    /// constant [`ast::CLASS_THIS`].
    fn capturing_object(&mut self, ctx: &mut FnCtx, field: &str) -> Option<(usize, ast::ExprKind)> {
        let has = |this: &Self, c: usize| this.classes[c].field(field).is_some();
        if let Some(c) = ctx.this_class.filter(|&c| has(self, c)) {
            return Some((c, ast::ExprKind::This));
        }
        let ty = match self.resolve_name(ctx, ast::CLASS_THIS)? {
            Binding::Local { id, .. } => ctx.locals[id.0 as usize].ty,
            Binding::Captured(i) => ctx.captures[i as usize].ty,
            _ => return None,
        };
        let class = self.class_index(ty).filter(|&c| has(self, c))?;
        let name = ast::Ident {
            name: ast::CLASS_THIS.into(),
            span: Span::default(),
        };
        Some((class, ast::ExprKind::Ident(name)))
    }

    /// What variable `name` around the local class whose code is being
    /// checked is as a function.
    pub(crate) fn function_around_class(
        &mut self,
        ctx: &mut FnCtx,
        name: &str,
    ) -> Option<LocalFunction> {
        let field = captured_field(name);
        let (class, _) = self.capturing_object(ctx, &field)?;
        let (fi, f) = self.classes[class].field(&field)?;
        let captures = self.class_captures.get(&f.owner)?;
        let capture = captures.iter().find(|c| c.field as usize == fi)?;
        Some(capture.function.clone())
    }

    /// Inside a local class: `name` as the hidden field of `this` holding
    /// a captured variable (calling the getter closure for mutable captures).
    pub(crate) fn captured_by_class(
        &mut self,
        ctx: &mut FnCtx,
        name: &str,
        span: Span,
    ) -> Option<ast::Expr> {
        let field = captured_field(name);
        let (class, object) = self.capturing_object(ctx, &field)?;
        let (fi, f) = self.classes[class].field(&field)?;
        let cap = self
            .class_captures
            .get(&f.owner)?
            .iter()
            .find(|c| c.field as usize == fi)?;
        let member = ast::Expr {
            kind: ast::ExprKind::Member {
                object: Box::new(ast::Expr { kind: object, span }),
                property: ast::Ident { name: field, span },
                optional: false,
            },
            span,
        };
        if cap.by_function {
            Some(ast::Expr {
                kind: ast::ExprKind::Call {
                    optional: false,
                    callee: Box::new(member),
                    type_args: Vec::new(),
                    args: Vec::new(),
                },
                span,
            })
        } else {
            Some(member)
        }
    }

    /// If `name` is a mutably captured variable of the enclosing local class,
    /// returns `(object, get_field_name, set_field_name, elem_ty)`.
    pub(crate) fn captured_by_class_mut(
        &mut self,
        ctx: &mut FnCtx,
        name: &str,
    ) -> Option<(ast::ExprKind, String, String, Ty)> {
        let field = captured_field(name);
        let (class, object) = self.capturing_object(ctx, &field)?;
        let (fi, f) = self.classes[class].field(&field)?;
        let cap = self
            .class_captures
            .get(&f.owner)?
            .iter()
            .find(|c| c.field as usize == fi)?;
        cap.set_field?;
        Some((object, field, captured_setter(name), cap.elem_ty))
    }

    /// Builds statements staging all variables captured by `class` (and its
    /// ancestors) into their staging globals.
    pub(crate) fn stage_class_captures_stmts(
        &mut self,
        ctx: &mut FnCtx,
        class: usize,
        span: Span,
    ) -> Vec<hir::Stmt> {
        let mut stmts = Vec::new();
        let mut c = Some(class);
        while let Some(k) = c {
            if self.has_captured_fields(k) && !self.class_captures.contains_key(&k) {
                let name = short_class_name(&self.classes[k].name).to_string();
                self.error(
                    codes::NOT_IMPLEMENTED,
                    format!("class `{name}`, which uses variables of its function, before its declaration is not implemented yet"),
                    span,
                );
                return stmts;
            }
            for cap in self.class_captures.get(&k).cloned().unwrap_or_default() {
                let expr = |kind| ast::Expr { kind, span };
                let ident = |name: &str| ast::Ident {
                    name: name.into(),
                    span,
                };
                let ty = || ast::TypeExpr::Internal(cap.elem_ty.to_raw(), span);
                let variable = expr(ast::ExprKind::Ident(ident(&cap.name)));
                let function = |params, ret, body| {
                    expr(ast::ExprKind::Lambda(Box::new(ast::Lambda {
                        name: None,
                        inferred_name: None,
                        params,
                        ret: Some(ret),
                        body,
                        is_arrow: true,
                        is_async: false,
                        is_generator: false,
                        span,
                    })))
                };
                let mut values = Vec::new();
                if cap.by_function {
                    let body = ast::LambdaBody::Expr(Box::new(variable.clone()));
                    values.push((cap.global, function(Vec::new(), ty(), body)));
                } else {
                    values.push((cap.global, variable.clone()));
                }
                if let Some(global) = cap.set_global {
                    let value = ast::Param {
                        name: ident("#v"),
                        ty: Some(ty()),
                        optional: false,
                        default: None,
                        rest: false,
                        pattern: None,
                        span,
                    };
                    let set = expr(ast::ExprKind::Assign {
                        op: None,
                        target: Box::new(variable),
                        value: Box::new(expr(ast::ExprKind::Ident(ident("#v")))),
                    });
                    let set = ast::Stmt {
                        kind: ast::StmtKind::Expr(set),
                        span,
                    };
                    let body = ast::LambdaBody::Block(ast::Block {
                        stmts: vec![set].into(),
                        span,
                    });
                    let void = ast::TypeExpr::Named(ident("void"));
                    values.push((global, function(vec![value], void, body)));
                }
                for (global, value) in values {
                    let ty = self.globals[global.0 as usize].ty.unwrap_or(Ty::Error);
                    let value = self.check_expr_coerce(ctx, &value, ty);
                    stmts.push(hir::Stmt::Expr(hir::Expr {
                        kind: ExprKind::Assign {
                            place: Place::Global(global),
                            value: Box::new(value),
                        },
                        ty,
                        span,
                    }));
                }
            }
            c = self.classes[k].parent;
        }
        stmts
    }

    /// Statements that store the captured variables of `class` and its
    /// ancestors in the fields of `this`, a new object, as its constructor
    /// does.
    pub(crate) fn capture_stores(&self, class: usize) -> Vec<hir::Stmt> {
        let mut stmts = Vec::new();
        let mut c = Some(class);
        while let Some(k) = c {
            let fields = &self.classes[k].fields;
            for cap in self.class_captures.get(&k).into_iter().flatten() {
                let of = [
                    Some((cap.field, cap.global)),
                    cap.set_field.zip(cap.set_global),
                ];
                for (field, _) in of.into_iter().flatten() {
                    let f = &fields[field as usize];
                    let Some(value) = &f.init else { continue };
                    let this = ExprKind::Load(Place::Local(hir::LocalId(0)));
                    let object = hir::Expr {
                        kind: this,
                        ty: self.classes[class].ty,
                        span: value.span,
                    };
                    let place = Place::Field {
                        object: Box::new(object),
                        class: hir::ClassId(k as u32),
                        field,
                    };
                    stmts.push(hir::Stmt::Expr(hir::Expr {
                        kind: ExprKind::Assign {
                            place,
                            value: Box::new(value.clone()),
                        },
                        ty: f.ty,
                        span: value.span,
                    }));
                }
            }
            c = self.classes[k].parent;
        }
        stmts
    }

    /// The staging globals of what `class` and its ancestors capture.
    pub(crate) fn staging_globals(&self, class: usize) -> Vec<GlobalId> {
        let mut out = Vec::new();
        let mut c = Some(class);
        while let Some(k) = c {
            for cap in self.class_captures.get(&k).into_iter().flatten() {
                out.push(cap.global);
                out.extend(cap.set_global);
            }
            c = self.classes[k].parent;
        }
        out
    }

    /// `new C(...)`: stores the variables captured by `C` and its base
    /// classes in their staging globals first.
    pub(crate) fn stage_captures(&mut self, ctx: &mut FnCtx, new: hir::Expr) -> hir::Expr {
        let ExprKind::New { class, .. } = &new.kind else {
            return new;
        };
        let stmts = self.stage_class_captures_stmts(ctx, class.0 as usize, new.span);
        if stmts.is_empty() {
            return new;
        }
        let (ty, span) = (new.ty, new.span);
        hir::Expr {
            kind: ExprKind::Seq {
                stmts,
                value: Box::new(new),
            },
            ty,
            span,
        }
    }
}
