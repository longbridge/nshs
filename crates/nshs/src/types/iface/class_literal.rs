//! Object literals of class types (`const p: Point = { x: 1, y: 2 }`), as
//! TypeScript allows for classes whose members are all public. Such an
//! object is no instance: it has the properties written, prints as an object
//! literal and `instanceof` is `false` of it. Code that takes a `Point`
//! reads fields where the class has them and calls methods through its
//! vtable, so the object is of a hidden subclass of `Point` with a field for
//! each function written, which its methods call.

use super::Members;
use crate::{
    diagnostics::{
        names::{method_field, MemberName},
        Span,
    },
    hir::{self as hir, ExprKind, Place, Ty},
    syntax::ast,
    types::{
        class::{FieldInfo, ResolveState},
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
        let literal = self.class_literal(class)?;
        let mut object = self.object_literal(ctx, props, Some(literal.view), span);
        if object.ty == Ty::Error {
            return Some(object);
        }
        // (Where its methods use `this`, in the code before the value.)
        self.make_of_class(&mut object, literal, span);
        if object.ty == literal.view {
            object.ty = Ty::Any;
            object = self.cast_dynamic(object, self.classes[class].ty);
        }
        Some(self.coerce(object, expected))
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
    /// class all of whose members are public, none a generic method.
    fn class_literal(&mut self, of: usize) -> Option<ClassLiteral> {
        if let Some(&known) = self.class_literals.get(&of) {
            return known;
        }
        self.resolve_class(of);
        let class = &self.classes[of];
        let public = |a: ast::Access| a == ast::Access::Public;
        let written = class.kind == hir::ClassKind::Plain
            && !class.anonymous
            && class.type_params.is_empty()
            && class.index.is_none()
            && class.generic_methods.iter().all(|g| g.is_static);
        let known = |f: &FieldInfo| f.ty != Ty::Error && f.narrowed.is_none();
        let may = written
            && class.state == ResolveState::Done
            && class.fields.iter().all(|f| public(f.access) && known(f))
            && class.methods.iter().all(|m| public(m.access))
            && !self.in_prelude(self.class_decl(of).name.span);
        // (Not once and for all: its fields may get their types later.)
        if !may {
            return None;
        }
        let methods: Vec<(String, hir::FuncId, u32)> = (class.methods.iter())
            .map(|m| (m.name.clone(), m.func, m.slot))
            .collect();
        let mut members = Members::default();
        for f in &class.fields {
            members.fields.push((f.name.clone(), f.ty, f.readonly));
        }
        for (name, func, _) in &methods {
            let ret = self.method_ret(*func, Span::default());
            let params = self.funcs[func.0 as usize].params.clone();
            if self.rest_methods.contains(func) {
                members.rest_methods.insert(name.clone());
            }
            members.methods.push((name.clone(), params, ret));
        }
        let class = self.literal_subclass(of, &members, &methods);
        let name = self.classes[of].name.clone();
        let (_, view) = self.literal_interface(&name, members);
        let literal = Some(ClassLiteral { view, class });
        self.class_literals.insert(of, literal);
        literal
    }

    /// The class of the literals of class `of`.
    fn literal_subclass(
        &mut self,
        of: usize,
        members: &Members,
        methods: &[(String, hir::FuncId, u32)],
    ) -> usize {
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
        let name = self.classes[of].name.clone();
        let ty = Ty::new_class(&name);
        let class = self.anonymous_class(name, ty, own, hir::ClassKind::ObjectLiteral);
        let mut fields = self.classes[of].fields.clone();
        fields.append(&mut self.classes[class].fields);
        let (methods_of, vtable) = (
            self.classes[of].methods.clone(),
            self.classes[of].vtable.clone(),
        );
        let c = &mut self.classes[class];
        (c.parent, c.fields, c.methods, c.vtable) = (Some(of), fields, methods_of, vtable);
        for (i, (_, _, slot)) in methods.iter().enumerate() {
            let (name, params, ret) = &members.methods[i];
            let func = self.literal_method(class, name, params, *ret);
            let c = &mut self.classes[class];
            c.vtable[*slot as usize] = func;
            c.methods[i].func = func;
            c.methods[i].owner = class;
        }
        class
    }

    /// Method or accessor `name` of `class`, that of the literals of another.
    fn literal_method(&mut self, class: usize, name: &str, params: &[Ty], ret: Ty) -> hir::FuncId {
        let span = Span::default();
        let property = name.getter_of().or(name.setter_of());
        let field = property.map_or_else(|| method_field(name), str::to_string);
        let (at, info) = self.classes[class]
            .field(&field)
            .expect("made with the class");
        let (at, ty) = (at as u32, info.ty);
        let given = Params::method(class, self.classes[class].ty, params);
        let place = Place::Field {
            object: Box::new(given.this()),
            class: hir::ClassId(class as u32),
            field: at,
        };
        let body = if name.is_setter() {
            let value = Box::new(given.args().remove(0));
            let set = mk(ExprKind::Assign { place, value }, ty, span);
            vec![hir::Stmt::Expr(set), hir::Stmt::Return(None)]
        } else {
            let load = mk(ExprKind::Load(place), ty, span);
            match property {
                Some(_) => vec![hir::Stmt::Return(Some(load))],
                None => {
                    // (One parsed from JSON has none.)
                    let access = hir::Access::Call(name.to_string());
                    let call = ExprKind::CallClosure {
                        callee: Box::new(crate::types::expr::deref(load, access)),
                        args: given.args(),
                    };
                    return_call(mk(call, ret, span), ret)
                }
            }
        };
        let shown = format!("{}.{name}", self.classes[class].name);
        let func = self.build_func(shown, given, ret, body, &[]);
        if ty.has_rest() && property.is_none() {
            self.rest_methods.push(func);
        }
        func
    }
}
