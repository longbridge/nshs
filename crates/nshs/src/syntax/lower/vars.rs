//! `var` variables used before their declaration, declared again at the top
//! level of a module, or declared in a loop and used by a function made
//! there: as in JavaScript, they are declared (`undefined`) where their
//! function starts, and their declarations assign them. (A loop's others are
//! as good as `let`: no one sees that each round has its own.)

use std::collections::{HashMap, HashSet};

use oxc_ast::ast as o;
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::SemanticBuilder;
use oxc_syntax::scope::ScopeFlags;

use super::Lowerer;
use crate::syntax::ast::{Expr, ExprKind, LetKind, Stmt, StmtKind, TypeExpr, DEFINITE_TYPE};

/// Which variables are declared where their function starts. Places are
/// start offsets.
#[derive(Default)]
pub(super) struct Vars {
    /// The names, by the place of the function's body (the program's:
    /// `None`), with the place of each one's first declaration.
    of: HashMap<Option<u32>, Vec<(String, oxc_span::Span)>>,
    /// The names in the declarations that assign.
    assigning: HashSet<u32>,
}

impl Vars {
    pub(super) fn of(program: &o::Program<'_>) -> Self {
        let mut found = Found::default();
        found.visit_program(program);
        if found.vars.is_empty() {
            return Self::default();
        }
        let scoping = SemanticBuilder::new()
            .build(program)
            .semantic
            .into_scoping();
        let mut names = Names::default();
        names.visit_program(program);
        let mut out = Self::default();
        for symbol in scoping.symbol_ids() {
            let places: Vec<oxc_span::Span> = std::iter::once(scoping.symbol_span(symbol))
                .chain(scoping.symbol_redeclarations(symbol).iter().map(|r| r.span))
                .collect();
            // (Not a parameter declared again, a loop's variable or one of a
            // pattern.)
            let bodies: Vec<_> = places
                .iter()
                .map(|p| found.vars.get(&p.start).map(|v| v.body))
                .collect();
            let Some(first) = places.iter().min_by_key(|p| p.start) else {
                continue;
            };
            let Some(&Some(body)) = bodies.first() else {
                continue;
            };
            if bodies.iter().any(|b| *b != Some(body)) {
                continue;
            }
            let looped = places.iter().any(|p| found.vars[&p.start].looped);
            let mut uses = scoping.get_resolved_references(symbol);
            let early = uses.any(|r| {
                !r.is_type()
                    && names
                        .at
                        .get(&r.node_id())
                        .is_some_and(|u| u.at < first.start || (looped && u.body != body))
            });
            if early || (body.is_none() && places.iter().any(|p| p != first)) {
                let name = scoping.symbol_name(symbol).to_owned();
                out.of.entry(body).or_default().push((name, *first));
                out.assigning.extend(places.iter().map(|p| p.start));
            }
        }
        out
    }

    /// Whether the declaration of the name at `start` assigns it.
    pub(super) fn assigns(&self, start: u32) -> bool {
        self.assigning.contains(&start)
    }
}

/// The names `var` declares, but those of patterns, of `for ... of` and
/// `for ... in`, and exported ones.
#[derive(Default)]
struct Found {
    vars: HashMap<u32, Var>,
    body: Option<u32>,
    /// Whether what is visited is in a loop of its function.
    looped: bool,
}

/// A name declared with `var`.
#[derive(Clone, Copy)]
struct Var {
    /// The body of its function.
    body: Option<u32>,
    looped: bool,
}

/// Visits what may run again, or is declared for what does.
macro_rules! visit_loops {
    ($($visit:ident: $walk:ident($node:ident),)*) => {
        $(fn $visit(&mut self, s: &o::$node<'a>) {
            let outer = std::mem::replace(&mut self.looped, true);
            walk::$walk(self, s);
            self.looped = outer;
        })*
    };
}

impl<'a> Visit<'a> for Found {
    fn visit_function(&mut self, f: &o::Function<'a>, flags: ScopeFlags) {
        let body = f.body.as_ref().map(|b| b.span.start);
        let outer = (self.body, self.looped);
        (self.body, self.looped) = (body, false);
        walk::walk_function(self, f, flags);
        (self.body, self.looped) = outer;
    }

    visit_loops! {
        visit_for_statement: walk_for_statement(ForStatement),
        visit_for_in_statement: walk_for_in_statement(ForInStatement),
        visit_for_of_statement: walk_for_of_statement(ForOfStatement),
        visit_while_statement: walk_while_statement(WhileStatement),
        visit_do_while_statement: walk_do_while_statement(DoWhileStatement),
    }

    fn visit_arrow_function_expression(&mut self, f: &o::ArrowFunctionExpression<'a>) {
        let o::ArrowFunctionBody::FunctionBody(b) = &f.body else {
            return walk::walk_arrow_function_expression(self, f);
        };
        let outer = (self.body, self.looped);
        (self.body, self.looped) = (Some(b.span.start), false);
        walk::walk_arrow_function_expression(self, f);
        (self.body, self.looped) = outer;
    }

    fn visit_variable_declaration(&mut self, d: &o::VariableDeclaration<'a>) {
        if d.kind == o::VariableDeclarationKind::Var && !d.declare {
            for v in &d.declarations {
                if let o::BindingPattern::BindingIdentifier(id) = &v.id {
                    let var = Var {
                        body: self.body,
                        looped: self.looped,
                    };
                    self.vars.insert(id.span.start, var);
                }
            }
        }
        walk::walk_variable_declaration(self, d);
    }

    fn visit_for_statement_left(&mut self, left: &o::ForStatementLeft<'a>) {
        if !matches!(left, o::ForStatementLeft::VariableDeclaration(_)) {
            walk::walk_for_statement_left(self, left);
        }
    }

    fn visit_export_declaration(&mut self, e: &o::ExportDeclaration<'a>) {
        walk::walk_export_declaration(self, e);
        if let o::Declaration::VariableDeclaration(d) = &e.declaration {
            for v in &d.declarations {
                if let o::BindingPattern::BindingIdentifier(id) = &v.id {
                    self.vars.remove(&id.span.start);
                }
            }
        }
    }

    fn visit_ts_module_block(&mut self, _: &o::TSModuleBlock<'a>) {}
}

/// Where each identifier is.
#[derive(Default)]
struct Names {
    at: HashMap<oxc_syntax::node::NodeId, Use>,
    /// The function visited: its body, or the place of one without
    /// (`() => x`).
    body: Option<u32>,
}

struct Use {
    at: u32,
    body: Option<u32>,
}

impl<'a> Visit<'a> for Names {
    fn visit_function(&mut self, f: &o::Function<'a>, flags: ScopeFlags) {
        let body = f.body.as_ref().map(|b| b.span.start);
        let outer = std::mem::replace(&mut self.body, body);
        walk::walk_function(self, f, flags);
        self.body = outer;
    }

    fn visit_arrow_function_expression(&mut self, f: &o::ArrowFunctionExpression<'a>) {
        let at = match &f.body {
            o::ArrowFunctionBody::FunctionBody(b) => b.span.start,
            _ => f.span.start,
        };
        let outer = self.body.replace(at);
        walk::walk_arrow_function_expression(self, f);
        self.body = outer;
    }

    fn visit_identifier_reference(&mut self, id: &o::IdentifierReference<'a>) {
        let name = Use {
            at: id.span.start,
            body: self.body,
        };
        self.at.insert(id.node_id(), name);
    }
}

impl Lowerer {
    /// The declarations at the start of the function whose body is at
    /// `body` (the program: `None`), of the statements `stmts`.
    pub(super) fn early_vars(
        &mut self,
        body: Option<u32>,
        stmts: &[o::Statement<'_>],
    ) -> Vec<Stmt> {
        let vars = self.vars.of.remove(&body).unwrap_or_default();
        let declare = |(name, at): (String, oxc_span::Span)| {
            // (The type written, but in a nested block.)
            let mut declared = stmts.iter().filter_map(|s| match s {
                o::Statement::VariableDeclaration(d) => Some(d.declarations.iter()),
                _ => None,
            });
            let ty = declared.find_map(|mut d| {
                d.find_map(|v| match &v.id {
                    o::BindingPattern::BindingIdentifier(id) if id.name.as_str() == name => {
                        v.type_annotation.as_ref()
                    }
                    _ => None,
                })
            });
            let span = self.span(at);
            let ty = ty.and_then(|t| self.type_expr(&t.type_annotation));
            let ty = ty.map(|t| TypeExpr::Generic {
                name: self.ident(DEFINITE_TYPE, at),
                args: vec![t],
                span,
            });
            let kind = StmtKind::Let {
                kind: LetKind::Var,
                name: self.ident(&name, at),
                ty,
                init: None,
            };
            Stmt { kind, span }
        };
        vars.into_iter().map(declare).collect()
    }

    /// `name = init;` of a declaration that assigns.
    pub(super) fn var_assigned(
        &mut self,
        id: &o::BindingIdentifier<'_>,
        init: Expr,
        span: oxc_span::Span,
    ) -> Stmt {
        let name = self.ident(id.name.as_str(), id.span);
        let target = Expr {
            span: name.span,
            kind: ExprKind::Ident(name),
        };
        let span = self.span(span);
        let kind = ExprKind::Assign {
            op: None,
            target: Box::new(target),
            value: Box::new(init),
        };
        Stmt {
            kind: StmtKind::Expr(Expr { kind, span }),
            span,
        }
    }
}
