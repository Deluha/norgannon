//! What the rules would say about each line, packed. A file of a million lines has several million
//! guards, and most of what one says it shares with thousands of others.

use alloc::vec::Vec;
use core::cell::OnceCell;

use super::neighbours::Guard;
use super::{Family, Fraction, Gap, Ghost, Numbers, Rule};
use crate::hash::{Map, Seed};
use crate::kinds::{Kind, Kinds};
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
    kin: u32,
}

/// Stands for no line.
pub const NO_LINE: u32 = u32::MAX;

/// Set in `Packed::place` if the line lies in the place that the report would name.
const HOLDS: u32 = 1 << 31;

/// A guard: a line, what is said of it, and where it stands in its group.
#[derive(Clone, Copy)]
pub struct Packed {
    pub line: u32,
    common: u32,
    place: u32,
}

/// What all guards have in common that look at one line in one group.
#[derive(Clone, Copy)]
struct Place {
    group: u32,
    left: u32,
    right: u32,
    /// The line before the left one. For a rhythm, where the rest stands in `counted`.
    before: u32,
    is: u32,
}

/// There is no line on this side of the gap. `left` or `right` then holds `lo` or `hi`, which otherwise
/// follow from that line.
const NO_LEFT: u32 = 1;
const NO_RIGHT: u32 = 2;
/// For the rules of the neighbours, each of which speaks once at most, moved by twice its number.
const INSIDE: u32 = 4;
const FIRM: u32 = 8;

fn bit(family: Family, bit: u32) -> u32 {
    let number = match family {
        Family::BetweenAfterTwo => 1,
        Family::After => 2,
        Family::Before => 3,
        _ => 0,
    };
    bit << (2 * number)
}

pub struct Guards {
    all: Vec<Packed>,
    places: Vec<Place>,
    common: Vec<Common>,
    ids: Map<Common, u32>,
    /// The number that is absent. For a clock the place of the gap: `lo`, and `hi` above it.
    counted: Vec<u64>,
    /// Where the guards of every 16th line begin, or of the next line that has any. Made when one line
    /// is first asked for: millions of guards are too many to search for each of them.
    blocks: OnceCell<Vec<usize>>,
}

impl Packed {
    pub fn holds(&self) -> bool {
        self.place & HOLDS != 0
    }

    /// The number of what it shares with other guards: among others the rule, and the kinds that it
    /// names. What follows from these has to be worked out only once for each number.
    pub fn common(&self) -> usize {
        self.common as usize
    }
}

impl Guards {
    pub fn new(seed: Seed) -> Guards {
        Guards {
            all: Vec::new(),
            places: Vec::new(),
            common: Vec::new(),
            ids: seed.map(),
            counted: Vec::new(),
            blocks: OnceCell::new(),
        }
    }

    /// The number of what this ghost shares with others.
    pub fn share(&mut self, ghost: &Ghost, gaps: u32, kin: u32) -> u32 {
        let &Ghost { rule, odds, share, others, step, held, of, .. } = ghost;
        let (odds, share) = ((odds.0, odds.1), (share.0, share.1));
        let common = Common { rule, odds, share, others, step, held, of, gaps, kin };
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

    /// From now on, `add` is about a line in this gap.
    pub fn stand(&mut self, gap: Gap, before: Option<u32>) {
        let side = |line: Option<u32>, is: u32| if line.is_none() { is } else { 0 };
        self.places.push(Place {
            group: gap.group,
            left: gap.left.unwrap_or(gap.lo),
            right: gap.right.unwrap_or(gap.hi),
            before: before.unwrap_or(NO_LINE),
            is: side(gap.left, NO_LEFT) | side(gap.right, NO_RIGHT),
        });
    }

    /// `common` comes from `share`.
    pub fn add(&mut self, line: u32, common: u32, [holds, inside, firm]: [bool; 3]) {
        let family = self.common[common as usize].rule.family;
        let place = self.places.len() as u32 - 1;
        if let Some(place) = self.places.last_mut() {
            place.is |= u32::from(inside) * bit(family, INSIDE);
            place.is |= u32::from(firm) * bit(family, FIRM);
        }
        self.all.push(Packed { line, common, place: place | (u32::from(holds) * HOLDS) });
    }

    /// Adds the guard of a rhythm.
    pub fn push(&mut self, guard: &Guard) {
        let &Guard { line, ghost, holds, inside, firm, gaps, kin } = guard;
        let gap = ghost.gap;
        self.stand(gap, Some(self.counted.len() as u32));
        self.counted.push(match ghost.numbers {
            Some(numbers) => numbers.first.cast_unsigned(),
            None => u64::from(gap.hi) << 32 | u64::from(gap.lo),
        });
        let common = self.share(&ghost, gaps, kin);
        self.add(line, common, [holds, inside, firm]);
    }

    fn place(&self, packed: &Packed) -> &Place {
        &self.places[(packed.place & !HOLDS) as usize]
    }

    fn is(&self, packed: &Packed, what: u32) -> bool {
        self.place(packed).is & bit(self.rule(packed).family, what) != 0
    }

    /// Firm, and it would surely still hold.
    pub fn is_sure(&self, packed: &Packed) -> bool {
        self.is(packed, INSIDE) && self.is(packed, FIRM)
    }

    /// The same guard as the one that was packed.
    pub fn open(&self, packed: &Packed) -> Guard {
        let &Place { group, left, right, before, is } = self.place(packed);
        let some = |line: u32, no_line: u32| (is & no_line == 0).then_some(line);
        let [left_line, right_line] = [some(left, NO_LEFT), some(right, NO_RIGHT)];
        let gap = Gap {
            grouping: 0,
            group,
            left: left_line,
            right: right_line,
            lo: left_line.map_or(left, |line| line + 1),
            hi: right_line.map_or(right, |line| line + 1),
        };
        let mut ghost = self.ghost(packed.common, gap);
        match ghost.rule.family {
            Family::Number(slot) => {
                let first = self.counted[before as usize].cast_signed();
                ghost.numbers = Some(Numbers { slot, first, last: first, lines: 1 });
            }
            Family::Clock => {
                let place = self.counted[before as usize];
                (ghost.gap.lo, ghost.gap.hi) = (place as u32, (place >> 32) as u32);
            }
            Family::BetweenAfterTwo => ghost.before = (before != NO_LINE).then_some(before),
            _ => {}
        }
        let Common { gaps, kin, .. } = self.common[packed.common()];
        Guard {
            line: packed.line,
            ghost,
            holds: packed.holds(),
            inside: self.is(packed, INSIDE),
            firm: self.is(packed, FIRM),
            gaps,
            kin,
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

    /// Keeps those in whose gap the lines on either side may stand together.
    pub fn keep(&mut self, may: impl Fn(u32, u32) -> bool) {
        let places = &self.places;
        self.all.retain(|guard| {
            let Place { left, right, is, .. } = places[(guard.place & !HOLDS) as usize];
            is & (NO_LEFT | NO_RIGHT) != 0 || may(left, right)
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
        self.places.shrink_to_fit();
    }

    /// Takes away those of the lines before this one, once they are sorted.
    pub fn split(&mut self, line: u32) -> Vec<Packed> {
        if line == 0 {
            return Vec::new();
        }
        let others = self.all.split_off(self.all.partition_point(|guard| guard.line < line));
        core::mem::replace(&mut self.all, others)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::groups::NONE;
    use crate::hash::mix;

    /// What is packed comes out as it was, and those about one line stay in order.
    #[test]
    fn packed_and_sorted() {
        for (first, count) in [(0, 0), (0, 50), (50, 50), (300, 500), (500, 500)] {
            let mut guards = Guards::new(Seed(5));
            let mut expected = Vec::new();
            for at in 0..count {
                // The first ones come in order.
                let line = 5 + if at < first { at / 3 } else { mix(at) % 90 } as u32;
                let family =
                    [Family::Before, Family::Clock, Family::BetweenAfterTwo, Family::After]
                        [at as usize % 4];
                let rule = Rule { family, grouping: 2, beside: 1, expects: at as Kind % 7 };
                let side = |line: u32, is: u64| (!mix(at + is).is_multiple_of(4)).then_some(line);
                let (left, right) = match family {
                    Family::Clock => (Some(line - 3), Some(line + 2)),
                    _ => (side(line - 1, 1000), side(line + 2, 2000)),
                };
                let gap = Gap {
                    grouping: 2,
                    group: at as u32,
                    left,
                    right,
                    lo: left.map_or(1, |left| left + 1),
                    hi: right.map_or(99, |right| right + 1) - u32::from(family == Family::Clock),
                };
                let ghost = Ghost {
                    rule,
                    gap,
                    before: (family == Family::BetweenAfterTwo).then_some(line - 2),
                    odds: Fraction(9 + at % 2, 1),
                    share: Fraction(1, 1),
                    others: [NONE; NAMES - 1],
                    nth: 1,
                    numbers: None,
                    step: 0,
                    is_stop: false,
                    held: 3,
                    of: 4,
                };
                let [holds, inside, firm] = [3, 5, 7].map(|n| mix(at).is_multiple_of(n));
                let guard = Guard { line, ghost, holds, inside, firm, gaps: 1, kin: 2 };
                if family == Family::Clock {
                    guards.push(&guard);
                } else {
                    let common = guards.share(&ghost, 1, 2);
                    guards.stand(gap, ghost.before);
                    guards.add(line, common, [holds, inside, firm]);
                }
                expected.push(guard);
            }
            guards.sort();
            expected.sort_by_key(|guard| guard.line);
            let shown = |guard: &Guard| {
                let Guard { line, ghost, holds, inside, firm, gaps, kin } = guard;
                alloc::format!("{line} {ghost:?} {holds} {inside} {firm} {gaps} {kin}")
            };
            let found: Vec<_> = guards.iter().map(|guard| shown(&guards.open(guard))).collect();
            assert_eq!(found, expected.iter().map(shown).collect::<Vec<_>>());
        }
    }
}
