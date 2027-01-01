//! What arrays may hold: the types they are used as, and the checks of what
//! is written to them (see `crate::runtime::Heap::array_types_of`).

use super::dynamic::{cast, describe};
use crate::{
    bytecode::Program,
    mir::{called_alike, ArrayChecks, CastTarget, ClassKind},
    runtime::{array_prim, type_id_of, ErrorKind, Heap, Raw, RuntimeError, ValueKind, ARRAY_TY},
};

/// Checks the write of `v` at `index` of array `arr` through a site of
/// array type `ty` (`crate::mir::Inst::ArrayStoreCheck`; `None`: through an
/// `any`): when the array has
/// another type (a `Dog[]` used as an `Animal[]`), `v` must be a value of
/// its element type (of its element at `index` for a tuple), with the same
/// representation. Gives what to write: `v`, or for a function called in
/// another way than its elements are an adapter.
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
) -> Result<Raw, RuntimeError> {
    // SAFETY: guaranteed by the caller.
    let tid = unsafe { type_id_of(arr) };
    if tid == ARRAY_TY || ty.is_some_and(|ty| tid == heap.array_type_id(ty)) {
        return Ok(v);
    }
    let mut stored = v;
    // SAFETY: as above.
    for k in unsafe { heap.array_types_of(arr) } {
        let ArrayChecks { elem, by_index, .. } = &prog.array_checks[k as usize];
        let check = usize::try_from(index)
            .ok()
            .and_then(|i| by_index.get(i).copied())
            .unwrap_or(*elem);
        let Some(t) = check else {
            continue;
        };
        // (Any string is one of string literals, as for a cast: which it is
        // is compared where it matters.)
        let target = &prog.casts[t as usize];
        let mut uses = Vec::new();
        // SAFETY: as above.
        let cast = unsafe { cast(heap, prog, first_class, stored, target, true, &mut uses) };
        // (One adapter does for one type: a second is of a function that the
        // first is not.)
        if let Some(x) = cast
            .ok()
            .filter(|&x| x == stored || stored == v && heap.is_function(x))
        {
            // SAFETY: arrays of the value cast.
            unsafe { use_arrays_as(heap, prog, uses) };
            stored = x;
            continue;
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
        return Err(RuntimeError::new(
            ErrorKind::TypeError,
            format!(
                "cannot store {what} in a `{name}`{at} (used as `{}`)",
                ty.map_or("any", |ty| &prog.array_types[ty as usize])
            ),
        ));
    }
    Ok(stored)
}

/// The arrays `uses` are used as arrays of these types from now on: what is
/// written to one later, by whoever has it, is of its type too.
///
/// # Safety
///
/// They must be live arrays of `heap` whose elements are of the type (or that
/// have none).
pub(super) unsafe fn use_arrays_as(heap: &mut Heap, prog: &Program, uses: Vec<(Raw, u32)>) {
    for (arr, ty) in uses {
        // SAFETY: guaranteed by the caller.
        unsafe { use_array_as(heap, prog, arr, ty) };
    }
}

/// # Safety
///
/// As for [`use_arrays_as`].
unsafe fn use_array_as(heap: &mut Heap, prog: &Program, arr: Raw, ty: u32) {
    // SAFETY: guaranteed by the caller.
    unsafe {
        // (The match of a regular expression keeps its type: it has strings.)
        if type_id_of(arr) == heap.array_type_id(ty) || heap.has_own_extra(arr) {
            return;
        }
        let mut types = heap.array_types_of(arr);
        let is = |heap: &mut Heap, of: u32, ty: u32| {
            *heap
                .array_relations
                .entry((of, ty))
                .or_insert_with(|| Relation { prog }.array_is(of, ty))
        };
        if types.iter().any(|&of| is(heap, of, ty)) {
            return;
        }
        types.retain(|&of| !is(heap, ty, of));
        types.push(ty);
        let locked = heap.is_locked_array(arr) || {
            // (Numbers stored as they are and boxed ones, or references.)
            let tag = array_prim(arr);
            types.iter().any(|&t| {
                let checks = &prog.array_checks[t as usize];
                !checks.either && checks.prim.map_or(crate::runtime::PRIM_REF, |p| p.tag()) != tag
            })
        };
        heap.set_array_types(arr, types, locked);
    }
}

/// Which types have all values of others.
struct Relation<'p> {
    prog: &'p Program,
}

impl Relation<'_> {
    /// Whether an array of type `of` holds only what one of type `ty` may,
    /// whatever is written to it. (False when it is not known.)
    fn array_is(&self, of: u32, ty: u32) -> bool {
        let (of, ty) = (
            &self.prog.array_checks[of as usize],
            &self.prog.array_checks[ty as usize],
        );
        if of.prim.is_some() || ty.prim.is_some() {
            // (Numbers are of a union that has them: a write converts to what
            // the array holds.)
            return match (of.prim, ty.prim) {
                (Some(a), Some(b)) => a == b,
                (Some(p), None) => self.elem_is(Some(&CastTarget::Prim(p)), ty.elem),
                _ => false,
            };
        }
        let n = of.by_index.len().max(ty.by_index.len());
        let at =
            |c: &crate::mir::ArrayChecks, i: usize| c.by_index.get(i).copied().unwrap_or(c.elem);
        let cast = |i: Option<u32>| i.map(|i| &self.prog.casts[i as usize]);
        self.elem_is(cast(of.elem), ty.elem)
            && (0..n).all(|i| self.elem_is(cast(at(of, i)), at(ty, i)))
    }

    fn elem_is(&self, of: Option<&CastTarget>, ty: Option<u32>) -> bool {
        match (of, ty) {
            (_, None) => true,
            (None, Some(_)) => false,
            (Some(of), Some(ty)) => self.is(of, &self.prog.casts[ty as usize], &mut Vec::new()),
        }
    }

    /// Whether every value of target `a` is one of `b`; `seen` the pairs of
    /// recursive types being compared.
    fn is(&self, a: &CastTarget, b: &CastTarget, seen: &mut Vec<(u32, u32)>) -> bool {
        use CastTarget as T;
        if a == b {
            return true;
        }
        match (a, b) {
            (T::Rec(i), T::Rec(j)) => {
                if seen.contains(&(*i, *j)) {
                    return true;
                }
                seen.push((*i, *j));
                let (a, b) = (&self.prog.casts[*i as usize], &self.prog.casts[*j as usize]);
                self.is(a, b, seen)
            }
            (T::Rec(i), _) => self.is(&self.prog.casts[*i as usize], b, seen),
            (_, T::Rec(j)) => self.is(a, &self.prog.casts[*j as usize], seen),
            (
                T::OrNullish {
                    inner,
                    null,
                    undefined,
                },
                _,
            ) => {
                let (takes_null, takes_undefined) = takes_nullish(b);
                (takes_null || !null) && (takes_undefined || !undefined) && self.is(inner, b, seen)
            }
            (_, T::OrNullish { inner, .. }) => self.is(a, inner, seen),
            (T::Union(members), _) => members.iter().all(|m| self.is(m, b, seen)),
            (_, T::Union(members)) => members.iter().any(|m| self.is(a, m, seen)),
            (T::Str | T::StrIn(_), T::Str | T::StrIn(_)) => true,
            (
                T::Class(c) | T::Tuple { class: c, .. },
                T::Class(of) | T::Tuple { class: of, .. },
            ) => self
                .instances(*c)
                .all(|c| c == *of || self.prog.instances[*of as usize].contains(&c)),
            (T::Class(c), T::Iface(i, _)) => {
                self.prog.ifaces[*i as usize].open
                    || self
                        .instances(*c)
                        .all(|c| self.prog.dispatch.itable(c, *i).is_some())
            }
            (T::Array { .. } | T::ArrayTuple { .. }, T::Array { elem: None, .. }) => true,
            (T::Array { elem: Some(a), .. }, T::Array { elem: Some(b), .. }) => self.is(a, b, seen),
            (T::ArrayTuple { array, .. }, T::Array { .. }) => self.is(array, b, seen),
            (
                T::Class(_)
                | T::Tuple { .. }
                | T::Array { .. }
                | T::ArrayTuple { .. }
                | T::Dict(_)
                | T::Func { .. }
                | T::Object,
                T::Object,
            ) => true,
            // (Any object is used as a dictionary.)
            (
                T::Class(_)
                | T::Tuple { .. }
                | T::Array { .. }
                | T::ArrayTuple { .. }
                | T::Dict(_)
                | T::Object,
                T::Dict(_),
            ) => true,
            (
                T::Func { params, ret, .. },
                T::Func {
                    params: to,
                    ret: to_ret,
                    ..
                },
            ) => called_alike(params, *ret, to, *to_ret),
            _ => false,
        }
    }
    /// The classes whose objects a value of class `c` may be.
    fn instances(&self, c: u32) -> impl Iterator<Item = u32> + '_ {
        let others = self.prog.instances[c as usize].iter().copied();
        std::iter::once(c).chain(others)
    }
}

/// Whether a cast to `t` gives `null` and `undefined` as they are.
fn takes_nullish(t: &CastTarget) -> (bool, bool) {
    match t {
        CastTarget::OrNullish {
            inner,
            null,
            undefined,
        } => {
            let (n, u) = takes_nullish(inner);
            (*null || n, *undefined || u)
        }
        CastTarget::Null => (true, false),
        CastTarget::Undefined => (false, true),
        CastTarget::Str
        | CastTarget::Class(_)
        | CastTarget::Tuple { .. }
        | CastTarget::Array { .. }
        | CastTarget::ArrayTuple { .. }
        | CastTarget::Dict(_)
        | CastTarget::Iface(..)
        | CastTarget::Object
        | CastTarget::Value
        | CastTarget::Function => (true, true),
        CastTarget::Union(members) => members.iter().fold((false, false), |(n, u), m| {
            let (m, v) = takes_nullish(m);
            (n || m, u || v)
        }),
        CastTarget::Rec(_) => (true, true),
        CastTarget::StrIn(_) | CastTarget::Prim(_) | CastTarget::Func { .. } => (false, false),
    }
}
