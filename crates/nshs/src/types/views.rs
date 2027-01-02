//! Instances of a generic class used as other instances of it
//! (`Map<string, Dog>` as `Map<string, Animal>`), as TypeScript allows when
//! the type arguments convert: its methods' parameters are bivariant.
//!
//! Each instance is a class of its own, with code made for its type
//! arguments, so an object is only ever used by the code of its own class:
//! where a program uses objects of `C<Dog>` as `C<Animal>` (a *view*), the
//! calls, reads and writes through `C<Animal>` go to a function that looks
//! at the object's class and passes them on, with arguments and results
//! converted (those that may not fit, a `Cat` for `C<Dog>`, checked when the
//! program runs). `this` in a method is always of the method's own class,
//! and programs without views have none of this.
//!
//! An instance a value of an unknown type is checked to be of
//! (`x as Map<string, Animal>`) is *open*: objects of any instance that fits
//! may turn up as its own. No use of these is written, so there are not
//! functions for each of the pairs: they are used by the names of their
//! members, as `any` values are.

use std::rc::Rc;

use crate::{
    diagnostics::{
        codes,
        map::{HashMap, HashSet},
        names::{is_hidden_field, MemberName},
        Diagnostic, Span,
    },
    hir::{self as hir, ClassId, ExprKind, FuncId, LocalId, Place, Ty},
    types::{
        hir_build::mk,
        hirwalk::{children, seq_stmts, stmt_parts, visit_stmt, visit_stmt_mut},
        prelude::PreludeClass,
        synth::{Params, SynthFunc},
        Checker, RetMode,
    },
};

/// A use of an object through a view.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Access {
    /// A call through a vtable slot.
    Call(u32),
    Get(u32),
    Set(u32),
    /// `o.f += x`, with a value of this type.
    Compound(u32, hir::CompoundOp, Ty),
    /// `o.f++`
    Update {
        field: u32,
        increment: bool,
        prefix: bool,
    },
    /// Whether a value of this type is an instance.
    Is(Ty),
    /// A value of the first type checked to be of the second, an instance
    /// (or `null` or `undefined`, as that has it).
    Cast(Ty, Ty),
}

impl Access {
    /// Whether it only finds out what the object is.
    fn is_test(self) -> bool {
        matches!(self, Self::Is(_) | Self::Cast(..))
    }
}

/// The instances of promises used as another by the class of each: more are
/// used through what every promise is. (All are used as each other once a
/// `Promise<any>` is made of one and used as others, and each would have
/// its own `then` for the uses of every other.)
const MANY: usize = 4;

/// What dispatches a use of the objects of a class.
struct Dispatcher {
    func: FuncId,
    /// How many classes' objects it knew when built: those used so, and
    /// those that may turn up.
    classes: (usize, usize),
}

#[derive(Default)]
pub(crate) struct Views {
    /// By class and another instance of its template, whether objects of it
    /// may be used as the other's.
    fits: HashMap<(usize, usize), bool>,
    /// Those that are, and where first.
    used: HashMap<(usize, usize), Span>,
    /// By class, the others whose objects are used as its own, in the order
    /// found.
    used_as: HashMap<usize, Vec<usize>>,
    /// By open class, the others whose objects may turn up as its own.
    maybe_as: HashMap<usize, Vec<usize>>,
    maybe: HashSet<(usize, usize)>,
    /// The instances values of unknown types are checked to be of
    /// (`x as Promise<unknown>`): any other instance that fits, or whose
    /// objects may, may turn up.
    open: HashSet<usize>,
    /// The instances whose objects may be used as any other one they fit:
    /// what a method called through a type given to a value of an unknown
    /// type takes.
    open_from: HashSet<usize>,
    dispatchers: HashMap<(usize, Access), Dispatcher>,
    dispatching: HashSet<FuncId>,
    /// The uses of generic classes' objects in the functions `looked` at.
    uses: Vec<(usize, Access)>,
    looked: HashSet<FuncId>,
    exact: HashMap<FuncId, Exact>,
    /// The step functions of generators, and the class of these: each is
    /// called with the generator made with it.
    steps: HashMap<FuncId, usize>,
    /// The interfaces the objects of generic classes' instances are used
    /// as.
    pub(crate) as_ifaces: HashSet<(usize, Ty)>,
    /// By those that are views too: the entries of the interface's methods
    /// for the objects of instances that do not implement it themselves
    /// (a `Set<number>` used as a `Set<unknown>`, as a
    /// `ReadonlySet<unknown>`).
    iface_entries: HashMap<(usize, Ty), Vec<(String, FuncId)>>,
    /// How many functions, classes and views were looked at.
    seen: (usize, usize, usize),
}

impl Views {
    /// The functions the uses of views go through.
    pub(crate) fn dispatchers(&self) -> impl Iterator<Item = FuncId> + '_ {
        self.dispatching.iter().copied()
    }

    /// How many are used, and as interfaces.
    pub(crate) fn known(&self) -> (usize, usize) {
        (self.used.len() + self.maybe.len(), self.iface_entries.len())
    }
}

/// The variables of a function known to hold an object of just one class
/// (or of a class that extends it), by class: `const p = new Promise<T>()`
/// that is not assigned again, and `this` and such variables captured by a
/// closure. Their uses are no views.
#[derive(Default)]
struct Exact {
    this: Option<(LocalId, usize)>,
    locals: HashMap<LocalId, usize>,
    captures: HashMap<u32, usize>,
}

impl Exact {
    /// The class of what `e` gives, when it is known.
    fn class_of(&self, e: &hir::Expr) -> Option<usize> {
        match &receiver(e).kind {
            ExprKind::New { class, .. } => Some(class.0 as usize),
            ExprKind::Load(Place::Local(l)) => match self.this {
                Some((this, class)) if this == *l => Some(class),
                _ => self.locals.get(l).copied(),
            },
            ExprKind::Load(Place::Capture(i)) => self.captures.get(i).copied(),
            _ => None,
        }
    }
}

/// What [`Exact`] is found from in the body of a function.
#[derive(Default)]
struct Facts<'a> {
    lets: Vec<(LocalId, &'a hir::Expr)>,
    assigned: HashSet<LocalId>,
    /// The closures it makes, and what they capture.
    closures: Vec<(FuncId, &'a [hir::Expr])>,
}

impl<'a> Facts<'a> {
    fn of(body: &'a [hir::Stmt]) -> Self {
        let mut facts = Self::default();
        body.iter().for_each(|s| facts.stmt(s));
        facts
    }

    fn stmt(&mut self, s: &'a hir::Stmt) {
        if let hir::Stmt::Let { local, init } = s {
            self.lets.push((*local, init));
        }
        let (stmts, exprs) = stmt_parts(s);
        stmts.for_each(|s| self.stmt(s));
        exprs.for_each(|e| self.expr(e));
    }

    fn expr(&mut self, e: &'a hir::Expr) {
        match &e.kind {
            ExprKind::Assign { place, .. }
            | ExprKind::CompoundAssign { place, .. }
            | ExprKind::Update { place, .. } => {
                if let Place::Local(l) = place {
                    self.assigned.insert(*l);
                }
            }
            ExprKind::Closure { func, captures } => self.closures.push((*func, captures)),
            _ => {}
        }
        children(e).for_each(|e| self.expr(e));
        seq_stmts(e).iter().for_each(|s| self.stmt(s));
    }
}

/// Finds what is [`Exact`] in the functions with `facts`.
struct ExactFinder<'a> {
    funcs: &'a [crate::types::FuncInfo],
    steps: &'a HashMap<FuncId, usize>,
    facts: HashMap<FuncId, Facts<'a>>,
    /// Who makes each closure, and of what.
    makers: HashMap<FuncId, Vec<(FuncId, &'a [hir::Expr])>>,
}

impl ExactFinder<'_> {
    fn find(&self, id: FuncId, found: &mut HashMap<FuncId, Exact>) {
        if found.contains_key(&id) {
            return;
        }
        // (A closure that makes itself: nothing is known.)
        found.insert(id, Exact::default());
        let mut exact = Exact::default();
        let info = self.funcs.get(id.0 as usize);
        let body = info.and_then(|f| f.hir.as_ref());
        if let Some((info, body)) = info.zip(body) {
            exact.this = match self.steps.get(&id) {
                // (After the closure itself.)
                Some(&class) => body.params.get(1).map(|&g| (g, class)),
                None => body.params.first().copied().zip(info.this_class),
            };
        }
        for (i, &(maker, captures)) in self.makers.get(&id).into_iter().flatten().enumerate() {
            self.find(maker, found);
            let by = &found[&maker];
            let classes = (captures.iter().enumerate())
                .filter_map(|(i, c)| Some((i as u32, by.class_of(c)?)))
                .collect::<HashMap<u32, usize>>();
            if i == 0 {
                exact.captures = classes;
            } else {
                (exact.captures).retain(|i, class| classes.get(i) == Some(&*class));
            }
        }
        if let Some((facts, body)) = self.facts.get(&id).zip(body) {
            let mut unknown = facts.assigned.clone();
            // (Assigned by a closure.)
            let boxed = body.locals.iter().enumerate().filter(|l| l.1.boxed);
            unknown.extend(boxed.map(|l| LocalId(l.0 as u32)));
            for &(local, init) in &facts.lets {
                let class = exact.class_of(init);
                match class.filter(|_| !unknown.contains(&local)) {
                    Some(class) if *exact.locals.entry(local).or_insert(class) == class => {}
                    _ => {
                        exact.locals.remove(&local);
                        unknown.insert(local);
                    }
                }
            }
        }
        found.insert(id, exact);
    }
}

/// The classes whose objects are used as those of one, and then those that
/// may turn up as such (see [`Views::seen_as`]).
type SeenAs = (Vec<usize>, Vec<usize>);

impl Views {
    /// Function `func` runs the generators of class `class` made with it.
    pub(crate) fn steps_of(&mut self, func: FuncId, class: usize) {
        self.steps.insert(func, class);
    }

    /// Leaves the uses of views in function `func` as they are: it tells
    /// the instances of a generic class apart itself.
    pub(crate) fn tests_exactly(&mut self, func: FuncId) {
        self.dispatching.insert(func);
    }

    /// The classes whose objects are used as those of `class`, directly or
    /// through others, and then those that may turn up as such.
    fn seen_as(&self, class: usize) -> SeenAs {
        fn reach(maps: &[&HashMap<usize, Vec<usize>>], class: usize) -> Vec<usize> {
            let mut out = vec![class];
            let mut seen: HashSet<usize> = out.iter().copied().collect();
            let mut at = 0;
            while let Some(&to) = out.get(at) {
                let from = maps.iter().filter_map(|m| m.get(&to)).flatten();
                out.extend(from.copied().filter(|&c| seen.insert(c)));
                at += 1;
            }
            out.remove(0);
            out
        }
        let used = reach(&[&self.used_as], class);
        if self.maybe.is_empty() {
            return (used, Vec::new());
        }
        let mut maybe = reach(&[&self.used_as, &self.maybe_as], class);
        maybe.retain(|c| !used.contains(c));
        (used, maybe)
    }

    fn all_seen_as(&self, class: usize) -> Vec<usize> {
        let (mut used, maybe) = self.seen_as(class);
        used.extend(maybe);
        used
    }

    fn has(&self, class: usize) -> bool {
        self.used_as.contains_key(&class) || self.maybe_as.contains_key(&class)
    }

    fn is_empty(&self) -> bool {
        self.used.is_empty() && self.maybe.is_empty()
    }

    /// Whether objects of `from` may only turn up as those of `to` when the
    /// program runs: no use of one as the other is written.
    fn unwritten(&self, from: usize, to: usize) -> bool {
        let view = self.used.get(&(from, to));
        view.is_none_or(|&at| at == Span::default()) || self.open.contains(&to)
    }
}

/// The receiver of a use as such (without checks that it is not null).
fn receiver(e: &hir::Expr) -> &hir::Expr {
    match &e.kind {
        ExprKind::Deref { expr, .. } | ExprKind::NonNull(expr) => receiver(expr),
        _ => e,
    }
}

impl Checker<'_> {
    /// Whether the objects of class type `from` are used as those of `to`,
    /// another instance of the same generic class or of one `from` extends,
    /// as recorded by [`Checker::view_as`].
    pub(crate) fn is_view(&self, from: Ty, to: Ty) -> bool {
        if self.views.fits.is_empty() {
            return false;
        }
        (self.view_classes(from, to)).is_some_and(|k| self.views.fits.get(&k) == Some(&true))
    }

    /// Whether the objects of class type `from` may be used as those of `to`,
    /// another instance of the same generic class or of one `from` extends.
    pub(crate) fn is_instance_view(&mut self, from: Ty, to: Ty) -> bool {
        (self.view_classes(from, to)).is_some_and(|(a, b)| self.view_fits(a, b))
    }

    /// Whether class type `a` has `any` or `unknown` as a type argument that
    /// is another type in `b`, an instance of the same generic class.
    pub(crate) fn says_less(&self, a: Ty, b: Ty) -> bool {
        let Some((a, b)) = self.view_classes(a, b) else {
            return false;
        };
        let args = |c: usize| self.classes[c].type_args.iter().map(|a| a.1);
        args(a)
            .zip(args(b))
            .any(|(a, b)| a.is_dynamic() && !b.is_dynamic())
    }

    /// The instance `from` is or extends of the template `to` is another
    /// instance of, and `to`'s class.
    fn view_classes(&self, from: Ty, to: Ty) -> Option<(usize, usize)> {
        let (from, to) = (self.class_index(from)?, self.class_index(to)?);
        let template = self.classes[to].template?;
        let base = std::iter::successors(Some(from), |&c| self.classes[c].parent)
            .find(|&c| self.classes[c].template == Some(template))?;
        (base != to).then_some((base, to))
    }

    /// Records that values of type `from` are used as `to` where a class of
    /// `from` is another instance of one of `to` (see the module).
    pub(crate) fn view_as(&mut self, from: Ty, to: Ty, span: Span) {
        for t in to.members() {
            for f in from.members() {
                if let Some((a, b)) = self.view_classes(f, t) {
                    if self.view_fits(a, b) && self.probing == 0 {
                        self.use_view(a, b, span);
                    }
                }
            }
        }
    }

    fn use_view(&mut self, from: usize, to: usize, span: Span) {
        if self.views.used.contains_key(&(from, to)) {
            return;
        }
        self.views.used.insert((from, to), span);
        self.views.used_as.entry(to).or_default().push(from);
        // (Its bases too.)
        let (Some(from), Some(to)) = (self.classes[from].parent, self.classes[to].parent) else {
            return;
        };
        if from != to && self.classes[from].template == self.classes[to].template {
            self.use_view(from, to, span);
        }
    }

    /// Records that objects of `from` may turn up as those of `to`, and as
    /// those of its bases.
    fn may_turn_up(&mut self, from: usize, to: usize) {
        if !self.views.maybe.insert((from, to)) {
            return;
        }
        self.views.maybe_as.entry(to).or_default().push(from);
        let bases = self.classes[from].parent.zip(self.classes[to].parent);
        if let Some((from, to)) = bases {
            if from != to && self.classes[from].template == self.classes[to].template {
                self.may_turn_up(from, to);
            }
        }
    }

    fn view_fits(&mut self, from: usize, to: usize) -> bool {
        if let Some(&fits) = self.views.fits.get(&(from, to)) {
            return fits;
        }
        // (A type naming itself: as it is outside.)
        self.views.fits.insert((from, to), true);
        let args = |c: usize| self.classes[c].type_args.iter().map(|a| a.1);
        let pairs: Vec<(Ty, Ty)> = args(from).zip(args(to)).collect();
        let fits = pairs.into_iter().all(|(a, b)| self.arg_views(a, b))
            && ((self.declared_class(to)).is_some_and(|d| self.in_prelude(d.name.span))
                || self.fields_view(from, to));
        self.views.fits.insert((from, to), fits);
        fits
    }

    /// Whether values of type `a` are values of `b` (or either is `any`).
    fn arg_views(&mut self, a: Ty, b: Ty) -> bool {
        a == b || a == Ty::Any || b == Ty::Any || self.can_coerce_to(a, b)
    }

    /// Whether the fields of class `from` are values of those of `to`:
    /// unlike methods, those of function types are not bivariant.
    fn fields_view(&mut self, from: usize, to: usize) -> bool {
        self.resolve_class(from);
        self.resolve_class(to);
        let types = |c: usize| self.classes[c].fields.iter().map(|f| f.ty);
        let pairs: Vec<(Ty, Ty)> = types(from).zip(types(to)).collect();
        pairs.into_iter().all(|(a, b)| self.field_views(a, b))
    }

    /// (An array by its elements: one of another representation is not
    /// converted, but only the class itself may use it.)
    fn field_views(&mut self, a: Ty, b: Ty) -> bool {
        match (a.non_null().elem(), b.non_null().elem()) {
            (Some(x), Some(y)) => self.field_views(x, y),
            _ => self.arg_views(a, b),
        }
    }

    /// `x`, an instance of a generic class, `as` another instance of it
    /// (`Map<string, Animal>` as `Map<string, Dog>`): what does not fit is
    /// found where it is used.
    pub(crate) fn cast_view(
        &mut self,
        mut x: hir::Expr,
        target: Ty,
    ) -> Result<hir::Expr, hir::Expr> {
        let Some((from, to)) = self.view_classes(x.ty.non_null(), target.non_null()) else {
            return Err(x);
        };
        // (One of `never` is one of any type.)
        let fits = self.of_never(from) && self.view_fits(from, to) || self.view_fits(to, from);
        if (x.ty.is_nullable() && !target.is_nullable()) || !fits {
            return Err(x);
        }
        self.use_view(from, to, x.span);
        x.ty = target;
        Ok(x)
    }

    /// The type a `Map` or `Set` of type `from` is seen as first where
    /// `to` is a `ReadonlyMap` or `ReadonlySet` of other type arguments:
    /// the `Map` or `Set` of those (reading only gives what is there).
    pub(crate) fn read_only_view(&mut self, from: Ty, to: Ty, span: Span) -> Option<Ty> {
        self.class_index(from.non_null())?;
        for m in to.members() {
            let Some(iface) = self.iface_index(m) else {
                continue;
            };
            let Some(template) = self.ifaces[iface].template else {
                continue;
            };
            for (read, class) in [("ReadonlyMap", "Map"), ("ReadonlySet", "Set")] {
                let (Some(super::Binding::Interface(i)), Some(super::Binding::Class(c))) =
                    (self.prelude_get(read), self.prelude_get(class))
                else {
                    continue;
                };
                if i != template {
                    continue;
                }
                let args = self.ifaces[iface].type_args.iter().map(|a| a.1).collect();
                let seen = self.instantiate_class(c, args, span)?;
                let ty = self.classes[seen].ty;
                let (a, b) = self.view_classes(from.non_null(), ty)?;
                return (self.view_fits(a, b)).then(|| Ty::union([ty, from.nullish_part()]));
            }
        }
        None
    }

    /// Notes that a value not known to be an instance of a class is checked
    /// to be a `to`, or to hold some as its elements (in a program: the
    /// prelude knows its objects).
    pub(crate) fn note_checked_instance(&mut self, to: Ty, span: Span) {
        if self.in_prelude(span) {
            return;
        }
        let mut seen = vec![to];
        let mut at = 0;
        while let Some(&t) = seen.get(at) {
            at += 1;
            self.open_view_of(t);
            for m in t.flat().members() {
                let within = m.tuple_fields().unwrap_or_default().into_iter();
                for e in within.chain(m.elem()).chain(m.dict_value()) {
                    if !seen.contains(&e) {
                        seen.push(e);
                    }
                }
            }
        }
    }

    /// Has any instance that fits seen as `class`.
    pub(crate) fn open_view(&mut self, class: usize) {
        if self.probing == 0 {
            self.views.open.insert(class);
        }
    }

    /// Has any instance that fits seen as the generic classes' of `t`.
    pub(crate) fn open_view_of(&mut self, t: Ty) {
        for class in self.instances_in(t) {
            self.open_view(class);
        }
    }

    /// Has the objects of the generic classes' instances of `t` seen as any
    /// other they fit.
    pub(crate) fn open_viewed(&mut self, t: Ty) {
        if self.probing > 0 {
            return;
        }
        let classes = self.instances_in(t);
        self.views.open_from.extend(classes);
    }

    /// The instances of generic classes among the members of `t`.
    fn instances_in(&self, t: Ty) -> Vec<usize> {
        (t.members().into_iter())
            .filter_map(|m| self.class_index(m.without_ext()))
            .filter(|&c| self.classes[c].template.is_some())
            .collect()
    }

    /// Has any instance that fits seen as the generic classes' that methods
    /// and accessors called on `any` values take, and fields written of
    /// them hold.
    fn open_called_on_any(&mut self) {
        for class in 0..self.classes.len() {
            if self.is_prelude_class(class) {
                continue;
            }
            let c = &self.classes[class];
            let methods = (c.methods.iter())
                .filter(|m| self.called_on_any(m.name.setter_of().unwrap_or(&m.name)))
                .flat_map(|m| self.funcs[m.func.0 as usize].params.iter());
            let fields = (c.fields.iter())
                .filter(|f| self.called_on_any(&f.name))
                .map(|f| &f.ty);
            let types: Vec<Ty> = methods.chain(fields).copied().collect();
            for t in types {
                self.note_checked_instance(t, Span::default());
            }
        }
    }

    /// The other instances whose objects are used as those of `class`.
    pub(crate) fn viewed_as(&self, class: usize) -> Vec<ClassId> {
        if self.views.is_empty() {
            return Vec::new();
        }
        let seen = self.views.all_seen_as(class);
        seen.into_iter().map(|c| ClassId(c as u32)).collect()
    }

    /// Records the views of [`Views::open`] classes.
    fn use_open_views(&mut self) {
        let mut open: Vec<usize> = self.views.open.iter().copied().collect();
        open.sort_unstable();
        for to in open {
            let template = self.classes[to].template;
            for from in 0..self.classes.len() {
                let instance = from != to && self.classes[from].template == template;
                // (A `List<Animal>` as a `List<Dog>` too: whether what it
                // holds are dogs is checked where that is read.)
                if instance && (self.view_fits(from, to) || self.view_fits(to, from)) {
                    self.may_turn_up(from, to);
                }
            }
        }
        let mut open: Vec<usize> = self.views.open_from.iter().copied().collect();
        open.sort_unstable();
        for from in open {
            let template = self.classes[from].template;
            for to in 0..self.classes.len() {
                let instance = from != to && self.classes[to].template == template;
                if instance && self.view_fits(from, to) {
                    self.may_turn_up(from, to);
                }
            }
        }
    }

    /// Makes what dispatches the uses of views in the functions checked so
    /// far. Returns whether there was anything to do.
    pub(crate) fn build_views(&mut self) -> bool {
        if self.any_called_by_key || !self.any_called.is_empty() {
            self.open_called_on_any();
        }
        if !self.views.open.is_empty() || !self.views.open_from.is_empty() {
            self.use_open_views();
        }
        let now = |c: &Self| {
            let views = c.views.used.len() + c.views.maybe.len();
            (c.funcs.len(), c.classes.len(), views)
        };
        if self.views.is_empty() || now(self) == self.views.seen {
            return false;
        }
        self.build_iface_entries();
        let now = now(self);
        self.views.seen = now;
        // (The uses of generic classes' objects in the functions checked
        // since the last time: which are views may only be known later.)
        let mut uses = std::mem::take(&mut self.views.uses);
        let mut looked = std::mem::take(&mut self.views.looked);
        let mut known: HashSet<(usize, Access)> = uses.iter().copied().collect();
        let mut exact = std::mem::take(&mut self.views.exact);
        self.find_exact(&mut looked, &mut exact);
        let mut look = |s: &hir::Stmt, exact: &Exact| {
            visit_stmt(s, &mut |e| {
                if let Some(a) = self.instance_access(e, exact) {
                    if known.insert(a) {
                        uses.push(a);
                    }
                }
            });
        };
        for (i, f) in self.funcs.iter().enumerate() {
            let Some(body) = &f.hir else { continue };
            let id = FuncId(i as u32);
            if self.views.dispatching.contains(&id) || !looked.insert(id) {
                continue;
            }
            body.body.iter().for_each(|s| look(s, &exact[&id]));
        }
        for s in self.init.iter().flat_map(|f| &f.body) {
            look(s, &Exact::default());
        }
        self.views.exact = exact;
        self.views.looked = looked;
        let found: Vec<_> = (uses.iter().copied())
            .filter(|&(class, _)| self.views.has(class))
            .collect();
        self.views.uses = uses;
        // (Of each class, until there are more views.)
        let mut seen_as: HashMap<usize, Rc<SeenAs>> = HashMap::default();
        let mut views = self.views.known().0;
        for (class, access) in found {
            let now = self.views.known().0;
            if now != views {
                seen_as.clear();
                views = now;
            }
            let seen = seen_as.entry(class);
            let seen = seen.or_insert_with(|| Rc::new(self.views.seen_as(class)));
            let seen = seen.clone();
            self.build_dispatcher(class, access, &seen);
        }
        true
    }

    /// Makes the entries of interfaces for the objects of views (see
    /// [`Views::iface_entries`]).
    fn build_iface_entries(&mut self) {
        let mut wanted: Vec<(usize, Ty)> = (self.views.as_ifaces.iter().copied())
            .filter(|k| self.views.has(k.0) && !self.views.iface_entries.contains_key(k))
            .collect();
        wanted.sort_by_cached_key(|k| (k.0, k.1.to_string()));
        for (class, iface) in wanted {
            let Some(members) = self.members_of(iface) else {
                continue;
            };
            let mut entries = Vec::new();
            for (i, (name, ..)) in members.methods.iter().enumerate() {
                if let Some(m) = self.classes[class].method(name).cloned() {
                    let entry = self.viewed_method(class, &m, &members.implementation_signature(i));
                    entries.extend(entry.map(|f| (name.clone(), f)));
                }
            }
            self.views.iface_entries.insert((class, iface), entries);
        }
    }

    /// The classes besides `classes`, which implement interface `iface`,
    /// whose objects are used as those of one of them, and the entries for
    /// its methods.
    pub(crate) fn viewed_implementors(
        &self,
        iface: Ty,
        classes: &[usize],
    ) -> Vec<(usize, Vec<(String, FuncId)>)> {
        let mut out: Vec<(usize, Vec<(String, FuncId)>)> = Vec::new();
        if self.views.iface_entries.is_empty() {
            return out;
        }
        for &to in classes {
            let Some(entries) = self.views.iface_entries.get(&(to, iface)) else {
                continue;
            };
            let viewed = self.views.all_seen_as(to);
            // (And those that extend them.)
            let from =
                (0..self.classes.len()).filter(|&c| viewed.iter().any(|&v| self.is_subclass(c, v)));
            for class in from {
                let known = classes.contains(&class) || out.iter().any(|o| o.0 == class);
                if !known && !self.classes[class].is_abstract {
                    out.push((class, entries.clone()));
                }
            }
        }
        out
    }

    /// Finds what is [`Exact`] in the functions not `looked` at. A closure
    /// looked at that another function makes too, of something else, has all
    /// looked at again.
    fn find_exact(&self, looked: &mut HashSet<FuncId>, exact: &mut HashMap<FuncId, Exact>) {
        let init = FuncId(u32::MAX);
        loop {
            exact.remove(&init);
            let mut finder = ExactFinder {
                funcs: &self.funcs,
                steps: &self.views.steps,
                facts: HashMap::default(),
                makers: HashMap::default(),
            };
            let bodies = (self.funcs.iter().enumerate())
                .map(|(i, f)| (FuncId(i as u32), &f.hir))
                .chain([(init, &self.init)]);
            for (id, body) in bodies {
                let Some(body) = body else { continue };
                if looked.contains(&id) {
                    continue;
                }
                let facts = Facts::of(&body.body);
                for &(func, captures) in &facts.closures {
                    let makers = finder.makers.entry(func).or_default();
                    makers.push((id, captures));
                }
                finder.facts.insert(id, facts);
            }
            let mut again = false;
            for (&func, makers) in &finder.makers {
                if !looked.contains(&func) || exact[&func].captures.is_empty() {
                    continue;
                }
                again |= makers.iter().any(|&(maker, captures)| {
                    finder.find(maker, exact);
                    let of = |i: &u32| exact[&maker].class_of(&captures[*i as usize]);
                    let mut known = exact[&func].captures.iter();
                    known.any(|(i, class)| of(i) != Some(*class))
                });
            }
            if !again {
                for &id in finder.facts.keys() {
                    finder.find(id, exact);
                }
                return;
            }
            looked.clear();
            exact.clear();
        }
    }

    /// The use of a view `e` is, in a function with what is `exact`.
    fn view_access(&self, e: &hir::Expr, exact: &Exact) -> Option<(usize, Access)> {
        (self.instance_access(e, exact)).filter(|&(class, _)| self.views.has(class))
    }

    /// The use of an object of a generic class's instance `e` is, as
    /// [`Checker::view_access`].
    fn instance_access(&self, e: &hir::Expr, exact: &Exact) -> Option<(usize, Access)> {
        let instance = |c: usize| self.classes[c].template.is_some();
        let field = |place: &Place| match place {
            Place::Field { object, field, .. } => {
                let class = self.viewed_class(object, exact)?;
                (*field as usize >= self.shared_members(class).0).then_some((class, *field))
            }
            _ => None,
        };
        Some(match &e.kind {
            ExprKind::CallVirtual { slot, args } => {
                let class = self.viewed_class(args.first()?, exact)?;
                if (*slot as usize) < self.shared_members(class).1 {
                    return None;
                }
                (class, Access::Call(*slot))
            }
            ExprKind::Load(place) => {
                let (class, field) = field(place)?;
                (class, Access::Get(field))
            }
            ExprKind::Assign { place, .. } => {
                let (class, field) = field(place)?;
                (class, Access::Set(field))
            }
            ExprKind::CompoundAssign { place, op, value } => {
                let (class, field) = field(place)?;
                (class, Access::Compound(field, *op, value.ty))
            }
            ExprKind::Update {
                place,
                increment,
                prefix,
            } => {
                let (class, field) = field(place)?;
                let access = Access::Update {
                    field,
                    increment: *increment,
                    prefix: *prefix,
                };
                (class, access)
            }
            ExprKind::InstanceOf { expr, class }
            | ExprKind::TypeTest {
                expr,
                test: hir::TypeTest::Class(class),
            } if instance(class.0 as usize) => (class.0 as usize, Access::Is(expr.ty)),
            ExprKind::CheckedCast(x) => {
                let class = self.class_index(e.ty.non_null().without_ext())?;
                if !instance(class) {
                    return None;
                }
                (class, Access::Cast(x.ty, e.ty))
            }
            _ => return None,
        })
    }

    /// How many fields and vtable slots every instance of the template of
    /// `class` has from a class that is not generic: those are used as they
    /// are.
    fn shared_members(&self, class: usize) -> (usize, usize) {
        match self.classes[class].parent {
            Some(p) if self.classes[p].template.is_none() => {
                (self.classes[p].fields.len(), self.classes[p].vtable.len())
            }
            _ => (0, 0),
        }
    }

    /// The class of `object`, an instance of a generic class, when it may be
    /// one of another instance.
    fn viewed_class(&self, object: &hir::Expr, exact: &Exact) -> Option<usize> {
        let class = self.class_index(object.ty.non_null().without_ext())?;
        self.classes[class].template?;
        let own = exact.class_of(object).is_some_and(|known| {
            std::iter::successors(Some(known), |&c| self.classes[c].parent).any(|c| c == class)
        });
        (!own).then_some(class)
    }

    fn build_dispatcher(&mut self, class: usize, access: Access, seen_as: &SeenAs) {
        let classes = (seen_as.0.len(), seen_as.1.len());
        let built = self.views.dispatchers.get(&(class, access));
        if built.is_some_and(|d| d.classes == classes) {
            return;
        }
        let Some((args, ret)) = self.access_signature(class, access) else {
            return;
        };
        let object = match access {
            Access::Is(ty) | Access::Cast(ty, _) => ty,
            _ => self.classes[class].ty,
        };
        let name = format!("{}#view", self.classes[class].name);
        let func = match self.views.dispatchers.get(&(class, access)) {
            Some(d) => d.func,
            None => self.push_synth_func(SynthFunc {
                name: name.clone(),
                params: Vec::new(),
                ret: Some(ret),
                hir: None,
                this_class: None,
                class_scope: None,
            }),
        };
        self.views.dispatching.insert(func);
        let known = Dispatcher { func, classes };
        self.views.dispatchers.insert((class, access), known);
        let types: Vec<Ty> = std::iter::once(object).chain(args).collect();
        let params = Params::function(&types, Span::default());
        let body = if access.is_test() {
            // (Once all classes are known: `finish_tests`.)
            Vec::new()
        } else {
            self.dispatch(class, access, seen_as.clone(), &params, ret)
        };
        let info = &mut self.funcs[func.0 as usize];
        info.params = types;
        info.hir = Some(params.into_function(name, ret, body, &[]));
    }

    /// Makes the bodies of the dispatchers that only test objects.
    fn finish_tests(&mut self) {
        let mut tests: Vec<_> = (self.views.dispatchers.iter())
            .filter(|(of, _)| of.1.is_test())
            .map(|(&(class, access), d)| (d.func, class, access))
            .collect();
        tests.sort_unstable_by_key(|t| t.0 .0);
        for (func, class, access) in tests {
            let body = self.test(class, access);
            let made = self.funcs[func.0 as usize].hir.as_mut();
            made.expect("a dispatcher").body = body;
        }
    }

    /// The body of a dispatcher that tests whether an object is one of
    /// `class`, or used as such.
    fn test(&mut self, class: usize, access: Access) -> Vec<hir::Stmt> {
        let span = Span::default();
        let object = |ty: Ty| Params::function(&[ty], span).arg(0);
        let mut classes = match self.promise_of_any(class) {
            Some(base) => vec![base],
            None => self.views.all_seen_as(class),
        };
        classes.push(class);
        match access {
            Access::Is(ty) => {
                let is = self.is_one_of(&object(ty), &classes);
                vec![hir::Stmt::Return(Some(is))]
            }
            Access::Cast(from, to) => {
                let as_it_is = Params::function(&[from], span).arg_as(0, to);
                let checked = ExprKind::CheckedCast(Box::new(object(from)));
                vec![
                    hir::Stmt::If {
                        cond: self.is_one_of(&object(from), &classes),
                        then: vec![hir::Stmt::Return(Some(as_it_is))],
                        else_: Vec::new(),
                    },
                    hir::Stmt::Return(Some(mk(checked, to, span))),
                ]
            }
            _ => unreachable!("a test"),
        }
    }

    /// Whether `object` is of one of `classes`: instances of one template,
    /// or a class these extend.
    fn is_one_of(&self, object: &hir::Expr, classes: &[usize]) -> hir::Expr {
        let span = Span::default();
        let logical = |and: bool, lhs: hir::Expr, rhs: hir::Expr| {
            let (lhs, rhs) = (Box::new(lhs), Box::new(rhs));
            mk(ExprKind::Logical { and, lhs, rhs }, Ty::Bool, span)
        };
        let any = |classes: &[usize]| {
            let tests = classes.iter().map(|&c| {
                let kind = ExprKind::TypeTest {
                    expr: Box::new(object.clone()),
                    test: hir::TypeTest::Class(ClassId(c as u32)),
                };
                mk(kind, Ty::Bool, span)
            });
            tests.reduce(|lhs, rhs| logical(false, lhs, rhs))
        };
        // (Most instances of a template whose objects all have a class that
        // is not generic too: those of it but the others.)
        let base = (classes.first().and_then(|&c| self.classes[c].parent))
            .filter(|&p| self.classes[p].template.is_none() && self.classes[p].is_abstract);
        if let Some(base) = base {
            let others: Vec<usize> = (0..self.classes.len())
                .filter(|c| self.classes[*c].parent == Some(base) && !classes.contains(c))
                .collect();
            if others.len() + 1 < classes.len() {
                let is = any(&[base]).expect("a class");
                let Some(other) = any(&others) else {
                    return is;
                };
                let not = ExprKind::Unary {
                    op: hir::UnOp::Not,
                    expr: Box::new(other),
                };
                return logical(true, is, mk(not, Ty::Bool, span));
            }
        }
        any(classes).unwrap_or_else(|| mk(ExprKind::Const(hir::Const::Bool(false)), Ty::Bool, span))
    }

    /// The body of a dispatcher: by the classes `from` of objects used as
    /// those of `class`, and those that may turn up as such, what does
    /// `access` to one.
    fn dispatch(
        &mut self,
        class: usize,
        access: Access,
        (mut from, maybe): SeenAs,
        params: &Params,
        ret: Ty,
    ) -> Vec<hir::Stmt> {
        let span = Span::default();
        let is = |c: usize| {
            let kind = ExprKind::TypeTest {
                expr: Box::new(params.arg(0)),
                test: hir::TypeTest::Class(ClassId(c as u32)),
            };
            mk(kind, Ty::Bool, span)
        };
        let by_name = if maybe.is_empty() {
            None
        } else {
            self.access_by_name(class, access, params, ret)
        };
        if by_name.is_none() {
            from.extend(&maybe);
        }
        let mut body = Vec::new();
        let any_promise = self.views.open.contains(&class) || from.len() > MANY;
        let promise = any_promise
            .then(|| self.promise_access(class, access, params, ret))
            .flatten();
        if let Some(any) = promise {
            let own = self.access_body(class, access, class, params, ret);
            body.push(hir::Stmt::If {
                cond: is(class),
                then: own.expect("the class's own member"),
                else_: Vec::new(),
            });
            body.extend(any);
            return body;
        }
        let own = self.access_body(class, access, class, params, ret);
        let own = own.expect("the class's own member");
        // (First, when there are many: most objects are used as what they
        // are.)
        let own_first = from.len() > MANY;
        if own_first {
            body.push(hir::Stmt::If {
                cond: is(class),
                then: own.clone(),
                else_: Vec::new(),
            });
        }
        for &c in &from {
            let done = self.for_unknown(c, |this| this.access_body(class, access, c, params, ret));
            let then = match done.flatten() {
                Some(then) => then,
                None if self.grown(c) || self.views.unwritten(c, class) || self.of_never(c) => {
                    // (A `Promise<never>` has no value to read or be given.)
                    self.unviewed(c, class)
                }
                None => {
                    self.view_error(c, class, access);
                    continue;
                }
            };
            body.push(hir::Stmt::If {
                cond: is(c),
                then,
                else_: Vec::new(),
            });
        }
        match by_name {
            Some(by_name) => {
                if !own_first {
                    body.push(hir::Stmt::If {
                        cond: is(class),
                        then: own,
                        else_: Vec::new(),
                    });
                }
                body.extend(by_name);
            }
            None => body.extend(own),
        }
        body
    }

    /// What does `access` of `class` to an object of whichever other
    /// instance, by the name of the member. (`None` for what cannot
    /// be used so.)
    fn access_by_name(
        &mut self,
        class: usize,
        access: Access,
        params: &Params,
        ret: Ty,
    ) -> Option<Vec<hir::Stmt>> {
        let span = Span::default();
        let in_prelude = self.is_prelude_class(class);
        // (Private ones and the prelude's own have no names for others.)
        let field = |c: &Self, f: u32| {
            let name = &c.classes[class].fields[f as usize].name;
            (!in_prelude && !is_hidden_field(name)).then(|| name.clone())
        };
        let mut called = false;
        let (op, name) = match access {
            Access::Get(f) => (hir::InstPrim::ReflectProp, field(self, f)?),
            Access::Set(f) => (hir::InstPrim::ReflectSet, field(self, f)?),
            Access::Call(slot) => {
                let m = self.slot_method(class, slot)?;
                let func = self.classes[class].vtable[slot as usize];
                let name = m.name().to_string();
                let rest = self.rest_methods.contains(&func);
                // (Generic ones make instances, which `grown` ends.)
                let generic = !m.type_args().is_empty();
                let own = name.is_accessor() || name.starts_with(['#', '@', '_']);
                if generic || own || rest {
                    return None;
                }
                called = true;
                (hir::InstPrim::ReflectCall, name)
            }
            _ => return None,
        };
        if called {
            self.any_called.insert(name.clone());
        }
        let mut args = vec![params.arg(0), Self::str_const(&name, span)];
        args.extend((1..params.count()).map(|i| params.arg(i)));
        let done = self.any_prim(op, args, span);
        if let Access::Set(_) = access {
            let value = self.return_converted(params.arg(1), ret)?;
            let set = hir::Stmt::Expr(done);
            return Some(std::iter::once(set).chain(value).collect());
        }
        self.return_converted(done, ret)
    }

    /// Throws a `TypeError`: an object of `from` has no such use as one of
    /// `to`.
    fn unviewed(&mut self, from: usize, to: usize) -> Vec<hir::Stmt> {
        let types = [from, to].map(|c| self.classes[c].ty);
        let message = format!("`{}` cannot be used as `{}`", types[0], types[1]);
        let mut ctx = self.method_ctx(None, None, RetMode::Known(Ty::Undefined));
        let undefined = ExprKind::Const(hir::Const::Undefined);
        let value = mk(undefined, Ty::Undefined, Span::default());
        let thrown = self.fail_as(&mut ctx, value, Ty::Undefined, &message, Span::default());
        vec![hir::Stmt::Expr(thrown)]
    }

    /// What every promise is, when `class` is the promise of `any` or
    /// `unknown`, which every one is used as.
    fn promise_of_any(&mut self, class: usize) -> Option<usize> {
        let promise = self.prelude_class(PreludeClass::Promise)?;
        let c = &self.classes[class];
        let any = c.type_args.first().is_some_and(|a| a.1.is_dynamic());
        (c.template == Some(promise) && any && self.views.open.contains(&class))
            .then_some(c.parent?)
    }

    /// The uses of a promise that any other may be used as (one checked at
    /// run time), or many: what does `access` to one of whatever type argument,
    /// through what every promise is. (By its class, each would have its
    /// own `then` for every use of one.)
    fn promise_access(
        &mut self,
        class: usize,
        access: Access,
        params: &Params,
        ret: Ty,
    ) -> Option<Vec<hir::Stmt>> {
        let promise = self.prelude_class(PreludeClass::Promise)?;
        let c = &self.classes[class];
        if c.template != Some(promise) {
            return None;
        }
        let object = params.arg_as(0, self.classes[c.parent?].ty);
        let mut types = vec![c.type_args.first()?.1];
        let mut args = vec![object];
        let method = match access {
            Access::Get(f) if c.fields[f as usize].name == "value" => "valueOf",
            Access::Call(slot) => {
                let m = self.slot_method(class, slot)?;
                types.extend(m.type_args());
                let n = self.funcs[c.vtable[slot as usize].0 as usize].params.len();
                args.extend((0..n).map(|i| params.arg(i + 1)));
                match m.name() {
                    "then" => "thenOf",
                    "catch" => "catchOf",
                    "finally" => "finallyOf",
                    _ => return None,
                }
            }
            _ => return None,
        };
        let span = Span::default();
        let done = self.call_prelude_static_hir(PreludeClass::Promise, method, &types, args, span);
        self.return_converted(done, ret)
    }

    /// Whether class `class` is an instance for values of type `never`.
    fn of_never(&self, class: usize) -> bool {
        let mut args = self.classes[class].type_args.iter();
        args.any(|a| a.1 == Ty::Never)
    }

    fn view_error(&mut self, from: usize, to: usize, access: Access) {
        let views = &self.views;
        let first = views.used_as.get(&to).and_then(|v| v.first().copied());
        let used = |from| views.used.get(&(from, to)).copied();
        let span = used(from).or_else(|| used(first?)).unwrap_or_default();
        let member = match access {
            Access::Call(slot) => self.slot_method(to, slot).map(|m| m.name().to_string()),
            Access::Get(f)
            | Access::Set(f)
            | Access::Compound(f, ..)
            | Access::Update { field: f, .. } => {
                Some(self.classes[to].fields[f as usize].name.clone())
            }
            Access::Is(_) | Access::Cast(..) => None,
        };
        let message = format!(
            "`{}` cannot be used as `{}`",
            self.classes[from].ty, self.classes[to].ty
        );
        let member = member.unwrap_or_default();
        self.diags.push(
            Diagnostic::error(codes::TYPE_MISMATCH, message)
                .with_span(span)
                .with_note(format!("the types of `{member}` do not convert")),
        );
    }

    /// What `access` of `class` takes besides the object, and gives.
    fn access_signature(&mut self, class: usize, access: Access) -> Option<(Vec<Ty>, Ty)> {
        let field = |f: u32| self.classes[class].fields[f as usize].ty;
        Some(match access {
            Access::Call(slot) => {
                let func = *self.classes[class].vtable.get(slot as usize)?;
                let ret = self.method_ret(func, Span::default());
                (self.funcs[func.0 as usize].params.clone(), ret)
            }
            Access::Get(f) => (Vec::new(), field(f)),
            Access::Set(f) => (vec![field(f)], field(f)),
            Access::Compound(f, _, value) => (vec![value], field(f)),
            Access::Update { field: f, .. } => (Vec::new(), field(f)),
            Access::Is(_) => (Vec::new(), Ty::Bool),
            Access::Cast(_, to) => (Vec::new(), to),
        })
    }

    /// What does `access` of `class` to an object of `own`, with the
    /// arguments `params` of the dispatcher, returning a `ret`.
    fn access_body(
        &mut self,
        class: usize,
        access: Access,
        own: usize,
        params: &Params,
        ret: Ty,
    ) -> Option<Vec<hir::Stmt>> {
        let span = Span::default();
        let mut without = None;
        let access = match access {
            Access::Call(slot) if own != class => {
                let method = self.slot_method(class, slot)?;
                let known = self.classes[own].method(method.name()).cloned();
                if let Some(m) = known.filter(|_| params.count() > 1) {
                    without = self.without_key(&m, &params.arg(1), ret);
                }
                Access::Call(self.method_slot(own, method)?)
            }
            Access::Compound(field, op, value) if own != class => {
                let ty = self.classes[own].fields[field as usize].ty;
                let same = ty == self.classes[class].fields[field as usize].ty;
                Access::Compound(field, op, if same { value } else { ty })
            }
            _ => access,
        };
        let (types, given) = self.access_signature(own, access)?;
        let object = params.arg_as(0, self.classes[own].ty);
        let mut args = Vec::new();
        for (i, &ty) in types.iter().enumerate() {
            args.push(self.viewed_arg(params.arg(i + 1), ty)?);
        }
        let place = |field| Place::Field {
            object: Box::new(object.clone()),
            class: ClassId(own as u32),
            field,
        };
        let mut first = args.first().cloned().map(Box::new);
        let kind = match access {
            Access::Call(slot) => {
                args.insert(0, object);
                ExprKind::CallVirtual { slot, args }
            }
            Access::Get(field) => ExprKind::Load(place(field)),
            Access::Set(field) => ExprKind::Assign {
                place: place(field),
                value: first.take()?,
            },
            Access::Compound(field, op, _) => ExprKind::CompoundAssign {
                place: place(field),
                op,
                value: first.take()?,
            },
            Access::Update {
                field,
                increment,
                prefix,
            } => ExprKind::Update {
                place: place(field),
                increment,
                prefix,
            },
            Access::Is(_) | Access::Cast(..) => return None,
        };
        let done = mk(kind, given, span);
        let body = self.return_converted(done.clone(), ret).or_else(|| {
            // (Another object used so, `finally` of a `Promise<A | B>` that
            // is a `Promise<A>`: as this one is.)
            let done = match self.cast_view(done, ret) {
                Ok(viewed) => return Some(vec![hir::Stmt::Return(Some(viewed))]),
                Err(done) => done,
            };
            let any = self.coerce(done, Ty::Any);
            self.return_converted(any, ret)
        })?;
        Some(without.into_iter().chain(body).collect())
    }

    /// `arg`, as a `ty`: converted, or checked at run time.
    fn viewed_arg(&mut self, arg: hir::Expr, ty: Ty) -> Option<hir::Expr> {
        self.pass_as(arg.clone(), ty, true).or_else(|| {
            let any = self.coerce(arg, Ty::Any);
            self.pass_as(any, ty, true)
        })
    }

    /// Has the uses of views go through what dispatches them.
    pub(crate) fn dispatch_views(&mut self) {
        if self.views.dispatchers.is_empty() {
            return;
        }
        self.finish_tests();
        let exact = std::mem::take(&mut self.views.exact);
        for i in 0..self.funcs.len() {
            let id = FuncId(i as u32);
            if self.views.dispatching.contains(&id) {
                continue;
            }
            let Some(mut f) = self.funcs[i].hir.take() else {
                continue;
            };
            // (Not known: one made after the uses were looked for.)
            self.dispatch_in(&mut f, exact.get(&id).unwrap_or(&Exact::default()));
            self.funcs[i].hir = Some(f);
        }
        if let Some(mut init) = self.init.take() {
            self.dispatch_in(&mut init, &Exact::default());
            self.init = Some(init);
        }
    }

    /// Has `e`, when it is a use of what an object used as a view has from a
    /// class that is not generic ([`Checker::shared_members`]), use it as
    /// one of that class: the object is of another instance, which may have
    /// a method of its own there.
    fn use_base(&self, e: &mut hir::Expr, exact: &Exact) {
        let base = |object: &hir::Expr| {
            let class = self.viewed_class(object, exact)?;
            let base = self.classes[class].parent?;
            self.views.has(class).then_some((class, base))
        };
        match &mut e.kind {
            ExprKind::CallVirtual { slot, args } => {
                let Some((class, base)) = args.first().and_then(base) else {
                    return;
                };
                if (*slot as usize) < self.shared_members(class).1 {
                    args[0].ty = self.classes[base].ty;
                }
            }
            ExprKind::Load(place)
            | ExprKind::Assign { place, .. }
            | ExprKind::CompoundAssign { place, .. }
            | ExprKind::Update { place, .. } => {
                let Place::Field {
                    object,
                    class: of,
                    field,
                } = place
                else {
                    return;
                };
                let Some((class, base)) = base(object) else {
                    return;
                };
                if (*field as usize) < self.shared_members(class).0 {
                    *of = ClassId(base as u32);
                }
            }
            _ => {}
        }
    }

    fn dispatch_in(&self, f: &mut hir::Function, exact: &Exact) {
        for s in &mut f.body {
            visit_stmt_mut(s, &mut |e| {
                self.use_base(e, exact);
                let Some(d) =
                    (self.view_access(e, exact)).and_then(|a| self.views.dispatchers.get(&a))
                else {
                    return;
                };
                let never = ExprKind::Const(hir::Const::Undefined);
                let object = |place: Place| match place {
                    Place::Field { object, .. } => *object,
                    _ => unreachable!("a field"),
                };
                let args = match std::mem::replace(&mut e.kind, never) {
                    ExprKind::CallVirtual { args, .. } => args,
                    ExprKind::Load(place) | ExprKind::Update { place, .. } => vec![object(place)],
                    ExprKind::Assign { place, value }
                    | ExprKind::CompoundAssign { place, value, .. } => vec![object(place), *value],
                    ExprKind::InstanceOf { expr, .. }
                    | ExprKind::TypeTest { expr, .. }
                    | ExprKind::CheckedCast(expr) => vec![*expr],
                    _ => unreachable!("a use of a view"),
                };
                e.kind = ExprKind::Call { func: d.func, args };
            });
        }
    }
}
