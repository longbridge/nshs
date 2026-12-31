//! Methods the program sets on objects of its classes, or on the classes:
//!
//! ```ts
//! class Counter {
//!   n = 0;
//!   constructor() { this.add = this.add.bind(this); }
//!   add() { this.n += 1; }
//! }
//! ```
//!
//! As in JavaScript, the object then has a property of its own that hides the
//! method of its class. Such a method `m` becomes the method as written
//! (`m#impl`), a field with the object's own function, `undefined` until
//! there is one (`m#own`), a method `m` that calls either, and an accessor
//! `m` for what reads and sets it without a call:
//!
//! ```ts
//! m#own = false ? this.m#impl : undefined;
//! m#impl(x: X): R { … }
//! m(x: X): R {
//!   if (this.m#own !== undefined) return this.m#own(x);
//!   return this.m#impl(x);
//! }
//! get m() { return this.m#own ?? this.m#impl; }
//! set m(f) { this.m#own = f; }
//! ```
//!
//! A field of a class that has the name of a method of its base,
//! `add = () => { … }`, sets the method of its objects too: it becomes the
//! field `add#own`, declared again.
//!
//! A method that a class only says its objects may have, `m?(x: X): R;`, is a
//! field of it. Where a subclass has the method, it becomes the base's `m#own`
//! and an accessor `m` for that, and the subclass's is one as above:
//!
//! ```ts
//! m#own?: (x: X) => R;
//! get m() { return this.m#own; }
//! set m(f) { this.m#own = f; }
//! ```
//!
//! Generic and overloaded methods, and those a class of the library declares,
//! stay as they are: they cannot be set.

use std::collections::{HashMap, HashSet};

use crate::{
    diagnostics::names::{getter, own_method, setter, written_method, MemberName, ITSELF},
    driver::{
        made::{self, expr, ident},
        names::{item_name, namespace, Names},
    },
    syntax::{
        ast::*,
        visit::{self, VisitMut},
    },
};

/// A method: whether it is static, and its name.
type Key = (bool, String);

struct Methods {
    names: Names,
    /// The base classes, by class.
    base: HashMap<String, String>,
    /// The methods of the classes; `None` for one that stays as it is.
    declared: HashMap<String, HashMap<Key, Option<MethodDecl>>>,
    /// Those of them that objects may be without (`m?(): T;`), by the class.
    optional: HashSet<(String, String)>,
    /// The instance methods set on objects of any class.
    set: HashSet<String>,
    /// The methods set on the class (or `this` in it).
    set_of: HashSet<(String, Key)>,
    ns: String,
    /// The class of `this` and `super`, and whether they are in a static
    /// member.
    this: Option<(String, bool)>,
    /// The methods without a body that a field of a subclass implements, by
    /// the classes declaring them.
    implemented: HashSet<(String, String)>,
    /// Whether the program reads `x.constructor` or `C.prototype`.
    constructors: bool,
}

/// Splits the methods of the classes in `module` that the program sets.
pub(crate) fn expand(module: &mut Module) {
    let mut methods = Methods::of(module);
    let stmt_ns: HashMap<usize, String> = module.stmt_ns.iter().cloned().collect();
    let ns_of = |i: usize, item: &Item| match stmt_ns.get(&i) {
        Some(ns) => ns.clone(),
        None => namespace(item_name(item).unwrap_or("")).to_owned(),
    };
    let of_program = |module: &Module, item: &Item| {
        let span = match item {
            Item::Class(c) => c.span,
            Item::Function(f) => f.span,
            Item::Stmt(s) => s.span,
            Item::Interface(i) => i.span,
            Item::TypeAlias { span, .. } => *span,
            _ => return false,
        };
        !module.prelude_files.contains(&span.file)
    };
    let mut items = std::mem::take(&mut module.items);
    for (i, item) in items.iter_mut().enumerate() {
        if of_program(module, item) {
            methods.ns = ns_of(i, item);
            methods.visit_item(item);
        }
    }
    for item in items.iter_mut().filter(|item| of_program(module, item)) {
        methods.set_in_type(item);
        if let (true, Item::Class(c)) = (methods.constructors, item) {
            add_itself(c);
        }
    }
    let split = methods.split();
    if !split.is_empty() {
        let mut split = Split { methods, split };
        for (i, item) in items.iter_mut().enumerate() {
            if of_program(module, item) {
                split.methods.ns = ns_of(i, item);
                split.visit_item(item);
            }
        }
    }
    module.items = items;
}

/// The method that field `f` stands for, `m?(x: X): R;`, if it does.
fn optional_method(f: &FieldDecl) -> Option<MethodDecl> {
    let Some(TypeExpr::Func { params, ret, .. }) = &f.ty else {
        return None;
    };
    if !f.optional || !f.declared || f.is_static {
        return None;
    }
    let span = f.name.span;
    let param = |(i, ty): (usize, &TypeExpr)| Param {
        name: ident(&format!("#p{i}"), span),
        ty: Some(ty.clone()),
        optional: false,
        default: None,
        rest: false,
        pattern: None,
        span,
    };
    Some(MethodDecl {
        name: f.name.clone(),
        type_params: Vec::new(),
        params: params.iter().enumerate().map(param).collect(),
        ret: Some((**ret).clone()),
        overloads: Vec::new(),
        body: None,
        is_static: false,
        access: f.access,
        generator: false,
        is_async: false,
        static_this: false,
        decorators: Vec::new(),
        span: f.span,
    })
}

/// Whether method `m` can be split.
fn plain(m: &MethodDecl) -> bool {
    let this = |p: &Param| p.name.name == "this" || p.name.name == "#this";
    m.type_params.is_empty()
        && m.overloads.is_empty()
        && m.decorators.is_empty()
        && !m.static_this
        && !m.params.iter().any(this)
}

impl Methods {
    fn of(module: &Module) -> Self {
        let names = Names::of(module);
        let mut base = HashMap::new();
        let mut declared: HashMap<String, HashMap<Key, Option<MethodDecl>>> = HashMap::new();
        let mut optional = HashSet::new();
        for item in &module.items {
            let Item::Class(c) = item else { continue };
            let name = &c.name.name;
            if let Some((b, _)) = &c.extends {
                let b = names.find(namespace(name), &b.name);
                base.extend(b.map(|b| (name.clone(), b)));
            }
            let library = module.prelude_files.contains(&c.span.file);
            let methods = c
                .methods
                .iter()
                .filter(|m| !m.name.name.starts_with('#') && !m.name.name.is_accessor());
            let mut methods: HashMap<Key, Option<MethodDecl>> = methods
                .map(|m| {
                    let signature = MethodDecl {
                        body: None,
                        ..m.clone()
                    };
                    let key = (m.is_static, m.name.name.clone());
                    (key, (!library && plain(m)).then_some(signature))
                })
                .collect();
            for f in c.fields.iter().filter(|_| !library) {
                if let Some(like) = optional_method(f) {
                    optional.insert((name.clone(), f.name.name.clone()));
                    methods.insert((false, f.name.name.clone()), Some(like));
                }
            }
            if !methods.is_empty() {
                declared.insert(name.clone(), methods);
            }
        }
        Methods {
            names,
            base,
            declared,
            optional,
            set: HashSet::new(),
            set_of: HashSet::new(),
            ns: String::new(),
            this: None,
            implemented: HashSet::new(),
            constructors: false,
        }
    }

    /// Class `c` and those it extends.
    fn line<'a>(&'a self, c: &'a str) -> impl Iterator<Item = &'a str> {
        let mut seen = HashSet::from([c]);
        let next = move |c: &&'a str| {
            let base = self.base.get(*c).map(String::as_str);
            base.filter(|b| seen.insert(b))
        };
        std::iter::successors(Some(c), next)
    }

    /// The class first declaring method `key` of class `c`.
    fn root<'a>(&'a self, c: &'a str, key: &Key) -> Option<&'a str> {
        let has = |c: &&str| self.declared.get(*c).is_some_and(|m| m.contains_key(key));
        self.line(c).filter(has).last()
    }

    /// The methods to split, by the classes first declaring them.
    fn split(&self) -> HashSet<(String, Key)> {
        let mut out = HashSet::new();
        let mut add = |c: &str, key: Key| {
            if let Some(root) = self.root(c, &key) {
                out.insert((root.to_owned(), key));
            }
        };
        for (c, key) in &self.set_of {
            add(c, key.clone());
        }
        for name in &self.set {
            let key = (false, name.clone());
            for c in self.declared.keys() {
                add(c, key.clone());
            }
        }
        // (An optional one is a field unless a subclass has it as a method.)
        let implemented = |root: &str, name: &str| {
            self.declared.iter().any(|(c, methods)| {
                methods.contains_key(&(false, name.to_owned()))
                    && !self.optional.contains(&(c.clone(), name.to_owned()))
                    && self.line(c).any(|b| b == root)
            })
        };
        for (root, name) in &self.optional {
            let of = (root.clone(), (false, name.clone()));
            if self.root(root, &of.1) != Some(root) {
                continue;
            }
            match implemented(root, name) {
                true => out.insert(of),
                false => out.remove(&of),
            };
        }
        // (Not with one that cannot be among those overriding it.)
        for (c, methods) in &self.declared {
            for (key, _) in methods.iter().filter(|m| m.1.is_none()) {
                if let Some(root) = self.root(c, key) {
                    out.remove(&(root.to_owned(), key.clone()));
                }
            }
        }
        // (What a subclass sets on itself its base does not have.)
        out.retain(|(root, key)| {
            !key.0
                || !self
                    .declared
                    .keys()
                    .any(|c| c != root && self.line(c).any(|b| b == root))
        });
        out
    }

    /// Makes the methods that object type `item` declares, and that are set
    /// on objects of no known class, properties of function types: any
    /// object of the type may have another one then.
    fn set_in_type(&self, item: &mut Item) {
        let members = match item {
            Item::Interface(i) => &mut i.members,
            Item::TypeAlias {
                ty: TypeExpr::Object(members, _),
                ..
            } => members,
            _ => return,
        };
        let names = members.iter().filter_map(|m| match m {
            MemberSig::Method { name, .. } => Some(name.name.clone()),
            _ => None,
        });
        let names: Vec<String> = names.collect();
        for m in members {
            let MemberSig::Method {
                name,
                type_params,
                params,
                ret,
            } = m
            else {
                continue;
            };
            let overloaded = names.iter().filter(|n| **n == name.name).count() > 1;
            if overloaded || !type_params.is_empty() || !self.set.contains(&name.name) {
                continue;
            }
            // (`this`, which only a method has as its result.)
            if matches!(ret, TypeExpr::Named(t) if t.name == "this") {
                continue;
            }
            if let Ok(ty) = function_type(params.clone(), ret.clone(), name.span) {
                *m = MemberSig::Property {
                    name: name.clone(),
                    ty,
                    readonly: false,
                    optional: false,
                };
            }
        }
    }

    /// Notes the fields of `c` that have the names of methods of its base:
    /// they set these.
    fn note_fields(&mut self, c: &ClassDecl) {
        let Some(base) = self.base.get(&c.name.name).cloned() else {
            return;
        };
        let fields = c.fields.iter().filter(|f| !f.is_static && !f.declared);
        let properties = c.ctor.iter().flat_map(|c| &c.params);
        let properties = properties.filter(|p| p.property.is_some());
        let names = (fields.map(|f| &f.name.name)).chain(properties.map(|p| &p.param.name.name));
        for name in names {
            let key = (false, name.clone());
            let Some(root) = self.root(&base, &key) else {
                continue;
            };
            self.implemented.insert((root.to_owned(), name.clone()));
            self.set_of.insert((base.clone(), key));
        }
    }

    /// Notes that `target` is set.
    fn note(&mut self, target: &Expr) {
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
        let mut object = &**object;
        while let ExprKind::NonNull(e) | ExprKind::As { expr: e, .. } = &object.kind {
            object = e;
        }
        let of = match &object.kind {
            ExprKind::This => self.this.clone(),
            ExprKind::Ident(id) if id.name == STATIC_THIS => self.this.clone(),
            ExprKind::Ident(id) => self.names.find(&self.ns, &id.name).map(|c| (c, true)),
            _ => None,
        };
        match of {
            Some((class, is_static)) if self.declared.contains_key(&class) => {
                self.set_of.insert((class, (is_static, name.clone())));
            }
            _ => {
                self.set.insert(name.clone());
            }
        }
    }
}

impl VisitMut for Methods {
    fn visit_class(&mut self, c: &mut ClassDecl) {
        in_members(self, c, |v, this| std::mem::replace(&mut v.this, this));
        self.note_fields(c);
    }

    fn visit_lambda(&mut self, l: &mut Lambda) {
        let this = self.this.clone();
        if !l.is_arrow {
            self.this = None;
        }
        visit::walk_lambda(self, l);
        self.this = this;
    }

    fn visit_pattern(&mut self, p: &mut Pattern) {
        if let Pattern::Target(target) = p {
            self.note(target);
        }
        visit::walk_pattern(self, p);
    }

    fn visit_expr(&mut self, e: &mut Expr) {
        match &e.kind {
            ExprKind::Assign { target, .. } => self.note(target),
            ExprKind::Member { property, .. } => {
                self.constructors |= matches!(&*property.name, "constructor" | "prototype");
            }
            _ => {}
        }
        visit::walk_expr(self, e);
    }
}

/// Gives class `c`, if it captures variables, the method [`ITSELF`], and as a
/// value the property `prototype`.
fn add_itself(c: &mut ClassDecl) {
    if c.captures.is_empty() || !c.type_params.is_empty() {
        return;
    }
    let span = c.name.span;
    let class = || expr(ExprKind::Ident(ident(&c.name.name, span)), span);
    let prototype = ExprKind::Member {
        object: Box::new(class()),
        property: ident("prototype", span),
        optional: false,
    };
    let method = |name: &str, is_static, value| MethodDecl {
        name: ident(name, span),
        type_params: Vec::new(),
        params: Vec::new(),
        ret: Some(TypeExpr::Named(ident("any", span))),
        overloads: Vec::new(),
        body: Some(Block {
            stmts: vec![Stmt {
                kind: StmtKind::Return(Some(value)),
                span,
            }]
            .into(),
            span,
        }),
        is_static,
        access: Access::Public,
        generator: false,
        is_async: false,
        static_this: false,
        decorators: Vec::new(),
        span,
    };
    let itself = method(ITSELF, false, class());
    let prototype = method(&getter("prototype"), true, expr(prototype, span));
    c.methods.extend([itself, prototype]);
}

/// Visits the members of class `c`, `set` giving `v` what `this` is in each
/// (and giving what it was).
fn in_members<V: VisitMut>(
    v: &mut V,
    c: &mut ClassDecl,
    set: impl Fn(&mut V, Option<(String, bool)>) -> Option<(String, bool)>,
) {
    let name = c.name.name.clone();
    let within = |v: &mut V, is_static: bool, visit: &mut dyn FnMut(&mut V)| {
        let outer = set(v, Some((name.clone(), is_static)));
        visit(v);
        set(v, outer);
    };
    for f in &mut c.fields {
        if let Some(init) = &mut f.init {
            within(v, f.is_static, &mut |v| v.visit_expr(init));
        }
    }
    for m in &mut c.methods {
        within(v, m.is_static, &mut |v| v.visit_method(m));
    }
    for (_, b) in &mut c.static_blocks {
        within(v, true, &mut |v| v.visit_block(b));
    }
    if let Some(ctor) = &mut c.ctor {
        within(v, false, &mut |v| v.visit_ctor(ctor));
    }
}

/// The body of method `m`, declared without one, for objects that have no
/// function of their own yet: as in JavaScript, a call of it throws.
fn missing(m: &MethodDecl) -> Block {
    let span = m.name.span;
    let text = format!("this.{} is not a function", m.name.name);
    let error = ExprKind::New {
        class: Ident::prelude("TypeError", span),
        type_args: Vec::new(),
        args: vec![expr(ExprKind::Str(text), span)],
    };
    let kind = StmtKind::Throw(expr(error, span));
    Block {
        stmts: vec![Stmt { kind, span }].into(),
        span,
    }
}

/// Splits the methods found.
struct Split {
    methods: Methods,
    /// By the classes first declaring them.
    split: HashSet<(String, Key)>,
}

impl Split {
    /// Whether method `key` of class `c` is split.
    fn is_split(&self, c: &str, key: &Key) -> bool {
        let root = self.methods.root(c, key);
        root.is_some_and(|root| self.split.contains(&(root.to_owned(), key.clone())))
    }

    /// The class whose methods `super` and `C.prototype` have, and whether
    /// these are static.
    fn methods_in(&self, object: &Expr) -> Option<(String, bool)> {
        match &object.kind {
            ExprKind::Super => {
                let (c, is_static) = self.methods.this.as_ref()?;
                let base = self.methods.base.get(c)?;
                Some((base.clone(), *is_static))
            }
            ExprKind::Member {
                object, property, ..
            } if property.name == "prototype" => {
                let ExprKind::Ident(id) = &object.kind else {
                    return None;
                };
                let class = self.methods.names.find(&self.methods.ns, &id.name)?;
                Some((class, false))
            }
            _ => None,
        }
    }

    /// The method as written for `super.m` and `C.prototype.m`.
    fn rename(&self, object: &Expr, property: &mut Ident) {
        let Some((class, is_static)) = self.methods_in(object) else {
            return;
        };
        if self.is_split(&class, &(is_static, property.name.clone())) {
            property.name = written_method(&property.name);
        }
    }

    /// Makes the methods that objects of `c` may be without, and that a
    /// subclass has, accessors (see the module's documentation).
    fn optional_methods(&self, c: &mut ClassDecl) -> Vec<MethodDecl> {
        let mut made = Vec::new();
        let class = c.name.name.clone();
        for f in &mut c.fields {
            let key = (false, f.name.name.clone());
            let Some(like) = optional_method(f).filter(|_| self.is_split(&class, &key)) else {
                continue;
            };
            let own = member(&class, &like, &own_method(&key.1));
            let body = vec![made::returned(own)];
            made.push(made::method(&like, getter(&key.1), Vec::new(), body));
            made.push(write(&class, &like));
            f.name.name = own_method(&key.1);
        }
        made
    }

    /// Has the fields of `c` that set methods of its base do so. The methods
    /// `c` then has for them.
    fn set_by_fields(&self, c: &mut ClassDecl) -> Vec<MethodDecl> {
        let mut entries = Vec::new();
        let Some(base) = self.methods.base.get(&c.name.name) else {
            return entries;
        };
        let sets = |name: &str| self.is_split(base, &(false, name.to_owned()));
        // (One without a value is set in the constructor.)
        c.fields
            .retain(|f| f.is_static || f.declared || f.init.is_some() || !sets(&f.name.name));
        for f in &mut c.fields {
            if !f.is_static && !f.declared && sets(&f.name.name) {
                let key = (false, f.name.name.clone());
                let root = self.methods.root(base, &key).expect("it is split");
                let first = &self.methods.declared[root][&key];
                entries.extend(entry_of_field(first.as_ref().expect("it is split"), f));
                f.name.name = own_method(&f.name.name);
            }
        }
        let Some(ctor) = &mut c.ctor else {
            return entries;
        };
        let is_super = |s: &Stmt| {
            matches!(&s.kind, StmtKind::Expr(Expr { kind: ExprKind::Call { callee, .. }, .. })
                if matches!(callee.kind, ExprKind::Super))
        };
        let Some(at) = ctor.body.stmts.iter().position(is_super) else {
            return entries;
        };
        let mut stmts = ctor.body.stmts.to_vec();
        for p in &mut ctor.params {
            let name = &p.param.name;
            if p.property.is_none() || !sets(&name.name) {
                continue;
            }
            p.property = None;
            let this = expr(ExprKind::This, name.span);
            let set = ExprKind::Assign {
                op: None,
                target: Box::new(made::member(this, &name.name, name.span)),
                value: Box::new(expr(ExprKind::Ident(name.clone()), name.span)),
            };
            let kind = StmtKind::Expr(expr(set, name.span));
            stmts.insert(
                at + 1,
                Stmt {
                    kind,
                    span: name.span,
                },
            );
        }
        ctor.body.stmts = stmts.into();
        entries
    }

    /// See [`made::taken_apart`].
    fn take_apart(&self, pattern: &Pattern, value: &mut Expr) {
        if let Some((class, is_static)) = self.methods_in(value) {
            let split = |name: &str| self.is_split(&class, &(is_static, name.to_owned()));
            if let Some(parts) = made::taken_apart(pattern, value, split) {
                *value = parts;
            }
        }
    }
}

impl VisitMut for Split {
    fn visit_class(&mut self, c: &mut ClassDecl) {
        in_members(self, c, |v, this| {
            std::mem::replace(&mut v.methods.this, this)
        });
        let mut made = self.optional_methods(c);
        made.extend(self.set_by_fields(c));
        let name = c.name.name.clone();
        // (That of a method replaced in its prototype, which reads the method
        // as it is then, see `crate::driver::prototypes`.)
        let mut read_by: Vec<String> = Vec::new();
        for m in &mut c.methods {
            let key = (m.is_static, m.name.name.clone());
            if !self.is_split(&name, &key) {
                continue;
            }
            let root = self.methods.root(&name, &key).expect("it is split");
            let first = &self.methods.declared[root][&key];
            let first = first.as_ref().expect("it is split");
            let is_root = root == name;
            // (Called as its base's is by those that do not know more.)
            let optional = (root.to_owned(), key.1.clone());
            let optional = !key.0 && self.methods.optional.contains(&optional);
            if is_root || optional || !same_signature(first, m) {
                made.push(entry(&name, m, !is_root));
                made.push(read(&name, m, !is_root));
            }
            if is_root {
                made.push(write(&name, m));
                // (Before the fields that may use it, as they are set.)
                let field = own_field(&name, m);
                match m.is_static {
                    true => c.fields.insert(0, field),
                    false => c.fields.push(field),
                }
                if m.is_static {
                    c.static_blocks.iter_mut().for_each(|b| b.0 += 1);
                }
            }
            if !m.is_static {
                read_by.push(m.name.name.clone());
                let implemented = (name.clone(), m.name.name.clone());
                if m.body.is_none() && self.methods.implemented.contains(&implemented) {
                    m.body = Some(missing(m));
                }
            }
            m.name.name = written_method(&m.name.name);
        }
        for method in read_by {
            let of = getter(&method);
            let own = |m: &&mut MethodDecl| !m.is_static && m.name.name == of;
            if let Some(m) = c.methods.iter_mut().find(own) {
                m.name.name = getter(&written_method(&method));
            }
        }
        c.methods.extend(made);
    }

    fn visit_lambda(&mut self, l: &mut Lambda) {
        let this = self.methods.this.clone();
        if !l.is_arrow {
            self.methods.this = None;
        }
        visit::walk_lambda(self, l);
        self.methods.this = this;
    }

    fn visit_stmt(&mut self, s: &mut Stmt) {
        if let StmtKind::LetPattern { pattern, init, .. } = &mut s.kind {
            self.take_apart(pattern, init);
        }
        visit::walk_stmt(self, s);
    }

    fn visit_expr(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Member {
                object, property, ..
            } => self.rename(object, property),
            ExprKind::AssignPattern { pattern, value } => self.take_apart(pattern, value),
            _ => {}
        }
        visit::walk_expr(self, e);
    }
}

/// What calls of `field` call when it is a function that takes more than the
/// method `of` it sets: one with its parameters.
fn entry_of_field(of: &MethodDecl, field: &FieldDecl) -> Option<MethodDecl> {
    let Some(ExprKind::Lambda(l)) = field.init.as_ref().map(|e| &e.kind) else {
        return None;
    };
    if l.params.len() <= of.params.len() {
        return None;
    }
    let span = field.name.span;
    let like = MethodDecl {
        name: field.name.clone(),
        params: l.params.clone(),
        ret: l.ret.clone(),
        access: field.access,
        generator: false,
        is_async: false,
        span: field.span,
        ..of.clone()
    };
    let (params, args) = made::passed_on(&like);
    let own = made::member(
        expr(ExprKind::This, span),
        &own_method(&field.name.name),
        span,
    );
    let written = made::member(
        expr(ExprKind::Super, span),
        &written_method(&field.name.name),
        span,
    );
    // (One of an object under construction may not be there yet.)
    let first = args.iter().take(of.params.len()).cloned().collect();
    let stmts = vec![
        made::return_if_given(own.clone(), made::call(own, args)),
        made::returned(made::call(written, first)),
    ];
    let name = field.name.name.clone();
    Some(MethodDecl {
        ret: l.ret.clone(),
        ..made::method(&like, name, params, stmts)
    })
}

/// Whether a call of one is a call of the other.
fn same_signature(a: &MethodDecl, b: &MethodDecl) -> bool {
    let same = |a: &TypeExpr, b: &TypeExpr| match (a, b) {
        (TypeExpr::Named(a), TypeExpr::Named(b)) => a.name == b.name && builtin(&a.name),
        _ => false,
    };
    let both = |a: &Option<TypeExpr>, b: &Option<TypeExpr>| match (a, b) {
        (Some(a), Some(b)) => same(a, b),
        _ => false,
    };
    a.params.len() == b.params.len()
        && both(&a.ret, &b.ret)
        && a.params.iter().zip(&b.params).all(|(a, b)| {
            let optional = |p: &Param| p.optional || p.default.is_some();
            both(&a.ty, &b.ty) && optional(a) == optional(b) && !a.rest && !b.rest
        })
}

/// Whether `name` is a type that is the same everywhere.
fn builtin(name: &str) -> bool {
    matches!(name, "void" | "string" | "number" | "boolean" | "undefined")
}

/// `name` of the object (of static members, the class) of method `m` of
/// `class`.
fn member(class: &str, m: &MethodDecl, name: &str) -> Expr {
    let span = m.name.span;
    let object = match m.is_static {
        true => made::itself(class, span),
        false => expr(ExprKind::This, span),
    };
    made::member(object, name, span)
}

/// Method `m` as written (not renamed yet).
fn written(class: &str, m: &MethodDecl) -> Expr {
    member(class, m, &written_method(&m.name.name))
}

/// The field with an object's own function for method `m` (not renamed yet):
/// `m#own = false ? this.m#impl : undefined`.
fn own_field(class: &str, m: &MethodDecl) -> FieldDecl {
    let init = made::none_like(written(class, m));
    made::field(own_method(&m.name.name), m, m.is_static, init)
}

/// The object's own function for method `m` (not renamed yet), or
/// `undefined`. `overrides`: the field is of a base class, whose method has
/// another signature; the function is one like the method here.
fn own_function(class: &str, m: &MethodDecl, overrides: bool) -> Expr {
    let span = m.name.span;
    let own = member(class, m, &own_method(&m.name.name));
    if !overrides {
        return own;
    }
    let like = Lambda {
        name: None,
        inferred_name: None,
        params: Vec::new(),
        ret: None,
        body: LambdaBody::Expr(Box::new(written(class, m))),
        is_arrow: true,
        is_async: false,
        is_generator: false,
        span,
    };
    let like = expr(ExprKind::Lambda(Box::new(like)), span);
    let of_type = expr(ExprKind::Ident(Ident::prelude("__ownMethod", span)), span);
    made::call(of_type, vec![own, like])
}

/// `get m()`: see the module's documentation, and [`own_function`].
fn read(class: &str, m: &MethodDecl, overrides: bool) -> MethodDecl {
    let value = made::either(own_function(class, m, overrides), written(class, m));
    let name = getter(&m.name.name);
    made::method(m, name, Vec::new(), vec![made::returned(value)])
}

/// `set m(f)`: see the module's documentation.
fn write(class: &str, m: &MethodDecl) -> MethodDecl {
    let span = m.name.span;
    let set = ExprKind::Assign {
        op: None,
        target: Box::new(member(class, m, &own_method(&m.name.name))),
        value: Box::new(made::name_of("#f", span)),
    };
    let kind = StmtKind::Expr(expr(set, span));
    let param = Param {
        name: ident("#f", span),
        ty: None,
        optional: false,
        default: None,
        rest: false,
        pattern: None,
        span,
    };
    let name = setter(&m.name.name);
    made::method(m, name, vec![param], vec![Stmt { kind, span }])
}

/// What calls of method `m` (not renamed yet) call: see the module's
/// documentation, and [`own_function`].
fn entry(class: &str, m: &MethodDecl, overrides: bool) -> MethodDecl {
    let span = m.name.span;
    let (params, args) = made::passed_on(m);
    let own = member(class, m, &own_method(&m.name.name));
    let mut stmts = if m.is_static {
        // (Read once: a call through the class is one of a static method.)
        let f = made::name_of("#f", span);
        let call = made::call(f.clone(), args.clone());
        vec![made::let_const("#f", own), made::return_if_given(f, call)]
    } else if overrides {
        let callee = made::member(own_function(class, m, true), "call", span);
        let this = std::iter::once(expr(ExprKind::This, span));
        let on_this = this.chain(args.iter().cloned());
        vec![made::return_if_given(
            own,
            made::call(callee, on_this.collect()),
        )]
    } else {
        let call = made::call(own.clone(), args.clone());
        vec![made::return_if_given(own, call)]
    };
    stmts.push(made::returned(made::call(written(class, m), args)));
    let entry = made::method(m, m.name.name.clone(), params, stmts);
    MethodDecl {
        ret: m.ret.clone(),
        ..entry
    }
}
