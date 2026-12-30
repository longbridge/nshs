//! Types.

use std::collections::{HashMap, HashSet};

use oxc_ast::ast as o;
use oxc_span::GetSpan;

use super::{names::dotted_type, IntoOxcSpan, Lowerer};
use crate::{
    diagnostics::{codes, Diagnostic},
    syntax::ast::*,
};

/// The members of interface item `k` and of its bases declared in `items`
/// (non-generic references only), the interface's own first.
pub(super) fn collect_iface_sigs(
    items: &[Item],
    ifaces: &HashMap<String, usize>,
    k: usize,
    seen: &mut HashSet<usize>,
    out: &mut Vec<MemberSig>,
) {
    if !seen.insert(k) {
        return;
    }
    let Item::Interface(i) = &items[k] else {
        return;
    };
    out.extend(i.members.iter().cloned());
    let prefix = i.name.name.rsplit_once('.').map(|(p, _)| p);
    for (base, args) in &i.extends {
        if !args.is_empty() {
            continue;
        }
        let qualified = prefix.map(|p| format!("{p}.{}", base.name));
        let found = qualified
            .and_then(|q| ifaces.get(&q))
            .or_else(|| ifaces.get(&base.name));
        if let Some(&b) = found {
            collect_iface_sigs(items, ifaces, b, seen, out);
        }
    }
}

impl Lowerer {
    pub(super) fn member_sigs(&mut self, sigs: &[o::TSSignature<'_>]) -> Option<Vec<MemberSig>> {
        let mut out = Vec::new();
        for sig in sigs {
            match sig {
                o::TSSignature::TSPropertySignature(p) => {
                    let name = self.property_key(&p.key)?;
                    let Some(t) = &p.type_annotation else {
                        self.unsupported(
                            codes::IMPLICIT_ANY,
                            "a property needs a type annotation",
                            "implicit `any` is not supported; write the type",
                            p.span,
                        );
                        return None;
                    };
                    let mut ty = self.type_expr(&t.type_annotation)?;
                    // `f: <T>(x: T) => T` inside an interface or object type is
                    // lowered to a generic method signature so monomorphized
                    // interface dispatch handles it natively.
                    if let (false, Some(method)) = (p.optional, generic_call(&mut ty)) {
                        if let MemberSig::Method { name: of, .. } = method {
                            *of = name;
                        }
                        out.push(method.clone());
                        continue;
                    }
                    out.push(MemberSig::Property {
                        name,
                        ty,
                        readonly: p.readonly,
                        optional: p.optional,
                    });
                }
                // `get x(): T` / `set x(v: T)` describe a property; it is
                // read-only unless there is a setter.
                o::TSSignature::TSMethodSignature(m)
                    if m.kind != o::TSMethodSignatureKind::Method =>
                {
                    let name = self.property_key(&m.key)?;
                    let getter = m.kind == o::TSMethodSignatureKind::Get;
                    let ty = if getter {
                        m.return_type.as_ref().map(|t| &t.type_annotation)
                    } else {
                        m.params
                            .items
                            .first()
                            .and_then(|p| p.type_annotation.as_ref())
                            .map(|t| &t.type_annotation)
                    };
                    let Some(ty) = ty else {
                        self.unsupported(
                            codes::IMPLICIT_ANY,
                            "an accessor signature needs a type annotation",
                            "implicit `any` is not supported; write the type",
                            m.span,
                        );
                        return None;
                    };
                    let ty = self.type_expr(ty)?;
                    let existing = out.iter_mut().find_map(|s| match s {
                        MemberSig::Property {
                            name: n, readonly, ..
                        } if n.name == name.name => Some(readonly),
                        _ => None,
                    });
                    match existing {
                        Some(readonly) => {
                            if !getter {
                                *readonly = false;
                            }
                        }
                        None => out.push(MemberSig::Property {
                            name,
                            ty,
                            readonly: getter,
                            optional: false,
                        }),
                    }
                }
                o::TSSignature::TSMethodSignature(m) => {
                    let name = self.property_key(&m.key)?;
                    let params = self.params(&m.params)?;
                    let Some(ret) = &m.return_type else {
                        self.unsupported(
                            codes::IMPLICIT_ANY,
                            "a method signature needs a return type",
                            "write the return type, e.g. `: void`",
                            m.span,
                        );
                        return None;
                    };
                    let ret = self.ret_type(&params, &ret.type_annotation)?;
                    let type_params = self.type_params(m.type_parameters.as_deref())?;
                    if m.optional && !type_params.is_empty() {
                        let ty = self.generic_function(type_params, params, ret, m.span);
                        out.push(MemberSig::Property {
                            name,
                            ty,
                            readonly: false,
                            optional: true,
                        });
                        continue;
                    }
                    if m.optional {
                        // `f?(x?: T, ...r: U[]): R`: an optional
                        // property of type `(x?: T, ...r: U[]) => R`
                        // (optional parameters as in function types).
                        let rest = params.last().is_some_and(|p| p.rest);
                        let required = crate::syntax::ast::required_params(&params);
                        let mut types = Vec::new();
                        for p in params {
                            let Some(t) = p.ty else {
                                self.unsupported(
                                    codes::IMPLICIT_ANY,
                                    "a parameter of a method signature needs a type annotation",
                                    "write the type",
                                    p.span.into_oxc(),
                                );
                                return None;
                            };
                            if p.optional || p.default.is_some() {
                                let span = t.span();
                                let undefined = TypeExpr::Named(Ident {
                                    name: "undefined".into(),
                                    span,
                                });
                                types.push(TypeExpr::Union(vec![t, undefined], span));
                            } else {
                                types.push(t);
                            }
                        }
                        out.push(MemberSig::Property {
                            name,
                            ty: TypeExpr::Func {
                                params: types,
                                required,
                                rest,
                                ret: Box::new(ret),
                                span: self.span(m.span),
                            },
                            readonly: false,
                            optional: true,
                        });
                        continue;
                    }
                    out.push(MemberSig::Method {
                        name,
                        type_params,
                        params,
                        ret,
                    });
                }
                o::TSSignature::TSConstructSignatureDeclaration(c) => {
                    let params = self.params(&c.params)?;
                    if let Some(type_params) = &c.type_parameters {
                        let Some(ret) = &c.return_type else {
                            self.unsupported(
                                codes::IMPLICIT_ANY,
                                "a construct signature needs a return type",
                                "write the return type, e.g. `: MyClass`",
                                c.span,
                            );
                            return None;
                        };
                        let ret = &ret.type_annotation;
                        out.push(self.generic_ctor(type_params, params, ret, c.span)?);
                        continue;
                    }
                    let Some(ret) = &c.return_type else {
                        self.unsupported(
                            codes::IMPLICIT_ANY,
                            "a construct signature needs a return type",
                            "write the return type, e.g. `: MyClass`",
                            c.span,
                        );
                        return None;
                    };
                    let ret = self.ret_type(&params, &ret.type_annotation)?;
                    out.push(MemberSig::Ctor {
                        params,
                        ret,
                        span: self.span(c.span),
                    });
                }
                // (Of a string and a number or symbol index signature, the
                // string one covers all.)
                o::TSSignature::TSIndexSignature(sig) => {
                    let of_strings = !matches!(
                        sig.parameter.type_annotation.type_annotation,
                        o::TSType::TSNumberKeyword(_) | o::TSType::TSSymbolKeyword(_)
                    );
                    let ty = self.type_expr(&sig.type_annotation.type_annotation)?;
                    let is_index = |m: &MemberSig| matches!(m, MemberSig::Index(_));
                    match out.iter().position(is_index) {
                        Some(i) if of_strings => out[i] = MemberSig::Index(ty),
                        Some(_) => {}
                        None => out.push(MemberSig::Index(ty)),
                    }
                }
                o::TSSignature::TSCallSignatureDeclaration(c) => {
                    // With other members: a function with properties, whose
                    // function is the hidden property `#call`.
                    let known = out.iter_mut().find_map(|m| match m {
                        MemberSig::Property { name, ty, .. } if name.name == CALL_MEMBER => {
                            Some(ty)
                        }
                        _ => None,
                    });
                    if let Some(first) = known {
                        let next = self.call_signature(c)?;
                        match first {
                            TypeExpr::Generic { name, args, .. } if name.name == OVERLOADS_TYPE => {
                                args.push(next);
                            }
                            _ => {
                                *first = TypeExpr::Generic {
                                    name: self.ident(OVERLOADS_TYPE, c.span),
                                    args: vec![first.clone(), next],
                                    span: self.span(c.span),
                                };
                            }
                        }
                        continue;
                    }
                    let mut ty = self.call_signature(c)?;
                    if let Some(method) = generic_call(&mut ty) {
                        out.push(method.clone());
                        continue;
                    }
                    out.push(MemberSig::Property {
                        name: self.ident(CALL_MEMBER, c.span),
                        ty,
                        readonly: true,
                        optional: false,
                    });
                }
            }
        }
        Some(out)
    }

    pub(super) fn type_expr(&mut self, t: &o::TSType<'_>) -> Option<TypeExpr> {
        let keyword = |name: &str, s: oxc_span::Span| Some(TypeExpr::Named(self.ident(name, s)));
        match t {
            o::TSType::TSNumberKeyword(k) => keyword("number", k.span),
            o::TSType::TSBooleanKeyword(k) => keyword("boolean", k.span),
            o::TSType::TSStringKeyword(k) => keyword("string", k.span),
            o::TSType::TSVoidKeyword(k) => keyword("void", k.span),
            o::TSType::TSNeverKeyword(k) => keyword("never", k.span),
            o::TSType::TSNullKeyword(k) => keyword("null", k.span),
            o::TSType::TSAnyKeyword(k) => keyword("any", k.span),
            o::TSType::TSUnknownKeyword(k) => keyword("unknown", k.span),
            o::TSType::TSObjectKeyword(k) => keyword("object", k.span),
            o::TSType::TSBigIntKeyword(k) => keyword("bigint", k.span),
            o::TSType::TSSymbolKeyword(k) => keyword("symbol", k.span),
            o::TSType::TSUndefinedKeyword(k) => keyword("undefined", k.span),
            o::TSType::TSArrayType(a) => {
                let elem = self.type_expr(&a.element_type)?;
                Some(TypeExpr::Array(Box::new(elem), self.span(a.span)))
            }
            o::TSType::TSTypeReference(r) => self.type_reference(r),
            o::TSType::TSParenthesizedType(p) => self.type_expr(&p.type_annotation),
            o::TSType::TSLiteralType(l) => self.literal_type(l),
            // Template literal types preserve quasis & interpolated types so
            // mapped-type key remapping / `Pick` / `Omit` can compute literal
            // keys.
            o::TSType::TSTemplateLiteralType(t) => self.template_literal_type(t),
            o::TSType::TSTupleType(t) => self.tuple_type(t),
            o::TSType::TSIntersectionType(i) => {
                let mut members = Vec::new();
                for t in &i.types {
                    members.push(self.type_expr(t)?);
                }
                Some(TypeExpr::Intersection(members, self.span(i.span)))
            }
            o::TSType::TSTypeOperatorType(op) => match op.operator {
                o::TSTypeOperatorOperator::Keyof => Some(TypeExpr::KeyOf(
                    Box::new(self.type_expr(&op.type_annotation)?),
                    self.span(op.span),
                )),
                // `readonly T[]`; `readonly [A, B]` is the tuple.
                o::TSTypeOperatorOperator::Readonly => match self.type_expr(&op.type_annotation)? {
                    TypeExpr::Array(e, _) => Some(TypeExpr::ReadonlyArray(e, self.span(op.span))),
                    t => Some(t),
                },
                // `unique symbol` is `symbol`.
                o::TSTypeOperatorOperator::Unique => self.type_expr(&op.type_annotation),
            },
            o::TSType::TSTypeQuery(q) => self.type_query(q),
            o::TSType::TSIndexedAccessType(i) => Some(TypeExpr::Index {
                object: Box::new(self.type_expr(&i.object_type)?),
                index: Box::new(self.type_expr(&i.index_type)?),
                span: self.span(i.span),
            }),
            o::TSType::TSConditionalType(c) => Some(TypeExpr::Conditional {
                check: Box::new(self.type_expr(&c.check_type)?),
                extends: Box::new(self.type_expr(&c.extends_type)?),
                then: Box::new(self.type_expr(&c.true_type)?),
                else_: Box::new(self.type_expr(&c.false_type)?),
                span: self.span(c.span),
            }),
            o::TSType::TSInferType(inf) => self.infer_type(inf),
            o::TSType::TSTypePredicate(p) => self.type_predicate(p),
            o::TSType::TSMappedType(m) => self.mapped_type(m),
            o::TSType::TSUnionType(u) => {
                let mut members = Vec::new();
                for t in &u.types {
                    members.push(self.type_expr(t)?);
                }
                Some(TypeExpr::Union(members, self.span(u.span)))
            }
            o::TSType::TSConstructorType(c) => self.ctor_type(c),
            o::TSType::TSFunctionType(f) => self.function_type(f),
            o::TSType::TSTypeLiteral(l) => self.type_literal(l),
            // `this` in a class or interface: the type itself (see
            // `this_type`).
            o::TSType::TSThisType(t) => match &self.this_type {
                Some(ty) => Some(ty.clone()),
                None => {
                    self.not_implemented("`this` types outside classes and interfaces", t.span);
                    None
                }
            },
            o::TSType::TSImportType(i) => {
                let name = self.import_type_name(i)?;
                let args = self.type_args(i.type_arguments.as_deref())?;
                if args.is_empty() {
                    Some(TypeExpr::Named(name))
                } else {
                    Some(TypeExpr::Generic {
                        name,
                        args,
                        span: self.span(i.span),
                    })
                }
            }
            other => {
                self.not_implemented("this kind of type", other.span());
                None
            }
        }
    }

    /// Lowers a type reference `N` / `N<A>`.
    fn type_reference(&mut self, r: &o::TSTypeReference<'_>) -> Option<TypeExpr> {
        let name = match dotted_type(&r.type_name) {
            Some(n) => self.reference(&n, r.type_name.span()),
            None => {
                self.not_implemented("this type name", r.type_name.span());
                return None;
            }
        };
        match &r.type_arguments {
            None => Some(TypeExpr::Named(name)),
            Some(args) => {
                let mut out = Vec::new();
                for a in &args.params {
                    out.push(self.type_expr(a)?);
                }
                Some(TypeExpr::Generic {
                    name,
                    args: out,
                    span: self.span(r.span),
                })
            }
        }
    }

    /// Lowers a literal type.
    fn literal_type(&mut self, l: &o::TSLiteralType<'_>) -> Option<TypeExpr> {
        let span = self.span(l.span);
        let lit = match &l.literal {
            o::TSLiteral::BooleanLiteral(b) => LitType::Bool(b.value),
            o::TSLiteral::NumericLiteral(n) => LitType::Num(n.value),
            o::TSLiteral::StringLiteral(s) => {
                LitType::Str(s.value.as_str().unwrap_or_default().to_string())
            }
            o::TSLiteral::TemplateLiteral(t) => {
                let s = t
                    .quasis
                    .first()
                    .map(|q| {
                        q.value
                            .cooked
                            .as_ref()
                            .and_then(|c| c.as_str())
                            .unwrap_or(q.value.raw.as_str())
                            .to_string()
                    })
                    .unwrap_or_default();
                LitType::Str(s)
            }
            o::TSLiteral::UnaryExpression(u) => match &u.argument {
                o::Expression::NumericLiteral(n)
                    if u.operator == o::UnaryOperator::UnaryNegation =>
                {
                    LitType::Num(-n.value)
                }
                _ => {
                    self.not_implemented("this literal type", u.span);
                    return None;
                }
            },
            // Literal types are erased: `1n` is `bigint`.
            o::TSLiteral::BigIntLiteral(b) => {
                return Some(TypeExpr::Named(self.ident("bigint", b.span)))
            }
        };
        Some(TypeExpr::Literal(lit, span))
    }

    /// Lowers a template literal type.
    fn template_literal_type(&mut self, t: &o::TSTemplateLiteralType<'_>) -> Option<TypeExpr> {
        let quasis = t
            .quasis
            .iter()
            .map(|q| {
                q.value
                    .cooked
                    .as_ref()
                    .and_then(|c| c.as_str())
                    .unwrap_or(q.value.raw.as_str())
                    .to_string()
            })
            .collect();
        let mut types = Vec::new();
        for ty in &t.types {
            types.push(self.type_expr(ty)?);
        }
        Some(TypeExpr::TemplateLiteral {
            quasis,
            types,
            span: self.span(t.span),
        })
    }

    /// Lowers a tuple type (optional elements must come last).
    fn tuple_type(&mut self, t: &o::TSTupleType<'_>) -> Option<TypeExpr> {
        let mut elems = Vec::new();
        let mut seen_optional = false;
        for el in &t.element_types {
            let elem = match el {
                o::TSTupleElement::TSOptionalType(x) => {
                    seen_optional = true;
                    TupleElem::Optional(self.type_expr(&x.type_annotation)?)
                }
                o::TSTupleElement::TSRestType(x) => match &x.type_annotation {
                    // `...name: T[]`
                    o::TSType::TSNamedTupleMember(m) => match m.element_type.as_ts_type() {
                        Some(t) => TupleElem::Rest(self.type_expr(t)?),
                        None => {
                            self.not_implemented("this tuple element", m.span);
                            return None;
                        }
                    },
                    t => TupleElem::Rest(self.type_expr(t)?),
                },
                o::TSTupleElement::TSNamedTupleMember(m) => {
                    if m.optional {
                        seen_optional = true;
                        match m.element_type.as_ts_type() {
                            Some(t) => TupleElem::Optional(self.type_expr(t)?),
                            None => {
                                self.not_implemented("this tuple element", m.span);
                                return None;
                            }
                        }
                    } else if let o::TSTupleElement::TSRestType(r) = &m.element_type {
                        TupleElem::Rest(self.type_expr(&r.type_annotation)?)
                    } else {
                        if seen_optional {
                            self.diags.push(
                                Diagnostic::error(
                                    codes::SYNTAX,
                                    "a required tuple element cannot follow an optional element",
                                )
                                .with_span(self.span(m.span)),
                            );
                            return None;
                        }
                        match m.element_type.as_ts_type() {
                            Some(t) => TupleElem::Required(self.type_expr(t)?),
                            None => {
                                self.not_implemented("this tuple element", m.span);
                                return None;
                            }
                        }
                    }
                }
                other => {
                    if seen_optional {
                        self.diags.push(
                            Diagnostic::error(
                                codes::SYNTAX,
                                "a required tuple element cannot follow an optional element",
                            )
                            .with_span(self.span(other.span())),
                        );
                        return None;
                    }
                    TupleElem::Required(self.type_expr(other.as_ts_type()?)?)
                }
            };
            elems.push(elem);
        }
        Some(TypeExpr::Tuple(elems, self.span(t.span)))
    }

    /// Lowers `typeof x` / `typeof f<A>` in a type.
    fn type_query(&mut self, q: &o::TSTypeQuery<'_>) -> Option<TypeExpr> {
        if let Some(of_this) = q.expr_name.as_ts_type_name().and_then(|n| self.of_this(n)) {
            return Some(of_this);
        }
        if let Some(ty) = q.expr_name.as_ts_type_name().and_then(|n| self.of_outer(n)) {
            return Some(ty);
        }
        if let Some(o::TSTypeName::IdentifierReference(id)) = q.expr_name.as_ts_type_name() {
            // (It is an object of a class: see `Self::capturing_fn`.)
            if self.locals.is_capturing_fn(id.span.start) {
                return Some(TypeExpr::Named(self.reference(&id.name, id.span)));
            }
        }
        let name = match &q.expr_name {
            o::TSTypeQueryExprName::TSImportType(i) => Some(self.import_type_name(i)?.name),
            other => other.as_ts_type_name().and_then(dotted_type),
        };
        match name {
            Some(n) if q.type_arguments.is_none() && self.param_type(&n).is_some() => {
                self.param_type_query(&n, q.span)
            }
            Some(n) => {
                let name = Ident {
                    name: self.reference(&n, q.expr_name.span()).name,
                    span: self.span(q.span),
                };
                let args = self.type_args(q.type_arguments.as_deref())?;
                if args.is_empty() {
                    Some(TypeExpr::TypeOf(name))
                } else {
                    Some(TypeExpr::TypeOfGeneric {
                        name,
                        args,
                        span: self.span(q.span),
                    })
                }
            }
            None => {
                self.not_implemented("this `typeof` type", q.span);
                None
            }
        }
    }

    /// The type of `x` or `x.a.b`, `name`, `x` a variable around a local
    /// class or generic function (see `Locals::typeof_param`).
    fn of_outer(&self, name: &o::TSTypeName<'_>) -> Option<TypeExpr> {
        match name {
            o::TSTypeName::IdentifierReference(id) => {
                let param = self.locals.typeof_param(id.span.start)?;
                Some(TypeExpr::Named(Ident {
                    name: param.to_string(),
                    span: self.span(id.span),
                }))
            }
            o::TSTypeName::QualifiedName(q) => {
                let object = self.of_outer(&q.left)?;
                Some(self.property_type(object, &q.right))
            }
            o::TSTypeName::ThisExpression(_) => None,
        }
    }

    /// `object["name"]`.
    fn property_type(&self, object: TypeExpr, name: &o::IdentifierName<'_>) -> TypeExpr {
        let span = self.span(name.span);
        let property = LitType::Str(name.name.to_string());
        TypeExpr::Index {
            object: Box::new(object),
            index: Box::new(TypeExpr::Literal(property, span)),
            span,
        }
    }

    /// The type of `this` or `this.a.b`, `name`, in a class.
    fn of_this(&self, name: &o::TSTypeName<'_>) -> Option<TypeExpr> {
        match name {
            o::TSTypeName::ThisExpression(_) => self.this_type.clone(),
            o::TSTypeName::QualifiedName(q) => {
                let object = self.of_this(&q.left)?;
                Some(self.property_type(object, &q.right))
            }
            o::TSTypeName::IdentifierReference(_) => None,
        }
    }

    /// The declared type of the parameter the dotted name `path` starts with,
    /// in a signature it is one of.
    fn param_type(&self, path: &str) -> Option<&TypeExpr> {
        let head = path.split('.').next()?;
        let (_, ty) = self.param_types.iter().rev().find(|(n, _)| n == head)?;
        Some(ty)
    }

    /// `typeof p.a.b` of a parameter `p`: `T["a"]["b"]`.
    fn param_type_query(&self, path: &str, span: oxc_span::Span) -> Option<TypeExpr> {
        let span = self.span(span);
        let ty = self.param_type(path)?.clone();
        let index = |object, name: &str| TypeExpr::Index {
            object: Box::new(object),
            index: Box::new(TypeExpr::Literal(LitType::Str(name.into()), span)),
            span,
        };
        Some(path.split('.').skip(1).fold(ty, index))
    }

    /// Lowers `infer T [extends C]`.
    fn infer_type(&mut self, inf: &o::TSInferType<'_>) -> Option<TypeExpr> {
        let name = self.ident(
            inf.type_parameter.name.name.as_str(),
            inf.type_parameter.name.span,
        );
        let constraint = match &inf.type_parameter.constraint {
            Some(c) => Some(Box::new(self.type_expr(c)?)),
            None => None,
        };
        Some(TypeExpr::Infer {
            name,
            constraint,
            span: self.span(inf.span),
        })
    }

    /// Lowers a type predicate `x is T` / `asserts x is T`.
    fn type_predicate(&mut self, p: &o::TSTypePredicate<'_>) -> Option<TypeExpr> {
        let param = match &p.parameter_name {
            o::TSTypePredicateName::Identifier(id) => self.ident(id.name.as_str(), id.span),
            o::TSTypePredicateName::This(t) => self.ident("this", t.span),
        };
        let ty = match &p.type_annotation {
            Some(ann) => Some(self.type_expr(&ann.type_annotation)?),
            None => None,
        };
        Some(TypeExpr::Predicate(Box::new(TypePredicate {
            param,
            ty,
            asserts: p.asserts,
            span: self.span(p.span),
        })))
    }

    /// Lowers a mapped type `{ [P in K as N]?: V }`.
    fn mapped_type(&mut self, m: &o::TSMappedType<'_>) -> Option<TypeExpr> {
        let as_name = match &m.name_type {
            Some(n) => Some(Box::new(self.type_expr(n)?)),
            None => None,
        };
        let value = match &m.type_annotation {
            Some(value) => self.type_expr(value)?,
            None => super::class::named("any", self.span(m.span)),
        };
        let optional = match m.optional {
            None => None,
            Some(o::TSMappedTypeModifierOperator::Minus) => Some(false),
            Some(_) => Some(true),
        };
        Some(TypeExpr::Mapped {
            param: self.ident(m.key.name.as_str(), m.key.span),
            keys: Box::new(self.type_expr(&m.constraint)?),
            as_name,
            value: Box::new(value),
            optional,
            span: self.span(m.span),
        })
    }

    /// `new <T>(a: A): R`: a generic method `#new`.
    fn generic_ctor(
        &mut self,
        type_params: &o::TSTypeParameterDeclaration<'_>,
        params: Vec<Param>,
        ret: &o::TSType<'_>,
        span: oxc_span::Span,
    ) -> Option<MemberSig> {
        self.generic_ctors = true;
        Some(MemberSig::Method {
            name: self.ident(crate::diagnostics::names::NEW_MEMBER, span),
            type_params: self.type_params(Some(type_params))?,
            ret: self.ret_type(&params, ret)?,
            params,
        })
    }

    /// Lowers a constructor type `new (a: A) => R`.
    fn ctor_type(&mut self, c: &o::TSConstructorType<'_>) -> Option<TypeExpr> {
        let params = self.params(&c.params)?;
        if let Some(type_params) = &c.type_parameters {
            let ret = &c.return_type.type_annotation;
            let sig = self.generic_ctor(type_params, params, ret, c.span)?;
            return Some(TypeExpr::Object(vec![sig], self.span(c.span)));
        }
        let rest = params.last().is_some_and(|p| p.rest);
        let ret = self.ret_type(&params, &c.return_type.type_annotation)?;
        let mut tys = Vec::new();
        for p in params {
            match p.ty {
                Some(t) if p.optional => {
                    let span = t.span();
                    tys.push(TypeExpr::Union(
                        vec![
                            t,
                            TypeExpr::Named(Ident {
                                name: "undefined".into(),
                                span,
                            }),
                        ],
                        span,
                    ))
                }
                Some(t) => tys.push(t),
                None => {
                    self.unsupported(
                        codes::IMPLICIT_ANY,
                        "a parameter of a constructor type needs a type annotation",
                        "write the type",
                        p.span.into_oxc(),
                    );
                    return None;
                }
            }
        }
        Some(TypeExpr::Ctor {
            params: tys,
            rest,
            ret: Box::new(ret),
            is_abstract: c.r#abstract,
            span: self.span(c.span),
        })
    }

    /// Lowers a function type `<T>(a: A) => R`.
    fn function_type(&mut self, f: &o::TSFunctionType<'_>) -> Option<TypeExpr> {
        self.signature_type(
            f.type_parameters.as_deref(),
            &f.params,
            &f.return_type.type_annotation,
            f.span,
        )
    }

    /// A call signature `(x: T): R` (an interface or object type of only
    /// that) as the function type `(x: T) => R`.
    pub(super) fn call_signature(
        &mut self,
        c: &o::TSCallSignatureDeclaration<'_>,
    ) -> Option<TypeExpr> {
        let Some(ret) = &c.return_type else {
            self.unsupported(
                codes::IMPLICIT_ANY,
                "a call signature needs a return type",
                "write the return type, e.g. `: void`",
                c.span,
            );
            return None;
        };
        self.signature_type(
            c.type_parameters.as_deref(),
            &c.params,
            &ret.type_annotation,
            c.span,
        )
    }

    /// The type of generic functions `<T>(params) => ret`: an object type with
    /// the generic method [`CALL_METHOD`].
    fn generic_function(
        &self,
        type_params: Vec<TypeParam>,
        params: Vec<Param>,
        ret: TypeExpr,
        span: oxc_span::Span,
    ) -> TypeExpr {
        let method = MemberSig::Method {
            name: self.ident(CALL_METHOD, span),
            type_params,
            params,
            ret,
        };
        TypeExpr::Object(vec![method], self.span(span))
    }

    fn signature_type(
        &mut self,
        type_params: Option<&o::TSTypeParameterDeclaration<'_>>,
        params: &o::FormalParameters<'_>,
        ret: &o::TSType<'_>,
        span: oxc_span::Span,
    ) -> Option<TypeExpr> {
        let type_params = self.type_params(type_params)?;
        // `this: Foo` is compile-time-only and erased from runtime
        // params.
        let params = self.params(params)?;
        let rest = params.last().is_some_and(|p| p.rest);
        let ret = self.ret_type(&params, ret)?;
        let untyped = params.iter().find(|p| p.ty.is_none());
        if untyped.is_none() && !type_params.is_empty() {
            return Some(self.generic_function(type_params, params, ret, span));
        }
        let required = crate::syntax::ast::required_params(&params);
        let mut tys = Vec::new();
        for p in params {
            match p.ty {
                Some(t) if p.optional => {
                    let span = t.span();
                    tys.push(TypeExpr::Union(
                        vec![
                            t,
                            TypeExpr::Named(Ident {
                                name: "undefined".into(),
                                span,
                            }),
                        ],
                        span,
                    ))
                }
                Some(t) => tys.push(t),
                None => {
                    self.unsupported(
                        codes::IMPLICIT_ANY,
                        "a parameter of a function type needs a type annotation",
                        "write the type",
                        p.span.into_oxc(),
                    );
                    return None;
                }
            }
        }
        Some(TypeExpr::Func {
            params: tys,
            required,
            rest,
            ret: Box::new(ret),
            span: self.span(span),
        })
    }

    /// Lowers an object type literal (an index signature alone is a `Record`).
    fn type_literal(&mut self, l: &o::TSTypeLiteral<'_>) -> Option<TypeExpr> {
        // `{ [k: string]: T }` is `Record<string, T>`.
        if let [o::TSSignature::TSIndexSignature(sig)] = l.members.as_slice() {
            let key = self.type_expr(&sig.parameter.type_annotation.type_annotation)?;
            let value = self.type_expr(&sig.type_annotation.type_annotation)?;
            let span = self.span(l.span);
            return Some(TypeExpr::Generic {
                name: Ident::prelude("Record", span),
                args: vec![key, value],
                span,
            });
        }
        // `{ (x: T): R }` is `(x: T) => R`.
        if let [o::TSSignature::TSCallSignatureDeclaration(c)] = l.members.as_slice() {
            return self.call_signature(c);
        }
        let mut members = self.member_sigs(&l.members)?;
        if let Some(ty) = only_calls(&mut members) {
            return Some(ty);
        }
        Some(TypeExpr::Object(members, self.span(l.span)))
    }
}

/// The function type of members that are only call signatures.
pub(super) fn only_calls(members: &mut Vec<MemberSig>) -> Option<TypeExpr> {
    match members.as_slice() {
        [MemberSig::Property { name, .. }] if name.name == CALL_MEMBER => match members.pop() {
            Some(MemberSig::Property { ty, .. }) => Some(ty),
            _ => None,
        },
        _ => None,
    }
}

/// The generic method that a type of generic functions has.
fn generic_call(ty: &mut TypeExpr) -> Option<&mut MemberSig> {
    let TypeExpr::Object(members, _) = ty else {
        return None;
    };
    match &mut members[..] {
        [m @ MemberSig::Method { .. }] => {
            let is_call = matches!(m, MemberSig::Method { name, .. } if name.name == CALL_METHOD);
            is_call.then_some(m)
        }
        _ => None,
    }
}
