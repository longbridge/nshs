//! What type tests say of variables in the blocks they lead to.

use super::{solve::straight, Set, Sets};
use crate::mir::{Function, Inst, Program, Terminator, TypeOfTag, TypeTest, Var};

/// The value `inst` tests and the test, if it is a type test: itself, or by
/// calling one of `tests`.
pub(super) fn type_test(inst: &Inst, tests: &[Option<TypeTest>]) -> Option<(Var, TypeTest)> {
    match *inst {
        Inst::TypeTest { src, test, .. } => Some((src, test)),
        Inst::InstanceOf { object, class, .. } => Some((object, TypeTest::Class(class))),
        Inst::Call { func, ref args, .. } => match args[..] {
            [v] => Some((v, (*tests.get(func.0 as usize)?)?)),
            _ => None,
        },
        _ => None,
    }
}

/// See [`Flow::tests`].
pub(super) fn tests(prog: &Program) -> Vec<Option<TypeTest>> {
    (prog.funcs.iter())
        .map(|f| {
            let block = straight(f)?;
            let [test] = &block.insts[..] else {
                return None;
            };
            let (v, is) = type_test(test, &[])?;
            (f.params == [v] && block.term == Terminator::Return(test.def())).then_some(is)
        })
        .collect()
}

/// A type test told that a variable passes it, or fails it.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Narrow {
    var: Var,
    test: TypeTest,
    passes: bool,
}

/// What type tests say of the variables of a function.
#[derive(Default)]
pub(super) struct Narrowings {
    /// By block, what is known there of the variables it uses and of those
    /// tested to get there; empty when nothing is known anywhere.
    blocks: Vec<InBlock>,
    links: Vec<Link>,
}

#[derive(Default)]
struct InBlock {
    /// Each variable with the last thing known of it (one of
    /// [`Narrowings::links`]).
    says: Vec<(Var, u32)>,
    /// How many of them the way into this block told of, the first ones.
    told: usize,
}

/// One thing known of a variable, and what else is.
struct Link {
    test: TypeTest,
    passes: bool,
    above: Option<u32>,
    /// Whether all of it leaves neither `null` nor `undefined`.
    no_null: bool,
    no_undefined: bool,
}

/// By link of the function at hand, the last set narrowed by it and all
/// above it, and what was left of it.
#[derive(Default)]
pub(super) struct Narrowed(Vec<Option<(Set, Set)>>);

/// What was in the variables narrowed for a block, see
/// [`Flow::leave_block`](super::Flow::leave_block).
pub(super) type Whole = Vec<(Var, Set)>;

impl Link {
    fn new(n: Narrow, above: Option<(u32, &Link)>) -> Self {
        let (null, undefined) = match n.test {
            TypeTest::Null => (!n.passes, n.passes),
            TypeTest::Undefined => (n.passes, !n.passes),
            TypeTest::Nullish => (!n.passes, !n.passes),
            // (`typeof null` is "object".)
            TypeTest::TypeOf(TypeOfTag::Object) => (!n.passes, n.passes),
            _ => (n.passes, n.passes),
        };
        Self {
            test: n.test,
            passes: n.passes,
            above: above.map(|(i, _)| i),
            no_null: null || above.is_some_and(|(_, l)| l.no_null),
            no_undefined: undefined || above.is_some_and(|(_, l)| l.no_undefined),
        }
    }
}

impl super::Flow<'_> {
    /// Leaves in `vars` what can be there in block `b`, where `known` is
    /// known; what was there, for [`Self::leave_block`] after it. `None`
    /// when the block cannot run: no value at all is left for a variable,
    /// neither an object nor `null` or `undefined`.
    pub(super) fn enter_block(
        &mut self,
        vars: &mut [Set],
        known: &Narrowings,
        b: usize,
        narrowed: &mut Narrowed,
    ) -> Option<Whole> {
        let mut whole = Vec::new();
        let Some(block) = known.blocks.get(b) else {
            return Some(whole);
        };
        narrowed.0.resize(known.links.len(), None);
        for (i, &(v, link)) in block.says.iter().enumerate() {
            let s = vars[v.0 as usize];
            let left = self.left(s, known, link, narrowed);
            let l = &known.links[link as usize];
            if i < block.told && left == Sets::EMPTY && l.no_null && l.no_undefined {
                self.leave_block(vars, whole);
                return None;
            }
            if left != s {
                whole.push((v, s));
                vars[v.0 as usize] = left;
            }
        }
        Some(whole)
    }

    /// Undoes [`Self::enter_block`].
    pub(super) fn leave_block(&self, vars: &mut [Set], whole: Whole) {
        for (v, s) in whole {
            vars[v.0 as usize] = s;
        }
    }

    /// What `link` and all above it leave of `s`.
    fn left(&mut self, s: Set, known: &Narrowings, link: u32, narrowed: &mut Narrowed) -> Set {
        if s == Sets::EMPTY {
            return s;
        }
        let mut todo = Vec::new();
        let mut at = Some(link);
        let mut left = s;
        while let Some(link) = at {
            match narrowed.0[link as usize] {
                Some((of, to)) if of == s => {
                    left = to;
                    break;
                }
                _ => todo.push(link),
            }
            at = known.links[link as usize].above;
        }
        for link in todo.into_iter().rev() {
            let l = &known.links[link as usize];
            left = self.passing(left, l.test, l.passes);
            narrowed.0[link as usize] = Some((s, left));
        }
        left
    }
}

/// What type tests say in each block of `f`: those of the branches that
/// lead there, and only there, of variables assigned once.
pub(super) fn narrowings(f: &Function, tests: &[Option<TypeTest>]) -> Narrowings {
    let mut out = Narrowings::default();
    if !(f.blocks.iter().flat_map(|b| &b.insts)).any(|i| type_test(i, tests).is_some()) {
        return out;
    }
    let mut defs = vec![0u32; f.vars.len()];
    let mut def_block: Vec<Option<usize>> = vec![None; f.vars.len()];
    f.params.iter().for_each(|p| defs[p.0 as usize] += 1);
    // By block, the only one that leads to it (`None`: several, or an
    // exception).
    let mut from: Vec<(u32, Option<usize>)> = vec![(0, None); f.blocks.len()];
    from[0].0 = 2;
    for (i, b) in f.blocks.iter().enumerate() {
        for d in b.insts.iter().filter_map(Inst::def) {
            defs[d.0 as usize] += 1;
            def_block[d.0 as usize] = Some(i);
        }
        if let Some((h, caught)) = b.handler {
            defs[caught.0 as usize] += 2;
            from[h.0 as usize].0 += 2;
        }
        let mut leads = |to: crate::mir::BlockId| {
            let e = &mut from[to.0 as usize];
            *e = (e.0 + 1, Some(i));
        };
        match b.term {
            Terminator::Jump(to) => leads(to),
            Terminator::Branch { then, else_, .. } => {
                leads(then);
                leads(else_);
            }
            _ => {}
        }
    }
    let once = |v: Var| defs[v.0 as usize] == 1;
    // What the branch at the end of block `b` says when it is taken.
    let edge = |b: usize, to: usize, out: &mut Vec<Narrow>| {
        let block = &f.blocks[b];
        let Terminator::Branch { cond, then, else_ } = block.term else {
            return;
        };
        if then == else_ || !once(cond) {
            return;
        }
        let Some(mut at) = (block.insts.iter()).position(|i| i.def() == Some(cond)) else {
            return;
        };
        let Some((mut var, test)) = type_test(&block.insts[at], tests) else {
            return;
        };
        let passes = then.0 as usize == to;
        // (And of what it is a copy of, made in the same block.)
        loop {
            let assigned = |v: Var| block.insts[at..].iter().any(|i| i.def() == Some(v));
            if !once(var) || !f.vars[var.0 as usize].is_ref() || assigned(var) {
                return;
            }
            out.push(Narrow { var, test, passes });
            match (block.insts[..at].iter()).position(|i| i.def() == Some(var)) {
                Some(p) => match block.insts[p] {
                    Inst::Copy { src, .. } => (var, at) = (src, p),
                    _ => return,
                },
                None => return,
            }
        }
    };
    // (Up the blocks every way to a block goes through. What an edge says of
    // a variable holds after it when the variable was assigned before the
    // edge: another assignment only comes with another way through it.)
    let up = crate::mir::cfg::idoms(f);
    let before = |d: usize, b: usize| {
        let mut at = Some(b);
        while at.is_some_and(|at| at != d) {
            at = at.and_then(|at| up[at]);
        }
        at.is_some()
    };
    out.blocks.resize_with(f.blocks.len(), InBlock::default);
    let mut below: Vec<Vec<usize>> = vec![Vec::new(); f.blocks.len()];
    let mut todo = Vec::new();
    for (i, up) in up.iter().enumerate() {
        match up {
            Some(up) => below[*up].push(i),
            None => todo.push(Visit::Enter(i)),
        }
    }
    // By variable, the last thing known of it where the walk is.
    let mut last: Vec<Option<u32>> = vec![None; f.vars.len()];
    let mut listed: Vec<Option<usize>> = vec![None; f.vars.len()];
    while let Some(visit) = todo.pop() {
        let at = match visit {
            Visit::Enter(at) => at,
            Visit::Leave(was) => {
                for (v, link) in was.into_iter().rev() {
                    last[v.0 as usize] = link;
                }
                continue;
            }
        };
        let mut told = Vec::new();
        if let (Some(_), (1, Some(b))) = (up[at], from[at]) {
            edge(b, at, &mut told);
            told.retain(|n| def_block[n.var.0 as usize].is_none_or(|d| before(d, b)));
        }
        let block = &mut out.blocks[at];
        let mut was = Vec::new();
        for n in told {
            let above = last[n.var.0 as usize];
            let link = Link::new(n, above.map(|i| (i, &out.links[i as usize])));
            was.push((n.var, above));
            last[n.var.0 as usize] = Some(out.links.len() as u32);
            out.links.push(link);
            listed[n.var.0 as usize] = Some(at);
        }
        // (Each once: the copies of a value are variables of their own.)
        let of = |&(v, _): &(Var, _)| (v, last[v.0 as usize].expect("told"));
        block.says.extend(was.iter().map(of));
        block.told = block.says.len();
        let mut used = |v: Var| {
            if let Some(link) = last[v.0 as usize] {
                if listed[v.0 as usize].replace(at) != Some(at) {
                    block.says.push((v, link));
                }
            }
        };
        let b = &f.blocks[at];
        b.insts.iter().for_each(|i| i.uses(&mut used));
        b.term.uses(&mut used);
        if !was.is_empty() {
            todo.push(Visit::Leave(was));
        }
        todo.extend(below[at].iter().map(|&b| Visit::Enter(b)));
    }
    out
}

/// A step of a walk down the blocks each other goes through.
enum Visit {
    Enter(usize),
    /// Back above a block: what was known of the variables told of there.
    Leave(Vec<(Var, Option<u32>)>),
}
