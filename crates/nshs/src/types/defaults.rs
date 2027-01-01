//! Default parameter values and rest parameters (M7.2).
//!
//! A function keeps its full parameter list, so calls that pass every
//! argument cost nothing extra. A call that leaves out arguments with
//! defaults calls a *filler* instead: a function taking the given
//! arguments that computes the omitted ones in the callee's scope (they may
//! refer to the parameters before them) and then calls the function; it is
//! straight-line code and is usually inlined. A rest parameter is an array
//! parameter: the call packs the remaining arguments into an array, or
//! passes the array of a single spread argument as it is.

use crate::{
    diagnostics::{codes, map::HashMap, Diagnostic, Span},
    hir::{self as hir, ExprKind, FuncId, LocalId, Place, Ty},
    syntax::{
        ast,
        visit::{walk_expr, VisitMut},
    },
    types::{
        hir_build::{error_expr, mk},
        late::{names_of, uses},
        prelude::PreludeFn,
        Binding, CheckState, Checker, FnCtx, FuncInfo, FuncSource, RetMode,
    },
};

/// What the names of the locals that hold spread arguments start with.
pub(crate) const SPREAD_TEMP: &str = "#spread-";

/// Which arguments a call passes: the first `count` parameters', without the
/// rest parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Given {
    pub count: usize,
    /// Those of parameters with default values that may be `undefined`,
    /// which gives the parameter its default value (a bit each).
    maybe: u64,
}

impl Given {
    pub fn first(count: usize) -> Given {
        Given { count, maybe: 0 }
    }

    pub fn maybe(&self, i: usize) -> bool {
        i < 64 && self.maybe & (1 << i) != 0
    }

    /// Lets argument `i` be `undefined`.
    pub fn set_maybe(&mut self, i: usize) {
        self.maybe |= 1 << i;
    }

    /// Whether argument `i` is passed and is no `undefined`.
    pub fn passes(&self, i: usize) -> bool {
        i < self.count && !self.maybe(i)
    }
}

/// Which of `params` have default values that the function itself computes,
/// its callers passing `undefined`: those followed by a required parameter,
/// those of functions that use parameters (which the body may assign), and
/// those after such a parameter or a destructured one, whose variables only
/// the function has (the parts are evaluated in order).
pub(crate) fn inner_defaults(params: &[ast::Param]) -> Vec<bool> {
    let mut after = false;
    let inner = |(i, p): (usize, &ast::Param)| {
        let inner = p.default.as_ref().is_some_and(|d| {
            let required = |q: &ast::Param| q.default.is_none() && !q.optional && !q.rest;
            params[i + 1..].iter().any(required)
                || after && !is_plain(d)
                || has_function(d) && uses(d, &names_of(&params[..i]))
        });
        after |= inner || p.pattern.is_some();
        inner
    };
    params.iter().enumerate().map(inner).collect()
}

/// What the type of parameter `p`, without a type annotation, is inferred
/// from: its default value and, when that is an object literal, the default
/// values of the properties taken from it (`{ a = 1 } = {}`).
pub(crate) fn inferred_from(p: &ast::Param) -> Vec<&ast::Expr> {
    fn parts<'a>(pattern: &'a ast::Pattern, out: &mut Vec<&'a ast::Expr>) {
        if let ast::Pattern::Object { props, .. } = pattern {
            for (_, part) in props {
                out.extend(&part.default);
                parts(&part.pattern, out);
            }
        }
    }
    let mut out: Vec<&ast::Expr> = Vec::new();
    if let (None, Some(d)) = (&p.ty, &p.default) {
        out.push(d);
        if let (Some(pattern), ast::ExprKind::Object(_)) = (&p.pattern, &d.kind) {
            parts(pattern, &mut out);
        }
    }
    out
}

/// The default values (and computed keys) in the patterns of `params`.
fn pattern_defaults(params: &[ast::Param]) -> Vec<&ast::Expr> {
    fn parts<'a>(pattern: &'a ast::Pattern, out: &mut Vec<&'a ast::Expr>) {
        let (elems, rest): (Vec<&ast::PatElem>, _) = match pattern {
            ast::Pattern::Target(_) => return,
            ast::Pattern::Array { elems, rest, .. } => (elems.iter().flatten().collect(), rest),
            ast::Pattern::Object { props, rest, .. } => {
                (props.iter().map(|(_, part)| part).collect(), rest)
            }
        };
        for part in elems {
            out.extend(part.key.as_deref());
            out.extend(&part.default);
            parts(&part.pattern, out);
        }
        if let Some(rest) = rest {
            parts(rest, out);
        }
    }
    let mut out = Vec::new();
    for pattern in params.iter().filter_map(|p| p.pattern.as_ref()) {
        parts(pattern, &mut out);
    }
    out
}

/// What the default values of a closure's parameters may use of the function
/// around it, beside its variables (see `Checker::typeof_locals`).
#[derive(Default)]
pub(crate) struct Scope {
    /// The class of `this`.
    pub this: Option<usize>,
    /// The generic functions declared in it.
    functions: HashMap<String, FuncId>,
    /// The values of its constants that are literals.
    consts: HashMap<String, hir::Const>,
}

/// Whether there is a function in `e`.
fn has_function(e: &ast::Expr) -> bool {
    struct Find(bool);
    impl VisitMut for Find {
        fn visit_expr(&mut self, e: &mut ast::Expr) {
            self.0 |= matches!(e.kind, ast::ExprKind::Lambda(_));
            walk_expr(self, e);
        }
    }
    let mut find = Find(false);
    find.visit_expr(&mut e.clone());
    find.0
}

/// Whether `e` can be checked twice without effects on the program (a
/// variable or a chain of property reads).
pub(crate) fn simple_operand(e: &ast::Expr) -> bool {
    match &e.kind {
        ast::ExprKind::Ident(_)
        | ast::ExprKind::Number { .. }
        | ast::ExprKind::Str(_)
        | ast::ExprKind::Bool(_)
        | ast::ExprKind::Null => true,
        ast::ExprKind::Member { object, .. } => simple_operand(object),
        ast::ExprKind::Index { object, index, .. } => {
            simple_operand(object) && simple_operand(index)
        }
        ast::ExprKind::Chain(x) => simple_operand(x),
        ast::ExprKind::Logical { lhs, rhs, .. } => simple_operand(lhs) && simple_operand(rhs),
        ast::ExprKind::Cond { cond, then, else_ } => {
            simple_operand(cond) && simple_operand(then) && simple_operand(else_)
        }
        ast::ExprKind::As { expr, .. }
        | ast::ExprKind::Satisfies { expr, .. }
        | ast::ExprKind::ConstAssert(expr)
        | ast::ExprKind::NonNull(expr)
        | ast::ExprKind::Unary { expr, .. } => simple_operand(expr),
        ast::ExprKind::Binary { lhs, rhs, .. } => simple_operand(lhs) && simple_operand(rhs),
        ast::ExprKind::Template { exprs, .. } => exprs.iter().all(simple_operand),
        // (Calls of simple operands: no closures to create twice.)
        ast::ExprKind::Call {
            callee,
            args,
            optional: false,
            ..
        } => simple_operand(callee) && args.iter().all(simple_operand),
        _ => false,
    }
}

/// Whether `e` names nothing: made of literals.
pub(crate) fn is_plain(e: &ast::Expr) -> bool {
    match &e.kind {
        ast::ExprKind::Number { .. }
        | ast::ExprKind::Str(_)
        | ast::ExprKind::Bool(_)
        | ast::ExprKind::Null => true,
        ast::ExprKind::Array(xs) | ast::ExprKind::Template { exprs: xs, .. } => {
            xs.iter().all(is_plain)
        }
        ast::ExprKind::Unary { expr, .. } => is_plain(expr),
        ast::ExprKind::Binary { lhs, rhs, .. } => is_plain(lhs) && is_plain(rhs),
        _ => false,
    }
}

/// Whether `e` gives an array nothing else has: a literal, or a temporary of
/// the checker's.
fn made_for_spread(e: &ast::Expr) -> bool {
    match &e.kind {
        ast::ExprKind::Array(_) => true,
        // (`SPREAD_TEMP` holds what the program spreads.)
        ast::ExprKind::Ident(id) => id.name.starts_with('#') && !id.name.starts_with(SPREAD_TEMP),
        _ => false,
    }
}

/// The parameters a function declares.
#[derive(Clone, Copy)]
enum Declared<'a> {
    Params(&'a [ast::Param]),
    /// Those of a constructor.
    Ctor(&'a [ast::CtorParam]),
}

impl<'a> Declared<'a> {
    fn len(self) -> usize {
        match self {
            Declared::Params(params) => params.len(),
            Declared::Ctor(params) => params.len(),
        }
    }

    fn get(self, i: usize) -> &'a ast::Param {
        match self {
            Declared::Params(params) => &params[i],
            Declared::Ctor(params) => &params[i].param,
        }
    }
}

impl<'a> Checker<'a> {
    /// The declared parameters of a function (empty if it has none in the
    /// source, like abstract method stubs).
    pub(crate) fn param_decls(&self, func: FuncId) -> Vec<&'a ast::Param> {
        let declared = self.declared_params(func);
        (0..declared.len()).map(|i| declared.get(i)).collect()
    }

    /// How many [`Self::param_decls`] `func` has, and whether the last is a
    /// rest parameter.
    pub(crate) fn declared_shape(&self, func: FuncId) -> (usize, bool) {
        let declared = self.declared_params(func);
        let len = declared.len();
        (len, len > 0 && declared.get(len - 1).rest)
    }

    fn declared_params(&self, func: FuncId) -> Declared<'a> {
        let module = self.module;
        match self.funcs[func.0 as usize].source {
            FuncSource::Function(i) => match &module.items[i] {
                ast::Item::Function(f) => Declared::Params(&f.params),
                _ => Declared::Params(&[]),
            },
            FuncSource::Method { class, method } | FuncSource::AbstractMethod { class, method } => {
                Declared::Params(&self.class_decl(class).methods[method].params)
            }
            FuncSource::Ctor { class } => {
                // A class without a constructor takes its base's arguments.
                let mut c = Some(class);
                while let Some(k) = c {
                    if let Some(ctor) = &self.class_decl(k).ctor {
                        return Declared::Ctor(&ctor.params);
                    }
                    c = self.classes[k].parent;
                }
                Declared::Params(&[])
            }
            FuncSource::Synthesized | FuncSource::Defaults { .. } => Declared::Params(&[]),
        }
    }

    /// Copies of [`Self::param_decls`].
    pub(crate) fn owned_params(&self, func: FuncId) -> Vec<ast::Param> {
        self.param_decls(func).into_iter().cloned().collect()
    }
}

impl Checker<'_> {
    /// The types of a parameter list: declared, or for a parameter without
    /// a type annotation, that of its default value (which may refer to
    /// the parameters before it).
    pub(crate) fn param_list_types(&mut self, params: &[ast::Param]) -> Vec<Ty> {
        let mut tys = Vec::new();
        // (What they are in the function, where a default value has replaced
        // `undefined`.)
        let mut inside = Vec::new();
        let inner = inner_defaults(params);
        for (i, p) in params.iter().enumerate() {
            let ty = match &p.ty {
                Some(t) => {
                    let ty = match self.param_type_of(p, t) {
                        Ty::Void => Ty::Undefined,
                        ty => ty,
                    };
                    if p.rest
                        && ty != Ty::Error
                        && ty.elem().is_none()
                        && crate::types::typeops::tuple_elems(ty).is_none()
                    {
                        self.error(
                            codes::TYPE_MISMATCH,
                            format!(
                                "a rest parameter must have an array or tuple type, not `{ty}`"
                            ),
                            p.span,
                        );
                    }
                    ty
                }
                None => self.declared_param_type(p, &params[..i], &inside, None),
            };
            inside.push(ty);
            let ty = if inner[i] && ty != Ty::Error {
                Ty::union([ty, Ty::Undefined])
            } else {
                ty
            };
            tys.push(ty);
        }
        tys
    }

    /// The type of a parameter without a type annotation: that of its
    /// default value, checked with the parameters before it in scope (and as
    /// in a method of `this_class`).
    pub(crate) fn declared_param_type(
        &mut self,
        p: &ast::Param,
        before: &[ast::Param],
        tys: &[Ty],
        this_class: Option<usize>,
    ) -> Ty {
        let Some(d) = &p.default else {
            self.implicit_any(p);
            return Ty::Error;
        };
        // (Until the classes, and the variables around a local one, are
        // known.)
        let from = inferred_from(p);
        if this_class.is_none() && from.iter().any(|d| self.waits(d, before)) {
            return Ty::Error;
        }
        // (While functions are declared, what it names may not be yet:
        // later, see `late_sigs`.)
        if self.typeof_waits.is_some() && !from.iter().all(|d| is_plain(d)) {
            self.typeof_later = true;
            return Ty::Error;
        }
        let mut ctx = self.method_ctx(this_class, this_class, RetMode::Known(Ty::Void));
        ctx.boxed_names = crate::types::closure::boxed_names(std::slice::from_ref(p), &[]);
        // (Those of the function around a closure, for the parameters before
        // this one as well.)
        let inner = pattern_defaults(before);
        let used = |name: &String| {
            let mut values = from.iter().chain(&inner);
            values.any(|d| uses(d, std::slice::from_ref(name)))
        };
        let around: Vec<(String, Ty)> = (self.typeof_locals.iter())
            .filter(|(name, _)| used(name))
            .map(|(name, &t)| (name.clone(), t))
            .collect();
        for (name, t) in around {
            let id = ctx.add_local(&name, t);
            if let Some(c) = self.default_scope.consts.get(&name) {
                ctx.const_locals.insert(id, c.clone());
            }
            let name = ast::Ident { name, span: p.span };
            self.declare_local(&mut ctx, &name, Binding::Local { id, mutable: true });
        }
        let functions: Vec<(String, FuncId)> = (self.default_scope.functions.iter())
            .filter(|(name, _)| used(name))
            .map(|(name, &f)| (name.clone(), f))
            .collect();
        for (name, f) in functions {
            let name = ast::Ident { name, span: p.span };
            self.declare_local(&mut ctx, &name, Binding::Func(f));
        }
        for (q, &t) in before.iter().zip(tys) {
            let local = ctx.add_local(&q.name.name, t);
            self.declare_local(
                &mut ctx,
                &q.name,
                Binding::Local {
                    id: local,
                    mutable: true,
                },
            );
            if q.pattern.is_some() {
                let q = std::slice::from_ref(q);
                self.speculate(|c| c.param_patterns(&mut ctx, q, &mut Vec::new()));
            }
        }
        let outer = std::mem::replace(&mut self.param_default, true);
        let (ty, diags) = self.speculate(|c| {
            let ty = c.check_expr(&mut ctx, d, None).ty;
            match (&p.pattern, &d.kind) {
                (Some(pattern), ast::ExprKind::Object(_)) => c.taken_from(&mut ctx, pattern, ty),
                _ => ty,
            }
        });
        self.param_default = outer;
        if diags.has_errors() || ty == Ty::Error {
            self.diags.push(
                Diagnostic::error(
                    codes::IMPLICIT_ANY,
                    format!("parameter `{}` needs a type annotation", p.name.name),
                )
                .with_span(p.span)
                .with_help("its type cannot be inferred from the default value alone"),
            );
            return Ty::Error;
        }
        ty
    }

    /// What default values may use of the function being checked (or one
    /// around it), for a closure in it.
    pub(crate) fn default_scope_of(&self, ctx: &FnCtx) -> Scope {
        let mut scope = Scope {
            this: ctx.this_class,
            ..Scope::default()
        };
        for c in self.outer.iter().chain([ctx]) {
            for (name, b) in c.scopes.iter().flatten() {
                scope.functions.remove(name);
                scope.consts.remove(name);
                match b {
                    Binding::Func(f) => {
                        scope.functions.insert(name.clone(), *f);
                    }
                    Binding::Local { id, .. } => {
                        if let Some(value) = c.const_locals.get(id) {
                            scope.consts.insert(name.clone(), value.clone());
                        }
                    }
                    _ => {}
                }
            }
        }
        scope
    }

    /// The type `ty` of an object literal that `pattern` takes apart, with
    /// the properties that only the pattern has, by its default values.
    fn taken_from(&mut self, ctx: &mut FnCtx, pattern: &ast::Pattern, ty: Ty) -> Ty {
        let ast::Pattern::Object { props, .. } = pattern else {
            return ty;
        };
        let hir::TyKind::Object(fields, _) = ty.kind() else {
            return ty;
        };
        let mut fields = fields.clone();
        for (key, part) in props.iter().filter(|(_, part)| part.key.is_none()) {
            let given = fields.iter().position(|f| f.0 == key.name);
            let of = match (given, &part.default) {
                (Some(i), _) => fields[i].1,
                (None, Some(d)) => {
                    let e = self.check_expr(ctx, d, None);
                    self.storable(e).ty
                }
                (None, None) => continue,
            };
            let of = self.taken_from(ctx, &part.pattern, of);
            // (Those after it may use it.)
            if let ast::Pattern::Target(target) = &part.pattern {
                if let ast::ExprKind::Ident(name) = &target.kind {
                    let id = ctx.add_local(&name.name, of);
                    self.declare_local(ctx, name, Binding::Local { id, mutable: true });
                }
            }
            match given {
                Some(i) => fields[i].1 = of,
                None => fields.push((key.name.clone(), Ty::union([of, Ty::Undefined]))),
            }
        }
        Ty::object(fields)
    }

    /// Required parameters after a parameter with a default value are allowed
    /// (callers pass `undefined` for the defaulted parameter to trigger its
    /// default, just as in TypeScript).
    pub(crate) fn check_param_order(&mut self, _params: &[ast::Param]) {}

    /// When argument `a` (`checked`, if it was already) for parameter
    /// `param` of type `ty` may be `undefined`, for which the parameter has a
    /// default value: the type to pass it as (a filler computes the value).
    pub(crate) fn maybe_undefined(
        &mut self,
        ctx: &mut FnCtx,
        param: &ast::Param,
        ty: Ty,
        a: &ast::Expr,
        checked: Option<&hir::Expr>,
    ) -> Option<Ty> {
        if param.default.is_none() || ty == Ty::Error {
            return None;
        }
        let passed = match checked {
            Some(e) => e.ty,
            None if simple_operand(a) => self.speculate(|c| c.check_expr(ctx, a, Some(ty))).0.ty,
            // (Not known before it is checked as a `ty`, which it may be.)
            None => ty,
        };
        let maybe = passed.has_member(Ty::Undefined) || passed.is_dynamic();
        maybe.then(|| Ty::union([ty, Ty::Undefined]))
    }

    /// The arguments of a call of `func`, and the function to call: `func`,
    /// or the filler of its omitted arguments. `checked` holds arguments
    /// already checked while inferring type arguments (or is empty).
    pub(crate) fn finish_call(
        &mut self,
        ctx: &mut FnCtx,
        name: &str,
        func: FuncId,
        args: &[ast::Expr],
        checked: Vec<Option<hir::Expr>>,
        span: Span,
    ) -> (FuncId, Vec<hir::Expr>) {
        self.finish_call_inner(ctx, name, func, None, args, checked, span)
    }

    /// Like [`Self::finish_call`], when argument 0 has already been checked
    /// to `first` and `rest` corresponds to parameters `1..`.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn finish_call_with_first(
        &mut self,
        ctx: &mut FnCtx,
        name: &str,
        func: FuncId,
        first: hir::Expr,
        rest: &[ast::Expr],
        checked_rest: Vec<Option<hir::Expr>>,
        span: Span,
    ) -> (FuncId, Vec<hir::Expr>) {
        self.finish_call_inner(ctx, name, func, Some(first), rest, checked_rest, span)
    }

    /// The last of `args` when it spreads a tuple with rest elements
    /// (`[string, ...number[]]`, an array) over some of the `fixed`
    /// parameters.
    fn variadic_spread(
        &mut self,
        ctx: &mut FnCtx,
        args: &[ast::Expr],
        fixed: usize,
    ) -> Option<usize> {
        let at = args.len().checked_sub(1).filter(|&at| at < fixed)?;
        let ast::ExprKind::Spread(value) = &args[at].kind else {
            return None;
        };
        let (ty, _) = self.speculate(|c| c.check_expr(ctx, value, None).ty);
        self.variadic_tuples.contains(&ty).then_some(at)
    }

    /// `args` with the elements that the spread at `at` gives the fixed ones
    /// of `params`, each of the type of its parameter, then what is left.
    fn unpacked_variadic(
        &self,
        args: &[ast::Expr],
        at: usize,
        params: &[Ty],
        rest: bool,
    ) -> Vec<ast::Expr> {
        let ast::ExprKind::Spread(value) = &args[at].kind else {
            unreachable!("a spread argument")
        };
        let span = args[at].span;
        let e = |kind| ast::Expr { kind, span };
        let fixed = params.len() - usize::from(rest);
        let mut out = args[..at].to_vec();
        for (i, param) in params[at..fixed].iter().enumerate() {
            let element = e(ast::ExprKind::Index {
                object: value.clone(),
                index: Box::new(crate::types::destructure::number(i, span)),
                optional: false,
            });
            out.push(e(ast::ExprKind::As {
                expr: Box::new(element),
                ty: ast::TypeExpr::Internal(param.to_raw(), span),
            }));
        }
        if rest {
            let ident = |name: &str| ast::Ident {
                name: name.into(),
                span,
            };
            let call = |object: ast::Expr, name: &str, arg: ast::Expr| {
                let method = e(ast::ExprKind::Member {
                    object: Box::new(object),
                    property: ident(name),
                    optional: false,
                });
                e(ast::ExprKind::Call {
                    optional: false,
                    callee: Box::new(method),
                    type_args: Vec::new(),
                    args: vec![arg],
                })
            };
            let left = call(
                (**value).clone(),
                "slice",
                crate::types::destructure::number(fixed - at, span),
            );
            // (Elements of the rest's own type: `(x) => x as T`.)
            let elem = params[fixed].elem().unwrap_or(Ty::Any);
            let param = ast::Param {
                name: ident("#x"),
                ty: None,
                optional: false,
                default: None,
                rest: false,
                pattern: None,
                span,
            };
            let body = e(ast::ExprKind::As {
                expr: Box::new(e(ast::ExprKind::Ident(ident("#x")))),
                ty: ast::TypeExpr::Internal(elem.to_raw(), span),
            });
            let of_rest = ast::Lambda {
                name: None,
                inferred_name: None,
                params: vec![param],
                ret: None,
                body: ast::LambdaBody::Expr(Box::new(body)),
                is_arrow: true,
                is_async: false,
                is_generator: false,
                span,
            };
            let left = call(left, "map", e(ast::ExprKind::Lambda(Box::new(of_rest))));
            out.push(e(ast::ExprKind::Spread(Box::new(left))));
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn finish_call_inner(
        &mut self,
        ctx: &mut FnCtx,
        name: &str,
        func: FuncId,
        first: Option<hir::Expr>,
        args: &[ast::Expr],
        checked: Vec<Option<hir::Expr>>,
        span: Span,
    ) -> (FuncId, Vec<hir::Expr>) {
        self.settle_default_params(func);
        let params = self.funcs[func.0 as usize].params.clone();
        let decls = self.param_decls(func);
        let converts = self.converting_params(func, &decls, &params, span);
        // (A version for a number of rest arguments has one parameter per
        // argument; see `restspec`.)
        let decls = if decls.len() == params.len() && !self.rest_arity.contains_key(&func) {
            decls
        } else {
            Vec::new()
        };
        let rest = decls.last().is_some_and(|p| p.rest);
        let fixed = if rest { params.len() - 1 } else { params.len() };
        let mut checked = if checked.len() == args.len() {
            checked
        } else {
            vec![None; args.len()]
        };
        let mut out = Vec::new();
        let offset = if let Some(f0) = first {
            if !params.is_empty() {
                out.push(self.coerce(f0, params[0]));
            }
            1
        } else {
            0
        };
        let rest_fixed = fixed.saturating_sub(offset);
        if let Some(at) = self.variadic_spread(ctx, args, rest_fixed) {
            let args = self.unpacked_variadic(args, at, &params[offset..], rest);
            let checked = vec![None; args.len()];
            let first = out.pop();
            return self.finish_call_inner(ctx, name, func, first, &args, checked, span);
        }
        let mut given = Given::first((args.len() + offset).min(fixed));
        for (i, a) in args.iter().enumerate().take(rest_fixed) {
            if let ast::ExprKind::Spread(_) = a.kind {
                self.error(
                    codes::TYPE_MISMATCH,
                    "a spread argument must have a tuple type or be passed to a rest parameter",
                    a.span,
                );
                out.push(error_expr(a.span));
                continue;
            }
            let pt = params[i + offset];
            let mut want = pt;
            if let Some(decl) = decls.get(i + offset).filter(|_| i + offset < 64) {
                let arg = checked[i].as_ref();
                if let Some(maybe) = self.maybe_undefined(ctx, decl, pt, a, arg) {
                    want = maybe;
                    given.set_maybe(i + offset);
                }
            }
            let checked = checked[i].take();
            let e = self.converting(converts[i + offset], |c| match checked {
                Some(e) => c.coerce(e, want),
                None => c.check_expr_coerce(ctx, a, want),
            });
            out.push(e);
        }
        let mut callee = func;
        let mut count_ok = rest || args.len() + offset <= fixed;
        let missing = decls.get(given.count..fixed).unwrap_or(&[]);
        if missing.iter().any(|p| p.default.is_some()) {
            count_ok &= missing.iter().all(|p| p.default.is_some() || p.optional);
        } else {
            for &t in &params[given.count..fixed] {
                count_ok &= t.is_nullable() || t.is_dynamic();
                out.push(mk(ExprKind::Const(hir::Const::Undefined), t, span));
            }
            given.count = fixed;
        }
        if given != Given::first(fixed) && count_ok {
            callee = self.filler(func, given, func);
        }
        if !count_ok {
            let min = decls
                .iter()
                .rposition(|p| p.default.is_none() && !p.optional && !p.rest)
                .map_or(0, |i| i + 1);
            let expected_min = min.saturating_sub(offset);
            let expected_fixed = fixed.saturating_sub(offset);
            let expected = if rest {
                format!("at least {expected_min}")
            } else if expected_min < expected_fixed {
                format!("{expected_min} to {expected_fixed}")
            } else {
                format!("{expected_fixed}")
            };
            self.error(
                codes::ARG_COUNT,
                format!(
                    "`{name}` takes {expected} argument{} but {} {} given",
                    if expected == "1" { "" } else { "s" },
                    args.len(),
                    if args.len() == 1 { "was" } else { "were" }
                ),
                span,
            );
        }
        if !rest {
            for (i, a) in args.iter().enumerate().skip(rest_fixed) {
                if checked[i].take().is_none() {
                    self.check_expr(ctx, a, None);
                }
            }
            return (callee, out);
        }
        // The rest parameter.
        let tail = args.get(rest_fixed..).unwrap_or(&[]);
        let checked = checked.split_off(rest_fixed.min(checked.len()));
        let array = params[fixed];
        let converted = match converts[fixed] {
            true => self.converted_rest(ctx, tail, array),
            false => None,
        };
        let array = converted.unwrap_or_else(|| {
            self.converting(converts[fixed], |c| {
                c.rest_array_checked(ctx, tail, checked, array, span)
            })
        });
        out.push(array);
        (callee, out)
    }

    /// The array passed to a rest parameter of type `array_ty` for
    /// arguments `tail`.
    pub(crate) fn rest_array(
        &mut self,
        ctx: &mut FnCtx,
        tail: &[ast::Expr],
        array_ty: Ty,
        span: Span,
    ) -> hir::Expr {
        self.rest_array_checked(ctx, tail, vec![None; tail.len()], array_ty, span)
    }

    /// [`Self::rest_array`] with some arguments already checked.
    pub(crate) fn rest_array_checked(
        &mut self,
        ctx: &mut FnCtx,
        tail: &[ast::Expr],
        checked: Vec<Option<hir::Expr>>,
        array_ty: Ty,
        span: Span,
    ) -> hir::Expr {
        let optional = self.optional_spread(ctx, tail);
        let array = self.rest_array_of(ctx, tail, checked, array_ty, span);
        match optional {
            0 => array,
            n => self.without_missing(array, tail.len() - n),
        }
    }

    /// How many of `args`, at their end, are the elements of a spread tuple
    /// that may be missing (see `unpacked_args`).
    fn optional_spread(&self, ctx: &FnCtx, args: &[ast::Expr]) -> usize {
        let Some(ast::ExprKind::Index { object, .. }) = args.last().map(|a| &a.kind) else {
            return 0;
        };
        let ast::ExprKind::Ident(id) = &object.kind else {
            return 0;
        };
        if !id.name.starts_with(SPREAD_TEMP) {
            return 0;
        }
        let Some(Binding::Local { id, .. }) = self.lookup(ctx, &id.name) else {
            return 0;
        };
        let ty = ctx.locals[id.0 as usize].ty;
        let elems = ty.tuple_fields().map_or(0, |es| es.len());
        (elems - ty.tuple_required().unwrap_or(elems)).min(args.len())
    }

    /// `array`, an array or a tuple stored as one, without the `undefined`
    /// elements at its end from `required` on.
    pub(crate) fn without_missing(&mut self, mut array: hir::Expr, required: usize) -> hir::Expr {
        let (ty, span) = (array.ty, array.span);
        let stored = ty.tuple_array().unwrap_or(ty);
        let Some(elem) = stored.elem().filter(|e| e.is_reference()) else {
            return array;
        };
        array.ty = Ty::array(elem);
        let required = ExprKind::Const(hir::Const::F64(required as f64));
        let args = vec![array, mk(required, Ty::F64, span)];
        let mut out = self.call_prelude_fn_hir(PreludeFn::WithoutMissing, &[elem], args, span);
        out.ty = ty;
        out
    }

    /// The array a rest parameter gets of `array`, which `spread` gives: one
    /// of its own, which the function may keep and change.
    fn spread_copy(&mut self, spread: &ast::Expr, mut array: hir::Expr) -> hir::Expr {
        let (ty, span) = (array.ty, array.span);
        let elem = ty.tuple_array().unwrap_or(ty).elem();
        let Some(elem) = elem.filter(|_| !made_for_spread(spread)) else {
            return array;
        };
        array.ty = Ty::array(elem);
        let mut copy = self.call_prelude_fn_hir(PreludeFn::SpreadCopy, &[elem], vec![array], span);
        copy.ty = ty;
        copy
    }

    fn rest_array_of(
        &mut self,
        ctx: &mut FnCtx,
        tail: &[ast::Expr],
        mut checked: Vec<Option<hir::Expr>>,
        array_ty: Ty,
        span: Span,
    ) -> hir::Expr {
        checked.resize_with(tail.len(), || None);
        // Tuple rest parameter: `function f(...args: [number, string])`.
        if let Some(elems) = crate::types::typeops::tuple_elems(array_ty) {
            if !elems.is_empty() {
                if let [ast::Expr {
                    kind: ast::ExprKind::Spread(inner),
                    ..
                }] = tail
                {
                    let given = self.check_expr_coerce(ctx, inner, array_ty);
                    return self.spread_copy(inner, given);
                }
                let arr = ast::Expr {
                    kind: ast::ExprKind::Array(tail.to_vec()),
                    span,
                };
                return self.check_expr_coerce(ctx, &arr, array_ty);
            }
        }
        let elem = array_ty.elem().unwrap_or(Ty::Error);
        match tail {
            [ast::Expr {
                kind: ast::ExprKind::Spread(inner),
                ..
            }] if !self.spread_copies(ctx, inner, array_ty) => {
                let given = self.check_expr_coerce(ctx, inner, array_ty);
                self.spread_copy(inner, given)
            }
            _ if tail
                .iter()
                .any(|a| matches!(a.kind, ast::ExprKind::Spread(_))) =>
            {
                self.spread_array(ctx, tail, Some(array_ty), span)
            }
            _ => {
                let mut items = Vec::new();
                for (k, a) in tail.iter().enumerate() {
                    let e = match checked[k].take() {
                        Some(e) => self.coerce(e, elem),
                        None => self.check_expr_coerce(ctx, a, elem),
                    };
                    items.push(e);
                }
                mk(ExprKind::ArrayLit(items), array_ty, span)
            }
        }
    }

    /// Whether `...inner` passed to a rest parameter of type `array_ty`
    /// is copied element by element: its array does not convert to
    /// `array_ty` but its elements do (`f(...xs)` with `xs: (1 | 2)[]` and
    /// `...n: number[]`; a spread makes a new array, as in TypeScript).
    pub(crate) fn spread_copies(
        &mut self,
        ctx: &mut FnCtx,
        inner: &ast::Expr,
        array_ty: Ty,
    ) -> bool {
        let Some(elem) = array_ty.elem() else {
            return false;
        };
        let (t, _) = self.speculate(|c| c.check_expr(ctx, inner, None).ty);
        match t.elem() {
            Some(e) => !self.can_coerce_to(t, array_ty) && self.can_coerce_to(e, elem),
            // (Another iterable, `...bytes` of a `Uint8Array`, `...set`:
            // its elements, as in JavaScript.)
            // (An `any` may be one.)
            None if t == Ty::Any => true,
            None if t != Ty::Error && !t.is_dynamic() && t != Ty::Str => {
                let (e, d) = self.speculate(|c| c.iter_elem(t, inner.span));
                !d.has_errors() && e.is_some_and(|e| self.can_coerce_to(e, elem))
            }
            None => false,
        }
    }

    /// The arguments given to filler `f`, if it is one.
    pub(crate) fn filler_given(&self, f: FuncId) -> Option<Given> {
        match self.funcs[f.0 as usize].source {
            FuncSource::Defaults { given, .. } => Some(given),
            _ => None,
        }
    }

    /// The types of the parameters of `f` a call passing `given` passes,
    /// and of its rest parameter.
    pub(crate) fn given_params(&self, f: FuncId, given: Option<Given>) -> Vec<Ty> {
        let params = &self.funcs[f.0 as usize].params;
        let Some(given) = given else {
            return params.clone();
        };
        let passed = params[..given.count].iter().enumerate();
        let mut out: Vec<Ty> = passed
            .map(|(i, &t)| match given.maybe(i) {
                true => Ty::union([t, Ty::Undefined]),
                false => t,
            })
            .collect();
        if self.declared_shape(f).1 {
            out.extend(params.last());
        }
        out
    }

    /// The filler that calls `target` with the arguments `given` (and its
    /// rest parameter, if it has one), computing the others from the
    /// default values declared by `from`.
    pub(crate) fn filler(&mut self, target: FuncId, given: Given, from: FuncId) -> FuncId {
        let key = (target, given, from);
        if let Some(&f) = self.fillers.get(&key) {
            return f;
        }
        if self.funcs[target.0 as usize].ret.is_none() {
            self.ensure_checked(target, None);
        }
        let params = self.given_params(target, Some(given));
        let info = &self.funcs[target.0 as usize];
        let id = FuncId(self.funcs.len() as u32);
        let filler = FuncInfo {
            name: format!(
                "{}#{}{}",
                info.name,
                given.count,
                if given.maybe == 0 { "" } else { "?" }
            ),
            source: FuncSource::Defaults {
                target,
                given,
                from,
            },
            params,
            ret: Some(info.ret.unwrap_or(Ty::Error)),
            state: CheckState::Pending,
            hir: None,
            exported: false,
            this_class: info.this_class,
            class_scope: info.class_scope,
            type_params: Vec::new(),
            type_args: info.type_args.clone(),
        };
        self.funcs.push(filler);
        self.same_receiver(id, target);
        self.fillers.insert(key, id);
        id
    }

    /// What to pass for parameter `param` of type `ty` when no argument is
    /// given: `undefined` where the function computes the value (`inner`).
    fn default_value(
        &mut self,
        ctx: &mut FnCtx,
        param: &ast::Param,
        ty: Ty,
        inner: bool,
    ) -> hir::Expr {
        match &param.default {
            Some(default) if !inner => self.check_expr_coerce(ctx, default, ty),
            _ => mk(ExprKind::Const(hir::Const::Undefined), ty, param.span),
        }
    }

    /// The body of filler `id` (see [`Checker::filler`]).
    pub(crate) fn check_defaults(
        &mut self,
        id: FuncId,
        target: FuncId,
        given: Given,
        from: FuncId,
    ) -> hir::Function {
        let info = &self.funcs[id.0 as usize];
        let (this_class, class_scope, ret, name) = (
            info.this_class,
            info.class_scope,
            info.ret.unwrap_or(Ty::Error),
            info.name.clone(),
        );
        let tys = self.funcs[target.0 as usize].params.clone();
        let decls = self.param_decls(from);
        let inner = inner_defaults(&self.owned_params(target));
        let inner = |i: usize| inner.get(i) == Some(&true);
        let rest = decls.last().is_some_and(|p| p.rest);
        let fixed = if rest { tys.len() - 1 } else { tys.len() };
        let mut ctx = self.method_ctx(this_class, class_scope, RetMode::Known(ret));
        ctx.static_this = self.static_receiver(id);
        let mut params: Vec<LocalId> = if this_class.is_some() {
            vec![LocalId(0)]
        } else {
            Vec::new()
        };
        let mut args: Vec<hir::Expr> = Vec::new();
        if let Some(c) = this_class {
            args.push(mk(
                ExprKind::Load(Place::Local(LocalId(0))),
                self.classes[c].ty,
                Span::default(),
            ));
        }
        let declare = |this: &mut Self, ctx: &mut FnCtx, p: &ast::Param, ty: Ty| {
            let local = ctx.add_local(&p.name.name, ty);
            this.declare_local(
                ctx,
                &p.name,
                Binding::Local {
                    id: local,
                    mutable: true,
                },
            );
            local
        };
        // The parameters, those that may be `undefined` as `#raw`.
        let mut raw = Vec::new();
        for i in 0..given.count {
            let local = if given.maybe(i) {
                let ty = Ty::union([tys[i], Ty::Undefined]);
                let local = ctx.add_local("#raw", ty);
                raw.push((i, local, ty));
                local
            } else {
                declare(self, &mut ctx, decls[i], tys[i])
            };
            params.push(local);
        }
        let rest_local = rest.then(|| {
            let local = declare(self, &mut ctx, decls[fixed], tys[fixed]);
            params.push(local);
            local
        });
        let mut values = params[this_class.is_some() as usize..][..given.count].to_vec();
        // (A constructor's default values may use what its class captures.)
        let of_ctor = this_class.filter(|&c| self.classes[c].ctor == target);
        let mut body = of_ctor.map_or_else(Vec::new, |c| self.capture_stores(c));
        for (i, raw, raw_ty) in raw {
            // `p = raw === undefined ? <default> : raw`.
            let span = decls[i].span;
            let load = mk(ExprKind::Load(Place::Local(raw)), raw_ty, span);
            let test = self.null_compare(load.clone(), hir::TypeTest::Undefined, true, span);
            let default = self.default_value(&mut ctx, decls[i], tys[i], inner(i));
            let value = self.narrow_expr(load, tys[i]);
            let init = mk(
                ExprKind::Cond {
                    cond: Box::new(test),
                    then: Box::new(default),
                    else_: Box::new(value),
                },
                tys[i],
                span,
            );
            let local = declare(self, &mut ctx, decls[i], tys[i]);
            body.push(hir::Stmt::Let { local, init });
            values[i] = local;
        }
        for i in given.count..fixed {
            let init = self.default_value(&mut ctx, decls[i], tys[i], inner(i));
            let local = declare(self, &mut ctx, decls[i], tys[i]);
            body.push(hir::Stmt::Let { local, init });
            values.push(local);
        }
        values.extend(rest_local);
        args.extend(values.iter().enumerate().map(|(i, &local)| {
            let load = ExprKind::Load(Place::Local(local));
            mk(load, tys[i], decls[i].span)
        }));
        let call = mk(ExprKind::Call { func: target, args }, ret, Span::default());
        if ret == Ty::Void {
            body.push(hir::Stmt::Expr(call));
            body.push(hir::Stmt::Return(None));
        } else {
            body.push(hir::Stmt::Return(Some(call)));
        }
        hir::Function {
            name,
            params,
            ret,
            locals: ctx.locals,
            body,
            span: Span::default(),
            captures: None,
        }
    }
}
