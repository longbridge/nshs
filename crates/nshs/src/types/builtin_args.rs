//! `any` arguments of the functions of the standard library. JavaScript
//! converts what it is given (`Math.round("3.6")`, `parseInt(12)`,
//! `"a1".includes(1)`), and looks for what cannot be there without finding it
//! (`[1, 2].includes("1")`, `map.get(5)` of a `Map<string, V>`): there an
//! `any` is no error, as it is where a program says of what type it is.

use crate::{
    diagnostics::Span,
    hir::{self as hir, ExprKind, Ty, TypeTest},
    syntax::ast,
    types::{
        class::MethodInfo,
        hir_build::{mk, seq},
        prelude::PreludeFn,
        Binding, Checker, FnCtx,
    },
};

/// Whether `ty`, as declared, takes a primitive value: not one of a type
/// parameter's type, which is not converted.
fn takes_primitive(ty: &ast::TypeExpr) -> bool {
    match ty {
        ast::TypeExpr::Named(name) => {
            matches!(name.name.as_str(), "string" | "number" | "boolean")
        }
        ast::TypeExpr::Union(members, _) => members.iter().any(takes_primitive),
        ast::TypeExpr::Array(element, _) => takes_primitive(element),
        _ => false,
    }
}

impl Checker<'_> {
    /// Whether an `any` passed to `param` by a call at `call` is converted
    /// to its type.
    pub(crate) fn converts_argument(&self, param: Option<&ast::Param>, call: Span) -> bool {
        let prelude = &self.module.prelude_files[..self.module.prelude_parts];
        param.is_some_and(|p| {
            !prelude.contains(&call.file)
                && prelude.contains(&p.span.file)
                && p.ty.as_ref().is_some_and(takes_primitive)
        })
    }

    /// `f`, with arguments converted as `converts` says.
    pub(crate) fn converting<R>(&mut self, converts: bool, f: impl FnOnce(&mut Self) -> R) -> R {
        let outer = std::mem::replace(&mut self.converts_any, converts);
        let result = f(self);
        self.converts_any = outer;
        result
    }

    /// `any` value `e` as an argument of type `target`, converted.
    pub(crate) fn converted_any(
        &mut self,
        e: hir::Expr,
        target: Ty,
    ) -> Result<hir::Expr, hir::Expr> {
        let span = e.span;
        let maybe = target.has_member(Ty::Undefined);
        let which = match target.non_null() {
            Ty::F64 if maybe => PreludeFn::NumberOrMissing,
            Ty::F64 => PreludeFn::NumberOf,
            Ty::Str if !maybe => PreludeFn::TextArgument,
            t if t.members().contains(&Ty::Str) => PreludeFn::TextOrOther,
            _ => return Err(e),
        };
        let x = self.call_prelude_fn_hir(which, &[], vec![e], span);
        // (Otherwise what it is, checked.)
        Ok(self.converting(false, |c| c.coerce(x, target)))
    }

    /// A method of the array, map or set `obj` that looks for an `any`: one
    /// of another type than the elements or keys is not there.
    pub(crate) fn search_by_any(
        &mut self,
        ctx: &mut FnCtx,
        obj: hir::Expr,
        method: &ast::Ident,
        args: &[ast::Expr],
        span: Span,
    ) -> Result<hir::Expr, hir::Expr> {
        let in_array = matches!(method.name.as_str(), "includes" | "indexOf" | "lastIndexOf");
        let in_map = matches!(method.name.as_str(), "get" | "has" | "delete");
        let Some(sought) = args
            .first()
            .filter(|_| in_array || in_map && args.len() == 1)
        else {
            return Err(obj);
        };
        if self.in_prelude(span) || matches!(sought.kind, ast::ExprKind::Spread(_)) {
            return Err(obj);
        }
        let of = match in_array {
            true => obj.ty.elem(),
            false => [
                "Map",
                "Set",
                "WeakMap",
                "WeakSet",
                "ReadonlyMap",
                "ReadonlySet",
            ]
            .into_iter()
            .filter(|name| self.type_get(name) == self.prelude_get(name))
            .find_map(|name| self.instance_args_of(name, obj.ty)?.first().copied()),
        };
        let Some(of) = of.filter(|t| !t.is_dynamic() && *t != Ty::Error) else {
            return Err(obj);
        };
        if self.speculate(|c| c.check_expr(ctx, sought, None).ty).0 != Ty::Any {
            return Err(obj);
        }
        if in_array {
            let any = self.coerce(obj, Ty::readonly_array(Ty::Any));
            return Ok(self.method_call_on(ctx, any, method, &[], args, span));
        }
        // (Keys that are objects are checked to be of their class.)
        let mut kinds = Vec::new();
        for member in of.members() {
            kinds.push(match member.widened() {
                Ty::Str => "string",
                Ty::F64 => "number",
                Ty::Bool => "boolean",
                Ty::Undefined => "undefined",
                _ if self.is_symbol(member) => "symbol",
                t if t.is_reference() && !self.is_bigint(t) => "object",
                _ => return Err(obj),
            });
        }
        let mut stmts = Vec::new();
        let obj = self.bind_temp(ctx, obj, &mut stmts);
        let key = self.check_expr(ctx, sought, None);
        let key = self.bind_temp(ctx, key, &mut stmts);
        let e = |kind| ast::Expr { kind, span };
        let kind = e(ast::ExprKind::Unary {
            op: ast::UnaryOp::TypeOf,
            expr: Box::new(key.clone()),
        });
        let tests = kinds.into_iter().map(|k| {
            e(ast::ExprKind::Binary {
                op: ast::BinaryOp::Eq,
                lhs: Box::new(kind.clone()),
                rhs: Box::new(e(ast::ExprKind::Str(k.into()))),
            })
        });
        let test = tests.reduce(|a, b| {
            e(ast::ExprKind::Logical {
                op: ast::LogicalOp::Or,
                lhs: Box::new(a),
                rhs: Box::new(b),
            })
        });
        let of_type = e(ast::ExprKind::As {
            expr: Box::new(key),
            ty: ast::TypeExpr::Internal(of.to_raw(), span),
        });
        let call = e(ast::ExprKind::Call {
            callee: Box::new(crate::types::destructure::member(&obj, &method.name, span)),
            type_args: Vec::new(),
            args: vec![of_type],
            optional: false,
        });
        let missing = match method.name.as_str() {
            "get" => ast::ExprKind::Ident(ast::Ident {
                name: "undefined".into(),
                span,
            }),
            _ => ast::ExprKind::Bool(false),
        };
        let choice = e(ast::ExprKind::Cond {
            cond: Box::new(test.expect("a type has members")),
            then: Box::new(call),
            else_: Box::new(e(missing)),
        });
        let value = self.check_expr(ctx, &choice, None);
        let ty = value.ty;
        Ok(seq(stmts, value, ty, span))
    }

    /// What a function that calls method `m` with its own argument `key`,
    /// of more types than `m` takes, does first where `m` looks for a key of
    /// a `Map` or `Set`: returns what there is for one that is not there.
    pub(crate) fn without_key(
        &mut self,
        m: &MethodInfo,
        key: &hir::Expr,
        ret: Ty,
    ) -> Option<hir::Stmt> {
        let missing = match m.name.as_str() {
            "get" => hir::Const::Undefined,
            "has" | "delete" => hir::Const::Bool(false),
            _ => return None,
        };
        let owner = &self.classes[m.owner];
        let template = owner.template?;
        let collections = ["Map", "Set", "WeakMap", "WeakSet"].into_iter();
        let mut collections = collections.filter_map(|name| self.prelude_get(name));
        if !collections.any(|b| matches!(b, Binding::Class(c) if c == template)) {
            return None;
        }
        let of = owner.type_args.first()?.1;
        if of.is_dynamic() || !(key.ty.is_dynamic() || key.ty.is_union()) {
            return None;
        }
        let members = of.members();
        if key.ty.members().iter().all(|t| members.contains(t)) {
            return None;
        }
        let span = key.span;
        let tests: Vec<TypeTest> = (members.into_iter())
            .map(|t| match t.widened() {
                Ty::Str => TypeTest::Str,
                Ty::Bool => TypeTest::Prim(Ty::Bool),
                Ty::Null => TypeTest::Null,
                Ty::Undefined => TypeTest::Undefined,
                t if t.is_numeric() => TypeTest::Number,
                t if t.elem().is_some() => TypeTest::Array,
                t if t.signature().is_some() => TypeTest::Function,
                t => match self.class_index(t) {
                    Some(c) => TypeTest::Class(hir::ClassId(c as u32)),
                    None => TypeTest::Object,
                },
            })
            .collect();
        let tests = tests.into_iter().map(|test| {
            let expr = Box::new(key.clone());
            mk(ExprKind::TypeTest { expr, test }, Ty::Bool, span)
        });
        let cond = tests.reduce(|lhs, rhs| {
            let kind = ExprKind::Logical {
                and: false,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
            mk(kind, Ty::Bool, span)
        })?;
        let ty = match missing {
            hir::Const::Undefined => Ty::Undefined,
            _ => Ty::Bool,
        };
        let missing = mk(ExprKind::Const(missing), ty, span);
        let (missing, d) = self.speculate(|c| c.coerce(missing, ret));
        // (A result that is never `undefined`: the key is checked to be one,
        // a `TypeError`.)
        (!d.has_errors()).then(|| hir::Stmt::If {
            cond,
            then: Vec::new(),
            else_: vec![hir::Stmt::Return(Some(missing))],
        })
    }

    /// The `any[]` spread as the last arguments, `tail`, of a function that
    /// takes an `array`, with its elements converted.
    pub(crate) fn converted_rest(
        &mut self,
        ctx: &mut FnCtx,
        tail: &[ast::Expr],
        array: Ty,
    ) -> Option<hir::Expr> {
        let [ast::Expr {
            kind: ast::ExprKind::Spread(spread),
            ..
        }] = tail
        else {
            return None;
        };
        let which = match array.elem()? {
            Ty::F64 => PreludeFn::NumberArguments,
            Ty::Str => PreludeFn::TextArguments,
            _ => return None,
        };
        let (ty, _) = self.speculate(|c| c.check_expr(ctx, spread, None).ty);
        if ty != Ty::Any && ty.elem() != Some(Ty::Any) {
            return None;
        }
        let elements = self.check_expr_coerce(ctx, spread, Ty::array(Ty::Any));
        let span = spread.span;
        Some(self.call_prelude_fn_hir(which, &[], vec![elements], span))
    }
}
