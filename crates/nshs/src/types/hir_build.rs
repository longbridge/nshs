//! Making HIR expressions.

use crate::{
    diagnostics::Span,
    hir::{self as hir, Const, ExprKind, Ty},
};

/// `e`, or the `any` value where one of type `never` is (see
/// [`ExprKind::Impossible`]).
pub(crate) fn possible(e: hir::Expr) -> hir::Expr {
    match e.kind {
        ExprKind::Impossible(x) => *x,
        _ => e,
    }
}

pub(crate) fn mk(kind: ExprKind, ty: Ty, span: Span) -> hir::Expr {
    hir::Expr { kind, ty, span }
}

/// What stands for an expression with an error, which was reported.
pub(crate) fn error_expr(span: Span) -> hir::Expr {
    mk(ExprKind::Const(Const::Bool(false)), Ty::Error, span)
}

/// `value`, as a `ty`, after `stmts` have run. (With no `stmts` it still is
/// an expression of its own: one of another static type.)
pub(crate) fn seq(stmts: Vec<hir::Stmt>, value: hir::Expr, ty: Ty, span: Span) -> hir::Expr {
    let value = Box::new(value);
    mk(ExprKind::Seq { stmts, value }, ty, span)
}
