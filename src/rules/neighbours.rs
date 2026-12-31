//! The rules that look at both neighbours of a gap: does `T` belong between `a` and `b`?
//! docs/engine.md section 6.
//!
//! The same sums serve for a gap and for a line that is there: each is judged as if the missing
//! line stood in its place. That is what makes a promise hold.

use alloc::vec::Vec;

use super::{Accounts, Family, Fraction, Gap, Ghost, Mine, Model, Reason, Rule};
use crate::groups::{NONE, START};
use crate::hash::{Map, Seed};
use crate::kinds::Kind;
use crate::settings::*;

/// What a rule looks at: the kind before `a`, or NONE if it does not ask, then `a` and `b`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Spot {
    grouping: u32,
    before: Kind,
    a: Kind,
    b: Kind,
}

/// The kind that fits best.
#[derive(Clone, Copy)]
struct Best {
    kind: Kind,
    odds: Fraction,
    share: Fraction,
    others: [Kind; NAMES - 1],
}

/// Whose loss is imagined.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Loss {
    /// The kind of the line, or NONE at a real gap.
    of: Kind,
    /// Another line of that kind is gone as well.
    twice: bool,
}

const NO_LOSS: Loss = Loss { of: NONE, twice: false };

/// How often each kind of spot has a ghost now. A rule that has found something true must not go
/// silent because of it, so these are put back before counting what it guards.
type Suspects = Map<Spot, u32>;

/// What a rule would say if this line were gone, and what else the loss would change.
#[derive(Clone, Copy)]
pub struct Guard {
    pub line: u32,
    pub ghost: Ghost,
    /// It would also hold if another line of this kind had gone before.
    pub firm: bool,
    /// Gaps that the rule would then see. Two if the line stands between equal ones: in
    /// `a a T a a T` the first `T` leaves four `a`, and `T` is expected after two of them.
    pub gaps: u32,
    /// Lines beside it that the rule guards too, and perhaps not any more.
    pub kin: u32,
}

pub struct Neighbours<'m> {
    model: &'m Model<'m>,
    suspects: Suspects,
    /// Answers already worked out, because the same neighbours come again and again.
    known: Map<(Spot, Loss), Option<Best>>,
    votes: Vec<Vote>,
    /// Ghosts that only one line explains away, with that line.
    held_back: Vec<(u32, Ghost)>,
}

/// `weight` is how many times `a T b` is to be expected, `c(a,T) * c(T,b) / c(T)`, times 2^32.
#[derive(Clone, Copy)]
struct Vote {
    kind: Kind,
    weight: u64,
    top: u64,
    bottom: u64,
}

impl<'m> Neighbours<'m> {
    pub fn new(model: &'m Model<'m>, seed: Seed) -> Self {
        Neighbours {
            model,
            suspects: seed.map(),
            known: seed.map(),
            votes: Vec::new(),
            held_back: Vec::new(),
        }
    }

    /// The ghosts that would appear beside a line if it were gone, because it is the only simpler
    /// reason for that gap. Sorted by the line. To be called after `missing_now`.
    pub fn held_back(&mut self) -> Vec<(u32, Ghost)> {
        self.held_back.sort_by_key(|(line, _)| *line);
        core::mem::take(&mut self.held_back)
    }

    /// Every ghost in the file as it is. To be called before `guards`.
    pub fn missing_now(&mut self) -> Vec<Ghost> {
        let model = self.model;
        let mut out = Vec::new();
        for (grouping, table) in (0..).zip(&model.groups.all) {
            for (group, about) in (0..).zip(&table.groups) {
                let lines = table.lines(about);
                let sequence = table.sequence(about, &model.kinds);
                for at in 0..=lines.len() {
                    let (left, right) = (at.checked_sub(1).map(|i| lines[i]), lines.get(at));
                    let gap = self.gap(grouping, group, left, right.copied());
                    let before = at.checked_sub(2).map(|i| lines[i]);
                    let z = at.checked_sub(1).map_or(NONE, |i| sequence[i]);
                    let ends = [z, sequence[at], sequence[at + 1]];
                    for (spot, ghost) in self.judge(&gap, at, before, ends, None).iter().flatten() {
                        *self.suspects.entry(*spot).or_default() += 1;
                        out.push(*ghost);
                    }
                }
            }
        }
        out
    }

    /// For every line, what would be said if it alone were gone. Sorted by line.
    pub fn guards(&mut self) -> Vec<Guard> {
        let model = self.model;
        let mut out = Vec::new();
        for (grouping, table) in (0..).zip(&model.groups.all) {
            for (group, about) in (0..).zip(&table.groups) {
                let lines = table.lines(about);
                if lines.len() < 2 {
                    continue;
                }
                let sequence = table.sequence(about, &model.kinds);
                // The guards of this group, each with the place of its line.
                let first = out.len();
                let mut places = Vec::new();
                for (at, &line) in lines.iter().enumerate() {
                    let left = at.checked_sub(1).map(|i| lines[i]);
                    let gap = self.gap(grouping, group, left, lines.get(at + 1).copied());
                    let before = at.checked_sub(2).map(|i| lines[i]);
                    let z = at.checked_sub(1).map_or(NONE, |i| sequence[i]);
                    // The line itself is number `at + 1`, because the sequence begins with START.
                    let ends = [z, sequence[at], sequence[at + 2]];
                    let next = sequence.get(at + 3).copied().unwrap_or(NONE);
                    let found = self.judge(&gap, at, before, ends, Some(line));
                    for (_, ghost) in found.into_iter().flatten() {
                        if let Some(guard) = self.guard(line, ghost, ends, next) {
                            places.push(at);
                            out.push(guard);
                        }
                    }
                }
                count_kin(&mut out[first..], &places);
            }
        }
        out.sort_by_key(|guard| guard.line);
        out
    }

    fn guard(&mut self, line: u32, ghost: Ghost, ends: [Kind; 3], next: Kind) -> Option<Guard> {
        let (number, Gap { lo, hi, left, right, .. }) = (line + 1, ghost.gap);
        if number < lo || number > hi {
            return None;
        }
        // At the open end of a group the place may be shorter after the loss.
        let (kinds, table) =
            (&self.model.kinds, &self.model.groups.all[ghost.gap.grouping as usize]);
        let is_near = |side: usize, end: Option<u32>| {
            end.is_some_and(|end| end.abs_diff(line) < table.least_step(side, kinds.of(end), end))
        };
        let inside = (left.is_some() || is_near(1, right)) && (right.is_some() || is_near(0, left));
        let mut guard = Guard { line, ghost, firm: false, gaps: 1, kin: 0 };
        let [z, a, b] = ends;
        let before = if ghost.rule.family == Family::Between { NONE } else { z };
        let spot = Spot { grouping: ghost.gap.grouping, before, a, b };
        let kind = self.model.kinds.of(line);
        let again = self.best(spot, Loss { of: kind, twice: true });
        guard.firm = inside && again.is_some_and(|best| best.kind == ghost.kind());
        if ghost.rule.family == Family::BetweenAfterTwo && a == b && next != NONE {
            let after = Spot { before: a, a: b, b: next, ..spot };
            if let Some(best) = self.elect(after, 0, NO_LOSS) {
                let is_same = best.kind == ghost.kind()
                    || ghost.others().any(|other| other == best.kind)
                    || best.others.contains(&ghost.kind());
                guard.gaps += u32::from(is_same);
            }
        }
        Some(guard)
    }

    /// The place of a gap. At the end of a group it goes as far as the longest step seen beside
    /// another line of that kind.
    fn gap(&self, grouping: u32, group: u32, left: Option<u32>, right: Option<u32>) -> Gap {
        let table = &self.model.groups.all[grouping as usize];
        let kinds = &self.model.kinds;
        let far = |side, line| table.longest_step(side, kinds.of(line), line);
        let end = kinds.lines() + 1;
        let lo = match (left, right) {
            (Some(left), _) => left + 1,
            (None, Some(right)) => (right + 1).saturating_sub(far(1, right)),
            (None, None) => 0,
        };
        let hi = match (right, left) {
            (Some(right), _) => right + 1,
            (None, Some(left)) => (left + 1).saturating_add(far(0, left)).min(end),
            (None, None) => end,
        };
        Gap { grouping, group, left, right, lo, hi }
    }

    /// What the two rules expect between `a` and `b`, the lines beside the gap, or beside `mine`.
    fn judge(
        &mut self,
        gap: &Gap,
        at: usize,
        before: Option<u32>,
        [z, a, b]: [Kind; 3],
        mine: Mine,
    ) -> [Option<(Spot, Ghost)>; 2] {
        if a == NONE || b == NONE {
            return [None; 2];
        }
        let of = mine.map_or(NONE, |line| self.model.kinds.of(line));
        let families = [(Family::Between, NONE), (Family::BetweenAfterTwo, z)];
        families.map(|(family, z)| {
            if family == Family::BetweenAfterTwo && z == NONE {
                return None;
            }
            let spot = Spot { grouping: gap.grouping, before: z, a, b };
            let best = self.best(spot, Loss { of, twice: false })?;
            let t = best.kind;
            let reason = self.model.explain(gap, at, [a, b], t, mine);
            if reason != Reason::Nothing && (mine.is_some() || reason == Reason::Several) {
                return None;
            }
            let table = &self.model.groups.all[gap.grouping as usize];
            let (held, not) = match z {
                NONE => (table.triples(a, t, b), table.pairs(a, b)),
                z => (table.triples(z, a, t), table.triples(z, a, b)),
            };
            let ghost = Ghost {
                rule: Rule { family, grouping: gap.grouping, beside: a, expects: t },
                gap: *gap,
                before: before.filter(|_| z != NONE && z != START),
                odds: best.odds,
                share: best.share,
                others: best.others,
                held,
                of: held + not,
            };
            if let Reason::Only(line) = reason {
                self.held_back.push((line, ghost));
                return None;
            }
            Some((spot, ghost))
        })
    }

    /// The best kind for a spot, if its odds are good enough, with this very gap and the ghosts
    /// the rule has now left out of what speaks against it.
    fn best(&mut self, spot: Spot, loss: Loss) -> Option<Best> {
        if let Some(best) = self.known.get(&(spot, loss)) {
            return *best;
        }
        let Spot { before, a, b, .. } = spot;
        let skip = match loss.of {
            NONE => 1,
            // In a run of equal lines, two of the pairs contain the line itself.
            of => {
                let own = if before == NONE && of == a && a == b { 2 } else { 0 };
                own + self.suspects.get(&spot).copied().unwrap_or(0)
            }
        };
        let best = self.elect(spot, skip, loss);
        self.known.insert((spot, loss), best);
        best
    }

    /// Every kind that fits votes. The heaviest vote wins, and of equal ones the kind that appears
    /// first in the file.
    ///
    /// Each count of a kind is one more than was seen, because it is judged as if it stood here
    /// too. Only the kind whose loss is imagined has been counted already.
    fn elect(&mut self, spot: Spot, skip: u32, loss: Loss) -> Option<Best> {
        let Spot { grouping, before: z, a, b } = spot;
        let table = &self.model.groups.all[grouping as usize];
        let against = if z == NONE { table.pairs(a, b) } else { table.triples(z, a, b) };
        let against = 2 * u64::from(against.saturating_sub(skip)) + 1;
        self.votes.clear();
        for t in table.between(a, b) {
            let (first, second, all) = match z {
                NONE => (table.pairs(a, t), table.pairs(t, b), table.count_of(t)),
                z => (table.triples(z, a, t), table.triples(a, t, b), table.pairs(a, t)),
            };
            let corrected = |count: u32| match (loss.of == t, loss.twice) {
                (false, _) => u64::from(count) + 1,
                (true, false) => u64::from(count),
                (true, true) => u64::from(count).saturating_sub(1),
            };
            let (first, second, all) = (corrected(first), corrected(second), corrected(all));
            if first < 2 || second < 2 {
                continue;
            }
            let product = u128::from(first) * u128::from(second);
            self.votes.push(Vote {
                kind: t,
                weight: small((product << 32) / u128::from(all)),
                top: small(2 * product),
                bottom: small(u128::from(all) * u128::from(against)),
            });
        }
        self.votes.sort_unstable_by(|x, y| y.weight.cmp(&x.weight).then(x.kind.cmp(&y.kind)));
        let winner = *self.votes.first()?;
        let odds = Fraction(winner.top, winner.bottom);
        if odds.compare(Fraction(ODDS, 1)).is_lt() {
            return None;
        }
        let sisters = self.model.kinds.sisters(winner.kind);
        let is_sister = |vote: &&Vote| sisters.binary_search(&vote.kind).is_ok();
        let sum = |votes: &mut dyn Iterator<Item = &Vote>| {
            votes.fold(0u64, |sum, vote| sum.saturating_add(vote.weight))
        };
        let theirs = sum(&mut self.votes.iter().filter(is_sister));
        let share = Fraction(winner.weight, winner.weight.saturating_add(theirs));

        // Name the next kinds as well until they have nearly all votes together. If the winner's
        // sisters have many, they are named already.
        let everything = sum(&mut self.votes.iter());
        let with_sisters = !share.is_sure();
        let mut covered = share.0;
        if with_sisters {
            covered = share.1;
        }
        let rest = self.votes[1..].iter().filter(|vote| !(with_sisters && is_sister(vote)));
        let mut others = [NONE; NAMES - 1];
        for (other, vote) in others.iter_mut().zip(rest) {
            if Fraction(covered, everything).is_sure() {
                break;
            }
            *other = vote.kind;
            covered = covered.saturating_add(vote.weight);
        }
        Some(Best { kind: winner.kind, odds, share, others })
    }
}

/// Only a file far larger than nor reads could need more.
fn small(number: u128) -> u64 {
    u64::try_from(number).unwrap_or(u64::MAX)
}

/// `places` holds the place in the group of each guard's line, and rises.
fn count_kin(guards: &mut [Guard], places: &[usize]) {
    for at in 0..guards.len() {
        let rule = guards[at].ghost.rule;
        let near = |other: &usize| places[*other].abs_diff(places[at]) <= KIN;
        let earlier = (0..at).rev().take_while(near);
        let later = (at + 1..guards.len()).take_while(near);
        let same = earlier
            .chain(later)
            .filter(|&other| places[other] != places[at] && guards[other].ghost.rule == rule);
        guards[at].kin = same.count() as u32;
    }
}

/// Counts for each rule the lines it would speak up for.
pub fn count_guards(guards: &[Guard], model: &Model, seed: Seed) -> Accounts {
    let mut accounts: Accounts = seed.map();
    for of_line in guards.chunk_by(|a, b| a.line == b.line) {
        let kind = model.kinds.of(of_line[0].line);
        // A line in two groups of one grouping may be guarded twice by one rule. It counts once.
        let mut rules: Vec<(Rule, bool)> = (of_line.iter())
            .filter(|guard| guard.ghost.names(kind, &model.kinds))
            .map(|guard| (guard.ghost.rule, !guard.firm))
            .collect();
        rules.sort_unstable();
        rules.dedup_by_key(|(rule, _)| *rule);
        for (rule, is_loose) in rules {
            let account = accounts.entry(rule).or_default();
            account.guards += 1;
            account.firm += u32::from(!is_loose);
        }
    }
    accounts
}
