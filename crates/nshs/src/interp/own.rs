//! The own properties of class instances among the fields of their class
//! (see `crate::runtime::OwnLists`).

use crate::{
    bytecode::{Class, OwnFields},
    diagnostics::names::{is_hidden_field, MemberName},
    mir::{items::Name, DynParam, ElemKind},
    runtime::{array_index, sort_index_names, str_ref, Heap, Raw, OWN_IF_DEFINED},
};

/// Whether `raw`, a field of kind `elem`, holds `undefined`.
pub(crate) fn is_undefined(elem: ElemKind, raw: Raw) -> bool {
    crate::runtime::missing_value(elem.prim_tag(), false) == Some(raw)
}

/// The name of the property field `name` of an object is: its own, that of
/// a method or an accessor of an object literal (fields `m#fn`, `get#x#fn`);
/// none for private and other hidden fields.
pub(crate) fn property_of(name: &str) -> Option<&str> {
    match name.method_of() {
        Some(m) => Some(m.accessor_of().unwrap_or(m)),
        None => (!is_hidden_field(name)).then_some(name),
    }
}

/// A field of a class: its name, offset, representation and conversion.
pub(crate) type Field = (Name, u32, ElemKind, DynParam);

/// Whether field `i` of `raw`, an instance of `class`, is what the standard
/// library keeps in it: no property that JS lists. (The `name` of an error
/// is one once it is not that of its class.)
///
/// # Safety
///
/// `raw` must be a live instance of `class`.
unsafe fn is_internal(class: &Class, raw: Raw, i: usize) -> bool {
    if class.internal.get(i) != Some(&true) {
        return false;
    }
    let (field, off, elem, _) = &class.fields[i];
    let of = class.error.as_ref().filter(|_| **field == *"name");
    of.is_none_or(|class| {
        // SAFETY: guaranteed by the caller; the field is a string.
        let name = unsafe { crate::interp::read::read(raw, *off, *elem) };
        // SAFETY: as above.
        name == 0 || **class == *"DOMException" || unsafe { *str_ref(name) == **class }
    })
}

/// Calls `f` with the fields of `raw`, an instance of `class`, that are
/// properties of it, in the order of the properties, and their values.
///
/// # Safety
///
/// `raw` must be a live instance of `class` of `heap`.
pub(crate) unsafe fn each_own_field<'c>(
    heap: &Heap,
    class: &'c Class,
    raw: Raw,
    f: &mut dyn FnMut(&'c Field, Raw),
) {
    // (An error's constructor sets its `name` after its fields have their
    // first values.)
    let mut error_name = None;
    let mut each = |i: usize, v: Raw| {
        // SAFETY: guaranteed by the caller.
        if unsafe { is_internal(class, raw, i) } {
            return;
        }
        match class.internal.get(i) {
            Some(true) => error_name = Some((i, v)),
            _ => f(&class.fields[i], v),
        }
    };
    // SAFETY: guaranteed by the caller.
    unsafe { each_field(heap, class, raw, &mut each) };
    if let Some((i, v)) = error_name {
        f(&class.fields[i], v);
    }
}

/// [`each_own_field`] by the fields' indices, also of the internal ones.
///
/// # Safety
///
/// As for [`each_own_field`].
unsafe fn each_field(heap: &Heap, class: &Class, raw: Raw, f: &mut dyn FnMut(usize, Raw)) {
    let fields = &class.fields;
    let scan = class.own.0.get_or_init(|| own_fields_of(class));
    // SAFETY: guaranteed by the caller; the offsets are of its class.
    let value = |i: usize| unsafe { crate::interp::read::read(raw, fields[i].1, fields[i].2) };
    let defined = |i: usize| !is_undefined(fields[i].2, value(i));
    // SAFETY: guaranteed by the caller.
    let list = unsafe { heap.own_list_and_split(raw) };
    let mut own: Vec<usize> = Vec::new();
    match list {
        None if !scan.indexed => {
            for i in 0..fields.len() {
                f(i, value(i));
            }
            return;
        }
        None => own.extend(0..fields.len()),
        Some((list, split)) => {
            own.reserve(split);
            for &entry in &list[..split] {
                let i = (entry & !OWN_IF_DEFINED) as usize;
                if entry & OWN_IF_DEFINED == 0 || defined(i) {
                    own.push(i);
                }
            }
            let listed = own.len();
            let mut add = |i: &u32| {
                let i = *i as usize;
                if !own[..listed].contains(&i) && defined(i) {
                    own.push(i);
                }
            };
            // (By eight words: most are as they were.)
            for (k, new) in scan.new.chunks(8).enumerate() {
                let first = k * 8;
                let off = scan.start + first as u32 * 8;
                // SAFETY: guaranteed by the caller; words of its class.
                let now = unsafe { crate::interp::read::words(raw, off, new.len()) };
                if now == new {
                    continue;
                }
                for w in (0..new.len()).filter(|&w| now[w] != new[w]) {
                    let held = scan.at[first + w] as usize..scan.at[first + w + 1] as usize;
                    scan.fields[held].iter().for_each(&mut add);
                }
            }
            scan.others.iter().for_each(&mut add);
            // (In the order of the list, then of the class.)
            let place = |i: usize| {
                let of = |e: &u32| (e & !OWN_IF_DEFINED) as usize == i;
                let at = list[split..].iter().position(of);
                at.unwrap_or(list.len() + i)
            };
            if own.len() - listed > 1 {
                own[listed..].sort_by_cached_key(|&i| place(i));
            }
        }
    }
    if scan.indexed {
        sort_index_names(&mut own, |&i| index_name(&fields[i].0));
    }
    for i in own {
        f(i, value(i));
    }
}

/// The array index that field `name` is the property of, if any.
fn index_name(name: &str) -> Option<u32> {
    property_of(name).and_then(array_index)
}

/// [`Class::own`] of `class`.
fn own_fields_of(class: &Class) -> OwnFields {
    let word = |i: u32| class.fields[i as usize].1 / 8;
    let mut order: Vec<u32> = (0..class.fields.len() as u32).collect();
    order.sort_by_key(|&i| word(i));
    let first = order.first().map_or(0, |&i| word(i));
    let count = order.last().map_or(0, |&i| word(i) - first + 1);
    let mut out = OwnFields {
        start: first * 8,
        new: vec![0; count as usize],
        at: Vec::with_capacity(count as usize + 1),
        fields: Vec::new(),
        others: Vec::new(),
        indexed: class.fields.iter().any(|f| index_name(&f.0).is_some()),
    };
    let mut order = order.into_iter().peekable();
    for w in first..first + count {
        out.at.push(out.fields.len() as u32);
        while let Some(i) = order.next_if(|&i| word(i) == w) {
            let elem = class.fields[i as usize].2;
            // (An integer field is never `undefined`.)
            match crate::runtime::missing_value(elem.prim_tag(), false) {
                Some(missing) => {
                    let shift = class.fields[i as usize].1 % 8 * 8;
                    out.new[(w - first) as usize] |= missing << shift;
                    out.fields.push(i);
                }
                None => out.others.push(i),
            }
        }
    }
    out.at.push(out.fields.len() as u32);
    out
}

/// Whether field `field` of `raw` is a property of it (see
/// [`each_own_field`]).
///
/// # Safety
///
/// As for [`each_own_field`].
pub(crate) unsafe fn has_own_field(heap: &Heap, class: &Class, raw: Raw, field: usize) -> bool {
    let (_, off, elem, _) = &class.fields[field];
    // SAFETY: guaranteed by the caller; the offset is of its class.
    unsafe {
        let Some(list) = heap.own_list(raw) else {
            return true;
        };
        list.contains(&(field as u32))
            || !is_undefined(*elem, crate::interp::read::read(raw, *off, *elem))
    }
}
