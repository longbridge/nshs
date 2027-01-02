//! `any` arguments of the functions of the standard library. JavaScript
//! converts what it is given (`Math.round("3.6")`, `parseInt(12)`,
//! `"a1".includes(1)`), and looks for what cannot be there without finding it
//! (`[1, 2].includes("1")`, `map.get(5)` of a `Map<string, V>`): there an
//! `any` is no error, as it is where a program says of what type it is.

use crate::{
    diagnostics::Span,
    hir::{self as hir, ExprKind, FuncId, Ty, TyKind, TypeOfTag, TypeTest},
    syntax::ast,
    types::{
        class::MethodInfo,
        generics::{mentions, mentions_names},
        hir_build::{mk, seq},
        prelude::PreludeFn,
        synth::{Params, SynthFunc},
        Binding, Checker, FnCtx, FuncSource, RetMode,
    },
};

/// The modules of the standard library whose functions convert what they are
/// given, as the web's and the language's do. The others check it, as in
/// Node.js, `string`s mostly (`path.join(3)` throws): an `any` of another
/// type stays an error there.
const CONVERTING_MODULES: &[&str] = &[
    "console",
    "constants",
    "crypto/web",
    "fetch",
    "punycode",
    "querystring",
    "stream/web",
    "util/types",
];

/// What those that check have of the web's, which converts.
const WEB_NAMES: &[&str] = &[
    "Blob",
    "File",
    "TextDecoder",
    "TextEncoder",
    "URL",
    "URLSearchParams",
    "atob",
    "btoa",
    "domainToASCII",
    "domainToUnicode",
];

/// Whether registered module `name` checks what it is given: one of the
/// embedder's does, unless it is among the project's `web_modules`.
pub(crate) fn checks_arguments(name: &str, web_modules: &[String]) -> bool {
    !CONVERTING_MODULES.contains(&name.strip_prefix("node:").unwrap_or(name))
        && !web_modules.iter().any(|m| m == name)
}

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

/// Whether some of what a value of type `ty` holds is of type `any`: of its
/// elements, entries or properties.
pub(crate) fn holds_any(ty: Ty) -> bool {
    if let Some(e) = ty.elem().or(ty.dict_value()) {
        return e == Ty::Any || holds_any(e);
    }
    match ty.kind() {
        // (A tuple's elements too.)
        TyKind::Object(fields, _) => fields.iter().any(|f| f.1 == Ty::Any || holds_any(f.1)),
        _ => false,
    }
}

/// Whether the value `e` gives is one of the values written in it, or of its
/// elements or properties: one that is converted as `e` is.
pub(crate) fn gives_operands(e: &ast::Expr) -> bool {
    use ast::ExprKind as E;
    matches!(
        e.kind,
        E::As { .. }
            | E::Satisfies { .. }
            | E::ConstAssert(_)
            | E::NonNull(_)
            | E::Cond { .. }
            | E::Array(_)
            | E::Object(_)
            | E::ObjectComputed(..)
            | E::Spread(_)
    )
}

impl Checker<'_> {
    /// Which of the `params` of `func`, declared as `decls` say, convert an
    /// `any` that a call at `call` passes to their types.
    pub(crate) fn converting_params(
        &mut self,
        func: FuncId,
        decls: &[&ast::Param],
        params: &[Ty],
        call: Span,
    ) -> Vec<bool> {
        let none = vec![false; params.len()];
        if decls.is_empty() || !self.converts_for(func, decls[0].span, call) {
            return none;
        }
        let own = self.own_type_params(func);
        let mut converts = none;
        for (i, converts) in converts.iter_mut().enumerate() {
            let decl = decls.get(i).copied().unwrap_or(decls[decls.len() - 1]);
            *converts = match &decl.ty {
                Some(ty) if takes_primitive(ty) => true,
                Some(ty) if mentions(ty, &own) => false,
                _ => self.has_primitives(params[i]),
            };
        }
        converts
    }

    /// Whether an `any` given by a call at `call` for a parameter of a
    /// generic function declared as `ty`, which is `param`, is converted;
    /// `outer` are the type arguments of its class.
    pub(crate) fn converts_declared(
        &mut self,
        ty: &ast::TypeExpr,
        param: Ty,
        outer: &[(String, Ty)],
        call: Span,
    ) -> bool {
        let file = ty.span();
        if self.in_library(call) || !self.in_library(file) {
            return false;
        }
        !self.module.checking_files.contains(&file.file)
            && (takes_primitive(ty)
                || !mentions_names(ty, outer.iter().map(|o| &o.0)) && self.has_primitives(param))
    }

    /// Whether `func`, declared at `decl`, converts what a call at `call`
    /// gives it, as the functions of the language and of the web do.
    pub(crate) fn converts_for(&self, func: FuncId, decl: Span, call: Span) -> bool {
        if !self.in_library(decl) || self.in_library(call) {
            return false;
        }
        if !self.module.checking_files.contains(&decl.file) {
            return true;
        }
        let info = &self.funcs[func.0 as usize];
        let name = match info.this_class.or(info.class_scope) {
            Some(class) => &self.classes[class].name,
            None => &info.name,
        };
        WEB_NAMES.contains(&name.rsplit('.').next().unwrap_or(name))
    }

    /// The type parameters `func` is declared with, and those of its class
    /// and the classes that one extends.
    fn own_type_params(&self, func: FuncId) -> Vec<ast::TypeParam> {
        let module = self.module;
        let (mut out, mut class) = match self.funcs[func.0 as usize].source {
            FuncSource::Function(i) => match &module.items[i] {
                ast::Item::Function(f) => (f.type_params.clone(), None),
                _ => (Vec::new(), None),
            },
            FuncSource::Method { class, method } | FuncSource::AbstractMethod { class, method } => {
                let method = &self.class_decl(class).methods[method];
                (method.type_params.clone(), Some(class))
            }
            FuncSource::Ctor { class } => (Vec::new(), Some(class)),
            _ => (Vec::new(), None),
        };
        while let Some(c) = class {
            out.extend(self.class_decl(c).type_params.iter().cloned());
            class = self.classes[c].parent;
        }
        out
    }

    /// Whether method `name` of interface `of`, declared by the standard
    /// library or a module of the host, converts what a call at `call` gives
    /// it.
    pub(crate) fn iface_converts(&self, of: Ty, name: &str, call: Span) -> bool {
        if self.in_library(call) {
            return false;
        }
        let Some(iface) = self.iface_index(of) else {
            return false;
        };
        let info = &self.ifaces[iface];
        let of = &self.ifaces[info.template.unwrap_or(iface)].type_params;
        info.sigs.iter().any(|sig| match sig {
            ast::MemberSig::Method {
                name: method,
                type_params,
                params,
                ..
            } => {
                let own = |t| mentions(t, of) || mentions(t, type_params);
                method.name == name
                    && self.in_library(method.span)
                    && !self.module.checking_files.contains(&method.span.file)
                    && !(params.iter().filter_map(|p| p.ty.as_ref())).any(own)
            }
            _ => false,
        })
    }

    /// Whether strings, numbers or booleans are among the values of type
    /// `ty`, or among what those hold.
    fn has_primitives(&mut self, ty: Ty) -> bool {
        if let Some(&has) = self.primitives_in.get(&ty) {
            return has;
        }
        let has = self.primitives_within(ty, &mut Vec::new());
        self.primitives_in.insert(ty, has);
        has
    }

    /// [`Self::has_primitives`]; `seen` the types `ty` is in.
    fn primitives_within(&mut self, ty: Ty, seen: &mut Vec<Ty>) -> bool {
        if seen.contains(&ty) {
            return false;
        }
        seen.push(ty);
        (ty.flat().members().into_iter()).any(|m| {
            if matches!(m, Ty::F64 | Ty::Str | Ty::Bool) {
                return !m.is_literal();
            }
            let of = m.elem().or(m.dict_value());
            if let Some(e) = of.or_else(|| self.iterable_elem(m)) {
                return self.primitives_within(e, seen);
            }
            if let Some(elems) = m.tuple_fields() {
                return elems.into_iter().any(|e| self.primitives_within(e, seen));
            }
            if !m.is_structural() {
                return false;
            }
            let fields = self.members_of(m).map(|m| m.fields.clone());
            (fields.unwrap_or_default().into_iter()).any(|f| self.primitives_within(f.1, seen))
        })
    }

    /// What the values of `ty`, an `Iterable` or an `ArrayLike`, are of.
    pub(crate) fn iterable_elem(&self, ty: Ty) -> Option<Ty> {
        let info = &self.ifaces[self.iface_index(ty)?];
        let template = info.template?;
        let one =
            |name| matches!(self.prelude_get(name), Some(Binding::Interface(i)) if i == template);
        if !(one("Iterable") || one("ArrayLike")) {
            return None;
        }
        info.type_args.first().map(|a| a.1)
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
        let which = match target {
            t if t.is_literal() => return Err(e),
            Ty::Bool => return Ok(self.converting(false, |c| c.truthy(e))),
            Ty::F64 => PreludeFn::NumberOf,
            Ty::Str => PreludeFn::TextArgument,
            _ if target.non_null() == Ty::F64 && !target.has_member(Ty::Null) => {
                PreludeFn::NumberOrMissing
            }
            _ => {
                let Some(func) = self.argument_cast(target) else {
                    return Err(e);
                };
                let kind = ExprKind::Call {
                    func,
                    args: vec![e],
                };
                return Ok(mk(kind, target, span));
            }
        };
        let x = self.call_prelude_fn_hir(which, &[], vec![e], span);
        Ok(self.converting(false, |c| c.coerce(x, target)))
    }

    /// `e`, an argument of a type that holds `any` values, where ones of the
    /// type `target` are taken: a copy with these converted, as an `any` is.
    pub(crate) fn converted_values(
        &mut self,
        e: hir::Expr,
        target: Ty,
    ) -> Result<hir::Expr, hir::Expr> {
        let members = e.ty.non_null().members();
        let of_any = |&m: &Ty| {
            let of = self.class_index(m).map(|c| &self.classes[c].type_args);
            holds_any(m) || of.is_some_and(|args| args.iter().any(|a| a.1 == Ty::Any))
        };
        if e.ty.is_dynamic() || !members.iter().any(of_any) {
            return Err(e);
        }
        let collection = |m: Ty| {
            m.elem().is_some()
                || m.dict_value().is_some()
                || m.is_tuple()
                || self.iterable_elem(m).is_some()
        };
        let targets = target.flat().members();
        if targets.iter().any(|m| members.contains(m))
            || !targets.into_iter().any(collection)
            || !self.has_primitives(target)
        {
            return Err(e);
        }
        let any = self.converting(false, |c| c.coerce(e, Ty::Any));
        self.converted_any(any, target)
    }

    /// The function making an `any` an argument of type `target`, one of
    /// several types or with elements, as JavaScript does: a value of one of
    /// them is itself, a collection has its elements converted, and another
    /// value is converted to a primitive one. `None` for a type whose
    /// values are all taken as they are.
    fn argument_cast(&mut self, target: Ty) -> Option<FuncId> {
        if let Some(&f) = self.argument_casts.get(&target) {
            return Some(f);
        }
        if !self.has_primitives(target) {
            return None;
        }
        let span = Span::default();
        let (mut kinds, mut classes, mut collections) = (Vec::new(), Vec::new(), Vec::new());
        let (mut other, mut text, mut number, mut boolean) = (false, false, false, false);
        for m in target.flat().members() {
            let base = m.widened();
            let kind = match base {
                Ty::Undefined => TypeTest::Undefined,
                Ty::Null => TypeTest::Null,
                Ty::Str => {
                    text |= m == base;
                    TypeTest::Str
                }
                Ty::Bool => {
                    boolean |= m == base;
                    TypeTest::Prim(Ty::Bool)
                }
                t if t.is_numeric() => {
                    number |= m == Ty::F64;
                    TypeTest::Number
                }
                t if self.is_bigint(t) => TypeTest::TypeOf(TypeOfTag::BigInt),
                t if self.is_symbol(t) => TypeTest::TypeOf(TypeOfTag::Symbol),
                t if t.signature().is_some() && !t.is_structural() => {
                    TypeTest::TypeOf(TypeOfTag::Function)
                }
                t => {
                    match self.class_index(t) {
                        _ if self.collection_of(t).is_some() => collections.push(t),
                        Some(c) if !t.is_tuple() => classes.push(c),
                        _ => other = true,
                    }
                    continue;
                }
            };
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        // (Which of two kinds of object it is, is not told.)
        let several = collections.len() > 1
            && !collections
                .iter()
                .all(|t| t.dict_value().is_some() || self.iterates(*t))
            || collections
                .iter()
                .filter(|t| t.dict_value().is_some())
                .count()
                > 1
            || collections
                .iter()
                .filter(|t| t.dict_value().is_none())
                .count()
                > 1;
        if other || several {
            collections.clear();
            other = true;
        }
        if !(text || number || boolean) && collections.is_empty() {
            return None;
        }
        // Reserved first: a type may have elements of its own.
        let name = format!("<argument as {target}>");
        let id = self.push_synth_func(SynthFunc {
            name: name.clone(),
            params: vec![Ty::Any],
            ret: Some(target),
            hir: None,
            this_class: None,
            class_scope: None,
        });
        self.argument_casts.insert(target, id);
        let mut ctx = self.method_ctx(None, None, RetMode::Known(target));
        let param = ctx.add_local("<arg0>", Ty::Any);
        let value = || mk(ExprKind::Load(hir::Place::Local(param)), Ty::Any, span);
        let outer = std::mem::replace(&mut self.converts_any, false);
        let as_it_is = |c: &mut Self| c.coerce(value(), target);
        let mut result = if text {
            let x = self.call_prelude_fn_hir(PreludeFn::TextArgument, &[], vec![value()], span);
            self.coerce(x, target)
        } else if number {
            let x = self.call_prelude_fn_hir(PreludeFn::NumberOf, &[], vec![value()], span);
            self.coerce(x, target)
        } else if boolean {
            let x = self.truthy(value());
            self.coerce(x, target)
        } else {
            as_it_is(self)
        };
        let cond = |ty, cond, then, else_| {
            let kind = ExprKind::Cond {
                cond: Box::new(cond),
                then: Box::new(then),
                else_: Box::new(else_),
            };
            mk(kind, ty, span)
        };
        let choose = |test, then, else_| cond(target, test, then, else_);
        let either = |test, then, else_| cond(Ty::Bool, test, then, else_);
        let is = |test| {
            let expr = Box::new(value());
            mk(ExprKind::TypeTest { expr, test }, Ty::Bool, span)
        };
        let constant = |b| mk(ExprKind::Const(hir::Const::Bool(b)), Ty::Bool, span);
        // (`typeof null` is "object" too.)
        let is_object = || {
            let object = is(TypeTest::TypeOf(TypeOfTag::Object));
            either(is(TypeTest::Null), constant(false), object)
        };
        if other {
            let taken = as_it_is(self);
            result = choose(is_object(), taken, result);
        }
        collections.sort_by_key(|t| t.dict_value().is_none());
        for t in collections {
            let test = match t.dict_value() {
                Some(_) => is_object(),
                None => {
                    let text = mk(
                        ExprKind::Const(hir::Const::Bool(self.iterable_elem(t).is_some())),
                        Ty::Bool,
                        span,
                    );
                    self.call_prelude_fn_hir(PreludeFn::Iterates, &[], vec![value(), text], span)
                }
            };
            let made = self.collection_argument(&mut ctx, value(), t);
            let made = self.coerce(made, target);
            result = choose(test, made, result);
        }
        for c in classes {
            let test = is(TypeTest::Class(hir::ClassId(c as u32)));
            let taken = as_it_is(self);
            result = choose(test, taken, result);
        }
        let tests = kinds.into_iter().map(is);
        if let Some(test) = tests.reduce(|any, test| either(any, constant(true), test)) {
            let taken = as_it_is(self);
            result = choose(test, taken, result);
        }
        self.converts_any = outer;
        self.funcs[id.0 as usize].hir = Some(hir::Function {
            name,
            params: vec![param],
            ret: target,
            locals: ctx.locals,
            body: vec![hir::Stmt::Return(Some(result))],
            span,
            captures: None,
        });
        Some(id)
    }

    /// Whether the values of `t` are arrays, tuples or iterables.
    pub(crate) fn iterates(&self, t: Ty) -> bool {
        t.elem().is_some() || t.is_tuple() || self.iterable_elem(t).is_some()
    }

    /// Whether the values of `ty` hold primitive ones as elements or entries.
    fn collection_of(&mut self, ty: Ty) -> Option<()> {
        // (Not an array with more to it, as a `TemplateStringsArray`.)
        let plain = |e| [Ty::array(e), Ty::readonly_array(e)].contains(&ty);
        let is = match ty.elem() {
            Some(e) => plain(e),
            None => self.iterates(ty) || ty.dict_value().is_some(),
        };
        (is && self.has_primitives(ty)).then_some(())
    }

    /// `value`, an `any`, as an array, iterable, tuple or dictionary of type
    /// `ty`: with each of its values converted.
    fn collection_argument(&mut self, ctx: &mut FnCtx, value: hir::Expr, ty: Ty) -> hir::Expr {
        let span = value.span;
        if let Some(elems) = ty.tuple_fields() {
            let least = ty.tuple_required().unwrap_or(elems.len());
            let count = |n: usize| mk(ExprKind::Const(hir::Const::F64(n as f64)), Ty::F64, span);
            let args = vec![value, count(least), count(elems.len())];
            let items = self.call_prelude_fn_hir(PreludeFn::ArgumentTuple, &[], args, span);
            let mut stmts = Vec::new();
            let items = self.bind_temp(ctx, items, &mut stmts);
            let e = |kind| ast::Expr { kind, span };
            let item = |i| {
                e(ast::ExprKind::Index {
                    object: Box::new(items.clone()),
                    index: Box::new(crate::types::destructure::number(i, span)),
                    optional: false,
                })
            };
            let tuple = e(ast::ExprKind::Array((0..elems.len()).map(item).collect()));
            let tuple = self.converting(true, |c| c.check_expr_coerce(ctx, &tuple, ty));
            return seq(stmts, tuple, ty, span);
        }
        let of = ty.elem().or(ty.dict_value());
        let of = of.or_else(|| self.iterable_elem(ty));
        let of = of.expect("the type of the elements");
        // `(v) => <v converted>`.
        let fty = Ty::func(vec![Ty::Any], of);
        let params = Params::closure(fty, span);
        let given = params.arg(0);
        let body = self.converting(true, |c| c.coerce(given, of));
        let body = vec![hir::Stmt::Return(Some(body))];
        let func = self.build_func(format!("<argument as {of}>"), params, of, body, &[]);
        let captures = Vec::new();
        let each = mk(ExprKind::Closure { func, captures }, fty, span);
        let (which, made) = match ty.dict_value() {
            Some(_) => (PreludeFn::ArgumentRecord, ty),
            None => (PreludeFn::ArgumentItems, Ty::array(of)),
        };
        let items = self.call_prelude_fn_hir(which, &[of], vec![value, each], span);
        self.coerce(hir::Expr { ty: made, ..items }, ty)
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

    /// The values of `spread`, an `any[]`, or an `any` (`ty`) that may be
    /// iterable in another way, spread among arguments.
    pub(crate) fn spread_values_of_any(
        &mut self,
        ctx: &mut FnCtx,
        spread: &ast::Expr,
        ty: Ty,
    ) -> hir::Expr {
        if ty != Ty::Any {
            return self.check_expr_coerce(ctx, spread, Ty::array(Ty::Any));
        }
        let value = self.check_expr(ctx, spread, None);
        self.call_prelude_fn_hir(PreludeFn::AnyElems, &[], vec![value], spread.span)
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
            Ty::F64 => Some(PreludeFn::NumberArguments),
            Ty::Str => Some(PreludeFn::TextArguments),
            _ => None,
        };
        let (ty, _) = self.speculate(|c| c.check_expr(ctx, spread, None).ty);
        if ty != Ty::Any && ty.elem() != Some(Ty::Any) {
            return None;
        }
        let Some(which) = which else {
            let elements = self.converting(false, |c| c.check_expr_coerce(ctx, spread, Ty::Any));
            return self.converted_any(elements, array).ok();
        };
        let elements = self.spread_values_of_any(ctx, spread, ty);
        let span = spread.span;
        Some(self.call_prelude_fn_hir(which, &[], vec![elements], span))
    }
}
