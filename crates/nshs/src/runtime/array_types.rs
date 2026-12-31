//! The types of arrays at run time (see `crate::mir::ArrayType`).
//!
//! An array has one type, which writes through sites of other types are
//! checked against. One used as several types none of which has all that the
//! others have (an `any` cast to each) is of `crate::mir::MIXED_ARRAYS`, and
//! its extra reference is the number of the set of them.

use super::{
    array::{array_len, lock_array, retype_array, ARRAY_TY},
    type_id_of, ErrorKind, Heap, Raw, RuntimeError,
};
use crate::mir::{PrimKind, MIXED_ARRAYS};

/// The sets of types of the arrays that have several.
#[derive(Default)]
pub(crate) struct MixedArrays {
    sets: Vec<MixedTypes>,
}

#[derive(Debug, Clone, PartialEq)]
struct MixedTypes {
    types: Vec<u32>,
    /// Two of them store elements in different ways: such an array is empty,
    /// and stays so.
    locked: bool,
}

impl MixedArrays {
    fn number(&mut self, set: MixedTypes) -> usize {
        match self.sets.iter().position(|s| *s == set) {
            Some(i) => i,
            None => {
                self.sets.push(set);
                self.sets.len() - 1
            }
        }
    }

    /// The types are those of another program now: `to` says which.
    pub(crate) fn renumber(&mut self, to: impl Fn(u32) -> Option<u32>) {
        for set in &mut self.sets {
            set.types = set.types.iter().filter_map(|&t| to(t)).collect();
        }
    }
}

impl Heap {
    /// # Safety
    ///
    /// `arr` must be a live array of this heap.
    unsafe fn mixed_types(&self, arr: Raw) -> Option<&MixedTypes> {
        // SAFETY: guaranteed by the caller; the extra reference of an array
        // of this type is a boxed integer.
        unsafe {
            if self.array_type_index(type_id_of(arr)) != Some(MIXED_ARRAYS) {
                return None;
            }
            let set =
                *((self.array_extra(arr) as *const u8).add(crate::gc::HEADER_SIZE) as *const u64);
            self.mixed_arrays.sets.get(set as usize)
        }
    }

    /// The types of `arr`: none for one that the runtime or the host made
    /// and typed code has not seen yet.
    ///
    /// # Safety
    ///
    /// `arr` must be a live array of this heap.
    pub(crate) unsafe fn array_types_of(&self, arr: Raw) -> Vec<u32> {
        // SAFETY: guaranteed by the caller.
        match unsafe { self.mixed_types(arr) } {
            Some(set) => set.types.clone(),
            None => self
                // SAFETY: as above.
                .array_type_index(unsafe { type_id_of(arr) })
                .into_iter()
                .collect(),
        }
    }

    /// Makes `types` the types of `arr`; `locked` when two of them store
    /// elements in different ways, which only an empty array can be of.
    ///
    /// # Safety
    ///
    /// `arr` must be a live array of this heap whose elements are of all the
    /// types, without an extra reference of its own (see
    /// [`Heap::has_own_extra`]).
    pub(crate) unsafe fn set_array_types(&mut self, arr: Raw, types: Vec<u32>, locked: bool) {
        // SAFETY: guaranteed by the caller.
        unsafe {
            if let ([one], false) = (&types[..], locked) {
                self.set_array_extra(arr, 0);
                retype_array(arr, self.array_type_id(*one));
                return;
            }
            debug_assert!(!locked || array_len(arr) == 0);
            let set = self.mixed_arrays.number(MixedTypes { types, locked });
            let set = self.alloc_prim(PrimKind::I32.tag(), set as Raw);
            self.set_array_extra(arr, set);
            retype_array(arr, self.array_type_id(MIXED_ARRAYS));
            if locked {
                lock_array(arr);
            }
        }
    }

    /// Whether `arr` has an extra reference that is not of its types: it is
    /// the match of a regular expression.
    ///
    /// # Safety
    ///
    /// `arr` must be a live array of this heap.
    pub(crate) unsafe fn has_own_extra(&self, arr: Raw) -> bool {
        // SAFETY: guaranteed by the caller.
        unsafe { self.array_extra(arr) != 0 && self.mixed_types(arr).is_none() }
    }

    /// Whether `arr` is locked (see [`Heap::set_array_types`]).
    ///
    /// # Safety
    ///
    /// `arr` must be a live array of this heap.
    pub(crate) unsafe fn is_locked_array(&self, arr: Raw) -> bool {
        // SAFETY: guaranteed by the caller.
        unsafe { self.mixed_types(arr) }.is_some_and(|set| set.locked)
    }

    /// An error when `arr`, an array without capacity, may not get any.
    ///
    /// # Safety
    ///
    /// `arr` must be a live array of this heap.
    #[cold]
    pub(super) unsafe fn check_array_grows(&self, arr: Raw) -> Result<(), RuntimeError> {
        // SAFETY: guaranteed by the caller.
        if unsafe { type_id_of(arr) } == ARRAY_TY || !unsafe { self.is_locked_array(arr) } {
            return Ok(());
        }
        Err(RuntimeError::new(
            ErrorKind::TypeError,
            "cannot add elements to an array used both as one of numbers or booleans and as one \
             of something else",
        ))
    }
}
