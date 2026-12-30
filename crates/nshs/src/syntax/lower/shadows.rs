//! Gives variables another name when they hide one that a local class or
//! generic function captures: `new B()` reads what `B` captures by name,
//! wherever it is.
//!
//! ```ts
//! function f(n: number) {
//!   class B { v = n; }
//!   function g(n: number) { return new B().v; } // `n` of `g`: `n#shadow1`
//! }
//! ```

use std::collections::HashMap;

use oxc_allocator::Allocator;
use oxc_ast::ast as o;
use oxc_ast_visit::{Visit, VisitMut};
use oxc_semantic::Scoping;
use oxc_syntax::symbol::{SymbolFlags, SymbolId};

use crate::diagnostics::names::SHADOW;

/// The new names, by the places of what is named.
pub(super) type Renames = HashMap<u32, String>;

/// The variables of `program` that hide one of `captured`.
pub(super) fn find(
    program: &o::Program<'_>,
    scoping: &Scoping,
    captured: impl IntoIterator<Item = SymbolId>,
) -> Renames {
    let mut captured_by_name: HashMap<&str, Vec<SymbolId>> = HashMap::new();
    for symbol in captured {
        let name = scoping.symbol_name(symbol);
        captured_by_name.entry(name).or_default().push(symbol);
    }
    let mut found = Finder {
        scoping,
        names: HashMap::new(),
        places: HashMap::new(),
    };
    if captured_by_name.is_empty() {
        return found.places;
    }
    for symbol in scoping.symbol_ids() {
        let name = scoping.symbol_name(symbol);
        let Some(captured) = captured_by_name.get(name) else {
            continue;
        };
        let scope = scoping.symbol_scope_id(symbol);
        let hides = |&of: &SymbolId| {
            let around = scoping.symbol_scope_id(of);
            around != scope && scoping.scope_ancestors(scope).any(|s| s == around)
        };
        let is_variable =
            SymbolFlags::Variable | SymbolFlags::Function | SymbolFlags::CatchVariable;
        if scoping.symbol_flags(symbol).intersects(is_variable) && captured.iter().any(hides) {
            let count = found.names.len() + 1;
            let name = format!("{name}{SHADOW}{count}");
            let declared = std::iter::once(scoping.symbol_span(symbol))
                .chain(scoping.symbol_redeclarations(symbol).iter().map(|r| r.span));
            let declared = declared.map(|span| (span.start, name.clone()));
            found.places.extend(declared);
            found.names.insert(symbol, name);
        }
    }
    if !found.names.is_empty() {
        found.visit_program(program);
    }
    found.places
}

struct Finder<'s> {
    scoping: &'s Scoping,
    names: HashMap<SymbolId, String>,
    places: Renames,
}

impl<'a> Visit<'a> for Finder<'_> {
    fn visit_identifier_reference(&mut self, it: &o::IdentifierReference<'a>) {
        let reference = it.reference_id.get();
        let symbol = reference.and_then(|r| self.scoping.get_reference(r).symbol_id());
        if let Some(name) = symbol.and_then(|s| self.names.get(&s)) {
            self.places.insert(it.span.start, name.clone());
        }
    }
}

pub(super) struct Rename<'a, 'r> {
    pub allocator: &'a Allocator,
    pub renames: &'r Renames,
}

impl<'a> VisitMut<'a> for Rename<'a, '_> {
    fn visit_identifier_reference(&mut self, it: &mut o::IdentifierReference<'a>) {
        if let Some(name) = self.renames.get(&it.span.start) {
            it.name = self.allocator.alloc_str(name).into();
        }
    }

    fn visit_binding_identifier(&mut self, it: &mut o::BindingIdentifier<'a>) {
        if let Some(name) = self.renames.get(&it.span.start) {
            it.name = self.allocator.alloc_str(name).into();
        }
    }
}
