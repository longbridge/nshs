//! The nshs AST.
//!
//! It only represents constructs that nshs supports; everything else is
//! rejected with a diagnostic while lowering from the oxc AST. Nodes own
//! their children, so later stages do not deal with arena lifetimes.

use crate::diagnostics::{FileId, Span};

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Module {
    pub file: FileId,
    pub items: Vec<Item>,
    /// Declarations inside `namespace N { ... }` are module items named
    /// `N.x`; this lists the namespaces (qualified names) and, for each
    /// statement item inside one, its item index and namespace.
    pub namespaces: Vec<String>,
    pub stmt_ns: Vec<(usize, String)>,
    /// The qualified names of the values a namespace exports (`N.f` for
    /// `namespace N { export function f() {} }`, nested namespaces too).
    /// The entry's exported declarations have no prefix.
    pub ns_exports: Vec<String>,
    /// `export default name`: namespace (empty at the top level), name.
    pub default_exports: Vec<(String, String)>,
    /// The files of the prelude (set by the driver).
    pub prelude_files: Vec<FileId>,
    /// How many of them, the first, are the prelude itself: the others are
    /// modules the host provides.
    pub prelude_parts: usize,
    /// Those of them whose functions throw for an argument of another type
    /// than theirs, where others convert it (see `types::builtin_args`).
    pub checking_files: Vec<FileId>,
    /// The global declaration files (a project's `files`): a module's own
    /// top-level declarations hide theirs.
    pub global_files: Vec<FileId>,
    /// Those of them the embedder registered: library code, as its modules
    /// (see `prelude_files`), whose names the program may still hide.
    pub host_globals: Vec<FileId>,
    /// The root file is a module (it imports or exports something): its
    /// top-level names are its own, not every file's.
    pub is_module: bool,
    /// Virtual TypeScript modules loaded by the driver: `(internal_ns,
    /// logical_name)`. Used by the type checker to enforce private native
    /// module visibility.
    pub virtual_modules: Vec<(String, String)>,
    /// Ambient modules (`declare module "name" { ... }`): the module name
    /// (a pattern with one `*` for wildcard modules) and the namespace its
    /// declarations are in. The driver resolves imports of the name to it.
    pub ambient_modules: Vec<(String, String)>,
    /// Module augmentations (`declare module "name" { ... }` in a module
    /// file): the module name and the namespace the declarations are in.
    /// The driver gives their interfaces to the module (see
    /// `Item::Interface`; they merge with its declarations).
    pub augmentations: Vec<(String, String)>,
    /// The files with augmentations and the namespaces of their modules:
    /// what an interface they add to another module names is looked up there
    /// (set by the driver).
    pub augmenting: Vec<(FileId, String)>,
    /// Functions a syntax transform made that stand for an expression of
    /// the source (nsh's JSX props as getters), by span: they keep the
    /// narrowing of the code around them (`c.icon ? <Icon name={c.icon} />
    /// : null` narrows `c.icon` in the getter, as tsc reads the source).
    pub narrowing_fns: Vec<Span>,
    /// Namespaces of the imported modules that do not run: imported for
    /// their types alone (set by the driver).
    pub types_only: Vec<String>,
    /// Namespaces of the imported modules that run at the start, in their
    /// order: those an `import` declaration or `export ... from` reaches
    /// (set by the driver).
    pub run_order: Vec<String>,
    /// How many of them run before each of `global_files`.
    pub globals_after: Vec<usize>,
    /// The modules only `import()` reaches, by their namespaces: each with
    /// what runs for it the first time, in order, itself last (set by the
    /// driver).
    pub lazy_modules: Vec<(String, Vec<String>)>,
    /// What `declare global { ... }` declares.
    pub global: GlobalDecls,
    /// The base classes written as calls (`extends Mixin(Base)`), which the
    /// driver finds (see its `mixins`).
    pub mixed_bases: Vec<MixedBase>,
    /// Whether it has a type with a generic construct signature (`new <T>(x:
    /// T) => Box<T>`): the driver then gives each generic class what makes
    /// its instances for one (see its `mixins`).
    pub generic_ctors: bool,
    /// Where one is no class known when the program is compiled (set by the
    /// driver).
    pub unknown_bases: Vec<Span>,
    /// Whether a function that is no declaration at the top level uses its
    /// `this` parameter: calls of functions with a receiver leave it where
    /// that function finds it (`__takeReceiver` of the prelude).
    pub receivers: bool,
    /// Whether variables with functions are called by `call`, `apply` or
    /// `bind`: the function may be a method of a built-in value
    /// (`const { slice } = ""; slice.call(x)`), which takes the receiver too.
    pub calls_values: bool,
    /// `import B = A.B` of namespaces' members.
    pub name_aliases: Vec<NameAlias>,
    /// The functions of the prelude's that are variables in this program,
    /// qualified: its own code uses the functions, which have other names
    /// (set by the driver, see its `globals`).
    pub replaced: Vec<String>,
    /// The functions of the prelude's namespaces that the program may assign
    /// and that cannot be variables (generic ones): their objects refuse it.
    pub refused: Vec<String>,
}

/// `import B = A.B`: another name for what a namespace has (or for the
/// namespace).
#[derive(Debug, Clone, PartialEq)]
pub struct NameAlias {
    /// The name declared, qualified.
    pub name: Ident,
    /// The namespace it is written in.
    pub ns: String,
    /// What it stands for, as written.
    pub target: Ident,
}

/// A base class written as a call.
#[derive(Debug, Clone, PartialEq)]
pub struct MixedBase {
    /// The name that stands for it as the base of the class.
    pub name: String,
    pub call: Expr,
}

/// What the program declares of the global scope, in `declare global`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GlobalDecls {
    /// The variables and functions, properties of `globalThis`: with their
    /// types, and the namespace these are written in.
    pub vars: Vec<(String, TypeExpr, String)>,
    /// The places of the names of the types, items of the module as others.
    pub types: Vec<Span>,
}

/// What follows the name of a function declared with a `this` parameter in
/// that of the one that is its value: without the parameter, `this` is what
/// its call leaves (`Module::receivers`).
pub const THIS_VALUE: &str = "#value";

/// The prefix of a name that stands for the function running a module that
/// `import()` names, before the hidden import's name.
pub const RUN_MODULE: &str = "#run:";

impl Module {
    /// A module of `file` without declarations.
    pub fn empty(file: FileId) -> Module {
        Module {
            file,
            ..Module::default()
        }
    }

    /// The namespace of an imported file's declarations (`#mK`), if it is
    /// one: its top-level names are `#mK.name`.
    pub fn module_ns(&self) -> Option<&str> {
        self.namespaces
            .first()
            .map(String::as_str)
            // (`#ma…`: of a `declare module` in the file.)
            .filter(|n| n.starts_with("#m") && !n.starts_with("#ma") && !n.contains('.'))
    }

    /// Puts the items of `other` (parsed in the same namespace, as with
    /// `parse_in(file, text, module_ns)`) before this module's.
    pub fn prepend(&mut self, other: Module) {
        let n = other.items.len();
        for (i, _) in &mut self.stmt_ns {
            *i += n;
        }
        let mut stmt_ns = other.stmt_ns;
        stmt_ns.append(&mut self.stmt_ns);
        self.stmt_ns = stmt_ns;
        let mut items = other.items;
        items.append(&mut self.items);
        self.items = items;
        for ns in other.namespaces {
            if !self.namespaces.contains(&ns) {
                self.namespaces.push(ns);
            }
        }
        self.ns_exports.extend(other.ns_exports);
        self.name_aliases.extend(other.name_aliases);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Function(FnDecl),
    Class(ClassDecl),
    Interface(InterfaceDecl),
    /// `type Name<T> = Type;`
    TypeAlias {
        name: Ident,
        type_params: Vec<TypeParam>,
        ty: TypeExpr,
        span: Span,
    },
    /// A top-level statement; these run in order when the module is loaded.
    Stmt(Stmt),
    /// `import { a, b as c } from "source";`
    Import(ImportDecl),
    /// `export { a as b }`, `export { a } from "source"`, `export * [as ns]
    /// from "source"`.
    Export(ExportDecl),
    /// `enum Name { A, B = 2 }` (also `const enum`).
    Enum(EnumDecl),
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumDecl {
    pub name: Ident,
    /// Members and their initializers.
    pub members: Vec<(Ident, Option<Expr>)>,
    pub exported: bool,
    pub span: Span,
}

/// A function declared in a declaration file (`.d.ts`): `declare function
/// f(...): T;` or `export function f(...): T;` inside `declare module "m"`.
#[derive(Debug, Clone, PartialEq)]
pub struct DeclaredFn {
    pub module: Option<String>,
    pub name: Ident,
    pub params: Vec<Param>,
    pub ret: TypeExpr,
    pub span: Span,
}

/// A class declared in a declaration file: a host class with an optional
/// constructor and methods.
#[derive(Debug, Clone, PartialEq)]
pub struct DeclaredClass {
    pub module: Option<String>,
    pub name: Ident,
    pub ctor: Option<Vec<Param>>,
    pub methods: Vec<DeclaredFn>,
    pub span: Span,
}

/// An item of a declaration file.
#[derive(Debug, Clone, PartialEq)]
pub enum Declared {
    Fn(DeclaredFn),
    Class(DeclaredClass),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportDecl {
    /// The module specifier, e.g. `host:math` or `./util`.
    pub source: String,
    pub source_span: Span,
    pub names: Vec<ImportName>,
    /// `import d from "..."`: the local name of the default export.
    pub default: Option<Ident>,
    /// `import * as m from "..."`
    pub namespace: Option<Ident>,
    /// The namespace of the importing code (see `Module::namespaces`).
    pub ns: String,
    /// For an imported TS file: the namespace its declarations were
    /// placed in (set by the driver, which loads the file).
    pub module_ns: Option<String>,
    /// It names types alone (`import type`): the module is not run for it.
    pub type_only: bool,
    /// It is of an `import()`: the module runs when that does.
    pub dynamic: bool,
    pub span: Span,
}

/// One imported name: `imported` or `imported as local`.
#[derive(Debug, Clone, PartialEq)]
pub struct ImportName {
    pub imported: Ident,
    pub local: Ident,
}

/// `export { a, b as c }`, `export { a, b as c } from "./m"`,
/// `export * from "./m"`, or `export * as ns from "./m"`.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportDecl {
    /// Source module specifier (`None` for local `export { ... }`).
    pub source: Option<String>,
    pub source_span: Span,
    /// Named specifiers: `(local_or_imported, exported)`.
    pub names: Vec<ExportName>,
    /// `export * from "..."` (`Some(None)`) or `export * as ns from "..."`
    /// (`Some(Some(ns))`).
    pub all: Option<Option<Ident>>,
    /// The namespace of the exporting module (`""` at root, `"#mK"` in
    /// imported files).
    pub ns: String,
    /// For a re-export from a TS file: the target file's namespace (set by
    /// the driver).
    pub module_ns: Option<String>,
    /// It names types alone (`export type`): the module is not run for it.
    pub type_only: bool,
    pub span: Span,
}

/// One exported name: `local` or `local as exported`.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportName {
    pub local: Ident,
    pub exported: Ident,
}

/// The prefix of a name in synthesized code that refers to a top-level
/// prelude declaration whatever user code declares (see [`Ident::prelude`]).
pub const PRELUDE_REF: &str = "#prelude.";

/// As [`PRELUDE_REF`], for a top-level declaration of the root module.
pub const ROOT_REF: &str = "#root.";

/// As [`PRELUDE_REF`], for a property of the global object (a global file's
/// declaration, the prelude's or the host's).
pub const GLOBAL_REF: &str = "#globalThis.";

/// The namespace of the global files' top-level code (declaration files,
/// scripts the embedder registered). As the prelude's, its declarations keep
/// their plain names; one that the root module declares or imports too is at
/// `#global.<name>`, for the other files.
pub const GLOBAL_NS: &str = "#global";

pub use crate::diagnostics::names::CALL_MEMBER;

/// The name of a generic function that is a value without one.
pub const GENERIC_VALUE: &str = "#generic";

/// The method that a generic function capturing variables is, of the object
/// its name is of.
pub const CALL_METHOD: &str = "#call";

/// What follows a local class's name in that of the class of the object with
/// its static members (see [`Statics`]).
pub const STATICS_CLASS: &str = "#static";

/// How the implicit type parameter of a local class or generic function
/// starts that is the type of a variable around it: its name and place
/// follow (`typeof x#12`).
pub const TYPEOF: &str = "typeof ";

/// The constant holding `this` in the methods of a local class which have
/// functions with their own `this` (that read what the class captures).
pub const CLASS_THIS: &str = "#class this";

/// Before the name of a constant: the member it names (`[key]: 1`).
pub const COMPUTED_KEY: &str = "@@key:";

/// The type of `let x!: T;` (a definite assignment assertion): `#definite<T>`,
/// `T` (a local variable holds `T | undefined`, checked when read before an
/// assignment is known).
pub const DEFINITE_TYPE: &str = "#definite";

/// A function type of several call signatures (`{ (a: A): B; (c: C): D }`)
/// is `#overloads<(a: A) => B, (c: C) => D>`.
pub const OVERLOADS_TYPE: &str = "#overloads";

#[derive(Debug, Clone, PartialEq)]
pub struct Ident {
    pub name: String,
    pub span: Span,
}

/// The prelude's function that makes the strings a tagged template passes:
/// once for each such expression of a program.
pub const TEMPLATE_STRINGS: &str = "__templateStrings";

impl Ident {
    /// An identifier for the prelude's top-level declaration `name`, for
    /// code the compiler synthesizes (user code may shadow `name`).
    pub fn prelude(name: &str, span: Span) -> Ident {
        Ident {
            name: format!("{PRELUDE_REF}{name}"),
            span,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FnDecl {
    pub name: Ident,
    pub type_params: Vec<TypeParam>,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
    /// Overload signatures written before the implementation (`function
    /// f(x: number): number;`); callers see these instead of the
    /// implementation's own signature.
    pub overloads: Vec<OverloadSig>,
    pub body: Block,
    pub exported: bool,
    /// `function*`: `ret` is `Generator<T>`.
    pub generator: bool,
    /// `async function`: `ret` is `Promise<T>`.
    pub is_async: bool,
    /// The last parameter is a rest parameter `...xs` used only as `for
    /// (... of xs)` (at least once) and `xs.length`, not assigned, shadowed
    /// or referenced from a nested function: a call with a fixed number of
    /// arguments may use a version with one parameter per argument and the
    /// loops unrolled (see `types` `restspec`).
    pub rest_unrollable: bool,
    /// A function of a native module declared in the prelude (`declare
    /// module "native:m" { export function f<T>(x: T): T; }`): the module
    /// and the exported name. It has no body; calls are the module's
    /// primitive, with the types written here. The function is named
    /// `native:m#f`.
    pub native: Option<(String, String)>,
    /// A method given to a built-in type by `X.prototype.m = function (this:
    /// T, ...) { ... };` at the top level: `X` and `m`. Parameter 0 is the
    /// receiver, named `#this` (`this` in the body reads it); calls
    /// `x.m(...)` on a value of the type `X` denotes call this function,
    /// named `X#prototype#m`.
    pub proto: Option<(String, String)>,
    pub span: Span,
}

/// An overload signature of a function or method.
#[derive(Debug, Clone, PartialEq)]
pub struct OverloadSig {
    pub type_params: Vec<TypeParam>,
    pub params: Vec<Param>,
    pub ret: TypeExpr,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterfaceDecl {
    pub name: Ident,
    pub type_params: Vec<TypeParam>,
    /// Base interfaces and their type arguments.
    pub extends: Vec<(Ident, Vec<TypeExpr>)>,
    pub members: Vec<MemberSig>,
    pub span: Span,
}

/// A member of an interface or object type literal.
#[derive(Debug, Clone, PartialEq)]
pub enum MemberSig {
    Property {
        name: Ident,
        ty: TypeExpr,
        readonly: bool,
        /// `x?: T`
        optional: bool,
    },
    Method {
        name: Ident,
        type_params: Vec<TypeParam>,
        params: Vec<Param>,
        ret: TypeExpr,
    },
    /// `new (...params): Ret`
    Ctor {
        params: Vec<Param>,
        ret: TypeExpr,
        span: Span,
    },
    /// `[key: string]: T` with other members: the type of the properties
    /// the type does not declare, read by name.
    Index(TypeExpr),
}

/// A type parameter `T` or `T extends Constraint`.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeParam {
    pub name: Ident,
    pub constraint: Option<TypeExpr>,
    /// `T = Default`
    pub default: Option<TypeExpr>,
    /// Not written: the type parameter of this name of the generic function
    /// or class around a local declaration. Its default is that parameter,
    /// and it is neither given nor inferred.
    pub implicit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Public,
    Protected,
    Private,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClassDecl {
    pub name: Ident,
    pub type_params: Vec<TypeParam>,
    /// The base class and its type arguments.
    pub extends: Option<(Ident, Vec<TypeExpr>)>,
    /// Implemented interfaces and their type arguments.
    pub implements: Vec<(Ident, Vec<TypeExpr>)>,
    pub is_abstract: bool,
    pub fields: Vec<FieldDecl>,
    pub methods: Vec<MethodDecl>,
    /// The type of its index signature (`[key: string]: T`). (That of the
    /// static members is the field [`STATIC_INDEX`].)
    pub index: Option<TypeExpr>,
    pub ctor: Option<CtorDecl>,
    /// `static { ... }` blocks, each with the number of fields declared
    /// before it (static initialization runs in declaration order).
    pub static_blocks: Vec<(usize, Block)>,
    pub exported: bool,
    /// For a class declared inside a function: the names it refers to that
    /// it does not declare itself (variables it may capture).
    pub captures: Vec<String>,
    /// Those of them that are assigned somewhere (or have the name of such a
    /// variable): what the class captures is then the variable, not its value.
    pub reassigned: Vec<String>,
    /// The object with its static members, for one with some that is
    /// declared inside a function.
    pub statics: Option<Statics>,
    pub span: Span,
}

/// The hidden static field with the properties a static index signature
/// covers, a dictionary.
pub const STATIC_INDEX: &str = "#index";

/// The object with the static members of a class declared in a function: each
/// run of that has its own.
#[derive(Debug, Clone, PartialEq)]
pub struct Statics {
    /// The variable that has it, declared next to the class.
    pub object: String,
    /// The class of the object, as names that refer to it are written.
    pub class: Ident,
    /// The members that are not public.
    pub hidden: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldDecl {
    pub name: Ident,
    pub ty: Option<TypeExpr>,
    pub init: Option<Expr>,
    pub is_static: bool,
    pub readonly: bool,
    /// `x?: T`: the field may be left `null`.
    pub optional: bool,
    /// `x!: T` (or `declare x: T`): not checked for initialization.
    pub definite: bool,
    /// `declare x: T`, or of an interface merged with the class: objects
    /// have the property once it is set.
    pub declared: bool,
    pub access: Access,
    pub span: Span,
}

/// The function that counts what runs, calls of which a transform (nsh's) adds
/// for coverage: as statements, and before the value of an arrow function.
pub const COUNTER: &str = "__nsh_hit";

/// The name of `this` in the static members of a class: the class (that
/// they are called on, for an inherited method).
pub const STATIC_THIS: &str = "#static this";

/// The built-in constructors whose prototypes the prelude gives methods
/// (`Object`'s: all values have them, see `object_proto_call`). Those of a
/// class are found after its own (`Checker::class_proto_call`): only
/// programs using them have them.
pub(crate) const PROTO_CLASSES: [&str; 12] = [
    "String",
    "Number",
    "Boolean",
    "Array",
    "Object",
    "Set",
    "Generator",
    "Map",
    "WeakMap",
    "Uint8Array",
    "DataView",
    "__bigint",
];

/// The name of the class a member is of (`#p in o`: whether `o` is one).
pub const ENCLOSING_CLASS: &str = "#enclosing class";

#[derive(Debug, Clone, PartialEq)]
pub struct MethodDecl {
    pub name: Ident,
    /// Non-empty for generic methods.
    pub type_params: Vec<TypeParam>,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
    /// Overload signatures written before the method implementation.
    pub overloads: Vec<OverloadSig>,
    /// `None` for abstract methods.
    pub body: Option<Block>,
    pub is_static: bool,
    pub access: Access,
    /// `*m()`: `ret` is `Generator<T>`.
    pub generator: bool,
    /// `async m()`: `ret` is `Promise<T>`.
    pub is_async: bool,
    /// A static method using `this` ([`STATIC_THIS`]).
    pub static_this: bool,
    /// The decorator expressions (`@d(...)`), in source order. Only the
    /// prelude's `@operator(...)` is accepted (checked by the checker).
    pub decorators: Vec<Expr>,
    pub span: Span,
}

/// A constructor parameter; `property` is set for parameter properties
/// such as `constructor(public x: number)`.
#[derive(Debug, Clone, PartialEq)]
pub struct CtorParam {
    pub param: Param,
    pub property: Option<(Access, bool)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CtorDecl {
    pub params: Vec<CtorParam>,
    /// Overload signatures written before the constructor implementation.
    pub overloads: Vec<OverloadSig>,
    pub body: Block,
    pub access: Access,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: Ident,
    pub ty: Option<TypeExpr>,
    /// `x?: T`: the argument may be omitted (it is then `undefined`).
    pub optional: bool,
    /// `x = value`: the value used when the argument is omitted.
    pub default: Option<Expr>,
    /// `...xs: T[]`: receives the remaining arguments as an array.
    pub rest: bool,
    /// A destructured parameter (its name is then internal).
    pub pattern: Option<Pattern>,
    pub span: Span,
}

/// How many arguments a function of `params` needs: those up to the last
/// without a default value that is not optional.
pub fn required_params(params: &[Param]) -> usize {
    let optional = |p: &Param| p.optional || p.default.is_some() || p.rest;
    let last = params.iter().rposition(|p| !optional(p));
    last.map_or(0, |i| i + 1)
}

/// The type `(params) => ret`; where a parameter without a type is, when
/// there is one.
pub fn function_type(params: Vec<Param>, ret: TypeExpr, span: Span) -> Result<TypeExpr, Span> {
    let rest = params.last().is_some_and(|p| p.rest);
    let required = required_params(&params);
    let types = params.into_iter().map(|p| {
        let ty = p.ty.ok_or(p.span)?;
        if !p.optional && p.default.is_none() {
            return Ok(ty);
        }
        let span = ty.span();
        let undefined = TypeExpr::Named(Ident {
            name: "undefined".into(),
            span,
        });
        Ok(TypeExpr::Union(vec![ty, undefined], span))
    });
    Ok(TypeExpr::Func {
        params: types.collect::<Result<_, _>>()?,
        required,
        rest,
        ret: Box::new(ret),
        span,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeExpr {
    /// A named type: keywords (`number`, `boolean`, ...) are lowered to
    /// their names as well.
    Named(Ident),
    /// `T[]`
    Array(Box<TypeExpr>, Span),
    /// `readonly T[]` (the element type)
    ReadonlyArray(Box<TypeExpr>, Span),
    /// `Name<A, B>`
    Generic {
        name: Ident,
        args: Vec<TypeExpr>,
        span: Span,
    },
    /// `{ x: number; f(a: i32): void }`
    Object(Vec<MemberSig>, Span),
    /// `A | B`
    Union(Vec<TypeExpr>, Span),
    /// `A & B`.
    Intersection(Vec<TypeExpr>, Span),
    /// `(a: A, b: B) => R` (optional parameters, those from `required` on,
    /// have type `T | undefined`; with `rest`, the last parameter is a rest
    /// parameter). `<T>(a: T) => R` is an object type with the generic
    /// method [`CALL_METHOD`].
    Func {
        params: Vec<TypeExpr>,
        required: usize,
        rest: bool,
        ret: Box<TypeExpr>,
        span: Span,
    },
    /// `"a"`, `1`, `true` (literal types).
    Literal(LitType, Span),
    /// A type already resolved by the checker (a `Ty` handle), in code the
    /// checker generates.
    Internal(u32, Span),
    /// `[abstract] new (...params) => ret`
    Ctor {
        params: Vec<TypeExpr>,
        ret: Box<TypeExpr>,
        rest: bool,
        is_abstract: bool,
        span: Span,
    },
    /// `[A, B?, ...C]`
    Tuple(Vec<TupleElem>, Span),
    /// `keyof T`
    KeyOf(Box<TypeExpr>, Span),
    /// `typeof name` (a dotted name).
    TypeOf(Ident),
    /// `typeof name<A, B>` (TS 4.7 instantiation type query).
    TypeOfGeneric {
        name: Ident,
        args: Vec<TypeExpr>,
        span: Span,
    },
    /// `T[K]`
    Index {
        object: Box<TypeExpr>,
        index: Box<TypeExpr>,
        span: Span,
    },
    /// `C extends E ? T : F`
    Conditional {
        check: Box<TypeExpr>,
        extends: Box<TypeExpr>,
        then: Box<TypeExpr>,
        else_: Box<TypeExpr>,
        span: Span,
    },
    /// `{ [K in Keys as NewKey]: V }`, with `?` (`Some(true)`), `-?`
    /// (`Some(false)`) and `readonly` / `-readonly` modifiers.
    Mapped {
        param: Ident,
        keys: Box<TypeExpr>,
        as_name: Option<Box<TypeExpr>>,
        value: Box<TypeExpr>,
        optional: Option<bool>,
        span: Span,
    },
    /// `` `prefix_${T}_suffix` ``
    TemplateLiteral {
        quasis: Vec<String>,
        types: Vec<TypeExpr>,
        span: Span,
    },
    /// `infer U` or `infer U extends C` inside a conditional type's `extends`.
    Infer {
        name: Ident,
        constraint: Option<Box<TypeExpr>>,
        span: Span,
    },
    /// `x is T`, `asserts x is T`, or `asserts cond` return type predicate.
    Predicate(Box<TypePredicate>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypePredicate {
    /// Parameter name (or `"this"`).
    pub param: Ident,
    /// `None` for `asserts cond`.
    pub ty: Option<TypeExpr>,
    pub asserts: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TupleElem {
    Required(TypeExpr),
    Optional(TypeExpr),
    Rest(TypeExpr),
}

impl TupleElem {
    pub fn ty(&self) -> &TypeExpr {
        match self {
            TupleElem::Required(t) | TupleElem::Optional(t) | TupleElem::Rest(t) => t,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LitType {
    Str(String),
    Num(f64),
    Bool(bool),
}

impl TypeExpr {
    pub fn span(&self) -> Span {
        match self {
            TypeExpr::Named(id) => id.span,
            TypeExpr::TypeOf(id) => id.span,
            TypeExpr::TypeOfGeneric { span, .. }
            | TypeExpr::Literal(_, span)
            | TypeExpr::Internal(_, span)
            | TypeExpr::Tuple(_, span)
            | TypeExpr::KeyOf(_, span)
            | TypeExpr::Index { span, .. }
            | TypeExpr::Conditional { span, .. }
            | TypeExpr::Mapped { span, .. }
            | TypeExpr::TemplateLiteral { span, .. }
            | TypeExpr::Infer { span, .. } => *span,
            TypeExpr::Predicate(p) => p.span,
            TypeExpr::Array(_, span)
            | TypeExpr::ReadonlyArray(_, span)
            | TypeExpr::Generic { span, .. }
            | TypeExpr::Object(_, span)
            | TypeExpr::Func { span, .. }
            | TypeExpr::Ctor { span, .. }
            | TypeExpr::Union(_, span)
            | TypeExpr::Intersection(_, span) => *span,
        }
    }
}

/// The statements of a block, shared by the clones of what they are in (the
/// checker clones a generic class or function for each instance): changing
/// them copies them first.
#[derive(Clone, PartialEq, Default)]
pub struct Stmts(std::sync::Arc<Vec<Stmt>>);

impl std::fmt::Debug for Stmts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl From<Vec<Stmt>> for Stmts {
    fn from(stmts: Vec<Stmt>) -> Self {
        Self(stmts.into())
    }
}

impl std::ops::Deref for Stmts {
    type Target = Vec<Stmt>;
    fn deref(&self) -> &Vec<Stmt> {
        &self.0
    }
}

impl std::ops::DerefMut for Stmts {
    fn deref_mut(&mut self) -> &mut Vec<Stmt> {
        std::sync::Arc::make_mut(&mut self.0)
    }
}

impl IntoIterator for Stmts {
    type Item = Stmt;
    type IntoIter = std::vec::IntoIter<Stmt>;
    fn into_iter(self) -> Self::IntoIter {
        std::sync::Arc::unwrap_or_clone(self.0).into_iter()
    }
}

impl<'a> IntoIterator for &'a Stmts {
    type Item = &'a Stmt;
    type IntoIter = std::slice::Iter<'a, Stmt>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

impl<'a> IntoIterator for &'a mut Stmts {
    type Item = &'a mut Stmt;
    type IntoIter = std::slice::IterMut<'a, Stmt>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    pub stmts: Stmts,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LetKind {
    Let,
    Const,
    /// `var`: scoped to the function (or module), like `let` otherwise.
    Var,
}

/// A destructuring pattern.
#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    /// A name being declared, or (in an assignment) any assignable
    /// expression.
    Target(Expr),
    /// `[a, , b = 1, ...rest]` (`None` for a hole).
    Array {
        elems: Vec<Option<PatElem>>,
        rest: Option<Box<Pattern>>,
        span: Span,
    },
    /// `{ a, b: renamed, c = 1, ...rest }`
    Object {
        props: Vec<(Ident, PatElem)>,
        rest: Option<Box<Pattern>>,
        span: Span,
    },
}

impl Pattern {
    /// Every name the pattern of a declaration declares, to `f`.
    pub fn each_name<'a>(&'a self, f: &mut dyn FnMut(&'a Ident)) {
        let (parts, rest): (Vec<&PatElem>, _) = match self {
            Pattern::Target(Expr {
                kind: ExprKind::Ident(name),
                ..
            }) => return f(name),
            Pattern::Target(_) => return,
            Pattern::Array { elems, rest, .. } => (elems.iter().flatten().collect(), rest),
            Pattern::Object { props, rest, .. } => (props.iter().map(|p| &p.1).collect(), rest),
        };
        for part in parts {
            part.pattern.each_name(f);
        }
        if let Some(rest) = rest {
            rest.each_name(f);
        }
    }
}

/// The name of a property in an object pattern that has a [`PatElem::key`].
pub const PATTERN_KEY: &str = "[key]";

/// An element of a pattern and its default value.
#[derive(Debug, Clone, PartialEq)]
pub struct PatElem {
    /// The key of an object pattern's `[key]: pattern`, when it is not known
    /// from how it is written (the property's name is then [`PATTERN_KEY`]).
    pub key: Option<Box<Expr>>,
    pub pattern: Pattern,
    pub default: Option<Expr>,
}

/// A clause of a `switch` statement (`test` is `None` for `default`).
#[derive(Debug, Clone, PartialEq)]
pub struct SwitchCase {
    pub test: Option<Expr>,
    pub body: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    Let {
        kind: LetKind,
        name: Ident,
        ty: Option<TypeExpr>,
        init: Option<Expr>,
    },
    Expr(Expr),
    Return(Option<Expr>),
    If {
        cond: Expr,
        then: Box<Stmt>,
        else_: Option<Box<Stmt>>,
    },
    While {
        cond: Expr,
        body: Box<Stmt>,
    },
    DoWhile {
        body: Box<Stmt>,
        cond: Expr,
    },
    For {
        init: Option<Box<Stmt>>,
        cond: Option<Expr>,
        update: Option<Expr>,
        body: Box<Stmt>,
    },
    Break(Option<Ident>),
    Continue(Option<Ident>),
    Block(Block),
    Labeled {
        label: Ident,
        body: Box<Stmt>,
    },
    /// A function declared inside a block or function.
    Function(FnDecl),
    /// A class declared inside a block or function: it is a module item
    /// named `qualified`; what refers to it here is written `name`.
    LocalClass {
        name: Ident,
        qualified: String,
        /// What the class uses of the code around it: the variables it
        /// captures (see `ClassDecl::captures`) and other local classes.
        uses: Vec<String>,
        /// The class it extends, as a name that refers to it.
        extends: Option<String>,
        /// Outer names assigned inside the class (boxed in the enclosing fn).
        assigns: Vec<String>,
    },
    /// A generic function or generic arrow function declared inside a block
    /// or function: hoisted to a module item named `qualified`, visible here
    /// as `name`.
    LocalGenericFn {
        name: Ident,
        qualified: String,
    },
    /// A type or enum declared inside a block or function: hoisted to a
    /// module item named `qualified`; what refers to it is written `name`.
    LocalType {
        name: Ident,
        qualified: String,
    },
    Throw(Expr),
    Try {
        body: Block,
        catch: Option<CatchClause>,
        finally: Option<Block>,
    },
    /// `const [a, b] = value` / `const { a, b } = value`
    LetPattern {
        kind: LetKind,
        pattern: Pattern,
        ty: Option<TypeExpr>,
        init: Expr,
    },
    /// `using x = init` or `await using x = init` (TS 5.2 explicit resource
    /// management).
    Using {
        name: Ident,
        ty: Option<TypeExpr>,
        init: Expr,
        is_async: bool,
    },
    /// `switch (disc) { case ...: ... }`
    Switch {
        disc: Expr,
        cases: Vec<SwitchCase>,
    },
    /// `for (const name in object) body`
    ForIn {
        kind: LetKind,
        name: Ident,
        object: Expr,
        body: Box<Stmt>,
    },
    /// `for [await] (const name of iterable) body`
    ForOf {
        kind: LetKind,
        name: Ident,
        iterable: Expr,
        body: Box<Stmt>,
        is_await: bool,
    },
    Empty,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

/// An entry in an object literal that contains computed property keys.
#[derive(Debug, Clone, PartialEq)]
pub enum ObjEntry {
    Named(Ident, Expr),
    Computed(Expr, Expr, EntryKind),
    Spread(Expr),
}

/// What the value of a computed entry is of its property (named ones are
/// `get#x` and `set#x`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Value,
    Getter,
    Setter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnaryOp {
    Neg,
    Plus,
    Not,
    BitNot,
    TypeOf,
    /// `delete obj.p`
    Delete,
    /// `void expr`: evaluates it, the value is `undefined`.
    Void,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Exp,
    Shl,
    Shr,
    UShr,
    BitAnd,
    BitOr,
    BitXor,
    /// `===`
    Eq,
    /// `!==`
    Ne,
    /// `==`: `===` once the operands are converted, where they may be of
    /// different kinds (`Checker::may_convert`).
    LooseEq,
    /// `!=`
    LooseNe,
    Lt,
    Le,
    Gt,
    Ge,
    /// `key in dict`
    In,
}

impl BinaryOp {
    pub fn is_comparison(self) -> bool {
        self.is_equality()
            || matches!(
                self,
                BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge
            )
    }

    /// `===`, `!==`, `==` or `!=`.
    pub fn is_equality(self) -> bool {
        matches!(
            self,
            BinaryOp::Eq | BinaryOp::Ne | BinaryOp::LooseEq | BinaryOp::LooseNe
        )
    }

    /// `===` for `==`, `!==` for `!=`, otherwise the operator itself.
    pub fn strict(self) -> BinaryOp {
        match self {
            BinaryOp::LooseEq => BinaryOp::Eq,
            BinaryOp::LooseNe => BinaryOp::Ne,
            op => op,
        }
    }

    pub fn is_bitwise(self) -> bool {
        matches!(
            self,
            BinaryOp::Shl
                | BinaryOp::Shr
                | BinaryOp::UShr
                | BinaryOp::BitAnd
                | BinaryOp::BitOr
                | BinaryOp::BitXor
        )
    }

    pub fn as_str(self) -> &'static str {
        match self {
            BinaryOp::Add => "+",
            BinaryOp::Sub => "-",
            BinaryOp::Mul => "*",
            BinaryOp::Div => "/",
            BinaryOp::Rem => "%",
            BinaryOp::Exp => "**",
            BinaryOp::Shl => "<<",
            BinaryOp::Shr => ">>",
            BinaryOp::UShr => ">>>",
            BinaryOp::BitAnd => "&",
            BinaryOp::BitOr => "|",
            BinaryOp::BitXor => "^",
            BinaryOp::Eq => "===",
            BinaryOp::Ne => "!==",
            BinaryOp::LooseEq => "==",
            BinaryOp::LooseNe => "!=",
            BinaryOp::Lt => "<",
            BinaryOp::Le => "<=",
            BinaryOp::Gt => ">",
            BinaryOp::Ge => ">=",
            BinaryOp::In => "in",
        }
    }
}

/// The operator of a compound assignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignOp {
    Binary(BinaryOp),
    /// `target! += value`: `target` is read as not `null` / `undefined`.
    Asserted(BinaryOp),
    /// `target ||= value` where reading `target` has effects (a call in it),
    /// so it is not `target = target || value`.
    Logical(LogicalOp),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogicalOp {
    And,
    Or,
    /// `??`
    Coalesce,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateOp {
    Inc,
    Dec,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    /// `[a, b] = value` / `({ a, b } = value)`: the value is that of
    /// `value`.
    AssignPattern {
        pattern: Box<Pattern>,
        value: Box<Expr>,
    },
    /// `a, b, c`: evaluates all, the value of the last.
    Comma(Vec<Expr>),
    /// The value of a property of an expando function assigned later (see
    /// `expando`): `undefined`, typed as what is assigned.
    Later(Vec<Expr>),
    /// The value of a property an object literal takes from a spread one
    /// which may not have it: no property when `undefined` (made by the
    /// checker).
    IfDefined(Box<Expr>),
    /// `...expr` in arguments (and array literals).
    Spread(Box<Expr>),
    /// `f<T>`: a generic function with explicit type arguments, as a value.
    Instantiation {
        expr: Box<Expr>,
        type_args: Vec<TypeExpr>,
    },
    /// `expr as T` (and `<T>expr`).
    As {
        expr: Box<Expr>,
        ty: TypeExpr,
    },
    /// `class [Name] { ... }` in expression position (returns the class value).
    ClassExpr {
        qualified: String,
        uses: Vec<String>,
        assigns: Vec<String>,
    },
    /// `expr satisfies T`
    Satisfies {
        expr: Box<Expr>,
        ty: TypeExpr,
    },
    /// `import.meta`, of a module whose `url` this is.
    ImportMeta(String),
    /// `expr as const`
    ConstAssert(Box<Expr>),
    /// A JSX element or fragment: the call of the component with its props
    /// (or the array of a fragment's children), whose value is converted to
    /// the JSX element type given (`JSX.Element`). (What the default JSX
    /// transform makes of a [`ExprKind::JsxElement`].)
    Jsx(Box<Expr>, TypeExpr),
    /// A JSX element or fragment as written. A
    /// [`crate::syntax::SyntaxTransform`] of the embedder may compile it; the
    /// ones left become [`ExprKind::Jsx`] (tsc's rules for function
    /// components).
    JsxElement(Box<JsxElement>),
    /// `await promise`
    Await(Box<Expr>),
    /// `123n`: the value in decimal.
    BigInt(String),
    /// `yield value` / `yield* values` (only as a statement).
    Yield {
        arg: Option<Box<Expr>>,
        delegate: bool,
    },
    /// A numeric literal. `is_int` is true when it was written without a
    /// fraction or exponent, so it may take an integer type from context.
    Number {
        value: f64,
        is_int: bool,
    },
    Bool(bool),
    Str(String),
    Template {
        quasis: Vec<String>,
        exprs: Vec<Expr>,
    },
    Ident(Ident),
    Unary {
        op: UnaryOp,
        expr: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    Logical {
        op: LogicalOp,
        lhs: Box<Expr>,
        rhs: Box<Expr>,
    },
    /// `target = value` (`op` is `None`) or a compound assignment such as
    /// `target += value`.
    Assign {
        op: Option<AssignOp>,
        target: Box<Expr>,
        value: Box<Expr>,
    },
    Update {
        op: UpdateOp,
        prefix: bool,
        /// `target!++`: read as not `null` / `undefined`.
        asserted: bool,
        target: Box<Expr>,
    },
    Call {
        /// `f?.(...)` / `obj?.m(...)` (on the callee's object for methods).
        optional: bool,
        callee: Box<Expr>,
        /// Explicit type arguments: `f<number>(x)`.
        type_args: Vec<TypeExpr>,
        args: Vec<Expr>,
    },
    Cond {
        cond: Box<Expr>,
        then: Box<Expr>,
        else_: Box<Expr>,
    },
    /// `object.property`, or `object?.property` when `optional`.
    Member {
        object: Box<Expr>,
        property: Ident,
        optional: bool,
    },
    /// `object[index]`, or `object?.[index]` when `optional`.
    Index {
        object: Box<Expr>,
        index: Box<Expr>,
        optional: bool,
    },
    /// `null` (`undefined` is an identifier).
    Null,
    /// `expr!`
    NonNull(Box<Expr>),
    /// An optional chain: member accesses, calls and `!` containing `?.`.
    /// A `?.` whose object is `null` or `undefined` makes the whole chain
    /// `undefined`, not just its own link (`a?.b.c`).
    Chain(Box<Expr>),
    /// `[a, b, c]`
    Array(Vec<Expr>),
    /// `{ a: 1, b }`
    Object(Vec<(Ident, Expr)>),
    /// `{ [keyExpr]: val, a: 1, ...other }` (object literal with computed keys)
    ObjectComputed(Vec<ObjEntry>),
    /// `{ [P in keyof x as N]: e }`: a value-level mapped expression.
    Mapped {
        param: Ident,
        source: Box<Expr>,
        as_name: Option<TypeExpr>,
        value: Box<Expr>,
    },
    This,
    /// `super`, as the callee of `super(...)` or the object of
    /// `super.method(...)`.
    Super,
    /// `new Class(args)` (dotted name callee; may also resolve to a local
    /// variable holding a class value).
    New {
        class: Ident,
        type_args: Vec<TypeExpr>,
        args: Vec<Expr>,
    },
    /// `new expr(args)` where `expr` is an arbitrary expression evaluating
    /// to a class / constructor value.
    NewExpr {
        callee: Box<Expr>,
        type_args: Vec<TypeExpr>,
        args: Vec<Expr>,
    },
    /// `expr instanceof Class`
    InstanceOf {
        expr: Box<Expr>,
        class: Ident,
    },
    /// `expr instanceof rhs` where `rhs` is an arbitrary expression
    /// evaluating to a class / constructor value.
    InstanceOfExpr {
        expr: Box<Expr>,
        rhs: Box<Expr>,
    },
    /// An arrow function or function expression.
    Lambda(Box<Lambda>),
}

/// A JSX element (`<C a={x}>...</C>`) or fragment (`<>...</>`).
#[derive(Debug, Clone, PartialEq)]
pub struct JsxElement {
    /// The tag; `None` for a fragment.
    pub name: Option<JsxName>,
    /// `<C<T> ...>`
    pub type_args: Vec<TypeExpr>,
    pub attrs: Vec<JsxAttr>,
    pub children: Vec<JsxChild>,
    /// The JSX element type (`JSX.Element` of the JSX import source's
    /// `jsx-runtime` module, else the global `JSX` namespace's).
    pub elem_ty: TypeExpr,
    pub span: Span,
}

/// The tag of a JSX element.
#[derive(Debug, Clone, PartialEq)]
pub enum JsxName {
    /// `<C>` or `<div>` (lower-case: an intrinsic element).
    Ident(Ident),
    /// `<ns.C>`, `<this.C>`: the expression naming the component.
    Member(Box<Expr>),
    /// `<this>`
    This(Span),
    /// `<svg:rect>`, as `svg:rect`.
    Namespaced(Ident),
}

/// An attribute of a JSX element.
#[derive(Debug, Clone, PartialEq)]
pub enum JsxAttr {
    /// `a={x}`, `a="s"` (a string), `a=<E />`, or `a` (`value` is `None`,
    /// meaning `true`). A namespaced name is written `ns:a`.
    Named {
        name: Ident,
        value: Option<Expr>,
        /// Whether the value is written in braces: `a={<E />}`, not `a=<E
        /// />`.
        braces: bool,
        span: Span,
    },
    /// `{...props}`
    Spread(Expr),
}

/// A child of a JSX element or fragment.
#[derive(Debug, Clone, PartialEq)]
pub enum JsxChild {
    /// Text as written (entities not decoded, whitespace kept; see
    /// [`crate::syntax::jsx_text`] for its value).
    Text { raw: String, span: Span },
    /// `{expr}` (empty ones are left out).
    Expr(Expr),
    /// A nested element or fragment ([`ExprKind::JsxElement`]).
    Element(Expr),
    /// `{...items}`
    Spread(Expr),
}

/// `catch (param: Type) { body }`
#[derive(Debug, Clone, PartialEq)]
pub struct CatchClause {
    /// The variable and its optional type annotation.
    pub param: Option<(Ident, Option<TypeExpr>)>,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Lambda {
    /// The name of a named function expression (usable for recursion).
    pub name: Option<Ident>,
    /// Its `name` property without a name of its own (see `fn_names`).
    pub inferred_name: Option<String>,
    pub params: Vec<Param>,
    pub ret: Option<TypeExpr>,
    pub body: LambdaBody,
    /// Arrow functions use the `this` of the enclosing code.
    pub is_arrow: bool,
    pub is_async: bool,
    pub is_generator: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LambdaBody {
    Expr(Box<Expr>),
    Block(Block),
}
