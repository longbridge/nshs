//! Mixins: functions that give a class extending the one they are given
//! (`<B extends Ctor>(Base: B) => class extends Base { ... }`). Classes are
//! known when a program is compiled, so each call with a class makes one of
//! its own, a copy of the function's with that base:
//!
//! ```ts
//! class Named extends Timed(Tagged(Point), "t") {}
//! ```

use std::collections::{HashMap, HashSet};

use crate::{
    diagnostics::{
        names::{LOCAL_NS, MAKER, NEW_MEMBER},
        Span,
    },
    syntax::{
        ast::*,
        visit::{self, VisitMut},
    },
};

/// What the variable of a class's static members is called (see
/// `ast::Statics`).
const STATICS_OBJECT: &str = "#statics";

use crate::driver::names::{item_name, join, namespace, Names};

/// A function that gives a class extending its parameter `base`, or for
/// `None` one that is the base of others (`class C extends make() {}`).
struct Mixin {
    /// The namespace it is declared in.
    ns: String,
    params: Vec<String>,
    base: Option<usize>,
    /// Its type parameters.
    types: Vec<String>,
    class: ClassDecl,
    /// The items of the function and the class.
    items: [usize; 2],
}

/// Replaces the calls of the mixins of `module` by the classes they give.
pub(crate) fn expand(module: &mut Module) {
    classes_of_constants(module);
    if module.generic_ctors {
        class_makers(module);
    }
    let mixins = find(module);
    if mixins.is_empty() {
        for base in std::mem::take(&mut module.mixed_bases) {
            module.unknown_bases.push(base.call.span);
        }
        return;
    }
    let names = Names::of(module);
    let mut pass = Expand {
        mixins,
        names,
        ns: String::new(),
        made: Vec::new(),
        bases: std::mem::take(&mut module.mixed_bases),
        extends: HashMap::new(),
        unknown: Vec::new(),
        used: HashSet::new(),
        ctors: ctors(module),
    };
    let stmt_ns: HashMap<usize, String> = module.stmt_ns.drain(..).collect();
    let mixins = pass.mixins.values().filter(|m| m.base.is_some());
    let templates: HashSet<usize> = mixins.map(|m| m.items[1]).collect();
    let mut items: Vec<Item> = Vec::new();
    for (i, mut item) in std::mem::take(&mut module.items).into_iter().enumerate() {
        let ns = match stmt_ns.get(&i) {
            Some(ns) => ns.clone(),
            None => namespace(item_name(&item).unwrap_or("")).to_owned(),
        };
        if templates.contains(&i) {
            items.push(item);
            continue;
        }
        pass.ns.clone_from(&ns);
        if let Some(class) = pass.constant(&item) {
            item = class;
        } else {
            pass.visit_item(&mut item);
        }
        for made in pass.made.drain(..) {
            if let Item::Stmt(_) = &made {
                module.stmt_ns.push((items.len(), ns.clone()));
            }
            items.push(made);
        }
        if matches!(item, Item::Stmt(_)) && !ns.is_empty() {
            module.stmt_ns.push((items.len(), ns));
        }
        items.push(item);
    }
    module.items = items;
    module.unknown_bases = pass.unknown;
    // The functions are not called any more: nothing of a class whose base
    // is a parameter is left. (Where one is used otherwise, it is reported
    // as such a class is.)
    for (name, mixin) in &pass.mixins {
        if pass.used.contains(name) || mixin.base.is_none() {
            continue;
        }
        for item in &mut module.items {
            let gone = item_name(item)
                .is_some_and(|n| n == name || (n == mixin.class.name.name && !is_import(item)));
            match item {
                Item::Class(c) if gone => *item = nothing(c.span),
                Item::Function(f) if gone => f.body = thrown(f.span),
                _ => continue,
            }
            if let Item::Function(f) = item {
                f.type_params.clear();
                f.ret = Some(named("any", f.span));
                for p in &mut f.params {
                    p.ty = Some(named("any", p.span));
                    p.rest = false;
                }
            }
        }
    }
}

/// Adds for each generic class one whose generic method `#new` makes its
/// instances, what its value is where a generic construct signature is asked
/// for: `class A#ctor { #new<T>(x: T): A<T> { return new A<T>(x); } }`.
fn class_makers(module: &mut Module) {
    let classes: HashMap<&str, &ClassDecl> = (module.items.iter())
        .filter_map(|item| match item {
            Item::Class(c) => Some((c.name.name.as_str(), c)),
            _ => None,
        })
        .collect();
    let mut made = Vec::new();
    for class in classes.values() {
        let generic = !class.type_params.is_empty();
        if !generic || class.type_params.iter().any(|p| p.implicit) || class.is_abstract {
            continue;
        }
        // (The parameters of a base's constructor may be of its own type
        // parameters.)
        let params: Vec<Param> = match (&class.ctor, &class.extends) {
            (Some(ctor), _) if ctor.overloads.is_empty() => {
                ctor.params.iter().map(|p| p.param.clone()).collect()
            }
            (None, None) => Vec::new(),
            _ => continue,
        };
        let typed = |p: &Param| p.pattern.is_none() && (p.ty.is_some() || p.default.is_some());
        if !params.iter().all(typed) {
            continue;
        }
        let span = class.name.span;
        let name = &class.name.name;
        let own = ident(name[namespace(name).len()..].trim_start_matches('.'), span);
        let types = (class.type_params.iter())
            .map(|p| named(&p.name.name, span))
            .collect::<Vec<_>>();
        let args = params.iter().map(|p| {
            let value = name_expr(&p.name.name, span);
            match p.rest {
                true => Expr {
                    kind: ExprKind::Spread(Box::new(value)),
                    span,
                },
                false => value,
            }
        });
        let new = ExprKind::New {
            class: own.clone(),
            type_args: types.clone(),
            args: args.collect(),
        };
        let body = StmtKind::Return(Some(Expr { kind: new, span }));
        let maker = MethodDecl {
            name: ident(NEW_MEMBER, span),
            type_params: class.type_params.clone(),
            params,
            ret: Some(TypeExpr::Generic {
                name: own,
                args: types,
                span,
            }),
            overloads: Vec::new(),
            body: Some(Block {
                stmts: vec![Stmt { kind: body, span }].into(),
                span,
            }),
            is_static: false,
            access: Access::Public,
            generator: false,
            is_async: false,
            static_this: false,
            decorators: Vec::new(),
            span,
        };
        made.push(Item::Class(ClassDecl {
            name: ident(&format!("{name}{MAKER}"), span),
            type_params: Vec::new(),
            extends: None,
            implements: Vec::new(),
            is_abstract: false,
            fields: Vec::new(),
            methods: vec![maker],
            index: None,
            ctor: None,
            static_blocks: Vec::new(),
            exported: false,
            captures: Vec::new(),
            reassigned: Vec::new(),
            statics: None,
            span,
        }));
    }
    made.sort_by_key(|c| item_name(c).map(str::to_owned));
    module.items.extend(made);
}

/// `class B extends M.A {}` with `const M = { A: class { ... } }`, and `class
/// B extends A {}` with `const A = class C { ... }`: that class.
fn classes_of_constants(module: &mut Module) {
    let extends = |item: &Item| matches!(item, Item::Class(c) if c.extends.is_some());
    if !module.items.iter().any(extends) {
        return;
    }
    let mut members: HashMap<String, String> = HashMap::new();
    let mut constants: HashMap<String, String> = HashMap::new();
    let ns: HashMap<usize, &String> = module.stmt_ns.iter().map(|(i, ns)| (*i, ns)).collect();
    for (i, item) in module.items.iter().enumerate() {
        let Item::Stmt(Stmt {
            kind:
                StmtKind::Let {
                    kind: LetKind::Const,
                    name,
                    init: Some(init),
                    ..
                },
            ..
        }) = item
        else {
            continue;
        };
        let mut init = init;
        while let ExprKind::As { expr, .. } | ExprKind::ConstAssert(expr) = &init.kind {
            init = expr;
        }
        let object = match ns.get(&i) {
            Some(ns) => join(ns, &name.name),
            None => name.name.clone(),
        };
        if let ExprKind::ClassExpr { qualified, .. } = &init.kind {
            constants.insert(object, qualified.clone());
            continue;
        }
        let ExprKind::Object(entries) = &init.kind else {
            continue;
        };
        for (key, value) in entries {
            let class = match &value.kind {
                ExprKind::ClassExpr { qualified, .. } => qualified,
                ExprKind::Ident(id) => &id.name,
                _ => continue,
            };
            members.insert(format!("{object}.{}", key.name), class.clone());
        }
    }
    let names = Names::of(module);
    for item in &mut module.items {
        let Item::Class(ClassDecl {
            name,
            extends: Some((base, _)),
            ..
        }) = item
        else {
            continue;
        };
        let ns = namespace(&name.name);
        let classes = match names.find(ns, &base.name) {
            Some(_) => &constants,
            None => &members,
        };
        let written = join(ns, &base.name);
        if let Some(class) = classes.get(&written).or_else(|| classes.get(&base.name)) {
            base.name.clone_from(class);
        }
    }
}

fn is_import(item: &Item) -> bool {
    matches!(item, Item::Import(_) | Item::Export(_))
}

fn nothing(span: Span) -> Item {
    let kind = StmtKind::Empty;
    Item::Stmt(Stmt { kind, span })
}

fn named(name: &str, span: Span) -> TypeExpr {
    TypeExpr::Named(ident(name, span))
}

fn ident(name: &str, span: Span) -> Ident {
    let name = name.to_owned();
    Ident { name, span }
}

fn name_expr(name: &str, span: Span) -> Expr {
    let kind = ExprKind::Ident(ident(name, span));
    Expr { kind, span }
}

fn thrown(span: Span) -> Block {
    let kind = ExprKind::New {
        class: Ident::prelude("TypeError", span),
        type_args: Vec::new(),
        args: Vec::new(),
    };
    let kind = StmtKind::Throw(Expr { kind, span });
    Block {
        stmts: vec![Stmt { kind, span }].into(),
        span,
    }
}

/// The mixins of `module`, by name.
fn find(module: &Module) -> HashMap<String, Mixin> {
    let mut classes: HashMap<&str, usize> = HashMap::new();
    for (i, item) in module.items.iter().enumerate() {
        if let Item::Class(c) = item {
            if c.name.name.contains(LOCAL_NS) {
                classes.insert(&c.name.name, i);
            }
        }
    }
    let mut out = HashMap::new();
    if classes.is_empty() {
        return out;
    }
    for (i, item) in module.items.iter().enumerate() {
        let Item::Function(f) = item else { continue };
        let Some((class, counters)) = returned_class(&f.body) else {
            continue;
        };
        let Some(&at) = classes.get(class) else {
            continue;
        };
        let Item::Class(class) = &module.items[at] else {
            continue;
        };
        let of = |base: &(Ident, Vec<TypeExpr>)| {
            (f.params.iter()).position(|p| p.name.name == base.0.name)
        };
        let base = class.extends.as_ref().and_then(of);
        if base.is_none() && module.mixed_bases.is_empty() {
            continue;
        }
        let params: Vec<String> = f.params.iter().map(|p| p.name.name.clone()).collect();
        let mut class = class.clone();
        if class.statics.take().is_some() {
            let holder = format!("{}{STATICS_CLASS}", class.name.name);
            let holder = module.items.iter().find_map(|item| match item {
                Item::Class(c) if c.name.name == holder => Some(c.clone()),
                _ => None,
            });
            let Some(holder) = holder else { continue };
            own_statics(&mut class, holder);
        }
        if !counters.is_empty() {
            let span = class.span;
            let stmts: Vec<Stmt> = (counters.into_iter())
                .map(|e| Stmt {
                    span: e.span,
                    kind: StmtKind::Expr(e),
                })
                .collect();
            let block = Block {
                stmts: stmts.into(),
                span,
            };
            class.static_blocks.insert(0, (0, block));
        }
        let mixin = Mixin {
            ns: namespace(&f.name.name).to_owned(),
            params,
            base,
            types: f.type_params.iter().map(|t| t.name.name.clone()).collect(),
            class,
            items: [i, at],
        };
        out.insert(f.name.name.clone(), mixin);
    }
    out
}

/// Whether `e` is a call that counts what runs (see `ast::COUNTER`).
fn is_counter(e: &Expr) -> bool {
    let ExprKind::Call { callee, .. } = &e.kind else {
        return false;
    };
    matches!(&callee.kind, ExprKind::Ident(id) if id.name == COUNTER)
}

/// Whether `s` is one of the statements that make the object with the static
/// members of a class (see `ast::Statics`).
fn is_statics(s: &Stmt) -> bool {
    let of_object = |name: &str| name.starts_with(STATICS_OBJECT);
    match &s.kind {
        StmtKind::Let { name, .. } => of_object(&name.name),
        StmtKind::LocalClass { qualified, .. } => qualified.ends_with(STATICS_CLASS),
        StmtKind::Expr(Expr {
            kind: ExprKind::Assign { target, .. },
            ..
        }) => matches!(&target.kind, ExprKind::Ident(id) if of_object(&id.name)),
        _ => false,
    }
}

/// Gives `class` back its static members, those of the object `holder` is the
/// class of.
fn own_statics(class: &mut ClassDecl, holder: ClassDecl) {
    let name = &class.name.name;
    let mut this = ThisAs(name[name.rfind(LOCAL_NS).unwrap_or(0)..].to_owned());
    // (The first field sets the variable.)
    for mut f in holder.fields.into_iter().skip(1) {
        f.is_static = true;
        f.definite = false;
        f.init.iter_mut().for_each(|e| this.visit_expr(e));
        class.fields.push(f);
    }
    for mut m in holder.methods {
        m.is_static = true;
        this.visit_method(&mut m);
        class.methods.push(m);
    }
}

/// Replaces `this`, but that of functions inside, by a name.
struct ThisAs(String);

impl VisitMut for ThisAs {
    fn visit_expr(&mut self, e: &mut Expr) {
        match &e.kind {
            ExprKind::This => *e = name_expr(&self.0, e.span),
            ExprKind::Lambda(f) if !f.is_arrow => {}
            _ => visit::walk_expr(self, e),
        }
    }
}

/// The class a function that does nothing else returns, and the calls that
/// count it.
fn returned_class(body: &Block) -> Option<(&str, Vec<Expr>)> {
    fn plain(e: &Expr) -> &Expr {
        match &e.kind {
            ExprKind::As { expr, .. } | ExprKind::NonNull(expr) => plain(expr),
            _ => e,
        }
    }
    let (last, rest) = body.stmts.split_last()?;
    let StmtKind::Return(Some(value)) = &last.kind else {
        return None;
    };
    // (A class expression with static members, see `ast::Statics`.)
    if let ExprKind::Call { callee, args, .. } = &plain(value).kind {
        if let (ExprKind::Lambda(f), []) = (&callee.kind, &args[..]) {
            let LambdaBody::Block(body) = &f.body else {
                return None;
            };
            let (class, mut counters) = returned_class(body)?;
            for s in rest {
                match &s.kind {
                    StmtKind::Expr(e) if is_counter(e) => counters.push(e.clone()),
                    _ => return None,
                }
            }
            return Some((class, counters));
        }
    }
    let mut counters = Vec::new();
    let mut others = Vec::new();
    for s in rest {
        match &s.kind {
            StmtKind::Expr(e) if is_counter(e) => counters.push(e.clone()),
            _ if is_statics(s) => {}
            _ => others.push(s),
        }
    }
    let value = match &value.kind {
        ExprKind::Comma(parts) => {
            let (value, before) = parts.split_last()?;
            if !before.iter().all(is_counter) {
                return None;
            }
            counters.extend_from_slice(before);
            value
        }
        _ => value,
    };
    let class = match (&plain(value).kind, &others[..]) {
        (ExprKind::ClassExpr { qualified, .. }, []) => Some(&**qualified),
        (ExprKind::Ident(id), [first, types @ ..]) => match &first.kind {
            StmtKind::LocalClass {
                name, qualified, ..
            } if name.name == id.name
                && (types.iter()).all(|s| matches!(s.kind, StmtKind::LocalType { .. })) =>
            {
                Some(&**qualified)
            }
            _ => None,
        },
        _ => None,
    };
    Some((class?, counters))
}

/// The constructor of a class, or for one without its own its base.
type Ctor = Result<Params, Option<String>>;

/// The parameters of a constructor.
#[derive(Clone)]
struct Params {
    /// Whether each may be omitted.
    optional: Vec<bool>,
    rest: bool,
}

impl Params {
    fn of(ctor: &CtorDecl) -> Self {
        let params = ctor.params.iter().map(|p| &p.param);
        Params {
            optional: params.map(|p| p.optional || p.default.is_some()).collect(),
            rest: ctor.params.last().is_some_and(|p| p.param.rest),
        }
    }
}

/// The constructors of the classes.
fn ctors(module: &Module) -> HashMap<String, Ctor> {
    let mut out = HashMap::new();
    for item in &module.items {
        if let Item::Class(c) = item {
            let base = || c.extends.as_ref().map(|(n, _)| n.name.clone());
            let ctor = c.ctor.as_ref().map(Params::of);
            out.insert(c.name.name.clone(), ctor.ok_or_else(base));
        }
    }
    out
}

struct Expand {
    mixins: HashMap<String, Mixin>,
    names: Names,
    /// The namespace of the code being visited.
    ns: String,
    /// The classes made for the item being visited, and what is before them.
    made: Vec<Item>,
    /// The base classes written as calls.
    bases: Vec<MixedBase>,
    /// The classes these are, by the names that stand for them.
    extends: HashMap<String, String>,
    unknown: Vec<Span>,
    /// The mixins that are used other than by calls expanded.
    used: HashSet<String>,
    ctors: HashMap<String, Ctor>,
}

impl Expand {
    /// `const X = Mixin(Base)` as `class X extends ... {}`.
    fn constant(&mut self, item: &Item) -> Option<Item> {
        let Item::Stmt(Stmt {
            kind:
                StmtKind::Let {
                    kind: LetKind::Const,
                    name,
                    ty: None,
                    init: Some(init),
                },
            span,
        }) = item
        else {
            return None;
        };
        let base = self.mixed(init)?;
        self.ctors
            .insert(name.name.clone(), Err(Some(base.clone())));
        Some(Item::Class(ClassDecl {
            name: name.clone(),
            type_params: Vec::new(),
            extends: Some((ident(&base, *span), Vec::new())),
            implements: Vec::new(),
            is_abstract: false,
            fields: Vec::new(),
            methods: Vec::new(),
            index: None,
            ctor: None,
            static_blocks: Vec::new(),
            exported: false,
            captures: Vec::new(),
            reassigned: Vec::new(),
            statics: None,
            span: *span,
        }))
    }

    /// The class that `e`, a call of a mixin with a class, gives.
    fn call(&mut self, e: &Expr) -> Option<String> {
        let e = match &e.kind {
            ExprKind::As { expr, .. } => expr,
            _ => e,
        };
        let ExprKind::Call { callee, args, .. } = &e.kind else {
            return None;
        };
        let ExprKind::Ident(f) = &callee.kind else {
            return None;
        };
        let name = self.names.find(&self.ns, &f.name)?;
        let mixin = self.mixins.get(&name)?;
        let (at, mut class) = (mixin.base, mixin.class.clone());
        let (fn_ns, params, types) = (mixin.ns.clone(), mixin.params.clone(), mixin.types.clone());
        let base = match at {
            Some(at) => Some(self.class(args.get(at)?)?),
            None => None,
        };
        let reference = (base.as_ref()).map(|base| match self.names.root.contains(base) {
            true => format!("{ROOT_REF}{base}"),
            false => base.clone(),
        });
        // (Numbers no declaration has: see `LOCAL_NS`.)
        let own = join(
            &fn_ns,
            &format!("{LOCAL_NS}{}", 1_000_000 + self.names.items.len()),
        );
        let span = e.span;
        for (i, param) in params.iter().enumerate() {
            if Some(i) != at {
                let init = args.get(i).cloned();
                let kind = StmtKind::Let {
                    kind: LetKind::Const,
                    name: ident(&join(&own, param), span),
                    ty: None,
                    init: Some(init.unwrap_or_else(|| name_expr("undefined", span))),
                };
                self.made.push(Item::Stmt(Stmt { kind, span }));
            }
        }
        for (ty, reference) in types.iter().zip(reference.iter().cycle()) {
            self.made.push(Item::TypeAlias {
                name: ident(&join(&own, ty), span),
                type_params: Vec::new(),
                ty: TypeExpr::TypeOf(ident(reference, span)),
                span,
            });
        }
        // (Its own name is `#local3.X` in its members: found from there.)
        let written = &class.name.name[class.name.name.rfind(LOCAL_NS).unwrap_or(0)..];
        class.name.name = join(&own, written);
        class.captures.clear();
        if let (Some(base), Some(reference)) = (&base, &reference) {
            class.type_params.retain(|t| !types.contains(&t.name.name));
            class.extends = Some((ident(reference, span), Vec::new()));
            self.forward_ctor(&mut class, (base, reference), span);
        }
        let name = class.name.name.clone();
        let ctor = class.ctor.as_ref().map(Params::of);
        self.ctors.insert(name.clone(), ctor.ok_or(base));
        self.names.items.insert(name.clone());
        self.made.push(Item::Class(class));
        Some(name)
    }

    /// The class `e` names, or the call of a mixin gives.
    fn class(&mut self, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Ident(id) => {
                let name = self.names.find(&self.ns, &id.name)?;
                self.ctors.contains_key(&name).then_some(name)
            }
            ExprKind::ClassExpr { qualified, .. } => Some(qualified.clone()),
            _ => self.call(e),
        }
    }

    /// The same for one that extends a class it is given: others stay calls,
    /// as they may give the same class each time.
    fn mixed(&mut self, e: &Expr) -> Option<String> {
        let f = match &e.kind {
            ExprKind::As { expr, .. } => &expr.kind,
            kind => kind,
        };
        let ExprKind::Call { callee, .. } = f else {
            return None;
        };
        let ExprKind::Ident(f) = &callee.kind else {
            return None;
        };
        let name = self.names.find(&self.ns, &f.name)?;
        self.mixins.get(&name)?.base?;
        self.call(e)
    }

    /// `constructor(...args: any[]) { super(...args); ... }`, which takes
    /// what the constructor of the base does: with its parameters.
    fn forward_ctor(&self, class: &mut ClassDecl, (base, reference): (&str, &str), span: Span) {
        let Some(ctor) = &mut class.ctor else { return };
        let [param] = ctor.params.as_slice() else {
            return;
        };
        if !param.param.rest {
            return;
        }
        let args = param.param.name.name.clone();
        let mut of = base.to_owned();
        let Params { optional, rest } = loop {
            match self.ctors.get(&of) {
                Some(Ok(params)) => break params.clone(),
                Some(Err(Some(base))) => {
                    let ns = namespace(&of);
                    of = self.names.find(ns, base).unwrap_or_else(|| base.clone());
                }
                Some(Err(None)) | None => {
                    break Params {
                        optional: Vec::new(),
                        rest: false,
                    }
                }
            }
        };
        if rest {
            return;
        }
        let count = optional.len();
        let name = |i: usize| format!("#{args}{i}");
        let all = TypeExpr::Generic {
            name: ident("ConstructorParameters", span),
            args: vec![TypeExpr::TypeOf(ident(reference, span))],
            span,
        };
        let mut template = param.clone();
        template.param.rest = false;
        ctor.params = (0..count)
            .map(|i| {
                let mut p = template.clone();
                p.param.name.name = name(i);
                p.param.optional = optional[i];
                p.param.ty = Some(TypeExpr::Index {
                    object: Box::new(all.clone()),
                    index: Box::new(TypeExpr::Literal(LitType::Num(i as f64), span)),
                    span,
                });
                p
            })
            .collect();
        let mut spread = Spread {
            args: &args,
            with: (0..count).map(|i| name_expr(&name(i), span)).collect(),
            others: false,
        };
        spread.visit_block(&mut ctor.body);
        if spread.others {
            let kind = StmtKind::Let {
                kind: LetKind::Const,
                name: ident(&args, span),
                ty: Some(TypeExpr::Array(Box::new(named("any", span)), span)),
                init: Some(Expr {
                    kind: ExprKind::Array(spread.with),
                    span,
                }),
            };
            let mut stmts = vec![Stmt { kind, span }];
            if optional.contains(&true) {
                stmts.push(without_omitted(&args, span));
            }
            stmts.extend(ctor.body.stmts.iter().cloned());
            ctor.body.stmts = stmts.into();
        }
    }
}

/// `while (args.at(-1) === undefined && args.length > 0) args.pop();`: those
/// that were omitted.
fn without_omitted(args: &str, span: Span) -> Stmt {
    let e = |kind| Expr { kind, span };
    let member = |name: &str| {
        Box::new(e(ExprKind::Member {
            object: Box::new(name_expr(args, span)),
            property: ident(name, span),
            optional: false,
        }))
    };
    let call = |name: &str, args: Vec<Expr>| {
        e(ExprKind::Call {
            callee: member(name),
            type_args: Vec::new(),
            args,
            optional: false,
        })
    };
    let number = |value: f64| {
        e(ExprKind::Number {
            value,
            is_int: true,
        })
    };
    let omitted = e(ExprKind::Binary {
        op: BinaryOp::Eq,
        lhs: Box::new(call("at", vec![number(-1.0)])),
        rhs: Box::new(name_expr("undefined", span)),
    });
    let any = e(ExprKind::Binary {
        op: BinaryOp::Gt,
        lhs: member("length"),
        rhs: Box::new(number(0.0)),
    });
    let cond = e(ExprKind::Logical {
        op: LogicalOp::And,
        lhs: Box::new(omitted),
        rhs: Box::new(any),
    });
    let pop = StmtKind::Expr(call("pop", Vec::new()));
    let body = Box::new(Stmt { kind: pop, span });
    let kind = StmtKind::While { cond, body };
    Stmt { kind, span }
}

/// Gives calls the arguments `with` for `...args`.
struct Spread<'a> {
    args: &'a str,
    with: Vec<Expr>,
    /// `args` is used otherwise too.
    others: bool,
}

impl VisitMut for Spread<'_> {
    fn visit_expr(&mut self, e: &mut Expr) {
        let of = self.args;
        let is_args = |e: &Expr| match &e.kind {
            ExprKind::Spread(x) => matches!(&x.kind, ExprKind::Ident(id) if id.name == of),
            _ => false,
        };
        if let ExprKind::Call { args, .. } | ExprKind::New { args, .. } = &mut e.kind {
            if let Some(i) = args.iter().position(is_args) {
                args.splice(i..=i, self.with.iter().cloned());
            }
        }
        if matches!(&e.kind, ExprKind::Ident(id) if id.name == self.args) {
            self.others = true;
        }
        visit::walk_expr(self, e);
    }
}

impl VisitMut for Expand {
    fn visit_class(&mut self, c: &mut ClassDecl) {
        if let Some((base, _)) = &mut c.extends {
            if let Some(i) = self.bases.iter().position(|b| b.name == base.name) {
                let mixed = self.bases.swap_remove(i);
                match self.call(&mixed.call) {
                    Some(class) => {
                        self.extends.insert(base.name.clone(), class.clone());
                        base.name = class;
                    }
                    None => self.unknown.push(mixed.call.span),
                }
            }
        }
        visit::walk_class(self, c);
    }

    fn visit_expr(&mut self, e: &mut Expr) {
        if let Some(class) = self.mixed(e) {
            *e = name_expr(&class, e.span);
            return;
        }
        if let ExprKind::Ident(id) = &e.kind {
            if let Some(name) = self.names.find(&self.ns, &id.name) {
                if self.mixins.contains_key(&name) {
                    self.used.insert(name);
                }
            }
        }
        visit::walk_expr(self, e);
    }
}
