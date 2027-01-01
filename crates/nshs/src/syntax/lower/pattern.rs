//! Destructuring patterns.

use oxc_ast::ast as o;
use oxc_span::GetSpan;

use super::Lowerer;
use crate::{diagnostics::names::written_name, syntax::ast::*};

impl Lowerer {
    /// A binding pattern (declarations, parameters, `for...of`, `catch`).
    pub(super) fn binding_pattern(&mut self, p: &o::BindingPattern<'_>) -> Option<Pattern> {
        Some(match p {
            o::BindingPattern::BindingIdentifier(id) => {
                if id.name.as_str() == "arguments" {
                    self.arguments(id.span);
                }
                Pattern::Target(Expr {
                    kind: ExprKind::Ident(self.ident(id.name.as_str(), id.span)),
                    span: self.span(id.span),
                })
            }
            o::BindingPattern::ArrayPattern(a) => {
                let mut elems = Vec::new();
                for e in &a.elements {
                    elems.push(match e.as_binding_pattern() {
                        Some(e) => Some(self.binding_elem(e)?),
                        None => None,
                    });
                }
                let rest = match &a.rest {
                    Some(r) => Some(Box::new(self.binding_pattern(&r.argument)?)),
                    None => None,
                };
                Pattern::Array {
                    elems,
                    rest,
                    span: self.span(a.span),
                }
            }
            o::BindingPattern::ObjectPattern(o) => {
                let mut props = Vec::new();
                for p in &o.properties {
                    let (name, key) = self.pattern_key(&p.key)?;
                    let elem = self.binding_elem(&p.value)?;
                    props.push((name, PatElem { key, ..elem }));
                }
                let rest = match &o.rest {
                    Some(r) => Some(Box::new(self.binding_pattern(&r.argument)?)),
                    None => None,
                };
                Pattern::Object {
                    props,
                    rest,
                    span: self.span(o.span),
                }
            }
            o::BindingPattern::AssignmentPattern(a) => {
                self.not_implemented("a default value here", a.span);
                return None;
            }
        })
    }

    /// The name of a property in an object pattern, and its key when that is
    /// only known once it runs (`{ [id]: v }`).
    fn pattern_key(&mut self, key: &o::PropertyKey<'_>) -> Option<(Ident, Option<Box<Expr>>)> {
        if let Some(name) = self.static_property_key(key) {
            return Some((name, None));
        }
        let Some(e) = key.as_expression() else {
            return Some((self.property_key(key)?, None));
        };
        let name = self.ident(PATTERN_KEY, e.span());
        Some((name, Some(Box::new(self.expr(e)?))))
    }

    fn binding_elem(&mut self, p: &o::BindingPattern<'_>) -> Option<PatElem> {
        match p {
            o::BindingPattern::AssignmentPattern(a) => Some(PatElem {
                key: None,
                pattern: self.binding_pattern(&a.left)?,
                default: Some(self.expr(&a.right)?),
            }),
            other => Some(PatElem {
                key: None,
                pattern: self.binding_pattern(other)?,
                default: None,
            }),
        }
    }

    /// An assignment target: an assignable expression or a pattern.
    pub(super) fn assign_target(&mut self, t: &o::AssignmentTarget<'_>) -> Option<Pattern> {
        Some(match t {
            o::AssignmentTarget::AssignmentTargetIdentifier(id) => Pattern::Target(Expr {
                kind: ExprKind::Ident(self.ident(id.name.as_str(), id.span)),
                span: self.span(id.span),
            }),
            o::AssignmentTarget::StaticMemberExpression(m) => {
                Pattern::Target(self.member_target(m)?)
            }
            o::AssignmentTarget::PrivateFieldExpression(m) => {
                Pattern::Target(self.private_member(m)?)
            }
            o::AssignmentTarget::ComputedMemberExpression(m) => {
                Pattern::Target(self.computed_member(m)?)
            }
            o::AssignmentTarget::ArrayAssignmentTarget(a) => {
                let mut elems = Vec::new();
                for e in &a.elements {
                    elems.push(match e.as_assignment_target_maybe_default() {
                        Some(e) => Some(self.assign_elem(e)?),
                        None => None,
                    });
                }
                let rest = match &a.rest {
                    Some(r) => Some(Box::new(self.assign_target(&r.target)?)),
                    None => None,
                };
                Pattern::Array {
                    elems,
                    rest,
                    span: self.span(a.span),
                }
            }
            o::AssignmentTarget::ObjectAssignmentTarget(o) => {
                let mut props = Vec::new();
                for p in &o.properties {
                    match p {
                        o::AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(i) => {
                            let key = self.ident(i.binding.name.as_str(), i.binding.span);
                            let default = match &i.init {
                                Some(e) => Some(self.expr(e)?),
                                None => None,
                            };
                            let target = Expr {
                                kind: ExprKind::Ident(key.clone()),
                                span: key.span,
                            };
                            let key = self.ident(written_name(&key.name), i.binding.span);
                            props.push((
                                key,
                                PatElem {
                                    key: None,
                                    pattern: Pattern::Target(target),
                                    default,
                                },
                            ));
                        }
                        o::AssignmentTargetProperty::AssignmentTargetPropertyProperty(p) => {
                            let (name, key) = self.pattern_key(&p.name)?;
                            let elem = self.assign_elem(&p.binding)?;
                            props.push((name, PatElem { key, ..elem }));
                        }
                    }
                }
                let rest = match &o.rest {
                    Some(r) => Some(Box::new(self.assign_target(&r.target)?)),
                    None => None,
                };
                Pattern::Object {
                    props,
                    rest,
                    span: self.span(o.span),
                }
            }
            // (What `a! = v` asserts only matters to an operator reading
            // `a`, see `lower_assign`.)
            o::AssignmentTarget::TSNonNullExpression(n) => {
                Pattern::Target(self.expr(&n.expression)?)
            }
            other => {
                self.not_implemented("this assignment target", other.span());
                return None;
            }
        })
    }

    fn assign_elem(&mut self, e: &o::AssignmentTargetMaybeDefault<'_>) -> Option<PatElem> {
        match e {
            o::AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(d) => Some(PatElem {
                key: None,
                pattern: self.assign_target(&d.binding)?,
                default: Some(self.expr(&d.init)?),
            }),
            other => match other.as_assignment_target() {
                Some(t) => Some(PatElem {
                    key: None,
                    pattern: self.assign_target(t)?,
                    default: None,
                }),
                None => {
                    self.not_implemented("this assignment target", other.span());
                    None
                }
            },
        }
    }

    /// `const <pattern> = name;`
    pub(super) fn destructure_stmt(
        &mut self,
        kind: LetKind,
        pattern: Pattern,
        name: &Ident,
    ) -> Stmt {
        Stmt {
            kind: StmtKind::LetPattern {
                kind,
                pattern,
                ty: None,
                init: Expr {
                    kind: ExprKind::Ident(name.clone()),
                    span: name.span,
                },
            },
            span: name.span,
        }
    }
}
