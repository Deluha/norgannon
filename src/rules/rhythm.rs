//! The rules that follow a rhythm: what returns on a clock, and what counts upwards.
//! docs/engine.md section 7.

use alloc::vec::Vec;
use core::cell::OnceCell;

use super::guards::Guards;
use super::neighbours::Guard;
use super::{Family, Fraction, Gap, Ghost, Gone, Model, Numbers, Rule, is_gone};
use crate::groups::{ANY, Files, NONE, Place, gather};
use crate::kinds::{Kind, Kinds, Part, Value};
use crate::settings::*;
use crate::sort::Sort;
use crate::time::Times;

/// Stands for a value that is no whole number, ...
const NO_NUMBER: u32 = u32::MAX;
/// ... and this for one that has no room in 32 bits. It is read from the text again.
const LONG_NUMBER: u32 = u32::MAX - 1;
/// A longer number is an identifier, and might not fit.
const DIGITS: usize = 17;
/// So many lines with the number that is due are looked at. If none of them settles it, the number is
/// taken for present: then nothing is reported, and nothing promised.
const LOOKED_AT: usize = 64;
const PASSED_OVER: usize = 1024;
/// A gap whose lines have no more slots than this is looked through without an index. That is faster,
/// and most files never need the index. It changes no answer.
const LOOKED_THROUGH: usize = 256;
/// If times run backwards somewhere, places wider than this are not searched line by line.
const SEARCHED: u32 = 2048;
/// In a wider place than this nobody looks for the number that is absent.
const WIDEST_COUNTED: u32 = 1000;

/// One line that takes part in a rhythm, with its time or its number.
#[derive(Clone, Copy, Debug)]
struct Beat {
    group: u32,
    line: u32,
    value: i64,
}

/// The usual step of a rhythm, and how many of its steps are regular.
#[derive(Clone, Copy, Debug)]
struct Tempo {
    step: i64,
    regular: u32,
    total: u32,
    /// The usual step of a clock is the middle one and can move when a line goes: how far down and
    /// up, and the fewest regular steps that there would be then.
    range: (i64, i64),
    least: u32,
    /// How many more of its steps could then look like missing lines.
    more_gaps: u32,
    /// How often it stood still.
    stops: usize,
}

/// Where several lines are gone from one rhythm.
struct Hole {
    rule: Rule,
    tempo: Tempo,
    /// The nearest lines that stay. The hole is before number `at`.
    stream: Vec<Beat>,
    at: usize,
    /// How many fewer steps there are, and fewer regular ones.
    steps: u32,
    regular: u32,
}

/// No more lines than this are passed over in search of the next one of a rhythm.
const FURTHEST: usize = 4096;

pub struct Rhythms<'m> {
    files: &'m Files,
    /// One for each line, if the file has times.
    ms: Option<&'m [i64]>,
    /// Times never run backwards.
    is_sorted: bool,
    /// One for each value.
    numbers: Vec<u32>,
    /// Made when it is first needed.
    index: OnceCell<Index>,
    /// The number that runs through all kinds of line, if there is one: which slot, and its step.
    pub counter: Option<Counter>,
    /// Every rhythm that was found, sorted by what it expects. Known after `listen`.
    tempos: Vec<(Rule, Tempo)>,
    /// The numbers in that slot that more than one line has, sorted.
    repeated: Vec<i64>,
}

/// Finds the lines that have a number.
struct Index {
    /// The values that are numbers, in the order of the numbers. `7` and `007` are two values.
    values: Vec<Value>,
    /// The lines with value `v` are `lines[from[v]..from[v + 1]]`.
    from: Vec<u32>,
    lines: Vec<u32>,
}

#[derive(Clone, Copy)]
pub struct Counter {
    pub slot: usize,
    step: i64,
    /// With one line fewer it might be none any more.
    is_firm: bool,
}

/// What the lines around a gap say about the number that runs through all lines.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Counted {
    /// Exactly this one is absent.
    One(i64),
    Several,
    /// They run on without a gap.
    Nothing,
}

/// The whole number that a value is.
pub fn number(value: &[u8]) -> Option<i64> {
    let digits = value.strip_prefix(b"-").unwrap_or(value);
    if digits.is_empty() || digits.len() > DIGITS || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let number = digits.iter().fold(0, |sum, digit| 10 * sum + i64::from(digit - b'0'));
    Some(if digits.len() < value.len() { -number } else { number })
}

/// `(regular + 1/2) / (other + 1/2)`
fn odds(regular: u32, other: u32) -> Fraction {
    Fraction(2 * u64::from(regular) + 1, 2 * u64::from(other) + 1)
}

fn slack(step: i64) -> i64 {
    (step / 10).max(CLOCK_SLACK)
}

/// Is a distance the one that is due? Numbers must match, clocks may be a little off.
fn fits(family: Family, distance: i64, due: i64, step: i64) -> bool {
    match family {
        Family::Clock => (distance - due).abs() <= slack(step),
        _ => distance == due,
    }
}

/// A program that was stopped several times comes back in step now and then. So once its clock has a
/// habit of stopping, no long silence means lost lines. Nor does it for a clock so fast that nearly
/// every silence would be a whole number of steps.
fn recognise_stops(ghosts: &mut Vec<Ghost>, known: usize, step: i64, lines: u32) {
    let new = &mut ghosts[known..];
    // A file cannot have lost more lines than it has. Then the numbers are no count of lines.
    let is_long = |ghost: &&mut Ghost| ghost.is_long() && !ghost.is_stop;
    let long = new.iter_mut().filter(is_long).filter_map(|ghost| ghost.numbers);
    if long.map(|numbers| u64::from(numbers.lines)).sum::<u64>() > u64::from(lines) {
        new.iter_mut().filter(is_long).for_each(|ghost| ghost.is_stop = true);
    }
    let stops = new.iter().filter(|ghost| ghost.is_stop).count();
    if stops <= STOPS && CLEAR_STEPS * slack(step) <= step {
        return;
    }
    // Ghosts of one gap stand together, the first one first. A long one becomes a single stop.
    let mut out = Vec::with_capacity(new.len());
    for gap in new.chunk_by(|x, y| x.is_same_gap(y)) {
        let is_clock = gap[0].rule.family == Family::Clock;
        match gap[0].gap {
            Gap { left: Some(left), right: Some(right), .. }
                if is_clock && gap.len() as i64 >= STOPPED - 1 =>
            {
                let whole = Gap { lo: left + 1, hi: right + 1, ..gap[0].gap };
                out.push(Ghost { gap: whole, is_stop: true, nth: 1, ..gap[0] });
            }
            _ => out.extend_from_slice(gap),
        }
    }
    ghosts.truncate(known);
    ghosts.append(&mut out);
}

/// The same for what the loss of several lines would leave. If unsure, a silence is a stop.
fn drop_stops(ghosts: &mut Vec<Ghost>, known: usize, tempo: Tempo) {
    let new = ghosts.split_off(known);
    let stops = tempo.stops + new.iter().filter(|ghost| ghost.is_stop).count();
    let is_habit = stops > STOPS || CLEAR_STEPS * slack(tempo.step) > tempo.step;
    for gap in new.chunk_by(|x, y| x.is_same_gap(y)) {
        let is_clock = gap[0].rule.family == Family::Clock;
        if !(is_clock && is_habit && gap.len() as i64 >= STOPPED - 1) {
            ghosts.extend_from_slice(gap);
        }
    }
}

/// How many steps a distance is, rounded. A number may also count down.
pub fn steps_in(distance: i64, step: i64) -> i64 {
    (distance + step.abs() / 2).div_euclid(step)
}

impl Beat {
    /// Nothing beats across two logs.
    fn is_beside(&self, other: &Beat, files: &Files) -> bool {
        self.group == other.group && files.are_together(self.line, other.line)
    }
}

/// The steps between neighbours in one group, as far as they can teach something. A log that is
/// checked against others teaches nothing.
fn steps<'s>(stream: &'s [Beat], files: &'s Files) -> impl Iterator<Item = i64> + 's {
    let pairs = stream.windows(2).filter(|two| two[0].is_beside(&two[1], files));
    let first = files.checked();
    pairs.filter(move |two| two[0].line >= first).map(|two| two[1].value - two[0].value)
}

impl Tempo {
    fn find(family: Family, stream: &[Beat], files: &Files) -> Option<Tempo> {
        let tempo = match family {
            Family::Clock => Tempo::of_clock(steps(stream, files).collect())?,
            _ => Tempo::of_numbers(stream, files)?,
        };
        let is_regular = tempo.regular >= REGULAR_STEPS;
        // One of the other steps may be the gap that is asked about.
        let other = (tempo.total - tempo.regular).saturating_sub(1);
        (is_regular && odds(tempo.regular, other).reaches(ODDS)).then_some(tempo)
    }

    /// The usual step is the commonest one. Only one that most steps share can have the odds, and
    /// that one is found without sorting: each other step takes away one vote.
    fn of_numbers(stream: &[Beat], files: &Files) -> Option<Tempo> {
        let (mut step, mut votes) = (0, 0u32);
        for one in steps(stream, files) {
            if votes == 0 {
                step = one;
            }
            votes = if one == step { votes + 1 } else { votes - 1 };
        }
        if step == 0 {
            return None;
        }
        let total = steps(stream, files).count() as u32;
        let regular = steps(stream, files).filter(|&one| one == step).count() as u32;
        let range = (step, step);
        Some(Tempo { step, regular, total, range, least: regular, more_gaps: 0, stops: 0 })
    }

    /// The usual step is the middle one.
    fn of_clock(mut steps: Vec<i64>) -> Option<Tempo> {
        let total = steps.len();
        if total < REGULAR_STEPS as usize {
            return None;
        }
        let (from, to) = ((total / 2).saturating_sub(1), (total / 2 + 2).min(total - 1));
        // Only the few in the middle have to stand in their right places.
        steps.order_part_by(from..to + 1, Ord::cmp);
        let middle = steps[from..=to].to_vec();
        let step = steps[total / 2];
        if step < FASTEST_CLOCK {
            return None;
        }
        let near = |step: i64| {
            steps.iter().filter(|&&one| fits(Family::Clock, one, step, step)).count() as u32
        };
        let is_gap = |one: i64, step: i64| {
            let k = steps_in(one, step.max(1));
            k >= 2 && fits(Family::Clock, one, k * step, step)
        };
        let gaps = |step: i64| steps.iter().filter(|&&one| is_gap(one, step)).count() as u32;
        let regular = near(step);
        if odds(regular, (total as u32 - regular).saturating_sub(1)).reaches(ODDS) {
            let least = middle.iter().map(|&step| near(step)).min()?;
            let most = middle.iter().map(|&step| gaps(step)).max()?;
            Some(Tempo {
                stops: 0,
                step,
                regular,
                total: total as u32,
                range: (middle[0], middle[middle.len() - 1]),
                least,
                more_gaps: most.saturating_sub(gaps(step)),
            })
        } else {
            None
        }
    }
}

impl<'m> Rhythms<'m> {
    pub fn new(kinds: &Kinds, times: Option<&'m Times>, files: &'m Files) -> Self {
        let ms = times.map(|times| &times.ms[..]);
        let short = |number| u32::try_from(number).ok().filter(|&x| x < LONG_NUMBER);
        let numbers = kinds.values.iter().map(|value| match number(value) {
            Some(number) => short(number).unwrap_or(LONG_NUMBER),
            None => NO_NUMBER,
        });
        let mut rhythms = Rhythms {
            files,
            ms,
            is_sorted: ms.is_none_or(|ms| ms.is_sorted()),
            numbers: numbers.collect(),
            index: OnceCell::new(),
            counter: None,
            tempos: Vec::new(),
            repeated: Vec::new(),
        };
        rhythms.counter = rhythms.find_counter(kinds);
        if let Some(Counter { slot, .. }) = rhythms.counter {
            let mut all: Vec<i64> =
                rhythms.shared(kinds, slot).iter().map(|beat| beat.value).collect();
            all.order();
            let twice = all.chunk_by(|a, b| a == b).filter(|same| same.len() > 1);
            rhythms.repeated = twice.map(|same| same[0]).collect();
        }
        rhythms
    }

    fn number_of(&self, kinds: &Kinds, value: Value) -> Option<i64> {
        match self.numbers[value as usize] {
            NO_NUMBER => None,
            LONG_NUMBER => number(kinds.values[value as usize]),
            number => Some(i64::from(number)),
        }
    }

    pub fn number_at(&self, kinds: &Kinds, line: u32, slot: usize) -> Option<i64> {
        self.number_of(kinds, *kinds.slots(line).get(slot)?)
    }

    /// The first numbers of all lines, whatever their kind.
    fn shared(&self, kinds: &Kinds, slot: usize) -> Vec<Beat> {
        let lines = 0..kinds.lines();
        let beat = |line| Some(Beat { group: 0, line, value: self.number_at(kinds, line, slot)? });
        lines.filter_map(beat).collect()
    }

    /// Does the number that runs through all lines tell this one from every other? It must also
    /// stand at the start or the end of the line. Elsewhere it may be a port or a duration.
    pub fn is_known_by_number(&self, kinds: &Kinds, line: u32) -> bool {
        let Some(Counter { slot, .. }) = self.counter else { return false };
        let Some(number) = self.number_at(kinds, line, slot) else { return false };
        let says_nothing = |part: Part| match part {
            Part::Fixed(text) | Part::Differs(text) => {
                !text.iter().any(|&byte| byte.is_ascii_alphanumeric() || byte > 127)
            }
            Part::Slot(_) => false,
        };
        let parts = || kinds.parts(kinds.of(line));
        let mut before = parts().take_while(|part| *part != Part::Slot(slot));
        let mut after = parts().skip_while(|part| *part != Part::Slot(slot)).skip(1);
        self.repeated.binary_search(&number).is_err()
            && (before.all(says_nothing) || after.all(says_nothing))
    }

    fn find_counter(&self, kinds: &Kinds) -> Option<Counter> {
        let lines = u64::from(kinds.lines());
        (0..SHARED_NUMBERS).find_map(|slot| {
            let is_common = |has: u64, lines: u64| 100 * has >= SHARED_BY_PERCENT * lines;
            let has = |&line: &u32| self.number_at(kinds, line, slot).is_some();
            let has = (0..kinds.lines()).filter(has).count() as u64;
            if !is_common(has, lines) {
                return None;
            }
            let stream = self.shared(kinds, slot);
            let Tempo { step, regular, total, .. } =
                Tempo::find(Family::Number(0), &stream, self.files)?;
            // Numbers that come again and again count something else. A count may begin anew a few
            // times.
            let mut different: Vec<i64> = stream.iter().map(|beat| beat.value).collect();
            different.order();
            different.dedup();
            let different = different.len() as u64;
            let is_back = |&one: &i64| one.signum() != step.signum();
            let back = steps(&stream, self.files).filter(is_back).count() as u64;
            let runs_on = |different: u64, back: u64, has: u64| {
                is_common(different, has) || 100 * back <= has
            };
            if !runs_on(different, back, has) {
                return None;
            }
            let is_steady = odds(regular, total - regular).reaches(ODDS);
            let is_firm = is_common(has.saturating_sub(1), lines.saturating_sub(1))
                && runs_on(different.saturating_sub(1), back + 1, has.saturating_sub(1))
                && odds(regular.saturating_sub(2), total - regular + 1).reaches(ODDS);
            is_steady.then_some(Counter { slot, step, is_firm })
        })
    }

    /// Calls `heard` for each stream of a grouping that may have a rhythm: the times of the lines of
    /// one kind, or the numbers in one of their slots. The lines of one group stand together.
    fn each_stream(
        &self,
        model: &Model,
        grouping: u32,
        numbers: &mut [u32],
        mut heard: impl FnMut(Kind, Family, &[Beat]),
    ) {
        let Model { kinds, groups } = model;
        if grouping == 0
            && let Some(Counter { slot, .. }) = self.counter
        {
            heard(ANY, Family::Number(slot as u32), &self.shared(kinds, slot));
        }
        let table = &groups.all[grouping as usize];
        // The lines by kind. `numbers` has room for a number for each kind, NONE before and after.
        let mut here: Vec<Kind> = Vec::new();
        for &line in table.every_line() {
            let number = &mut numbers[kinds.of(line) as usize];
            if *number == NONE {
                *number = 0;
                here.push(kinds.of(line));
            }
        }
        here.order();
        (0..).zip(&here).for_each(|(number, &kind)| numbers[kind as usize] = number);
        let (from, lines) = gather(here.len(), &|add| {
            for (group, about) in (0..).zip(&table.groups) {
                for &line in table.lines(about) {
                    add(numbers[kinds.of(line) as usize], (group, line));
                }
            }
        });
        here.iter().for_each(|&kind| numbers[kind as usize] = NONE);

        let (mut heard_lines, mut stream): (Vec<(u32, u32)>, Vec<Beat>) = Default::default();
        for (&kind, ends) in here.iter().zip(from.windows(2)) {
            // A line that is alone in its group has no rhythm with any other.
            let of_kind = lines[ends[0] as usize..ends[1] as usize].chunk_by(|x, y| x.0 == y.0);
            heard_lines.clear();
            of_kind.filter(|x| x.len() > 1).for_each(|group| heard_lines.extend(group));
            if heard_lines.len() <= REGULAR_STEPS as usize {
                continue;
            }
            if let Some(ms) = self.ms {
                stream.clear();
                let beat = |&(group, line)| Beat { group, line, value: ms[line as usize] };
                stream.extend(heard_lines.iter().map(beat));
                heard(kind, Family::Clock, &stream);
            }
            let slots = kinds.slots(heard_lines[0].1).len();
            for slot in 0..if grouping > 0 { slots.min(HEARD_SLOTS) } else { slots } {
                // No kind has a number for itself that runs through all of them.
                if self.counter.is_some_and(|counter| counter.slot == slot) {
                    continue;
                }
                stream.clear();
                let beat = |&(group, line): &(u32, u32)| {
                    Some(Beat { group, line, value: self.number_at(kinds, line, slot)? })
                };
                stream.extend(heard_lines.iter().filter_map(beat));
                heard(kind, Family::Number(slot as u32), &stream);
            }
        }
    }

    /// Every ghost in the file as it is, and for every line what would be said if it were gone.
    pub fn listen(&mut self, model: &Model, guards: &mut Guards) -> Vec<Ghost> {
        let mut ghosts = Vec::new();
        let mut tempos = Vec::new();
        let mut numbers = alloc::vec![NONE; model.kinds.count()];
        for grouping in 0..model.groups.all.len() as u32 {
            self.each_stream(model, grouping, &mut numbers, |kind, family, stream| {
                let Some(tempo) = Tempo::find(family, stream, self.files) else { return };
                let rule = Rule { family, grouping, beside: NONE, expects: kind };
                let known = ghosts.len();
                for at in 1..stream.len() {
                    self.silence(model, rule, tempo, (stream, at), &[], &mut ghosts);
                }
                self.end(rule, tempo, stream, &mut ghosts);
                recognise_stops(&mut ghosts, known, tempo.step, model.kinds.lines());
                let stops = ghosts[known..].iter().filter(|ghost| ghost.is_stop).count();
                tempos.push((rule, Tempo { stops, ..tempo }));
                let first = |ghost: &&Ghost| !ghost.is_stop && ghost.nth == 1;
                let excused = ghosts[known..].iter().filter(first).count() as u32;
                self.guards(model, rule, tempo, stream, excused, guards);
            });
        }
        tempos.order_stably_by_key(|(rule, _)| (rule.expects, *rule));
        self.tempos = tempos;
        ghosts
    }

    /// The ghosts that every rhythm would see if several lines were gone at once.
    pub fn without(&self, model: &Model, gone: Gone) -> Vec<Ghost> {
        let mut holes: Vec<Hole> = Vec::new();
        for &line in gone {
            for kind in [model.kinds.of(line), ANY] {
                let from = self.tempos.partition_point(|(rule, _)| rule.expects < kind);
                let same = self.tempos[from..].iter().take_while(|(rule, _)| rule.expects == kind);
                for &(rule, tempo) in same {
                    self.holes_at(model, rule, tempo, line, gone, &mut holes);
                }
            }
        }
        holes.order_stably_by_key(|hole| hole.rule);
        let mut out = Vec::new();
        for of_rule in holes.chunk_by(|x, y| x.rule == y.rule) {
            // All that one rhythm loses counts before it is asked.
            let sum = |part: fn(&Hole) -> u32| of_rule.iter().map(part).sum::<u32>();
            let Hole { rule, mut tempo, .. } = of_rule[0];
            tempo.total = tempo.total.saturating_sub(sum(|hole| hole.steps));
            tempo.regular = tempo.regular.saturating_sub(sum(|hole| hole.regular));
            let known = out.len();
            for hole in of_rule {
                self.silence(model, rule, tempo, (&hole.stream, hole.at), gone, &mut out);
            }
            drop_stops(&mut out, known, tempo);
        }
        out
    }

    /// The hole that begins with this line, in each group where it belongs to the rhythm.
    fn holes_at(
        &self,
        model: &Model,
        rule: Rule,
        tempo: Tempo,
        line: u32,
        gone: Gone,
        out: &mut Vec<Hole>,
    ) {
        let Model { kinds, groups } = model;
        let table = &groups.all[rule.grouping as usize];
        let beat = |group: u32, line: u32| {
            let is_one = rule.expects == ANY || kinds.of(line) == rule.expects;
            let value = match rule.family {
                Family::Number(slot) => self.number_at(&model.kinds, line, slot as usize)?,
                _ => self.ms?[line as usize],
            };
            is_one.then_some(Beat { group, line, value })
        };
        let hole = |lines: &[u32], at: usize, group: u32| -> Option<Hole> {
            let own = beat(group, line)?;
            let mut before = lines[..at].iter().rev().take(FURTHEST);
            let mut before = before.by_ref().filter_map(|&line| beat(group, line)).peekable();
            // Of several lines that go together, the first one speaks for all.
            if is_gone(gone, before.peek()?.line) {
                return None;
            }
            let mut stream: Vec<Beat> =
                before.filter(|beat| !is_gone(gone, beat.line)).take(NEAR_BY).collect();
            stream.reverse();
            let at_gap = stream.len();
            let is_regular = |x: Beat, y: Beat| {
                u32::from(fits(rule.family, y.value - x.value, tempo.step, tempo.step))
            };
            let (mut steps, mut regular) = (1, is_regular(stream[at_gap - 1], own));
            let mut last = own;
            let after = lines[at + 1..].iter().take(FURTHEST);
            for next in after.filter_map(|&line| beat(group, line)) {
                let stays = !is_gone(gone, next.line);
                if stream.len() == at_gap {
                    steps += 1;
                    regular += is_regular(last, next);
                    last = next;
                }
                if stays {
                    stream.push(next);
                }
                if stream.len() == at_gap + NEAR_BY {
                    break;
                }
            }
            let next = *stream.get(at_gap)?;
            // The gap is a step too.
            let regular = regular.saturating_sub(is_regular(stream[at_gap - 1], next));
            Some(Hole { rule, tempo, stream, at: at_gap, steps: steps - 1, regular })
        };
        if rule.grouping > 0 {
            let places = groups.places(line).iter().filter(|x| x.grouping == rule.grouping);
            out.extend(places.filter_map(|place| {
                let lines = table.lines(&table.groups[place.group as usize]);
                hole(lines, place.at as usize, place.group)
            }));
            return;
        }
        let lines = match rule.expects {
            ANY => table.lines(&table.groups[0]),
            kind => kinds.lines_of(kind),
        };
        out.extend(lines.binary_search(&line).ok().and_then(|at| hole(lines, at, 0)));
    }

    fn ghost(&self, rule: Rule, tempo: Tempo, other: u32, gap: Gap) -> Ghost {
        Ghost {
            rule,
            gap,
            before: None,
            odds: odds(tempo.regular, other),
            share: Fraction(1, 1),
            others: [NONE; NAMES - 1],
            nth: 1,
            numbers: None,
            step: tempo.step,
            is_stop: false,
            held: tempo.regular,
            of: tempo.total,
        }
    }

    /// Two neighbours of a rhythm that lie `k` steps apart miss `k - 1` lines. They are number
    /// `at - 1` and `at` of the stream.
    fn silence(
        &self,
        model: &Model,
        rule: Rule,
        tempo: Tempo,
        (stream, at): (&[Beat], usize),
        gone: Gone,
        out: &mut Vec<Ghost>,
    ) {
        let (before, after, step) = (stream[at - 1], stream[at], tempo.step);
        let distance = after.value - before.value;
        if !before.is_beside(&after, self.files) || fits(rule.family, distance, step, step) {
            return;
        }
        let steps = steps_in(distance, step);
        // This gap is itself one of the other steps. Leave it out.
        let other = (tempo.total - tempo.regular).saturating_sub(1);
        if steps < 2 || !odds(tempo.regular, other).reaches(ODDS) {
            return;
        }
        let gap = Gap {
            grouping: rule.grouping,
            group: before.group,
            left: Some(before.line),
            right: Some(after.line),
            lo: before.line + 1,
            hi: after.line + 1,
        };
        let ghost = self.ghost(rule, tempo, other, gap);
        let is_whole = fits(rule.family, distance, steps * step, step);
        if rule.family == Family::Clock {
            if is_whole && steps <= LONGEST_SILENCE {
                for nth in 1..steps {
                    let place = self.place_due(gap, before.value + nth * step, step, gone);
                    let (lo, hi) = place.unwrap_or((gap.lo, gap.hi));
                    out.push(Ghost { gap: Gap { lo, hi, ..gap }, nth: nth as u32, ..ghost });
                }
            } else if steps >= STOPPED {
                // After so long, or out of step, the program has probably stopped.
                out.push(Ghost { is_stop: true, ..ghost });
            }
            return;
        }
        let Family::Number(slot) = rule.family else { return };
        if !is_whole {
            return;
        }
        let is_there = |due: i64| self.stands_near(model, slot, (stream, [at, at]), due, gone);
        if steps > LONGEST_SILENCE {
            // One report. The file cannot have lost more lines than it has, or hardly.
            let found = self.due_inside(model, slot, (stream, at), [step, steps], gone);
            let lines = u32::try_from(steps - 1).unwrap_or(u32::MAX).saturating_sub(found);
            if lines > 0 {
                let (first, last) = (before.value + step, after.value - step);
                let numbers = Some(Numbers { slot, first, last, lines });
                let is_stop = lines > model.kinds.lines();
                out.push(Ghost { numbers, is_stop, ..ghost });
            }
            return;
        }
        let absent = (1..steps).map(|k| before.value + k * step).filter(|&due| !is_there(due));
        for (nth, due) in (1..).zip(absent) {
            let numbers = Some(Numbers { slot, first: due, last: due, lines: 1 });
            out.push(Ghost { nth, numbers, ..ghost });
        }
    }

    /// A clock that is not heard any more long before the file ends has probably stopped. Only in
    /// the whole file: a job may end.
    fn end(&self, rule: Rule, tempo: Tempo, stream: &[Beat], out: &mut Vec<Ghost>) {
        // Of several logs, only the one that is checked.
        let last = stream.iter().rev().find(|beat| self.files.of(beat.line) == 0);
        let (Some(ms), Some(last)) = (self.ms, last) else { return };
        if rule.family != Family::Clock || rule.grouping != 0 {
            return;
        }
        let end = self.files.around(last.line).1;
        let silent = ms[end as usize - 1] - last.value;
        let other = tempo.total - tempo.regular;
        if steps_in(silent, tempo.step) > LONGEST_SILENCE
            && odds(tempo.regular, other).reaches(ODDS)
        {
            let gap = Gap {
                grouping: 0,
                group: 0,
                left: Some(last.line),
                right: None,
                lo: last.line + 1,
                hi: end + 1,
            };
            out.push(Ghost { is_stop: true, ..self.ghost(rule, tempo, other, gap) });
        }
    }

    /// Where a line that was due at some moment belongs: half a step either side of it. `None` if the
    /// place is hard to find.
    fn place_due(&self, gap: Gap, due: i64, step: i64, gone: Gone) -> Option<(u32, u32)> {
        let (Some(ms), Some(left), Some(right)) = (self.ms, gap.left, gap.right) else {
            return None;
        };
        if !self.is_sorted && right - left > SEARCHED + gone.len() as u32 {
            return None;
        }
        let (early, late) = (due - step / 2, due + step / 2);
        let at = |line: u32| ms[line as usize];
        let (mut lo, mut hi) = (right, left);
        if self.is_sorted {
            // Close to the answer already, so the steps below are few.
            let inside = &ms[left as usize..=right as usize];
            lo = left + inside.partition_point(|&time| time <= early) as u32;
            hi = left + inside.partition_point(|&time| time < late) as u32;
            (lo, hi) = (lo.clamp(left + 1, right), hi.clamp(left + 1, right) - 1);
        }
        // From here to the nearest line that is early enough, and late enough.
        let is_other = |line: &u32| !is_gone(gone, *line);
        let lo = (left..lo).rev().filter(is_other).find(|&line| at(line) <= early);
        let hi = (hi + 1..=right).filter(is_other).find(|&line| at(line) >= late);
        let (lo, hi) = (lo.unwrap_or(left), hi.unwrap_or(right));
        // Where times run backwards, the late line may come first. Then nobody can tell.
        (lo < hi).then_some((lo + 1, hi + 1))
    }

    fn index(&self, kinds: &Kinds) -> &Index {
        self.index.get_or_init(|| {
            let is_number = |value: &Value| self.numbers[*value as usize] != NO_NUMBER;
            let values = kinds.values.len();
            let mut numbers: Vec<Value> = (0..values as Value).filter(is_number).collect();
            numbers.order_by_key(|&value| (self.number_of(kinds, value), value));
            let (from, lines) = gather(values, &|add| {
                for line in 0..kinds.lines() {
                    let slots = kinds.slots(line).iter().copied();
                    slots.filter(is_number).for_each(|value| add(value, line));
                }
            });
            Index { values: numbers, from, lines }
        })
    }

    /// Does a number that is due stand somewhere else after all? Lines written at the same moment
    /// may swap places, so look at the next few of the same rhythm on either side. And other kinds
    /// may share the numbers, so look at all lines in the gap. It lies between number
    /// `ends[0] - 1` and `ends[1]` of the stream.
    fn stands_near(
        &self,
        model: &Model,
        slot: u32,
        (stream, ends): (&[Beat], [usize; 2]),
        due: i64,
        gone: Gone,
    ) -> bool {
        let (left, right) = (stream[ends[0] - 1], stream[ends[1]]);
        let near = |beat: &&Beat| beat.group == left.group;
        let earlier = stream[..ends[0]].iter().rev().take(NEAR_BY).take_while(near);
        let later = stream[ends[1]..].iter().take(NEAR_BY).take_while(near);
        if earlier.chain(later).any(|beat| beat.value == due) {
            return true;
        }
        let Model { kinds, .. } = model;
        // Of a whole group that is tried, very many lines may have the number. They have a limit of
        // their own, because after a real loss they are not there. In which order the lines are looked
        // at makes no difference.
        let (mut looked_at, mut passed_over) = (0, 0);
        let mut settles = |line: u32| match is_gone(gone, line) {
            true => {
                passed_over += 1;
                passed_over > PASSED_OVER
            }
            false => {
                looked_at += 1;
                looked_at > LOOKED_AT || self.is_loose(model, slot, left.line, line, due)
            }
        };
        let is_due = |value: Value| self.number_of(kinds, value) == Some(due);
        // The first of its values that is this number. So no line counts twice.
        let shows = |line: u32| kinds.slots(line).iter().copied().find(|&value| is_due(value));
        let mut inside = left.line + 1..right.line;
        if kinds.slots_between(inside.start, inside.end) <= LOOKED_THROUGH {
            return inside.any(|line| shows(line).is_some() && settles(line));
        }
        let index = self.index(kinds);
        let first = index.values.partition_point(|&x| self.number_of(kinds, x) < Some(due));
        let same = || index.values[first..].iter().copied().take_while(|&value| is_due(value));
        let is_only = same().nth(1).is_none();
        same().any(|value| {
            let [from, to] = [0, 1].map(|next| index.from[value as usize + next] as usize);
            let lines = &index.lines[from..to];
            let lines = &lines[lines.partition_point(|&line| line <= left.line)..];
            let mut latest = None;
            lines.iter().take_while(|&&line| line < right.line).any(|&line| {
                latest.replace(line) != Some(line)
                    && (is_only || shows(line) == Some(value))
                    && settles(line)
            })
        })
    }

    /// Where the number is a key, the other lines of its group only show that the group was there.
    /// They say nothing about the line that is looked for. Does `line` have the number otherwise?
    fn is_loose(&self, model: &Model, slot: u32, witness: u32, line: u32, number: i64) -> bool {
        let Model { kinds, groups } = model;
        let key_of =
            |place: &Place| groups.all[place.grouping as usize].groups[place.group as usize].key;
        let key = kinds.slots(witness)[slot as usize];
        let tied = groups.places(witness).iter().find(|place| key_of(place) == key);
        let tied = tied.map(|place| place.grouping);
        let is_key = |value: u32| {
            let mut places = groups.places(line).iter();
            places.any(|place| Some(place.grouping) == tied && key_of(&place) == value)
        };
        let mut values = kinds.slots(line).iter();
        values.any(|&value| self.number_of(kinds, value) == Some(number) && !is_key(value))
    }

    /// How many of the numbers due in a long gap stand near it.
    fn due_inside(
        &self,
        model: &Model,
        slot: u32,
        (stream, at): (&[Beat], usize),
        [step, steps]: [i64; 2],
        gone: Gone,
    ) -> u32 {
        let (left, right) = (stream[at - 1], stream[at]);
        let is_due = |number: i64| {
            let distance = number - left.value;
            distance % step == 0 && (1..steps).contains(&(distance / step))
        };
        let near = |beat: &&Beat| beat.group == left.group;
        let earlier = stream[..at].iter().rev().take(NEAR_BY).take_while(near);
        let later = stream[at..].iter().take(NEAR_BY).take_while(near);
        let mut found: Vec<i64> = earlier.chain(later).map(|beat| beat.value).collect();
        let last = right.line.min(left.line.saturating_add(SEARCHED));
        for line in (left.line + 1..last).filter(|&line| !is_gone(gone, line)) {
            for &value in model.kinds.slots(line) {
                if let Some(number) = self.number_of(&model.kinds, value)
                    && is_due(number)
                    && self.is_loose(model, slot, left.line, line, number)
                {
                    found.push(number);
                }
            }
        }
        found.retain(|&number| is_due(number));
        found.order();
        found.dedup();
        found.len() as u32
    }

    /// The lines that the rule would miss: each stands one step from the line before it and from the
    /// line after it.
    fn guards(
        &self,
        model: &Model,
        rule: Rule,
        tempo: Tempo,
        stream: &[Beat],
        excused: u32,
        out: &mut Guards,
    ) {
        let Tempo { step, regular, total, range, least, more_gaps, .. } = tempo;
        let family = rule.family;
        // The loss turns two regular steps into one gap. That one is left out, and so are the others
        // that the rule complains about.
        let other = (total - regular).saturating_sub(excused);
        let enough = |regular: u32, lost: u32, other: u32| {
            odds(regular.saturating_sub(2 * lost), other).reaches(ODDS)
        };
        if !enough(regular, 1, other) {
            return;
        }
        let more = total - least;
        let mut is_sure = enough(least, 1, more) && enough(least, 2, more.saturating_sub(excused));
        if let Family::Number(_) = family {
            is_sure &= self.counter.is_none_or(|counter| counter.is_firm);
        }
        let lost = Tempo { regular: regular.saturating_sub(2), ..tempo };
        for at in 2..stream.len() {
            let [before, beat, after] = [stream[at - 2], stream[at - 1], stream[at]];
            let twice = after.value - before.value;
            let steps = [beat.value - before.value, after.value - beat.value];
            if !before.is_beside(&after, self.files)
                || !fits(family, beat.value - before.value, step, step)
                || !fits(family, after.value - beat.value, step, step)
                || !fits(family, twice, 2 * step, step)
            {
                continue;
            }
            // With a fast clock, two steps may be long enough for three.
            let is_two = |step: i64| steps_in(twice, step) == 2;
            let line = beat.line;
            let mut gap = Gap {
                grouping: rule.grouping,
                group: beat.group,
                left: Some(before.line),
                right: Some(after.line),
                lo: before.line + 1,
                hi: after.line + 1,
            };
            let mut numbers = None;
            if let Family::Number(slot) = family {
                if self.stands_near(model, slot, (stream, [at - 1, at]), beat.value, &[line]) {
                    continue;
                }
                numbers = Some(Numbers { slot, first: beat.value, last: beat.value, lines: 1 });
            } else {
                let place = self.place_due(gap, before.value + step, step, &[line]);
                // After the loss the times may be in order, and then the place is found.
                let Some(place) = place else { continue };
                (gap.lo, gap.hi) = place;
            }
            let still = |step: i64| {
                is_two(step)
                    && fits(family, twice, 2 * step, step)
                    && steps.iter().all(|&one| fits(family, one, step, step))
            };
            if !is_two(step) {
                (gap.lo, gap.hi) = (before.line + 1, after.line + 1);
            }
            let holds = is_two(step) && gap.lo < line + 1 && line + 1 < gap.hi;
            out.push(&Guard {
                line,
                // The odds that the report would really have, without any excuse. But how often the
                // habit held is told of the file as it stands, as for every other rule.
                ghost: Ghost {
                    numbers,
                    held: regular,
                    of: total,
                    ..self.ghost(rule, lost, total - regular, gap)
                },
                holds,
                inside: holds,
                firm: is_sure && still(range.0) && still(range.1),
                gaps: 1 + more_gaps,
                kin: 2,
            });
        }
    }

    /// Where a number runs through all lines: its slot, and what is absent among the lines from `lo`
    /// to `hi`, counted from 1. `None` if they cannot tell.
    pub fn counted_between(
        &self,
        model: &Model,
        lo: u32,
        hi: u32,
        gone: Gone,
    ) -> Option<(usize, Counted)> {
        let Counter { slot, step, .. } = self.counter?;
        if hi - lo > WIDEST_COUNTED {
            return Some((slot, Counted::Several));
        }
        let last = model.kinds.lines();
        let numbers = |from: u32, to: u32| {
            let lines =
                (from..=to.min(last)).filter(move |&line| line > 0 && !is_gone(gone, line - 1));
            lines.filter_map(move |line| self.number_at(&model.kinds, line - 1, slot))
        };
        let mut before = None;
        let mut absent = Vec::new();
        let mut is_known = false;
        for number in numbers(lo, hi) {
            if let Some(before) = before.replace(number) {
                is_known = true;
                let steps =
                    if (number - before) % step == 0 { (number - before) / step } else { 0 };
                if steps > LONGEST_SILENCE {
                    return Some((slot, Counted::Several));
                }
                absent.extend((1..steps).map(|k| before + k * step));
            }
        }
        if !is_known {
            return None;
        }
        let near = NEAR_BY as u32;
        absent
            .retain(|&due| numbers(lo.saturating_sub(near), hi + near).all(|number| number != due));
        absent.dedup();
        Some((
            slot,
            match absent[..] {
                [] => Counted::Nothing,
                [one] => Counted::One(one),
                _ => Counted::Several,
            },
        ))
    }
}
