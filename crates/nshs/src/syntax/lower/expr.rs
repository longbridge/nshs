//! Expressions.

use oxc_ast::ast as o;
use oxc_span::GetSpan;

use super::{
    locals::StaticObject,
    names::{dotted, well_known_symbol},
    statics, Lowerer,
};
use crate::{
    diagnostics::{
        codes,
        names::{getter, setter},
        Span,
    },
    syntax::ast::*,
};

/// `const`, as in `x as const`.
fn is_const(ty: &o::TSType<'_>) -> bool {
    let o::TSType::TSTypeReference(r) = ty else {
        return false;
    };
    matches!(&r.type_name, o::TSTypeName::IdentifierReference(i) if i.name == "const")
}

impl Lowerer {
    fn boxed(&mut self, e: &o::Expression<'_>) -> Option<Box<Expr>> {
        self.expr(e).map(Box::new)
    }

    pub(super) fn expr(&mut self, e: &o::Expression<'_>) -> Option<Expr> {
        let span = self.span(e.span());
        let kind = match e {
            o::Expression::Identifier(_)
            | o::Expression::ThisExpression(_)
            | o::Expression::Super(_)
                if self.locals.static_object(e.span().start).is_some() =>
            {
                let object = self.locals.static_object(e.span().start);
                match object.expect("just seen") {
                    StaticObject::This | StaticObject::Super(_) => ExprKind::This,
                    StaticObject::Statics(name) => ExprKind::Ident(Ident {
                        name: name.clone(),
                        span,
                    }),
                    StaticObject::Class => ExprKind::Ident(Ident {
                        name: statics::CLASS.into(),
                        span,
                    }),
                }
            }
            o::Expression::NumericLiteral(n) => {
                let raw = n.raw.as_ref().map(|r| r.as_str()).unwrap_or("");
                let is_int =
                    n.value.fract() == 0.0 && n.value.is_finite() && !raw.contains(['.', 'e', 'E'])
                        || raw.starts_with("0x")
                        || raw.starts_with("0X")
                        || raw.starts_with("0b")
                        || raw.starts_with("0B")
                        || raw.starts_with("0o")
                        || raw.starts_with("0O");
                ExprKind::Number {
                    value: n.value,
                    is_int,
                }
            }
            o::Expression::BooleanLiteral(b) => ExprKind::Bool(b.value),
            o::Expression::StringLiteral(s) => string(s.value.encode_utf16(), span),
            o::Expression::TemplateLiteral(t) => self.lower_template(t)?,
            // ``tag<T>`a${x}b` `` calls `tag<T>(new
            // TemplateStringsArray(cooked, raw), x)`.
            o::Expression::TaggedTemplateExpression(t) => self.lower_tagged_template(t)?,
            o::Expression::Identifier(id) => {
                if id.name.as_str() == "arguments" {
                    self.arguments(id.span);
                    return None;
                }
                if self.locals.is_capturing_fn(id.span.start) {
                    let name = self.ident(id.name.as_str(), id.span);
                    ExprKind::Member {
                        object: Box::new(Expr {
                            kind: ExprKind::Ident(name),
                            span,
                        }),
                        property: self.ident(CALL_METHOD, id.span),
                        optional: false,
                    }
                } else {
                    ExprKind::Ident(self.reference(id.name.as_str(), id.span))
                }
            }
            o::Expression::ParenthesizedExpression(p) => return self.expr(&p.expression),
            o::Expression::UnaryExpression(u) => self.lower_unary(u)?,
            o::Expression::BinaryExpression(b) => {
                return self.lower_binary(b, span);
            }
            o::Expression::LogicalExpression(l) => {
                let op = match l.operator {
                    o::LogicalOperator::And => LogicalOp::And,
                    o::LogicalOperator::Or => LogicalOp::Or,
                    o::LogicalOperator::Coalesce => LogicalOp::Coalesce,
                };
                ExprKind::Logical {
                    op,
                    lhs: self.boxed(&l.left)?,
                    rhs: self.boxed(&l.right)?,
                }
            }
            o::Expression::ConditionalExpression(c) => ExprKind::Cond {
                cond: self.boxed(&c.test)?,
                then: self.boxed(&c.consequent)?,
                else_: self.boxed(&c.alternate)?,
            },
            o::Expression::AssignmentExpression(a) => {
                return self.lower_assign(a, span);
            }
            o::Expression::UpdateExpression(u) => self.lower_update(u)?,
            o::Expression::CallExpression(c) => self.call_expr(c)?,
            o::Expression::NewExpression(n) => self.lower_new(n)?,
            o::Expression::ThisExpression(t) if self.this_param => {
                ExprKind::Ident(self.ident("#this", t.span))
            }
            o::Expression::ThisExpression(t) if self.fn_this.is_some() => {
                let this = Expr {
                    kind: ExprKind::Ident(self.ident("#this", t.span)),
                    span,
                };
                let (ty, used) = self.fn_this.as_mut().expect("just seen");
                *used = true;
                ExprKind::As {
                    expr: Box::new(this),
                    ty: ty.clone(),
                }
            }
            o::Expression::ThisExpression(t) if self.static_this => {
                self.static_this_used = true;
                ExprKind::Ident(self.ident(crate::syntax::ast::STATIC_THIS, t.span))
            }
            o::Expression::ThisExpression(_) => ExprKind::This,
            o::Expression::Super(_) => ExprKind::Super,
            o::Expression::PrivateFieldExpression(m) => return self.private_member(m),
            // (Only the instances of the class have its private members.)
            o::Expression::PrivateInExpression(p) => ExprKind::InstanceOf {
                expr: self.boxed(&p.right)?,
                class: self.ident(crate::syntax::ast::ENCLOSING_CLASS, p.left.span),
            },
            o::Expression::StaticMemberExpression(m) => self.static_member(m)?,
            o::Expression::ComputedMemberExpression(m) => return self.computed_member(m),
            o::Expression::ArrowFunctionExpression(a) => self.lower_arrow(a, span)?,
            o::Expression::FunctionExpression(f) => self.lower_function_expr(f, span)?,
            o::Expression::ClassExpression(c) => self.lower_class_expr(c)?,
            o::Expression::NullLiteral(_) => ExprKind::Null,
            o::Expression::ImportMeta(_) => ExprKind::ImportMeta(self.module_url.clone()),
            // `import("./m")`: a promise of the module's namespace object, the
            // module part of the program (a hidden namespace import) and run
            // by the first that names it: `__import(#run:m, () => m)`.
            o::Expression::ImportExpression(i)
                if i.options.is_none()
                    && i.phase.is_none()
                    && matches!(&i.source, o::Expression::StringLiteral(s) if s.value.as_str().is_some()) =>
            {
                let o::Expression::StringLiteral(src) = &i.source else {
                    unreachable!("a string")
                };
                let source = src.value.as_str().unwrap_or_default().to_string();
                let alias = self.import_value(&source, src.span, true);
                let ident = |name: &str| Ident {
                    name: name.to_string(),
                    span,
                };
                let expr = |kind| Expr { kind, span };
                let run = ident(&format!("{RUN_MODULE}{alias}"));
                let namespace = Lambda {
                    name: None,
                    inferred_name: None,
                    params: Vec::new(),
                    ret: None,
                    body: LambdaBody::Expr(Box::new(expr(ExprKind::Ident(ident(&alias))))),
                    is_arrow: true,
                    is_async: false,
                    is_generator: false,
                    span,
                };
                ExprKind::Call {
                    optional: false,
                    callee: Box::new(expr(ExprKind::Ident(Ident::prelude("__import", span)))),
                    type_args: Vec::new(),
                    args: vec![
                        expr(ExprKind::Ident(run)),
                        expr(ExprKind::Lambda(Box::new(namespace))),
                    ],
                }
            }
            o::Expression::TSNonNullExpression(n) => ExprKind::NonNull(self.boxed(&n.expression)?),
            // `x as const` preserves tuple shape on array literals.
            o::Expression::TSAsExpression(a) if is_const(&a.type_annotation) => {
                ExprKind::ConstAssert(self.boxed(&a.expression)?)
            }
            o::Expression::TSAsExpression(a) => ExprKind::As {
                expr: self.boxed(&a.expression)?,
                ty: self.type_expr(&a.type_annotation)?,
            },
            o::Expression::TSTypeAssertion(a) if is_const(&a.type_annotation) => {
                ExprKind::ConstAssert(self.boxed(&a.expression)?)
            }
            o::Expression::TSTypeAssertion(a) => ExprKind::As {
                expr: self.boxed(&a.expression)?,
                ty: self.type_expr(&a.type_annotation)?,
            },
            o::Expression::TSSatisfiesExpression(a) => ExprKind::Satisfies {
                expr: self.boxed(&a.expression)?,
                ty: self.type_expr(&a.type_annotation)?,
            },
            o::Expression::ChainExpression(c) => self.lower_chain(c, span)?,
            o::Expression::ArrayExpression(a) => self.lower_array(a)?,
            o::Expression::ObjectExpression(a) if self.mapped_key(a).is_some() => {
                self.lower_mapped_object(a)?
            }
            o::Expression::ObjectExpression(a) => {
                let has_computed = a.properties.iter().any(|p| match p {
                    o::ObjectPropertyKind::ObjectProperty(p) => {
                        self.static_property_key(&p.key).is_none()
                    }
                    o::ObjectPropertyKind::MethodProperty(m) => {
                        self.static_property_key(&m.key).is_none()
                    }
                    o::ObjectPropertyKind::SpreadProperty(_) => false,
                });
                if has_computed {
                    self.lower_object_computed(a)?
                } else {
                    self.lower_object_plain(a)?
                }
            }
            o::Expression::BigIntLiteral(b) => ExprKind::BigInt(b.value.to_string()),
            // `/p/f` is `new RegExp("p", "f")` (a new object each time, as in
            // JavaScript; the compiled expression is shared, C6b).
            o::Expression::RegExpLiteral(r) => {
                let str_expr = |text: String| Expr {
                    kind: ExprKind::Str(text),
                    span: self.span(r.span),
                };
                ExprKind::New {
                    class: Ident::prelude("RegExp", self.span(r.span)),
                    type_args: Vec::new(),
                    args: vec![
                        str_expr(r.regex.pattern.text.to_string()),
                        str_expr(r.regex.flags.to_string()),
                    ],
                }
            }
            o::Expression::AwaitExpression(a) => ExprKind::Await(self.boxed(&a.argument)?),
            o::Expression::YieldExpression(y) => ExprKind::Yield {
                arg: match &y.argument {
                    Some(a) => Some(self.boxed(a)?),
                    None => None,
                },
                delegate: y.delegate,
            },
            o::Expression::SequenceExpression(q) => {
                let mut items = Vec::new();
                for e in &q.expressions {
                    items.push(self.expr(e)?);
                }
                ExprKind::Comma(items)
            }
            o::Expression::TSInstantiationExpression(i) => ExprKind::Instantiation {
                expr: self.boxed(&i.expression)?,
                type_args: self.type_args(Some(&i.type_arguments))?,
            },
            // `new.target`: the class of `this`, or no constructor's.
            o::Expression::NewTarget(_) => match self.in_ctor {
                Some(_) => ExprKind::Member {
                    object: Box::new(Expr {
                        kind: ExprKind::This,
                        span,
                    }),
                    property: Ident {
                        name: "constructor".into(),
                        span,
                    },
                    optional: false,
                },
                None => ExprKind::Ident(self.ident("undefined", e.span())),
            },
            o::Expression::JSXElement(el) => return self.jsx_element(el),
            o::Expression::JSXFragment(f) => return self.jsx_fragment(f),
            other => {
                self.not_implemented("this expression", other.span());
                return None;
            }
        };
        Some(Expr { kind, span })
    }

    /// Lowers a template literal.
    fn lower_template(&mut self, t: &o::TemplateLiteral<'_>) -> Option<ExprKind> {
        let mut quasis = Vec::new();
        let mut exprs = Vec::new();
        let mut inserted = t.expressions.iter();
        for q in &t.quasis {
            let Some(cooked) = q.value.cooked else {
                self.not_implemented("this template string", q.span);
                return None;
            };
            let span = self.span(q.span);
            match string(cooked.encode_utf16(), span) {
                ExprKind::Str(v) => quasis.push(v),
                // (Inserted, as the text cannot have it.)
                kind => {
                    quasis.extend([String::new(), String::new()]);
                    exprs.push(Expr { kind, span });
                }
            }
            if let Some(x) = inserted.next() {
                exprs.push(self.expr(x)?);
            }
        }
        Some(ExprKind::Template { quasis, exprs })
    }

    /// Lowers a tagged template to a call with a `TemplateStringsArray`.
    fn lower_tagged_template(&mut self, t: &o::TaggedTemplateExpression<'_>) -> Option<ExprKind> {
        let type_args = self.type_args(t.type_arguments.as_deref())?;
        let mut exprs = Vec::new();
        for x in &t.quasi.expressions {
            exprs.push(self.expr(x)?);
        }
        let mut cooked = Vec::new();
        let mut raw = Vec::new();
        for q in &t.quasi.quasis {
            let r = q
                .value
                .raw
                .as_str()
                .replace("\r\n", "\n")
                .replace('\r', "\n");
            let c = q
                .value
                .cooked
                .and_then(|c| c.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| r.clone());
            cooked.push(Expr {
                kind: ExprKind::Str(c),
                span: self.span(q.span),
            });
            raw.push(Expr {
                kind: ExprKind::Str(r),
                span: self.span(q.span),
            });
        }
        let qspan = self.span(t.quasi.span);
        let tsa = Expr {
            kind: ExprKind::Call {
                callee: Box::new(Expr {
                    kind: ExprKind::Ident(Ident::prelude(TEMPLATE_STRINGS, qspan)),
                    span: qspan,
                }),
                optional: false,
                type_args: Vec::new(),
                args: vec![
                    Expr {
                        kind: ExprKind::Array(cooked),
                        span: qspan,
                    },
                    Expr {
                        kind: ExprKind::Array(raw),
                        span: qspan,
                    },
                ],
            },
            span: qspan,
        };
        let mut args = vec![tsa];
        args.extend(exprs);
        Some(ExprKind::Call {
            optional: false,
            callee: self.boxed(&t.tag)?,
            type_args,
            args,
        })
    }

    /// Lowers a unary expression.
    fn lower_unary(&mut self, u: &o::UnaryExpression<'_>) -> Option<ExprKind> {
        let op = match u.operator {
            o::UnaryOperator::UnaryNegation => UnaryOp::Neg,
            o::UnaryOperator::UnaryPlus => UnaryOp::Plus,
            o::UnaryOperator::LogicalNot => UnaryOp::Not,
            o::UnaryOperator::BitwiseNot => UnaryOp::BitNot,
            o::UnaryOperator::Typeof => UnaryOp::TypeOf,
            o::UnaryOperator::Void => UnaryOp::Void,
            o::UnaryOperator::Delete => UnaryOp::Delete,
        };
        Some(ExprKind::Unary {
            op,
            expr: self.boxed(&u.argument)?,
        })
    }

    /// Lowers a binary expression (`instanceof` included).
    fn lower_binary(&mut self, b: &o::BinaryExpression<'_>, span: Span) -> Option<Expr> {
        let kind = {
            let op = match b.operator {
                o::BinaryOperator::Addition => BinaryOp::Add,
                o::BinaryOperator::Subtraction => BinaryOp::Sub,
                o::BinaryOperator::Multiplication => BinaryOp::Mul,
                o::BinaryOperator::Division => BinaryOp::Div,
                o::BinaryOperator::Remainder => BinaryOp::Rem,
                o::BinaryOperator::Exponential => BinaryOp::Exp,
                o::BinaryOperator::ShiftLeft => BinaryOp::Shl,
                o::BinaryOperator::ShiftRight => BinaryOp::Shr,
                o::BinaryOperator::ShiftRightZeroFill => BinaryOp::UShr,
                o::BinaryOperator::BitwiseAnd => BinaryOp::BitAnd,
                o::BinaryOperator::BitwiseOR => BinaryOp::BitOr,
                o::BinaryOperator::BitwiseXOR => BinaryOp::BitXor,
                o::BinaryOperator::StrictEquality => BinaryOp::Eq,
                o::BinaryOperator::StrictInequality => BinaryOp::Ne,
                o::BinaryOperator::Equality => BinaryOp::LooseEq,
                o::BinaryOperator::Inequality => BinaryOp::LooseNe,
                o::BinaryOperator::LessThan => BinaryOp::Lt,
                o::BinaryOperator::LessEqualThan => BinaryOp::Le,
                o::BinaryOperator::GreaterThan => BinaryOp::Gt,
                o::BinaryOperator::GreaterEqualThan => BinaryOp::Ge,
                o::BinaryOperator::In => BinaryOp::In,
                o::BinaryOperator::Instanceof => {
                    let expr = self.boxed(&b.left)?;
                    if let Some(class) = self.class_name(&b.right) {
                        return Some(Expr {
                            kind: ExprKind::InstanceOf {
                                expr,
                                class: self.reference(&class, b.right.span()),
                            },
                            span,
                        });
                    }
                    return Some(Expr {
                        kind: ExprKind::InstanceOfExpr {
                            expr,
                            rhs: self.boxed(&b.right)?,
                        },
                        span,
                    });
                }
            };
            // (`Symbol.iterator in x`: the method's name.)
            let symbol = match &b.left {
                o::Expression::StaticMemberExpression(m) if op == BinaryOp::In => {
                    well_known_symbol(m)
                }
                _ => None,
            };
            let lhs = match symbol {
                Some(name) => Box::new(Expr {
                    kind: ExprKind::Str(name.to_string()),
                    span: self.span(b.left.span()),
                }),
                None => self.boxed(&b.left)?,
            };
            ExprKind::Binary {
                op,
                lhs,
                rhs: self.boxed(&b.right)?,
            }
        };
        Some(Expr { kind, span })
    }

    /// Lowers an assignment: plain, compound, logical or to a pattern.
    fn lower_assign(&mut self, a: &o::AssignmentExpression<'_>, span: Span) -> Option<Expr> {
        use o::AssignmentOperator as A;
        let op = match a.operator {
            A::Assign => None,
            A::Addition => Some(AssignOp::Binary(BinaryOp::Add)),
            A::Subtraction => Some(AssignOp::Binary(BinaryOp::Sub)),
            A::Multiplication => Some(AssignOp::Binary(BinaryOp::Mul)),
            A::Division => Some(AssignOp::Binary(BinaryOp::Div)),
            A::Remainder => Some(AssignOp::Binary(BinaryOp::Rem)),
            A::Exponential => Some(AssignOp::Binary(BinaryOp::Exp)),
            A::ShiftLeft => Some(AssignOp::Binary(BinaryOp::Shl)),
            A::ShiftRight => Some(AssignOp::Binary(BinaryOp::Shr)),
            A::ShiftRightZeroFill => Some(AssignOp::Binary(BinaryOp::UShr)),
            A::BitwiseOR => Some(AssignOp::Binary(BinaryOp::BitOr)),
            A::BitwiseXOR => Some(AssignOp::Binary(BinaryOp::BitXor)),
            A::BitwiseAnd => Some(AssignOp::Binary(BinaryOp::BitAnd)),
            A::LogicalAnd => Some(AssignOp::Logical(LogicalOp::And)),
            A::LogicalOr => Some(AssignOp::Logical(LogicalOp::Or)),
            A::LogicalNullish => Some(AssignOp::Logical(LogicalOp::Coalesce)),
        };
        let target = match self.assign_target(&a.left)? {
            Pattern::Target(t) => t,
            pattern => {
                if op.is_some() {
                    self.not_implemented("compound assignment to a pattern", a.span);
                    return None;
                }
                return Some(Expr {
                    kind: ExprKind::AssignPattern {
                        pattern: Box::new(pattern),
                        value: self.boxed(&a.right)?,
                    },
                    span,
                });
            }
        };
        let of_member = matches!(
            target.kind,
            ExprKind::Member { .. } | ExprKind::Index { .. }
        );
        // (A method for the objects of a class has these as its `this`.)
        let of_class = match &target.kind {
            ExprKind::Member { object, .. } => match &object.kind {
                ExprKind::Member {
                    object, property, ..
                } if property.name == "prototype" => match &object.kind {
                    ExprKind::Ident(class) => &class.name,
                    _ => "any",
                },
                _ => "any",
            },
            _ => "any",
        };
        let is_function = of_member && matches!(a.right, o::Expression::FunctionExpression(_));
        self.given_this = is_function.then(|| super::class::named(of_class, span));
        let value = self.boxed(&a.right)?;
        let asserted = matches!(a.left, o::AssignmentTarget::TSNonNullExpression(_));
        let (op, value) = match op {
            Some(AssignOp::Binary(op)) if asserted => (Some(AssignOp::Asserted(op)), value),
            // `a ||= b` is `a = a || b`, `o.a ||= b` is `o.a || (o.a = b)`:
            // no setter is called for a property that keeps its value.
            Some(AssignOp::Logical(op)) if is_path(&target) => {
                let lhs = Box::new(target.clone());
                if of_member {
                    let set = ExprKind::Assign {
                        op: None,
                        target: Box::new(target),
                        value,
                    };
                    let rhs = Box::new(Expr { kind: set, span });
                    let kind = ExprKind::Logical { op, lhs, rhs };
                    return Some(Expr { kind, span });
                }
                let kind = ExprKind::Logical {
                    op,
                    lhs,
                    rhs: value,
                };
                (None, Box::new(Expr { kind, span }))
            }
            _ => (op, value),
        };
        let kind = ExprKind::Assign {
            op,
            target: Box::new(target),
            value,
        };
        Some(Expr { kind, span })
    }

    /// Lowers `++x` / `x--`.
    fn lower_update(&mut self, u: &o::UpdateExpression<'_>) -> Option<ExprKind> {
        let mut asserted = false;
        let target = match &u.argument {
            o::SimpleAssignmentTarget::TSNonNullExpression(n) => {
                asserted = true;
                self.expr(&n.expression)?
            }
            o::SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => Expr {
                kind: ExprKind::Ident(self.reference(id.name.as_str(), id.span)),
                span: self.span(id.span),
            },
            o::SimpleAssignmentTarget::ComputedMemberExpression(m) => self.computed_member(m)?,
            o::SimpleAssignmentTarget::StaticMemberExpression(m) => self.member_target(m)?,
            o::SimpleAssignmentTarget::PrivateFieldExpression(m) => self.private_member(m)?,
            other => {
                self.not_implemented("this update target", other.span());
                return None;
            }
        };
        Some(ExprKind::Update {
            op: match u.operator {
                o::UpdateOperator::Increment => UpdateOp::Inc,
                o::UpdateOperator::Decrement => UpdateOp::Dec,
            },
            prefix: u.prefix,
            asserted,
            target: Box::new(target),
        })
    }

    /// Lowers `new C(args)`.
    /// The name of the class `e` is, when it is one (`this` in a static
    /// member).
    fn class_name(&mut self, e: &o::Expression<'_>) -> Option<String> {
        if matches!(e, o::Expression::ThisExpression(_)) {
            let object = self.locals.static_object(e.span().start);
            if let Some(StaticObject::Class) = object {
                return Some(statics::CLASS.into());
            }
        }
        if self.static_this && matches!(e, o::Expression::ThisExpression(_)) {
            self.static_this_used = true;
            return Some(crate::syntax::ast::STATIC_THIS.to_string());
        }
        dotted(e)
    }

    fn lower_new(&mut self, n: &o::NewExpression<'_>) -> Option<ExprKind> {
        if let o::Expression::Identifier(id) = &n.callee {
            match id.name.as_str() {
                "Function" => {
                    self.unsupported(
                        codes::NEW_FUNCTION,
                        "`new Function` is not supported",
                        "write the code as a normal function; to load scripts at run \
                                 time, let the Rust host call `vm.load`",
                        n.span,
                    );
                    return None;
                }
                "Proxy" => {
                    self.unsupported(
                        codes::REFLECTION,
                        "`Proxy` is not supported",
                        "use getters/setters or an explicit wrapper class",
                        n.span,
                    );
                    return None;
                }
                _ => {}
            }
        }
        let type_args = self.type_args(n.type_arguments.as_deref())?;
        let mut args = Vec::new();
        for a in &n.arguments {
            match a {
                o::Argument::SpreadElement(s) => args.push(Expr {
                    kind: ExprKind::Spread(self.boxed(&s.argument)?),
                    span: self.span(s.span),
                }),
                other => args.push(self.expr(other.to_expression())?),
            }
        }
        Some(if let Some(class) = self.class_name(&n.callee) {
            ExprKind::New {
                class: self.reference(&class, n.callee.span()),
                type_args,
                args,
            }
        } else {
            ExprKind::NewExpr {
                callee: self.boxed(&n.callee)?,
                type_args,
                args,
            }
        })
    }

    /// Lowers an optional chain `a?.b`.
    fn lower_chain(&mut self, c: &o::ChainExpression<'_>, span: Span) -> Option<ExprKind> {
        let inner = match &c.expression {
            o::ChainElement::CallExpression(call) => Expr {
                kind: self.call_expr(call)?,
                span,
            },
            o::ChainElement::TSNonNullExpression(n) => Expr {
                kind: ExprKind::NonNull(self.boxed(&n.expression)?),
                span,
            },
            o::ChainElement::StaticMemberExpression(m) => Expr {
                kind: self.static_member(m)?,
                span,
            },
            o::ChainElement::ComputedMemberExpression(m) => self.computed_member(m)?,
            o::ChainElement::PrivateFieldExpression(m) => self.private_member(m)?,
        };
        Some(ExprKind::Chain(Box::new(inner)))
    }

    /// Lowers an array literal.
    fn lower_array(&mut self, a: &o::ArrayExpression<'_>) -> Option<ExprKind> {
        let mut items = Vec::new();
        for el in &a.elements {
            match el {
                o::ArrayExpressionElement::SpreadElement(s) => items.push(Expr {
                    kind: ExprKind::Spread(self.boxed(&s.argument)?),
                    span: self.span(s.span),
                }),
                // (A hole: `undefined`, as reading it gives.)
                o::ArrayExpressionElement::Elision(e) => {
                    let undefined = self.ident("undefined", e.span);
                    items.push(Expr {
                        kind: ExprKind::Ident(undefined),
                        span: self.span(e.span),
                    });
                }
                other => items.push(self.expr(other.to_expression())?),
            }
        }
        Some(ExprKind::Array(items))
    }

    /// Lowers a value-level mapped object `{ [P in keyof x]: e }`.
    fn lower_mapped_object(&mut self, a: &o::ObjectExpression<'_>) -> Option<ExprKind> {
        let (p, param, source, as_name) = self.mapped_key(a)?;
        let param = self.ident(&param.name, param.span);
        let source = Box::new(self.expr(source)?);
        let as_name = match as_name {
            Some(t) => Some(self.type_expr(t)?),
            None => None,
        };
        let value = Box::new(self.expr(&p.value)?);
        Some(ExprKind::Mapped {
            param,
            source,
            as_name,
            value,
        })
    }

    /// The value of a property: a function's `this` is the object.
    fn property_value(
        &mut self,
        key: &o::PropertyKey<'_>,
        value: &o::Expression<'_>,
    ) -> Option<Expr> {
        if matches!(value, o::Expression::ClassExpression(c) if c.id.is_none()) {
            self.class_name = self.static_property_key(key).map(|k| k.name);
        }
        self.of_object = matches!(value, o::Expression::FunctionExpression(_));
        let any = self.of_object && self.describes;
        let span = self.span(value.span());
        self.given_this = any.then(|| super::class::named("any", span));
        self.expr(value)
    }

    /// `m(this: T) { ... }` of an object literal: as a function expression.
    fn method_with_this(&mut self, f: &o::Function<'_>) -> Option<Expr> {
        let span = self.span(f.span);
        self.of_object = true;
        let any = self.describes;
        self.given_this = any.then(|| super::class::named("any", span));
        let kind = self.lower_function_expr(f, span)?;
        Some(Expr { kind, span })
    }

    /// `m<T>(x: T) { ... }` of an object literal.
    fn generic_method(&mut self, f: &o::Function<'_>) -> Option<Expr> {
        let kind = self.generic_fn_value(f)?;
        let span = self.span(f.span);
        Some(Expr { kind, span })
    }

    /// The entry of a method `value` named `key`.
    fn method_entry(&mut self, key: &o::PropertyKey<'_>, value: Expr) -> Option<ObjEntry> {
        Some(match self.static_property_key(key) {
            Some(name) => ObjEntry::Named(name, value),
            None => {
                let key = self.expr(key.as_expression()?)?;
                ObjEntry::Computed(key, value, EntryKind::Value)
            }
        })
    }

    /// Lowers an object literal with computed keys.
    fn lower_object_computed(&mut self, a: &o::ObjectExpression<'_>) -> Option<ExprKind> {
        let mut entries = Vec::new();
        for p in &a.properties {
            match p {
                // (`__proto__: null`: no property.)
                o::ObjectPropertyKind::ObjectProperty(p) if gives_prototype(p) => {
                    if !is_null(&p.value) {
                        self.not_implemented("the prototype of an object literal", p.span);
                        return None;
                    }
                }
                o::ObjectPropertyKind::ObjectProperty(p) => {
                    let value = self.property_value(&p.key, &p.value)?;
                    if self.static_property_key(&p.key).is_none() {
                        let Some(ke) = p.key.as_expression() else {
                            self.not_implemented("this computed property key", p.key.span());
                            return None;
                        };
                        entries.push(ObjEntry::Computed(self.expr(ke)?, value, EntryKind::Value));
                    } else {
                        let name = self.property_key(&p.key)?;
                        entries.push(ObjEntry::Named(name, value));
                    }
                }
                o::ObjectPropertyKind::MethodProperty(m) => {
                    let f = &m.value;
                    if f.type_parameters.is_some() {
                        let value = self.generic_method(f)?;
                        entries.push(self.method_entry(&m.key, value)?);
                        continue;
                    }
                    let is_method = matches!(m.kind, o::ObjectMethodKind::Method);
                    if f.this_param.is_some() || self.describes && is_method {
                        let value = self.method_with_this(f)?;
                        entries.push(self.method_entry(&m.key, value)?);
                        continue;
                    }
                    let kind = match m.kind {
                        o::ObjectMethodKind::Get => EntryKind::Getter,
                        o::ObjectMethodKind::Set => EntryKind::Setter,
                        o::ObjectMethodKind::Method => EntryKind::Value,
                    };
                    // (`[key + 1]() { ... }`.)
                    let key = match m.key.as_expression() {
                        Some(key) if self.static_property_key(&m.key).is_none() => {
                            Err(self.expr(key)?)
                        }
                        _ => Ok(self.property_key(&m.key)?),
                    };
                    let key = key.map(|mut name| {
                        match m.kind {
                            o::ObjectMethodKind::Get => name.name = getter(&name.name),
                            o::ObjectMethodKind::Set => name.name = setter(&name.name),
                            o::ObjectMethodKind::Method => {}
                        }
                        name
                    });
                    let params = self.params(&f.params)?;
                    let mut ret = match &f.return_type {
                        Some(t) => Some(self.ret_type(&params, &t.type_annotation)?),
                        None => None,
                    };
                    if (f.r#async || f.generator) && ret.is_some() {
                        ret = self.resumable_ret(ret, f.generator, f.r#async, m.span)?;
                    }
                    let body = LambdaBody::Block(self.function_body(f.body.as_ref()?));
                    let lambda = Expr {
                        kind: ExprKind::Lambda(Box::new(Lambda {
                            name: None,
                            inferred_name: None,
                            params,
                            ret,
                            body,
                            is_arrow: false,
                            is_async: f.r#async,
                            is_generator: f.generator,
                            span: self.span(m.span),
                        })),
                        span: self.span(m.span),
                    };
                    entries.push(match key {
                        Ok(name) => ObjEntry::Named(name, lambda),
                        Err(key) => ObjEntry::Computed(key, lambda, kind),
                    });
                }
                o::ObjectPropertyKind::SpreadProperty(s) => {
                    entries.push(ObjEntry::Spread(self.expr(&s.argument)?));
                }
            }
        }
        Some(ExprKind::ObjectComputed(entries))
    }

    /// Lowers an object literal with static keys.
    fn lower_object_plain(&mut self, a: &o::ObjectExpression<'_>) -> Option<ExprKind> {
        let mut props = Vec::new();
        for p in &a.properties {
            match p {
                // (`__proto__: null`: no property.)
                o::ObjectPropertyKind::ObjectProperty(p) if gives_prototype(p) => {
                    if !is_null(&p.value) {
                        self.not_implemented("the prototype of an object literal", p.span);
                        return None;
                    }
                }
                o::ObjectPropertyKind::ObjectProperty(p) => {
                    let name = self.property_key(&p.key)?;
                    let value = self.property_value(&p.key, &p.value)?;
                    props.push((name, value));
                }
                // `m(x) { ... }`: a property holding a function.
                o::ObjectPropertyKind::MethodProperty(m) => {
                    let f = &m.value;
                    if f.type_parameters.is_some() {
                        let name = self.property_key(&m.key)?;
                        let value = self.generic_method(f)?;
                        props.push((name, value));
                        continue;
                    }
                    let is_method = matches!(m.kind, o::ObjectMethodKind::Method);
                    if f.this_param.is_some() || self.describes && is_method {
                        let name = self.property_key(&m.key)?;
                        props.push((name, self.method_with_this(f)?));
                        continue;
                    }
                    // Accessors are recorded as `get#x` / `set#x`.
                    let mut name = self.property_key(&m.key)?;
                    match m.kind {
                        o::ObjectMethodKind::Get => name.name = getter(&name.name),
                        o::ObjectMethodKind::Set => name.name = setter(&name.name),
                        o::ObjectMethodKind::Method => {}
                    }
                    let params = self.params(&f.params)?;
                    let mut ret = match &f.return_type {
                        Some(t) => Some(self.ret_type(&params, &t.type_annotation)?),
                        None => None,
                    };
                    if (f.r#async || f.generator) && ret.is_some() {
                        ret = self.resumable_ret(ret, f.generator, f.r#async, m.span)?;
                    }
                    let body = LambdaBody::Block(self.function_body(f.body.as_ref()?));
                    let lambda = Expr {
                        kind: ExprKind::Lambda(Box::new(Lambda {
                            name: None,
                            inferred_name: None,
                            params,
                            ret,
                            body,
                            is_arrow: false,
                            is_async: f.r#async,
                            is_generator: f.generator,
                            span: self.span(m.span),
                        })),
                        span: self.span(m.span),
                    };
                    props.push((name, lambda));
                }
                // `...value`: recorded under the name `...`.
                o::ObjectPropertyKind::SpreadProperty(s) => {
                    let value = self.expr(&s.argument)?;
                    props.push((self.ident("...", s.span), value));
                }
            }
        }
        Some(ExprKind::Object(props))
    }

    fn call_expr(&mut self, c: &o::CallExpression<'_>) -> Option<ExprKind> {
        if let o::Expression::Identifier(id) = &c.callee {
            if id.name.as_str() == "eval" {
                self.unsupported(
                    codes::EVAL,
                    "`eval` is not supported",
                    "write the code as a normal function; to load scripts at run time, \
                         let the Rust host call `vm.load`",
                    c.span,
                );
                return None;
            }
        }
        if let o::Expression::StaticMemberExpression(m) = &c.callee {
            if let Some(kept) = self.kept_prototype(c, m) {
                return Some(kept);
            }
            if self.check_reflection_call(m) {
                return None;
            }
            let how = m.property.name.as_str();
            // (`f`, or a method of a prototype or a literal, which is that of
            // its class.)
            let is_value = match &m.object {
                o::Expression::Identifier(_) => true,
                o::Expression::StaticMemberExpression(f) => match &f.object {
                    o::Expression::StaticMemberExpression(p) => p.property.name == "prototype",
                    o::Expression::StringLiteral(_)
                    | o::Expression::ArrayExpression(_)
                    | o::Expression::ObjectExpression(_) => true,
                    _ => false,
                },
                _ => false,
            };
            self.calls_values |= is_value && matches!(how, "call" | "apply" | "bind");
        }
        let mut type_args = self.type_args(c.type_arguments.as_deref())?;
        if let ([value], true) = (&mut type_args[..], gives_values(&c.callee)) {
            // (`Object.entries<V>(o)`: of an object with values `V`.)
            let span = self.span(c.span);
            *value = TypeExpr::Generic {
                name: self.ident("Record", c.span),
                args: vec![super::class::named("string", span), value.clone()],
                span,
            };
        }
        let callee = match c.callee.without_parentheses() {
            o::Expression::ArrowFunctionExpression(a) if a.type_parameters.is_some() => {
                self.local_count += 1;
                let q = format!("#gfn#{}", self.local_count);
                let id = self.ident(&q, a.span);
                let decl = self.lower_generic_arrow(id.clone(), a, false)?;
                self.hoisted.push(Item::Function(decl));
                Box::new(Expr {
                    kind: ExprKind::Ident(id),
                    span: self.span(a.span),
                })
            }
            o::Expression::FunctionExpression(f)
                if f.type_parameters.is_some() && f.this_param.is_none() =>
            {
                self.local_count += 1;
                let q = format!("#gfn#{}", self.local_count);
                let id = self.ident(&q, f.span);
                let decl = self.lower_generic_fn_expr(id.clone(), f, false)?;
                self.hoisted.push(Item::Function(decl));
                Box::new(Expr {
                    kind: ExprKind::Ident(id),
                    span: self.span(f.span),
                })
            }
            _ => self.boxed(&c.callee)?,
        };
        let mut args = Vec::new();
        let described = described_argument(&c.callee).unwrap_or(usize::MAX);
        for a in &c.arguments {
            match a {
                o::Argument::SpreadElement(s) => args.push(Expr {
                    kind: ExprKind::Spread(self.boxed(&s.argument)?),
                    span: self.span(s.span),
                }),
                other => {
                    self.describes = args.len() == described;
                    let arg = self.expr(other.to_expression());
                    self.describes = false;
                    args.push(arg?);
                }
            }
        }
        let call = ExprKind::Call {
            optional: c.optional,
            callee,
            type_args,
            args,
        };
        Some(match std::mem::take(&mut self.described) {
            true => described_call(call, self.span(c.span)),
            false => call,
        })
    }

    fn static_member(&mut self, m: &o::StaticMemberExpression<'_>) -> Option<ExprKind> {
        if m.property.name.as_str() == "__proto__" {
            self.prototype(m.span);
            return None;
        }
        if let o::Expression::Identifier(id) = &m.object {
            if id.name.as_str() == "Reflect" {
                self.reflect(m.span);
                return None;
            }
        }
        let mut property = self.ident(m.property.name.as_str(), m.property.span);
        if matches!(m.object, o::Expression::Super(_)) {
            let object = self.locals.static_object(m.object.span().start);
            if let Some(StaticObject::Super(owner)) = object {
                property.name = statics::inherited(owner, &property.name);
            }
        }
        Some(ExprKind::Member {
            object: self.boxed(&m.object)?,
            property,
            optional: m.optional,
        })
    }

    /// The parts of `{ [P in keyof x as N]: e }`: the property, `P`, `x`
    /// and `N` (see `mapped_rewrites`).
    #[allow(clippy::type_complexity)]
    fn mapped_key<'a, 'b>(
        &self,
        a: &'b o::ObjectExpression<'a>,
    ) -> Option<(
        &'b o::ObjectProperty<'a>,
        &'b o::IdentifierReference<'a>,
        &'b o::Expression<'a>,
        Option<&'b o::TSType<'a>>,
    )> {
        if self.mapped_keyof.is_empty() || a.properties.len() != 1 {
            return None;
        }
        let o::ObjectPropertyKind::ObjectProperty(p) = &a.properties[0] else {
            return None;
        };
        let key = p.key.as_expression()?;
        let (bin, as_name) = match key {
            o::Expression::TSAsExpression(t) => (&t.expression, Some(&t.type_annotation)),
            other => (other, None),
        };
        let o::Expression::BinaryExpression(b) = bin else {
            return None;
        };
        if b.operator != o::BinaryOperator::In {
            return None;
        }
        let o::Expression::Identifier(param) = &b.left else {
            return None;
        };
        let (right, as_name) = match (&b.right, as_name) {
            (o::Expression::TSAsExpression(t), None) => (&t.expression, Some(&t.type_annotation)),
            (r, n) => (r, n),
        };
        let o::Expression::UnaryExpression(u) = right else {
            return None;
        };
        if u.operator != o::UnaryOperator::Void || !self.mapped_keyof.contains(&u.span.start) {
            return None;
        }
        Some((p, param, &u.argument, as_name))
    }

    pub(super) fn computed_member(&mut self, m: &o::ComputedMemberExpression<'_>) -> Option<Expr> {
        // `o[Symbol.dispose]`, `o[Symbol.asyncDispose]`, `o[Symbol.iterator]`,
        // `o[Symbol.asyncIterator]`, `o[Symbol.toStringTag]`.
        if let o::Expression::StaticMemberExpression(sym) = &m.expression {
            if let Some(name) = well_known_symbol(sym) {
                return Some(Expr {
                    kind: ExprKind::Member {
                        object: self.boxed(&m.object)?,
                        property: self.ident(name, sym.span),
                        optional: m.optional,
                    },
                    span: self.span(m.span),
                });
            }
        }
        // `o["name"]` is `o.name` (also for names that are not identifiers).
        if let o::Expression::StringLiteral(s) = &m.expression {
            if let Some(name) = s.value.as_str() {
                return Some(Expr {
                    kind: ExprKind::Member {
                        object: self.boxed(&m.object)?,
                        property: self.ident(name, s.span),
                        optional: m.optional,
                    },
                    span: self.span(m.span),
                });
            }
        }
        Some(Expr {
            kind: ExprKind::Index {
                object: self.boxed(&m.object)?,
                index: self.boxed(&m.expression)?,
                optional: m.optional,
            },
            span: self.span(m.span),
        })
    }

    /// `obj.name` used as an assignment target.
    pub(super) fn member_target(&mut self, m: &o::StaticMemberExpression<'_>) -> Option<Expr> {
        let modifies_prototype = m.property.name.as_str() == "__proto__"
            || matches!(&m.object, o::Expression::StaticMemberExpression(inner)
                if inner.property.name.as_str() == "prototype"
                    && !matches!(&inner.object, o::Expression::Identifier(c)
                        if !PROTO_CLASSES.contains(&c.name.as_str())));
        if modifies_prototype {
            self.prototype(m.span);
            return None;
        }
        if m.optional {
            self.not_implemented("optional chaining", m.span);
            return None;
        }
        let mut object = self.boxed(&m.object)?;
        // (Sets the property of `this`.)
        if self.static_this && matches!(object.kind, ExprKind::Super) {
            self.static_this_used = true;
            object.kind =
                ExprKind::Ident(self.ident(crate::syntax::ast::STATIC_THIS, m.object.span()));
        }
        Some(Expr {
            kind: ExprKind::Member {
                object,
                property: self.ident(m.property.name.as_str(), m.property.span),
                optional: false,
            },
            span: self.span(m.span),
        })
    }

    /// `obj.#name` (including optional chaining `obj?.#name`).
    pub(super) fn private_member(&mut self, m: &o::PrivateFieldExpression<'_>) -> Option<Expr> {
        Some(Expr {
            kind: ExprKind::Member {
                object: self.boxed(&m.object)?,
                property: self.ident(&format!("#{}", m.field.name.as_str()), m.field.span),
                optional: m.optional,
            },
            span: self.span(m.span),
        })
    }

    /// `Object.setPrototypeOf(this, new.target.prototype)` in a constructor,
    /// and with the prototype of its own class: the prototype the object has.
    fn kept_prototype(
        &mut self,
        c: &o::CallExpression<'_>,
        m: &o::StaticMemberExpression<'_>,
    ) -> Option<ExprKind> {
        let class = self.in_ctor.clone()?;
        let is_set = matches!(&m.object, o::Expression::Identifier(o) if o.name == "Object")
            && m.property.name == "setPrototypeOf";
        let [o::Argument::ThisExpression(_), o::Argument::StaticMemberExpression(p)] =
            c.arguments.as_slice()
        else {
            return None;
        };
        if !is_set || p.property.name != "prototype" {
            return None;
        }
        let span = self.span(c.span);
        let e = |kind| Box::new(Expr { kind, span });
        match &p.object {
            o::Expression::NewTarget(_) => Some(ExprKind::This),
            // (An object of a subclass would become one of this class.)
            o::Expression::Identifier(id) if id.name == class.as_str() => {
                let of = self.expr(&p.object)?;
                let own = ExprKind::Member {
                    object: e(ExprKind::This),
                    property: Ident {
                        name: "constructor".into(),
                        span,
                    },
                    optional: false,
                };
                let same = ExprKind::Binary {
                    op: BinaryOp::Eq,
                    lhs: e(own),
                    rhs: Box::new(of),
                };
                let check = ExprKind::Call {
                    callee: e(ExprKind::Ident(Ident::prelude("__keepsPrototype", span))),
                    type_args: Vec::new(),
                    args: vec![*e(same)],
                    optional: false,
                };
                Some(ExprKind::Comma(vec![*e(check), *e(ExprKind::This)]))
            }
            _ => None,
        }
    }

    /// Reports calls such as `Object.setPrototypeOf`. Returns true when a
    /// diagnostic was emitted.
    fn check_reflection_call(&mut self, m: &o::StaticMemberExpression<'_>) -> bool {
        let o::Expression::Identifier(obj) = &m.object else {
            return false;
        };
        match (obj.name.as_str(), m.property.name.as_str()) {
            ("Object", "setPrototypeOf") => self.prototype(m.span),
            _ => return false,
        }
        true
    }

    pub(super) fn prototype(&mut self, s: oxc_span::Span) {
        self.unsupported(
            codes::PROTOTYPE,
            "modifying a prototype at run time is not supported",
            "use inheritance or composition, or declare the behavior as a field of function type",
            s,
        );
    }

    fn reflect(&mut self, s: oxc_span::Span) {
        self.unsupported(
            codes::REFLECTION,
            "`Reflect` is not supported",
            "access the members directly",
            s,
        );
    }
}

/// Whether `e` is made of names, `a.b[0][k]`: evaluating it has no effects.
fn is_path(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Ident(_) | ExprKind::This | ExprKind::Str(_) | ExprKind::Number { .. } => true,
        ExprKind::Member { object, .. } => is_path(object),
        ExprKind::Index { object, index, .. } => is_path(object) && is_path(index),
        ExprKind::NonNull(x) => is_path(x),
        _ => false,
    }
}

/// The string of `units`; one with surrogates that are no pairs, which the
/// program's text cannot have, is made by `String.fromCharCode`.
fn string(units: impl Iterator<Item = u16>, span: Span) -> ExprKind {
    let units: Vec<u16> = units.collect();
    if let Ok(s) = String::from_utf16(&units) {
        return ExprKind::Str(s);
    }
    let ident = |name: &str| Ident {
        name: name.into(),
        span,
    };
    let string = Expr {
        kind: ExprKind::Ident(ident("String")),
        span,
    };
    let number = |unit: u16| Expr {
        kind: ExprKind::Number {
            value: f64::from(unit),
            is_int: true,
        },
        span,
    };
    let callee = Expr {
        kind: ExprKind::Member {
            object: Box::new(string),
            property: ident("fromCharCode"),
            optional: false,
        },
        span,
    };
    ExprKind::Call {
        optional: false,
        callee: Box::new(callee),
        type_args: Vec::new(),
        args: units.into_iter().map(number).collect(),
    }
}

/// `call` of `Object.defineProperty(o, ...)` with functions that use `this`:
/// `(() => { const #this = o; return Object.defineProperty(#this, ...); })()`.
fn described_call(mut call: ExprKind, span: Span) -> ExprKind {
    let name = Ident {
        name: "#this".into(),
        span,
    };
    let mut stmts = Vec::new();
    if let ExprKind::Call { args, .. } = &mut call {
        let this = Expr {
            kind: ExprKind::Ident(name.clone()),
            span,
        };
        let object = std::mem::replace(&mut args[0], this);
        stmts.push(StmtKind::Let {
            kind: LetKind::Const,
            name,
            ty: None,
            init: Some(object),
        });
    }
    stmts.push(StmtKind::Return(Some(Expr { kind: call, span })));
    let stmts: Vec<Stmt> = stmts.into_iter().map(|kind| Stmt { kind, span }).collect();
    let stmts = stmts.into();
    super::class::run(Block { stmts, span }, None).kind
}

/// Whether `p` of an object literal is its prototype, `__proto__: x`.
fn gives_prototype(p: &o::ObjectProperty<'_>) -> bool {
    let named = match &p.key {
        o::PropertyKey::StaticIdentifier(id) => id.name == "__proto__",
        o::PropertyKey::StringLiteral(s) => s.value == "__proto__",
        _ => false,
    };
    named && !p.shorthand
}

/// Whether `e` is `null`, of whatever type.
fn is_null(e: &o::Expression<'_>) -> bool {
    match e {
        o::Expression::NullLiteral(_) => true,
        o::Expression::TSAsExpression(a) => is_null(&a.expression),
        o::Expression::ParenthesizedExpression(a) => is_null(&a.expression),
        _ => false,
    }
}

/// The name of the function of `Object` that `callee` is.
fn of_object<'a>(callee: &'a o::Expression<'_>) -> Option<&'a str> {
    let o::Expression::StaticMemberExpression(m) = callee else {
        return None;
    };
    let of_object = matches!(&m.object, o::Expression::Identifier(id) if id.name == "Object");
    of_object.then_some(m.property.name.as_str())
}

/// Whether `callee` gives the values of an object: `Object.values`, `entries`.
fn gives_values(callee: &o::Expression<'_>) -> bool {
    matches!(of_object(callee), Some("values" | "entries"))
}

/// Which argument of a call of `callee` describes properties.
fn described_argument(callee: &o::Expression<'_>) -> Option<usize> {
    match of_object(callee)? {
        "defineProperty" => Some(2),
        "defineProperties" => Some(1),
        _ => None,
    }
}
