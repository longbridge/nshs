//! Reads of what was just read.
//!
//! `if (owner.owned === null) ...; owner.owned.push(c)` reads the variable of
//! a module and the field twice. The second read is the value of the first
//! when nothing came between that may have written them. Followed along the
//! blocks that only one other leads to.

use crate::{
    diagnostics::map::HashMap,
    mir::{cfg::trees, par, ElemKind, Function, Inst, Program, Var},
};

/// Replaces reads of module variables and fields whose value a variable has.
pub fn reuse_reads(prog: &mut Program) {
    par::map_mut(&mut prog.funcs, |_, f| {
        let reads = |i: &&Inst| matches!(i, Inst::GlobalGet { .. } | Inst::FieldGet { .. });
        let insts = f.blocks.iter().flat_map(|b| &b.insts);
        if insts.filter(reads).nth(1).is_some() {
            reuse(f);
        }
    });
}

/// The variables that have the values of others and of fields.
#[derive(Clone, Default)]
struct Known {
    globals: HashMap<u32, Var>,
    /// By object and offset.
    fields: HashMap<(Var, u32), (Var, ElemKind)>,
}

impl Known {
    /// `v` gets another value.
    fn forget(&mut self, v: Var) {
        self.globals.retain(|_, x| *x != v);
        self.fields.retain(|(o, _), (x, _)| *o != v && *x != v);
    }

    /// A field of `size` bytes at `offset` of some object is written.
    fn written(&mut self, offset: u32, size: u32) {
        (self.fields).retain(|(_, at), (_, elem)| {
            *at + elem.size() as u32 <= offset || offset + size <= *at
        });
    }
}

fn reuse(f: &mut Function) {
    let trees = trees(f);
    let leads: Vec<bool> = {
        let mut leads = vec![false; f.blocks.len()];
        trees
            .iter()
            .filter_map(|t| t.1)
            .for_each(|b| leads[b] = true);
        leads
    };
    let mut after: HashMap<usize, Known> = HashMap::default();
    for (b, from) in trees {
        let mut known = from.map_or_else(Known::default, |b| after[&b].clone());
        for i in 0..f.blocks[b].insts.len() {
            let effects = f.blocks[b].insts[i].effects(f);
            if effects.calls {
                known = Known::default();
            } else if effects.writes_fields {
                known.fields.clear();
            }
            let inst = &mut f.blocks[b].insts[i];
            let mut now = None;
            match *inst {
                Inst::GlobalGet { dst, global } => match known.globals.get(&global) {
                    Some(&src) if f.vars[src.0 as usize] == f.vars[dst.0 as usize] => {
                        *inst = Inst::Copy { dst, src };
                    }
                    _ => now = Some((None, global, dst, ElemKind::Ref)),
                },
                Inst::FieldGet {
                    dst,
                    object,
                    offset,
                    elem,
                    ..
                } => match known.fields.get(&(object, offset)) {
                    Some(&(src, kind))
                        if kind == elem && f.vars[src.0 as usize] == f.vars[dst.0 as usize] =>
                    {
                        *inst = Inst::Copy { dst, src };
                    }
                    _ if dst != object => now = Some((Some(object), offset, dst, elem)),
                    _ => {}
                },
                Inst::GlobalSet { global, src } => now = Some((None, global, src, ElemKind::Ref)),
                Inst::FieldSet {
                    object,
                    offset,
                    value,
                    elem,
                    ..
                } => {
                    known.written(offset, elem.size() as u32);
                    // (Smaller ones may not hold all of the value.)
                    if elem.size() == 8 {
                        now = Some((Some(object), offset, value, elem));
                    }
                }
                _ => {}
            }
            if let Some(d) = f.blocks[b].insts[i].def() {
                known.forget(d);
            }
            match now {
                Some((None, global, v, _)) => {
                    known.globals.insert(global, v);
                }
                Some((Some(object), offset, v, elem)) => {
                    known.fields.insert((object, offset), (v, elem));
                }
                None => {}
            }
        }
        if leads[b] {
            after.insert(b, known);
        }
    }
}
