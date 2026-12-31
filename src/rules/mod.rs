//! What every rule shares: what a rule and a ghost are, who may speak, whether a line is really
//! missing, and one report for each missing line. docs/engine.md sections 5 to 9.

pub mod neighbours;

use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::groups::{END, Groups, NONE, START};
use crate::hash::{Map, Seed};
use crate::kinds::{Kind, Kinds};
use crate::settings::*;

/// All that was learned from the file.
pub struct Model<'a> {
    pub kinds: Kinds<'a>,
    pub groups: Groups,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Family {
    /// `a`, then the line, then `b`.
    Between,
    /// The same, after one particular kind before `a`.
    BetweenAfterTwo,
}

/// A habit: this family, in this grouping, expects a line of kind `expects` beside `beside`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Rule {
    pub family: Family,
    pub grouping: u32,
    pub beside: Kind,
    pub expects: Kind,
}

/// A fraction, compared without rounding.
#[derive(Clone, Copy, Debug)]
pub struct Fraction(pub u64, pub u64);

impl Fraction {
    pub fn compare(self, other: Fraction) -> Ordering {
        let product = |a: u64, b: u64| u128::from(a) * u128::from(b);
        product(self.0, other.1).cmp(&product(other.0, self.1))
    }

    fn is_sure(self) -> bool {
        self.compare(Fraction(SURE_TENTHS, 10)).is_ge()
    }
}

/// A place in a group where no line stands, or where the line under test does.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Gap {
    pub grouping: u32,
    pub group: u32,
    /// The lines of the group on either side, counted from 0.
    pub left: Option<u32>,
    pub right: Option<u32>,
    /// The missing line belongs after line `lo` and before line `hi`, counted from 1.
    pub lo: u32,
    pub hi: u32,
}

/// A line that should be there and is not. Or, for a line that is there, what would be said if it
/// were gone.
#[derive(Clone, Copy, Debug)]
pub struct Ghost {
    pub rule: Rule,
    pub gap: Gap,
    /// The line before the left one, if the rule looks at it.
    pub before: Option<u32>,
    pub odds: Fraction,
    /// The part its kind has of the votes for that kind and its sisters. If it is small, a sister
    /// may be missing in its place.
    pub share: Fraction,
    /// Quite different kinds that may be missing in its place, or NONE.
    pub others: [Kind; NAMES - 1],
    /// How often such a line stood there, and that plus how often none did.
    pub held: u32,
    pub of: u32,
}

impl Ghost {
    pub fn kind(&self) -> Kind {
        self.rule.expects
    }

    /// Is its every fixed word known?
    pub fn is_clear(&self) -> bool {
        self.share.is_sure()
    }

    pub fn others(&self) -> impl Iterator<Item = Kind> {
        self.others.into_iter().take_while(|&kind| kind != NONE)
    }

    /// Would a reader recognise a line of this kind?
    pub fn names(&self, kind: Kind, kinds: &Kinds) -> bool {
        self.kind() == kind
            || self.others().any(|other| other == kind)
            || !self.is_clear() && are_sisters(kinds, self.kind(), kind)
    }

    fn overlaps(&self, other: &Ghost) -> bool {
        self.gap.lo < other.gap.hi && other.gap.lo < self.gap.hi
    }

    /// Two jobs that both lack a line lack two lines.
    fn has_another_key(&self, other: &Ghost) -> bool {
        self.gap.grouping == other.gap.grouping && self.gap.group != other.gap.group
    }

    fn is_same_gap(&self, other: &Ghost) -> bool {
        let gap =
            |ghost: &Ghost| (ghost.gap.grouping, ghost.gap.group, ghost.gap.left, ghost.gap.right);
        gap(self) == gap(other)
    }

    /// Something that decides every tie.
    pub fn place(&self) -> (u32, u32, Kind, u32, u32, Family) {
        let Gap { lo, hi, grouping, group, .. } = self.gap;
        (lo, hi, self.kind(), grouping, group, self.rule.family)
    }
}

fn are_sisters(kinds: &Kinds, a: Kind, b: Kind) -> bool {
    kinds.sisters(a).binary_search(&b).is_ok()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Label {
    Missing,
    Unusual,
}

/// What a rule guards and what it costs.
#[derive(Clone, Copy, Default, Debug)]
pub struct Account {
    /// Lines for which the rule would speak up.
    pub guards: u32,
    /// Those for which it still would after the loss of another line of their kind.
    pub firm: u32,
    /// Gaps that it complains about now.
    pub ghosts: u32,
}

impl Account {
    pub fn label(&self) -> Option<Label> {
        let price = |each: u32| u64::from(self.ghosts) * u64::from(each);
        if self.guards > 0 && u64::from(self.guards) >= price(PRICE) {
            Some(Label::Missing)
        } else if self.guards >= LEAST_GUARDS && u64::from(self.guards) >= price(LOW_PRICE) {
            Some(Label::Unusual)
        } else {
            None
        }
    }

    /// Would the rule still say missing with so many more ghosts, and after losing so many guards
    /// beside the line that is lost? If unsure, no.
    pub fn affords(&self, more_ghosts: u32, fewer_guards: u32) -> bool {
        let ghosts = u64::from(self.ghosts) + u64::from(more_ghosts);
        u64::from(self.firm) > ghosts * u64::from(PRICE) + u64::from(fewer_guards)
    }

    /// If unsure, yes.
    pub fn might_afford(&self) -> bool {
        u64::from(self.guards) > (u64::from(self.ghosts) + 1) * u64::from(PRICE)
    }
}

pub type Accounts = Map<Rule, Account>;

impl Model<'_> {
    /// Is there a simpler reason why no line of kind `t` stands in this gap? `at` is the place of
    /// the gap in its group. `mine` is a line to read as if it were gone.
    fn is_explained(&self, gap: &Gap, at: usize, a: Kind, b: Kind, t: Kind, mine: Mine) -> bool {
        self.has_moved(gap, at, [a, b], t, mine)
            || match gap.grouping {
                0 => self.is_next_in_its_job(gap, t, mine),
                _ => self.has_a_variant(gap, t, mine),
            }
    }

    /// Stands a line of kind `t` near the gap, where it does not belong? That is: neither after an
    /// `a` nor before a `b`, and after something it follows less than half as often as it does `a`.
    fn has_moved(&self, gap: &Gap, at: usize, [a, b]: [Kind; 2], t: Kind, mine: Mine) -> bool {
        let table = &self.groups.all[gap.grouping as usize];
        let group = table.lines(&table.groups[gap.group as usize]);
        // The line under test stands at `at`. It is not one of the places to search.
        let end = (at + usize::from(mine.is_some()) + MOVED).min(group.len());
        let kind_at = |i: usize| Some(group[i]).filter(|&x| Some(x) != mine);
        let kind_at = |i: usize| kind_at(i).map(|line| self.kinds.of(line));
        (at.saturating_sub(MOVED)..end).filter(|&i| kind_at(i) == Some(t)).any(|i| {
            let previous = (0..i).rev().find_map(kind_at).unwrap_or(START);
            let next = (i + 1..group.len()).find_map(kind_at).unwrap_or(END);
            let is_rarer = 2 * u64::from(table.pairs(previous, t)) < u64::from(table.pairs(a, t));
            previous != a && next != b && is_rarer
        })
    }

    /// In the whole file the lines of several jobs mix. Is the missing line simply the next one in
    /// a job of the line before the gap, or the one before in a job of the line after it?
    fn is_next_in_its_job(&self, gap: &Gap, t: Kind, mine: Mine) -> bool {
        let beside = |line: Option<u32>, forward: bool| {
            let Some(line) = line else { return false };
            self.groups.places(line).iter().any(|place| {
                let table = &self.groups.all[place.grouping as usize];
                let group = table.lines(&table.groups[place.group as usize]);
                let (earlier, later) = group.split_at(place.at as usize);
                let is_other = |other: &&u32| Some(**other) != mine;
                let next = match forward {
                    true => later[1..].iter().find(is_other),
                    false => earlier.iter().rev().find(is_other),
                };
                next.is_some_and(|&next| self.kinds.of(next) == t)
            })
        };
        beside(gap.left, true) || beside(gap.right, false)
    }

    /// Stands a line in the gap that has the same key and differs from `t` in one word? Its kind
    /// may be too rare to belong to any group.
    fn has_a_variant(&self, gap: &Gap, t: Kind, mine: Mine) -> bool {
        if self.kinds.sisters(t).is_empty() {
            return false;
        }
        let key = self.groups.all[gap.grouping as usize].groups[gap.group as usize].key;
        let holders = self.groups.holders(key);
        // Places count from 1 and lines from 0, so line `lo` itself is not one of them.
        let from = holders.partition_point(|&line| line < gap.lo);
        let inside = holders[from..].iter().take_while(|&&line| line + 1 < gap.hi);
        inside
            .filter(|&&line| Some(line) != mine)
            .any(|&line| are_sisters(&self.kinds, t, self.kinds.of(line)))
    }
}

/// The line under test, which is still in the file.
type Mine = Option<u32>;

/// Of several rules that name different kinds for one gap, only one can be right. The same if two
/// groupings see sisters in places that overlap. The clearest vote stays, then the rule that knows
/// more, then the better odds. Says which ghosts stay.
pub fn settle(ghosts: &[Ghost], kinds: &Kinds, seed: Seed) -> Vec<bool> {
    let mut keep = vec![true; ghosts.len()];
    if ghosts.len() < 2 {
        return keep;
    }
    let knows = |x: &Ghost| (x.gap.grouping > 0, x.rule.family == Family::BetweenAfterTwo);
    let mut order: Vec<usize> = (0..ghosts.len()).collect();
    order.sort_by(|&x, &y| {
        let (x, y) = (&ghosts[x], &ghosts[y]);
        let vote = y.share.compare(x.share).then_with(|| knows(y).cmp(&knows(x)));
        vote.then_with(|| y.odds.compare(x.odds)).then_with(|| x.place().cmp(&y.place()))
    });
    let mut in_gap: Map<Gap, Kind> = seed.map();
    let mut kept: Map<Kind, Vec<usize>> = seed.map();
    for at in order {
        let ghost = &ghosts[at];
        let place = Gap { lo: 0, hi: 0, ..ghost.gap };
        let rival = |&other: &usize| {
            let other = &ghosts[other];
            ghost.overlaps(other) && !ghost.has_another_key(other)
        };
        let is_beaten = in_gap.get(&place).is_some_and(|&kind| kind != ghost.kind())
            || (kinds.sisters(ghost.kind()).iter())
                .any(|sister| kept.get(sister).is_some_and(|list| list.iter().any(rival)));
        keep[at] = !is_beaten;
        if !is_beaten {
            in_gap.insert(place, ghost.kind());
            kept.entry(ghost.kind()).or_default().push(at);
        }
    }
    keep
}

/// Ghosts of one kind in places that overlap are one missing line. The one with the best odds stays
/// whole: narrowing its place to the overlap broke promises.
pub fn merge(mut ghosts: Vec<Ghost>, seed: Seed) -> Vec<Ghost> {
    ghosts.sort_by(|x, y| y.odds.compare(x.odds).then_with(|| x.place().cmp(&y.place())));
    let mut kept: Map<Kind, Vec<Ghost>> = seed.map();
    ghosts.retain(|ghost| {
        let list = kept.entry(ghost.kind()).or_default();
        let is_known = list.iter().any(|other| is_same_line(ghost, other));
        if !is_known {
            list.push(*ghost);
        }
        !is_known
    });
    ghosts
}

pub fn is_same_line(x: &Ghost, y: &Ghost) -> bool {
    x.kind() == y.kind() && x.overlaps(y) && !x.has_another_key(y)
}

/// What nor has to say about the file as it is.
pub struct Verdict {
    pub missing: Vec<Ghost>,
    pub unusual: Vec<Ghost>,
}

/// Counts the ghosts of every rule, and keeps those of the rules that may speak.
pub fn hear(raw: &[Ghost], accounts: &mut Accounts, kinds: &Kinds, seed: Seed) -> Verdict {
    for ghost in raw {
        accounts.entry(ghost.rule).or_default().ghosts += 1;
    }
    let with = |label: Label| {
        let speaks = |ghost: &&Ghost| accounts[&ghost.rule].label() == Some(label);
        raw.iter().filter(speaks).copied().collect::<Vec<Ghost>>()
    };
    let settled = |ghosts: Vec<Ghost>| {
        let mut keep = settle(&ghosts, kinds, seed).into_iter();
        ghosts.into_iter().filter(|_| keep.next() == Some(true)).collect::<Vec<Ghost>>()
    };
    let missing = settled(with(Label::Missing));
    let mut unusual = with(Label::Unusual);
    let shelf = Shelf::new(missing.iter().copied());
    unusual.retain(|ghost| {
        !shelf.overlapping(ghost).any(|x| is_same_line(x, ghost) || x.is_same_gap(ghost))
    });
    Verdict { missing, unusual: settled(unusual) }
}

/// Ghosts sorted by their place, to find quickly those that overlap another.
pub struct Shelf {
    /// Each with the furthest end of all up to it.
    sorted: Vec<(Ghost, u32)>,
}

impl Shelf {
    pub fn new(ghosts: impl Iterator<Item = Ghost>) -> Shelf {
        let mut sorted: Vec<(Ghost, u32)> = ghosts.map(|ghost| (ghost, 0)).collect();
        sorted.sort_by_key(|(ghost, _)| ghost.place());
        let mut furthest = 0;
        for (ghost, end) in &mut sorted {
            furthest = furthest.max(ghost.gap.hi);
            *end = furthest;
        }
        Shelf { sorted }
    }

    pub fn overlapping(&self, ghost: &Ghost) -> impl Iterator<Item = &Ghost> {
        let gap = ghost.gap;
        let end = self.sorted.partition_point(|(other, _)| other.gap.lo < gap.hi);
        let near = self.sorted[..end].iter().rev().take_while(move |(_, end)| *end > gap.lo);
        near.map(|(other, _)| other).filter(move |other| other.gap.hi > gap.lo)
    }
}

/// The order of the reports: guards for each ghost, then odds, then place.
pub fn rank(ghosts: &mut [Ghost], accounts: &Accounts) {
    let worth = |ghost: &Ghost| {
        let account = accounts[&ghost.rule];
        Fraction(u64::from(account.guards), u64::from(account.ghosts.max(1)))
    };
    ghosts.sort_by(|x, y| {
        let order = worth(y).compare(worth(x));
        order.then_with(|| y.odds.compare(x.odds)).then_with(|| x.place().cmp(&y.place()))
    });
}
