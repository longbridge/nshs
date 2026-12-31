//! The classes, interfaces, type aliases and enums declared inside functions
//! and blocks. They are lowered to module items, each in a namespace of its
//! own (`#local3.Name`), and the names that refer to them (as resolved by
//! the scopes of the source) are written with it, so several blocks may
//! declare the same name.
//!
//! What such a declaration uses of the code around it is found here too:
//! the type parameters of generic functions and classes, which become its
//! own ([`TypeParam::implicit`]), and the variables a class captures
//! ([`ClassDecl::captures`]).
//!
//! The static members of a class declared in a function are of one run of
//! it: they are those of an object, a variable next to the class that is
//! found here for what refers to them (see [`StaticObject`] and
//! `Lowerer::statics_object`).
//!
//! [`TypeParam::implicit`]: crate::syntax::ast::TypeParam::implicit
//! [`ClassDecl::captures`]: crate::syntax::ast::ClassDecl::captures

use std::collections::{HashMap, HashSet};

use oxc_allocator::Allocator;
use oxc_ast::ast as o;
use oxc_ast_visit::{walk, Visit, VisitMut};
use oxc_semantic::{Scoping, SemanticBuilder};
use oxc_span::GetSpan;
use oxc_syntax::{
    scope::ScopeFlags,
    symbol::{SymbolFlags, SymbolId},
};

use super::shadows;
use crate::{
    diagnostics::names::LOCAL_NS,
    syntax::ast::{GENERIC_VALUE, TYPEOF},
};

/// How the variables with the static members of classes start.
const STATICS: &str = "#statics";

/// Whether `name` is that of the variable with the static members of a class.
pub(super) fn is_statics(name: &str) -> bool {
    name.starts_with(STATICS)
}

/// The constant holding `this` that a generic arrow function captures.
pub(super) const OUTER_THIS: &str = "#outer this";

/// See the module documentation. Places are start offsets.
#[derive(Default)]
pub(super) struct Locals {
    /// The namespace (`#local3`) of the declaration a name at a place
    /// declares or refers to.
    names: HashMap<u32, String>,
    /// The type parameters around each declaration that it uses.
    type_params: HashMap<u32, Vec<String>>,
    /// What each class and generic function uses.
    classes: HashMap<u32, ClassUses>,
    /// Where generic functions that capture variables are named (they are
    /// methods of an object, see `Lowerer::local_generic_fn`).
    capturing: HashSet<u32>,
    /// The classes with static members of their own: the variable that has
    /// them.
    statics: HashMap<u32, String>,
    /// The variable of the class each one extends.
    static_bases: HashMap<u32, String>,
    /// Where such a class is named for one of them.
    static_objects: HashMap<u32, StaticObject>,
    /// See [`Locals::typeof_param`].
    typeof_params: HashMap<u32, String>,
    shadows: shadows::Renames,
}

/// What a name (`L` in `L.x`), `this` or `super` in a static member stands
/// for when it is of a local class.
#[derive(Clone)]
pub(super) enum StaticObject {
    /// The variable with the static members.
    Statics(String),
    /// The object with them, in one of them.
    This,
    /// The class of the object, in one of them ([`super::statics::CLASS`]).
    Class,
    /// `super` before one that is a method or an accessor of the class with
    /// this variable: called on the object with them.
    Super(String),
}

/// A static member of a class with a [`StaticObject`].
#[derive(Clone, Copy)]
struct Static {
    /// The class that declares it.
    owner: usize,
    /// A method or an accessor, not a field.
    is_method: bool,
}

/// What a local class uses of the functions and blocks around it.
#[derive(Default, Clone)]
pub(super) struct ClassUses {
    /// Their variables.
    pub captures: Vec<String>,
    /// Those of them that are assigned anywhere.
    pub reassigned: Vec<String>,
    /// Those of them it assigns.
    pub assigns: Vec<String>,
    /// Their other local declarations, as names that refer to them.
    pub decls: Vec<String>,
}

impl Locals {
    pub(super) fn of<'a>(allocator: &'a Allocator, program: &mut o::Program<'a>) -> Self {
        let len = program.source_text.len();
        super::localkeys::lift(allocator, program);
        super::localmixins::expand(allocator, program, len);
        let mut locals = Self::with_names(program);
        let renames = std::mem::take(&mut locals.shadows);
        if !renames.is_empty() {
            let renames = &renames;
            shadows::Rename { allocator, renames }.visit_program(program);
            locals = Self::with_names(program);
        }
        locals
    }

    fn with_names(program: &o::Program<'_>) -> Self {
        let mut decls = Decls::default();
        decls.visit_program(program);
        if decls.list.is_empty() {
            return Self::default();
        }
        let scoping = SemanticBuilder::new()
            .build(program)
            .semantic
            .into_scoping();
        let mut uses = Uses {
            locals: decls.symbols(&scoping),
            decls: decls.list,
            open: Vec::new(),
            type_params: Vec::new(),
            scoping: &scoping,
            names: HashMap::new(),
            of_this: 0,
            static_objects: HashMap::new(),
            classes: Vec::new(),
            static_of: None,
            static_method: None,
            called: None,
            typeof_params: HashMap::new(),
            captured: HashSet::new(),
            plain: decls.plain,
        };
        let mut bases = Bases {
            uses: &mut uses,
            depth: 0,
        };
        bases.visit_program(program);
        uses.visit_program(program);
        uses.add_objects();
        let Uses {
            decls,
            mut names,
            static_objects,
            typeof_params,
            captured,
            ..
        } = uses;
        let shadows = shadows::find(program, &scoping, captured);
        for (i, d) in decls.iter().enumerate() {
            if let Some((at, _)) = d.name {
                names.insert(at, i);
            }
        }
        let type_params = with_those_of_uses(&decls);
        let captures = captures(&decls);
        let mutated: HashSet<&str> = (scoping.symbol_ids())
            .filter(|&s| scoping.symbol_is_mutated(s))
            .map(|s| scoping.symbol_name(s))
            .collect();
        let reassigned =
            |name: &&String| mutated.contains(name.as_str()) || name.starts_with(STATICS);
        let is_object = |i: usize| decls[i].is_value || !captures[i].is_empty();
        let capturing = |i: &usize| decls[*i].is_function && is_object(*i);
        let capturing = names.iter().filter(|(_, i)| capturing(i));
        let statics = decls.iter().enumerate().filter(|(_, d)| d.has_statics());
        let static_base = |d: &Decl| {
            d.base
                .filter(|&b| d.has_statics() && decls[b].has_statics())
        };
        let static_bases = decls.iter().filter_map(|d| Some((d.key, static_base(d)?)));
        Self {
            static_bases: static_bases.map(|(k, b)| (k, statics_name(b))).collect(),
            statics: statics.map(|(i, d)| (d.key, statics_name(i))).collect(),
            static_objects,
            typeof_params,
            shadows,
            capturing: capturing.map(|(&at, _)| at).collect(),
            names: names
                .into_iter()
                .map(|(at, i)| (at, namespace(&decls, i)))
                .collect(),
            type_params: decls.iter().map(|d| d.key).zip(type_params).collect(),
            classes: decls
                .iter()
                .zip(&captures)
                .filter(|(d, _)| d.is_class || d.is_function)
                .map(|(d, captures)| {
                    let uses = ClassUses {
                        reassigned: sorted(captures.iter().filter(reassigned).cloned().collect()),
                        captures: sorted(captures.clone()),
                        assigns: sorted(d.assigns.clone()),
                        decls: sorted(d.uses.iter().map(|&u| reference(&decls, u)).collect()),
                    };
                    (d.key, uses)
                })
                .collect(),
        }
    }

    /// The namespace of the local declaration that the name at `start`
    /// declares or refers to.
    pub(super) fn namespace_at(&self, start: u32) -> Option<&str> {
        self.names.get(&start).map(String::as_str)
    }

    /// Whether the name at `start` is that of a generic function which
    /// captures variables or is a value.
    pub(super) fn is_capturing_fn(&self, start: u32) -> bool {
        self.capturing.contains(&start)
    }

    /// The variable with the static members of the class at `start`.
    pub(super) fn statics_of(&self, start: u32) -> Option<&str> {
        self.statics.get(&start).map(String::as_str)
    }

    /// That of the class it extends.
    pub(super) fn static_base_of(&self, start: u32) -> Option<&str> {
        self.static_bases.get(&start).map(String::as_str)
    }

    pub(super) fn static_object(&self, start: u32) -> Option<&StaticObject> {
        self.static_objects.get(&start)
    }

    /// The implicit type parameter that `typeof x` stands for in a local
    /// type or generic function, `x` (at `start`) a variable around it.
    pub(super) fn typeof_param(&self, start: u32) -> Option<&str> {
        self.typeof_params.get(&start).map(String::as_str)
    }

    pub(super) fn type_params_of(&self, start: u32) -> &[String] {
        self.type_params.get(&start).map_or(&[], Vec::as_slice)
    }

    /// What the class at `start` uses, or the generic function whose first
    /// type parameter is there.
    pub(super) fn class_uses(&self, start: u32) -> ClassUses {
        self.classes.get(&start).cloned().unwrap_or_default()
    }
}

/// The namespace of declaration `i`: that of the first of its name (the
/// declarations of an interface merge).
fn namespace(decls: &[Decl], i: usize) -> String {
    format!("{LOCAL_NS}{}", decls[i].same_as.unwrap_or(i) + 1)
}

/// The variable with the static members of class `i`.
fn statics_name(i: usize) -> String {
    format!("{STATICS}{}", i + 1)
}

/// Declaration `i` as the names that refer to it are written.
fn reference(decls: &[Decl], i: usize) -> String {
    let name = decls[i].name.as_ref().map_or("", |(_, n)| n);
    format!("{}.{name}", namespace(decls, i))
}

fn sorted(names: HashSet<String>) -> Vec<String> {
    let mut names: Vec<String> = names.into_iter().collect();
    names.sort();
    names
}

/// The type parameters each declaration uses, with those of the local
/// declarations it uses.
fn with_those_of_uses(decls: &[Decl]) -> Vec<Vec<String>> {
    let mut all: Vec<HashSet<String>> = decls.iter().map(|d| d.type_params.clone()).collect();
    let mut changed = true;
    while changed {
        changed = false;
        for (i, d) in decls.iter().enumerate() {
            for &u in &d.uses {
                let missing: Vec<String> = all[u].difference(&all[i]).cloned().collect();
                changed |= !missing.is_empty();
                all[i].extend(missing);
            }
        }
    }
    all.into_iter().map(sorted).collect()
}

/// The variables each declaration captures, with the generic functions it
/// uses which capture some or are values, and those of the classes it uses
/// (with static members, also of the one it extends).
fn captures(decls: &[Decl]) -> Vec<HashSet<String>> {
    let mut all: Vec<HashSet<String>> = decls.iter().map(|d| d.captures.clone()).collect();
    let mut changed = true;
    while changed {
        changed = false;
        for (i, d) in decls.iter().enumerate() {
            // (A static member makes instances: `new this()`.)
            if let Some(base) = d.base.filter(|_| d.has_statics()) {
                let missing: Vec<String> = all[base].difference(&all[i]).cloned().collect();
                changed |= !missing.is_empty();
                all[i].extend(missing);
            }
            for &u in d.uses.iter().filter(|&&u| u != i) {
                let Some((at, name)) = &decls[u].name else {
                    continue;
                };
                let outside = !(d.start..d.end).contains(at);
                let is_object = decls[u].is_value || !all[u].is_empty();
                if decls[u].is_function && is_object && outside {
                    changed |= all[i].insert(name.clone());
                }
                // (Its instances are made with them.)
                if decls[u].is_class && (d.is_class || d.is_function) && outside {
                    let missing: Vec<String> = all[u].difference(&all[i]).cloned().collect();
                    changed |= !missing.is_empty();
                    all[i].extend(missing);
                }
            }
        }
    }
    all
}

struct Decl {
    /// What it is found by: its place, or for a generic function the place of
    /// its first type parameter's name.
    key: u32,
    start: u32,
    end: u32,
    /// Its name and the place of that.
    name: Option<(u32, String)>,
    /// The first declaration with the same symbol.
    same_as: Option<usize>,
    is_class: bool,
    /// A generic function.
    is_function: bool,
    /// One used as a value, not only called: an object too, whose type has
    /// its type parameters.
    is_value: bool,
    type_params: HashSet<String>,
    captures: HashSet<String>,
    assigns: HashSet<String>,
    /// The other local declarations it uses.
    uses: HashSet<usize>,
    /// Its static members, for a class in a function or block, with those it
    /// inherits from a local class.
    statics: Option<HashMap<String, Static>>,
    /// The local class it extends.
    base: Option<usize>,
    /// Whether that, or the one it extends, extends a class of a module,
    /// whose static methods may use `this`.
    of_module: bool,
    /// Has an object for those static methods, of which the instances they
    /// make are.
    calls_with: bool,
}

impl Decl {
    fn has_statics(&self) -> bool {
        self.calls_with || self.statics.as_ref().is_some_and(|s| !s.is_empty())
    }
}

/// The static members that `c`, local declaration `owner`, declares (`#x` for
/// a private one, a name of its own for a static block); `None` when there is
/// one named by an expression, `static [Symbol.hasInstance]`.
fn statics_of(c: &o::Class<'_>, owner: usize) -> Option<HashMap<String, Static>> {
    let name = |key: &o::PropertyKey<'_>| match key {
        o::PropertyKey::PrivateIdentifier(p) => Some(format!("#{}", p.name)),
        o::PropertyKey::StaticIdentifier(p) => Some(p.name.to_string()),
        o::PropertyKey::StringLiteral(s) => s.value.as_str().map(str::to_string),
        _ => None,
    };
    let of = |el: &o::ClassElement<'_>| {
        let (name, is_method) = match el {
            o::ClassElement::PropertyDefinition(p) if p.r#static => (name(&p.key), false),
            o::ClassElement::MethodDefinition(m) if m.r#static => (name(&m.key), true),
            o::ClassElement::AccessorProperty(a) if a.r#static => (name(&a.key), true),
            o::ClassElement::StaticBlock(_) => (Some("static {}".into()), false),
            _ => return None,
        };
        Some(name.map(|n| (n, Static { owner, is_method })))
    };
    c.body.body.iter().filter_map(of).collect()
}

fn is_static(el: &o::ClassElement<'_>) -> bool {
    el.r#static() || matches!(el, o::ClassElement::StaticBlock(_))
}

/// Whether a static member of a class uses a variable of the code around it.
struct UsesAround<'s> {
    scoping: &'s Scoping,
    class: oxc_span::Span,
    found: bool,
}

impl<'a> Visit<'a> for UsesAround<'_> {
    fn visit_identifier_reference(&mut self, it: &o::IdentifierReference<'a>) {
        let id = it.reference_id.get();
        let Some(symbol) = id.and_then(|r| self.scoping.get_reference(r).symbol_id()) else {
            return;
        };
        let at = self.scoping.symbol_span(symbol).start;
        self.found |= self.scoping.symbol_scope_id(symbol) != self.scoping.root_scope_id()
            && !(self.class.start..self.class.end).contains(&at)
            && self.scoping.symbol_flags(symbol).is_value();
    }
}

/// Finds the static members of the classes in functions and blocks, and the
/// local classes they extend.
struct Bases<'u, 's> {
    uses: &'u mut Uses<'s>,
    /// The functions and blocks around the code visited.
    depth: usize,
}

impl<'a> Visit<'a> for Bases<'_, '_> {
    fn visit_function_body(&mut self, it: &o::FunctionBody<'a>) {
        self.depth += 1;
        walk::walk_function_body(self, it);
        self.depth -= 1;
    }

    fn visit_arrow_function_expression(&mut self, it: &o::ArrowFunctionExpression<'a>) {
        self.depth += 1;
        walk::walk_arrow_function_expression(self, it);
        self.depth -= 1;
    }

    fn visit_block_statement(&mut self, it: &o::BlockStatement<'a>) {
        self.depth += 1;
        walk::walk_block_statement(self, it);
        self.depth -= 1;
    }

    fn visit_switch_statement(&mut self, it: &o::SwitchStatement<'a>) {
        self.depth += 1;
        walk::walk_switch_statement(self, it);
        self.depth -= 1;
    }

    fn visit_class(&mut self, it: &o::Class<'a>) {
        walk::walk_class(self, it);
        let start = it.span.start;
        let Some(i) = self.uses.decls.iter().position(|d| d.start == start) else {
            return;
        };
        let base = it.heritage.as_ref().map(|h| &h.expression);
        let of_module = match base {
            Some(o::Expression::Identifier(id)) => self.uses.may_use_this(id),
            Some(o::Expression::StaticMemberExpression(_)) => true,
            _ => false,
        };
        self.uses.decls[i].of_module = of_module;
        // (Whether each run needs its own: not where the class extended is
        // of a module, whose static members are one set, unless those may
        // make instances.)
        let own = |uses: &Uses<'_>| {
            let mut around = UsesAround {
                scoping: uses.scoping,
                class: it.span,
                found: false,
            };
            for el in (it.body.body.iter()).filter(|el| of_module || is_static(el)) {
                around.visit_class_element(el);
            }
            around.found
        };
        let known = match base {
            None => true,
            Some(o::Expression::Identifier(id)) => {
                let scoping = self.uses.scoping;
                let id = id.reference_id.get();
                let symbol = id.and_then(|r| scoping.get_reference(r).symbol_id());
                let base = symbol.and_then(|s| self.uses.locals.get(&s).copied());
                self.uses.decls[i].base = base;
                // (Not a variable or a parameter, a class known later.)
                let classes = SymbolFlags::Class | SymbolFlags::Import;
                let is_class = |s| scoping.symbol_flags(s).intersects(classes);
                base.is_some() || symbol.is_none_or(is_class) && own(self.uses)
            }
            Some(o::Expression::StaticMemberExpression(_)) => own(self.uses),
            Some(_) => false,
        };
        if self.depth > 0 && known && !it.declare {
            let decls = &mut self.uses.decls;
            decls[i].statics = statics_of(it, i).map(|own| {
                let base = decls[i].base.and_then(|b| decls[b].statics.clone());
                let mut all = base.unwrap_or_default();
                all.remove("static {}");
                all.extend(own);
                all
            });
        }
    }
}

/// Collects the local declarations.
#[derive(Default)]
struct Decls {
    list: Vec<Decl>,
    /// How many functions and blocks are open.
    depth: usize,
    /// The constant that the generic function visited next is.
    binding: Option<(u32, String)>,
    /// See [`Uses::plain`].
    plain: HashSet<u32>,
}

fn named(id: &o::BindingIdentifier<'_>) -> (u32, String) {
    (id.span.start, id.name.to_string())
}

impl Decls {
    fn add(&mut self, span: oxc_span::Span, name: Option<&o::BindingIdentifier<'_>>, class: bool) {
        self.add_named(span, name.map(named), class);
    }

    fn add_named(&mut self, span: oxc_span::Span, name: Option<(u32, String)>, class: bool) {
        self.list.push(Decl {
            key: span.start,
            start: span.start,
            end: span.end,
            name,
            same_as: None,
            is_class: class,
            is_function: false,
            is_value: false,
            type_params: HashSet::new(),
            captures: HashSet::new(),
            assigns: HashSet::new(),
            uses: HashSet::new(),
            statics: None,
            base: None,
            of_module: false,
            calls_with: false,
        });
    }

    /// A generic function.
    fn add_function(
        &mut self,
        span: oxc_span::Span,
        name: Option<(u32, String)>,
        type_params: Option<&o::TSTypeParameterDeclaration<'_>>,
        is_value: bool,
    ) {
        if let Some(p) = type_params.and_then(|t| t.params.first()) {
            self.add_named(span, name, false);
            let decl = self.list.last_mut().expect("added");
            decl.key = p.name.span.start;
            decl.is_function = true;
            decl.is_value = is_value;
        }
    }

    fn nested(&mut self, f: impl FnOnce(&mut Self)) {
        self.depth += 1;
        f(self);
        self.depth -= 1;
    }

    /// The declarations by symbol (merged ones are linked to the first).
    fn symbols(&mut self, scoping: &Scoping) -> HashMap<SymbolId, usize> {
        let by_name: HashMap<u32, usize> = self
            .list
            .iter()
            .enumerate()
            .filter_map(|(i, d)| Some((d.name.as_ref()?.0, i)))
            .collect();
        let mut out = HashMap::new();
        for symbol in scoping.symbol_ids() {
            let spans = std::iter::once(scoping.symbol_span(symbol))
                .chain(scoping.symbol_redeclarations(symbol).iter().map(|r| r.span));
            for i in spans.filter_map(|s| by_name.get(&s.start).copied()) {
                let first = *out.entry(symbol).or_insert(i);
                if first != i {
                    self.list[i].same_as = Some(first);
                }
            }
        }
        out
    }
}

impl<'a> Visit<'a> for Decls {
    fn visit_function_body(&mut self, it: &o::FunctionBody<'a>) {
        self.nested(|this| walk::walk_function_body(this, it));
    }

    fn visit_function(&mut self, it: &o::Function<'a>, flags: ScopeFlags) {
        let declared =
            (it.id.as_ref()).filter(|_| it.r#type == o::FunctionType::FunctionDeclaration);
        let name = self.binding.take().or(declared.map(named));
        // (One that is a value is found by its place.)
        let is_value = name.is_none() && it.r#type == o::FunctionType::FunctionExpression;
        let name = name.or_else(|| {
            let anonymous = || (it.span.start, GENERIC_VALUE.to_string());
            is_value.then(|| it.id.as_ref().map_or_else(anonymous, named))
        });
        if self.depth > 0 || is_value {
            self.add_function(it.span, name, it.type_parameters.as_deref(), is_value);
        }
        walk::walk_function(self, it, flags);
    }

    fn visit_arrow_function_expression(&mut self, it: &o::ArrowFunctionExpression<'a>) {
        let name = self.binding.take();
        let is_value = name.is_none();
        let name = name.or_else(|| Some((it.span.start, GENERIC_VALUE.to_string())));
        if self.depth > 0 || is_value {
            self.add_function(it.span, name, it.type_parameters.as_deref(), is_value);
        }
        self.nested(|this| walk::walk_arrow_function_expression(this, it));
    }

    fn visit_block_statement(&mut self, it: &o::BlockStatement<'a>) {
        self.nested(|this| walk::walk_block_statement(this, it));
    }

    fn visit_switch_statement(&mut self, it: &o::SwitchStatement<'a>) {
        self.nested(|this| walk::walk_switch_statement(this, it));
    }

    fn visit_static_block(&mut self, it: &o::StaticBlock<'a>) {
        self.nested(|this| walk::walk_static_block(this, it));
    }

    /// `const C = class { ... }`: `C` is the class (see
    /// `Lowerer::class_binding`).
    fn visit_variable_declaration(&mut self, it: &o::VariableDeclaration<'a>) {
        match super::class::class_binding(it) {
            Some((name, c)) if self.depth > 0 => {
                self.add(c.span, Some(name), true);
                walk::walk_class(self, c);
            }
            _ => {
                if super::function::generic_fn_binding(it) {
                    let id = it.declarations[0].id.get_binding_identifier();
                    self.binding = id.map(named);
                }
                walk::walk_variable_declaration(self, it)
            }
        }
    }

    fn visit_class(&mut self, it: &o::Class<'a>) {
        if self.depth > 0 || it.r#type == o::ClassType::ClassExpression {
            self.add(it.span, it.id.as_ref(), true);
        } else if let (Some(name), None) = (&it.id, &it.heritage) {
            let has_this = |el: &o::ClassElement<'_>| {
                let method = matches!(
                    el,
                    o::ClassElement::MethodDefinition(_) | o::ClassElement::AccessorProperty(_)
                );
                el.r#static() && method
            };
            if !it.body.body.iter().any(has_this) {
                self.plain.insert(name.span.start);
            }
        }
        walk::walk_class(self, it);
    }

    fn visit_ts_interface_declaration(&mut self, it: &o::TSInterfaceDeclaration<'a>) {
        if self.depth > 0 {
            self.add(it.span, Some(&it.id), false);
        }
        walk::walk_ts_interface_declaration(self, it);
    }

    fn visit_ts_type_alias_declaration(&mut self, it: &o::TSTypeAliasDeclaration<'a>) {
        if self.depth > 0 {
            self.add(it.span, Some(&it.id), false);
        }
        walk::walk_ts_type_alias_declaration(self, it);
    }

    fn visit_ts_enum_declaration(&mut self, it: &o::TSEnumDeclaration<'a>) {
        if self.depth > 0 {
            self.add(it.span, Some(&it.id), false);
        }
        walk::walk_ts_enum_declaration(self, it);
    }
}

/// Finds what refers to the local declarations, and what they refer to.
struct Uses<'s> {
    locals: HashMap<SymbolId, usize>,
    decls: Vec<Decl>,
    /// The declarations being visited, outermost first.
    open: Vec<usize>,
    /// The type parameters of the functions and classes being visited: their
    /// names and places.
    type_params: Vec<(String, u32)>,
    scoping: &'s Scoping,
    names: HashMap<u32, usize>,
    /// How many of `open` are around the function `this` is of.
    of_this: usize,
    /// See [`Locals::static_objects`].
    static_objects: HashMap<u32, StaticObject>,
    /// The classes being visited: the local declarations they are.
    classes: Vec<Option<usize>>,
    /// The class `this` is, in its static members.
    static_of: Option<usize>,
    /// The class whose static method is visited next.
    static_method: Option<usize>,
    /// Where the name being called is.
    called: Option<u32>,
    /// See [`Locals::typeof_param`].
    typeof_params: HashMap<u32, String>,
    /// The variables that some of `decls` capture.
    captured: HashSet<SymbolId>,
    /// The places of the names of the module's classes without static
    /// methods.
    plain: HashSet<u32>,
}

impl Uses<'_> {
    /// Whether the class `id` may have a static method that uses `this`,
    /// which is not one of a local class.
    fn may_use_this(&self, id: &o::IdentifierReference<'_>) -> bool {
        let id = id.reference_id.get();
        let Some(symbol) = id.and_then(|r| self.scoping.get_reference(r).symbol_id()) else {
            return false;
        };
        match self.locals.get(&symbol) {
            Some(&base) => self.decls[base].of_module,
            None => {
                let classes = SymbolFlags::Class | SymbolFlags::Import;
                let at = self.scoping.symbol_span(symbol).start;
                self.scoping.symbol_flags(symbol).intersects(classes) && !self.plain.contains(&at)
            }
        }
    }

    /// Has the local classes which extend one of a module have an object for
    /// their static members when they capture variables: the static methods
    /// they inherit that use `this` find both there.
    fn add_objects(&mut self) {
        let captures = captures(&self.decls);
        for (i, captures) in captures.iter().enumerate() {
            let d = &mut self.decls[i];
            if d.of_module && d.statics.is_some() && !captures.is_empty() && !d.has_statics() {
                d.calls_with = true;
                d.captures.insert(statics_name(i));
            }
        }
    }

    /// Notes `object` in `object.name`, when it is a local class with a
    /// static member `name` (its own or of the local classes it extends).
    fn static_member(&mut self, object: &o::Expression<'_>, name: &str) {
        let own = match object {
            o::Expression::Identifier(id) => {
                let id = id.reference_id.get();
                let symbol = id.and_then(|r| self.scoping.get_reference(r).symbol_id());
                symbol.and_then(|s| self.locals.get(&s).copied())
            }
            o::Expression::ThisExpression(_) => self.static_of,
            o::Expression::Super(_) => self.static_of.and_then(|c| self.decls[c].base),
            _ => None,
        };
        let Some(class) = own else {
            return;
        };
        let statics = self.decls[class].statics.as_ref();
        let Some(&member) = statics.and_then(|s| s.get(name)) else {
            return;
        };
        // (A private one is only its class's: no other `this` has it.)
        let private = name.starts_with('#');
        let var = statics_name(if private { member.owner } else { class });
        let at = object.span().start;
        let object = match object {
            o::Expression::ThisExpression(_) if !private => StaticObject::This,
            o::Expression::Super(_) if member.is_method => {
                StaticObject::Super(statics_name(member.owner))
            }
            _ => StaticObject::Statics(var.clone()),
        };
        let is_variable = matches!(object, StaticObject::Statics(_));
        self.static_objects.insert(at, object);
        if !is_variable {
            return;
        }
        let declared = self.decls[class].start;
        for &i in &self.open {
            let d = &mut self.decls[i];
            let inside = d.start < declared && declared < d.end;
            if !inside && (d.is_class || d.is_function) {
                d.captures.insert(var.clone());
                let around = self.type_params.iter();
                let around = around.filter(|(_, at)| !(d.start..d.end).contains(at));
                d.type_params.extend(around.map(|(n, _)| n.clone()));
            }
        }
    }

    /// Runs `f` where `this` is the class whose static member is visited, or
    /// something else.
    fn with_static(&mut self, of: Option<usize>, f: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.static_of, of);
        f(self);
        self.static_of = outer;
    }

    /// The class being visited, when it has an object for its static
    /// members.
    fn static_class(&self, is_static: bool) -> Option<usize> {
        let class = self.classes.last().copied().flatten();
        class.filter(|&c| is_static && self.decls[c].has_statics())
    }

    /// Runs `f` inside the declaration at `start`, if it is a local one.
    fn inside(&mut self, start: u32, f: impl FnOnce(&mut Self)) {
        let decl = self.decls.iter().position(|d| d.start == start);
        self.open.extend(decl);
        f(self);
        if decl.is_some() {
            self.open.pop();
        }
    }

    /// [`Self::inside`] a function or class with its own `this`.
    fn with_this(&mut self, start: u32, f: impl FnOnce(&mut Self)) {
        self.inside(start, |this| {
            let outer = std::mem::replace(&mut this.of_this, this.open.len());
            f(this);
            this.of_this = outer;
        });
    }

    /// Runs `f` where `params` are in scope.
    fn with_type_params(
        &mut self,
        params: Option<&o::TSTypeParameterDeclaration<'_>>,
        f: impl FnOnce(&mut Self),
    ) {
        let outer = self.type_params.len();
        for p in params.into_iter().flat_map(|p| &p.params) {
            self.type_params
                .push((p.name.name.to_string(), p.name.span.start));
        }
        f(self);
        self.type_params.truncate(outer);
    }

    /// `typeof id` of a variable around the local types and generic
    /// functions it is in: a type parameter of theirs.
    fn typeof_variable(&mut self, id: &o::IdentifierReference<'_>) -> bool {
        let reference = id.reference_id.get();
        let symbol = reference.and_then(|r| self.scoping.get_reference(r).symbol_id());
        let Some(symbol) = symbol.filter(|s| !self.locals.contains_key(s)) else {
            return false;
        };
        let is_variable = SymbolFlags::Variable;
        if self.of_module(symbol) || !self.scoping.symbol_flags(symbol).intersects(is_variable) {
            return false;
        }
        let declared = self.scoping.symbol_span(symbol).start;
        let param = format!("{TYPEOF}{}#{declared}", id.name);
        let mut found = false;
        for &i in &self.open {
            let d = &mut self.decls[i];
            if !(d.start..d.end).contains(&declared) {
                d.type_params.insert(param.clone());
                found = true;
            }
        }
        if found {
            self.typeof_params.insert(id.span.start, param);
        }
        found
    }

    fn of_module(&self, symbol: SymbolId) -> bool {
        let scope = self.scoping.symbol_scope_id(symbol);
        scope == self.scoping.root_scope_id()
            || self.scoping.scope_flags(scope).is_ts_module_block()
    }

    fn uses(&mut self, name: &str, symbol: SymbolId, assigned: bool) {
        let flags = self.scoping.symbol_flags(symbol);
        let declared = self.scoping.symbol_span(symbol).start;
        let local = self.locals.get(&symbol).copied();
        let of_module = self.of_module(symbol);
        for &i in &self.open {
            let d = &mut self.decls[i];
            if (d.start..d.end).contains(&declared) {
                continue;
            }
            if let Some(l) = local {
                d.uses.insert(l);
            } else if flags.contains(SymbolFlags::TypeParameter) {
                d.type_params.insert(name.to_string());
            } else if (d.is_class || d.is_function)
                && flags.intersects(SymbolFlags::Value)
                && !of_module
            {
                d.captures.insert(name.to_string());
                self.captured.insert(symbol);
                // (Its type may be any of the type parameters around it.)
                let around = self.type_params.iter();
                let around = around.filter(|(_, at)| !(d.start..d.end).contains(at));
                d.type_params.extend(around.map(|(n, _)| n.clone()));
                if assigned {
                    d.assigns.insert(name.to_string());
                }
            }
        }
    }
}

impl<'a> Visit<'a> for Uses<'_> {
    fn visit_identifier_reference(&mut self, it: &o::IdentifierReference<'a>) {
        let Some(reference) = it.reference_id.get() else {
            return;
        };
        let reference = self.scoping.get_reference(reference);
        let Some(symbol) = reference.symbol_id() else {
            return;
        };
        if let Some(&i) = self.locals.get(&symbol) {
            self.names.insert(it.span.start, i);
            self.decls[i].is_value |= self.called != Some(it.span.start);
        }
        self.uses(it.name.as_str(), symbol, reference.is_write());
    }

    fn visit_ts_type_query(&mut self, it: &o::TSTypeQuery<'a>) {
        let mut name = it.expr_name.as_ts_type_name();
        while let Some(o::TSTypeName::QualifiedName(q)) = name {
            name = Some(&q.left);
        }
        if let Some(o::TSTypeName::IdentifierReference(id)) = name {
            if self.typeof_variable(id) {
                return;
            }
        }
        walk::walk_ts_type_query(self, it);
    }

    fn visit_call_expression(&mut self, it: &o::CallExpression<'a>) {
        self.called = Some(it.callee.span().start);
        walk::walk_call_expression(self, it);
    }

    fn visit_static_member_expression(&mut self, it: &o::StaticMemberExpression<'a>) {
        self.static_member(&it.object, it.property.name.as_str());
        walk::walk_static_member_expression(self, it);
    }

    fn visit_private_field_expression(&mut self, it: &o::PrivateFieldExpression<'a>) {
        self.static_member(&it.object, &format!("#{}", it.field.name));
        walk::walk_private_field_expression(self, it);
    }

    fn visit_property_definition(&mut self, it: &o::PropertyDefinition<'a>) {
        let of = self.static_class(it.r#static);
        self.with_static(of, |this| walk::walk_property_definition(this, it));
    }

    fn visit_accessor_property(&mut self, it: &o::AccessorProperty<'a>) {
        let of = self.static_class(it.r#static);
        self.with_static(of, |this| walk::walk_accessor_property(this, it));
    }

    fn visit_static_block(&mut self, it: &o::StaticBlock<'a>) {
        let of = self.static_class(true);
        self.with_static(of, |this| walk::walk_static_block(this, it));
    }

    fn visit_method_definition(&mut self, it: &o::MethodDefinition<'a>) {
        self.static_method = self.static_class(it.r#static);
        walk::walk_method_definition(self, it);
    }

    fn visit_this_expression(&mut self, it: &o::ThisExpression) {
        if self.static_of.is_some() {
            let of_class = self.static_objects.entry(it.span.start);
            of_class.or_insert(StaticObject::Class);
        }
        for &i in &self.open[self.of_this..] {
            if self.decls[i].is_function {
                self.decls[i].captures.insert(OUTER_THIS.to_string());
            }
        }
    }

    fn visit_function(&mut self, it: &o::Function<'a>, flags: ScopeFlags) {
        let of = self.static_method.take();
        self.with_this(it.span.start, |this| {
            this.with_type_params(it.type_parameters.as_deref(), |this| {
                this.with_static(of, |this| walk::walk_function(this, it, flags))
            })
        });
    }

    fn visit_arrow_function_expression(&mut self, it: &o::ArrowFunctionExpression<'a>) {
        self.inside(it.span.start, |this| {
            this.with_type_params(it.type_parameters.as_deref(), |this| {
                walk::walk_arrow_function_expression(this, it)
            })
        });
    }

    fn visit_class(&mut self, it: &o::Class<'a>) {
        let class = self.decls.iter().position(|d| d.start == it.span.start);
        self.classes.push(class);
        self.with_this(it.span.start, |this| {
            this.with_type_params(it.type_parameters.as_deref(), |this| {
                this.with_static(None, |this| walk::walk_class(this, it))
            })
        });
        self.classes.pop();
        // (Its value and its instances have them too.)
        if let Some(c) = class.filter(|&c| self.decls[c].has_statics()) {
            let var = statics_name(c);
            self.decls[c].captures.insert(var);
        }
    }

    fn visit_ts_interface_declaration(&mut self, it: &o::TSInterfaceDeclaration<'a>) {
        self.inside(it.span.start, |this| {
            walk::walk_ts_interface_declaration(this, it)
        });
    }

    fn visit_ts_type_alias_declaration(&mut self, it: &o::TSTypeAliasDeclaration<'a>) {
        self.inside(it.span.start, |this| {
            walk::walk_ts_type_alias_declaration(this, it)
        });
    }

    fn visit_ts_enum_declaration(&mut self, it: &o::TSEnumDeclaration<'a>) {
        self.inside(it.span.start, |this| {
            walk::walk_ts_enum_declaration(this, it)
        });
    }
}
