//! From missing lines to reports: their words, their times, and the sentence that says why.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

use crate::audit::{Clue, Promise};
use crate::groups::{ANY, Grouping, NONE};
use crate::hash::{Map, Seed};
use crate::kinds::{Kind, Part};
use crate::learn::{code_of, is_stopped_clock};
use crate::rebuild::Sources;
use crate::rules::rhythm::{self, Counted, Rhythms};
use crate::rules::{Family, Gap, Ghost, Label, Model, Numbers, Shelf};
use crate::settings::CLOCK_SLACK;
use crate::sort::Sort;
use crate::time::{Moment, Stamp, Times};

/// Why nor would miss a line that is there, or thinks that one is not.
#[derive(Clone, Copy)]
pub struct Reason {
    pub family: Family,
    /// The place in `Learned::groupings`.
    pub grouping: u32,
    /// The kinds that it stands after and before, in `Learned::kinds`, or a number larger than any.
    pub after: Kind,
    pub before: Kind,
    pub held: u32,
    pub of: u32,
    /// The usual step of a rhythm.
    pub step: i64,
    /// The line before the left one, the left and the right one, counted from 1. 0 for one that the
    /// rule does not rest on.
    lines: [u32; 3],
    /// Another line is missing beside this one, and the rule looks at both sides.
    is_beside_another: bool,
    /// What it stands beside is missing too. The line named here is another one like that.
    is_example: bool,
    /// The number is one that runs through all lines, whatever their kind.
    is_on_every_line: bool,
}

/// The same in few bytes, for a line that is there: every line of the file may have two.
pub struct Brief {
    /// Where the rest stands in `Learned::habits`.
    pub habit: u32,
    /// The line before the left one, the left and the right one, counted from 1. 0 for none.
    lines: [u32; 3],
}

impl Brief {
    pub fn new(habit: u32, ghost: &Ghost) -> Brief {
        let lines = [ghost.before, ghost.gap.left, ghost.gap.right];
        Brief { habit, lines: lines.map(|line| line.map_or(0, |line| line + 1)) }
    }
}

pub struct Vanish {
    pub code: String,
    pub text: String,
    pub lines: u32,
    /// How many lines of this kind there are.
    pub of: u32,
}

/// All missing lines of one kind.
pub struct Report {
    pub label: Label,
    pub code: String,
    /// What all lines of this kind have in common.
    pub title: String,
    /// How many lines it stands for. Those that lie in a long gap of running numbers are counted
    /// with the gap.
    pub count: u64,
    /// For a clock that stopped: how long it was not heard, in milliseconds. It counts for no line.
    pub silent: Option<i64>,
    /// What `--why` says about the first of them, in rows of two columns.
    pub evidence: Vec<(&'static str, String)>,
    pub absent: Vec<Absent>,
}

/// One missing line. All line numbers count from 1.
pub struct Absent {
    pub name: Name,
    /// Other lines that may be missing instead.
    pub or: Vec<Name>,
    /// It belongs after the first and before the second.
    pub place: (u32, u32),
    /// The earliest and the latest moment. For a line that was due on a clock, both are that moment.
    pub time: Option<(Moment, Moment)>,
    pub likely: u32,
    /// For a long gap in running numbers: the first and the last that are absent.
    pub numbers: Option<(i64, i64)>,
    /// How many lines stand for it in the count of its report.
    pub lines: u64,
    pub reason: Reason,
    /// One sentence, and sometimes a second one.
    pub why: String,
    pub remark: Option<String>,
    /// The gap between two lines of one group that it is missing from.
    pub gap: Gap,
}

impl Absent {
    /// The lines to be shown before the missing one, and the one behind it: those that the reason
    /// rests on, unless it only names an example.
    pub fn around(&self) -> ([u32; 2], u32) {
        if self.reason.is_example {
            let number = |line: Option<u32>| line.map_or(0, |line| line + 1);
            return ([0, number(self.gap.left)], number(self.gap.right));
        }
        let [before, left, right] = self.reason.lines;
        ([before, left], right)
    }
}

#[derive(Default)]
pub struct Name {
    pub pieces: Vec<Piece>,
    /// Where its time would stand.
    pub time: Option<TimePlace>,
    /// The piece with the running number that it is missed for, and in a long gap the last number
    /// that is absent.
    pub number: Option<(usize, Vec<u8>)>,
}

/// So many bytes into one of the pieces, and what the file writes directly around the time.
pub struct TimePlace {
    pub piece: usize,
    pub at: usize,
    pub around: [String; 2],
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Piece {
    Fixed(Vec<u8>),
    Value(Vec<u8>),
    Unknown,
}

impl Name {
    pub fn text(&self) -> String {
        let piece = |piece: &Piece| match piece {
            Piece::Fixed(text) | Piece::Value(text) => string(text),
            Piece::Unknown => "{?}".to_string(),
        };
        self.pieces.iter().map(piece).collect()
    }
}

impl Reason {
    pub fn new(ghost: &Ghost, model: &Model) -> Reason {
        let Ghost { gap, rule, .. } = ghost;
        let about = Brief::new(0, ghost);
        let mut reason = Reason::anywhere(ghost).at(&about, |line| model.kinds.of(line));
        reason.is_beside_another = ghost.nth > 1 && rule.family.is_between();
        let side = match rule.family {
            Family::After => reason.after,
            Family::Before => reason.before,
            _ => rule.beside,
        };
        if ghost.nth > 1 && rule.family.is_one_sided() && rule.beside < ANY && side != rule.beside {
            reason.is_example = true;
            let same = model.kinds.lines_of(rule.beside);
            let near = same.partition_point(|&line| line < gap.lo).saturating_sub(1);
            let line = same[near] + 1;
            reason.lines = if rule.family == Family::After { [0, line, 0] } else { [0, 0, line] };
        }
        reason
    }

    /// What it says wherever its rule speaks.
    pub fn anywhere(ghost: &Ghost) -> Reason {
        Reason {
            family: ghost.rule.family,
            grouping: ghost.rule.grouping,
            after: NONE,
            before: NONE,
            held: ghost.held,
            of: ghost.of,
            step: ghost.step,
            lines: [0; 3],
            is_beside_another: false,
            is_example: false,
            is_on_every_line: ghost.kind() == ANY,
        }
    }

    /// The same about one gap. `kind` knows the kind of each line.
    pub fn at(self, brief: &Brief, kind: impl Fn(u32) -> Kind) -> Reason {
        let [_, left, right] = brief.lines;
        let kind = |line: u32| line.checked_sub(1).map_or(NONE, &kind);
        // A rule that looks at one side rests on that side.
        let lines = match self.family {
            Family::After if left > 0 => [0, left, 0],
            Family::Before if right > 0 => [0, 0, right],
            _ => brief.lines,
        };
        Reason { after: kind(left), before: kind(right), lines, ..self }
    }

    /// The lines it rests on, counted from 1.
    pub fn because(&self) -> impl Iterator<Item = u32> {
        self.lines.into_iter().filter(|&line| line > 0)
    }

    /// The name of its rule in the JSON.
    pub fn rule(&self) -> &'static str {
        match self.family {
            Family::Between | Family::BetweenAfterTwo => "between",
            Family::After => "after",
            Family::Before => "before",
            Family::Clock => "clock",
            Family::Number(_) => "number",
        }
    }
}

/// How far from a line of one kind the lines of another kind stood that came directly after it, or
/// before it, in one grouping.
#[derive(Clone, Copy)]
struct Distance {
    /// The longest, in milliseconds. `None` if the file has no times.
    longest: Option<i64>,
    /// The middle one, in lines.
    usual: u32,
}

/// The grouping, what it stands beside, on which side, and the names that the report gives it.
type Pair = (u32, Kind, bool, Kind, [Kind; 2], bool);

pub struct Writer<'w, 'a> {
    pub model: &'w Model<'a>,
    pub rhythms: &'w Rhythms<'w>,
    pub lines: &'w [&'a [u8]],
    pub times: Option<&'w Times>,
    /// The smallest step that the times show, or 0 if they have fractions of a second.
    pub unit: i64,
    /// The lines that have a time of their own.
    pub stamped: &'w [u32],
    pub codes: &'w [String],
    /// How the screen calls what each grouping shares.
    pub groupings: &'w [Option<String>],
}

/// Everything that was said about one missing line: the one to report, the one that knows most about
/// its words, and all of them.
pub type Said<'g> = (Ghost, Ghost, &'g [Ghost]);

/// A line, and so many milliseconds after it.
type After = (u32, i64);

impl Writer<'_, '_> {
    /// One report for each kind, in the order of the best ghost of each. A clock that stopped is a
    /// report of its own.
    pub fn reports(
        &self,
        label: Label,
        ghosts: &[Said],
        sources: &mut Sources,
        seed: Seed,
        out: &mut Vec<Report>,
    ) {
        let mut known: Map<Kind, usize> = seed.map();
        let mut distances: Map<Pair, Option<Distance>> = seed.map();
        // Which lines lie in a long gap of their own numbers, and how many more it has room for?
        let long = ghosts.iter().map(|x| &x.0).filter(|ghost| numbers_of(ghost).is_some());
        let mut room: Vec<u32> = Vec::new();
        let long: Vec<(Ghost, u32)> = long
            .map(|ghost| {
                room.push(ghost.numbers.map_or(0, |numbers| numbers.lines));
                (*ghost, room.len() as u32 - 1)
            })
            .collect();
        let long = Shelf::new(long.into_iter());
        for (ghost, known_best, all) in ghosts {
            let count = match (numbers_of(ghost), ghost.numbers) {
                _ if is_stopped_clock(ghost) => 0,
                (Some(_), Some(numbers)) => u64::from(numbers.lines),
                _ => {
                    let mut around = long.overlapping(ghost.gap.lo, ghost.gap.hi);
                    let gap = around.find(|(gap, at)| {
                        [ANY, ghost.kind()].contains(&gap.kind()) && room[*at as usize] > 0
                    });
                    gap.inspect(|(_, at)| room[*at as usize] -= 1).map_or(1, |_| 0)
                }
            };
            let quoted = self.quoted(ghost, all, &mut distances);
            let clue = Clue::new(known_best, self.model, self.rhythms, &[]);
            let absent = self.absent(ghost, quoted, &clue, count, sources, &mut distances);
            let silent = is_stopped_clock(ghost).then(|| self.silence(ghost));
            let mut new = |out: &mut Vec<Report>| {
                let distance = self.distance(quoted, &mut distances);
                out.push(Report {
                    label,
                    code: code_of(self.codes, ghost.kind()).into(),
                    title: match ghost.kind() {
                        ANY => absent.name.text(),
                        kind => self.common_name(kind).text(),
                    },
                    count: 0,
                    silent,
                    evidence: self.evidence(&absent, distance),
                    absent: Vec::new(),
                });
                out.len() - 1
            };
            let at = match silent {
                Some(_) => new(out),
                None => *known.entry(ghost.kind()).or_insert_with(|| new(out)),
            };
            out[at].count += count;
            out[at].absent.push(absent);
        }
    }

    /// Of several rules that point at the same line, the one with the narrowest time is quoted.
    fn quoted<'g>(
        &self,
        ghost: &'g Ghost,
        all: &'g [Ghost],
        distances: &mut Map<Pair, Option<Distance>>,
    ) -> &'g Ghost {
        if ghost.kind() == ANY || ghost.is_stop || ghost.is_long() {
            return ghost;
        }
        let same = all.iter().filter(|other| {
            other.kind() == ghost.kind()
                && other.others == ghost.others
                && other.is_clear() == ghost.is_clear()
                && !other.is_long()
                && !other.is_stop
        });
        let mut width = |ghost: &Ghost| {
            let lines = u64::from(ghost.gap.hi - ghost.gap.lo);
            let Some(times) = self.times else { return (0, lines) };
            let slack = if ghost.rule.family == Family::Clock {
                2 * CLOCK_SLACK.max(ghost.step / 10)
            } else {
                0
            };
            let ms = |(line, later): After| times.ms[line as usize].saturating_add(later);
            let span = self.span(ghost, distances);
            (span.map_or(i64::MAX, |[from, to]| ms(to).saturating_sub(ms(from)) + slack), lines)
        };
        let own = width(ghost);
        let best = same.map(|other| (width(other), other)).min_by_key(|(width, _)| *width);
        best.filter(|(width, _)| *width < own).map_or(ghost, |(_, other)| other)
    }

    /// How far such lines stand from the line that the ghost rests on.
    fn distance(
        &self,
        ghost: &Ghost,
        distances: &mut Map<Pair, Option<Distance>>,
    ) -> Option<Distance> {
        let Ghost { gap, rule, .. } = ghost;
        let has_side = match rule.family {
            Family::After => gap.left.is_some(),
            Family::Before => gap.right.is_some(),
            _ => !rule.family.is_rhythm(),
        };
        if !has_side || ghost.nth > 1 {
            return None;
        }
        let kinds = &self.model.kinds;
        let is_after = gap.left.is_some() && rule.family != Family::Before || gap.right.is_none();
        let beside = kinds.of(if is_after { gap.left? } else { gap.right? });
        let pair = (gap.grouping, beside, is_after, ghost.kind(), ghost.others, ghost.is_clear());
        if let Some(known) = distances.get(&pair) {
            return *known;
        }
        let sisters = if ghost.is_clear() { &[] } else { kinds.sisters(ghost.kind()) };
        let names = core::iter::once(ghost.kind()).chain(sisters.iter().copied());
        let mut names: Vec<Kind> = names.chain(ghost.others()).collect();
        names.order();
        names.dedup();
        let table = &self.model.groups.all[gap.grouping as usize];
        let mut steps: Vec<u32> = Vec::new();
        let (mut longest, mut is_backwards) = (self.unit, false);
        for &line in names.iter().flat_map(|&kind| kinds.lines_of(kind)) {
            let mut look = |group: u32, at: usize| {
                let lines = table.lines(&table.groups[group as usize]);
                let other = if is_after { at.checked_sub(1) } else { Some(at + 1) };
                let other = other.and_then(|at| lines.get(at)).copied();
                let files = &self.model.groups.files;
                let is_beside =
                    |&other: &u32| kinds.of(other) == beside && files.are_together(line, other);
                let Some(other) = other.filter(is_beside) else { return };
                steps.push(line.abs_diff(other));
                if let Some(times) = self.times {
                    let ms = times.ms[line as usize] - times.ms[other as usize];
                    let ms = if is_after { ms } else { -ms };
                    is_backwards |= ms < 0;
                    longest = longest.max(ms);
                }
            };
            if gap.grouping == 0 {
                look(0, line as usize);
            }
            let places = self.model.groups.places(line).iter();
            places
                .filter(|x| x.grouping == gap.grouping)
                .for_each(|x| look(x.group, x.at as usize));
        }
        let middle = steps.len() / 2;
        steps.order_part_by(middle..middle + 1, Ord::cmp);
        let found = (!steps.is_empty()).then(|| Distance {
            // Two clocks that disagree say nothing about a delay.
            longest: self.times.filter(|_| !is_backwards).map(|_| longest),
            usual: steps[middle],
        });
        distances.insert(pair, found);
        found
    }

    /// When the line was written: at the earliest, and at the latest. From the line before its place
    /// to the one after it, but no further than the longest delay that was ever seen.
    fn span(
        &self,
        ghost: &Ghost,
        distances: &mut Map<Pair, Option<Distance>>,
    ) -> Option<[After; 2]> {
        let times = self.times?;
        let Gap { lo, hi, left, right, .. } = ghost.gap;
        let ms = |(line, later): After| times.ms[line as usize].saturating_add(later);
        if let (Family::Clock, false, Some(left), Some(right)) =
            (ghost.rule.family, ghost.is_stop, left, right)
        {
            let distance = ms((right, 0)) - ms((left, 0));
            let steps = rhythm::steps_in(distance, ghost.step).max(1);
            let due = (left, i64::from(ghost.nth) * distance / steps);
            return Some([due, due]);
        }
        let mut from = lo.checked_sub(1).map(|line| (line, 0));
        let mut to = Some((hi - 1, 0)).filter(|x| (x.0 as usize) < self.lines.len());
        if ghost.is_stop && right.is_none() {
            // Not heard until the file ends.
            to = self.end_of(ghost).checked_sub(1).map(|last| (last, 0));
        }
        let longest = self.distance(ghost, distances).and_then(|distance| distance.longest);
        if let Some(longest) = longest {
            if let Some(left) = left.filter(|_| ghost.rule.family != Family::Before) {
                let last = (left, longest);
                to = to.filter(|&to| ms(to) <= ms(last)).or(Some(last));
            } else if let Some(right) = right {
                let first = (right, -longest);
                from = from.filter(|&from| ms(from) >= ms(first)).or(Some(first));
            }
        }
        // Times may run backwards.
        let (from, to) = (from?, to?);
        Some(if ms(from) > ms(to) { [to, from] } else { [from, to] })
    }

    fn moment(&self, (line, later): After) -> Option<Moment> {
        let times = self.times?;
        // A line without a time has the time of the line above it.
        let stamped = self.stamped.partition_point(|&other| other <= line);
        let at = self.stamped[stamped.checked_sub(1)?] as usize;
        Some(times.moment(self.lines[at], times.stamps[at]?, later))
    }

    /// The line after which the missing one most likely stood, judging by the usual distance.
    fn likely(
        &self,
        ghost: &Ghost,
        span: Option<[After; 2]>,
        distances: &mut Map<Pair, Option<Distance>>,
    ) -> u32 {
        let Gap { lo, hi, left, right, .. } = ghost.gap;
        let likely = match (self.distance(ghost, distances), ghost.rule.family, left, right) {
            (None, Family::Clock, ..) if !ghost.is_stop && self.times.is_some() => {
                let times = self.times.map_or(&[][..], |times| &times.ms);
                let due = span.map_or(0, |[due, _]| times[due.0 as usize] + due.1);
                let inside = &times[lo as usize..(hi as usize - 1).max(lo as usize)];
                lo + inside.partition_point(|&ms| ms <= due) as u32
            }
            (Some(x), family, Some(left), _) if family != Family::Before => left + x.usual,
            (Some(x), _, _, Some(right)) => (right + 1).saturating_sub(x.usual),
            (_, _, Some(left), _) => left + 1,
            _ => hi - 1,
        };
        likely.clamp(lo, hi - 1)
    }

    /// What else there is to say: whether the program stood still, or the line was never written.
    fn remark(&self, ghost: &Ghost) -> Option<String> {
        let Gap { lo, hi, left, right, .. } = ghost.gap;
        if is_stopped_clock(ghost) {
            let last = right.unwrap_or(self.end_of(ghost));
            let others = last - left.map_or(0, |left| left + 1);
            return Some(match others {
                0 if right.is_some() => {
                    "Nothing else was written meanwhile, so the program may have been stopped."
                        .into()
                }
                1 => "1 other line was written meanwhile.".into(),
                _ => format!("{} other lines were written meanwhile.", thousands(others.into())),
            });
        }
        match self.rhythms.counted_between(self.model, lo, hi, &[]) {
            Some((_, Counted::Nothing)) if !ghost.rule.family.is_rhythm() => {
                Some("The line numbers have no gap here, so it was probably never written.".into())
            }
            _ => None,
        }
    }

    /// Does the log that is asked about have a line of this kind?
    fn is_here(&self, kind: Kind) -> bool {
        let first = self.model.kinds.lines_of(kind)[0];
        self.model.groups.files.of(first) == 0
    }

    /// A kind that one good run alone has may hold a word of that run, such as the name of its host. But
    /// what all of several good runs say is the word of the program.
    fn is_common(&self, kind: Kind) -> bool {
        let (files, lines) = (&self.model.groups.files, self.model.kinds.lines_of(kind));
        let stands_in = |file: u32| {
            let at = lines.partition_point(|&line| files.of(line) < file);
            lines.get(at).is_some_and(|&line| files.of(line) == file)
        };
        stands_in(0) || files.count() > 2 && (1..files.count()).all(stands_in)
    }

    /// How many lines stand before the end of the log in which the gap is.
    fn end_of(&self, ghost: &Ghost) -> u32 {
        let beside = ghost.gap.left.or(ghost.gap.right);
        let end = |line| self.model.groups.files.around(line).1;
        beside.map_or(self.lines.len() as u32, end)
    }

    /// How long a clock that stopped was not heard.
    fn silence(&self, ghost: &Ghost) -> i64 {
        let Some(times) = self.times else { return 0 };
        let last = self.end_of(ghost) as usize - 1;
        let at = |line: Option<u32>| times.ms[line.map_or(last, |line| line as usize)];
        at(ghost.gap.right) - at(ghost.gap.left)
    }

    /// `quoted` says why, and `clue` is what is known about its words.
    fn absent(
        &self,
        ghost: &Ghost,
        quoted: &Ghost,
        clue: &Clue,
        lines: u64,
        sources: &mut Sources,
        distances: &mut Map<Pair, Option<Distance>>,
    ) -> Absent {
        let mut name = |kind: Kind, vague: bool| {
            let Clue { gap, in_silence, counted } = clue;
            let words = sources.fill(self.model, kind, gap, *in_silence, *counted, None);
            self.name(kind, vague, &words)
        };
        let mut own = match (ghost.kind(), ghost.numbers) {
            (ANY, Some(numbers)) => self.numbered(ghost, numbers),
            (kind, _) => name(kind, !ghost.is_clear() || !self.is_common(kind)),
        };
        if let (Family::Number(slot), Some(numbers)) = (ghost.rule.family, ghost.numbers) {
            own.number = self.number(ghost, slot as usize, numbers, &own);
        }
        let others = ghost.others().map(|kind| name(kind, false)).collect();
        let span = self.span(quoted, distances);
        let time = span.and_then(|[from, to]| Some((self.moment(from)?, self.moment(to)?)));
        let reason = Reason::new(quoted, self.model);
        let longest = self.distance(quoted, distances).and_then(|distance| distance.longest);
        Absent {
            name: own,
            or: others,
            place: (ghost.gap.lo, ghost.gap.hi),
            numbers: numbers_of(ghost),
            time,
            likely: self.likely(ghost, self.span(ghost, distances), distances),
            lines,
            reason,
            why: why(&reason, self.groupings, longest),
            remark: self.remark(ghost),
            gap: quoted.gap,
        }
    }

    /// Which piece of the name is the running number, and the last one that is absent.
    fn number(
        &self,
        ghost: &Ghost,
        slot: usize,
        numbers: Numbers,
        name: &Name,
    ) -> Option<(usize, Vec<u8>)> {
        let kinds = &self.model.kinds;
        let like = kinds.values[*kinds.slots(ghost.gap.left?).get(slot)? as usize];
        let piece = if ghost.kind() == ANY {
            name.pieces.iter().position(|piece| matches!(piece, Piece::Value(_)))?
        } else {
            // Each slot is a piece of its own, and so is a word that is left open.
            let open = !ghost.is_clear();
            let is_fixed = |part: &Part| match part {
                Part::Fixed(_) => true,
                Part::Differs(_) => !open,
                Part::Slot(_) => false,
            };
            let parts: Vec<Part> = kinds.parts(ghost.kind()).collect();
            let at = parts.iter().position(|part| *part == Part::Slot(slot))?;
            parts[..at].chunk_by(|x, y| is_fixed(x) && is_fixed(y)).count()
        };
        Some((piece, written(numbers.last, like)))
    }

    /// A line of which only the number is known: `#1234 {?}`. The marks around the number are those
    /// of the line before it.
    fn numbered(&self, ghost: &Ghost, numbers: Numbers) -> Name {
        let kinds = &self.model.kinds;
        let witness = ghost.gap.left.unwrap_or(0);
        let is_mark = |part: &Part| match part {
            Part::Fixed(text) => {
                !text.iter().any(|&byte| byte.is_ascii_alphanumeric() || byte > 127)
            }
            _ => false,
        };
        let parts: Vec<Part> = kinds.parts(kinds.of(witness)).collect();
        let slot = numbers.slot as usize;
        let at = parts.iter().position(|part| *part == Part::Slot(slot)).unwrap_or(0);
        let mut pieces = Vec::new();
        let text = |part: &Part| match part {
            Part::Fixed(text) => Piece::Fixed(text.to_vec()),
            _ => Piece::Unknown,
        };
        match &parts[..at] {
            [] => {}
            [mark] if is_mark(mark) => pieces.push(text(mark)),
            _ => pieces.push(Piece::Unknown),
        }
        let like = kinds.values[kinds.slots(witness)[slot] as usize];
        let number = pieces.len();
        pieces.push(Piece::Value(written(numbers.first, like)));
        pieces.extend(parts.get(at + 1).filter(|part| is_mark(part)).map(text));
        pieces.push(Piece::Unknown);
        // The time stands before the number, or behind it in what is not known.
        let time = self.stamp_of(witness).map(|(line, stamp)| {
            let length = |part: &Part| match part {
                Part::Fixed(text) | Part::Differs(text) => text.len(),
                Part::Slot(slot) => kinds.values[kinds.slots(witness)[*slot] as usize].len(),
            };
            let before: usize = parts[..at].iter().map(length).sum();
            let piece = match stamp.start as usize {
                0 => 0,
                start if start <= before => number,
                _ => pieces.len() - 1,
            };
            TimePlace { piece, at: 0, around: around(line, stamp) }
        });
        Name { pieces, time, number: None }
    }

    /// A line of the file with its time, if it has one.
    fn stamp_of(&self, line: u32) -> Option<(&[u8], Stamp)> {
        Some((self.lines[line as usize], self.times?.stamps[line as usize]?))
    }

    /// `vague` leaves open the words in which the sisters of the kind differ. `words` has one entry
    /// for each slot, None where it is unknown.
    fn name(&self, kind: Kind, vague: bool, words: &[Option<Vec<u8>>]) -> Name {
        let kinds = &self.model.kinds;
        // The first line of the kind shows where the time stands.
        let example = kinds.lines_of(kind)[0];
        let stamp = self.stamp_of(example);
        let mut time = None;
        let mut passed = 0;
        let mut pieces: Vec<Piece> = Vec::new();
        for part in kinds.parts(kind) {
            let length = match part {
                Part::Fixed(text) | Part::Differs(text) => text.len(),
                Part::Slot(slot) => kinds.values[kinds.slots(example)[slot] as usize].len(),
            };
            let is_fixed = match part {
                Part::Fixed(_) => true,
                Part::Differs(_) => !vague,
                Part::Slot(_) => false,
            };
            if let Some((line, stamp)) = stamp.filter(|_| time.is_none()) {
                let into = (stamp.start as usize).saturating_sub(passed);
                if into < length || into == 0 {
                    // A line of fixed words grows at its last piece.
                    let (piece, at) = match pieces.last() {
                        Some(Piece::Fixed(last)) if is_fixed => (pieces.len() - 1, last.len()),
                        _ => (pieces.len(), 0),
                    };
                    let at = if is_fixed { at + into } else { 0 };
                    time = Some(TimePlace { piece, at, around: around(line, stamp) });
                }
            }
            passed += length;
            match (part, pieces.last_mut()) {
                (Part::Differs(_), _) if vague => pieces.push(Piece::Unknown),
                (Part::Fixed(text) | Part::Differs(text), Some(Piece::Fixed(last))) => {
                    last.extend(text);
                }
                (Part::Fixed(text) | Part::Differs(text), _) => {
                    pieces.push(Piece::Fixed(text.to_vec()));
                }
                (Part::Slot(slot), _) => pieces.push(match &words[slot] {
                    Some(word) => Piece::Value(word.clone()),
                    None => Piece::Unknown,
                }),
            }
        }
        // The time may also be the end of the line.
        let end = TimePlace { piece: pieces.len(), at: 0, around: Default::default() };
        let time = time.or_else(|| {
            stamp.map(|(line, stamp)| TimePlace { around: around(line, stamp), ..end })
        });
        Name { pieces, time, number: None }
    }

    /// All that lines of this kind have in common.
    pub fn common_name(&self, kind: Kind) -> Name {
        let kinds = &self.model.kinds;
        let slots = 0..kinds.slots(kinds.lines_of(kind)[0]).len();
        let word = |slot| {
            kinds.only_value(kind, slot, 0).filter(|_| self.is_here(kind)).map(<[u8]>::to_vec)
        };
        self.name(kind, false, &slots.map(word).collect::<Vec<_>>())
    }

    /// The rows of `--why`, about one missing line.
    fn evidence(&self, absent: &Absent, distance: Option<Distance>) -> Vec<(&'static str, String)> {
        let Reason { family, held, of, step, lines, .. } = absent.reason;
        let kinds = &self.model.kinds;
        let line = |number: u32| self.common_name(kinds.of(number - 1)).text();
        let shared = self.groupings[absent.reason.grouping as usize].as_deref();
        let shared = || format!("of such lines that share one {}", shared.unwrap_or("value"));
        let mut rows = Vec::new();
        match (family, lines) {
            (Family::Clock, _) => rows.push(("Expected every", every(step))),
            (Family::Number(_), _) => {
                let way = if step > 0 { "up" } else { "down" };
                let by = thousands(step.unsigned_abs());
                rows.push((
                    "Expected",
                    format!("the next number. It goes {way} by {by} each time"),
                ));
            }
            (_, [before, left, right]) => {
                if before > 0 {
                    rows.push(("Expected after", line(before)));
                }
                match left {
                    0 if family != Family::Before || right == 0 => {
                        rows.push(("Expected first", shared()));
                    }
                    0 => {}
                    left if before > 0 => rows.push(("and then", line(left))),
                    left => rows.push(("Expected after", line(left))),
                }
                match right {
                    0 if family != Family::After => rows.push(("Expected last", shared())),
                    0 => {}
                    // After two lines, this is what came instead.
                    _ if family == Family::BetweenAfterTwo => {}
                    right => rows.push(("Expected before", line(right))),
                }
                let same = self.same_in(absent);
                let both = if [before, left, right].iter().filter(|&&x| x > 0).count() > 1 {
                    "Same in all"
                } else {
                    "Same in both"
                };
                if !same.is_empty() {
                    rows.push((both, listed(&same, ", ", " and ")));
                }
            }
        }
        let (held, of) = (thousands(held.into()), thousands(of.into()));
        rows.push(("Held", format!("{held} of {of} times")));
        if let Some(longest) = distance.and_then(|distance| distance.longest) {
            // A file with fractions of a second says more.
            let longest = if self.unit > 0 { at_most(longest) } else { exactly(longest) };
            rows.push(("Delay", format!("{longest} at most")));
        }
        let mut unknown = Vec::new();
        if absent.time.is_some() {
            unknown.push(String::from("the exact time"));
        }
        let pieces = &absent.name.pieces;
        for (at, _) in pieces.iter().enumerate().filter(|x| *x.1 == Piece::Unknown) {
            unknown.push(unknown_name(pieces, at));
        }
        unknown.dedup();
        if !unknown.is_empty() {
            rows.push(("Cannot be known", listed(&unknown, "; ", "; ")));
        }
        rows
    }

    /// The values that the missing line has in common with every line that the reason rests on.
    fn same_in(&self, absent: &Absent) -> Vec<String> {
        let kinds = &self.model.kinds;
        let words = |line: u32| -> Vec<&[u8]> {
            kinds.slots(line - 1).iter().map(|&value| kinds.values[value as usize]).collect()
        };
        let witnesses: Vec<_> = absent.reason.because().map(words).collect();
        let pieces = &absent.name.pieces;
        let mut out: Vec<String> = Vec::new();
        for (at, piece) in pieces.iter().enumerate() {
            let Piece::Value(word) = piece else { continue };
            if witnesses.iter().all(|words| words.contains(&&word[..])) {
                let (before, after) = beside(pieces, at);
                let name = slot_name(&before, &after, rhythm::number(word).is_some());
                let name = name.unwrap_or_else(|| string(word));
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }

    /// The kinds that have lines which could vanish, commonest first.
    pub fn vanish(&self, promises: &[Promise]) -> Vec<Vanish> {
        let kinds = &self.model.kinds;
        let lost = |kind: Kind| {
            let lines = kinds.lines_of(kind).iter();
            lines.filter(|&&line| promises[line as usize] == Promise::Vanish).count() as u32
        };
        let mut found: Vec<(u32, Kind)> =
            (0..kinds.count() as Kind).map(|kind| (lost(kind), kind)).collect();
        found.retain(|(lines, _)| *lines > 0);
        found.order_by_key(|&(lines, kind)| (u32::MAX - lines, kind));
        let about = |(lines, kind)| Vanish {
            code: self.codes[kind as usize].clone(),
            text: self.common_name(kind).text(),
            lines,
            of: kinds.lines_of(kind).len() as u32,
        };
        found.into_iter().map(about).collect()
    }

    /// The first and the last time in the file.
    pub fn whole_span(&self) -> Option<(Moment, Moment)> {
        self.times?.span(self.lines)
    }
}

/// What the file writes directly around a time and is cut out with it: brackets and a space.
fn around(line: &[u8], stamp: Stamp) -> [String; 2] {
    let text = |from: u32, to: u32| string(&line[from as usize..to as usize]);
    [text(stamp.start, stamp.from), text(stamp.to, stamp.end)]
}

/// What the lines of a group share in each grouping, named by the characters beside it: `job {?}`,
/// `sshd[{?}]`. The slot that holds the most keys gives the grouping its name.
pub fn shared_values(model: &Model, seed: Seed) -> Vec<Option<String>> {
    let Model { kinds, groups } = model;
    let mut often: Map<(u32, Kind, u32), u32> = seed.map();
    for line in 0..kinds.lines() {
        for place in groups.places(line) {
            let key = groups.all[place.grouping as usize].groups[place.group as usize].key;
            for (slot, _) in (0..).zip(kinds.slots(line)).filter(|x| *x.1 == key) {
                *often.entry((place.grouping, kinds.of(line), slot)).or_default() += 1;
            }
        }
    }
    let mut commonest = vec![None; groups.all.len()];
    for (&(grouping, kind, slot), count) in &often {
        let best = &mut commonest[grouping as usize];
        *best = (*best).max(Some((*count, Reverse((kind, slot)))));
    }
    let name = |(table, best): (&Grouping, Option<(u32, Reverse<(Kind, u32)>)>)| {
        let (kind, slot) = best?.1.0;
        shared_name(model, table, kind, slot as usize)
    };
    groups.all.iter().zip(commonest).map(name).collect()
}

/// What the lines of a grouping share, by the name of this slot of a kind.
fn shared_name(model: &Model, table: &Grouping, kind: Kind, slot: usize) -> Option<String> {
    let kinds = &model.kinds;
    let parts: Vec<Part> = kinds.parts(kind).collect();
    let at = parts.iter().position(|part| *part == Part::Slot(slot))?;
    let text = |part: &Part| match part {
        Part::Fixed(text) | Part::Differs(text) => string(text),
        Part::Slot(_) => String::from("\n"),
    };
    let before: String = parts[..at].iter().map(text).collect();
    let after: String = parts[at + 1..].iter().map(text).collect();
    let such = || string(kinds.values[table.groups[0].key as usize]);
    Some(slot_name(&before, &after, false).unwrap_or_else(|| format!("value, such as {}", such())))
}

/// The name of a slot by the word before it: `job {?}`, `sshd[{?}]`. For a number in a sentence:
/// `the job number`. `None` if there is no such word. A slot is a line break in both texts.
fn slot_name(before: &str, after: &str, is_number: bool) -> Option<String> {
    // Back to the start of the word before it, which may touch it or not.
    let word = before.trim_end_matches(' ').rfind(char::is_whitespace);
    let word = before[word.unwrap_or(0)..].trim_start();
    let plain = word.trim_end_matches(|c: char| !c.is_alphanumeric());
    if is_number && !plain.is_empty() && plain.chars().all(char::is_alphabetic) {
        return Some(format!("the {plain} number"));
    }
    let close = match before.chars().next_back() {
        Some('[') => ']',
        Some('(') => ')',
        Some('<') => '>',
        Some('"') => '"',
        _ => '\n',
    };
    let close = after.chars().next().filter(|&c| c == close && c != '\n');
    if word.is_empty() && close.is_none() {
        return None;
    }
    Some(format!("{word}{{?}}{}", close.map(String::from).unwrap_or_default()))
}

/// The fixed text that touches a piece on either side. A slot behind it is a line break.
fn beside(pieces: &[Piece], at: usize) -> (String, String) {
    let text = |at: Option<usize>| match at.and_then(|at| pieces.get(at)) {
        Some(Piece::Fixed(text)) => string(text),
        _ => String::new(),
    };
    let mut after = text(Some(at + 1));
    if at + 2 < pieces.len() {
        after.push('\n');
    }
    (text(at.checked_sub(1)), after)
}

/// A part that is not known, with the word beside it: `{?} ms` at the end of a line, `port {?}`.
fn unknown_name(pieces: &[Piece], at: usize) -> String {
    let (before, after) = beside(pieces, at);
    let unit = after.trim_start_matches(' ');
    if !unit.is_empty() && !unit.contains(char::is_whitespace) && after != unit {
        return format!("{{?}} {unit}");
    }
    slot_name(&before, &after, false).unwrap_or_else(|| "{?}".into())
}

fn listed(all: &[String], comma: &str, last: &str) -> String {
    match all {
        [] => String::new(),
        [only] => only.clone(),
        [first @ .., end] => format!("{}{last}{end}", first.join(comma)),
    }
}

/// A number as its column writes it: `007` keeps its three digits.
pub fn written(number: i64, like: &[u8]) -> Vec<u8> {
    let digits = like.strip_prefix(b"-").unwrap_or(like);
    let width = if digits.starts_with(b"0") { digits.len() } else { 0 };
    let sign = if number < 0 { "-" } else { "" };
    format!("{sign}{:0width$}", number.unsigned_abs()).into_bytes()
}

/// The first and the last number of a long gap. The JSON knows no negative ones.
fn numbers_of(ghost: &Ghost) -> Option<(i64, i64)> {
    let Numbers { first, last, .. } = ghost.numbers.filter(|_| ghost.is_long())?;
    let (first, last) = (first.min(last), first.max(last));
    (first >= 0).then_some((first, last))
}

/// Bytes that are not UTF-8 become U+FFFD here. The JSON cannot hold them.
pub fn string(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `2229` as `2,229`.
pub fn thousands(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

const UNITS: [(i64, &str); 3] = [(3_600_000, "hour"), (60_000, "minute"), (1000, "second")];

/// The largest unit of which there are at least two. Then rounding says enough.
fn unit_of(ms: i64) -> (i64, &'static str) {
    UNITS.into_iter().find(|unit| ms >= 2 * unit.0).unwrap_or(UNITS[2])
}

fn counted(count: i64, name: &str) -> String {
    let s = if count == 1 { "" } else { "s" };
    format!("{} {name}{s}", thousands(count.unsigned_abs()))
}

/// About so many seconds, minutes or hours.
pub fn duration(ms: i64) -> String {
    let (unit, name) = unit_of(ms);
    counted((ms + unit / 2) / unit, name)
}

/// The same, but never less than it was.
fn at_most(ms: i64) -> String {
    let (unit, name) = unit_of(ms);
    counted((ms + unit - 1) / unit, name)
}

/// With one decimal, never less than it was.
fn exactly(ms: i64) -> String {
    let (unit, name) = unit_of(ms);
    let tenths = (10 * ms + unit - 1) / unit;
    format!("{}.{} {name}s", thousands((tenths / 10).unsigned_abs()), tenths % 10)
}

/// A step that comes again and again: `30 seconds`, or `minute` for a single one.
fn every(step: i64) -> String {
    let fits = |unit: i64| {
        let count = (step + unit / 2) / unit;
        count > 0 && (step - count * unit).abs() * 50 <= step
    };
    let Some((unit, name)) = UNITS.into_iter().find(|unit| fits(unit.0)) else {
        let tenths = (step + 50) / 100;
        return format!("{}.{} seconds", thousands((tenths / 10).unsigned_abs()), tenths % 10);
    };
    match (step + unit / 2) / unit {
        1 => name.into(),
        count => counted(count, name),
    }
}

/// One sentence that a reader can check. `held` counts lines like any that the report names.
/// `within` is the longest delay after the line that it rests on, if it is known.
pub fn why(reason: &Reason, groupings: &[Option<String>], within: Option<i64>) -> String {
    let Reason { held, of, step, lines: [before, left, right], .. } = *reason;
    let count = |count: u32| thousands(count.into());
    let within = within.map(|ms| format!(" within {}", at_most(ms))).unwrap_or_default();
    let shared = groupings[reason.grouping as usize].as_deref().unwrap_or("value");
    let not = of - held;
    let often = |times: u32| match times {
        1 => String::from("once"),
        times => format!("{} times", count(times)),
    };
    let (held_times, of_times) = (count(held), count(of));
    match (reason.family, left, right) {
        (Family::After, 1.., _) => {
            return format!(
                "{held_times} of {of_times} lines like {left} are followed by this one{within}."
            );
        }
        (Family::Before, _, 1..) => {
            return format!(
                "{held_times} of {of_times} lines like {right} come after this one{within}."
            );
        }
        (Family::After, ..) => {
            return format!(
                "{held_times} of {of_times} times, lines of this sort that share one {shared} begin with this one."
            );
        }
        (Family::Before, ..) => {
            return format!(
                "{held_times} of {of_times} times, lines of this sort that share one {shared} end with this one."
            );
        }
        (Family::Clock, ..) => {
            return format!(
                "lines like {left} come every {}, {held_times} times out of {of_times}.",
                every(step)
            );
        }
        (Family::Number(_), ..) => {
            let way = if step > 0 { "up" } else { "down" };
            if reason.is_on_every_line {
                return format!(
                    "the number on every line goes {way} by {}, {held_times} times out of {of_times}.",
                    thousands(step.unsigned_abs())
                );
            }
            return format!(
                "the number goes {way} by {} after lines like {left}, {held_times} times out of {of_times}.",
                thousands(step.unsigned_abs())
            );
        }
        _ => {}
    }
    let times = format!("{held_times} of {of_times} times");
    if reason.is_beside_another {
        return format!(
            "{times}, this one stands between lines like those on either side. \
             One of those is missing too."
        );
    }
    if reason.family == Family::BetweenAfterTwo {
        let start = match before {
            1.. => format!("after lines like {before} and {left}"),
            0 => format!("after a line like {left} that is the first sharing one {shared}"),
        };
        let end = match (right, not) {
            (1.., 0) => format!("one like {right} never came"),
            (1.., _) => format!("one like {right} came {}", often(not)),
            (0, 0) => String::from("that was never the end"),
            (0, _) => format!("nothing more came {}", often(not)),
        };
        return format!("{start}, this one came {}{within}, and {end}.", often(held));
    }
    let last = format!("is the last line sharing one {shared}");
    let first = format!("is the first line sharing one {shared}");
    if held == 0 {
        return match (left, right) {
            (1.., 0) => format!("this one often follows lines like {left}, and often {last}."),
            (0, _) => format!("this one often precedes lines like {right}, and often {first}."),
            _ => {
                format!("this one often follows lines like {left} and precedes lines like {right}.")
            }
        };
    }
    match (left, right) {
        (1.., 1..) => {
            format!("{times}, this one stands between lines like {left} and {right}.")
        }
        (1.., 0) => format!("{times}, this one comes after a line like {left} and {last}."),
        _ => format!("{times}, this one comes before a line like {right} and {first}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_have_commas() {
        let shown = [0, 999, 1000, 2229, 100_000, u64::from(u32::MAX)].map(thousands);
        assert_eq!(shown, ["0", "999", "1,000", "2,229", "100,000", "4,294,967,295"]);
    }

    #[test]
    fn lengths_of_time() {
        let ms = [1, 1000, 8996, 9000, 90_000, 119_001, 120_001, 10_859_050];
        let most = ["1 second", "1 second", "9 seconds", "9 seconds", "90 seconds"];
        assert_eq!(ms.map(at_most)[..5], most);
        assert_eq!(ms.map(at_most)[5..], ["120 seconds", "3 minutes", "4 hours"]);
        let exact = ["0.1 seconds", "1.0 seconds", "9.0 seconds", "9.0 seconds", "90.0 seconds"];
        assert_eq!(ms.map(exactly)[..5], exact);
        assert_eq!(ms.map(exactly)[5..], ["119.1 seconds", "2.1 minutes", "3.1 hours"]);
        assert_eq!(duration(10_859_050), "3 hours");
        let steps = [30_004, 60_037, 59_900, 90_000, 300_000, 3_600_000, 1_000, 2_400];
        let expected = [
            "30 seconds",
            "minute",
            "minute",
            "90 seconds",
            "5 minutes",
            "hour",
            "second",
            "2.4 seconds",
        ];
        assert_eq!(steps.map(every), expected);
    }

    #[test]
    fn slots_are_named_by_the_word_before_them() {
        let name = |before, after| slot_name(before, after, false);
        assert_eq!(name("worker-\n job ", " started").as_deref(), Some("job {?}"));
        assert_eq!(name("worker-", " job").as_deref(), Some("worker-{?}"));
        assert_eq!(name("sshd[", "]: x").as_deref(), Some("sshd[{?}]"));
        assert_eq!(name("\n ", " x"), None);
        // Spaces that are longer than one byte.
        assert_eq!(name("dur\u{e9}e\u{a0}: ", "").as_deref(), Some(": {?}"));
        assert_eq!(name("\u{3000}", ""), None);
        assert_eq!(name("", ""), None);
        assert_eq!(slot_name("worker-", "", true).as_deref(), Some("the worker number"));
        assert_eq!(
            slot_name("\u{e9}t\u{e9} ", "", true).as_deref(),
            Some("the \u{e9}t\u{e9} number")
        );
    }
}
