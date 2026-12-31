//! Constants of functions that name members: they are the module's, so that
//! the members have names that are known.
//!
//! ```ts
//! function f() {
//!   const key = Symbol("key"); // `const key#shadowk1 = Symbol("key")` of
//!   class A { [key] = 1; }     // the module
//! }
//! ```

use std::collections::{HashMap, HashSet};

use oxc_allocator::{Allocator, CloneIn};
use oxc_ast::ast as o;
use oxc_ast_visit::{walk, walk_mut, Visit, VisitMut};
use oxc_semantic::{ScopeId, Scoping, SemanticBuilder};
use oxc_syntax::{scope::ScopeFlags, symbol::SymbolId};

use super::shadows::{Rename, Renames};
use crate::diagnostics::names::SHADOW;

pub(super) fn lift<'a>(allocator: &'a Allocator, program: &mut o::Program<'a>) {
    let mut keys = Keys::default();
    keys.visit_program(program);
    if keys.names.is_empty() || keys.constants.is_empty() {
        return;
    }
    let built = SemanticBuilder::new().build(program);
    let scoping = built.semantic.into_scoping();
    let mut uses = Uses {
        scoping: &scoping,
        keys: keys.names,
        symbols: Vec::new(),
        references: Vec::new(),
    };
    uses.visit_program(program);
    let lifted: HashSet<SymbolId> = (uses.symbols.iter().copied())
        .filter(|&s| {
            let declared = scoping.symbol_span(s).start;
            keys.constants.contains(&declared) && scoping.symbol_redeclarations(s).is_empty()
        })
        .collect();
    if lifted.is_empty() {
        return;
    }
    let mut lifted: Vec<SymbolId> = lifted.into_iter().collect();
    lifted.sort_by_key(|&s| scoping.symbol_span(s).start);
    let names: HashMap<SymbolId, String> = (lifted.iter().enumerate())
        .map(|(i, &s)| (s, format!("{}{SHADOW}k{}", scoping.symbol_name(s), i + 1)))
        .collect();
    let declared = names
        .iter()
        .map(|(&s, name)| (scoping.symbol_span(s).start, name.clone()));
    let places: HashSet<u32> = declared.clone().map(|(at, _)| at).collect();
    let references = uses.references.into_iter();
    let references = references.filter_map(|(at, s)| Some((at, names.get(&s)?.clone())));
    let renames: Renames = declared.chain(references).collect();
    let mut take = Take {
        allocator,
        places,
        taken: Vec::new(),
    };
    take.visit_program(program);
    for (i, s) in take.taken.into_iter().enumerate() {
        program.body.insert(i, s);
    }
    Rename {
        allocator,
        renames: &renames,
    }
    .visit_program(program);
}

/// The variables that name members in brackets, and the constants of
/// functions, by their places.
#[derive(Default)]
struct Keys {
    names: HashSet<u32>,
    constants: HashSet<u32>,
    depth: u32,
}

impl<'a> Visit<'a> for Keys {
    fn enter_scope(&mut self, _: ScopeFlags, _: &std::cell::Cell<Option<ScopeId>>) {
        self.depth += 1;
    }
    fn leave_scope(&mut self) {
        self.depth -= 1;
    }
    /// (The constants of a namespace are known as the module's are.)
    fn visit_ts_module_block(&mut self, it: &o::TSModuleBlock<'a>) {
        let around = std::mem::replace(&mut self.depth, 1);
        walk::walk_ts_module_block(self, it);
        self.depth = around;
    }
    fn visit_property_key(&mut self, it: &o::PropertyKey<'a>) {
        if let o::PropertyKey::Identifier(id) = it {
            self.names.insert(id.span.start);
        }
        walk::walk_property_key(self, it);
    }
    fn visit_variable_declaration(&mut self, it: &o::VariableDeclaration<'a>) {
        if self.depth > 1 && it.kind.is_const() {
            self.constants
                .extend(it.declarations.iter().filter_map(constant));
        }
        walk::walk_variable_declaration(self, it);
    }
}

/// Where the name of `name = "text"` or `Symbol(...)` is.
fn constant(d: &o::VariableDeclarator<'_>) -> Option<u32> {
    let text = |e: &o::Expression<'_>| {
        matches!(
            e.get_inner_expression(),
            o::Expression::StringLiteral(_) | o::Expression::NumericLiteral(_)
        )
    };
    let known = match d.init.as_ref()?.get_inner_expression() {
        o::Expression::CallExpression(c) => {
            let symbol = match &c.callee {
                o::Expression::Identifier(f) => f.name == "Symbol",
                o::Expression::StaticMemberExpression(m) => {
                    let of =
                        matches!(&m.object, o::Expression::Identifier(s) if s.name == "Symbol");
                    of && m.property.name == "for"
                }
                _ => false,
            };
            symbol
                && c.arguments
                    .iter()
                    .all(|a| a.as_expression().is_some_and(text))
        }
        value => text(value),
    };
    let id = d.id.get_binding_identifier()?;
    known.then_some(id.span.start)
}

struct Uses<'s> {
    scoping: &'s Scoping,
    keys: HashSet<u32>,
    /// The variables that name members.
    symbols: Vec<SymbolId>,
    references: Vec<(u32, SymbolId)>,
}

impl<'a> Visit<'a> for Uses<'_> {
    fn visit_identifier_reference(&mut self, it: &o::IdentifierReference<'a>) {
        let reference = it.reference_id.get();
        let symbol = reference.and_then(|r| self.scoping.get_reference(r).symbol_id());
        if let Some(symbol) = symbol {
            let at = it.span.start;
            self.references.push((at, symbol));
            if self.keys.contains(&at) {
                self.symbols.push(symbol);
            }
        }
    }
}

/// Takes the declarations of the constants at `places` out.
struct Take<'a> {
    allocator: &'a Allocator,
    places: HashSet<u32>,
    taken: Vec<o::Statement<'a>>,
}

impl<'a> VisitMut<'a> for Take<'a> {
    fn visit_statements(&mut self, it: &mut oxc_allocator::Vec<'a, o::Statement<'a>>) {
        let places = &self.places;
        let taken =
            |d: &o::VariableDeclarator<'a>| constant(d).is_some_and(|at| places.contains(&at));
        for s in it.iter_mut() {
            let o::Statement::VariableDeclaration(d) = s else {
                continue;
            };
            if d.declarations.iter().any(taken) {
                let mut lifted = d.clone_in(self.allocator);
                lifted.declarations.retain(taken);
                self.taken.push(o::Statement::VariableDeclaration(lifted));
                d.declarations.retain(|d| !taken(d));
            }
        }
        let is_left = |s: &o::Statement<'a>| match s {
            o::Statement::VariableDeclaration(d) => !d.declarations.is_empty(),
            _ => true,
        };
        it.retain(is_left);
        walk_mut::walk_statements(self, it);
    }
}
