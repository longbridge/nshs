//! Imports and exports.

use super::{namespace, Binding, Checker, FuncSource, GlobalInfo, PRELUDE_IMPORTER};
use crate::{
    diagnostics::codes,
    hir,
    hir::{GlobalId, HostFnId, HostSig, Ty},
    syntax::ast,
};

/// A name that an import from a TS file declares.
pub(super) struct ImportLink {
    /// The name, with the namespace of the importing module.
    name: ast::Ident,
    /// The namespace of the module imported from.
    target: String,
    /// What is imported of it, or all of it (`import * as`).
    imported: Option<String>,
    /// The module as written.
    source: String,
}

impl<'a> Checker<'a> {
    /// Binds the names imported from a host module.
    pub(super) fn declare_import(&mut self, d: &ast::ImportDecl) {
        if d.module_ns.is_some() {
            self.link_later(d);
            return;
        }
        if d.source.starts_with("./") || d.source.starts_with("../") {
            self.error(
                codes::UNKNOWN_MODULE,
                format!("cannot find module `{}`", d.source),
                d.source_span,
            );
            return;
        }
        let in_module = |h: &HostSig| {
            h.module.as_deref() == Some(d.source.as_str())
                && matches!(
                    h.kind,
                    hir::HostKind::Function | hir::HostKind::AsyncFunction | hir::HostKind::Class
                )
        };
        let Some(first_host) = self.hosts.iter().find(|h| in_module(h)) else {
            self.error(
                codes::UNKNOWN_MODULE,
                format!("cannot find module `{}`", d.source),
                d.source_span,
            );
            self.fail_imports(d);
            return;
        };
        // The prelude imports like an extension's wrapper module, as the
        // importer `<prelude>`; the names it imports are visible to prelude
        // code only. (Extension wrapper modules count as prelude files for
        // diagnostics but have their own namespace.)
        let from_prelude = d.ns.is_empty() && self.in_prelude(d.source_span);
        if let Some(allowed) = &first_host.allowed_importers {
            let importer = from_prelude.then_some(PRELUDE_IMPORTER).or_else(|| {
                self.module
                    .virtual_modules
                    .iter()
                    .find(|(ns, _)| ns == &d.ns)
                    .map(|(_, name)| name.as_str())
            });
            if !importer.is_some_and(|m| allowed.iter().any(|a| a == m)) {
                self.error(
                    codes::PRIVATE_MODULE,
                    format!(
                        "module `{}` is private and can only be imported by its owning extension",
                        d.source
                    ),
                    d.source_span,
                );
                return;
            }
        }
        let ns = if from_prelude {
            namespace::PRELUDE_NS
        } else {
            d.ns.as_str()
        };
        let qualify = |local: &ast::Ident| ast::Ident {
            name: if ns.is_empty() {
                local.name.clone()
            } else {
                format!("{ns}.{}", local.name)
            },
            span: local.span,
        };
        if let Some(ns_local) = &d.namespace {
            let idx = self.host_ns_id(&d.source);
            let q = qualify(ns_local);
            self.imported_locals.insert(q.name.clone());
            self.declare_module_name(&q, Binding::HostNamespace(idx));
        }
        if let Some(def_local) = &d.default {
            let found = self
                .hosts
                .iter()
                .position(|h| in_module(h) && h.name == "default");
            let binding = match found {
                Some(i) => {
                    let id = HostFnId(i as u32);
                    if self.hosts[i].kind == hir::HostKind::Class {
                        Binding::HostClass(id)
                    } else {
                        Binding::Host(id)
                    }
                }
                None => Binding::HostNamespace(self.host_ns_id(&d.source)),
            };
            let q = qualify(def_local);
            self.imported_locals.insert(q.name.clone());
            self.declare_module_name(&q, binding);
        }
        for n in &d.names {
            // A function whose types the prelude declares.
            let declared = self.module.items.iter().position(|it| {
                matches!(it, ast::Item::Function(f) if f.native.as_ref().is_some_and(|(m, x)| {
                    *m == d.source && *x == n.imported.name
                }))
            });
            if let Some(item) = declared.filter(|_| from_prelude) {
                let q = qualify(&n.local);
                self.imported_locals.insert(q.name.clone());
                self.native_imports.push((q, item));
                continue;
            }
            let found = self
                .hosts
                .iter()
                .position(|h| in_module(h) && h.name == n.imported.name);
            match found {
                Some(i) => {
                    let id = HostFnId(i as u32);
                    let binding = if self.hosts[i].kind == hir::HostKind::Class {
                        Binding::HostClass(id)
                    } else {
                        Binding::Host(id)
                    };
                    let q = qualify(&n.local);
                    self.imported_locals.insert(q.name.clone());
                    self.declare_module_name(&q, binding)
                }
                None => {
                    self.error(
                        codes::NO_EXPORT,
                        format!(
                            "module `{}` has no export named `{}`",
                            d.source, n.imported.name
                        ),
                        n.imported.span,
                    );
                    let q = qualify(&n.local);
                    self.fail_import(&q);
                }
            }
        }
    }

    /// Binds the names of import `d`, whose module was not found, as
    /// failed (see `fail_import`).
    fn fail_imports(&mut self, d: &ast::ImportDecl) {
        let qualify = |local: &ast::Ident| ast::Ident {
            name: if d.ns.is_empty() {
                local.name.clone()
            } else {
                format!("{}.{}", d.ns, local.name)
            },
            span: local.span,
        };
        let locals: Vec<ast::Ident> = d
            .namespace
            .iter()
            .chain(d.default.iter())
            .chain(d.names.iter().map(|n| &n.local))
            .map(qualify)
            .collect();
        for q in locals {
            self.fail_import(&q);
        }
    }

    /// A name whose import failed (and was reported): a constant of the
    /// error type, and the error type as a type, so that its uses report
    /// nothing more (TypeScript types it `any`).
    fn fail_import(&mut self, q: &ast::Ident) {
        let bare = q.name.rsplit('.').next().unwrap_or(&q.name).to_string();
        if !self.failed_imports.insert((q.span.file, bare)) {
            return;
        }
        if self.module_scope.contains_key(&q.name) {
            return;
        }
        let id = GlobalId(self.globals.len() as u32);
        self.globals.push(GlobalInfo {
            name: q.name.clone(),
            ty: Some(Ty::Error),
            span: q.span,
            maybe_unset: false,
        });
        self.imported_locals.insert(q.name.clone());
        self.declare_module_name(q, Binding::Global { id, mutable: false });
    }

    fn host_ns_id(&mut self, module: &str) -> usize {
        if let Some(i) = self.host_namespaces.iter().position(|m| m == module) {
            return i;
        }
        self.host_namespaces.push(module.to_string());
        self.host_namespaces.len() - 1
    }

    pub(crate) fn host_member_in(&self, module: &str, name: &str) -> Option<Binding> {
        let i = self.hosts.iter().position(|h| {
            h.module.as_deref() == Some(module)
                && h.name == name
                && matches!(
                    h.kind,
                    hir::HostKind::Function | hir::HostKind::AsyncFunction | hir::HostKind::Class
                )
        })?;
        let id = HostFnId(i as u32);
        Some(if self.hosts[i].kind == hir::HostKind::Class {
            Binding::HostClass(id)
        } else {
            Binding::Host(id)
        })
    }

    pub(super) fn declare_export(&mut self, d: &ast::ExportDecl) {
        if d.source.is_none() || d.module_ns.is_some() {
            self.ts_exports.push(d.clone());
            return;
        }
        let src = d.source.as_deref().unwrap_or("");
        if src.starts_with("./") || src.starts_with("../") {
            self.error(
                codes::UNKNOWN_MODULE,
                format!("cannot find module `{src}`"),
                d.source_span,
            );
            return;
        }
        let in_module = |h: &HostSig| {
            h.module.as_deref() == Some(src)
                && matches!(
                    h.kind,
                    hir::HostKind::Function | hir::HostKind::AsyncFunction | hir::HostKind::Class
                )
        };
        let Some(first_host) = self.hosts.iter().find(|h| in_module(h)) else {
            self.error(
                codes::UNKNOWN_MODULE,
                format!("cannot find module `{src}`"),
                d.source_span,
            );
            return;
        };
        if let Some(allowed) = &first_host.allowed_importers {
            let importer = self
                .module
                .virtual_modules
                .iter()
                .find(|(ns, _)| ns == &d.ns)
                .map(|(_, name)| name.as_str());
            if !importer.is_some_and(|m| allowed.iter().any(|a| a == m)) {
                self.error(
                    codes::PRIVATE_MODULE,
                    format!(
                        "module `{src}` is private and can only be imported by its owning extension"
                    ),
                    d.source_span,
                );
                return;
            }
        }
        if let Some(alias) = &d.all {
            if let Some(a) = alias {
                let idx = self.host_ns_id(src);
                self.module_exports
                    .entry((d.ns.clone(), a.name.clone()))
                    .or_insert(Binding::HostNamespace(idx));
                return;
            }
            for (i, h) in self.hosts.iter().enumerate() {
                if !in_module(h) {
                    continue;
                }
                let id = HostFnId(i as u32);
                let binding = if h.kind == hir::HostKind::Class {
                    Binding::HostClass(id)
                } else {
                    Binding::Host(id)
                };
                self.module_exports
                    .entry((d.ns.clone(), h.name.clone()))
                    .or_insert(binding);
            }
            return;
        }
        for n in &d.names {
            let found = self
                .hosts
                .iter()
                .position(|h| in_module(h) && h.name == n.local.name);
            match found {
                Some(i) => {
                    let id = HostFnId(i as u32);
                    let binding = if self.hosts[i].kind == hir::HostKind::Class {
                        Binding::HostClass(id)
                    } else {
                        Binding::Host(id)
                    };
                    self.module_exports
                        .insert((d.ns.clone(), n.exported.name.clone()), binding);
                }
                None => self.error(
                    codes::NO_EXPORT,
                    format!("module `{src}` has no export named `{}`", n.local.name),
                    n.local.span,
                ),
            }
        }
    }

    /// Whether `q`, bound to `b` in module `target`, is declared with
    /// `export` (functions, variables and classes of imported files: what
    /// else a file declares is not told apart).
    pub(crate) fn is_exported(&self, target: &str, q: &str, b: Binding) -> bool {
        if target.is_empty() {
            // The entry shares its scope with the prelude and global files.
            return self.ns_exports.contains(q);
        }
        let told = matches!(
            b,
            Binding::Func(_) | Binding::Class(_) | Binding::Global { .. }
        );
        !told || !target.starts_with("#m") || self.ns_exports.contains(q)
    }

    /// Looks up export `name` from module namespace `target`.
    pub(crate) fn resolve_export(&self, target: &str, name: &str) -> Option<Binding> {
        if self.type_lookup.get() {
            let key = if target.is_empty() {
                name.to_string()
            } else {
                format!("{target}.{name}")
            };
            if let Some(&b) = self.type_scope.get(&key) {
                return Some(b);
            }
        }
        if let Some(&b) = self
            .module_exports
            .get(&(target.to_string(), name.to_string()))
        {
            return Some(b);
        }
        if name == "default" {
            let local = self
                .module
                .default_exports
                .iter()
                .find(|(ns, _)| ns == target)
                .map(|(_, n)| n.as_str())?;
            if target.is_empty() {
                return self.module_scope.get(local).copied();
            }
            let own = self.module_scope.get(&format!("{target}.{local}"));
            // (`export default console;`: a global.)
            return own.copied().or_else(|| self.prelude_get(local));
        }
        let q = if target.is_empty() {
            name.to_string()
        } else {
            format!("{target}.{name}")
        };
        if self.imported_locals.contains(&q) {
            return None;
        }
        if let Some(&b) = self.module_scope.get(&q) {
            return self.is_exported(target, &q, b).then_some(b);
        }
        // A member of the namespace merged with the `export =` value
        // (`namespace path { interface ParsedPath ... }`, `export = path`).
        let local = self
            .module
            .default_exports
            .iter()
            .find(|(ns, _)| ns == target)
            .map(|(_, n)| n.clone())?;
        let dq = if target.is_empty() {
            local
        } else {
            format!("{target}.{local}")
        };
        let i = self.module_scope.get(&dq).and_then(|&b| match b {
            Binding::Namespace(i) => Some(i),
            b => self.merged_ns(b),
        })?;
        let ns = self.module.namespaces[i].clone();
        if ns == target {
            return None;
        }
        self.resolve_export(&ns, name)
    }

    /// Declared names visible through both `import * as` and `export * from`.
    pub(super) fn exported_members(&self, ns: &str) -> Vec<(String, Binding)> {
        let prefix = if ns.is_empty() {
            String::new()
        } else {
            format!("{ns}.")
        };
        let mut members = Vec::new();
        for (q, &b) in self.module_scope.iter() {
            let Some(name) = q.strip_prefix(&prefix) else {
                continue;
            };
            if !name.contains('.')
                && !name.starts_with('#')
                && !self.imported_locals.contains(q)
                && self.is_exported(ns, q, b)
            {
                members.push((name.to_string(), b));
            }
        }
        members
    }

    /// Links module exports, re-exports, and imports to a fixpoint (first
    /// for types, then for functions and variables); `last` reports missing
    /// names.
    pub(crate) fn link_modules(&mut self, last: bool) {
        // (Asked for on demand, many times: nothing to link when no name
        // was declared since.)
        let changed =
            self.module_scope.changed || self.module_exports.changed || self.type_scope.changed;
        let mut progress = changed;
        while progress {
            progress = self.link_exports_pass(false);
            progress |= self.link_imports_pass(false);
            progress |= self.link_name_aliases(false);
        }
        self.module_scope.changed = false;
        self.module_exports.changed = false;
        self.type_scope.changed = false;
        if last {
            self.link_exports_pass(true);
            self.link_imports_pass(true);
            self.link_name_aliases(true);
        }
    }

    fn link_exports_pass(&mut self, report: bool) -> bool {
        let mut progress = false;
        let module = self.module;
        for d in self.ts_exports.clone() {
            match (&d.source, &d.all) {
                // Local `export { a, b as c, d as default }`.
                (None, None) => {
                    for n in &d.names {
                        let key = (d.ns.clone(), n.exported.name.clone());
                        let q = if d.ns.is_empty() {
                            n.local.name.clone()
                        } else {
                            format!("{}.{}", d.ns, n.local.name)
                        };
                        if self.module_exports.contains_key(&key) {
                            let now = self.module_scope.get(&q).copied();
                            progress |= self.upgrade_export(&key, now);
                            continue;
                        }
                        match self.module_scope.get(&q).copied() {
                            Some(b) => {
                                self.module_exports.insert(key, b);
                                progress = true;
                            }
                            None if report => self.error(
                                codes::UNRESOLVED_NAME,
                                format!("cannot find `{}` to export", n.local.name),
                                n.local.span,
                            ),
                            None => {}
                        }
                    }
                }
                // `export * as ns from "./mod"`.
                (Some(_), Some(Some(alias))) => {
                    let target = d.module_ns.clone().expect("TS re-export");
                    let key = (d.ns.clone(), alias.name.clone());
                    if let std::collections::hash_map::Entry::Vacant(e) =
                        self.module_exports.entry(key)
                    {
                        let i = module
                            .namespaces
                            .iter()
                            .position(|n| *n == target)
                            .expect("module namespace");
                        e.insert(Binding::Namespace(i));
                        progress = true;
                    }
                }
                // `export * from "./mod"` (all named exports except `default`).
                (Some(_), Some(None)) => {
                    let target = d.module_ns.clone().expect("TS re-export");
                    let mut entries: Vec<(String, Binding)> = self
                        .module_exports
                        .iter()
                        .filter(|((ns, name), _)| ns == &target && name != "default")
                        .map(|((_, name), &b)| (name.clone(), b))
                        .collect();
                    entries.extend(self.exported_members(&target));
                    for (name, b) in entries {
                        let own_q = if d.ns.is_empty() {
                            name.clone()
                        } else {
                            format!("{}.{name}", d.ns)
                        };
                        // (What it declares and does not export hides nothing.)
                        let own = self.module_scope.get(&own_q).copied();
                        if own.is_some_and(|b| self.is_exported(&d.ns, &own_q, b))
                            && !self.imported_locals.contains(&own_q)
                        {
                            continue;
                        }
                        let key = (d.ns.clone(), name);
                        if self.module_exports.contains_key(&key) {
                            // (A type the module has since declared a value
                            // of that name for: the value, with the type.)
                            progress |= self.upgrade_export(&key, Some(b));
                            continue;
                        }
                        self.module_exports.insert(key, b);
                        progress = true;
                    }
                }
                // `export { a, b as c, default as d } from "./mod"`.
                (Some(src), None) => {
                    let target = d.module_ns.clone().expect("TS re-export");
                    for n in &d.names {
                        let key = (d.ns.clone(), n.exported.name.clone());
                        if self.module_exports.contains_key(&key) {
                            let now = self.resolve_export(&target, &n.local.name);
                            progress |= self.upgrade_export(&key, now);
                            continue;
                        }
                        match self.resolve_export(&target, &n.local.name) {
                            Some(b) => {
                                self.module_exports.insert(key, b);
                                progress = true;
                            }
                            None if report => self.error(
                                codes::NO_EXPORT,
                                format!("module `{src}` has no export named `{}`", n.local.name),
                                n.local.span,
                            ),
                            None => {}
                        }
                    }
                }
                (None, Some(_)) => unreachable!("export * always has a source"),
            }
        }
        progress
    }

    /// The file declaring a module variable, function or class.
    fn binding_file(&self, b: Binding) -> Option<crate::diagnostics::FileId> {
        let module = self.module;
        let item_file = |item: usize| {
            module
                .items
                .get(item)
                .and_then(namespace::item_name_span)
                .map(|s| s.file)
        };
        match b {
            Binding::Global { id, .. } => Some(self.globals[id.0 as usize].span.file),
            Binding::Func(f) => match self.funcs[f.0 as usize].source {
                FuncSource::Function(item) => item_file(item),
                _ => None,
            },
            Binding::Class(c) => item_file(self.classes[c].item),
            Binding::Alias(item) => item_file(item),
            _ => None,
        }
    }

    /// An export linked to a type whose name has since been given to a
    /// value too (`interface Buffer` and `var Buffer`): the value, with the
    /// type in `type_scope`. Whether it changed.
    fn upgrade_export(&mut self, key: &(String, String), now: Option<Binding>) -> bool {
        let (Some(old), Some(now)) = (self.module_exports.get(key).copied(), now) else {
            return false;
        };
        let type_only = matches!(old, Binding::Interface(_) | Binding::Alias(_));
        let value_only = matches!(
            now,
            Binding::Global { .. } | Binding::Func(_) | Binding::Host(_)
        );
        if !type_only || !value_only {
            return false;
        }
        let tk = if key.0.is_empty() {
            key.1.clone()
        } else {
            format!("{}.{}", key.0, key.1)
        };
        self.type_scope.entry(tk).or_insert(old);
        self.module_exports.insert(key.clone(), now);
        true
    }

    /// Notes the names that `d`, an import from a TS file, declares.
    fn link_later(&mut self, d: &ast::ImportDecl) {
        let target = d.module_ns.as_ref().expect("TS import");
        let mut add = |local: &ast::Ident, imported: Option<&str>| {
            let name = match d.ns.is_empty() {
                true => local.name.clone(),
                false => format!("{}.{}", d.ns, local.name),
            };
            self.import_links.push(ImportLink {
                name: ast::Ident {
                    name,
                    span: local.span,
                },
                target: target.clone(),
                imported: imported.map(str::to_string),
                source: d.source.clone(),
            });
        };
        if let Some(local) = &d.namespace {
            add(local, None);
        }
        for n in &d.names {
            add(&n.local, Some(&n.imported.name));
        }
        if let Some(local) = &d.default {
            add(local, Some("default"));
        }
    }

    /// Declares the names imported from TS files (types after the first
    /// pass, then functions and variables); `report` reports what is missing.
    fn link_imports_pass(&mut self, report: bool) -> bool {
        let links = std::mem::take(&mut self.import_links);
        let mut progress = false;
        for link in &links {
            progress |= self.link_import(link, report);
        }
        self.import_links = links;
        progress
    }

    /// [`Self::link_imports_pass`] for one name; returns whether it declared
    /// anything.
    fn link_import(&mut self, link: &ImportLink, report: bool) -> bool {
        let ImportLink {
            name,
            target,
            imported,
            source,
        } = link;
        let qname = &name.name;
        let linked = self.linked_imports.contains(qname);
        let Some(imported) = imported else {
            if linked {
                return false;
            }
            let namespaces = &self.module.namespaces;
            let i = namespaces.iter().position(|n| n == target);
            let i = i.expect("module namespace");
            self.linked_imports.insert(qname.clone());
            self.imported_locals.insert(qname.clone());
            self.declare_module_name(name, Binding::Namespace(i));
            return true;
        };
        if linked {
            // Linked to a type whose module has since declared a value of
            // that name: the value, with the type.
            let mine = self.module_scope.get(qname).copied();
            let Some(t @ (Binding::Interface(_) | Binding::Alias(_))) = mine else {
                return false;
            };
            if self.type_scope.contains_key(qname) {
                return false;
            }
            let now = self.resolve_export(target, imported);
            let Some(v @ (Binding::Global { .. } | Binding::Func(_) | Binding::Host(_))) = now
            else {
                return false;
            };
            self.type_scope.insert(qname.clone(), t);
            self.module_scope.insert(qname.clone(), v);
            return true;
        }
        let Some(b) = self.resolve_export(target, imported) else {
            if report {
                self.error(
                    codes::NO_EXPORT,
                    format!("module `{source}` has no export named `{imported}`"),
                    name.span,
                );
                self.fail_import(name);
            }
            return false;
        };
        self.linked_imports.insert(qname.clone());
        // (With the type of that name, if it is another.)
        let ty_key = if target.is_empty() {
            imported.clone()
        } else {
            format!("{target}.{imported}")
        };
        if let Some(&t) = self.type_scope.get(&ty_key) {
            self.type_scope.insert(qname.clone(), t);
        }
        // An import hides a global of another file of that name (`import
        // process from "process"` with a global `process`), as in a
        // TypeScript module.
        if let Some(old) = self.module_scope.get(qname).copied() {
            if self.binding_file(old).is_some_and(|f| f != name.span.file) {
                self.keep_global(qname);
                self.module_scope.remove(qname);
            }
        }
        self.imported_locals.insert(qname.clone());
        self.declare_module_name(name, b);
        true
    }

    /// Declares the names of `import B = A.B`; `report` reports what is
    /// missing.
    fn link_name_aliases(&mut self, report: bool) -> bool {
        let mut progress = false;
        let module = self.module;
        for d in &module.name_aliases {
            let key = &d.name.name;
            let (value, ty) = self.with_ns(d.ns.clone(), |c| {
                let target = &d.target.name;
                (c.module_get(target), c.type_get(target))
            });
            match value.or(ty) {
                // (Itself, where it has the name of what it stands for.)
                Some(b) if !self.linked_imports.contains(key) => {
                    self.linked_imports.insert(key.clone());
                    self.imported_locals.insert(key.clone());
                    self.declare_module_name(&d.name, b);
                }
                Some(b)
                    if self.module_scope.get(key).is_some_and(|&old| {
                        matches!(old, Binding::Interface(_) | Binding::Alias(_))
                            && !matches!(b, Binding::Interface(_) | Binding::Alias(_))
                    }) =>
                {
                    // What was found was a type; the value of its name has
                    // been declared since.
                    self.module_scope.insert(key.clone(), b);
                }
                Some(_) => {
                    if let Some(ty) = ty.filter(|_| ty != value) {
                        progress |= self.type_scope.insert(key.clone(), ty) != Some(ty);
                    }
                    continue;
                }
                None => {
                    if report {
                        self.error(
                            codes::UNRESOLVED_NAME,
                            format!("cannot find `{}`", d.target.name),
                            d.target.span,
                        );
                        self.fail_import(&d.name);
                    }
                    continue;
                }
            }
            progress = true;
        }
        progress
    }

    /// Keeps the global `name` of another file, about to be hidden by the
    /// root module's, for the other files (`namespace::GLOBAL_NS`).
    fn keep_global(&mut self, name: &str) {
        let Some(&old) = self.module_scope.get(name) else {
            return;
        };
        let key = format!("{}.{name}", namespace::GLOBAL_NS);
        self.module_scope.entry(key).or_insert(old);
    }

    pub(super) fn declare_module_name(&mut self, name: &ast::Ident, binding: Binding) {
        // Declarations may shadow global host functions, but not imports.
        let shadows_host = matches!(
            self.module_scope.get(&name.name),
            Some(Binding::Host(h)) if self.hosts[h.0 as usize].module.is_none()
        );
        if self.merge_namespace(name, binding) {
            return;
        }
        let new_prelude = self.in_prelude(name.span);
        let top_level = !name.name.contains('.') && !name.name.starts_with('#');
        let of_root = top_level && self.module.is_module && name.span.file == self.module.file;
        if of_root {
            self.root_names.insert(name.name.clone());
            if shadows_host {
                self.keep_global(&name.name);
            }
        }
        if self.module_scope.contains_key(&name.name) && !shadows_host && top_level {
            // User declarations shadow the prelude's: user code sees the
            // user's, prelude code (and the compiler) the prelude's.
            let key = format!("{}.{}", namespace::PRELUDE_NS, name.name);
            let old_prelude = self.prelude_names.contains(&name.name);
            if !self.module_scope.contains_key(&key) && old_prelude != new_prelude {
                if new_prelude {
                    self.module_scope.insert(key, binding);
                } else {
                    let old = self.module_scope.insert(name.name.clone(), binding);
                    if let Some(t) = self.type_scope.remove(&name.name) {
                        self.type_scope.insert(key.clone(), t);
                    }
                    self.module_scope.insert(key, old.expect("checked above"));
                    self.prelude_names.remove(&name.name);
                }
                return;
            }
        }
        // A type and a value of one name (as TypeScript allows): the type
        // goes to `type_scope`.
        let type_only = |b: &Binding| matches!(b, Binding::Interface(_) | Binding::Alias(_));
        let value_only = |b: &Binding| {
            matches!(
                b,
                Binding::Global { .. }
                    | Binding::Func(_)
                    | Binding::Host(_)
                    | Binding::Namespace(_)
            )
        };
        if let Some(old) = self.module_scope.get(&name.name).copied() {
            if type_only(&old) && value_only(&binding) && !self.type_scope.contains_key(&name.name)
            {
                self.type_scope.insert(name.name.clone(), old);
                self.module_scope.insert(name.name.clone(), binding);
                return;
            }
            if value_only(&old) && type_only(&binding) && !self.type_scope.contains_key(&name.name)
            {
                self.type_scope.insert(name.name.clone(), binding);
                return;
            }
        }
        // A module's own declaration hides a global declaration file's (as
        // in a TypeScript module: `const URL = "..."`).
        if let Some(old) = self.module_scope.get(&name.name).copied() {
            let globals = &self.module.global_files;
            if !globals.contains(&name.span.file)
                && self.binding_file(old).is_some_and(|f| globals.contains(&f))
            {
                self.keep_global(&name.name);
                self.module_scope.insert(name.name.clone(), binding);
                return;
            }
            // (And the other way round: the global declaration comes later.)
            if globals.contains(&name.span.file)
                && (self.imported_locals.contains(&name.name)
                    || self
                        .binding_file(old)
                        .is_some_and(|f| !globals.contains(&f)))
            {
                let key = format!("{}.{}", namespace::GLOBAL_NS, name.name);
                self.module_scope.insert(key, binding);
                return;
            }
        }
        if self.module_scope.contains_key(&name.name) && !shadows_host {
            self.error(
                codes::DUPLICATE,
                format!("`{}` is declared more than once", name.name),
                name.span,
            );
            return;
        }
        self.module_scope.insert(name.name.clone(), binding);
        if new_prelude && top_level {
            self.prelude_names.insert(name.name.clone());
        }
    }
}
