//! Object literals of class types (`const p: Point = { x: 1, y: 2 }`), as
//! TypeScript allows for classes whose members are all public. Such an
//! object is no instance: it has the properties written, prints as an object
//! literal and `instanceof` is `false` of it. Code that takes a `Point`
//! reads fields where the class has them and calls methods through its
//! vtable, so the object is of a hidden subclass of `Point` with a field for
//! each function written, which its methods call.
//!
//! One given the type with `as` may be of any class and lack properties, which
//! are then `undefined` (objects tests use for others: `{ ok: true } as
//! Response`), or have more.

use super::Members;
use crate::{
    diagnostics::{
        names::{method_field, own_method, MemberName},
        Span,
    },
    hir::{self as hir, ExprKind, Place, Ty},
    syntax::ast,
    types::{
        class::{FieldInfo, ResolveState},
        defaults::Given,
        hir_build::{error_expr, mk},
        hirwalk::visit_expr_mut,
        synth::{return_call, Params},
        Checker, FnCtx,
    },
};

/// What the literals of a class type are made with.
#[derive(Clone, Copy)]
pub(crate) struct ClassLiteral {
    /// The type of their properties, an interface.
    view: Ty,
    /// The hidden subclass.
    class: usize,
}

impl Checker<'_> {
    /// The object literal `props` as an object of the class type `expected`
    /// (or the one class type of that union); `None` where that is not one
    /// literals may be of.
    pub(super) fn literal_of_class(
        &mut self,
        ctx: &mut FnCtx,
        props: &[(ast::Ident, ast::Expr)],
        expected: Ty,
        span: Span,
    ) -> Option<hir::Expr> {
        let members = expected.members();
        if (members.iter()).any(|m| m.is_structural() || m.dict_value().is_some()) {
            return None;
        }
        let mut classes: Vec<usize> = (members.into_iter())
            .filter(|m| m.ext_parts().is_none())
            .filter_map(|m| self.class_index(m))
            .collect();
        // (Of several: the first with these properties.)
        if classes.len() > 1 {
            classes.retain(|&c| {
                let view = self.class_literal(c).map(|l| l.view);
                view.is_some_and(|t| !self.literal_fits(t, props).is_empty())
            });
        }
        let class = *classes.first()?;
        let mut literal = self.class_literal(class)?;
        if self.casting_literal && !self.partial_views.contains(&literal.view) {
            self.partial_views.push(literal.view);
        }
        let mut object = self.object_literal(ctx, props, Some(literal.view), span);
        if object.ty == Ty::Error {
            return Some(object);
        }
        // (With properties the class does not declare: of a class of its own.)
        let more = self.undeclared(&mut object, literal, span);
        if !more.is_empty() {
            literal.class = self.literal_subclass(class, literal.view, more);
        }
        // (Where its methods use `this`, in the code before the value.)
        self.make_of_class(&mut object, literal, span);
        if object.ty == literal.view {
            object.ty = Ty::Any;
            object = self.cast_dynamic(object, self.classes[class].ty);
        }
        Some(self.coerce(object, expected))
    }

    /// The object literal that `e` gives another type with `as`, if it is one:
    /// `{ ... } as unknown as T`. Or the array, object or conditional
    /// expression with such literals.
    pub(crate) fn literal_in_cast<'e>(
        &mut self,
        ctx: &mut FnCtx,
        e: &'e ast::Expr,
    ) -> Option<&'e ast::Expr> {
        fn has_literal(e: &ast::Expr) -> bool {
            match &e.kind {
                ast::ExprKind::Object(_) => true,
                ast::ExprKind::Array(items) => items.iter().any(has_literal),
                ast::ExprKind::Cond { then, else_, .. } => has_literal(then) || has_literal(else_),
                _ => false,
            }
        }
        match &e.kind {
            _ if has_literal(e) => Some(e),
            ast::ExprKind::As { expr, ty } => {
                let literal = self.literal_in_cast(ctx, expr)?;
                let (of, _) = self.speculate(|c| c.resolve_type_in(ctx, ty));
                let same = of.is_dynamic() || of.is_structural() || of == Ty::Never;
                same.then_some(literal)
            }
            _ => None,
        }
    }

    /// The object literal `e` said to be a `target` with `as`, a class or a
    /// union with one; `None` where that is not one literals may be of.
    pub(crate) fn literal_cast(
        &mut self,
        ctx: &mut FnCtx,
        e: &ast::Expr,
        target: Ty,
    ) -> Option<hir::Expr> {
        let ast::ExprKind::Object(props) = &e.kind else {
            return self.literals_in_cast(ctx, e, target);
        };
        let outer = std::mem::replace(&mut self.casting_literal, true);
        let object = if props.iter().any(|(k, _)| k.name == "...") {
            let classes = target.members().into_iter();
            let classes: Vec<usize> = classes.filter_map(|m| self.class_index(m)).collect();
            let literal = classes.into_iter().any(|c| self.class_literal(c).is_some());
            literal.then(|| self.check_object_spread(ctx, props, Some(target), e.span))
        } else {
            self.literal_of_class(ctx, props, target, e.span)
        };
        self.casting_literal = outer;
        let mut nested = false;
        for (_, value) in props {
            nested |= object.is_none() && self.literal_in_cast(ctx, value).is_some();
        }
        if nested {
            return self.literals_in_cast(ctx, e, target);
        }
        object
    }

    /// `e`, an expression with object literals in it, said to be a `target`,
    /// where those are of class types (`[{ ok: true }] as Response[]`).
    fn literals_in_cast(
        &mut self,
        ctx: &mut FnCtx,
        e: &ast::Expr,
        target: Ty,
    ) -> Option<hir::Expr> {
        if !self.has_class(target, 0) {
            return None;
        }
        let checked = ctx.clone();
        let outer = std::mem::replace(&mut self.casting_literal, true);
        let (x, d) = self.speculate(|c| c.check_expr_coerce(ctx, e, target));
        self.casting_literal = outer;
        if d.has_errors() || x.ty == Ty::Error {
            *ctx = checked;
            return None;
        }
        self.diags.extend(d);
        Some(x)
    }

    /// Whether a value of type `ty` is or holds an instance of a class.
    fn has_class(&mut self, ty: Ty, depth: u32) -> bool {
        if depth > 4 {
            return false;
        }
        ty.members().into_iter().any(|t| {
            if self.class_index(t).is_some() {
                return true;
            }
            match t.elem().or(t.dict_value()) {
                Some(of) => self.has_class(of, depth + 1),
                None => {
                    let fields = self.fields_of(t).unwrap_or_default();
                    fields.into_iter().any(|f| self.has_class(f.1, depth + 1))
                }
            }
        })
    }

    /// The class of the object literals of class type `ty`, and the
    /// properties they may have.
    pub(crate) fn literals_of_type(&mut self, ty: Ty) -> Option<(hir::ClassId, Vec<(String, Ty)>)> {
        let class = self.class_literal(self.class_index(ty)?)?.class;
        let fields = self.classes[class].fields.iter();
        let fields = fields.filter(|f| f.name.method_of().is_none());
        let fields = fields.map(|f| (f.name.clone(), f.ty)).collect();
        Some((hir::ClassId(class as u32), fields))
    }

    /// The properties of the object literal at `span` in `object` that the
    /// class of `literal` does not have.
    fn undeclared(
        &self,
        object: &mut hir::Expr,
        literal: ClassLiteral,
        span: Span,
    ) -> Vec<(String, Ty)> {
        let mut more = Vec::new();
        visit_expr_mut(object, &mut |e| {
            let ExprKind::ObjectLit { class, own, .. } = &e.kind else {
                return;
            };
            if e.span != span {
                return;
            }
            let of = &self.classes[class.0 as usize].fields;
            for i in own {
                let f = &of[(i & !hir::OWN_IF_DEFINED) as usize];
                let declared = self.classes[literal.class].field(&f.name).is_some();
                if !declared && !more.iter().any(|m: &(String, Ty)| m.0 == f.name) {
                    more.push((f.name.clone(), f.ty));
                }
            }
        });
        more
    }

    /// Makes the object literal at `span` in `object` one of the class of
    /// `literal`.
    fn make_of_class(&mut self, object: &mut hir::Expr, literal: ClassLiteral, span: Span) {
        let whole = matches!(object.kind, ExprKind::ObjectLit { .. });
        visit_expr_mut(object, &mut |e| {
            let ExprKind::ObjectLit { class, fields, own } = &mut e.kind else {
                return;
            };
            if e.span != span || class.0 as usize == literal.class {
                return;
            }
            let of = &self.classes[class.0 as usize].fields;
            let to = &self.classes[literal.class];
            let field = |i: u32| {
                let name = &of[(i & !hir::OWN_IF_DEFINED) as usize].name;
                let (at, _) = to.field(name)?;
                Some(at as u32 | i & hir::OWN_IF_DEFINED)
            };
            let numbers = fields.iter().map(|f| f.0).chain(own.iter().copied());
            // (The literal of another type at the same place.)
            let Some(numbers) = numbers.map(field).collect::<Option<Vec<u32>>>() else {
                return;
            };
            let places = fields.iter_mut().map(|f| &mut f.0).chain(own.iter_mut());
            for (at, n) in places.zip(numbers) {
                *at = n;
            }
            *class = hir::ClassId(literal.class as u32);
            e.ty = to.ty;
            if !whole {
                let made = std::mem::replace(e, error_expr(span));
                *e = self.coerce(made, literal.view);
            }
        });
    }

    /// What literals of class `of` are made with, if there may be some: a
    /// class all of whose members are public (except for a literal said to
    /// be one with `as`).
    fn class_literal(&mut self, of: usize) -> Option<ClassLiteral> {
        self.resolve_class(of);
        self.settle_fields(of);
        let class = &self.classes[of];
        let public = |a: ast::Access| a == ast::Access::Public;
        let open = class.fields.iter().all(|f| public(f.access))
            && class.methods.iter().all(|m| public(m.access));
        if !open && !self.casting_literal {
            return None;
        }
        if let Some(&known) = self.class_literals.get(&of) {
            return known;
        }
        let written = class.kind == hir::ClassKind::Plain
            && !class.anonymous
            && class.type_params.is_empty()
            && class.index.is_none();
        let known = |f: &FieldInfo| f.ty != Ty::Error && f.narrowed.is_none();
        let may = written
            && class.state == ResolveState::Done
            && class.fields.iter().all(known)
            && !self.in_prelude(self.class_decl(of).name.span);
        // (Not once and for all: its fields may get their types later.)
        if !may {
            return None;
        }
        let methods: Vec<(String, hir::FuncId)> = (class.methods.iter())
            .map(|m| (m.name.clone(), m.func))
            .collect();
        let mut members = Members::default();
        for f in &class.fields {
            members.fields.push((f.name.clone(), f.ty, f.readonly));
        }
        for (name, func) in &methods {
            let mut sig = self.func_signature(*func);
            // (A literal's own function is called without them.)
            for (t, p) in sig.params.iter_mut().zip(self.param_decls(*func)) {
                if p.default.is_some() && *t != Ty::Error {
                    *t = Ty::union([*t, Ty::Undefined]);
                }
            }
            if sig.rest {
                members.rest_methods.insert(name.clone());
            }
            members.methods.push((name.clone(), sig.params, sig.ret));
        }
        members.generic = self.generic_members(of);
        let name = self.classes[of].name.clone();
        let (_, view) = self.literal_interface(&name, members);
        let class = self.literal_subclass(of, view, Vec::new());
        let literal = Some(ClassLiteral { view, class });
        self.class_literals.insert(of, literal);
        literal
    }

    /// The class of the literals of class `of`, whose properties are those
    /// of `view` and `more`.
    fn literal_subclass(&mut self, of: usize, view: Ty, more: Vec<(String, Ty)>) -> usize {
        let members = self.members_of(view).expect("an interface");
        // What the methods call, and what the accessors read and write.
        let mut own: Vec<(String, Ty)> = Vec::new();
        for (name, params, ret) in &members.methods {
            let (name, ty) = match (name.getter_of(), name.setter_of()) {
                (Some(p), _) => (p.to_string(), *ret),
                (_, Some(p)) => (p.to_string(), params[0]),
                _ => {
                    let rest = members.rest_methods.contains(name);
                    (
                        method_field(name),
                        Ty::func_rest(params.clone(), *ret, rest),
                    )
                }
            };
            if !own.iter().any(|f| f.0 == name) {
                own.push((name, ty));
            }
        }
        // (A generic method is called as each of its instances: a function
        // of any type.)
        let generic: Vec<String> = (self.classes[of].generic_methods.iter())
            .filter(|g| !g.is_static && !more.iter().any(|m| m.0 == g.name))
            .map(|g| method_field(&g.name))
            .collect();
        own.extend(
            generic
                .into_iter()
                .map(|n| (n, Ty::func(Vec::new(), Ty::Any))),
        );
        own.extend(more);
        let name = self.classes[of].name.clone();
        let ty = Ty::new_class(&name);
        let class = self.anonymous_class(name, ty, own, hir::ClassKind::ObjectLiteral);
        let mut fields = self.classes[of].fields.clone();
        fields.append(&mut self.classes[class].fields);
        let base = &self.classes[of];
        let (methods, generic, vtable) = (
            base.methods.clone(),
            base.generic_methods.clone(),
            base.vtable.clone(),
        );
        let c = &mut self.classes[class];
        (c.parent, c.fields, c.vtable) = (Some(of), fields.into(), vtable);
        (c.methods, c.generic_methods) = (methods, generic);
        // (Those that code of a base class calls too, which has them in
        // other slots when their signatures are others.)
        let mut slots: Vec<u32> = Vec::new();
        let mut from = Some(of);
        while let Some(base) = from {
            for i in 0..self.classes[base].methods.len() {
                let m = self.classes[base].methods[i].clone();
                if slots.contains(&m.slot) {
                    continue;
                }
                slots.push(m.slot);
                let func = self.literal_method(class, &m.name, m.func, None);
                let c = &mut self.classes[class];
                c.vtable[m.slot as usize] = func;
                if base == of {
                    c.methods[i].func = func;
                    c.methods[i].owner = class;
                }
            }
            from = self.classes[base].parent;
        }
        self.fill_inherited_slots(class, Some(of));
        class
    }

    /// Whether `class` is that of the object literals of a class type.
    pub(crate) fn is_class_literal(&self, class: usize) -> bool {
        let class = &self.classes[class];
        class.kind == hir::ClassKind::ObjectLiteral && class.parent.is_some()
    }

    /// Whether an object of type `class` may be a literal said to be one,
    /// without its property `name`.
    pub(crate) fn may_be_literal(&self, class: usize, name: &str) -> bool {
        !self.is_prelude_class(class) && !name.starts_with('#')
    }

    /// Whether objects of `class` may be without its method `name`, which a
    /// subclass has (see `crate::driver::methods`).
    pub(crate) fn is_optional_method(&self, class: usize, name: &str) -> bool {
        let c = &self.classes[class];
        let own = c.field(&own_method(name)).map(|(_, f)| f);
        own.is_some_and(|f| self.is_declared(f)) && c.method(name).is_none()
    }

    /// Method or accessor `name` of `class`, that of the literals of another,
    /// called as method `base` of that with the arguments `given` (all of
    /// them when `None`).
    pub(crate) fn literal_method(
        &mut self,
        class: usize,
        name: &str,
        base: hir::FuncId,
        given: Option<Given>,
    ) -> hir::FuncId {
        let span = Span::default();
        let sig = self.func_signature(base);
        let passed = self.given_params(base, given);
        let params = Params::method(class, self.classes[class].ty, &passed);
        let property = name.getter_of().or(name.setter_of());
        // (A generic one is a property as written, of the function's type.)
        let hidden = method_field(name);
        let (at, ty) = match property {
            Some(p) => self.literal_field(class, p),
            None => self.literal_field(class, &hidden),
        }
        .or_else(|| self.literal_field(class, name))
        .expect("made with the class");
        let written = property.is_none() && self.classes[class].field(&hidden).is_none();
        let place = Place::Field {
            object: Box::new(params.this()),
            class: hir::ClassId(class as u32),
            field: at,
        };
        let shown = format!("{}.{name}", self.classes[class].name);
        if name.is_setter() {
            let value = self.coerce(params.arg(0), ty);
            let value = Box::new(value);
            let set = mk(ExprKind::Assign { place, value }, ty, span);
            let body = vec![hir::Stmt::Expr(set), hir::Stmt::Return(None)];
            return self.build_func(shown, params, sig.ret, body, &[]);
        }
        let load = mk(ExprKind::Load(place), ty, span);
        if property.is_some() {
            let value = self.coerce(load, sig.ret);
            let body = vec![hir::Stmt::Return(Some(value))];
            return self.build_func(shown, params, sig.ret, body, &[]);
        }
        let (fixed, count) = (
            sig.params.len() - usize::from(sig.rest),
            given.map_or(usize::MAX, |g| g.count),
        );
        // (One said to be of the class may have none.)
        let access = hir::Access::Call(name.to_string());
        let callee = if written {
            let mut wanted = sig.params.clone();
            for (i, t) in wanted[..fixed].iter_mut().enumerate() {
                if i >= count {
                    *t = Ty::union([*t, Ty::Undefined]);
                }
            }
            let f = Ty::func_rest(wanted, sig.ret, sig.rest);
            let (typed, d) = self.speculate(|c| c.coerce(load.clone(), f));
            match d.has_errors() {
                false => typed,
                true => {
                    let any = self.coerce(load, Ty::Any);
                    self.coerce(any, f)
                }
            }
        } else {
            crate::types::expr::deref(load, access)
        };
        let (takes, ret) = callee.ty.non_null().signature().expect("a function");
        let mut args = Vec::new();
        for (i, &t) in takes.iter().enumerate() {
            let arg = match i {
                _ if i < fixed.min(count) => params.arg(i),
                _ if i < fixed => mk(ExprKind::Const(hir::Const::Undefined), Ty::Undefined, span),
                _ => params.arg(passed.len() - 1),
            };
            args.push(self.coerce(arg, t));
        }
        let callee = Box::new(callee);
        let call = mk(ExprKind::CallClosure { callee, args }, ret, span);
        let body = if sig.ret == Ty::Void {
            return_call(call, Ty::Void)
        } else {
            let value = self.coerce(call, sig.ret);
            vec![hir::Stmt::Return(Some(value))]
        };
        let func = self.build_func(shown, params, sig.ret, body, &[]);
        if sig.rest {
            self.rest_methods.push(func);
        }
        func
    }

    /// Field `name` of `class`, by its number and type.
    fn literal_field(&self, class: usize, name: &str) -> Option<(u32, Ty)> {
        let (at, field) = self.classes[class].field(name)?;
        Some((at as u32, field.ty))
    }
}
