//! Calls of functions that do one thing or another by the class of their
//! first argument, as those that use an object of one instance of a generic
//! class as another's do (`types::views`): where the classes it can be are
//! known, only what is done for them.

use super::{Flow, Set};
use crate::{
    diagnostics::{
        map::HashMap,
        names::{own_part, MemberName},
    },
    mir::{
        par, Block, FuncId, Function, Inst, NullKey, NullOp, Program, StrId, Terminator, TypeTest,
        Var,
    },
};

/// The functions made of the cases of others.
#[derive(Default)]
pub(super) struct Cases {
    made: Vec<Case>,
    ids: HashMap<Case, u32>,
}

/// What function `func` does in block `block`, for an object of the classes
/// looked for.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Case {
    func: u32,
    block: u32,
}

/// The most instructions of a case.
const MAX_INSTS: usize = 12;

impl Flow<'_> {
    /// The function to call instead of `func`, whose first argument is one
    /// of `of`, or `null`.
    pub(super) fn case(&mut self, func: FuncId, of: Set) -> Option<FuncId> {
        let prog = self.prog;
        let f = &prog.funcs[func.0 as usize];
        let case = Case {
            func: func.0,
            block: self.case_block(f, of)?,
        };
        let cases = &mut self.cases;
        let next = (prog.funcs.len() + cases.made.len()) as u32;
        let id = *cases.ids.entry(case).or_insert(next);
        if id == next {
            cases.made.push(case);
        }
        Some(FuncId(id))
    }

    /// The block that `f` ends in after nothing but class tests of its first
    /// parameter, when that is one of `of`.
    fn case_block(&self, f: &Function, of: Set) -> Option<u32> {
        let object = *f.params.first()?;
        if f.captures.is_some() || self.sets.get(of).is_empty() {
            return None;
        }
        let mut b = 0;
        let mut tests = Vec::new();
        // (Of a loop, no more than there are blocks.)
        for _ in 0..f.blocks.len() {
            let block = &f.blocks[b as usize];
            let (tested, test) = match (&block.insts[..], &block.term) {
                (
                    &[Inst::TypeTest {
                        dst,
                        src,
                        test: test @ TypeTest::Class(_),
                    }],
                    Terminator::Branch { cond, then, else_ },
                ) if src == object && *cond == dst => ((*then, *else_), test),
                ([], Terminator::Jump(to)) => {
                    b = to.0;
                    continue;
                }
                _ => {
                    let ends = matches!(block.term, Terminator::Return(_) | Terminator::Throw(_));
                    let small = block.insts.len() <= MAX_INSTS && block.handler.is_none();
                    let mut alone = true;
                    let mut uses = |v| alone &= !tests.contains(&v);
                    block.insts.iter().for_each(|i| i.uses(&mut uses));
                    block.term.uses(&mut uses);
                    return (!tests.is_empty() && ends && small && alone).then_some(b);
                }
            };
            tests.extend(block.insts[0].def());
            let is = self.same(of, |o| self.types.passes(o, test))?;
            b = if is { tested.0 } else { tested.1 }.0;
        }
        None
    }
}

impl Cases {
    /// Adds them to `prog`, once what the analysis settles is done in the
    /// functions they are of.
    pub(super) fn add(self, prog: &mut Program) {
        if self.made.is_empty() {
            return;
        }
        let first = prog.funcs.len();
        let mut passed_on = Vec::new();
        let mut strings: HashMap<String, u32> = (prog.strings.iter().cloned()).zip(0..).collect();
        for case in self.made {
            let of = &prog.funcs[case.func as usize];
            let mut block = of.blocks[case.block as usize].clone();
            // (`null` passes none of the tests: what is left for it throws.)
            let object = of.params[0];
            let (op, name) = member_used(prog, &block, object);
            let key = name.map_or(NullKey::None, |name| {
                let id = *strings.entry(name.to_string()).or_insert_with_key(|name| {
                    prog.strings.push(name.clone());
                    prog.strings.len() as u32 - 1
                });
                NullKey::Name(StrId(id))
            });
            let check = Inst::CheckNonNull {
                src: object,
                op,
                key,
            };
            passed_on.push(passes_on(of, &block).map(|func| (check.clone(), func)));
            block.insts.insert(0, check);
            if !block.locs.is_empty() {
                block.locs.insert(0, of.source);
            }
            let f = Function {
                blocks: vec![block],
                ..of.clone()
            };
            prog.funcs.push(f);
        }
        // (Those that call another as they are called need not be there.)
        let passed_on = &passed_on;
        par::map_mut(&mut prog.funcs, |_, f| {
            for block in &mut f.blocks {
                let mut k = 0;
                while k < block.insts.len() {
                    if let Inst::Call { func, args, .. } = &mut block.insts[k] {
                        let case = (func.0 as usize).checked_sub(first);
                        if let Some((check, to)) = case.and_then(|i| passed_on[i].as_ref()) {
                            let object = args[0];
                            *func = *to;
                            let check = crate::mir::inline::rename(check, |_| object);
                            block.insts.insert(k, check);
                            if let Some(&loc) = block.locs.get(k) {
                                block.locs.insert(k, loc);
                            }
                            k += 1;
                        }
                    }
                    k += 1;
                }
            }
        });
    }
}

/// The function that `block`, all that is done of `f`, calls with the
/// arguments of `f`, to return what it does.
fn passes_on(f: &Function, block: &Block) -> Option<FuncId> {
    match (&block.insts[..], &block.term) {
        ([Inst::Call { dst, func, args }], Terminator::Return(ret))
            if *args == f.params && dst == ret =>
        {
            Some(*func)
        }
        _ => None,
    }
}

/// What `block` does first to `object`, and the name of the member.
fn member_used(prog: &Program, block: &Block, object: Var) -> (NullOp, Option<String>) {
    let field = |class: u32, offset: u32| {
        let class = prog.classes.get(class as usize)?;
        let i = class.fields.iter().position(|f| f.0 == offset)?;
        class.field_names.get(i).cloned()
    };
    let method = |func: FuncId| {
        let name = own_part(&prog.funcs[func.0 as usize].name);
        Some(name.accessor_of().unwrap_or(name).to_string())
    };
    let uses = |i: &&Inst| {
        let mut used = false;
        i.uses(|v| used |= v == object);
        used
    };
    let name = match block.insts.iter().find(uses) {
        Some(&Inst::FieldSet { class, offset, .. }) => {
            return (NullOp::Write, field(class, offset));
        }
        Some(&Inst::FieldGet { class, offset, .. }) => field(class, offset),
        Some(&Inst::Call { func, .. }) => method(func),
        Some(
            &(Inst::DynGet { name, .. }
            | Inst::DynCall {
                name: Some(name), ..
            }),
        ) => Some(prog.strings[name.0 as usize].clone()),
        _ => None,
    };
    (NullOp::Read, name)
}
