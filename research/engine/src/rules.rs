//! The rules. `missing_now` lists the ghosts of the file as it stands. `guards` lists the ghosts
//! that would appear if one line went. Both use the same formulas, so that what is promised for a
//! line is what happens when the line is really deleted.

use crate::model::*;
use crate::settings::*;
use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Family {
    /// a, then T, then b: both halves are known.
    Between,
    /// The same, for one particular kind before a.
    BetweenAfterTwo,
    /// T nearly always comes directly after a.
    After,
    /// T nearly always comes directly before b.
    Before,
    /// A number that moves by a constant step.
    Number,
    /// A line that returns at a constant interval.
    Clock,
}

/// What the price test switches on or off: a family, in one grouping, expecting one kind next to
/// one other kind (`beside` is NONE for rhythms).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Rule {
    pub family: Family,
    pub grouping: usize,
    pub beside: Kind,
    pub kind: Kind,
}

/// A line that should exist and does not.
#[derive(Clone, Debug)]
pub struct Ghost {
    pub rule: Rule,
    pub key: Value,
    /// The lines of the group on either side of the gap.
    pub left: Option<usize>,
    pub right: Option<usize>,
    /// The missing line belongs after line `lo` and before line `hi`.
    pub lo: usize,
    pub hi: usize,
    /// How sure the rule is, in bits.
    pub score: f64,
    /// 1 for the first line missing from a gap, 2 for the second, and so on.
    pub nth: usize,
    /// The number the missing line should carry, and at which position.
    pub number: Option<(usize, i64)>,
    /// The rules that placed other lines in the gap first; all must be allowed to speak.
    pub via: Vec<Rule>,
    /// Its part of the votes that went to its kind and to those differing in one word.
    pub share: f64,
    /// Quite different kinds that may be missing in its place, when they fit nearly as well.
    pub others: Vec<Kind>,
    /// How many missing lines this one report stands for. More than one only in a long gap in
    /// numbers, which then begins at `number` and ends at `last`.
    pub lines: usize,
    pub last: Option<i64>,
    /// More likely a program that stopped, or a counter set anew, than lines that were lost. It
    /// is only ever unusual, and does not count against its rule.
    pub soft: bool,
    /// For a line that is still there: what losing it would do to the rule.
    pub loss: Loss,
}

impl Ghost {
    /// The kind of the missing line. ANY when only its number is known.
    pub fn kind(&self) -> Kind {
        self.rule.kind
    }

    /// Is its every word known? If not, a sister may be missing in its place.
    pub fn clear(&self) -> bool {
        self.share >= SURE
    }

    /// Does it name one kind, and know its every word?
    pub fn single(&self) -> bool {
        self.clear() && self.others.is_empty()
    }

    /// Is this the second, third ... line of a silence in a rhythm?
    pub fn repeats(&self) -> bool {
        self.nth > 1 && self.via.is_empty()
    }
}

/// What stands around a gap and what is expected in it. A place that a rule does not look at is NONE.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Spot {
    grouping: usize,
    before_a: Kind,
    a: Kind,
    b: Kind,
}

/// How many current ghosts stand at each kind of spot, and how many gaps each rhythm has. Putting
/// them back before counting what a rule guards ("excusing" the rule) keeps one missing line from
/// hiding the next.
#[derive(Default)]
pub struct Suspects {
    spots: HashMap<Spot, u32>,
    beats: HashMap<(usize, Kind, Beat), u32>,
}

/// What the loss of a guarded line would do to the rule that guards it.
#[derive(Clone, Copy, Debug)]
pub struct Loss {
    /// Would the rule still guard a line like this if it had lost another one before?
    pub firm: bool,
    /// The gaps it would see. Two when the line stands between equal ones: in "a, a, T, a, a, T"
    /// the first T leaves four a, and T is expected after the second and after the third.
    pub gaps: usize,
    /// Lines beside it that the rule guards too, and might not once this one is gone.
    pub kin: usize,
}

/// The line whose loss is imagined: its kind, and how many lines like it are gone already.
#[derive(Clone, Copy, Default)]
struct Mine {
    kind: Option<Kind>,
    less: f64,
}

#[derive(Clone, Copy)]
pub struct Gap {
    grouping: usize,
    key: Value,
    left: Option<usize>,
    right: Option<usize>,
    lo: usize,
    hi: usize,
}

impl Gap {
    fn ghost(&self, family: Family, beside: Kind, kind: Kind, score: f64) -> Ghost {
        let &Gap { grouping, key, left, right, lo, hi } = self;
        let rule = Rule { family, grouping, beside, kind };
        Ghost {
            rule,
            key,
            left,
            right,
            lo,
            hi,
            score,
            nth: 1,
            number: None,
            via: vec![],
            share: 1.0,
            others: vec![],
            lines: 1,
            last: None,
            soft: false,
            loss: Loss { firm: true, gaps: 1, kin: 0 },
        }
    }
}

/// The kind that fits a gap best, how sure that is, its share of the votes that went to it and to
/// its sisters, and the other kinds that must be named with it.
struct Best {
    kind: Kind,
    score: f64,
    share: f64,
    others: Vec<Kind>,
}

fn get<K: std::hash::Hash + Eq>(table: &HashMap<K, u32>, key: K) -> f64 {
    table.get(&key).copied().unwrap_or(0) as f64
}

/// score = log2((regular + 1/2) / (irregular + 1/2))
fn rhythm_score(regular: usize, irregular: usize) -> f64 {
    ((regular as f64 + HALF) / (irregular as f64 + HALF)).log2()
}

/// How many times "a, T, b" is to be expected: c(a,T) * c(T,b) / c(T), where c counts how often its
/// arguments stood side by side. T must have been seen twice on each side, this time included.
fn expected(a_t: f64, t_b: f64, t: f64) -> Option<f64> {
    (a_t >= 2.0 && t_b >= 2.0).then(|| a_t * t_b / t)
}

/// In every formula a kind that is not in the file at this spot yet counts once more than it was
/// seen; the line whose loss is imagined (`mine`) has been counted already.
fn extra(t: Kind, mine: Mine) -> f64 {
    if mine.kind == Some(t) {
        -mine.less
    } else {
        1.0
    }
}

impl Model {
    /// Every kind votes with a weight and the heaviest wins; the first one wins a tie. `against`
    /// says how much speaks against it: score = log2(weight / (against + 1/2)).
    fn elect(&self, votes: Vec<(Kind, f64)>, against: impl Fn(Kind) -> f64) -> Option<Best> {
        let (kind, weight) = votes.iter().copied().reduce(|x, y| if y.1 > x.1 { y } else { x })?;
        if kind >= NONE {
            return None;
        }
        let sisters = &self.sisters[kind as usize];
        let theirs: f64 =
            votes.iter().filter(|x| sisters.binary_search(&x.0).is_ok()).map(|x| x.1).sum();
        let score = (weight / (against(kind).max(0.0) + HALF)).log2();
        let share = weight / (weight + theirs);
        let others = self.runners_up(kind, share, votes);
        Some(Best { kind, score, share, others })
    }

    /// The kinds to name beside the winner, so that together they have nearly all the votes. The
    /// winner's sisters are named with it already when its share of their votes is small.
    fn runners_up(&self, winner: Kind, share: f64, votes: Vec<(Kind, f64)>) -> Vec<Kind> {
        let sisters = &self.sisters[winner as usize];
        let named = |t: Kind| t == winner || share < SURE && sisters.binary_search(&t).is_ok();
        let all: f64 = votes.iter().map(|x| x.1).sum();
        let (inside, mut rest): (Vec<_>, Vec<_>) = votes.into_iter().partition(|x| named(x.0));
        let mut covered: f64 = inside.iter().map(|x| x.1).sum();
        rest.sort_by(|x, y| y.1.total_cmp(&x.1).then(x.0.cmp(&y.0)));
        let mut others = vec![];
        for (kind, weight) in rest {
            if covered >= SURE * all || others.len() + 1 == MAX_KINDS {
                break;
            }
            covered += weight;
            others.push(kind);
        }
        others
    }

    /// The best T for "a, T, b", against "a, b". `skip` of the times b directly followed a are
    /// left out.
    fn best_between(&self, g: usize, a: Kind, b: Kind, skip: f64, mine: Mine) -> Option<Best> {
        let table = &self.groupings[g];
        let vote = |&t: &Kind| {
            let more = extra(t, mine);
            let (a_t, t_b) = (get(&table.pairs, (a, t)) + more, get(&table.pairs, (t, b)) + more);
            Some((t, expected(a_t, t_b, get(&table.count, t) + more)?))
        };
        let votes = table.after.get(&a)?.iter().filter(|&&t| t < NONE).filter_map(vote).collect();
        self.elect(votes, |_| get(&table.pairs, (a, b)) - skip)
    }

    /// The same with one more kind z of history: c(z,a,T), c(a,T,b), c(a,T) and c(z,a,b) take the
    /// places of c(a,T), c(T,b), c(T) and c(a,b).
    fn best_after_two(
        &self,
        g: usize,
        [z, a, b]: [Kind; 3],
        skip: f64,
        mine: Mine,
    ) -> Option<Best> {
        let table = &self.groupings[g];
        let vote = |&t: &Kind| {
            let more = extra(t, mine);
            let left = get(&table.triples, (z, a, t)) + more;
            let right = get(&table.triples, (a, t, b)) + more;
            Some((t, expected(left, right, get(&table.pairs, (a, t)) + more)?))
        };
        let votes = table.after.get(&a)?.iter().filter(|&&t| t < NONE).filter_map(vote).collect();
        self.elect(votes, |_| get(&table.triples, (z, a, b)) - skip)
    }

    /// "T nearly always comes directly after a", or with `after` false "directly before b":
    /// score = log2(c(a,T) / (times a was followed by anything else + 1/2))
    /// `skip` of those other times are left out. START and END are no lines: where one of them is
    /// the usual neighbour, nothing is missing.
    fn best_beside(
        &self,
        g: usize,
        side: Kind,
        after: bool,
        skip: f64,
        mine: Mine,
    ) -> Option<Best> {
        let table = &self.groupings[g];
        let (next, all) = match after {
            true => (table.after.get(&side)?, get(&table.followed, side)),
            false => (table.before.get(&side)?, get(&table.preceded, side)),
        };
        let seen = |t: Kind| get(&table.pairs, if after { (side, t) } else { (t, side) });
        let votes = next.iter().map(|&t| (t, seen(t) + extra(t, mine))).collect();
        // Nothing else comes near here: the winner has eight times the votes of all others.
        self.elect(votes, |t| all - seen(t) - skip).map(|x| Best { others: vec![], ..x })
    }

    /// Has T merely moved? True when a T near the gap stands where T does not belong: beside
    /// neither a nor b, and after a kind that T follows less than half as often as it follows a.
    /// Rules that look at one side only are judged on that side.
    fn moved(&self, gap: &Gap, at: usize, spot: Spot, t: Kind, mine: Option<usize>) -> bool {
        let Spot { grouping, a, b, .. } = spot;
        let table = &self.groupings[grouping];
        let group = &table.groups[&gap.key];
        // A line under test stands at `at` and is not one of the places to look at. Forgetting
        // that looked one place less far when promising than after a real loss.
        let after = at + usize::from(mine.is_some()) + MOVED_REACH;
        let near = at.saturating_sub(MOVED_REACH)..after.min(group.len());
        let line = |i: usize| Some(group[i] as usize).filter(|&l| Some(l) != mine);
        near.filter(|&i| line(i).is_some_and(|l| self.kind(l) == t)).any(|i| {
            let previous = (0..i).rev().find_map(line).map_or(START, |l| self.kind(l));
            let next = (i + 1..group.len()).find_map(line).map_or(END, |l| self.kind(l));
            let rarer = |x, y| get(&table.pairs, x) < get(&table.pairs, y) / 2.0;
            if a == NONE {
                next != b && rarer((t, next), (t, b))
            } else {
                previous != a && next != b && rarer((previous, t), (a, t))
            }
        })
    }

    /// Is there a simpler reason why T is not between the two lines of this gap?
    fn explained(&self, gap: &Gap, at: usize, spot: Spot, t: Kind, mine: Option<usize>) -> bool {
        self.moved(gap, at, spot, t, mine)
            || gap.grouping == 0 && self.next_in_its_job(gap, spot, t, mine)
            || gap.grouping > 0 && self.has_a_variant(gap, t, mine)
    }

    /// Several jobs write at the same time, so in the whole file their lines mix. T is not missing
    /// if it is the very next line of the same job as the line before the gap, or the one before
    /// in the job of the line after it.
    fn next_in_its_job(&self, gap: &Gap, spot: Spot, t: Kind, mine: Option<usize>) -> bool {
        let beside = |line: Option<usize>, forward: bool| {
            let Some(line) = line else { return false };
            let mut jobs = self.places_of[line].iter().filter(|p| p.grouping > 0);
            jobs.any(|p| {
                let group = &self.groupings[p.grouping].groups[&p.key];
                let split = group.partition_point(|&i| i as usize <= line);
                let other = |i: &&u32| Some(**i as usize) != mine && **i as usize != line;
                let next = match forward {
                    true => group[split..].iter().find(other),
                    false => group[..split].iter().rev().find(other),
                };
                next.is_some_and(|&i| self.kind(i as usize) == t)
            })
        };
        spot.a != NONE && beside(gap.left, true) || spot.b != NONE && beside(gap.right, false)
    }

    /// Does a line with the same key that differs from T in one word stand in the gap? A kind seen
    /// once or twice shares too few keys to be part of any group, so the rules do not see it.
    fn has_a_variant(&self, gap: &Gap, t: Kind, mine: Option<usize>) -> bool {
        let sisters = &self.sisters[t as usize];
        let stands = |i: usize| {
            Some(i) != mine
                && sisters.contains(&self.kind(i))
                && self.lines[i].values.contains(&gap.key)
        };
        let first = gap.left.map_or(gap.lo, |l| l + 1);
        let last = gap.right.unwrap_or(gap.hi).min(self.lines.len());
        !sisters.is_empty() && (first..last).any(stands)
    }

    /// Is `b` as good as a T, being the same but for one word? Then nothing is missing there.
    fn alike(&self, t: Kind, b: Kind) -> bool {
        t == b || b < NONE && t < NONE && self.sisters[t as usize].contains(&b)
    }

    /// What a rule expects after a line it does not expect after the last line of that kind in the
    /// whole file, nor before the first: something that has ended, or not yet begun, owes nothing.
    fn owes(&self, gap: &Gap, after: bool, mine: Option<usize>) -> bool {
        let Some(line) = (if after { gap.left } else { gap.right }) else { return true };
        // The line under test may be of the same kind, and would be gone.
        let mut all = self.lines_of[self.kind(line) as usize].iter().filter(|&&i| Some(i) != mine);
        let edge = if after { all.next_back() } else { all.next() };
        gap.grouping > 0 || edge != Some(&line)
    }

    /// The window of a gap. At the edge of a group it reaches as far as the longest step seen
    /// beside another line of that kind.
    pub fn gap(&self, grouping: usize, key: Value, left: Option<u32>, right: Option<u32>) -> Gap {
        let (left, right) = (left.map(|i| i as usize), right.map(|i| i as usize));
        let table = &self.groupings[grouping];
        let far = |side: usize, line: usize| table.longest_step(side, self.kind(line), line);
        let n = self.lines.len();
        let lo = left.unwrap_or_else(|| right.map_or(0, |r| r.saturating_sub(far(1, r))));
        let hi = right.unwrap_or_else(|| left.map_or(n, |l| (l + far(0, l)).min(n)));
        Gap { grouping, key, left, right, lo, hi }
    }

    /// What the rules expect between a and b. For a real gap `mine` is None. To imagine the loss
    /// of a line, `mine` is that line and a and b are its neighbours; the rules are then scored
    /// with their suspects put back.
    pub fn judge(
        &self,
        gap: &Gap,
        at: usize,
        (z, a, b): (Option<Kind>, Kind, Kind),
        mine: Option<usize>,
        suspects: &Suspects,
    ) -> Vec<(Spot, Ghost)> {
        let g = gap.grouping;
        let t = mine.map(|i| self.kind(i));
        let mut out = vec![];
        // `own` is how often this very gap was counted as one without T.
        let mut ask =
            |family, before_a, a, b, own: f64, best: &dyn Fn(f64, Mine) -> Option<Best>| {
                let spot = Spot { grouping: g, before_a, a, b };
                let excused = if mine.is_some() { get(&suspects.spots, spot) } else { 0.0 };
                let ask = |less| {
                    best(own + excused, Mine { kind: t, less }).filter(|x| x.score >= MIN_BITS)
                };
                let Some(x) = ask(0.0) else { return };
                if self.explained(gap, at, spot, x.kind, mine) {
                    return;
                }
                let firm = mine.is_none() || ask(1.0).is_some_and(|y| y.kind == x.kind);
                let loss = Loss { firm, gaps: 1, kin: 0 };
                let beside = if a == NONE { b } else { a };
                let (share, others) = (x.share, x.others);
                let ghost = gap.ghost(family, beside, x.kind, x.score);
                out.push((spot, Ghost { share, others, loss, ..ghost }));
            };
        let real = if mine.is_none() { 1.0 } else { 0.0 };
        // In a run of T, two of the counted "a, b" pairs contain the line itself.
        let own = if t == Some(a) && a == b { 2.0 } else { real };
        ask(Family::Between, NONE, a, b, own, &|skip, t| self.best_between(g, a, b, skip, t));
        if let Some(z) = z {
            let best = |skip, t| self.best_after_two(g, [z, a, b], skip, t);
            ask(Family::BetweenAfterTwo, z, a, b, real, &best);
        }
        // When T stands on the other side already, nothing is missing on this one.
        let after =
            |skip, t| self.best_beside(g, a, true, skip, t).filter(|x| !self.alike(x.kind, b));
        if self.owes(gap, true, mine) {
            ask(Family::After, NONE, a, NONE, real, &after);
        }
        let before =
            |skip, t| self.best_beside(g, b, false, skip, t).filter(|x| !self.alike(x.kind, a));
        if self.owes(gap, false, mine) {
            ask(Family::Before, NONE, NONE, b, real, &before);
        }
        out
    }

    /// Every ghost in the file as it stands, and how many of them stand at each kind of spot.
    pub fn missing_now(&self) -> (Vec<Ghost>, Suspects) {
        let (mut out, mut suspects) = (vec![], Suspects::default());
        for (g, grouping) in self.groupings.iter().enumerate() {
            for (&key, group) in &grouping.groups {
                self.missing_in(g, key, group, &|_, _| true, &mut out, &mut suspects);
            }
        }
        (out, suspects)
    }

    /// The ghosts of one group. `look` is given the lines on either side of a gap, one before the
    /// first line of the file being -1, and says whether to look there.
    pub fn missing_in(
        &self,
        g: usize,
        key: Value,
        group: &[u32],
        look: &dyn Fn(i64, i64) -> bool,
        out: &mut Vec<Ghost>,
        suspects: &mut Suspects,
    ) {
        let sequence = self.sequence(&self.groupings[g], group);
        for at in 0..=group.len() {
            let (Some(a), Some(b)) = (sequence[at], sequence[at + 1]) else { continue };
            let left = at.checked_sub(1);
            let (before, after) = (left.map(|p| group[p]), group.get(at).copied());
            if !look(before.map_or(-1, |x| x as i64), after.map_or(i64::MAX, |x| x as i64)) {
                continue;
            }
            let gap = self.gap(g, key, before, after);
            let z = left.and_then(|p| sequence[p]);
            for (spot, ghost) in self.judge(&gap, at, (z, a, b), None, &Suspects::default()) {
                *suspects.spots.entry(spot).or_default() += 1;
                out.push(ghost);
            }
            self.chain(&gap, at, (a, b), out);
        }
        for ((kind, beat), stream) in self.streams(g, group) {
            for at in 1..stream.len() {
                let (left, right) = stream.split_at(at);
                if look(left[at - 1].0 as i64, right[0].0 as i64) {
                    let known = out.len();
                    self.silence(g, key, (kind, beat), left, right, out);
                    if out[known..].iter().any(|x| !x.soft) {
                        *suspects.beats.entry((g, kind, beat)).or_default() += 1;
                    }
                }
            }
        }
    }

    /// Once T stands after a, ask again between T and b; once T stands before b, ask between a
    /// and T. Stops when nothing is supported, or when what is expected beside one end is the
    /// other end. The first step repeats what `judge` has said and is not said again.
    fn chain(&self, gap: &Gap, at: usize, (mut a, mut b): (Kind, Kind), out: &mut Vec<Ghost>) {
        let g = gap.grouping;
        // 1 for an end that is a real line: its counts include this very gap. 0 once placed.
        let (mut real_a, mut real_b) = (1.0, 1.0);
        let mut via: Vec<Rule> = vec![];
        for nth in 1..=MAX_CHAIN {
            let enough = |x: &Best| x.score >= MIN_BITS;
            // The two ends of the gap must owe something. A line just placed always does.
            let after = self.best_beside(g, a, true, real_a, Mine::default()).filter(|x| {
                !self.alike(x.kind, b) && (real_a == 0.0 || self.owes(gap, true, None))
            });
            let before = || {
                self.best_beside(g, b, false, real_b, Mine::default()).filter(|x| {
                    !self.alike(x.kind, a) && (real_b == 0.0 || self.owes(gap, false, None))
                })
            };
            let between = || self.best_between(g, a, b, real_a * real_b, Mine::default());
            let (family, best, real, a_side, b_side) = if let Some(best) = after.filter(enough) {
                (Family::After, best, real_a, a, NONE)
            } else if let Some(best) = before().filter(enough) {
                (Family::Before, best, real_b, NONE, b)
            } else if let Some(best) = between().filter(enough) {
                (Family::Between, best, real_a * real_b, a, b)
            } else {
                return;
            };
            let t = best.kind;
            let spot = Spot { grouping: g, before_a: NONE, a: a_side, b: b_side };
            if self.explained(gap, at, spot, t, None) {
                return;
            }
            let beside = if family == Family::Before { b } else { a };
            let (share, others) = (best.share, best.others);
            let ghost = Ghost { share, others, ..gap.ghost(family, beside, t, best.score) };
            let rule = ghost.rule;
            if real == 0.0 {
                out.push(Ghost { nth, via: via.clone(), left: None, right: None, ..ghost });
            }
            via.push(rule);
            match family {
                Family::After => (a, real_a) = (t, 0.0),
                Family::Before => (b, real_b) = (t, 0.0),
                _ => return,
            }
        }
    }

    /// Two neighbours of a rhythm that lie k steps apart miss k - 1 lines. They are the last line
    /// of `left` and the first of `right`.
    fn silence(
        &self,
        g: usize,
        key: Value,
        (kind, beat): (Kind, Beat),
        left: &[(usize, i64)],
        right: &[(usize, i64)],
        out: &mut Vec<Ghost>,
    ) {
        let Some(rhythm) = self.rhythm(g, kind, beat) else { return };
        let ((before, then), (after, now)) = (left[left.len() - 1], right[0]);
        let step = rhythm.step;
        // Rounded to the nearest; a number may also count down.
        let steps = (now - then + step.abs() / 2).div_euclid(step);
        // This gap is itself one of the irregular steps: leave it out.
        let irregular = (rhythm.total - rhythm.regular).saturating_sub(1);
        let score = rhythm_score(rhythm.regular, irregular);
        if steps < 2 || score < MIN_BITS {
            return;
        }
        let fits = beat.fits(now - then, steps * step, step);
        let gap = self.gap(g, key, Some(before as u32), Some(after as u32));
        let ghost = gap.ghost(beat.family(), NONE, kind, score);
        match beat {
            Beat::Clock if fits && steps <= MAX_STEPS => {
                for due in (1..steps).map(|k| then + k * step) {
                    // Each line has its own window: half a step either side of when it is due.
                    let time = |j: &usize| self.lines[*j].time;
                    let early = (before..after).rev().find(|j| time(j) <= due - step / 2);
                    let late = (before + 1..=after).find(|j| time(j) >= due + step / 2);
                    let (lo, hi) = (early.unwrap_or(before), late.unwrap_or(after));
                    let gap = Gap { lo, hi, ..gap };
                    let nth = ((due - then) / step) as usize;
                    out.push(Ghost { nth, ..gap.ghost(beat.family(), NONE, kind, score) });
                }
            }
            // After so long, or out of step, the program has probably stopped.
            Beat::Clock if steps >= MIN_STOP => out.push(Ghost { soft: true, ..ghost }),
            Beat::Number(slot) if fits => {
                let due =
                    |n: &i64| (n - then) % step == 0 && (1..steps).contains(&((n - then) / step));
                let found: BTreeSet<i64> =
                    self.near_by(slot, left, right, None).filter(due).collect();
                let lines = steps as usize - 1 - found.len();
                if steps > MAX_STEPS && lines > 0 {
                    // One report. A file cannot have lost more lines than it has, or hardly.
                    let (number, last) = (Some((slot, then + step)), Some(now - step));
                    let soft = lines > self.lines.len();
                    out.push(Ghost { number, last, lines, soft, ..ghost });
                } else if steps <= MAX_STEPS {
                    let absent = (1..steps).map(|k| then + k * step).filter(|n| !found.contains(n));
                    out.extend(absent.enumerate().map(|(k, n)| Ghost {
                        nth: k + 1,
                        number: Some((slot, n)),
                        ..ghost.clone()
                    }));
                }
            }
            _ => {}
        }
    }

    /// The numbers near a gap in a rhythm, among which one that is due may stand after all. They
    /// are those of the next few lines of the same rhythm on either side, because lines written
    /// at the same moment may swap places, and all numbers on the lines between, because other
    /// kinds may share them. `mine` is a line to read as if it were gone.
    fn near_by<'a>(
        &'a self,
        slot: usize,
        left: &'a [(usize, i64)],
        right: &'a [(usize, i64)],
        mine: Option<usize>,
    ) -> impl Iterator<Item = i64> + 'a {
        let (before, after) = (left[left.len() - 1].0, right[0].0);
        let same_rhythm = left.iter().rev().take(NEAR_BY).chain(right.iter().take(NEAR_BY));
        // Where the number is a key, the rest of its group says nothing about this line.
        let key = self.lines[before].values[slot];
        let mut places = self.places_of[before].iter();
        let tied = places.find(|p| p.grouping > 0 && p.key == key).map(|p| p.grouping);
        let whole = &self.groupings[0].groups[&WHOLE];
        let first = whole.partition_point(|&i| i as usize <= before);
        let between = whole[first..].iter().map(|&i| i as usize);
        let between = between.take_while(move |&i| i < after).filter(move |&i| Some(i) != mine);
        let loose = move |i: usize| {
            let is_key = move |v: Value| {
                let mut places = self.places_of[i].iter();
                places.any(|p| Some(p.grouping) == tied && p.key == v)
            };
            let values = self.lines[i].values.iter().copied().filter(move |&v| !is_key(v));
            values.filter_map(|v| self.numbers[v as usize])
        };
        same_rhythm.map(|x| x.1).chain(between.flat_map(loose))
    }

    /// A rhythm regular enough to listen to. A clock must be slow. A number shared by all kinds
    /// must stand in nearly every line, and then no kind has it as a number of its own.
    fn rhythm(&self, g: usize, kind: Kind, beat: Beat) -> Option<Rhythm> {
        let rhythm = *self.groupings[g].rhythms.get(&(kind, beat))?;
        if rhythm.step == 0 || rhythm.regular < MIN_REGULAR_STEPS {
            return None;
        }
        let allowed = match beat {
            Beat::Clock => rhythm.step >= MIN_PERIOD_MS,
            Beat::Number(_) if kind == ANY => {
                100 * (rhythm.total + 1) >= SHARED_BY_PERCENT * self.lines.len()
            }
            Beat::Number(slot) => self.counter().is_none_or(|x| x.0 != slot),
        };
        allowed.then_some(rhythm)
    }

    /// Would a reader of this ghost recognise line `i`?
    pub fn fits(&self, ghost: &Ghost, i: usize) -> bool {
        let (named, kind) = (ghost.kind(), self.kind(i));
        if named == ANY {
            return ghost.number.is_some_and(|(slot, first)| {
                let last = ghost.last.unwrap_or(first);
                let all = first.min(last)..=first.max(last);
                self.number(i, slot).is_some_and(|n| all.contains(&n))
            });
        }
        named == kind
            || ghost.others.contains(&kind)
            || named < NONE && !ghost.clear() && self.sisters[named as usize].contains(&kind)
    }

    /// For each line, the ghosts that would appear if it alone were deleted, worked out from the
    /// intact file.
    pub fn guards(&self, suspects: &Suspects) -> Vec<Vec<Ghost>> {
        let mut out: Vec<Vec<Ghost>> = vec![vec![]; self.lines.len()];
        for (g, grouping) in self.groupings.iter().enumerate() {
            for (&key, group) in grouping.groups.iter().filter(|x| x.1.len() >= 2) {
                for (&i, ghosts) in group.iter().zip(self.guards_in(g, key, group, suspects)) {
                    out[i as usize].extend(ghosts);
                }
                self.guards_by_rhythm(g, key, group, suspects, &mut out);
            }
        }
        out
    }

    /// The part of it that rests on the neighbours of each line in one group.
    fn guards_in(
        &self,
        g: usize,
        key: Value,
        group: &[u32],
        suspects: &Suspects,
    ) -> Vec<Vec<Ghost>> {
        let sequence = self.sequence(&self.groupings[g], group);
        let mut out: Vec<Vec<Ghost>> = vec![vec![]; group.len()];
        for (at, i) in group.iter().map(|&i| i as usize).enumerate() {
            // The line itself is number at + 1 of the sequence, which begins with START.
            let (Some(a), Some(b)) = (sequence[at], sequence[at + 2]) else { continue };
            let left = at.checked_sub(1);
            let gap = self.gap(g, key, left.map(|p| group[p]), group.get(at + 1).copied());
            let z = left.and_then(|p| sequence[p]);
            for (_, mut ghost) in self.judge(&gap, at, (z, a, b), Some(i), suspects) {
                if i < ghost.lo || ghost.hi < i {
                    continue;
                }
                // At the open end of a group the window may be a line shorter after the loss.
                let inside =
                    (gap.left.is_some() || ghost.lo < i) && (gap.right.is_some() || i < ghost.hi);
                ghost.loss.firm &= inside;
                let next = sequence.get(at + 3).copied().flatten();
                if let (Family::BetweenAfterTwo, Some(c), true) = (ghost.rule.family, next, a == b)
                {
                    let again = self.best_after_two(g, [a, b, c], 0.0, Mine::default());
                    let same = |x: Best| {
                        let named = x.kind == ghost.kind()
                            || ghost.others.contains(&x.kind)
                            || x.others.contains(&ghost.kind());
                        named && x.score >= MIN_BITS
                    };
                    ghost.loss.gaps += usize::from(again.is_some_and(same));
                }
                out[at].push(ghost);
            }
        }
        let rules: Vec<Vec<Rule>> =
            out.iter().map(|line| line.iter().map(|x| x.rule).collect()).collect();
        for (at, line) in out.iter_mut().enumerate() {
            for ghost in line {
                let beside = at.saturating_sub(2)..(at + 3).min(rules.len());
                let kin = beside.filter(|&k| k != at && rules[k].contains(&ghost.rule));
                ghost.loss.kin = kin.count();
            }
        }
        out
    }

    /// The part of it that rests on a number or a clock.
    fn guards_by_rhythm(
        &self,
        g: usize,
        key: Value,
        group: &[u32],
        suspects: &Suspects,
        out: &mut [Vec<Ghost>],
    ) {
        for ((kind, beat), stream) in self.streams(g, group) {
            let Some(rhythm) = self.rhythm(g, kind, beat) else { continue };
            // The loss turns two regular steps into one gap, which is excused like the others.
            let irregular = rhythm.total - rhythm.regular;
            let excused = suspects.beats.get(&(g, kind, beat)).map_or(0, |&n| n as usize);
            let score = |regular: usize, lost: usize, irregular: usize| {
                rhythm_score(regular.saturating_sub(2 * lost), irregular)
            };
            let guarded = score(rhythm.regular, 1, irregular - excused);
            if guarded < MIN_BITS {
                continue;
            }
            let n = self.lines.len() - 1;
            let common = kind != ANY || 100 * rhythm.total >= SHARED_BY_PERCENT * n;
            let (least, more) = (rhythm.least, rhythm.total - rhythm.least);
            let sure = score(least, 1, more) >= MIN_BITS
                && score(least, 2, more.saturating_sub(excused)) >= MIN_BITS;
            for at in 2..stream.len() {
                let [(left, before), (i, now), (right, after)] =
                    stream[at - 2..=at].try_into().unwrap();
                let step = rhythm.step;
                if !beat.fits(now - before, step, step)
                    || !beat.fits(after - now, step, step)
                    || !beat.fits(after - before, 2 * step, step)
                {
                    continue;
                }
                let still = |s: i64| beat.fits(after - before, 2 * s, s);
                let firm = common && sure && still(rhythm.range.0) && still(rhythm.range.1);
                let loss = Loss { firm, gaps: 1 + rhythm.more_gaps, kin: 2 };
                let mut number = None;
                if let Beat::Number(slot) = beat {
                    let ends = (&stream[..at - 1], &stream[at..]);
                    if self.near_by(slot, ends.0, ends.1, Some(i)).any(|n| n == now) {
                        continue;
                    }
                    number = Some((slot, now));
                }
                let gap = self.gap(g, key, Some(left as u32), Some(right as u32));
                let ghost = gap.ghost(beat.family(), NONE, kind, guarded);
                out[i].push(Ghost { number, loss, ..ghost });
            }
        }
    }

    /// The number running through lines of every kind: its position and rhythm.
    fn counter(&self) -> Option<(usize, Rhythm)> {
        (0..SHARED_COUNTERS).find_map(|slot| {
            let rhythm = self.rhythm(0, ANY, Beat::Number(slot))?;
            let score = rhythm_score(rhythm.regular, rhythm.total - rhythm.regular);
            (score >= MIN_BITS).then_some((slot, rhythm))
        })
    }

    /// Where a number runs through every line: its position and rhythm, and the number of a line
    /// missing between lines `lo` and `hi`. That is known when exactly one number is absent there.
    /// When none is, the missing line never had one. `leave_out` is the line itself when it is
    /// still in the file.
    pub fn counted_between(
        &self,
        lo: usize,
        hi: usize,
        leave_out: Option<usize>,
    ) -> Option<(usize, Rhythm, Option<i64>)> {
        let (slot, rhythm) = self.counter()?;
        let numbers = |from: usize, to: usize| -> Vec<i64> {
            let lines = (from..=to.min(self.lines.len() - 1)).filter(|&i| Some(i) != leave_out);
            lines.filter_map(|i| self.number(i, slot)).collect()
        };
        let inside = numbers(lo, hi);
        if inside.len() < 2 {
            return None;
        }
        let near = numbers(lo.saturating_sub(NEAR_BY), hi + NEAR_BY);
        let due = inside.windows(2).flat_map(|w| {
            let whole = (w[1] - w[0]) % rhythm.step == 0;
            let steps = if whole { (w[1] - w[0]) / rhythm.step } else { 0 };
            (1..steps).map(move |k| w[0] + k * rhythm.step)
        });
        let mut absent = due.filter(|n| !near.contains(n));
        let number = absent.next();
        Some((slot, rhythm, number.filter(|_| absent.next().is_none())))
    }
}

impl Beat {
    fn family(self) -> Family {
        match self {
            Beat::Number(_) => Family::Number,
            Beat::Clock => Family::Clock,
        }
    }

    /// Is a distance the one that is due? Numbers must match, clocks may be a little off.
    fn fits(self, distance: i64, due: i64, step: i64) -> bool {
        match self {
            Beat::Number(_) => distance == due,
            Beat::Clock => (distance - due).abs() <= slack(step),
        }
    }
}
