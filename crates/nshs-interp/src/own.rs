//! The own properties of class instances among the fields of their class
//! (see `nshs_runtime::OwnLists`).

use nshs_bytecode::{Class, OwnFields};
use nshs_diagnostics::names::{is_hidden_field, MemberName};
use nshs_mir::{items::Name, DynParam, ElemKind};
use nshs_runtime::{array_index, sort_index_names, Heap, Raw, OWN_IF_DEFINED};

/// Whether `raw`, a field of kind `elem`, holds `undefined`.
pub(crate) fn is_undefined(elem: ElemKind, raw: Raw) -> bool {
    nshs_runtime::missing_value(elem.prim_tag(), false) == Some(raw)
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
    let fields = &class.fields;
    let scan = class.own.0.get_or_init(|| own_fields_of(class));
    // SAFETY: guaranteed by the caller; the offsets are of its class.
    let value = |i: usize| unsafe { crate::read::read(raw, fields[i].1, fields[i].2) };
    let defined = |i: usize| !is_undefined(fields[i].2, value(i));
    // SAFETY: guaranteed by the caller.
    let list = unsafe { heap.own_list_and_split(raw) };
    let mut own: Vec<usize> = Vec::new();
    match list {
        None if !scan.indexed => {
            for (i, m) in fields.iter().enumerate() {
                f(m, value(i));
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
                let now = unsafe { crate::read::words(raw, off, new.len()) };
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
        f(&fields[i], value(i));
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
            match nshs_runtime::missing_value(elem.prim_tag(), false) {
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
        list.contains(&(field as u32)) || !is_undefined(*elem, crate::read::read(raw, *off, *elem))
    }
}
