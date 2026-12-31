//! Classes, interfaces, enums and type aliases.

use oxc_ast::ast as o;
use oxc_ast_visit::Visit;
use oxc_span::GetSpan;

use super::{
    names::{access, dotted, dotted_type},
    IntoOxcSpan, Lowerer,
};
use crate::{
    diagnostics::{
        codes,
        names::{getter, setter, LOCAL_NS},
        Diagnostic, Span,
    },
    syntax::{
        ast::*,
        visit::{walk_lambda, walk_stmt, VisitMut},
    },
};

/// The type `Name<T, U>` of a class or interface declared with type
/// parameters `T, U`.
fn self_type(name: &Ident, type_params: &[TypeParam]) -> TypeExpr {
    if type_params.is_empty() {
        return TypeExpr::Named(name.clone());
    }
    TypeExpr::Generic {
        name: name.clone(),
        args: type_params
            .iter()
            .map(|p| TypeExpr::Named(p.name.clone()))
            .collect(),
        span: name.span,
    }
}

/// `const name = class { ... }` (a single declarator), as the class.
pub(super) fn class_binding<'a, 'b>(
    d: &'b o::VariableDeclaration<'a>,
) -> Option<(&'b o::BindingIdentifier<'a>, &'b o::Class<'a>)> {
    let [decl] = d.declarations.as_slice() else {
        return None;
    };
    let (o::BindingPattern::BindingIdentifier(id), Some(o::Expression::ClassExpression(c))) =
        (&decl.id, &decl.init)
    else {
        return None;
    };
    // (One known inside by another name of its own is a value of that class.)
    let own_name = c.id.as_ref().filter(|own| own.name != id.name);
    let is_plain = d.kind == o::VariableDeclarationKind::Const && decl.type_annotation.is_none();
    (is_plain && own_name.is_none_or(|own| !mentions(c, own.name.as_str())))
        .then_some((&**id, &**c))
}

/// Finds the uses of a name.
struct Mentions<'n>(&'n str, bool);

impl<'a> Visit<'a> for Mentions<'_> {
    fn visit_identifier_reference(&mut self, id: &o::IdentifierReference<'a>) {
        self.1 |= id.name == self.0;
    }
}

/// Whether the body of `c` uses `name`.
fn mentions(c: &o::Class<'_>, name: &str) -> bool {
    let mut found = Mentions(name, false);
    found.visit_class_body(&c.body);
    found.1
}

/// Whether type `t` uses `name`.
fn type_mentions(t: &o::TSType<'_>, name: &str) -> bool {
    let mut found = Mentions(name, false);
    found.visit_ts_type(t);
    found.1
}

/// The members of a class body, collected by `Lowerer::class_named`.
#[derive(Default)]
struct ClassMembers {
    fields: Vec<FieldDecl>,
    methods: Vec<MethodDecl>,
    /// Method overload signatures waiting for their implementation: name,
    /// whether static, and the signature.
    method_overloads: Vec<(String, bool, OverloadSig)>,
    /// Constructor overload signatures waiting for the implementation.
    ctor_overloads: Vec<OverloadSig>,
    ctor: Option<CtorDecl>,
    /// The type of the index signature.
    index: Option<TypeExpr>,
    /// `static { ... }` blocks with the number of fields declared before each.
    static_blocks: Vec<(usize, Block)>,
}

impl Lowerer {
    /// An interface; one with only an index signature (`interface D {
    /// [k: string]: T }`) is the type alias `type D = Record<string, T>`
    /// (but one whose `T` uses `D`, which an alias cannot).
    pub(super) fn interface(&mut self, d: &o::TSInterfaceDeclaration<'_>) -> Option<Item> {
        let type_params = self.type_params(d.type_parameters.as_deref())?;
        let recursive = |sig: &o::TSIndexSignature<'_>| {
            type_mentions(&sig.type_annotation.type_annotation, &d.id.name)
        };
        if let ([o::TSSignature::TSIndexSignature(sig)], true) =
            (d.body.body.as_slice(), d.extends.is_empty())
        {
            if recursive(sig) {
                return self.object_interface(d, type_params);
            }
            let key = self.type_expr(&sig.parameter.type_annotation.type_annotation)?;
            let value = self.type_expr(&sig.type_annotation.type_annotation)?;
            let span = self.span(d.span);
            return Some(Item::TypeAlias {
                name: self.ident(d.id.name.as_str(), d.id.span),
                type_params,
                ty: TypeExpr::Generic {
                    name: Ident::prelude("Record", span),
                    args: vec![key, value],
                    span,
                },
                span,
            });
        }
        // An interface of only call signatures is a function type.
        let calls = |s: &o::TSSignature| matches!(s, o::TSSignature::TSCallSignatureDeclaration(_));
        if d.body.body.len() > 1 && d.body.body.iter().all(calls) && d.extends.is_empty() {
            let mut members = self.member_sigs(&d.body.body)?;
            let ty = super::types::only_calls(&mut members)?;
            return Some(Item::TypeAlias {
                name: self.ident(d.id.name.as_str(), d.id.span),
                type_params,
                ty,
                span: self.span(d.span),
            });
        }
        if let ([o::TSSignature::TSCallSignatureDeclaration(c)], true) =
            (d.body.body.as_slice(), d.extends.is_empty())
        {
            let ty = self.call_signature(c)?;
            return Some(Item::TypeAlias {
                name: self.ident(d.id.name.as_str(), d.id.span),
                type_params,
                ty,
                span: self.span(d.span),
            });
        }
        // `interface A extends Array<T> {}`: an array type (the way to
        // name a recursive one, `JSX.Element`'s).
        let array_of = match (d.body.body.as_slice(), d.extends.as_slice()) {
            ([], [h]) if matches!(&h.type_name, o::TSTypeName::IdentifierReference(r) if r.name == "Array") => {
                h.type_arguments.as_deref().filter(|a| a.params.len() == 1)
            }
            _ => None,
        };
        if let Some(args) = array_of {
            let elem = self.type_expr(&args.params[0])?;
            let span = self.span(d.span);
            return Some(Item::TypeAlias {
                name: self.ident(d.id.name.as_str(), d.id.span),
                type_params,
                ty: TypeExpr::Array(Box::new(elem), span),
                span,
            });
        }
        self.object_interface(d, type_params)
    }

    /// Interface `d` as one.
    fn object_interface(
        &mut self,
        d: &o::TSInterfaceDeclaration<'_>,
        type_params: Vec<TypeParam>,
    ) -> Option<Item> {
        let mut extends = Vec::new();
        for h in &d.extends {
            match &h.type_name {
                o::TSTypeName::IdentifierReference(r) => {
                    let args = self.type_args(h.type_arguments.as_deref())?;
                    extends.push((self.reference(r.name.as_str(), r.span), args))
                }
                _ => {
                    self.not_implemented("this `extends` clause", h.span);
                    return None;
                }
            }
        }
        let name = self.ident(d.id.name.as_str(), d.id.span);
        let outer = self.this_type.replace(self_type(
            &self.reference(&name.name, name.span.into_oxc()),
            &type_params,
        ));
        let members = self.member_sigs(&d.body.body);
        self.this_type = outer;
        let members = members?;
        Some(Item::Interface(InterfaceDecl {
            name,
            type_params,
            extends,
            members,
            span: self.span(d.span),
        }))
    }

    pub(super) fn enum_decl(
        &mut self,
        d: &o::TSEnumDeclaration<'_>,
        exported: bool,
    ) -> Option<EnumDecl> {
        let mut members = Vec::new();
        let mut ok = true;
        for m in &d.body.members {
            let name = match &m.id {
                o::TSEnumMemberName::Identifier(i) => self.ident(i.name.as_str(), i.span),
                o::TSEnumMemberName::String(s) | o::TSEnumMemberName::ComputedString(s) => {
                    self.ident(s.value.as_str().unwrap_or_default(), s.span)
                }
                o::TSEnumMemberName::ComputedTemplateString(t) => {
                    self.not_implemented("template literal enum member names", t.span);
                    ok = false;
                    continue;
                }
            };
            let init = match &m.initializer {
                Some(e) => match self.expr(e) {
                    Some(e) => Some(e),
                    None => {
                        ok = false;
                        continue;
                    }
                },
                None => None,
            };
            members.push((name, init));
        }
        ok.then(|| EnumDecl {
            name: self.ident(d.id.name.as_str(), d.id.span),
            members,
            exported,
            span: self.span(d.span),
        })
    }

    pub(super) fn type_alias(&mut self, d: &o::TSTypeAliasDeclaration<'_>) -> Option<Item> {
        let type_params = self.type_params(d.type_parameters.as_deref())?;
        // (`type D = { [k: string]: D }`: as an interface is.)
        let ty = match &d.type_annotation {
            o::TSType::TSTypeLiteral(l)
                if matches!(l.members.as_slice(), [o::TSSignature::TSIndexSignature(_)])
                    && type_mentions(&d.type_annotation, &d.id.name) =>
            {
                TypeExpr::Object(self.member_sigs(&l.members)?, self.span(l.span))
            }
            ty => self.type_expr(ty)?,
        };
        Some(Item::TypeAlias {
            name: self.ident(d.id.name.as_str(), d.id.span),
            type_params,
            ty,
            span: self.span(d.span),
        })
    }

    pub(super) fn class(&mut self, c: &o::Class<'_>, exported: bool) -> Option<ClassDecl> {
        self.class_named(c, exported, None)
    }

    /// The name of a class, interface, type alias or enum declared inside a
    /// function or block, as those that refer to it are written, and the
    /// name of the module item it is hoisted to (see `locals`).
    pub(super) fn local_names(&mut self, name: &Ident) -> (Ident, String) {
        let ns = match self.locals.namespace_at(name.span.start) {
            Some(ns) => ns.to_string(),
            None => {
                self.local_count += 1;
                format!("{LOCAL_NS}#{}", self.local_count)
            }
        };
        let reference = Ident {
            name: format!("{ns}.{}", name.name),
            span: name.span,
        };
        let qualified = if self.ns.is_empty() {
            reference.name.clone()
        } else {
            format!("{}.{}", self.ns, reference.name)
        };
        (reference, qualified)
    }

    /// `own` with the type parameters around the local declaration at
    /// `start` that it uses.
    pub(super) fn with_outer_type_params(
        &self,
        mut own: Vec<TypeParam>,
        start: u32,
        span: Span,
    ) -> Vec<TypeParam> {
        for name in self.locals.type_params_of(start) {
            let name = Ident {
                name: name.clone(),
                span,
            };
            own.push(TypeParam {
                default: Some(TypeExpr::Named(name.clone())),
                name,
                constraint: None,
                implicit: true,
            });
        }
        own
    }

    /// Hoists a type (or an enum) declared inside a function or block into
    /// `self.hoisted` and returns the statement in its place.
    pub(super) fn local_type(&mut self, mut item: Item, start: u32) -> StmtKind {
        let name = match &item {
            Item::TypeAlias { name, .. } => name,
            Item::Interface(i) => &i.name,
            Item::Enum(e) => &e.name,
            _ => unreachable!("a type"),
        };
        let (reference, qualified) = self.local_names(&name.clone());
        let ident = Ident {
            name: qualified.clone(),
            span: reference.span,
        };
        match &mut item {
            Item::TypeAlias {
                name, type_params, ..
            }
            | Item::Interface(InterfaceDecl {
                name, type_params, ..
            }) => {
                *type_params =
                    self.with_outer_type_params(std::mem::take(type_params), start, reference.span);
                *name = ident;
            }
            Item::Enum(e) => e.name = ident,
            _ => unreachable!("a type"),
        }
        self.hoisted.push(item);
        StmtKind::LocalType {
            name: reference,
            qualified,
        }
    }

    /// A class declared inside a function or block: hoisted to a module
    /// item. The statements for its static members go to `out` with it.
    pub(super) fn local_class(
        &mut self,
        c: &o::Class<'_>,
        name: Option<Ident>,
        out: &mut Vec<Stmt>,
    ) -> Option<StmtKind> {
        let mut decl = self.class_named(c, false, name)?;
        let (name, qualified) = self.local_names(&decl.name);
        decl.name.name = qualified.clone();
        let start = c.span.start;
        decl.type_params = self.with_outer_type_params(decl.type_params, start, name.span);
        let uses = self.locals.class_uses(start);
        decl.captures = uses.captures.clone();
        decl.reassigned = uses.reassigned;
        if !decl.captures.is_empty() {
            decl.methods.iter_mut().for_each(name_this);
        }
        let extends = decl.extends.as_ref().map(|(base, _)| base.name.clone());
        let object = self.locals.statics_of(start).map(str::to_string);
        let statics = object.map(|object| self.statics_object(&mut decl, &name, start, object));
        // (The variables `typeof x` is of: declared before.)
        let types = decl.type_params.iter().filter(|p| p.implicit);
        let types = types.filter_map(|p| p.name.name.strip_prefix(TYPEOF)?.rsplit_once('#'));
        let types = types.map(|(variable, _)| variable.to_string()).collect();
        self.hoisted.push(Item::Class(decl));
        let class = StmtKind::LocalClass {
            name,
            qualified,
            uses: [uses.captures, uses.decls, types].concat(),
            extends,
            assigns: uses.assigns,
        };
        let Some(statics) = statics else {
            return Some(class);
        };
        let span = self.span(c.span);
        let [declared, holder, made] = statics;
        out.extend([declared, holder, class].map(|kind| Stmt { kind, span }));
        Some(made)
    }

    pub(super) fn class_named(
        &mut self,
        c: &o::Class<'_>,
        exported: bool,
        name: Option<Ident>,
    ) -> Option<ClassDecl> {
        if let Some(d) = c.decorators.first() {
            self.unsupported(
                codes::DECORATOR,
                "decorators are not supported",
                "call a wrapper function explicitly instead",
                d.span,
            );
            return None;
        }
        let type_params = self.type_params(c.type_parameters.as_deref())?;
        let name = match (name, &c.id) {
            (Some(n), _) => n,
            (None, Some(id)) => self.ident(id.name.as_str(), id.span),
            (None, None) => {
                self.not_implemented("anonymous classes", c.span);
                return None;
            }
        };
        // (`extends null`: of no class, and with no instances.)
        let of_null = matches!(
            &c.heritage,
            Some(h) if matches!(h.expression, o::Expression::NullLiteral(_))
        );
        let extends = match &c.heritage {
            Some(_) if of_null => None,
            None => None,
            Some(h) => {
                let args = self.type_args(h.type_arguments.as_deref())?;
                let base = &h.expression;
                let name = match (dotted(base), base) {
                    (Some(name), _) => self.reference(&name, base.span()),
                    // (See `Module::mixed_bases`.)
                    (None, base) if is_class_made_here(base) => {
                        let value = self.expr(base)?;
                        // (`extends (class { ... })`: that class.)
                        if let ExprKind::ClassExpr { qualified, .. } = &value.kind {
                            self.ident(qualified, base.span())
                        } else {
                            let name = format!("#base{}x{}", self.file.0, base.span().start);
                            self.mixed_bases.push(MixedBase {
                                name: name.clone(),
                                call: value,
                            });
                            self.ident(&name, base.span())
                        }
                    }
                    (None, _) => {
                        self.not_implemented("this base class expression", base.span());
                        return None;
                    }
                };
                Some((name, args))
            }
        };
        let mut implements = Vec::new();
        for i in &c.implements {
            let Some(name) = dotted_type(&i.expression) else {
                self.not_implemented("this `implements` clause", i.span);
                return None;
            };
            let args = self.type_args(i.type_arguments.as_deref())?;
            implements.push((self.reference(&name, i.expression.span()), args));
        }
        let mut cb = ClassMembers::default();
        let mut ok = true;
        let ambient = self.is_ambient(c.declare);
        let outer_ambient = std::mem::replace(&mut self.ambient_class, ambient);
        let outer_this = self.this_type.replace(self_type(
            &self.reference(&name.name, name.span.into_oxc()),
            &type_params,
        ));
        let outer_static = std::mem::take(&mut self.static_this);
        // (Those of an object: see `Self::statics_object`.)
        let named_this = self.locals.statics_of(c.span.start).is_none();
        for el in &c.body.body {
            match el {
                o::ClassElement::PropertyDefinition(p) => {
                    self.static_this = p.r#static && named_this;
                    ok &= self.class_property(p, &mut cb);
                    self.static_this = false;
                }
                o::ClassElement::MethodDefinition(m) => {
                    let outer_used = std::mem::take(&mut self.static_this_used);
                    self.static_this = m.r#static && named_this;
                    ok &= self.class_method(m, &name.name, &mut cb);
                    self.static_this = false;
                    if let Some(method) = cb.methods.last_mut().filter(|_| m.r#static) {
                        method.static_this = self.static_this_used;
                    }
                    self.static_this_used |= outer_used;
                }
                o::ClassElement::StaticBlock(b) => {
                    let mut stmts = Vec::new();
                    self.static_this = named_this;
                    for s in &b.body {
                        self.stmt_into(s, &mut stmts);
                    }
                    self.static_this = false;
                    let block = Block {
                        stmts: stmts.into(),
                        span: self.span(b.span),
                    };
                    cb.static_blocks.push((cb.fields.len(), block));
                }
                // `accessor x = v` behaves like a plain field.
                o::ClassElement::AccessorProperty(a) => {
                    ok &= self.class_accessor_property(a, &mut cb);
                }
                o::ClassElement::TSIndexSignature(s) => {
                    ok &= self.class_index(s, &mut cb);
                }
            }
        }
        self.static_this = outer_static;
        self.ambient_class = outer_ambient;
        self.this_type = outer_this;
        if ambient {
            self.ambient_members(&name.name, &mut cb);
        }
        setter_types(&mut cb);
        for sig in std::mem::take(&mut cb.ctor_overloads) {
            self.diags.push(
                Diagnostic::error(
                    codes::TYPE_MISMATCH,
                    "the constructor overload signature has no implementation",
                )
                .with_span(sig.span)
                .with_help("write the constructor with a body right after its overload signatures"),
            );
            ok = false;
        }
        for (mname, _, sig) in std::mem::take(&mut cb.method_overloads) {
            self.diags.push(
                Diagnostic::error(
                    codes::TYPE_MISMATCH,
                    format!("the overload signature of `{mname}` has no implementation"),
                )
                .with_span(sig.span)
                .with_help("write the method with a body right after its overload signatures"),
            );
            ok = false;
        }
        if !ok {
            return None;
        }
        // (`Object.prototype.toString`, which reads the tag. A base may be
        // an error, whose own `toString` it has.)
        let declares = |cb: &ClassMembers, m: &str| {
            let method = |f: &MethodDecl| !f.is_static && f.name.name == m;
            let field = |f: &FieldDecl| !f.is_static && f.name.name == m;
            cb.methods.iter().any(method) || cb.fields.iter().any(field)
        };
        let tag = crate::diagnostics::names::getter("@@toStringTag");
        if extends.is_none()
            && !ambient
            && (declares(&cb, &tag) || declares(&cb, "@@toStringTag"))
            && !declares(&cb, "toString")
        {
            cb.methods.push(tagged_to_string(self.span(c.span)));
        }
        // (Strings and numbers are made of an object by its `toString` and
        // `valueOf`.)
        if !ambient && declares(&cb, "@@toPrimitive") {
            let made: Vec<_> = [("toString", "string"), ("valueOf", "number")]
                .into_iter()
                .filter(|(name, _)| !declares(&cb, name))
                .map(|(name, hint)| primitive(name, hint, self.span(c.span)))
                .collect();
            cb.methods.extend(made);
        }
        if of_null && cb.ctor.is_none() {
            let span = self.span(c.span);
            let expr = |kind| Expr { kind, span };
            let error = ExprKind::New {
                class: Ident {
                    name: "TypeError".into(),
                    span,
                },
                type_args: Vec::new(),
                args: vec![expr(ExprKind::Str(
                    "Super constructor null of anonymous class is not a constructor".into(),
                ))],
            };
            let throw = Stmt {
                kind: StmtKind::Throw(expr(error)),
                span,
            };
            cb.ctor = Some(CtorDecl {
                params: Vec::new(),
                overloads: Vec::new(),
                body: Block {
                    stmts: vec![throw].into(),
                    span,
                },
                access: Access::Public,
                span,
            });
        }
        Some(ClassDecl {
            name,
            type_params,
            extends,
            implements,
            is_abstract: c.r#abstract,
            fields: cb.fields,
            methods: cb.methods,
            index: cb.index,
            ctor: cb.ctor,
            static_blocks: cb.static_blocks,
            exported,
            captures: Vec::new(),
            reassigned: Vec::new(),
            statics: None,
            span: self.span(c.span),
        })
    }

    /// Gives the constructor and methods of an ambient class, declared by
    /// signatures only, throwing bodies (overloaded ones an implementation
    /// `(...args: unknown[]): never`).
    fn ambient_members(&mut self, class: &str, cb: &mut ClassMembers) {
        let ctor_sigs = std::mem::take(&mut cb.ctor_overloads);
        if let (None, Some(first)) = (&cb.ctor, ctor_sigs.first()) {
            let span = first.span;
            let body = self.ambient_body(&format!("new {class}"), span);
            let (params, overloads) = if ctor_sigs.len() == 1 {
                (
                    ctor_sigs.into_iter().next().expect("one").params,
                    Vec::new(),
                )
            } else {
                (Self::ambient_overload_impl(span).0, ctor_sigs)
            };
            cb.ctor = Some(CtorDecl {
                params: params
                    .into_iter()
                    .map(|param| CtorParam {
                        param,
                        property: None,
                    })
                    .collect(),
                overloads,
                body,
                access: Access::Public,
                span,
            });
        }
        let mut groups: Vec<(String, bool, Vec<OverloadSig>)> = Vec::new();
        for (name, is_static, sig) in std::mem::take(&mut cb.method_overloads) {
            match groups.iter_mut().find(|g| g.0 == name && g.1 == is_static) {
                Some(g) => g.2.push(sig),
                None => groups.push((name, is_static, vec![sig])),
            }
        }
        for (name, is_static, mut sigs) in groups {
            let span = sigs[0].span;
            let shown = name.replace('#', " ");
            let body = self.ambient_body(&format!("{class}.{shown}"), span);
            let (type_params, params, ret, overloads) = if sigs.len() == 1 {
                let s = sigs.pop().expect("one signature");
                (s.type_params, s.params, s.ret, Vec::new())
            } else {
                let (params, ret) = Self::ambient_overload_impl(span);
                (Vec::new(), params, ret, sigs)
            };
            cb.methods.push(MethodDecl {
                static_this: false,
                name: Ident { name, span },
                type_params,
                params,
                ret: Some(ret),
                overloads,
                body: Some(body),
                is_static,
                access: Access::Public,
                generator: false,
                is_async: false,
                span,
                decorators: Vec::new(),
            });
        }
    }

    /// Lowers a property definition of a class body into `cb`.
    /// Returns false after reporting an error.
    fn class_property(&mut self, p: &o::PropertyDefinition<'_>, cb: &mut ClassMembers) -> bool {
        if let Some(d) = p.decorators.first() {
            self.unsupported(
                codes::DECORATOR,
                "decorators are not supported",
                "call a wrapper function explicitly instead",
                d.span,
            );
            return false;
        }
        if p.r#type == o::PropertyDefinitionType::TSAbstractPropertyDefinition {
            let Some(name) = self.property_key(&p.key) else {
                return false;
            };
            let ty = p
                .type_annotation
                .as_ref()
                .and_then(|t| self.type_expr(&t.type_annotation));
            let span = self.span(p.span);
            let acc = access(p.accessibility);
            // Desugar `abstract [readonly] x: T` into abstract
            // `get#x(): T` (and `set#x(v: T): void` if mutable).
            cb.methods.push(MethodDecl {
                static_this: false,
                name: Ident {
                    name: getter(&name.name),
                    span: name.span,
                },
                type_params: Vec::new(),
                params: Vec::new(),
                ret: ty.clone(),
                overloads: Vec::new(),
                body: None,
                is_static: p.r#static,
                access: acc,
                generator: false,
                is_async: false,
                span,
                decorators: Vec::new(),
            });
            if !p.readonly {
                cb.methods.push(MethodDecl {
                    static_this: false,
                    name: Ident {
                        name: setter(&name.name),
                        span: name.span,
                    },
                    type_params: Vec::new(),
                    params: vec![Param {
                        name: Ident {
                            name: "#v".into(),
                            span: name.span,
                        },
                        ty,
                        optional: false,
                        default: None,
                        rest: false,
                        pattern: None,
                        span,
                    }],
                    ret: Some(TypeExpr::Named(Ident {
                        name: "void".into(),
                        span,
                    })),
                    overloads: Vec::new(),
                    body: None,
                    is_static: p.r#static,
                    access: acc,
                    generator: false,
                    is_async: false,
                    span,
                    decorators: Vec::new(),
                });
            }
            return true;
        }
        if p.declare && p.value.is_some() {
            self.not_implemented("declared fields with an initializer", p.span);
            return false;
        }
        // `#private;` in a declaration file only says the class has private
        // fields (tsc emits it): nothing to declare.
        if self.ambient_class
            && p.type_annotation.is_none()
            && matches!(&p.key, o::PropertyKey::PrivateIdentifier(id) if id.name == "private")
        {
            return true;
        }
        let definite = p.definite || p.declare || self.ambient_class;
        let Some(name) = self.property_key(&p.key) else {
            return false;
        };
        let ty = p
            .type_annotation
            .as_ref()
            .and_then(|t| self.type_expr(&t.type_annotation));
        // A static field of a declared class: a static getter (and setter)
        // that the host provides (it throws otherwise), as a static field
        // would need a value when the class is initialized.
        if self.ambient_class && p.r#static && p.value.is_none() {
            let span = self.span(p.span);
            let acc = access(p.accessibility);
            let getter = getter(&name.name);
            cb.methods.push(MethodDecl {
                static_this: false,
                name: Ident {
                    name: getter.clone(),
                    span: name.span,
                },
                type_params: Vec::new(),
                params: Vec::new(),
                ret: ty.clone(),
                overloads: Vec::new(),
                body: Some(self.ambient_body(&name.name, span)),
                is_static: true,
                access: acc,
                generator: false,
                is_async: false,
                span,
                decorators: Vec::new(),
            });
            if !p.readonly {
                cb.methods.push(MethodDecl {
                    static_this: false,
                    name: Ident {
                        name: setter(&name.name),
                        span: name.span,
                    },
                    type_params: Vec::new(),
                    params: vec![Param {
                        name: Ident {
                            name: "#v".into(),
                            span: name.span,
                        },
                        ty,
                        optional: false,
                        default: None,
                        rest: false,
                        pattern: None,
                        span,
                    }],
                    ret: Some(TypeExpr::Named(Ident {
                        name: "void".into(),
                        span,
                    })),
                    overloads: Vec::new(),
                    body: Some(self.ambient_body(&name.name, span)),
                    is_static: true,
                    access: acc,
                    generator: false,
                    is_async: false,
                    span,
                    decorators: Vec::new(),
                });
            }
            return true;
        }
        let init = match &p.value {
            Some(v) => match self.expr(v) {
                Some(e) => Some(e),
                None => {
                    return false;
                }
            },
            None => None,
        };
        cb.fields.push(FieldDecl {
            declared: p.declare,
            name,
            ty,
            init,
            is_static: p.r#static,
            readonly: p.readonly,
            optional: p.optional,
            definite,
            access: access(p.accessibility),
            span: self.span(p.span),
        });
        true
    }

    /// `[key: string]: T`, also `static`.
    fn class_index(&mut self, s: &o::TSIndexSignature<'_>, cb: &mut ClassMembers) -> bool {
        let Some(ty) = self.type_expr(&s.type_annotation.type_annotation) else {
            return false;
        };
        if !s.r#static {
            cb.index = Some(ty);
            return true;
        }
        let span = self.span(s.span);
        if cb.fields.iter().all(|f| f.name.name != STATIC_INDEX) {
            let string = TypeExpr::Named(self.ident("string", s.span));
            cb.fields.push(FieldDecl {
                declared: false,
                name: Ident {
                    name: STATIC_INDEX.into(),
                    span,
                },
                ty: Some(TypeExpr::Generic {
                    name: Ident::prelude("Record", span),
                    args: vec![string, ty],
                    span,
                }),
                init: Some(Expr {
                    kind: ExprKind::Object(Vec::new()),
                    span,
                }),
                is_static: true,
                readonly: false,
                optional: false,
                definite: false,
                access: Access::Public,
                span,
            });
        }
        true
    }

    /// Lowers a method, accessor or constructor definition of a class body into
    /// `cb`. Returns false after reporting an error.
    fn class_method(
        &mut self,
        m: &o::MethodDefinition<'_>,
        class: &str,
        cb: &mut ClassMembers,
    ) -> bool {
        let mut ok = true;
        // Decorators of plain methods are kept for the checker
        // (the prelude's `@operator`); others are not supported.
        if let Some(d) = m.decorators.first() {
            if m.kind != o::MethodDefinitionKind::Method {
                self.unsupported(
                    codes::DECORATOR,
                    "decorators are not supported",
                    "call a wrapper function explicitly instead",
                    d.span,
                );
                return false;
            }
        }
        let mut decorators = Vec::new();
        for d in &m.decorators {
            match self.expr(&d.expression) {
                Some(e) => decorators.push(e),
                None => ok = false,
            }
        }
        let f = &m.value;
        match m.kind {
            o::MethodDefinitionKind::Constructor => {
                // (`new.target` in default values too.)
                self.in_ctor = Some(class.to_owned());
                let params = self.params_with_properties(&f.params, true);
                self.in_ctor = None;
                let Some(params) = params else {
                    return false;
                };
                let Some(body) = &f.body else {
                    if let Some(p) = params.iter().find(|p| p.param.default.is_some()) {
                        self.not_implemented(
                            "default parameters in overload signatures",
                            p.param.span.into_oxc(),
                        );
                        return false;
                    }
                    let plain_params: Vec<Param> = params.into_iter().map(|p| p.param).collect();
                    let span = self.span(m.span);
                    cb.ctor_overloads.push(OverloadSig {
                        type_params: Vec::new(),
                        params: plain_params,
                        ret: TypeExpr::Named(Ident {
                            name: "void".into(),
                            span,
                        }),
                        span,
                    });
                    return ok;
                };
                let overloads = std::mem::take(&mut cb.ctor_overloads);
                self.ctor_body = Some(class.to_owned());
                let body = self.function_body(body);
                cb.ctor = Some(CtorDecl {
                    params,
                    overloads,
                    body,
                    access: access(m.accessibility),
                    span: self.span(m.span),
                });
            }
            kind => {
                let Some(mut name) = self.property_key(&m.key) else {
                    return false;
                };
                // Accessors are methods named `get#x` / `set#x`.
                match kind {
                    o::MethodDefinitionKind::Get => name.name = getter(&name.name),
                    o::MethodDefinitionKind::Set => name.name = setter(&name.name),
                    _ => {}
                }
                let Some(params) = self.params(&f.params) else {
                    return false;
                };
                let ret = f
                    .return_type
                    .as_ref()
                    .and_then(|t| self.ret_type(&params, &t.type_annotation));
                let Some(ret) = self.resumable_ret(ret, f.generator, f.r#async, m.span) else {
                    return false;
                };
                let Some(type_params) = self.type_params(f.type_parameters.as_deref()) else {
                    return false;
                };
                let is_abstract = m.r#type == o::MethodDefinitionType::TSAbstractMethodDefinition;
                if f.body.is_none() && !is_abstract {
                    // Method overload signature (or, in an ambient class,
                    // any member signature: see `ambient_members`).
                    let ambient = self.ambient_class;
                    let ret = match ret {
                        None if ambient && kind == o::MethodDefinitionKind::Set => {
                            Some(TypeExpr::Named(Ident {
                                name: "void".into(),
                                span: self.span(m.span),
                            }))
                        }
                        ret => ret,
                    };
                    if !ambient
                        && (kind != o::MethodDefinitionKind::Method || f.r#async || f.generator)
                    {
                        self.not_implemented(
                            "accessor, `async` or generator overload signatures",
                            m.span,
                        );
                        return false;
                    }
                    // (`m?(): T`, with no body: a property that may be set.)
                    if m.optional && !ambient {
                        let ret = ret.unwrap_or_else(|| named("any", name.span));
                        let ty = match type_params.is_empty() {
                            false => Some(self.generic_function(type_params, params, ret, m.span)),
                            true => self.function_type_of(params, ret, m.span, "method"),
                        };
                        let Some(ty) = ty else {
                            return false;
                        };
                        cb.fields.push(FieldDecl {
                            declared: true,
                            name,
                            ty: Some(ty),
                            init: None,
                            is_static: m.r#static,
                            readonly: false,
                            optional: true,
                            definite: false,
                            access: access(m.accessibility),
                            span: self.span(m.span),
                        });
                        return ok;
                    }
                    if let Some(p) = params.iter().find(|p| p.default.is_some()) {
                        self.not_implemented(
                            "default parameters in overload signatures",
                            p.span.into_oxc(),
                        );
                        return false;
                    }
                    let Some(ret) = ret else {
                        self.unsupported(
                            codes::IMPLICIT_ANY,
                            "an overload signature needs a return type",
                            "write the return type, e.g. `: void`",
                            m.span,
                        );
                        return false;
                    };
                    cb.method_overloads.push((
                        name.name,
                        m.r#static,
                        OverloadSig {
                            type_params,
                            params,
                            ret,
                            span: self.span(m.span),
                        },
                    ));
                    return ok;
                }
                let overloads: Vec<OverloadSig> = {
                    let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut cb.method_overloads)
                        .into_iter()
                        .partition(|(n, st, _)| *n == name.name && *st == m.r#static);
                    cb.method_overloads = rest;
                    mine.into_iter().map(|(_, _, s)| s).collect()
                };
                let body = match (&f.body, is_abstract) {
                    (Some(b), false) => Some(self.body_with_this(b, false)),
                    (None, true) => None,
                    _ => {
                        self.not_implemented("abstract method with body", m.span);
                        return false;
                    }
                };
                let another = cb.methods.iter_mut().find(|m| {
                    body.is_none() && m.body.is_none() && !m.is_static && m.name.name == name.name
                });
                if let Some(first) = another {
                    let ret = ret.unwrap_or_else(|| named("any", name.span));
                    let sig = OverloadSig {
                        type_params,
                        params,
                        ret,
                        span: self.span(m.span),
                    };
                    add_abstract_overload(first, sig);
                    return ok;
                }
                cb.methods.push(MethodDecl {
                    name,
                    type_params,
                    params,
                    ret,
                    overloads,
                    body,
                    is_static: m.r#static,
                    access: access(m.accessibility),
                    generator: f.generator,
                    is_async: f.r#async,
                    static_this: false,
                    decorators,
                    span: self.span(m.span),
                });
            }
        }
        ok
    }

    /// Lowers an `accessor` property of a class body into `cb` (as a plain
    /// field). Returns false after reporting an error.
    fn class_accessor_property(
        &mut self,
        a: &o::AccessorProperty<'_>,
        cb: &mut ClassMembers,
    ) -> bool {
        if let Some(d) = a.decorators.first() {
            self.unsupported(
                codes::DECORATOR,
                "decorators are not supported",
                "call a wrapper function explicitly instead",
                d.span,
            );
            return false;
        }
        if a.r#type == o::AccessorPropertyType::TSAbstractAccessorProperty {
            let Some(name) = self.property_key(&a.key) else {
                return false;
            };
            let ty = a
                .type_annotation
                .as_ref()
                .and_then(|t| self.type_expr(&t.type_annotation));
            let span = self.span(a.span);
            let acc = access(a.accessibility);
            cb.methods.push(MethodDecl {
                static_this: false,
                name: Ident {
                    name: getter(&name.name),
                    span: name.span,
                },
                type_params: Vec::new(),
                params: Vec::new(),
                ret: ty.clone(),
                overloads: Vec::new(),
                body: None,
                is_static: a.r#static,
                access: acc,
                generator: false,
                is_async: false,
                span,
                decorators: Vec::new(),
            });
            cb.methods.push(MethodDecl {
                static_this: false,
                name: Ident {
                    name: setter(&name.name),
                    span: name.span,
                },
                type_params: Vec::new(),
                params: vec![Param {
                    name: Ident {
                        name: "#v".into(),
                        span: name.span,
                    },
                    ty,
                    optional: false,
                    default: None,
                    rest: false,
                    pattern: None,
                    span,
                }],
                ret: Some(TypeExpr::Named(Ident {
                    name: "void".into(),
                    span,
                })),
                overloads: Vec::new(),
                body: None,
                is_static: a.r#static,
                access: acc,
                generator: false,
                is_async: false,
                span,
                decorators: Vec::new(),
            });
            return true;
        }
        let Some(name) = self.property_key(&a.key) else {
            return false;
        };
        let ty = a
            .type_annotation
            .as_ref()
            .and_then(|t| self.type_expr(&t.type_annotation));
        let init = match &a.value {
            Some(v) => match self.expr(v) {
                Some(e) => Some(e),
                None => {
                    return false;
                }
            },
            None => None,
        };
        cb.fields.push(FieldDecl {
            declared: false,
            name,
            ty,
            init,
            is_static: a.r#static,
            readonly: false,
            optional: false,
            definite: a.definite,
            access: access(a.accessibility),
            span: self.span(a.span),
        });
        true
    }

    /// The value of a class expression with static members: that of a function
    /// that declares it.
    fn class_with_statics(
        &mut self,
        mut stmts: Vec<Stmt>,
        made: StmtKind,
        span: oxc_span::Span,
    ) -> ExprKind {
        let span = self.span(span);
        let class = stmts.iter().rev().find_map(|s| match &s.kind {
            StmtKind::LocalClass { name, .. } => Some(name.clone()),
            _ => None,
        });
        let value = Expr {
            kind: ExprKind::Ident(class.expect("the class")),
            span,
        };
        let kinds = [made, StmtKind::Return(Some(value))];
        stmts.extend(kinds.map(|kind| Stmt { kind, span }));
        let stmts = stmts.into();
        run(Block { stmts, span }, None).kind
    }

    /// Lowers a class expression (hoisted as a local class).
    pub(super) fn lower_class_expr(&mut self, c: &o::Class<'_>) -> Option<ExprKind> {
        self.local_count += 1;
        let synth_name = match &c.id {
            Some(id) => self.ident(id.name.as_str(), id.span),
            None => match self.class_name.take() {
                Some(name) => self.ident(&name, c.span),
                None => self.ident(&format!("#class{}", self.local_count), c.span),
            },
        };
        let mut before = Vec::new();
        let class = self.local_class(c, Some(synth_name), &mut before)?;
        let StmtKind::LocalClass {
            qualified,
            uses,
            assigns,
            ..
        } = class
        else {
            return Some(self.class_with_statics(before, class, c.span));
        };
        Some(ExprKind::ClassExpr {
            qualified,
            uses,
            assigns,
        })
    }
}

/// `(() => { ...block })()`
pub(super) fn run(block: Block, ret: Option<TypeExpr>) -> Expr {
    let span = block.span;
    let expr = |kind| Expr { kind, span };
    let lambda = Lambda {
        name: None,
        inferred_name: None,
        params: Vec::new(),
        ret,
        body: LambdaBody::Block(block),
        is_arrow: true,
        is_async: false,
        is_generator: false,
        span,
    };
    expr(ExprKind::Call {
        optional: false,
        callee: Box::new(expr(ExprKind::Lambda(Box::new(lambda)))),
        type_args: Vec::new(),
        args: Vec::new(),
    })
}

/// The type written `name`.
pub(super) fn named(name: &str, span: Span) -> TypeExpr {
    TypeExpr::Named(Ident {
        name: name.to_string(),
        span,
    })
}

/// Adds signature `sig` to abstract method `m`, which then takes `any`
/// values for them all.
fn add_abstract_overload(m: &mut MethodDecl, sig: OverloadSig) {
    let span = m.name.span;
    if m.overloads.is_empty() {
        m.overloads.push(OverloadSig {
            type_params: std::mem::take(&mut m.type_params),
            params: std::mem::take(&mut m.params),
            ret: m.ret.take().unwrap_or_else(|| named("any", span)),
            span,
        });
    }
    m.overloads.push(sig);
    let sigs = &m.overloads;
    let rest = sigs.iter().any(|s| s.params.last().is_some_and(|p| p.rest));
    let fixed = |s: &OverloadSig| s.params.iter().filter(|p| !p.rest).count();
    let fixed: Vec<usize> = sigs.iter().map(fixed).collect();
    let most = fixed.iter().copied().max().unwrap_or(0);
    let count = if rest {
        fixed.iter().copied().min().unwrap_or(0)
    } else {
        most
    };
    let param = |i: usize, rest: bool| {
        let any = named("any", span);
        Param {
            name: Ident {
                name: format!("#{i}"),
                span,
            },
            ty: Some(match rest {
                true => TypeExpr::Array(Box::new(any), span),
                false => any,
            }),
            optional: !rest
                && sigs
                    .iter()
                    .any(|s| s.params.get(i).is_none_or(|p| p.optional)),
            default: None,
            rest,
            pattern: None,
            span,
        }
    };
    let mut params: Vec<Param> = (0..count).map(|i| param(i, false)).collect();
    if rest {
        params.push(param(count, true));
    }
    m.params = params;
    let void = |s: &OverloadSig| matches!(&s.ret, TypeExpr::Named(n) if n.name == "void");
    m.ret = Some(named(
        if sigs.iter().all(void) { "void" } else { "any" },
        span,
    ));
}

/// `toString` or `valueOf` of a class with `[Symbol.toPrimitive]`: what that
/// gives for `hint`.
fn primitive(name: &str, hint: &str, span: Span) -> MethodDecl {
    let expr = |kind| Expr { kind, span };
    let ident = |name: &str| Ident {
        name: name.to_string(),
        span,
    };
    let method = expr(ExprKind::Member {
        object: Box::new(expr(ExprKind::This)),
        property: ident("@@toPrimitive"),
        optional: false,
    });
    let value = expr(ExprKind::Call {
        callee: Box::new(method),
        type_args: Vec::new(),
        args: vec![expr(ExprKind::Str(hint.into()))],
        optional: false,
    });
    let convert = if hint == "string" { "String" } else { "Number" };
    let value = expr(ExprKind::Call {
        callee: Box::new(expr(ExprKind::Ident(ident(convert)))),
        type_args: Vec::new(),
        args: vec![value],
        optional: false,
    });
    returning(name, hint, value, span)
}

/// `toString()` of a class with a `[Symbol.toStringTag]` and none of its own:
/// `` `[object ${this[Symbol.toStringTag]}]` ``.
fn tagged_to_string(span: Span) -> MethodDecl {
    let expr = |kind| Expr { kind, span };
    let ident = |name: &str| Ident {
        name: name.to_string(),
        span,
    };
    let tag = expr(ExprKind::Member {
        object: Box::new(expr(ExprKind::This)),
        property: ident("@@toStringTag"),
        optional: false,
    });
    let text = expr(ExprKind::Template {
        quasis: vec!["[object ".into(), "]".into()],
        exprs: vec![tag],
    });
    returning("toString", "string", text, span)
}

/// The method `name(): ret { return value; }`.
fn returning(name: &str, ret: &str, value: Expr, span: Span) -> MethodDecl {
    let ident = |name: &str| Ident {
        name: name.to_string(),
        span,
    };
    MethodDecl {
        static_this: false,
        name: ident(name),
        type_params: Vec::new(),
        params: Vec::new(),
        ret: Some(TypeExpr::Named(ident(ret))),
        overloads: Vec::new(),
        body: Some(Block {
            stmts: vec![Stmt {
                kind: StmtKind::Return(Some(value)),
                span,
            }]
            .into(),
            span,
        }),
        is_static: false,
        access: Access::Public,
        generator: false,
        is_async: false,
        decorators: Vec::new(),
        span,
    }
}

/// Gives method `m` of a class with captures, when functions in it have
/// their own `this`, the constant [`CLASS_THIS`].
pub(super) fn name_this(m: &mut MethodDecl) {
    struct Functions(bool);
    impl VisitMut for Functions {
        fn visit_stmt(&mut self, s: &mut Stmt) {
            self.0 |= matches!(s.kind, StmtKind::Function(_));
            walk_stmt(self, s);
        }
        fn visit_lambda(&mut self, l: &mut Lambda) {
            self.0 |= !l.is_arrow;
            walk_lambda(self, l);
        }
    }
    let Some(body) = m.body.as_mut().filter(|_| !m.is_static) else {
        return;
    };
    let mut found = Functions(false);
    found.visit_block(body);
    if found.0 {
        let span = body.span;
        let this = Stmt {
            kind: StmtKind::Let {
                kind: LetKind::Const,
                name: Ident {
                    name: CLASS_THIS.into(),
                    span,
                },
                ty: None,
                init: Some(Expr {
                    kind: ExprKind::This,
                    span,
                }),
            },
            span,
        };
        let rest = body.stmts.iter().cloned();
        body.stmts = std::iter::once(this).chain(rest).collect::<Vec<_>>().into();
    }
}

/// Gives the setters whose parameter has no type that of the getter of the
/// same name: the one written, or that of the field it returns.
fn setter_types(cb: &mut ClassMembers) {
    let mut found = Vec::new();
    for (i, m) in cb.methods.iter().enumerate() {
        let [p] = m.params.as_slice() else { continue };
        if p.ty.is_some() || p.default.is_some() {
            continue;
        }
        let of =
            |g: &&MethodDecl| g.is_static == m.is_static && setter_of(&g.name.name) == m.name.name;
        if let Some(ty) = cb
            .methods
            .iter()
            .find(of)
            .and_then(|g| getter_type(g, &cb.fields))
        {
            found.push((i, ty));
        }
    }
    for (i, ty) in found {
        cb.methods[i].params[0].ty = Some(ty);
    }
}

/// The name of the setter that goes with getter `name`; empty for another
/// method.
fn setter_of(name: &str) -> String {
    let of = name.strip_prefix(getter("").as_str());
    of.map(setter).unwrap_or_default()
}

/// The type getter `g` gives, as far as can be read from it.
fn getter_type(g: &MethodDecl, fields: &[FieldDecl]) -> Option<TypeExpr> {
    if g.ret.is_some() {
        return g.ret.clone();
    }
    let [Stmt {
        kind: StmtKind::Return(Some(value)),
        ..
    }] = &g.body.as_ref()?.stmts[..]
    else {
        return None;
    };
    let ExprKind::Member {
        object, property, ..
    } = &value.kind
    else {
        return None;
    };
    if !matches!(object.kind, ExprKind::This) {
        return None;
    }
    let field = fields.iter().find(|f| f.name.name == property.name)?;
    if field.ty.is_some() {
        return (!field.optional).then(|| field.ty.clone())?;
    }
    let name = match field.init.as_ref()?.kind {
        ExprKind::Number { .. } => "number",
        ExprKind::Str(_) => "string",
        ExprKind::Bool(_) => "boolean",
        _ => return None,
    };
    Some(TypeExpr::Named(Ident {
        name: name.into(),
        span: property.span,
    }))
}

/// Whether base class `e` is a class made where it is extended: what a
/// function returns, or a class expression.
fn is_class_made_here(e: &o::Expression<'_>) -> bool {
    match e {
        o::Expression::ParenthesizedExpression(p) => is_class_made_here(&p.expression),
        o::Expression::CallExpression(_) | o::Expression::ClassExpression(_) => true,
        _ => false,
    }
}
