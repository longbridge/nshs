//! Classes as values (C7e): `typeof C`, constructor types `new (...) => T`,
//! `new expr(args)`, `x instanceof expr`, and static members via class values.
//!
//! Each class used as a value gets a companion class (whose fields hold the
//! variables a local class captures, see `localclass.rs`) `#class:<Name>`
//! and a singleton module global initialized at the start of `init`. Its
//! `#new` method constructs an instance, `#hasInstance` performs `instanceof`,
//! static fields are exposed via `get#x` / `set#x` reading/writing the class's
//! real globals (keeping `C.x` and `cls.x` live-shared), and static methods
//! forward directly to `C.m`. `typeof C` and `new (...) => T` are structural
//! interfaces so subclasses and compatible constructors work seamlessly
//! through the existing itable dispatch (and devirtualize when monomorphic).

use std::rc::Rc;

use crate::{
    diagnostics::{
        codes,
        map::HashSet,
        names::{getter, setter, static_field, MemberName, MAKER, NEW_MEMBER},
        Span,
    },
    hir::{self as hir, ExprKind, FuncId, GlobalId, LocalId, Place, Ty},
    syntax::ast::{self, Access, TypeExpr},
    types::{
        class::{ClassInfo, FieldInfo, GenericMethod, MethodInfo, ResolveState, StaticMember},
        hir_build::{error_expr, mk, seq, used},
        iface::{CtorSig, IfaceInfo, Members},
        synth::{return_call, Params},
        Checker, FnCtx, GlobalInfo, RetMode,
    },
};

/// The user-facing class name without internal `#mK.` / `#localK.` / namespace
/// prefixes and type arguments.
pub(crate) fn short_class_name(name: &str) -> &str {
    let name = name.split('<').next().unwrap_or(name);
    name.rsplit('.').next().unwrap_or(name)
}

/// The `name` programs see of class `name`: none for a class expression
/// without one.
pub(crate) fn name_of_class(name: &str) -> &str {
    let name = short_class_name(name);
    match name.starts_with("#class") {
        true => "",
        false => name,
    }
}

/// The method of a class value telling whether what it holds of the class's
/// captured variables is what is staged.
const SAME_CAPTURES: &str = "#same";

/// The fields of a class value that hold what its class captures, and the
/// staging globals they are of (`localclass.rs`). None for a class that
/// captures nothing.
struct Held {
    comp: hir::ClassId,
    ty: Ty,
    globals: Vec<GlobalId>,
    fields: Vec<FieldInfo>,
    /// The field with the function that gives the object with the static
    /// members of the class (see [`ast::Statics`]).
    statics: Option<usize>,
}

/// A public static member of a class that is one of an object.
enum HeldStatic {
    /// Reads field `.0` of the object, of type `.1`.
    Get(usize, Ty),
    /// Writes it.
    Set(usize, Ty),
    Method(MethodInfo),
}

impl Held {
    /// The object field `i` gives from `place`.
    fn object(&self, i: usize, place: Place) -> hir::Expr {
        let ty = self.fields[i].ty;
        let (_, ret) = ty.signature().expect("a function giving the object");
        let callee = Box::new(mk(ExprKind::Load(place), ty, Span::default()));
        let args = Vec::new();
        mk(ExprKind::CallClosure { callee, args }, ret, Span::default())
    }

    /// Field `i` of `this`, and its staging global.
    fn places(&self, i: usize) -> (Place, Place) {
        let this = ExprKind::Load(Place::Local(LocalId(0)));
        let field = Place::Field {
            object: Box::new(mk(this, self.ty, Span::default())),
            class: self.comp,
            field: i as u32,
        };
        (field, Place::Global(self.globals[i]))
    }

    fn copy(&self, i: usize, to: Place, from: Place) -> hir::Stmt {
        let ty = self.fields[i].ty;
        let value = Box::new(mk(ExprKind::Load(from), ty, Span::default()));
        let assign = ExprKind::Assign { place: to, value };
        hir::Stmt::Expr(mk(assign, ty, Span::default()))
    }

    /// The constructor's body: the fields from what is staged.
    fn keep(&self) -> Vec<hir::Stmt> {
        let copy = |i| {
            let (field, global) = self.places(i);
            self.copy(i, field, global)
        };
        (0..self.fields.len()).map(copy).collect()
    }

    /// Stages what the fields hold.
    fn give_back(&self) -> Vec<hir::Stmt> {
        let copy = |i| {
            let (field, global) = self.places(i);
            self.copy(i, global, field)
        };
        (0..self.fields.len()).map(copy).collect()
    }

    /// Whether the fields hold what is staged.
    fn same(&self) -> hir::Expr {
        let load = |i: usize, p: Place| {
            let ty = self.fields[i].ty;
            Box::new(mk(ExprKind::Load(p), ty, Span::default()))
        };
        // (The first: whether anything was staged when the value was made.)
        let mut all = load(0, self.places(0).0);
        // (Each run of the function has its own object.)
        if let Some(i) = self.statics {
            let (field, global) = self.places(i);
            let same = ExprKind::Compare {
                op: hir::CmpOp::Eq,
                lhs: Box::new(self.object(i, field)),
                rhs: Box::new(self.object(i, global)),
            };
            let rhs = Box::new(mk(same, Ty::Bool, Span::default()));
            let both = ExprKind::Logical {
                and: true,
                lhs: all,
                rhs,
            };
            return mk(both, Ty::Bool, Span::default());
        }
        for i in 1..self.fields.len() {
            let (field, global) = self.places(i);
            let same = ExprKind::Compare {
                op: hir::CmpOp::Eq,
                lhs: load(i, field),
                rhs: load(i, global),
            };
            all = Box::new(mk(
                ExprKind::Logical {
                    and: true,
                    lhs: all,
                    rhs: Box::new(mk(same, Ty::Bool, Span::default())),
                },
                Ty::Bool,
                Span::default(),
            ));
        }
        *all
    }
}

impl Checker<'_> {
    /// The `length` of class `c`, one of the program's: how many parameters
    /// its constructor has before the first with a default value.
    pub(super) fn class_length(&self, c: usize) -> Option<f64> {
        if self.classes[c].item == usize::MAX || self.is_prelude_class(c) {
            return None;
        }
        let ctor = self.class_decl(c).ctor.as_ref();
        let params = ctor.into_iter().flat_map(|c| &c.params).map(|p| &p.param);
        let counted = params.take_while(|p| p.default.is_none() && !p.rest);
        Some(counted.count() as f64)
    }

    /// What `console.log` shows for class `c`.
    fn shown_class(&self, c: usize) -> String {
        let name = |c: usize| match name_of_class(&self.classes[c].name) {
            "" => "(anonymous)".to_string(),
            name => name.split('<').next().unwrap_or(name).to_string(),
        };
        if self.is_prelude_class(c) {
            return format!("[Function: {}]", name(c));
        }
        match self.classes[c].parent {
            Some(base) => format!("[class {} extends {}]", name(c), name(base)),
            None => format!("[class {}]", name(c)),
        }
    }

    /// Whether `ty` is a constructor / class-value type (`typeof C`,
    /// `new (...) => T`, or an interface with a construct signature).
    pub(crate) fn is_ctor_type(&self, ty: Ty) -> bool {
        if let Some(i) = self.iface_index(ty).map(|i| &self.ifaces[i]) {
            return i.members.ctor.is_some()
                || i.sigs
                    .iter()
                    .any(|s| matches!(s, ast::MemberSig::Ctor { .. }));
        }
        if let Some(c) = self.class_index(ty) {
            return self.classes[c].kind == hir::ClassKind::ClassValue;
        }
        false
    }

    /// Construct signature of a constructor / class-value type, if any.
    pub(crate) fn ctor_sig_of(&mut self, ty: Ty) -> Option<CtorSig> {
        self.members_of(ty).and_then(|m| m.ctor.clone())
    }

    /// Whether a constructor returning `have` satisfies a construct signature
    /// expecting `want` (covariant return type for reference / object types).
    pub(crate) fn covariant_ctor_ret(&mut self, have: Ty, want: Ty) -> bool {
        if have == want || have == Ty::Error || want == Ty::Error {
            return true;
        }
        if want.is_dynamic() {
            return true;
        }
        if self.upcasts_to(have, want) {
            return true;
        }
        if want.is_structural() && self.structural_mismatch(have, want) == Some(None) {
            return true;
        }
        if want.is_union()
            && want
                .members()
                .iter()
                .any(|&m| !m.is_nullish() && self.covariant_ctor_ret(have, m))
        {
            return true;
        }
        false
    }

    /// Interns a constructor type `[abstract] new (...params) => ret`.
    pub(crate) fn ctor_type(
        &mut self,
        params: Vec<Ty>,
        ret: Ty,
        rest: bool,
        is_abstract: bool,
    ) -> Ty {
        let key = (params.clone(), ret, rest, is_abstract);
        if let Some(&ty) = self.ctor_ifaces.get(&key) {
            return ty;
        }
        let mut display = String::new();
        if is_abstract {
            display.push_str("abstract ");
        }
        display.push_str("new (");
        for (i, p) in params.iter().enumerate() {
            if i > 0 {
                display.push_str(", ");
            }
            if rest && i + 1 == params.len() {
                display.push_str("...");
            }
            display.push_str(&p.to_string());
        }
        display.push_str(") => ");
        display.push_str(&ret.to_string());

        let ty = Ty::new_interface(&display);
        let mut methods = Vec::new();
        if !is_abstract {
            methods.push((NEW_MEMBER.to_string(), params.clone(), ret));
        }
        methods.push(("#hasInstance".to_string(), vec![Ty::Unknown], Ty::Bool));
        let members = Members {
            methods,
            rest_methods: rest.then(|| NEW_MEMBER.to_string()).into_iter().collect(),
            ctor: Some(CtorSig {
                params,
                ret,
                rest,
                is_abstract,
            }),
            ..Members::default()
        };
        self.ifaces.push(IfaceInfo {
            name: display,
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
        self.ctor_ifaces.insert(key, ty);
        ty
    }

    /// Resolves `typeof C` for a class `class`.
    pub(crate) fn class_typeof(&mut self, class: usize, span: Span) -> Ty {
        if !self.classes[class].type_params.is_empty() {
            return match self.typeof_class_instance(class, span) {
                Some(inst) => self.class_typeof(inst, span),
                None => Ty::Error,
            };
        }
        if let Some(&ty) = self.class_typeofs.get(&class) {
            return ty;
        }
        self.resolve_class(class);

        let short = short_class_name(&self.classes[class].name).to_string();
        let display = format!("typeof {short}");
        let ty = Ty::new_interface(&display);
        let iface_idx = self.ifaces.len();
        self.ifaces.push(IfaceInfo {
            name: display,
            ty,
            sigs: Rc::default(),
            extends: Vec::new(),
            members: Default::default(),
            state: ResolveState::InProgress,
            type_params: Vec::new(),
            type_args: Vec::new(),
            template: None,
            generic_instances: Vec::new(),
            class_base: None,
        });
        self.class_typeofs.insert(class, ty);

        let ctor_id = self.classes[class].ctor;
        let (ctor_params, _) = self.value_params(ctor_id);
        let ctor_rest = self.func_shape(ctor_id).rest;
        let mut rest_methods = HashSet::default();
        let class_ty = self.classes[class].ty;
        let is_abstract = self.classes[class].is_abstract;

        let mut methods = Vec::new();
        if !is_abstract {
            methods.push((NEW_MEMBER.to_string(), ctor_params.clone(), class_ty));
            if ctor_rest {
                rest_methods.insert(NEW_MEMBER.to_string());
            }
        }
        methods.push(("#hasInstance".to_string(), vec![Ty::Unknown], Ty::Bool));

        let statics = self.own_statics(class);

        let mut has_name = false;
        for (name, member) in statics {
            match member {
                StaticMember::Field {
                    global,
                    readonly,
                    access,
                    ..
                } => {
                    if access != Access::Public {
                        continue;
                    }
                    if name == "name" {
                        has_name = true;
                    }
                    let ft = self.static_field_ty(class, &name, global);
                    self.note_accessor(&name);
                    methods.push((getter(&name), Vec::new(), ft));
                    if !readonly {
                        methods.push((setter(&name), vec![ft], Ty::Void));
                    }
                }
                StaticMember::Method { func, access, .. } => {
                    if access != Access::Public {
                        continue;
                    }
                    if name.getter_of().unwrap_or(&name) == "name" {
                        has_name = true;
                    }
                    if let Some(prop) = name.accessor_of() {
                        self.note_accessor(prop);
                    }
                    let ret = self.method_ret(func, span);
                    let (params, _) = self.value_params(func);
                    if self.func_shape(func).rest {
                        rest_methods.insert(name.clone());
                    }
                    methods.push((name, params, ret));
                }
            }
        }
        for (name, member) in self.statics_members(class) {
            if name.getter_of().unwrap_or(&name) == "name" {
                has_name = true;
            }
            if let Some(prop) = name.accessor_of() {
                self.note_accessor(prop);
            }
            let (params, ret, rest) = match member {
                HeldStatic::Get(_, ty) => (Vec::new(), ty, false),
                HeldStatic::Set(_, ty) => (vec![ty], Ty::Void, false),
                HeldStatic::Method(m) => {
                    let ret = self.method_ret(m.func, span);
                    let rest = self.func_shape(m.func).rest;
                    (self.value_params(m.func).0, ret, rest)
                }
            };
            if rest {
                rest_methods.insert(name.clone());
            }
            methods.push((name, params, ret));
        }
        if !has_name {
            self.note_accessor("name");
            methods.push((getter("name"), Vec::new(), Ty::Str));
        }
        let has_length = |m: &(String, Vec<Ty>, Ty)| m.0.getter_of().unwrap_or(&m.0) == "length";
        if self.class_length(class).is_some() && !methods.iter().any(has_length) {
            self.note_accessor("length");
            methods.push((getter("length"), Vec::new(), Ty::F64));
        }

        self.ifaces[iface_idx].members = std::rc::Rc::new(Members {
            methods,
            rest_methods,
            ctor: Some(CtorSig {
                params: ctor_params,
                ret: class_ty,
                rest: ctor_rest,
                is_abstract,
            }),
            ..Members::default()
        });
        self.ifaces[iface_idx].state = ResolveState::Done;
        ty
    }

    /// Type of a static field `name` (with global `global`) of `class`,
    /// inferring from its initializer on demand if not yet checked.
    pub(crate) fn static_field_ty(&mut self, class: usize, name: &str, global: GlobalId) -> Ty {
        if let Some(ty) = self.globals[global.0 as usize].ty {
            return ty;
        }
        // Walk up to the declaring class to find the static field initializer.
        // (A generic class has its parent once it has type arguments.)
        let mut cur = Some(match self.classes[class].statics.get(name) {
            Some(StaticMember::Field { owner, .. }) if self.classes[class].parent.is_none() => {
                *owner
            }
            _ => class,
        });
        let mut found = None;
        let mut untyped = false;
        while let Some(c) = cur {
            if self.classes[c].item != usize::MAX {
                let decl = self.class_decl(c);
                if let Some(f) = decl
                    .fields
                    .iter()
                    .find(|f| f.is_static && f.name.name == name)
                {
                    untyped = f.init.is_none() && f.ty.is_none();
                    if let Some(init) = &f.init {
                        found = Some((c, init.clone(), f.readonly));
                        break;
                    }
                }
            }
            cur = self.classes[c].parent;
        }
        let Some((owner, init, readonly)) = found else {
            if untyped {
                return Ty::Any;
            }
            return Ty::Error;
        };
        if !self.typeof_pending.insert(global) {
            return Ty::Error;
        }
        let before = self.diags.len();
        let mut ctx = FnCtx::new(RetMode::Known(Ty::Void), true, self.globals.len());
        ctx.class_scope = Some(owner);
        let ns = self.class_ns(owner);
        let mut ty = Ty::Error;
        self.with_ns(ns, |this| {
            this.probe(&mut ctx, None, |this, ctx| {
                this.keep_literals = readonly;
                ty = this.check_expr(ctx, &init, None).ty;
            });
        });
        self.diags.truncate(before);
        self.typeof_pending.remove(&global);
        ty
    }

    /// Ensures the companion class `#class:<Name>` and singleton global for
    /// `class` exist; returns `(companion_class_idx, singleton_global_id)`.
    pub(crate) fn ensure_class_value(&mut self, class: usize, span: Span) -> (usize, GlobalId) {
        if let Some(&pair) = self.class_values.get(&class) {
            return pair;
        }
        let typeof_ty = self.class_typeof(class, span);
        // (The generic static methods: as functions of `any`; first, as they
        // may make other classes.)
        let of = &self.class_decl(class).name;
        let of = match self.in_prelude(of.span) {
            true => ast::Ident::prelude(&of.name, Span::default()),
            false => of.clone(),
        };
        let mut generics = Vec::new();
        for m in self.static_generics(class) {
            let function = self.generic_static(&of, &m, Span::default());
            let mut ctx = FnCtx::new(RetMode::Known(Ty::Any), false, self.globals.len());
            let function = self.check_expr(&mut ctx, &function, Some(Ty::Any));
            generics.push((m.name, function));
        }
        let short = short_class_name(&self.classes[class].name).to_string();
        let comp_name = format!("#class:{short}");
        let comp_ty = Ty::new_class(&comp_name);
        let comp = self.classes.len();

        // The constructor of the companion class, which keeps what `class`
        // captures.
        let params = Params::method(comp, comp_ty, &[]);
        let name = format!("{comp_name}.constructor");
        let held = self.held_captures(class, comp, comp_ty);
        let comp_ctor = self.build_func(name, params, Ty::Void, held.keep(), &[]);

        let mut methods: Vec<MethodInfo> = Vec::new();
        let mut vtable: Vec<FuncId> = Vec::new();
        let add_method = |this: &mut Self,
                          methods: &mut Vec<MethodInfo>,
                          vtable: &mut Vec<FuncId>,
                          name: String,
                          params: Vec<Ty>,
                          ret: Ty,
                          rest: bool,
                          body: Vec<hir::Stmt>| {
            let params = Params::method(comp, comp_ty, &params);
            let func = this.build_func(format!("{comp_name}.{name}"), params, ret, body, &[]);
            if rest {
                this.rest_methods.push(func);
            }
            let slot = vtable.len() as u32;
            vtable.push(func);
            methods.push(MethodInfo {
                name,
                func,
                slot,
                owner: comp,
                access: Access::Public,
                is_abstract: false,
                type_args: None,
            });
        };

        // `#new`: constructs an instance of `class` (only for concrete
        // classes).
        if !self.classes[class].is_abstract {
            let ctor_id = self.classes[class].ctor;
            let (ctor_params, given) = self.value_params(ctor_id);
            let class_ty = self.classes[class].ty;
            let mut body = held.give_back();
            let new_expr = mk(
                ExprKind::New {
                    class: hir::ClassId(class as u32),
                    ctor: self.given_callee(ctor_id, given),
                    args: Params::method(comp, comp_ty, &ctor_params).args(),
                },
                class_ty,
                Span::default(),
            );
            add_method(
                self,
                &mut methods,
                &mut vtable,
                NEW_MEMBER.to_string(),
                ctor_params,
                class_ty,
                self.func_shape(ctor_id).rest,
                {
                    body.push(hir::Stmt::Return(Some(new_expr)));
                    body
                },
            );
        }

        // `#hasInstance(x: any): boolean`: `return x instanceof Class`.
        let inst_expr = mk(
            ExprKind::InstanceOf {
                expr: Box::new(mk(
                    ExprKind::Load(Place::Local(LocalId(1))),
                    Ty::Unknown,
                    Span::default(),
                )),
                class: hir::ClassId(class as u32),
            },
            Ty::Bool,
            Span::default(),
        );
        add_method(
            self,
            &mut methods,
            &mut vtable,
            "#hasInstance".to_string(),
            vec![Ty::Unknown],
            Ty::Bool,
            false,
            vec![hir::Stmt::Return(Some(inst_expr))],
        );

        if !held.fields.is_empty() {
            let same = vec![hir::Stmt::Return(Some(held.same()))];
            let name = SAME_CAPTURES.to_string();
            add_method(
                self,
                &mut methods,
                &mut vtable,
                name,
                Vec::new(),
                Ty::Bool,
                false,
                same,
            );
        }

        // Public static fields (live getters/setters on the real globals) and
        // public static methods (forwarding calls).
        let statics = self.own_statics(class);

        let mut has_name = false;
        // The static fields, by when they were declared.
        let mut fields: Vec<(u32, (String, u32))> = Vec::new();
        for (name, member) in statics {
            match member {
                StaticMember::Field {
                    global,
                    readonly,
                    access,
                    owner,
                } => {
                    if name.starts_with('#') {
                        continue;
                    }
                    if name == "name" {
                        has_name = true;
                    }
                    let ft = self.static_field_ty(class, &name, global);
                    let load = mk(ExprKind::Load(Place::Global(global)), ft, Span::default());
                    add_method(
                        self,
                        &mut methods,
                        &mut vtable,
                        getter(&name),
                        Vec::new(),
                        ft,
                        false,
                        vec![hir::Stmt::Return(Some(load))],
                    );
                    if owner == class {
                        let getter = methods.last().expect("the getter").slot;
                        fields.push((global.0, (static_field(&name), getter)));
                    }
                    if !readonly && access == Access::Public {
                        let assign = mk(
                            ExprKind::Assign {
                                place: Place::Global(global),
                                value: Box::new(mk(
                                    ExprKind::Load(Place::Local(LocalId(1))),
                                    ft,
                                    Span::default(),
                                )),
                            },
                            ft,
                            Span::default(),
                        );
                        add_method(
                            self,
                            &mut methods,
                            &mut vtable,
                            setter(&name),
                            vec![ft],
                            Ty::Void,
                            false,
                            vec![hir::Stmt::Expr(assign)],
                        );
                    }
                }
                StaticMember::Method { func, access, .. } => {
                    if access != Access::Public {
                        continue;
                    }
                    if name.getter_of().unwrap_or(&name) == "name" {
                        has_name = true;
                    }
                    let ret = self.method_ret(func, span);
                    let (params, given) = self.value_params(func);
                    let rest = self.func_shape(func).rest;
                    let call = ExprKind::Call {
                        func: self.given_callee(func, given),
                        args: Params::method(comp, comp_ty, &params).args(),
                    };
                    let body = return_call(mk(call, ret, Span::default()), ret);
                    add_method(
                        self,
                        &mut methods,
                        &mut vtable,
                        name,
                        params,
                        ret,
                        rest,
                        body,
                    );
                }
            }
        }
        for (name, function) in generics {
            add_method(
                self,
                &mut methods,
                &mut vtable,
                getter(&name),
                Vec::new(),
                Ty::Any,
                false,
                vec![hir::Stmt::Return(Some(function))],
            );
        }
        fields.sort_by_key(|f| f.0);
        let mut fields: Vec<(String, u32)> = fields.into_iter().map(|f| f.1).collect();
        for (name, member) in self.statics_members(class) {
            let Some(i) = held.statics else { break };
            if name.getter_of().unwrap_or(&name) == "name" {
                has_name = true;
            }
            let object = held.object(i, held.places(i).0);
            let holder = self.class_index(object.ty).expect("a class");
            let field = |i: usize| Place::Field {
                object: Box::new(object.clone()),
                class: hir::ClassId(holder as u32),
                field: i as u32,
            };
            let field_name = match member {
                HeldStatic::Get(..) => name.getter_of().map(static_field),
                _ => None,
            };
            let (params, ret, rest, body) = match member {
                HeldStatic::Get(i, ty) => {
                    let load = mk(ExprKind::Load(field(i)), ty, Span::default());
                    (Vec::new(), ty, false, vec![hir::Stmt::Return(Some(load))])
                }
                HeldStatic::Set(i, ty) => {
                    let given = ExprKind::Load(Place::Local(LocalId(1)));
                    let value = Box::new(mk(given, ty, Span::default()));
                    let place = field(i);
                    let set = mk(ExprKind::Assign { place, value }, ty, Span::default());
                    (vec![ty], Ty::Void, false, vec![hir::Stmt::Expr(set)])
                }
                HeldStatic::Method(m) => {
                    let ret = self.method_ret(m.func, span);
                    let (params, given) = self.value_params(m.func);
                    let mut args = vec![object];
                    args.extend(Params::method(comp, comp_ty, &params).args());
                    let func = self.given_callee(m.func, given);
                    let call = mk(ExprKind::Call { func, args }, ret, Span::default());
                    let rest = self.func_shape(m.func).rest;
                    (params, ret, rest, return_call(call, ret))
                }
            };
            add_method(
                self,
                &mut methods,
                &mut vtable,
                name,
                params,
                ret,
                rest,
                body,
            );
            if let Some(name) = field_name {
                fields.push((name, methods.last().expect("the getter").slot));
            }
        }
        self.any_methods.insert(comp, fields);
        if !has_name {
            let name_lit = mk(
                ExprKind::Const(hir::Const::Str(name_of_class(&short).to_string())),
                Ty::Str,
                Span::default(),
            );
            add_method(
                self,
                &mut methods,
                &mut vtable,
                getter("name"),
                Vec::new(),
                Ty::Str,
                false,
                vec![hir::Stmt::Return(Some(name_lit))],
            );
        }
        let has_length = |m: &MethodInfo| m.name.getter_of().unwrap_or(&m.name) == "length";
        if let Some(n) = self.class_length(class) {
            if !methods.iter().any(has_length) {
                let n = mk(
                    ExprKind::Const(hir::Const::F64(n)),
                    Ty::F64,
                    Span::default(),
                );
                add_method(
                    self,
                    &mut methods,
                    &mut vtable,
                    getter("length"),
                    Vec::new(),
                    Ty::F64,
                    false,
                    vec![hir::Stmt::Return(Some(n))],
                );
            }
        }
        let shown = self.shown_class(class);
        self.shown_classes.insert(self.classes.len(), shown);

        self.classes.push(ClassInfo {
            name: comp_name.clone(),
            ty: comp_ty,
            item: usize::MAX,
            parent: None,
            fields: held.fields.into(),
            methods,
            vtable,
            statics: crate::diagnostics::map::HashMap::default(),
            ctor: comp_ctor,
            ctor_access: Access::Public,
            is_abstract: false,
            state: ResolveState::Done,
            anonymous: true,
            // (`JSON` is an object that is no function.)
            kind: match self.is_json(class) {
                true => hir::ClassKind::Plain,
                false => hir::ClassKind::ClassValue,
            },
            type_params: Vec::new(),
            type_args: Vec::new(),
            template: None,
            generic_methods: Vec::new(),
            late_slots: Vec::new(),
            operators: Vec::new(),
            index: None,
        });

        let global = GlobalId(self.globals.len() as u32);
        self.globals.push(GlobalInfo {
            name: format!("#cls#{class}"),
            ty: Some(typeof_ty),
            span: Span::default(),
            maybe_unset: false,
        });
        self.class_values.insert(class, (comp, global));
        (comp, global)
    }

    /// The public generic static methods of `class`. (Not of one that uses
    /// variables of the function around it: they are called with those.)
    fn static_generics(&self, class: usize) -> Vec<GenericMethod> {
        let c = &self.classes[class];
        if c.item == usize::MAX || self.captures(class) {
            return Vec::new();
        }
        let public = |m: &&GenericMethod| m.is_static && m.access == Access::Public;
        c.generic_methods.iter().filter(public).cloned().collect()
    }

    /// Whether `name` is one of the [`Self::static_generics`] of `class`.
    pub(crate) fn has_static_generic(&self, class: usize, name: &str) -> bool {
        self.static_generics(class).iter().any(|m| m.name == name)
    }

    /// Generic static method `m` of the class `of` names as a value: a
    /// function calling it, of parameters of any type.
    pub(crate) fn generic_static(
        &self,
        of: &ast::Ident,
        m: &GenericMethod,
        span: Span,
    ) -> ast::Expr {
        let e = |kind| ast::Expr { kind, span };
        let named = |name: String| e(ast::ExprKind::Ident(ast::Ident { name, span }));
        let any = || TypeExpr::Internal(Ty::Any.to_raw(), span);
        let mut params = Vec::new();
        let mut args = Vec::new();
        let decl = &self.class_decl(m.owner).methods[m.mi];
        // (`values: T` with `T extends readonly unknown[]`.)
        let of_array = |ty: &TypeExpr| match ty {
            TypeExpr::Named(id) => {
                let mut all = decl.type_params.iter();
                let constraint = all.find(|t| t.name.name == id.name)?.constraint.as_ref()?;
                let array =
                    |t: &TypeExpr| matches!(t, TypeExpr::Array(..) | TypeExpr::ReadonlyArray(..));
                Some(match constraint {
                    TypeExpr::Union(members, _) => members.iter().any(array),
                    one => array(one),
                })
            }
            _ => None,
        };
        for (i, p) in decl.params.iter().enumerate() {
            let name = format!("#p{i}");
            let arg = named(name.clone());
            let spread = |arg| e(ast::ExprKind::Spread(Box::new(arg)));
            args.push(match p.rest {
                true => spread(arg),
                false if p.ty.as_ref().and_then(of_array) == Some(true) => {
                    e(ast::ExprKind::Array(vec![spread(arg)]))
                }
                false => arg,
            });
            params.push(ast::Param {
                name: ast::Ident { name, span },
                ty: Some(match p.rest {
                    true => TypeExpr::Internal(Ty::array(Ty::Any).to_raw(), span),
                    false => any(),
                }),
                optional: p.optional || p.default.is_some(),
                default: None,
                rest: p.rest,
                pattern: None,
                span,
            });
        }
        let call = e(ast::ExprKind::Call {
            callee: Box::new(e(ast::ExprKind::Member {
                object: Box::new(e(ast::ExprKind::Ident(of.clone()))),
                property: ast::Ident {
                    name: m.name.clone(),
                    span,
                },
                optional: false,
            })),
            type_args: Vec::new(),
            args,
            optional: false,
        });
        e(ast::ExprKind::Lambda(Box::new(ast::Lambda {
            name: None,
            inferred_name: Some(m.name.clone()),
            params,
            ret: None,
            body: ast::LambdaBody::Expr(Box::new(call)),
            is_arrow: true,
            is_async: false,
            is_generator: false,
            span,
        })))
    }

    /// The static members of `class` itself, without those its object has
    /// (see [`Self::statics_members`]).
    fn own_statics(&mut self, class: usize) -> Vec<(String, StaticMember)> {
        let of_object = self.statics_members(class);
        let property = |name: &str| name.accessor_of().unwrap_or(name).to_owned();
        let of_object: HashSet<String> = of_object.iter().map(|m| property(&m.0)).collect();
        let statics = &self.classes[class].statics;
        let mut statics: Vec<(String, StaticMember)> = (statics.iter())
            .filter(|(name, _)| !of_object.contains(&property(name)))
            .map(|(name, &member)| (name.clone(), member))
            .collect();
        statics.sort_by(|a, b| a.0.cmp(&b.0));
        statics
    }

    /// The public static members of `class` that are those of an object (see
    /// [`ast::Statics`]), as members of its value.
    fn statics_members(&mut self, class: usize) -> Vec<(String, HeldStatic)> {
        let Some(statics) = self.class_decl(class).statics.clone() else {
            return Vec::new();
        };
        let Some(holder) = self.statics_holder(class) else {
            return Vec::new();
        };
        let public = |n: &str| !n.starts_with('#') && !statics.hidden.iter().any(|h| h == n);
        let mut members = Vec::new();
        for (i, f) in self.classes[holder].fields.iter().enumerate() {
            if f.name.starts_with('#') || f.name.is_captured() || f.name.own_method_of().is_some() {
                continue;
            }
            // (A `private` one is a property too.)
            members.push((getter(&f.name), HeldStatic::Get(i, f.ty)));
            if !f.readonly && public(&f.name) {
                members.push((setter(&f.name), HeldStatic::Set(i, f.ty)));
            }
        }
        for m in &self.classes[holder].methods {
            if public(&m.name) {
                members.push((m.name.clone(), HeldStatic::Method(m.clone())));
            }
        }
        members
    }

    /// What the value of `class` holds of the variables `class` captures.
    fn held_captures(&mut self, class: usize, comp: usize, ty: Ty) -> Held {
        let mut held = Held {
            comp: hir::ClassId(comp as u32),
            ty,
            globals: Vec::new(),
            fields: Vec::new(),
            statics: None,
        };
        let staging = self.staging_globals(class);
        if staging.is_empty() {
            return held;
        }
        // (Set once captures have been staged.)
        self.globals.push(GlobalInfo {
            name: format!("#staged#{class}"),
            ty: Some(Ty::Bool),
            span: Span::default(),
            maybe_unset: false,
        });
        held.globals.push(GlobalId(self.globals.len() as u32 - 1));
        held.globals.extend(staging);
        let object = self.class_decl(class).statics.as_ref();
        let captures = self.class_captures.get(&class);
        let object = object.zip(captures).and_then(|(s, captures)| {
            let capture = captures.iter().find(|c| c.name == s.object)?;
            held.globals.iter().position(|g| *g == capture.global)
        });
        held.statics = object;
        for (i, g) in held.globals.iter().enumerate() {
            held.fields.push(FieldInfo {
                name: format!("#held{i}"),
                ty: self.globals[g.0 as usize].ty.unwrap_or(Ty::Error),
                readonly: true,
                access: Access::Private,
                owner: comp,
                set_by: comp,
                narrowed: None,
                span: Span::default(),
                init: None,
                param: None,
            });
        }
        held
    }

    /// Evaluates class `class` in value position (e.g. `const C = MyClass;`).
    /// Of one that captures variables, the value holds them: each run of the
    /// function around it gives another (the mentions in one run the same).
    pub(crate) fn class_as_value(
        &mut self,
        ctx: &mut FnCtx,
        class: usize,
        span: Span,
    ) -> hir::Expr {
        if !self.classes[class].type_params.is_empty() {
            return match self.typeof_class_instance(class, span) {
                Some(inst) => self.class_as_value(ctx, inst, span),
                None => error_expr(span),
            };
        }
        let mut stmts = self.stage_class_captures_stmts(ctx, class, span);
        let typeof_ty = self.class_typeof(class, span);
        let (comp, global) = self.ensure_class_value(class, span);
        let value = mk(ExprKind::Load(Place::Global(global)), typeof_ty, span);
        let Some(same) = self.classes[comp].method(SAME_CAPTURES).map(|m| m.func) else {
            return value;
        };
        let staged = format!("#staged#{class}");
        let staged = self.globals.iter().position(|g| g.name == staged);
        let staged = GlobalId(staged.expect("made with the value") as u32);
        let assign = |g: GlobalId, value: hir::Expr| {
            let ty = value.ty;
            let value = Box::new(value);
            let place = Place::Global(g);
            mk(ExprKind::Assign { place, value }, ty, span)
        };
        let yes = mk(ExprKind::Const(hir::Const::Bool(true)), Ty::Bool, span);
        stmts.push(hir::Stmt::Expr(assign(staged, yes)));
        let (comp_ty, ctor) = (self.classes[comp].ty, self.classes[comp].ctor);
        let last = mk(ExprKind::Load(Place::Global(global)), comp_ty, span);
        let is_same = ExprKind::Call {
            func: same,
            args: vec![last],
        };
        let new = ExprKind::New {
            class: hir::ClassId(comp as u32),
            ctor,
            args: Vec::new(),
        };
        let value = mk(
            ExprKind::Cond {
                cond: Box::new(mk(is_same, Ty::Bool, span)),
                then: Box::new(value),
                else_: Box::new(assign(global, mk(new, typeof_ty, span))),
            },
            typeof_ty,
            span,
        );
        seq(stmts, value, typeof_ty, span)
    }

    /// The generic class that `e` of type `ty`, a constant, is.
    fn generic_alias(&mut self, ctx: &mut FnCtx, e: &ast::Expr, ty: Ty) -> Option<ast::Ident> {
        let ast::ExprKind::Ident(id) = &e.kind else {
            return None;
        };
        let constant = matches!(
            self.lookup(ctx, &id.name)?,
            crate::types::Binding::Local { mutable: false, .. }
                | crate::types::Binding::Captured(_)
                | crate::types::Binding::Global { mutable: false, .. }
        );
        let class = *self.class_typeofs.iter().find(|(_, t)| **t == ty)?.0;
        let template = self.classes[class].template.filter(|_| constant)?;
        let name = self.classes[template].name.clone();
        let found = matches!(self.lookup(ctx, &name), Some(crate::types::Binding::Class(c)) if c == template);
        found.then_some(ast::Ident { name, span: e.span })
    }

    /// Whether `ty` has a generic construct signature.
    fn makes_generic(&mut self, ty: Ty) -> bool {
        self.module.generic_ctors
            && self
                .members_of(ty)
                .is_some_and(|m| m.generic.iter().any(|g| g.0 == NEW_MEMBER))
    }

    /// The generic class `e` names as a value with the generic construct
    /// signature `target` has: what makes its instances.
    pub(crate) fn generic_maker(
        &mut self,
        ctx: &mut FnCtx,
        e: &ast::Expr,
        target: Ty,
    ) -> Option<ast::Expr> {
        let ast::ExprKind::Ident(id) = &e.kind else {
            return None;
        };
        let Some(crate::types::Binding::Class(class)) = self.lookup(ctx, &id.name) else {
            return None;
        };
        if self.classes[class].type_params.is_empty() || !self.makes_generic(target) {
            return None;
        }
        let name = format!("{}{MAKER}", self.classes[class].name);
        let Some(crate::types::Binding::Class(_)) = self.module_get(&name) else {
            return None;
        };
        Some(ast::Expr {
            kind: ast::ExprKind::New {
                class: ast::Ident { name, span: e.span },
                type_args: Vec::new(),
                args: Vec::new(),
            },
            span: e.span,
        })
    }

    /// `new expr(args)` where `expr` is a value of constructor type.
    pub(crate) fn new_from_value(
        &mut self,
        ctx: &mut FnCtx,
        callee_expr: &ast::Expr,
        type_args: &[ast::TypeExpr],
        args: &[ast::Expr],
        span: Span,
    ) -> hir::Expr {
        let callee = used(self.check_expr(ctx, callee_expr, None));
        if callee.ty == Ty::Error {
            return self.failed_call(ctx, args, span);
        }
        if self.makes_generic(callee.ty) {
            let e = |kind| ast::Expr { kind, span };
            let make = e(ast::ExprKind::Member {
                object: Box::new(callee_expr.clone()),
                property: ast::Ident {
                    name: NEW_MEMBER.into(),
                    span,
                },
                optional: false,
            });
            let call = e(ast::ExprKind::Call {
                optional: false,
                callee: Box::new(make),
                type_args: type_args.to_vec(),
                args: args.to_vec(),
            });
            return self.check_expr(ctx, &call, None);
        }
        if !type_args.is_empty() {
            if let Some(class) = self.generic_alias(ctx, callee_expr, callee.ty) {
                let new = ast::Expr {
                    kind: ast::ExprKind::New {
                        class,
                        type_args: type_args.to_vec(),
                        args: args.to_vec(),
                    },
                    span,
                };
                return self.check_expr(ctx, &new, None);
            }
        }
        if let Some(t) = type_args.first() {
            self.error(
                codes::NOT_IMPLEMENTED,
                "type arguments on a dynamic `new` expression are not supported",
                t.span(),
            );
        }
        if callee.ty == Ty::Any {
            // The class found at run time: `#new` of its value.
            self.perf(
                codes::PERF_ANY_CALL,
                "class of `new` chosen at run time (it is an `any` value)".into(),
                span,
                "give the class a type, `new (...) => T`",
            );
            return self.any_call(ctx, callee, Some(Ok((NEW_MEMBER, span))), args, span);
        }
        let (dispatch_ty, ctor) = if let Some(c) = self.ctor_sig_of(callee.ty) {
            (callee.ty, c)
        } else if callee.ty.is_union() {
            // A union of constructor types (e.g. `pickDog ? Dog : Cat`):
            // constructible when every member is a constructor with matching
            // parameter types.
            let members = callee.ty.members();
            let mut sigs = Vec::with_capacity(members.len());
            for m in members {
                if let Some(c) = self.ctor_sig_of(m) {
                    sigs.push(c);
                } else {
                    sigs.clear();
                    break;
                }
            }
            if !sigs.is_empty()
                && sigs
                    .iter()
                    .all(|s| s.params == sigs[0].params && s.rest == sigs[0].rest)
            {
                let is_abstract = sigs.iter().any(|s| s.is_abstract);
                let rets: Vec<Ty> = sigs.iter().map(|s| s.ret).collect();
                let ret = self.common_ctor_ret(&rets);
                let params = sigs[0].params.clone();
                let rest = sigs[0].rest;
                let common = self.ctor_type(params.clone(), ret, rest, is_abstract);
                (
                    common,
                    CtorSig {
                        params,
                        ret,
                        rest,
                        is_abstract,
                    },
                )
            } else {
                self.error(
                    codes::NOT_CALLABLE,
                    format!("`{}` is not constructible with `new`", callee.ty),
                    callee_expr.span,
                );
                return self.failed_call(ctx, args, span);
            }
        } else {
            self.error(
                codes::NOT_CALLABLE,
                format!("`{}` is not constructible with `new`", callee.ty),
                callee_expr.span,
            );
            return self.failed_call(ctx, args, span);
        };
        if ctor.is_abstract {
            self.error(
                codes::ABSTRACT,
                format!("cannot create an instance of abstract type `{}`", callee.ty),
                span,
            );
            return self.failed_call(ctx, args, span);
        }
        let Some(members) = self.members_of(dispatch_ty) else {
            return error_expr(span);
        };
        let Some(method_idx) = members.methods.iter().position(|m| m.0 == NEW_MEMBER) else {
            return error_expr(span);
        };
        let checked_args = if ctor.rest {
            self.check_rest_args(ctx, "constructor", &ctor.params, args, span)
        } else {
            self.check_args(ctx, "constructor", &ctor.params, args, span)
        };
        let iface = self.iface_id(dispatch_ty);
        let mut all = vec![callee];
        all.extend(checked_args);
        mk(
            ExprKind::CallIface {
                iface,
                method: method_idx as u32,
                args: all,
            },
            ctor.ret,
            span,
        )
    }

    /// Common return type for a union of constructor signatures: the lowest
    /// common base class when all returns are subclasses of a shared class,
    /// otherwise their union.
    fn common_ctor_ret(&self, rets: &[Ty]) -> Ty {
        if rets.iter().all(|&r| r == rets[0]) {
            return rets[0];
        }
        let classes: Option<Vec<usize>> = rets.iter().map(|&r| self.class_index(r)).collect();
        if let Some(classes) = classes {
            let mut ancestors = Vec::new();
            let mut cur = Some(classes[0]);
            while let Some(c) = cur {
                ancestors.push(c);
                cur = self.classes[c].parent;
            }
            for a in ancestors {
                if classes.iter().all(|&c| self.is_subclass(c, a)) {
                    return self.classes[a].ty;
                }
            }
        }
        Ty::union(rets.iter().copied())
    }

    /// Checks `args` against a signature whose last parameter is a rest array.
    pub(crate) fn check_rest_args(
        &mut self,
        ctx: &mut FnCtx,
        name: &str,
        params: &[Ty],
        args: &[ast::Expr],
        span: Span,
    ) -> Vec<hir::Expr> {
        let fixed = params.len() - 1;
        let rest_ty = params[fixed];
        let given = args.len().min(fixed);
        let mut out = self.check_args(ctx, name, &params[..fixed], &args[..given], span);
        out.push(self.rest_array(ctx, &args[given..], rest_ty, span));
        out
    }

    /// `lhs instanceof rhs` where `rhs` is a value of constructor type.
    pub(crate) fn instanceof_value(
        &mut self,
        ctx: &mut FnCtx,
        lhs: hir::Expr,
        rhs_expr: &ast::Expr,
        span: Span,
    ) -> hir::Expr {
        let rhs = used(self.check_expr(ctx, rhs_expr, None));
        if lhs.ty == Ty::Error || rhs.ty == Ty::Error {
            return error_expr(span);
        }
        if lhs.ty == Ty::Never {
            return hir::Expr {
                kind: hir::ExprKind::Const(hir::Const::Bool(false)),
                ty: Ty::Bool,
                span,
            };
        }
        if !lhs.ty.is_reference() || lhs.ty == Ty::Str {
            self.error(
                codes::TYPE_MISMATCH,
                format!("`instanceof` needs an object, found `{}`", lhs.ty),
                lhs.span,
            );
            return error_expr(span);
        }
        if rhs.ty == Ty::Any {
            // (The class found at run time.)
            let name = "#hasInstance";
            self.any_called.insert(name.to_string());
            let args = vec![rhs, Self::str_const(name, span), lhs];
            let is = self.any_prim(hir::InstPrim::ReflectCall, args, span);
            return self.cast_dynamic(is, Ty::Bool);
        }
        let Some(members) = self.members_of(rhs.ty) else {
            self.error(
                codes::NOT_A_CLASS,
                format!("`{}` is not a class constructor", rhs.ty),
                rhs_expr.span,
            );
            return error_expr(span);
        };
        let Some(method_idx) = members.methods.iter().position(|m| m.0 == "#hasInstance") else {
            self.error(
                codes::NOT_A_CLASS,
                format!("`{}` is not a class constructor", rhs.ty),
                rhs_expr.span,
            );
            return error_expr(span);
        };
        let iface = self.iface_id(rhs.ty);
        let lhs_any = self.coerce(lhs, Ty::Unknown);
        mk(
            ExprKind::CallIface {
                iface,
                method: method_idx as u32,
                args: vec![rhs, lhs_any],
            },
            Ty::Bool,
            span,
        )
    }

    /// Prepends singleton initializations (`#cls#c = new #class:C()`) to the
    /// start of `init` so class values are always ready before any user code.
    pub(crate) fn prepend_class_value_inits(&mut self) {
        // (Of a program others go on from: each value is made once.)
        let mut stmts = Vec::new();
        if !self.class_values.is_empty() {
            let mut pairs: Vec<(usize, (usize, GlobalId))> =
                self.class_values.iter().map(|(&c, &v)| (c, v)).collect();
            pairs.sort_by_key(|(c, _)| *c);
            for (class, (comp, global)) in pairs {
                let ctor = self.classes[comp].ctor;
                let ty = self.globals[global.0 as usize].ty.unwrap_or(Ty::Error);
                let new_obj = mk(
                    ExprKind::New {
                        class: hir::ClassId(comp as u32),
                        ctor,
                        args: Vec::new(),
                    },
                    ty,
                    Span::default(),
                );
                let mut made = hir::Stmt::Expr(mk(
                    ExprKind::Assign {
                        place: Place::Global(global),
                        value: Box::new(new_obj),
                    },
                    ty,
                    Span::default(),
                ));
                if let Some((file, key)) = self.class_run_key(class) {
                    made = self.run_once(file, &format!("{key} value"), vec![made]);
                }
                stmts.push(made);
            }
        }
        stmts.extend(self.init_classes_used());
        if !stmts.is_empty() {
            if let Some(init) = &mut self.init {
                stmts.append(&mut init.body);
                init.body = stmts;
            }
        }
    }

    /// Turns a dotted name `"a.b.c"` back into a member-access expression.
    pub(crate) fn dotted_to_expr(name: &ast::Ident) -> ast::Expr {
        let (of_prelude, path) = match name.name.strip_prefix(ast::PRELUDE_REF) {
            Some(path) => (true, path),
            None => (false, name.name.as_str()),
        };
        let mut parts = path.split('.');
        let first = parts.next().unwrap_or(path);
        let mut expr = ast::Expr {
            kind: ast::ExprKind::Ident(match of_prelude {
                true => ast::Ident::prelude(first, name.span),
                false => ast::Ident {
                    name: first.to_string(),
                    span: name.span,
                },
            }),
            span: name.span,
        };
        for p in parts {
            expr = ast::Expr {
                kind: ast::ExprKind::Member {
                    object: Box::new(expr),
                    property: ast::Ident {
                        name: p.to_string(),
                        span: name.span,
                    },
                    optional: false,
                },
                span: name.span,
            };
        }
        expr
    }
}
