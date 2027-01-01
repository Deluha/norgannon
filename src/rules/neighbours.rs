//! The rules that look at the neighbours of a gap: does `T` belong between `a` and `b`, or directly
//! after `a`, or directly before `b`? docs/engine.md sections 6 and 7.
//!
//! The same sums serve for a gap and for a line that is there: each is judged as if the missing
//! line stood in its place. That is what makes a promise hold.

use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::hash::{Hash, Hasher};

use super::guards::{Guards, NO_LINE, Packed};
use super::{
    Account, Accounts, Family, Fraction, Gap, Ghost, Gone, Model, Placed, Reasons, Rule,
    are_sisters, is_gone,
};
use crate::groups::{END, Group, Grouping, Hole, NONE, Place, START};
use crate::hash::{Map, Seed};
use crate::kinds::Kind;
use crate::settings::*;
use crate::sort::Sort;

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

impl Spot {
    fn key(self) -> [Kind; 3] {
        [self.before, self.a, self.b]
    }

    /// The same as a key of a `Lookup`.
    fn whole(self) -> Key {
        self.with(NONE)
    }

    /// One more number, for a `Lookup` that holds several things about one spot.
    fn with(self, more: u32) -> Key {
        Key::new(self.grouping, [self.before, self.a, self.b, more, NONE])
    }
}

/// A grouping, and up to five kinds that follow each other in it.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Key([u32; 6]);

impl Key {
    fn new(grouping: u32, [a, b, c, d, e]: [Kind; 5]) -> Key {
        Key([grouping, a, b, c, d, e])
    }
}

impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Two at a time, because this is asked for every line.
        let (twos, _) = self.0.as_chunks::<2>();
        twos.iter().for_each(|[x, y]| state.write_u64(u64::from(*x) << 32 | u64::from(*y)));
    }
}

/// A number for each of those.
type Lookup = Map<Key, u32>;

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

/// What a loss changes for all kinds alike.
#[derive(Clone, Copy)]
enum Tone {
    Plain,
    /// One kind falls behind, so all others have a vote more.
    Behind,
    Ahead,
}

impl Tone {
    /// A loss that changes this and nothing else. END never votes.
    fn loss(self) -> Loss {
        match self {
            Tone::Plain => NO_LOSS,
            Tone::Behind => Loss { behind: END, ..NO_LOSS },
            Tone::Ahead => Loss { ahead: true, ..NO_LOSS },
        }
    }
}

impl Loss {
    fn tone(&self) -> Tone {
        match (self.ahead, self.behind) {
            (true, _) => Tone::Ahead,
            (_, NONE) => Tone::Plain,
            _ => Tone::Behind,
        }
    }

    /// The kinds whose votes this loss changes in a way of its own, each once. At a spot that looks at
    /// `a` and `b`, those two belong to them.
    fn special(&self, spot: Spot) -> impl Iterator<Item = Kind> + Clone {
        let Loss { of, around: [z, a, b, next], behind, .. } = *self;
        let all = [spot.a, spot.b, of, z, a, b, next, behind];
        let is_first = move |&at: &usize| all[at] != NONE && !all[..at].contains(&all[at]);
        (0..all.len()).filter(is_first).map(move |at| all[at])
    }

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

    /// The neighbours may be candidates too, although they are not among the kinds that fit.
    fn is_drawn_in(&self, Spot { before: z, a, b, .. }: Spot, t: Kind) -> bool {
        if t >= NONE || t != a && t != b {
            return false;
        }
        let is_known = self.table.pairs(a, t) > 0 && self.table.pairs(t, b) > 0;
        // Three in a row can be new because of the loss only with one of its neighbours.
        let is_listed = z == NONE || z == a && a == b || self.table.triples(z, a, t) > 0;
        // And they may stand side by side for the first time.
        if is_known { !is_listed } else { self.loss.of != NONE }
    }

    /// How often `t` has a vote at this spot. Twice only if the counts are being changed.
    fn chances(&self, spot: Spot, t: Kind) -> u32 {
        u32::from(self.table.fits(spot.key(), t)) + u32::from(self.is_drawn_in(spot, t))
    }

    /// The vote for `t` between the lines that the rule looks at, as if it stood there.
    fn vote(&self, spot: Spot, t: Kind) -> Option<Vote> {
        let Spot { before: z, a, b, .. } = spot;
        let Loss { of, twice, behind, ahead, .. } = self.loss;
        let (first, second, all) = match z {
            NONE => (self.pairs(a, t), self.pairs(t, b), self.count_of(t)),
            z => (self.triples(z, a, t), self.triples(a, t, b), self.pairs(a, t)),
        };
        let more = i64::from(!(twice && t == of));
        let more = more - i64::from(behind == t);
        let first = first + i64::from(ahead || behind != NONE && behind != t);
        let second = second + i64::from(ahead);
        let corrected = |count: i64| u64::try_from(count + more).unwrap_or(0);
        let (first, second, all) = (corrected(first), corrected(second), corrected(all));
        if first < 2 || second < 2 {
            return None;
        }
        let product = u128::from(first) * u128::from(second);
        Some(Vote {
            kind: t,
            weight: small((product << 32) / u128::from(all)),
            count: self.count_of(t),
            top: small(2 * product),
            all,
        })
    }

    /// How often anything followed `side`, or came before it.
    fn beside(&self, side: Kind, is_after: bool) -> i64 {
        i64::from(self.table.beside(side, is_after).1) - self.same(&[side], &[self.loss.of])
    }
}

/// How often each kind of spot has a ghost now. A rule that has found something true must not go
/// silent because of it, so these are put back before counting what it guards.
type Suspects = Lookup;

/// What a rule would say about any line with the same kinds around it, if nothing explains the gap.
#[derive(Clone, Copy)]
struct Saying {
    /// The number in `Guards` of all that such guards have in common.
    common: u32,
    expects: Kind,
    firm: bool,
    /// Still firm if the line stands in another group of the grouping as well, which then changes too.
    firm_twice: bool,
}

/// What several rules would say about one line.
type Sayings = [Option<Saying>; 3];

/// Under these the other two lists are found in `places`. A poll stands under its `Tone`.
const FREQUENT: u32 = 10;
const STRONGEST: u32 = 11;

/// Stands for `Sayings` without any.
const SILENCE: u32 = u32::MAX;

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
    /// Lines beside it that a rhythm guards too, and perhaps not any more. For the other rules these are
    /// `2 * KIN` at most, fewer than the SPARE_GUARDS that are taken from them in any case, so nobody
    /// counts them.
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
    hopeless: Lookup,
    /// Is there nothing to say about a gap between these, however the lines around it look? 1 or 0.
    quiet: Lookup,
    /// What would be said about a line between the two beside it, and by a rule that looks at more of
    /// them. The numbers of `sayings`, or SILENCE.
    near: Lookup,
    far: Lookup,
    sayings: Vec<Sayings>,
    votes: Vec<Vote>,
    /// Where in the lists below the answer for a spot stands.
    places: Lookup,
    polls: Vec<Poll>,
    /// What came most often after a kind, or before it, the most frequent first.
    frequent: Vec<Vec<(u32, Kind)>>,
    /// For a spot with very many kinds: how often the most frequent one comes after `a`, or which part
    /// of all lines of a kind stand before `b` at most.
    strongest: Vec<Fraction>,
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
    /// The odds are `top` against `all` times what speaks against the kind.
    top: u64,
    all: u64,
}

/// The votes for one spot without any loss. A loss changes the votes of a few kinds only, so nobody
/// has to ask thousands of kinds again for each line that could go.
struct Poll {
    /// The heaviest votes, in order. None is special.
    first: Vec<Vote>,
    /// There are more than these.
    is_cut: bool,
    /// The sum of all weights.
    everything: u128,
}

/// If more kinds fit a spot, their votes are kept as a poll. For fewer it is quicker to ask them all.
const ASKED_EACH_TIME: usize = 32;
/// The heaviest votes that a poll keeps. Up to seven of them may be special, and three are named.
const KEPT_VOTES: usize = 16;

impl<'m> Neighbours<'m> {
    pub fn new(model: &'m Model<'m>, gone: Gone<'m>, seed: Seed) -> Self {
        Neighbours {
            model,
            gone,
            suspects: seed.map(),
            known: seed.map(),
            hopeless: seed.map(),
            quiet: seed.map(),
            near: seed.map(),
            far: seed.map(),
            sayings: Vec::new(),
            votes: Vec::new(),
            places: seed.map(),
            polls: Vec::new(),
            frequent: Vec::new(),
            strongest: Vec::new(),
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
        self.held_back.order_stably_by_key(|(line, _)| *line);
        core::mem::take(&mut self.held_back)
    }

    /// The ghosts in one gap that several lost lines have left.
    pub fn missing_in(&mut self, grouping: u32, group: u32, hole: &Hole) -> Vec<Ghost> {
        let gap = self.gap(grouping, group, hole.left, hole.right);
        let found = self.judge(&gap, hole.at, hole.before, hole.ends);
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
                let kind = in_order(table, about);
                for at in 0..=lines.len() {
                    let z = at.checked_sub(1).map_or(NONE, &kind);
                    let ends = [z, kind(at), kind(at + 1)];
                    if self.is_quiet(grouping, ends) {
                        continue;
                    }
                    let (left, right) = (at.checked_sub(1).map(|i| lines[i]), lines.get(at));
                    let gap = self.gap(grouping, group, left, right.copied());
                    let before = at.checked_sub(2).map(|i| lines[i]);
                    let first = out.len();
                    for (spot, ghost) in self.judge(&gap, at, before, ends).iter().flatten() {
                        *self.suspects.entry(spot.whole()).or_default() += 1;
                        out.push(*ghost);
                    }
                    self.place_more(&gap, at, [ends[1], ends[2]], &out[first..]);
                    self.find_close(&gap, at, ends);
                }
                let [start, end] = table.nearly_known(about);
                let last = lines.len();
                if let Some(start) = start {
                    let gap = self.gap(grouping, group, None, Some(lines[0]));
                    self.nearly(&gap, 0, [NONE, start, kind(1)]);
                }
                if let Some(end) = end {
                    let gap = self.gap(grouping, group, Some(lines[last - 1]), None);
                    self.nearly(&gap, last, [kind(last - 1), kind(last), end]);
                }
            }
        }
        self.quiet = Map::with_hasher(*self.quiet.hasher());
        out
    }

    /// Will no rule say anything about a gap between these kinds, whichever lines they are? So it is
    /// nearly everywhere, because what usually follows a line does follow it.
    fn is_quiet(&mut self, grouping: u32, [z, a, b]: [Kind; 3]) -> bool {
        if a == NONE || b == NONE {
            return true;
        }
        let key = Key::new(grouping, [z, a, b, NONE, NONE]);
        if let Some(known) = self.quiet.get(&key) {
            return *known == 1;
        }
        let is_quiet = FAMILIES.into_iter().all(|family| {
            // What `place_more` asks first is asked here as well.
            let Some(spot) = spot_of(family, grouping, [z, a, b]) else { return true };
            self.expected(family, spot, [a, b], NO_LOSS).is_none()
                && self.second(family, spot, [a, b]).is_none()
        });
        self.quiet.insert(key, u32::from(is_quiet));
        is_quiet
    }

    /// Where the votes for a gap are close, the loss of a line somewhere else can change which kind
    /// leads, and the rule for the other kind may then complain. And where the odds are just too low,
    /// the loss of one exception, or one more vote, can make them good enough.
    fn find_close(&mut self, gap: &Gap, at: usize, ends: [Kind; 3]) {
        for family in FAMILIES {
            let Some(spot) = spot_of(family, gap.grouping, ends) else { continue };
            let Some(second) = self.second(family, spot, [ends[1], ends[2]]) else { continue };
            if self.goes_on(family, gap, self.gone)
                && self.explain(gap, at, spot, second.kind, NO_LOSS, self.gone)
                    == Reasons::default()
            {
                self.close.push(self.ghost(family, *gap, spot, &second));
            }
        }
    }

    /// The kind that would then be expected.
    fn second(&mut self, family: Family, spot: Spot, ends: [Kind; 2]) -> Option<Best> {
        let second = match self.best(spot, NO_LOSS, Excuse::Given) {
            None => self.best(spot, Loss { ahead: true, ..NO_LOSS }, Excuse::Eased),
            Some(best) if best.others[0] == NONE && best.share.is_sure() => None,
            Some(best) => {
                let behind = Loss { behind: best.kind, ..NO_LOSS };
                let second = self.best(spot, behind, Excuse::Given);
                second.filter(|second| second.kind != best.kind)
            }
        };
        second.filter(|second| self.is_due(family, spot.grouping, second.kind, ends, NO_LOSS))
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
                let edges = table.edges(about);
                if edges == [START, END] {
                    continue;
                }
                let (lines, kind) = (table.lines(about), in_order(table, about));
                let last = lines.len();
                let mut asked = Vec::new();
                if edges[0] == NONE {
                    let gap = self.gap(grouping, group, None, Some(lines[0]));
                    asked.push((gap, 0, None, [NONE, START, kind(1)]));
                }
                if edges[1] == NONE {
                    let gap = self.gap(grouping, group, Some(lines[last - 1]), None);
                    let before = last.checked_sub(2).map(|at| lines[at]);
                    asked.push((gap, last, before, [kind(last - 1), kind(last), END]));
                }
                for (gap, at, before, ends) in asked {
                    let found = self.judge(&gap, at, before, ends);
                    out.extend(found.into_iter().flatten().map(|(_, ghost)| ghost));
                }
            }
        }
        out
    }

    fn nearly(&mut self, gap: &Gap, at: usize, ends: [Kind; 3]) {
        let found = self.judge(gap, at, None, ends);
        self.nearly.extend(found.iter().flatten().map(|(_, ghost)| ghost.rule));
    }

    /// The rules that may see one more ghost, once for each, because a loss lets nor be sure that a
    /// group is complete. To be called after `missing_now`.
    pub fn nearly_seen(&mut self) -> Vec<Rule> {
        core::mem::take(&mut self.nearly)
    }

    /// For every line, what would be said if it alone were gone.
    pub fn guards(&mut self, out: &mut Guards) {
        let model = self.model;
        for line in 0..model.kinds.lines() {
            let whole = Place { grouping: 0, group: 0, at: line };
            for place in core::iter::once(&whole).chain(model.groups.places(line)) {
                self.guards_in(place, line, out);
            }
        }
    }

    /// The same for one of the groups in which the line stands.
    fn guards_in(&mut self, place: &Place, line: u32, out: &mut Guards) {
        let model = self.model;
        let &Place { grouping, group, at } = place;
        let (table, at) = (&model.groups.all[grouping as usize], at as usize);
        let about = &table.groups[group as usize];
        let (lines, kind) = (table.lines(about), in_order(table, about));
        // The line itself is number `at + 1`, because START comes first.
        let ends @ [z, a, b] =
            [at.checked_sub(1).map_or(NONE, &kind), kind(at), kind(at + 2)];
        if lines.len() < 2 || a == NONE || b == NONE {
            return;
        }
        let (of, next) = (kind(at + 1), kind(at + 3));
        let [between, after, before] = self.say_near(grouping, ends, of, out);
        let [after_two, beyond, _] = self.say_far(grouping, ends, of, next, out);
        let some = |at: usize| lines.get(at).copied();
        let gone = &[line];
        let said = [between, after_two, after, before];
        if said.iter().any(Option::is_some) {
            let gap = self.gap(grouping, group, at.checked_sub(1).and_then(some), some(at + 1));
            let before = at.checked_sub(2).filter(|_| z != START).and_then(some);
            let mut is_new = true;
            for (family, saying) in FAMILIES.into_iter().zip(said) {
                let Some(saying) = saying else { continue };
                let Some(spot) = spot_of(family, grouping, ends) else { continue };
                let loss = Loss::new(of, spot.before, [a, b], next);
                if self.goes_on(family, &gap, gone)
                    && self.explain(&gap, at, spot, saying.expects, loss, gone)
                        == Reasons::default()
                {
                    if core::mem::take(&mut is_new) {
                        out.stand(self.without_end(gap), before);
                    }
                    let is = self.stands(line, saying, family, gap, z);
                    out.add(line, saying.common, is);
                }
            }
        }
        if let Some(beyond) = beyond {
            let gap = self.gap(grouping, group, some(at + 1), some(at + 2));
            let spot = Spot { grouping, before: a, a: b, b: next };
            let loss = Loss::new(of, z, [a, b], next);
            if self.explain(&gap, at + 2, spot, beyond.expects, loss, gone) == Reasons::default() {
                self.held_back.push((line, out.ghost(beyond.common, gap)));
            }
        }
    }

    /// What the rules say that look at the lines beside this one only: by both, by the one before, by
    /// the one after.
    fn say_near(
        &mut self,
        grouping: u32,
        [_, a, b]: [Kind; 3],
        of: Kind,
        out: &mut Guards,
    ) -> Sayings {
        let key = Key::new(grouping, [a, of, b, NONE, NONE]);
        if let Some(&known) = self.near.get(&key) {
            return self.sayings.get(known as usize).copied().unwrap_or_default();
        }
        let said = [Family::Between, Family::After, Family::Before]
            .map(|family| self.say(family, grouping, [NONE, a, b], of, NONE, out));
        let number = self.keep(said);
        self.near.insert(key, number);
        said
    }

    /// What the rule says that looks at three lines, and what it would expect in the next gap.
    fn say_far(
        &mut self,
        grouping: u32,
        ends: [Kind; 3],
        of: Kind,
        next: Kind,
        out: &mut Guards,
    ) -> Sayings {
        let [z, a, b] = ends;
        let key = Key::new(grouping, [z, a, of, b, next]);
        if let Some(&known) = self.far.get(&key) {
            return self.sayings.get(known as usize).copied().unwrap_or_default();
        }
        let after_two = self.say(Family::BetweenAfterTwo, grouping, ends, of, next, out);
        let said = [after_two, self.say_beyond(grouping, ends, of, next, out), None];
        let number = self.keep(said);
        self.far.insert(key, number);
        said
    }

    fn keep(&mut self, said: Sayings) -> u32 {
        if said.iter().all(Option::is_none) {
            return SILENCE;
        }
        self.sayings.push(said);
        self.sayings.len() as u32 - 1
    }

    /// Without a line, the gap after the next one follows another pair of lines, and the rule that
    /// looks at three may expect something there: in `a a T a a T` the first `T` leaves four `a`,
    /// and `T` is expected after two of them.
    fn say_beyond(
        &mut self,
        grouping: u32,
        [z, a, b]: [Kind; 3],
        of: Kind,
        next: Kind,
        out: &mut Guards,
    ) -> Option<Saying> {
        // There is such a gap only if a line stands behind it, and not the end of the group.
        if next >= NONE {
            return None;
        }
        let spot = Spot { grouping, before: a, a: b, b: next };
        let best = self.seek(spot, Loss::new(of, z, [a, b], next), Excuse::Refused)?;
        // The rule may see the same there already.
        let now = self.best(Spot { before: of, ..spot }, NO_LOSS, Excuse::Given);
        if now.is_some_and(|now| now.kind == best.kind) {
            return None;
        }
        let ghost = self.ghost(Family::BetweenAfterTwo, NOWHERE, spot, &best);
        let common = out.share(&ghost, 1, 0);
        Some(Saying { common, expects: best.kind, firm: false, firm_twice: false })
    }

    /// What one rule says about a line of kind `of`, if it has anything to say.
    fn say(
        &mut self,
        family: Family,
        grouping: u32,
        ends: [Kind; 3],
        of: Kind,
        next: Kind,
        out: &mut Guards,
    ) -> Option<Saying> {
        let spot = spot_of(family, grouping, ends)?;
        let ends = [ends[1], ends[2]];
        let once = Loss::new(of, spot.before, ends, next);
        let best = self.seek(spot, once, Excuse::Given)?;
        let expects = best.kind;
        if !self.is_due(family, grouping, expects, ends, once) {
            return None;
        }
        let mut ghost = self.ghost(family, NOWHERE, spot, &best);
        let kinds = &self.model.kinds;
        // The same winner, and the line is still among the names.
        let is_same = |best: Option<Best>| {
            best.is_some_and(|best| {
                let is_sister = !best.share.is_sure() && are_sisters(kinds, best.kind, of);
                let is_named = best.kind == of || best.others.contains(&of) || is_sister;
                best.kind == expects && is_named
            })
        };
        let twice = Loss { twice: true, ..once };
        let mut firm = is_same(self.seek(spot, twice, Excuse::Given));
        if firm && (ghost.others[0] != NONE || !ghost.is_clear()) {
            // Where the votes are close, another of the kinds may take the lead.
            let rivals = Loss { behind: expects, ..once };
            firm = is_same(self.seek(spot, rivals, Excuse::Given));
        }
        if self.suspects.contains_key(&spot.whole()) {
            let unexcused = self.seek(spot, once, Excuse::Refused);
            firm &= is_same(unexcused);
            if let Some(best) = unexcused.filter(|best| best.kind == expects) {
                // What the report would really have. It decides which rule speaks.
                ghost.odds = best.odds;
            }
        }
        let firm_twice = firm && is_same(self.seek(spot, twice, Excuse::Placed));
        Some(Saying { common: out.share(&ghost, 1, 0), expects, firm, firm_twice })
    }

    /// An open end of a gap reaches one line further after a loss, because one of the lines that it
    /// counts is gone.
    fn without_end(&self, gap: Gap) -> Gap {
        let Gap { left, right, lo, hi, .. } = gap;
        Gap {
            lo: if left.is_none() { lo.saturating_sub(1) } else { lo },
            hi: if right.is_none() { (hi + 1).min(self.model.kinds.lines() + 1) } else { hi },
            ..gap
        }
    }

    /// Does the guard of this very line hold, is it inside, and is it firm? `z` is the kind two lines
    /// before it.
    fn stands(&self, line: u32, saying: Saying, family: Family, gap: Gap, z: Kind) -> [bool; 3] {
        let model = self.model;
        let (kinds, table) = (&model.kinds, &model.groups.all[gap.grouping as usize]);
        let (number, Gap { lo, hi, left, right, .. }) = (line + 1, gap);
        let holds = lo <= number && number <= hi;
        // At the open end of a group the place may be shorter after the loss.
        let is_near = |side: usize, end: Option<u32>| {
            end.is_some_and(|end| end.abs_diff(line) < table.least_step(side, kinds.of(end), end))
        };
        // And nor must still be sure that the group really starts and ends there.
        let is_sure = (kinds.lines().saturating_sub(left.unwrap_or(0) + 2) > table.most_reach
            || right.is_some()
            || family == Family::After)
            && match (left, right) {
                (None, Some(right)) => family == Family::Before || right - 1 > table.most_reach,
                (Some(left), _) if family == Family::BetweenAfterTwo && z == START => {
                    left > table.most_reach
                }
                _ => true,
            };
        let inside = is_sure
            && (left.is_some() || is_near(1, right))
            && (right.is_some() || is_near(0, left));
        let stands_twice = || {
            let places = model.groups.places(line).iter();
            places.filter(|place| place.grouping == gap.grouping).count() > 1
        };
        let firm = saying.firm && (saying.firm_twice || !stands_twice());
        [holds, inside, firm]
    }

    /// The place of a gap. At the end of a group it goes as far as the longest step seen beside
    /// another line of that kind.
    fn gap(&self, grouping: u32, group: u32, left: Option<u32>, right: Option<u32>) -> Gap {
        let table = &self.model.groups.all[grouping as usize];
        let kinds = &self.model.kinds;
        let far = |side, line| table.longest_step(side, kinds.of(line), line);
        // Where its log begins and ends.
        let (start, end) = match left.or(right) {
            Some(line) => self.model.groups.files.around(line),
            None => (0, kinds.lines()),
        };
        let end = end + 1;
        let lo = match (left, right) {
            (Some(left), _) => left + 1,
            (None, Some(right)) => (right + 1).saturating_sub(far(1, right)).max(start),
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
    fn judge(
        &mut self,
        gap: &Gap,
        at: usize,
        before: Option<u32>,
        ends: [Kind; 3],
    ) -> [Option<(Spot, Ghost)>; 4] {
        FAMILIES.map(|family| self.judge_by(family, gap, at, before, ends, None, self.gone))
    }

    /// The same, by one of the rules. `lost` is a line that is there but whose loss is imagined, and the
    /// kind after `b`. `gone` are all the lines that are not there, the lost one too.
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
        let spot = spot_of(family, gap.grouping, ends)?;
        let loss = lost.map_or(NO_LOSS, |(line, next)| {
            Loss::new(self.model.kinds.of(line), spot.before, [a, b], next)
        });
        let best = self.expected(family, spot, [a, b], loss)?;
        if !self.goes_on(family, gap, gone) {
            return None;
        }
        let reasons = self.explain(gap, at, spot, best.kind, loss, gone);
        if reasons != Reasons::default() && lost.is_some() {
            return None;
        }
        let mut ghost = self.ghost(family, *gap, spot, &best);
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
                *self.suspects.entry(spot.whole()).or_default() += 1;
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

    /// The kind that a rule expects between `a` and `b`, if one may be due there at all.
    fn expected(
        &mut self,
        family: Family,
        spot: Spot,
        ends: [Kind; 2],
        loss: Loss,
    ) -> Option<Best> {
        let best = self.best(spot, loss, Excuse::Given)?;
        self.is_due(family, spot.grouping, best.kind, ends, loss).then_some(best)
    }

    /// May a rule that looks at one side expect a `t` here? Not if one, or a line that differs from
    /// it in one word only, stands on the other side already. Where a group begins or ends, only what
    /// other groups have begun or ended with is due. To be asked together with `goes_on`.
    fn is_due(
        &self,
        family: Family,
        grouping: u32,
        t: Kind,
        [a, b]: [Kind; 2],
        loss: Loss,
    ) -> bool {
        let other = match family {
            Family::After => b,
            Family::Before => a,
            _ => return true,
        };
        let counted = Counted { table: &self.model.groups.all[grouping as usize], loss };
        let is_usual = match other {
            START => counted.pairs(START, t) > 0,
            END => counted.pairs(t, END) > 0,
            _ => true,
        };
        is_usual && !self.is_alike(t, other)
    }

    fn is_alike(&self, t: Kind, other: Kind) -> bool {
        t == other || are_sisters(&self.model.kinds, t, other)
    }

    /// In the whole file nothing is due after the last line of a kind, nor before the first: what has
    /// ended owes nothing.
    fn goes_on(&self, family: Family, gap: &Gap, gone: Gone) -> bool {
        let (line, is_after) = match family {
            Family::After => (gap.left, true),
            Family::Before => (gap.right, false),
            _ => return true,
        };
        let Some(line) = line.filter(|_| gap.grouping == 0) else {
            return true;
        };
        let kinds = &self.model.kinds;
        // The line under test may be of the same kind, and would be gone.
        let mut all = kinds.lines_of(kinds.of(line)).iter().filter(|&&x| !is_gone(gone, x));
        let edge = if is_after { all.next_back() } else { all.next() };
        edge != Some(&line)
    }

    fn ghost(&self, family: Family, gap: Gap, spot: Spot, best: &Best) -> Ghost {
        let (kinds, table) = (&self.model.kinds, &self.model.groups.all[spot.grouping as usize]);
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
            rule: Rule { family, grouping: spot.grouping, beside, expects: t },
            gap,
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
                let (is_real, other) = match family {
                    Family::After => (a_is_real, b),
                    Family::Before => (b_is_real, a),
                    _ => (a_is_real && b_is_real, NONE),
                };
                let spot = spot_of(family, gap.grouping, [NONE, a, b])?;
                let excuse = if is_real { Excuse::Given } else { Excuse::Placed };
                let best = this.best(spot, NO_LOSS, excuse)?;
                let table = &this.model.groups.all[gap.grouping as usize];
                let is_due = !family.is_one_sided()
                    || !this.is_alike(best.kind, other)
                        && (!is_real || this.goes_on(family, gap, this.gone))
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
            let ghost = Ghost { nth, ..self.ghost(family, *gap, spot, &best) };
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
        let best = self.seek(spot, loss, excuse);
        self.known.insert((spot, loss, excuse), best);
        best
    }

    /// The same for somebody who asks only once.
    fn seek(&mut self, spot: Spot, loss: Loss, excuse: Excuse) -> Option<Best> {
        if self.is_hopeless(spot) {
            return None;
        }
        let suspects = |this: &Self| this.suspects.get(&spot.whole()).copied().unwrap_or(0);
        let skip = match excuse {
            Excuse::Given if loss.of != NONE => 1 + suspects(self),
            Excuse::Given | Excuse::Refused => 1,
            Excuse::Eased => 2,
            Excuse::Placed => 0,
        };
        match spot {
            Spot { a: NONE, .. } | Spot { b: NONE, .. } => self.elect_beside(spot, skip, loss),
            _ => self.elect(spot, skip, loss),
        }
    }

    /// A loss changes no count by more than two. If the best kind would fail the odds even then, no
    /// loss has to be looked at. Where the rule has ghosts now, a kind had the odds already.
    fn is_hopeless(&mut self, spot: Spot) -> bool {
        if let Some(known) = self.hopeless.get(&spot.whole()) {
            return *known == 1;
        }
        let Spot { grouping, before: z, a, b } = spot;
        let table = &self.model.groups.all[grouping as usize];
        let suspects = self.suspects.get(&spot.whole()).copied().unwrap_or(0);
        let least = |against: u32| 2 * u64::from(against.saturating_sub(suspects + 3)) + 1;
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
            let is_enough = |first: u64, Fraction(second, all): Fraction| {
                let product = u128::from(2 * first) * u128::from(second);
                product >= u128::from(ODDS) * u128::from(all) * u128::from(least(against))
            };
            let may_win = |t: Kind| {
                let (first, second, all) = match z {
                    NONE => (table.pairs(a, t), table.pairs(t, b), table.count_of(t)),
                    z => (table.triples(z, a, t), table.triples(a, t, b), table.pairs(a, t)),
                };
                is_enough(most(first), Fraction(most(second), few(all)))
            };
            // Where very many kinds fit, take the best after `a` and the best before `b`, as if they
            // were one kind. If even that is too weak, nobody has to look at each.
            let is_open = z != NONE || table.most_between(spot.key()) <= ASKED_EACH_TIME || {
                let Fraction(first, _) = self.strongest(Spot { b: NONE, ..spot });
                let second = self.strongest(Spot { a: NONE, ..spot });
                is_enough(first, second)
            };
            ends.clone().any(may_win) || is_open && table.fitting(spot.key()).any(may_win)
        };
        self.hopeless.insert(spot.whole(), u32::from(!has_hope));
        !has_hope
    }

    /// The most votes, and a few more, that any kind has after `a`. Or the largest part of all lines of a
    /// kind that stand before `b`.
    fn strongest(&mut self, spot: Spot) -> Fraction {
        let key = spot.with(STRONGEST);
        if let Some(&at) = self.places.get(&key) {
            return self.strongest[at as usize];
        }
        let Spot { grouping, a, b, .. } = spot;
        let table = &self.model.groups.all[grouping as usize];
        let all = table.beside(if b == NONE { a } else { b }, b == NONE).0;
        let part = |&t: &Kind| match b {
            NONE => Fraction(most(table.pairs(a, t)), 1),
            _ => Fraction(most(table.pairs(t, b)), few(table.count_of(t))),
        };
        let all = all.iter().filter(|&&t| t < NONE).map(part);
        let strongest = all.max_by(|x, y| x.compare(*y)).unwrap_or(Fraction(0, 1));
        self.places.insert(key, self.strongest.len() as u32);
        self.strongest.push(strongest);
        strongest
    }

    /// The kind that nearly always comes directly after `a`, or directly before `b`. Its votes are
    /// the times it did, and all the other times speak against it.
    fn elect_beside(&mut self, spot: Spot, skip: u32, loss: Loss) -> Option<Best> {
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
        let winner = if all.len() > ASKED_EACH_TIME {
            // Without the special ones, whoever came most often has the most votes.
            let special = || loss.special(spot);
            let at = *self.places.entry(spot.with(FREQUENT)).or_insert_with(|| {
                let mut seen: Vec<(u32, Kind)> = all
                    .iter()
                    .map(|&t| {
                        (if is_after { table.pairs(side, t) } else { table.pairs(t, side) }, t)
                    })
                    .collect();
                keep_first(&mut seen, KEPT_VOTES, |x, y| y.cmp(x));
                self.frequent.push(seen);
                self.frequent.len() as u32 - 1
            });
            let first = self.frequent[at as usize].iter().map(|x| x.1).find(|&t| special().all(|other| other != t));
            let listed = special().filter(|t| all.binary_search(t).is_ok());
            listed.chain(first).max_by_key(|&t| (votes(t), t))?
        } else {
            all.iter().copied().max_by_key(|&t| votes(t))?
        };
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
        let model = self.model;
        let table = &model.groups.all[grouping as usize];
        let counted = Counted { table, loss };
        let against = if z == NONE { counted.pairs(a, b) } else { counted.triples(z, a, b) };
        let against = 2 * u64::try_from(against - i64::from(skip)).unwrap_or(0) + 1;
        if table.most_between(spot.key()) > ASKED_EACH_TIME
            && let Some(everything) = self.ask_poll(spot, loss)
            && let Some(best) = self.choose(spot, loss, against, Some(everything))
        {
            return best;
        }
        self.ask_all(spot, loss);
        self.choose(spot, loss, against, None).flatten()
    }

    /// Leaves in `votes` the votes of all kinds that fit, with this loss.
    fn ask_all(&mut self, spot: Spot, loss: Loss) {
        let table = &self.model.groups.all[spot.grouping as usize];
        let counted = Counted { table, loss };
        let ends = [spot.a, if spot.a == spot.b { NONE } else { spot.b }];
        let ends = ends.into_iter().filter(|&t| counted.is_drawn_in(spot, t));
        let all = table.fitting(spot.key()).chain(ends);
        self.votes.clear();
        self.votes.extend(all.filter_map(|t| counted.vote(spot, t)));
    }

    /// Leaves in `votes` the heaviest votes with this loss, and gives the sum of all weights. `None`
    /// if the poll cannot tell.
    fn ask_poll(&mut self, spot: Spot, loss: Loss) -> Option<u64> {
        let model = self.model;
        let table = &model.groups.all[spot.grouping as usize];
        let plain = Counted { table, loss: loss.tone().loss() };
        let at = *self.places.entry(spot.with(loss.tone() as u32)).or_insert_with(|| {
            let mut first: Vec<Vote> =
                table.fitting(spot.key()).filter_map(|t| plain.vote(spot, t)).collect();
            let everything = first.iter().map(|vote| u128::from(vote.weight)).sum();
            let is_cut = first.len() > KEPT_VOTES;
            keep_first(&mut first, KEPT_VOTES, |x, y| heavier(model, x, y));
            first.shrink_to_fit();
            self.polls.push(Poll { first, is_cut, everything });
            self.polls.len() as u32 - 1
        });
        let poll = &self.polls[at as usize];
        self.votes.clear();
        let special = loss.special(spot);
        let is_plain = |vote: &&Vote| special.clone().all(|t| t != vote.kind);
        self.votes.extend(poll.first.iter().filter(is_plain));
        if poll.is_cut && self.votes.is_empty() {
            return None;
        }
        let last = self.votes.last().copied().filter(|_| poll.is_cut);

        let counted = Counted { table, loss };
        let mut everything = poll.everything;
        for t in special {
            if table.fits(spot.key(), t)
                && let Some(vote) = plain.vote(spot, t)
            {
                everything -= u128::from(vote.weight);
            }
            match counted.chances(spot, t) {
                0 => {}
                1 => {
                    let vote = counted.vote(spot, t);
                    everything += vote.map_or(0, |vote| u128::from(vote.weight));
                    self.votes.extend(vote);
                }
                _ => return None,
            }
        }
        // Behind the last vote that was kept there may be others.
        if let Some(last) = last {
            self.votes.retain(|vote| heavier(model, vote, &last).is_le());
        }
        Some(small(everything))
    }

    /// Who wins with these `votes`? If only the heaviest are there, `everything` is the sum of all.
    /// `None` if they are too few to tell.
    fn choose(
        &mut self,
        spot: Spot,
        loss: Loss,
        against: u64,
        everything: Option<u64>,
    ) -> Option<Option<Best>> {
        let model = self.model;
        let kinds = &model.kinds;
        let order = |x: &Vote, y: &Vote| heavier(model, x, y);
        let Some(&winner) = self.votes.iter().min_by(|x, y| order(x, y)) else {
            return Some(None);
        };
        let odds = Fraction(winner.top, small(u128::from(winner.all) * u128::from(against)));
        if odds.compare(Fraction(ODDS, 1)).is_lt() {
            return Some(None);
        }
        let sisters = kinds.sisters(winner.kind);
        // Only the first few are looked at one by one: the winner, its sisters, and those to name.
        let leading = NAMES + sisters.len();
        self.votes.order_part_by(0..leading, order);
        let first = leading.min(self.votes.len());
        let is_sister = |vote: &&Vote| sisters.binary_search(&vote.kind).is_ok();
        let sum = |votes: &mut dyn Iterator<Item = &Vote>| {
            votes.fold(0u64, |sum, vote| sum.saturating_add(vote.weight))
        };
        let theirs = match everything {
            None => sum(&mut self.votes.iter().filter(is_sister)),
            Some(_) => self.votes_of(sisters, spot, loss),
        };
        let share = Fraction(winner.weight, winner.weight.saturating_add(theirs));

        // Name the next kinds as well until they have nearly all votes together. If the winner's
        // sisters have many, they are named already.
        let is_cut = everything.is_some();
        let everything = everything.unwrap_or_else(|| sum(&mut self.votes.iter()));
        let with_sisters = !share.is_sure();
        let mut covered = share.0;
        if with_sisters {
            covered = share.1;
        }
        let mut rest =
            self.votes[1..first].iter().filter(|vote| !(with_sisters && is_sister(vote)));
        let mut others = [NONE; NAMES - 1];
        for other in &mut others {
            if Fraction(covered, everything).is_sure() {
                break;
            }
            let Some(vote) = rest.next() else {
                if is_cut {
                    return None;
                }
                break;
            };
            *other = vote.kind;
            covered = covered.saturating_add(vote.weight);
        }
        Some(Some(Best { kind: winner.kind, odds, share, others }))
    }

    /// The votes of the winner's sisters together.
    fn votes_of(&self, sisters: &[Kind], spot: Spot, loss: Loss) -> u64 {
        let table = &self.model.groups.all[spot.grouping as usize];
        let counted = Counted { table, loss };
        let votes = |&&t: &&Kind| counted.chances(spot, t) > 0;
        let weight = |&t: &Kind| counted.vote(spot, t).map_or(0, |vote| vote.weight);
        sisters.iter().filter(votes).map(weight).fold(0, u64::saturating_add)
    }
}

/// The heavier vote comes first, then the commoner kind, then the text.
fn heavier(model: &Model, x: &Vote, y: &Vote) -> Ordering {
    let weight = y.weight.cmp(&x.weight).then(y.count.cmp(&x.count));
    weight.then_with(|| model.kinds.text(x.kind).cmp(model.kinds.text(y.kind)))
}

/// A count, and the least it can be made of, whatever one loss changes.
fn most(count: u32) -> u64 {
    u64::from(count) + 3
}

fn few(count: u32) -> u64 {
    u64::from(count.saturating_sub(3).max(1))
}

/// Keeps so many of them, the first ones in this order, and sorts them.
fn keep_first<T>(all: &mut Vec<T>, most: usize, order: impl Fn(&T, &T) -> Ordering) {
    all.order_part_by(0..most, order);
    all.truncate(most);
}

/// What a rule of this family looks at, out of the kinds before the gap and the one after it. Nothing
/// if one of them is not known.
fn spot_of(family: Family, grouping: u32, [z, a, b]: [Kind; 3]) -> Option<Spot> {
    if a == NONE || b == NONE || family == Family::BetweenAfterTwo && z == NONE {
        return None;
    }
    let (before, a, b) = match family {
        Family::BetweenAfterTwo => (z, a, b),
        Family::After => (NONE, a, NONE),
        Family::Before => (NONE, NONE, b),
        _ => (NONE, a, b),
    };
    Some(Spot { grouping, before, a, b })
}

/// The kinds of a group in order, between START and END, each by its number. Behind them stands NONE.
fn in_order<'t>(table: &'t Grouping, group: &Group) -> impl Fn(usize) -> Kind + use<'t> {
    let (kinds, [start, end]) = (table.kinds_of(group), table.edges(group));
    move |at| match at.checked_sub(1) {
        None => start,
        Some(at) if at == kinds.len() => end,
        Some(at) => kinds.get(at).copied().unwrap_or(NONE),
    }
}

/// For what is the same in every gap.
const NOWHERE: Gap = Gap { grouping: 0, group: 0, left: None, right: None, lo: 0, hi: 0 };

/// Only a file far larger than nor reads could need more.
fn small(number: u128) -> u64 {
    u64::try_from(number).unwrap_or(u64::MAX)
}

/// Counts for each rule the lines it would speak up for.
pub fn count_guards<'g>(
    guards: &Guards,
    of_lines: impl Iterator<Item = &'g [Packed]>,
    model: &Model,
    seed: Seed,
) -> Accounts {
    let mut rules: Vec<Rule> = guards.rules().collect();
    rules.order();
    rules.dedup();
    let number_of = guards.rules().map(|rule| rules.partition_point(|other| *other < rule));
    let number_of: Vec<usize> = number_of.collect();
    // For each rule also the line that it has counted last, and whether as a firm one.
    let mut counted = vec![(Account::default(), NO_LINE, false); rules.len()];
    for of_line in of_lines {
        let kind = model.kinds.of(of_line[0].line);
        for guard in of_line {
            if !guard.holds() || !guards.names(guard, kind, &model.kinds) {
                continue;
            }
            // A line in two groups of one grouping may be guarded twice by one rule. It counts once.
            let (account, last, is_firm) = &mut counted[number_of[guard.common()]];
            if *last != guard.line {
                (*last, *is_firm) = (guard.line, false);
                account.guards += 1;
            }
            if guards.is_sure(guard) && !*is_firm {
                *is_firm = true;
                account.firm += 1;
            }
        }
    }
    let mut accounts: Accounts = seed.map();
    for (rule, (account, ..)) in rules.into_iter().zip(counted) {
        if account.guards > 0 {
            *accounts.entry(rule).or_default() = account;
        }
    }
    accounts
}

#[cfg(test)]
mod tests {
    use alloc::format;
    use alloc::string::String;

    use super::*;
    use crate::groups::{Files, Groups};
    use crate::hash::mix;
    use crate::kinds::Kinds;

    /// A poll must give the same answer as asking every kind, for every line that could go.
    #[test]
    fn a_poll_says_the_same() {
        let (mut told, mut unsure) = (0, 0);
        for log in 0..12 {
            let chance = |at: u64, n: u64| mix(at * 64 + log) % n;
            let letter = |x: u64| char::from(b'a' + (x % 26) as u8);
            // No five of them differ in one word only.
            let name = |x: u64| {
                let [a, b, c] = [x, x * 7 + 3, x * 11 + 5].map(letter);
                format!("{a}{} {b}{b} {c}c", letter(x / 26))
            };
            let (common, rare) = (1 + log % 3, 40 + 20 * (log % 4));
            let lines: Vec<String> = (0..1200)
                .map(|at| match at % 3 {
                    1 if chance(at, 100) < 60 => name(200),
                    1 => name(300 + chance(at + 5000, rare)),
                    side => name(100 * side + chance(at, common)),
                })
                .collect();
            let lines: Vec<[&[u8]; 2]> = lines.iter().map(|x| [x.as_bytes(), b""]).collect();
            let kinds = Kinds::find(&lines, Seed(7));
            let groups = Groups::find(&kinds, None, &Files::one(kinds.lines()), Seed(7));
            let model = Model { kinds, groups };
            let kinds: Vec<Kind> = (0..lines.len() as u32).map(|at| model.kinds.of(at)).collect();
            let mut rules = Neighbours::new(&model, &[], Seed(1));
            for five in kinds.windows(5) {
                let [z, a, of, b, next] = *five else { unreachable!() };
                let plain = Loss::new(of, NONE, [a, b], NONE);
                let before = Loss::new(of, z, [a, b], next);
                for (spot, loss) in [
                    (Spot { grouping: 0, before: NONE, a, b }, plain),
                    (Spot { grouping: 0, before: NONE, a, b }, Loss { behind: of, ..plain }),
                    (Spot { grouping: 0, before: NONE, a, b }, Loss { twice: true, ..plain }),
                    (Spot { grouping: 0, before: NONE, a, b }, Loss { ahead: true, ..NO_LOSS }),
                    (Spot { grouping: 0, before: NONE, a: of, b }, NO_LOSS),
                    (Spot { grouping: 0, before: z, a, b }, before),
                ] {
                    rules.ask_all(spot, loss);
                    let expected = rules.choose(spot, loss, 1, None).flatten();
                    let shown = |best: Option<Best>| {
                        best.map(|x| (x.kind, x.odds.0, x.odds.1, x.share.0, x.share.1, x.others))
                    };
                    let all = rules.ask_poll(spot, loss);
                    match all.and_then(|all| rules.choose(spot, loss, 1, Some(all))) {
                        Some(best) => {
                            assert_eq!(shown(best), shown(expected));
                            told += usize::from(best.is_some());
                        }
                        None => unsure += 1,
                    }
                }
            }
        }
        // Nearly always the poll can tell.
        assert!(told > 20_000 && unsure < told / 100, "{told} {unsure}");
    }
}
