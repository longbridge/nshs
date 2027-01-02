//! The compilation pipeline: source → AST → typed HIR → MIR → bytecode.

mod globals;
mod hosts;
mod loader;
mod made;
mod methods;
mod mixins;
mod names;
mod optimize;
mod perf;
mod prelude;
mod project;
mod prototypes;
mod statics;
mod timings;

pub(crate) use self::loader::plain_path;
#[cfg(feature = "js")]
pub(crate) use self::loader::slashed;
pub use self::{
    hosts::{builtin_hosts, host_declarations, math_host},
    loader::Link,
    perf::{apply_allows, perf_report},
    prelude::prelude_sources,
    project::{
        FileModules, Input, Inputs, Linking, Project, Resolve, Resolver, Transforms, Versions,
    },
};
use self::{loader::parse_with_prelude, timings::Timings};
pub use crate::types::simple_host_type;
use crate::{
    diagnostics::{Diagnostic, Diagnostics, FileId, SourceMap},
    hir::{HostSig, Ty},
};

/// An exported function of a compiled module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportInfo {
    pub name: String,
    pub func: u32,
    pub params: Vec<Ty>,
    pub ret: Ty,
}

/// The result of compiling one module.
#[derive(Debug, Clone)]
pub struct Compiled {
    pub bytecode: crate::bytecode::Program,
    /// The MIR the bytecode was generated from (input of the JIT).
    pub mir: crate::mir::Program,
    pub exports: Vec<ExportInfo>,
    /// Warnings (compilation succeeded).
    pub warnings: Diagnostics,
}

/// The modules of a program checked with [`check_modules`].
#[derive(Debug, Clone)]
pub struct Modules {
    /// The program's own files, the root first, then those it imports.
    /// (Not the modules the embedder registered, imported by their names.)
    pub files: Vec<FileId>,
    /// The imports between all modules.
    pub links: Vec<Link>,
    pub warnings: Diagnostics,
}

/// A program after the type checker.
struct Checked {
    hir: crate::hir::Program,
    links: Vec<Link>,
    modules: Vec<(String, u32)>,
    /// What the parser and the checker report, errors too, without what the
    /// source allows.
    diags: Diagnostics,
}

/// Parses and type-checks a file of a project; fails when it does not parse.
fn front(
    sources: &mut SourceMap,
    file: FileId,
    hosts: &[HostSig],
    project: &Project,
    t: &mut Timings,
) -> Result<Checked, Diagnostics> {
    let of_all = hosts.iter().filter(|h| h.module.is_none());
    let of_all: Vec<&str> = of_all.map(|h| h.name.as_str()).collect();
    let (module, links, modules, mut diags) = parse_with_prelude(sources, file, &of_all, project);
    t.lap("parse");
    t.files(sources);
    if diags.has_errors() {
        return Err(diags);
    }
    let link = project.link.as_ref().map(|link| crate::types::LinkInput {
        // (By name; a changed module has another.)
        files: (0..sources.len() as u32)
            .map(|i| (FileId(i), file_key(&sources.file(FileId(i)).name)))
            .collect(),
        shapes: link.shapes.clone(),
    });
    let mut all = hosts.to_vec();
    all.extend(hosts::primitives());
    let (hir, type_diags) = crate::types::check_linked(&module, &all, link.as_ref());
    t.lap("check");
    diags.extend(type_diags);
    apply_allows(sources, &mut diags);
    Ok(Checked {
        hir,
        links,
        modules,
        diags,
    })
}

/// The key of the file named `name` in a program that others can go on from.
fn file_key(name: &str) -> u64 {
    crate::hir::fnv1a(name, 0xcbf2_9ce4_8422_2325)
}

/// Type-checks a file of a project as [`compile_project`] does and returns
/// the modules of the program, for a tool that compiles their sources by
/// itself (`js`).
pub fn check_modules(
    sources: &mut SourceMap,
    file: FileId,
    hosts: &[HostSig],
    project: &Project,
) -> Result<Modules, Diagnostics> {
    let Checked { links, diags, .. } = front(sources, file, hosts, project, &mut Timings::new())?;
    if diags.has_errors() {
        return Err(diags);
    }
    let mut files = vec![file];
    for link in &links {
        let id = sources.find(&link.to);
        if let Some(id) = id.filter(|id| !link.registered && !files.contains(id)) {
            files.push(id);
        }
    }
    Ok(Modules {
        files,
        links,
        warnings: diags,
    })
}

/// Parses and type checks a file without generating code.
pub fn check(sources: &mut SourceMap, file: FileId, hosts: &[HostSig]) -> Diagnostics {
    check_project(sources, file, hosts, &Project::default())
}

/// Type-checks a file of a project (see [`Project`]).
pub fn check_project(
    sources: &mut SourceMap,
    file: FileId,
    hosts: &[HostSig],
    project: &Project,
) -> Diagnostics {
    let mut all = hosts.to_vec();
    // (Unless the caller gives them.)
    all.extend(
        builtin_hosts()
            .into_iter()
            .filter(|b| !(hosts.iter()).any(|h| h.module == b.module && h.name == b.name)),
    );
    let mut diags = match front(sources, file, &all, project, &mut Timings::new()) {
        Ok(checked) => checked.diags,
        Err(diags) => return diags,
    };
    if project.skip_lib_check {
        diags.retain(|d| {
            !d.span
                .is_some_and(|s| sources.file(s.file).name.ends_with(".d.ts"))
        });
    }
    diags
}

/// Compiles a file to bytecode.
pub fn compile(
    sources: &mut SourceMap,
    file: FileId,
    hosts: &[HostSig],
) -> Result<Compiled, Diagnostics> {
    compile_project(sources, file, hosts, &Project::default())
}

/// Compiles a file of a project (see [`Project`]) to bytecode.
pub fn compile_project(
    sources: &mut SourceMap,
    file: FileId,
    hosts: &[HostSig],
    project: &Project,
) -> Result<Compiled, Diagnostics> {
    let mut t = Timings::new();
    let Checked {
        hir,
        links,
        modules,
        mut diags,
    } = front(sources, file, hosts, project, &mut t)?;
    if diags.has_errors() {
        return Err(diags);
    }
    let mut mir = crate::mir::lower_program_with_sources(&hir, Some(sources));
    // (The primitives, added in `front`, are never called.)
    mir.hosts.truncate(hosts.len());
    t.lap("lower");
    let mut roots: Vec<crate::mir::FuncId> = hir
        .exports
        .iter()
        .map(|e| crate::mir::FuncId(e.func.0))
        .collect();
    let export = |e: &crate::hir::Export| {
        let f = hir.func(e.func);
        (e.name.clone(), f.param_types().collect::<Vec<Ty>>(), f.ret)
    };
    let exports: Vec<_> = hir.exports.iter().map(export).collect();
    let runs = hir.runs.clone();
    let funcs = hir.funcs.len();
    crate::mir::par::discard(hir, funcs);
    let made = project.link.as_ref().map(|link| &link.variables);
    let none = Default::default();
    let made = made.unwrap_or(&none);
    optimize::optimize(&mut mir, &mut roots, made, &mut t);
    let mut bytecode = match crate::bytecode::generate(&mir) {
        Ok(b) => b,
        Err(e) => {
            diags.push(Diagnostic::error("NSHS9001", e.0));
            return Err(diags);
        }
    };
    if project.link.is_some() {
        let of = |name: &str| {
            let runs = (runs.iter())
                .filter(|(file, _)| sources.file(*file).name == name)
                .map(|(_, ran)| ran.0)
                .collect();
            let mut imports: Vec<String> = Vec::new();
            for link in links.iter().filter(|l| l.from == name) {
                if !imports.contains(&link.to) {
                    imports.push(link.to.clone());
                }
            }
            (imports, runs)
        };
        bytecode.modules = (modules.into_iter())
            .map(|(name, number)| {
                let (imports, runs) = of(&name);
                crate::bytecode::LinkedModule {
                    name,
                    number,
                    imports,
                    runs,
                }
            })
            .collect();
    }
    t.lap("bytecode");
    let exports = (exports.into_iter().zip(roots))
        .map(|((name, params, ret), root)| ExportInfo {
            name,
            func: root.0,
            params,
            ret,
        })
        .collect();
    Ok(Compiled {
        bytecode,
        mir,
        exports,
        warnings: diags,
    })
}
