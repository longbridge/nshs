//! Calls of methods that subclasses override.
//!
//! A class's vtable has a slot per method, and an override takes the slot
//! of what it overrides, when both take and return values the same way.
//! When they do not (`m(): number` overriding `m(): number | null`, an
//! optional parameter more), the override gets a slot of its own, for calls
//! made with its signature, and the old slot an [`MethodAdapter`]
//! converting calls made with the overridden one.
//!
//! Some slots are only added when a call needs them ([`LateSlot`]): those
//! of the instances of generic methods, and those of calls that leave out
//! arguments the method has default values for, which each class computes
//! itself.
//!
//! Every call goes through the vtable here: only when the whole program is
//! checked are all the subclasses known, and the calls that run one
//! function made direct (`Lowerer::devirtualize` in `mir`).

use crate::{
    diagnostics::{codes, Diagnostic, Span},
    hir::{self as hir, ExprKind, FuncId, Ty},
    types::{
        class::MethodInfo,
        defaults::Given,
        hir_build::mk,
        signature::{accepts_undefined, Callee, Passed},
        synth::{Params, SynthFunc},
        CheckState, Checker,
    },
};

/// Which method of a class: by name, and by type arguments when generic.
#[derive(Clone, PartialEq)]
struct MethodKey {
    name: String,
    type_args: Option<Vec<Ty>>,
}

/// A vtable slot added for a call, of the class declaring the method first
/// with the signature the call uses, and the same in all its subclasses.
#[derive(Clone)]
pub(crate) struct LateSlot {
    method: MethodKey,
    /// The arguments its calls pass, when not all of them.
    given: Option<Given>,
    slot: u32,
}

/// The method the calls through a vtable slot run, and the arguments they
/// pass, when not all of them.
#[derive(Clone)]
pub(crate) struct SlotMethod {
    method: MethodKey,
    given: Option<Given>,
}

impl SlotMethod {
    pub fn name(&self) -> &str {
        &self.method.name
    }

    /// Of a generic method.
    pub fn type_args(&self) -> &[Ty] {
        self.method.type_args.as_deref().unwrap_or_default()
    }
}

/// The method a call names, as the receiver's class has it.
#[derive(Clone, Copy)]
pub(crate) struct MethodRef<'a> {
    pub name: &'a str,
    /// Of a generic method.
    pub type_args: Option<&'a [Ty]>,
    pub slot: u32,
    pub func: FuncId,
}

/// Function `id`, taking calls of `func` of class `class` made with the
/// signature of `base`, which it overrides. Its body is built after
/// checking, when the inferred return types are known.
pub(crate) struct MethodAdapter {
    id: FuncId,
    class: usize,
    method: MethodKey,
    base: FuncId,
    func: FuncId,
    /// The arguments the calls pass, when not all of them.
    given: Option<Given>,
    /// The slot of `func`, which subclasses may override in turn. `None`
    /// for an adapter in a late slot: they have their own.
    slot: Option<u32>,
}

impl Checker<'_> {
    /// Whether method `func` overriding `base` takes or returns values
    /// another way, so calls made with `base`'s signature need converting:
    /// other parameter types or another number of parameters, or a return
    /// type that is not the same or a subclass. (One not inferred yet may
    /// turn out so.)
    fn override_changes_abi(&self, base: FuncId, func: FuncId) -> bool {
        if base == func {
            return false;
        }
        let b = &self.funcs[base.0 as usize];
        let f = &self.funcs[func.0 as usize];
        if b.params != f.params || self.func_shape(base).rest != self.func_shape(func).rest {
            return true;
        }
        match (b.ret, f.ret) {
            (Some(br), Some(fr)) if br == fr => false,
            (Some(br), Some(fr)) => match (self.class_index(br), self.class_index(fr)) {
                (Some(bc), Some(fc)) => !self.is_subclass(fc, bc),
                _ => true,
            },
            // (An abstract method without a return type has none.)
            (None, _) if b.state == CheckState::Done => false,
            _ => true,
        }
    }

    /// Puts method `func` of class `class`, which overrides `base`, in
    /// `vtable`. Returns its slot.
    pub(crate) fn override_method(
        &mut self,
        class: usize,
        vtable: &mut Vec<FuncId>,
        base: MethodRef,
        func: FuncId,
    ) -> u32 {
        if !self.override_changes_abi(base.func, func) {
            vtable[base.slot as usize] = func;
            return base.slot;
        }
        let own = vtable.len() as u32;
        vtable.push(func);
        let method = MethodKey {
            name: base.name.to_string(),
            type_args: None,
        };
        vtable[base.slot as usize] =
            self.declare_adapter(class, method, base.func, func, None, Some(own));
        own
    }

    fn declare_adapter(
        &mut self,
        class: usize,
        method: MethodKey,
        base: FuncId,
        func: FuncId,
        given: Option<Given>,
        slot: Option<u32>,
    ) -> FuncId {
        let name = format!("{}#override", self.funcs[func.0 as usize].name);
        let params = self.given_params(base, given);
        let id = self.push_synth_func(SynthFunc {
            name,
            params,
            ret: self.funcs[base.0 as usize].ret,
            hir: None,
            this_class: Some(class),
            class_scope: Some(class),
        });
        self.method_adapters.push(MethodAdapter {
            id,
            class,
            method,
            base,
            func,
            given,
            slot,
        });
        id
    }

    /// The function of class `class` for calls of its method `func` passing
    /// `given` with the signature of `base`: `func` itself, a filler of it,
    /// or an adapter.
    fn method_entry(
        &mut self,
        class: usize,
        method: &MethodKey,
        base: FuncId,
        func: FuncId,
        given: Option<Given>,
    ) -> FuncId {
        if self.override_changes_abi(base, func) {
            return self.declare_adapter(class, method.clone(), base, func, given, None);
        }
        let Some(given) = given else {
            return func;
        };
        let from = self.defaults_for(class, method, func, given);
        self.filler(func, given, from.unwrap_or(base))
    }

    /// The method whose default values a call of `func` of class `class`
    /// passing `given` uses: its own, or, when it does not declare the ones
    /// needed, those of the nearest method it overrides that does.
    fn defaults_for(
        &mut self,
        class: usize,
        method: &MethodKey,
        func: FuncId,
        given: Given,
    ) -> Option<FuncId> {
        let fixed = self.func_shape(func).fixed;
        let params = self.funcs[func.0 as usize].params.clone();
        let needed: Vec<usize> = (0..fixed)
            .filter(|&i| !given.passes(i) && !accepts_undefined(params[i]))
            .collect();
        let mut from = Some((class, func));
        while let Some((class, f)) = from {
            let decls = self.param_decls(f);
            if (needed.iter()).all(|&i| decls.get(i).is_some_and(|p| p.default.is_some())) {
                return Some(f);
            }
            from = self.overridden(class, method);
        }
        None
    }

    /// What calls method `m` of class `class` for the arguments `given`:
    /// itself, or with its default values.
    pub(crate) fn method_callee(
        &mut self,
        class: usize,
        m: &MethodInfo,
        given: Given,
    ) -> Option<FuncId> {
        if given == Given::first(self.func_shape(m.func).fixed) {
            return Some(m.func);
        }
        let key = MethodKey {
            name: m.name.clone(),
            type_args: m.type_args.clone(),
        };
        let from = self.defaults_for(class, &key, m.func, given)?;
        Some(self.filler(m.func, given, from))
    }

    /// Method `method` of the parent of class `class`.
    fn overridden(&mut self, class: usize, method: &MethodKey) -> Option<(usize, FuncId)> {
        let parent = self.classes[class].parent?;
        Some((parent, self.class_method(parent, method)?))
    }

    /// Method `method` of class `class`, own or inherited.
    fn class_method(&mut self, class: usize, method: &MethodKey) -> Option<FuncId> {
        let Some(args) = &method.type_args else {
            return Some(self.classes[class].method(&method.name)?.func);
        };
        let methods = &self.classes[class].generic_methods;
        let g = methods
            .iter()
            .find(|g| g.name == method.name && !g.is_static)?;
        let (owner, mi) = (g.owner, g.mi);
        let span = self.class_decl(owner).methods[mi].name.span;
        self.instantiate_method(owner, mi, args.clone(), span)
    }

    /// The vtable slot of the instance of generic method `name` with type
    /// arguments `args`, for receivers of class `class`.
    pub(crate) fn generic_slot(&mut self, class: usize, name: &str, args: &[Ty]) -> u32 {
        let method = MethodKey {
            name: name.to_string(),
            type_args: Some(args.to_vec()),
        };
        self.late_slot(class, method, None)
    }

    /// Whether method `name` is called on `any` values.
    pub(crate) fn called_on_any(&self, name: &str) -> bool {
        self.any_called_by_key || self.any_called.contains(name)
    }

    /// Makes `id`, the instance of `any` of a generic method, throw when the
    /// diagnostics from `n_diags` on say its body does not fit: no call was
    /// written for it.
    pub(crate) fn fail_any_method(&mut self, id: FuncId, n_diags: usize) {
        let failed =
            |d: &crate::diagnostics::Diagnostic| d.severity == crate::diagnostics::Severity::Error;
        let of_body = self.diags.split_off(n_diags);
        if !of_body.iter().any(failed) {
            of_body.into_iter().for_each(|d| self.diags.push(d));
            return;
        }
        let info = &self.funcs[id.0 as usize];
        let (name, ret) = (info.name.clone(), info.ret.unwrap_or(Ty::Any));
        let Some(span) = info.hir.as_ref().map(|f| f.span) else {
            return;
        };
        let mut ctx = self.method_ctx(None, None, crate::types::RetMode::Known(ret));
        let message = format!("`{name}` cannot be called through `any`");
        let undefined = crate::types::hir_build::mk(
            hir::ExprKind::Const(hir::Const::Undefined),
            Ty::Undefined,
            span,
        );
        let value = self.fail_as(&mut ctx, undefined, Ty::Undefined, &message, span);
        let body = &mut self.funcs[id.0 as usize].hir.as_mut().expect("a body").body;
        *body = vec![hir::Stmt::Expr(value)];
    }

    /// Makes the instances of `any` of the generic methods that calls on
    /// `any` values name; whether there are new ones.
    pub(crate) fn instantiate_any_methods(&mut self) -> bool {
        let mut new = false;
        if self.any_called.is_empty() && !self.any_called_by_key {
            return new;
        }
        for class in 0..self.classes.len() {
            if self.grown(class) {
                continue;
            }
            let named: Vec<(String, usize)> = (self.classes[class].generic_methods.iter())
                .filter(|g| !g.is_static && self.called_on_any(&g.name))
                .map(|g| {
                    (
                        g.name.clone(),
                        self.class_decl(g.owner).methods[g.mi].type_params.len(),
                    )
                })
                .collect();
            for (name, params) in named {
                let known = self.any_methods.get(&class);
                if known.is_some_and(|m| m.iter().any(|m| m.0 == name)) {
                    continue;
                }
                let key = MethodKey {
                    name: name.clone(),
                    type_args: Some(vec![Ty::Any; params]),
                };
                let func = self.for_unknown(class, |this| this.class_method(class, &key));
                let func = func.flatten();
                self.any_method_fns.extend(func);
                let slot = self.late_slot(class, key, None);
                self.any_methods
                    .entry(class)
                    .or_default()
                    .push((name, slot));
                new = true;
            }
        }
        new
    }

    /// What the calls through `slot` of class `class` run.
    pub(crate) fn slot_method(&self, class: usize, slot: u32) -> Option<SlotMethod> {
        std::iter::successors(Some(class), |&c| self.classes[c].parent).find_map(|c| {
            let c = &self.classes[c];
            if let Some(s) = c.late_slots.iter().find(|s| s.slot == slot) {
                return Some(SlotMethod {
                    method: s.method.clone(),
                    given: s.given,
                });
            }
            let m = c.methods.iter().find(|m| m.slot == slot)?;
            let method = MethodKey {
                name: m.name.clone(),
                type_args: None,
            };
            Some(SlotMethod {
                method,
                given: None,
            })
        })
    }

    /// The slot of class `class` for the calls of `m`.
    pub(crate) fn method_slot(&mut self, class: usize, m: SlotMethod) -> Option<u32> {
        if m.given.is_none() && m.method.type_args.is_none() {
            return Some(self.classes[class].method(m.name())?.slot);
        }
        self.class_method(class, &m.method)?;
        Some(self.late_slot(class, m.method, m.given))
    }

    /// The slot for calls of `method` on class `class` passing `given`:
    /// allocated in the whole hierarchy below the class declaring the
    /// method first with that signature, after every slot used there, and
    /// filled in every class of it.
    fn late_slot(&mut self, class: usize, method: MethodKey, given: Option<Given>) -> u32 {
        let func = self.class_method(class, &method);
        let mut root = class;
        while let Some((parent, base)) = self.overridden(root, &method) {
            if func.is_some_and(|f| self.override_changes_abi(base, f)) {
                break;
            }
            root = parent;
        }
        let known =
            (self.classes[root].late_slots.iter()).find(|s| s.method == method && s.given == given);
        if let Some(s) = known {
            return s.slot;
        }
        let tree = self.subclasses(root);
        let used = tree.iter().map(|&d| self.classes[d].vtable.len()).max();
        let slot = LateSlot {
            method,
            given,
            slot: used.unwrap_or(0) as u32,
        };
        self.classes[root].late_slots.push(slot.clone());
        for d in tree {
            self.fill_late_slot(d, root, &slot);
        }
        slot.slot
    }

    /// Puts class `class`'s method in `slot`, one of its base `root` (or
    /// its own), padding the vtable with it up to there.
    fn fill_late_slot(&mut self, class: usize, root: usize, slot: &LateSlot) {
        let base = self.class_method(root, &slot.method);
        let func = self.class_method(class, &slot.method);
        let (Some(base), Some(func)) = (base, func) else {
            return;
        };
        let f = match self.is_class_literal(class) {
            true => self.literal_method(class, &slot.method.name, base, slot.given),
            false => self.method_entry(class, &slot.method, base, func, slot.given),
        };
        let vtable = &mut self.classes[class].vtable;
        while vtable.len() <= slot.slot as usize {
            vtable.push(f);
        }
        vtable[slot.slot as usize] = f;
    }

    /// Fills the late slots the bases of class `idx` already have.
    pub(crate) fn fill_inherited_slots(&mut self, idx: usize, parent: Option<usize>) {
        let mut base = parent;
        while let Some(p) = base {
            for slot in self.classes[p].late_slots.clone() {
                self.fill_late_slot(idx, p, &slot);
            }
            base = self.classes[p].parent;
        }
    }

    /// Builds the bodies of the adapters declared so far. Returns whether
    /// there were any.
    pub(crate) fn build_method_adapters(&mut self) -> bool {
        let adapters = std::mem::take(&mut self.method_adapters);
        for a in &adapters {
            self.build_adapter(a);
        }
        // Those that turn out to convert nothing leave their slot to the
        // method. (Later ones first: theirs is the slot of a method an
        // earlier one calls.)
        for a in adapters.iter().rev() {
            let Some(own) = a.slot else { continue };
            if self.override_changes_abi(a.base, a.func) {
                continue;
            }
            for c in &mut self.classes {
                let Some(&func) = c.vtable.get(own as usize) else {
                    continue;
                };
                for f in c.vtable.iter_mut().filter(|f| **f == a.id) {
                    *f = func;
                }
            }
        }
        !adapters.is_empty()
    }

    fn build_adapter(&mut self, a: &MethodAdapter) {
        let span = match &self.funcs[a.func.0 as usize].source {
            crate::types::FuncSource::Method { class, method } => {
                self.class_decl(*class).methods[*method].name.span
            }
            _ => Span::default(),
        };
        let types = self.funcs[a.id.0 as usize].params.clone();
        let this = self.classes[a.class].ty;
        let params = Params::method(a.class, this, &types).at(span);
        let ret = self.funcs[a.base.0 as usize].ret.unwrap_or(Ty::Error);
        let mark = self.diags.len();
        let call = self.adapted_call(a, &params, span);
        let body = match call {
            Some(call) => self.return_converted(call, ret),
            None => None,
        };
        // (Without the warnings about conversions from `any`.)
        let fits = body.is_some() && !self.has_errors_since(mark);
        self.diags.truncate(mark);
        if !fits {
            self.incompatible_override(a, span);
        }
        let name = self.funcs[a.id.0 as usize].name.clone();
        let info = &mut self.funcs[a.id.0 as usize];
        info.ret = Some(ret);
        info.hir = Some(params.into_function(name, ret, body.unwrap_or_default(), &[]));
    }

    fn incompatible_override(&mut self, a: &MethodAdapter, span: Span) {
        let message = format!(
            "method `{}` is not compatible with `{}`, which it overrides",
            self.funcs[a.func.0 as usize].name, self.funcs[a.base.0 as usize].name
        );
        // (Once, whatever the arguments the adapters are for.)
        if !self.diags.iter().any(|d| d.message == message) {
            let error = Diagnostic::error(codes::TYPE_MISMATCH, message);
            self.diags.push(error.with_span(span));
        }
    }

    /// The call of `a.func` with the arguments `params` of adapter `a`,
    /// converted. `None` when they do not fit.
    fn adapted_call(
        &mut self,
        a: &MethodAdapter,
        params: &Params,
        span: Span,
    ) -> Option<hir::Expr> {
        let info = &self.funcs[a.func.0 as usize];
        let (types, ret) = (info.params.clone(), info.ret.unwrap_or(Ty::Error));
        let own = self.func_shape(a.func);
        let callee = Callee {
            params: &types,
            rest: own.rest,
            defaults: self.defaulted(a.func),
            bivariant: true,
        };
        let passed = Passed {
            shape: self.func_shape(a.base),
            given: a.given,
        };
        let (given, mut args) = self.passed_args(params, passed, &callee)?;
        args.insert(0, params.this());
        let callee = if given == Given::first(own.fixed) {
            a.func
        } else {
            let from = self.defaults_for(a.class, &a.method, a.func, given)?;
            self.filler(a.func, given, from)
        };
        let kind = match a.slot {
            Some(slot) => {
                let method = MethodRef {
                    name: &a.method.name,
                    type_args: a.method.type_args.as_deref(),
                    slot,
                    func: a.func,
                };
                self.virtual_call(a.class, method, callee, args)
            }
            None => ExprKind::Call { func: callee, args },
        };
        Some(mk(kind, ret, span))
    }

    /// The call of `method` of class `class`, `callee` being what takes the
    /// arguments given: the method, or the filler that computes the ones
    /// left out. The receiver's class fills them in, with its own default
    /// values: through a slot of its own.
    pub(crate) fn virtual_call(
        &mut self,
        class: usize,
        method: MethodRef,
        callee: FuncId,
        args: Vec<hir::Expr>,
    ) -> ExprKind {
        let slot = match self.filler_given(callee) {
            None => method.slot,
            Some(given) => {
                let key = MethodKey {
                    name: method.name.to_string(),
                    type_args: method.type_args.map(<[Ty]>::to_vec),
                };
                self.late_slot(class, key, Some(given))
            }
        };
        ExprKind::CallVirtual { slot, args }
    }
}
