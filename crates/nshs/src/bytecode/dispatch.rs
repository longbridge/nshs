//! The method tables of a program, as native code reads them (see
//! `crate::runtime::native::VmCtx`); the interpreter reads the same.

use crate::{diagnostics::map::HashMap, mir::table::Words, runtime::native::field_code};

/// How a class implements an interface: an itable's entries.
#[derive(Debug, Clone, PartialEq)]
pub struct ITable {
    /// A class, or a built-in type (`crate::mir::ITable::class`).
    pub row: u32,
    pub iface: u32,
    pub methods: Vec<u32>,
    /// Offset, size in bytes, and whether it is a reference, of each field
    /// (size 0: a property the class does not have, read and written by
    /// name).
    pub fields: Vec<(u16, u8, bool)>,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Dispatch {
    /// `vtables[class * vt_stride + slot]`: the function of a method slot
    /// (`u32::MAX` past the end of a class's vtable). Never empty.
    pub vtables: Words,
    pub vt_stride: u32,
    /// By row, where its slots start (at least one row); then the slots of
    /// all rows, each of two words: its row, and where the entries of its
    /// itable are; then the entries, itable after itable (its methods, then
    /// its fields as [`field_code`]); then `u32::MAX`s for the free slots,
    /// as many as the longest itable has entries.
    pub itables: Words,
    n_rows: u32,
    /// By interface, how many methods come before the fields in its itables
    /// (which list the same).
    pub iface_methods: Words,
}

/// The entries of the itable of a row for an interface.
#[derive(Clone, Copy)]
pub struct Entries<'a> {
    entries: &'a [u32],
    methods: usize,
}

impl Entries<'_> {
    /// The function implementing method `i`.
    #[inline]
    pub fn method(self, i: usize) -> u32 {
        self.entries[i]
    }

    /// The place of field `i` ([`field_code`]).
    #[inline]
    pub fn field(self, i: usize) -> u32 {
        self.entries[self.methods + i]
    }
}

impl Dispatch {
    /// The tables of classes with these `vtables`, and of `itables`, of
    /// `n_rows` rows (at least the classes) and `n_ifaces` interfaces.
    pub fn new(vtables: &[Vec<u32>], itables: &[ITable], n_rows: usize, n_ifaces: usize) -> Self {
        let vt_stride = crate::mir::table_stride(vtables.iter().map(Vec::len));
        let mut vt = vec![u32::MAX; vtables.len().max(1) * vt_stride as usize];
        for (row, vtable) in vt.chunks_mut(vt_stride as usize).zip(vtables) {
            row[..vtable.len()].copy_from_slice(vtable);
        }
        let mut iface_methods = vec![0; n_ifaces];
        for t in itables {
            iface_methods[t.iface as usize] = t.methods.len() as u32;
        }

        let numbers = itables.iter().zip(0..).map(|(t, i)| (t.row, t.iface, i));
        let index = Index::new(n_rows, n_ifaces, numbers);
        let heads = n_rows.max(1);
        let len = |t: &ITable| t.methods.len() + t.fields.len();
        let mut words: Vec<u32> = (index.bases.iter())
            .map(|base| heads as u32 + base * 2)
            .collect();
        words.resize(heads, heads as u32);
        let mut at = heads + index.slots.len() * 2;
        let mut places = Vec::with_capacity(itables.len());
        for t in itables {
            places.push(at as u32);
            at += len(t);
        }
        for &(row, itable) in &index.slots {
            words.push(row);
            words.push(match row {
                Index::FREE => at as u32,
                _ => places[itable as usize],
            });
        }
        for t in itables {
            words.extend_from_slice(&t.methods);
            words.extend(
                (t.fields.iter()).map(|&(off, size, is_ref)| field_code(off, size, is_ref)),
            );
        }
        let longest = itables.iter().map(len).max().unwrap_or(0).max(1);
        words.resize(at + longest, u32::MAX);
        Self {
            vtables: Words::new(vt),
            vt_stride,
            itables: Words::new(words),
            n_rows: n_rows as u32,
            iface_methods: Words::new(iface_methods),
        }
    }

    /// The function of method slot `slot` of `class`.
    #[inline]
    pub fn vtable(&self, class: u32, slot: u32) -> u32 {
        self.vtables[(class * self.vt_stride + slot) as usize]
    }

    /// [`Dispatch::vtable`].
    ///
    /// # Safety
    ///
    /// `class` must have such a slot.
    #[inline]
    pub unsafe fn vtable_unchecked(&self, class: u32, slot: u32) -> u32 {
        // SAFETY: guaranteed by the caller.
        unsafe { *(self.vtables).get_unchecked((class * self.vt_stride + slot) as usize) }
    }

    /// The itable of `row` for interface `iface` (one of the program).
    #[inline]
    pub fn itable(&self, row: u32, iface: u32) -> Option<Entries<'_>> {
        if row >= self.n_rows {
            return None;
        }
        let slot = (self.itables[row as usize] + 2 * iface) as usize;
        let [of, at] = self.itables[slot..slot + 2] else {
            return None;
        };
        (of == row).then(|| Entries {
            entries: &self.itables[at as usize..],
            methods: self.iface_methods[iface as usize] as usize,
        })
    }
}

/// Which itable a row has for an interface: a sparse table (a program of
/// thousands of classes and interfaces has an itable for few of the pairs).
/// The rows share one array of slots, each moved along to where its entries
/// fall on slots the others leave free; a slot names its row.
struct Index {
    /// By row, where it starts.
    bases: Vec<u32>,
    /// Row and itable ([`Index::FREE`]: a free slot), that of interface `i`
    /// of a row `i` after its start (in bounds for every row and interface).
    slots: Vec<(u32, u32)>,
}

impl Index {
    /// The row of a free slot.
    const FREE: u32 = u32::MAX;

    /// The index of `entries`: row, interface (below `n_ifaces`) and
    /// itable.
    fn new(
        n_rows: usize,
        n_ifaces: usize,
        entries: impl IntoIterator<Item = (u32, u32, u32)>,
    ) -> Self {
        let mut rows: Vec<Vec<(u32, u32)>> = vec![Vec::new(); n_rows];
        for (row, iface, itable) in entries {
            rows[row as usize].push((iface, itable));
        }
        // The rows of most entries first: the others fill the gaps.
        let mut order: Vec<usize> = (0..n_rows).filter(|&r| !rows[r].is_empty()).collect();
        order.sort_by_key(|&r| std::cmp::Reverse(rows[r].len()));
        let mut bases = vec![0; n_rows];
        let mut slots: Vec<(u32, u32)> = Vec::new();
        // The free slots, a bit each (all of those past the end are).
        let mut free: Vec<u64> = Vec::new();
        // 64 slots from `at` on.
        let window = |free: &[u64], at: usize| {
            let word = |i: usize| free.get(i).copied().unwrap_or(u64::MAX);
            match at % 64 {
                0 => word(at / 64),
                by => word(at / 64) >> by | word(at / 64 + 1) << (64 - by),
            }
        };
        // (The words before it have no free slot.)
        let mut first_free = 0;
        // Where a row of the same interfaces starts: none can before it.
        let mut same: HashMap<Vec<u32>, usize> = HashMap::default();
        for r in order {
            let row = &mut rows[r];
            row.sort_unstable();
            while free.get(first_free) == Some(&0) {
                first_free += 1;
            }
            let ifaces: Vec<u32> = row.iter().map(|e| e.0).collect();
            let mut base = (first_free * 64).saturating_sub(row[0].0 as usize);
            base = base.max(same.get(&ifaces).copied().unwrap_or(0));
            // The starts, of the 64 from `base` on, where every entry falls
            // on a free slot.
            let fits = loop {
                let mut fits = u64::MAX;
                for e in row.iter() {
                    fits &= window(&free, base + e.0 as usize);
                    if fits == 0 {
                        break;
                    }
                }
                if fits != 0 {
                    break fits;
                }
                base += 64;
            };
            base += fits.trailing_zeros() as usize;
            same.insert(ifaces, base);
            let end = base + row[row.len() - 1].0 as usize + 1;
            if slots.len() < end {
                slots.resize(end, (Self::FREE, 0));
                free.resize(end.div_ceil(64), u64::MAX);
            }
            for &(iface, itable) in row.iter() {
                let at = base + iface as usize;
                slots[at] = (r as u32, itable);
                free[at / 64] &= !(1 << (at % 64));
            }
            bases[r] = base as u32;
        }
        // (Any interface of any row is within the slots.)
        let last = bases.iter().max().map_or(0, |&b| b as usize);
        slots.resize(slots.len().max(last + n_ifaces), (Self::FREE, 0));
        Self { bases, slots }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_was_put_in() {
        let n = 37;
        let has =
            |r: u32, i: u32| !r.is_multiple_of(5) && (r * 7 + i * 13).is_multiple_of(r % 9 + 2);
        let itables: Vec<ITable> = (0..50)
            .flat_map(|r| (0..n).map(move |i| (r, i)))
            .filter(|&(r, i)| has(r, i))
            .map(|(row, iface)| ITable {
                row,
                iface,
                methods: (0..iface % 3).map(|m| row * n + iface + m).collect(),
                fields: vec![(row as u16, 8, iface % 2 == 0), (0, 0, false)],
            })
            .collect();
        let vtables: Vec<Vec<u32>> = (0..40)
            .map(|c| (0..c % 6).map(|s| c + s).collect())
            .collect();
        let tables = Dispatch::new(&vtables, &itables, 50, n as usize);
        for r in 0..50 {
            for i in 0..n {
                let found = tables.itable(r, i);
                assert_eq!(found.is_some(), has(r, i), "{r} {i}");
                let Some(t) = found else { continue };
                for m in 0..i % 3 {
                    assert_eq!(t.method(m as usize), r * n + i + m);
                }
                assert_eq!(t.field(0), field_code(r as u16, 8, i % 2 == 0));
                assert_eq!(t.field(1), u32::MAX);
            }
        }
        assert!(tables.itable(50, 0).is_none());
        for c in 0..40 {
            for s in 0..tables.vt_stride {
                let want = if s < c % 6 { c + s } else { u32::MAX };
                assert_eq!(tables.vtable(c, s), want);
            }
        }
        // (Few slots are free.)
        let entries: usize = itables.iter().map(|t| t.methods.len() + 2).sum();
        assert!(tables.itables.len() - entries < itables.len() * 3 + 150);
        let empty = Dispatch::new(&[], &[], 0, 0);
        assert_eq!((empty.vtables.is_empty(), empty.itables.len()), (false, 2));
        assert!(empty.itable(0, 0).is_none());
    }
}
