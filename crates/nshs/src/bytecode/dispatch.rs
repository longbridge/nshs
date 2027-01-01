//! The method tables of a program, as native code reads them (see
//! `crate::runtime::native::VmCtx`); the interpreter reads the same.

use std::cmp::Reverse;

use crate::{
    diagnostics::map::HashMap,
    mir::{table::Words, Ifaces},
};

/// How classes implement interfaces: the itables of a program, as
/// [`Dispatch::new`] takes them.
#[derive(Default)]
pub struct ITables {
    /// Of each: its row (a class, or a built-in type: see
    /// `crate::mir::ITable::class`), its interface, and where its entries
    /// are.
    list: Vec<(u32, u32, u32)>,
    /// By interface, how many methods its itables list.
    methods: Vec<u32>,
    /// The entries, those of equal itables once: many classes implement an
    /// interface alike (the same fields at the same places).
    entries: Vec<u32>,
    places: HashMap<Vec<u32>, u32>,
}

impl ITables {
    /// Of a program of `n_ifaces` interfaces.
    pub fn new(n_ifaces: usize) -> Self {
        Self {
            methods: vec![0; n_ifaces],
            ..Self::default()
        }
    }

    /// Adds the itable of `row` for `iface`: the functions of its
    /// `n_methods` methods (as many in all itables of the interface), then
    /// its fields, as [`field_code`](crate::runtime::native::field_code)
    /// gives them (size 0: a property the class does not have, read and
    /// written by name).
    pub fn add(&mut self, row: u32, iface: u32, n_methods: usize, entries: &[u32]) {
        self.methods[iface as usize] = n_methods as u32;
        let place = match self.places.get(entries) {
            Some(&place) => place,
            None => {
                let place = self.entries.len() as u32;
                self.entries.extend_from_slice(entries);
                self.places.insert(entries.to_vec(), place);
                place
            }
        };
        self.list.push((row, iface, place));
    }
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Dispatch {
    /// `vtables[class * vt_stride + slot]`: the function of a method slot
    /// (`u32::MAX` past the end of a class's vtable). Never empty.
    pub vtables: Words,
    pub vt_stride: u32,
    /// By row, where its slots start (at least one row); then the slots of
    /// all rows, each of two words: its row, and where the entries of its
    /// itable are; then the entries of the itables (of each its methods,
    /// then its fields), those of equal ones once; then `u32::MAX`s for the
    /// free slots, as many as the longest itable has entries.
    pub itables: Words,
    n_rows: u32,
    /// Where the slot of an interface is among those of a row.
    pub ifaces: Ifaces,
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

    /// The place of field `i` ([`crate::runtime::native::field_code`]).
    #[inline]
    pub fn field(self, i: usize) -> u32 {
        self.entries[self.methods + i]
    }
}

impl Dispatch {
    /// The tables of classes with these `vtables`, and of `itables`, of
    /// `n_rows` rows (at least the classes).
    pub fn new(vtables: &[Vec<u32>], itables: &ITables, n_rows: usize) -> Self {
        let vt_stride = crate::mir::table_stride(vtables.iter().map(Vec::len));
        let mut vt = vec![u32::MAX; vtables.len().max(1) * vt_stride as usize];
        for (row, vtable) in vt.chunks_mut(vt_stride as usize).zip(vtables) {
            row[..vtable.len()].copy_from_slice(vtable);
        }

        let index = Index::new(n_rows, itables.methods.len(), &itables.list);
        let heads = n_rows.max(1);
        let mut words: Vec<u32> = (index.bases.iter())
            .map(|base| heads as u32 + base * 2)
            .collect();
        words.resize(heads, heads as u32);
        let first = heads + index.slots.len() * 2;
        let end = first + itables.entries.len();
        for &(row, place) in &index.slots {
            words.push(row);
            words.push(match row {
                Index::FREE => end as u32,
                _ => first as u32 + place,
            });
        }
        words.extend_from_slice(&itables.entries);
        let longest = itables.places.keys().map(Vec::len).max().unwrap_or(0);
        words.resize(end + longest.max(1), u32::MAX);
        let columns = index.columns.iter().zip(&itables.methods);
        Self {
            vtables: Words::new(vt),
            vt_stride,
            itables: Words::new(words),
            n_rows: n_rows as u32,
            ifaces: Ifaces::new(columns.map(|(column, methods)| [2 * column, *methods])),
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
        let [slot, methods] = self.ifaces.get(iface);
        let slot = (self.itables[row as usize] + slot) as usize;
        let [of, at] = self.itables[slot..slot + 2] else {
            return None;
        };
        (of == row).then(|| Entries {
            entries: &self.itables[at as usize..],
            methods: methods as usize,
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
    /// By interface, where it is after the start of a row ([`columns`]).
    columns: Vec<u32>,
    /// Row ([`Index::FREE`]: a free slot) and place of the itable (in bounds
    /// for every row and interface).
    slots: Vec<(u32, u32)>,
}

/// The order of `n_ifaces` interfaces in the slots of a row: those that the
/// same rows have next to each other. (Rows of the same interfaces far apart
/// hardly fit into each other's gaps: each would take about as many slots as
/// there are interfaces.)
///
/// It goes by the sets of interfaces that take the most slots: first those
/// of the first set, of these first those also in the second one, and so on.
fn columns(rows: &[Vec<(u32, u32)>], n_ifaces: usize) -> Vec<u32> {
    let mut sets: HashMap<Vec<u32>, usize> = HashMap::default();
    for row in rows {
        *(sets.entry(row.iter().map(|e| e.0).collect())).or_default() += row.len();
    }
    let mut sets: Vec<(Vec<u32>, usize)> = sets.into_iter().collect();
    sets.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    // By interface, a bit for each set it is in, the first the highest.
    let mut within = vec![0u64; n_ifaces];
    for (i, (set, _)) in sets.iter().take(64).enumerate() {
        for &iface in set {
            within[iface as usize] |= 1 << (63 - i);
        }
    }
    let mut order: Vec<usize> = (0..n_ifaces).collect();
    order.sort_by_key(|&i| Reverse(within[i]));
    let mut columns = vec![0; n_ifaces];
    for (&iface, column) in order.iter().zip(0..) {
        columns[iface] = column;
    }
    columns
}

impl Index {
    /// The row of a free slot.
    const FREE: u32 = u32::MAX;

    /// The index of `itables`: row, interface (below `n_ifaces`) and place.
    fn new(n_rows: usize, n_ifaces: usize, itables: &[(u32, u32, u32)]) -> Self {
        let mut rows: Vec<Vec<(u32, u32)>> = vec![Vec::new(); n_rows];
        for &(row, iface, place) in itables {
            rows[row as usize].push((iface, place));
        }
        rows.iter_mut().for_each(|row| row.sort_unstable());
        let columns = columns(&rows, n_ifaces);
        for row in &mut rows {
            for (at, _) in row.iter_mut() {
                *at = columns[*at as usize];
            }
            row.sort_unstable();
        }
        // The rows of most entries first: the others fill the gaps.
        let mut order: Vec<usize> = (0..n_rows).filter(|&r| !rows[r].is_empty()).collect();
        order.sort_by_key(|&r| Reverse(rows[r].len()));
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
            let row = &rows[r];
            while free.get(first_free) == Some(&0) {
                first_free += 1;
            }
            let set: Vec<u32> = row.iter().map(|e| e.0).collect();
            let mut base = (first_free * 64).saturating_sub(row[0].0 as usize);
            base = base.max(same.get(&set).copied().unwrap_or(0));
            // The starts, of the 64 from `base` on, where every entry falls
            // on a free slot.
            let fits = loop {
                let mut fits = u64::MAX;
                for e in row {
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
            same.insert(set, base);
            let end = base + row[row.len() - 1].0 as usize + 1;
            if slots.len() < end {
                slots.resize(end, (Self::FREE, 0));
                free.resize(end.div_ceil(64), u64::MAX);
            }
            for &(column, place) in row {
                let at = base + column as usize;
                slots[at] = (r as u32, place);
                free[at / 64] &= !(1 << (at % 64));
            }
            bases[r] = base as u32;
        }
        // (Any interface of any row is within the slots.)
        let last = bases.iter().max().map_or(0, |&b| b as usize);
        slots.resize(slots.len().max(last + n_ifaces), (Self::FREE, 0));
        Self {
            bases,
            columns,
            slots,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::native::field_code;

    #[test]
    fn finds_what_was_put_in() {
        let n = 37;
        let has =
            |r: u32, i: u32| !r.is_multiple_of(5) && (r * 7 + i * 13).is_multiple_of(r % 9 + 2);
        let mut itables = ITables::new(n as usize);
        for (r, i) in (0..50).flat_map(|r| (0..n).map(move |i| (r, i))) {
            if has(r, i) {
                let methods = (0..i % 3).map(|m| r * n + i + m);
                let fields = [field_code(r as u16, 8, i % 2 == 0), u32::MAX];
                let entries: Vec<u32> = methods.chain(fields).collect();
                itables.add(r, i, i as usize % 3, &entries);
            }
        }
        let vtables: Vec<Vec<u32>> = (0..40)
            .map(|c| (0..c % 6).map(|s| c + s).collect())
            .collect();
        let tables = Dispatch::new(&vtables, &itables, 50);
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
        let n_itables = itables.list.len();
        // (Few slots are free.)
        assert!(tables.itables.len() - itables.entries.len() < n_itables * 3 + 150);
        let empty = Dispatch::new(&[], &ITables::default(), 0);
        assert_eq!((empty.vtables.is_empty(), empty.itables.len()), (false, 2));
        assert!(empty.itable(0, 0).is_none());
    }
    /// Equal itables take their entries once, and rows of the same
    /// interfaces few slots, however far apart these are.
    #[test]
    fn rows_alike_take_little_room() {
        let mut itables = ITables::new(1000);
        for row in 0..100 {
            for i in 0..20 {
                // (No two of the same distance: 0, 1, 4, 9 …)
                itables.add(row, i * i, 1, &[i, 7]);
            }
        }
        let tables = Dispatch::new(&[], &itables, 100);
        let (heads, slots) = (100, (100 * 20 + 1000) * 2);
        assert!(tables.itables.len() <= heads + slots + 20 * 2 + 2);
        for (row, i) in (0..100).flat_map(|r| (0..20).map(move |i| (r, i))) {
            let t = tables.itable(row, i * i).unwrap();
            assert_eq!((t.method(0), t.field(0)), (i, 7));
            assert!(tables.itable(row, i * i + 2).is_none());
        }
    }
}
