//! `this` as a type: that of the object a member is used on, in a class
//! that extends the one declaring the member or an interface that extends
//! its interface. In the declaration itself it is the declared type (the
//! parser writes it so); what inherits the member and what uses it on a
//! more special object take that one's type for it ([`Checker::of_this`]).

use crate::{
    hir,
    hir::Ty,
    syntax::ast,
    types::{class::MethodInfo, iface::Members, Checker, FuncSource},
};

impl Checker<'_> {
    /// Whether `t` is `this`, also in a union. (Written by the parser as the
    /// declaration's name where that is declared.)
    pub(crate) fn is_this_type(&self, t: &ast::TypeExpr) -> bool {
        match t {
            ast::TypeExpr::Named(_) | ast::TypeExpr::Generic { .. } => {
                self.self_names.contains(&t.span())
            }
            ast::TypeExpr::Union(of, _) => of.iter().any(|t| self.is_this_type(t)),
            _ => false,
        }
    }

    /// Notes the members of an interface whose types are `this`.
    pub(crate) fn note_this_members(&self, sigs: &[ast::MemberSig], members: &mut Members) {
        for sig in sigs {
            let (name, this) = match sig {
                ast::MemberSig::Property { name, ty, .. } => (name, self.is_this_type(ty)),
                ast::MemberSig::Method {
                    name, params, ret, ..
                } => {
                    let mut types = params.iter().filter_map(|p| p.ty.as_ref()).chain([ret]);
                    (name, types.any(|t| self.is_this_type(t)))
                }
                _ => continue,
            };
            if this {
                members.of_this.insert(name.name.clone());
            }
        }
    }

    /// The class whose method `m` gives `this`: the one declaring it.
    pub(crate) fn gives_this(&self, m: &MethodInfo) -> bool {
        let FuncSource::Method { class, method } = self.funcs[m.func.0 as usize].source else {
            return false;
        };
        let ret = &self.class_decl(class).methods[method].ret;
        ret.as_ref().is_some_and(|t| self.is_this_type(t))
    }

    /// What method `m` of `class` gives, which it may inherit: `ret`, or for
    /// `this` the class itself.
    pub(crate) fn method_ret_of(&self, class: usize, m: &MethodInfo, ret: Ty) -> Ty {
        if self.classes[class].ty == self.classes[m.owner].ty || !self.gives_this(m) {
            return ret;
        }
        of_this(ret, self.classes[m.owner].ty, self.classes[class].ty)
    }

    /// Has the `fields` class `idx` inherits from `parent` its own type where
    /// theirs is `this`.
    pub(crate) fn inherit_fields_of_this(
        &self,
        parent: usize,
        idx: usize,
        fields: &mut [crate::types::class::FieldInfo],
    ) {
        let (from, to) = (self.classes[parent].ty, self.classes[idx].ty);
        for f in fields {
            if f.set_by == idx {
                continue;
            }
            let decl = self.class_decl(f.owner);
            let of_field = |d: &&ast::FieldDecl| !d.is_static && d.name.name == f.name;
            let ty = decl
                .fields
                .iter()
                .find(of_field)
                .and_then(|d| d.ty.as_ref());
            if ty.is_some_and(|t| self.is_this_type(t)) {
                let seen = f.narrowed.unwrap_or(f.ty);
                f.narrowed = Some(of_this(seen, from, to));
            }
        }
    }

    /// The result `e` of method `name` of class `of` called on an object of
    /// `class`: for `this`, that object's type.
    pub(crate) fn as_receiver(
        &mut self,
        class: usize,
        of: usize,
        name: &str,
        e: hir::Expr,
    ) -> hir::Expr {
        let info = &self.classes[of];
        let to = if let Some(m) = info.method(name) {
            self.method_ret_of(class, m, e.ty)
        } else {
            let mut generic = info.generic_methods.iter();
            let Some(m) = generic.find(|m| m.name == name && !m.is_static) else {
                return e;
            };
            let ret = &self.class_decl(m.owner).methods[m.mi].ret;
            if !ret.as_ref().is_some_and(|t| self.is_this_type(t)) {
                return e;
            }
            of_this(e.ty, self.classes[m.owner].ty, self.classes[class].ty)
        };
        if to == e.ty {
            return e;
        }
        self.narrow_checked(e, to)
    }

    /// The result `e` of generic method `name` called on an interface `ty`
    /// that may inherit it: for `this`, the interface itself.
    pub(crate) fn as_interface(&mut self, ty: Ty, name: &str, e: hir::Expr) -> hir::Expr {
        let Some(members) = self.members_of(ty) else {
            return e;
        };
        let Some(&(_, iface, sig, _)) = members.generic.iter().find(|g| g.0 == name) else {
            return e;
        };
        let Some(ast::MemberSig::Method { ret, .. }) = self.ifaces[iface].sigs.get(sig) else {
            return e;
        };
        let from = self.ifaces[iface].ty;
        if from == ty || !self.is_this_type(ret) {
            return e;
        }
        let to = of_this(e.ty, from, ty);
        if to == e.ty {
            return e;
        }
        self.narrow_checked(e, to)
    }
}

impl Members {
    /// These, inherited by type `to` from type `from`.
    pub(crate) fn seen_from(&mut self, from: Ty, to: Ty) {
        if self.of_this.is_empty() {
            return;
        }
        for (name, ty, _) in &mut self.fields {
            if self.of_this.contains(name) {
                *ty = of_this(*ty, from, to);
            }
        }
        let see = |params: &mut Vec<Ty>, ret: &mut Ty| {
            for t in params.iter_mut().chain([ret]) {
                *t = of_this(*t, from, to);
            }
        };
        for (name, params, ret) in &mut self.methods {
            let name =
                crate::diagnostics::names::MemberName::accessor_of(&name[..]).unwrap_or(name);
            if self.of_this.contains(name) {
                see(params, ret);
            }
        }
        for (name, sigs) in &mut self.overloads {
            if self.of_this.contains(name) {
                sigs.iter_mut().for_each(|s| see(&mut s.params, &mut s.ret));
            }
        }
    }
}

/// `t`, with `to` for `from`.
fn of_this(t: Ty, from: Ty, to: Ty) -> Ty {
    if t == from {
        return to;
    }
    if t.is_union() && t.has_member(from) {
        return Ty::union(
            t.members()
                .into_iter()
                .map(|m| if m == from { to } else { m }),
        );
    }
    t
}
