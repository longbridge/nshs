//! Functions that give a class, called for the base of a class inside a
//! function: the class they give is written out there, with what they are
//! called with as constants (a call for the base of a module's class is
//! resolved by the driver, whose constants are the module's).
//!
//! ```ts
//! function f(k: number) {
//!   const Tagged = (tag: string) => class { tag = tag + k; };
//!   class C extends Tagged("a") {}
//!   // const tag#shadow1 = "a"; class #class#shadow1 { tag = tag#shadow1 + k; }
//!   // class C extends #class#shadow1 {}
//! }
//! ```

use std::collections::{HashMap, HashSet};

use oxc_allocator::{Allocator, CloneIn, TakeIn};
use oxc_ast::ast as o;
use oxc_ast_visit::{walk, walk_mut, Visit, VisitMut};
use oxc_parser::Parser;
use oxc_semantic::{ScopeId, Scoping, SemanticBuilder};
use oxc_span::{GetSpan, SourceType, Span};
use oxc_syntax::{
    scope::ScopeFlags,
    symbol::{SymbolFlags, SymbolId},
};

use super::shadows::{Rename, Renames};
use crate::diagnostics::names::SHADOW;

/// (Of functions that call each other for their bases.)
const MOST: u32 = 200;

/// Writes the classes out in `program`, whose text is `len` bytes long.
pub(super) fn expand<'a>(allocator: &'a Allocator, program: &mut o::Program<'a>, len: usize) {
    let mut called = CalledBases::default();
    called.visit_program(program);
    if !called.found {
        return;
    }
    let mut expanded = HashSet::new();
    for count in 1..MOST {
        // (Places after the text: see `SourceFile::line_col`.)
        let by = count.checked_mul(len as u32 + 1);
        let Some(by) = by.filter(|by| by.checked_add(len as u32 + 1).is_some()) else {
            break;
        };
        let scoping = scoping(program);
        let Some((mut written, function)) = write_next(allocator, program, &scoping, count, by)
        else {
            break;
        };
        expanded.insert(function);
        written.visit_program(program);
    }
    if !expanded.is_empty() {
        let scoping = scoping(program);
        let unused = scoping.symbol_ids().filter(|&s| {
            expanded.contains(&scoping.symbol_span(s).start)
                && scoping.symbol_scope_id(s) != scoping.root_scope_id()
                && scoping.get_resolved_reference_ids(s).is_empty()
        });
        let unused = unused.map(|s| scoping.symbol_span(s).start).collect();
        Remove(unused).visit_program(program);
    }
}

fn scoping(program: &o::Program<'_>) -> Scoping {
    let built = SemanticBuilder::new().build(program);
    built.semantic.into_scoping()
}

/// Whether a class inside a function or block has a call as its base.
#[derive(Default)]
struct CalledBases {
    depth: u32,
    found: bool,
}

impl<'a> Visit<'a> for CalledBases {
    fn enter_scope(&mut self, _: ScopeFlags, _: &std::cell::Cell<Option<ScopeId>>) {
        self.depth += 1;
    }
    fn leave_scope(&mut self) {
        self.depth -= 1;
    }
    fn visit_class(&mut self, it: &o::Class<'a>) {
        // (The program's scope is one.)
        self.found |= self.depth > 1 && base_call(it).is_some();
        walk::walk_class(self, it);
    }
}

fn base_call<'p, 'a>(
    class: &'p o::Class<'a>,
) -> Option<(&'p o::IdentifierReference<'a>, &'p o::CallExpression<'a>)> {
    let base = class.heritage.as_ref()?.expression.without_parentheses();
    let o::Expression::CallExpression(call) = base else {
        return None;
    };
    match &call.callee {
        o::Expression::Identifier(id) if !call.optional => Some((id, call)),
        _ => None,
    }
}

/// A function that gives a class.
struct Maker<'p, 'a> {
    /// Where its name is declared.
    name: u32,
    span: Span,
    scope: ScopeId,
    params: &'p o::FormalParameters<'a>,
    /// The declarations before what it returns.
    before: &'p [o::Statement<'a>],
    class: Given<'p, 'a>,
}

enum Given<'p, 'a> {
    /// A class expression.
    Class(&'p o::Class<'a>),
    /// A class it declares.
    Declared(&'p o::IdentifierReference<'a>),
}

impl<'p, 'a> Maker<'p, 'a> {
    fn new(
        name: u32,
        span: Span,
        scope: Option<ScopeId>,
        params: &'p o::FormalParameters<'a>,
        body: &'p [o::Statement<'a>],
    ) -> Option<Self> {
        let (last, before) = body.split_last()?;
        let o::Statement::ReturnStatement(r) = last else {
            return None;
        };
        let class = given(r.argument.as_ref()?)?;
        let declares = |s: &o::Statement<'_>| s.is_declaration();
        before.iter().all(declares).then_some(Self {
            name,
            span,
            scope: scope?,
            params,
            before,
            class,
        })
    }

    fn of_arrow(name: u32, f: &'p o::ArrowFunctionExpression<'a>) -> Option<Self> {
        if f.r#async {
            return None;
        }
        let scope = f.scope_id.get();
        match &f.body {
            o::ArrowFunctionBody::FunctionBody(body) => {
                Self::new(name, f.span, scope, &f.params, &body.statements)
            }
            value => Some(Self {
                name,
                span: f.span,
                scope: scope?,
                params: &f.params,
                before: &[],
                class: given(value.to_expression())?,
            }),
        }
    }

    fn of_function(name: u32, f: &'p o::Function<'a>) -> Option<Self> {
        let body = f.body.as_ref().filter(|_| !f.r#async && !f.generator)?;
        Self::new(name, f.span, f.scope_id.get(), &f.params, &body.statements)
    }

    /// Visits what is written out of it.
    fn visit(&self, visitor: &mut impl Visit<'a>) {
        self.before.iter().for_each(|s| visitor.visit_statement(s));
        match self.class {
            Given::Class(c) => visitor.visit_class(c),
            Given::Declared(name) => visitor.visit_identifier_reference(name),
        }
    }
}

fn given<'p, 'a>(value: &'p o::Expression<'a>) -> Option<Given<'p, 'a>> {
    match value.get_inner_expression() {
        o::Expression::ClassExpression(c) => Some(Given::Class(c)),
        o::Expression::Identifier(name) => Some(Given::Declared(name)),
        _ => None,
    }
}

/// A class whose base is a call.
struct Site<'p, 'a> {
    class: u32,
    scope: ScopeId,
    callee: SymbolId,
    call: &'p o::CallExpression<'a>,
}

/// The functions that give a class and the calls of them for bases.
struct Finder<'p, 'a, 's> {
    scoping: &'s Scoping,
    makers: HashMap<u32, Maker<'p, 'a>>,
    sites: Vec<Site<'p, 'a>>,
    /// Statements can be put before the one visited.
    in_statement: bool,
    _program: std::marker::PhantomData<&'p ()>,
}

impl<'p, 'a> Finder<'p, 'a, '_> {
    /// `node` for as long as the program is borrowed (the visitor's methods
    /// do not say so).
    fn kept<T>(node: &T) -> &'p T {
        // SAFETY: `write_next` visits a program it borrows for `'p`, whose
        // nodes stay in place.
        unsafe { &*std::ptr::from_ref(node) }
    }

    fn with(&mut self, in_statement: bool, visit: impl FnOnce(&mut Self)) {
        let outer = std::mem::replace(&mut self.in_statement, in_statement);
        visit(self);
        self.in_statement = outer;
    }
}

impl<'p, 'a> Visit<'a> for Finder<'p, 'a, '_> {
    fn visit_function(&mut self, it: &o::Function<'a>, flags: ScopeFlags) {
        if let Some(id) = &it.id {
            let at = id.span.start;
            let maker = Maker::of_function(at, Self::kept(it));
            self.makers.extend(maker.map(|m| (at, m)));
        }
        walk::walk_function(self, it, flags);
    }

    fn visit_variable_declarator(&mut self, it: &o::VariableDeclarator<'a>) {
        if let (Some(id), Some(init)) = (it.id.get_binding_identifier(), &it.init) {
            let at = id.span.start;
            let maker = match Self::kept(init).get_inner_expression() {
                o::Expression::ArrowFunctionExpression(f) => Maker::of_arrow(at, f),
                o::Expression::FunctionExpression(f) => Maker::of_function(at, f),
                _ => None,
            };
            self.makers.extend(maker.map(|m| (at, m)));
        }
        walk::walk_variable_declarator(self, it);
    }

    fn visit_class(&mut self, it: &o::Class<'a>) {
        if let (Some((callee, call)), true) = (base_call(Self::kept(it)), self.in_statement) {
            let reference = callee.reference_id.get();
            let callee = reference.and_then(|r| self.scoping.get_reference(r).symbol_id());
            let scope = it.scope_id.get();
            let scope = scope.and_then(|s| self.scoping.scope_parent_id(s));
            if let (Some(callee), Some(scope)) = (callee, scope) {
                self.sites.push(Site {
                    class: it.span.start,
                    scope,
                    callee,
                    call,
                });
            }
        }
        walk::walk_class(self, it);
    }

    fn visit_function_body(&mut self, it: &o::FunctionBody<'a>) {
        self.with(true, |this| walk::walk_function_body(this, it));
    }

    fn visit_arrow_function_expression(&mut self, it: &o::ArrowFunctionExpression<'a>) {
        self.visit_formal_parameters(&it.params);
        self.with(true, |this| match &it.body {
            o::ArrowFunctionBody::FunctionBody(b) => this.visit_function_body(b),
            value => this.visit_expression(value.to_expression()),
        });
    }

    fn visit_formal_parameters(&mut self, it: &o::FormalParameters<'a>) {
        self.with(false, |this| walk::walk_formal_parameters(this, it));
    }

    fn visit_property_definition(&mut self, it: &o::PropertyDefinition<'a>) {
        self.with(false, |this| walk::walk_property_definition(this, it));
    }
}

/// What the names in a function stand for.
struct Names<'s> {
    scoping: &'s Scoping,
    /// The references, and where they are.
    references: Vec<(u32, String, Option<SymbolId>)>,
    /// The names it declares.
    declared: Vec<(u32, String)>,
    /// The variables that are bases of classes, or given for them.
    bases: HashSet<SymbolId>,
}

impl<'s> Names<'s> {
    fn new(scoping: &'s Scoping) -> Self {
        Names {
            scoping,
            references: Vec::new(),
            declared: Vec::new(),
            bases: HashSet::new(),
        }
    }

    fn symbol(&self, id: &o::IdentifierReference<'_>) -> Option<SymbolId> {
        let reference = self.scoping.get_reference(id.reference_id.get()?);
        reference.symbol_id()
    }

    fn base(&mut self, e: &o::Expression<'_>) {
        match e.get_inner_expression() {
            o::Expression::Identifier(id) => self.bases.extend(self.symbol(id)),
            o::Expression::CallExpression(call) => {
                let given = call.arguments.iter().filter_map(|a| a.as_expression());
                given.for_each(|a| self.base(a));
            }
            _ => {}
        }
    }
}

impl<'a> Visit<'a> for Names<'_> {
    fn visit_identifier_reference(&mut self, it: &o::IdentifierReference<'a>) {
        let symbol = self.symbol(it);
        self.references
            .push((it.span.start, it.name.to_string(), symbol));
    }
    fn visit_binding_identifier(&mut self, it: &o::BindingIdentifier<'a>) {
        self.declared.push((it.span.start, it.name.to_string()));
    }
    fn visit_class(&mut self, it: &o::Class<'a>) {
        if let Some(h) = &it.heritage {
            self.base(&h.expression);
        }
        walk::walk_class(self, it);
    }
}

/// Writes out the next call; also where the name of its function is declared.
fn write_next<'a>(
    allocator: &'a Allocator,
    program: &o::Program<'a>,
    scoping: &Scoping,
    count: u32,
    by: u32,
) -> Option<(Write<'a>, u32)> {
    let mut found = Finder {
        scoping,
        makers: HashMap::new(),
        sites: Vec::new(),
        in_statement: true,
        _program: std::marker::PhantomData,
    };
    found.visit_program(program);
    let Finder { makers, sites, .. } = found;
    let maker_of = |s: SymbolId| makers.get(&scoping.symbol_span(s).start);
    // (Classes in a function that is called for a base: once written out.)
    let used: Vec<Span> = (sites.iter().filter_map(|s| maker_of(s.callee)))
        .map(|m| m.span)
        .collect();
    let root = scoping.root_scope_id();
    sites.iter().find_map(|site| {
        let at = site.class;
        if site.scope == root || used.iter().any(|m| m.start <= at && at < m.end) {
            return None;
        }
        let maker = maker_of(site.callee)?;
        let copy = Copy {
            allocator,
            scoping,
            count,
            by,
        };
        let (new, base) = copy.write(site, maker)?;
        let write = Write {
            allocator,
            class: at,
            base,
            new,
            pending: false,
        };
        Some((write, maker.name))
    })
}

struct Copy<'a, 's> {
    allocator: &'a Allocator,
    scoping: &'s Scoping,
    count: u32,
    /// How far its places are moved.
    by: u32,
}

impl<'a> Copy<'a, '_> {
    /// The statements that `maker` called as at `site` is, and the name of
    /// the class it gives.
    fn write(
        &self,
        site: &Site<'_, 'a>,
        maker: &Maker<'_, 'a>,
    ) -> Option<(Vec<o::Statement<'a>>, String)> {
        let scoping = self.scoping;
        let mut names = Names::new(scoping);
        maker.visit(&mut names);
        let in_maker = |s: SymbolId| {
            let scope = scoping.symbol_scope_id(s);
            scoping.scope_ancestors(scope).any(|s| s == maker.scope)
        };
        // Its names stand for the same where they are written.
        let same = |(_, name, symbol): &(u32, String, Option<SymbolId>)| match symbol {
            Some(s) if in_maker(*s) => !scoping.symbol_flags(*s).is_type_parameter(),
            _ => scoping.find_binding(site.scope, name.as_str().into()) == *symbol,
        };
        if !names.references.iter().all(same) || maker.params.rest.is_some() {
            return None;
        }
        let mut renames: HashMap<SymbolId, String> = HashMap::new();
        for s in scoping.iter_bindings_in(maker.scope) {
            renames.insert(s, self.renamed(scoping.symbol_name(s)));
        }
        let mut new = Vec::new();
        let mut of_values = false;
        let args = &site.call.arguments;
        if args.len() > maker.params.items.len() || args.iter().any(|a| !a.is_expression()) {
            return None;
        }
        for (i, param) in maker.params.items.iter().enumerate() {
            let id = param.pattern.get_binding_identifier()?;
            let symbol = id.symbol_id.get()?;
            let arg = args.get(i).and_then(|a| a.as_expression());
            if names.bases.contains(&symbol) {
                let arg = arg?.get_inner_expression();
                if let o::Expression::Identifier(class) = arg {
                    let class = class.name.to_string();
                    let hidden = |(at, n): &(u32, String)| {
                        *n == class
                            && !(renames.keys()).any(|&s| scoping.symbol_span(s).start == *at)
                    };
                    if names.declared.iter().any(hidden) {
                        return None;
                    }
                    renames.insert(symbol, class);
                } else {
                    let name = renames[&symbol].clone();
                    new.push(self.class_of(&name, arg));
                }
                continue;
            }
            of_values |= arg.is_some_and(|a| self.of_function(a));
            let mut types = Names::new(scoping);
            types.visit_formal_parameter(param);
            let of_types = types.references.iter().any(|(_, _, s)| {
                s.is_some_and(|s| in_maker(s) && scoping.symbol_flags(s).is_type_parameter())
            });
            let ty = param.type_annotation.as_ref().filter(|_| !of_types);
            let name = renames[&symbol].clone();
            let default = param.initializer.as_deref();
            let ty = ty.map(|t| self.moved(&**t, &types, &renames));
            let default = default.map(|d| self.moved(d, &types, &renames));
            let ty = match ty {
                Some(ty) if param.optional => Some(self.or_undefined(ty, param.span.end)?),
                ty => ty,
            };
            new.extend(self.constant(&name, param.span, ty, arg, default)?);
        }
        // (The driver's, otherwise.)
        let of_module = scoping.symbol_scope_id(site.callee) == scoping.root_scope_id();
        if of_module && !of_values {
            return None;
        }
        for s in maker.before {
            new.push(self.moved(s, &names, &renames));
        }
        let base = match maker.class {
            Given::Declared(name) => {
                let symbol = names.symbol(name)?;
                let is_class = scoping.symbol_flags(symbol).contains(SymbolFlags::Class);
                let is_const = scoping.symbol_flags(symbol).is_const_variable();
                renames
                    .get(&symbol)
                    .filter(|_| is_class || is_const)?
                    .clone()
            }
            Given::Class(c) => {
                let name = c.id.as_ref().map_or("#class", |id| id.name.as_str());
                let name = self.renamed(name);
                let mut class = self.moved(c, &names, &renames);
                self.name(&mut class, &name);
                new.push(self.declaration(class));
                name
            }
        };
        Some((new, base))
    }

    fn renamed(&self, name: &str) -> String {
        format!("{name}{SHADOW}m{}", self.count)
    }

    /// Whether `e` has variables of a function or block.
    fn of_function(&self, e: &o::Expression<'a>) -> bool {
        let mut names = Names::new(self.scoping);
        names.visit_expression(e);
        let root = self.scoping.root_scope_id();
        let mut symbols = names.references.iter().filter_map(|(_, _, s)| *s);
        symbols.any(|s| self.scoping.symbol_scope_id(s) != root)
    }

    /// A copy of `node`, with names `renames`.
    fn moved<T>(&self, node: &T, names: &Names<'_>, renames: &HashMap<SymbolId, String>) -> T
    where
        T: CloneIn<'a, Cloned = T> + Node<'a>,
    {
        let references = names.references.iter().filter_map(|(at, _, s)| {
            let name = renames.get(&(*s)?)?;
            Some((*at, name.clone()))
        });
        let declared = renames.iter().flat_map(|(&s, name)| {
            let again = self.scoping.symbol_redeclarations(s).iter().map(|r| r.span);
            let spans = std::iter::once(self.scoping.symbol_span(s)).chain(again);
            spans.map(|span| (span.start, name.clone()))
        });
        let renames: Renames = references.chain(declared).collect();
        let mut node = node.clone_in(self.allocator);
        node.visited(&mut Rename {
            allocator: self.allocator,
            renames: &renames,
        });
        node.visited(&mut Move(self.by));
        node
    }

    /// The statement `text`, as if written at `at`.
    fn parsed(&self, text: &'static str, at: u32) -> o::Statement<'a> {
        let parsed = Parser::new(self.allocator, text, SourceType::ts()).parse();
        let mut program = parsed.program;
        let mut statement = program.body.pop().expect("a statement");
        At(at + self.by).visit_statement(&mut statement);
        statement
    }

    /// `ty | undefined`
    fn or_undefined(
        &self,
        mut ty: o::TSTypeAnnotation<'a>,
        at: u32,
    ) -> Option<o::TSTypeAnnotation<'a>> {
        let o::Statement::TSTypeAliasDeclaration(alias) =
            self.parsed("type X = Y | undefined;", at)
        else {
            return None;
        };
        let mut union = alias.unbox().type_annotation;
        if let o::TSType::TSUnionType(u) = &mut union {
            std::mem::swap(&mut u.types[0], &mut ty.type_annotation);
        }
        ty.type_annotation = union;
        Some(ty)
    }

    /// `const name: ty = arg`, or `default` for `undefined`.
    fn constant(
        &self,
        name: &str,
        param: Span,
        ty: Option<o::TSTypeAnnotation<'a>>,
        arg: Option<&o::Expression<'a>>,
        default: Option<o::Expression<'a>>,
    ) -> Option<Vec<o::Statement<'a>>> {
        let arg = arg.map(|a| a.clone_in(self.allocator));
        let declare = |name: &str, at, ty: Option<o::TSTypeAnnotation<'a>>, value| {
            let mut s = self.parsed("const x = 0;", at);
            if let o::Statement::VariableDeclaration(d) = &mut s {
                let d = &mut d.declarations[0];
                if let o::BindingPattern::BindingIdentifier(id) = &mut d.id {
                    id.name = self.allocator.alloc_str(name).into();
                }
                d.type_annotation = ty.map(|t| oxc_allocator::Box::new_in(t, &self.allocator));
                d.init = Some(value);
            }
            s
        };
        match (arg, default) {
            (Some(arg), None) => Some(vec![declare(name, param.end, ty, arg)]),
            (None, Some(default)) => Some(vec![declare(name, param.end, ty, default)]),
            (None, None) => {
                let s = self.parsed("undefined;", param.end);
                let o::Statement::ExpressionStatement(s) = s else {
                    return None;
                };
                Some(vec![declare(name, param.end, ty, s.unbox().expression)])
            }
            (Some(arg), Some(default)) => {
                // (`arg === undefined ? default : arg`.)
                let s = self.parsed("x === undefined ? 0 : x;", param.end);
                let o::Statement::ExpressionStatement(s) = s else {
                    return None;
                };
                let given = format!("{name}#arg");
                let mut value = s.unbox().expression;
                if let o::Expression::ConditionalExpression(c) = &mut value {
                    let x = |e: &mut o::Expression<'a>| {
                        if let o::Expression::Identifier(id) = e {
                            id.name = self.allocator.alloc_str(&given).into();
                        }
                    };
                    if let o::Expression::BinaryExpression(b) = &mut c.test {
                        x(&mut b.left);
                    }
                    x(&mut c.alternate);
                    c.consequent = default;
                }
                Some(vec![
                    declare(&given, param.start, None, arg),
                    declare(name, param.end, ty, value),
                ])
            }
        }
    }

    /// `class name extends base {}`
    fn class_of(&self, name: &str, base: &o::Expression<'a>) -> o::Statement<'a> {
        let mut s = self.parsed("class X extends Y {}", base.span().start);
        if let o::Statement::ClassDeclaration(c) = &mut s {
            self.name(c, name);
            if let Some(h) = &mut c.heritage {
                h.expression = base.clone_in(self.allocator);
            }
        }
        s
    }

    fn name(&self, class: &mut o::Class<'a>, name: &str) {
        if class.id.is_none() {
            if let o::Statement::ClassDeclaration(mut c) = self.parsed("class X {}", 0) {
                class.id = c.id.take();
            }
        }
        if let Some(id) = &mut class.id {
            id.name = self.allocator.alloc_str(name).into();
            // (No two in one place: it is what they are known by.)
            id.span = Span::new(class.span.start, class.span.start);
        }
    }

    fn declaration(&self, mut class: o::Class<'a>) -> o::Statement<'a> {
        class.r#type = o::ClassType::ClassDeclaration;
        o::Statement::ClassDeclaration(oxc_allocator::Box::new_in(class, &self.allocator))
    }
}

/// What copies are made of.
trait Node<'a> {
    fn visited(&mut self, visitor: &mut impl VisitMut<'a>);
}

impl<'a> Node<'a> for o::Statement<'a> {
    fn visited(&mut self, visitor: &mut impl VisitMut<'a>) {
        visitor.visit_statement(self);
    }
}
impl<'a> Node<'a> for o::Expression<'a> {
    fn visited(&mut self, visitor: &mut impl VisitMut<'a>) {
        visitor.visit_expression(self);
    }
}
impl<'a> Node<'a> for o::Class<'a> {
    fn visited(&mut self, visitor: &mut impl VisitMut<'a>) {
        visitor.visit_class(self);
    }
}
impl<'a> Node<'a> for o::TSTypeAnnotation<'a> {
    fn visited(&mut self, visitor: &mut impl VisitMut<'a>) {
        visitor.visit_ts_type_annotation(self);
    }
}

/// Moves places by a number of bytes.
struct Move(u32);

impl<'a> VisitMut<'a> for Move {
    fn visit_span(&mut self, it: &mut Span) {
        *it = Span::new(it.start + self.0, it.end + self.0);
    }
}

/// Puts everything at a place.
struct At(u32);

impl<'a> VisitMut<'a> for At {
    fn visit_span(&mut self, it: &mut Span) {
        *it = Span::new(self.0, self.0);
    }
}

/// Puts `new` before the statement with class `class`, whose base is then
/// `base`.
struct Write<'a> {
    allocator: &'a Allocator,
    class: u32,
    base: String,
    new: Vec<o::Statement<'a>>,
    pending: bool,
}

impl<'a> VisitMut<'a> for Write<'a> {
    fn visit_class(&mut self, it: &mut o::Class<'a>) {
        let of_it = it.span.start == self.class && base_call(it).is_some();
        if !of_it || self.new.is_empty() {
            walk_mut::walk_class(self, it);
            return;
        }
        let Some(h) = &mut it.heritage else { return };
        h.type_arguments = None;
        let span = h.expression.span();
        let parsed = Parser::new(self.allocator, "x", SourceType::ts()).parse_expression();
        if let Ok(o::Expression::Identifier(mut id)) = parsed {
            id.name = self.allocator.alloc_str(&self.base).into();
            id.span = span;
            h.expression = o::Expression::Identifier(id);
        }
        self.pending = true;
    }

    fn visit_statements(&mut self, it: &mut oxc_allocator::Vec<'a, o::Statement<'a>>) {
        for i in 0..it.len() {
            self.visit_statement(&mut it[i]);
            if std::mem::take(&mut self.pending) {
                for (k, s) in self.new.drain(..).enumerate() {
                    it.insert(i + k, s);
                }
                return;
            }
        }
    }

    fn visit_arrow_function_expression(&mut self, it: &mut o::ArrowFunctionExpression<'a>) {
        walk_mut::walk_arrow_function_expression(self, it);
        if !self.pending || !it.body.is_expression() {
            return;
        }
        let text = "() => { return x; }";
        let parsed = Parser::new(self.allocator, text, SourceType::ts()).parse_expression();
        let Ok(o::Expression::ArrowFunctionExpression(f)) = parsed else {
            return;
        };
        let o::ArrowFunctionBody::FunctionBody(mut body) = f.unbox().body else {
            return;
        };
        let value = it.body.to_expression_mut().take_in(&self.allocator);
        body.span = value.span();
        if let Some(o::Statement::ReturnStatement(r)) = body.statements.last_mut() {
            r.span = value.span();
            r.argument = Some(value);
        }
        for (k, s) in self.new.drain(..).enumerate() {
            body.statements.insert(k, s);
        }
        it.body = o::ArrowFunctionBody::FunctionBody(body);
        self.pending = false;
    }
}

/// Removes the functions declared at the places: nothing calls them.
struct Remove(HashSet<u32>);

impl<'a> VisitMut<'a> for Remove {
    fn visit_statements(&mut self, it: &mut oxc_allocator::Vec<'a, o::Statement<'a>>) {
        it.retain(|s| {
            let name = match s {
                o::Statement::FunctionDeclaration(f) => f.id.as_ref(),
                o::Statement::VariableDeclaration(d) => match d.declarations.as_slice() {
                    [d] => d.id.get_binding_identifier(),
                    _ => None,
                },
                _ => None,
            };
            !name.is_some_and(|id| self.0.contains(&id.span.start))
        });
        walk_mut::walk_statements(self, it);
    }
}
