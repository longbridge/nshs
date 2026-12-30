//! Members named by a constant: `class A { [key] = 1; [NAME]() {} }` with
//! `const key = Symbol()` and `const NAME = "run"`.
//!
//! The lowering names such a member after the constant ([`COMPUTED_KEY`]);
//! before a module is checked, these names become those of the constants'
//! values: a string's own, or that of the symbol, which reads (`o[key]`)
//! know it by too (see `Checker::static_prop_key`).

use crate::{
    diagnostics::{
        names::{registered_symbol_name, symbol_name, MemberName},
        Span,
    },
    syntax::ast::{self, COMPUTED_KEY},
    types::constants::Constants,
};

/// The name of the property that the symbol of constant `name`, which is
/// `init`, is the key of.
pub(crate) fn symbol_key(name: &str, init: Option<&ast::Expr>) -> String {
    if let Some(key) = init.and_then(registered) {
        return registered_symbol_name(key);
    }
    let description = init.and_then(|e| match &e.kind {
        ast::ExprKind::Call { args, .. } => match &args.first()?.kind {
            ast::ExprKind::Str(text) => Some(text.to_string()),
            _ => None,
        },
        _ => None,
    });
    symbol_name(name, &description.unwrap_or_default())
}

/// The name of the properties of constant `name`, `Symbol(...)`.
pub(crate) fn unique_symbol_key(name: &str, init: &ast::Expr) -> Option<String> {
    let ast::ExprKind::Call { callee, .. } = &init.kind else {
        return None;
    };
    matches!(&callee.kind, ast::ExprKind::Ident(f) if f.name == "Symbol")
        .then(|| symbol_key(name, Some(init)))
}

/// `Symbol.for("key")`: its key.
pub(crate) fn registered(e: &ast::Expr) -> Option<&str> {
    let ast::ExprKind::Call { callee, args, .. } = &e.kind else {
        return None;
    };
    let ast::ExprKind::Member {
        object, property, ..
    } = &callee.kind
    else {
        return None;
    };
    match (&object.kind, args.as_slice()) {
        (
            ast::ExprKind::Ident(o),
            [ast::Expr {
                kind: ast::ExprKind::Str(key),
                ..
            }],
        ) if o.name == "Symbol" && property.name == "for" => Some(key),
        _ => None,
    }
}

/// `module` with its members named by constants under the names those stand
/// for (`None` when it has none), and the names that are no constant's.
pub(crate) fn resolve(module: &ast::Module) -> Option<(ast::Module, Vec<(String, Span)>)> {
    let mut named = false;
    let mut module_ = None;
    for item in &module.items {
        let mut seen = |name: &ast::Ident| named |= key_part(&name.name).is_some();
        match item {
            ast::Item::Class(c) => {
                c.fields.iter().for_each(|f| seen(&f.name));
                c.methods.iter().for_each(|m| seen(&m.name));
            }
            ast::Item::Interface(i) => i.members.iter().filter_map(sig_name).for_each(seen),
            ast::Item::TypeAlias {
                ty: ast::TypeExpr::Object(sigs, _),
                ..
            } => sigs.iter().filter_map(sig_name).for_each(seen),
            _ => {}
        }
    }
    if named {
        module_ = Some(rename(module));
    }
    module_
}

fn rename(module: &ast::Module) -> (ast::Module, Vec<(String, Span)>) {
    let keys = Constants::of(module);
    let mut unknown = Vec::new();
    let mut out = module.clone();
    for item in &mut out.items {
        let ns = match &*item {
            ast::Item::Class(c) => ns_of(&c.name.name),
            ast::Item::Interface(i) => ns_of(&i.name.name),
            ast::Item::TypeAlias { name, .. } => ns_of(&name.name),
            _ => continue,
        }
        .to_string();
        let mut set = |name: &mut ast::Ident| {
            let Some((before, key, after)) = key_part(&name.name) else {
                return;
            };
            match keys.key(&ns, key) {
                Some(value) => name.name = format!("{before}{value}{after}"),
                None => unknown.push((key.to_string(), name.span)),
            }
        };
        match item {
            ast::Item::Class(c) => {
                c.fields.iter_mut().for_each(|f| set(&mut f.name));
                c.methods.iter_mut().for_each(|m| set(&mut m.name));
            }
            ast::Item::Interface(i) => i.members.iter_mut().filter_map(sig_name_mut).for_each(set),
            ast::Item::TypeAlias {
                ty: ast::TypeExpr::Object(sigs, _),
                ..
            } => sigs.iter_mut().filter_map(sig_name_mut).for_each(set),
            _ => {}
        }
    }
    (out, unknown)
}

/// `sigs`, the members of an object type written in namespace `ns`, with
/// those named by constants under the names these stand for (`None` when
/// there are none).
pub(crate) fn named(
    module: &ast::Module,
    ns: &str,
    sigs: &[ast::MemberSig],
) -> Option<Vec<ast::MemberSig>> {
    let by_constant = |s: &ast::MemberSig| sig_name(s).is_some_and(|n| key_part(&n.name).is_some());
    if !sigs.iter().any(by_constant) {
        return None;
    }
    let keys = Constants::of(module);
    let mut sigs = sigs.to_vec();
    for name in sigs.iter_mut().filter_map(sig_name_mut) {
        let value = key_part(&name.name)
            .and_then(|(before, key, after)| Some((before, keys.key(ns, key)?, after)));
        if let Some((before, value, after)) = value {
            name.name = format!("{before}{value}{after}");
        }
    }
    Some(sigs)
}

/// The constant member name `name` is of, and what is around it (`get#`).
fn key_part(name: &str) -> Option<(&str, &str, &str)> {
    let bare = name.method_of().unwrap_or(name);
    let bare = bare.accessor_of().unwrap_or(bare);
    let key = bare.strip_prefix(COMPUTED_KEY)?;
    let at = name.find(COMPUTED_KEY)?;
    Some((
        &name[..at],
        key,
        &name[at + COMPUTED_KEY.len() + key.len()..],
    ))
}

fn sig_name(s: &ast::MemberSig) -> Option<&ast::Ident> {
    match s {
        ast::MemberSig::Property { name, .. } | ast::MemberSig::Method { name, .. } => Some(name),
        _ => None,
    }
}

fn sig_name_mut(s: &mut ast::MemberSig) -> Option<&mut ast::Ident> {
    match s {
        ast::MemberSig::Property { name, .. } | ast::MemberSig::Method { name, .. } => Some(name),
        _ => None,
    }
}

pub(crate) fn ns_of(name: &str) -> &str {
    name.rfind('.').map_or("", |i| &name[..i])
}

/// The property name constant `name`, which is `init`, stands for.
pub(crate) fn key_of(name: &str, init: &ast::Expr) -> Option<String> {
    match &init.kind {
        ast::ExprKind::Str(s) => Some(s.to_string()),
        ast::ExprKind::ConstAssert(inner) => key_of(name, inner),
        ast::ExprKind::Call { callee, .. } => {
            let symbol = match &callee.kind {
                ast::ExprKind::Ident(f) => f.name == "Symbol",
                _ => registered(init).is_some(),
            };
            symbol.then(|| symbol_key(name, Some(init)))
        }
        _ => None,
    }
}
