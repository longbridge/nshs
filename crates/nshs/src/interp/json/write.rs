//! `JSON.stringify`.

use crate::{
    bytecode::{Class, JsonFields, Program},
    diagnostics::names::{is_symbol, MemberName},
    interp::{
        fields::field,
        own::{each_own_index, is_undefined, listed_property, property_of},
        read::{own_fields, Own},
    },
    mir::{ClassKind, ElemKind, TypeOfTag},
    runtime::{
        array_get, array_len, array_prim, num, str_ref, ErrorKind, Heap, Raw, RuntimeError,
        StrBuilder, Units, ValueKind, NULL, PRIM_REF, UNDEFINED,
    },
};

/// A string as a JSON string literal; unpaired surrogates are escaped.
fn quote(s: Units<'_>, out: &mut String) {
    if let Units::One(b) = s {
        if let Some(text) = plain(b) {
            out.push('"');
            out.push_str(text);
            out.push('"');
            return;
        }
    }
    out.push('"');
    for c in char::decode_utf16(s.iter()) {
        match c {
            Ok(c) => escaped(c, out),
            Err(e) => out.push_str(&format!("\\u{:04x}", e.unpaired_surrogate())),
        }
    }
    out.push('"');
}

/// `quote` of a property name.
fn quote_str(s: &str, out: &mut String) {
    out.push('"');
    match plain(s.as_bytes()) {
        Some(text) => out.push_str(text),
        None => s.chars().for_each(|c| escaped(c, out)),
    }
    out.push('"');
}

/// `b` as text, if it is ASCII that needs no escapes.
fn plain(b: &[u8]) -> Option<&str> {
    if b.iter()
        .all(|c| (0x20..0x7f).contains(c) && !matches!(c, b'"' | b'\\'))
    {
        std::str::from_utf8(b).ok()
    } else {
        None
    }
}

fn escaped(c: char, out: &mut String) {
    match c {
        '"' => out.push_str("\\\""),
        '\\' => out.push_str("\\\\"),
        '\n' => out.push_str("\\n"),
        '\r' => out.push_str("\\r"),
        '\t' => out.push_str("\\t"),
        '\u{8}' => out.push_str("\\b"),
        '\u{c}' => out.push_str("\\f"),
        c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
        c => out.push(c),
    }
}

pub(super) fn number(x: f64, out: &mut String) {
    if x.is_finite() {
        // SAFETY: digits, a sign, a point and an exponent are appended.
        num::push_f64(unsafe { out.as_mut_vec() }, x);
    } else {
        out.push_str("null");
    }
}

/// A primitive of kind `k` (f64, f32, i32, i64, u8, boolean) as JSON.
pub(super) fn prim(k: u8, raw: Raw, out: &mut String) {
    match k {
        0 => number(f64::from_bits(raw), out),
        1 => number(f32::from_bits(raw as u32) as f64, out),
        2 => number(raw as u32 as i32 as f64, out),
        3 => number(raw as i64 as f64, out),
        4 => number((raw as u8) as f64, out),
        _ => out.push_str(match raw as u8 {
            0 => "false",
            1 => "true",
            _ => "null",
        }),
    }
}

/// The method that gives what is written for an object.
const TO_JSON: &str = "toJSON";

struct Writer<'a> {
    heap: &'a Heap,
    prog: &'a Program,
    first_class: u32,
    indent: String,
    /// Optional property allowlist (`JSON.stringify(v, string[])`).
    allowlist: Option<Vec<String>>,
    /// Objects being written (to detect cycles).
    stack: Vec<Raw>,
    /// Whether an object has a `toJSON` method or a getter: what is written
    /// is of no use.
    calls: bool,
    /// The shape of the dynamic object seen last, without such.
    quiet: Option<u32>,
}

/// How the objects of `class` are written.
fn json_fields(prog: &Program, class: &Class) -> JsonFields {
    let calling = |name: &str| {
        property_of(name) == Some(TO_JSON) || name.method_of().is_some_and(|m| m.is_getter())
    };
    let calls =
        class.fields.iter().any(|f| calling(&f.0)) || class.methods.iter().any(|m| m.0 == TO_JSON);
    let parent = |c: &&Class| Some(&prog.classes[c.parent? as usize]);
    let special = class.type_of == TypeOfTag::Function
        || std::iter::successors(Some(class), parent).any(|c| {
            matches!(
                c.kind,
                ClassKind::ClassValue
                    | ClassKind::Symbol
                    | ClassKind::BigInt
                    | ClassKind::Tuple
                    | ClassKind::TypedArray(_)
            )
        });
    let key = |name: &str| {
        let name = listed_property(name).filter(|name| !is_symbol(name))?;
        let mut text = String::new();
        quote_str(name, &mut text);
        text.push(':');
        Some(text.into())
    };
    let keys = || class.fields.iter().map(|f| key(&f.0)).collect();
    JsonFields {
        calls,
        keys: (!special).then(keys),
    }
}

/// `JSON.stringify(v, allowlist, space)`: a string, `undefined` when there
/// is nothing to write, or `null` when a `toJSON` method or a getter is to
/// be called (which the prelude's writer does).
///
/// # Safety
///
/// `v`, `space` and `allowlist` must be 0 or live objects of `heap`.
pub(crate) unsafe fn stringify(
    heap: &mut Heap,
    prog: &Program,
    first_class: u32,
    v: Raw,
    space: Raw,
    allowlist: Option<Raw>,
) -> Result<Raw, RuntimeError> {
    // SAFETY: guaranteed by the caller.
    unsafe {
        // The indent: a number of spaces (at most 10) or a string (its
        // first 10 units).
        let indent = match heap.kind_of(space) {
            ValueKind::Str => {
                let u = heap.units(space);
                u.slice(0, u.len().min(10)).to_string_lossy()
            }
            ValueKind::Prim(k) if k <= 4 => {
                let mut s = String::new();
                prim(k, field::<u64>(space, 8), &mut s);
                let n: f64 = s.parse().unwrap_or(0.0);
                " ".repeat(n.clamp(0.0, 10.0) as usize)
            }
            _ => String::new(),
        };
        let allowlist = allowlist
            .filter(|&l| heap.kind_of(l) == ValueKind::Array && array_prim(l) == PRIM_REF)
            .map(|l| {
                let mut names = Vec::new();
                for i in 0..array_len(l) as i64 {
                    let el = array_get(l, i).unwrap_or(0);
                    if heap.kind_of(el) == ValueKind::Str {
                        let s = str_ref(el).into_owned();
                        if !names.contains(&s) {
                            names.push(s);
                        }
                    }
                }
                names
            });
        let mut w = Writer {
            heap: &*heap,
            prog,
            first_class,
            indent,
            allowlist,
            stack: Vec::new(),
            calls: false,
            quiet: None,
        };
        let mut out = String::new();
        let written = w.value(v, 0, &mut out)?;
        if w.calls {
            return Ok(NULL);
        }
        Ok(if written {
            heap.alloc_str(out)
        } else {
            UNDEFINED
        })
    }
}

impl Writer<'_> {
    /// Whether writing object `raw`, of type `t`, calls code of the program.
    ///
    /// # Safety
    ///
    /// `raw` must be a live object of the heap.
    unsafe fn calls_code(&mut self, raw: Raw, t: u32) -> bool {
        // SAFETY: guaranteed by the caller; the area is a dynamic object.
        unsafe {
            if self.heap.is_dict(raw) {
                let key = StrBuilder::from(TO_JSON);
                return crate::runtime::dict_get(raw, key.units()).is_some();
            }
            let dynamic =
                |d: Raw| self.heap.dyn_prop(d, TO_JSON).is_some() || self.heap.has_dyn_accessors(d);
            if self.heap.is_dyn(raw) {
                let shape = Some(crate::runtime::dyn_shape(raw));
                if self.quiet == shape {
                    return false;
                }
                let calls = dynamic(raw);
                if !calls {
                    self.quiet = shape;
                }
                return calls;
            }
            let Some(class) = self.prog.class_of_type(t, self.first_class) else {
                // (A function, which may be given one.)
                let area = self.heap.ext_area(raw);
                return area.is_some_and(|d| self.heap.dyn_prop(d, TO_JSON).is_some());
            };
            // (Names asked for may be those of accessors of the class.)
            let accessor = || class.methods.iter().any(|m| m.0.is_getter());
            self.json_fields(class).calls
                || (self.allowlist.is_some() && accessor())
                || self.heap.ext_area(raw).is_some_and(dynamic)
        }
    }

    fn json_fields<'c>(&self, class: &'c Class) -> &'c JsonFields {
        (class.own.json).get_or_init(|| json_fields(self.prog, class))
    }

    /// Writes `raw`, an instance of `class` that is no more than its fields,
    /// whose names are `keys`.
    ///
    /// # Safety
    ///
    /// `raw` must be a live object of the heap.
    unsafe fn fields(
        &mut self,
        raw: Raw,
        class: &Class,
        keys: &[Option<Box<str>>],
        depth: usize,
        out: &mut String,
    ) -> Result<(), RuntimeError> {
        self.enter(raw)?;
        let heap = self.heap;
        out.push('{');
        let mut any = false;
        let mut done = Ok(());
        let mut field = |i: usize, v: Raw| {
            let elem = class.fields[i].2;
            let Some(key) = keys[i].as_deref().filter(|_| !is_undefined(elem, v)) else {
                return;
            };
            if done.is_err() {
                return;
            }
            let mark = out.len();
            if any {
                out.push(',');
            }
            self.newline(depth + 1, out);
            out.push_str(key);
            if !self.indent.is_empty() {
                out.push(' ');
            }
            // SAFETY: a field of a live object.
            match unsafe { self.elem(elem, v, depth + 1, out) } {
                Ok(true) => any = true,
                Ok(false) => out.truncate(mark),
                Err(e) => done = Err(e),
            }
        };
        // SAFETY: guaranteed by the caller.
        unsafe { each_own_index(heap, class, raw, &mut field) };
        self.stack.pop();
        done?;
        if any {
            self.newline(depth, out);
        }
        out.push('}');
        Ok(())
    }

    fn newline(&self, depth: usize, out: &mut String) {
        if !self.indent.is_empty() {
            out.push('\n');
            for _ in 0..depth {
                out.push_str(&self.indent);
            }
        }
    }

    /// Writes a value of a field or element kind.
    ///
    /// # Safety
    ///
    /// `raw` must be a value of kind `elem` (references: 0 or live).
    unsafe fn elem(
        &mut self,
        elem: ElemKind,
        raw: Raw,
        depth: usize,
        out: &mut String,
    ) -> Result<bool, RuntimeError> {
        // (`undefined` in a `number` or `boolean` slot: no JSON form, as
        // the value `undefined`; `null` there is `null`.)
        match (elem, raw) {
            (ElemKind::F64, crate::runtime::UNDEFINED_F64) => return Ok(false),
            (ElemKind::F64, crate::runtime::NULL_F64) => {
                out.push_str("null");
                return Ok(true);
            }
            (ElemKind::Bool, r) if r & 0xff == crate::runtime::UNDEFINED_BOOL => return Ok(false),
            (ElemKind::Bool, r) if r & 0xff == crate::runtime::NULL_BOOL => {
                out.push_str("null");
                return Ok(true);
            }
            _ => {}
        }
        let k = match elem {
            ElemKind::F64 => 0,
            ElemKind::F32 => 1,
            ElemKind::I32 => 2,
            ElemKind::I64 => 3,
            ElemKind::U8 => 4,
            ElemKind::Bool => 5,
            // SAFETY: guaranteed by the caller.
            ElemKind::Ref | ElemKind::NullableRef => return unsafe { self.value(raw, depth, out) },
        };
        prim(k, raw, out);
        Ok(true)
    }

    /// Writes a value; `false` when it has no JSON form (functions and
    /// other objects), which objects omit and arrays write as `null`.
    ///
    /// # Safety
    ///
    /// `raw` must be 0 or a live object of the heap.
    unsafe fn value(
        &mut self,
        raw: Raw,
        depth: usize,
        out: &mut String,
    ) -> Result<bool, RuntimeError> {
        // SAFETY: guaranteed by the caller.
        unsafe {
            let kind = self.heap.kind_of(raw);
            match kind {
                ValueKind::Undefined => return Ok(false),
                ValueKind::Null => out.push_str("null"),
                ValueKind::Str => crate::runtime::with_units(raw, |u| quote(u, out)),
                ValueKind::Prim(k) => prim(k, field::<u64>(raw, 8), out),
                ValueKind::Array => {
                    self.enter(raw)?;
                    let p = array_prim(raw);
                    let n = array_len(raw) as i64;
                    out.push('[');
                    for i in 0..n {
                        if i > 0 {
                            out.push(',');
                        }
                        self.newline(depth + 1, out);
                        let v = array_get(raw, i).unwrap_or(0);
                        if p == PRIM_REF {
                            let start = out.len();
                            if !self.value(v, depth + 1, out)? {
                                out.truncate(start);
                                out.push_str("null");
                            }
                        } else {
                            prim(p, v, out);
                        }
                    }
                    if n > 0 {
                        self.newline(depth, out);
                    }
                    out.push(']');
                    self.stack.pop();
                }
                ValueKind::Object(t) => {
                    self.calls = self.calls || self.calls_code(raw, t);
                    if self.calls {
                        return Ok(true);
                    }
                    let prog = self.prog;
                    let class = prog.class_of_type(t, self.first_class);
                    if let (Some(class), None) = (class, &self.allowlist) {
                        let keys = self.json_fields(class).keys.as_ref();
                        if let Some(keys) = keys.filter(|_| self.heap.ext_area(raw).is_none()) {
                            self.fields(raw, class, keys, depth, out)?;
                            return Ok(true);
                        }
                    }
                    // (Nor has a function that has properties a JSON form.)
                    if class.is_some_and(|c| c.type_of == TypeOfTag::Function) {
                        return Ok(false);
                    }
                    let start = out.len();
                    let heap = self.heap;
                    let first_class = self.first_class;
                    let mut failed = None;
                    // Written as an object, which is right for nearly all.
                    self.enter(raw)?;
                    out.push('{');
                    let mut n = 0;
                    let own = if let Some(allowed) = self.allowlist.take() {
                        let mut fields: Vec<(String, ElemKind, Raw)> = Vec::new();
                        let own = own_fields(heap, prog, first_class, raw, &mut |k, elem, v| {
                            fields.push((k.to_owned(), elem, v));
                        });
                        let picked: Vec<_> = if own == Own::Tuple {
                            fields.iter().collect()
                        } else {
                            allowed
                                .iter()
                                .filter_map(|ak| fields.iter().find(|(k, _, _)| k == ak))
                                .collect()
                        };
                        self.allowlist = Some(allowed);
                        for (k, elem, v) in picked {
                            if failed.is_none() {
                                failed = self
                                    .member(own == Own::Tuple, &mut n, k, *elem, *v, depth, out)
                                    .err();
                            }
                        }
                        own
                    } else {
                        let tuple = self.is_tuple(raw);
                        own_fields(heap, prog, first_class, raw, &mut |k, elem, v| {
                            if failed.is_none() {
                                failed = self.member(tuple, &mut n, k, elem, v, depth, out).err();
                            }
                        })
                    };
                    self.stack.pop();
                    if let Some(e) = failed {
                        return Err(e);
                    }
                    match own {
                        Own::Object | Own::Tuple => {}
                        Own::Other => {
                            out.truncate(start);
                            return Ok(false);
                        }
                        Own::BigInt => {
                            return Err(RuntimeError::new(
                                ErrorKind::TypeError,
                                "Do not know how to serialize a BigInt",
                            ));
                        }
                    }
                    if n > 0 {
                        self.newline(depth, out);
                    }
                    if own == Own::Tuple {
                        out.replace_range(start..start + 1, "[");
                        out.push(']');
                    } else {
                        out.push('}');
                    }
                }
            }
            Ok(true)
        }
    }

    /// Whether `raw`, an object, is a tuple.
    ///
    /// # Safety
    ///
    /// `raw` must be a live object of the heap.
    unsafe fn is_tuple(&self, raw: Raw) -> bool {
        // SAFETY: guaranteed by the caller.
        let ValueKind::Object(t) = (unsafe { self.heap.kind_of(raw) }) else {
            return false;
        };
        self.prog
            .class_of_type(t, self.first_class)
            .is_some_and(|c| c.kind == ClassKind::Tuple)
    }

    /// Writes property `k` (an element of a tuple: without its name), after
    /// the `n` before it. An object leaves out what has no JSON form; an
    /// array has `null` there.
    ///
    /// # Safety
    ///
    /// As for [`Writer::elem`].
    #[allow(clippy::too_many_arguments)]
    unsafe fn member(
        &mut self,
        tuple: bool,
        n: &mut usize,
        k: &str,
        elem: ElemKind,
        v: Raw,
        depth: usize,
        out: &mut String,
    ) -> Result<(), RuntimeError> {
        let mark = out.len();
        if *n > 0 {
            out.push(',');
        }
        self.newline(depth + 1, out);
        if !tuple {
            quote_str(k, out);
            out.push(':');
            if !self.indent.is_empty() {
                out.push(' ');
            }
        }
        // SAFETY: guaranteed by the caller.
        if unsafe { self.elem(elem, v, depth + 1, out)? } {
            *n += 1;
        } else if tuple {
            out.push_str("null");
            *n += 1;
        } else {
            out.truncate(mark);
        }
        Ok(())
    }

    fn enter(&mut self, raw: Raw) -> Result<(), RuntimeError> {
        if self.stack.contains(&raw) {
            return Err(RuntimeError::new(
                ErrorKind::TypeError,
                "Converting circular structure to JSON",
            ));
        }
        self.stack.push(raw);
        Ok(())
    }
}
