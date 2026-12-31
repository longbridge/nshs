//! Going on with another program: one compiled again of the modules of the
//! running one and others (`crate::driver::Linking`), which takes over its heap
//! and variables.
//!
//! The two number their functions, classes and types differently; their keys
//! (`crate::mir::ClassLayout::key`) tell which are the same. The code of the
//! old program is gone afterwards: the closures made by it are closures of
//! the same functions of the new one, which knows all code that made or
//! will use a value, as every program does.

use std::{collections::HashMap, sync::Arc};

use crate::{
    bytecode::Program,
    interp::{
        machine::{link, own_lists, Types},
        Machine,
    },
    runtime::{native::NativeCode, EXT_BIT},
};

/// What the types from the heap's first one of the program are, for each
/// what it is in the new program.
struct TypeMap {
    first_class: u32,
    classes: Vec<Option<u32>>,
    first_closure: u32,
    /// By closure type: its function, and that function in the new one.
    closures: Vec<(u32, Option<u32>)>,
    first_array: u32,
    arrays: Vec<Option<u32>>,
}

enum Is {
    Class(u32),
    Closure(u32),
    Array(u32),
}

impl TypeMap {
    /// What objects of type `t` are in the new program.
    fn of(&self, t: u32) -> Option<Is> {
        let at = |first: u32, n: usize| {
            let i = t.checked_sub(first)? as usize;
            (i < n).then_some(i)
        };
        if let Some(i) = at(self.first_class, self.classes.len()) {
            return self.classes[i].map(Is::Class);
        }
        if let Some(i) = at(self.first_closure, self.closures.len()) {
            return self.closures[i].1.map(Is::Closure);
        }
        let i = at(self.first_array, self.arrays.len())?;
        self.arrays[i].map(Is::Array)
    }
}

/// By key, the number of each part of a program.
fn by_key(keys: impl Iterator<Item = u64>) -> HashMap<u64, u32> {
    let mut map = HashMap::new();
    for (i, key) in keys.enumerate().filter(|(_, k)| *k != 0) {
        // (Copies the optimizer made of a function come after it.)
        map.entry(key).or_insert(i as u32);
    }
    map
}

/// Whether objects of class `a` of one program are laid out as those of
/// class `b` of the other.
fn same_layout(a: (&Program, u32), b: (&Program, u32)) -> bool {
    fn refs((p, c): (&Program, u32)) -> &[u32] {
        &p.layouts[p.type_layouts[c as usize] as usize]
    }
    let size = |(p, c): (&Program, u32)| p.new_object(c).size();
    if refs(a) != refs(b) || size(a) != size(b) {
        return false;
    }
    let (a, b) = (
        a.0.classes.unpack(a.1 as usize),
        b.0.classes.unpack(b.1 as usize),
    );
    a.kind == b.kind
        && a.fields.len() == b.fields.len()
        && (a.fields.iter().zip(&b.fields)).all(|(f, g)| (&f.0, f.1, f.2) == (&g.0, g.1, g.2))
}

/// Whether function `a` of one program makes closures as `b` of the other
/// does.
fn same_closure(a: (&Program, u32), b: (&Program, u32)) -> bool {
    let ret = |(p, f): (&Program, u32)| p.funcs.unpack(f as usize).ret;
    let same_ret = ret(a) == ret(b);
    let (a, b) = (
        a.0.infos.unpack(a.1 as usize),
        b.0.infos.unpack(b.1 as usize),
    );
    same_ret && a.captures == b.captures && a.param_tys == b.param_tys
}

impl TypeMap {
    fn new(machine: &Machine, new: &Program) -> Self {
        let old = &machine.vm.prog;
        let classes = by_key(new.classes.unpack_all().map(|c| c.key));
        let funcs: HashMap<u64, u32> = {
            // (Copies the optimizer made of a function come after it.)
            let all = new.closures.iter().rev().map(closure_key);
            all.filter(|(_, key)| *key != 0)
                .map(|(f, key)| (key, f))
                .collect()
        };
        let arrays = by_key(new.array_keys.iter().copied());
        Self {
            first_class: machine.vm.first_class,
            classes: (old.classes.unpack_all())
                .map(|c| classes.get(&c.key).copied())
                .collect(),
            first_closure: machine.vm.closure_range.0,
            closures: (old.closures.iter().map(closure_key))
                .map(|(f, key)| (f, funcs.get(&key).copied()))
                .collect(),
            first_array: machine.ctx.array_types,
            arrays: (0..old.array_types.len())
                .map(|i| arrays.get(old.array_keys.get(i)?).copied())
                .collect(),
        }
    }

    /// Whether objects of type `t` of program `old` can be objects of what
    /// it is in program `new`.
    fn takes_over(&self, t: u32, old: &Program, new: &Program) -> bool {
        match self.of(t) {
            Some(Is::Class(c)) => same_layout((old, t - self.first_class), (new, c)),
            Some(Is::Closure(f)) => {
                let (was, _) = self.closures[(t - self.first_closure) as usize];
                same_closure((old, was), (new, f))
            }
            Some(Is::Array(_)) => true,
            None => false,
        }
    }
}

/// The function and the key (`crate::hir::ClosureInfo::key`) of an entry of
/// [`Program::closures`].
fn closure_key(entry: &[u32]) -> (u32, u64) {
    let key = u64::from(entry[2]) | u64::from(entry[3]) << 32;
    (entry[0], key)
}

impl Machine {
    /// Has the modules named `names` run in the next [`Machine::run_init`]
    /// if `run`, and not otherwise.
    pub fn set_to_run(&mut self, names: &[String], run: bool) {
        let prog = self.vm.prog.clone();
        for m in prog.modules.iter().filter(|m| names.contains(&m.name)) {
            for &ran in &m.runs {
                self.globals[ran as usize] = u64::from(!run);
            }
        }
    }

    /// Goes on with `prog`, which has the modules of the running program and
    /// others, and their values. No code may be running. The new modules
    /// have not run then: [`Machine::run_init`] runs them (only them).
    ///
    /// Fails, with why and with the machine as it was, when the heap has a
    /// value of something that `prog` does not have, or has in another form:
    /// the program must be started afresh then.
    pub fn replace(
        &mut self,
        prog: impl Into<Arc<Program>>,
        native: Option<NativeCode>,
    ) -> Result<(), String> {
        let prog: Arc<Program> = prog.into();
        let old = self.vm.prog.clone();
        if old.global_keys.is_empty() || prog.global_keys.is_empty() {
            return Err("the programs were not compiled for one to go on from the other".into());
        }
        if old.hosts != prog.hosts {
            return Err("the programs have different host functions".into());
        }
        self.collect_gc();
        let map = TypeMap::new(self, &prog);
        for used in self.heap.dump_by_type() {
            let t = used.type_id.0;
            if t >= self.first_type && !map.takes_over(t, &old, &prog) {
                return Err(format!(
                    "values of {} cannot be taken over",
                    self.type_name(used.type_id)
                ));
            }
        }
        let globals = by_key(old.global_keys.iter().copied());
        let mut values = vec![0; prog.globals.len()];
        for (g, key) in prog.global_keys.iter().enumerate() {
            let Some(&from) = globals.get(key) else {
                continue;
            };
            if old.globals[from as usize] != prog.globals[g] {
                return Err("a variable has another type".into());
            }
            values[g] = self.globals[from as usize];
        }

        let own = own_lists(&prog);
        let old_own = std::mem::replace(&mut self.heap.own_lists, own);
        let types = self.heap.retype(
            self.first_type,
            |heap| Types::register(heap, &prog),
            |heap, types, t, aux| match map.of(t).expect("a type found above") {
                Is::Class(c) => {
                    let list = match aux & !EXT_BIT {
                        0 => 0,
                        n => heap.own_lists.number(old_own.list(n)),
                    };
                    (types.first_class + c, aux & EXT_BIT | list)
                }
                Is::Closure(f) => (types.closures[f as usize], f),
                Is::Array(i) => (heap.array_type_id(i), aux),
            },
        );
        let to = |i| *map.arrays.get(i as usize)?;
        self.heap.mixed_arrays.renumber(to);
        let hosts = std::mem::take(&mut self.vm.hosts);
        let (pins, stress) = (self.vm.pins.clone(), self.vm.gc_stress);
        let linked = link(&mut self.heap, prog, hosts, pins, types, native, stress);
        let fuel = self.ctx.fuel;
        self.vm = linked.vm;
        self.ctx = linked.ctx;
        self.ctx.fuel = fuel;
        self.globals = values;
        Ok(())
    }
}
