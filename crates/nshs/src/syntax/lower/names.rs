//! Names: exported, qualified and computed ones.

use oxc_ast::ast as o;
use oxc_span::GetSpan;

use super::Lowerer;
use crate::{diagnostics::names::number_text, syntax::ast::*};

/// `a.b.c` (identifiers only) as the dotted name `"a.b.c"`.
pub(super) fn dotted(e: &o::Expression<'_>) -> Option<String> {
    match e {
        o::Expression::Identifier(i) => Some(i.name.to_string()),
        o::Expression::StaticMemberExpression(m) if !m.optional => {
            Some(format!("{}.{}", dotted(&m.object)?, m.property.name))
        }
        _ => None,
    }
}

/// The member name of a well-known symbol (`Symbol.iterator` is
/// `@@iterator`, ...).
pub(super) fn well_known_symbol(m: &o::StaticMemberExpression<'_>) -> Option<&'static str> {
    if !matches!(&m.object, o::Expression::Identifier(i) if i.name == "Symbol") {
        return None;
    }
    Some(match m.property.name.as_str() {
        "iterator" => "@@iterator",
        "asyncIterator" => "@@asyncIterator",
        "dispose" => "@@dispose",
        "asyncDispose" => "@@asyncDispose",
        "toStringTag" => "@@toStringTag",
        "toPrimitive" => "@@toPrimitive",
        "hasInstance" => "@@hasInstance",
        _ => return None,
    })
}

/// Whether `ns` is the namespace of a whole module (an imported file or an
/// ambient module), whose imports and exports are allowed.
pub(super) fn is_module_ns(ns: &str) -> bool {
    ns.starts_with("#m") && !ns.contains('.')
}

pub(super) fn dotted_type(n: &o::TSTypeName<'_>) -> Option<String> {
    match n {
        o::TSTypeName::IdentifierReference(i) => Some(i.name.to_string()),
        o::TSTypeName::QualifiedName(q) => {
            Some(format!("{}.{}", dotted_type(&q.left)?, q.right.name))
        }
        o::TSTypeName::ThisExpression(_) => None,
    }
}

pub(super) fn export_name(n: &o::ModuleExportName<'_>) -> Option<String> {
    match n {
        o::ModuleExportName::IdentifierName(i) => Some(i.name.to_string()),
        o::ModuleExportName::IdentifierReference(i) => Some(i.name.to_string()),
        o::ModuleExportName::StringLiteral(s) => s.value.as_str().map(str::to_string),
    }
}

pub(super) fn access(a: Option<o::TSAccessibility>) -> Access {
    match a {
        Some(o::TSAccessibility::Private) => Access::Private,
        Some(o::TSAccessibility::Protected) => Access::Protected,
        _ => Access::Public,
    }
}

/// A constant.
enum Constant {
    Text(String),
    Number(f64),
}

impl Constant {
    fn text(self) -> String {
        match self {
            Self::Text(s) => s,
            Self::Number(n) => number_text(n),
        }
    }
}

/// The string that expression `e` of constants is (`"a" + 1`).
pub(super) fn constant_text(e: &o::Expression<'_>) -> Option<String> {
    constant(e).map(Constant::text)
}

fn constant(e: &o::Expression<'_>) -> Option<Constant> {
    Some(match e {
        o::Expression::StringLiteral(s) => Constant::Text(s.value.as_str()?.to_string()),
        o::Expression::NumericLiteral(n) => Constant::Number(n.value),
        o::Expression::ParenthesizedExpression(p) => constant(&p.expression)?,
        o::Expression::TSAsExpression(a) => constant(&a.expression)?,
        o::Expression::UnaryExpression(u) if u.operator == o::UnaryOperator::UnaryNegation => {
            match constant(&u.argument)? {
                Constant::Number(n) => Constant::Number(-n),
                Constant::Text(_) => return None,
            }
        }
        o::Expression::BinaryExpression(b) if b.operator == o::BinaryOperator::Addition => {
            match (constant(&b.left)?, constant(&b.right)?) {
                (Constant::Number(a), Constant::Number(b)) => Constant::Number(a + b),
                (a, b) => Constant::Text(a.text() + &b.text()),
            }
        }
        o::Expression::TemplateLiteral(t) => {
            let mut text = String::new();
            for (i, quasi) in t.quasis.iter().enumerate() {
                text.push_str(quasi.value.cooked.as_ref()?.as_str()?);
                if let Some(e) = t.expressions.get(i) {
                    text.push_str(&constant_text(e)?);
                }
            }
            Constant::Text(text)
        }
        _ => return None,
    })
}

impl Lowerer {
    /// Returns the property key name when it is statically known without
    /// emitting diagnostics; `None` for computed expressions.
    pub(super) fn static_property_key(&self, key: &o::PropertyKey<'_>) -> Option<Ident> {
        match key {
            o::PropertyKey::StaticIdentifier(id) => Some(self.ident(id.name.as_str(), id.span)),
            o::PropertyKey::PrivateIdentifier(id) => {
                Some(self.ident(&format!("#{}", id.name.as_str()), id.span))
            }
            o::PropertyKey::StaticMemberExpression(m) if well_known_symbol(m).is_some() => {
                Some(self.ident(well_known_symbol(m)?, m.span))
            }
            o::PropertyKey::StaticStringLiteral(s) | o::PropertyKey::StringLiteral(s) => {
                s.value.as_str().map(|v| self.ident(v, s.span))
            }
            o::PropertyKey::StaticNumericLiteral(n) | o::PropertyKey::NumericLiteral(n)
                if n.value.fract() == 0.0 && n.value.abs() < 1e21 =>
            {
                Some(self.ident(&format!("{}", n.value as i64), n.span))
            }
            key => {
                let e = key.as_expression()?;
                Some(self.ident(&constant_text(e)?, e.span()))
            }
        }
    }

    pub(super) fn property_key(&mut self, key: &o::PropertyKey<'_>) -> Option<Ident> {
        match key {
            o::PropertyKey::StaticIdentifier(id) => Some(self.ident(id.name.as_str(), id.span)),
            o::PropertyKey::PrivateIdentifier(id) => {
                Some(self.ident(&format!("#{}", id.name.as_str()), id.span))
            }
            // Well-known symbol member names: `[Symbol.iterator]`,
            // `[Symbol.asyncIterator]`, `[Symbol.dispose]`,
            // `[Symbol.asyncDispose]`, `[Symbol.toStringTag]`.
            o::PropertyKey::StaticMemberExpression(m) if well_known_symbol(m).is_some() => {
                Some(self.ident(well_known_symbol(m)?, m.span))
            }
            // `"a-b": v`, `["a"]: v`
            o::PropertyKey::StaticStringLiteral(s) | o::PropertyKey::StringLiteral(s) => {
                match s.value.as_str() {
                    Some(v) => Some(self.ident(v, s.span)),
                    None => {
                        self.not_implemented("member names with lone surrogates", s.span);
                        None
                    }
                }
            }
            // `1: v`: the canonical string form of the number.
            o::PropertyKey::StaticNumericLiteral(n) | o::PropertyKey::NumericLiteral(n)
                if n.value.fract() == 0.0 && n.value.abs() < 1e21 =>
            {
                Some(self.ident(&format!("{}", n.value as i64), n.span))
            }
            // `[key]: v`: of a constant (see `crate::types::symkeys`).
            o::PropertyKey::Identifier(id) => {
                Some(self.ident(&format!("{COMPUTED_KEY}{}", id.name), id.span))
            }
            o::PropertyKey::CallExpression(c) if registered_symbol(c).is_some() => {
                Some(self.ident(&format!("@@for:{}", registered_symbol(c)?), c.span))
            }
            // `[Color.Red]: v`: of an enum's member, or a constant of a
            // namespace.
            o::PropertyKey::StaticMemberExpression(m)
                if matches!(&m.object, o::Expression::Identifier(_)) =>
            {
                let o::Expression::Identifier(object) = &m.object else {
                    unreachable!("just seen")
                };
                let object = self.reference(&object.name, object.span).name;
                let name = format!("{COMPUTED_KEY}{object}.{}", m.property.name);
                Some(self.ident(&name, m.span))
            }
            other => {
                let constant = other.as_expression().and_then(constant_text);
                if constant.is_none() {
                    self.not_implemented("computed or literal member names", other.span());
                }
                Some(self.ident(&constant?, other.span()))
            }
        }
    }
}

/// `Symbol.for("key")`: its key.
fn registered_symbol<'a>(c: &o::CallExpression<'a>) -> Option<&'a str> {
    let o::Expression::StaticMemberExpression(m) = &c.callee else {
        return None;
    };
    let symbol = matches!(&m.object, o::Expression::Identifier(i) if i.name == "Symbol");
    match c.arguments.as_slice() {
        [o::Argument::StringLiteral(s)] if symbol && m.property.name == "for" => s.value.as_str(),
        _ => None,
    }
}
