//! Types as run-time checks and reflection name them.

use std::rc::Rc;

use super::{
    layout::{elem_kind, mty, prim_kind, ClassIndex},
    tables::{ArrayTypes, Tables},
};
use crate::{diagnostics::map::HashMap, hir, hir::Ty, mir::*};

/// The runtime form of a type description.
pub(super) fn type_desc(t: &hir::TypeDesc, tables: &mut Tables) -> TypeDesc {
    match t {
        hir::TypeDesc::Unknown => TypeDesc::Unknown,
        hir::TypeDesc::Value(t) if t.repr() == Ty::Str => TypeDesc::Str,
        hir::TypeDesc::Value(t) => TypeDesc::Prim(prim_kind(*t)),
        hir::TypeDesc::StrIn(values) => TypeDesc::StrIn(values.clone()),
        hir::TypeDesc::NumIn(values) => TypeDesc::NumIn(values.clone()),
        hir::TypeDesc::BoolIs(b) => TypeDesc::BoolIs(*b),
        &hir::TypeDesc::OrNullish {
            inner,
            null,
            undefined,
        } => TypeDesc::OrNullish {
            inner,
            null,
            undefined,
        },
        hir::TypeDesc::Array {
            elem,
            elem_ty,
            tuple,
        } => TypeDesc::Array {
            elem: *elem,
            kind: elem_kind(*elem_ty),
            tuple: tuple.clone(),
        },
        &hir::TypeDesc::Dict { value, value_ty } => TypeDesc::Dict {
            value,
            kind: elem_kind(value_ty),
            ty: tables.dict_values_type(value_ty),
        },
        hir::TypeDesc::Union(members) => TypeDesc::Union(members.clone()),
        hir::TypeDesc::Object {
            class,
            fields,
            others,
        } => TypeDesc::Object {
            class: class.0,
            fields: fields.clone(),
            others: *others,
        },
        hir::TypeDesc::Other { name, why } => TypeDesc::Other {
            name: name.clone(),
            why: why.clone(),
        },
    }
}

/// The checked conversion from `any` to `t`, if supported (`casts` the
/// program's, where a recursive type's array target goes).
pub(super) fn cast_target_of(prog: &hir::Program, t: Ty, casts: &mut Casts) -> Option<CastTarget> {
    cast_target_in(prog, t, &mut Vec::new(), casts)
}

/// [`cast_target_of`]; `seen` the array, dictionary and tuple types being
/// converted, each with the slot of `casts` its target takes once one of
/// its elements is of it (a recursive type, `type R = (T | R)[]`: the
/// element's target refers to it, [`CastTarget::Rec`]).
fn cast_target_in(
    prog: &hir::Program,
    t: Ty,
    seen: &mut Vec<(Ty, Option<u32>)>,
    casts: &mut Casts,
) -> Option<CastTarget> {
    /// The target `make` builds for `t`, which its elements may be of.
    fn recursive(
        t: Ty,
        seen: &mut Vec<(Ty, Option<u32>)>,
        casts: &mut Casts,
        make: impl FnOnce(&mut Vec<(Ty, Option<u32>)>, &mut Casts) -> Option<CastTarget>,
    ) -> Option<CastTarget> {
        if let Some(i) = seen.iter().position(|s| s.0 == t) {
            let slot = *seen[i].1.get_or_insert_with(|| casts.placeholder());
            return Some(CastTarget::Rec(slot));
        }
        seen.push((t, None));
        let target = make(seen, casts);
        let (_, slot) = seen.pop().expect("pushed");
        let target = target?;
        if let Some(slot) = slot {
            casts.set(slot, target.clone());
        }
        Some(target)
    }
    // (An array or dictionary type: its target built with its element's,
    // `wrap` making it of that one.)
    fn nested(
        prog: &hir::Program,
        t: Ty,
        elem: Ty,
        seen: &mut Vec<(Ty, Option<u32>)>,
        casts: &mut Casts,
        wrap: impl Fn(Option<Box<CastTarget>>) -> CastTarget,
    ) -> Option<CastTarget> {
        if elem.is_dynamic() || elem == Ty::Never {
            return Some(wrap(None));
        }
        recursive(t, seen, casts, |seen, casts| {
            let inner = cast_target_in(prog, elem, seen, casts)?;
            Some(wrap(Some(Box::new(inner))))
        })
    }
    // (`C & { p?: T }` is a `C`: its extra properties are checked when
    // read.)
    let t = t.without_ext();
    // String literal types are checked by value (other literals by type).
    if let hir::TyKind::Literal(Ty::Str, values) = t.kind() {
        return Some(CastTarget::StrIn(
            values
                .iter()
                .filter_map(|v| match v {
                    hir::Lit::Str(s) => Some(s.clone()),
                    _ => None,
                })
                .collect(),
        ));
    }
    let t = t.flat();
    // (`null | undefined`, of `x === null || x === undefined`: either.)
    if t.is_union() && (t.non_null().is_union() || t.non_null() == Ty::Never) {
        let members = t
            .members()
            .into_iter()
            .map(|m| cast_target_in(prog, m, seen, casts))
            .collect::<Option<Vec<_>>>()?;
        return Some(CastTarget::Union(members));
    }
    let exact = t;
    let t = t.widened();
    Some(match t {
        Ty::Str => CastTarget::Str,
        Ty::Null => CastTarget::Null,
        Ty::Undefined => CastTarget::Undefined,
        Ty::AnyObject => CastTarget::Object,
        Ty::AnyFunction => CastTarget::Function,
        t if t.is_dynamic() => return None,
        t if t.is_numeric() || t == Ty::Bool => CastTarget::Prim(prim_kind(t)),
        t if !t.is_reference() => return None,
        t if t.is_nullable() => {
            let inner = exact.non_null();
            if inner.is_union() {
                return None;
            }
            CastTarget::OrNullish {
                inner: Box::new(cast_target_in(prog, inner, seen, casts)?),
                null: t.members().contains(&Ty::Null),
                undefined: t.members().contains(&Ty::Undefined),
            }
        }
        t if t.is_tuple() => {
            let fields = t.tuple_fields().expect("tuple");
            let array = t.tuple_array();
            if let Some(array) = array.filter(|_| fields.iter().all(|&e| e == fields[0])) {
                return cast_target_in(prog, array, seen, casts);
            }
            // (One stored as an object: an array converts into one.)
            let class = prog.classes.iter().position(|c| c.tuple == Some(t));
            return recursive(t, seen, casts, |seen, casts| {
                let array = match array {
                    Some(array) => Some((
                        casts.arrays.of(t),
                        Box::new(cast_target_in(prog, array, seen, casts)?),
                    )),
                    None => None,
                };
                let elems = fields
                    .into_iter()
                    .map(|e| {
                        if e.is_dynamic() {
                            Some(None)
                        } else if e == Ty::Never {
                            // (No value is one.)
                            Some(Some(CastTarget::Union(Vec::new())))
                        } else {
                            cast_target_in(prog, e, seen, casts).map(Some)
                        }
                    })
                    .collect::<Option<Vec<_>>>()?;
                Some(match array {
                    Some((ty, array)) => CastTarget::ArrayTuple { ty, array, elems },
                    None => CastTarget::Tuple {
                        class: class? as u32,
                        elems,
                    },
                })
            });
        }
        // A function: a closure of the same calling convention.
        t if t.signature().is_some() => {
            let (ps, r) = t.signature().expect("function");
            CastTarget::Func {
                params: ps.iter().map(|&p| mty(p)).collect::<Option<Vec<_>>>()?,
                ret: mty(r),
                name: t.to_string(),
                adapter: prog.any_adapters.get(&t).map(|f| f.0),
            }
        }
        t if t.is_structural() => {
            let i = prog.ifaces.iter().position(|i| i.ty == t)?;
            if prog.ifaces[i].any_value {
                return Some(CastTarget::Value);
            }
            let iface = CastTarget::Iface(i as u32, t.to_string());
            // (An array for an iterable type: its elements are checked.)
            let array = prog.ifaces[i].array;
            match array.and_then(|a| cast_target_in(prog, a, seen, casts)) {
                Some(array) => CastTarget::Union(vec![array, iface]),
                None => iface,
            }
        }
        t if t.elem().is_some() => {
            let e = t.elem().expect("element");
            let any = e.is_dynamic() || e == Ty::Never;
            let ty = casts.arrays.of(if any { Ty::array(Ty::Any) } else { t });
            let wrap = |elem| CastTarget::Array { elem, ty };
            return nested(prog, t, e, seen, casts, wrap);
        }
        t if t.dict_value().is_some() => {
            let v = t.dict_value().expect("dictionary");
            return nested(prog, t, v, seen, casts, CastTarget::Dict);
        }
        t => {
            let class = casts.classes.of_type(t)?;
            let viewed = &prog.classes[class as usize].viewed;
            if viewed.is_empty() {
                return Some(CastTarget::Class(class));
            }
            let all = std::iter::once(class).chain(viewed.iter().map(|c| c.0));
            CastTarget::Union(all.map(CastTarget::Class).collect())
        }
    })
}

/// How an `any` value reaches a parameter or field of type `t`.
pub(super) fn dyn_param(prog: &hir::Program, t: Ty, casts: &mut Casts) -> DynParam {
    if t.is_dynamic() {
        return DynParam::Any;
    }
    match cast_slot(prog, t, casts) {
        Some(c) => DynParam::Cast(c),
        None => DynParam::Unsupported,
    }
}

/// How a value of type `t` becomes `any`.
fn dyn_ret(t: Ty) -> DynRet {
    match t {
        t if t.is_numeric() || t.repr() == Ty::Bool => DynRet::Prim(prim_kind(t)),
        t if !t.is_reference() => DynRet::Void,
        _ => DynRet::Ref,
    }
}

/// Interface `i`'s members by name (see [`crate::mir::IfaceMeta`]).
pub(super) fn iface_meta(
    prog: &hir::Program,
    i: &hir::Iface,
    casts: &mut Casts,
) -> crate::mir::IfaceMeta {
    crate::mir::IfaceMeta {
        fields: i
            .fields
            .iter()
            .enumerate()
            .map(|(k, f)| crate::mir::IfaceFieldMeta {
                name: f.name.clone(),
                cast: dyn_param(prog, f.ty, casts),
                boxed: dyn_ret(f.ty),
                classes: i.field_classes.get(k).cloned().flatten(),
                adapter: i.field_adapters.get(k).copied().flatten().map(|f| f.0),
            })
            .collect(),
        methods: i
            .methods
            .iter()
            .zip(&i.method_sigs)
            .enumerate()
            .map(|(k, (n, (ps, r, rest)))| crate::mir::IfaceMethodMeta {
                classes: i.getter_classes.get(k).cloned().flatten(),
                adapter: i.getter_adapters.get(k).copied().flatten().map(|f| f.0),
                name: n.clone(),
                params: ps.iter().map(|&p| dyn_ret(p)).collect(),
                rest: *rest,
                ret: (*r != Ty::Void).then(|| dyn_param(prog, *r, casts)),
            })
            .collect(),
        open: i.open,
    }
}

/// The slot of the cast target of type `t`, if it has one.
pub(super) fn cast_slot(prog: &hir::Program, t: Ty, casts: &mut Casts) -> Option<u32> {
    if let Some(&slot) = casts.of_type.get(&t) {
        return slot;
    }
    let slot = cast_target_of(prog, t, casts).map(|c| intern_cast(casts, c));
    casts.of_type.insert(t, slot);
    slot
}

pub(super) fn intern_cast(casts: &mut Casts, c: CastTarget) -> u32 {
    match casts.first.get(&c) {
        Some(&i) => i,
        None => {
            let i = casts.list.len() as u32;
            casts.first.insert(c.clone(), i);
            casts.list.push(c);
            i
        }
    }
}

/// The program's cast targets, with the first place of each.
pub(super) struct Casts {
    pub(super) list: Vec<CastTarget>,
    first: HashMap<CastTarget, u32>,
    /// By type, what [`cast_slot`] found.
    of_type: HashMap<Ty, Option<u32>>,
    classes: Rc<ClassIndex>,
    /// The array types of the program.
    pub(super) arrays: ArrayTypes,
}

impl Casts {
    pub(super) fn new(classes: Rc<ClassIndex>) -> Self {
        Self {
            list: Vec::new(),
            first: HashMap::default(),
            of_type: HashMap::default(),
            classes,
            arrays: ArrayTypes::new(),
        }
    }

    /// A slot for a target made later (see [`Casts::set`]).
    fn placeholder(&mut self) -> u32 {
        let i = self.list.len() as u32;
        self.first.entry(CastTarget::Undefined).or_insert(i);
        self.list.push(CastTarget::Undefined);
        i
    }

    fn set(&mut self, slot: u32, target: CastTarget) {
        let old = std::mem::replace(&mut self.list[slot as usize], target.clone());
        if self.first.get(&old) == Some(&slot) {
            match self.list.iter().position(|x| *x == old) {
                Some(i) => self.first.insert(old, i as u32),
                None => self.first.remove(&old),
            };
        }
        let e = self.first.entry(target).or_insert(slot);
        *e = (*e).min(slot);
    }
}
