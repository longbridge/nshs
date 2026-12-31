//! What the items of a [`Table`](crate::mir::table::Table) have that is of any
//! length: slices and names, which are in the table's memory ([`Room`])
//! where the table decoded them, and otherwise in memory of their own.
//!
//! A program decodes thousands of items when it starts, and drops them soon
//! after. Were each slice a block of the allocator's, these would lie between
//! blocks that stay, whose pages the process then keeps.

use std::{alloc::Layout, cell::Cell, fmt, marker::PhantomData, mem::MaybeUninit, ptr::NonNull};

use serde::{de, Deserialize, Deserializer, Serialize, Serializer};

/// Memory given out piece by piece, and back only as a whole.
#[derive(Default)]
pub(crate) struct Room {
    /// Boxed slices of words, by their raw parts: what is given out points
    /// into them.
    blocks: Vec<NonNull<[MaybeUninit<u64>]>>,
    /// The words of the last block that are given out.
    used: usize,
}

// SAFETY: it owns its blocks.
unsafe impl Send for Room {}

impl Drop for Room {
    fn drop(&mut self) {
        for block in self.blocks.drain(..) {
            // SAFETY: made from a box in `take`; nothing uses it any more.
            drop(unsafe { Box::from_raw(block.as_ptr()) });
        }
    }
}

impl Room {
    /// Words of the first block; each is twice as large as the one before
    /// it, up to [`Self::MOST`].
    const FIRST: usize = 128;
    const MOST: usize = 2048;

    /// Memory for `layout`, as long as the room is there.
    pub fn take(&mut self, layout: Layout) -> NonNull<u8> {
        assert!(layout.align() <= align_of::<u64>());
        let words = layout.size().div_ceil(size_of::<u64>());
        let block = match self.blocks.last() {
            Some(last) if last.len() - self.used >= words => *last,
            last => {
                let next = last.map_or(0, |b| b.len() * 2);
                let next = next.clamp(Self::FIRST, Self::MOST).max(words);
                let block = NonNull::from(Box::leak(Box::new_uninit_slice(next)));
                self.blocks.push(block);
                self.used = 0;
                block
            }
        };
        // SAFETY: the block has that many words after those used.
        let at = unsafe { block.cast::<u64>().add(self.used) };
        self.used += words;
        at.cast()
    }

    /// Runs `f`, in which what is deserialized on this thread goes here.
    ///
    /// # Safety
    ///
    /// What `f` gives must be dropped, or never used again, before the room
    /// is.
    pub unsafe fn within<R>(&mut self, f: impl FnOnce() -> R) -> R {
        struct Before(Option<NonNull<Room>>);
        impl Drop for Before {
            fn drop(&mut self) {
                ROOM.set(self.0);
            }
        }
        let _before = Before(ROOM.replace(Some(NonNull::from(self))));
        f()
    }
}

thread_local! {
    /// Where to deserialize to ([`Room::within`]).
    static ROOM: Cell<Option<NonNull<Room>>> = const { Cell::new(None) };
}

/// Room for `n` items of `T`, if they are to go to one.
fn place<T>(n: usize) -> Option<NonNull<T>> {
    let mut room = ROOM.get()?;
    let layout = Layout::array::<T>(n).ok()?;
    // SAFETY: `Room::within` has it for as long as it is set, and this is
    // the only use of it now.
    Some(unsafe { room.as_mut() }.take(layout).cast())
}

/// A slice that a value has: a `Box<[T]>`, or a part of a room.
pub struct Items<T> {
    at: NonNull<T>,
    len: u32,
    /// Whether it is a box.
    owned: bool,
    _items: PhantomData<T>,
}

// SAFETY: it has its items as a box does.
unsafe impl<T: Send> Send for Items<T> {}
// SAFETY: as above.
unsafe impl<T: Sync> Sync for Items<T> {}

impl<T> Drop for Items<T> {
    fn drop(&mut self) {
        if self.owned {
            let items = NonNull::slice_from_raw_parts(self.at, self.len as usize);
            // SAFETY: made from a box in `From`.
            drop(unsafe { Box::from_raw(items.as_ptr()) });
        } else if std::mem::needs_drop::<T>() {
            // SAFETY: the items of a room are dropped with what has them.
            unsafe { std::ptr::drop_in_place(&mut **self) };
        }
    }
}

impl<T> std::ops::Deref for Items<T> {
    type Target = [T];
    #[inline]
    fn deref(&self) -> &[T] {
        // SAFETY: `len` items, there as long as this is.
        unsafe { std::slice::from_raw_parts(self.at.as_ptr(), self.len as usize) }
    }
}

impl<T> std::ops::DerefMut for Items<T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut [T] {
        // SAFETY: as above; nothing else has them.
        unsafe { std::slice::from_raw_parts_mut(self.at.as_ptr(), self.len as usize) }
    }
}

impl<T> From<Vec<T>> for Items<T> {
    fn from(items: Vec<T>) -> Self {
        let len = u32::try_from(items.len()).expect("a smaller program");
        let items = Box::into_raw(items.into_boxed_slice());
        Self {
            at: NonNull::new(items.cast()).expect("a box"),
            len,
            owned: true,
            _items: PhantomData,
        }
    }
}

impl<T> FromIterator<T> for Items<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        Vec::from_iter(items).into()
    }
}

impl<T> Default for Items<T> {
    fn default() -> Self {
        Vec::new().into()
    }
}

impl<T> Items<T> {
    /// `n` items, each made by `make`: in the room, where there is one.
    pub fn fill(n: usize, mut make: impl FnMut(usize) -> T) -> Self {
        let Some(at) = place::<T>(n) else {
            return (0..n).map(make).collect();
        };
        let mut items = Self {
            at,
            len: 0,
            owned: false,
            _items: PhantomData,
        };
        for i in 0..n {
            // SAFETY: there is room for `n`.
            unsafe { at.add(i).write(make(i)) };
            items.len += 1;
        }
        items
    }
}

impl<T: Clone> Clone for Items<T> {
    fn clone(&self) -> Self {
        self.to_vec().into()
    }
}

impl<T: PartialEq> PartialEq for Items<T> {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl<T: fmt::Debug> fmt::Debug for Items<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

impl<'a, T> IntoIterator for &'a Items<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<T: Serialize> Serialize for Items<T> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        (**self).serialize(s)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Items<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visitor<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> de::Visitor<'de> for Visitor<T> {
            type Value = Items<T>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a sequence")
            }
            fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Items<T>, A::Error> {
                // (Data that is not a program's may name any length.)
                let known = seq.size_hint().filter(|n| *n <= 1 << 16);
                let Some(at) = known.and_then(place::<T>) else {
                    let mut items = Vec::with_capacity(known.unwrap_or(0));
                    while let Some(item) = seq.next_element()? {
                        items.push(item);
                    }
                    return Ok(items.into());
                };
                let mut items = Items {
                    at,
                    len: 0,
                    owned: false,
                    _items: PhantomData,
                };
                let most = known.unwrap_or(0);
                while let Some(item) = seq.next_element()? {
                    if items.len as usize == most {
                        return Err(de::Error::custom("more items than were told of"));
                    }
                    // SAFETY: there is room for `most`.
                    unsafe { at.add(items.len as usize).write(item) };
                    items.len += 1;
                }
                Ok(items)
            }
        }
        d.deserialize_seq(Visitor(PhantomData))
    }
}

/// A string that a value has, as [`Items`].
#[derive(Clone, Default, PartialEq)]
pub struct Name(Items<u8>);

impl std::ops::Deref for Name {
    type Target = str;
    #[inline]
    fn deref(&self) -> &str {
        // SAFETY: it was made of a `str`.
        unsafe { std::str::from_utf8_unchecked(&self.0) }
    }
}

impl From<String> for Name {
    fn from(text: String) -> Self {
        Self(text.into_bytes().into())
    }
}

impl From<&str> for Name {
    fn from(text: &str) -> Self {
        text.to_owned().into()
    }
}

impl PartialEq<str> for Name {
    fn eq(&self, other: &str) -> bool {
        **self == *other
    }
}

impl PartialEq<&str> for Name {
    fn eq(&self, other: &&str) -> bool {
        **self == **other
    }
}

impl PartialEq<String> for Name {
    fn eq(&self, other: &String) -> bool {
        **self == **other
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt(f)
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(self)
    }
}

impl Serialize for Name {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self)
    }
}

impl<'de> Deserialize<'de> for Name {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visitor;
        impl de::Visitor<'_> for Visitor {
            type Value = Name;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a string")
            }
            fn visit_str<E: de::Error>(self, text: &str) -> Result<Name, E> {
                let Some(at) = place::<u8>(text.len()) else {
                    return Ok(text.into());
                };
                let len = u32::try_from(text.len()).map_err(E::custom)?;
                // SAFETY: there is room for it.
                unsafe { at.copy_from_nonoverlapping(NonNull::from(text).cast(), text.len()) };
                Ok(Name(Items {
                    at,
                    len,
                    owned: false,
                    _items: PhantomData,
                }))
            }
        }
        d.deserialize_str(Visitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mir::codec::{decode, encode};

    type Value = (Name, Items<(Name, u64)>, Items<u8>, Items<Items<u16>>);

    fn value() -> Value {
        (
            "n\u{e9}".into(),
            (0..500)
                .map(|i| (format!("f{i}").into(), i << 40))
                .collect(),
            Items::default(),
            vec![
                vec![1, 2, 3].into(),
                Items::default(),
                vec![u16::MAX].into(),
            ]
            .into(),
        )
    }

    #[test]
    fn what_is_decoded_in_a_room_is_there() {
        let mut bytes = Vec::new();
        encode(&value(), &mut bytes).unwrap();
        let read = || decode::<Value>(&bytes).unwrap().0;
        let mut room = Room::default();
        // SAFETY: dropped before the room is, below.
        let (a, b) = unsafe { (room.within(read), room.within(read)) };
        assert_eq!((&a, &b), (&value(), &value()));
        assert!([a.0 .0.owned, a.1.owned, a.1[0].0 .0.owned, a.3[0].owned]
            .iter()
            .all(|owned| !owned));
        // A copy has memory of its own, as what is decoded elsewhere has.
        let copy = a.1.clone();
        assert!(copy.owned && copy[7].0 .0.owned && read().1.owned);
        drop((a, b));
        drop(room);
        assert_eq!(copy, value().1);
    }

    #[test]
    fn a_failure_leaves_the_room_and_drops_what_was_read() {
        let mut bytes = Vec::new();
        encode(&vec!["one", "two"], &mut bytes).unwrap();
        bytes.pop();
        let mut room = Room::default();
        // SAFETY: nothing comes of it.
        assert!(unsafe { room.within(|| decode::<Items<Name>>(&bytes).is_err()) });
        assert!(ROOM.get().is_none());
        assert!(Items::from(vec![1u32]).owned);
    }

    #[test]
    fn rooms_grow() {
        let mut room = Room::default();
        let mut all = Vec::new();
        for n in [0, 1, 8, 5000, 3, 100_000, 7, 8000, 8000, 8000] {
            let at = room.take(Layout::array::<u8>(n).unwrap());
            // SAFETY: just taken.
            unsafe { at.write_bytes(all.len() as u8, n) };
            all.push((at, n));
        }
        for (i, (at, n)) in all.into_iter().enumerate() {
            // SAFETY: written above.
            let bytes = unsafe { std::slice::from_raw_parts(at.as_ptr(), n) };
            assert!(bytes.iter().all(|b| *b == i as u8));
        }
    }
}
