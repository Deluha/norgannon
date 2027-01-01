//! What nor promises for each line, worked out without deleting anything.
//! docs/engine.md section 6, "The promise".

use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use crate::groups::ANY;
use crate::hash::{Map, Seed};
use crate::kinds::{Kind, Kinds, Part};
use crate::rebuild::{Blank, Sources};
use crate::recount::Recount;
use crate::rules::neighbours::Guard;
use crate::rules::rhythm::{Counted, Rhythms};
use crate::rules::{
    Accounts, Family, Gap, Ghost, Gone, Line, Model, Numbers, Rule, Shelf, is_same_line, is_tied,
    settle, turn, who_speaks,
};
use crate::settings::{KIN, MOST_GUARDS, MOST_REPORTS, NAMES, SPARE_GUARDS, WIDEST};

/// What nor would say if a line were gone.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Promise {
    /// Nothing.
    Vanish,
    /// That a line like it is missing.
    Notice,
    /// The same, with its every word.
    Rebuild,
}

pub struct Promises {
    /// One for each line.
    pub all: Vec<Promise>,
    /// At most two for each line, sorted by the line.
    pub reasons: Vec<Because>,
}

/// A rule that would miss a line.
pub struct Because {
    pub line: u32,
    pub ghost: Ghost,
    /// How many more reasons there are for that line.
    pub more: u32,
}

/// For one line, words are filled in from so many different gaps.
const FILLED: usize = 16;

/// All that decides what is filled in: the kind, the gap, whether other lines are missing before it in
/// the same gap, and the number that is absent.
type Blanks = (Kind, Gap, bool, Option<Numbers>);

/// Reasons kept for one line.
const REASONS: usize = 2;

/// All that the rules have to say.
pub struct Heard<'h> {
    pub rhythms: &'h Rhythms<'h>,
    /// Sorted by line, as `held_back` is.
    pub guards: &'h [Guard],
    pub accounts: &'h Accounts,
    /// What is reported now.
    pub missing: &'h [Line],
    /// What else each line would let speak if it were gone.
    pub held_back: &'h [(u32, Ghost)],
    /// For the rules at their limit.
    pub recount: &'h Recount,
}

/// Says for each line what nor would say about it if it were gone. A rule that expects a kind
/// which `is_ignored` accepts promises nothing.
pub fn promises(
    model: &Model,
    heard: &Heard,
    is_ignored: impl Fn(&Ghost) -> bool,
    sources: &mut Sources,
) -> Promises {
    let seed = sources.seed;
    let &Heard { rhythms, guards, accounts, missing, held_back, recount } = heard;
    let mut out = vec![Promise::Vanish; model.kinds.lines() as usize];
    let mut reasons = Vec::new();
    let known = Known::new(missing, seed);
    let mut ghosts: Vec<Ghost> = Vec::new();
    for of_line in guards.chunk_by(|a, b| a.line == b.line) {
        let line = of_line[0].line;
        // Without a line that a slot needs, the kinds would be others. And nobody has listened to all
        // that a crowded one has to say.
        if model.kinds.needed[line as usize] || model.groups.is_crowded(&model.kinds, line) {
            continue;
        }
        let may = |guard: &&Guard| {
            accounts.get(&guard.ghost.rule).is_some_and(|a| a.might_afford(guard.ghost.rule.family))
        };
        let speaking: Vec<&Guard> = of_line.iter().filter(may).collect();
        if speaking.is_empty() {
            continue;
        }
        let from = held_back.partition_point(|(other, _)| *other < line);
        let released = held_back[from..].iter().take_while(|(other, _)| *other == line);
        let released: Vec<&Ghost> = released.map(|(_, ghost)| ghost).collect();
        // Each of them is compared with every other.
        if speaking.len() + released.len() > MOST_GUARDS {
            continue;
        }
        let is_loud = |ghost: &Ghost| {
            let account = accounts.get(&ghost.rule);
            account.is_some_and(|a| a.might_afford(ghost.rule.family))
        };
        ghosts.clear();
        ghosts.extend(speaking.iter().map(|guard| guard.ghost));
        ghosts.extend(released.iter().copied().filter(|ghost| is_loud(ghost)));
        // What is reported here already competes with them.
        let Some(old) = known.rivals(&ghosts, speaking.len(), &model.kinds) else { continue };
        ghosts.extend(old);
        let keep = settle(&ghosts, &model.kinds, seed);
        let said: Vec<&&Guard> =
            speaking.iter().zip(keep).filter(|(_, keep)| *keep).map(|(guard, _)| guard).collect();
        let reader = Reader::new(line, model, rhythms);
        let is_kept = |guard: &Guard| {
            let ghost = &guard.ghost;
            // Of several names, the loss can change which one leads. Its rule then answers for
            // the ghosts of the others too.
            let ghosts_of = |expects| accounts.get(&Rule { expects, ..ghost.rule });
            let rivals: u32 = ghost.others().filter_map(ghosts_of).map(|a| a.ghosts).sum();
            let is_mine = |other: &&&Ghost| {
                let is_named = other.kind() == ghost.kind()
                    || ghost.others().any(|kind| kind == other.kind())
                    || other.others().any(|kind| kind == ghost.kind());
                is_named && other.rule == Rule { expects: other.kind(), ..ghost.rule }
            };
            let more = released.iter().filter(is_mine).count() as u32;
            let account = &accounts[&ghost.rule];
            let more = rivals + guard.gaps + more;
            let speaks = match recount.get(&(ghost.rule, line)) {
                Some(speaks) => *speaks,
                None => {
                    let is_rhythm = ghost.rule.family.is_rhythm();
                    let spare = if is_rhythm { guard.kin } else { guard.kin.max(SPARE_GUARDS) };
                    guard.firm && account.affords(ghost.rule.family, more, spare)
                }
            };
            guard.holds
                && guard.inside
                && speaks
                && !is_ignored(ghost)
                && model.groups.all[ghost.gap.grouping as usize].survives(ghost.gap.group)
        };
        // Another rule may see the same line and speak in place of this one, also if only a third
        // one brings the two together.
        let is_joined = |ghost: &Ghost, other: &Ghost| {
            is_same_line(ghost, other)
                || ghost.gap.grouping == 0
                    && said
                        .iter()
                        .any(|job| is_tied(ghost, &job.ghost) && is_same_line(&job.ghost, other))
        };
        let spokesmen = |ghost: Ghost| {
            said.iter().filter(move |other| {
                who_speaks(&other.ghost, &ghost).is_lt() && is_joined(&ghost, &other.ghost)
            })
        };
        // The loss may be the one ghost too many for a rule that reports something now.
        let may_go_silent = |old: &Ghost| {
            let more = of_line.iter().filter(|guard| guard.ghost.rule == old.rule);
            let more: u32 = more.map(|guard| guard.gaps).sum();
            let more = more + released.iter().filter(|other| other.rule == old.rule).count() as u32;
            !accounts[&old.rule].affords(old.rule.family, more, KIN as u32)
        };
        let is_said = |ghost: &Ghost| {
            spokesmen(*ghost).all(|other| other.holds && other.inside)
                && !released.iter().any(|other| is_same_line(ghost, other))
                && known.near(ghost).is_some_and(|mut old| {
                    old.all(|(other, at)| {
                        // A line that is missing already must not swallow this one, nor may the new
                        // report merely take the place of one that goes or moves.
                        let known = &missing[*at as usize];
                        let goes = || {
                            [other.gap.left, other.gap.right].contains(&Some(line))
                                || may_fall_silent(other, model)
                                || may_go_silent(other)
                                || known
                                    .ghosts
                                    .iter()
                                    .any(|x| (x.gap.lo, x.gap.hi) != (other.gap.lo, other.gap.hi))
                        };
                        !known.may_accept(ghost) && !(is_like(other, ghost) && goes())
                    })
                })
        };
        let mut promise = Promise::Vanish;
        let mut kept: Vec<Ghost> = Vec::new();
        // The words that each gap gives, once they are known.
        let mut filled: Vec<(Blanks, Words)> = Vec::new();
        for guard in said.iter().filter(|guard| is_kept(guard) && is_said(&guard.ghost)) {
            let ghost = &guard.ghost;
            let speaking = || core::iter::once(ghost).chain(spokesmen(*ghost).map(|x| &x.ghost));
            let is_known = speaking().all(|ghost| reader.recognises(ghost, 0));
            let may_be_whole = speaking().all(|ghost| reader.knows_the_kind(ghost));
            if !is_known && !speaking().all(|ghost| reader.names(ghost)) {
                continue;
            }
            // Once one rule would put back every word, the others need no more than be heard.
            if is_known && (!may_be_whole || promise == Promise::Rebuild) {
                promise = promise.max(Promise::Notice);
                kept.push(*ghost);
                continue;
            }
            // Nor is a line looked at forever that very many rules see in very many places.
            if promise == Promise::Rebuild || filled.len() >= FILLED {
                continue;
            }
            // The words come from the gap of one rule, and it is unsure whether all will speak.
            let same = |other: &&&&Guard| is_same_line(ghost, &other.ghost);
            let mut same: Vec<&&&Guard> =
                said.iter().filter(|x| core::ptr::eq(**x, *guard) || same(x)).collect();
            same.sort_by(|x, y| best_known(&x.ghost, &y.ghost));
            // One that knows the words may be taken in by another report, and take them along.
            let stays = |guard: &Guard| {
                !said.iter().any(|other| {
                    who_speaks(&other.ghost, &guard.ghost).is_lt()
                        && is_same_line(&other.ghost, &guard.ghost)
                        && !is_same_line(&other.ghost, ghost)
                })
            };
            let sure = same.iter().position(|guard| is_kept(guard) && stays(guard));
            let sure = sure.unwrap_or(same.len() - 1);
            let mut words = Words { is_whole: true, letters: usize::MAX };
            for other in &same[..=sure] {
                let ghost = &other.ghost;
                let gap = (ghost.kind(), ghost.gap, ghost.nth > 1, ghost.numbers);
                let known = filled.iter().find(|(known, _)| *known == gap).map(|x| x.1);
                let new = || match filled.len() {
                    FILLED.. => Words { is_whole: false, letters: 0 },
                    _ => reader.fill(ghost, model, rhythms, sources),
                };
                let one = known.unwrap_or_else(new);
                if known.is_none() && filled.len() < FILLED {
                    filled.push((gap, one));
                }
                words = words.and(one);
            }
            if may_be_whole && words.is_whole {
                promise = Promise::Rebuild;
                kept.push(*ghost);
                continue;
            }
            if is_known || speaking().all(|ghost| reader.recognises(ghost, words.letters)) {
                promise = promise.max(Promise::Notice);
                kept.push(*ghost);
            }
        }
        out[line as usize] = promise;
        kept.sort_by(who_speaks);
        let more = kept.len().saturating_sub(REASONS) as u32;
        reasons.extend(kept.iter().take(REASONS).map(|&ghost| Because { line, ghost, more }));
    }
    Promises { all: out, reasons }
}

/// Of the rules that see one missing line, the one whose gap the words are taken from comes first: a
/// rule that knows the neighbours in a group, then the one that is reported. A line that was placed
/// behind another knows its neighbours least.
pub fn best_known(x: &Ghost, y: &Ghost) -> Ordering {
    let order = |ghost: &Ghost| {
        let is_rhythm = ghost.rule.family.is_rhythm();
        (ghost.nth > 1 && !is_rhythm, ghost.gap.grouping == 0 || is_rhythm)
    };
    let order = order(x).cmp(&order(y));
    (x.kind() == ANY).cmp(&(y.kind() == ANY)).then(order).then_with(|| who_speaks(x, y))
}

pub fn is_like(x: &Ghost, y: &Ghost) -> bool {
    x.kind() == y.kind() && x.gap.lo < y.gap.hi && y.gap.lo < x.gap.hi
}

/// What is reported now, by the kinds that it names. Some places are as wide as the file, so what has
/// nothing to do with a line must be passed over quickly.
struct Known {
    all: Shelf,
    of_kind: Map<Kind, Shelf>,
}

impl Known {
    fn new(missing: &[Line], seed: Seed) -> Known {
        let all = (0..).zip(missing);
        let all = || all.clone().flat_map(|(at, line)| line.ghosts.iter().map(move |x| (*x, at)));
        let mut of_kind: Map<Kind, Vec<(Ghost, u32)>> = seed.map();
        for (ghost, at) in all() {
            for kind in core::iter::once(ghost.kind()).chain(ghost.others()) {
                of_kind.entry(kind).or_default().push((ghost, at));
            }
        }
        let mut shelves = seed.map();
        shelves.extend(of_kind.into_iter().map(|(kind, x)| (kind, Shelf::new(x.into_iter()))));
        Known { all: Shelf::new(all()), of_kind: shelves }
    }

    /// The reports beside the first few of these ghosts that decide which of them all are kept. `None`
    /// if so many lines are missing here that looking at them would take too long.
    ///
    /// The reports do not compete among themselves: that was settled before they were made. So of those
    /// that say the same about other jobs, in places that overlap the same ghosts, the first to have
    /// its turn stands for all.
    fn rivals<'k>(&'k self, ghosts: &[Ghost], few: usize, kinds: &Kinds) -> Option<Vec<&'k Ghost>> {
        let mut groups: Vec<(u32, u32)> =
            ghosts.iter().map(|ghost| (ghost.gap.grouping, ghost.gap.group)).collect();
        groups.sort_unstable();
        groups.dedup();
        let mut rivals: Vec<Kind> = Vec::new();
        for ghost in ghosts.iter().filter(|ghost| ghost.kind() != ANY) {
            rivals.extend(kinds.sisters(ghost.kind()));
            rivals.extend(ghost.others().flat_map(|other| [other, ghost.kind()]));
        }
        rivals.sort_unstable();
        rivals.dedup();

        let mut looked_at = 0;
        let mut alike: Vec<(Alike, &Ghost)> = Vec::new();
        let look = |x: &'k Ghost, alike: &mut Vec<(Alike, &'k Ghost)>| {
            let is_beside = groups.binary_search(&(x.gap.grouping, x.gap.group)).is_ok();
            let names_others = x.others().next().is_some();
            if !is_beside && !names_others && rivals.binary_search(&x.kind()).is_err() {
                return;
            }
            let sure = (x.takes_turns(), x.nth == 1 && x.is_clear());
            let overlaps = ghosts.iter().zip(0..).filter(|(ghost, _)| ghost.overlaps(x));
            let overlaps = overlaps.fold(0u128, |all, (_, at)| all | 1 << at);
            let own = is_beside.then(|| (x.place(), x.rule));
            let new = (x.kind(), x.others, x.gap.grouping, sure, overlaps, own);
            match alike.iter_mut().find(|(known, _)| *known == new) {
                Some((_, first)) if turn(x, first).is_lt() => *first = x,
                Some(_) => {}
                None => alike.push((new, x)),
            }
        };
        for ghost in &ghosts[..few] {
            let (lo, hi) = (ghost.gap.lo, ghost.gap.hi);
            let (all, sisters) = match ghost.kind() {
                ANY => (Some(&self.all), &[][..]),
                kind => (None, kinds.sisters(kind)),
            };
            let same = [ghost.kind(), ANY].into_iter().chain(ghost.others());
            let same = same.chain(sisters.iter().copied()).filter(|_| all.is_none());
            for shelf in all.into_iter().chain(same.filter_map(|kind| self.of_kind.get(&kind))) {
                for (x, _) in shelf.overlapping(lo, hi) {
                    looked_at += 1;
                    if looked_at > MOST_REPORTS || alike.len() > MOST_GUARDS {
                        return None;
                    }
                    look(x, &mut alike);
                }
            }
        }
        Some(alike.into_iter().map(|x| x.1).collect())
    }

    /// The reports that may be about the same line as this ghost, each with the number of its line.
    /// `None` if there are too many.
    fn near(&self, ghost: &Ghost) -> Option<impl Iterator<Item = &(Ghost, u32)>> {
        let shelves = match ghost.kind() {
            ANY => [Some(&self.all), None],
            kind => [self.of_kind.get(&kind), self.of_kind.get(&ANY)],
        };
        let (lo, hi) = (ghost.gap.lo, ghost.gap.hi);
        let all = || shelves.into_iter().flatten().flat_map(move |shelf| shelf.overlapping(lo, hi));
        (all().take(MOST_REPORTS + 1).count() <= MOST_REPORTS).then(all)
    }
}

/// What matters about a report when others compete with it: the kinds that it names, its grouping, how
/// it is heard, and which ghosts it overlaps. One in the same group as a ghost stands for itself.
type Alike = (
    Kind,
    [Kind; NAMES - 1],
    u32,
    (bool, bool),
    u128,
    Option<((u32, u32, Kind, u32, u32, u32, Family), Rule)>,
);

/// If the reach of a grouping grows by the loss, nor is no longer sure that a group near the end
/// of the file is complete, and says nothing about it.
fn may_fall_silent(ghost: &Ghost, model: &Model) -> bool {
    let reach = model.groups.all[ghost.gap.grouping as usize].most_reach;
    let is_near = |lines: u32| lines <= reach + 1;
    match (ghost.gap.left, ghost.gap.right) {
        (None, Some(right)) => is_near(right),
        (Some(left), None) => is_near(model.kinds.lines() - left),
        _ => false,
    }
}

/// How well the words of a line would be filled in.
#[derive(Clone, Copy)]
struct Words {
    is_whole: bool,
    /// Letters in the words that are right.
    letters: usize,
}

impl Words {
    /// The worse of both.
    fn and(self, other: Words) -> Words {
        Words {
            is_whole: self.is_whole && other.is_whole,
            letters: self.letters.min(other.letters),
        }
    }
}

/// What a ghost knows about the words of its line.
pub struct Clue {
    pub gap: Gap,
    pub in_silence: bool,
    pub counted: Option<(usize, Option<i64>)>,
}

impl Clue {
    pub fn new(ghost: &Ghost, model: &Model, rhythms: &Rhythms, gone: Gone) -> Clue {
        let mut gap = ghost.gap;
        let is_rhythm = ghost.rule.family.is_rhythm();
        if ghost.nth > 1 && !is_rhythm {
            // Between this line and the ends of the gap other lines are missing.
            (gap.left, gap.right) = (None, None);
        }
        let counted = match (ghost.rule.family, ghost.numbers) {
            (Family::Number(slot), Some(numbers)) => Some((slot as usize, Some(numbers.first))),
            _ => rhythms.counted_between(model, gap.lo, gap.hi, gone).map(|(slot, counted)| {
                let number = if let Counted::One(number) = counted { Some(number) } else { None };
                (slot, number)
            }),
        };
        Clue { gap, in_silence: is_rhythm && ghost.nth > 1, counted }
    }
}

/// Somebody who looks for one line among the reports.
pub struct Reader<'k, 'a> {
    kinds: &'k Kinds<'a>,
    line: u32,
    kind: Kind,
    /// How many letters the line has.
    letters: usize,
    /// Its running number alone tells it from every other line.
    is_numbered: bool,
}

impl<'k, 'a> Reader<'k, 'a> {
    pub fn new(line: u32, model: &'k Model<'a>, rhythms: &Rhythms) -> Self {
        let kinds = &model.kinds;
        let kind = kinds.of(line);
        let in_slots = kinds.slots(line).iter().map(|&value| letters(kinds.values[value as usize]));
        let letters = fixed_letters(kinds, kind, false) + in_slots.sum::<usize>();
        Reader { kinds, line, kind, letters, is_numbered: rhythms.is_known_by_number(kinds, line) }
    }

    fn names(&self, ghost: &Ghost) -> bool {
        ghost.names(self.kind, self.kinds)
    }

    /// Does the report leave no doubt about the fixed words, and little about the place?
    fn knows_the_kind(&self, ghost: &Ghost) -> bool {
        ghost.kind() == self.kind
            && ghost.is_clear()
            && ghost.others().next().is_none()
            && ghost.gap.hi - ghost.gap.lo <= WIDEST + 1
    }

    /// Would they recognise it? At least half of its letters must be there. If `open door` is
    /// reported as `open {?}`, nobody can tell which line it was. `filled` is how many letters are
    /// right in the words that were filled in.
    pub fn recognises(&self, ghost: &Ghost, filled: usize) -> bool {
        if !self.names(ghost) {
            return false;
        }
        if ghost.kind() == ANY {
            return self.is_numbered;
        }
        // Among several names, the one that fits is whole. A sister is known but for the words in
        // which the sisters differ.
        let is_vague = !ghost.is_clear() && !ghost.others().any(|other| other == self.kind);
        let kind = if is_vague { ghost.kind() } else { self.kind };
        let slots = 0..self.kinds.slots(self.line).len();
        let constant = slots.filter_map(|slot| self.kinds.only_value(self.kind, slot, 1));
        let filled = filled.max(constant.map(letters).sum());
        let known = fixed_letters(self.kinds, kind, is_vague) + filled;
        known > 0 && 2 * known >= self.letters
    }

    /// What a report would say in the slots of the line.
    fn fill(
        &self,
        ghost: &Ghost,
        model: &Model,
        rhythms: &Rhythms,
        sources: &mut Sources,
    ) -> Words {
        if ghost.kind() == ANY {
            // The number says nothing about the other words.
            return Words { is_whole: false, letters: 0 };
        }
        let is_other = ghost.others().any(|other| other == self.kind);
        let kind = if is_other { self.kind } else { ghost.kind() };
        let clue = Clue::new(ghost, model, rhythms, &[self.line]);
        let Clue { gap, in_silence, counted } = &clue;
        let (in_silence, counted) = (*in_silence, *counted);
        let blank = Blank { kind, gap, in_silence, counted, mine: Some(self.line) };
        let mut words = Words { is_whole: true, letters: 0 };
        let slots = self.kinds.slots(self.line);
        for (is_right, &value) in sources.check(model, blank).zip(slots) {
            words.is_whole &= is_right == Some(true);
            if is_right == Some(true) {
                words.letters += letters(self.kinds.values[value as usize]);
            }
        }
        words
    }
}

/// The letters in the fixed words of a kind. If the report is vague, those in which its sisters
/// differ are left open.
fn fixed_letters(kinds: &Kinds, kind: Kind, is_vague: bool) -> usize {
    let parts = kinds.parts(kind).map(|part| match part {
        Part::Fixed(text) => letters(text),
        Part::Differs(text) if !is_vague => letters(text),
        Part::Differs(_) | Part::Slot(_) => 0,
    });
    parts.sum()
}

fn letters(text: &[u8]) -> usize {
    if text.is_ascii() {
        return text.iter().filter(|byte| byte.is_ascii_alphabetic()).count();
    }
    let chars = text.utf8_chunks().flat_map(|chunk| chunk.valid().chars());
    chars.filter(|c| c.is_alphabetic()).count()
}
