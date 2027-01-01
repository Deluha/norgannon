//! What nor promises for each line, worked out without deleting anything.
//! docs/engine.md section 6, "The promise".

mod known;

use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use known::Known;

use crate::groups::ANY;
use crate::hash::{Map, Seed};
use crate::kinds::{Kind, Kinds, Part};
use crate::rebuild::{Blank, Sources};
use crate::recount::Recount;
use crate::rules::guards::{Guards, Packed};
use crate::rules::neighbours::Guard;
use crate::rules::rhythm::{Counted, Rhythms};
use crate::rules::{
    Account, Accounts, Family, Gap, Ghost, Gone, Line, Model, Numbers, Rule, is_same_line, is_tied,
    settle, who_is_louder, who_speaks,
};
use crate::settings::{KIN, MOST_GUARDS, SPARE_GUARDS, WIDEST};
use crate::sort::Sort;
use crate::tell::{Brief, Reason};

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

#[derive(Default)]
pub struct Promises {
    /// One for each line.
    pub all: Vec<Promise>,
    /// See `Learned`.
    pub reasons: Vec<Brief>,
    pub habits: Vec<Reason>,
    pub first_reason: Vec<u32>,
    pub more: Vec<u8>,
}

/// For one line, words are filled in from so many different gaps.
const FILLED: usize = 16;

/// All that decides what is filled in for a guard: the kind, the gap, and the number that is absent.
type Blanks = (Kind, Gap, Option<Numbers>);

/// Reasons kept for one line.
const REASONS: usize = 2;

/// All that the rules have to say.
pub struct Heard<'h> {
    pub rhythms: &'h Rhythms<'h>,
    /// Sorted by line, as `held_back` is.
    pub guards: &'h Guards,
    pub accounts: &'h Accounts,
    /// What is reported now.
    pub missing: &'h [Line],
    /// What else each line would let speak if it were gone.
    pub held_back: &'h [(u32, Ghost)],
    /// For the rules at their limit.
    pub recount: &'h Recount,
    pub letters: &'h Letters,
}

/// What all guards say that differ in no more than their line and their place. There are millions of
/// guards and few of these, so whatever can be said for all of them at once is worked out here.
#[derive(Clone, Copy)]
struct About {
    rule: Rule,
    account: Account,
    /// The rule might still speak after the loss.
    is_loud: bool,
    is_ignored: bool,
    /// The rule stands at its limit, so its `Recount` decides.
    is_recounted: bool,
    /// Gaps that the rule would then see.
    gaps: u32,
    /// The ghosts of the other kinds that it names.
    rivals: u32,
    /// Of two, the one with the smaller number speaks. Between equal ones their places decide.
    voice: u32,
    /// Its place in `Learned::habits`.
    habit: u32,
}

/// One for each `Guards::common_id`. `None` for those that no guard has any more.
fn about_all(
    heard: &Heard,
    is_ignored: impl Fn(&Ghost) -> bool,
    habits: &mut Vec<Reason>,
    seed: Seed,
) -> Vec<Option<About>> {
    let &Heard { guards, accounts, recount, .. } = heard;
    let mut first: Vec<(usize, Guard)> = Vec::new();
    let mut out: Vec<Option<About>> = vec![None; guards.commons()];
    let mut at_limit: Map<Rule, bool> = seed.map();
    at_limit.extend(recount.keys().map(|(rule, _)| (*rule, true)));
    for packed in guards.iter() {
        let at = guards.common_id(packed);
        if out[at].is_some() {
            continue;
        }
        let guard = guards.open(packed);
        let Guard { ghost, gaps, .. } = &guard;
        let rule = ghost.rule;
        let account = accounts.get(&rule).copied();
        // Of several names, the loss can change which one leads. Its rule then answers for the ghosts
        // of the others too.
        let ghosts_of = |expects| accounts.get(&Rule { expects, ..rule });
        out[at] = Some(About {
            rule,
            account: account.unwrap_or_default(),
            is_loud: account.is_some_and(|a| a.might_afford(rule.family)),
            is_ignored: is_ignored(ghost),
            is_recounted: at_limit.contains_key(&rule),
            gaps: *gaps,
            rivals: ghost.others().filter_map(ghosts_of).map(|a| a.ghosts).sum(),
            voice: 0,
            habit: habits.len() as u32,
        });
        habits.push(Reason::anywhere(ghost));
        first.push((at, guard));
    }
    first.order_by(|x, y| who_is_louder(&x.1.ghost, &y.1.ghost));
    let mut voice = 0;
    for (i, (at, guard)) in first.iter().enumerate() {
        let before = i.checked_sub(1).map(|i| &first[i].1.ghost);
        voice += u32::from(before.is_some_and(|x| who_is_louder(x, &guard.ghost).is_lt()));
        if let Some(about) = &mut out[*at] {
            about.voice = voice;
        }
    }
    out
}

/// A guard of the line under test whose rule may speak. Sets of them are kept as one bit for each:
/// there are never more than `MOST_GUARDS`.
struct Speaker<'g> {
    guard: Guard,
    about: &'g About,
    /// Those that see the same line.
    same: u64,
    /// Those that speak before this one, if they see the same line.
    first: u64,
}

/// The numbers of the bits in a set, rising.
fn each(mut set: u64) -> impl Iterator<Item = usize> {
    core::iter::from_fn(move || {
        let at = (set != 0).then(|| set.trailing_zeros() as usize)?;
        set &= set - 1;
        Some(at)
    })
}

/// Which of them pass.
fn those(said: &[Speaker], pass: impl Fn(&Speaker) -> bool) -> u64 {
    said.iter().enumerate().fold(0, |set, (at, one)| set | u64::from(pass(one)) << at)
}

/// Finds out who of them sees the same line as another, and who speaks first.
fn compare(said: &mut [Speaker]) {
    for at in 0..said.len() {
        let (before, rest) = said.split_at_mut(at);
        let [one, ..] = rest else { return };
        let ghost = &one.guard.ghost;
        one.same |= u64::from(is_same_line(ghost, ghost)) << at;
        for (other_at, other) in before.iter_mut().enumerate() {
            let other_ghost = &other.guard.ghost;
            if is_same_line(ghost, other_ghost) {
                one.same |= 1 << other_at;
                other.same |= 1 << at;
            }
            let order = other.about.voice.cmp(&one.about.voice);
            match order.then_with(|| other_ghost.place().cmp(&ghost.place())) {
                Ordering::Less => one.first |= 1 << other_at,
                Ordering::Greater => other.first |= 1 << at,
                Ordering::Equal => {}
            }
        }
    }
}

/// The one in this set that speaks before the others.
fn leader(said: &[Speaker], set: u64) -> Option<usize> {
    each(set).find(|&at| said[at].first & set == 0)
}

/// Another rule may see the same line and speak in place of this one, also if only a third one brings
/// the two together. These are all that do.
fn spokesmen(said: &[Speaker], at: usize) -> u64 {
    let Speaker { guard: Guard { ghost, .. }, same, first, .. } = &said[at];
    let mut joined = *same;
    if ghost.gap.grouping == 0 && first & !same != 0 {
        for job in each(*same).filter(|&job| is_tied(ghost, &said[job].guard.ghost)) {
            joined |= said[job].same;
        }
    }
    joined & first
}

/// Would `settle` surely keep all of these guards of one line? It compares only those that differ in
/// what they expect, or offer several kinds, or look at two gaps that touch.
fn are_settled(speaking: &[Speaker]) -> bool {
    let ghosts = || speaking.iter().map(|one| &one.guard.ghost);
    let mut turns = ghosts().filter(|ghost| ghost.takes_turns()).peekable();
    let first = turns.peek().map(|ghost| ghost.kind());
    // No gap ends where another begins, because all of them lie around the line.
    let left = ghosts().filter_map(|ghost| ghost.gap.left).max();
    let right = ghosts().filter_map(|ghost| ghost.gap.right).min();
    turns.all(|ghost| Some(ghost.kind()) == first && ghost.others().next().is_none())
        && left.is_none_or(|left| right.is_none_or(|right| left < right))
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
    let &Heard { rhythms, guards, accounts, missing, held_back, recount, letters } = heard;
    let mut habits = Vec::new();
    let about = about_all(heard, is_ignored, &mut habits, seed);
    let about = |packed: &Packed| about[guards.common_id(packed)].as_ref();
    let mut out = vec![Promise::Vanish; model.kinds.lines() as usize];
    // So that it never has to move: while a list grows, it takes the room of two.
    let mut reasons = Vec::with_capacity(REASONS * out.len());
    let mut known = Known::new(missing, model, seed);
    let mut first_reason: Vec<u32> = Vec::with_capacity(out.len() + 1);
    let mut all_more = vec![0; out.len()];
    let mut ghosts: Vec<Ghost> = Vec::new();
    let mut said: Vec<Speaker> = Vec::new();
    let mut silent: Vec<(u32, bool)> = Vec::new();
    // The words that each gap gives, once they are known.
    let mut filled: Vec<(Blanks, Words)> = Vec::new();
    let mut held_back = held_back;
    for of_line in guards.of_lines() {
        let line = of_line[0].line;
        // Without a line that a slot needs, the kinds would be others.
        if model.kinds.needed[line as usize] || model.groups.is_crowded(&model.kinds, line) {
            continue;
        }
        said.clear();
        for packed in of_line {
            if let Some(about) = about(packed).filter(|about| about.is_loud) {
                said.push(Speaker { guard: guards.open(packed), about, same: 0, first: 0 });
            }
        }
        if said.is_empty() {
            continue;
        }
        while held_back.first().is_some_and(|(other, _)| *other < line) {
            held_back = &held_back[1..];
        }
        let released = held_back.iter().take_while(|(other, _)| *other == line).count();
        let released = || held_back[..released].iter().map(|(_, ghost)| ghost);
        // Each of them is compared with every other.
        if said.len() + released().count() > MOST_GUARDS {
            continue;
        }
        let is_loud = |ghost: &Ghost| {
            let account = accounts.get(&ghost.rule);
            account.is_some_and(|a| a.might_afford(ghost.rule.family))
        };
        let is_alone = known.is_empty_around(said.iter().map(|one| &one.guard.ghost));
        if !is_alone || released().any(is_loud) || !are_settled(&said) {
            ghosts.clear();
            ghosts.extend(said.iter().map(|one| one.guard.ghost));
            ghosts.extend(released().copied().filter(is_loud));
            // What is reported here already competes with them.
            let Some(old) = known.rivals(&ghosts, said.len(), &model.kinds) else { continue };
            ghosts.extend(old.into_iter().copied());
            let mut keep = settle(&ghosts, &model.kinds, seed).into_iter();
            said.retain(|_| keep.next() == Some(true));
        }
        compare(&mut said);
        let reader = Reader::new(line, model, rhythms, letters);
        let is_kept = |Speaker { guard, about, .. }: &Speaker| {
            let ghost = &guard.ghost;
            let is_mine = |other: &&Ghost| {
                let is_named = other.kind() == ghost.kind()
                    || ghost.others().any(|kind| kind == other.kind())
                    || other.others().any(|kind| kind == ghost.kind());
                is_named && other.rule == Rule { expects: other.kind(), ..ghost.rule }
            };
            let speaks = || {
                let is_known = about.is_recounted.then(|| recount.get(&(ghost.rule, line)));
                if let Some(speaks) = is_known.flatten() {
                    return *speaks;
                }
                let more = about.rivals + guard.gaps + released().filter(is_mine).count() as u32;
                let is_rhythm = ghost.rule.family.is_rhythm();
                let spare = if is_rhythm { guard.kin } else { guard.kin.max(SPARE_GUARDS) };
                guard.firm && about.account.affords(ghost.rule.family, more, spare)
            };
            guard.holds
                && guard.inside
                && !about.is_ignored
                && speaks()
                && model.groups.all[ghost.gap.grouping as usize].survives(ghost.gap.group)
        };
        // The loss may be the one ghost too many for a rule that reports something now.
        let may_go_silent = |rule: &Rule| {
            let more = of_line.iter().filter_map(about).filter(|about| about.rule == *rule);
            let more: u32 = more.map(|about| about.gaps).sum();
            let more = more + released().filter(|other| other.rule == *rule).count() as u32;
            !accounts[rule].affords(rule.family, more, KIN as u32)
        };
        let holding = those(&said, |one| one.guard.holds && one.guard.inside);
        let numbered = those(&said, |one| one.about.rule.expects == ANY);
        let near =
            those(&said, |one| one.about.rule.grouping > 0 && !one.about.rule.family.is_rhythm());
        let recognised = those(&said, |one| reader.recognises(&one.guard.ghost, 0));
        silent.clear();
        filled.clear();
        let mut promise = Promise::Vanish;
        let mut kept = 0u64;
        for (at, one) in said.iter().enumerate().filter(|(_, one)| is_kept(one)) {
            let ghost = &one.guard.ghost;
            let speaking = spokesmen(&said, at);
            if speaking & !holding != 0
                || released().any(|other| is_same_line(ghost, other))
                || !is_alone && !known.leave_alone(ghost, line, &mut silent, may_go_silent)
            {
                continue;
            }
            let speaking = speaking | 1 << at;
            let all = |pass: &dyn Fn(&Ghost) -> bool| {
                each(speaking).all(|at| pass(&said[at].guard.ghost))
            };
            let is_known = speaking & !recognised == 0;
            if !is_known && !all(&|ghost| reader.names(ghost)) {
                continue;
            }
            let may_be_whole = all(&|ghost| reader.knows_the_kind(ghost));
            // Once one rule would put back every word, the others need no more than be heard.
            if is_known && (!may_be_whole || promise == Promise::Rebuild) {
                promise = promise.max(Promise::Notice);
                kept |= 1 << at;
                continue;
            }
            // Nor is a line looked at forever that very many rules see in very many places.
            if promise == Promise::Rebuild || filled.len() >= FILLED {
                continue;
            }
            // The words come from the gap of one rule, and it is unsure whether all will speak. In the
            // order of `best_known`, for guards: first those that know the neighbours in a group.
            let mut same = one.same | 1 << at;
            let mut words = Words { is_whole: true, letters: usize::MAX };
            while same != 0 {
                let some = [near, !numbered, u64::MAX].map(|set| same & set);
                let first =
                    some.into_iter().find(|set| *set != 0).and_then(|set| leader(&said, set));
                let Some(other) = first else { break };
                same &= !(1 << other);
                let other = &said[other];
                let ghost = &other.guard.ghost;
                let gap = (ghost.kind(), ghost.gap, ghost.numbers);
                let known = filled.iter().find(|(known, _)| *known == gap).map(|x| x.1);
                let new = || match filled.len() {
                    FILLED.. => Words { is_whole: false, letters: 0 },
                    _ => reader.fill(ghost, model, sources),
                };
                let new = known.unwrap_or_else(new);
                if known.is_none() && filled.len() < FILLED {
                    filled.push((gap, new));
                }
                words = words.and(new);
                // One that knows the words may be taken in by another report, and take them along.
                if other.first & other.same & !one.same == 0 && is_kept(other) {
                    break;
                }
            }
            if may_be_whole && words.is_whole {
                promise = Promise::Rebuild;
                kept |= 1 << at;
            } else if is_known || all(&|ghost| reader.recognises(ghost, words.letters)) {
                promise = promise.max(Promise::Notice);
                kept |= 1 << at;
            }
        }
        out[line as usize] = promise;
        first_reason.resize(line as usize + 1, reasons.len() as u32);
        all_more[line as usize] = kept.count_ones().saturating_sub(REASONS as u32) as u8;
        for _ in 0..REASONS.min(kept.count_ones() as usize) {
            let Some(at) = leader(&said, kept) else { break };
            kept &= !(1 << at);
            reasons.push(Brief::new(said[at].about.habit, &said[at].guard.ghost));
        }
    }
    first_reason.resize(out.len() + 1, reasons.len() as u32);
    reasons.shrink_to_fit();
    Promises { all: out, reasons, habits, first_reason, more: all_more }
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
    /// What the rule itself counts, and the number that runs through all lines.
    pub counted: [Option<(usize, Option<i64>)>; 2],
}

impl Clue {
    pub fn new(ghost: &Ghost, model: &Model, rhythms: &Rhythms, gone: Gone) -> Clue {
        let mut gap = ghost.gap;
        let is_rhythm = ghost.rule.family.is_rhythm();
        if ghost.nth > 1 && !is_rhythm {
            // Between this line and the ends of the gap other lines are missing.
            (gap.left, gap.right) = (None, None);
        }
        let own = match (ghost.rule.family, ghost.numbers) {
            (Family::Number(slot), Some(numbers)) => Some((slot as usize, Some(numbers.first))),
            _ => None,
        };
        let of_all = rhythms.counted_between(model, gap.lo, gap.hi, gone).map(|(slot, counted)| {
            let number = if let Counted::One(number) = counted { Some(number) } else { None };
            (slot, number)
        });
        // If both speak of the same slot, the rule has the last word: it knows which of several it is.
        let counted = [own, of_all.filter(|all| own.is_none_or(|own| own.0 != all.0))];
        Clue { gap, in_silence: is_rhythm && ghost.nth > 1, counted }
    }
}

/// How many letters each kind of line has in its words.
pub struct Letters(Vec<OfKind>);

struct OfKind {
    /// In its fixed words.
    fixed: usize,
    /// The same without those in which its sisters differ. A report that is vague leaves them open.
    shared: usize,
    /// In the slots that are the same in every line, also if there is one line fewer.
    constant: usize,
}

impl Letters {
    pub fn new(kinds: &Kinds) -> Letters {
        let about = |kind: Kind| {
            let (mut fixed, mut differ) = (0, 0);
            for part in kinds.parts(kind) {
                match part {
                    Part::Fixed(text) => fixed += letters(text),
                    Part::Differs(text) => differ += letters(text),
                    Part::Slot(_) => {}
                }
            }
            let slots = 0..kinds.slots(kinds.lines_of(kind)[0]).len();
            let constant = slots.filter_map(|slot| kinds.only_value(kind, slot, 1));
            OfKind { fixed: fixed + differ, shared: fixed, constant: constant.map(letters).sum() }
        };
        Letters((0..kinds.count() as Kind).map(about).collect())
    }
}

/// Somebody who looks for one line among the reports.
pub struct Reader<'k, 'a> {
    kinds: &'k Kinds<'a>,
    rhythms: &'k Rhythms<'k>,
    letters: &'k Letters,
    line: u32,
    kind: Kind,
}

impl<'k, 'a> Reader<'k, 'a> {
    pub fn new(
        line: u32,
        model: &'k Model<'a>,
        rhythms: &'k Rhythms<'k>,
        letters: &'k Letters,
    ) -> Self {
        Reader { kinds: &model.kinds, rhythms, letters, line, kind: model.kinds.of(line) }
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
            // Its running number alone must tell it from every other line.
            return self.rhythms.is_known_by_number(self.kinds, self.line);
        }
        // Among several names, the one that fits is whole. A sister is known but for the words in
        // which the sisters differ.
        let is_vague = !ghost.is_clear() && !ghost.others().any(|other| other == self.kind);
        let own = &self.letters.0[self.kind as usize];
        let fixed = if is_vague { self.letters.0[ghost.kind() as usize].shared } else { own.fixed };
        let known = fixed + filled.max(own.constant);
        known > 0 && self.has_at_most(2 * known)
    }

    /// Has the line no more letters than this? There are never more of them than bytes, so they need
    /// not always be counted.
    fn has_at_most(&self, most: usize) -> bool {
        let fixed = self.letters.0[self.kind as usize].fixed;
        let slots = self.kinds.slots(self.line).iter();
        let words = || slots.clone().map(|&value| self.kinds.values[value as usize]);
        fixed + words().map(<[u8]>::len).sum::<usize>() <= most
            || fixed + words().map(letters).sum::<usize>() <= most
    }

    /// What a report would say in the slots of the line.
    fn fill(&self, ghost: &Ghost, model: &Model, sources: &mut Sources) -> Words {
        if ghost.kind() == ANY {
            // The number says nothing about the other words.
            return Words { is_whole: false, letters: 0 };
        }
        let is_other = ghost.others().any(|other| other == self.kind);
        let kind = if is_other { self.kind } else { ghost.kind() };
        let clue = Clue::new(ghost, model, self.rhythms, &[self.line]);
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

fn letters(text: &[u8]) -> usize {
    if text.is_ascii() {
        return text.iter().filter(|byte| byte.is_ascii_alphabetic()).count();
    }
    let chars = text.utf8_chunks().flat_map(|chunk| chunk.valid().chars());
    chars.filter(|c| c.is_alphabetic()).count()
}
