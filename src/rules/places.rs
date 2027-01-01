//! Finding quickly what overlaps a place. Places may be as wide as the file, and there may be
//! hundreds of thousands of them.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use crate::kinds::Kind;

/// Places that come one at a time, each with a kind and a number. Each lies in the smallest block that
/// holds it whole, and blocks have the sizes 1, 2, 4, 8 and so on.
#[derive(Default)]
pub struct Blocks {
    /// By the kind, the size of the block, as a power of two, and its number among those of that size.
    blocks: BTreeSet<[u32; 4]>,
    /// One bit for each size that there is.
    sizes: u64,
}

impl Blocks {
    fn number(line: u32, size: u32) -> u32 {
        line.checked_shr(size).unwrap_or(0)
    }

    pub fn insert(&mut self, kind: Kind, lo: u32, hi: u32, number: usize) {
        let last = hi.max(lo + 1) - 1;
        let size = 32 - (lo ^ last).leading_zeros();
        self.sizes |= 1 << size;
        self.blocks.insert([kind, size, Blocks::number(lo, size), number as u32]);
    }

    /// At least the numbers of all of this kind that overlap this place, in no order.
    pub fn near(&self, kind: Kind, lo: u32, hi: u32) -> impl Iterator<Item = usize> {
        let last = hi.max(lo + 1) - 1;
        let sizes = (0..=32).filter(|size| self.sizes & 1 << size != 0);
        let blocks = sizes.flat_map(move |size| {
            let block = |line: u32, number: u32| [kind, size, Blocks::number(line, size), number];
            self.blocks.range(block(lo, 0)..=block(last, u32::MAX))
        });
        blocks.map(|block| block[3] as usize)
    }
}

const WIDTH: usize = 64;

/// The ends of places that are sorted by where they begin, to pass over those that end too early.
#[derive(Default)]
pub struct Ends {
    /// First the ends themselves, then the furthest in each `WIDTH` of them, and so on.
    levels: Vec<Vec<u32>>,
}

impl Ends {
    pub fn new(ends: Vec<u32>) -> Ends {
        let mut levels = Vec::from([ends]);
        while let Some(last) = levels.last().filter(|last| last.len() > WIDTH) {
            let furthest = last.chunks(WIDTH).map(|few| few.iter().copied().max().unwrap_or(0));
            let furthest = furthest.collect();
            levels.push(furthest);
        }
        Ends { levels }
    }

    /// All among the first `to` that end behind `lo`.
    pub fn after(&self, lo: u32, to: usize) -> impl Iterator<Item = usize> {
        let mut from = 0;
        core::iter::from_fn(move || {
            let found = self.next(from, lo).filter(|&at| at < to)?;
            from = found + 1;
            Some(found)
        })
    }

    fn next(&self, mut at: usize, lo: u32) -> Option<usize> {
        let mut level = 0;
        loop {
            let ends = self.levels.get(level)?;
            let block = (at / WIDTH + 1) * WIDTH;
            let found = (at..block.min(ends.len())).find(|&at| ends[at] > lo);
            match found {
                Some(found) if level == 0 => return Some(found),
                Some(found) => (at, level) = (found * WIDTH, level - 1),
                None => (at, level) = (at / WIDTH + 1, level + 1),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hash::mix;

    #[test]
    fn all_that_overlaps_is_found() {
        for (count, wide) in [(0, 9), (1, 9), (70, 3), (5000, 40), (9000, 3)] {
            let place = |at: u64| {
                let lo = mix(at) % 20_000;
                let width = if mix(at + 7).is_multiple_of(50) {
                    mix(at + 9) % 20_000
                } else {
                    mix(at) % wide
                };
                (lo as u32, (lo + width + 1) as u32)
            };
            let mut places: Vec<(u32, u32)> = (0..count).map(place).collect();
            places.sort_unstable();
            let ends = Ends::new(places.iter().map(|x| x.1).collect());
            let mut blocks = Blocks::default();
            for (at, &(lo, hi)) in places.iter().enumerate() {
                blocks.insert(7, lo, hi, at);
                blocks.insert(8, lo + 1, hi + 1, at);
            }
            for (lo, hi) in (0..300).map(|at| place(at + 100_000)).chain([(0, u32::MAX)]) {
                let overlaps = |at: &usize| places[*at].0 < hi && lo < places[*at].1;
                let expected: Vec<usize> = (0..places.len()).filter(overlaps).collect();
                let to = places.partition_point(|x| x.0 < hi);
                assert_eq!(ends.after(lo, to).collect::<Vec<_>>(), expected);
                let mut near: Vec<usize> = blocks.near(7, lo, hi).filter(overlaps).collect();
                near.sort_unstable();
                assert_eq!(near, expected);
            }
        }
    }
}
