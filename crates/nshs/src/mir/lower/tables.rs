//! The program's tables: strings, casts, array types.

use std::rc::Rc;

use super::{
    casts::{cast_slot, intern_cast, Casts},
    layout::{elem_kind, prim_kind, ClassIndex},
};
use crate::{
    diagnostics::{
        map::{HashMap, HashSet},
        SourceMap, Span,
    },
    hir,
    hir::Ty,
    mir::*,
};

/// What the functions of a program add to its tables.
pub(super) struct Tables {
    /// Functions of closures whose type has a rest parameter.
    pub(super) rest_funcs: Vec<u32>,
    /// The classes of object literals of class types: subclasses of these.
    pub(super) literal_classes: Vec<crate::hir::ClassId>,
    /// Functions of closures, and the closures' types ([`Self::fn_types`]).
    pub(super) closure_types: Vec<(u32, u32)>,
    /// The index of each function type of a closure or a type test.
    fn_types: HashMap<Ty, u32>,
    /// See [`Program::strings`].
    pub(super) strings: Vec<String>,
    string_index: HashMap<String, u32>,
    /// See [`Program::positions`].
    pub(super) positions: Vec<Position>,
    /// The index of each, by its file and offset there.
    position_index: HashMap<(u32, u32), u32>,
    /// Targets of checked casts (shared by all functions too).
    pub(super) casts: Casts,
    /// Inline cache sites allocated so far.
    pub(super) n_ics: u32,
    /// See [`ClassLayout::assigned`], by class and field.
    pub(super) assigned: HashSet<(u32, u32)>,
    /// Property names of dynamic object literals.
    pub(super) key_lists: Vec<Vec<StrId>>,
    /// See [`Program::own_lists`].
    pub(super) own_lists: Vec<Vec<u32>>,
    own_index: HashMap<Vec<u32>, u32>,
}

impl Tables {
    /// The number of the list `own` of the own properties of an object of
    /// `n_fields` fields (see [`crate::mir::Inst::NewObject`]).
    pub(super) fn own_list(&mut self, own: Vec<u32>, n_fields: u32) -> u32 {
        if own.iter().copied().eq(0..n_fields) {
            return 0;
        }
        let lists = &mut self.own_lists;
        *self.own_index.entry(own).or_insert_with_key(|own| {
            lists.push(own.clone());
            lists.len() as u32
        })
    }

    pub(crate) fn new(classes: Rc<ClassIndex>) -> Self {
        Self {
            rest_funcs: Vec::new(),
            literal_classes: Vec::new(),
            closure_types: Vec::new(),
            fn_types: HashMap::default(),
            strings: Vec::new(),
            string_index: HashMap::default(),
            positions: Vec::new(),
            position_index: HashMap::default(),
            casts: Casts::new(classes),
            n_ics: 0,
            assigned: HashSet::default(),
            key_lists: Vec::new(),
            own_lists: Vec::new(),
            own_index: HashMap::default(),
        }
    }

    /// The location of `span` in `sources`, which gives the instructions'
    /// places in stack traces.
    pub(crate) fn loc(&mut self, sources: Option<&SourceMap>, span: Span) -> SourceLoc {
        let Some(sources) = sources else {
            return SourceLoc::NONE;
        };
        if (span.start == 0 && span.end == 0) || span.file.0 as usize >= sources.len() {
            return SourceLoc::NONE;
        }
        let positions = &mut self.positions;
        let index = *self
            .position_index
            .entry((span.file.0, span.start))
            .or_insert_with(|| {
                let (line, column) = sources.file(span.file).line_col(span.start);
                positions.push(Position {
                    file: span.file.0,
                    line: line as u32 + 1,
                    column: column as u32,
                });
                positions.len() as u32 - 1
            });
        SourceLoc::at(index as usize)
    }

    /// The index of function type `t` (see [`TypeTest::FnType`]).
    pub(crate) fn fn_type(&mut self, t: Ty) -> u32 {
        let next = self.fn_types.len() as u32;
        *self.fn_types.entry(t).or_insert(next)
    }

    /// See [`ArrayTypes::of`].
    pub(crate) fn array_type_of(&mut self, t: Ty) -> u32 {
        self.casts.arrays.of(t)
    }

    /// The type of arrays of the values of dictionaries with values of type
    /// `value`.
    pub(crate) fn dict_values_type(&mut self, value: Ty) -> u32 {
        // (`unknown` and `any` are the same values.)
        self.array_type_of(Ty::array(if value.is_dynamic() { Ty::Any } else { value }))
    }

    /// Sets the checks of writes to arrays of each type through sites of
    /// another type (see [`crate::mir::ArrayType::check`]).
    pub(crate) fn array_checks(&mut self, prog: &hir::Program) {
        let check = |casts: &mut Casts, t: Ty| {
            if !t.is_reference() || t.is_dynamic() {
                return None;
            }
            cast_slot(prog, t, casts)
        };
        // (A check may be of an array type that is new.)
        let mut i = crate::mir::MIXED_ARRAYS as usize;
        while i + 1 < self.casts.arrays.types.len() {
            i += 1;
            let t = self.casts.arrays.tys[i];
            // (An array of tuples has the tuple as `t` too: its elements'.)
            let tuple = self.casts.arrays.tuples.get(&t) == Some(&(i as u32));
            let (elem, index) = match t.tuple_fields().filter(|_| tuple) {
                Some(elems) => {
                    let all = Ty::union(elems.iter().copied());
                    let mut index = Vec::new();
                    for e in elems {
                        // (A number or boolean among others is boxed.)
                        let boxed = all.is_reference() && !e.is_reference();
                        index.push(if boxed && e != Ty::Never {
                            let of = CastTarget::Prim(prim_kind(e));
                            let boxed = CastTarget::Union(vec![of]);
                            Some(intern_cast(&mut self.casts, boxed))
                        } else {
                            check(&mut self.casts, e)
                        });
                    }
                    (all, index)
                }
                None => (t, Vec::new()),
            };
            let check = check(&mut self.casts, elem);
            let ty = &mut self.casts.arrays.types[i];
            (ty.check, ty.index_checks) = (check, index);
        }
    }

    /// Sets [`crate::mir::ArrayType::key`] (in a program that others can go on
    /// from).
    pub(crate) fn array_keys(&mut self, prog: &hir::Program) {
        let mut seen = std::collections::HashSet::new();
        let arrays = &mut self.casts.arrays;
        arrays.types[crate::mir::MIXED_ARRAYS as usize].key = 1;
        for (i, t) in arrays.types.iter_mut().enumerate().skip(1) {
            let ty = arrays.tys[i];
            let Some(&key) = prog.type_keys.get(&ty) else {
                continue;
            };
            let tuple = arrays.tuples.get(&ty) == Some(&(i as u32));
            t.key = crate::hir::fnv1a(if tuple { "tuple" } else { "array" }, key);
            while !seen.insert(t.key) {
                t.key = t.key.wrapping_add(1);
            }
        }
    }

    pub(crate) fn intern(&mut self, s: &str) -> StrId {
        if let Some(&i) = self.string_index.get(s) {
            return StrId(i);
        }
        let i = self.strings.len() as u32;
        self.strings.push(s.to_string());
        self.string_index.insert(s.to_string(), i);
        StrId(i)
    }
}

/// The array types of a program (see [`Program::array_types`]), by element
/// type (or tuple type, for tuples stored as arrays whose elements have
/// different types).
pub(super) struct ArrayTypes {
    pub(super) types: Vec<crate::mir::ArrayType>,
    index: HashMap<Ty, u32>,
    tuples: HashMap<Ty, u32>,
    /// By array type: its element type, or its tuple type.
    tys: Vec<Ty>,
}

impl ArrayTypes {
    pub(super) fn new() -> Self {
        let mixed = crate::mir::ArrayType {
            name: "arrays of several types".into(),
            elem: ElemKind::NullableRef,
            either: false,
            check: None,
            index_checks: Vec::new(),
            key: 0,
        };
        Self {
            types: vec![mixed],
            index: HashMap::default(),
            tuples: HashMap::default(),
            tys: vec![Ty::Any],
        }
    }

    /// The index [`Self::array_type`] gave array type `arr`, if it has one.
    pub(crate) fn known(&self, arr: Ty) -> Option<u32> {
        self.index.get(&arr.elem()?).copied()
    }

    /// The index of array type `arr` in [`Program::array_types`] (a
    /// `readonly` array has the type of the array it views).
    pub(crate) fn array(&mut self, arr: Ty) -> u32 {
        let elem = arr.elem().expect("array type");
        if let Some(&i) = self.index.get(&elem) {
            return i;
        }
        let i = self.types.len() as u32;
        // (Also a literal type of several values, `"a" | "b"`.)
        let name = if elem.is_union() || elem.literals().is_some_and(|(_, v)| v.len() > 1) {
            format!("({elem})[]")
        } else {
            format!("{elem}[]")
        };
        self.types.push(crate::mir::ArrayType {
            name,
            elem: elem_kind(elem),
            either: elem.holds_prims(),
            check: None,
            index_checks: Vec::new(),
            key: 0,
        });
        self.tys.push(elem);
        self.index.insert(elem, i);
        i
    }

    /// The array type of the values of `t`: an array type, or a tuple type
    /// stored as an array (see [`Ty::tuple_array`]), which has a type of
    /// its own when its elements have different types (to check writes
    /// to each through an array of their union, see
    /// [`Inst::ArrayStoreCheck`]).
    pub(crate) fn of(&mut self, t: Ty) -> u32 {
        let Some(arr) = t.tuple_array() else {
            return self.array(t);
        };
        let elems = t.tuple_fields().expect("tuple");
        if elems.iter().all(|&e| e == elems[0]) {
            return self.array(Ty::array(elems[0]));
        }
        if let Some(&i) = self.tuples.get(&t) {
            return i;
        }
        let i = self.types.len() as u32;
        self.types.push(crate::mir::ArrayType {
            name: format!(
                "[{}]",
                elems
                    .iter()
                    .map(|e| e.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            elem: elem_kind(arr.elem().expect("array type")),
            either: false,
            check: None,
            index_checks: Vec::new(),
            key: 0,
        });
        self.tys.push(t);
        self.tuples.insert(t, i);
        i
    }
}
