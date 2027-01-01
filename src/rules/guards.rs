//! What the rules would say about each line, packed. A file of a million lines has several million
//! guards, and most of what one says it shares with thousands of others.

use alloc::vec::Vec;
use core::cell::OnceCell;

use super::neighbours::Guard;
use super::{Family, Fraction, Gap, Ghost, Numbers, Rule};
use crate::hash::{Map, Seed};
use crate::kinds::Kind;
use crate::settings::NAMES;
use crate::sort::Sort;

/// What many guards have in common.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Common {
    rule: Rule,
    odds: (u64, u64),
    share: (u64, u64),
    others: [Kind; NAMES - 1],
    step: i64,
    held: u32,
    of: u32,
    gaps: u32,
}

/// Stands for no line.
const NO_LINE: u32 = u32::MAX;

const HOLDS: u8 = 1;
const INSIDE: u8 = 2;
const FIRM: u8 = 4;

/// The rest of a guard.
#[derive(Clone, Copy)]
pub struct Packed {
    pub line: u32,
    common: u32,
    group: u32,
    left: u32,
    right: u32,
    lo: u32,
    hi: u32,
    /// The line before the left one. For a rule that counts, where its number stands in `numbers`.
    before: u32,
    kin: u8,
    is: u8,
}

pub struct Guards {
    all: Vec<Packed>,
    common: Vec<Common>,
    ids: Map<Common, u32>,
    numbers: Vec<i64>,
    /// Where the guards of every 16th line begin, or of the next line that has any. Made when one line
    /// is first asked for: millions of guards are too many to search for each of them.
    blocks: OnceCell<Vec<usize>>,
}

impl Packed {
    pub fn holds(&self) -> bool {
        self.is & HOLDS != 0
    }

    /// Firm, and it would surely still hold.
    pub fn is_sure(&self) -> bool {
        self.is & (INSIDE | FIRM) == INSIDE | FIRM
    }
}

impl Guards {
    pub fn new(seed: Seed) -> Guards {
        Guards {
            all: Vec::new(),
            common: Vec::new(),
            ids: seed.map(),
            numbers: Vec::new(),
            blocks: OnceCell::new(),
        }
    }

    pub fn push(&mut self, guard: &Guard) {
        let &Guard { line, ghost, holds, inside, firm, gaps, kin } = guard;
        let Ghost { rule, gap, before, odds, share, others, numbers, step, held, of, .. } = ghost;
        let (odds, share) = ((odds.0, odds.1), (share.0, share.1));
        let common = Common { rule, odds, share, others, step, held, of, gaps };
        let new = self.common.len() as u32;
        let common = *self.ids.entry(common).or_insert_with_key(|common| {
            self.common.push(*common);
            new
        });
        let before = match numbers {
            Some(numbers) => {
                self.numbers.push(numbers.first);
                self.numbers.len() as u32 - 1
            }
            None => before.unwrap_or(NO_LINE),
        };
        let is = [(holds, HOLDS), (inside, INSIDE), (firm, FIRM)];
        self.all.push(Packed {
            line,
            common,
            group: gap.group,
            left: gap.left.unwrap_or(NO_LINE),
            right: gap.right.unwrap_or(NO_LINE),
            lo: gap.lo,
            hi: gap.hi,
            before,
            kin: u8::try_from(kin).unwrap_or(u8::MAX),
            is: is.iter().filter(|x| x.0).map(|x| x.1).sum(),
        });
    }

    /// The same guard as the one that was packed.
    pub fn open(&self, packed: &Packed) -> Guard {
        let &Packed { line, common, group, left, right, lo, hi, before, kin, .. } = packed;
        let Common { rule, odds, share, others, step, held, of, gaps } =
            self.common[common as usize];
        let some = |line: u32| (line != NO_LINE).then_some(line);
        let (before, numbers) = match rule.family {
            Family::Number(slot) => {
                let first = self.numbers[before as usize];
                (None, Some(Numbers { slot, first, last: first, lines: 1 }))
            }
            _ => (some(before), None),
        };
        let gap =
            Gap { grouping: rule.grouping, group, left: some(left), right: some(right), lo, hi };
        let ghost = Ghost {
            rule,
            gap,
            before,
            odds: Fraction(odds.0, odds.1),
            share: Fraction(share.0, share.1),
            others,
            nth: 1,
            numbers,
            step,
            is_stop: false,
            held,
            of,
        };
        Guard {
            line,
            ghost,
            holds: packed.holds(),
            inside: packed.is & INSIDE != 0,
            firm: packed.is & FIRM != 0,
            gaps,
            kin: u32::from(kin),
        }
    }

    /// The same number for all that are alike but for their line and their place, below `commons`.
    pub fn common_id(&self, packed: &Packed) -> usize {
        packed.common as usize
    }

    pub fn commons(&self) -> usize {
        self.common.len()
    }

    pub fn rule(&self, packed: &Packed) -> Rule {
        self.common[packed.common as usize].rule
    }

    pub fn iter(&self) -> impl Iterator<Item = &Packed> {
        self.all.iter()
    }

    /// Those of one line after the other, once they are sorted.
    pub fn of_lines(&self) -> impl Iterator<Item = &[Packed]> {
        self.all.chunk_by(|a, b| a.line == b.line)
    }

    /// Those of this line, once they are sorted.
    pub fn of(&self, line: u32) -> &[Packed] {
        let blocks = self.blocks.get_or_init(|| {
            let mut blocks = Vec::new();
            for (at, guard) in self.all.iter().enumerate() {
                while blocks.len() <= guard.line as usize / 16 {
                    blocks.push(at);
                }
            }
            blocks
        });
        let block = line as usize / 16;
        let Some(&from) = blocks.get(block) else { return &[] };
        let to = blocks.get(block + 1).copied().unwrap_or(self.all.len());
        let from = from + self.all[from..to].partition_point(|guard| guard.line < line);
        let to = self.all[from..].iter().take_while(|guard| guard.line == line).count();
        &self.all[from..from + to]
    }

    /// The last ones belong to one group. `places` holds the place in it of each one's line, and rises.
    pub fn count_kin(&mut self, places: &[usize], most_apart: usize) {
        let first = self.all.len() - places.len();
        for at in 0..places.len() {
            let rule = self.rule(&self.all[first + at]);
            let near = |other: &usize| places[*other].abs_diff(places[at]) <= most_apart;
            let earlier = (0..at).rev().take_while(near);
            let later = (at + 1..places.len()).take_while(near);
            let same = earlier.chain(later).filter(|&other| {
                let guard = &self.all[first + other];
                places[other] != places[at] && guard.holds() && self.rule(guard) == rule
            });
            self.all[first + at].kin = u8::try_from(same.count()).unwrap_or(u8::MAX);
        }
    }

    /// Keeps those in whose gap the lines on either side may stand together.
    pub fn keep(&mut self, may: impl Fn(u32, u32) -> bool) {
        self.all.retain(|guard| {
            guard.left == NO_LINE || guard.right == NO_LINE || may(guard.left, guard.right)
        });
    }

    pub fn sort(&mut self) {
        self.all.order_stably_by_key(|guard| guard.line);
        // Nothing is added any more.
        self.ids.clear();
        self.ids.shrink_to_fit();
        self.all.shrink_to_fit();
    }

    /// Takes away those of the lines before this one, once they are sorted.
    pub fn split(&mut self, line: u32) -> Vec<Packed> {
        let others = self.all.split_off(self.all.partition_point(|guard| guard.line < line));
        core::mem::replace(&mut self.all, others)
    }
}
