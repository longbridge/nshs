//! Copy propagation.
//!
//! Lowering and inlining leave many copies between variables (an argument
//! copied into a parameter, `s += x` computed into a temporary then copied
//! back). Native code does not mind (Cranelift sees through them), but the
//! interpreter spends a dispatch on each. Three steps, repeated while they
//! change something:
//!
//! 1. Within a block and those only it leads to, a read of `d` after `d = s` (a
//!    copy) reads `s` instead, as long as neither has been written since.
//! 2. What only sets a variable nothing reads is removed.
//! 3. `t = op(...); v = t` where `t` is written and read only there becomes `v
//!    = op(...)`.

use crate::{
    diagnostics::map::HashMap,
    mir::{
        cfg::{def_counts, trees, use_counts},
        effects::Effects,
        par,
        small::SmallMap,
        Function, Inst, Program, Var,
    },
};

/// Propagates copies in every function.
pub fn propagate_copies(prog: &mut Program) {
    par::map_mut(&mut prog.funcs, |_, f| propagate(f));
}

/// [`propagate_copies`] in one.
pub(crate) fn propagate(f: &mut Function) {
    loop {
        forward(f);
        let removed = remove_dead(f);
        let coalesced = coalesce(f);
        if !removed && !coalesced {
            break;
        }
    }
}

/// Step 1.
fn forward(f: &mut Function) {
    let mut insts = f.blocks.iter().flat_map(|b| &b.insts);
    if !insts.any(|i| matches!(i, Inst::Copy { .. })) {
        return;
    }
    let mut leads = vec![false; f.blocks.len()];
    let trees = trees(f);
    trees
        .iter()
        .filter_map(|t| t.1)
        .for_each(|b| leads[b] = true);
    let mut after: HashMap<usize, SmallMap<Var, Var>> = HashMap::default();
    let mut alias = SmallMap::default();
    let vars = &f.vars;
    for (b, from) in trees {
        let block = &mut f.blocks[b];
        // (Those of the block before are kept only where there are any.)
        match from.and_then(|b| after.get(&b)) {
            Some(before) => alias.copy_from(before),
            None => alias.clear(),
        }
        for inst in &mut block.insts {
            if !alias.is_empty() {
                inst.uses_mut(|v| {
                    if let Some(s) = alias.get(*v) {
                        *v = s;
                    }
                });
            }
            if let Some(d) = inst.def() {
                alias.retain(|k, s| k != d && s != d);
                if let Inst::Copy { dst, src } = *inst {
                    if dst != src && vars[dst.0 as usize] == vars[src.0 as usize] {
                        alias.insert(dst, src);
                    }
                }
            }
        }
        if !alias.is_empty() {
            block.term.uses_mut(|v| {
                if let Some(s) = alias.get(*v) {
                    *v = s;
                }
            });
            if leads[b] {
                after.entry(b).or_default().copy_from(&alias);
            }
        }
    }
}

/// Step 2.
pub(crate) fn remove_dead(f: &mut Function) -> bool {
    let uses = use_counts(f);
    let vars = &f.vars;
    let mut changed = false;
    for block in &mut f.blocks {
        changed |= block.retain(|_, inst| match (inst, inst.def()) {
            (Inst::Copy { dst, src }, _) if dst == src => false,
            (_, Some(d)) if uses[d.0 as usize] == 0 => {
                // (What has no other effect: a check is an instruction of
                // its own.)
                inst.effects_by(|v| vars[v.0 as usize].is_ref()) != Effects::default()
            }
            _ => true,
        });
    }
    changed
}

/// Step 3.
fn coalesce(f: &mut Function) -> bool {
    let uses = use_counts(f);
    let defs = def_counts(f);
    let vars = &f.vars;
    let mut changed = false;
    // Where the copies are that are not needed any more, in order.
    let mut gone: Vec<usize> = Vec::new();
    for block in &mut f.blocks {
        gone.clear();
        for i in 1..block.insts.len() {
            let Inst::Copy { dst: v, src: t } = block.insts[i] else {
                continue;
            };
            let prev = &block.insts[i - 1];
            if gone.last() == Some(&(i - 1))
                || t == v
                || prev.def() != Some(t)
                || defs[t.0 as usize] != 1
                || uses[t.0 as usize] != 1
                || vars[t.0 as usize] != vars[v.0 as usize]
            {
                continue;
            }
            // An instruction reading the variable it writes must read all
            // its operands first: only simple ones are known to.
            let mut reads_v = false;
            prev.uses(|u| reads_v |= u == v);
            let simple = matches!(
                prev,
                Inst::Const { .. }
                    | Inst::Copy { .. }
                    | Inst::Unary { .. }
                    | Inst::Binary { .. }
                    | Inst::Compare { .. }
                    | Inst::Convert { .. }
                    | Inst::Math { .. }
            );
            if reads_v && !simple {
                continue;
            }
            *block.insts[i - 1].def_mut().expect("writes t") = v;
            gone.push(i);
        }
        if !gone.is_empty() {
            let mut gone = gone.iter().peekable();
            block.retain(|i, _| gone.next_if_eq(&&i).is_none());
            changed = true;
        }
    }
    changed
}
