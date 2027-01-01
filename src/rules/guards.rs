//! What the rules would say about each line, packed. A file of a million lines has several million
//! guards, and most of what one says it shares with thousands of others.

use alloc::vec::Vec;

use super::neighbours::Guard;
use super::{Family, Fraction, Gap, Ghost, Numbers, Rule};
use crate::hash::{Map, Seed};
use crate::kinds::{Kind, Kinds};
use crate::settings::{KIN, NAMES};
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
pub const NO_LINE: u32 = u32::MAX;

const HOLDS: u8 = 1;
const INSIDE: u8 = 2;
const FIRM: u8 = 4;
/// There is no line on this side of the gap. The place of that line then holds `lo` or `hi`, which
/// otherwise follow from it.
const NO_LEFT: u8 = 8;
const NO_RIGHT: u8 = 16;

/// What a guard of a rule that looks at the neighbours does not share with others.
pub struct Part {
    pub line: u32,
    /// The number of what it shares.
    pub common: u32,
    pub gap: Gap,
    pub before: Option<u32>,
    pub holds: bool,
    pub inside: bool,
    pub firm: bool,
}

/// The same, packed.
#[derive(Clone, Copy)]
pub struct Packed {
    pub line: u32,
    common: u32,
    group: u32,
    left: u32,
    right: u32,
    /// The line before the left one. For a rule that counts or a clock, where the rest stands in
    /// `counted`.
    before: u32,
    kin: u8,
    is: u8,
}

pub struct Guards {
    all: Vec<Packed>,
    common: Vec<Common>,
    ids: Map<Common, u32>,
    /// The number that is absent. For a clock the place of the gap: `lo`, and `hi` above it.
    counted: Vec<u64>,
}

impl Packed {
    pub fn holds(&self) -> bool {
        self.is & HOLDS != 0
    }

    /// Firm, and it would surely still hold.
    pub fn is_sure(&self) -> bool {
        self.is & (INSIDE | FIRM) == INSIDE | FIRM
    }

    /// The number of what it shares with other guards: among others the rule, and the kinds that it
    /// names. What follows from these has to be worked out only once for each number.
    pub fn common(&self) -> usize {
        self.common as usize
    }
}

impl Guards {
    pub fn new(seed: Seed) -> Guards {
        Guards { all: Vec::new(), common: Vec::new(), ids: seed.map(), counted: Vec::new() }
    }

    /// The number of what this ghost shares with others.
    pub fn share(&mut self, ghost: &Ghost, gaps: u32) -> u32 {
        let &Ghost { rule, odds, share, others, step, held, of, .. } = ghost;
        let (odds, share) = ((odds.0, odds.1), (share.0, share.1));
        let common = Common { rule, odds, share, others, step, held, of, gaps };
        let new = self.common.len() as u32;
        // A rhythm says the same many times in a row.
        if self.common.last() == Some(&common) {
            return new - 1;
        }
        *self.ids.entry(common).or_insert_with_key(|common| {
            self.common.push(*common);
            new
        })
    }

    pub fn add(&mut self, part: Part) {
        let Part { line, common, gap, before, holds, inside, firm } = part;
        let (no_left, no_right) = (gap.left.is_none(), gap.right.is_none());
        let is = [
            (holds, HOLDS),
            (inside, INSIDE),
            (firm, FIRM),
            (no_left, NO_LEFT),
            (no_right, NO_RIGHT),
        ];
        self.all.push(Packed {
            line,
            common,
            group: gap.group,
            left: gap.left.unwrap_or(gap.lo),
            right: gap.right.unwrap_or(gap.hi),
            before: before.unwrap_or(NO_LINE),
            kin: 0,
            is: is.iter().filter(|x| x.0).map(|x| x.1).sum(),
        });
    }

    /// Adds the guard of a rhythm.
    pub fn push(&mut self, guard: &Guard) {
        let &Guard { line, ghost, holds, inside, firm, gaps, kin } = guard;
        let gap = ghost.gap;
        self.counted.push(match ghost.numbers {
            Some(numbers) => numbers.first.cast_unsigned(),
            None => u64::from(gap.hi) << 32 | u64::from(gap.lo),
        });
        let before = Some(self.counted.len() as u32 - 1);
        let common = self.share(&ghost, gaps);
        self.add(Part { line, common, gap, before, holds, inside, firm });
        if let Some(last) = self.all.last_mut() {
            last.kin = u8::try_from(kin).unwrap_or(u8::MAX);
        }
    }

    /// The same guard as the one that was packed.
    pub fn open(&self, packed: &Packed) -> Guard {
        let &Packed { line, common, group, left, right, before, kin, is } = packed;
        let some = |line: u32, no_line: u8| (is & no_line == 0).then_some(line);
        let [left_line, right_line] = [some(left, NO_LEFT), some(right, NO_RIGHT)];
        let gap = Gap {
            grouping: 0,
            group,
            left: left_line,
            right: right_line,
            lo: left_line.map_or(left, |line| line + 1),
            hi: right_line.map_or(right, |line| line + 1),
        };
        let mut ghost = self.ghost(common, gap);
        match ghost.rule.family {
            Family::Number(slot) => {
                let first = self.counted[before as usize].cast_signed();
                ghost.numbers = Some(Numbers { slot, first, last: first, lines: 1 });
            }
            Family::Clock => {
                let place = self.counted[before as usize];
                (ghost.gap.lo, ghost.gap.hi) = (place as u32, (place >> 32) as u32);
            }
            _ => ghost.before = (before != NO_LINE).then_some(before),
        }
        Guard {
            line,
            ghost,
            holds: packed.holds(),
            inside: is & INSIDE != 0,
            firm: is & FIRM != 0,
            gaps: self.common[common as usize].gaps,
            kin: u32::from(kin),
        }
    }

    /// A ghost in this gap, with all that it shares with others.
    pub fn ghost(&self, common: u32, gap: Gap) -> Ghost {
        let Common { rule, odds, share, others, step, held, of, .. } = self.common[common as usize];
        Ghost {
            rule,
            gap: Gap { grouping: rule.grouping, ..gap },
            before: None,
            odds: Fraction(odds.0, odds.1),
            share: Fraction(share.0, share.1),
            others,
            nth: 1,
            numbers: None,
            step,
            is_stop: false,
            held,
            of,
        }
    }

    /// Would a reader recognise a line of this kind in what the guard says?
    pub fn names(&self, packed: &Packed, kind: Kind, kinds: &Kinds) -> bool {
        self.rule(packed).expects == kind || self.open(packed).ghost.names(kind, kinds)
    }

    /// The rule of each number that `Packed::common` can give.
    pub fn rules(&self) -> impl Iterator<Item = Rule> {
        self.common.iter().map(|common| common.rule)
    }

    pub fn len(&self) -> usize {
        self.all.len()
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
        let from = self.all.partition_point(|guard| guard.line < line);
        let to = self.all[from..].iter().take_while(|guard| guard.line == line).count();
        &self.all[from..from + to]
    }

    /// Those from `first` on are about one line of a group. `earlier` says where those about the lines
    /// before it in that group begin, or NO_LINE. Tells each of them how many of the others, whose
    /// lines they stand beside, have the same rule.
    pub fn count_kin(&mut self, first: usize, earlier: &[u32; KIN]) {
        let (old, new) = self.all.split_at_mut(first);
        for &from in earlier {
            let Some(old) = old.get_mut(from as usize..) else { continue };
            let [line, group] = old.first().map_or([NO_LINE; 2], |x| [x.line, x.group]);
            for old in old.iter_mut().take_while(|x| x.line == line && x.group == group) {
                let rule = self.common[old.common()].rule;
                for new in new.iter_mut().filter(|new| self.common[new.common()].rule == rule) {
                    old.kin = old.kin.saturating_add(u8::from(new.holds()));
                    new.kin = new.kin.saturating_add(u8::from(old.holds()));
                }
            }
        }
    }

    /// Keeps those in whose gap the lines on either side may stand together.
    pub fn keep(&mut self, may: impl Fn(u32, u32) -> bool) {
        self.all.retain(|guard| {
            guard.is & (NO_LEFT | NO_RIGHT) != 0 || may(guard.left, guard.right)
        });
    }

    /// Sorts them by their line. Those about one line stay in order.
    pub fn sort(&mut self) {
        // The first ones are sorted already, and only the others need room to be put in their places.
        let count = self.all.chunk_by(|a, b| a.line <= b.line).next().map_or(0, <[Packed]>::len);
        let mut others = self.all.split_off(count);
        others.order_stably_by_key(|guard| guard.line);
        self.all.extend_from_slice(&others);
        let (mut left, mut right) = (count, others.len());
        while right > 0 {
            let to = left + right - 1;
            if left > 0 && self.all[left - 1].line > others[right - 1].line {
                left -= 1;
                self.all[to] = self.all[left];
            } else {
                right -= 1;
                self.all[to] = others[right];
            }
        }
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
