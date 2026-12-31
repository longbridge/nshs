//! The constants of a module, known before it is checked: those that name
//! members (`[KEY]: 1`, see [`crate::types::symkeys`]) and initialize the
//! members of enums (`enum E { A = BASE + 1 }`, see [`crate::types::enums`]).

use crate::{
    diagnostics::{map::HashMap, names::number_text},
    hir::Const,
    syntax::ast,
    types::symkeys::{key_of, ns_of},
};

type Members = [(ast::Ident, Option<ast::Expr>)];

/// The constants of a module, and how its files import them.
pub(crate) struct Constants<'a> {
    variables: HashMap<&'a str, &'a ast::Expr>,
    enums: HashMap<&'a str, &'a Members>,
    /// (The importing file and the local name: the file, the name there.)
    imports: HashMap<(&'a str, &'a str), (&'a str, &'a str)>,
    exports: Vec<&'a ast::ExportDecl>,
}

/// What a name stands for.
enum Found<'a> {
    /// The constant of a full name, and its value.
    Variable(String, &'a ast::Expr),
    /// The member at an index of an enum of a full name.
    Member(String, &'a Members, usize),
}

/// (Through so many files or constants: a cycle.)
const MAX_DEPTH: usize = 16;

fn qualified(ns: &str, name: &str) -> String {
    if ns.is_empty() {
        name.to_string()
    } else {
        format!("{ns}.{name}")
    }
}

impl<'a> Constants<'a> {
    pub(crate) fn of(module: &'a ast::Module) -> Constants<'a> {
        let mut all = Constants {
            variables: HashMap::default(),
            enums: HashMap::default(),
            imports: HashMap::default(),
            exports: Vec::new(),
        };
        for item in &module.items {
            match item {
                ast::Item::Stmt(ast::Stmt {
                    kind:
                        ast::StmtKind::Let {
                            kind: ast::LetKind::Const,
                            name,
                            init: Some(init),
                            ..
                        },
                    ..
                }) => {
                    all.variables.insert(&name.name, init);
                }
                ast::Item::Enum(d) => {
                    all.enums.insert(&d.name.name, &d.members);
                }
                ast::Item::Import(d) => {
                    let Some(from) = &d.module_ns else { continue };
                    for n in &d.names {
                        let local = (d.ns.as_str(), n.local.name.as_str());
                        all.imports.insert(local, (from, &n.imported.name));
                    }
                }
                ast::Item::Export(d) => all.exports.push(d),
                _ => {}
            }
        }
        all
    }

    /// The property name that `name`, used in namespace `ns`, stands for.
    pub(crate) fn key(&self, ns: &str, name: &str) -> Option<String> {
        match self.find(ns, name, 0)? {
            Found::Variable(name, init) => key_of(&name, init),
            Found::Member(of, members, at) => match self.member(&of, members, at, 0)? {
                Const::Str(s) => Some(s.to_string()),
                Const::F64(n) => Some(number_text(n)),
                _ => None,
            },
        }
    }

    /// The value of the member at `at` of enum `of` (its full name).
    pub(crate) fn member(
        &self,
        of: &str,
        members: &Members,
        at: usize,
        depth: usize,
    ) -> Option<Const> {
        let Some(written) = members[..=at].iter().rposition(|m| m.1.is_some()) else {
            return Some(Const::F64(at as f64));
        };
        let init = members[written].1.as_ref()?;
        let value = self.value(ns_of(of), Some((of, members)), init, depth + 1)?;
        match value {
            Const::F64(n) => Some(Const::F64(n + (at - written) as f64)),
            text => (at == written).then_some(text),
        }
    }

    /// The value of expression `e`, used in namespace `ns` (among the members
    /// of enum `this`).
    fn value(
        &self,
        ns: &str,
        this: Option<(&str, &Members)>,
        e: &ast::Expr,
        depth: usize,
    ) -> Option<Const> {
        if depth > MAX_DEPTH {
            return None;
        }
        let of = |e: &ast::Expr| self.value(ns, this, e, depth);
        let num = |e: &ast::Expr| match of(e)? {
            Const::F64(n) => Some(n),
            _ => None,
        };
        let named = |name: &str| match self.find(ns, name, depth)? {
            Found::Variable(name, init) => self.value(ns_of(&name), None, init, depth + 1),
            Found::Member(of, members, at) => self.member(&of, members, at, depth + 1),
        };
        Some(match &e.kind {
            ast::ExprKind::Number { value, .. } => Const::F64(*value),
            ast::ExprKind::Str(s) => Const::Str(s.clone()),
            ast::ExprKind::ConstAssert(inner) => return of(inner),
            ast::ExprKind::Template { quasis, exprs } => {
                let mut text = String::new();
                for (i, quasi) in quasis.iter().enumerate() {
                    text.push_str(quasi);
                    if let Some(e) = exprs.get(i) {
                        text.push_str(&const_text(of(e)?)?);
                    }
                }
                Const::Str(text)
            }
            ast::ExprKind::Ident(id) => {
                let own = this.and_then(|(of, members)| {
                    let at = members.iter().position(|m| m.0.name == id.name)?;
                    Some(self.member(of, members, at, depth + 1))
                });
                match own {
                    Some(value) => return value,
                    None => return named(&id.name),
                }
            }
            ast::ExprKind::Member {
                object,
                property,
                optional: false,
            } => return named(&format!("{}.{}", dotted(object)?, property.name)),
            ast::ExprKind::Index {
                object,
                index,
                optional: false,
            } => match &index.kind {
                ast::ExprKind::Str(name) => return named(&format!("{}.{name}", dotted(object)?)),
                _ => return None,
            },
            ast::ExprKind::Unary { op, expr } => {
                let n = num(expr)?;
                Const::F64(match op {
                    ast::UnaryOp::Neg => -n,
                    ast::UnaryOp::Plus => n,
                    ast::UnaryOp::BitNot => !to_i32(n) as f64,
                    _ => return None,
                })
            }
            ast::ExprKind::Binary { op, lhs, rhs } => {
                let (a, b) = match (of(lhs)?, of(rhs)?) {
                    (Const::F64(a), Const::F64(b)) => (a, b),
                    (a, b) if *op == ast::BinaryOp::Add => {
                        return Some(Const::Str(const_text(a)? + &const_text(b)?));
                    }
                    _ => return None,
                };
                Const::F64(arithmetic(*op, a, b)?)
            }
            _ => return None,
        })
    }

    /// What `name`, used in namespace `ns`, stands for.
    fn find(&self, ns: &str, name: &str, depth: usize) -> Option<Found<'a>> {
        if depth > MAX_DEPTH {
            return None;
        }
        // (`Color.Red`: the enum may be imported.)
        let (first, rest) = match name.split_once('.') {
            Some((first, rest)) => (first, Some(rest)),
            None => (name, None),
        };
        let mut scope = ns;
        loop {
            if let Some(found) = self.declared(&qualified(scope, name)) {
                return Some(found);
            }
            if let Some(&(from, imported)) = self.imports.get(&(scope, first)) {
                let member = rest.map(|rest| format!("{imported}.{rest}"));
                return self.exported(from, member.as_deref().unwrap_or(imported), depth + 1);
            }
            if scope.is_empty() {
                return None;
            }
            scope = ns_of(scope);
        }
    }

    /// The same for what the file `ns` exports as `name`.
    fn exported(&self, ns: &str, name: &str, depth: usize) -> Option<Found<'a>> {
        if depth > MAX_DEPTH {
            return None;
        }
        for d in self.exports.iter().filter(|d| d.ns == ns) {
            let named = d.names.iter().find(|n| n.exported.name == name);
            let found = match (named, &d.module_ns) {
                (Some(n), Some(from)) => self.exported(from, &n.local.name, depth + 1),
                (Some(n), None) => self.find(ns, &n.local.name, depth + 1),
                (None, Some(from)) if d.all == Some(None) => self.exported(from, name, depth + 1),
                _ => None,
            };
            if found.is_some() {
                return found;
            }
        }
        self.declared(&qualified(ns, name))
    }

    /// The constant or enum member of full name `name`.
    fn declared(&self, name: &str) -> Option<Found<'a>> {
        if let Some(init) = self.variables.get(name) {
            return Some(Found::Variable(name.to_string(), init));
        }
        let (of, member) = name.rsplit_once('.')?;
        let members = self.enums.get(of)?;
        let at = members.iter().position(|m| m.0.name == member)?;
        Some(Found::Member(of.to_string(), members, at))
    }
}

/// `a.b.c` as the dotted name.
fn dotted(e: &ast::Expr) -> Option<String> {
    match &e.kind {
        ast::ExprKind::Ident(id) => Some(id.name.clone()),
        ast::ExprKind::Member {
            object,
            property,
            optional: false,
        } => Some(format!("{}.{}", dotted(object)?, property.name)),
        _ => None,
    }
}

fn const_text(c: Const) -> Option<String> {
    match c {
        Const::F64(n) => Some(number_text(n)),
        Const::Str(s) => Some(s),
        _ => None,
    }
}

/// ECMAScript `ToInt32`.
fn to_i32(x: f64) -> i32 {
    if !x.is_finite() {
        return 0;
    }
    x.trunc().rem_euclid(4294967296.0) as u32 as i32
}

fn arithmetic(op: ast::BinaryOp, a: f64, b: f64) -> Option<f64> {
    let shift = (to_i32(b) & 31) as u32;
    Some(match op {
        ast::BinaryOp::Add => a + b,
        ast::BinaryOp::Sub => a - b,
        ast::BinaryOp::Mul => a * b,
        ast::BinaryOp::Div => a / b,
        ast::BinaryOp::Rem => a % b,
        ast::BinaryOp::Exp => a.powf(b),
        ast::BinaryOp::Shl => to_i32(a).wrapping_shl(shift) as f64,
        ast::BinaryOp::Shr => (to_i32(a) >> shift) as f64,
        ast::BinaryOp::UShr => ((to_i32(a) as u32) >> shift) as f64,
        ast::BinaryOp::BitAnd => (to_i32(a) & to_i32(b)) as f64,
        ast::BinaryOp::BitOr => (to_i32(a) | to_i32(b)) as f64,
        ast::BinaryOp::BitXor => (to_i32(a) ^ to_i32(b)) as f64,
        _ => return None,
    })
}
