//! The constants new objects begin with.
//!
//! A constructor assigns most fields a constant (`this.next = null`), each of
//! which takes a constant and a write. Those of an object nothing else has
//! seen yet move to its creation, as one instruction
//! ([`Inst::FieldsInit`]): interpreted code takes one step for all of them,
//! and there is less code to keep and to compile.

use crate::{
    diagnostics::map::HashMap,
    mir::{
        cfg::def_counts, copyprop::remove_dead, par, Block, Const, ElemKind, Function, Inst,
        Program, Var,
    },
};

/// The part of an object whose first values are gathered: its header and 64
/// words.
const BYTES: u32 = 8 + 64 * 8;

/// Gathers the first values of new objects in every function.
pub fn gather_first_values(prog: &mut Program) {
    par::map_mut(&mut prog.funcs, |_, f| {
        let makes = |b: &Block| b.insts.iter().any(|i| matches!(i, Inst::NewObject { .. }));
        if f.blocks.iter().any(makes) && gather(f) {
            remove_dead(f);
        }
    });
}

/// The variables that are one constant wherever they are read.
fn constants(f: &Function) -> HashMap<Var, Const> {
    let defs = def_counts(f);
    let insts = f.blocks.iter().flat_map(|b| &b.insts);
    insts
        .filter_map(|inst| match *inst {
            Inst::Const { dst, value } if defs[dst.0 as usize] == 1 => Some((dst, value)),
            _ => None,
        })
        // (A string is an object, whose address the code does not know.)
        .filter(|(_, value)| !matches!(value, Const::Str(_)))
        .collect()
}

fn gather(f: &mut Function) -> bool {
    let constants = constants(f);
    let refs: Vec<bool> = f.vars.iter().map(|t| t.is_ref()).collect();
    let mut changed = false;
    for block in &mut f.blocks {
        let mut at = 0;
        while at < block.insts.len() {
            if let Inst::NewObject { dst, .. } = block.insts[at] {
                let FirstValues { fields, gone } = first_values(block, &refs, at, dst, &constants);
                changed |= !gone.is_empty();
                let loc = block.loc_at(at);
                block.retain(|i, _| !gone.contains(&i));
                if !fields.is_empty() {
                    block.insert(
                        at + 1,
                        Inst::FieldsInit {
                            object: dst,
                            fields,
                        },
                        loc,
                    );
                }
            }
            at += 1;
        }
    }
    changed
}

/// The constants written to a new object before anything else than a write of
/// a field uses it.
#[derive(Default)]
struct FirstValues {
    fields: Vec<(u32, ElemKind, Const)>,
    /// The writes to leave out: of these, and of what new objects have.
    gone: Vec<usize>,
}

/// Those of `object`, which instruction `at` makes. `refs`: which variables
/// hold references.
fn first_values(
    block: &Block,
    refs: &[bool],
    at: usize,
    object: Var,
    constants: &HashMap<Var, Const>,
) -> FirstValues {
    let mut first = FirstValues::default();
    let mut moved = Vec::new();
    let mut names = vec![object];
    // The bytes written so far.
    let mut written: Vec<(u32, u32)> = Vec::new();
    for (i, inst) in block.insts.iter().enumerate().skip(at + 1) {
        match *inst {
            Inst::FieldSet {
                object,
                offset,
                value,
                elem,
                ..
            } if names.contains(&object) && !names.contains(&value) => {
                let end = offset + elem.size() as u32;
                let again = written.iter().any(|&(s, e)| offset < e && s < end);
                written.push((offset, end));
                let Some(value) = constants.get(&value).filter(|_| !again) else {
                    continue;
                };
                if elem.is_ref() && *value == Const::Undefined {
                    // (Memory of new objects is zero, which is `undefined`.)
                    first.gone.push(i);
                } else if end <= BYTES {
                    first.fields.push((offset, elem, *value));
                    moved.push(i);
                }
            }
            Inst::Copy { dst, src } if names.contains(&src) => {
                if !names.contains(&dst) {
                    names.push(dst);
                }
            }
            _ => {
                let mut used = false;
                inst.uses(|v| used |= names.contains(&v));
                // (A handler sees what was written before the failure.)
                let fails = inst.effects_by(|v| refs[v.0 as usize]).may_fail;
                if used || fails && block.handler.is_some() {
                    break;
                }
                names.retain(|v| inst.def() != Some(*v));
            }
        }
    }
    // (A single one is as well off where it is.)
    if moved.len() > 1 {
        first.gone.extend(moved);
    } else {
        first.fields.clear();
    }
    first
}
