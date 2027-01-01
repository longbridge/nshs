//! The syntax that [`super::methods`] and [`super::prototypes`] make of
//! methods.

use crate::{diagnostics::Span, syntax::ast::*};

pub(super) fn expr(kind: ExprKind, span: Span) -> Expr {
    Expr { kind, span }
}

pub(super) fn ident(name: &str, span: Span) -> Ident {
    let name = name.to_owned();
    Ident { name, span }
}

pub(super) fn name_of(name: &str, span: Span) -> Expr {
    expr(ExprKind::Ident(ident(name, span)), span)
}

/// The class `name` in its own members.
pub(super) fn itself(name: &str, span: Span) -> Expr {
    name_of(name.rsplit('.').next().unwrap_or(name), span)
}

/// `object.name`.
pub(super) fn member(object: Expr, name: &str, span: Span) -> Expr {
    let member = ExprKind::Member {
        object: Box::new(object),
        property: ident(name, span),
        optional: false,
    };
    expr(member, span)
}

pub(super) fn call(callee: Expr, args: Vec<Expr>) -> Expr {
    let span = callee.span;
    let call = ExprKind::Call {
        optional: false,
        callee: Box::new(callee),
        type_args: Vec::new(),
        args,
    };
    expr(call, span)
}

/// `value ?? other`.
pub(super) fn either(value: Expr, other: Expr) -> Expr {
    let span = value.span;
    let either = ExprKind::Logical {
        op: LogicalOp::Coalesce,
        lhs: Box::new(value),
        rhs: Box::new(other),
    };
    expr(either, span)
}

/// `false ? value : undefined`: `undefined`, of the type of `value` too.
pub(super) fn none_like(value: Expr) -> Expr {
    let span = value.span;
    let none = ExprKind::Cond {
        cond: Box::new(expr(ExprKind::Bool(false), span)),
        then: Box::new(value),
        else_: Box::new(name_of("undefined", span)),
    };
    expr(none, span)
}

/// `{ a: value.a, … }` for `value`, a prototype taken apart by `pattern`, when
/// one of the methods read is `split`.
pub(super) fn taken_apart(
    pattern: &Pattern,
    value: &Expr,
    split: impl Fn(&str) -> bool,
) -> Option<Expr> {
    let Pattern::Object {
        props, rest: None, ..
    } = pattern
    else {
        return None;
    };
    if props.iter().any(|p| p.1.key.is_some()) || !props.iter().any(|p| split(&p.0.name)) {
        return None;
    }
    let read = |p: &(Ident, PatElem)| {
        let value = member(value.clone(), &p.0.name, p.0.span);
        (p.0.clone(), value)
    };
    let props = props.iter().map(read).collect();
    Some(expr(ExprKind::Object(props), value.span))
}

/// `const name = value;`
pub(super) fn let_const(name: &str, value: Expr) -> Stmt {
    let span = value.span;
    let kind = StmtKind::Let {
        kind: LetKind::Const,
        name: ident(name, span),
        ty: None,
        init: Some(value),
    };
    Stmt { kind, span }
}

/// `return value;`
pub(super) fn returned(value: Expr) -> Stmt {
    let span = value.span;
    let kind = StmtKind::Return(Some(value));
    Stmt { kind, span }
}

/// `if (value !== undefined) return result;`
pub(super) fn return_if_given(value: Expr, result: Expr) -> Stmt {
    let span = value.span;
    let cond = ExprKind::Binary {
        op: BinaryOp::Ne,
        lhs: Box::new(value),
        rhs: Box::new(name_of("undefined", span)),
    };
    let kind = StmtKind::If {
        cond: expr(cond, span),
        then: Box::new(returned(result)),
        else_: None,
    };
    Stmt { kind, span }
}

/// The field `name` of the class of method `m`, with the value `init`.
pub(super) fn field(name: String, m: &MethodDecl, is_static: bool, init: Expr) -> FieldDecl {
    let span = m.name.span;
    FieldDecl {
        name: Ident { name, span },
        ty: None,
        init: Some(init),
        is_static,
        readonly: false,
        optional: false,
        definite: false,
        declared: false,
        access: Access::Public,
        span,
    }
}

/// Another member of the class of method `m`, as accessible as that.
pub(super) fn method(
    m: &MethodDecl,
    name: String,
    params: Vec<Param>,
    stmts: Vec<Stmt>,
) -> MethodDecl {
    let span = m.name.span;
    MethodDecl {
        name: Ident { name, span },
        type_params: Vec::new(),
        params,
        ret: None,
        overloads: Vec::new(),
        body: Some(Block {
            stmts: stmts.into(),
            span,
        }),
        is_static: m.is_static,
        access: m.access,
        generator: false,
        is_async: false,
        static_this: false,
        decorators: Vec::new(),
        span: m.span,
    }
}

/// The parameters of a method called as `m` is, and what it calls that with.
pub(super) fn passed_on(m: &MethodDecl) -> (Vec<Param>, Vec<Expr>) {
    let span = m.name.span;
    let pass = |(i, p): (usize, &Param)| {
        let name = format!("#arg{i}");
        let arg = name_of(&name, span);
        let arg = match p.rest {
            true => expr(ExprKind::Spread(Box::new(arg)), span),
            false => arg,
        };
        // (A default value without a type says the type.)
        let default = p.default.clone().filter(|_| p.ty.is_none());
        let param = Param {
            name: ident(&name, span),
            ty: p.ty.clone(),
            optional: p.optional || p.default.is_some() && default.is_none(),
            default,
            rest: p.rest,
            pattern: None,
            span: p.span,
        };
        (param, arg)
    };
    m.params.iter().enumerate().map(pass).unzip()
}
