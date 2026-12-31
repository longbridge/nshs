//! Which declared fields of an object are its own properties, and in what
//! order. The objects of one class share a layout, but JavaScript objects
//! have the properties their literal gave them, in its order, and not the
//! optional ones it left out. An object whose own properties are not all of
//! its class's fields in their order has the number of their list in the
//! free bits of its header.

pub use crate::hir::OWN_IF_DEFINED;
use crate::{
    diagnostics::map::HashMap,
    mir::ElemKind,
    runtime::{aux_of, missing_value, Heap, Raw, EXT_BIT},
};

/// In a list of own properties: a property of the object's dynamic area is
/// there, the next of them in their order (those left over come last).
pub const OWN_ADDED: u32 = 1 << 30;

/// The lists of a program, each with the number of its entries up to the
/// last without [`OWN_IF_DEFINED`] before them.
pub trait ProgramLists: Send + Sync {
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
    fn get(&self, i: usize) -> &[u32];
}

/// `list` as [`ProgramLists`] have it.
pub fn with_split(list: &[u32]) -> Box<[u32]> {
    let last = list.iter().rposition(|e| e & OWN_IF_DEFINED == 0);
    let split = last.map_or(0, |i| i as u32 + 1);
    std::iter::once(split).chain(list.iter().copied()).collect()
}

/// The lists of a heap. Number 0: all fields of the class in its order;
/// then those of the program, and those made since.
#[derive(Default)]
pub struct OwnLists {
    program: Option<Box<dyn ProgramLists>>,
    more: Vec<Box<[u32]>>,
    /// Their numbers, by a hash of each (made when a list is looked for).
    index: Option<HashMap<u64, u32>>,
    hasher: foldhash::fast::RandomState,
    /// What is known by the names (a text of the program), the type of the
    /// objects and their list.
    names: HashMap<(Raw, u32, u32), OwnKnown>,
    /// What a literal with spreads is made of: its type, the texts saying
    /// how it is written and the types and lists of the objects spread in it;
    /// for those `None` is known of, also which fields of these are defined.
    spreads: HashMap<Box<[u64]>, Option<OwnSpread>>,
    /// The list after a field is written, by the number of the one before,
    /// the field and whether the object had it.
    written: HashMap<(u32, u32, bool), u32>,
    /// Of `names`, those last asked for that [`OwnKnown::Are`], each at
    /// [`alike_at`].
    alike: Vec<Alike>,
    /// Of lists, the types of the objects and the names (texts of the
    /// program) of fields: some that are in the list whatever they hold.
    certain: Vec<(u32, u32, Raw)>,
}

/// Objects whose own properties are `names`, unless one of `fields` is
/// `undefined`.
#[derive(Clone, Default)]
struct Alike {
    /// The header they all have: their type and their list.
    header: u64,
    names: Raw,
    /// The offset of each, whether it is a byte, and its `undefined`.
    fields: Box<[(u32, bool, Raw)]>,
}

/// How many [`OwnLists::alike`] keeps.
const ALIKE: usize = 64;

/// Where it keeps those of a header and names.
fn alike_at(header: u64, names: Raw) -> usize {
    ((header ^ header >> 32 ^ names >> 4) as usize) % ALIKE
}

/// The header of `obj`: its type, its list and [`EXT_BIT`].
///
/// # Safety
///
/// `obj` must be a live object.
unsafe fn header_of(obj: Raw) -> u64 {
    // SAFETY: guaranteed by the caller; the header has 8 bytes.
    unsafe { (obj as *const u64).read() }
}

/// How many [`OwnLists::certain`] keeps.
const CERTAIN: usize = 64;

/// Where it keeps those of a list and a name.
fn certain_at(list: u32, name: Raw) -> usize {
    (list as usize ^ (name >> 4) as usize) % CERTAIN
}

/// The properties of an object made of others.
pub struct OwnSpread {
    /// The number of its list.
    pub list: u32,
    /// The fields that are none.
    pub none: Box<[u32]>,
}

/// What `Intrinsic::AnyOwnAre` found of the objects of a class with a list
/// of own properties.
pub enum OwnKnown {
    /// Their properties are the names, unless one of these fields is
    /// `undefined`.
    Are(Box<[u32]>),
    AreNot,
    /// It depends on the object.
    Unknown,
}

impl std::fmt::Debug for OwnLists {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} lists", self.len())
    }
}

impl OwnLists {
    pub fn new(program: Box<dyn ProgramLists>) -> Self {
        Self {
            program: Some(program),
            ..Self::default()
        }
    }

    fn of_program(&self) -> usize {
        self.program.as_ref().map_or(0, |p| p.len())
    }

    fn len(&self) -> usize {
        self.of_program() + self.more.len()
    }

    /// List number `n` (from 1), and the number of its entries up to the
    /// last without [`OWN_IF_DEFINED`].
    fn get(&self, n: u32) -> (&[u32], usize) {
        let i = n as usize - 1;
        let list = match &self.program {
            Some(p) if i < p.len() => p.get(i),
            _ => &self.more[i - self.of_program()],
        };
        (&list[1..], list[0] as usize)
    }

    /// List number `n` (from 1).
    pub fn list(&self, n: u32) -> &[u32] {
        self.get(n).0
    }

    /// The number of `list`.
    pub fn number(&mut self, list: &[u32]) -> u32 {
        if self.index.is_none() {
            let mut index = HashMap::default();
            for n in 1..=self.len() as u32 {
                if let Err(place) = self.find(&index, self.list(n)) {
                    index.insert(place, n);
                }
            }
            self.index = Some(index);
        }
        let index = self.index.as_ref().expect("made above");
        let place = match self.find(index, list) {
            Ok(n) => return n,
            Err(place) => place,
        };
        self.more.push(with_split(list));
        let n = self.len() as u32;
        self.index.as_mut().expect("made above").insert(place, n);
        n
    }

    /// The number of list `from` once `field` is written, which the object
    /// had (`there`: it is not `undefined`) or not.
    pub fn after_write(&mut self, from: u32, field: u32, there: bool) -> u32 {
        if let Some(&to) = self.written.get(&(from, field, there)) {
            return to;
        }
        let mut list = self.list(from).to_vec();
        let at = list.iter().position(|e| e & !OWN_IF_DEFINED == field);
        match at {
            Some(i) if list[i] == field || there => list[i] = field,
            _ => {
                if let Some(i) = at {
                    list.remove(i);
                }
                list.push(field);
            }
        }
        let to = self.number(&list);
        self.written.insert((from, field, there), to);
        to
    }

    /// Whether field `name` of objects of type `of` is known to be in
    /// `list`, whatever it holds.
    pub fn has_certainly(&self, list: u32, of: u32, name: Raw) -> bool {
        self.certain.get(certain_at(list, name)) == Some(&(list, of, name))
    }

    pub fn set_certainly(&mut self, list: u32, of: u32, name: Raw) {
        self.certain.resize(CERTAIN, (0, 0, 0));
        self.certain[certain_at(list, name)] = (list, of, name);
    }

    /// The number of `list` in `index`, or where to put it.
    fn find(&self, index: &HashMap<u64, u32>, list: &[u32]) -> Result<u32, u64> {
        use std::hash::BuildHasher;
        let mut place = self.hasher.hash_one(list);
        while let Some(&n) = index.get(&place) {
            if self.list(n) == list {
                return Ok(n);
            }
            place = place.wrapping_add(1);
        }
        Err(place)
    }
}

impl Heap {
    /// See [`OwnKnown`].
    pub(crate) fn own_names(&mut self) -> &mut HashMap<(Raw, u32, u32), OwnKnown> {
        &mut self.own_lists.names
    }

    pub(crate) fn own_spreads(&mut self) -> &mut HashMap<Box<[u64]>, Option<OwnSpread>> {
        &mut self.own_lists.spreads
    }

    /// Whether the own properties of `obj` are `names`, when that is known
    /// of objects like it (see [`Heap::note_alike`]).
    ///
    /// # Safety
    ///
    /// `obj` must be a live object of this heap.
    pub(crate) unsafe fn own_are(&self, obj: Raw, names: Raw) -> Option<bool> {
        // SAFETY: guaranteed by the caller; objects of that header have the
        // fields.
        unsafe {
            let header = header_of(obj);
            let known = self.own_lists.alike.get(alike_at(header, names))?;
            (known.header == header && known.names == names).then(|| {
                known.fields.iter().all(|&(offset, byte, undefined)| {
                    let at = obj as usize + offset as usize;
                    undefined
                        != match byte {
                            true => u64::from((at as *const u8).read()),
                            false => (at as *const u64).read(),
                        }
                })
            })
        }
    }

    /// Notes that the own properties of objects like `obj` are `names`,
    /// unless one of `fields` is `undefined`: the offset of each and its
    /// kind.
    ///
    /// # Safety
    ///
    /// `obj` must be a live object of this heap, an instance of a class with
    /// these fields that has no dynamic area.
    pub(crate) unsafe fn note_alike(
        &mut self,
        obj: Raw,
        names: Raw,
        fields: impl Iterator<Item = (u32, ElemKind)>,
    ) {
        // SAFETY: guaranteed by the caller.
        let header = unsafe { header_of(obj) };
        let field = |(offset, elem): (u32, ElemKind)| {
            let undefined = missing_value(elem.prim_tag(), false)?;
            Some((offset, elem == ElemKind::Bool, undefined))
        };
        let alike = &mut self.own_lists.alike;
        alike.resize(ALIKE, Alike::default());
        alike[alike_at(header, names)] = Alike {
            header,
            names,
            fields: fields.filter_map(field).collect(),
        };
    }

    /// The list of the own properties of `obj` among the fields of its
    /// class: field numbers, with [`OWN_IF_DEFINED`]; fields that are not in it
    /// are properties (after those) when they are not `undefined`. `None`:
    /// all fields, in their order.
    ///
    /// # Safety
    ///
    /// `obj` must be a live class instance of this heap.
    pub unsafe fn own_list(&self, obj: Raw) -> Option<&[u32]> {
        // SAFETY: guaranteed by the caller.
        unsafe { self.own_list_and_split(obj) }.map(|(list, _)| list)
    }

    /// [`Heap::own_list`], and the number of its entries before those that
    /// end it which are properties only when they are not `undefined` (a
    /// literal of a type with a hundred optional properties omits most).
    ///
    /// # Safety
    ///
    /// As for [`Heap::own_list`].
    pub unsafe fn own_list_and_split(&self, obj: Raw) -> Option<(&[u32], usize)> {
        // SAFETY: guaranteed by the caller.
        unsafe { self.own_list_number(obj) }.map(|n| self.own_lists.get(n))
    }

    /// The number of [`Heap::own_list`].
    ///
    /// # Safety
    ///
    /// As for [`Heap::own_list`].
    pub unsafe fn own_list_number(&self, obj: Raw) -> Option<u32> {
        // SAFETY: guaranteed by the caller.
        let n = unsafe { aux_of(obj) } & !EXT_BIT;
        (n != 0).then_some(n)
    }

    /// The number of `list`.
    pub(crate) fn own_list_of(&mut self, list: &[u32]) -> u32 {
        self.own_lists.number(list)
    }

    /// Makes `list` the list of the own properties of `obj`.
    ///
    /// # Safety
    ///
    /// As for [`Heap::own_list`].
    pub unsafe fn set_own_list(&mut self, obj: Raw, list: &[u32]) {
        let n = self.own_lists.number(list);
        // SAFETY: guaranteed by the caller.
        unsafe { self.set_own_list_number(obj, n) };
    }

    /// Makes list number `n` that of the own properties of `obj`.
    ///
    /// # Safety
    ///
    /// As for [`Heap::own_list`].
    #[inline]
    pub unsafe fn set_own_list_number(&self, obj: Raw, n: u32) {
        // SAFETY: guaranteed by the caller.
        unsafe {
            let header = obj as *mut crate::gc::ObjHeader;
            (*header).aux = (*header).aux & EXT_BIT | n;
        }
    }
}
