//! Operations on `any` values (design doc 3.9): checked conversions to
//! static types and property reads by name or index.
//!
//! An `any` value has the representation of a union value: null, a string,
//! an array, an object, or a boxed primitive.

use crate::{
    bytecode::Program,
    diagnostics::names::{is_hidden_field, setter, MemberName},
    interp::{
        fields::field,
        functions::{class_value_name, function_info},
        value::{instance_of, BOOL_TAG, F64_TAG},
        views::View,
    },
    mir::{CastTarget, ClassKind, PrimKind},
    runtime::{
        array_get, array_len, array_prim, is_nullish, num, str_len, ErrorKind, Heap, Raw,
        RuntimeError, ValueKind, NULL, PRIM_REF, UNDEFINED,
    },
};

/// A primitive's value as a number.
pub(crate) fn to_f64(kind: u8, raw: Raw) -> f64 {
    match PrimKind::ALL[kind as usize] {
        PrimKind::F64 => f64::from_bits(raw),
        PrimKind::F32 => f32::from_bits(raw as u32) as f64,
        PrimKind::I32 => raw as u32 as i32 as f64,
        PrimKind::I64 => raw as i64 as f64,
        PrimKind::U8 => (raw & 0xff) as f64,
        PrimKind::Bool => (raw != 0) as i32 as f64,
    }
}

/// A number as a raw primitive of `kind` (with the explicit conversion
/// functions' semantics).
pub(crate) fn from_f64(kind: u8, x: f64) -> Raw {
    match PrimKind::ALL[kind as usize] {
        PrimKind::F64 => x.to_bits(),
        PrimKind::F32 => (x as f32).to_bits() as Raw,
        PrimKind::I32 => num::f64_to_i32(x) as u32 as Raw,
        PrimKind::I64 => num::f64_to_i64(x) as Raw,
        PrimKind::U8 | PrimKind::Bool => (num::f64_to_i32(x) & 0xff) as Raw,
    }
}

pub(crate) fn describe(kind: ValueKind) -> &'static str {
    match kind {
        ValueKind::Undefined => "undefined",
        ValueKind::Null => "null",
        ValueKind::Str => "a string",
        ValueKind::Array => "an array",
        ValueKind::Prim(BOOL_TAG) => "a boolean",
        ValueKind::Prim(_) => "a number",
        ValueKind::Object(_) => "an object",
    }
}

fn target_name(prog: &Program, t: &CastTarget) -> String {
    match t {
        CastTarget::Prim(p) => match p.tag() {
            0 => "number".into(),
            1 => "f32".into(),
            2 => "i32".into(),
            3 => "i64".into(),
            4 => "u8".into(),
            _ => "boolean".into(),
        },
        CastTarget::Str => "string".into(),
        CastTarget::Object => "object".into(),
        CastTarget::Null => "null".into(),
        CastTarget::Undefined => "undefined".into(),
        CastTarget::Class(c) | CastTarget::Tuple { class: c, .. } => {
            prog.classes[*c as usize].name.to_string()
        }
        CastTarget::Func { name, .. } => name.clone(),
        CastTarget::OrNullish {
            inner,
            null,
            undefined,
        } => {
            let mut s = target_name(prog, inner);
            if *null {
                s.push_str(" | null");
            }
            if *undefined {
                s.push_str(" | undefined");
            }
            s
        }
        CastTarget::Array(None) => "any[]".into(),
        CastTarget::Dict(None) => "Record<string, any>".into(),
        CastTarget::Dict(Some(v)) => format!("Record<string, {}>", target_name(prog, v)),
        CastTarget::Iface(_, name) => name.clone(),
        CastTarget::Array(Some(e)) => match **e {
            CastTarget::OrNullish { .. } | CastTarget::Union(_) => {
                format!("({})[]", target_name(prog, e))
            }
            CastTarget::StrIn(ref v) if v.len() > 1 => format!("({})[]", target_name(prog, e)),
            _ => format!("{}[]", target_name(prog, e)),
        },
        CastTarget::StrIn(values) => values
            .iter()
            .map(|v| format!("{v:?}"))
            .collect::<Vec<_>>()
            .join(" | "),
        CastTarget::Union(members) => members
            .iter()
            .map(|m| target_name(prog, m))
            .collect::<Vec<_>>()
            .join(" | "),
        // (A recursive type's elements: named by the array of them.)
        CastTarget::Rec(_) => "...".into(),
    }
}

/// Checks the write of `v` at `index` of array `arr` through a site of
/// array type `ty` (`crate::mir::Inst::ArrayStoreCheck`; `None`: through an
/// `any`): when the array has
/// another type (a `Dog[]` used as an `Animal[]`), `v` must be a value of
/// its element type (of its element at `index` for a tuple), with the same
/// representation.
///
/// # Safety
///
/// `arr` must be a live array of `heap`, `v` 0 or a live object of it.
pub(crate) unsafe fn array_store_check(
    heap: &mut Heap,
    prog: &Program,
    first_class: u32,
    arr: Raw,
    index: i64,
    v: Raw,
    ty: Option<u32>,
) -> Result<(), RuntimeError> {
    // SAFETY: guaranteed by the caller.
    let tid = unsafe { crate::runtime::type_id_of(arr) };
    if tid == crate::runtime::ARRAY_TY || ty.is_some_and(|ty| tid == heap.array_type_id(ty)) {
        return Ok(());
    }
    let Some(k) = heap.array_type_index(tid) else {
        return Ok(());
    };
    let Some((elem, by_index)) = prog.array_checks.get(k as usize) else {
        return Ok(());
    };
    let check = usize::try_from(index)
        .ok()
        .and_then(|i| by_index.get(i).copied())
        .unwrap_or(*elem);
    let Some(t) = check else {
        return Ok(());
    };
    // SAFETY: as above.
    let target = &prog.casts[t as usize];
    if matches!(unsafe { cast(heap, prog, first_class, v, target, false) }, Ok(x) if x == v) {
        return Ok(());
    }
    // SAFETY: as above.
    let kind = unsafe { heap.kind_of(v) };
    let what = match kind {
        ValueKind::Object(t) => match prog.class_of_type(t, first_class) {
            Some(class) if class.kind == ClassKind::Plain => format!("a `{}`", class.name),
            _ => describe(kind).to_string(),
        },
        // SAFETY: a live string.
        ValueKind::Str => format!("{:?}", &*unsafe { crate::runtime::str_ref(v) }),
        _ => describe(kind).to_string(),
    };
    let name = &prog.array_types[k as usize];
    let at = if by_index.is_empty() {
        String::new()
    } else {
        format!(" at index {index}")
    };
    Err(RuntimeError::new(
        ErrorKind::TypeError,
        format!(
            "cannot store {what} in a `{name}`{at} (used as `{}`)",
            ty.map_or("any", |ty| &prog.array_types[ty as usize])
        ),
    ))
}

/// Converts `v` (an `any` value) to `target`. (A string that is none of a
/// type's literals stays what it is, as in JavaScript: a `default:` is for
/// it.)
///
/// # Safety
///
/// `v` must be 0 or a live object of `heap`.
pub(crate) unsafe fn checked_cast(
    heap: &mut Heap,
    prog: &Program,
    first_class: u32,
    v: Raw,
    target: &CastTarget,
) -> Result<Raw, RuntimeError> {
    // SAFETY: guaranteed by the caller.
    unsafe {
        cast(heap, prog, first_class, v, target, false)
            .or_else(|_| cast(heap, prog, first_class, v, target, true))
            .map_err(|e| e.error(prog))
    }
}

/// Why a value does not convert.
enum CastError<'p> {
    /// A value of this kind is none of this type.
    Mismatch(ValueKind, &'p CastTarget),
    /// Reading the value failed.
    Failed(RuntimeError),
}

impl CastError<'_> {
    fn error(self, prog: &Program) -> RuntimeError {
        match self {
            Self::Failed(e) => e,
            Self::Mismatch(kind, target) => {
                let name = target_name(prog, target);
                let name = crate::diagnostics::without_modules(&name).unwrap_or(name);
                let kind = describe(kind);
                RuntimeError::new(
                    ErrorKind::TypeError,
                    format!("cannot convert {kind} to `{name}`"),
                )
            }
        }
    }
}

/// [`checked_cast`], whose error is put in words only for the caller: most
/// values are not of the first types of a union that are tried. `lenient`:
/// string literal types take every string.
///
/// # Safety
///
/// As for [`checked_cast`].
unsafe fn cast<'p>(
    heap: &mut Heap,
    prog: &'p Program,
    first_class: u32,
    v: Raw,
    target: &'p CastTarget,
    lenient: bool,
) -> Result<Raw, CastError<'p>> {
    // SAFETY: guaranteed by the caller.
    let kind = unsafe { heap.kind_of(v) };
    let fail = || CastError::Mismatch(kind, target);
    if crate::runtime::is_nullish(v) {
        // Every slot but an integer one holds `undefined` and `null` (as
        // in JavaScript, where the conversion does nothing).
        match target {
            CastTarget::Prim(p) => {
                if let Some(m) = crate::runtime::missing_value(p.tag(), v == NULL) {
                    return Ok(m);
                }
            }
            CastTarget::Str
            | CastTarget::Class(_)
            | CastTarget::Tuple { .. }
            | CastTarget::Array(_)
            | CastTarget::Dict(_)
            | CastTarget::Iface(..)
            | CastTarget::Object => {
                return Ok(v);
            }
            _ => {}
        }
    }
    let literal = |kind| match kind {
        ValueKind::Object(t) => prog
            .class_of_type(t, first_class)
            .filter(|c| c.kind == ClassKind::ObjectLiteral),
        _ => None,
    };
    match target {
        // SAFETY: as above.
        CastTarget::Rec(i) => unsafe {
            cast(
                heap,
                prog,
                first_class,
                v,
                &prog.casts[*i as usize],
                lenient,
            )
        },
        CastTarget::Object if matches!(kind, ValueKind::Object(_) | ValueKind::Array) => Ok(v),
        CastTarget::Null if v == NULL => Ok(v),
        CastTarget::Undefined if v == UNDEFINED => Ok(v),
        CastTarget::Str if kind == ValueKind::Str => Ok(v),
        // (Of the other strings too, as in JavaScript: which it is is
        // compared where it matters. A union's members are told apart.)
        CastTarget::StrIn(values)
            if kind == ValueKind::Str
                && (lenient || {
                    // SAFETY: a live string.
                    let s = unsafe { crate::runtime::str_ref(v) };
                    values.iter().any(|x| *x == *s)
                }) =>
        {
            Ok(v)
        }
        CastTarget::Union(members) => {
            for m in members {
                // SAFETY: as above.
                if let Ok(raw) = unsafe { cast(heap, prog, first_class, v, m, lenient) } {
                    return Ok(match m {
                        // (Primitives of a union are boxed.)
                        CastTarget::Prim(p) if kind != ValueKind::Prim(p.tag()) => {
                            heap.alloc_prim(p.tag(), raw)
                        }
                        CastTarget::Prim(_) => v,
                        _ => raw,
                    });
                }
            }
            Err(fail())
        }
        CastTarget::Class(c) | CastTarget::Tuple { class: c, .. }
            if instance_of(prog, v, first_class, prog.classes.len() as u32, *c) =>
        {
            Ok(v)
        }
        // An array (as from `JSON.parse`) converts into a new tuple object,
        // its elements converted (a missing one `undefined`).
        CastTarget::Tuple { class, elems } if kind == ValueKind::Array => {
            // SAFETY: a live array.
            let (len, tag) = unsafe { (array_len(v), array_prim(v)) };
            let mut values = Vec::with_capacity(elems.len());
            for (i, t) in elems.iter().enumerate() {
                let x = if (i as u32) < len {
                    // SAFETY: `i` is in bounds.
                    let x = unsafe { array_get(v, i as i64) }.unwrap_or(0);
                    if tag == PRIM_REF {
                        x
                    } else {
                        heap.alloc_prim(tag, x)
                    }
                } else {
                    UNDEFINED
                };
                values.push(match t {
                    None => x,
                    // SAFETY: `x` is 0 or a live object.
                    Some(t) => unsafe { cast(heap, prog, first_class, x, t, lenient) }
                        .map_err(|_| fail())?,
                });
            }
            let meta = &prog.classes[*class as usize];
            let obj = crate::interp::machine::alloc_new(heap, prog, first_class, *class);
            // SAFETY: a new object of the class; the offsets are inside it.
            unsafe {
                for (i, y) in values.into_iter().enumerate() {
                    let name = i.to_string();
                    if let Some((_, off, ek, _)) = meta.fields.iter().find(|f| f.0 == name) {
                        crate::interp::json::write_field(obj, *off, *ek, y);
                    }
                }
            }
            Ok(obj)
        }
        // A closure whose function is called as the target's are.
        CastTarget::Func { params, ret, .. } if matches!(kind, ValueKind::Object(t) if heap.is_closure_type(t)) =>
        {
            // SAFETY: a live closure.
            let f = unsafe { crate::runtime::aux_of(v) } as usize;
            let (own, own_ret) = (prog.infos[f].param_tys.get(1..), prog.funcs[f].ret);
            if own.is_some_and(|own| crate::mir::called_alike(own, own_ret, params, *ret)) {
                Ok(v)
            } else {
                Err(fail())
            }
        }
        CastTarget::Prim(p) => {
            let ValueKind::Prim(k) = kind else {
                return Err(fail());
            };
            let want = p.tag();
            // SAFETY: a boxed primitive holds its value after the header.
            let raw = unsafe { field::<u64>(v, 8) };
            if k == want {
                Ok(raw)
            } else if k == BOOL_TAG || want == BOOL_TAG {
                Err(fail())
            } else {
                Ok(from_f64(want, to_f64(k, raw)))
            }
        }
        CastTarget::Array(elem) if kind == ValueKind::Array => {
            // SAFETY: an array of the heap.
            let tag = unsafe { array_prim(v) };
            match elem.as_deref() {
                None if tag == PRIM_REF => Ok(v),
                // An array of numbers (or booleans) as `any[]`: a new array
                // of the boxed elements.
                None => {
                    // SAFETY: a live array.
                    let n = unsafe { array_len(v) } as i64;
                    let mut items = Vec::with_capacity(n as usize);
                    for i in 0..n {
                        // SAFETY: `i` is in bounds.
                        let x = unsafe { array_get(v, i) }.unwrap_or(0);
                        items.push(heap.alloc_prim(tag, x));
                    }
                    let arr = heap.alloc_array(elem_layout(None), n as u32);
                    for (i, y) in items.into_iter().enumerate() {
                        // SAFETY: `arr` was just allocated with this length.
                        unsafe { crate::runtime::array_set(arr, i as i64, y) };
                    }
                    Ok(arr)
                }
                Some(CastTarget::Prim(p)) if tag == p.tag() => Ok(v),
                // The elements of an `any[]` (boxed, or objects of another
                // representation, as from `JSON.parse`) convert into a new
                // array of the target's representation.
                Some(t) if tag == PRIM_REF => {
                    // SAFETY: a live array.
                    let n = unsafe { array_len(v) } as i64;
                    let mut items = Vec::with_capacity(n as usize);
                    let mut same = !matches!(t, CastTarget::Prim(_));
                    for i in 0..n {
                        // SAFETY: `i` is in bounds; elements are 0 or live
                        // objects.
                        let x = unsafe { array_get(v, i) }.unwrap_or(0);
                        // SAFETY: as above.
                        let y = unsafe { cast(heap, prog, first_class, x, t, lenient) }
                            .map_err(|_| fail())?;
                        same &= y == x;
                        items.push(y);
                    }
                    if same {
                        return Ok(v);
                    }
                    let arr = heap.alloc_array(elem_layout(Some(t)), n as u32);
                    for (i, y) in items.into_iter().enumerate() {
                        // SAFETY: `arr` was just allocated with this length.
                        unsafe { crate::runtime::array_set(arr, i as i64, y) };
                    }
                    Ok(arr)
                }
                _ => Err(fail()),
            }
        }
        // A dynamic object (as from `JSON.parse`) converts into a new
        // dictionary of its (enumerable data) properties.
        // SAFETY: an object of the heap.
        CastTarget::Dict(value) if unsafe { heap.is_dyn(v) } => {
            // SAFETY: a live dynamic object.
            let props = unsafe { heap.dyn_props(v, false) };
            let mut keys = Vec::with_capacity(props.len());
            let mut values = Vec::with_capacity(props.len());
            for (name, p) in props {
                if !matches!(p, crate::runtime::DynProp::Data(_)) {
                    return Err(fail());
                }
                // SAFETY: as above.
                let x = unsafe { heap.dyn_slot_value(v, &name) }.unwrap_or(UNDEFINED);
                let y = match value.as_deref() {
                    None => x,
                    // SAFETY: `x` is 0 or a live object.
                    Some(t) => unsafe { cast(heap, prog, first_class, x, t, lenient) }
                        .map_err(|_| fail())?,
                };
                keys.push(heap.alloc_str(&name));
                values.push(y);
            }
            Ok(dict_new(
                heap,
                elem_layout(value.as_deref()),
                &keys,
                &values,
            ))
        }
        // SAFETY: an object of the heap.
        CastTarget::Dict(value) if unsafe { heap.is_dict(v) } => {
            // SAFETY: a live dictionary; its arrays are live.
            let (keys, values) = unsafe { crate::runtime::dict_entries(v) };
            let tag = unsafe { array_prim(values) };
            let ok = match value.as_deref() {
                None => tag == PRIM_REF,
                Some(CastTarget::Prim(p)) => tag == p.tag(),
                Some(t) => {
                    tag == PRIM_REF && (0..unsafe { array_len(values) } as i64).all(|i| {
                        // SAFETY: `i` is in bounds of both arrays;
                        // elements are 0 or live objects.
                        if unsafe { array_get(keys, i) }.unwrap_or(0) == 0 {
                            return true;
                        }
                        let x = unsafe { array_get(values, i) }.unwrap_or(0);
                        matches!(unsafe { cast(heap, prog, first_class, x, t, lenient) }, Ok(y) if y == x)
                    })
                }
            };
            if ok {
                Ok(v)
            } else {
                Err(fail())
            }
        }
        // An object literal (of an object type converted to an interface
        // with a dictionary property, read by name) converts into a new
        // dictionary of its properties.
        CastTarget::Dict(value) if literal(kind).is_some() => {
            let class = literal(kind).expect("an object literal");
            let mut names: Vec<String> = Vec::with_capacity(class.fields.len());
            // SAFETY: a live object of the class, and its dynamic area.
            unsafe {
                crate::interp::own::each_own_field(heap, class, v, &mut |field, _| {
                    if crate::interp::own::property_of(&field.0) == Some(&field.0) {
                        names.push(field.0.to_string());
                    }
                });
                if let Some(area) = heap.ext_area(v) {
                    names.extend(heap.dyn_props(area, false).into_iter().map(|p| p.0));
                }
            }
            let mut keys = Vec::with_capacity(names.len());
            let mut values = Vec::with_capacity(names.len());
            for name in &names {
                // SAFETY: a live object of the heap.
                let x = unsafe { dyn_get(heap, prog, first_class, v, name, u32::MAX) }
                    .map_err(CastError::Failed)?;
                let y = match value.as_deref() {
                    None => x,
                    // SAFETY: `x` is 0 or a live object.
                    Some(t) => unsafe { cast(heap, prog, first_class, x, t, lenient) }
                        .map_err(|_| fail())?,
                };
                keys.push(heap.alloc_str(name));
                values.push(y);
            }
            Ok(dict_new(
                heap,
                elem_layout(value.as_deref()),
                &keys,
                &values,
            ))
        }
        CastTarget::Iface(i, _)
            if matches!(
                kind,
                ValueKind::Object(_) | ValueKind::Str | ValueKind::Array
            ) && crate::interp::fields::itable(prog, heap, v, first_class, *i as u16)
                .is_some() =>
        {
            Ok(v)
        }
        // An open interface (design doc 11.17): any object, its properties
        // read by name and checked when read.
        CastTarget::Iface(i, _)
            if matches!(kind, ValueKind::Object(_))
                && prog.ifaces.get(*i as usize).is_some_and(|m| m.open) =>
        {
            Ok(v)
        }
        CastTarget::OrNullish { null: true, .. } if v == NULL => Ok(v),
        CastTarget::OrNullish {
            undefined: true, ..
        } if v == UNDEFINED => Ok(v),
        CastTarget::OrNullish { inner, .. } => {
            // SAFETY: as above.
            let raw = unsafe { cast(heap, prog, first_class, v, inner, lenient) }?;
            match **inner {
                CastTarget::Prim(p) if kind != ValueKind::Prim(p.tag()) => {
                    Ok(heap.alloc_prim(p.tag(), raw))
                }
                CastTarget::Prim(_) => Ok(v),
                // (A new object when converted.)
                _ => Ok(raw),
            }
        }
        _ => Err(fail()),
    }
}

/// Inline cache keys of dynamic objects have this bit set (class type ids
/// do not).
const DYN_KEY: u32 = 1 << 31;

/// The slot of `name` in dynamic object `obj`, through cache `ic`.
///
/// # Safety
///
/// `obj` must be a live dynamic object.
unsafe fn dyn_slot(heap: &mut Heap, obj: Raw, name: &str, ic: u32) -> Option<u32> {
    // SAFETY: guaranteed by the caller.
    let shape = unsafe { crate::runtime::dyn_shape(obj) };
    let key = DYN_KEY | shape;
    if let Some(&[k, slot]) = heap.ics.get(ic as usize) {
        if k == key {
            return Some(slot);
        }
    }
    let slot = heap.shapes().slot(shape, name)?;
    if let Some(entry) = heap.ics.get_mut(ic as usize) {
        *entry = [key, slot];
    }
    Some(slot)
}

/// Field `name` of class `class` (type id `t`), through cache `ic`: as
/// inline caches keep it, its place (see `crate::runtime::native::field_code`)
/// and above that its primitive's tag.
pub(crate) fn class_field(
    heap: &mut Heap,
    class: &crate::bytecode::Class,
    t: u32,
    name: &str,
    ic: u32,
) -> Option<u32> {
    if let Some(&[k, at]) = heap.ics.get(ic as usize) {
        if k == t {
            return Some(at);
        }
    }
    // (A method of an object literal is in field `m#fn`.)
    let fields = &class.fields;
    let field = fields.iter().find(|f| f.0 == name);
    let field = field.or_else(|| fields.iter().find(|f| f.0.method_of() == Some(name)));
    let (_, off, elem, _) = field?;
    let code = crate::runtime::native::field_code(*off as u16, elem.size(), elem.is_ref());
    let at = (elem.prim_tag() as u32) << 24 | code;
    if let Some(entry) = heap.ics.get_mut(ic as usize) {
        *entry = [t, at];
    }
    Some(at)
}

/// The field at `at` (see [`class_field`]) of `obj`, as an `any` value.
///
/// # Safety
///
/// `obj` must be a live object of a class with that field.
pub(crate) unsafe fn read_class_field(heap: &mut Heap, obj: Raw, at: u32) -> Raw {
    let (tag, off) = ((at >> 24) as u8, at as u16);
    // SAFETY: guaranteed by the caller.
    unsafe {
        match at >> 16 & 0xff {
            1 => heap.alloc_prim(tag, field::<u8>(obj, off) as Raw),
            4 => heap.alloc_prim(tag, field::<u32>(obj, off) as Raw),
            8 => heap.alloc_prim(tag, field::<u64>(obj, off)),
            _ => crate::runtime::read_ref_field(obj, off),
        }
    }
}

/// Property `name` of `obj` through cache `ic`, when it is a field of its
/// class or a data property of a dynamic object: what most reads find.
///
/// # Safety
///
/// `obj` must be 0 or a live object of `heap`.
pub(crate) unsafe fn dyn_get_field(
    heap: &mut Heap,
    prog: &Program,
    first_class: u32,
    obj: Raw,
    name: &str,
    ic: u32,
) -> Option<Raw> {
    if is_nullish(obj) {
        return None;
    }
    // SAFETY: guaranteed by the caller.
    unsafe {
        if heap.is_dyn(obj) {
            let slot = dyn_slot(heap, obj, name, ic)?;
            return array_get(crate::runtime::dyn_slots(obj), slot as i64);
        }
        let t = crate::runtime::type_id_of(obj);
        let class = prog.class_of_type(t, first_class)?;
        let at = class_field(heap, class, t, name, ic)?;
        Some(read_class_field(heap, obj, at))
    }
}

/// No inline cache (property names known only at run time).
pub(crate) const NO_IC: u32 = u32::MAX;

/// `obj.name` on an `any` value: properties of dynamic objects, fields of
/// class instances, `length` of strings and arrays, otherwise `null`.
///
/// # Safety
///
/// `obj` must be 0 or a live object of `heap`.
pub(crate) unsafe fn dyn_get(
    heap: &mut Heap,
    prog: &Program,
    first_class: u32,
    obj: Raw,
    name: &str,
    ic: u32,
) -> Result<Raw, RuntimeError> {
    // SAFETY: guaranteed by the caller.
    let kind = unsafe { heap.kind_of(obj) };
    // SAFETY: as above.
    if !is_nullish(obj) && unsafe { heap.is_dyn(obj) } {
        // SAFETY: a dynamic object.
        return Ok(match unsafe { dyn_slot(heap, obj, name, ic) } {
            Some(slot) => {
                unsafe { array_get(crate::runtime::dyn_slots(obj), slot as i64) }.unwrap_or(0)
            }
            None => 0,
        });
    }
    if !is_nullish(obj) && unsafe { heap.is_dict(obj) } {
        // SAFETY: a dictionary object.
        return Ok(unsafe {
            match crate::runtime::dict_get(obj, crate::runtime::StrBuilder::from(name).units()) {
                Some(v) => match crate::runtime::dict_value_prim(obj) {
                    PRIM_REF => v,
                    tag => heap.alloc_prim(tag, v),
                },
                None => 0,
            }
        });
    }
    let number = |heap: &mut Heap, x: f64| heap.alloc_prim(F64_TAG, x.to_bits());
    match kind {
        ValueKind::Undefined | ValueKind::Null => Err(RuntimeError::new(
            ErrorKind::TypeError,
            format!(
                "Cannot read properties of {} (reading '{name}')",
                describe(kind)
            ),
        )),
        // SAFETY: strings and arrays of the heap.
        ValueKind::Str if name == "length" => {
            let n = unsafe { str_len(obj) };
            Ok(number(heap, n as f64))
        }
        ValueKind::Array if name == "length" => {
            let n = unsafe { array_len(obj) };
            Ok(number(heap, n as f64))
        }
        ValueKind::Object(t) if prog.class_of_type(t, first_class).is_some() => {
            let class = prog.class_of_type(t, first_class).expect("a class");
            if let Some(short) = class_value_name(class).filter(|_| name == "name") {
                return Ok(heap.alloc_str(short));
            }
            let Some(at) = class_field(heap, class, t, name, ic) else {
                if class.kind == ClassKind::Tuple && name == "length" {
                    let items = class.fields.iter().filter(|f| !is_hidden_field(&f.0));
                    let len = items.count();
                    return Ok(number(heap, len as f64));
                }
                // SAFETY: a live instance of the class.
                if let Some((view, i)) = unsafe { view_element(prog, class, obj, name) } {
                    // SAFETY: as above.
                    return unsafe { view.get(heap, i) }.ok_or_else(|| {
                        let m = "the elements of this array are read by its own type only";
                        RuntimeError::new(ErrorKind::TypeError, m)
                    });
                }
                // SAFETY: a live object.
                return Ok(unsafe {
                    match ext_data(heap, obj, name) {
                        Some(v) => v,
                        None => function_property(heap, prog, first_class, obj, name),
                    }
                });
            };
            // SAFETY: a field of the object's class.
            Ok(unsafe { read_class_field(heap, obj, at) })
        }
        // SAFETY: a live object.
        ValueKind::Object(_) | ValueKind::Array => Ok(unsafe {
            match ext_data(heap, obj, name) {
                Some(v) => v,
                None => function_property(heap, prog, first_class, obj, name),
            }
        }),
        _ => Ok(0),
    }
}

/// `name` and `length` of a function, `undefined` for other values.
///
/// # Safety
///
/// `f` must be a live object of `heap`.
unsafe fn function_property(
    heap: &mut Heap,
    prog: &Program,
    first_class: u32,
    f: Raw,
    name: &str,
) -> Raw {
    if !matches!(name, "name" | "length") {
        return UNDEFINED;
    }
    // SAFETY: guaranteed by the caller.
    match unsafe { function_info(heap, prog, first_class, f) } {
        None => UNDEFINED,
        Some(info) if name == "name" => heap.alloc_str(&info.name),
        Some(info) => heap.alloc_prim(F64_TAG, f64::from(info.length).to_bits()),
    }
}

/// Data property `name` of the dynamic area of `obj` (design doc 11.17),
/// if it has one (an accessor property is not data: see `dyn_prop`).
///
/// # Safety
///
/// `obj` must be a live object of `heap`.
pub(crate) unsafe fn ext_data(heap: &Heap, obj: Raw, name: &str) -> Option<Raw> {
    // SAFETY: guaranteed by the caller.
    unsafe {
        let d = heap.ext_area(obj)?;
        heap.dyn_slot_value(d, name)
    }
}

/// Writes `value` converted to its type to `field` of `obj`, an instance of
/// `class`; a value it does not take is a `TypeError`.
///
/// # Safety
///
/// `obj` must be a live instance of `class` of `heap`, and `value` 0 or a
/// live object.
pub(crate) unsafe fn set_class_field(
    heap: &mut Heap,
    prog: &Program,
    first_class: u32,
    obj: Raw,
    class: &crate::bytecode::Class,
    (name, off, elem, param): &crate::interp::own::Field,
    value: Raw,
) -> Result<(), RuntimeError> {
    // SAFETY: guaranteed by the caller; the offset is of the class.
    unsafe {
        let raw = match param {
            crate::mir::DynParam::Any => value,
            crate::mir::DynParam::Cast(i) => {
                let target = &prog.casts[*i as usize];
                checked_cast(heap, prog, first_class, value, target)?
            }
            crate::mir::DynParam::Unsupported => {
                let text = format!(
                    "field `{name}` of class `{}` cannot be set by reflection",
                    class.name
                );
                return Err(RuntimeError::new(ErrorKind::TypeError, text));
            }
        };
        if elem.is_ref() {
            heap.write_barrier(obj, raw);
        }
        crate::interp::json::write_field(obj, *off, *elem, raw);
    }
    Ok(())
}

/// What remains to do for `dyn_set`: nothing, or calling a setter.
pub(crate) enum SetOutcome {
    Done,
    /// A setter function (a closure taking the value).
    Setter(Raw),
    /// A setter method of the object's class (`set#name`).
    Method(String),
}

/// `obj.name = value` on an `any` value: a field of a class instance by
/// name (the value checked and converted to the field's type), a property
/// of a dynamic object or of the object's dynamic area (design doc 11.17),
/// an entry of a dictionary; strings and primitives cannot have
/// properties.
///
/// # Safety
///
/// `obj` and `value` must be 0 or live objects of `heap`.
pub(crate) unsafe fn dyn_set(
    heap: &mut Heap,
    prog: &Program,
    first_class: u32,
    obj: Raw,
    name: &str,
    value: Raw,
) -> Result<SetOutcome, RuntimeError> {
    // SAFETY: guaranteed by the caller.
    unsafe {
        let kind = heap.kind_of(obj);
        let type_error = |m: String| Err(RuntimeError::new(ErrorKind::TypeError, m));
        match kind {
            ValueKind::Undefined | ValueKind::Null | ValueKind::Str | ValueKind::Prim(_) => {
                return type_error(format!(
                    "cannot set property `{name}` of {}",
                    describe(kind)
                ));
            }
            _ => {}
        }
        if heap.is_dict(obj) {
            let key = heap.alloc_str(name);
            let v = match crate::runtime::dict_value_prim(obj) {
                PRIM_REF => value,
                tag => checked_cast(
                    heap,
                    prog,
                    first_class,
                    value,
                    &CastTarget::Prim(PrimKind::ALL[tag as usize]),
                )?,
            };
            heap.dict_set(obj, key, v);
            return Ok(SetOutcome::Done);
        }
        if kind == ValueKind::Array && name == "length" {
            let number = CastTarget::Prim(PrimKind::F64);
            let len = checked_cast(heap, prog, first_class, value, &number)?;
            heap.set_length(obj, f64::from_bits(len))?;
            return Ok(SetOutcome::Done);
        }
        let area = if heap.is_dyn(obj) {
            obj
        } else {
            if let ValueKind::Object(t) = kind {
                if let Some(class) = prog.class_of_type(t, first_class) {
                    // (Not a method's function: what the object was made
                    // with, as `crate::mir::resolve_flows` relies on.)
                    let own =
                        |f: &&crate::interp::own::Field| f.0 == name && !name.is_compiler_field();
                    if let Some(field) = class.fields.iter().find(own) {
                        set_class_field(heap, prog, first_class, obj, class, field, value)?;
                        return Ok(SetOutcome::Done);
                    }
                    let setter = setter(name);
                    if class.methods.iter().any(|m| m.0 == setter) {
                        return Ok(SetOutcome::Method(setter));
                    }
                    if let Some((view, i)) = view_element(prog, class, obj, name) {
                        let number = CastTarget::Prim(PrimKind::F64);
                        let x = checked_cast(heap, prog, first_class, value, &number)?;
                        if !view.put(i, f64::from_bits(x))? {
                            let m = "the elements of this array are written by its own type only";
                            return type_error(m.into());
                        }
                        return Ok(SetOutcome::Done);
                    }
                }
            }
            match heap.ext_area_or_new(obj) {
                Some(d) => d,
                None => {
                    return type_error(format!(
                        "cannot set property `{name}` of {}",
                        describe(kind)
                    ))
                }
            }
        };
        let shape = crate::runtime::dyn_shape(area);
        match heap.shapes().prop(shape, name) {
            Some(crate::runtime::DynProp::Accessor { set: Some(s), .. }) => {
                let f = array_get(crate::runtime::dyn_slots(area), s as i64).unwrap_or(0);
                Ok(SetOutcome::Setter(f))
            }
            Some(crate::runtime::DynProp::Accessor { set: None, .. }) => type_error(format!(
                "cannot set property `{name}`, which has only a getter"
            )),
            _ => {
                heap.dyn_put(area, name, value)?;
                Ok(SetOutcome::Done)
            }
        }
    }
}

/// The typed array `obj`, an instance of `class`, is, and the index `name`.
///
/// # Safety
///
/// `obj` must be a live instance of `class`.
pub(crate) unsafe fn view_element(
    prog: &Program,
    class: &crate::bytecode::Class,
    obj: Raw,
    name: &str,
) -> Option<(View, u32)> {
    let i = crate::runtime::array_index(name)?;
    // SAFETY: guaranteed by the caller.
    Some((unsafe { View::of(prog, class, obj) }?, i))
}

/// The key of a property, as JavaScript has it.
pub(crate) enum PropertyKey {
    /// An array index (also written as a string, `"0"`).
    Index(u32),
    Name(String),
}

/// The key `k` (an `any` value) is.
///
/// # Safety
///
/// `k` must be 0 or a live object of `heap`.
pub(crate) unsafe fn property_key(heap: &Heap, k: Raw) -> PropertyKey {
    // SAFETY: guaranteed by the caller.
    let number = match unsafe { heap.kind_of(k) } {
        // SAFETY: a boxed primitive holds its value after the header.
        ValueKind::Prim(tag) if tag != BOOL_TAG => to_f64(tag, unsafe { field::<u64>(k, 8) }),
        _ => f64::NAN,
    };
    // (The last `u32` is no index: arrays end before it.)
    let index = number as u32;
    if f64::from(index) == number && index != u32::MAX {
        return PropertyKey::Index(index);
    }
    // SAFETY: guaranteed by the caller.
    let name = unsafe { crate::interp::value::union_to_string(heap, k) };
    match name.parse::<u32>() {
        Ok(i) if i != u32::MAX && i.to_string() == name => PropertyKey::Index(i),
        _ => PropertyKey::Name(name),
    }
}

/// Element `i` of `obj` (an `any` value) when it is an array or a string:
/// boxed when primitive, `undefined` past the end.
///
/// # Safety
///
/// `obj` must be 0 or a live object of `heap`.
pub(crate) unsafe fn dyn_element(
    heap: &mut Heap,
    obj: Raw,
    i: u32,
) -> Option<Result<Raw, RuntimeError>> {
    // SAFETY: guaranteed by the caller.
    unsafe {
        match heap.kind_of(obj) {
            ValueKind::Str => Some(heap.str_index(obj, f64::from(i))),
            ValueKind::Array => Some(Ok(match (array_get(obj, i64::from(i)), array_prim(obj)) {
                (None, _) => crate::runtime::UNDEFINED,
                (Some(raw), PRIM_REF) => raw,
                (Some(raw), tag) => heap.alloc_prim(tag, raw),
            })),
            _ => None,
        }
    }
}

/// The elements of `arr` as `any` values.
///
/// # Safety
///
/// `arr` must be 0 or a live object of `heap`.
pub(crate) unsafe fn array_items(heap: &mut Heap, arr: Raw) -> Result<Vec<Raw>, RuntimeError> {
    // SAFETY: guaranteed by the caller (allocating does not collect).
    unsafe {
        if heap.kind_of(arr) != ValueKind::Array {
            return Ok(Vec::new());
        }
        (0..array_len(arr))
            .filter_map(|i| dyn_element(heap, arr, i))
            .collect()
    }
}

/// `arr[i] = value` on an `any` value that is an array: converted to its
/// elements' representation, or checked to be of their type (as a write
/// through an array of a supertype is); past the end it grows.
///
/// # Safety
///
/// `arr` must be a live array of `heap`, `value` 0 or a live object of it.
pub(crate) unsafe fn dyn_set_element(
    heap: &mut Heap,
    prog: &Program,
    first_class: u32,
    arr: Raw,
    i: u32,
    value: Raw,
) -> Result<(), RuntimeError> {
    let index = i64::from(i);
    // SAFETY: guaranteed by the caller.
    unsafe {
        let v = match array_prim(arr) {
            PRIM_REF => {
                array_store_check(heap, prog, first_class, arr, index, value, None)?;
                value
            }
            tag => {
                let elem = CastTarget::Prim(PrimKind::ALL[tag as usize]);
                checked_cast(heap, prog, first_class, value, &elem)?
            }
        };
        if heap.array_set_shaded(arr, index, v) || heap.array_set_grow(arr, index, v)? {
            return Ok(());
        }
        Err(crate::interp::errors::array_index_error(arr, index))
    }
}

/// `obj[i]` on `any` values: elements of arrays (boxed when primitive) and
/// strings, otherwise the property of that name.
///
/// # Safety
///
/// `obj` and `i` must be 0 or live objects of `heap`.
pub(crate) unsafe fn dyn_index(
    heap: &mut Heap,
    prog: &Program,
    first_class: u32,
    obj: Raw,
    i: Raw,
) -> Result<Raw, RuntimeError> {
    // SAFETY: guaranteed by the caller.
    unsafe {
        let name = match property_key(heap, i) {
            PropertyKey::Index(i) => match dyn_element(heap, obj, i) {
                Some(v) => return v,
                None => i.to_string(),
            },
            PropertyKey::Name(name) => name,
        };
        dyn_get(heap, prog, first_class, obj, &name, NO_IC)
    }
}

/// The element layout of an `any[]`.
pub(crate) fn any_elem_layout() -> crate::runtime::ElemLayout {
    elem_layout(None)
}

/// The element layout of an array (or dictionary) of `elem` values (any
/// value for `None`).
fn elem_layout(elem: Option<&CastTarget>) -> crate::runtime::ElemLayout {
    match elem {
        Some(CastTarget::Prim(p)) => {
            let size = match p {
                PrimKind::U8 | PrimKind::Bool => 1,
                PrimKind::I32 | PrimKind::F32 => 4,
                PrimKind::I64 | PrimKind::F64 => 8,
            };
            crate::runtime::ElemLayout {
                size,
                is_ref: false,
                prim: p.tag(),
            }
        }
        _ => crate::runtime::ElemLayout::REFS,
    }
}

pub(crate) fn dict_new(
    heap: &mut Heap,
    layout: crate::runtime::ElemLayout,
    keys: &[Raw],
    values: &[Raw],
) -> Raw {
    let d = heap.alloc_dict(layout);
    for (k, v) in keys.iter().zip(values) {
        // SAFETY: a new dictionary; `k` is a live string; `v` a value of
        // the value type.
        unsafe { heap.dict_set(d, *k, *v) };
    }
    d
}

/// `d[key]` as a union value: the value (boxed when primitive) or `null`.
///
/// # Safety
///
/// `d` must be a live dictionary and `key` a live string.
pub(crate) unsafe fn dict_get(heap: &mut Heap, d: Raw, key: Raw) -> Raw {
    // SAFETY: guaranteed by the caller.
    unsafe {
        match crate::runtime::dict_get(d, heap.units(key)) {
            None => 0,
            Some(v) => match crate::runtime::dict_value_prim(d) {
                PRIM_REF => v,
                tag => heap.alloc_prim(tag, v),
            },
        }
    }
}

/// `d[key] = v`.
///
/// # Safety
///
/// `d` must be a live dictionary, `key` a live string and `v` a value of
/// the value type.
pub(crate) unsafe fn dict_set(heap: &mut Heap, d: Raw, key: Raw, v: Raw) {
    // SAFETY: guaranteed by the caller.
    unsafe { heap.dict_set(d, key, v) }
}
