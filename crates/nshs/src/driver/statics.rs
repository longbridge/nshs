//! Static fields of classes that others extend: a subclass reads its base's
//! until one is set on it, and has its own from then on:
//!
//! ```ts
//! class Base { static count = 0; static add() { this.count += 1; } }
//! class Sub extends Base {}
//! Sub.add(); // Base.count is 0, Sub.count is 1
//! ```
//!
//! Subclasses get accessors for the fields the program may set through
//! something other than the class that declares them.

use std::collections::{HashMap, HashSet};

use crate::{
    diagnostics::names::MemberName,
    driver::names::{item_name, namespace, Names},
    syntax::{
        ast::*,
        own_when_set,
        visit::{self, VisitMut},
    },
};

/// The static fields the classes of a module share with their subclasses.
struct Fields {
    names: Names,
    /// The classes with a base: that.
    base: HashMap<String, String>,
    /// The static fields that can be set, by class.
    declared: HashMap<String, HashSet<String>>,
    /// Those set through something else than their class: with it, or of any.
    set: HashSet<(Option<String>, String)>,
    ns: String,
    /// The class whose static member is visited.
    of: Option<String>,
}

/// Gives the subclasses in `module` their own versions of inherited static
/// fields that may be set on them.
pub(crate) fn expand(module: &mut Module) {
    let has_fields = |c: &ClassDecl| c.fields.iter().any(settable);
    let mut classes = module.items.iter().filter_map(class);
    if !classes.any(|c| has_fields(c) && !module.prelude_files.contains(&c.span.file)) {
        return;
    }
    let mut fields = Fields::of(module);
    let shared = |c: &String| fields.owners(c).next().is_some();
    if !fields.base.keys().any(shared) {
        return;
    }
    let stmt_ns: HashMap<usize, String> = module.stmt_ns.iter().cloned().collect();
    for (i, item) in module.items.iter_mut().enumerate() {
        fields.ns = match stmt_ns.get(&i) {
            Some(ns) => ns.clone(),
            None => namespace(item_name(item).unwrap_or("")).to_owned(),
        };
        fields.visit_item(item);
    }
    // (Those of a class in a function are of its object of static members.)
    let mut of_objects: HashMap<String, usize> = HashMap::new();
    for (i, c) in module.items.iter().enumerate() {
        if let Some(of) = class(c).and_then(|c| c.name.name.strip_suffix(STATICS_CLASS)) {
            of_objects.insert(of.to_owned(), i);
        }
    }
    for i in 0..module.items.len() {
        let Some(c) = class(&module.items[i]) else {
            continue;
        };
        let Some((base, _)) = &c.extends else {
            continue;
        };
        let holder = c.statics.is_some();
        let holder = of_objects.get(&c.name.name).filter(|_| holder).copied();
        let mut own: Vec<(String, Ident)> = Vec::new();
        for (owner, name) in fields.owners(&c.name.name) {
            let declares = |n: &str| n == name || n.accessor_of() == Some(name);
            let is_own = |c: &ClassDecl, is_static: bool| {
                let is = |of: bool| of == is_static;
                (c.fields.iter()).any(|f| is(f.is_static) && f.name.name == *name)
                    || (c.methods.iter()).any(|m| is(m.is_static) && declares(&m.name.name))
            };
            let is_own = is_own(c, true)
                || holder
                    .and_then(|h| class(&module.items[h]))
                    .is_some_and(|c| is_own(c, false));
            if !is_own && fields.is_set(owner, name) {
                own.push((name.clone(), base.clone()));
            }
        }
        own.sort_by(|a, b| a.0.cmp(&b.0));
        let short = c.name.name.rsplit('.').next().unwrap_or_default();
        let object = ExprKind::Ident(Ident {
            name: short.to_owned(),
            span: c.name.span,
        });
        for (name, base) in own {
            let span = base.span;
            let expr = |kind| Expr { kind, span };
            let inherited = expr(ExprKind::Member {
                object: Box::new(expr(ExprKind::Ident(base))),
                property: Ident {
                    name: name.clone(),
                    span,
                },
                optional: false,
            });
            let Item::Class(c) = &mut module.items[holder.unwrap_or(i)] else {
                unreachable!("a class")
            };
            if holder.is_some() {
                let made = own_when_set(&name, false, inherited, &ExprKind::This, false);
                // (After what sets the variable to the object.)
                c.fields.splice(1..1, made.0);
                c.methods.extend(made.1);
                continue;
            }
            let (own, accessors) = own_when_set(&name, false, inherited, &object, true);
            c.fields.splice(0..0, own);
            c.static_blocks.iter_mut().for_each(|b| b.0 += 2);
            c.methods.extend(accessors);
        }
    }
}

fn class(item: &Item) -> Option<&ClassDecl> {
    match item {
        Item::Class(c) => Some(c),
        _ => None,
    }
}

fn settable(f: &FieldDecl) -> bool {
    f.is_static && !f.readonly && !f.name.name.starts_with('#')
}

impl Fields {
    fn of(module: &Module) -> Self {
        let names = Names::of(module);
        let mut base = HashMap::new();
        let mut declared = HashMap::new();
        for c in module.items.iter().filter_map(class) {
            let name = &c.name.name;
            if let Some((b, _)) = &c.extends {
                base.extend(
                    names
                        .find(namespace(name), &b.name)
                        .map(|b| (name.clone(), b)),
                );
            }
            let fields = c.fields.iter().filter(|f| settable(f));
            let fields: HashSet<String> = fields.map(|f| f.name.name.clone()).collect();
            if !fields.is_empty() {
                declared.insert(name.clone(), fields);
            }
        }
        Fields {
            names,
            base,
            declared,
            set: HashSet::new(),
            ns: String::new(),
            of: None,
        }
    }

    /// The static fields class `c` inherits, with the classes declaring them.
    fn owners<'a>(&'a self, c: &'a str) -> impl Iterator<Item = (&'a String, &'a String)> {
        let mut seen = HashSet::from([c]);
        let next = move |c: &&'a String| self.base.get(*c).filter(|b| seen.insert(b));
        let bases = std::iter::successors(self.base.get(c), next);
        let fields = bases.filter_map(|b| Some((b, self.declared.get(b)?)));
        fields.flat_map(|(b, fields)| fields.iter().map(move |f| (b, f)))
    }

    fn is_set(&self, owner: &str, name: &str) -> bool {
        let of = |class: Option<&str>| (class.map(str::to_owned), name.to_owned());
        self.set.contains(&of(None)) || self.set.contains(&of(Some(owner)))
    }

    /// Notes that `target` is set.
    fn set(&mut self, target: &Expr) {
        let (object, name) = match &target.kind {
            ExprKind::Member {
                object, property, ..
            } => (object, &property.name),
            ExprKind::Index { object, index, .. } => match &index.kind {
                ExprKind::Str(name) => (object, name),
                _ => return,
            },
            _ => return,
        };
        let class = match &object.kind {
            ExprKind::This => return,
            ExprKind::Super => match &self.of {
                Some(class) => class.clone(),
                None => return,
            },
            ExprKind::Ident(id) if id.name == STATIC_THIS => match &self.of {
                Some(class) => class.clone(),
                None => return,
            },
            ExprKind::Ident(id) => match self.names.find(&self.ns, &id.name) {
                Some(c) if self.declared.get(&c).is_some_and(|f| f.contains(name)) => return,
                Some(c) if self.base.contains_key(&c) => c,
                _ => {
                    self.set.insert((None, name.clone()));
                    return;
                }
            },
            _ => {
                self.set.insert((None, name.clone()));
                return;
            }
        };
        let mut owner = Some(&class);
        while let Some(c) = owner {
            if self.declared.get(c).is_some_and(|f| f.contains(name)) {
                self.set.insert((Some(c.clone()), name.clone()));
                return;
            }
            owner = self.base.get(c);
        }
    }

    /// Visits a static member (or not) of the class visited.
    fn member(&mut self, class: Option<&str>, visit: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.of, class.map(str::to_owned));
        visit(self);
        self.of = outer;
    }
}

impl VisitMut for Fields {
    fn visit_class(&mut self, c: &mut ClassDecl) {
        let name = c.name.name.clone();
        let of = |is_static: bool| is_static.then_some(&name[..]);
        for f in &mut c.fields {
            let of = of(f.is_static);
            if let Some(init) = &mut f.init {
                self.member(of, |v| v.visit_expr(init));
            }
        }
        for m in &mut c.methods {
            self.member(of(m.is_static), |v| v.visit_method(m));
        }
        for (_, b) in &mut c.static_blocks {
            self.member(of(true), |v| v.visit_block(b));
        }
        if let Some(ctor) = &mut c.ctor {
            self.member(None, |v| v.visit_ctor(ctor));
        }
    }

    fn visit_pattern(&mut self, p: &mut Pattern) {
        if let Pattern::Target(target) = p {
            self.set(target);
        }
        visit::walk_pattern(self, p);
    }

    fn visit_expr(&mut self, e: &mut Expr) {
        if let ExprKind::Assign { target, .. } | ExprKind::Update { target, .. } = &e.kind {
            self.set(target);
        }
        visit::walk_expr(self, e);
    }
}
