//! Sets and maps of the few things a pass knows of a place in a function.
//!
//! They are made, copied and compared for every block. Most have no or a few
//! entries: a sorted list is found in as fast as a hash map, and a copy made
//! over an old one takes no memory of its own.

/// A set, as a sorted list.
#[derive(Debug)]
pub(crate) struct SmallSet<T>(Vec<T>);

impl<T> Default for SmallSet<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T: Copy + Ord> SmallSet<T> {
    pub(crate) fn iter(&self) -> std::iter::Copied<std::slice::Iter<'_, T>> {
        self.0.iter().copied()
    }

    pub(crate) fn contains(&self, x: T) -> bool {
        self.0.binary_search(&x).is_ok()
    }

    pub(crate) fn insert(&mut self, x: T) {
        if let Err(at) = self.0.binary_search(&x) {
            self.0.insert(at, x);
        }
    }

    pub(crate) fn remove(&mut self, x: T) {
        if let Ok(at) = self.0.binary_search(&x) {
            self.0.remove(at);
        }
    }

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    pub(crate) fn retain(&mut self, mut keep: impl FnMut(T) -> bool) {
        self.0.retain(|&x| keep(x));
    }

    /// Adds what `make` returns for the entries there are.
    pub(crate) fn derive(&mut self, make: impl Fn(T) -> Option<T>) {
        let n = self.0.len();
        for i in 0..n {
            if let Some(x) = make(self.0[i]) {
                if self.0[..n].binary_search(&x).is_err() {
                    self.0.push(x);
                }
            }
        }
        if self.0.len() > n {
            self.0.sort_unstable();
            self.0.dedup();
        }
    }

    /// Keeps what `other` has too. Returns whether that is less.
    pub(crate) fn keep_shared(&mut self, other: &Self) -> bool {
        let before = self.0.len();
        self.0.retain(|&x| other.contains(x));
        self.0.len() != before
    }

    /// Becomes a copy of `other`, in the memory this has.
    pub(crate) fn copy_from(&mut self, other: &Self) {
        self.0.clear();
        self.0.extend_from_slice(&other.0);
    }
}

impl<T: Ord> FromIterator<T> for SmallSet<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        let mut list: Vec<T> = items.into_iter().collect();
        list.sort_unstable();
        list.dedup();
        Self(list)
    }
}

/// A map, as a list sorted by key.
#[derive(Debug)]
pub(crate) struct SmallMap<K, V>(Vec<(K, V)>);

impl<K, V> Default for SmallMap<K, V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<K: Copy + Ord, V: Copy> SmallMap<K, V> {
    fn find(&self, k: K) -> Result<usize, usize> {
        self.0.binary_search_by_key(&k, |e| e.0)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn get(&self, k: K) -> Option<V> {
        self.find(k).ok().map(|at| self.0[at].1)
    }

    pub(crate) fn insert(&mut self, k: K, v: V) {
        match self.find(k) {
            Ok(at) => self.0[at].1 = v,
            Err(at) => self.0.insert(at, (k, v)),
        }
    }

    pub(crate) fn remove(&mut self, k: K) {
        if let Ok(at) = self.find(k) {
            self.0.remove(at);
        }
    }

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    /// Returns whether any was dropped.
    pub(crate) fn retain(&mut self, mut keep: impl FnMut(K, V) -> bool) -> bool {
        let before = self.0.len();
        self.0.retain(|&(k, v)| keep(k, v));
        self.0.len() != before
    }

    /// Becomes a copy of `other`, in the memory this has.
    pub(crate) fn copy_from(&mut self, other: &Self) {
        self.0.clear();
        self.0.extend_from_slice(&other.0);
    }
}

#[cfg(test)]
mod tests {
    use super::{SmallMap, SmallSet};

    #[test]
    fn sets_stay_sorted() {
        let mut set: SmallSet<(u32, u32)> = [(3, 1), (1, 2), (3, 1)].into_iter().collect();
        set.insert((2, 2));
        set.insert((1, 2));
        assert_eq!(set.iter().collect::<Vec<_>>(), [(1, 2), (2, 2), (3, 1)]);
        set.derive(|(a, b)| (b == 2).then_some((0, a)));
        set.derive(|(a, _)| (a > 1).then_some((1, 2)));
        let all = [(0, 1), (0, 2), (1, 2), (2, 2), (3, 1)];
        assert_eq!(set.iter().collect::<Vec<_>>(), all);
        let mut other = SmallSet::default();
        other.copy_from(&set);
        other.remove((0, 2));
        other.remove((9, 9));
        assert!(set.keep_shared(&other) && !set.keep_shared(&other));
        assert!(!set.contains((0, 2)) && set.contains((3, 1)));
    }

    #[test]
    fn maps_stay_sorted() {
        let mut map = SmallMap::default();
        for (k, v) in [(5, 'a'), (1, 'b'), (3, 'c'), (1, 'd')] {
            map.insert(k, v);
        }
        assert_eq!(map.get(1), Some('d'));
        map.remove(3);
        assert_eq!((map.get(3), map.get(5)), (None, Some('a')));
        assert!(map.retain(|k, _| k > 1) && !map.is_empty());
    }
}
