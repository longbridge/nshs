//! Object literals with members named at run time whose values need the
//! object: accessors (`get [key]() { … }`), and methods that use `this`.
//! The object is made first, then given its properties in order.

use nshs_diagnostics::{codes, names::MemberName, Diagnostic, Span};
use nshs_hir as hir;
use nshs_hir::Ty;
use nshs_syntax::ast::{self, EntryKind, ObjEntry};

use crate::{
    hir_build::{error_expr, seq},
    objthis, Checker, FnCtx,
};

fn expr(kind: ast::ExprKind, span: Span) -> ast::Expr {
    ast::Expr { kind, span }
}

fn prelude_call(name: &str, args: Vec<ast::Expr>, span: Span) -> ast::Expr {
    let callee = ast::ExprKind::Ident(ast::Ident::prelude(name, span));
    let call = ast::ExprKind::Call {
        callee: Box::new(expr(callee, span)),
        type_args: Vec::new(),
        args,
        optional: false,
    };
    expr(call, span)
}

/// `value` with the `this` of its own (of a method or an accessor) as the
/// variable `object`; whether it has one.
fn with_this(value: &ast::Expr, object: &str) -> (ast::Expr, bool) {
    let mut value = value.clone();
    let mut found = false;
    if let ast::ExprKind::Lambda(l) = &mut value.kind {
        if let (false, ast::LambdaBody::Block(b)) = (l.is_arrow, &mut l.body) {
            found = objthis::replace_this(&mut b.stmts, object);
        }
    }
    (value, found)
}

/// Where `entry` is, if it is an accessor.
fn accessor_at(entry: &ObjEntry) -> Option<Span> {
    match entry {
        ObjEntry::Named(k, _) if k.name.is_accessor() => Some(k.span),
        ObjEntry::Computed(k, _, EntryKind::Getter | EntryKind::Setter) => Some(k.span),
        _ => None,
    }
}

/// Whether the value of `entry` needs the object it is of.
fn needs_object(entry: &ObjEntry) -> bool {
    accessor_at(entry).is_some()
        || match entry {
            ObjEntry::Named(_, v) | ObjEntry::Computed(_, v, _) => with_this(v, "#this").1,
            ObjEntry::Spread(_) => false,
        }
}

/// Gives `object`, a variable, the property (or properties) of `entry`.
pub(super) fn put(object: &ast::Expr, entry: &ObjEntry, span: Span) -> ast::Expr {
    let ast::ExprKind::Ident(variable) = &object.kind else {
        unreachable!("the object is in a variable");
    };
    let text = |s: &str| expr(ast::ExprKind::Str(s.into()), span);
    let accessor = |key: ast::Expr, value: &ast::Expr, setter: bool| {
        let value = with_this(value, &variable.name).0;
        let setter = expr(ast::ExprKind::Bool(setter), span);
        prelude_call(
            "__putAccessor",
            vec![object.clone(), key, value, setter],
            span,
        )
    };
    let (target, value) = match entry {
        ObjEntry::Named(k, v) if k.name.is_accessor() => {
            let name = k.name.accessor_of().expect("just seen");
            return accessor(text(name), v, k.name.is_setter());
        }
        ObjEntry::Computed(k, v, kind @ (EntryKind::Getter | EntryKind::Setter)) => {
            return accessor(k.clone(), v, *kind == EntryKind::Setter);
        }
        ObjEntry::Spread(v) => {
            let none = expr(ast::ExprKind::Array(Vec::new()), span);
            return prelude_call("__spreadInto", vec![object.clone(), v.clone(), none], span);
        }
        ObjEntry::Named(k, v) => {
            let member = ast::ExprKind::Member {
                object: Box::new(object.clone()),
                property: k.clone(),
                optional: false,
            };
            (member, v)
        }
        ObjEntry::Computed(k, v, EntryKind::Value) => {
            let index = ast::ExprKind::Index {
                object: Box::new(object.clone()),
                index: Box::new(k.clone()),
                optional: false,
            };
            (index, v)
        }
    };
    let assign = ast::ExprKind::Assign {
        op: None,
        target: Box::new(expr(target, span)),
        value: Box::new(with_this(value, &variable.name).0),
    };
    expr(assign, span)
}

impl Checker<'_> {
    /// The error of an accessor in a literal of the dictionary type `ty`.
    pub(crate) fn accessor_in_dict(&mut self, ty: Ty, at: Span) -> hir::Expr {
        let help = "give the object the type `any`, or an object type that names the property";
        self.diags.push(
            Diagnostic::error(
                codes::NOT_IMPLEMENTED,
                format!("a `{ty}` holds values, not accessors"),
            )
            .with_span(at)
            .with_help(help),
        );
        error_expr(at)
    }

    /// A dictionary literal some of whose values need the object: of the
    /// expected dictionary type, else an object of type `any`.
    pub(super) fn ordered_dict(
        &mut self,
        ctx: &mut FnCtx,
        entries: &[ObjEntry],
        expected: Option<Ty>,
        span: Span,
    ) -> Option<hir::Expr> {
        if !entries.iter().any(needs_object) {
            return None;
        }
        let expected = expected.map_or(Vec::new(), |t| t.members());
        let mut dicts = expected.into_iter().filter(|t| t.dict_value().is_some());
        let ty = match (dicts.next(), dicts.next()) {
            (Some(ty), None) => ty,
            _ => Ty::Any,
        };
        if ty != Ty::Any {
            if let Some(at) = entries.iter().find_map(accessor_at) {
                return Some(self.accessor_in_dict(ty, at));
            }
        }
        let empty = expr(ast::ExprKind::Object(Vec::new()), span);
        let empty = self.check_expr_coerce(ctx, &empty, ty);
        let mut stmts = Vec::new();
        let object = self.bind_temp(ctx, empty, &mut stmts);
        for entry in entries {
            let put = self.check_expr(ctx, &put(&object, entry, span), None);
            stmts.push(hir::Stmt::Expr(put));
        }
        let value = self.check_expr(ctx, &object, None);
        Some(seq(stmts, value, ty, span))
    }
}
