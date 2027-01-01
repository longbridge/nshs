//! What a compilation is given besides the source: the settings of a
//! project, the embedder's hooks and the record of what is read.

/// A project's module settings (a `tsconfig.json`'s, see `nshs check
/// --tsconfig`): where bare module names resolve and which declaration
/// files are global.
#[derive(Debug, Clone, Default)]
pub struct Project {
    /// `compilerOptions.paths`: a pattern with at most one `*` and the
    /// files it maps to (paths with the same `*`), as tsc resolves them:
    /// an exact pattern first, else the one with the longest prefix.
    pub paths: Vec<(String, Vec<String>)>,
    /// Declaration files whose declarations are global (a `tsconfig.json`'s
    /// `files`), and those they name in `/// <reference path="..." />`.
    pub global_files: Vec<String>,
    /// Modules the embedder registered that are the web's (`fetch`'s, say):
    /// a value of type `any` given to their functions is converted to the
    /// type they take, as in a browser and as by its global files. Its other
    /// modules throw a `TypeError` for a value of another type.
    pub web_modules: Vec<String>,
    /// `compilerOptions.jsxImportSource`: the module whose `jsx-runtime`
    /// gives the type of JSX elements (`JSX.Element`); without it, the
    /// global `JSX` namespace's.
    pub jsx_import_source: Option<String>,
    /// `compilerOptions.skipLibCheck`: errors in declaration files are not
    /// reported by `check_project` (their declarations are still used).
    pub skip_lib_check: bool,
    /// The embedder's transforms of each source file's AST (see
    /// [`crate::syntax::SyntaxTransform`]), in order.
    pub transforms: Transforms,
    /// The embedder's modules for imported files that are not TypeScript
    /// (assets: `import icon from "./icon.svg"`), as a bundler gives them.
    pub file_modules: FileModules,
    /// The embedder's way to find modules, before the disk is looked at.
    pub resolver: Resolver,
    /// Told what a compilation reads (see [`Inputs`]).
    pub inputs: Inputs,
    /// Set for a program that others can go on from while it runs (see
    /// [`Linking`]).
    pub link: Option<std::sync::Arc<Linking>>,
}

/// A program that others can go on from: its functions, classes and
/// variables have keys, and the code of each module runs once in it and
/// those that go on from it. Such a program has all modules of the running
/// one, whose values it takes over, and others; a changed module is another
/// one, with a name of its own ([`Linking::versions`]), beside the old one.
///
/// The root of such a program may import modules and nothing else: it is not
/// the same in the two.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Linking {
    /// The numbers of the modules of the running program
    /// ([`crate::bytecode::Program::modules`]).
    pub modules: Vec<(String, u32)>,
    /// The order of the fields of its object literal classes, by class key.
    pub shapes: crate::diagnostics::map::HashMap<u64, Vec<String>>,
    /// The keys of its variables, without those of the constants it does not
    /// make: a program going on from it makes these, whether it reads them
    /// or not, for their values are there.
    pub variables: crate::diagnostics::map::HashSet<u64>,
    /// What the modules a module imports are, by the name they resolve to:
    /// those of `versions` for the modules in it, else `current`.
    pub current: Versions,
    pub versions: crate::diagnostics::map::HashMap<String, Versions>,
}

/// The names of the modules a module imports, by the names they resolve to.
pub type Versions = crate::diagnostics::map::HashMap<String, String>;

impl Linking {
    /// That of a program going on from `running`.
    pub fn from(running: &crate::bytecode::Program) -> Self {
        let shapes = (running.classes.unpack_all())
            .filter(|c| {
                matches!(
                    c.kind,
                    crate::mir::ClassKind::ObjectLiteral | crate::mir::ClassKind::Tuple
                )
            })
            .map(|c| (c.key, c.fields.iter().map(|f| f.0.to_string()).collect()))
            .collect();
        Self {
            modules: (running.modules.iter())
                .map(|m| (m.name.clone(), m.number))
                .collect(),
            shapes,
            variables: (running.global_keys.iter().copied())
                .filter(|k| *k != 0)
                .collect(),
            ..Self::default()
        }
    }

    /// The module that `importer` imports where it names `target`.
    pub(crate) fn version(&self, importer: &str, target: &str) -> Option<&String> {
        (self.versions.get(importer))
            .unwrap_or(&self.current)
            .get(target)
    }

    /// The number of module `path`, `used` being taken by the others.
    pub(crate) fn number(&self, path: &str, used: &[u32]) -> u32 {
        if let Some((_, n)) = self.modules.iter().find(|(p, _)| p == path) {
            return *n;
        }
        let known = self.modules.iter().map(|(_, n)| *n);
        known.chain(used.iter().copied()).max().unwrap_or(0) + 1
    }
}

/// What a compilation read from disk, for a cache of its result to tell
/// whether it is still right: recorded when there is a list.
#[derive(Clone, Debug, Default)]
pub struct Inputs(pub Option<std::sync::Arc<std::sync::Mutex<Vec<Input>>>>);

/// See [`Inputs`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    /// A file of this path had this text (or [`Project::file_modules`] gave
    /// this for it).
    Read(String, String),
    /// There was no file of this path.
    Missing(String),
}

impl Inputs {
    pub(crate) fn add(&self, input: impl FnOnce() -> Input) {
        if let Some(list) = &self.0 {
            list.lock().expect("the inputs").push(input());
        }
    }

    pub(crate) fn is_file(&self, path: &str, resolver: &Resolver) -> bool {
        if resolver.0.as_ref().is_some_and(|r| r.has(path)) {
            return true;
        }
        let found = std::path::Path::new(path).is_file();
        if !found {
            self.add(|| Input::Missing(path.to_owned()));
        }
        found
    }
}

/// Finds modules (see [`Project::resolver`]).
pub trait Resolve: Send + Sync {
    /// The path of the module that `specifier` names in module `importer`;
    /// `None` to find it as tsc does.
    fn resolve(&self, importer: &str, specifier: &str) -> Option<String> {
        let _ = (importer, specifier);
        None
    }

    /// Whether [`Project::file_modules`] has a file `path`, which need not
    /// be on disk.
    fn has(&self, path: &str) -> bool {
        let _ = path;
        false
    }
}

/// The [`Project::resolver`].
#[derive(Clone, Default)]
pub struct Resolver(pub Option<std::sync::Arc<dyn Resolve>>);

impl std::fmt::Debug for Resolver {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() {
            "Resolver(..)"
        } else {
            "Resolver(none)"
        })
    }
}

/// The [`Project::file_modules`]: given an imported file's resolved path,
/// the TypeScript source of its module, or `None` to read the file as a
/// module.
#[derive(Clone, Default)]
#[allow(clippy::type_complexity)]
pub struct FileModules(pub Option<std::sync::Arc<dyn Fn(&str) -> Option<String> + Send + Sync>>);

impl std::fmt::Debug for FileModules {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(if self.0.is_some() {
            "FileModules(..)"
        } else {
            "FileModules(none)"
        })
    }
}

/// The [`Project::transforms`].
#[derive(Clone, Default)]
pub struct Transforms(pub Vec<std::sync::Arc<dyn crate::syntax::SyntaxTransform>>);

impl std::fmt::Debug for Transforms {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Transforms({})", self.0.len())
    }
}
