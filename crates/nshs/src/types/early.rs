//! The members of a class that is still being resolved, for the types in its
//! own declaration that name them: `opts: B["opts"]`, `keyof B` in `B`.

use super::{class::ResolveState, Checker, RetMode};
use crate::{
    diagnostics::{codes, names::MemberName, Span},
    hir::{Ty, TyKind},
    syntax::ast,
};

impl Checker<'_> {
    /// Whether class `idx` is being resolved, so that not all of its members
    /// are known.
    pub(crate) fn is_unresolved(&mut self, idx: usize) -> bool {
        if self.classes[idx].state == ResolveState::Pending {
            self.resolve_class(idx);
        }
        matches!(
            self.classes[idx].state,
            ResolveState::InProgress | ResolveState::Fields
        )
    }

    /// Resolves with `resolve` the type of a field or parameter property of
    /// class `idx`, or gives `None` when it depends on what the class has:
    /// that is known better once its other fields are.
    pub(super) fn field_type_unless_own<R>(
        &mut self,
        idx: usize,
        resolve: impl FnOnce(&mut Self) -> R,
    ) -> Option<R> {
        let outer = self.own_members_of.replace((idx, false));
        let before = self.diags.len();
        let ty = resolve(self);
        let used = self.own_members_of.is_some_and(|(_, used)| used);
        self.own_members_of = outer;
        if used {
            self.diags.truncate(before);
            return None;
        }
        Some(ty)
    }

    /// Notes that the type being resolved uses a member of class `idx`:
    /// whether it is to be resolved again later (see
    /// `field_type_unless_own`).
    pub(super) fn is_for_later(&mut self, idx: usize) -> bool {
        match &mut self.own_members_of {
            Some((own, used)) if *own == idx => {
                *used = true;
                true
            }
            _ => false,
        }
    }

    /// The type of field `name` of class `idx`, which uses the class's
    /// members, once the other fields are known.
    pub(super) fn own_field_type(&mut self, idx: usize, name: &str) -> Ty {
        let member = (idx, name.to_string());
        self.early_members.push(member);
        let ty = self.declared_member(idx, name);
        self.early_members.pop();
        ty.unwrap_or(Ty::Error)
    }

    /// The names of the public members of class `idx`, which is being
    /// resolved.
    pub(super) fn early_names(&mut self, idx: usize) -> Vec<String> {
        let mut names = Vec::new();
        let mut add = |name: &str, access| {
            let name = name.accessor_of().unwrap_or(name);
            let hidden = name.contains('#') || name.starts_with("@@");
            if access == ast::Access::Public && !hidden && !names.iter().any(|n| n == name) {
                names.push(name.to_string());
            }
        };
        if let Some(parent) = self.classes[idx].parent {
            let ty = self.classes[parent].ty;
            for name in self.property_names(ty).unwrap_or_default() {
                add(&name, ast::Access::Public);
            }
        }
        let decl = self.class_decl(idx);
        for p in decl.ctor.iter().flat_map(|c| &c.params) {
            if let Some((access, _)) = p.property {
                add(&p.param.name.name, access);
            }
        }
        for f in decl.fields.iter().filter(|f| !f.is_static) {
            add(&f.name.name, f.access);
        }
        for m in decl.methods.iter().filter(|m| !m.is_static) {
            add(&m.name.name, m.access);
        }
        names
    }

    /// The type of member `name` of class `idx`, which is being resolved: as
    /// it is declared.
    pub(super) fn early_member(&mut self, idx: usize, name: &str) -> Option<Ty> {
        let known = self.classes[idx].fields.iter().find(|f| f.name == name);
        if let Some(t) = known.map(|f| f.ty).filter(|t| *t != Ty::Error) {
            return Some(t);
        }
        // (Its type is that of itself.)
        let member = (idx, name.to_string());
        if self.early_members.contains(&member) {
            return None;
        }
        self.early_members.push(member);
        let env = self.classes[idx].type_args.clone();
        let ns = self.class_ns(idx);
        let ty = self.with_ns(ns, |this| {
            this.with_type_env(&env, |this| this.declared_member(idx, name))
        });
        self.early_members.pop();
        ty.or_else(|| {
            let parent = self.classes[idx].parent?;
            self.property_of(self.classes[parent].ty, name, Default::default())
        })
    }

    /// `C["a" | "b"]` of class `idx`, which is being resolved.
    pub(super) fn early_index_type(&mut self, idx: usize, names: &[String], span: Span) -> Ty {
        if self.is_for_later(idx) {
            return Ty::Error;
        }
        let mut types = Vec::new();
        for name in names {
            match self.early_member(idx, name) {
                Some(Ty::Error) => return Ty::Error,
                Some(t) => types.push(t),
                None => {
                    let class = self.classes[idx].ty;
                    self.error(
                        codes::NO_PROPERTY,
                        format!("type `{class}` has no property `{name}`, or its type uses itself"),
                        span,
                    );
                    return Ty::Error;
                }
            }
        }
        match types.is_empty() {
            true => Ty::Never,
            false => Ty::union(types),
        }
    }

    fn declared_member(&mut self, idx: usize, name: &str) -> Option<Ty> {
        let decl = self.class_decl(idx);
        let property = (decl.ctor.iter().flat_map(|c| &c.params))
            .find(|p| p.property.is_some() && p.param.name.name == name);
        if let Some(p) = property {
            return self
                .param_types(std::slice::from_ref(&p.param))
                .first()
                .copied();
        }
        if let Some(f) = (decl.fields.iter()).find(|f| !f.is_static && f.name.name == name) {
            return match (&f.ty, &f.init) {
                (Some(t), _) => {
                    let t = self.resolve_type(t);
                    Some(match f.optional {
                        true => Ty::union([t, Ty::Undefined]),
                        false => t,
                    })
                }
                (None, Some(init)) => self.early_value(idx, init),
                (None, None) => Some(Ty::Any),
            };
        }
        let methods = || decl.methods.iter().filter(|m| !m.is_static);
        if let Some(get) = methods().find(|m| m.name.name.getter_of() == Some(name)) {
            return match self.early_function(idx, get)?.kind() {
                TyKind::Func(_, ret, _) => Some(*ret),
                _ => None,
            };
        }
        if let Some(set) = methods().find(|m| m.name.name.setter_of() == Some(name)) {
            return self.param_types(&set.params).first().copied();
        }
        let method = methods().find(|m| m.name.name == name)?;
        // (No type says what a generic one is.)
        match method.type_params.is_empty() {
            true => self.early_function(idx, method),
            false => Some(Ty::Any),
        }
    }

    /// The type of method `m` as a function.
    fn early_function(&mut self, idx: usize, m: &ast::MethodDecl) -> Option<Ty> {
        if let Some(ret) = &m.ret {
            let params = self.closure_param_types(&m.params, None).0;
            let rest = m.params.last().is_some_and(|p| p.rest);
            return Some(Ty::func_rest(params, self.resolve_type(ret), rest));
        }
        let lambda = ast::Lambda {
            name: None,
            inferred_name: None,
            params: m.params.clone(),
            ret: None,
            body: ast::LambdaBody::Block(m.body.clone()?),
            is_arrow: !m.generator,
            is_async: m.is_async,
            is_generator: m.generator,
            span: m.span,
        };
        let value = ast::Expr {
            kind: ast::ExprKind::Lambda(Box::new(lambda)),
            span: m.span,
        };
        self.early_value(idx, &value)
    }

    /// The type of `value`, written in class `idx`, as far as its members are
    /// known.
    pub(super) fn early_value(&mut self, idx: usize, value: &ast::Expr) -> Option<Ty> {
        let mut ctx = self.method_ctx(Some(idx), Some(idx), RetMode::Known(Ty::Void));
        let (ty, diags) = self.speculate(|this| {
            let e = this.check_expr(&mut ctx, value, None);
            this.storable(e).ty
        });
        (!diags.has_errors()).then_some(ty)
    }
}
