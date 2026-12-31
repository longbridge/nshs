//! Which object types have accessors for their properties, found before
//! anything is resolved.
//!
//! A property of an interface or object type is read as a field, or through
//! `get#x` / `set#x` methods when a value of the type may have an accessor
//! for it: when some object with an accessor `x` ([`AccessorOwner`]) has
//! all properties the type requires. The types an object cannot be a value
//! of are not changed by its accessors.

use std::rc::Rc;

use super::{classval::short_class_name, Checker};
use crate::{
    diagnostics::{
        map::{HashMap, HashSet},
        names::MemberName,
        Span,
    },
    syntax::ast,
};

/// The property names of a kind of objects with accessors; `None` when they
/// are not known.
type AccessorOwner = Option<HashSet<String>>;

/// The objects with accessors, by the names of those.
#[derive(Default)]
pub(crate) struct Accessors {
    owners: HashMap<String, Vec<Rc<AccessorOwner>>>,
    /// The names of the methods of classes, arrays and strings.
    class_methods: HashSet<String>,
}

impl Accessors {
    /// Whether some object has an accessor named `name`.
    pub(crate) fn any(&self, name: &str) -> bool {
        self.owners.contains_key(name)
    }

    /// Whether some class has a method `name`.
    pub(crate) fn is_class_method(&self, name: &str) -> bool {
        self.class_methods.contains(name)
    }

    /// Whether an object with the properties `required` may have an accessor
    /// for its property `name`.
    pub(crate) fn may_have(&self, name: &str, required: &[String]) -> bool {
        self.owners.get(name).is_some_and(|owners| {
            owners.iter().any(|o| match &**o {
                Some(names) => required.iter().all(|r| r == name || names.contains(r)),
                None => true,
            })
        })
    }

    /// Adds objects of the properties `names` with `accessors`.
    pub(crate) fn add(
        &mut self,
        accessors: impl IntoIterator<Item = String>,
        names: Option<HashSet<String>>,
    ) {
        let owner = Rc::new(names);
        for name in accessors {
            let owners = self.owners.entry(name).or_default();
            if !owners.contains(&owner) {
                owners.push(owner.clone());
            }
        }
    }
}

/// The names `sigs` declare, and those read through accessors whatever
/// objects there are: the optional methods, and all properties of a
/// constructor's type.
fn declared_in(sigs: &[ast::MemberSig]) -> (HashSet<String>, HashSet<String>) {
    let mut names = HashSet::default();
    let mut accessors = HashSet::default();
    let ctor = |s: &ast::MemberSig| matches!(s, ast::MemberSig::Ctor { .. });
    let has_ctor = sigs.iter().any(ctor);
    for s in sigs {
        match s {
            ast::MemberSig::Property {
                name, ty, optional, ..
            } => {
                names.insert(name.name.clone());
                if has_ctor || *optional && matches!(ty, ast::TypeExpr::Func { .. }) {
                    accessors.insert(name.name.clone());
                }
            }
            ast::MemberSig::Method { name, .. } => {
                names.insert(name.name.clone());
            }
            ast::MemberSig::Ctor { .. } | ast::MemberSig::Index(_) => {}
        }
    }
    (names, accessors)
}

/// Whether values of the type `te` may be functions.
fn may_be_function(te: &ast::TypeExpr) -> bool {
    match te {
        ast::TypeExpr::Named(n) => !matches!(
            n.name.as_str(),
            "string" | "number" | "boolean" | "bigint" | "symbol" | "undefined" | "null" | "void"
        ),
        ast::TypeExpr::Union(args, _) => args.iter().any(may_be_function),
        ast::TypeExpr::Array(..)
        | ast::TypeExpr::ReadonlyArray(..)
        | ast::TypeExpr::Object(..)
        | ast::TypeExpr::Tuple(..)
        | ast::TypeExpr::Literal(..)
        | ast::TypeExpr::TemplateLiteral { .. } => false,
        _ => true,
    }
}

/// The names a class or an interface declares.
#[derive(Default)]
struct Declared {
    names: HashSet<String>,
    accessors: HashSet<String>,
    /// The methods of a class.
    methods: HashSet<String>,
    /// The classes and interfaces it extends.
    extends: Vec<String>,
}

impl Declared {
    /// Adds another declaration of the name.
    fn merge(&mut self, other: Declared) {
        self.names.extend(other.names);
        self.accessors.extend(other.accessors);
        self.methods.extend(other.methods);
        self.extends.extend(other.extends);
    }
}

/// A walk over a module.
#[derive(Default)]
struct Scan {
    accessors: Accessors,
    /// The instances of classes, and interfaces, by the name without its
    /// module (several of one name count as one with the members of all).
    objects: HashMap<String, Declared>,
    /// The classes themselves.
    classes: HashMap<String, Declared>,
    /// The names used as values.
    values: HashSet<String>,
    /// The properties of object types that may be functions: an object may
    /// have a method for one, which is read through an accessor.
    functions: HashSet<String>,
    /// The properties of the object literals with methods, and those.
    literals: Vec<(AccessorOwner, HashSet<String>)>,
    borrowed: Borrowed,
    /// Whether the item being walked is the prelude's.
    in_prelude: bool,
}

/// What may call a method of an object literal on another object than the
/// one it was written in.
#[derive(Default)]
struct Borrowed {
    /// The methods and function expressions of object literals that use
    /// `this`.
    methods: HashSet<String>,
    /// The methods of the program's classes that do.
    of_classes: HashSet<String>,
    /// Whether the function being walked uses `this`.
    uses_this: bool,
    /// Whether objects are copied (`{ ...a }`, `Object.assign`).
    copies: bool,
    /// The properties read without being called.
    read: HashSet<String>,
    /// The properties set to another property's value, `{ f: a.m }`.
    named: Vec<(String, String)>,
}

impl Borrowed {
    fn set(&mut self, name: &str, value: &ast::Expr) {
        if let ast::ExprKind::Member { property, .. } = &value.kind {
            self.named.push((name.to_string(), property.name.clone()));
        }
    }

    /// The names such methods are called by; and those among them of
    /// properties set to a method of a class.
    fn finish(self) -> (HashSet<String>, HashSet<String>) {
        let mut names = self.methods;
        if !self.copies {
            names.retain(|n| self.read.contains(n));
        }
        let mut moved = HashSet::default();
        loop {
            let before = names.len() + moved.len();
            for (name, of) in &self.named {
                if moved.contains(of) || self.of_classes.contains(of) {
                    moved.insert(name.clone());
                }
                if names.contains(of) || moved.contains(name) {
                    names.insert(name.clone());
                }
            }
            if names.len() + moved.len() == before {
                return (names, moved);
            }
        }
    }
}

impl Scan {
    /// An object with the properties `keys`, an accessor's named by its
    /// function; `None` among them when some are not known.
    fn add_object<'a>(&mut self, keys: impl Iterator<Item = Option<&'a str>>) {
        let mut names = Some(HashSet::default());
        let mut accessors = Vec::new();
        for key in keys {
            let Some(key) = key else {
                names = None;
                continue;
            };
            let property = key.accessor_of();
            accessors.extend(property.map(str::to_string));
            if let Some(names) = &mut names {
                names.insert(property.unwrap_or(key).to_string());
            }
        }
        if !accessors.is_empty() {
            self.accessors.add(accessors, names);
        }
    }

    /// The accessors and names of `from`'s declaration `name` and of what
    /// it extends. (Its methods for a property of `functions` too.)
    fn inherited(
        from: &HashMap<String, Declared>,
        name: &str,
        functions: &HashSet<String>,
    ) -> (HashSet<String>, AccessorOwner) {
        let mut accessors = HashSet::default();
        let mut names = Some(HashSet::default());
        let mut todo = vec![name];
        let mut seen: HashSet<&str> = HashSet::default();
        while let Some(name) = todo.pop() {
            if !seen.insert(name) {
                continue;
            }
            let Some(d) = from.get(name) else {
                names = None;
                continue;
            };
            accessors.extend(d.accessors.iter().cloned());
            accessors.extend(d.methods.intersection(functions).cloned());
            if let Some(names) = &mut names {
                names.extend(d.names.iter().cloned());
            }
            todo.extend(d.extends.iter().map(String::as_str));
        }
        (accessors, names)
    }

    /// The objects that the program's namespaces and modules are as values,
    /// which have accessors for their variables.
    fn scan_namespaces(&mut self, module: &ast::Module, in_prelude: impl Fn(Span) -> bool) {
        let mut variables: HashMap<&str, Vec<String>> = HashMap::default();
        let exported: HashSet<&str> = module.ns_exports.iter().map(String::as_str).collect();
        for item in &module.items {
            let ast::Item::Stmt(ast::Stmt { kind, .. }) = item else {
                continue;
            };
            let name = match kind {
                ast::StmtKind::Let { kind, name, .. } if *kind != ast::LetKind::Const => name,
                _ => continue,
            };
            if in_prelude(name.span) || !exported.contains(name.name.as_str()) {
                continue;
            }
            if let Some((ns, variable)) = name.name.rsplit_once('.') {
                variables.entry(ns).or_default().push(variable.to_string());
            }
        }
        for (ns, variables) in variables {
            let prefix = format!("{ns}.");
            let names = module.ns_exports.iter();
            let names = names.filter_map(|q| q.strip_prefix(&prefix));
            let names = names.map(str::to_string).chain(["default".into()]);
            self.accessors.add(variables, Some(names.collect()));
        }
    }

    /// What was found.
    fn finish(mut self) -> Accessors {
        let used = |name: &&String| self.values.contains(*name);
        let instances = self.objects.keys().map(|n| (&self.objects, n));
        let classes = self.classes.keys().filter(used).map(|n| (&self.classes, n));
        for (from, name) in instances.chain(classes) {
            let (accessors, names) = Self::inherited(from, name, &self.functions);
            if !accessors.is_empty() {
                self.accessors.add(accessors, names);
            }
        }
        for (names, mut methods) in self.literals {
            methods.retain(|m| self.functions.contains(m));
            if !methods.is_empty() {
                self.accessors.add(methods, names);
            }
        }
        let classes = self.objects.into_values();
        let methods = classes.flat_map(|d| d.methods);
        self.accessors.class_methods.extend(methods);
        self.accessors
    }

    fn scan_type(&mut self, te: &ast::TypeExpr) {
        match te {
            ast::TypeExpr::Object(sigs, _) => {
                let (names, accessors) = declared_in(sigs);
                if !accessors.is_empty() {
                    self.accessors.add(accessors, Some(names));
                }
                self.scan_sigs(sigs);
            }
            ast::TypeExpr::Array(e, _)
            | ast::TypeExpr::ReadonlyArray(e, _)
            | ast::TypeExpr::KeyOf(e, _) => self.scan_type(e),
            ast::TypeExpr::Generic { args, .. }
            | ast::TypeExpr::Union(args, _)
            | ast::TypeExpr::Intersection(args, _)
            | ast::TypeExpr::TemplateLiteral { types: args, .. } => {
                for a in args {
                    self.scan_type(a);
                }
            }
            ast::TypeExpr::Tuple(elems, _) => {
                for e in elems {
                    self.scan_type(e.ty());
                }
            }
            ast::TypeExpr::Func { params, ret, .. } | ast::TypeExpr::Ctor { params, ret, .. } => {
                for p in params {
                    self.scan_type(p);
                }
                self.scan_type(ret);
            }
            ast::TypeExpr::Index { object, index, .. } => {
                self.scan_type(object);
                self.scan_type(index);
            }
            ast::TypeExpr::Conditional {
                check,
                extends,
                then,
                else_,
                ..
            } => {
                self.scan_type(check);
                self.scan_type(extends);
                self.scan_type(then);
                self.scan_type(else_);
            }
            ast::TypeExpr::Mapped {
                keys,
                as_name,
                value,
                ..
            } => {
                self.scan_type(keys);
                if let Some(a) = as_name {
                    self.scan_type(a);
                }
                self.scan_type(value);
            }
            ast::TypeExpr::Infer { constraint, .. } => {
                if let Some(c) = constraint {
                    self.scan_type(c);
                }
            }
            ast::TypeExpr::Predicate(p) => {
                if let Some(t) = &p.ty {
                    self.scan_type(t);
                }
            }
            ast::TypeExpr::TypeOf(id) => {
                self.use_value(&id.name);
            }
            ast::TypeExpr::Named(_)
            | ast::TypeExpr::Literal(..)
            | ast::TypeExpr::TypeOfGeneric { .. }
            | ast::TypeExpr::Internal(..) => {}
        }
    }

    fn use_value(&mut self, name: &str) {
        self.values.insert(short_class_name(name).to_string());
    }

    fn scan_params(&mut self, params: &[ast::Param]) {
        for p in params {
            if let Some(t) = &p.ty {
                self.scan_type(t);
            }
            if let Some(e) = &p.default {
                self.scan_expr(e);
            }
        }
    }

    fn scan_interface(&mut self, d: &ast::InterfaceDecl) {
        let (names, accessors) = declared_in(&d.members);
        let bases = d.extends.iter().map(|(n, _)| short_class_name(&n.name));
        let name = short_class_name(&d.name.name);
        self.objects
            .entry(name.into())
            .or_default()
            .merge(Declared {
                names,
                accessors,
                methods: HashSet::default(),
                extends: bases.map(str::to_string).collect(),
            });
        self.scan_sigs(&d.members);
    }

    fn scan_sigs(&mut self, sigs: &[ast::MemberSig]) {
        for sig in sigs {
            match sig {
                ast::MemberSig::Property { name, ty, .. } => {
                    if may_be_function(ty) {
                        self.functions.insert(name.name.clone());
                    }
                    self.scan_type(ty)
                }
                ast::MemberSig::Index(ty) => self.scan_type(ty),
                ast::MemberSig::Method { params, ret, .. }
                | ast::MemberSig::Ctor { params, ret, .. } => {
                    for p in params {
                        if let Some(t) = &p.ty {
                            self.scan_type(t);
                        }
                    }
                    self.scan_type(ret);
                }
            }
        }
    }
    fn scan_expr(&mut self, e: &ast::Expr) {
        use ast::ExprKind as E;
        match &e.kind {
            E::Object(props) => {
                self.add_object(
                    props
                        .iter()
                        .map(|(k, _)| (k.name != "...").then_some(&*k.name)),
                );
                for (k, v) in props {
                    self.scan_property(&k.name, v);
                }
                let method = |v: &ast::Expr| matches!(&v.kind, E::Lambda(l) if !l.is_arrow);
                let methods = props.iter().filter(|(_, v)| method(v));
                let methods: HashSet<String> = methods.map(|(k, _)| k.name.clone()).collect();
                if !methods.is_empty() {
                    let spread = props.iter().any(|(k, _)| k.name == "...");
                    let names = props.iter().map(|(k, _)| k.name.clone()).collect();
                    self.literals.push(((!spread).then_some(names), methods));
                }
            }
            E::ObjectComputed(entries) => {
                self.add_object(entries.iter().map(|entry| match entry {
                    ast::ObjEntry::Named(k, _) => Some(&*k.name),
                    ast::ObjEntry::Computed(..) | ast::ObjEntry::Spread(_) => None,
                }));
                for entry in entries {
                    match entry {
                        ast::ObjEntry::Named(k, v) => self.scan_property(&k.name, v),
                        ast::ObjEntry::Computed(k, v, _) => {
                            self.scan_expr(k);
                            self.scan_expr(v);
                        }
                        ast::ObjEntry::Spread(v) => self.scan_property("...", v),
                    }
                }
            }
            E::Mapped { source, value, .. } => {
                self.scan_expr(source);
                self.scan_expr(value);
            }
            E::Array(xs) | E::Comma(xs) | E::Later(xs) | E::Template { exprs: xs, .. } => {
                xs.iter().for_each(|x| self.scan_expr(x));
            }
            E::Lambda(l) => {
                let used = self.scan_lambda(l);
                self.borrowed.uses_this |= used && l.is_arrow;
            }
            E::Unary { expr: x, .. }
            | E::NonNull(x)
            | E::IfDefined(x)
            | E::Chain(x)
            | E::Spread(x)
            | E::Await(x)
            | E::ConstAssert(x)
            | E::Jsx(x, _)
            | E::Instantiation { expr: x, .. }
            | E::InstanceOf { expr: x, .. } => self.scan_expr(x),
            // (`C.x` does not use class `C` as a value; `ns.C` does.)
            E::Member {
                object: x,
                property,
                ..
            } => {
                self.use_value(&property.name);
                self.borrowed.read.insert(property.name.clone());
                if !matches!(x.kind, E::Ident(_)) {
                    self.scan_expr(x);
                }
            }
            E::Ident(id) => {
                self.use_value(&id.name);
            }
            E::ClassExpr { qualified, .. } => {
                self.use_value(qualified);
            }
            // (Compiled when parsed, see `crate::syntax::jsx`.)
            E::JsxElement(_) => {}
            E::As { expr: x, ty } | E::Satisfies { expr: x, ty } => {
                self.scan_expr(x);
                self.scan_type(ty);
            }
            E::Yield { arg, .. } => {
                if let Some(x) = arg {
                    self.scan_expr(x);
                }
            }
            E::Assign { target, value, .. } => {
                if let E::Member { property, .. } = &target.kind {
                    self.borrowed.set(&property.name, value);
                }
                self.scan_expr(target);
                self.scan_expr(value);
            }
            E::Binary { lhs, rhs, .. }
            | E::Logical { lhs, rhs, .. }
            | E::Index {
                object: lhs,
                index: rhs,
                ..
            }
            | E::InstanceOfExpr { expr: lhs, rhs } => {
                self.scan_expr(lhs);
                self.scan_expr(rhs);
            }
            E::Update { target, .. } => self.scan_expr(target),
            E::Call { callee, args, .. } | E::NewExpr { callee, args, .. } => {
                match &callee.kind {
                    E::Member {
                        object, property, ..
                    } => {
                        self.use_value(&property.name);
                        self.borrowed.copies |= property.name == "assign";
                        if !matches!(object.kind, E::Ident(_)) {
                            self.scan_expr(object);
                        }
                    }
                    _ => self.scan_expr(callee),
                }
                args.iter().for_each(|x| self.scan_expr(x));
            }
            E::New { args, .. } => args.iter().for_each(|x| self.scan_expr(x)),
            E::Cond { cond, then, else_ } => {
                self.scan_expr(cond);
                self.scan_expr(then);
                self.scan_expr(else_);
            }
            E::AssignPattern { value, .. } => self.scan_expr(value),
            E::This => self.borrowed.uses_this = true,
            E::Number { .. }
            | E::Bool(_)
            | E::Str(_)
            | E::BigInt(_)
            | E::Super
            | E::Null
            | E::ImportMeta(_) => {}
        }
    }

    /// Property `name` of an object literal with the value `v`.
    fn scan_property(&mut self, name: &str, v: &ast::Expr) {
        self.borrowed.copies |= name == "...";
        self.borrowed.set(name, v);
        match &v.kind {
            ast::ExprKind::Lambda(l) if !l.is_arrow => {
                if self.scan_lambda(l) {
                    self.borrowed.methods.insert(name.to_string());
                }
            }
            _ => self.scan_expr(v),
        }
    }

    /// Whether `this` is used in function `l`.
    fn scan_lambda(&mut self, l: &ast::Lambda) -> bool {
        let outer = std::mem::take(&mut self.borrowed.uses_this);
        self.scan_params(&l.params);
        match &l.body {
            ast::LambdaBody::Expr(x) => self.scan_expr(x),
            ast::LambdaBody::Block(b) => self.scan_stmts(&b.stmts),
        }
        std::mem::replace(&mut self.borrowed.uses_this, outer)
    }

    fn scan_class(&mut self, c: &ast::ClassDecl) {
        let extends: Vec<String> = (c.extends.iter())
            .map(|(n, _)| short_class_name(&n.name).to_string())
            .collect();
        let mut instance = Declared {
            extends: extends.clone(),
            ..Declared::default()
        };
        // (Read through a class, its static fields are accessors.)
        let mut class = Declared {
            names: HashSet::from_iter(["name".to_string(), "length".to_string()]),
            accessors: HashSet::from_iter(["name".to_string(), "length".to_string()]),
            methods: HashSet::default(),
            extends,
        };
        for m in &c.methods {
            let to = if m.is_static {
                &mut class
            } else {
                &mut instance
            };
            let property = m.name.name.accessor_of();
            to.accessors.extend(property.map(str::to_string));
            if property.is_none() {
                to.methods.insert(m.name.name.clone());
            }
            to.names
                .insert(property.unwrap_or(&m.name.name).to_string());
            self.scan_params(&m.params);
            if let Some(b) = &m.body {
                let outer = std::mem::take(&mut self.borrowed.uses_this);
                self.scan_stmts(&b.stmts);
                if std::mem::replace(&mut self.borrowed.uses_this, outer) && !self.in_prelude {
                    self.borrowed.of_classes.insert(m.name.name.clone());
                }
            }
        }
        for f in &c.fields {
            let name = &f.name.name;
            if f.is_static {
                class.accessors.insert(name.clone());
            }
            let to = if f.is_static {
                &mut class
            } else {
                &mut instance
            };
            to.names.insert(name.clone());
            if let Some(e) = &f.init {
                self.scan_expr(e);
            }
        }
        if let Some(ct) = &c.ctor {
            let params = ct.params.iter().map(|p| p.param.name.name.clone());
            instance.names.extend(params);
            self.scan_stmts(&ct.body.stmts);
        }
        for (_, b) in &c.static_blocks {
            self.scan_stmts(&b.stmts);
        }
        let name = short_class_name(&c.name.name);
        self.objects.entry(name.into()).or_default().merge(instance);
        self.classes.entry(name.into()).or_default().merge(class);
    }
    fn scan_stmts(&mut self, stmts: &[ast::Stmt]) {
        use ast::StmtKind as S;
        for s in stmts {
            match &s.kind {
                S::Let { ty, init, .. } => {
                    if let Some(t) = ty {
                        self.scan_type(t);
                    }
                    if let Some(e) = init {
                        self.scan_expr(e);
                    }
                }
                S::LetPattern { ty, init, .. } | S::Using { ty, init, .. } => {
                    if let Some(t) = ty {
                        self.scan_type(t);
                    }
                    self.scan_expr(init);
                }
                S::Expr(e) | S::Throw(e) => self.scan_expr(e),
                S::Return(Some(e)) => self.scan_expr(e),
                S::Return(None) | S::Break(_) | S::Continue(_) | S::Empty => {}
                S::Block(b) => self.scan_stmts(&b.stmts),
                S::If { cond, then, else_ } => {
                    self.scan_expr(cond);
                    self.scan_stmts(std::slice::from_ref(then));
                    if let Some(el) = else_ {
                        self.scan_stmts(std::slice::from_ref(el));
                    }
                }
                S::While { cond, body } | S::DoWhile { body, cond } => {
                    self.scan_expr(cond);
                    self.scan_stmts(std::slice::from_ref(body));
                }
                S::For {
                    init,
                    cond,
                    update,
                    body,
                } => {
                    if let Some(i) = init {
                        self.scan_stmts(std::slice::from_ref(i));
                    }
                    if let Some(c) = cond {
                        self.scan_expr(c);
                    }
                    if let Some(u) = update {
                        self.scan_expr(u);
                    }
                    self.scan_stmts(std::slice::from_ref(body));
                }
                S::ForOf { iterable, body, .. } => {
                    self.scan_expr(iterable);
                    self.scan_stmts(std::slice::from_ref(body));
                }
                S::ForIn { object, body, .. } => {
                    self.scan_expr(object);
                    self.scan_stmts(std::slice::from_ref(body));
                }
                S::Switch { disc, cases } => {
                    self.scan_expr(disc);
                    for c in cases {
                        if let Some(t) = &c.test {
                            self.scan_expr(t);
                        }
                        self.scan_stmts(&c.body);
                    }
                }
                S::Try {
                    body,
                    catch,
                    finally,
                } => {
                    self.scan_stmts(&body.stmts);
                    if let Some(c) = catch {
                        self.scan_stmts(&c.body.stmts);
                    }
                    if let Some(f) = finally {
                        self.scan_stmts(&f.stmts);
                    }
                }
                S::Labeled { body, .. } => self.scan_stmts(std::slice::from_ref(body)),
                S::Function(f) => {
                    self.scan_params(&f.params);
                    self.scan_stmts(&f.body.stmts);
                }
                S::LocalClass { .. } | S::LocalGenericFn { .. } | S::LocalType { .. } => {}
            }
        }
    }
}

impl Checker<'_> {
    /// Finds the objects with accessors: of classes and object literals
    /// with getters or setters, classes used as values (their static
    /// fields), and interfaces with optional methods.
    pub(super) fn pre_scan_accessors(&mut self, module: &ast::Module) {
        let mut scan = Scan::default();
        for item in &module.items {
            match item {
                ast::Item::Class(c) => {
                    scan.in_prelude = self.in_prelude(c.name.span);
                    scan.scan_class(c);
                }
                ast::Item::Interface(d) => scan.scan_interface(d),
                ast::Item::TypeAlias { ty, .. } => scan.scan_type(ty),
                ast::Item::Function(f) => {
                    scan.scan_params(&f.params);
                    if let Some(t) = &f.ret {
                        scan.scan_type(t);
                    }
                    scan.scan_stmts(&f.body.stmts);
                }
                ast::Item::Stmt(s) => scan.scan_stmts(std::slice::from_ref(s)),
                // (Under another name where it is used.)
                ast::Item::Import(d) => {
                    let renamed = d.names.iter().filter(|n| n.local.name != n.imported.name);
                    renamed.for_each(|n| scan.use_value(&n.imported.name));
                }
                ast::Item::Export(d) => {
                    let renamed = d.names.iter().filter(|n| n.local.name != n.exported.name);
                    renamed.for_each(|n| scan.use_value(&n.local.name));
                }
                _ => {}
            }
        }
        scan.scan_namespaces(module, |span| self.in_prelude(span));
        // (The strings and arrays, whose methods the prelude declares.)
        scan.accessors.add(["length".to_string()], None);
        for (class, known) in crate::types::proto::COMPILER_METHODS {
            let methods = module.items.iter().filter_map(|item| match item {
                ast::Item::Function(f) => f.proto.as_ref().filter(|p| p.0 == class),
                _ => None,
            });
            let known = known.iter().map(|m| m.to_string());
            let methods: HashSet<String> = methods.map(|p| p.1.clone()).chain(known).collect();
            let mut names = methods.clone();
            names.insert("length".to_string());
            let all = &mut scan.accessors.class_methods;
            all.extend(methods.iter().cloned());
            scan.literals.push((Some(names), methods));
        }
        (self.borrowed_methods, self.moved_methods) = std::mem::take(&mut scan.borrowed).finish();
        self.accessors = scan.finish();
    }

    /// Notes accessor `name` of an object the scan did not see (one made by
    /// the compiler): objects of any type may have it.
    pub(crate) fn note_accessor(&mut self, name: &str) {
        self.accessors.add([name.to_string()], None);
    }
}
