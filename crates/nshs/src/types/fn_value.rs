//! What functions are as JavaScript values: their `name` and `length`.

use crate::{
    diagnostics::{
        names::{getter, shown_function},
        Span,
    },
    hir::{self as hir, ClosureInfo, ExprKind, FnIdentity, FnKind, FuncId, Ty},
    syntax::ast,
    types::{generator::Mode, hir_build::mk, Checker, FuncSource},
};

/// The `length` of a function with parameters `params`.
fn length(params: &[ast::Param]) -> u32 {
    let ends = |p: &ast::Param| p.default.is_some() || p.rest || p.name.name.starts_with(UNUSED);
    params.iter().take_while(|p| !ends(p)).count() as u32
}

/// How the names of the parameters added to a lambda that declares fewer than
/// its type has start.
pub(crate) const UNUSED: &str = "#unused";

impl Mode {
    pub(crate) fn fn_kind(self) -> FnKind {
        match self {
            Mode::Gen => FnKind::Generator,
            Mode::Async => FnKind::Async,
            Mode::AsyncGen => FnKind::AsyncGenerator,
        }
    }
}

impl Checker<'_> {
    /// Records that the closures of `func` are functions named `name` with
    /// parameters `params`.
    pub(crate) fn note_closure(
        &mut self,
        func: FuncId,
        name: &str,
        params: &[ast::Param],
        kind: FnKind,
    ) {
        let info = ClosureInfo {
            name: shown_function(name).to_string(),
            length: length(params),
            kind,
            identity: FnIdentity::Object,
            ..Default::default()
        };
        self.closures.push((func, info));
    }

    /// Records that the closures of `func` stand for the function that is
    /// their first capture.
    pub(crate) fn note_adapter(&mut self, func: FuncId) {
        let info = ClosureInfo {
            identity: FnIdentity::Captured,
            ..Default::default()
        };
        self.closures.push((func, info));
    }

    /// Records that the closures of `value` are the declared function or
    /// method `f`, named `name`.
    pub(crate) fn note_function_value(&mut self, value: FuncId, f: FuncId, name: &str) {
        let info = &self.funcs[f.0 as usize];
        let (is_async, generator) = match info.source {
            FuncSource::Function(i) => match &self.module.items[i] {
                ast::Item::Function(d) => (d.is_async, d.generator),
                _ => (false, false),
            },
            FuncSource::Method { class, method } => {
                let m = &self.class_decl(class).methods[method];
                (m.is_async, m.generator)
            }
            _ => (false, false),
        };
        let kind = match (is_async, generator) {
            (false, false) => FnKind::Function,
            (true, false) => FnKind::Async,
            (false, true) => FnKind::Generator,
            (true, true) => FnKind::AsyncGenerator,
        };
        let params = self.owned_params(f);
        self.note_closure(value, name, &params, kind);
        if let Some((_, info)) = self.closures.last_mut() {
            info.identity = FnIdentity::Value;
        }
    }

    /// Records that the closures of `value` call method `name` (or, when
    /// empty, the one their second capture names) of their first capture.
    pub(crate) fn note_method_value(&mut self, value: FuncId, name: &str) {
        let info = self.closures.iter_mut().rev().find(|c| c.0 == value);
        if let Some((_, info)) = info {
            info.name = name.to_string();
            info.identity = FnIdentity::Method;
        }
    }

    /// Records that the closures of `value` call method `method` of the
    /// prototype it was read from.
    pub(crate) fn note_prototype_method(&mut self, value: FuncId, method: Option<FuncId>) {
        let info = self.closures.iter_mut().rev().find(|c| c.0 == value);
        if let Some((_, info)) = info {
            info.identity = FnIdentity::Prototype;
            info.method = method.map(|m| m.0);
        }
    }

    /// `f.name` and `f.length` of a function, or of one with properties
    /// that has none of the name.
    pub(crate) fn function_property(
        &mut self,
        obj: &hir::Expr,
        name: &str,
        span: Span,
    ) -> Option<hir::Expr> {
        let (op, ty) = match name {
            "name" => (hir::Intrinsic::FnName, Ty::Str),
            "length" => (hir::Intrinsic::FnLength, Ty::F64),
            _ => return None,
        };
        let f = if obj.ty.signature().is_some() {
            obj.clone()
        } else {
            let members = self.members_of(obj.ty)?;
            let own = members.fields.iter().any(|f| f.0 == name)
                || members
                    .methods
                    .iter()
                    .any(|m| m.0 == name || m.0 == getter(name));
            if own {
                return None;
            }
            self.call_member(obj.clone())?
        };
        let args = vec![self.coerce(f, Ty::Unknown)];
        Some(mk(ExprKind::Intrinsic { op, args }, ty, span))
    }
}
