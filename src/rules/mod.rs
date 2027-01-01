//! What every rule shares: what a rule and a ghost are, who may speak, whether a line is really
//! missing, and one report for each missing line. docs/engine.md sections 5 to 9.

pub mod guards;
pub mod neighbours;
pub mod places;
pub mod rhythm;

use alloc::vec;
use alloc::vec::Vec;
use core::cell::Cell;
use core::cmp::Ordering;
use core::hash::{Hash, Hasher};

use crate::groups::{ANY, END, Files, Groups, NONE, START};
use crate::hash::{Map, Seed};
use crate::kinds::{Kind, Kinds};
use crate::settings::*;
use crate::sort::Sort;
use guards::NO_LINE;
use places::{Blocks, Ends};

/// All that was learned from the file.
pub struct Model<'a> {
    pub kinds: Kinds<'a>,
    pub groups: Groups,
    /// How often a rule was asked: about a gap, about a line, for each kind that it weighed, and for
    /// each report it was compared with. A test makes sure that this grows no faster than the file.
    pub asked: Cell<u64>,
}

impl Model<'_> {
    pub fn ask(&self, times: usize) {
        self.asked.set(self.asked.get().saturating_add(times as u64));
    }
}

/// Some numbers that are looked up together: a grouping, say, and up to five kinds that follow each
/// other in it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Key(pub [u32; 6]);

impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Two at a time, because this is asked for every line.
        let (twos, _) = self.0.as_chunks::<2>();
        twos.iter().for_each(|[x, y]| state.write_u64(u64::from(*x) << 32 | u64::from(*y)));
    }
}

/// A number for each of those.
pub type Lookup = Map<Key, u32>;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Family {
    /// `a`, then the line, then `b`.
    Between,
    /// The same, after one particular kind before `a`.
    BetweenAfterTwo,
    /// The line nearly always comes directly after `a`.
    After,
    /// It nearly always comes directly before `b`.
    Before,
    /// It returns at a constant interval.
    Clock,
    /// The number in this slot moves by a constant step.
    Number(u32),
}

impl Family {
    /// Rules that know both neighbours of a gap.
    pub fn is_between(self) -> bool {
        matches!(self, Family::Between | Family::BetweenAfterTwo)
    }

    /// Rules that know one of them.
    pub fn is_one_sided(self) -> bool {
        matches!(self, Family::After | Family::Before)
    }

    pub fn is_rhythm(self) -> bool {
        matches!(self, Family::Clock | Family::Number(_))
    }
}

/// A habit: this family, in this grouping, expects a line of kind `expects` beside `beside`. That is
/// NONE for a rhythm, and `expects` is ANY for a number that runs through all kinds of line.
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
    pub fn reaches(self, least: u64) -> bool {
        self.compare(Fraction(least, 1)).is_ge()
    }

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

/// The numbers that are absent, in one slot. More than one only in a long gap.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Numbers {
    pub slot: u32,
    pub first: i64,
    pub last: i64,
    /// How many lines are missing.
    pub lines: u32,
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
    /// 1 for the first line missing from a gap, 2 for the second, and so on.
    pub nth: u32,
    pub numbers: Option<Numbers>,
    /// The usual step of a rhythm.
    pub step: i64,
    /// More likely a program that stopped, or a count that began anew, than lines that were lost. It
    /// is only ever unusual, and does not count against its rule.
    pub is_stop: bool,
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

    /// Does it stand for many lines at once?
    pub fn is_long(&self) -> bool {
        self.numbers.is_some_and(|numbers| numbers.lines > 1)
    }

    pub fn others(&self) -> impl Iterator<Item = Kind> {
        self.others.into_iter().take_while(|&kind| kind != NONE)
    }

    /// Would a reader recognise a line of this kind?
    pub fn names(&self, kind: Kind, kinds: &Kinds) -> bool {
        // A rule that knows only a number guards only lines that have it.
        self.kind() == ANY
            || self.kind() == kind
            || self.others().any(|other| other == kind)
            || !self.is_clear() && are_sisters(kinds, self.kind(), kind)
    }

    /// Is it one of those that `settle` asks one after the other? The others are only heard.
    pub fn takes_turns(&self) -> bool {
        self.rule.family.is_between() && self.nth == 1
    }

    pub fn overlaps(&self, other: &Ghost) -> bool {
        self.gap.lo < other.gap.hi && other.gap.lo < self.gap.hi
    }

    /// Two jobs that both lack a line lack two lines.
    fn has_another_key(&self, other: &Ghost) -> bool {
        self.gap.grouping == other.gap.grouping && self.gap.group != other.gap.group
    }

    pub fn is_same_gap(&self, other: &Ghost) -> bool {
        let gap =
            |ghost: &Ghost| (ghost.gap.grouping, ghost.gap.group, ghost.gap.left, ghost.gap.right);
        gap(self) == gap(other)
    }

    /// Something that decides every tie.
    pub fn place(&self) -> (u32, u32, Kind, u32, u32, u32, Family) {
        let Gap { lo, hi, grouping, group, .. } = self.gap;
        (lo, hi, self.kind(), grouping, group, self.nth, self.rule.family)
    }
}

fn are_sisters(kinds: &Kinds, a: Kind, b: Kind) -> bool {
    kinds.sisters(a).binary_search(&b).is_ok()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Label {
    Missing,
    Unusual,
    /// It may simply stand before the start or after the end of the file.
    Edge,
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
    /// Gaps at the edge of the file that it may complain about after a loss.
    pub nearly: u32,
    /// Gaps that another rule sees now, but only just.
    pub close: u32,
}

/// The guards that so many ghosts of a rule cost. One side is weaker evidence, so it pays more.
pub fn price(family: Family, ghosts: u32) -> u64 {
    let (ghosts, each) = (u64::from(ghosts), u64::from(PRICE));
    match ghosts.checked_sub(1) {
        Some(more) if family.is_one_sided() => each + more * u64::from(PRICE_AGAIN),
        _ => ghosts * each,
    }
}

impl Account {
    pub fn label(&self, family: Family) -> Option<Label> {
        let (guards, price) = (u64::from(self.guards), price(family, self.ghosts));
        if guards > 0 && guards >= price {
            Some(Label::Missing)
        } else if self.guards >= LEAST_GUARDS
            && u64::from(PRICE) * guards >= u64::from(LOW_PRICE) * price
        {
            Some(Label::Unusual)
        } else {
            None
        }
    }

    /// Would the rule still say missing with so many more ghosts, and after losing so many guards
    /// beside the line that is lost? If unsure, no.
    pub fn affords(&self, family: Family, more_ghosts: u32, fewer_guards: u32) -> bool {
        let price =
            price(family, (self.ghosts + self.nearly + self.close).saturating_add(more_ghosts));
        u64::from(self.firm) > price + u64::from(fewer_guards)
    }

    /// If unsure, yes.
    pub fn might_afford(&self, family: Family) -> bool {
        u64::from(self.guards) >= price(family, self.ghosts + 1)
    }
}

pub type Accounts = Map<Rule, Account>;

/// The lines that explain why nothing is missing in a gap: the first few of them. Without any one of
/// them the gap may be a ghost, because one line can be the reason why another looks like one.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Reasons {
    lines: [u32; Reasons::MOST],
    count: usize,
}

impl Reasons {
    const MOST: usize = 4;

    fn and(mut self, line: u32) -> Reasons {
        if self.count < Reasons::MOST && !self.lines().contains(&line) {
            self.lines[self.count] = line;
            self.count += 1;
        }
        self
    }

    pub fn lines(&self) -> &[u32] {
        &self.lines[..self.count]
    }
}

/// The lines under test, sorted. They are still in the file but are read as if they were gone.
pub type Gone<'g> = &'g [u32];

pub fn is_gone(gone: Gone, line: u32) -> bool {
    match gone {
        [] => false,
        [only] => *only == line,
        _ => gone.binary_search(&line).is_ok(),
    }
}

impl Model<'_> {
    /// Is there a simpler reason why no line of kind `t` stands in this gap, between an `a` and a
    /// `b`? `at` is the place of the gap in its group.
    ///
    /// A rule that looks at one side only is judged on that side. The kind on the other is NONE.
    /// `pairs` counts what follows what as it is without the line under test.
    fn explain(
        &self,
        gap: &Gap,
        at: usize,
        ends: [Kind; 2],
        t: Kind,
        gone: Gone,
        pairs: &impl Fn(Kind, Kind) -> u32,
    ) -> Reasons {
        self.ask(1);
        let reasons = self.moved(gap, at, ends, t, gone, pairs);
        match gap.grouping {
            0 => self.next_in_its_job(gap, ends, t, gone, reasons),
            _ => self.variants(gap, t, gone, reasons),
        }
    }

    /// The lines of kind `t` near the gap that stand where they do not belong: neither after an
    /// `a` nor before a `b`, and after something that they follow less than half as often as `a`.
    fn moved(
        &self,
        gap: &Gap,
        at: usize,
        [a, b]: [Kind; 2],
        t: Kind,
        gone: Gone,
        pairs: &impl Fn(Kind, Kind) -> u32,
    ) -> Reasons {
        let table = &self.groups.all[gap.grouping as usize];
        let about = &table.groups[gap.group as usize];
        let (group, kinds) = (table.lines(about), table.kinds_of(about));
        let stays = |&i: &usize| !is_gone(gone, group[i]);
        // The lines under test are not among the places to search. Nearly always there are none, or the
        // gap is where the only one stood.
        let (mut from, mut to) = (at.saturating_sub(MOVED), at + MOVED);
        match gone {
            [] => {}
            [only] if group.get(at) == Some(only) => to += 1,
            _ => {
                from = (0..at).rev().filter(stays).take(MOVED).last().unwrap_or(at);
                to = (at..group.len()).filter(stays).take(MOVED).last().map_or(at, |last| last + 1);
            }
        }
        let to = to.min(group.len());
        if !kinds[from..to].contains(&t) {
            return Reasons::default();
        }
        let before = |i: usize| (0..i).rev().find(stays).map_or(START, |i| kinds[i]);
        let behind = |i: usize| (i + 1..group.len()).find(stays).map_or(END, |i| kinds[i]);
        // How often `t` stands where it belongs.
        let mut usual: Option<u32> = None;
        let mut reasons = Reasons::default();
        let mut is_last = |i: usize| {
            if !stays(&i) || b != NONE && behind(i) == b {
                return false;
            }
            let (here, [x, y]) = match a {
                NONE => ([t, behind(i)], [t, b]),
                _ if before(i) == a => return false,
                _ => ([before(i), t], [a, t]),
            };
            let usual = *usual.get_or_insert_with(|| pairs(x, y));
            if 2 * u64::from(pairs(here[0], here[1])) < u64::from(usual) {
                reasons = reasons.and(group[i]);
            }
            reasons.count == Reasons::MOST
        };
        // Most lines are of another kind, and these tests must stay short.
        let _ = (from..at).rev().any(|i| kinds[i] == t && is_last(i))
            || (at..to).any(|i| kinds[i] == t && is_last(i));
        reasons
    }

    /// In the whole file the lines of several jobs mix. The missing line may simply be the next one
    /// in a job of the line before the gap, or the one before in a job of the line after it.
    fn next_in_its_job(
        &self,
        gap: &Gap,
        [a, b]: [Kind; 2],
        t: Kind,
        gone: Gone,
        mut reasons: Reasons,
    ) -> Reasons {
        for (line, end, step) in [(gap.left, a, 1), (gap.right, b, -1)] {
            let Some(line) = line.filter(|_| end != NONE) else { continue };
            for place in self.groups.places(line) {
                let table = &self.groups.all[place.grouping as usize];
                let about = &table.groups[place.group as usize];
                let (lines, mut at) = (table.lines(about), place.at as usize);
                let next = loop {
                    at = at.wrapping_add_signed(step);
                    match lines.get(at) {
                        Some(&next) if is_gone(gone, next) => {}
                        next => break next,
                    }
                };
                if let Some(&next) = next.filter(|_| table.kinds_of(about)[at] == t) {
                    reasons = reasons.and(next);
                }
            }
        }
        reasons
    }

    /// Lines in the gap that have the same key and differ from `t` in one word. Their kind may be
    /// too rare to belong to any group.
    fn variants(&self, gap: &Gap, t: Kind, gone: Gone, reasons: Reasons) -> Reasons {
        let sisters = self.kinds.sisters(t);
        if sisters.is_empty() {
            return reasons;
        }
        let holders = self.groups.holders(gap.grouping, gap.group);
        // Places count from 1 and lines from 0, so line `lo` itself is not one of them.
        let from = holders.partition_point(|&line| line < gap.lo);
        let inside = holders[from..].iter().copied().take_while(|&line| line + 1 < gap.hi);
        let is_one = |&line: &u32| {
            !is_gone(gone, line) && sisters.binary_search(&self.kinds.of(line)).is_ok()
        };
        inside.filter(is_one).take(Reasons::MOST).fold(reasons, Reasons::and)
    }
}

/// Of several rules that name different kinds for one gap, only one can be right. The same if two
/// groupings see sisters in places that overlap, or kinds that one of the two reports offers both.
/// The clearest vote stays, then the rule that knows more, then the better odds. Says which ghosts
/// stay.
///
/// Only the rules that look at both neighbours are settled among themselves. But one that offers
/// several kinds gives way to any other rule that is sure of one of them: a counter that misses the
/// number of a job knows better which of its lines is gone.
pub fn settle(ghosts: &[Ghost], kinds: &Kinds, seed: Seed) -> Vec<bool> {
    let mut keep = vec![true; ghosts.len()];
    if ghosts.len() < 2 {
        return keep;
    }
    let is_between = |&at: &usize| ghosts[at].takes_turns();
    drop_neighbours(ghosts, &mut keep);
    let mut order: Vec<usize> = (0..ghosts.len()).filter(is_between).collect();
    // Nearly always they all name one kind, and no other.
    let is_agreed =
        |&at: &usize| ghosts[at].others[0] == NONE && ghosts[at].kind() == ghosts[order[0]].kind();
    if order.iter().all(is_agreed) {
        return keep;
    }
    order.order_stably_by(|&x, &y| turn(&ghosts[x], &ghosts[y]));
    let mut in_gap: Lookup = seed.map();
    // The ghosts that stay, by their kind, and by the other kinds that they offer.
    let (mut leading, mut offering) = (Blocks::default(), Blocks::default());
    let mut sure = Blocks::default();
    let insert = |blocks: &mut Blocks, kind: Kind, at: usize| {
        let Gap { lo, hi, .. } = ghosts[at].gap;
        blocks.insert(kind, lo, hi, at);
    };
    for at in (0..ghosts.len()).filter(|at| !is_between(at)) {
        let ghost = &ghosts[at];
        if ghost.nth == 1 && ghost.is_clear() {
            insert(&mut sure, ghost.kind(), at);
        }
    }
    for at in order {
        let ghost = &ghosts[at];
        let Gap { grouping, group, left, right, lo, hi } = ghost.gap;
        let [left, right] = [left, right].map(|line| line.unwrap_or(NO_LINE));
        let place = Key([grouping, group, left, right, 0, 0]);
        let any = |kept: &Blocks, kind: Kind, is_rival: &dyn Fn(&Ghost) -> bool| {
            kept.near(kind, lo, hi)
                .map(|at| &ghosts[at])
                .any(|other| ghost.overlaps(other) && is_rival(other))
        };
        let is_foreign = |other: &Ghost| ghost.gap.grouping != other.gap.grouping;
        let is_foreign = |other: &Ghost| is_foreign(other) && other.kind() != ghost.kind();
        let mut sisters = kinds.sisters(ghost.kind()).iter();
        let is_beaten = in_gap.get(&place).is_some_and(|&kind| kind != ghost.kind())
            || sisters.any(|&kind| any(&leading, kind, &|other| !ghost.has_another_key(other)))
            || ghost.others().any(|kind| any(&leading, kind, &is_foreign))
            || any(&offering, ghost.kind(), &is_foreign)
            || ghost.others[0] != NONE
                && core::iter::once(ghost.kind())
                    .chain(ghost.others())
                    .any(|kind| any(&sure, kind, &|other| !ghost.has_another_key(other)));
        keep[at] = !is_beaten;
        if !is_beaten {
            in_gap.insert(place, ghost.kind());
            insert(&mut leading, ghost.kind(), at);
            for kind in ghost.others() {
                insert(&mut offering, kind, at);
            }
        }
    }
    keep
}

/// In `settle`, the one that comes first may drive out the others.
pub fn turn(x: &Ghost, y: &Ghost) -> Ordering {
    let knows = |x: &Ghost| (x.gap.grouping > 0, x.rule.family == Family::BetweenAfterTwo);
    let vote = y.share.compare(x.share).then_with(|| knows(y).cmp(&knows(x)));
    vote.then_with(|| y.odds.compare(x.odds)).then_with(|| x.place().cmp(&y.place()))
}

/// In a group, `T` may be expected directly after `a`, and also after the line that follows `a`. That
/// is one missing line. A rule that looks at one side gives way to a better one in the gap beside it.
fn drop_neighbours(ghosts: &[Ghost], keep: &mut [bool]) {
    let is_near =
        |ghost: &Ghost| ghost.gap.grouping > 0 && ghost.nth == 1 && !ghost.rule.family.is_rhythm();
    // Each with the gap that it lies beside: the line between the two, and on which side it is.
    let mut beside: Vec<[u32; 6]> = Vec::new();
    let ends = |ghost: &Ghost| [(ghost.gap.left, false), (ghost.gap.right, true)];
    let key = |ghost: &Ghost, line: u32, is_right: bool, at: usize| {
        let Gap { grouping, group, .. } = ghost.gap;
        [grouping, group, ghost.kind(), line, u32::from(is_right), at as u32]
    };
    for (at, ghost) in ghosts.iter().enumerate().filter(|(_, ghost)| is_near(ghost)) {
        for (line, is_right) in ends(ghost) {
            beside.extend(line.map(|line| key(ghost, line, is_right, at)));
        }
    }
    beside.order();
    for (at, ghost) in ghosts.iter().enumerate() {
        if !is_near(ghost) || !ghost.rule.family.is_one_sided() {
            continue;
        }
        // The gap that ends where this one begins, and the other way round.
        keep[at] = !ends(ghost).into_iter().any(|(line, is_right)| {
            let Some(line) = line else { return false };
            let first = key(ghost, line, !is_right, 0);
            let from = beside.partition_point(|other| *other < first);
            let others = beside[from..].iter().take_while(|other| other[..5] == first[..5]);
            others.map(|other| &ghosts[other[5] as usize]).any(|other| {
                other.rule.family.is_between()
                    || other.rule.family != ghost.rule.family
                        && other.odds.compare(ghost.odds).is_gt()
            })
        });
    }
}

/// Which of two ghosts of the same line is reported. One that stands for many lines comes first, and
/// last one that knows a number only. Between them one that is sure of its every fixed word, then the
/// one with the better odds.
pub fn who_speaks(x: &Ghost, y: &Ghost) -> Ordering {
    let is_many = |ghost: &Ghost| ghost.is_long() && ghost.kind() != ANY;
    let order = is_many(y).cmp(&is_many(x));
    let order = order.then_with(|| (x.kind() == ANY).cmp(&(y.kind() == ANY)));
    let order = order.then_with(|| y.is_clear().cmp(&x.is_clear()));
    order.then_with(|| y.odds.compare(x.odds)).then_with(|| x.place().cmp(&y.place()))
}

/// Ghosts that stand for one missing line. The first is reported whole: narrowing its place to the
/// overlap broke promises.
pub struct Line {
    pub ghosts: Vec<Ghost>,
}

impl Line {
    /// Can this ghost stand for the same line? It must agree with every other one: a report on a
    /// whole day at one address must not swallow the lines that two sessions of that day lack.
    ///
    /// One exception. In the whole file, a rule about the line before the gap and a rule about the line
    /// after it may name two different places, because other jobs write in between. Each of them says
    /// the same as a rule that knows the job and rests on the same line.
    pub fn accepts(&self, ghost: &Ghost) -> bool {
        self.ghosts.iter().any(|job| is_tied(ghost, job))
            || self.ghosts.iter().all(|other| is_same_line(ghost, other))
    }
}

/// Does a rule of the whole file say the same as one that knows the job, because both rest on the
/// same line?
pub fn is_tied(ghost: &Ghost, job: &Ghost) -> bool {
    let knows_job = job.gap.grouping > 0 && !job.rule.family.is_rhythm();
    if ghost.gap.grouping != 0 || !knows_job || !is_same_line(ghost, job) {
        return false;
    }
    let is_same = |x: Option<u32>, y: Option<u32>| x.is_some() && x == y;
    let left = is_same(ghost.gap.left, job.gap.left);
    let right = is_same(ghost.gap.right, job.gap.right);
    match ghost.rule.family {
        Family::After => left,
        Family::Before => right,
        Family::Between | Family::BetweenAfterTwo => left || right,
        _ => false,
    }
}

impl Line {
    /// Might it take in this ghost if the others were shared out in another way? The numbers that
    /// are absent go to the lines with room for one, and one more changes who gets which.
    pub fn may_accept(&self, ghost: &Ghost) -> bool {
        if ghost.kind() != ANY {
            return self.accepts(ghost);
        }
        let mut named = self.ghosts.iter().filter(|other| other.kind() != ANY).peekable();
        match named.peek() {
            Some(_) => named.all(|other| is_same_line(ghost, other)),
            None => self.accepts(ghost),
        }
    }
}

/// Ghosts of one kind in places that overlap are one missing line, unless one rule or one grouping
/// tells them apart. A number that is absent belongs to a line that another rule names there, if
/// that line has none yet.
pub fn merge(ghosts: &[Ghost]) -> Vec<Line> {
    let mut ghosts: Vec<&Ghost> = ghosts.iter().collect();
    // Those that know a group come before those that only know the whole file.
    let is_last = |ghost: &Ghost| (ghost.kind() == ANY, !ghost.is_long(), ghost.gap.grouping == 0);
    ghosts.order_stably_by(|x, y| is_last(x).cmp(&is_last(y)).then_with(|| who_speaks(x, y)));
    let mut lines: Vec<Line> = Vec::new();
    // Under ANY stand all lines.
    let mut of_kind = Blocks::default();
    for ghost in ghosts {
        let Gap { lo, hi, .. } = ghost.gap;
        let known = of_kind.near(ghost.kind(), lo, hi).filter(|&at| lines[at].accepts(ghost));
        // A number goes to the line that has the least room for another.
        let found = match ghost.kind() {
            ANY => known.min_by_key(|&at| (lines[at].ghosts[0].gap.hi, at)),
            _ => known.min(),
        };
        let at = found.unwrap_or(lines.len());
        match found {
            Some(at) => lines[at].ghosts.push(*ghost),
            None => lines.push(Line { ghosts: Vec::from([*ghost]) }),
        }
        // A line that takes in another ghost may be found by either.
        of_kind.insert(ANY, lo, hi, at);
        if ghost.kind() != ANY {
            of_kind.insert(ghost.kind(), lo, hi, at);
        }
    }
    lines.iter_mut().for_each(|line| line.ghosts.order_stably_by(who_speaks));
    lines
}

pub fn is_same_line(x: &Ghost, y: &Ghost) -> bool {
    let knows_kind = x.kind() != ANY && y.kind() != ANY;
    if !x.overlaps(y) || knows_kind && x.kind() != y.kind() || x.has_another_key(y) {
        return false;
    }
    if !knows_kind && (x.is_long() || y.is_long()) {
        return false;
    }
    if x.rule == y.rule {
        return x.is_same_gap(y) && x.nth == y.nth;
    }
    // Two rules in one group that look at different gaps, unless one follows a rhythm: its gap lies
    // between two beats.
    x.gap.grouping != y.gap.grouping
        || x.is_same_gap(y)
        || x.rule.family.is_rhythm()
        || y.rule.family.is_rhythm()
}

/// A line placed into a gap in which another was placed first. It counts only if all the rules that
/// led to it may speak.
pub struct Placed {
    pub ghost: Ghost,
    pub via: Vec<Rule>,
}

/// What nor has to say about the file as it is.
pub struct Verdict {
    pub missing: Vec<Ghost>,
    pub unusual: Vec<Ghost>,
    pub edge: Vec<Ghost>,
}

/// Counts the ghosts of every rule, and keeps those of the rules that may speak. A gap in a rhythm
/// is one ghost, however many lines are missing from it. Those at the edge count against no rule, and
/// neither do those among the first lines, if the habits are those of good runs behind them.
pub fn hear(
    raw: &[Ghost],
    placed: &[Placed],
    at_the_edge: &[Ghost],
    accounts: &mut Accounts,
    kinds: &Kinds,
    files: &Files,
    seed: Seed,
) -> Verdict {
    let checked = files.checked();
    let counts = |ghost: &&Ghost| ghost.nth == 1 && !ghost.is_stop && ghost.gap.lo >= checked;
    for ghost in raw.iter().filter(counts) {
        accounts.entry(ghost.rule).or_default().ghosts += 1;
    }
    // A habit that never failed in the good runs must be worth the one ghost that it is asked about.
    let least = u32::from(checked > 0);
    let label = |accounts: &Accounts, rule: &Rule| {
        let account = accounts.get(rule)?;
        Account { ghosts: account.ghosts.max(least), ..*account }.label(rule.family)
    };
    let speaks = |accounts: &Accounts, one: &Placed| {
        let mut rules = one.via.iter().chain([&one.ghost.rule]);
        rules.all(|rule| label(accounts, rule) == Some(Label::Missing))
    };
    // A rule is first judged by what it says by itself.
    let placed: Vec<&Placed> = placed.iter().filter(|one| speaks(accounts, one)).collect();
    for one in placed.iter().filter(|one| one.ghost.gap.lo >= checked) {
        accounts.entry(one.ghost.rule).or_default().ghosts += 1;
    }
    let placed = placed.into_iter().filter(|one| speaks(accounts, one)).map(|one| one.ghost);

    let with = |wanted: Label| {
        let speaks = |ghost: &&Ghost| label(accounts, &ghost.rule) == Some(wanted);
        let raw = raw.iter().filter(|ghost| !ghost.is_stop);
        raw.filter(speaks).copied().collect::<Vec<Ghost>>()
    };
    let settled = |ghosts: Vec<Ghost>| {
        let mut keep = settle(&ghosts, kinds, seed).into_iter();
        ghosts.into_iter().filter(|_| keep.next() == Some(true)).collect::<Vec<Ghost>>()
    };
    let mut missing = settled(with(Label::Missing));
    missing.extend(placed);
    // What is said already is not said again.
    let new = |said: &[Ghost], mut ghosts: Vec<Ghost>| {
        let shelf = Shelf::new(said.iter().map(|ghost| (*ghost, 0)));
        ghosts.retain(|ghost| {
            !shelf
                .overlapping(ghost.gap.lo, ghost.gap.hi)
                .any(|(x, _)| is_same_line(x, ghost) || x.is_same_gap(ghost))
        });
        settled(ghosts)
    };
    let mut unusual = new(&missing, with(Label::Unusual));
    let speaks = |ghost: &&Ghost| label(accounts, &ghost.rule) == Some(Label::Missing);
    let edge = at_the_edge.iter().filter(speaks).copied().collect();
    let edge = new(&unusual, new(&missing, edge));
    unusual.extend(stops(raw, accounts, seed));
    Verdict { missing, unusual, edge }
}

/// The long silences of clocks that stood still once or twice, and the jumps of numbers that began
/// anew. More often than that it is a habit.
fn stops(raw: &[Ghost], accounts: &Accounts, seed: Seed) -> Vec<Ghost> {
    let mut often: Accounts = seed.map();
    for ghost in raw.iter().filter(|ghost| ghost.is_stop) {
        often.entry(ghost.rule).or_default().ghosts += 1;
    }
    let is_rare = |ghost: &&Ghost| {
        let account = accounts.get(&ghost.rule).filter(|account| account.guards >= LEAST_GUARDS);
        ghost.is_stop
            && often[&ghost.rule].ghosts as usize <= STOPS
            && account.is_some_and(|account| account.label(ghost.rule.family).is_some())
    };
    raw.iter().filter(is_rare).copied().collect()
}

/// Ghosts sorted by their place, to find quickly those that overlap another. Each comes with the
/// number of the missing line that it stands for.
pub struct Shelf {
    sorted: Vec<(Ghost, u32)>,
    ends: Ends,
}

impl Shelf {
    pub fn new(ghosts: impl Iterator<Item = (Ghost, u32)>) -> Shelf {
        let mut sorted: Vec<(Ghost, u32)> = ghosts.collect();
        sorted.order_stably_by_key(|(ghost, _)| ghost.place());
        Shelf { ends: Ends::new(sorted.iter().map(|x| x.0.gap.hi).collect()), sorted }
    }

    pub fn overlapping(&self, lo: u32, hi: u32) -> impl Iterator<Item = &(Ghost, u32)> {
        let end = self.sorted.partition_point(|(other, _)| other.gap.lo < hi);
        self.ends.after(lo, end).map(|at| &self.sorted[at])
    }
}

/// The order of the reports: guards for each ghost, then odds, then place.
pub fn rank(lines: &mut [Line], accounts: &Accounts) {
    let worth = |ghost: &Ghost| {
        let account = accounts[&ghost.rule];
        Fraction(u64::from(account.guards), u64::from(account.ghosts.max(1)))
    };
    lines.order_stably_by(|x, y| {
        let (x, y) = (&x.ghosts[0], &y.ghosts[0]);
        let order = worth(y).compare(worth(x));
        order.then_with(|| y.odds.compare(x.odds)).then_with(|| x.place().cmp(&y.place()))
    });
}
