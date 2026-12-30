//! The constants of modules (`const PART = 4;`), where they are read.
//!
//! A variable of a module declared with `const` whose value is known when the
//! program is compiled is that value wherever it is read: neither the variable
//! nor what is computed from it alone is looked at when the program runs.

use crate::mir::{cfg::def_counts, fold::fold_function, par, Const, Function, Inst, Program};

/// Replaces reads of constants of modules, and folds what comes to a constant
/// by that, which may be another module constant's value.
pub fn fold_constant_globals(prog: &mut Program) {
    let mut known: Vec<Option<Const>> = vec![None; prog.globals.len()];
    loop {
        let constants = &prog.constants;
        let sets = par::map(&prog.funcs, |_, f| sets(f, constants));
        let mut more = false;
        for (global, value) in sets.into_iter().flatten() {
            let place = &mut known[global as usize];
            more |= place.is_none();
            *place = Some(value);
        }
        if !more {
            return;
        }
        let known = &known;
        par::map_mut(&mut prog.funcs, |_, f| {
            if replace(f, known) {
                fold_function(f);
            }
        });
    }
}

/// The constants `f` gives module constants.
fn sets(f: &Function, constants: &[bool]) -> Vec<(u32, Const)> {
    let insts = || f.blocks.iter().flat_map(|b| &b.insts);
    let set = |inst: &Inst| match *inst {
        Inst::GlobalSet { global, src } if constants.get(global as usize) == Some(&true) => {
            Some((global, src))
        }
        _ => None,
    };
    if !insts().any(|i| set(i).is_some()) {
        return Vec::new();
    }
    let defs = def_counts(f);
    let mut values = vec![None; f.vars.len()];
    for inst in insts() {
        if let Inst::Const { dst, value } = *inst {
            // (A string is read where it is as fast as a variable.)
            let constant = defs[dst.0 as usize] == 1 && !matches!(value, Const::Str(_));
            values[dst.0 as usize] = constant.then_some(value);
        }
    }
    (insts().filter_map(set))
        .filter_map(|(global, src)| Some((global, values[src.0 as usize]?)))
        .collect()
}

fn replace(f: &mut Function, known: &[Option<Const>]) -> bool {
    let mut changed = false;
    for inst in f.blocks.iter_mut().flat_map(|b| &mut b.insts) {
        if let Inst::GlobalGet { dst, global } = *inst {
            if let Some(value) = known[global as usize] {
                *inst = Inst::Const { dst, value };
                changed = true;
            }
        }
    }
    changed
}
