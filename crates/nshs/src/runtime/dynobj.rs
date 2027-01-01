//! Dynamic objects (design doc 3.9): objects created from literals in an
//! `any` context, whose properties can be added and deleted.
//!
//! ```text
//! dynamic object                 slots: an array of references
//! +0 header (aux = shape id)     (the property values, as `any`)
//! +8 slots array
//! ```
//!
//! A shape (hidden class) maps property names to slot indices. Objects that
//! got the same properties in the same order share a shape: adding a
//! property follows a transition. Deleting one moves the object to the
//! shape of its remaining properties.
//!
//! An accessor property `x` has slots `#get:x` and `#set:x` holding its
//! getter and setter, so that inline caches of `x`, which only ever see
//! data slots, miss it. `#hidden:x` marks property `x` as not enumerable,
//! `#readonly:x` as not writable and `#locked:x` as not configurable; an
//! object whose property `x` is in its layout has the marks alone in its
//! dynamic area.
//!
//! Every other object (class instances, object literals, arrays,
//! functions) can get properties beyond its layout: they are kept in a
//! dynamic object of its own, its *dynamic area* (design doc 11.17; see
//! [`Heap::ext_area`]).

use crate::runtime::{ElemLayout, Heap, Raw};

/// A map by the names of properties, which a program may be given (as JSON):
/// its hash has a random seed.
type ByName = std::collections::HashMap<String, u32, foldhash::fast::RandomState>;

/// Size of a dynamic object.
pub(crate) const DYN_SIZE: usize = 16;

/// Slot name prefix of the getter of an accessor property.
pub const GETTER_KEY: &str = "#get:";
/// Slot name prefix of the setter of an accessor property.
pub const SETTER_KEY: &str = "#set:";
/// Slot name prefix marking a property as not enumerable.
pub const HIDDEN_KEY: &str = "#hidden:";
/// Slot name prefix marking a property as not writable.
pub const READONLY_KEY: &str = "#readonly:";
/// Slot name prefix marking a property as not configurable.
pub const LOCKED_KEY: &str = "#locked:";

/// The prefixes of the slots that mark a property.
const MARKS: [&str; 3] = [HIDDEN_KEY, READONLY_KEY, LOCKED_KEY];

/// A property of a dynamic object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynProp {
    /// A data property: its slot.
    Data(u32),
    /// An accessor property: the slots of its getter and setter.
    Accessor { get: Option<u32>, set: Option<u32> },
}

/// The names of the slots of shapes that extend one another.
#[derive(Debug, Clone, Default)]
struct Names {
    keys: Vec<String>,
    index: ByName,
}

#[derive(Debug, Default)]
struct Shape {
    /// Its names: the first `len` of these ([`Shapes::names`]).
    names: u32,
    len: u32,
    /// The shape it adds a property to.
    parent: u32,
    /// Whether its slots are all data properties that are enumerable.
    plain: bool,
    /// Whether a name of its properties is an array index.
    indexed: bool,
    /// Shape after adding a property.
    next: ByName,
    /// The one of `next` that was asked for last (0: none).
    last: u32,
    /// Whether the name of its last property is JSON text as it is: ASCII
    /// without escapes.
    verbatim: bool,
}

/// The shapes of a heap's dynamic objects; shape 0 has no properties.
#[derive(Debug)]
pub struct Shapes {
    list: Vec<Shape>,
    /// A shape that is the first to extend another shares its names, so an
    /// object of `n` properties made one by one costs `n`, not `n` squared.
    names: Vec<Names>,
}

impl Default for Shapes {
    fn default() -> Self {
        Self {
            list: vec![Shape {
                plain: true,
                ..Shape::default()
            }],
            names: vec![Names::default()],
        }
    }
}

impl Shapes {
    /// The shape after adding `key` to `from`.
    pub fn add(&mut self, from: u32, key: &str) -> u32 {
        let shape = &mut self.list[from as usize];
        if let Some(&s) = shape.next.get(key) {
            shape.last = s;
            return s;
        }
        let len = shape.len;
        let plain = shape.plain
            && ![GETTER_KEY, SETTER_KEY]
                .iter()
                .chain(&MARKS)
                .any(|p| key.starts_with(p));
        let indexed = shape.indexed || crate::runtime::array_index(key).is_some();
        let mut names = shape.names;
        let own = &self.names[names as usize];
        if own.keys.len() > len as usize {
            // Another shape extended it.
            let keys = own.keys[..len as usize].to_vec();
            let index = keys
                .iter()
                .enumerate()
                .map(|(i, k)| (k.clone(), i as u32))
                .collect();
            names = self.names.len() as u32;
            self.names.push(Names { keys, index });
        }
        let own = &mut self.names[names as usize];
        own.keys.push(key.to_string());
        own.index.insert(key.to_string(), len);
        let id = self.list.len() as u32;
        self.list.push(Shape {
            names,
            len: len + 1,
            parent: from,
            plain,
            indexed,
            next: ByName::default(),
            last: 0,
            verbatim: (key.bytes()).all(|c| (0x20..0x7f).contains(&c) && c != b'"' && c != b'\\'),
        });
        let from = &mut self.list[from as usize];
        from.next.insert(key.to_string(), id);
        from.last = id;
        id
    }

    /// The slot of `key` in `shape`, which becomes the one with it.
    pub fn slot_or_add(&mut self, shape: &mut u32, key: &str) -> u32 {
        if let Some(slot) = self.slot(*shape, key) {
            return slot;
        }
        let slot = self.len_of(*shape);
        *shape = self.add(*shape, key);
        slot
    }

    /// The number of slots of `shape`.
    pub fn len_of(&self, shape: u32) -> u32 {
        self.list[shape as usize].len
    }

    /// The shape made of `shape` the last time and the name of the property
    /// added, if that is JSON text as it is.
    pub fn predicted(&self, shape: u32) -> Option<(u32, &[u8])> {
        let last = self.list[shape as usize].last;
        let next = &self.list[last as usize];
        if last == 0 || !next.verbatim {
            return None;
        }
        let key = &self.names[next.names as usize].keys[next.len as usize - 1];
        Some((last, key.as_bytes()))
    }

    /// The slot of `key` in `shape`.
    pub fn slot(&self, shape: u32, key: &str) -> Option<u32> {
        let shape = &self.list[shape as usize];
        let slot = *self.names[shape.names as usize].index.get(key)?;
        (slot < shape.len).then_some(slot)
    }

    /// The property names of `shape`, in slot order.
    pub fn keys(&self, shape: u32) -> &[String] {
        let shape = &self.list[shape as usize];
        &self.names[shape.names as usize].keys[..shape.len as usize]
    }

    /// The shape of the first `len` properties of `shape`.
    fn first(&self, mut shape: u32, len: u32) -> u32 {
        while self.list[shape as usize].len > len {
            shape = self.list[shape as usize].parent;
        }
        shape
    }

    /// Property `key` of objects of `shape`.
    pub fn prop(&self, shape: u32, key: &str) -> Option<DynProp> {
        if let Some(slot) = self.slot(shape, key) {
            return Some(DynProp::Data(slot));
        }
        if self.list[shape as usize].plain {
            return None;
        }
        let get = self.slot(shape, &format!("{GETTER_KEY}{key}"));
        let set = self.slot(shape, &format!("{SETTER_KEY}{key}"));
        (get.is_some() || set.is_some()).then_some(DynProp::Accessor { get, set })
    }

    /// The properties of objects of `shape` in the order JavaScript gives
    /// them (array indices first, then in the order they were added)
    /// (with `hidden`, also those that are not enumerable).
    pub fn props(&self, shape: u32, hidden: bool) -> Vec<(String, DynProp)> {
        let mut out = Vec::new();
        self.each_prop(shape, hidden, &mut |name, p| {
            out.push((name.to_string(), p))
        });
        out
    }

    /// Calls `f` with each of [`Shapes::props`].
    pub fn each_prop(&self, shape: u32, hidden: bool, f: &mut dyn FnMut(&str, DynProp)) {
        let keys = self.keys(shape);
        let info = &self.list[shape as usize];
        let mut order: Vec<usize> = Vec::new();
        if info.indexed {
            order.extend(0..keys.len());
            crate::runtime::sort_index_names(&mut order, |&slot| {
                crate::runtime::array_index(&keys[slot])
            });
        }
        let place = |i: usize| order.get(i).copied().unwrap_or(i);
        let slots = (0..keys.len()).map(place).map(|slot| (slot, &keys[slot]));
        if info.plain {
            for (slot, name) in slots {
                f(name, DynProp::Data(slot as u32));
            }
            return;
        }
        for (slot, k) in slots {
            if MARKS.iter().any(|mark| k.starts_with(mark)) {
                continue;
            }
            let name = k
                .strip_prefix(GETTER_KEY)
                .or_else(|| k.strip_prefix(SETTER_KEY))
                .unwrap_or(k);
            if !hidden && self.slot(shape, &format!("{HIDDEN_KEY}{name}")).is_some() {
                continue;
            }
            match self.prop(shape, name) {
                // (An accessor is where its first function is.)
                Some(DynProp::Accessor { get, set })
                    if get.into_iter().chain(set).min() != Some(slot as u32) => {}
                Some(p) => f(name, p),
                None => {}
            }
        }
    }
}

impl Heap {
    /// A dynamic object with `keys` and their `values` (`any` values).
    pub fn alloc_dyn(&mut self, keys: &[&str], values: &[Raw]) -> Raw {
        let shape = keys.iter().fold(0, |s, k| self.shapes.add(s, k));
        self.alloc_dyn_of(shape, values)
    }

    /// An array of references to `values`.
    pub(crate) fn alloc_refs(&mut self, values: &[Raw]) -> Raw {
        let array = self.alloc_array(ElemLayout::REFS, values.len() as u32);
        for (i, v) in values.iter().enumerate() {
            // SAFETY: `array` was just allocated with this many elements.
            unsafe { crate::runtime::array_set(array, i as i64, *v) };
        }
        array
    }

    /// A dynamic object of `shape` with the `values` of its slots.
    pub(crate) fn alloc_dyn_of(&mut self, shape: u32, values: &[Raw]) -> Raw {
        let slots = self.alloc_refs(values);
        let obj = self.gc.alloc(self.dyn_ty, DYN_SIZE, shape).as_ptr() as Raw;
        // SAFETY: the object has room for the slots reference.
        unsafe { *((obj as *mut u8).add(8) as *mut u64) = slots };
        obj
    }

    /// Whether `raw` is a dynamic object.
    ///
    /// # Safety
    ///
    /// `raw` must be a live object of this heap.
    pub unsafe fn is_dyn(&self, raw: Raw) -> bool {
        // SAFETY: guaranteed by the caller.
        unsafe { crate::runtime::type_id_of(raw) == self.dyn_ty.0 }
    }

    /// The shapes of dynamic objects.
    pub fn shapes(&mut self) -> &mut Shapes {
        &mut self.shapes
    }
}

/// The shape of a dynamic object.
///
/// # Safety
///
/// `obj` must be a live dynamic object.
pub unsafe fn dyn_shape(obj: Raw) -> u32 {
    // SAFETY: guaranteed by the caller.
    unsafe { crate::runtime::aux_of(obj) }
}

/// The slots array of a dynamic object.
///
/// # Safety
///
/// `obj` must be a live dynamic object.
pub unsafe fn dyn_slots(obj: Raw) -> Raw {
    // SAFETY: guaranteed by the caller.
    unsafe { *((obj as *const u8).add(8) as *const u64) }
}

impl Heap {
    /// Property `key` of dynamic object `obj`, enumerable or not.
    ///
    /// # Safety
    ///
    /// `obj` must be a live dynamic object of this heap.
    pub unsafe fn dyn_prop(&self, obj: Raw, key: &str) -> Option<DynProp> {
        // SAFETY: guaranteed by the caller.
        self.shapes.prop(unsafe { dyn_shape(obj) }, key)
    }

    /// The properties of dynamic object `obj` in the order they were added
    /// (with `hidden`, also those that are not enumerable).
    ///
    /// # Safety
    ///
    /// `obj` must be a live dynamic object of this heap.
    pub unsafe fn dyn_props(&self, obj: Raw, hidden: bool) -> Vec<(String, DynProp)> {
        // SAFETY: guaranteed by the caller.
        self.shapes.props(unsafe { dyn_shape(obj) }, hidden)
    }

    /// Whether dynamic object `obj` has an enumerable accessor property.
    ///
    /// # Safety
    ///
    /// `obj` must be a live dynamic object of this heap.
    pub unsafe fn has_dyn_accessors(&self, obj: Raw) -> bool {
        // SAFETY: guaranteed by the caller.
        let shape = unsafe { dyn_shape(obj) };
        let mut found = false;
        if !self.shapes.list[shape as usize].plain {
            self.shapes.each_prop(shape, false, &mut |_, p| {
                found |= matches!(p, DynProp::Accessor { .. });
            });
        }
        found
    }

    /// Calls `f` with the name and value of each enumerable data property
    /// of dynamic object `obj`, in the order they were added.
    ///
    /// # Safety
    ///
    /// `obj` must be a live dynamic object of this heap.
    pub unsafe fn each_dyn_data(&self, obj: Raw, f: &mut dyn FnMut(&str, Raw)) {
        // SAFETY: guaranteed by the caller.
        let (shape, slots) = unsafe { (dyn_shape(obj), dyn_slots(obj)) };
        self.shapes.each_prop(shape, false, &mut |name, p| {
            if let DynProp::Data(slot) = p {
                // SAFETY: a slot of the object.
                let value = unsafe { crate::runtime::array_get(slots, slot as i64) };
                f(name, value.unwrap_or(0));
            }
        });
    }

    /// Whether dynamic object `obj` has enumerable accessor properties.
    ///
    /// # Safety
    ///
    /// `obj` must be a live dynamic object of this heap.
    pub unsafe fn dyn_has_accessors(&self, obj: Raw) -> bool {
        // SAFETY: guaranteed by the caller.
        let shape = unsafe { dyn_shape(obj) };
        let mut found = false;
        self.shapes.each_prop(shape, false, &mut |_, p| {
            found |= !matches!(p, DynProp::Data(_));
        });
        found
    }

    /// The value of slot `key` of dynamic object `obj` (a data property,
    /// or an accessor's `#get:` / `#set:` slot), if it has it.
    ///
    /// # Safety
    ///
    /// `obj` must be a live dynamic object of this heap.
    pub unsafe fn dyn_slot_value(&self, obj: Raw, key: &str) -> Option<Raw> {
        // SAFETY: guaranteed by the caller.
        unsafe {
            let slot = self.shapes.slot(dyn_shape(obj), key)?;
            crate::runtime::array_get(dyn_slots(obj), slot as i64)
        }
    }

    /// Sets slot `key` of dynamic object `obj` to `value` (an `any`
    /// value), adding it when missing.
    ///
    /// # Safety
    ///
    /// `obj` must be a live dynamic object of this heap and `value` a valid
    /// reference value.
    pub unsafe fn dyn_put(
        &mut self,
        obj: Raw,
        key: &str,
        value: Raw,
    ) -> Result<(), crate::runtime::RuntimeError> {
        // SAFETY: guaranteed by the caller.
        unsafe {
            let shape = dyn_shape(obj);
            let slots = dyn_slots(obj);
            match self.shapes.slot(shape, key) {
                Some(slot) => {
                    crate::runtime::array::array_set_barriered(self, slots, slot, value);
                }
                None => {
                    let next = self.shapes.add(shape, key);
                    self.array_push(slots, value)?;
                    (*(obj as *mut crate::gc::ObjHeader)).aux = next;
                }
            }
            Ok(())
        }
    }

    /// Whether dynamic object `obj` marks property `key` with `mark`, such
    /// as [`HIDDEN_KEY`].
    ///
    /// # Safety
    ///
    /// `obj` must be a live dynamic object of this heap.
    pub unsafe fn dyn_marked(&self, obj: Raw, mark: &str, key: &str) -> bool {
        // SAFETY: guaranteed by the caller.
        let shape = unsafe { dyn_shape(obj) };
        !self.shapes.list[shape as usize].plain
            && self.shapes.slot(shape, &format!("{mark}{key}")).is_some()
    }

    /// Marks property `key` of dynamic object `obj` with `mark`, or not.
    ///
    /// # Safety
    ///
    /// `obj` must be a live dynamic object of this heap.
    pub unsafe fn dyn_mark(
        &mut self,
        obj: Raw,
        mark: &str,
        key: &str,
        marked: bool,
    ) -> Result<(), crate::runtime::RuntimeError> {
        // SAFETY: guaranteed by the caller.
        unsafe {
            if marked != self.dyn_marked(obj, mark, key) {
                let slot = format!("{mark}{key}");
                match marked {
                    true => self.dyn_put(obj, &slot, crate::runtime::NULL)?,
                    false => drop(self.dyn_delete(obj, &slot)),
                }
            }
            Ok(())
        }
    }

    /// Removes property `key` (data or accessor, and its marks) of dynamic
    /// object `obj`; whether it had it.
    ///
    /// # Safety
    ///
    /// `obj` must be a live dynamic object of this heap.
    pub unsafe fn dyn_delete(&mut self, obj: Raw, key: &str) -> bool {
        // SAFETY: guaranteed by the caller.
        unsafe {
            let shape = dyn_shape(obj);
            let gone: Vec<u32> = if self.shapes.list[shape as usize].plain {
                self.shapes.slot(shape, key).into_iter().collect()
            } else {
                let of = [GETTER_KEY, SETTER_KEY].iter().chain(&MARKS);
                let of = of.map(|prefix| format!("{prefix}{key}"));
                let names = std::iter::once(key.to_string()).chain(of);
                let slots = names.filter_map(|k| self.shapes.slot(shape, &k));
                slots.collect()
            };
            let Some(&first) = gone.iter().min() else {
                return false;
            };
            // (The properties before it stay where they are.)
            let keys = self.shapes.keys(shape)[first as usize..].to_vec();
            let slots = dyn_slots(obj);
            let mut next = self.shapes.first(shape, first);
            let mut kept = first;
            for (i, k) in (first..).zip(&keys) {
                if gone.contains(&i) {
                    continue;
                }
                next = self.shapes.add(next, k);
                let v = crate::runtime::array_get(slots, i as i64).unwrap_or(0);
                crate::runtime::array::array_set_barriered(self, slots, kept, v);
                kept += 1;
            }
            crate::runtime::array::array_truncate(slots, kept);
            (*(obj as *mut crate::gc::ObjHeader)).aux = next;
            true
        }
    }
}
