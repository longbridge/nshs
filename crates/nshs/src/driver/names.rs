//! What the names of a merged module mean in each of its namespaces.

use std::collections::{HashMap, HashSet};

use crate::syntax::ast::*;

/// `a.b` of `a.b.c`.
pub(crate) fn namespace(name: &str) -> &str {
    name.rfind('.').map_or("", |i| &name[..i])
}

pub(crate) fn join(ns: &str, name: &str) -> String {
    match ns.is_empty() {
        true => name.to_owned(),
        false => format!("{ns}.{name}"),
    }
}

pub(crate) fn item_name(item: &Item) -> Option<&str> {
    Some(match item {
        Item::Function(f) => &f.name.name,
        Item::Class(c) => &c.name.name,
        Item::Interface(i) => &i.name.name,
        Item::TypeAlias { name, .. } => &name.name,
        Item::Enum(e) => &e.name.name,
        Item::Stmt(Stmt {
            kind: StmtKind::Let { name, .. },
            ..
        }) => &name.name,
        Item::Stmt(_) | Item::Import(_) | Item::Export(_) => return None,
    })
}

/// What names mean in each namespace.
pub(crate) struct Names {
    pub(crate) items: HashSet<String>,
    /// Those of the root module: known elsewhere as `#root.name`.
    pub(crate) root: HashSet<String>,
    /// Imported names, by the namespace and the name there: the module's
    /// namespace and the name in it.
    imports: HashMap<(String, String), (String, String)>,
    /// Exported names, by the module's namespace and the name: the namespace
    /// and the name there of what they are.
    exports: HashMap<(String, String), (String, String)>,
    /// The modules `export * from` names.
    all: HashMap<String, Vec<String>>,
    defaults: HashMap<String, String>,
}

impl Names {
    pub(crate) fn of(module: &Module) -> Self {
        let mut out = Names {
            items: HashSet::new(),
            root: HashSet::new(),
            imports: HashMap::new(),
            exports: HashMap::new(),
            all: HashMap::new(),
            defaults: module.default_exports.iter().cloned().collect(),
        };
        for item in &module.items {
            match item {
                Item::Import(d) => {
                    let Some(from) = &d.module_ns else { continue };
                    for n in &d.names {
                        let of = (from.clone(), n.imported.name.clone());
                        out.imports.insert((d.ns.clone(), n.local.name.clone()), of);
                    }
                    if let Some(n) = &d.default {
                        let of = (from.clone(), "default".to_owned());
                        out.imports.insert((d.ns.clone(), n.name.clone()), of);
                    }
                }
                Item::Export(d) => {
                    if let (Some(from), Some(None)) = (&d.module_ns, &d.all) {
                        out.all.entry(d.ns.clone()).or_default().push(from.clone());
                    }
                    let from = d.module_ns.as_ref().unwrap_or(&d.ns);
                    for n in &d.names {
                        let of = (from.clone(), n.local.name.clone());
                        out.exports
                            .insert((d.ns.clone(), n.exported.name.clone()), of);
                    }
                }
                item => {
                    let Some(name) = item_name(item) else {
                        continue;
                    };
                    out.items.insert(name.to_owned());
                    let in_root = match item {
                        Item::Class(c) => c.span.file == module.file,
                        Item::Stmt(s) => s.span.file == module.file,
                        _ => false,
                    };
                    if in_root && !name.contains('.') {
                        out.root.insert(name.to_owned());
                    }
                }
            }
        }
        out
    }

    /// The item `name` is in the namespace `ns`.
    pub(crate) fn find(&self, ns: &str, name: &str) -> Option<String> {
        let mut ns = ns;
        loop {
            let full = join(ns, name);
            if self.items.contains(&full) {
                return Some(full);
            }
            if let Some((from, name)) = self.imports.get(&(ns.to_owned(), name.to_owned())) {
                return self.exported(from, name, 0);
            }
            if ns.is_empty() {
                return None;
            }
            ns = namespace(ns);
        }
    }

    /// The item the module of the namespace `ns` exports as `name`.
    fn exported(&self, ns: &str, name: &str, depth: usize) -> Option<String> {
        if depth > 32 {
            return None;
        }
        if let Some((from, local)) = self.exports.get(&(ns.to_owned(), name.to_owned())) {
            return match from == ns {
                true => self.find(from, local),
                false => self.exported(from, local, depth + 1),
            };
        }
        if name == "default" {
            return self.find(ns, self.defaults.get(ns)?);
        }
        let own = join(ns, name);
        if self.items.contains(&own) {
            return Some(own);
        }
        let mut all = self.all.get(ns)?.iter();
        all.find_map(|from| self.exported(from, name, depth + 1))
    }
}
