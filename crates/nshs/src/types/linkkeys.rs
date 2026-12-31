//! Keys by which a program compiled again with more modules knows the
//! classes, functions and variables of one that runs: they are the same
//! when the same code was compiled to them, whatever their numbers. The
//! values of the running program then go on in the new one (see
//! `interp`'s `Machine::replace`).

use crate::{
    diagnostics::{
        map::{HashMap, HashSet},
        FileId, Span,
    },
    hir::{self as hir, fnv1a, ExprKind, FuncId, GlobalId, Place, Ty, TyKind},
    syntax::ast,
    types::{hir_build::mk, hirwalk, Checker, FuncSource, GlobalInfo},
};

/// What a compilation that gives keys is told.
#[derive(Debug, Clone, Default)]
pub struct LinkInput {
    /// The keys of the program's files.
    pub files: HashMap<FileId, u64>,
    /// The order of the fields of the running program's object literal
    /// classes, by the key of their type.
    pub shapes: HashMap<u64, Vec<String>>,
}

const SEED: u64 = 0xcbf2_9ce4_8422_2325;

/// A hash being made of parts.
#[derive(Clone, Copy)]
struct Key(u64);

impl Key {
    fn new(kind: &str) -> Self {
        Self(fnv1a(kind, SEED))
    }

    fn str(self, s: &str) -> Self {
        Self(fnv1a(s, self.0)).num(s.len() as u64)
    }

    fn num(mut self, n: u64) -> Self {
        for b in n.to_le_bytes() {
            self.0 = (self.0 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
        self
    }

    fn all(self, parts: impl IntoIterator<Item = u64>) -> Self {
        let mut n = 0;
        let mut key = self;
        for p in parts {
            key = key.num(p);
            n += 1;
        }
        key.num(n)
    }
}

/// `name` without the numbers of the scopes and classes made for local
/// declarations, which count those of the whole module: their place tells
/// them apart.
fn unnumbered(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut rest = name;
    while let Some(at) = rest.find('#') {
        let word = rest[at + 1..].find(|c: char| !c.is_ascii_alphabetic());
        let end = word.map_or(rest.len(), |w| at + 1 + w);
        out.push_str(&rest[..end]);
        let numbered = &rest[at..end] != "#m";
        rest = &rest[end..];
        if numbered {
            rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        }
    }
    out.push_str(rest);
    out
}

/// The keys of a program's types, functions and classes.
struct Keys<'k, 'a> {
    c: &'k Checker<'a>,
    link: &'k LinkInput,
    types: HashMap<Ty, u64>,
    classes: HashMap<Ty, usize>,
    ifaces: HashMap<Ty, usize>,
    /// The types of the object literal classes, by class.
    shapes: HashMap<usize, Ty>,
    /// By class held as a value: whose value it is.
    values: HashMap<usize, usize>,
}

impl<'k, 'a> Keys<'k, 'a> {
    fn new(c: &'k Checker<'a>, link: &'k LinkInput) -> Self {
        Self {
            c,
            link,
            types: HashMap::default(),
            classes: (c.classes.iter().enumerate())
                .map(|(i, k)| (k.ty, i))
                .collect(),
            ifaces: (c.ifaces.iter().enumerate())
                .map(|(i, k)| (k.ty, i))
                .collect(),
            shapes: c.shape_classes.iter().map(|(&t, &i)| (i, t)).collect(),
            values: c.class_values.iter().map(|(&c, &(v, _))| (v, c)).collect(),
        }
    }

    fn span(&self, s: Span) -> u64 {
        let file = self.link.files.get(&s.file).copied().unwrap_or(0);
        Key(file).num(s.start.into()).num(s.end.into()).0
    }

    fn list(&mut self, tys: impl IntoIterator<Item = Ty>) -> Vec<u64> {
        tys.into_iter().map(|t| self.ty(t)).collect()
    }

    fn ty(&mut self, t: Ty) -> u64 {
        if let Some(&k) = self.types.get(&t) {
            return k;
        }
        // (A class of an object literal shape has the key of the shape; no
        // type is part of itself but by such a class.)
        self.types.insert(t, 0);
        let key = match t.kind() {
            TyKind::Array(e) => Key::new("array").num(self.ty(*e)),
            TyKind::ReadonlyArray(e) => Key::new("readonly").num(self.ty(*e)),
            TyKind::MatchArray(exec) => Key::new("match").num((*exec).into()),
            TyKind::MatchGroups => Key::new("groups"),
            TyKind::MatchIndices(e) => Key::new("indices").num(self.ty(*e)),
            TyKind::TemplateStrings => Key::new("template"),
            TyKind::Dict(e) => Key::new("dict").num(self.ty(*e)),
            TyKind::Class(_) => match self.classes.get(&t).copied() {
                Some(c) => Key(self.class(c)),
                None => Key::new("class").str(&unnumbered(&t.to_string())),
            },
            TyKind::Interface(_) => match self.ifaces.get(&t).copied() {
                Some(i) => {
                    let info = &self.c.ifaces[i];
                    let args = self.list(info.type_args.iter().map(|a| a.1));
                    Key::new("iface").str(&unnumbered(&info.name)).all(args)
                }
                None => Key::new("iface").str(&unnumbered(&t.to_string())),
            },
            TyKind::Object(fields, kind) => {
                let mut key = Key::new("object").num(kind.code());
                for (name, ty) in fields {
                    key = key.str(name).num(self.ty(*ty));
                }
                key
            }
            TyKind::Func(params, ret, rest) => {
                let params = self.list(params.iter().copied());
                Key::new("func")
                    .all(params)
                    .num(self.ty(*ret))
                    .num((*rest).into())
            }
            TyKind::Ext(base, fields) => {
                let mut key = Key::new("ext").num(self.ty(*base));
                for (name, ty) in fields {
                    key = key.str(name).num(self.ty(*ty));
                }
                key
            }
            TyKind::Literal(base, lits) => Key(self.ty(*base)).all(
                lits.iter()
                    .map(|l| Key::new("lit").str(&format!("{l:?}")).0),
            ),
            TyKind::Union(members) => {
                // (They are in the order of their numbers.)
                let mut members = self.list(members.iter().copied());
                members.sort_unstable();
                Key::new("union").all(members)
            }
            simple => Key::new("type").str(&format!("{simple:?}")),
        };
        self.types.insert(t, key.0);
        key.0
    }

    fn class(&mut self, c: usize) -> u64 {
        let info = &self.c.classes[c];
        if let Some(&of) = self.values.get(&c) {
            return Key::new("value").num(self.class(of)).0;
        }
        if let Some(&shape) = self.shapes.get(&c) {
            return Key::new("shape").num(self.ty(shape)).0;
        }
        let args = self.list(info.type_args.iter().map(|a| a.1));
        let key = Key::new("class").str(&unnumbered(&info.name)).all(args);
        if info.item == usize::MAX {
            return key.0;
        }
        key.num(self.span(self.c.class_decl(c).span)).0
    }

    fn global(&mut self, g: &GlobalInfo) -> u64 {
        Key::new("global")
            .str(&unnumbered(&g.name))
            .num(self.span(g.span))
            .num(g.ty.map_or(0, |t| self.ty(t)))
            .0
    }

    /// What function `f` is, by itself.
    fn func(&mut self, id: usize, f: &hir::Function) -> u64 {
        let info = &self.c.funcs[id];
        let args = self.list(info.type_args.iter().map(|a| a.1));
        let params = self.list(f.param_types());
        let captures = self.list(f.captures.iter().flatten().map(|c| c.ty));
        let class = info.this_class.map_or(0, |c| self.class(c));
        let source = match info.source {
            FuncSource::Function(_) => 1,
            FuncSource::Method { .. } => 2,
            FuncSource::Ctor { .. } => 3,
            FuncSource::Synthesized => 4,
            FuncSource::Defaults { .. } => 5,
            FuncSource::AbstractMethod { .. } => 6,
        };
        Key::new("function")
            .num(source)
            .str(&unnumbered(&f.name))
            .num(self.span(f.span))
            .num(class)
            .all(args)
            .all(params)
            .all(captures)
            .num(self.ty(f.ret))
            .0
    }

    /// What the code of `f` refers to, by the keys `funcs` of the functions.
    fn code(&mut self, f: &mut hir::Function, funcs: &[u64]) -> u64 {
        let mut key = Key::new("code");
        let mut visit = |e: &mut hir::Expr| {
            // (Whether a property of an interface is a field or an accessor
            // is up to the classes of the program.)
            if matches!(
                e.kind,
                ExprKind::Load(Place::IfaceField { .. })
                    | ExprKind::CallIface { .. }
                    | ExprKind::Seq { .. }
            ) {
                return;
            }
            let ty = self.ty(e.ty);
            key = key.num(ty).num(self.span(e.span));
            let func = |id: FuncId| funcs.get(id.0 as usize).copied().unwrap_or(0);
            key = match &e.kind {
                ExprKind::Call { func: f, .. } | ExprKind::Closure { func: f, .. } => {
                    key.num(func(*f))
                }
                ExprKind::New { class, ctor, .. } => {
                    key.num(self.class(class.0 as usize)).num(func(*ctor))
                }
                ExprKind::ObjectLit { class, .. } => key.num(self.class(class.0 as usize)),
                ExprKind::Load(Place::Field { field, .. }) => key.num((*field).into()),
                ExprKind::Const(c) => key.str(&format!("{c:?}")),
                _ => key,
            };
        };
        for s in &mut f.body {
            hirwalk::visit_stmt_mut(s, &mut visit);
        }
        key.0
    }
}

/// The keys of what the closures, objects and variables of a program are.
#[derive(Default)]
pub(crate) struct ProgramKeys {
    pub funcs: Vec<(FuncId, u64)>,
    pub classes: Vec<u64>,
    pub globals: Vec<u64>,
    pub types: HashMap<Ty, u64>,
}

impl<'a> Checker<'a> {
    /// The keys of the program made of `funcs`.
    pub(crate) fn program_keys(&self, funcs: &mut [hir::Function]) -> ProgramKeys {
        let Some(link) = self.link else {
            return ProgramKeys::default();
        };
        let mut keys = Keys::new(self, link);
        let checked = self.funcs.len().min(funcs.len());
        let mut of: Vec<u64> = (0..checked).map(|i| keys.func(i, &funcs[i])).collect();
        // A lambda of a generic function, by the instance it is in.
        for i in 0..checked {
            if let Some(p) = self.lambda_parents.get(&FuncId(i as u32)) {
                of[i] = Key(of[i]).num(of[p.0 as usize]).0;
            }
        }
        // Those with the same key by what their code refers to, then by
        // their order.
        let twice = |of: &[u64]| {
            let mut seen: HashMap<u64, u32> = HashMap::default();
            for &k in of {
                *seen.entry(k).or_default() += 1;
            }
            seen.retain(|_, n| *n > 1);
            seen
        };
        for _ in 0..2 {
            let same = twice(&of);
            let mut refined: Vec<(usize, u64)> = Vec::new();
            for (i, f) in funcs.iter_mut().enumerate().take(checked) {
                if same.contains_key(&of[i]) && f.captures.is_some() {
                    refined.push((i, keys.code(f, &of)));
                }
            }
            // (One checked twice has the same code: it stays as it is.)
            let mut codes: HashMap<u64, HashSet<u64>> = HashMap::default();
            for &(i, code) in &refined {
                codes.entry(of[i]).or_default().insert(code);
            }
            let kept = of.clone();
            for (i, code) in refined {
                if codes[&kept[i]].len() > 1 {
                    of[i] = Key(of[i]).num(code).0;
                }
            }
        }
        let mut order: HashMap<u64, u64> = twice(&of).into_keys().map(|k| (k, 0)).collect();
        for k in &mut of {
            if let Some(n) = order.get_mut(k) {
                *n += 1;
                *k = Key(*k).num(*n).0;
            }
        }
        let unique = |list: Vec<u64>| {
            let mut seen = HashSet::default();
            (list.into_iter())
                .map(|mut k| {
                    while !seen.insert(k) {
                        k = Key(k).num(1).0;
                    }
                    k
                })
                .collect::<Vec<u64>>()
        };
        let classes = unique((0..self.classes.len()).map(|c| keys.class(c)).collect());
        let values: HashMap<GlobalId, usize> = (self.class_values.iter())
            .map(|(&c, &(_, g))| (g, c))
            .collect();
        let globals = unique(
            (self.globals.iter().enumerate())
                .map(|(i, g)| match values.get(&GlobalId(i as u32)) {
                    Some(&c) => Key::new("class value").num(classes[c]).0,
                    None => keys.global(g),
                })
                .collect(),
        );
        // (Of every type an array of the program may have.)
        for f in &mut *funcs {
            for l in &f.locals {
                keys.ty(l.ty);
            }
            for s in &mut f.body {
                hirwalk::visit_stmt_mut(s, &mut |e| {
                    keys.ty(e.ty);
                });
            }
        }
        for f in self.classes.iter().flat_map(|c| &c.fields) {
            keys.ty(f.ty);
        }
        ProgramKeys {
            funcs: (0..checked)
                .filter(|&i| funcs[i].captures.is_some())
                .map(|i| (FuncId(i as u32), of[i]))
                .collect(),
            classes,
            globals,
            types: std::mem::take(&mut keys.types),
        }
    }

    /// The key of the class of object literals of type `shape`.
    pub(crate) fn shape_key(&self, shape: Ty, link: &LinkInput) -> u64 {
        Key::new("shape").num(Keys::new(self, link).ty(shape)).0
    }

    /// `stmts` as code that runs once, also when it is in a program that
    /// goes on where one with it was: guarded by a variable named by `key`.
    /// They are code of `file`.
    pub(crate) fn run_once(&mut self, file: FileId, key: &str, stmts: Vec<hir::Stmt>) -> hir::Stmt {
        let ran = GlobalId(self.globals.len() as u32);
        self.runs.push((file, ran));
        self.globals.push(GlobalInfo {
            name: format!("ran {key}"),
            ty: Some(Ty::Bool),
            span: Span::default(),
            maybe_unset: false,
        });
        let value = |kind| mk(kind, Ty::Bool, Span::default());
        // (First: while the code waits at an `await`, it is not to run
        // again.)
        let mut once = vec![hir::Stmt::InitGlobal {
            global: ran,
            init: value(ExprKind::Const(hir::Const::Bool(true))),
        }];
        once.extend(stmts);
        hir::Stmt::If {
            cond: value(ExprKind::Load(Place::Global(ran))),
            then: Vec::new(),
            else_: once,
        }
    }

    /// What names the code run once for class `c` ([`Checker::once`]).
    pub(crate) fn class_run_key(&self, c: usize) -> Option<(FileId, String)> {
        let mut keys = Keys::new(self, self.link?);
        let file = match self.classes[c].item {
            usize::MAX => self.module.file,
            _ => self.class_decl(c).span.file,
        };
        Some((file, format!("class {:x}", keys.class(c))))
    }

    /// The file of module item `index`, when code of it runs at the start.
    pub(crate) fn running_file(&self, index: usize) -> Option<FileId> {
        match &self.module.items[index] {
            ast::Item::Stmt(s) => Some(s.span.file),
            ast::Item::Class(c) => Some(c.name.span.file),
            _ => None,
        }
    }

    /// Whether the code at the module's start is for a program that others
    /// go on from.
    pub(crate) fn file_key(&self, file: FileId) -> Option<String> {
        let key = self.link?.files.get(&file).copied().unwrap_or(0);
        Some(format!("{key:x}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::names::LOCAL_NS;

    #[test]
    fn numbers_of_local_scopes_are_no_part_of_names() {
        assert_eq!(unnumbered(&format!("{LOCAL_NS}12.B.f")), "#local.B.f");
        assert_eq!(
            unnumbered("#local#4.#class3.get#name"),
            "#local#.#class.get#name"
        );
        assert_eq!(unnumbered("#m12.x"), "#m12.x");
        assert_eq!(unnumbered("plain"), "plain");
    }
}
