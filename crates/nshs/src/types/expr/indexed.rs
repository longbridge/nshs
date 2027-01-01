//! Properties an index signature next to other members covers (`{ input?:
//! T; [key: string]: T | undefined }`, `Members::index`): read, written and
//! deleted by name at run time (design doc 11.17), as the objects of such a
//! type may be of any class. The properties the type declares are read as
//! those of other object types.

use std::rc::Rc;

use crate::{
    diagnostics::{codes, names::MemberName, Span},
    hir,
    hir::{ExprKind, Ty},
    syntax::ast,
    types::{
        class::ResolveState,
        hir_build::seq,
        iface::{IfaceInfo, Members},
        Binding, Checker, FnCtx,
    },
};

/// The property a member or index expression names.
enum Key<'a> {
    Name(&'a ast::Ident),
    Computed(&'a ast::Expr),
}

impl Checker<'_> {
    /// The value type of the index signature object type `ty` has next to
    /// other members.
    pub(crate) fn index_type(&mut self, ty: Ty) -> Option<Ty> {
        if let Some(class) = self.class_index(ty) {
            return self.classes[class].index;
        }
        if !ty.is_structural() {
            return None;
        }
        self.members_of(ty)?.index
    }

    /// The type of the values of `ty`, a dictionary or an object type, by a
    /// name known only at run time: `infer V` of `{ [key: string]: infer V
    /// }`.
    pub(crate) fn index_value(&mut self, ty: Ty) -> Ty {
        if let Some(v) = ty.dict_value() {
            return v;
        }
        let index = self.index_type(ty);
        let fields = self.fields_of(ty).unwrap_or_default();
        Ty::union(fields.into_iter().map(|f| f.1).chain(index))
    }

    /// The object type of the properties `fields`, others being of type
    /// `index` (one type for the same ones, as object types are structural).
    pub(crate) fn indexed_object(&mut self, fields: Vec<(String, Ty)>, index: Ty) -> Ty {
        let key = (fields, index);
        if let Some(&ty) = self.indexed_objects.get(&key) {
            return ty;
        }
        let name = "{ ... }".to_string();
        let ty = Ty::new_interface(&name);
        let members = Members {
            fields: (key.0.iter())
                .map(|(n, t)| (n.clone(), *t, false))
                .collect(),
            index: Some(index),
            ..Members::default()
        };
        self.ifaces.push(IfaceInfo {
            name,
            ty,
            sigs: Rc::default(),
            extends: Vec::new(),
            members: std::rc::Rc::new(members),
            state: ResolveState::Done,
            type_params: Vec::new(),
            type_args: Vec::new(),
            template: None,
            generic_instances: Vec::new(),
            class_base: None,
        });
        self.indexed_objects.insert(key, ty);
        ty
    }

    /// Object type `ty`, or the same one written before.
    pub(crate) fn same_indexed(&mut self, ty: Ty) -> Ty {
        match self.members_of(ty) {
            Some(m) if m.index.is_some() && m.methods.is_empty() && m.generic.is_empty() => {
                let index = m.index.expect("checked");
                let mut fields: Vec<(String, Ty)> =
                    m.fields.iter().map(|f| (f.0.clone(), f.1)).collect();
                self.in_source_order(ty, &mut fields, |f| &f.0);
                *self.indexed_objects.entry((fields, index)).or_insert(ty)
            }
            _ => ty,
        }
    }

    /// `obj[key]`, a property of type `value` its type's index signature
    /// covers; `undefined` when the object does not have it.
    pub(crate) fn index_read(
        &mut self,
        obj: hir::Expr,
        key: hir::Expr,
        value: Ty,
        missing_ok: bool,
        span: Span,
    ) -> hir::Expr {
        self.index_perf(obj.ty, "read", span);
        let read = self.any_prim(hir::InstPrim::ReflectProp, vec![obj, key], span);
        if value.is_dynamic() {
            return self.coerce(read, value);
        }
        // (Of type `value` also when missing, as for a dictionary.)
        let got = self.narrow_expr(read, Ty::union([value, Ty::Undefined]));
        if missing_ok || value.has_member(Ty::Undefined) || !value.holds_missing() {
            return got;
        }
        self.narrow_expr(got, value)
    }

    fn index_perf(&mut self, of: Ty, what: &str, span: Span) {
        self.perf(
            codes::PERF_DYN_PROP,
            format!("a property of the index signature of `{of}` {what} by name at run time"),
            span,
            "declare the property, or use a `Record` or a `Map`",
        );
    }

    /// The object, the property and its type when `target` names one an
    /// index signature covers.
    fn index_entry<'e>(
        &mut self,
        ctx: &mut FnCtx,
        target: &'e ast::Expr,
    ) -> Option<(&'e ast::Expr, Key<'e>, Ty)> {
        let (object, key) = match &target.kind {
            ast::ExprKind::Member {
                object,
                property,
                optional: false,
            } => (object, Key::Name(property)),
            ast::ExprKind::Index {
                object,
                index,
                optional: false,
            } => (object, Key::Computed(index)),
            _ => return None,
        };
        let of = match (&object.kind, ctx.this_class) {
            (ast::ExprKind::This, Some(class)) => self.classes[class].ty,
            _ => self.object_ty(ctx, object)?,
        };
        let value = self.index_type(of)?;
        let name = match key {
            Key::Name(p) => Some(p.name.clone()),
            Key::Computed(k) => self.static_prop_key(ctx, k),
        };
        if name.is_some_and(|n| self.declares(of, &n)) {
            return None;
        }
        Some((object, key, value))
    }

    /// `C.k` and `C[k]` for a static property no member of `C` declares, its
    /// static index signature covers: the entry of the dictionary with those.
    pub(crate) fn static_index_entry(
        &mut self,
        ctx: &mut FnCtx,
        e: &ast::Expr,
    ) -> Option<ast::Expr> {
        let (object, key) = match &e.kind {
            ast::ExprKind::Member {
                object,
                property,
                optional: false,
            } => (object, Key::Name(property)),
            ast::ExprKind::Index {
                object,
                index,
                optional: false,
            } => (object, Key::Computed(index)),
            _ => return None,
        };
        let class = match &object.kind {
            ast::ExprKind::Ident(id) => match self.lookup(ctx, &id.name)? {
                Binding::Class(class) => class,
                _ => return None,
            },
            ast::ExprKind::This if ctx.this_class.is_none() => ctx.static_this?,
            _ => return None,
        };
        let statics = &self.classes[class].statics;
        statics.get(ast::STATIC_INDEX)?;
        let name = match key {
            Key::Name(p) => Some(p.name.clone()),
            Key::Computed(k) => self.static_prop_key(ctx, k),
        };
        let own = |name: &str| {
            matches!(name, "name" | "length" | "prototype" | ast::STATIC_INDEX)
                || self.classes[class].statics.keys().any(|k| {
                    k == name || k.accessor_of() == Some(name) || k.method_of() == Some(name)
                })
        };
        if name.as_deref().is_some_and(own) {
            return None;
        }
        let ex = |kind| Box::new(ast::Expr { kind, span: e.span });
        let entries = ast::ExprKind::Member {
            object: object.clone(),
            property: ast::Ident {
                name: ast::STATIC_INDEX.into(),
                span: e.span,
            },
            optional: false,
        };
        let index = match key {
            Key::Name(p) => ex(ast::ExprKind::Str(p.name.clone())),
            Key::Computed(k) => Box::new(k.clone()),
        };
        let index = ast::ExprKind::Index {
            object: ex(entries),
            index,
            optional: false,
        };
        Some(*ex(index))
    }

    /// Whether object type `ty` has a member `name`.
    pub(crate) fn declares(&mut self, ty: Ty, name: &str) -> bool {
        if let Some(class) = self.class_index(ty) {
            let c = &self.classes[class];
            return c.field(name).is_some()
                || c.method(name).is_some()
                || c.generic_methods.iter().any(|g| g.name == name)
                || self.has_accessor(class, name);
        }
        self.members_of(ty).is_some_and(|m| {
            m.property(name).is_some()
                || m.methods.iter().any(|x| x.0 == name)
                || m.generic.iter().any(|g| g.0 == name)
        })
    }

    /// Whether `target` is a property an index signature covers.
    pub(super) fn is_index_entry(&mut self, ctx: &mut FnCtx, target: &ast::Expr) -> bool {
        self.index_entry(ctx, target).is_some()
    }

    fn index_key(&mut self, ctx: &mut FnCtx, key: Key<'_>) -> hir::Expr {
        match key {
            Key::Name(p) => Self::str_const(&p.name, p.span),
            Key::Computed(k) => self.check_dict_key(ctx, k),
        }
    }

    /// `target = value` for a property an index signature covers: the value
    /// assigned.
    pub(super) fn index_write(
        &mut self,
        ctx: &mut FnCtx,
        target: &ast::Expr,
        value: &ast::Expr,
        span: Span,
    ) -> Option<hir::Expr> {
        let (object, key, ty) = self.index_entry(ctx, target)?;
        let obj = self.check_expr(ctx, object, None);
        self.index_perf(obj.ty, "written", span);
        let key = self.index_key(ctx, key);
        let mut stmts = Vec::new();
        let obj = self.evaluated(ctx, obj, &mut stmts);
        let key = self.evaluated(ctx, key, &mut stmts);
        let value = self.check_expr_coerce(ctx, value, ty);
        let ty = value.ty;
        let value = self.evaluated(ctx, value, &mut stmts);
        let args = vec![obj, key, value.clone()];
        let set = self.any_prim(hir::InstPrim::ReflectSet, args, span);
        stmts.push(hir::Stmt::Expr(set));
        self.forget_target(ctx, target);
        Some(seq(stmts, value, ty, span))
    }

    /// The value of `e`, evaluated by `stmts` now.
    fn evaluated(
        &mut self,
        ctx: &mut FnCtx,
        e: hir::Expr,
        stmts: &mut Vec<hir::Stmt>,
    ) -> hir::Expr {
        if matches!(e.kind, ExprKind::Const(_)) || e.ty == Ty::Error {
            return e;
        }
        let temp = self.bind_temp(ctx, e, stmts);
        self.check_expr(ctx, &temp, None)
    }

    /// `delete target` for a property an index signature covers.
    pub(super) fn index_delete(
        &mut self,
        ctx: &mut FnCtx,
        target: &ast::Expr,
        span: Span,
    ) -> Option<hir::Expr> {
        let (object, key, _) = self.index_entry(ctx, target)?;
        let obj = self.check_expr(ctx, object, None);
        let key = self.index_key(ctx, key);
        self.forget_target(ctx, target);
        Some(self.intrinsic(hir::Intrinsic::AnyDelete, vec![obj, key], Ty::Bool, span))
    }

    /// `delete o[k]` of an object with the properties it has, whose type has
    /// an index signature only as the `T` of a generic function.
    pub(super) fn keyed_delete(
        &mut self,
        ctx: &mut FnCtx,
        target: &ast::Expr,
        span: Span,
    ) -> Option<hir::Expr> {
        let ast::ExprKind::Index {
            object,
            index,
            optional: false,
        } = &target.kind
        else {
            return None;
        };
        let of = self.object_ty(ctx, object)?;
        let literal = matches!(
            index.kind,
            ast::ExprKind::Str(_) | ast::ExprKind::Number { .. }
        );
        if literal || !of.is_structural() || of.elem().is_some() {
            return None;
        }
        let obj = self.check_expr(ctx, object, None);
        let key = self.index_key(ctx, Key::Computed(index));
        self.forget_target(ctx, target);
        Some(self.intrinsic(hir::Intrinsic::AnyDelete, vec![obj, key], Ty::Bool, span))
    }

    /// `{ a: 1, [k]: v }` of an object type with an index signature for
    /// `k`: the object of the properties before the first such one, the
    /// others then assigned in order.
    pub(super) fn indexed_literal(
        &mut self,
        ctx: &mut FnCtx,
        entries: &[ast::ObjEntry],
        expected: Option<Ty>,
        span: Span,
    ) -> Option<hir::Expr> {
        let mut objects = (expected?.members().into_iter()).filter(|m| m.is_structural());
        let (Some(ty), None) = (objects.next(), objects.next()) else {
            return None;
        };
        self.index_type(ty)?;
        let ex = |kind| ast::Expr { kind, span };
        let dynamic = |c: &mut Self, ctx: &mut FnCtx, e: &ast::ObjEntry| match e {
            ast::ObjEntry::Computed(k, _, _) => c.static_prop_key(ctx, k).is_none(),
            _ => false,
        };
        let first = entries.iter().position(|e| dynamic(self, ctx, e))?;
        let (made, rest) = entries.split_at(first);
        if rest.iter().any(|e| matches!(e, ast::ObjEntry::Spread(_))) {
            return None;
        }
        let made = ex(ast::ExprKind::ObjectComputed(made.to_vec()));
        let made = self.check_expr_coerce(ctx, &made, ty);
        let mut stmts = Vec::new();
        let object = self.bind_temp(ctx, made, &mut stmts);
        for entry in rest {
            let assign = super::ordered::put(&object, entry, span);
            let assign = self.check_expr(ctx, &assign, None);
            stmts.push(hir::Stmt::Expr(assign));
        }
        let value = self.check_expr(ctx, &object, None);
        let ty = value.ty;
        Some(seq(stmts, value, ty, span))
    }

    /// `...rest` of `const { a, ...rest } = src`, `src` of an object type
    /// with an index signature: a copy without the properties `taken`.
    pub(crate) fn indexed_rest(
        &mut self,
        ctx: &mut FnCtx,
        src: &ast::Expr,
        ty: Ty,
        taken: &[&str],
        span: Span,
    ) -> Option<hir::Expr> {
        let index = self.index_type(ty)?;
        let mut fields = self.fields_of(ty)?;
        fields.retain(|f| !taken.contains(&f.0.as_str()));
        let rest = self.indexed_object(fields, index);
        let spread = ast::Ident {
            name: "...".into(),
            span,
        };
        let copy = ast::Expr {
            kind: ast::ExprKind::Object(vec![(spread, src.clone())]),
            span,
        };
        let copy = self.check_expr_coerce(ctx, &copy, rest);
        let mut stmts = Vec::new();
        let copy = self.evaluated(ctx, copy, &mut stmts);
        for name in taken {
            let args = vec![copy.clone(), Self::str_const(name, span)];
            let delete = self.intrinsic(hir::Intrinsic::AnyDelete, args, Ty::Bool, span);
            stmts.push(hir::Stmt::Expr(delete));
        }
        Some(seq(stmts, copy, rest, span))
    }
}

impl Members {
    /// The members of `Record<string, value>` next to other object types
    /// (`Record<string, V> & { size: number }`).
    pub(crate) fn of_dictionary(value: Ty) -> Members {
        Members {
            index: Some(value),
            ..Members::default()
        }
    }
}
