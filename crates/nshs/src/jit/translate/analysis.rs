//! What instructions may do that matters to native code.

use cranelift_codegen::ir::MemFlagsData;

use super::ctx::Ctx;
use crate::{
    jit::Callable,
    mir,
    mir::{Inst, Terminator},
    runtime::native::Helper,
};

/// Of loads from memory that never changes, at addresses valid anywhere in
/// a function.
pub(super) fn fixed() -> MemFlagsData {
    MemFlagsData::trusted()
        .with_readonly(true)
        .with_can_move(true)
}

/// Computes which 8-byte words (`bit k` = `[8 + 8*k .. 16 + 8*k)`) of a freshly
/// allocated object are completely overwritten by `FieldSet` instructions in
/// the same block before any read, safepoint, or potentially failing
/// instruction.
pub(super) fn new_object_skip_zero(
    c: &Ctx<'_, '_>,
    block: &mir::Block,
    inst_idx: usize,
    dst: mir::Var,
    class: u32,
) -> u32 {
    if block.handler.is_some() {
        return 0;
    }
    let (size, _) = c.h.prog.class(class);
    if size <= 8 || size > 256 {
        return 0;
    }
    let mut aliases = vec![dst];
    let mut written_bytes = [0u8; 32];
    let mut writes = |offset: u32, elem: mir::ElemKind| {
        for b in offset as usize..offset as usize + elem.size() as usize {
            if let Some(w) = b.checked_sub(8).filter(|w| w >> 3 < 32) {
                written_bytes[w >> 3] |= 1u8 << (w & 7);
            }
        }
    };
    for inst in &block.insts[inst_idx + 1..] {
        if may_collect_inst(c.f, inst, c.ids) {
            break;
        }
        match inst {
            Inst::Copy { dst: d, src } => {
                if aliases.contains(src) {
                    if !aliases.contains(d) {
                        aliases.push(*d);
                    }
                } else {
                    aliases.retain(|a| a != d);
                }
            }
            Inst::FieldSet {
                object,
                offset,
                value,
                elem,
                ..
            } if aliases.contains(object) && !aliases.contains(value) => {
                writes(*offset, *elem);
            }
            Inst::FieldsCopy {
                object,
                src,
                ranges,
            } if aliases.contains(object) && !aliases.contains(src) => {
                for b in ranges.iter().flat_map(|r| r.0..r.1) {
                    writes(b, mir::ElemKind::Bool);
                }
            }
            Inst::FieldsInit { object, fields } if aliases.contains(object) => {
                fields.iter().for_each(|f| writes(f.0, f.1));
            }
            other => {
                if !is_no_fail_inst(c.f, other) {
                    break;
                }
                let mut uses_alias = false;
                other.uses(|v| uses_alias |= aliases.contains(&v));
                if uses_alias {
                    break;
                }
                if let Some(d) = other.def() {
                    aliases.retain(|a| a != &d);
                }
            }
        }
    }
    let mut mask = 0u32;
    for (k, &bm) in written_bytes.iter().enumerate() {
        if bm == 0xFF {
            mask |= 1u32 << k;
        }
    }
    mask
}

/// The variables live across an instruction during which the collector
/// may run, or into an exception handler (whose error object is allocated).
pub(super) fn rooted_vars(
    f: &mir::Function,
    live: &crate::mir::live::Liveness,
    ids: &Callable,
) -> Vec<bool> {
    let mut rooted = vec![false; f.vars.len()];
    for (bi, block) in f.blocks.iter().enumerate() {
        let after = crate::mir::live::live_after(
            block,
            live.live_out.of(bi),
            live.handler_live[bi].as_ref(),
        );
        for (i, inst) in block.insts.iter().enumerate() {
            if may_collect_inst(f, inst, ids) {
                let def = inst.def();
                for v in after.of(i).iter() {
                    if Some(v) != def {
                        rooted[v.0 as usize] = true;
                    }
                }
            }
        }
        if let Some(h) = &live.handler_live[bi] {
            for v in h.view().iter() {
                rooted[v.0 as usize] = true;
            }
        }
        if matches!(block.term, Terminator::Throw(_)) {
            for v in live.live_out.of(bi).iter() {
                rooted[v.0 as usize] = true;
            }
        }
    }
    rooted
}

/// Which functions of `batch` (and everything they directly call) can never
/// allocate or trigger garbage collection: says so in `callable`, as it
/// does of those compiled before. (A call of a function that is not in it
/// goes through the runtime, which may.)
pub(crate) fn compute_no_gc(batch: &[(u32, mir::Function)], callable: &mut Callable) {
    for (i, _) in batch {
        callable.set_no_gc(*i, true);
    }
    loop {
        let mut changed = false;
        for (i, f) in batch {
            if !callable.no_gc(*i) {
                continue;
            }
            let ok = f.blocks.iter().all(|b| {
                b.handler.is_none()
                    && !matches!(b.term, Terminator::Throw(_))
                    && b.insts.iter().all(|i| !may_collect_inst(f, i, callable))
            });
            if !ok {
                callable.set_no_gc(*i, false);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}

pub(super) fn may_collect_inst(f: &mir::Function, inst: &Inst, ids: &Callable) -> bool {
    match inst {
        Inst::Call { func, .. } if ids.no_gc(func.0) => false,
        _ => may_collect(f, inst),
    }
}

fn is_no_fail_inst(f: &mir::Function, inst: &Inst) -> bool {
    !inst.effects(f).may_fail
}

/// Whether the collector may run during a call of helper `h` (it may
/// allocate or call TypeScript code).
pub(super) fn helper_may_collect(h: Helper) -> bool {
    h.takes_ctx()
        && !matches!(
            h,
            Helper::StrCodeUnit
                | Helper::NullFail
                | Helper::ArrayIndexFail
                | Helper::OwnWritten
                | Helper::OwnAre
                | Helper::Tick
                | Helper::Shade
        )
}

/// Whether `f` is a leaf function that can never set `VmCtx::pending`.
pub(crate) fn is_no_fail(f: &mir::Function) -> bool {
    is_leaf(f)
        && f.blocks.iter().all(|b| {
            !matches!(b.term, Terminator::Throw(_) | Terminator::Unreachable)
                && b.insts.iter().all(|i| is_no_fail_inst(f, i))
        })
}

/// Whether `f` neither calls nor allocates, so the collector cannot run
/// while it is active: its references need no GC roots and it needs no
/// stack check. Errors it raises (bounds, `null`) may allocate, so it must
/// not catch them.
pub(super) fn is_leaf(f: &mir::Function) -> bool {
    f.blocks.iter().all(|b| {
        b.handler.is_none()
            && !matches!(b.term, Terminator::Throw(_))
            && b.insts.iter().all(|i| !may_collect(f, i))
    })
}

/// Whether `op` is a byte memory read or write (translated inline).
pub(super) fn is_bytes_op(op: mir::Intrinsic) -> bool {
    use mir::Intrinsic as I;
    matches!(
        op,
        I::BytesGetI8
            | I::BytesGetU8
            | I::BytesGetI16
            | I::BytesGetU16
            | I::BytesGetI32
            | I::BytesGetU32
            | I::BytesGetF32
            | I::BytesGetF64
            | I::BytesGetI64
            | I::BytesSet8
            | I::BytesSet16
            | I::BytesSet32
            | I::BytesSetF32
            | I::BytesSetF64
            | I::BytesSetI64
    )
}

/// Whether the collector may run during `inst` (it calls or allocates).
fn may_collect(f: &mir::Function, inst: &Inst) -> bool {
    let e = inst.effects(f);
    e.calls || e.allocates
}
