//! Integer arithmetic for integral `number` values (design doc 1.3, stage 2).
//!
//! TypeScript code has only `number` (`f64`), but many values are integers
//! of bounded size: integer constants, `x & 1023`, narrowed loop counters
//! ([`crate::mir::narrow_int_loops`]) and sums, differences and products of
//! those. For such values `f64` arithmetic is exact, so the same arithmetic on
//! `i64` gives the same value (as long as it stays within ±2^53).
//!
//! This pass computes, for every `F64` variable, an interval of integers
//! that contains every value assigned to it (flow-insensitively: the join
//! over all its definitions; no `-0`). Each definition of such a variable
//! `x` gets a twin definition of an `I64` shadow `sx` computed with integer
//! instructions, and uses that want an integer (`ToInt32(x)` for `|`, `&`,
//! `>>`, …; `ToInt64(x)`), array indices (`ToIndex(x)`) and comparisons of
//! two such values read the shadow instead. A variable taking part in that
//! integer computation whose every read sees a tracked value is read from
//! its shadow everywhere (converted back where a `number` is wanted), so its
//! floating-point definitions become dead and are removed.
//!
//! An array access `a[ToIndex(x)]` that proves its index valid
//! ([`Inst::valid_index`]) also narrows the range of `x` (when already known
//! to be an integer) to valid indices, and so does a comparison with an
//! element, such as `a[ToIndex(x)] < y`, where it holds: that of `undefined`
//! never does.
//!
//! A call whose arguments for the integer parameters of the callee's
//! integer version ([`crate::mir::version_int_params`]) are known `i32`
//! integers calls that version.

use crate::{
    diagnostics::map::{HashMap, HashSet},
    mir::{
        par, BinOp, CmpOp, Const, ConvOp, FuncId, Function, Inst, IntVersion, MTy, Program, UnOp,
        Var,
    },
};

/// Largest valid array index (lengths are `i32`).
const MAX_INDEX: f64 = (i32::MAX - 1) as f64;

/// Largest magnitude of a tracked value: `f64` represents every integer up
/// to it exactly.
const LIMIT: f64 = 9_007_199_254_740_992.0; // 2^53

/// An interval of integers (bounds are integral `f64` within ±2^53).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Range {
    /// No definition seen yet.
    Bottom,
    Int(f64, f64),
    /// Not known to be an integer in range.
    Top,
}

impl Range {
    fn join(self, other: Range) -> Range {
        match (self, other) {
            (Range::Bottom, r) | (r, Range::Bottom) => r,
            (Range::Int(a, b), Range::Int(c, d)) => Range::Int(a.min(c), b.max(d)),
            _ => Range::Top,
        }
    }

    fn checked(lo: f64, hi: f64) -> Range {
        if lo >= -LIMIT && hi <= LIMIT && lo <= hi {
            Range::Int(lo, hi)
        } else {
            Range::Top
        }
    }
}

/// Rewrites integral `F64` arithmetic to `I64` in every function. Returns
/// whether anything changed.
pub fn integer_arithmetic(prog: &mut Program, versions: &HashMap<FuncId, IntVersion>) -> bool {
    par::any_mut(&mut prog.funcs, |f| function(f, versions))
}

/// The range of the value an instruction assigns, given the ranges of the
/// variables it reads (`r`).
fn transfer(inst: &Inst, r: &dyn Fn(Var) -> Range, vars: &[MTy]) -> Range {
    match *inst {
        Inst::Const {
            value: Const::F64(x),
            ..
        } => {
            if x.fract() == 0.0 && x.abs() <= LIMIT && !(x == 0.0 && x.is_sign_negative()) {
                Range::Int(x, x)
            } else {
                Range::Top
            }
        }
        Inst::Convert {
            op: ConvOp::I32ToF64,
            ..
        } => Range::Int(f64::from(i32::MIN), f64::from(i32::MAX)),
        Inst::Copy { src, .. } if vars[src.0 as usize] == MTy::F64 => r(src),
        Inst::Unary {
            op: UnOp::Neg,
            ty: MTy::F64,
            src,
            ..
        } => match r(src) {
            // `-0` is not an integer of the domain.
            Range::Int(a, b) if a > 0.0 || b < 0.0 => Range::Int(-b, -a),
            Range::Bottom => Range::Bottom,
            _ => Range::Top,
        },
        Inst::Binary {
            op,
            ty: MTy::F64,
            lhs,
            rhs,
            ..
        } => {
            let (a, b) = (r(lhs), r(rhs));
            if a == Range::Top || b == Range::Top {
                return Range::Top;
            }
            let (Range::Int(a0, a1), Range::Int(b0, b1)) = (a, b) else {
                return Range::Bottom;
            };
            match op {
                BinOp::Add => Range::checked(a0 + b0, a1 + b1),
                BinOp::Sub => Range::checked(a0 - b1, a1 - b0),
                BinOp::Mul => {
                    // `0 * -k` is `-0`.
                    let a_zero = a0 <= 0.0 && a1 >= 0.0;
                    let b_zero = b0 <= 0.0 && b1 >= 0.0;
                    if (a_zero && b0 < 0.0) || (b_zero && a0 < 0.0) {
                        return Range::Top;
                    }
                    let ps = [a0 * b0, a0 * b1, a1 * b0, a1 * b1];
                    let lo = ps.iter().copied().fold(f64::INFINITY, f64::min);
                    let hi = ps.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                    Range::checked(lo, hi)
                }
                _ => Range::Top,
            }
        }
        _ => Range::Top,
    }
}

/// Functions with more `F64` definitions than this are skipped.
const MAX_DEFS: usize = 4000;

/// The definitions of `F64` variables, for reaching definitions. Each
/// variable also has a pseudo-definition at the entry (its unknown initial
/// value, or a parameter).
struct Defs {
    /// Definition id -> variable.
    var: Vec<Var>,
    /// The instructions with definitions, in order.
    steps: Vec<Step>,
    /// By block, where its part of `steps` starts.
    starts: Vec<u32>,
    /// By block, the first id of the pseudo-definitions (as
    /// [`Step::valid`]) where the condition it ends with holds.
    valid_then: Vec<u32>,
    /// Variable -> its first definition, and definition -> the next one of
    /// its variable ([`NONE`] after the last).
    first: Vec<u32>,
    next: Vec<u32>,
    /// Number of 64-bit words of a set of definitions.
    words: usize,
    /// Ids below this are the entry pseudo-definitions.
    n_entry: usize,
}

/// No definition.
const NONE: u32 = u32::MAX;

/// What an instruction defines: definition ids, or [`NONE`].
#[derive(Clone, Copy)]
struct Step {
    /// Where the instruction is in its block.
    at: u32,
    /// That of the variable it writes.
    own: u32,
    /// Of an array access whose index is `ToIndex(x)`: a pseudo-definition of
    /// `x` after it (the same value, now known to be a valid index).
    valid: u32,
}

impl Step {
    /// The definitions, in order.
    fn defs(self) -> impl Iterator<Item = usize> {
        let defs = [self.own, self.valid].into_iter();
        defs.filter(|&d| d != NONE).map(|d| d as usize)
    }
}

/// A set of definitions, or those of each block one after another.
type Set = [u64];

fn has(s: &Set, d: usize) -> bool {
    s[d / 64] & (1 << (d % 64)) != 0
}

fn put(s: &mut Set, d: usize) {
    s[d / 64] |= 1 << (d % 64);
}

impl Defs {
    fn new(f: &Function) -> Option<Defs> {
        let is_f64 = |v: Var| f.vars[v.0 as usize] == MTy::F64;
        let mut var: Vec<Var> = (0..f.vars.len() as u32).map(Var).collect();
        var.retain(|&v| is_f64(v));
        let n_entry = var.len();
        let mut steps = Vec::new();
        let mut starts = Vec::with_capacity(f.blocks.len() + 1);
        // What holds where the condition a block ends with does: blocks with
        // variables that are valid indices then.
        let mut holds: Vec<(usize, Var)> = Vec::new();
        // `ToIndex` results of this block -> their sources.
        let mut index_of: Vec<(Var, Var)> = Vec::new();
        // Elements read in this block, which may be `undefined`, and
        // comparisons that only hold when they are not -> those sources.
        let mut read_at: Vec<(Var, Var)> = Vec::new();
        let mut read: Vec<Var> = Vec::new();
        for (bi, b) in f.blocks.iter().enumerate() {
            starts.push(steps.len() as u32);
            index_of.clear();
            read_at.clear();
            let source = |index_of: &[(Var, Var)], t: Var| {
                let of = index_of.iter().find(|(to, _)| *to == t);
                of.map(|&(_, x)| x)
            };
            for (ii, inst) in b.insts.iter().enumerate() {
                let def = inst.def();
                let mut step = Step {
                    at: ii as u32,
                    own: NONE,
                    valid: NONE,
                };
                if let Some(d) = def.filter(|&d| is_f64(d)) {
                    step.own = var.len() as u32;
                    var.push(d);
                }
                let index = inst.valid_index().map(|(_, index)| index);
                let valid = index.and_then(|t| source(&index_of, t));
                if let Some(x) = valid.filter(|&x| def != Some(x)) {
                    step.valid = var.len() as u32;
                    var.push(x);
                }
                if step.own != NONE || step.valid != NONE {
                    steps.push(step);
                }
                read.clear();
                match *inst {
                    Inst::ArrayGet { index, .. } => read.extend(source(&index_of, index)),
                    Inst::Compare {
                        op,
                        ty: MTy::F64,
                        lhs,
                        rhs,
                        ..
                    } if !matches!(op, CmpOp::Eq | CmpOp::Ne) => {
                        for v in [lhs, rhs] {
                            let of = read_at.iter().filter(|(to, _)| *to == v);
                            read.extend(of.map(|&(_, x)| x));
                        }
                    }
                    _ => {}
                }
                if let Some(d) = def {
                    index_of.retain(|&(to, x)| to != d && x != d);
                    read_at.retain(|&(to, x)| to != d && x != d);
                    read_at.extend(read.iter().filter(|&&x| x != d).map(|&x| (d, x)));
                }
                if let Inst::ToIndex { dst, src } = *inst {
                    if is_f64(src) {
                        index_of.push((dst, src));
                    }
                }
            }
            if let crate::mir::Terminator::Branch { cond, .. } = b.term {
                let of = read_at.iter().filter(|(to, _)| *to == cond);
                holds.extend(of.map(|&(_, x)| (bi, x)));
            }
        }
        starts.push(steps.len() as u32);
        let mut holds = holds.into_iter().peekable();
        let mut valid_then = Vec::with_capacity(f.blocks.len() + 1);
        for bi in 0..f.blocks.len() {
            valid_then.push(var.len() as u32);
            while let Some((_, x)) = holds.next_if(|h| h.0 == bi) {
                var.push(x);
            }
        }
        valid_then.push(var.len() as u32);
        if var.len() == n_entry || var.len() - n_entry > MAX_DEFS {
            return None;
        }
        let mut first = vec![NONE; f.vars.len()];
        let mut next = vec![NONE; var.len()];
        for (d, v) in var.iter().enumerate().rev() {
            next[d] = std::mem::replace(&mut first[v.0 as usize], d as u32);
        }
        Some(Defs {
            steps,
            starts,
            valid_then,
            first,
            next,
            words: var.len().div_ceil(64),
            n_entry,
            var,
        })
    }

    /// The instructions of block `b` with definitions, in order.
    fn steps(&self, b: usize) -> &[Step] {
        &self.steps[self.starts[b] as usize..self.starts[b + 1] as usize]
    }

    /// The pseudo-definitions where the condition block `b` ends with holds.
    fn valid_then(&self, b: usize) -> impl Iterator<Item = usize> {
        self.valid_then[b] as usize..self.valid_then[b + 1] as usize
    }

    /// The definitions of `v`, in order.
    fn of_var(&self, v: Var) -> impl Iterator<Item = usize> + '_ {
        // (Variables made since have none.)
        let of = |d: u32| (d != NONE).then_some(d as usize);
        let first = self.first.get(v.0 as usize).and_then(|&d| of(d));
        std::iter::successors(first, move |&d| of(self.next[d]))
    }

    /// After definition `d`: the other definitions of its variable no
    /// longer reach.
    fn assign(&self, s: &mut Set, d: usize) {
        for o in self.of_var(self.var[d]) {
            s[o / 64] &= !(1 << (o % 64));
        }
        put(s, d);
    }

    /// Reaching definitions at the start of each block.
    fn reaching(&self, f: &Function) -> Vec<u64> {
        let (n, words) = (f.blocks.len(), self.words);
        let mut ins = vec![0u64; n * words];
        (0..self.n_entry).for_each(|d| put(&mut ins, d));
        let mut work: Vec<usize> = (0..n).collect();
        let mut queued = vec![true; n];
        // Those at the end of the block, where its condition holds, and all
        // that reach somewhere in it.
        let mut sets = vec![0u64; 3 * words];
        let (s, more) = sets.split_at_mut(words);
        let (holds, all) = more.split_at_mut(words);
        while let Some(b) = work.pop() {
            queued[b] = false;
            s.copy_from_slice(&ins[b * words..][..words]);
            all.copy_from_slice(s);
            for d in self.steps(b).iter().flat_map(|s| s.defs()) {
                self.assign(s, d);
                put(all, d);
            }
            let mut flow = |t: usize, from: &Set| {
                let mut grew = false;
                for (w, x) in ins[t * words..][..words].iter_mut().zip(from) {
                    let y = *w | x;
                    grew |= y != *w;
                    *w = y;
                }
                if grew && !queued[t] {
                    queued[t] = true;
                    work.push(t);
                }
            };
            match f.blocks[b].term {
                crate::mir::Terminator::Jump(t) => flow(t.0 as usize, s),
                crate::mir::Terminator::Branch { then, else_, .. } => {
                    holds.copy_from_slice(s);
                    self.valid_then(b).for_each(|d| self.assign(holds, d));
                    flow(then.0 as usize, holds);
                    flow(else_.0 as usize, s);
                }
                _ => {}
            }
            // An exception may leave the block after any instruction.
            if let Some((h, _)) = f.blocks[b].handler {
                flow(h.0 as usize, all);
            }
        }
        ins
    }

    /// The join of the ranges of the definitions of `v` in `s`.
    fn range(&self, s: &Set, v: Var, ranges: &[Range]) -> Range {
        if self.first.get(v.0 as usize).is_none_or(|&d| d == NONE) {
            return Range::Top;
        }
        self.of_var(v)
            .filter(|&d| has(s, d))
            .fold(Range::Bottom, |acc, d| acc.join(ranges[d]))
    }
}

/// Whether `f` may have whole numbers and uses of them as integers.
fn has_integers(f: &Function, versions: &HashMap<FuncId, IntVersion>) -> bool {
    let (mut made, mut used) = (false, false);
    for inst in f.blocks.iter().flat_map(|b| &b.insts) {
        match inst {
            Inst::Const {
                value: Const::F64(x),
                ..
            } => made |= x.fract() == 0.0,
            Inst::Convert { op, .. } => match op {
                ConvOp::I32ToF64 => made = true,
                ConvOp::F64ToI32 | ConvOp::F64ToI64 => used = true,
                _ => {}
            },
            Inst::ToIndex { .. } | Inst::Compare { ty: MTy::F64, .. } => used = true,
            Inst::Call { func, .. } => used |= versions.contains_key(func),
            _ => {}
        }
        if made && used {
            return true;
        }
    }
    false
}

fn function(f: &mut Function, versions: &HashMap<FuncId, IntVersion>) -> bool {
    if !has_integers(f, versions) {
        return false;
    }
    let Some(defs) = Defs::new(f) else {
        return false;
    };
    let ins = defs.reaching(f);
    let ins = |b: usize| &ins[b * defs.words..][..defs.words];
    // Those that reach the instruction looked at.
    let mut s = vec![0u64; defs.words];
    let n_defs = defs.var.len();
    let mut ranges = vec![Range::Bottom; n_defs];
    // Entry pseudo-definitions (parameters, unassigned values) are unknown.
    for r in &mut ranges[..defs.n_entry] {
        *r = Range::Top;
    }
    // Fixpoint; a definition whose range keeps changing is widened to `Top`.
    // Definitions still `Bottom` afterwards (only fed by themselves) are
    // unknown, and the fixpoint runs again with that.
    let mut changes = vec![0u8; n_defs];
    for round in 0..2 {
        if round == 1 {
            for r in &mut ranges {
                if *r == Range::Bottom {
                    *r = Range::Top;
                }
            }
        }
        loop {
            let mut changed = false;
            // Joins `range` into that of definition `d`.
            let mut join = |ranges: &mut [Range], d: usize, range: Range| {
                let new = ranges[d].join(range);
                if new != ranges[d] {
                    changes[d] = changes[d].saturating_add(1);
                    ranges[d] = if changes[d] > 4 { Range::Top } else { new };
                    changed = true;
                }
            };
            // The value of `v` in `s`, now known to be a valid index.
            let valid = |s: &Set, v: Var, ranges: &[Range]| match defs.range(s, v, ranges) {
                Range::Int(a, b) if a.max(0.0) <= b.min(MAX_INDEX) => {
                    Range::Int(a.max(0.0), b.min(MAX_INDEX))
                }
                Range::Int(..) | Range::Bottom => Range::Bottom,
                Range::Top => Range::Top,
            };
            for (bi, b) in f.blocks.iter().enumerate() {
                s.copy_from_slice(ins(bi));
                for step in defs.steps(bi) {
                    for d in step.defs() {
                        if ranges[d] != Range::Top {
                            let range = if step.own == d as u32 {
                                let r = |v: Var| defs.range(&s, v, &ranges);
                                transfer(&b.insts[step.at as usize], &r, &f.vars)
                            } else {
                                valid(&s, defs.var[d], &ranges)
                            };
                            join(&mut ranges, d, range);
                        }
                        defs.assign(&mut s, d);
                    }
                }
                for d in defs.valid_then(bi) {
                    let range = valid(&s, defs.var[d], &ranges);
                    join(&mut ranges, d, range);
                }
            }
            if !changed {
                break;
            }
        }
    }

    // Rewrite, walking the blocks with the reaching definitions again.
    let range_of = |s: &Set, v: Var| defs.range(s, v, &ranges);
    let is_int = |s: &Set, v: Var| matches!(range_of(s, v), Range::Int(..));
    let mut shadow: HashMap<Var, Var> = HashMap::default();
    for (d, r) in ranges.iter().enumerate() {
        if matches!(r, Range::Int(..)) && !shadow.contains_key(&defs.var[d]) {
            let s = f.new_var(MTy::I64);
            shadow.insert(defs.var[d], s);
        }
    }
    if shadow.is_empty() {
        return false;
    }
    let in_i32 = |s: &Set, v: Var| {
        matches!(range_of(s, v),
            Range::Int(a, b) if a >= f64::from(i32::MIN) && b <= f64::from(i32::MAX))
    };
    // `inst` as an integer use reading shadows (after instructions it
    // needs, writing new `I32` variables from `alloc`), if it is one.
    let int_use =
        |s: &Set, inst: &Inst, alloc: &mut dyn FnMut() -> Var| -> Option<(Vec<Inst>, Inst)> {
            if let Inst::Call { dst, func, args } = inst {
                let v = versions.get(func)?;
                if !v.params.iter().all(|&k| in_i32(s, args[k])) {
                    return None;
                }
                let mut pre = Vec::new();
                let mut args = args.clone();
                for &k in &v.params {
                    let q = alloc();
                    pre.push(Inst::Convert {
                        dst: q,
                        op: ConvOp::I64ToI32,
                        src: shadow[&args[k]],
                    });
                    args[k] = q;
                }
                return Some((
                    pre,
                    Inst::Call {
                        dst: *dst,
                        func: v.func,
                        args,
                    },
                ));
            }
            let inst = match *inst {
                Inst::Convert {
                    dst,
                    op: ConvOp::F64ToI32,
                    src,
                } if is_int(s, src) => Some(Inst::Convert {
                    dst,
                    op: ConvOp::I64ToI32,
                    src: shadow[&src],
                }),
                Inst::Convert {
                    dst,
                    op: ConvOp::F64ToI64,
                    src,
                } if is_int(s, src) => Some(Inst::Copy {
                    dst,
                    src: shadow[&src],
                }),
                Inst::ToIndex { dst, src } if in_i32(s, src) => Some(Inst::Convert {
                    dst,
                    op: ConvOp::I64ToI32,
                    src: shadow[&src],
                }),
                Inst::Compare {
                    dst,
                    op,
                    ty: MTy::F64,
                    lhs,
                    rhs,
                } if is_int(s, lhs) && is_int(s, rhs) => Some(Inst::Compare {
                    dst,
                    op,
                    ty: MTy::I64,
                    lhs: shadow[&lhs],
                    rhs: shadow[&rhs],
                }),
                _ => None,
            };
            inst.map(|i| (Vec::new(), i))
        };

    // Variables of the integer computation (read by integer uses, or by
    // tracked definitions of such variables), and variables read somewhere
    // without a tracked value.
    let mut needed: HashSet<Var> = HashSet::default();
    let mut untracked_read: HashSet<Var> = HashSet::default();
    for (bi, b) in f.blocks.iter().enumerate() {
        s.copy_from_slice(ins(bi));
        let mut steps = defs.steps(bi).iter().peekable();
        for (ii, inst) in b.insts.iter().enumerate() {
            if int_use(&s, inst, &mut || Var(0)).is_some() {
                // (Of a call, only the integer arguments.)
                let int_args: Option<Vec<Var>> = match inst {
                    Inst::Call { func, args, .. } => {
                        Some(versions[func].params.iter().map(|&k| args[k]).collect())
                    }
                    _ => None,
                };
                inst.uses(|v| {
                    if shadow.contains_key(&v) && int_args.as_ref().is_none_or(|a| a.contains(&v)) {
                        needed.insert(v);
                    }
                });
            }
            inst.uses(|v| {
                if shadow.contains_key(&v) && !is_int(&s, v) {
                    untracked_read.insert(v);
                }
            });
            let step = steps.next_if(|s| s.at as usize == ii);
            for d in step.into_iter().flat_map(|s| s.defs()) {
                defs.assign(&mut s, d);
            }
        }
        b.term.uses(|v| {
            if shadow.contains_key(&v) && !is_int(&s, v) {
                untracked_read.insert(v);
            }
        });
    }
    loop {
        let before = needed.len();
        for (bi, b) in f.blocks.iter().enumerate() {
            for step in defs.steps(bi).iter().filter(|s| s.own != NONE) {
                let d = step.own as usize;
                if matches!(ranges[d], Range::Int(..)) && needed.contains(&defs.var[d]) {
                    b.insts[step.at as usize].uses(|v| {
                        if shadow.contains_key(&v) {
                            needed.insert(v);
                        }
                    });
                }
            }
        }
        if needed.len() == before {
            break;
        }
    }
    // Read from the shadow everywhere.
    let all_int: HashSet<Var> = needed
        .iter()
        .filter(|v| !untracked_read.contains(v))
        .copied()
        .collect();

    let mut wanted = false;
    let mut blocks = std::mem::take(&mut f.blocks);
    let vars = &mut f.vars;
    // Replaces reads of all-integer variables with conversions of their
    // shadows, returned as `(variable, number)` pairs.
    let convert = |v: &mut Var, conv: &mut Vec<(Var, Var)>, vars: &mut Vec<MTy>| {
        if !all_int.contains(v) {
            return;
        }
        let xf = match conv.iter().find(|(x, _)| x == v) {
            Some(&(_, xf)) => xf,
            None => {
                let xf = Var(vars.len() as u32);
                vars.push(MTy::F64);
                conv.push((*v, xf));
                xf
            }
        };
        *v = xf;
    };
    let conversions = |conv: Vec<(Var, Var)>| {
        conv.into_iter().map(|(x, xf)| Inst::Convert {
            dst: xf,
            op: ConvOp::I64ToF64,
            src: shadow[&x],
        })
    };
    for (bi, b) in blocks.iter_mut().enumerate() {
        s.copy_from_slice(ins(bi));
        let mut steps = defs.steps(bi).iter().peekable();
        let old = std::mem::take(&mut b.insts);
        let old_locs = std::mem::take(&mut b.locs);
        let keep_locs = !old_locs.is_empty();
        let mut insts = Vec::with_capacity(old.len());
        let mut locs = Vec::with_capacity(old_locs.len());
        for (ii, inst) in old.into_iter().enumerate() {
            let loc = old_locs
                .get(ii)
                .copied()
                .unwrap_or(crate::mir::SourceLoc::NONE);
            let step = steps.next_if(|s| s.at as usize == ii);
            let own = step.filter(|s| s.own != NONE).map(|s| s.own as usize);
            let twin = own
                .filter(|&d| matches!(ranges[d], Range::Int(..)))
                .map(|d| twin_of(&inst, shadow[&defs.var[d]], &shadow));
            let mut inst = match int_use(&s, &inst, &mut || {
                vars.push(MTy::I32);
                Var(vars.len() as u32 - 1)
            }) {
                Some((pre, i)) => {
                    wanted = true;
                    for p in pre {
                        insts.push(p);
                        if keep_locs {
                            locs.push(loc);
                        }
                    }
                    i
                }
                None => inst,
            };
            let mut conv = Vec::new();
            inst.uses_mut(|v| convert(v, &mut conv, vars));
            for c in conversions(conv) {
                insts.push(c);
                if keep_locs {
                    locs.push(loc);
                }
            }
            insts.push(inst);
            if keep_locs {
                locs.push(loc);
            }
            if let Some(t) = twin {
                insts.push(t);
                if keep_locs {
                    locs.push(loc);
                }
            }
            for d in step.into_iter().flat_map(|s| s.defs()) {
                defs.assign(&mut s, d);
            }
        }
        let mut conv = Vec::new();
        b.term.uses_mut(|v| convert(v, &mut conv, vars));
        for c in conversions(conv) {
            insts.push(c);
            if keep_locs {
                locs.push(b.term_loc);
            }
        }
        b.insts = insts;
        b.locs = locs;
    }
    f.blocks = blocks;
    // Without an integer use the twins are all dead.
    remove_dead(f);
    wanted
}

/// The `I64` twin of `inst` (a definition of a tracked variable) writing
/// shadow `s`.
fn twin_of(inst: &Inst, s: Var, shadow: &HashMap<Var, Var>) -> Inst {
    match *inst {
        Inst::Const {
            value: Const::F64(x),
            ..
        } => Inst::Const {
            dst: s,
            value: Const::I64(x as i64),
        },
        Inst::Convert {
            op: ConvOp::I32ToF64,
            src,
            ..
        } => Inst::Convert {
            dst: s,
            op: ConvOp::I32ToI64,
            src,
        },
        Inst::Copy { src, .. } => Inst::Copy {
            dst: s,
            src: shadow[&src],
        },
        Inst::Unary { op, src, .. } => Inst::Unary {
            dst: s,
            op,
            ty: MTy::I64,
            src: shadow[&src],
        },
        Inst::Binary { op, lhs, rhs, .. } => Inst::Binary {
            dst: s,
            op,
            ty: MTy::I64,
            lhs: shadow[&lhs],
            rhs: shadow[&rhs],
        },
        _ => unreachable!("not a tracked definition: {inst:?}"),
    }
}

/// Whether `inst` has no effect besides writing its destination.
fn is_pure(inst: &Inst) -> bool {
    match inst {
        Inst::Const { .. } | Inst::Copy { .. } => true,
        Inst::Unary { ty, .. } => matches!(ty, MTy::F64 | MTy::I32 | MTy::I64),
        Inst::Convert { op, .. } => matches!(
            op,
            ConvOp::I32ToI64
                | ConvOp::I32ToF64
                | ConvOp::I64ToI32
                | ConvOp::I64ToF64
                | ConvOp::F64ToI32
                | ConvOp::F64ToI64
        ),
        Inst::Binary { op, ty, .. } => match ty {
            MTy::F64 => true,
            MTy::I32 | MTy::I64 => !matches!(op, BinOp::Div | BinOp::Rem | BinOp::Pow),
            _ => false,
        },
        _ => false,
    }
}

/// Removes pure definitions of variables nothing reads.
fn remove_dead(f: &mut Function) {
    loop {
        let mut uses = crate::mir::cfg::use_counts(f);
        for b in &f.blocks {
            if let Some((_, c)) = b.handler {
                uses[c.0 as usize] += 1;
            }
        }
        for &p in &f.params {
            uses[p.0 as usize] += 1;
        }
        let mut removed = false;
        for b in &mut f.blocks {
            removed |= b.retain(|_, inst| match inst.def() {
                Some(d) if is_pure(inst) => uses[d.0 as usize] > 0,
                _ => true,
            });
        }
        if !removed {
            break;
        }
    }
}
