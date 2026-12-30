//! Objects made from others (`{ ...style, opacity: 0.5 }`).
//!
//! Such a literal reads each property of the other object and writes it to the
//! new one. Where both have it at the same place, as objects of one type do,
//! the new object is made where the reads are, and gets them all as one copy of
//! memory ([`Inst::FieldsCopy`]).

use crate::{
    diagnostics::map::HashMap,
    mir::{
        cfg::{def_counts, use_counts},
        par, ElemKind, Function, Inst, Program, Var,
    },
};

/// The fewest properties to copy at once.
const FEW: usize = 4;

/// Copies what objects get from others at once, in every function.
pub fn copy_objects(prog: &mut Program) {
    par::map_mut(&mut prog.funcs, |_, f| {
        let insts = || f.blocks.iter().flat_map(|b| &b.insts);
        if insts().any(|i| matches!(i, Inst::NewObject { .. }))
            && (insts().filter(|i| matches!(i, Inst::FieldGet { .. })))
                .nth(FEW - 1)
                .is_some()
        {
            copy(f);
        }
    });
}

/// A read of a field, of a variable read nowhere but in one write.
#[derive(Clone, Copy)]
struct Read {
    block: usize,
    at: usize,
    object: Var,
    offset: u32,
    elem: ElemKind,
}

/// A new object and the reads and writes that are to become a copy.
struct Found {
    /// Where the object is made.
    block: usize,
    at: usize,
    reads: Vec<Read>,
    writes: Vec<usize>,
}

fn copy(f: &mut Function) {
    let (defs, uses) = (def_counts(f), use_counts(f));
    let once = |v: Var| defs[v.0 as usize] == 1 && uses[v.0 as usize] == 1;
    let mut reads: HashMap<Var, Read> = HashMap::default();
    for (block, b) in f.blocks.iter().enumerate() {
        for (at, inst) in b.insts.iter().enumerate() {
            if let Inst::FieldGet {
                dst,
                object,
                offset,
                elem,
                ..
            } = *inst
            {
                if once(dst) {
                    let read = Read {
                        block,
                        at,
                        object,
                        offset,
                        elem,
                    };
                    reads.insert(dst, read);
                }
            }
        }
    }
    while let Some(found) = find(f, &defs, &reads) {
        let Read {
            block: from,
            object: src,
            ..
        } = found.reads[0];
        let last = (found.reads.iter()).map(|r| r.at).max().expect("some");
        // What makes the object moves to where the last read is.
        let mut made = vec![f.blocks[found.block].insts[found.at].clone()];
        let loc = f.blocks[found.block].loc_at(found.at);
        let object = made[0].def().expect("an object");
        let mut gone = vec![(found.block, found.at)];
        if let Some(init @ Inst::FieldsInit { .. }) = f.blocks[found.block].insts.get(found.at + 1)
        {
            made.push(init.clone());
            gone.push((found.block, found.at + 1));
        }
        made.push(Inst::FieldsCopy {
            object,
            src,
            ranges: ranges(&found.reads),
        });
        gone.extend(found.writes.iter().map(|w| (found.block, *w)));
        gone.extend(found.reads.iter().map(|r| (from, r.at)));
        reads.retain(|_, r| !gone.contains(&(r.block, r.at)));
        let place = last - (gone.iter()).filter(|g| g.0 == from && g.1 < last).count();
        for b in [from, found.block] {
            f.blocks[b].retain(|i, _| !gone.contains(&(b, i)));
            if from == found.block {
                break;
            }
        }
        for (i, inst) in made.into_iter().enumerate() {
            f.blocks[from].insert(place + i, inst, loc);
        }
        // (Where the others are now.)
        for (block, b) in f.blocks.iter().enumerate() {
            for (at, inst) in b.insts.iter().enumerate() {
                if let Some(read) = inst.def().and_then(|d| reads.get_mut(&d)) {
                    (read.block, read.at) = (block, at);
                }
            }
        }
    }
}

/// The next object to make from another.
fn find(f: &Function, defs: &[u32], reads: &HashMap<Var, Read>) -> Option<Found> {
    for (block, b) in f.blocks.iter().enumerate() {
        for (at, inst) in b.insts.iter().enumerate() {
            let Inst::NewObject { dst, .. } = *inst else {
                continue;
            };
            if defs[dst.0 as usize] != 1 {
                continue;
            }
            let mut found = Found {
                block,
                at,
                reads: Vec::new(),
                writes: Vec::new(),
            };
            let mut written = Vec::new();
            for (i, inst) in b.insts.iter().enumerate().skip(at + 1) {
                match *inst {
                    Inst::FieldsInit { object, ref fields } if object == dst && i == at + 1 => {
                        written.extend(fields.iter().map(|f| f.0));
                    }
                    Inst::FieldSet {
                        object,
                        offset,
                        value,
                        elem,
                        ..
                    } if object == dst && value != dst => {
                        let same = |r: &&Read| {
                            (r.offset, r.elem) == (offset, elem)
                                && !written.contains(&offset)
                                && (found.reads.first())
                                    .is_none_or(|x| (x.block, x.object) == (r.block, r.object))
                        };
                        if let Some(read) = reads.get(&value).filter(same) {
                            found.reads.push(*read);
                            found.writes.push(i);
                        }
                        written.push(offset);
                    }
                    _ => {
                        let mut used = false;
                        inst.uses(|v| used |= v == dst);
                        if used {
                            break;
                        }
                    }
                }
            }
            if found.reads.len() >= FEW && movable(f, &found) {
                return Some(found);
            }
        }
    }
    None
}

/// Whether the reads of `found` can be done where the last is, and the object
/// made there.
fn movable(f: &Function, found: &Found) -> bool {
    let from = found.reads[0].block;
    let insts = &f.blocks[from].insts;
    let places = || found.reads.iter().map(|r| r.at);
    let (first, last) = (places().min().expect("some"), places().max().expect("some"));
    let object = found.reads[0].object;
    let still = insts[first..last].iter().all(|inst| {
        let e = inst.effects(f);
        !e.calls
            && !e.writes_fields
            && !matches!(
                inst,
                Inst::FieldSet { .. } | Inst::FieldsInit { .. } | Inst::FieldsCopy { .. }
            )
            && inst.def() != Some(object)
    });
    if !still {
        return false;
    }
    if from == found.block {
        return true;
    }
    // One object each time the reads are done: no way round leads to where it
    // is made but through them.
    let mut seen = vec![false; f.blocks.len()];
    seen[from] = true;
    let mut work = vec![found.block];
    while let Some(b) = work.pop() {
        let handler = f.blocks[b].handler.map(|(h, _)| h.0 as usize);
        for to in f.blocks[b].term.successors().chain(handler) {
            if to == found.block {
                return false;
            }
            if !std::mem::replace(&mut seen[to], true) {
                work.push(to);
            }
        }
    }
    true
}

/// The bytes of the fields read, as start and end, those next to each other
/// together.
fn ranges(reads: &[Read]) -> Vec<(u32, u32)> {
    let mut fields: Vec<_> = (reads.iter())
        .map(|r| (r.offset, r.offset + r.elem.size() as u32))
        .collect();
    fields.sort_unstable();
    let mut out: Vec<(u32, u32)> = Vec::new();
    for (start, end) in fields {
        match out.last_mut() {
            Some(last) if last.1 == start => last.1 = end,
            _ => out.push((start, end)),
        }
    }
    out
}
