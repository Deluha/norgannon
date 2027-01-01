//! Sorting, in one place.
//!
//! The standard library writes its sort anew for each type, which makes it fast and the program
//! large. The page has to download that program: docs/page.md section 9 allows it 200 KB, and the
//! sorts alone were a tenth of it. So in the page all of them share one. Both give the same order:
//! `order` is for things of which no two are equal, or equal ones are the same, and `order_stably`
//! leaves equal ones as they stood.

use core::cmp::Ordering;
use core::ops::Range;

pub trait Sort<T> {
    fn order(&mut self)
    where
        T: Ord;
    fn order_by(&mut self, by: impl FnMut(&T, &T) -> Ordering);
    fn order_by_key<K: Ord>(&mut self, key: impl FnMut(&T) -> K);
    fn order_stably_by(&mut self, by: impl FnMut(&T, &T) -> Ordering);
    fn order_stably_by_key<K: Ord>(&mut self, key: impl FnMut(&T) -> K);
    /// Puts into these places what belongs there. What belongs before them stands before them, and the
    /// rest behind, in any order.
    fn order_part_by(&mut self, part: Range<usize>, by: impl FnMut(&T, &T) -> Ordering);
}

#[cfg(not(target_arch = "wasm32"))]
impl<T> Sort<T> for [T] {
    fn order(&mut self)
    where
        T: Ord,
    {
        self.sort_unstable();
    }

    fn order_by(&mut self, by: impl FnMut(&T, &T) -> Ordering) {
        self.sort_unstable_by(by);
    }

    fn order_by_key<K: Ord>(&mut self, key: impl FnMut(&T) -> K) {
        self.sort_unstable_by_key(key);
    }

    fn order_stably_by(&mut self, by: impl FnMut(&T, &T) -> Ordering) {
        self.sort_by(by);
    }

    fn order_stably_by_key<K: Ord>(&mut self, key: impl FnMut(&T) -> K) {
        self.sort_by_key(key);
    }

    fn order_part_by(&mut self, part: Range<usize>, mut by: impl FnMut(&T, &T) -> Ordering) {
        let Range { start, end } = part;
        if end < self.len() {
            self.select_nth_unstable_by(end, &mut by);
        }
        let end = end.min(self.len());
        if 0 < start && start < end {
            self[..end].select_nth_unstable_by(start, &mut by);
        }
        self[start.min(end)..end].sort_unstable_by(by);
    }
}

#[cfg(target_arch = "wasm32")]
impl<T> Sort<T> for [T] {
    fn order(&mut self)
    where
        T: Ord,
    {
        let order = shared::order(self.len(), &mut |a, b| self[a] < self[b]);
        shared::place(order, &mut |a, b| self.swap(a, b));
    }

    fn order_by(&mut self, mut by: impl FnMut(&T, &T) -> Ordering) {
        let order = shared::order(self.len(), &mut |a, b| by(&self[a], &self[b]).is_lt());
        shared::place(order, &mut |a, b| self.swap(a, b));
    }

    fn order_by_key<K: Ord>(&mut self, mut key: impl FnMut(&T) -> K) {
        let order = shared::order(self.len(), &mut |a, b| key(&self[a]) < key(&self[b]));
        shared::place(order, &mut |a, b| self.swap(a, b));
    }

    fn order_stably_by(&mut self, by: impl FnMut(&T, &T) -> Ordering) {
        self.order_by(by);
    }

    fn order_stably_by_key<K: Ord>(&mut self, key: impl FnMut(&T) -> K) {
        self.order_by_key(key);
    }

    fn order_part_by(&mut self, _: Range<usize>, by: impl FnMut(&T, &T) -> Ordering) {
        self.order_by(by);
    }
}

/// One sort for everything. It knows things only by their positions.
#[cfg(any(test, target_arch = "wasm32"))]
mod shared {
    use alloc::vec::Vec;

    /// The positions in the order in which the things there belong, or none if all stand right.
    /// `less` says whether the first of two belongs before the second. Equal ones stay as they stood.
    #[inline(never)]
    pub fn order(count: usize, less: &mut dyn FnMut(usize, usize) -> bool) -> Vec<u32> {
        if (1..count).all(|at| !less(at, at - 1)) {
            return Vec::new();
        }
        let mut from: Vec<u32> = (0..count as u32).collect();
        let mut to = from.clone();
        // Runs that are in order are merged two by two.
        let mut width = 1;
        while width < count {
            for start in (0..count).step_by(2 * width) {
                let (middle, end) = ((start + width).min(count), (start + 2 * width).min(count));
                let is_right =
                    middle == end || !less(from[middle] as usize, from[middle - 1] as usize);
                if is_right {
                    to[start..end].copy_from_slice(&from[start..end]);
                    continue;
                }
                let (mut left, mut right) = (start, middle);
                for place in &mut to[start..end] {
                    let takes_right = left == middle
                        || (right < end && less(from[right] as usize, from[left] as usize));
                    let next = if takes_right { &mut right } else { &mut left };
                    *place = from[*next];
                    *next += 1;
                }
            }
            core::mem::swap(&mut from, &mut to);
            width *= 2;
        }
        from
    }

    /// Moves everything to where it belongs, by changing places two by two.
    #[inline(never)]
    pub fn place(mut order: Vec<u32>, swap: &mut dyn FnMut(usize, usize)) {
        for start in 0..order.len() {
            let mut at = start;
            loop {
                let from = core::mem::replace(&mut order[at], at as u32) as usize;
                if from == start {
                    break;
                }
                swap(at, from);
                at = from;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec::Vec;

    use super::{Sort, shared};
    use crate::hash;

    #[test]
    fn the_shared_sort_is_a_stable_sort() {
        for count in (0..40).chain([63, 64, 65, 1000]) {
            for values in [1, 2, 7, u64::MAX] {
                let number = |at: u64| hash::mix(at * 1000 + count) % values;
                let all: Vec<(u64, u64)> = (0..count).map(|at| (number(at), at)).collect();
                let mut expected = all.clone();
                expected.sort_by_key(|x| x.0);
                let mut found = all.clone();
                let order = shared::order(found.len(), &mut |a, b| found[a].0 < found[b].0);
                shared::place(order, &mut |a, b| found.swap(a, b));
                assert_eq!(found, expected);

                let mut sorted = all.clone();
                sorted.sort();
                for part in [0..9, 0..0, 3..4, 20..25, 30..2000] {
                    let mut some = all.clone();
                    some.order_part_by(part.clone(), Ord::cmp);
                    assert_eq!(some.get(part.clone()), sorted.get(part.clone()));
                    some.sort();
                    assert_eq!(some, sorted);
                }
            }
        }
    }
}
