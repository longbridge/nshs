//! Variable liveness (backward dataflow over the CFG).
//!
//! Native code uses it to clear the GC root slots of reference variables
//! once they are dead, so that the collector does not keep their objects
//! alive (design doc 6.2).

use crate::mir::{Block, Function, Var};

/// A set of variables of one function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarSet(Vec<u64>);

impl VarSet {
    pub fn new(n: usize) -> Self {
        Self(vec![0; n.div_ceil(64)])
    }

    pub fn contains(&self, v: Var) -> bool {
        let i = v.0 as usize;
        self.0[i / 64] >> (i % 64) & 1 != 0
    }

    pub fn insert(&mut self, v: Var) {
        let i = v.0 as usize;
        self.0[i / 64] |= 1 << (i % 64);
    }

    pub fn remove(&mut self, v: Var) {
        let i = v.0 as usize;
        self.0[i / 64] &= !(1 << (i % 64));
    }

    /// Adds the members of `other`.
    pub fn union(&mut self, other: VarsRef) {
        add(&mut self.0, other.0);
    }

    pub fn view(&self) -> VarsRef<'_> {
        VarsRef(&self.0)
    }
}

/// A set of variables that is a part of others' memory.
#[derive(Debug, Clone, Copy)]
pub struct VarsRef<'a>(&'a [u64]);

impl<'a> VarsRef<'a> {
    pub fn contains(self, v: Var) -> bool {
        let i = v.0 as usize;
        self.0[i / 64] >> (i % 64) & 1 != 0
    }

    /// The members, in increasing order.
    pub fn iter(self) -> impl Iterator<Item = Var> + 'a {
        bits(self.0)
    }

    pub fn to_set(self) -> VarSet {
        VarSet(self.0.to_vec())
    }
}

/// Sets of variables of one function, such as one for each block.
#[derive(Debug, Clone)]
pub struct VarSets {
    /// How many words of `sets` each takes.
    words: usize,
    sets: Vec<u64>,
}

impl VarSets {
    /// `sets` empty sets of the `vars` variables of a function.
    fn new(vars: usize, sets: usize) -> Self {
        let words = vars.div_ceil(64);
        Self {
            words,
            sets: vec![0; sets * words],
        }
    }

    pub fn of(&self, i: usize) -> VarsRef<'_> {
        VarsRef(&self.sets[i * self.words..][..self.words])
    }

    fn of_mut(&mut self, i: usize) -> &mut [u64] {
        &mut self.sets[i * self.words..][..self.words]
    }
}

/// Adds the members of `other` to `set`; returns whether it changed.
fn add(set: &mut [u64], other: &[u64]) -> bool {
    let mut changed = false;
    for (a, b) in set.iter_mut().zip(other) {
        let n = *a | b;
        changed |= n != *a;
        *a = n;
    }
    changed
}

/// The variables of a set given as bits, in increasing order.
pub fn bits(words: &[u64]) -> impl Iterator<Item = Var> + '_ {
    words.iter().enumerate().flat_map(|(w, &bits)| {
        let mut left = bits;
        std::iter::from_fn(move || {
            (left != 0).then(|| {
                let b = left.trailing_zeros();
                left &= left - 1;
                Var((w * 64) as u32 + b)
            })
        })
    })
}

/// Live variables at the start and end of each block.
#[derive(Debug, Clone)]
pub struct Liveness {
    pub live_in: VarSets,
    pub live_out: VarSets,
    /// For blocks with a handler: the variables the handler may read
    /// (live throughout the block, since any instruction may throw).
    pub handler_live: Vec<Option<VarSet>>,
}

/// Computes the liveness of `f`'s variables.
pub fn liveness(f: &Function) -> Liveness {
    let n = f.vars.len();
    let nb = f.blocks.len();
    let mut live_in = VarSets::new(n, nb);
    let mut live_out = VarSets::new(n, nb);
    // What each block reads before it writes it, and what it writes.
    let mut writes = VarSets::new(n, nb);
    for (b, block) in f.blocks.iter().enumerate() {
        let (reads, writes) = (live_in.of_mut(b), writes.of_mut(b));
        let word = |v: Var| (v.0 as usize / 64, 1 << (v.0 % 64));
        let read = |reads: &mut [u64], v: Var| {
            let (w, bit) = word(v);
            reads[w] |= bit;
        };
        block.term.uses(|v| read(reads, v));
        for inst in block.insts.iter().rev() {
            if let Some(d) = inst.def() {
                let (w, bit) = word(d);
                reads[w] &= !bit;
                writes[w] |= bit;
            }
            inst.uses(|v| read(reads, v));
        }
    }
    // (Blocks mostly come after those that jump to them: without a jump
    // back one round, the last block first, finds it all.)
    let again = crate::mir::cfg::goes_back(f);
    let mut handler = VarSet::new(n);
    loop {
        let mut changed = false;
        for b in (0..nb).rev() {
            let block = &f.blocks[b];
            for s in block.term.successors() {
                add(live_out.of_mut(b), live_in.of(s).0);
            }
            if let Some((h, catch)) = block.handler {
                handler.0.copy_from_slice(live_in.of(h.0 as usize).0);
                handler.remove(catch);
                add(live_out.of_mut(b), &handler.0);
                // (Any instruction may throw, before it writes too.)
                if !block.insts.is_empty() {
                    changed |= add(live_in.of_mut(b), &handler.0);
                }
            }
            let out = live_out.of(b).0.iter().zip(writes.of(b).0);
            for (x, (out, w)) in live_in.of_mut(b).iter_mut().zip(out) {
                let new = *x | (out & !w);
                changed |= new != *x;
                *x = new;
            }
        }
        if !changed || !again {
            break;
        }
    }
    let handler_live = f.blocks.iter().map(|b| handler_set(b, &live_in)).collect();
    Liveness {
        live_in,
        live_out,
        handler_live,
    }
}

/// The handler's live-in variables except the one receiving the error.
fn handler_set(block: &Block, live_in: &VarSets) -> Option<VarSet> {
    let (h, catch) = block.handler?;
    let mut s = live_in.of(h.0 as usize).to_set();
    s.remove(catch);
    Some(s)
}

/// For each instruction of `block`, the variables live right after it.
pub fn live_after(block: &Block, live_out: VarsRef, handler: Option<&VarSet>) -> VarSets {
    let mut live = live_out.to_set();
    block.term.uses(|v| live.insert(v));
    let mut after = VarSets {
        words: live.0.len(),
        sets: vec![0; live.0.len() * block.insts.len()],
    };
    for (i, inst) in block.insts.iter().enumerate().rev() {
        after.of_mut(i).copy_from_slice(&live.0);
        if let Some(d) = inst.def() {
            live.remove(d);
        }
        inst.uses(|v| live.insert(v));
        if let Some(h) = handler {
            live.union(h.view());
        }
    }
    after
}
