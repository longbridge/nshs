//! Parameter types of methods and constructors that are known only later: an
//! untyped setter's, which is what its getter returns, and one inferred from
//! a default value that uses variables of the function around a local class.

use crate::{
    diagnostics::{
        names::{getter, MemberName},
        Span,
    },
    hir::{FuncId, Ty},
    syntax::{
        ast,
        visit::{walk_expr, VisitMut},
    },
    types::{class::StaticMember, Checker},
};

/// A setter whose parameter has the type its getter returns, inferred once the
/// classes are resolved.
pub(crate) struct LateSetter {
    class: usize,
    func: FuncId,
    getter: String,
    is_static: bool,
}

/// The getter of the property that `m` is a setter of, when that is where its
/// parameter's type is.
fn getter_for<'a>(decl: &'a ast::ClassDecl, m: &ast::MethodDecl) -> Option<&'a ast::MethodDecl> {
    let [ast::Param {
        ty: None,
        default: None,
        ..
    }] = &m.params[..]
    else {
        return None;
    };
    let name = getter(m.name.name.setter_of()?);
    let methods = decl.methods.iter();
    let mut methods = methods.filter(|g| g.is_static == m.is_static);
    methods.find(|g| g.name.name == name)
}

/// A function of a class with a parameter whose type is that of a
/// default value using the variables the class captures, or `this`.
pub(crate) struct LateDefaults {
    class: usize,
    func: FuncId,
}

/// Finds whether an expression uses one of `names`, or `this`.
struct Uses<'a> {
    names: &'a [String],
    found: bool,
}

impl VisitMut for Uses<'_> {
    fn visit_expr(&mut self, e: &mut ast::Expr) {
        self.found |= match &e.kind {
            ast::ExprKind::Ident(id) => self.names.contains(&id.name),
            ast::ExprKind::This => true,
            _ => false,
        };
        walk_expr(self, e);
    }
}

pub(crate) fn uses(e: &ast::Expr, names: &[String]) -> bool {
    let mut uses = Uses {
        names,
        found: false,
    };
    uses.visit_expr(&mut e.clone());
    uses.found
}

impl Checker<'_> {
    /// The parameter types of method `m` of `decl`. A setter's without a type
    /// is that of the getter, which may be known later
    /// ([`Self::settle_setters`]).
    pub(crate) fn method_params(&mut self, decl: &ast::ClassDecl, m: &ast::MethodDecl) -> Vec<Ty> {
        match getter_for(decl, m) {
            None => self.waiting_params(decl, |c| c.param_types(&m.params)),
            Some(getter) => match &getter.ret {
                Some(ret) => vec![self.resolve_type(ret)],
                None => vec![Ty::Error],
            },
        }
    }

    /// Notes method `m` of class `idx`, function `func`, when it is such a
    /// setter.
    pub(crate) fn note_late_setter(
        &mut self,
        decl: &ast::ClassDecl,
        m: &ast::MethodDecl,
        idx: usize,
        func: FuncId,
    ) {
        if let Some(getter) = getter_for(decl, m).filter(|g| g.ret.is_none()) {
            self.late_setters.push(LateSetter {
                class: idx,
                func,
                getter: getter.name.name.clone(),
                is_static: m.is_static,
            });
        }
    }

    /// Gives the setters declared without a type that of their getters: those
    /// of `class`, or of every class whose captured variables are known.
    pub(crate) fn settle_setters(&mut self, class: Option<usize>) {
        let late = std::mem::take(&mut self.late_setters);
        for s in late {
            let unbound =
                self.has_captured_fields(s.class) && !self.class_captures.contains_key(&s.class);
            if class.map_or(unbound, |c| c != s.class) {
                self.late_setters.push(s);
                continue;
            }
            let c = &self.classes[s.class];
            let getter = match s.is_static {
                true => match c.statics.get(&s.getter) {
                    Some(StaticMember::Method { func, .. }) => Some(*func),
                    _ => None,
                },
                false => c.method(&s.getter).map(|m| m.func),
            };
            let Some(getter) = getter else { continue };
            let ty = self.method_ret(getter, Span::default());
            self.funcs[s.func.0 as usize].params = vec![ty];
        }
    }

    /// `types` of the parameters of a method or constructor of the class
    /// `decl`, those not known until its captured variables are left out (see
    /// [`Self::waits_for_captures`]).
    pub(crate) fn waiting_params(
        &mut self,
        decl: &ast::ClassDecl,
        types: impl FnOnce(&mut Self) -> Vec<Ty>,
    ) -> Vec<Ty> {
        let captures = decl.captures.clone();
        let outer = self.captures_waited.replace(captures);
        let types = types(self);
        self.captures_waited = outer;
        types
    }

    /// Whether the type of default value `d` waits for the captured variables
    /// of the class whose method has it.
    pub(crate) fn waits_for_captures(&self, d: &ast::Expr) -> bool {
        (self.captures_waited.as_ref()).is_some_and(|names| uses(d, names))
    }

    /// Notes method or constructor `func` of class `idx`, declared with
    /// `params`, when the types of some wait.
    pub(crate) fn note_late_defaults(
        &mut self,
        idx: usize,
        decl: &ast::ClassDecl,
        params: &[ast::Param],
        func: FuncId,
    ) {
        let untyped = params.iter().filter(|p| p.ty.is_none());
        if untyped
            .filter_map(|p| p.default.as_ref())
            .any(|d| uses(d, &decl.captures))
        {
            self.late_defaults.push(LateDefaults { class: idx, func });
        }
    }

    /// Finds the types of such parameters of `only`, or of every class whose
    /// captured variables are known.
    pub(crate) fn settle_defaults(&mut self, only: Option<usize>) {
        let all = std::mem::take(&mut self.late_defaults);
        let (now, later): (Vec<_>, Vec<_>) = all.into_iter().partition(|d| match only {
            Some(class) => d.class == class,
            None => {
                !self.has_captured_fields(d.class) || self.class_captures.contains_key(&d.class)
            }
        });
        self.late_defaults = later;
        for LateDefaults { class, func } in now {
            let decls = self.param_decls(func);
            let mut types = self.funcs[func.0 as usize].params.clone();
            for (i, p) in decls.iter().enumerate() {
                if types[i] == Ty::Error && p.ty.is_none() {
                    types[i] = self.declared_param_type(p, &decls[..i], &types, Some(class));
                }
            }
            self.funcs[func.0 as usize].params.clone_from(&types);
            if self.classes[class].ctor != func {
                continue;
            }
            for f in &mut self.classes[class].fields {
                if let Some(i) = f.param.filter(|_| f.set_by == class) {
                    if f.ty == Ty::Error {
                        f.ty = types[i];
                    }
                }
            }
            // (Subclasses with no constructor of their own.)
            for sub in 0..self.classes.len() {
                if sub != class
                    && self.is_subclass(sub, class)
                    && self.classes[sub].item != usize::MAX
                    && self.class_decl(sub).ctor.is_none()
                {
                    let ctor = self.classes[sub].ctor.0 as usize;
                    self.funcs[ctor].params.clone_from(&types);
                }
            }
        }
    }
}
