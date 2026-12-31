//! Typed arrays read and written as `any` values: an element is a property
//! named by its index, not a field of the class (whose fields are how the
//! prelude keeps the bytes).

use crate::{
    bytecode::{Class, Program},
    interp::fields::field,
    mir::{ClassKind, TypedArrayKind},
    runtime::{bytes, Heap, Intrinsic, Raw, RuntimeError, PRIM_F64},
};

/// Where the elements of a typed array are.
pub(crate) struct View {
    pub(crate) kind: TypedArrayKind,
    /// The `u8[]` they are in.
    pub(crate) bytes: Raw,
    /// The byte offset of the first.
    pub(crate) offset: u32,
    pub(crate) len: u32,
}

impl View {
    /// The elements of `raw`, an instance of `class`, when it is a typed
    /// array (or of a class extending one, `Buffer`).
    ///
    /// # Safety
    ///
    /// `raw` must be a live instance of `class`.
    pub(crate) unsafe fn of(prog: &Program, class: &Class, raw: Raw) -> Option<Self> {
        let parent = |c: &&Class| Some(&prog.classes[c.parent? as usize]);
        let kind = std::iter::successors(Some(class), parent).find_map(|c| match c.kind {
            ClassKind::TypedArray(kind) => Some(kind),
            _ => None,
        })?;
        let at = |name: &str| Some(class.fields.iter().find(|f| f.0 == name)?.1 as u16);
        // SAFETY: guaranteed by the caller; the fields have these types.
        unsafe {
            Some(View {
                kind,
                bytes: crate::runtime::read_ref_field(raw, at("__bytes")?),
                offset: field::<u32>(raw, at("__offset")?),
                len: field::<u32>(raw, at("__len")?),
            })
        }
    }

    /// Element `i` (past the end: `undefined`); `None` for a `bigint`, which
    /// only its class's `__get` makes.
    ///
    /// # Safety
    ///
    /// The view must be of a live object of `heap`.
    pub(crate) unsafe fn get(&self, heap: &mut Heap, i: u32) -> Option<Raw> {
        if i >= self.len {
            return Some(crate::runtime::UNDEFINED);
        }
        if self.kind.is_bigint() {
            return None;
        }
        let at = self.offset + i * self.kind.size();
        // SAFETY: guaranteed by the caller.
        let read = unsafe { bytes::typed_array_values(self.kind, self.bytes, at, 1) };
        let x = read.first().copied();
        Some(x.map_or(crate::runtime::UNDEFINED, |x| {
            heap.alloc_prim(PRIM_F64, x.to_bits())
        }))
    }

    /// Stores `x` as element `i`, converted as the array does (past the end:
    /// nothing). `false` when
    /// only its class's `__put` can (`bigint`s, half-precision numbers).
    ///
    /// # Safety
    ///
    /// As for [`Self::get`].
    pub(crate) unsafe fn put(&self, i: u32, x: f64) -> Result<bool, RuntimeError> {
        use TypedArrayKind as K;
        let (op, v) = match self.kind {
            K::BigInt64 | K::BigUint64 | K::Float16 => return Ok(false),
            K::Float32 => (Intrinsic::BytesSetF32, x.to_bits()),
            K::Float64 => (Intrinsic::BytesSetF64, x.to_bits()),
            K::Uint8Clamped => {
                let x = x.clamp(0.0, 255.0).round_ties_even();
                (Intrinsic::BytesSet8, x as u8 as Raw)
            }
            K::Int8 | K::Uint8 => (Intrinsic::BytesSet8, to_int32(x)),
            K::Int16 | K::Uint16 => (Intrinsic::BytesSet16, to_int32(x)),
            K::Int32 | K::Uint32 => (Intrinsic::BytesSet32, to_int32(x)),
        };
        if i < self.len {
            let at = self.offset + i * self.kind.size();
            // SAFETY: guaranteed by the caller.
            unsafe { bytes::bytes_op(op, &[self.bytes, Raw::from(at), v, 1])? };
        }
        Ok(true)
    }
}

fn to_int32(x: f64) -> Raw {
    Raw::from(crate::runtime::num::f64_to_i32(x) as u32)
}
