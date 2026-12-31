//! The names functions get from where they are written (ECMAScript's
//! NamedEvaluation): `const g = () => {}` is named `g`, a property's or
//! field's function as the property ([`Lambda::inferred_name`]).

use crate::{
    diagnostics::names::MemberName,
    syntax::{
        ast::*,
        expando::SELF_PREFIX,
        visit::{
            walk_class, walk_expr, walk_module, walk_param, walk_pattern, walk_stmt, VisitMut,
        },
    },
};

/// Names the functions of `m`.
pub fn infer(m: &mut Module) {
    walk_module(&mut Names, m);
}

struct Names;

/// Names `value`, if it is a function without a name of its own.
fn name(value: &mut Expr, to: &str) {
    match &mut value.kind {
        ExprKind::Lambda(l) if l.name.is_none() && l.inferred_name.is_none() => {
            l.inferred_name = Some(to.to_string());
        }
        // (Of the types only JavaScript does not see: `(() => 1) as F`.)
        ExprKind::As { expr, .. } | ExprKind::Satisfies { expr, .. } => name(expr, to),
        ExprKind::NonNull(expr) => name(expr, to),
        // (An expando: its function is that of the variable.)
        ExprKind::Object(props) => match props.first_mut() {
            Some((key, call)) if key.name == CALL_MEMBER => name(call, to),
            _ => {}
        },
        _ => {}
    }
}

/// Names `value`, assigned to `target`.
fn name_as(value: &mut Expr, target: &Expr) {
    if let ExprKind::Ident(id) = &target.kind {
        let id = id.name.strip_prefix(SELF_PREFIX).unwrap_or(&id.name);
        name(value, id);
    }
}

fn name_property(value: &mut Expr, key: &str) {
    match (key.getter_of(), key.setter_of()) {
        (Some(p), _) => name(value, &format!("get {p}")),
        (_, Some(p)) => name(value, &format!("set {p}")),
        _ => name(value, key),
    }
}

impl VisitMut for Names {
    fn visit_class(&mut self, c: &mut ClassDecl) {
        for f in &mut c.fields {
            if let Some(init) = &mut f.init {
                name(init, &f.name.name);
            }
        }
        walk_class(self, c);
    }

    fn visit_param(&mut self, p: &mut Param) {
        if let Some(d) = &mut p.default {
            name(d, &p.name.name);
        }
        walk_param(self, p);
    }

    fn visit_stmt(&mut self, s: &mut Stmt) {
        if let StmtKind::Let {
            name: id,
            init: Some(init),
            ..
        } = &mut s.kind
        {
            let local = id.name.rsplit('.').next().unwrap_or(&id.name);
            name(init, local);
        }
        walk_stmt(self, s);
    }

    fn visit_pattern(&mut self, p: &mut Pattern) {
        let elems: Vec<&mut PatElem> = match p {
            Pattern::Target(_) => Vec::new(),
            Pattern::Array { elems, .. } => elems.iter_mut().flatten().collect(),
            Pattern::Object { props, .. } => props.iter_mut().map(|(_, el)| el).collect(),
        };
        for el in elems {
            if let (Pattern::Target(target), Some(d)) = (&el.pattern, &mut el.default) {
                name_as(d, target);
            }
        }
        walk_pattern(self, p);
    }

    fn visit_expr(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Assign { target, value, .. } => name_as(value, target),
            ExprKind::Object(props) => {
                for (key, value) in props {
                    name_property(value, &key.name);
                }
            }
            ExprKind::ObjectComputed(entries) => {
                for entry in entries {
                    if let ObjEntry::Named(key, value) = entry {
                        name_property(value, &key.name);
                    }
                }
            }
            _ => {}
        }
        walk_expr(self, e);
    }
}
