//! Lowering from the oxc AST to the nshs AST.
//!
//! This is where syntax that nshs rejects is reported: features that are
//! unsupported by design get `NSHS1xxx` codes, features that are planned but
//! not implemented yet get [`codes::NOT_IMPLEMENTED`].

mod class;
mod declarations;
mod expr;
mod function;
mod jsx;
mod localkeys;
mod localmixins;
mod locals;
mod module;
mod names;
mod pattern;
mod proto;
mod shadows;
pub(crate) mod statics;
mod stmt;
mod types;
mod vars;

use std::collections::HashMap;

use crate::{
    diagnostics::{codes, Diagnostic, Diagnostics, FileId, Span},
    syntax::ast::*,
};

pub(crate) struct Lowerer {
    file: FileId,
    pub(crate) diags: Diagnostics,
    /// Names listed in `export { ... }`.
    export_names: Vec<String>,
    /// The qualified name of the namespace being lowered (empty outside).
    ns: String,
    namespaces: Vec<String>,
    stmt_ns: Vec<(usize, String)>,
    ns_exports: Vec<String>,
    name_aliases: Vec<NameAlias>,
    /// Classes and types declared inside functions and blocks, hoisted to
    /// module items.
    hoisted: Vec<Item>,
    /// The classes of the generic functions declared by statements (see
    /// `function::hoist_capturing`).
    early: std::collections::HashSet<String>,
    local_count: usize,
    /// The static members of the local classes, by the variables with them.
    static_sets: HashMap<String, statics::StaticSet>,
    default_exports: Vec<(String, String)>,
    /// Overload signatures waiting for their implementation, by name.
    overloads: Vec<(String, OverloadSig)>,
    /// The declared types of the parameters whose signature is being
    /// lowered, by name (`(a: T, b: typeof a) => ...`).
    param_types: Vec<(String, TypeExpr)>,
    /// Lowering the body of a prototype method (`FnDecl::proto`): `this`
    /// (also in arrow functions inside) reads its parameter `this`.
    this_param: bool,
    /// Lowering the body of a function that is no declaration at the top
    /// level: the type of its `this` parameter, and whether it uses it.
    fn_this: Option<(TypeExpr, bool)>,
    /// In a constructor (and arrow functions there), where `new.target` is a
    /// class: the name of its own.
    in_ctor: Option<String>,
    /// The same for the function body lowered next.
    ctor_body: Option<String>,
    /// See `Module::receivers`.
    receivers: bool,
    /// See `Module::calls_values`.
    calls_values: bool,
    /// Lowering a function that is a property of an object literal, whose
    /// `this` is the object.
    of_object: bool,
    /// The type of `this` in the function being lowered, if it declares none:
    /// `any` for one assigned to a member (`o.f = function () { ... }`), the
    /// class for a method of its prototype.
    given_this: Option<TypeExpr>,
    /// Lowering a description of a property (`Object.defineProperty(o, "x",
    /// { get() { ... } })`), whose functions' `this` is an `any` value.
    describes: bool,
    /// Whether such a function used it: as the variable `#this`, which
    /// `Lowerer::described_call` declares.
    described: bool,
    /// The name an expression gives the class it is, of a property or a
    /// variable (`{ k: class {} }`).
    class_name: Option<String>,
    /// Lowering a function declared inside a function.
    local_fn: bool,
    /// In static members of a class, where `this` is the class.
    static_this: bool,
    /// Whether there was such a `this`.
    static_this_used: bool,
    /// `X.prototype.m = f;` at the top level: `f`, `X`, `m` and the span.
    proto_aliases: Vec<(String, String, String, oxc_span::Span)>,
    /// Offsets of the `void` that stands for `keyof` in a value-level
    /// mapped expression (see `mapped_rewrites`).
    pub(crate) mapped_keyof: Vec<u32>,
    /// What the declarations inside functions and blocks are called.
    locals: locals::Locals,
    vars: vars::Vars,
    /// Lowering a declaration file (`.d.ts`): every declaration is ambient.
    pub(crate) ambient_file: bool,
    /// The module's `file:` URL (`import.meta.url`).
    pub(crate) module_url: String,
    /// Depth of `declare namespace` / `declare module` blocks being lowered.
    declare_depth: u32,
    /// Lowering the members of an ambient class.
    ambient_class: bool,
    /// Signatures of ambient functions (`declare function f(): T;`) waiting
    /// for the end of their overload group: the name, whether exported, and
    /// the signature (see `flush_ambient_fns`).
    ambient_fns: Vec<(Ident, bool, OverloadSig)>,
    /// See `Module::ambient_modules`.
    ambient_modules: Vec<(String, String)>,
    /// See `Module::generic_ctors`.
    generic_ctors: bool,
    /// See `Module::mixed_bases`.
    mixed_bases: Vec<MixedBase>,
    /// See `Module::global`.
    global: GlobalDecls,
    /// See `Module::augmentations`.
    augmentations: Vec<(String, String)>,
    /// Import types (`import("m").T`) are references through a hidden
    /// namespace import of the module: the module namespace importing,
    /// the specifier, the alias and the span of the first use.
    import_types: Vec<(String, String, String, Span)>,
    /// The names of those a value uses, whose module runs, and whether only
    /// `import("m")` does.
    import_values: HashMap<String, bool>,
    /// The type `this` denotes in the class or interface being lowered:
    /// the class or interface itself (`this` types are not polymorphic).
    this_type: Option<TypeExpr>,
    /// tsconfig `jsxImportSource`: JSX element types come from its
    /// `jsx-runtime` module (see `jsx_element_type`).
    pub(crate) jsx_import_source: Option<String>,
    /// The file has top-level imports or exports (it is a module, not a
    /// script).
    module_file: bool,
}

impl Lowerer {
    pub(crate) fn new(file: FileId) -> Self {
        Self {
            file,
            diags: Diagnostics::new(),
            export_names: Vec::new(),
            ns: String::new(),
            namespaces: Vec::new(),
            stmt_ns: Vec::new(),
            ns_exports: Vec::new(),
            name_aliases: Vec::new(),
            hoisted: Vec::new(),
            early: Default::default(),
            local_count: 0,
            static_sets: HashMap::new(),
            default_exports: Vec::new(),
            overloads: Vec::new(),
            param_types: Vec::new(),
            this_param: false,
            fn_this: None,
            in_ctor: None,
            ctor_body: None,
            receivers: false,
            calls_values: false,
            of_object: false,
            given_this: None,
            describes: false,
            described: false,
            class_name: None,
            local_fn: false,
            static_this: false,
            static_this_used: false,
            proto_aliases: Vec::new(),
            mapped_keyof: Vec::new(),
            locals: locals::Locals::default(),
            vars: vars::Vars::default(),
            ambient_file: false,
            module_url: String::new(),
            declare_depth: 0,
            ambient_class: false,
            ambient_fns: Vec::new(),
            ambient_modules: Vec::new(),
            generic_ctors: false,
            mixed_bases: Vec::new(),
            global: GlobalDecls::default(),
            augmentations: Vec::new(),
            import_types: Vec::new(),
            import_values: HashMap::new(),
            this_type: None,
            jsx_import_source: None,
            module_file: false,
        }
    }

    fn span(&self, s: oxc_span::Span) -> Span {
        Span::new(self.file, s.start, s.end)
    }

    fn not_implemented_at(&mut self, what: &str, span: Span) {
        self.diags.push(
            Diagnostic::error(
                codes::NOT_IMPLEMENTED,
                format!("{what} is not implemented yet"),
            )
            .with_span(span),
        );
    }

    fn not_implemented(&mut self, what: &str, s: oxc_span::Span) {
        self.diags.push(
            Diagnostic::error(
                codes::NOT_IMPLEMENTED,
                format!("{what} is not implemented yet"),
            )
            .with_span(self.span(s)),
        );
    }

    fn unsupported(&mut self, code: &'static str, msg: &str, help: &str, s: oxc_span::Span) {
        self.diags.push(
            Diagnostic::error(code, msg.to_string())
                .with_span(self.span(s))
                .with_help(help.to_string()),
        );
    }

    fn ident(&self, name: &str, s: oxc_span::Span) -> Ident {
        Ident {
            name: name.to_string(),
            span: self.span(s),
        }
    }

    /// A name that refers to something, or a dotted one starting with such:
    /// of a local class or type, with its namespace (see `locals`).
    fn reference(&self, name: &str, s: oxc_span::Span) -> Ident {
        let mut ident = self.ident(name, s);
        if let Some(ns) = self.locals.namespace_at(s.start) {
            ident.name = format!("{ns}.{name}");
        }
        ident
    }
}

trait IntoOxcSpan {
    fn into_oxc(self) -> oxc_span::Span;
}

impl IntoOxcSpan for Span {
    fn into_oxc(self) -> oxc_span::Span {
        oxc_span::Span::new(self.start, self.end)
    }
}
