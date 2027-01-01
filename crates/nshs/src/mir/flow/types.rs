//! What type tests and casts do with values, by what made them.

use super::Origin;
use crate::{
    diagnostics::map::{HashMap, HashSet},
    mir::{called_alike, CastTarget, PrimKind, Program, TypeOfTag, TypeTest},
};

/// The type tests origins pass.
pub(super) struct Types<'p> {
    prog: &'p Program,
    /// By class, those whose objects are instances of it.
    pub(super) instances: Vec<Vec<u32>>,
    /// By class, those its objects are instances of.
    pub(super) instance_of: Vec<Vec<u32>>,
    /// The classes and interfaces that have an itable.
    itables: HashSet<(u32, u32)>,
}

impl<'p> Types<'p> {
    pub(super) fn new(prog: &'p Program) -> Self {
        let instances = crate::mir::instances(&prog.classes);
        let mut instance_of = vec![Vec::new(); instances.len()];
        for (of, list) in instances.iter().enumerate() {
            for &k in list {
                instance_of[k as usize].push(of as u32);
            }
        }
        Self {
            prog,
            instances,
            instance_of,
            itables: (prog.itables.iter().map(|t| (t.class, t.iface))).collect(),
        }
    }

    /// Whether class `k` is one of the program's or an object literal's.
    pub(super) fn plain(&self, k: u32) -> bool {
        self.prog.classes[k as usize].kind.is_plain()
    }

    /// What `typeof` gives for values of origin `o`, among these tags.
    pub(super) fn type_of(&self, o: Origin) -> Option<Option<TypeOfTag>> {
        Some(match o {
            Origin::Any(_) | Origin::Box(_) => return None,
            Origin::Str | Origin::Num | Origin::Int | Origin::Bool => None,
            Origin::Array(_) => Some(TypeOfTag::Object),
            Origin::Func(_) => Some(TypeOfTag::Function),
            Origin::Class(k) => Some(self.prog.classes[k as usize].type_of()),
        })
    }

    /// Whether values of origin `o` pass `test`, when all do or none.
    pub(super) fn passes(&self, o: Origin, test: TypeTest) -> Option<bool> {
        let leaf = matches!(o, Origin::Str | Origin::Num | Origin::Int | Origin::Bool);
        if let TypeTest::TypeOf(t) = test {
            return self.type_of(o).map(|of| of == Some(t));
        }
        match o {
            Origin::Any(_) | Origin::Box(_) => return None,
            Origin::Class(k) if !self.plain(k) && !matches!(test, TypeTest::Class(_)) => {
                return None;
            }
            _ => {}
        }
        Some(match test {
            TypeTest::Str => o == Origin::Str,
            TypeTest::Number => matches!(o, Origin::Num | Origin::Int),
            TypeTest::Prim(p) if boxed(p) == Origin::Int && o == Origin::Int => return None,
            TypeTest::Prim(p) => o == boxed(p),
            TypeTest::Array => matches!(o, Origin::Array(_)),
            TypeTest::RefArray | TypeTest::RefElems | TypeTest::PrimArray(_)
                if matches!(o, Origin::Array(_)) =>
            {
                return None
            }
            TypeTest::RefArray | TypeTest::RefElems | TypeTest::PrimArray(_) => false,
            // (Dictionaries are of any origin.)
            TypeTest::Dict | TypeTest::DictOf { .. } => false,
            TypeTest::Function => matches!(o, Origin::Func(_)),
            TypeTest::Class(of) => match o {
                Origin::Class(k) => self.instances.get(of as usize)?.binary_search(&k).is_ok(),
                Origin::Array(_) => return None,
                _ => false,
            },
            TypeTest::FnType(t) => match o {
                Origin::Func(f) => self.prog.funcs[f as usize].dyn_sig.types.contains(&t),
                _ => false,
            },
            TypeTest::Object => !leaf && !matches!(o, Origin::Array(_) | Origin::Func(_)),
            // (`null` and `undefined` are in no set, and `typeof null` is
            // "object".)
            TypeTest::Null | TypeTest::Undefined | TypeTest::Nullish => return None,
            TypeTest::Iface(i) => match o {
                Origin::Class(k) => self.itables.contains(&(k, i)),
                Origin::Str | Origin::Array(_) => return None,
                _ => false,
            },
            TypeTest::TypeOf(_) => return None,
        })
    }

    /// Whether a cast to `to` gives every value of origin `o` (none is
    /// `null` or `undefined`) as it is.
    pub(super) fn keeps(&self, o: Origin, to: &CastTarget) -> bool {
        if self.cast(o, to) != (true, false) {
            // (An array of references as `any[]`.)
            let array = |t: u32| &self.prog.array_types[t as usize];
            return match (o, to) {
                (Origin::Array(t), CastTarget::Array { elem: None, .. }) => array(t).elem.is_ref(),
                (Origin::Array(t), CastTarget::Array { elem: Some(to), .. }) => {
                    match array(t).elem.prim() {
                        Some(p) => **to == CastTarget::Prim(p),
                        // (What the type of its elements says they are.)
                        None => (array(t).check)
                            .and_then(|i| self.prog.casts.get(i as usize))
                            .is_some_and(|of| of == &**to || fits(of, to)),
                    }
                }
                _ => false,
            };
        }
        match to {
            CastTarget::Rec(i) => self.keeps(o, &self.prog.casts[*i as usize]),
            CastTarget::OrNullish { inner, .. } => self.keeps(o, inner),
            // (The first that takes it.)
            CastTarget::Union(ts) => (ts.iter())
                .find(|t| self.cast(o, t) != (false, false))
                .is_some_and(|t| self.keeps(o, t)),
            CastTarget::Str | CastTarget::Value | CastTarget::Func { .. } => true,
            CastTarget::Class(c) => self.passes(o, TypeTest::Class(*c)) == Some(true),
            CastTarget::Iface(..) => matches!(o, Origin::Class(_)),
            // (A boxed value of this kind, when it stays boxed.)
            CastTarget::Prim(p) => o != Origin::Int && o == boxed(*p),
            _ => false,
        }
    }

    /// Whether class `k` or one it extends is an instance of the generic
    /// class that `of` is one of.
    fn same_generic(&self, k: u32, of: u32) -> bool {
        let generic = |k: u32| {
            let name = &self.prog.classes[k as usize].name;
            name.split_once('<').map(|(generic, _)| generic)
        };
        let Some(of) = generic(of) else {
            return false;
        };
        std::iter::successors(Some(k), |&k| self.prog.classes[k as usize].parent)
            .any(|k| generic(k) == Some(of))
    }

    /// Whether a place of type `ty` may hold values of origin `o`.
    pub(super) fn held(&self, o: Origin, ty: &CastTarget) -> bool {
        match ty {
            CastTarget::OrNullish { inner, .. } => self.held(o, inner),
            CastTarget::Union(ts) => ts.iter().any(|t| self.held(o, t)),
            CastTarget::Rec(i) => match self.prog.casts.get(*i as usize) {
                Some(CastTarget::Rec(_)) | None => true,
                Some(to) => self.held(o, to),
            },
            // (Another instance of the same generic class is used as this
            // one: `C<Dog>` as `C<Animal>`.)
            CastTarget::Class(c) if matches!(o, Origin::Class(k) if self.same_generic(k, *c)) => {
                true
            }
            // (Whatever its parameters: calls pass what it takes.)
            CastTarget::Func { .. } => !matches!(
                o,
                Origin::Str | Origin::Num | Origin::Int | Origin::Bool | Origin::Array(_)
            ),
            _ => self.cast(o, ty) != (false, false),
        }
    }

    /// What a cast to `to` can make of values of origin `o`: whether it may
    /// give the value itself, and a new one made of what is in it. (Neither:
    /// it fails.)
    pub(super) fn cast(&self, o: Origin, to: &CastTarget) -> (bool, bool) {
        const SAME: (bool, bool) = (true, false);
        const MADE: (bool, bool) = (false, true);
        const ANY: (bool, bool) = (true, true);
        const FAILS: (bool, bool) = (false, false);
        let class = match o {
            Origin::Any(_) | Origin::Box(_) => return ANY,
            Origin::Class(k) => Some(k),
            _ => None,
        };
        let when = |b: bool| if b { SAME } else { FAILS };
        match to {
            CastTarget::Rec(i) => match self.prog.casts.get(*i as usize) {
                Some(CastTarget::Rec(_)) | None => ANY,
                Some(to) => self.cast(o, to),
            },
            CastTarget::OrNullish { inner, .. } => self.cast(o, inner),
            CastTarget::Union(ts) => ts.iter().fold(FAILS, |a, t| {
                let b = self.cast(o, t);
                (a.0 || b.0, a.1 || b.1)
            }),
            CastTarget::Null | CastTarget::Undefined => FAILS,
            // (Boxed: as another kind of number, a new one.)
            CastTarget::Prim(p) => match (o, boxed(*p)) {
                (Origin::Int, Origin::Int) => ANY,
                (Origin::Num | Origin::Int, Origin::Num | Origin::Int) if o != boxed(*p) => MADE,
                (o, to) => when(o == to),
            },
            CastTarget::Str | CastTarget::StrIn(_) => when(o == Origin::Str),
            CastTarget::Object => when(!matches!(
                o,
                Origin::Str | Origin::Num | Origin::Int | Origin::Bool
            )),
            CastTarget::Value => SAME,
            CastTarget::Function => {
                when(self.passes(o, TypeTest::TypeOf(TypeOfTag::Function)) != Some(false))
            }
            CastTarget::Class(c) => match class {
                Some(_) => when(self.passes(o, TypeTest::Class(*c)) != Some(false)),
                None => FAILS,
            },
            CastTarget::Tuple { class: c, .. } => match (class, o) {
                (Some(_), _) => when(self.passes(o, TypeTest::Class(*c)) != Some(false)),
                (_, Origin::Array(_)) => MADE,
                _ => FAILS,
            },
            CastTarget::Array { .. } | CastTarget::ArrayTuple { .. } => match (class, o) {
                (Some(k), _) if !self.plain(k) => ANY,
                (_, Origin::Array(_)) => ANY,
                _ => FAILS,
            },
            CastTarget::Dict(_) => when(!matches!(
                o,
                Origin::Str | Origin::Num | Origin::Int | Origin::Bool
            )),
            CastTarget::Iface(i, _) => match class {
                Some(k) => {
                    let open = self.prog.ifaces.get(*i as usize).is_none_or(|m| m.open);
                    when(open || self.itables.contains(&(k, *i)))
                }
                None => when(!matches!(o, Origin::Num | Origin::Int | Origin::Bool)),
            },
            CastTarget::Func {
                params,
                ret,
                adapter,
                ..
            } => match o {
                Origin::Func(f) => {
                    let f = &self.prog.funcs[f as usize];
                    let tys: Vec<_> = f.params.iter().map(|p| f.vars[p.0 as usize]).collect();
                    let own = tys.get(1..);
                    match own.is_some_and(|own| called_alike(own, f.ret, params, *ret)) {
                        true => SAME,
                        false if adapter.is_some() => MADE,
                        false => FAILS,
                    }
                }
                _ => FAILS,
            },
        }
    }
}

/// A boxed value of primitive kind `p`.
pub(super) fn boxed(p: PrimKind) -> Origin {
    match p {
        PrimKind::Bool => Origin::Bool,
        PrimKind::F64 => Origin::Num,
        PrimKind::F32 | PrimKind::I32 | PrimKind::I64 | PrimKind::U8 => Origin::Int,
    }
}

/// `to` without `null` and `undefined`, and whether it takes both.
pub(super) fn inner_cast(to: &CastTarget) -> (&CastTarget, bool) {
    let (to, nullish) = match to {
        CastTarget::OrNullish {
            inner,
            null,
            undefined,
        } => {
            let prim = matches!(**inner, CastTarget::Prim(PrimKind::Bool | PrimKind::F64));
            (&**inner, prim || *null && *undefined)
        }
        _ => (to, false),
    };
    // (These take them for any type.)
    let any = matches!(
        to,
        CastTarget::Str
            | CastTarget::Class(_)
            | CastTarget::Tuple { .. }
            | CastTarget::Array { .. }
            | CastTarget::ArrayTuple { .. }
            | CastTarget::Dict(_)
            | CastTarget::Iface(..)
            | CastTarget::Object
            | CastTarget::Value
            | CastTarget::Function
    );
    (to, nullish || any)
}

/// Whether a cast to `to` gives every value of type `from`, one of strings,
/// as it is.
pub(super) fn fits(from: &CastTarget, to: &CastTarget) -> bool {
    let nullish = |t: &CastTarget| match t {
        CastTarget::OrNullish {
            null, undefined, ..
        } => (*null, *undefined),
        _ => (false, false),
    };
    let ((null, undefined), takes) = (nullish(from), nullish(to));
    if null && !takes.0 || undefined && !takes.1 {
        return false;
    }
    match (element(from), element(to)) {
        (CastTarget::Str | CastTarget::StrIn(_), CastTarget::Str) => true,
        (CastTarget::StrIn(a), CastTarget::StrIn(b)) => a.iter().all(|s| b.contains(s)),
        _ => false,
    }
}

/// The classes of the tuples a cast to `t` makes.
pub(super) fn tuple_classes(t: &CastTarget, out: &mut Vec<u32>) {
    match t {
        CastTarget::OrNullish { inner, .. } => tuple_classes(inner, out),
        CastTarget::Array { elem: e, .. } | CastTarget::Dict(e) => {
            e.iter().for_each(|e| tuple_classes(e, out));
        }
        CastTarget::Union(ts) => ts.iter().for_each(|t| tuple_classes(t, out)),
        CastTarget::Tuple { class, elems } => {
            out.push(*class);
            elems.iter().flatten().for_each(|e| tuple_classes(e, out));
        }
        CastTarget::ArrayTuple { array, elems, .. } => {
            tuple_classes(array, out);
            elems.iter().flatten().for_each(|e| tuple_classes(e, out));
        }
        _ => {}
    }
}

/// What `t` is when it is not `null` or `undefined`.
pub(super) fn element(t: &CastTarget) -> &CastTarget {
    match t {
        CastTarget::OrNullish { inner, .. } => element(inner),
        _ => t,
    }
}

/// By the type of their elements, the array types of the program.
pub(super) fn arrays_of(prog: &Program) -> HashMap<String, Vec<u32>> {
    let mut of: HashMap<String, Vec<u32>> = HashMap::default();
    for (i, a) in prog.array_types.iter().enumerate() {
        if let Some(t) = a.check.and_then(|c| prog.casts.get(c as usize)) {
            of.entry(format!("{:?}", element(t)))
                .or_default()
                .push(i as u32);
        }
    }
    of
}

/// The types of the elements of the arrays that a cast to `t` leaves as they
/// are.
pub(super) fn array_elements<'p>(
    prog: &'p Program,
    t: &'p CastTarget,
    out: &mut Vec<&'p CastTarget>,
) {
    match t {
        CastTarget::OrNullish { inner, .. } => array_elements(prog, inner, out),
        CastTarget::Array { elem: Some(e), .. } => {
            out.push(e);
            array_elements(prog, e, out);
        }
        CastTarget::Dict(Some(e)) => array_elements(prog, e, out),
        CastTarget::Union(ts) => ts.iter().for_each(|t| array_elements(prog, t, out)),
        CastTarget::Tuple { elems, .. } => {
            (elems.iter().flatten()).for_each(|t| array_elements(prog, t, out));
        }
        CastTarget::ArrayTuple { array, elems, .. } => {
            array_elements(prog, array, out);
            (elems.iter().flatten()).for_each(|t| array_elements(prog, t, out));
        }
        // (One of a recursive type: its array's elements are again.)
        CastTarget::Rec(i) => {
            let of = prog.casts.get(*i as usize);
            if let Some(CastTarget::Array { elem: Some(e), .. } | CastTarget::Dict(Some(e))) = of {
                if !out.iter().any(|o| std::ptr::eq(*o, &**e)) {
                    out.push(e);
                    array_elements(prog, e, out);
                }
            }
        }
        _ => {}
    }
}
