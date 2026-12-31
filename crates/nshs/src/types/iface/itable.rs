//! Itables: which classes are used as which interfaces, and the functions
//! and fields calls and reads go to.

use std::{ops::Range, rc::Rc};

use super::{
    conform::{optional_field, Slot},
    Members,
};
use crate::{
    diagnostics::{
        map::{HashMap, HashSet},
        names::{MemberName, NEW_MEMBER},
        Span,
    },
    hir,
    hir::{ExprKind, Ty},
    types::{class::ResolveState, prelude::PreludeFn, prof, synth::Params, Checker, FuncSource},
};

/// The names under which values of a type with members `m` have
/// properties: fields (an object literal's getter `get#n#fn` as `n`),
/// methods, and accessors (as their properties).
fn member_names(m: &Members) -> HashSet<String> {
    let mut out = HashSet::default();
    for (n, _, _) in &m.fields {
        if let Some(p) = n.getter_of().and_then(MemberName::method_of) {
            out.insert(p.to_string());
        }
        out.insert(n.clone());
    }
    for (n, _, _) in &m.methods {
        if let Some(p) = n.accessor_of() {
            out.insert(p.to_string());
        }
        out.insert(n.clone());
    }
    out
}

/// The properties a value must have to convert to a type with members
/// `m` (see [`member_names`]): those that cannot be `undefined`, and the
/// methods.
fn required_names(m: &Members) -> Vec<String> {
    let optional = |t: Ty| t.has_member(Ty::Undefined) || matches!(t, Ty::Unknown | Ty::Any);
    let mut out: Vec<String> = m
        .fields
        .iter()
        .filter(|f| !optional(f.1))
        .map(|f| f.0.clone())
        .collect();
    for (n, ps, r) in &m.methods {
        let required = match (n.getter_of(), n.setter_of()) {
            (Some(p), _) => (!optional(*r)).then_some(p),
            (_, Some(p)) => ps.first().is_none_or(|&t| !optional(t)).then_some(p),
            _ => Some(n.as_str()),
        };
        out.extend(required.map(str::to_string));
    }
    out
}

/// For matching classes to an interface (see [`Checker::class_mismatch`]):
/// which of its members a class must have, and the others by the names of
/// the class members that decide whether a class has them. A class is
/// checked against the members it must have and those it has a member for:
/// an interface of optional members (the props of a component) has a
/// hundred of them, a class a few.
#[derive(Default)]
struct MemberIndex {
    /// The fields and methods a class without a member for them does not
    /// have.
    required: Vec<Slot>,
    /// The others, by the names of the class members for them.
    optional: HashMap<String, Vec<Slot>>,
}

/// The names of a class's members: fields, methods and accessors'
/// properties (`p` for `get#p`), each once.
fn member_names_of(c: &crate::types::class::ClassInfo) -> Vec<String> {
    let mut out: Vec<String> = c
        .fields
        .iter()
        .map(|f| f.name.as_str())
        .chain(
            c.methods
                .iter()
                .map(|m| m.name.accessor_of().unwrap_or(&m.name)),
        )
        .map(str::to_string)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn member_index(m: &Members) -> MemberIndex {
    let mut out = MemberIndex::default();
    for (i, (n, t, _)) in m.fields.iter().enumerate() {
        if optional_field(*t) {
            let slots = out.optional.entry(n.clone()).or_default();
            slots.push(Slot::Field(i));
        } else {
            out.required.push(Slot::Field(i));
        }
    }
    for (i, (n, ps, r)) in m.methods.iter().enumerate() {
        // (An optional property a class may not have, see
        // `class_mismatch_of`.)
        let property = if let Some(p) = n.getter_of() {
            (optional_field(*r) || r.is_nullable() && r.non_null().signature().is_some())
                .then_some(p)
        } else if let Some(p) = n.setter_of() {
            ps.first().is_some_and(|&t| optional_field(t)).then_some(p)
        } else {
            None
        };
        match property {
            // (Accessors count by their property's name, see
            // `Checker::class_member_names`.)
            Some(p) => {
                let slots = out.optional.entry(p.to_string()).or_default();
                slots.push(Slot::Method(i));
            }
            None => out.required.push(Slot::Method(i)),
        }
    }
    out
}

/// The interface methods the functions checked so far call.
#[derive(Default)]
struct CalledMethods {
    /// By interface and method.
    found: HashSet<(u32, u32)>,
    /// The fields they write, likewise.
    written: HashSet<(u32, u32)>,
    /// How many functions, and statements of the module's code, were
    /// looked at.
    seen: usize,
    seen_init: usize,
}

/// The classes that match an interface (see [`Checker::itable_classes`]).
pub(crate) struct Matched {
    /// Whether they were matched with narrower results.
    narrow: bool,
    /// How many classes there were.
    classes: usize,
    found: Rc<Vec<(usize, Vec<Slot>)>>,
}

/// The interfaces and itables made for what the program had then.
struct Itables {
    of: State,
    ifaces: Vec<hir::Iface>,
    itables: Vec<hir::ITable>,
    /// By interface, the itables of classes.
    itables_of: Vec<Range<usize>>,
    /// The entries left out: by interface and method, the itables of the
    /// classes with a member of their own for it.
    left_out: HashMap<(u32, u32), Vec<u32>>,
}

/// How much there is of what the itables are made from, all of which only
/// grows.
type State = [usize; 13];

impl CalledMethods {
    fn has(&self, at: (u32, u32)) -> bool {
        self.found.contains(&at)
    }

    /// Adds the calls of the functions made since: those not found before.
    fn add(&mut self, c: &Checker<'_>) -> Vec<(u32, u32)> {
        let mut new = Vec::new();
        let mut note = |e: &hir::Expr| {
            if let ExprKind::CallIface { iface, method, .. } = &e.kind {
                if self.found.insert((iface.0, *method)) {
                    new.push((iface.0, *method));
                }
            }
            if let ExprKind::Assign {
                place: hir::Place::IfaceField { iface, member, .. },
                ..
            } = &e.kind
            {
                self.written.insert((iface.0, *member));
            }
        };
        // (New statements of the module's code come first, see
        // `make_enum_values`.)
        let init = c.init.as_ref().map_or(&[][..], |f| &f.body);
        let new_init = &init[..init.len() - self.seen_init];
        // (A dispatcher is made again when more objects are used through it.)
        let again = c.views.dispatchers().map(|f| f.0 as usize);
        let funcs = (again.filter(|&f| f < self.seen)).chain(self.seen..c.funcs.len());
        let funcs = funcs.filter_map(|f| c.funcs[f].hir.as_ref());
        for s in funcs.flat_map(|f| &f.body).chain(new_init) {
            crate::types::hirwalk::visit_stmt(s, &mut note);
        }
        self.seen_init = init.len();
        self.seen = c.funcs.len();
        new
    }
}

impl Checker<'_> {
    /// Records that values of built-in type `from` became values of
    /// interface `iface` at `span`.
    pub(crate) fn note_builtin_impl(&mut self, from: Ty, iface: Ty, span: Span) {
        if !self
            .builtin_impls
            .iter()
            .any(|&(t, i, _)| t == from && i == iface)
        {
            self.builtin_impls.push((from, iface, span));
        }
    }

    /// Records that values of type `from` became ones of interface `to`, if
    /// `from` is iterable.
    pub(crate) fn note_iterable_as(&mut self, from: Ty, to: Ty) {
        if from != to
            && self.iterable_elem(from).is_some()
            && !self.iterables_as.contains(&(from, to))
        {
            self.iterables_as.push((from, to));
        }
    }

    /// Records that arrays of type `from` are used as arrays of type `to`
    /// (and so their elements, when arrays, likewise).
    pub(crate) fn note_array_upcast(&mut self, from: Ty, to: Ty) {
        let (Some(fe), Some(te)) = (from.elem(), to.elem()) else {
            return;
        };
        if fe == te || self.array_upcasts.contains(&(from, to)) {
            return;
        }
        self.array_upcasts.push((from, to));
        self.note_array_upcast(fe, te);
    }

    /// The array types whose values may be used as arrays of type `ty`
    /// (see `note_array_upcast`), `ty` first.
    fn array_subtypes(&self, ty: Ty) -> Vec<Ty> {
        let mut out = vec![ty];
        let mut i = 0;
        while i < out.len() {
            let elem = out[i].elem();
            for &(from, to) in &self.array_upcasts {
                if elem.is_some()
                    && to.elem() == elem
                    && !out.iter().any(|t| t.elem() == from.elem())
                {
                    out.push(from);
                }
            }
            i += 1;
        }
        out
    }

    /// The interfaces values of built-in types may be values of, with the
    /// type and where it became one: those they were converted to, and
    /// those such an interface converts to.
    fn builtin_uses(&mut self, iface: Ty) -> Vec<(Ty, Span)> {
        let mut out: Vec<(Ty, Span)> = Vec::new();
        for (from, i, span) in self.builtin_impls.clone() {
            if out.iter().any(|(t, _)| *t == from) {
                continue;
            }
            if i == iface || self.structural_mismatch(i, iface) == Some(None) {
                out.push((from, span));
            }
        }
        // (Of that interface, and those its values were converted to: to be of
        // any other, what their methods give would be viewed as its own.)
        let mut from = vec![iface];
        let mut k = 0;
        while k < from.len() {
            let to = from[k];
            k += 1;
            for &(of, _) in self.iterables_as.iter().filter(|p| p.1 == to) {
                if !from.contains(&of) {
                    from.push(of);
                }
            }
            let array = self.iterable_elem(to).map(Ty::array);
            let more = [Ty::array(Ty::F64), Ty::array(Ty::Bool), Ty::Str];
            for t in array.into_iter().chain(more) {
                if self.opened_impls.contains(&(t, to)) && out.iter().all(|o| o.0 != t) {
                    out.push((t, Span::default()));
                }
            }
        }
        out
    }

    /// Instantiates the prototype methods that implement the interfaces
    /// used dynamically for the built-in types converted to interfaces;
    /// returns whether any new function was created (to be checked).
    pub(crate) fn instantiate_builtin_impls(&mut self) -> bool {
        let before = self.funcs.len();
        let now = [
            self.used_ifaces.len(),
            self.builtin_impls.len(),
            self.opened_ifaces.len(),
            self.opened_impls.len(),
            self.iterables_as.len(),
        ];
        if std::mem::replace(&mut self.builtins_seen, now) == now {
            return false;
        }
        // What makes a generator of the iterator a class gives for an
        // `Iterable`, called by its entry in the itable, where an `any` is
        // used as one: which class it is of is not known (another value is
        // converted where it becomes one).
        for ty in self.opened_ifaces.clone() {
            let members = self.members_of(ty).unwrap_or_default();
            for (_, _, ret) in &members.methods {
                if let Some((iterated, elem, _)) = self.iterated(*ret) {
                    self.prelude_instance(iterated, &[elem]);
                    if iterated == PreludeFn::Iterated {
                        self.prelude_instance(PreludeFn::IteratedByName, &[elem]);
                    }
                }
            }
        }
        for ty in self.used_ifaces.clone() {
            let Some(members) = self.members_of(ty) else {
                continue;
            };
            for (from, _) in self.builtin_uses(ty) {
                if self.builtin_mismatch(from, &members) != Some(None) {
                    continue;
                }
                for (n, params, ret) in &members.methods {
                    let entry = self.builtin_entry(from, n, params, *ret);
                    entry.expect("matched method");
                }
            }
        }
        self.funcs.len() > before
    }

    /// The classes that get an itable for interface `ty` of `members`, with
    /// its members each has one of its own for or must have (the others are
    /// optional and absent). Those with functions to adapt only for an
    /// `open` one (see [`Checker::adapts_fn_field`]).
    fn itable_classes(
        &mut self,
        ty: Ty,
        members: &Members,
        index: &MemberIndex,
        open: bool,
    ) -> Rc<Vec<(usize, Vec<Slot>)>> {
        let narrow = self.narrowed_ifaces.contains(&ty);
        self.narrow_results = narrow;
        let saved = (
            std::mem::replace(&mut self.absent_ok, true),
            std::mem::replace(&mut self.quiet_mismatch, true),
        );
        // (Only the classes made since are matched again.)
        let known = self.matched.as_mut().and_then(|m| m.remove(&ty));
        let (from, mut out) = known
            .filter(|m| m.narrow == narrow)
            .map_or_else(Default::default, |m| (m.classes, m.found));
        let classes = self.classes.len();
        if from < classes {
            let new = self.itable_classes_(members, index, from);
            if !new.is_empty() {
                Rc::make_mut(&mut out).extend(new);
            }
        }
        if let Some(matched) = &mut self.matched {
            let found = out.clone();
            let known = Matched {
                narrow,
                classes,
                found,
            };
            matched.insert(ty, known);
        }
        if !open {
            let adapts: Vec<usize> = (out.iter().map(|c| c.0))
                .filter(|&class| self.adapts_fn_field(class, members))
                .collect();
            if !adapts.is_empty() {
                Rc::make_mut(&mut out).retain(|c| !adapts.contains(&c.0));
            }
        }
        (self.absent_ok, self.quiet_mismatch) = saved;
        self.narrow_results = false;
        out
    }

    /// [`Checker::itable_classes`], of the classes from `from` on.
    fn itable_classes_(
        &mut self,
        members: &Members,
        index: &MemberIndex,
        from: usize,
    ) -> Vec<(usize, Vec<Slot>)> {
        // (A class matches only with every member it must have: those with
        // the one the fewest classes have. An accessor's may be a field or a
        // method of its property's name, a method's a field.)
        let required: Vec<&str> = index
            .required
            .iter()
            .map(|&slot| match slot {
                Slot::Field(i) => members.fields[i].0.as_str(),
                Slot::Method(i) => {
                    let name = members.methods[i].0.as_str();
                    let accessor = name.accessor_of();
                    accessor.unwrap_or(name)
                }
            })
            .filter(|n| *n != NEW_MEMBER)
            .collect();
        let candidates: Vec<usize> = match self.classes_with_all(&required) {
            Some(classes) => classes,
            // Of optional properties only (a "weak type", as the props of a
            // component or a style): the classes with one of them, or with
            // no members (`{}`), as TypeScript allows to convert. (Others
            // given the type by `as` are read by name, without an itable.)
            None if index.required.is_empty()
                && members.ctor.is_none()
                && members.generic.is_empty() =>
            {
                let all: Vec<&str> = index.optional.keys().map(String::as_str).collect();
                self.classes_with_member_or_empty(&all)
            }
            None => (0..self.classes.len()).collect(),
        };
        let verify = std::env::var_os("NSHS_VERIFY_ITABLES").is_some();
        let mut names = std::mem::take(&mut self.class_member_names);
        let mut out = Vec::new();
        if verify && !required.is_empty() {
            for class in from..self.classes.len() {
                let c = &self.classes[class];
                let skip =
                    c.is_abstract || c.state != ResolveState::Done || !c.type_params.is_empty();
                if !skip && !candidates.contains(&class) {
                    assert!(
                        self.class_mismatch(class, members).is_some(),
                        "class `{}` matches an interface it has not the members of",
                        self.classes[class].name
                    );
                }
            }
        }
        for class in candidates.into_iter().filter(|&c| c >= from) {
            let c = &self.classes[class];
            if c.is_abstract || c.state != ResolveState::Done || !c.type_params.is_empty() {
                continue;
            }
            let mut only = index.required.clone();
            for n in names.entry(class).or_insert_with(|| member_names_of(c)) {
                if let Some(slots) = index.optional.get(n) {
                    only.extend(slots);
                }
            }
            only.sort_unstable();
            let ok = self
                .class_mismatch_of(class, members, Some(&only))
                .is_none();
            if verify && ok != self.class_mismatch(class, members).is_none() {
                panic!(
                    "class `{}` matches an interface on some members only",
                    self.classes[class].name
                );
            }
            if ok {
                out.push((class, only));
            }
        }
        self.class_member_names = names;
        out
    }

    /// Opens the interfaces that objects without an itable for them are used
    /// as: of a class with none of its properties, all optional, or of a
    /// subclass whose own property of that name has another type (`class
    /// HttpError extends Error { code = 42 }`, an `Error` used as `{ code?:
    /// string }`), or with a function property to adapt.
    fn open_partial_ifaces(&mut self) {
        let mut uses: Vec<(usize, Ty)> = self.partial_uses.iter().copied().collect();
        uses.retain(|(_, t)| self.used_iface_ids.contains_key(t));
        uses.sort_unstable_by_key(|(class, t)| (self.used_iface_ids[t], *class));
        let mut with_itables: HashMap<Ty, HashSet<usize>> = HashMap::default();
        for (class, t) in uses {
            if self.opened_ifaces.contains(&t) {
                continue;
            }
            let with_itable = with_itables.entry(t).or_insert_with(|| {
                let members = self.members_of(t).unwrap_or_default();
                let classes = self.itable_classes(t, &members, &member_index(&members), false);
                classes.iter().map(|c| c.0).collect()
            });
            let lacks = |c: &usize| !with_itable.contains(c) && !self.classes[*c].is_abstract;
            if self.subclasses(class).iter().any(lacks) {
                self.opened_ifaces.push(t);
            }
        }
    }

    /// Which of the interfaces `used` are open: one of `opened`, or one
    /// a value of them converts to. (A conversion needs every property
    /// the target requires: pairs without one are not tried, a trial
    /// costing as much as a failed conversion with its message.
    /// `NSHS_VERIFY_OPEN` tries them all, to check that.) `known` says so of
    /// the first ones, and how many of `opened` were looked at.
    fn open_ifaces(&mut self, used: &[Ty], opened: &[Ty], known: &mut Vec<(bool, usize)>) {
        let verify = std::env::var_os("NSHS_VERIFY_OPEN").is_some();
        let names: Vec<Option<HashSet<String>>> = opened
            .iter()
            .map(|&t| self.members_of(t).map(|m| member_names(&m)))
            .collect();
        known.resize(used.len(), (false, 0));
        for (&u, known) in used.iter().zip(known) {
            let (mut open, from) = *known;
            *known = (open, opened.len());
            if open || from == opened.len() {
                continue;
            }
            let required = self.members_of(u).map(|m| required_names(&m));
            for (k, &t) in opened.iter().enumerate().skip(from) {
                let may = match (&required, &names[k]) {
                    (Some(req), Some(have)) => req.iter().all(|n| have.contains(n)),
                    _ => true,
                };
                let fits = t == u || (may && self.can_coerce_to(t, u));
                if verify && !may && t != u && self.can_coerce_to(t, u) {
                    panic!("`{t}` converts to `{u}` without all of its required properties");
                }
                if fits {
                    open = true;
                    if !verify {
                        break;
                    }
                }
            }
            known.0 = open;
        }
    }

    /// Instantiates the generic methods that implement the generic
    /// interface methods called so far, in every class that gets an itable;
    /// returns whether any new function was created (to be checked).
    pub(crate) fn instantiate_iface_generics(&mut self) -> bool {
        let before = self.funcs.len();
        for ty in self.used_ifaces.clone() {
            let Some(idx) = self.iface_index(ty) else {
                continue;
            };
            let insts = self.ifaces[idx].generic_instances.clone();
            if insts.is_empty() {
                continue;
            }
            let members = self.members_of(ty).unwrap_or_default();
            let classes = self.itable_classes(ty, &members, &member_index(&members), true);
            for (class, _) in classes.iter() {
                for i in &insts {
                    self.generic_entry(*class, &members, i);
                }
            }
        }
        self.funcs.len() > before
    }

    /// Interfaces and itables of the program: every class that matches an
    /// interface accessed dynamically gets an itable for it.
    ///
    /// The entries of itables are functions made here. They may need others
    /// (an instance of a generic function converting a result), whose bodies
    /// may use new classes and interfaces and call more methods: all are
    /// checked, and what follows from them is made, until nothing is new.
    pub(crate) fn finish_ifaces(&mut self) -> (Vec<hir::Iface>, Vec<hir::ITable>) {
        self.matched = Some(HashMap::default());
        let mut fits = HashMap::default();
        let mut called = CalledMethods::default();
        let mut open = Vec::new();
        let unused = self.unused_entry();
        let mut made: Option<Itables> = None;
        let mut made = loop {
            self.make_enum_values();
            // (The classes and types are complete.)
            self.field_fits = Some(std::mem::take(&mut fits));
            self.register_ifaces();
            let more = called.add(self);
            let state = self.itables_state(&called);
            made = match made.filter(|m| m.of == state) {
                Some(done) if more.is_empty() && self.checked == self.funcs.len() => break done,
                Some(mut done) => {
                    self.add_called(more, &mut done);
                    Some(done)
                }
                None => Some(self.make_itables(state, &called, unused, &mut open)),
            };
            // (Kept without the field types compared for bodies.)
            fits = self.field_fits.take().unwrap_or_default();
            self.check_bodies(None);
        };
        self.dispatch_views();
        self.drop_uncalled(&called, &mut made.ifaces, &mut made.itables);
        if crate::types::timing_on() {
            eprintln!(
                "timing     interfaces: {} itables, {} entries",
                made.itables.len(),
                made.itables.iter().map(|t| t.methods.len()).sum::<usize>()
            );
        }
        (made.ifaces, made.itables)
    }

    fn itables_state(&self, called: &CalledMethods) -> State {
        let instances = self.ifaces.iter().map(|i| i.generic_instances.len());
        let (views, view_entries) = self.views.known();
        [
            self.classes.len(),
            self.used_ifaces.len(),
            self.opened_ifaces.len(),
            self.narrowed_ifaces.len(),
            instances.sum(),
            self.any_casts.len(),
            self.builtin_impls.len(),
            self.array_upcasts.len(),
            self.opened_impls.len(),
            self.iterables_as.len(),
            called.written.len(),
            views,
            view_entries,
        ]
    }

    /// Registers the interfaces that values are checked against or read
    /// through when the program runs, and opens those that need it.
    fn register_ifaces(&mut self) {
        // The object types of functions' parameters: a function called by
        // reflection (read from an `any`) converts its arguments to them.
        let params: Vec<Ty> = self
            .funcs
            .iter()
            .filter(|f| f.hir.is_some())
            .flat_map(|f| f.params.iter().copied())
            .collect();
        let mut seen = crate::diagnostics::map::HashSet::default();
        let mut todo = params;
        prof("interfaces: parameters", || {
            while let Some(x) = todo.pop() {
                if !seen.insert(x) {
                    continue;
                }
                for m in x.flat().members() {
                    if let Some(e) = m.elem() {
                        todo.push(e);
                    } else if m.is_structural() && m.signature().is_none() && !m.is_nullish() {
                        self.iface_id(m);
                    }
                }
            }
        });
        let opened_started = std::time::Instant::now();
        self.open_partial_ifaces();
        // (Objects of any class have the type of an index signature.)
        for t in self.used_ifaces.clone() {
            if self.index_type(t).is_some() && !self.opened_ifaces.contains(&t) {
                self.opened_ifaces.push(t);
            }
        }
        // The object types in the properties of open interfaces (read by
        // name, so checked at run time against their types: `Close[]`
        // checks its elements against `Close`'s interface).
        let mut k = 0;
        while k < self.opened_ifaces.len() {
            let t = self.opened_ifaces[k];
            k += 1;
            let members = self.members_of(t).unwrap_or_default();
            // (Function-typed properties: adapters for values from dynamic
            // objects, see `hir::Iface::field_adapters`.)
            let fn_props: Vec<Ty> = members
                .fields
                .iter()
                .map(|f| f.1)
                .chain(
                    members
                        .methods
                        .iter()
                        .filter(|m| m.0.is_getter() && m.1.is_empty())
                        .map(|m| m.2),
                )
                .filter(|&p| self.read_by_adapter(p))
                .collect();
            for p in fn_props {
                self.any_to_callable(p);
            }
            self.register_nested_ifaces(members.fields.iter().map(|f| f.1).collect());
        }
        // The object types in the optional properties of all of them: those
        // a class does not have, or has of a narrower type, are read by name
        // (`hir::ABSENT_FIELD`, `opt_method_getter_thunk`), and checked.
        let mut k = 0;
        while k < self.used_ifaces.len() {
            let t = self.used_ifaces[k];
            k += 1;
            let members = self.members_of(t).unwrap_or_default();
            // (Those with functions: by adapters, as above.)
            for (_, t, _) in &members.fields {
                if optional_field(*t) && self.read_by_adapter(*t) {
                    self.any_to_callable(*t);
                }
            }
            let optional: Vec<Ty> = members
                .fields
                .iter()
                .map(|f| f.1)
                .chain(
                    members
                        .methods
                        .iter()
                        .filter(|m| m.0.is_getter() && m.1.is_empty())
                        .map(|m| m.2),
                )
                .filter(|&t| optional_field(t))
                .collect();
            self.register_nested_ifaces(optional);
        }
        crate::diagnostics::timing::add("interfaces: opened", opened_started.elapsed());
    }

    /// Makes the interfaces and itables, for the methods `called`; `state`
    /// is that of the program. (Those made for an earlier one are made
    /// again: their functions are kept.)
    fn make_itables(
        &mut self,
        state: State,
        called: &CalledMethods,
        unused: hir::FuncId,
        open: &mut Vec<(bool, usize)>,
    ) -> Itables {
        let mut ifaces = Vec::new();
        let mut itables = Vec::new();
        let used = self.used_ifaces.clone();
        // Open interfaces: those an `as` gave to objects without all of
        // their members, and those such values convert to.
        let opened = self.opened_ifaces.clone();
        prof("interfaces: open", || {
            self.open_ifaces(&used, &opened, open)
        });
        if crate::types::timing_on() {
            eprintln!(
                "timing     interfaces: {} used, {} opened, {} classes",
                used.len(),
                opened.len(),
                self.classes.len()
            );
        }
        // Only the methods (and accessors) that some call names get their
        // functions: an object type of many optional properties is one of
        // hundreds of classes, and an accessor for each of both would be
        // most of the program.
        let mut left_out: HashMap<(u32, u32), Vec<u32>> = HashMap::default();
        let mut itables_of: Vec<Range<usize>> = Vec::new();
        for (k, ty) in used.iter().enumerate() {
            let first_itable = itables.len();
            let members = prof("interfaces: members", || {
                self.members_of(*ty).unwrap_or_default()
            });
            let insts = self
                .iface_index(*ty)
                .map(|i| self.ifaces[i].generic_instances.clone())
                .unwrap_or_default();
            // (Function-typed fields: the classes that hold such values.)
            let holders = |this: &Self, n: &str, t: Ty| -> Option<Vec<u32>> {
                this.read_by_adapter(t).then(|| {
                    this.classes_with_field(n)
                        .into_iter()
                        .filter(|&c| {
                            this.classes[c]
                                .field(n)
                                .map(|(_, f)| f.ty)
                                .is_some_and(|h| this.fn_field_fits(h, t))
                        })
                        .map(|c| c as u32)
                        .collect()
                })
            };
            // (By member: the classes holding its function values.)
            type Holders = Vec<Option<Vec<u32>>>;
            let (field_classes, getter_classes): (Holders, Holders) =
                prof("interfaces: holders", || {
                    (
                        members
                            .fields
                            .iter()
                            .map(|(n, t, _)| holders(self, n, *t))
                            .collect(),
                        members
                            .methods
                            .iter()
                            .map(|(n, _, r)| n.getter_of().and_then(|p| holders(self, p, *r)))
                            .collect(),
                    )
                });
            let adapter = |this: &Self, held: &Option<Vec<u32>>, t: Ty| {
                held.as_ref()
                    .filter(|_| open[k].0 || optional_field(t))
                    .and_then(|_| this.any_casts.get(&t).copied().flatten())
            };
            let field_adapters = members
                .fields
                .iter()
                .zip(&field_classes)
                .map(|((_, t, _), held)| adapter(self, held, *t))
                .collect();
            let getter_adapters = members
                .methods
                .iter()
                .zip(&getter_classes)
                .map(|((_, _, r), held)| adapter(self, held, *r))
                .collect();
            ifaces.push(hir::Iface {
                field_classes,
                getter_classes,
                field_adapters,
                getter_adapters,
                method_sigs: members
                    .methods
                    .iter()
                    .map(|(n, ps, r)| (ps.clone(), *r, members.rest_methods.contains(n)))
                    .chain(insts.iter().map(|(_, _, ps, r)| (ps.clone(), *r, false)))
                    .collect(),
                open: open[k].0,
                ty: *ty,
                array: self.iterable_elem(*ty).map(Ty::array),
                fields: members
                    .fields
                    .iter()
                    .map(|(n, t, _)| hir::Field {
                        declared: false,
                        internal: false,
                        name: n.clone(),
                        ty: *t,
                    })
                    .collect(),
                methods: members
                    .methods
                    .iter()
                    .map(|m| m.0.clone())
                    .chain(insts.iter().map(|(n, tys, _, _)| {
                        format!("{n}<{}>", crate::types::generics::type_list(tys))
                    }))
                    .collect(),
            });
            let match_started = std::time::Instant::now();
            let classes = prof("interfaces: matching classes", || {
                self.itable_classes(*ty, &members, &member_index(&members), open[k].0)
            });
            if crate::types::timing_on() && match_started.elapsed().as_millis() >= 100 {
                eprintln!(
                    "timing     slow match: {:.1} ms, {} classes, {} fields, {} methods: {}",
                    match_started.elapsed().as_secs_f64() * 1000.0,
                    classes.len(),
                    members.fields.len(),
                    members.methods.len(),
                    ty
                );
            }
            let itables_started = std::time::Instant::now();
            // (The entries of the members a class does not have, shared by
            // all: made when first needed.)
            let mut absent: Vec<Option<hir::FuncId>> = vec![None; members.methods.len()];
            let iface = k as u32;
            let implementing: Vec<usize> = classes.iter().map(|c| c.0).collect();
            for (class, own) in classes.iter() {
                let class = *class;
                let generic: Vec<hir::FuncId> = insts
                    .iter()
                    .map(|i| {
                        self.generic_entry(class, &members, i)
                            .unwrap_or_else(|| self.mismatch_entry(&i.0))
                    })
                    .collect();
                let mut fields = vec![hir::ABSENT_FIELD; members.fields.len()];
                let mut entries = vec![None; members.methods.len()];
                for slot in own {
                    match *slot {
                        Slot::Field(i) => {
                            let (n, t, _) = &members.fields[i];
                            if let Some((field, f)) = self.classes[class].field(n) {
                                // (Of a narrower type: written by name,
                                // which checks the value.)
                                let fty = f.seen_ty();
                                let written = called.written.contains(&(iface, i as u32));
                                if fty.within(*t) || !written && self.matched_field_retypes(fty, *t)
                                {
                                    fields[i] = field as u32;
                                }
                            }
                        }
                        Slot::Method(i) => {
                            let at = (k as u32, i as u32);
                            entries[i] = Some(if called.has(at) {
                                self.itable_entry(class, &members, i)
                            } else {
                                left_out.entry(at).or_default().push(itables.len() as u32);
                                unused
                            });
                        }
                    }
                }
                let mut methods = Vec::with_capacity(entries.len() + generic.len());
                for (i, own) in entries.into_iter().enumerate() {
                    methods.push(match own.or(absent[i]) {
                        Some(f) => f,
                        None if !called.has((k as u32, i as u32)) => unused,
                        None => {
                            let f = self.itable_entry(class, &members, i);
                            *absent[i].insert(f)
                        }
                    });
                }
                methods.extend(generic);
                itables.push(hir::ITable {
                    class: hir::Implementor::Class(hir::ClassId(class as u32)),
                    iface: hir::IfaceId(k as u32),
                    fields,
                    methods,
                });
            }
            crate::diagnostics::timing::add("interfaces: class itables", itables_started.elapsed());
            // Built-in values: one itable per type (readonly arrays share
            // the itable of their mutable type, see `crate::mir::ArrayType`).
            let mut seen: Vec<Option<Ty>> = Vec::new();
            let uses = prof("interfaces: builtin uses", || self.builtin_uses(*ty));
            for (from, _) in uses {
                if self.builtin_mismatch(from, &members) != Some(None) {
                    continue;
                }
                let methods: Vec<hir::FuncId> = members
                    .methods
                    .iter()
                    .map(|(n, params, ret)| {
                        let entry = self.builtin_entry(from, n, params, *ret);
                        entry.expect("matched method")
                    })
                    .collect();
                // Arrays used as arrays of `from` run its implementation.
                for t in self.array_subtypes(from) {
                    if seen.contains(&t.elem()) {
                        continue;
                    }
                    seen.push(t.elem());
                    itables.push(hir::ITable {
                        class: hir::Implementor::Builtin(t),
                        iface: hir::IfaceId(k as u32),
                        fields: Vec::new(),
                        methods: methods.clone(),
                    });
                }
            }
            itables_of.push(first_itable..itables.len());
            for (class, entries) in self.viewed_implementors(*ty, &implementing) {
                let names = members.methods.iter().map(|m| &m.0);
                let names = names.chain(insts.iter().map(|i| &i.0));
                let methods = names
                    .map(|name| match entries.iter().find(|e| e.0 == *name) {
                        Some(&(_, f)) => f,
                        None => self.mismatch_entry(name),
                    })
                    .collect();
                itables.push(hir::ITable {
                    class: hir::Implementor::Class(hir::ClassId(class as u32)),
                    iface: hir::IfaceId(iface),
                    fields: vec![hir::ABSENT_FIELD; members.fields.len()],
                    methods,
                });
            }
        }
        Itables {
            of: state,
            ifaces,
            itables,
            itables_of,
            left_out,
        }
    }

    /// Makes the entries of the methods `more`, whose calls were found since
    /// `made` was. (Usually none.)
    fn add_called(&mut self, more: Vec<(u32, u32)>, made: &mut Itables) {
        for (k, i) in more {
            let ty = self.used_ifaces[k as usize];
            let members = self.members_of(ty).unwrap_or_default();
            let i = i as usize;
            // (Those of generic methods are all made.)
            if i >= members.methods.len() {
                continue;
            }
            let own = made.left_out.remove(&(k, i as u32)).unwrap_or_default();
            let mut absent = None;
            for t in made.itables_of[k as usize].clone() {
                let hir::Implementor::Class(class) = made.itables[t].class else {
                    continue;
                };
                let class = class.0 as usize;
                made.itables[t].methods[i] = if own.binary_search(&(t as u32)).is_ok() {
                    self.itable_entry(class, &members, i)
                } else {
                    *absent.get_or_insert_with(|| self.itable_entry(class, &members, i))
                };
            }
        }
    }

    /// Leaves the methods no call names out of the itables: each
    /// interface has those called first, and its itables only these.
    fn drop_uncalled(
        &mut self,
        called: &CalledMethods,
        ifaces: &mut [hir::Iface],
        itables: &mut [hir::ITable],
    ) {
        fn reorder<T>(list: &mut Vec<T>, order: &[u32]) {
            let mut old: Vec<Option<T>> = std::mem::take(list).into_iter().map(Some).collect();
            list.extend(
                order
                    .iter()
                    .map(|&i| old[i as usize].take().expect("each once")),
            );
        }
        // By interface: the methods in their new order (`None`: as they
        // were), and how many are called.
        let orders: Vec<Option<(Vec<u32>, usize)>> = ifaces
            .iter()
            .enumerate()
            .map(|(k, i)| {
                // (Instances of generic methods come after the others, and
                // a class may have fewer.)
                let generic = self
                    .iface_index(i.ty)
                    .is_some_and(|i| !self.ifaces[i].generic_instances.is_empty());
                let (mut order, rest): (Vec<u32>, Vec<u32>) =
                    (0..i.methods.len() as u32).partition(|&m| called.has((k as u32, m)));
                let n_called = order.len();
                order.extend(rest);
                (!generic).then_some((order, n_called))
            })
            .collect();
        for (i, order) in ifaces.iter_mut().zip(&orders) {
            if let Some((order, _)) = order {
                reorder(&mut i.methods, order);
                reorder(&mut i.method_sigs, order);
                reorder(&mut i.getter_classes, order);
                reorder(&mut i.getter_adapters, order);
            }
        }
        for t in itables {
            if let Some((order, n)) = &orders[t.iface.0 as usize] {
                t.methods = order[..*n].iter().map(|&m| t.methods[m as usize]).collect();
            }
        }
        // The calls name them by their new places.
        let places: Vec<Option<Vec<u32>>> = orders
            .into_iter()
            .map(|o| {
                let (order, _) = o?;
                let mut places = vec![0; order.len()];
                for (to, from) in order.into_iter().enumerate() {
                    places[from as usize] = to as u32;
                }
                Some(places)
            })
            .collect();
        let mut to_new = |e: &mut hir::Expr| {
            if let ExprKind::CallIface { iface, method, .. } = &mut e.kind {
                if let Some(Some(places)) = places.get(iface.0 as usize) {
                    *method = places[*method as usize];
                }
            }
        };
        let funcs = self.funcs.iter_mut().filter_map(|f| f.hir.as_mut());
        for f in funcs.chain(&mut self.init) {
            for s in &mut f.body {
                crate::types::hirwalk::visit_stmt_mut(s, &mut to_new);
            }
        }
    }

    /// The entry of the interface methods no call names: never called.
    fn unused_entry(&mut self) -> hir::FuncId {
        let params = Params::function(&[], Span::default());
        let body = vec![hir::Stmt::Return(None)];
        self.build_func("<unused>".into(), params, Ty::Void, body, &[])
    }

    /// The function of class `class` for method `i` of an interface with
    /// `members`, which it has (`class_mismatch`).
    fn itable_entry(&mut self, class: usize, members: &Members, i: usize) -> hir::FuncId {
        let known = self.funcs.len();
        let (entry, d) = self.speculate(|c| c.make_itable_entry(class, members, i));
        if !d.has_errors() {
            return entry;
        }
        // (What it converts does not fit after all: a `TypeError`, also when
        // the function, which is kept, is asked for again.)
        let name = &members.methods[i].0;
        let id = entry.0 as usize;
        if id < known || !matches!(self.funcs[id].source, FuncSource::Synthesized) {
            return self.mismatch_entry(name);
        }
        let fail = self.mismatch(name);
        if let Some(made) = &mut self.funcs[id].hir {
            made.body = fail;
        }
        entry
    }

    fn make_itable_entry(&mut self, class: usize, members: &Members, i: usize) -> hir::FuncId {
        let (n, params, ret) = &members.methods[i];
        if let Some(m) = self.classes[class].method(n).cloned() {
            self.method_thunk(class, &m, &members.signature(i))
        } else if let Some(prop) = n.getter_of() {
            if let Some((fi, f)) = self.classes[class].field(prop) {
                let fty = f.ty;
                if fty == *ret {
                    self.make_field_accessor_thunk(class, prop, fi, fty, false)
                } else {
                    self.converting_field_thunk(class, prop, fi, fty, *ret, false)
                        .expect("a getter converts (`class_mismatch`)")
                }
            } else {
                self.opt_method_getter_thunk(class, prop, *ret)
            }
        } else if let Some(prop) = n.setter_of() {
            match self.classes[class].field(prop) {
                Some((fi, f)) if f.ty == params[0] => {
                    let fty = f.ty;
                    self.make_field_accessor_thunk(class, prop, fi, fty, true)
                }
                Some((fi, f)) => {
                    let fty = f.ty;
                    self.converting_field_thunk(class, prop, fi, fty, params[0], true)
                        .unwrap_or_else(|| self.no_setter_thunk(class, prop, params))
                }
                None if self.has_member_named(class, prop) => {
                    self.no_setter_thunk(class, prop, params)
                }
                None => self.dyn_setter_thunk(class, prop, params[0]),
            }
        } else {
            self.function_member_thunk(class, n, &members.signature(i))
        }
    }

    /// Registers the object types in `types` (their members', elements',
    /// tuples' elements) as interfaces, for values read by name and checked
    /// against them.
    fn register_nested_ifaces(&mut self, mut todo: Vec<Ty>) {
        let mut seen = Vec::new();
        while let Some(x) = todo.pop() {
            if seen.contains(&x) {
                continue;
            }
            seen.push(x);
            for m in x.flat().members() {
                if let Some(e) = m.elem() {
                    todo.push(e);
                } else if let Some(es) = m.tuple_fields() {
                    // (One stored as an object: an array is converted into
                    // one of its class.)
                    self.register_cast_target(m);
                    todo.extend(es);
                } else if m.is_structural() && m.signature().is_none() && !m.is_nullish() {
                    self.iface_id(m);
                }
            }
        }
    }
}
