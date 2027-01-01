//! The order of blocks, for code that is interpreted.
//!
//! Lowering makes blocks in the order it needs them and inlining appends
//! those of the function it puts in, so many blocks end in a jump to one
//! elsewhere. Native code does not mind (Cranelift has an order of its own),
//! but the interpreter spends a dispatch on each. Two steps:
//!
//! 1. A block that jumps to a short test (the head of a `while`, the end of an
//!    `a && b`) or a return does what is there itself. A test of what the block
//!    has just set is decided then.
//! 2. Every block comes after those that lead to it (but by a way back), next
//!    to one of them where it can. Blocks nothing leads to are dropped.

use crate::mir::{
    cfg::{fold_branches, merge_straight, thread_jumps},
    copyprop::propagate,
    par, Block, BlockId, Function, Inst, MTy, Program, Terminator, Var,
};

/// Orders the blocks of every function.
pub fn arrange_blocks(prog: &mut Program) {
    par::map_mut(&mut prog.funcs, |_, f| {
        if f.blocks.len() > 1 {
            if repeat_short(f) | fold_branches(f) {
                propagate(f);
            }
            known_ways(f);
            thread_jumps(f);
            merge_straight(f);
            order(f);
        }
    });
}

/// The most instructions of a block that others do themselves.
const SHORT: usize = 2;

/// Step 1; returns whether any did.
fn repeat_short(f: &mut Function) -> bool {
    let short: Vec<bool> = f
        .blocks
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let ends = match b.term {
                // (Itself: an empty loop.)
                Terminator::Branch { then, else_, .. } => {
                    ![then, else_].contains(&BlockId(i as u32))
                }
                Terminator::Return(_) => b.insts.is_empty(),
                _ => false,
            };
            ends && b.insts.len() <= SHORT && b.insts.iter().all(is_test)
        })
        .collect();
    let mut changed = false;
    for a in 0..f.blocks.len() {
        let Terminator::Jump(b) = f.blocks[a].term else {
            continue;
        };
        let b = b.0 as usize;
        if a == b || !short[b] || f.blocks[a].handler != f.blocks[b].handler {
            continue;
        }
        let to = f.blocks[b].clone();
        let block = &mut f.blocks[a];
        for (i, inst) in to.insts.iter().enumerate() {
            block.push(inst.clone(), to.loc_at(i));
        }
        (block.term, block.term_loc) = (to.term, to.term_loc);
        changed = true;
    }
    changed
}

/// A branch to a block that only tests the same condition again goes on from
/// there (`(a && b) || c` in a test).
fn known_ways(f: &mut Function) {
    let on = |f: &Function, to: BlockId, when: bool, cond: Var| match f.blocks[to.0 as usize] {
        Block {
            ref insts,
            term:
                Terminator::Branch {
                    cond: again,
                    then,
                    else_,
                },
            ..
        } if insts.is_empty() && again == cond => match when {
            true => then,
            false => else_,
        },
        _ => to,
    };
    for b in 0..f.blocks.len() {
        if let Terminator::Branch { cond, then, else_ } = f.blocks[b].term {
            let (then, else_) = (on(f, then, true, cond), on(f, else_, false, cond));
            f.blocks[b].term = Terminator::Branch { cond, then, else_ };
        }
    }
}

/// Whether `inst` only looks at variables. Not a comparison of `i32`s, which
/// the counting of a loop takes in where it is (`fuse_loop_backedges` of the
/// code generator).
fn is_test(inst: &Inst) -> bool {
    match inst {
        Inst::Const { .. } | Inst::Copy { .. } => true,
        Inst::Compare { ty, .. } => matches!(ty, MTy::F64 | MTy::Bool | MTy::Ref),
        Inst::TypeTest { test, .. } => matches!(
            test,
            crate::mir::TypeTest::Null
                | crate::mir::TypeTest::Undefined
                | crate::mir::TypeTest::Nullish
        ),
        _ => false,
    }
}

/// Step 2.
fn order(f: &mut Function) {
    let n = f.blocks.len();
    let mut seen = vec![false; n];
    seen[0] = true;
    // Blocks and how many of those they lead to are still to be followed;
    // what is done last comes first, so the way a branch falls through to is
    // the last to follow.
    let targets = |f: &Function, b: usize| {
        let block = &f.blocks[b];
        let handler = block.handler.map(|(h, _)| h.0 as usize);
        block.term.successors().chain(handler)
    };
    let mut done = Vec::with_capacity(n);
    let mut stack = vec![(0, targets(f, 0).count())];
    while let Some((b, left)) = stack.last_mut() {
        let Some(k) = left.checked_sub(1) else {
            done.push(*b);
            stack.pop();
            continue;
        };
        *left = k;
        if let Some(t) = targets(f, *b).nth(k) {
            if !std::mem::replace(&mut seen[t], true) {
                stack.push((t, targets(f, t).count()));
            }
        }
    }
    done.reverse();
    if done.iter().copied().eq(0..n) {
        return;
    }
    let mut place = vec![0; n];
    done.iter().enumerate().for_each(|(i, &b)| place[b] = i);
    let mut blocks: Vec<_> = std::mem::take(&mut f.blocks)
        .into_iter()
        .map(Some)
        .collect();
    f.blocks = (done.iter())
        .map(|&b| {
            let mut block = blocks[b].take().expect("each once");
            block.map_targets(|t| place[t]);
            block
        })
        .collect();
}
