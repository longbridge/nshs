//! Writes to arrays that only the function making them has.
//!
//! What is written to an array of references is checked, as the array may be
//! of another type than the code writing to it says
//! ([`Inst::ArrayStoreCheck`]). One made here, of that type, that nothing
//! else got yet, is what it says: `map` and `filter` fill such ones.

use crate::mir::{cfg::def_counts, par, Function, Inst, Program, Var};

/// Drops the checks of what is written to such arrays, in every function.
pub fn drop_store_checks(prog: &mut Program) {
    par::map_mut(&mut prog.funcs, |_, f| drop_checks(f));
}

fn drop_checks(f: &mut Function) {
    let insts = || f.blocks.iter().flat_map(|b| &b.insts);
    if !insts().any(|i| matches!(i, Inst::ArrayStoreCheck { .. })) {
        return;
    }
    // By variable, the type of the array made for it.
    let mut own: Vec<Option<u32>> = vec![None; f.vars.len()];
    let defs = def_counts(f);
    for inst in insts() {
        if let Inst::ArrayNew { dst, ty, .. } = *inst {
            if defs[dst.0 as usize] == 1 {
                own[dst.0 as usize] = Some(ty);
            }
        }
    }
    // (To return it is the last thing done with it here.)
    for inst in insts() {
        let mut given = |v: Var| own[v.0 as usize] = None;
        match *inst {
            Inst::ArrayLen { .. } | Inst::ArrayGet { .. } | Inst::ArrayPop { .. } => {}
            Inst::ArrayStoreCheck { value, .. }
            | Inst::ArraySet { value, .. }
            | Inst::ArrayPush { value, .. } => given(value),
            _ => inst.uses(given),
        }
    }
    for inst in f.blocks.iter_mut().flat_map(|b| &mut b.insts) {
        if let Inst::ArrayStoreCheck {
            dst,
            array,
            value,
            ty,
            ..
        } = *inst
        {
            if own[array.0 as usize] == Some(ty) {
                *inst = Inst::Copy { dst, src: value };
            }
        }
    }
}
