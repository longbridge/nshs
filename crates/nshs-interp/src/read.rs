//! Reading values of any type from Rust: the own properties of an object
//! ([`own_fields`], what `JSON.stringify` writes) and [`ValueRef`], a value
//! as host functions see it without converting it.

use std::borrow::Cow;

use nshs_bytecode::Program;
use nshs_diagnostics::names::{is_hidden_field, is_symbol, MemberName};
use nshs_mir::{items::Name, ClassKind, ElemKind};
use nshs_runtime::{
    array_get, array_index, array_len, array_prim, sort_index_names, str_ref, Heap, Raw, ValueKind,
    PRIM_REF,
};

use crate::{
    fields::field,
    own::{each_own_field, is_undefined},
};

/// What [`own_fields`] found `raw` to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Own {
    /// An object; its properties were visited.
    Object,
    /// A tuple; its elements were visited in order.
    Tuple,
    /// A `bigint`, or a typed array of them.
    BigInt,
    /// No object with properties (a function, a class used as a value).
    Other,
}

/// The kind of the elements of an array of primitives `tag`.
pub(crate) fn elem_of_prim(tag: u8) -> ElemKind {
    match tag {
        0 => ElemKind::F64,
        1 => ElemKind::F32,
        2 => ElemKind::I32,
        3 => ElemKind::I64,
        4 => ElemKind::U8,
        5 => ElemKind::Bool,
        _ => ElemKind::Ref,
    }
}

/// Field `off` of `raw`, of kind `elem`.
///
/// # Safety
///
/// `raw` must be a live object with such a field.
pub(crate) unsafe fn read(raw: Raw, off: u32, elem: ElemKind) -> Raw {
    let off = off as u16;
    // SAFETY: guaranteed by the caller.
    unsafe {
        if elem.is_ref() {
            return nshs_runtime::read_ref_field(raw, off);
        }
        match elem.size() {
            1 => field::<u8>(raw, off) as Raw,
            4 => field::<u32>(raw, off) as Raw,
            _ => field::<u64>(raw, off),
        }
    }
}

/// The `count` 8-byte words of `raw` from `off` on.
///
/// # Safety
///
/// `raw` must be a live object of a class with fields up to the last of
/// them, and not change while they are used.
pub(crate) unsafe fn words<'a>(raw: Raw, off: u32, count: usize) -> &'a [u64] {
    // SAFETY: guaranteed by the caller; objects are 8-byte aligned.
    unsafe { std::slice::from_raw_parts((raw as *const u8).add(off as usize).cast(), count) }
}

/// Visits the own enumerable data properties of object `raw` with names in
/// order (those of its class that are `undefined` are left out: an optional
/// property an object literal omits is one).
///
/// # Safety
///
/// `raw` must be a live object of `heap` (of kind [`ValueKind::Object`]).
pub(crate) unsafe fn own_fields(
    heap: &Heap,
    prog: &Program,
    first_class: u32,
    raw: Raw,
    f: &mut dyn FnMut(&str, ElemKind, Raw),
) -> Own {
    // (None whose key is a symbol.)
    let f = &mut |name: &str, elem, v| {
        if !is_symbol(name) {
            f(name, elem, v);
        }
    };
    // SAFETY: guaranteed by the caller; the offsets are of its class.
    unsafe {
        if heap.is_dyn(raw) {
            heap.each_dyn_data(raw, &mut |k, v| f(k, ElemKind::Ref, v));
            return Own::Object;
        }
        if heap.is_dict(raw) {
            let (keys, values) = nshs_runtime::dict_entries(raw);
            let elem = elem_of_prim(nshs_runtime::dict_value_prim(raw));
            // (The place of a deleted entry: 0.)
            let mut live: Vec<(i64, Raw)> = (0..array_len(keys) as i64)
                .filter_map(|i| Some((i, array_get(keys, i).filter(|&k| k != 0)?)))
                .collect();
            sort_index_names(&mut live, |&(_, k)| array_index(&str_ref(k)));
            for (i, k) in live {
                f(&str_ref(k), elem, array_get(values, i).unwrap_or(0));
            }
            return Own::Object;
        }
        let ValueKind::Object(t) = heap.kind_of(raw) else {
            return Own::Other;
        };
        let Some(class) = prog.class_of_type(t, first_class) else {
            return Own::Other;
        };
        match class.kind {
            ClassKind::ClassValue => return Own::Other,
            ClassKind::BigInt => return Own::BigInt,
            ClassKind::TypedArray(k) if k.is_bigint() => return Own::BigInt,
            // Its elements under `"0"`, `"1"`, ...
            ClassKind::TypedArray(kind) => {
                let slot = |name: &str| {
                    let (_, off, elem, _) = class.fields.iter().find(|f| f.0 == name)?;
                    Some(read(raw, *off, *elem))
                };
                if let (Some(bytes), Some(offset), Some(len)) =
                    (slot("__bytes"), slot("__offset"), slot("__len"))
                {
                    let values = nshs_runtime::bytes::typed_array_values(
                        kind,
                        bytes,
                        offset as u32,
                        len as u32,
                    );
                    for (i, x) in values.into_iter().enumerate() {
                        f(&i.to_string(), ElemKind::F64, x.to_bits());
                    }
                }
            }
            // A tuple (type `[A, B]`, fields `0`, `1`, ...).
            ClassKind::Tuple => {
                let mut items: Vec<_> = class
                    .fields
                    .iter()
                    .filter(|f| !is_hidden_field(&f.0))
                    .collect();
                items.sort_by_key(|f| f.0.parse::<usize>().unwrap_or(usize::MAX));
                for (name, off, elem, _) in items {
                    f(name, *elem, read(raw, *off, *elem));
                }
                return Own::Tuple;
            }
            _ => {}
        }
        // (None of a built-in class.)
        let each_field = |f: &mut dyn FnMut(&str, ElemKind, Raw)| {
            if matches!(
                class.kind,
                ClassKind::TypedArray(_)
                    | ClassKind::RegExp
                    | ClassKind::ArrayBuffer
                    | ClassKind::DataView
            ) {
                return;
            }
            each_own_field(heap, class, raw, &mut |(name, _, elem, _), v| {
                // (Neither ES private fields nor hidden method fields.)
                if !is_undefined(*elem, v) && !is_hidden_field(name) {
                    f(name, *elem, v);
                }
            });
        };
        let Some(area) = heap.ext_area(raw) else {
            each_field(f);
            return Own::Object;
        };
        // Then the enumerable data properties of its dynamic area (design
        // doc 11.17: `const o: any = {}; o.k = v`), in the order they were
        // added.
        let mut props: Vec<(String, ElemKind, Raw)> = Vec::new();
        each_field(&mut |name, elem, v| props.push((name.to_string(), elem, v)));
        heap.each_dyn_data(area, &mut |name, v| {
            if !class.fields.iter().any(|f| f.0 == name) {
                props.push((name.to_string(), ElemKind::Ref, v));
            }
        });
        sort_index_names(&mut props, |p| array_index(&p.0));
        for (name, elem, v) in props {
            f(&name, elem, v);
        }
        Own::Object
    }
}

/// A value of the VM as Rust reads it: the argument of a host function's
/// `any` parameter, looked into in place. (Getters are not called: an
/// accessor property is not there.)
#[derive(Clone, Copy)]
pub struct ValueRef<'a> {
    heap: &'a Heap,
    prog: &'a Program,
    first_class: u32,
    elem: ElemKind,
    raw: Raw,
}

/// What a [`ValueRef`] is.
#[derive(Debug, Clone, PartialEq)]
pub enum ValueView<'a> {
    Undefined,
    Null,
    Bool(bool),
    Number(f64),
    Str(Cow<'a, str>),
    /// An array or a tuple ([`ValueRef::len`], [`ValueRef::item`]).
    Array,
    /// An object ([`ValueRef::field`], [`ValueRef::each_field`]).
    Object,
    /// A function, a class, or a value of the runtime's own.
    Other,
}

impl<'a> ValueRef<'a> {
    /// # Safety
    ///
    /// `raw` must be a value of kind `elem` of `heap` (references: 0 or
    /// live), which must not collect or change while the value is used.
    pub(crate) unsafe fn new(
        heap: &'a Heap,
        prog: &'a Program,
        first_class: u32,
        elem: ElemKind,
        raw: Raw,
    ) -> Self {
        Self {
            heap,
            prog,
            first_class,
            elem,
            raw,
        }
    }

    fn at(self, elem: ElemKind, raw: Raw) -> Self {
        Self { elem, raw, ..self }
    }

    /// The object, or 0 for a primitive.
    fn object(&self) -> Raw {
        if self.elem.is_ref() {
            self.raw
        } else {
            0
        }
    }

    /// The object's class, when it is an instance of one.
    fn class(&self) -> Option<&'a nshs_bytecode::Class> {
        // SAFETY: a live value (see `new`).
        unsafe {
            match self.heap.kind_of(self.object()) {
                ValueKind::Object(t) => self.prog.class_of_type(t, self.first_class),
                _ => None,
            }
        }
    }

    pub fn view(&self) -> ValueView<'a> {
        let prim = |elem: ElemKind, raw: Raw| match (elem, raw) {
            (ElemKind::F64, nshs_runtime::UNDEFINED_F64) => ValueView::Undefined,
            (ElemKind::F64, nshs_runtime::NULL_F64) => ValueView::Null,
            (ElemKind::F64, r) => ValueView::Number(f64::from_bits(r)),
            (ElemKind::F32, r) => ValueView::Number(f32::from_bits(r as u32) as f64),
            (ElemKind::I32, r) => ValueView::Number(r as u32 as i32 as f64),
            (ElemKind::I64, r) => ValueView::Number(r as i64 as f64),
            (ElemKind::U8, r) => ValueView::Number((r as u8) as f64),
            (_, r) => match r & 0xff {
                0 => ValueView::Bool(false),
                1 => ValueView::Bool(true),
                nshs_runtime::NULL_BOOL => ValueView::Null,
                _ => ValueView::Undefined,
            },
        };
        if !self.elem.is_ref() {
            return prim(self.elem, self.raw);
        }
        // SAFETY: a live value (see `new`).
        unsafe {
            match self.heap.kind_of(self.raw) {
                ValueKind::Undefined => ValueView::Undefined,
                ValueKind::Null => ValueView::Null,
                ValueKind::Str => ValueView::Str(str_ref(self.raw)),
                ValueKind::Prim(k) => prim(elem_of_prim(k), field::<u64>(self.raw, 8)),
                ValueKind::Array => ValueView::Array,
                ValueKind::Object(_) => {
                    if self.heap.is_dyn(self.raw) || self.heap.is_dict(self.raw) {
                        return ValueView::Object;
                    }
                    match self.class().map(|c| c.kind) {
                        None | Some(ClassKind::ClassValue | ClassKind::BigInt) => ValueView::Other,
                        Some(ClassKind::Tuple) => ValueView::Array,
                        Some(_) => ValueView::Object,
                    }
                }
            }
        }
    }

    /// Whether it is a function or a class.
    pub fn is_function(&self) -> bool {
        self.view() == ValueView::Other
            && !self.class().is_some_and(|c| c.kind == ClassKind::BigInt)
    }

    /// The name of the class it is an instance of (as
    /// `value.constructor.name`; for an object literal's, no useful one).
    pub fn class_name(&self) -> Option<&'a str> {
        self.class()
            .filter(|c| c.kind != ClassKind::ClassValue)
            .map(|c| crate::inspect::display_name(&c.name))
    }

    /// Whether it is an instance of the class named `name` or of one
    /// extending it.
    pub fn is_instance(&self, name: &str) -> bool {
        self.classes().any(|c| {
            c.kind != ClassKind::ClassValue && crate::inspect::display_name(&c.name) == name
        })
    }

    /// Its class and those it extends.
    fn classes(&self) -> impl Iterator<Item = &'a nshs_bytecode::Class> {
        let classes = &self.prog.classes;
        std::iter::successors(self.class(), move |c| {
            c.parent.map(|parent| &classes[parent as usize])
        })
    }

    /// Whether it is an instance of `Error` or a class extending it.
    pub fn is_error(&self) -> bool {
        let classes = &self.prog.classes;
        let Some(error) = self
            .prog
            .errors
            .as_ref()
            .map(|e| &classes[e.error as usize])
        else {
            return false;
        };
        std::iter::successors(self.class(), |c| Some(&classes[c.parent? as usize]))
            .any(|c| std::ptr::eq(c, error))
    }

    /// The time a `Date` stands for, in milliseconds since the Unix epoch.
    pub fn date(&self) -> Option<f64> {
        if self.class_name() != Some("Date") {
            return None;
        }
        match self.field("t")?.view() {
            ValueView::Number(n) => Some(n),
            _ => None,
        }
    }

    /// The bytes of an `ArrayBuffer`, a typed array or a `DataView`.
    pub fn bytes(&self) -> Option<&'a [u8]> {
        // (A class extending one has its fields, `Buffer`.)
        let view = self.classes().find_map(|class| match class.kind {
            ClassKind::ArrayBuffer => Some(false),
            ClassKind::TypedArray(_) | ClassKind::DataView => Some(true),
            _ => None,
        })?;
        let number = |name| match self.field(name)?.view() {
            ValueView::Number(n) => Some(n as usize),
            _ => None,
        };
        let raw = self.field("__bytes")?.object();
        // SAFETY: the bytes of a live buffer, an array of `u8` (whose
        // elements follow the header of its storage).
        let all = unsafe {
            match array_len(raw) as usize {
                0 => &[][..],
                len => {
                    let data = *((raw as *const u8).add(8) as *const *const u8);
                    std::slice::from_raw_parts(data.add(8), len)
                }
            }
        };
        if !view {
            return Some(all);
        }
        let at = number("__offset")?;
        all.get(at..at + number("byteLength")?)
    }

    /// The length of an array or a tuple, else 0.
    pub fn len(&self) -> usize {
        // SAFETY: a live value (see `new`).
        unsafe {
            if self.heap.kind_of(self.object()) == ValueKind::Array {
                return array_len(self.raw) as usize;
            }
        }
        match self.class() {
            Some(c) if c.kind == ClassKind::Tuple => {
                c.fields.iter().filter(|f| !is_hidden_field(&f.0)).count()
            }
            _ => 0,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Element `i` of an array or a tuple.
    pub fn item(&self, i: usize) -> Option<Self> {
        // SAFETY: a live value (see `new`).
        unsafe {
            if self.heap.kind_of(self.object()) == ValueKind::Array {
                let raw = array_get(self.raw, i as i64)?;
                return Some(self.at(
                    match array_prim(self.raw) {
                        PRIM_REF => ElemKind::Ref,
                        tag => elem_of_prim(tag),
                    },
                    raw,
                ));
            }
        }
        self.class().filter(|c| c.kind == ClassKind::Tuple)?;
        self.field(&i.to_string())
    }

    /// Data property `name` of an object (`undefined` ones too).
    pub fn field(&self, name: &str) -> Option<Self> {
        let raw = self.object();
        // SAFETY: a live value (see `new`).
        unsafe {
            if !matches!(self.heap.kind_of(raw), ValueKind::Object(_)) {
                return None;
            }
            if self.heap.is_dyn(raw) {
                return self
                    .heap
                    .dyn_slot_value(raw, name)
                    .map(|v| self.at(ElemKind::Ref, v));
            }
            if self.heap.is_dict(raw) {
                let elem = elem_of_prim(nshs_runtime::dict_value_prim(raw));
                return nshs_runtime::dict_get(raw, nshs_runtime::StrBuilder::from(name).units())
                    .map(|v| self.at(elem, v));
            }
            if let Some((_, off, elem, _)) = self.class()?.fields.iter().find(|f| f.0 == name) {
                return Some(self.at(*elem, read(raw, *off, *elem)));
            }
            crate::dynamic::ext_data(self.heap, raw, name).map(|v| self.at(ElemKind::Ref, v))
        }
    }

    /// Whether an object has own enumerable accessor properties, which
    /// [`ValueRef::each_field`] leaves out.
    pub fn has_accessors(&self) -> bool {
        let raw = self.object();
        // SAFETY: a live value (see `new`).
        unsafe {
            if !matches!(self.heap.kind_of(raw), ValueKind::Object(_)) || self.heap.is_dict(raw) {
                return false;
            }
            if self.heap.is_dyn(raw) {
                return self.heap.dyn_has_accessors(raw);
            }
            (self.class()).is_some_and(|c| {
                let accessor = |name: &Name| name.method_of().is_some_and(|m| m.is_accessor());
                c.fields.iter().any(|f| accessor(&f.0))
            }) || (self.heap.ext_area(raw)).is_some_and(|area| self.heap.dyn_has_accessors(area))
        }
    }

    /// Visits the own enumerable data properties of an object, in order.
    /// One that is `undefined` may be left out (an optional property an
    /// object literal omits is one).
    pub fn each_field(&self, mut f: impl FnMut(&str, ValueRef<'a>)) {
        let raw = self.object();
        // SAFETY: a live value (see `new`).
        unsafe {
            if matches!(self.heap.kind_of(raw), ValueKind::Object(_)) {
                own_fields(
                    self.heap,
                    self.prog,
                    self.first_class,
                    raw,
                    &mut |k, elem, v| {
                        f(k, self.at(elem, v));
                    },
                );
            }
        }
    }
}
