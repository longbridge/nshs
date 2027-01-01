//! Parameter types of methods and constructors that are known only later: an
//! untyped setter's, which is what its getter returns, and one inferred from
//! a default value that uses variables of the function around a local class or
//! other parameters.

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
    types::{
        class::{ResolveState, StaticMember},
        defaults::{inferred_from, inner_defaults},
        Checker,
    },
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
/// default value using the variables the class captures, `this` or the
/// parameters before it.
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

/// The variables that `params` declare.
pub(crate) fn names_of(params: &[ast::Param]) -> Vec<String> {
    let mut names: Vec<String> = params.iter().map(|p| p.name.name.clone()).collect();
    for pattern in params.iter().filter_map(|p| p.pattern.as_ref()) {
        pattern.each_name(&mut |name| names.push(name.name.clone()));
    }
    names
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

    /// Whether the type of default value `d` of a method's parameter waits:
    /// for the captured variables of the class, or for the parameters
    /// `before` it (what their classes have may not be known yet).
    pub(crate) fn waits(&self, d: &ast::Expr, before: &[ast::Param]) -> bool {
        (self.captures_waited.as_ref())
            .is_some_and(|names| uses(d, names) || uses(d, &names_of(before)))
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
        let waits = |(i, p): (usize, &ast::Param)| {
            let before = names_of(&params[..i]);
            (inferred_from(p).iter()).any(|d| uses(d, &decl.captures) || uses(d, &before))
        };
        if params.iter().enumerate().any(waits) {
            self.late_defaults.push(LateDefaults { class: idx, func });
        }
    }

    /// Finds the types of such parameters of `only`, or of every class whose
    /// captured variables are known.
    pub(crate) fn settle_defaults(&mut self, only: Option<usize>) {
        // (One may need another's: see `settle_default_params`.)
        let settles = |c: &Self, d: &LateDefaults| match only {
            Some(class) => d.class == class,
            None => c.captures_known(d.class),
        };
        while let Some(i) = self.late_defaults.iter().position(|d| settles(self, d)) {
            let d = self.late_defaults.remove(i);
            self.settle_defaults_of(d);
        }
    }

    /// Whether the variables `class` captures, if any, are known.
    pub(crate) fn captures_known(&self, class: usize) -> bool {
        !self.has_captured_fields(class) || self.class_captures.contains_key(&class)
    }

    /// Finds those of function `func`, whose parameters' types are used, if
    /// they are not known yet but can be.
    pub(crate) fn settle_default_params(&mut self, func: FuncId) {
        let Some(i) = self.late_defaults.iter().position(|d| d.func == func) else {
            return;
        };
        let class = self.late_defaults[i].class;
        if self.classes[class].state == ResolveState::Done && self.captures_known(class) {
            let d = self.late_defaults.remove(i);
            self.settle_defaults_of(d);
        }
    }

    fn settle_defaults_of(&mut self, LateDefaults { class, func }: LateDefaults) {
        let ns = self.class_ns(class);
        let env = self.classes[class].type_args.clone();
        let waited = self.captures_waited.take();
        self.with_ns(ns, |this| {
            this.with_type_env(&env, |this| this.settle_defaults_inner(class, func))
        });
        self.captures_waited = waited;
    }

    fn settle_defaults_inner(&mut self, class: usize, func: FuncId) {
        let decls = self.owned_params(func);
        let mut types = self.funcs[func.0 as usize].params.clone();
        // (What they are in the function, where a default value has replaced
        // `undefined`.)
        let mut inside = types.clone();
        let inner = inner_defaults(&decls);
        for (i, p) in decls.iter().enumerate() {
            let waited = types[i] == Ty::Error;
            let maybe_omitted = inner[i];
            if p.default.is_none() || !(waited || maybe_omitted) {
                continue;
            }
            inside[i] = match &p.ty {
                Some(t) => self.param_type_of(p, t),
                None => self.declared_param_type(p, &decls[..i], &inside, Some(class)),
            };
            if waited {
                types[i] = match inside[i] {
                    Ty::Error => Ty::Error,
                    ty if maybe_omitted => Ty::union([ty, Ty::Undefined]),
                    ty => ty,
                };
            }
        }
        self.funcs[func.0 as usize].params.clone_from(&types);
        if self.classes[class].ctor != func {
            return;
        }
        for f in self.classes[class].fields.iter_mut() {
            if let Some(i) = f.param.filter(|_| f.set_by == class) {
                if f.ty == Ty::Error {
                    f.ty = inside[i];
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
