//! `JSON` (standard library S5): it walks values by their runtime
//! representation, using the program's class metadata (field names and
//! kinds).

mod parse;
mod typed;
mod write;

pub(crate) use self::{
    typed::{parse_into, write_field},
    write::stringify,
};
use crate::{
    bytecode::Program,
    runtime::{Intrinsic, Raw},
};

/// Whether the result of intrinsic `op` with arguments `a` is a
/// reference (a GC root at the safepoint after it).
pub(crate) fn returns_ref(op: Intrinsic, prog: &Program, a: &[Raw]) -> bool {
    match op {
        Intrinsic::JsonParse => prog.types[a[1] as u32 as usize].is_ref(),
        _ => op.returns_ref(),
    }
}
