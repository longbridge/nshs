//! What reads of properties by computed names (`props[key]`) found: a class
//! has its fields in a list, and code that reads one name after another of
//! many objects would go through it each time.

use crate::runtime::Raw;

const ENTRIES: usize = 256;

#[derive(Clone, Copy, Default)]
struct Entry {
    ty: u32,
    /// The collections there had been. (The name may be another string at
    /// the same address after one.)
    since: u32,
    key: Raw,
    found: u32,
}

/// By the class and the address of the name.
#[derive(Default)]
pub(crate) struct KeyedReads {
    /// Empty until something is kept.
    entries: Vec<Entry>,
}

fn index(ty: u32, key: Raw) -> usize {
    ((key >> 4) as usize ^ (key >> 12) as usize ^ (ty as usize * 31)) % ENTRIES
}

impl KeyedReads {
    #[inline]
    pub fn get(&self, since: u32, ty: u32, key: Raw) -> Option<u32> {
        let e = self.entries.get(index(ty, key))?;
        (e.key == key && e.ty == ty && e.since == since).then_some(e.found)
    }

    pub fn keep(&mut self, since: u32, ty: u32, key: Raw, found: u32) {
        if self.entries.is_empty() {
            self.entries = vec![Entry::default(); ENTRIES];
        }
        self.entries[index(ty, key)] = Entry {
            ty,
            since,
            key,
            found,
        };
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}
