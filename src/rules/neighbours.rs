//! The rules that look at the neighbours of a gap: does `T` belong between `a` and `b`, or directly
//! after `a`, or directly before `b`? docs/engine.md sections 6 and 7.
//!
//! The same sums serve for a gap and for a line that is there: each is judged as if the missing
//! line stood in its place. That is what makes a promise hold.

use alloc::vec::Vec;

use super::{
    Accounts, Family, Fraction, Gap, Ghost, Gone, Model, Placed, Reasons, Rule, are_sisters,
    is_gone,
};
use crate::groups::{END, Grouping, Hole, NONE, START};
use crate::hash::{Map, Seed};
use crate::kinds::Kind;
use crate::settings::*;

const FAMILIES: [Family; 4] =
    [Family::Between, Family::BetweenAfterTwo, Family::After, Family::Before];

/// What a rule looks at: the kind before `a`, then `a` and `b`. NONE where it does not ask.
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
    /// The kinds on either side of it: two before, two after. NONE where the rule does not ask.
    around: [Kind; 4],
    /// Another line of that kind is gone as well.
    twice: bool,
    /// A kind that loses a vote while all others win one. Otherwise NONE.
    behind: Kind,
    /// The loss of a line elsewhere gives every kind one more vote: what stood on either side of
    /// that line then stands side by side.
    ahead: bool,
}

const NO_LOSS: Loss =
    Loss { of: NONE, around: [NONE; 4], twice: false, behind: NONE, ahead: false };

/// How much of what speaks against a line is left out.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Excuse {
    /// This very gap, and the ghosts that the rule has now are put back.
    Given,
    /// This very gap only.
    Refused,
    /// This gap and one more like it.
    Eased,
    /// Nothing. One side of the gap is a line that was only just placed there.
    Placed,
}

impl Loss {
    fn new(of: Kind, before: Kind, [a, b]: [Kind; 2], next: Kind) -> Loss {
        // The rules that look at one or two lines do not ask what stands further away.
        let next = if before == NONE { NONE } else { next };
        Loss { of, around: [before, a, b, next], ..NO_LOSS }
    }
}

/// What followed what in one grouping, as it will be when the line is gone and its neighbours stand
/// side by side.
#[derive(Clone, Copy)]
struct Counted<'t> {
    table: &'t Grouping,
    loss: Loss,
}

impl Counted<'_> {
    fn same<const N: usize>(&self, x: &[Kind; N], y: &[Kind; N]) -> i64 {
        i64::from(self.loss.of != NONE && x == y)
    }

    fn pairs(&self, x: Kind, y: Kind) -> i64 {
        let Loss { of, around: [_, a, b, _], .. } = self.loss;
        let is = |other: [Kind; 2]| self.same(&[x, y], &other);
        i64::from(self.table.pairs(x, y)) - is([a, of]) - is([of, b]) + is([a, b])
    }

    fn triples(&self, x: Kind, y: Kind, w: Kind) -> i64 {
        let Loss { of, around: [z, a, b, next], .. } = self.loss;
        let is = |other: [Kind; 3]| self.same(&[x, y, w], &other);
        let gone = is([z, a, of]) + is([a, of, b]) + is([of, b, next]);
        i64::from(self.table.triples(x, y, w)) - gone + is([z, a, b]) + is([a, b, next])
    }

    fn count_of(&self, t: Kind) -> i64 {
        i64::from(self.table.count_of(t)) - self.same(&[t], &[self.loss.of])
    }

    /// How often anything followed `side`, or came before it.
    fn beside(&self, side: Kind, is_after: bool) -> i64 {
        i64::from(self.table.beside(side, is_after).1) - self.same(&[side], &[self.loss.of])
    }
}

/// How often each kind of spot has a ghost now. A rule that has found something true must not go
/// silent because of it, so these are put back before counting what it guards.
type Suspects = Map<Spot, u32>;

/// What a rule would say if this line were gone, and what else the loss would change.
#[derive(Clone, Copy)]
pub struct Guard {
    pub line: u32,
    pub ghost: Ghost,
    /// The line lies in the place that the report would name. If not, the rule guards nothing, but
    /// it may still speak in place of one that does.
    pub holds: bool,
    /// The same, however far the place may shrink with the loss.
    pub inside: bool,
    /// The rule would also speak up if another line of this kind had gone before, and if the ghosts
    /// that it has now still counted against it.
    pub firm: bool,
    /// Gaps that the rule would then see.
    pub gaps: u32,
    /// Lines beside it that the rule guards too, and perhaps not any more.
    pub kin: u32,
}

pub struct Neighbours<'m> {
    model: &'m Model<'m>,
    /// Lines that are taken for gone, while a whole group is tried.
    gone: Gone<'m>,
    suspects: Suspects,
    /// Answers already worked out, because the same neighbours come again and again.
    known: Map<(Spot, Loss, Excuse), Option<Best>>,
    /// Spots where nothing can have the odds, whichever line is lost. Most spots in a busy file are.
    hopeless: Map<Spot, bool>,
    votes: Vec<Vote>,
    /// Lines placed into a gap after another one.
    placed: Vec<Placed>,
    /// Ghosts that would appear where another kind took the lead.
    close: Vec<Ghost>,
    /// The rules that would complain about a group if nor were just sure that it is complete.
    nearly: Vec<Rule>,
    /// Ghosts that only one line explains away, with that line.
    held_back: Vec<(u32, Ghost)>,
}

/// `weight` is how many times `a T b` is to be expected, `c(a,T) * c(T,b) / c(T)`, times 2^32.
#[derive(Clone, Copy)]
struct Vote {
    kind: Kind,
    weight: u64,
    /// How often the kind stands in the grouping at all.
    count: i64,
    top: u64,
    bottom: u64,
}

impl<'m> Neighbours<'m> {
    pub fn new(model: &'m Model<'m>, gone: Gone<'m>, seed: Seed) -> Self {
        Neighbours {
            model,
            gone,
            suspects: seed.map(),
            known: seed.map(),
            hopeless: seed.map(),
            votes: Vec::new(),
            placed: Vec::new(),
            close: Vec::new(),
            nearly: Vec::new(),
            held_back: Vec::new(),
        }
    }

    /// The ghosts that would appear beside a line if it were gone, because it is the only simpler
    /// reason for that gap, or because the line before the gap would be another. Sorted by the line.
    /// To be called after `guards`.
    pub fn held_back(&mut self) -> Vec<(u32, Ghost)> {
        self.held_back.sort_by_key(|(line, _)| *line);
        core::mem::take(&mut self.held_back)
    }

    /// The ghosts in one gap that several lost lines have left.
    pub fn missing_in(&mut self, grouping: u32, group: u32, hole: &Hole) -> Vec<Ghost> {
        let gap = self.gap(grouping, group, hole.left, hole.right);
        let found = self.judge(&gap, hole.at, hole.before, hole.ends, None);
        let found: Vec<Ghost> = found.into_iter().flatten().map(|(_, ghost)| ghost).collect();
        self.place_more(&gap, hole.at, [hole.ends[1], hole.ends[2]], &found);
        found
    }

    /// The second and later lines of the gaps. To be called after `missing_now`.
    pub fn placed(&mut self) -> Vec<Placed> {
        core::mem::take(&mut self.placed)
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
                    let first = out.len();
                    for (spot, ghost) in self.judge(&gap, at, before, ends, None).iter().flatten() {
                        *self.suspects.entry(*spot).or_default() += 1;
                        out.push(*ghost);
                    }
                    self.place_more(&gap, at, [sequence[at], sequence[at + 1]], &out[first..]);
                    self.find_close(&gap, at, ends);
                }
                let [start, end] = table.nearly_known(about, &model.kinds);
                let last = lines.len();
                if let Some(start) = start {
                    let gap = self.gap(grouping, group, None, Some(lines[0]));
                    self.nearly(&gap, 0, [NONE, start, sequence[1]]);
                }
                if let Some(end) = end {
                    let gap = self.gap(grouping, group, Some(lines[last - 1]), None);
                    self.nearly(&gap, last, [sequence[last - 1], sequence[last], end]);
                }
            }
        }
        out
    }

    /// Where the votes for a gap are close, the loss of a line somewhere else can change which kind
    /// leads, and the rule for the other kind may then complain. And where the odds are just too low,
    /// the loss of one exception, or one more vote, can make them good enough.
    fn find_close(&mut self, gap: &Gap, at: usize, ends: [Kind; 3]) {
        if ends[1] == NONE || ends[2] == NONE {
            return;
        }
        for family in FAMILIES {
            let spot = spot_of(family, gap.grouping, ends);
            if family == Family::BetweenAfterTwo && spot.before == NONE {
                continue;
            }
            let second = match self.best(spot, NO_LOSS, Excuse::Given) {
                None => self.best(spot, Loss { ahead: true, ..NO_LOSS }, Excuse::Eased),
                Some(best) if best.others[0] == NONE && best.share.is_sure() => None,
                Some(best) => {
                    let behind = Loss { behind: best.kind, ..NO_LOSS };
                    let second = self.best(spot, behind, Excuse::Given);
                    second.filter(|second| second.kind != best.kind)
                }
            };
            let Some(second) = second else { continue };
            let ends = [ends[1], ends[2]];
            if self.is_due(family, gap, second.kind, ends, NO_LOSS, self.gone)
                && self.explain(gap, at, spot, second.kind, NO_LOSS, self.gone)
                    == Reasons::default()
            {
                self.close.push(self.ghost(family, gap, spot, &second));
            }
        }
    }

    /// Ghosts that appear if some gap changes hands. To be called after `missing_now`.
    pub fn close(&mut self) -> Vec<Ghost> {
        core::mem::take(&mut self.close)
    }

    /// What would be missing if the file showed the whole of every group. A group that begins near
    /// the start of the file, or ends near its end, may simply go on outside it. To be called last.
    pub fn at_the_edge(&mut self) -> Vec<Ghost> {
        let model = self.model;
        let mut out = Vec::new();
        for (grouping, table) in (0..).zip(&model.groups.all).skip(1) {
            for (group, about) in (0..).zip(&table.groups) {
                let lines = table.lines(about);
                let sequence = table.sequence(about, &model.kinds);
                let last = lines.len();
                let mut asked = Vec::new();
                if sequence[0] == NONE {
                    let gap = self.gap(grouping, group, None, Some(lines[0]));
                    asked.push((gap, 0, None, [NONE, START, sequence[1]]));
                }
                if sequence[last + 1] == NONE {
                    let gap = self.gap(grouping, group, Some(lines[last - 1]), None);
                    let before = last.checked_sub(2).map(|at| lines[at]);
                    asked.push((gap, last, before, [sequence[last - 1], sequence[last], END]));
                }
                for (gap, at, before, ends) in asked {
                    let found = self.judge(&gap, at, before, ends, None);
                    out.extend(found.into_iter().flatten().map(|(_, ghost)| ghost));
                }
            }
        }
        out
    }

    fn nearly(&mut self, gap: &Gap, at: usize, ends: [Kind; 3]) {
        let found = self.judge(gap, at, None, ends, None);
        self.nearly.extend(found.iter().flatten().map(|(_, ghost)| ghost.rule));
    }

    /// The rules that may see one more ghost, once for each, because a loss lets nor be sure that a
    /// group is complete. To be called after `missing_now`.
    pub fn nearly_seen(&mut self) -> Vec<Rule> {
        core::mem::take(&mut self.nearly)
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
                    let found = self.judge(&gap, at, before, ends, Some((line, next)));
                    for (_, ghost) in found.into_iter().flatten() {
                        places.push(at);
                        out.push(self.guard(line, ghost, ends, next));
                    }
                    if let [Some(&b), Some(&c)] = [lines.get(at + 1), lines.get(at + 2)] {
                        let gap = self.gap(grouping, group, Some(b), Some(c));
                        self.next_gap(line, &gap, at + 2, ends, next);
                    }
                }
                count_kin(&mut out[first..], &places);
            }
        }
        out.sort_by_key(|guard| guard.line);
        out
    }

    /// Without a line, the gap after the next one follows another pair of lines, and the rule that
    /// looks at three may expect something there: in `a a T a a T` the first `T` leaves four `a`,
    /// and `T` is expected after two of them.
    fn next_gap(&mut self, line: u32, gap: &Gap, at: usize, [z, a, b]: [Kind; 3], next: Kind) {
        if a == NONE || next == NONE {
            return;
        }
        let of = self.model.kinds.of(line);
        let spot = Spot { grouping: gap.grouping, before: a, a: b, b: next };
        let loss = Loss::new(of, z, [a, b], next);
        let Some(best) = self.best(spot, loss, Excuse::Refused) else { return };
        // The rule may see the same there already.
        let now = self.best(Spot { before: of, ..spot }, NO_LOSS, Excuse::Given);
        if now.is_some_and(|now| now.kind == best.kind)
            || self.explain(gap, at, spot, best.kind, loss, &[line]) != Reasons::default()
        {
            return;
        }
        let ghost = self.ghost(Family::BetweenAfterTwo, gap, spot, &best);
        self.held_back.push((line, ghost));
    }

    fn guard(&mut self, line: u32, mut ghost: Ghost, ends: [Kind; 3], next: Kind) -> Guard {
        let model = self.model;
        let (kinds, table) = (&model.kinds, &model.groups.all[ghost.gap.grouping as usize]);
        let (number, Gap { lo, hi, left, right, .. }) = (line + 1, ghost.gap);
        let holds = lo <= number && number <= hi;
        // At the open end of a group the place may be shorter after the loss.
        let is_near = |side: usize, end: Option<u32>| {
            end.is_some_and(|end| end.abs_diff(line) < table.least_step(side, kinds.of(end), end))
        };
        // And nor must still be sure that the group really starts and ends there.
        let family = ghost.rule.family;
        let is_sure = (kinds.lines().saturating_sub(left.unwrap_or(0) + 2) > table.most_reach
            || right.is_some()
            || family == Family::After)
            && match (left, right) {
                (None, Some(right)) => family == Family::Before || right - 1 > table.most_reach,
                (Some(left), _) if family == Family::BetweenAfterTwo && ends[0] == START => {
                    left > table.most_reach
                }
                _ => true,
            };
        let inside = is_sure
            && (left.is_some() || is_near(1, right))
            && (right.is_some() || is_near(0, left));
        // An open end reaches one line further, because one of the lines it counts is gone.
        if left.is_none() {
            ghost.gap.lo = lo.saturating_sub(1);
        }
        if right.is_none() {
            ghost.gap.hi = (hi + 1).min(kinds.lines() + 1);
        }

        let [_, a, b] = ends;
        let spot = spot_of(family, ghost.gap.grouping, ends);
        let once = Loss::new(kinds.of(line), spot.before, [a, b], next);
        let kind = kinds.of(line);
        let expects = ghost.kind();
        // The same winner, and the line is still among the names.
        let is_same = |best: Option<Best>| {
            best.is_some_and(|best| {
                let is_sister = !best.share.is_sure() && are_sisters(kinds, best.kind, kind);
                let is_named = best.kind == kind || best.others.contains(&kind) || is_sister;
                best.kind == expects && is_named
            })
        };
        let twice = Loss { twice: true, ..once };
        let mut firm = is_same(self.best(spot, twice, Excuse::Given));
        if ghost.others[0] != NONE || !ghost.is_clear() {
            // Where the votes are close, another of the kinds may take the lead.
            let rivals = Loss { behind: expects, ..once };
            firm &= is_same(self.best(spot, rivals, Excuse::Given));
        }
        let places = model.groups.places(line).iter();
        if places.filter(|place| place.grouping == ghost.gap.grouping).count() > 1 {
            // Its other group changes too.
            firm &= is_same(self.best(spot, twice, Excuse::Placed));
        }
        if self.suspects.contains_key(&spot) {
            let unexcused = self.best(spot, once, Excuse::Refused);
            firm &= is_same(unexcused);
            if let Some(best) = unexcused.filter(|best| best.kind == expects) {
                // What the report would really have. It decides which rule speaks.
                ghost.odds = best.odds;
            }
        }
        Guard { line, ghost, holds, inside, firm, gaps: 1, kin: 0 }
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

    /// What the four rules expect between `a` and `b`, the lines beside the gap.
    /// `lost` is a line that is there but whose loss is imagined, and the kind after `b`.
    fn judge(
        &mut self,
        gap: &Gap,
        at: usize,
        before: Option<u32>,
        ends: [Kind; 3],
        lost: Option<(u32, Kind)>,
    ) -> [Option<(Spot, Ghost)>; 4] {
        // While a whole group is tried, no other loss is imagined.
        let line = lost.map(|(line, _)| line);
        let gone = line.as_ref().map_or(self.gone, core::slice::from_ref);
        FAMILIES.map(|family| self.judge_by(family, gap, at, before, ends, lost, gone))
    }

    /// The same, by one of the rules. `gone` are all the lines that are not there, the lost one too.
    #[allow(clippy::too_many_arguments, reason = "the same as above, and one more")]
    fn judge_by(
        &mut self,
        family: Family,
        gap: &Gap,
        at: usize,
        before: Option<u32>,
        ends: [Kind; 3],
        lost: Option<(u32, Kind)>,
        gone: Gone,
    ) -> Option<(Spot, Ghost)> {
        let [z, a, b] = ends;
        if a == NONE || b == NONE || family == Family::BetweenAfterTwo && z == NONE {
            return None;
        }
        let spot = spot_of(family, gap.grouping, ends);
        let loss = lost.map_or(NO_LOSS, |(line, next)| {
            Loss::new(self.model.kinds.of(line), spot.before, [a, b], next)
        });
        let best = self.best(spot, loss, Excuse::Given)?;
        let line = lost.map(|(line, _)| line);
        if !self.is_due(family, gap, best.kind, [a, b], loss, gone) {
            return None;
        }
        let reasons = self.explain(gap, at, spot, best.kind, loss, gone);
        if reasons != Reasons::default() && line.is_some() {
            return None;
        }
        let mut ghost = self.ghost(family, gap, spot, &best);
        ghost.before = before.filter(|_| spot.before != NONE && z != START);
        if reasons != Reasons::default() {
            self.held_back.extend(reasons.lines().iter().map(|&line| (line, ghost)));
            return None;
        }
        Some((spot, ghost))
    }

    /// Counts the ghosts and the guards of one rule anew, now that some lines are gone. `gaps` are
    /// those where it may have a ghost: a group, and the line after the gap, or none at the end of
    /// the group. `lines` are those that it guarded. No more guards are counted than are `enough` for
    /// so many ghosts.
    pub fn count_anew(
        &mut self,
        rule: Rule,
        gaps: &[(u32, Option<u32>)],
        lines: &[u32],
        enough: impl Fn(u32) -> u32,
    ) -> (Vec<Ghost>, u32) {
        let model = self.model;
        let table = &model.groups.all[rule.grouping as usize];
        let mut ghosts = Vec::new();
        for &(group, right) in gaps {
            let marks = table.marks_without(group, &model.kinds, self.gone);
            let hole = table.around(group, right, &model.kinds, self.gone, marks);
            let Some(hole) = hole else { continue };
            let gap = self.gap(rule.grouping, group, hole.left, hole.right);
            let found =
                self.judge_by(rule.family, &gap, hole.at, hole.before, hole.ends, None, self.gone);
            if let Some((spot, ghost)) = found.filter(|(_, ghost)| ghost.rule == rule) {
                *self.suspects.entry(spot).or_default() += 1;
                ghosts.push(ghost);
            }
        }
        // All was learned while no ghost was put back.
        self.known.clear();
        self.hopeless.clear();
        let mut guards = 0;
        let enough = enough(ghosts.len() as u32);
        // The lines that are gone, and one more at a time.
        let mut gone = self.gone.to_vec();
        for &line in lines.iter().filter(|&&line| !is_gone(self.gone, line)) {
            if guards >= enough {
                break;
            }
            let its_place = gone.partition_point(|&other| other < line);
            gone.insert(its_place, line);
            let places = model.groups.places(line).iter().filter(|x| x.grouping == rule.grouping);
            let whole = (rule.grouping == 0).then_some(0);
            let is_guarded = places.map(|x| x.group).chain(whole).any(|group| {
                // Whether the group is complete is judged with this line still there.
                let marks = table.marks_without(group, &model.kinds, self.gone);
                let hole = table.around(group, Some(line), &model.kinds, &gone, marks);
                let Some(hole) = hole else { return false };
                let next = match hole.right {
                    Some(right) => {
                        table.after(group, right, &gone).map_or(marks[1], |x| model.kinds.of(x))
                    }
                    None => NONE,
                };
                let gap = self.gap(rule.grouping, group, hole.left, hole.right);
                let lost = Some((line, next));
                let found =
                    self.judge_by(rule.family, &gap, hole.at, hole.before, hole.ends, lost, &gone);
                let holds = gap.lo <= line + 1 && line < gap.hi;
                let kinds = &model.kinds;
                let is_right =
                    |ghost: &Ghost| ghost.rule == rule && ghost.names(kinds.of(line), kinds);
                holds && found.is_some_and(|(_, ghost)| is_right(&ghost))
            });
            gone.remove(its_place);
            guards += u32::from(is_guarded);
        }
        (ghosts, guards)
    }

    fn explain(
        &self,
        gap: &Gap,
        at: usize,
        spot: Spot,
        t: Kind,
        loss: Loss,
        gone: Gone,
    ) -> Reasons {
        let counted = Counted { table: &self.model.groups.all[gap.grouping as usize], loss };
        let pairs = |x: Kind, y: Kind| u32::try_from(counted.pairs(x, y)).unwrap_or(0);
        self.model.explain(gap, at, [spot.a, spot.b], t, gone, &pairs)
    }

    /// May a rule that looks at one side expect a `t` here? Not if one, or a line that differs from
    /// it in one word only, stands on the other side already. And in the whole file nothing is due
    /// after the last line of a kind, nor before the first: what has ended owes nothing. Where a group
    /// begins or ends, only what other groups have begun or ended with is due.
    fn is_due(
        &self,
        family: Family,
        gap: &Gap,
        t: Kind,
        [a, b]: [Kind; 2],
        loss: Loss,
        gone: Gone,
    ) -> bool {
        let (other, line, is_after) = match family {
            Family::After => (b, gap.left, true),
            Family::Before => (a, gap.right, false),
            _ => return true,
        };
        let counted = Counted { table: &self.model.groups.all[gap.grouping as usize], loss };
        let is_usual = match other {
            START => counted.pairs(START, t) > 0,
            END => counted.pairs(t, END) > 0,
            _ => true,
        };
        is_usual && !self.is_alike(t, other) && self.goes_on(gap.grouping, line, is_after, gone)
    }

    fn is_alike(&self, t: Kind, other: Kind) -> bool {
        t == other || are_sisters(&self.model.kinds, t, other)
    }

    fn goes_on(&self, grouping: u32, line: Option<u32>, is_after: bool, gone: Gone) -> bool {
        let Some(line) = line.filter(|_| grouping == 0) else {
            return true;
        };
        let kinds = &self.model.kinds;
        // The line under test may be of the same kind, and would be gone.
        let mut all = kinds.lines_of(kinds.of(line)).iter().filter(|&&x| !is_gone(gone, x));
        let edge = if is_after { all.next_back() } else { all.next() };
        edge != Some(&line)
    }

    fn ghost(&self, family: Family, gap: &Gap, spot: Spot, best: &Best) -> Ghost {
        let (kinds, table) = (&self.model.kinds, &self.model.groups.all[gap.grouping as usize]);
        let t = best.kind;
        // What is counted is what the report names, not only its first kind.
        let sisters = if best.share.is_sure() { &[] } else { kinds.sisters(t) };
        let others = best.others.iter().filter(|other| !sisters.contains(other));
        let named = core::iter::once(&t).chain(sisters);
        let named = named.chain(others.filter(|&&other| other != NONE)).copied();
        let Spot { before: z, a, b, .. } = spot;
        let (held, of) = match family {
            Family::After => (named.map(|t| table.pairs(a, t)).sum(), table.beside(a, true).1),
            Family::Before => (named.map(|t| table.pairs(t, b)).sum(), table.beside(b, false).1),
            // `b` may be one of the names, but it is what came instead.
            Family::BetweenAfterTwo => {
                let held = named.filter(|&t| t != b).map(|t| table.triples(z, a, t)).sum::<u32>();
                (held, held + table.triples(z, a, b))
            }
            _ => {
                let held = named.map(|t| table.triples(a, t, b)).sum::<u32>();
                (held, held + table.pairs(a, b))
            }
        };
        let beside = if a == NONE { b } else { a };
        Ghost {
            rule: Rule { family, grouping: gap.grouping, beside, expects: t },
            gap: *gap,
            before: None,
            odds: best.odds,
            share: best.share,
            others: best.others,
            nth: 1,
            numbers: None,
            step: 0,
            is_stop: false,
            held,
            of,
        }
    }

    /// Several lines may be missing from one gap. Once `T` stands after `a`, ask again between `T`
    /// and `b`, and once it stands before `b`, between `a` and `T`. The first of these lines is the
    /// one that `judge` has named already. `known` is all that it has said about the gap.
    fn place_more(&mut self, gap: &Gap, at: usize, [mut a, mut b]: [Kind; 2], known: &[Ghost]) {
        if a == NONE || b == NONE {
            return;
        }
        // Is this end of the gap a line of the file, or one that was only just placed?
        let (mut a_is_real, mut b_is_real) = (true, true);
        let mut via: Vec<Rule> = Vec::new();
        for nth in 1..=PLACED as u32 {
            let ask = |this: &mut Self, family: Family| {
                let (is_real, line, is_after, other) = match family {
                    Family::After => (a_is_real, gap.left, true, b),
                    Family::Before => (b_is_real, gap.right, false, a),
                    _ => (a_is_real && b_is_real, None, true, NONE),
                };
                let spot = spot_of(family, gap.grouping, [NONE, a, b]);
                let excuse = if is_real { Excuse::Given } else { Excuse::Placed };
                let best = this.best(spot, NO_LOSS, excuse)?;
                let table = &this.model.groups.all[gap.grouping as usize];
                let is_due = !family.is_one_sided()
                    || !this.is_alike(best.kind, other)
                        && (!is_real || this.goes_on(gap.grouping, line, is_after, this.gone))
                        && (other != START || table.pairs(START, best.kind) > 0 || nth > 1)
                        && (other != END || table.pairs(best.kind, END) > 0 || nth > 1);
                is_due.then_some((family, spot, best))
            };
            let found = ask(self, Family::After)
                .or_else(|| ask(self, Family::Before))
                .or_else(|| ask(self, Family::Between));
            let Some((family, spot, best)) = found else { return };
            if self.explain(gap, at, spot, best.kind, NO_LOSS, self.gone) != Reasons::default() {
                return;
            }
            let ghost = Ghost { nth, ..self.ghost(family, gap, spot, &best) };
            // No rule says the same twice about one gap.
            let is_new = !via.contains(&ghost.rule) && known.iter().all(|x| x.rule != ghost.rule);
            if nth > 1 && is_new {
                self.placed.push(Placed { ghost, via: via.clone() });
            }
            via.push(ghost.rule);
            match family {
                Family::After => (a, a_is_real) = (best.kind, false),
                Family::Before => (b, b_is_real) = (best.kind, false),
                _ => return,
            }
        }
    }

    /// The best kind for a spot, if its odds are good enough, with this very gap and the ghosts
    /// the rule has now left out of what speaks against it.
    fn best(&mut self, spot: Spot, loss: Loss, excuse: Excuse) -> Option<Best> {
        if self.is_hopeless(spot) {
            return None;
        }
        if let Some(best) = self.known.get(&(spot, loss, excuse)) {
            return *best;
        }
        let skip = match excuse {
            Excuse::Given if loss.of != NONE => 1 + self.suspects.get(&spot).copied().unwrap_or(0),
            Excuse::Given | Excuse::Refused => 1,
            Excuse::Eased => 2,
            Excuse::Placed => 0,
        };
        let best = match spot {
            Spot { a: NONE, .. } | Spot { b: NONE, .. } => self.elect_beside(spot, skip, loss),
            _ => self.elect(spot, skip, loss),
        };
        self.known.insert((spot, loss, excuse), best);
        best
    }

    /// A loss changes no count by more than two. If the best kind would fail the odds even then, no
    /// loss has to be looked at. Where the rule has ghosts now, a kind had the odds already.
    fn is_hopeless(&mut self, spot: Spot) -> bool {
        if let Some(known) = self.hopeless.get(&spot) {
            return *known;
        }
        let Spot { grouping, before: z, a, b } = spot;
        let table = &self.model.groups.all[grouping as usize];
        let suspects = self.suspects.get(&spot).copied().unwrap_or(0);
        let least = |against: u32| 2 * u64::from(against.saturating_sub(suspects + 3)) + 1;
        let most = |count: u32| u64::from(count) + 3;
        let has_hope = if a == NONE || b == NONE {
            let side = if b == NONE { a } else { b };
            let (kinds, all) = table.beside(side, b == NONE);
            let mut seen = kinds.iter().map(|&t| match b {
                NONE => table.pairs(side, t),
                _ => table.pairs(t, side),
            });
            seen.any(|seen| Fraction(2 * most(seen), least(all - seen)).reaches(ODDS))
        } else {
            let against = if z == NONE { table.pairs(a, b) } else { table.triples(z, a, b) };
            let ends = [a, b].into_iter().filter(|&t| t < NONE);
            // A loss can bring any kind after three of one kind.
            let (all, few) = match z == NONE || z == a && a == b {
                true => (Some(table.between(a, b)), None),
                false => (None, Some(table.between_after(z, a, b))),
            };
            let all = all.into_iter().flatten().chain(few.into_iter().flatten());
            all.chain(ends).any(|t| {
                let (first, second, all) = match z {
                    NONE => (table.pairs(a, t), table.pairs(t, b), table.count_of(t)),
                    z => (table.triples(z, a, t), table.triples(a, t, b), table.pairs(a, t)),
                };
                let product = u128::from(2 * most(first)) * u128::from(most(second));
                let all = u64::from(all.saturating_sub(3).max(1));
                product >= u128::from(ODDS) * u128::from(all) * u128::from(least(against))
            })
        };
        self.hopeless.insert(spot, !has_hope);
        !has_hope
    }

    /// The kind that nearly always comes directly after `a`, or directly before `b`. Its votes are
    /// the times it did, and all the other times speak against it.
    fn elect_beside(&self, spot: Spot, skip: u32, loss: Loss) -> Option<Best> {
        let kinds = &self.model.kinds;
        let table = &self.model.groups.all[spot.grouping as usize];
        let counted = Counted { table, loss };
        let is_after = spot.b == NONE;
        let side = if is_after { spot.a } else { spot.b };
        let seen = |t: Kind| match is_after {
            true => counted.pairs(side, t),
            false => counted.pairs(t, side),
        };
        // Judged as if one more stood in the gap.
        let votes = |t: Kind| {
            let more = i64::from(!(loss.twice && t == loss.of)) - i64::from(loss.behind == t);
            let more = more + i64::from(loss.ahead);
            u64::try_from(seen(t) + more).unwrap_or(0)
        };
        let all = table.beside(side, is_after).0;
        // Whoever has the odds has more votes than all others together, so there are no ties.
        let winner = all.iter().copied().max_by_key(|&t| votes(t))?;
        if winner >= NONE {
            return None;
        }
        let against = counted.beside(side, is_after) - seen(winner) - i64::from(skip);
        let against = u64::try_from(against).unwrap_or(0);
        let odds = Fraction(2 * votes(winner), 2 * against + 1);
        if !odds.reaches(ODDS) {
            return None;
        }
        // Not all that is listed still follows.
        let sisters = kinds.sisters(winner).iter();
        let sisters = sisters.filter(|&&t| all.binary_search(&t).is_ok() && seen(t) > 0);
        let theirs: u64 = sisters.map(|&t| votes(t)).sum();
        let share = Fraction(votes(winner), votes(winner) + theirs);
        Some(Best { kind: winner, odds, share, others: [NONE; NAMES - 1] })
    }

    /// Every kind that fits votes. The heaviest vote wins, and of equal ones the commoner kind, and
    /// then the one whose text comes first: the order in the file could change with the lost line.
    ///
    /// If a loss is imagined, all is counted as it will be when the line is gone and its neighbours
    /// stand side by side. Then each count of a kind is one more, because it is judged as if it
    /// stood in the gap.
    fn elect(&mut self, spot: Spot, skip: u32, loss: Loss) -> Option<Best> {
        let Spot { grouping, before: z, a, b } = spot;
        let table = &self.model.groups.all[grouping as usize];
        let counted = Counted { table, loss };
        let Loss { of, twice, behind, ahead, .. } = loss;
        let is_lost = of != NONE;
        let against = if z == NONE { counted.pairs(a, b) } else { counted.triples(z, a, b) };
        let against = 2 * u64::try_from(against - i64::from(skip)).unwrap_or(0) + 1;
        self.votes.clear();
        // Side by side for the first time, the neighbours may be candidates too.
        let known = |t: Kind| table.pairs(a, t) > 0 && table.pairs(t, b) > 0;
        let new = [a, if a == b { NONE } else { b }].into_iter();
        let new = new.filter(|&t| is_lost && t < NONE && !known(t));
        // Three in a row can be new because of the loss only with one of its neighbours.
        let (all, few) = match z == NONE || z == a && a == b {
            true => (Some(table.between(a, b)), None),
            false => (None, Some(table.between_after(z, a, b))),
        };
        let is_listed = |t: Kind| z == NONE || z == a && a == b || table.triples(z, a, t) > 0;
        let beside = [a, if a == b { NONE } else { b }].into_iter();
        let beside = beside.filter(|&t| t < NONE && known(t) && !is_listed(t));
        let all = all.into_iter().flatten().chain(few.into_iter().flatten()).chain(beside);
        for t in all.chain(new) {
            let (first, second, all) = match z {
                NONE => (counted.pairs(a, t), counted.pairs(t, b), counted.count_of(t)),
                z => (counted.triples(z, a, t), counted.triples(a, t, b), counted.pairs(a, t)),
            };
            let more = i64::from(!(twice && t == of));
            let more = more - i64::from(behind == t);
            let first = first + i64::from(ahead || behind != NONE && behind != t);
            let second = second + i64::from(ahead);
            let corrected = |count: i64| u64::try_from(count + more).unwrap_or(0);
            let (first, second, all) = (corrected(first), corrected(second), corrected(all));
            if first < 2 || second < 2 {
                continue;
            }
            let product = u128::from(first) * u128::from(second);
            self.votes.push(Vote {
                kind: t,
                weight: small((product << 32) / u128::from(all)),
                count: counted.count_of(t),
                top: small(2 * product),
                bottom: small(u128::from(all) * u128::from(against)),
            });
        }
        let kinds = &self.model.kinds;
        let order = |x: &Vote, y: &Vote| {
            let weight = y.weight.cmp(&x.weight).then(y.count.cmp(&x.count));
            weight.then_with(|| kinds.text(x.kind).cmp(kinds.text(y.kind)))
        };
        let winner = *self.votes.iter().min_by(|x, y| order(x, y))?;
        let odds = Fraction(winner.top, winner.bottom);
        if odds.compare(Fraction(ODDS, 1)).is_lt() {
            return None;
        }
        let sisters = kinds.sisters(winner.kind);
        // Only the first few are looked at one by one: the winner, its sisters, and those to name.
        let leading = NAMES + sisters.len();
        if self.votes.len() > leading {
            self.votes.select_nth_unstable_by(leading, order);
        }
        let first = leading.min(self.votes.len());
        self.votes[..first].sort_unstable_by(order);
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
        let rest = self.votes[1..first].iter().filter(|vote| !(with_sisters && is_sister(vote)));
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

/// What a rule of this family looks at, out of the kinds before the gap and the one after it.
fn spot_of(family: Family, grouping: u32, [z, a, b]: [Kind; 3]) -> Spot {
    let (before, a, b) = match family {
        Family::BetweenAfterTwo => (z, a, b),
        Family::After => (NONE, a, NONE),
        Family::Before => (NONE, NONE, b),
        _ => (NONE, a, b),
    };
    Spot { grouping, before, a, b }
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
        let same = earlier.chain(later).filter(|&other| {
            places[other] != places[at] && guards[other].holds && guards[other].ghost.rule == rule
        });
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
            .filter(|guard| guard.holds && guard.ghost.names(kind, &model.kinds))
            .map(|guard| (guard.ghost.rule, !(guard.firm && guard.inside)))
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
