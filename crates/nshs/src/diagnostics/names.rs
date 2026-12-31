//! How the compiler names the members of classes and objects that are more
//! than a field or a method. Every stage reads these names: the parser makes
//! the accessors', the type checker the others, and the runtime looks
//! members up by them.
//!
//! - `get#x`, `set#x`: the accessors of property `x`, methods of a class;
//! - `m#fn`: the field with the function of method `m` of an object literal
//!   (`get#x#fn` for an accessor);
//! - `m#code0`, `#proto#m`: method `m` as written, and the static field with
//!   the function the program gave the class in its place (see
//!   `crate::driver::prototypes`);
//! - `m#own`, `m#impl`: the field with an object's own function for method `m`,
//!   and the method as written (see `crate::driver::methods`);
//! - `static#x`: that the class value has the static field `x` (its getter
//!   under another name), in the order the fields were declared;
//! - `x#cap`: the field with variable `x` captured by a local class;
//! - `#x`: a private field, or one the compiler adds ([`CALL_MEMBER`]).

use std::borrow::Cow;

/// The call signature of an interface, and the field with the function of
/// an object that can be called.
pub const CALL_MEMBER: &str = "#call";

/// The method of a class used as a value that makes an instance: `new C(...)`
/// where `C` is a value.
pub const NEW_MEMBER: &str = "#new";

/// After the name of a generic class, the class of what makes its instances
/// (see `Module::generic_ctors`).
pub const MAKER: &str = "#ctor";

/// How the namespaces of the declarations inside functions and blocks start,
/// one for each (`#local3.Name`): they are items of the module.
pub const LOCAL_NS: &str = "#local";

/// The namespace of the functions of function declarations with properties
/// (see `crate::syntax::expando`), whose names are those of objects.
pub const EXPANDO_NS: &str = "#local0";

/// How the name starts that a built-in function has in a program with a
/// variable in its place (see the driver's `globals`).
pub const BUILTIN: &str = "__builtin_";

/// The hidden method that gives the class of an object of one that captures
/// variables, as a value: each run of the function around it has its own.
pub const ITSELF: &str = "#itself";

/// The hidden member of the object of a namespace of the standard library,
/// whose accessors are those of its variables.
pub const NAMESPACE_MEMBER: &str = "#namespace";

/// The hidden member, before all others, of the object of a namespace of the
/// standard library: none of its properties are listed.
pub const BUILTIN_MEMBER: &str = "#builtin";

/// The name of the built-in function `name` (`Math.random`) where a variable
/// has that.
pub fn builtin(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((of, name)) => format!("{of}.{BUILTIN}{name}"),
        None => format!("{BUILTIN}{name}"),
    }
}

/// What follows the name of a variable that hides one captured by a local
/// class (`n#shadow1`, see `syntax`'s `shadows`).
pub const SHADOW: &str = "#shadow";

/// `name`, of a variable, as it is written in the source.
pub fn written_name(name: &str) -> &str {
    name.split_once(SHADOW).map_or(name, |(name, _)| name)
}

/// `text` with the names of variables and local declarations as they are
/// written in the source (`#local3.Name` as `Name`).
pub fn as_written(text: &str) -> String {
    let mut parts = text.split(SHADOW);
    let mut out = without_local_ns(parts.next().unwrap_or(text));
    for part in parts {
        let rest = part.trim_start_matches(|c: char| c.is_ascii_digit());
        out.push_str(&without_local_ns(rest));
    }
    out
}

fn without_local_ns(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(LOCAL_NS) {
        out.push_str(&rest[..at]);
        let after = &rest[at + LOCAL_NS.len()..];
        rest = match after.find(|c: char| !c.is_ascii_digit()) {
            Some(n) if n > 0 && after[n..].starts_with('.') => &after[n + 1..],
            _ => {
                out.push_str(LOCAL_NS);
                after
            }
        };
    }
    out.push_str(rest);
    out
}

const GETTER: &str = "get#";
const SETTER: &str = "set#";
const STATIC: &str = "static#";
const METHOD: &str = "#fn";
const REPLACED: &str = "#code";
const REPLACEMENT: &str = "#proto#";
const OWN_METHOD: &str = "#own";
const WRITTEN_METHOD: &str = "#impl";
const CAPTURED: &str = "#cap";
const CAPTURED_SETTER: &str = "#capset";

/// The getter of property `name`.
pub fn getter(name: &str) -> String {
    format!("{GETTER}{name}")
}

/// The setter of property `name`.
pub fn setter(name: &str) -> String {
    format!("{SETTER}{name}")
}

/// What says that a class value has the static field `name`.
pub fn static_field(name: &str) -> String {
    format!("{STATIC}{name}")
}

/// The property name that number `n` is.
pub fn number_text(n: f64) -> String {
    // (`-0` is `0`.)
    format!("{}", n + 0.0)
}

/// The static field with a subclass's own value of the inherited one `name`.
pub fn own_version(name: &str) -> String {
    format!("#own {name}")
}

/// The field with the function of method (or accessor) `name` of an object
/// literal.
pub fn method_field(name: &str) -> String {
    format!("{name}{METHOD}")
}

/// Method `name` as written, of a class with `bases` base classes that the
/// program gives another one. (Not that of one of these, whose method may be
/// replaced, too.)
pub fn replaced_method(name: &str, bases: usize) -> String {
    format!("{name}{REPLACED}{bases}")
}

/// The static field with the function given in place of method `name`.
pub fn replacement_field(name: &str) -> String {
    format!("{REPLACEMENT}{name}")
}

/// The field with an object's own function for method `name` of its class.
pub fn own_method(name: &str) -> String {
    format!("{name}{OWN_METHOD}")
}

/// Method `name` as written, of a class whose objects may have their own.
pub fn written_method(name: &str) -> String {
    format!("{name}{WRITTEN_METHOD}")
}

/// The field with captured variable `name`.
pub fn captured_field(name: &str) -> String {
    format!("{name}{CAPTURED}")
}

/// The field with the function that sets captured variable `name`.
pub fn captured_setter(name: &str) -> String {
    format!("{name}{CAPTURED_SETTER}")
}

/// What a member's name says.
pub trait MemberName {
    /// The property this is the getter of.
    fn getter_of(&self) -> Option<&str>;
    /// The property this is the setter of.
    fn setter_of(&self) -> Option<&str>;
    /// The static field this says a class value has.
    fn static_of(&self) -> Option<&str>;
    /// The method (or accessor) of an object literal this field has the
    /// function of.
    fn method_of(&self) -> Option<&str>;
    /// The method of its class this field has an object's own function for.
    fn own_method_of(&self) -> Option<&str>;
    /// Whether this field has a captured variable, or sets one.
    fn is_captured(&self) -> bool;

    /// The property this is an accessor of.
    fn accessor_of(&self) -> Option<&str> {
        self.getter_of().or_else(|| self.setter_of())
    }
    fn is_getter(&self) -> bool {
        self.getter_of().is_some()
    }
    fn is_setter(&self) -> bool {
        self.setter_of().is_some()
    }
    fn is_accessor(&self) -> bool {
        self.accessor_of().is_some()
    }
    /// Whether this field holds what the compiler put there when the object
    /// was made: the function of a method or an accessor of an object
    /// literal, a variable captured by a local class. No code names it.
    fn is_compiler_field(&self) -> bool {
        self.method_of().is_some() || self.own_method_of().is_some() || self.is_captured()
    }
}

impl MemberName for str {
    fn getter_of(&self) -> Option<&str> {
        self.strip_prefix(GETTER)
    }

    fn setter_of(&self) -> Option<&str> {
        self.strip_prefix(SETTER)
    }

    fn static_of(&self) -> Option<&str> {
        self.strip_prefix(STATIC)
    }
    fn method_of(&self) -> Option<&str> {
        self.strip_suffix(METHOD)
    }

    fn own_method_of(&self) -> Option<&str> {
        self.strip_suffix(OWN_METHOD)
    }

    fn is_captured(&self) -> bool {
        self.ends_with(CAPTURED) || self.ends_with(CAPTURED_SETTER)
    }
}

/// Whether a class field is not a property of the object (not listed by
/// `Object.keys`, `JSON.stringify`, `console.log`): a private field, or one
/// the compiler adds.
pub fn is_hidden_field(name: &str) -> bool {
    name.starts_with('#') || name.is_compiler_field()
}

/// How the names of properties whose key is a symbol start (`@@iterator`,
/// `@@for:app.token`, `@@sym:key:description`).
const SYMBOL: &str = "@@";

/// The name of the property whose key is symbol `id`, unique to it, with
/// this description.
pub fn symbol_name(id: &str, description: &str) -> String {
    format!("{SYMBOL}sym:{id}:{description}")
}

/// The name of the property whose key is `Symbol.for(key)`.
pub fn registered_symbol_name(key: &str) -> String {
    format!("{SYMBOL}for:{key}")
}

/// The symbol that is the key of the property named `name`, as shown:
/// `Symbol(description)`. `None` when the key is a string.
pub fn symbol_of(name: &str) -> Option<String> {
    let symbol = name.strip_prefix(SYMBOL)?;
    if let Some(key) = symbol.strip_prefix("for:") {
        return Some(format!("Symbol({key})"));
    }
    if let Some(unique) = symbol.strip_prefix("sym:") {
        let (_, description) = unique.split_once(':')?;
        return Some(format!("Symbol({description})"));
    }
    let known = [
        "iterator",
        "asyncIterator",
        "dispose",
        "asyncDispose",
        "toStringTag",
        "toPrimitive",
        "hasInstance",
    ];
    (known.contains(&symbol)).then(|| format!("Symbol(Symbol.{symbol})"))
}

/// The name of function `name` as it is shown: of a method as written, that
/// of the method.
pub fn shown_function(name: &str) -> &str {
    let name = name.strip_suffix(WRITTEN_METHOD).unwrap_or(name);
    match name.rsplit_once(REPLACED) {
        Some((shown, bases)) if bases.bytes().all(|b| b.is_ascii_digit()) => shown,
        _ => name,
    }
}

/// The `name` of function `name`: of a method whose key is a symbol,
/// `[description]`.
pub fn function_name(name: &str) -> Cow<'_, str> {
    let name = shown_function(name);
    match symbol_of(name) {
        Some(symbol) => {
            let description = &symbol["Symbol(".len()..symbol.len() - 1];
            match description {
                "" => Cow::Borrowed(""),
                _ => Cow::Owned(format!("[{description}]")),
            }
        }
        None => Cow::Borrowed(name),
    }
}

/// The member's own name in `name`, that of a function (`Class.method`).
pub fn own_part(name: &str) -> &str {
    // (The description of a symbol may have dots.)
    let before = name.find(SYMBOL).unwrap_or(name.len());
    name[..before]
        .rfind('.')
        .map_or(name, |dot| &name[dot + 1..])
}

/// Whether the key of the property named `name` is a symbol: not listed by
/// `Object.keys`, `for...in` and `JSON.stringify`.
pub fn is_symbol(name: &str) -> bool {
    name.starts_with(SYMBOL) && symbol_of(name).is_some()
}

/// The number property name `name` is when it is an array index (`"0"`,
/// `"12"`).
pub fn array_index(name: &str) -> Option<u32> {
    let digits = name.as_bytes();
    let canonical = matches!(digits, [b'0'] | [b'1'..=b'9', ..]) && digits.len() <= 10;
    let index = canonical.then(|| name.parse::<u32>().ok())??;
    (index != u32::MAX).then_some(index)
}

/// Puts `props` into the order of an object's properties, given that in
/// which they were added: first those whose names are array indices, by
/// number.
pub fn sort_index_names<T>(props: &mut [T], name: impl Fn(&T) -> Option<u32>) {
    if props.iter().any(|p| name(p).is_some()) {
        props.sort_by_key(|p| name(p).map_or((true, 0), |i| (false, i)));
    }
}
