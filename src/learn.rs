//! From the text of a file to all that nor has to say about it.

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

use crate::audit::{self, Heard, Promises};
use crate::groups::{ANY, Groups, NONE};
use crate::hash::{self, Map, Seed};
use crate::kinds::{Kind, Kinds, Part};
use crate::rules::neighbours::{Neighbours, count_guards};
use crate::rules::rhythm::Rhythms;
use crate::rules::{Family, Ghost, Label, Model, Numbers, Shelf, hear, merge, rank};
use crate::text;
use crate::time::{self, Times};
use crate::whole::{self, Tried};

/// Everything is ready to be printed.
pub struct Learned {
    pub reports: Vec<Report>,
    /// For each line, whether nor would notice if it were gone.
    pub noticed: Vec<bool>,
    /// For each line at most two reasons why it would be missed, and how many more there are. The
    /// reasons of line `i` are `reasons[first_reason[i]..first_reason[i + 1]]`.
    pub reasons: Vec<Reason>,
    pub first_reason: Vec<u32>,
    pub more: Vec<u32>,
    /// The text of each kind of line.
    pub kinds: Vec<String>,
    /// The shared value of each grouping, such as `job {?}`. `None` for the whole file.
    pub groupings: Vec<Option<String>>,
    /// For each grouping but the whole file, the groups that were tried.
    pub tried: Vec<Vec<Tried>>,
    /// The kinds that have lines which could vanish, commonest first.
    pub vanish: Vec<Vanish>,
    /// The first and the last time, as the file writes them.
    pub span: Option<(String, String)>,
    /// The codes to be left out that some kind of line in the file has, each with the lines that
    /// were left out for it.
    pub ignored: Vec<(String, u64)>,
}

/// Why nor would miss a line that is there, or thinks that one is not. Small, because every line of
/// the file may have two.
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
    /// The line before the left one, the left and the right one, counted from 1. 0 for none.
    lines: [u32; 3],
}

pub struct Vanish {
    pub code: String,
    pub text: String,
    pub lines: u32,
}

/// All missing lines of one kind.
pub struct Report {
    pub label: Label,
    pub code: String,
    /// How many lines it stands for. Those that lie in a long gap of running numbers are counted
    /// with the gap.
    pub count: u64,
    /// For a clock that stopped: how long it was not heard, in milliseconds. It counts for no line.
    pub silent: Option<i64>,
    /// One sentence, about the first of them.
    pub why: String,
    pub because: Vec<u32>,
    pub held: u32,
    pub of: u32,
    pub absent: Vec<Absent>,
}

/// One missing line. All line numbers count from 1.
pub struct Absent {
    pub name: Name,
    /// Other lines that may be missing instead.
    pub or: Vec<Name>,
    /// It belongs after the first and before the second.
    pub place: (u32, u32),
    pub time: Option<(String, String)>,
    pub likely: u32,
    /// For a long gap in running numbers: the first and the last that are absent.
    pub numbers: Option<(i64, i64)>,
    /// The lines around the gap that the rule looked at.
    pub before: Vec<u32>,
    pub after: Option<u32>,
}

pub struct Name(pub Vec<Piece>);

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Piece {
    Fixed(Vec<u8>),
    Value(Vec<u8>),
    Unknown,
}

pub fn learn(file: &[u8], ignore: &[&str], seed: Seed) -> Learned {
    let plain = text::without_colour(file);
    let mut lines: Vec<&[u8]> = text::lines(&plain).collect();
    let all = lines.len();
    if !plain.ends_with(b"\n") {
        // The last line may be half written. So the file is treated as if it ended before it.
        lines.pop();
    }
    let times = time::read(&lines);
    let parts: Vec<[&[u8]; 2]> = (lines.iter().enumerate())
        .map(|(at, line)| match times.as_ref().and_then(|times| times.stamps[at]) {
            Some(stamp) => [&line[..stamp.start as usize], &line[stamp.end as usize..]],
            None => [*line, &[][..]],
        })
        .collect();
    let kinds = Kinds::find(&parts, seed);
    drop(parts);
    let groups = Groups::find(&kinds, seed);
    let mut model = Model { kinds, groups };

    let mut rhythms = Rhythms::new(&model, times.as_ref());
    let hash = |kind| hash::of_bytes(model.kinds.text(kind));
    let numbered = rhythms.counter.map(|_| hash::of_bytes(NUMBERED));
    let codes = codes((0..model.kinds.count() as Kind).map(hash).chain(numbered));
    let is_ignored = |ghost: &Ghost| ignore.contains(&code_of(&codes, ghost.kind()));

    let mut rules = Neighbours::new(&model, &[], seed);
    let mut raw = rules.missing_now();
    let placed = rules.placed();
    let nearly = rules.nearly_seen();
    let mut guards = rules.guards();
    let held_back = rules.held_back();
    drop(rules);
    let (more, more_guards) = rhythms.listen(&model);
    raw.extend(more);
    guards.extend(more_guards);
    guards.sort_by_key(|guard| guard.line);
    let mut accounts = count_guards(&guards, &model, seed);
    for rule in &nearly {
        accounts.entry(*rule).or_default().nearly += 1;
    }
    let verdict = hear(&raw, &placed, &mut accounts, &model.kinds, seed);
    let [missing, unusual] = [verdict.missing, verdict.unusual].map(|ghosts| merge(&ghosts, seed));
    let heard = Heard {
        rhythms: &rhythms,
        guards: &guards,
        accounts: &accounts,
        missing: &missing,
        held_back: &held_back,
    };
    let Promises { mut noticed, reasons } = audit::promises(&model, &heard, is_ignored, seed);
    let tried = whole::try_groups(&mut model, &heard, is_ignored, seed);
    noticed.resize(all, false);

    let mut ignored: Vec<(String, u64)> = Vec::new();
    for code in codes.iter().filter(|code| ignore.contains(&code.as_str())) {
        ignored.push((code.clone(), 0));
    }
    ignored.sort_unstable();
    let writer = Writer { model: &model, lines: &lines, times: times.as_ref(), codes: &codes };
    let mut reports = Vec::new();
    for (label, mut lines) in [(Label::Missing, missing), (Label::Unusual, unusual)] {
        rank(&mut lines, &accounts);
        let mut ghosts: Vec<Ghost> = lines.iter().map(|line| line.ghosts[0]).collect();
        for ghost in ghosts.iter().filter(|ghost| is_ignored(ghost)) {
            let code = code_of(&codes, ghost.kind());
            if let Ok(at) = ignored.binary_search_by(|x| x.0.as_str().cmp(code)) {
                ignored[at].1 += ghost.numbers.map_or(1, |numbers| u64::from(numbers.lines));
            }
        }
        ghosts.retain(|ghost| !is_ignored(ghost));
        writer.reports(label, &ghosts, seed, &mut reports);
    }
    let vanish = writer.vanish(&noticed);
    let span = writer.span();
    let mut first_reason = Vec::with_capacity(all + 1);
    let mut more = Vec::with_capacity(all);
    let mut kept: Vec<Reason> = Vec::with_capacity(reasons.len());
    let mut reasons = reasons.iter().peekable();
    for line in 0..all as u32 {
        first_reason.push(kept.len() as u32);
        let mut others = 0;
        while let Some(because) = reasons.next_if(|because| because.line == line) {
            kept.push(Reason::new(&because.ghost, &model));
            others = because.more;
        }
        more.push(others);
    }
    first_reason.push(kept.len() as u32);
    let kinds = (0..model.kinds.count() as Kind).map(|kind| writer.name(kind, false).text());
    let kinds = kinds.collect();
    let groupings =
        (0..model.groups.all.len() as u32).map(|grouping| shared_value(&model, grouping)).collect();
    Learned {
        reports,
        noticed,
        reasons: kept,
        first_reason,
        more,
        kinds,
        groupings,
        tried,
        vanish,
        span,
        ignored,
    }
}

/// What the code is made from if only the number of a line is known. No kind has this text.
const NUMBERED: &[u8] = b"\nrunning number";

/// The code for a missing number stands behind those of the kinds.
fn code_of(codes: &[String], kind: Kind) -> &str {
    if kind == ANY { &codes[codes.len() - 1] } else { &codes[kind as usize] }
}

/// A short name for each kind, made from its fixed words only, so it stays the same while the file
/// grows. If two kinds have the same one, both get a longer one.
fn codes(hashes: impl Iterator<Item = u64>) -> Vec<String> {
    const LETTERS: &[u8; 27] = b"23456789bcdfghjkmnpqrstvwxz";
    let long: Vec<String> = hashes
        .map(|mut hash| {
            let letter = |_| {
                let letter = LETTERS[(hash % 27) as usize];
                hash /= 27;
                char::from(letter)
            };
            (0..13).map(letter).collect()
        })
        .collect();
    let mut order: Vec<usize> = (0..long.len()).collect();
    order.sort_unstable_by(|&x, &y| long[x].cmp(&long[y]));
    let shared = |x: usize, y: usize| {
        long[x].bytes().zip(long[y].bytes()).take_while(|(a, b)| a == b).count()
    };
    let mut length = vec![4; long.len()];
    for pair in order.windows(2) {
        let needed = shared(pair[0], pair[1]) + 1;
        length[pair[0]] = needed.max(length[pair[0]]);
        length[pair[1]] = needed.max(length[pair[1]]);
    }
    long.into_iter().zip(length).map(|(code, length)| code[..length.min(13)].into()).collect()
}

impl Learned {
    pub fn reasons_of(&self, line: usize) -> &[Reason] {
        &self.reasons[self.first_reason[line] as usize..self.first_reason[line + 1] as usize]
    }

    /// Lines labelled missing.
    pub fn missing(&self) -> u64 {
        self.count(Label::Missing)
    }

    pub fn count(&self, label: Label) -> u64 {
        let reports = self.reports.iter().filter(|report| report.label == label);
        reports.map(|report| report.count).sum()
    }
}

impl Reason {
    fn new(ghost: &Ghost, model: &Model) -> Reason {
        let kind = |line: Option<u32>| line.map_or(NONE, |line| model.kinds.of(line));
        let Ghost { gap, rule, .. } = ghost;
        Reason {
            family: rule.family,
            grouping: rule.grouping,
            after: kind(gap.left),
            before: kind(gap.right),
            held: ghost.held,
            of: ghost.of,
            step: ghost.step,
            lines: [ghost.before, gap.left, gap.right].map(|line| line.map_or(0, |line| line + 1)),
        }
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

/// What the lines of a group share, named by the characters beside it: `job {?}`, `sshd[{?}]`. The
/// slot that holds the most keys gives the grouping its name.
fn shared_value(model: &Model, grouping: u32) -> Option<String> {
    let Model { kinds, groups } = model;
    let table = &groups.all[grouping as usize];
    if grouping == 0 {
        return None;
    }
    let mut often: BTreeMap<(Kind, usize), u32> = BTreeMap::new();
    for group in &table.groups {
        for &line in table.lines(group) {
            for (slot, _) in kinds.slots(line).iter().enumerate().filter(|x| *x.1 == group.key) {
                *often.entry((kinds.of(line), slot)).or_default() += 1;
            }
        }
    }
    let commonest = often.iter().max_by_key(|(column, count)| (**count, Reverse(**column)));
    let (&(kind, slot), _) = commonest?;
    let parts: Vec<Part> = kinds.parts(kind).collect();
    let at = parts.iter().position(|part| *part == Part::Slot(slot))?;
    let text = |part: &Part| match part {
        Part::Fixed(text) | Part::Differs(text) => string(text),
        Part::Slot(_) => String::from("\n"),
    };
    let before: String = parts[..at].iter().map(text).collect();
    let after: String = parts[at + 1..].iter().map(text).collect();
    // Back to the start of the word before it, which may touch it or not.
    let word = before.trim_end().rfind(|c: char| c.is_whitespace());
    let word = before[word.map_or(0, |at| at + 1)..].trim_start();
    let close = match before.chars().next_back() {
        Some('[') => ']',
        Some('(') => ')',
        Some('<') => '>',
        Some('"') => '"',
        _ => '\n',
    };
    let close = after.chars().next().filter(|&c| c == close && c != '\n');
    if word.is_empty() && close.is_none() {
        let such = kinds.values[table.groups[0].key as usize];
        return Some(format!("one value, such as {}", string(such)));
    }
    Some(format!("{word}{{?}}{}", close.map(String::from).unwrap_or_default()))
}

struct Writer<'w, 'a> {
    model: &'w Model<'a>,
    lines: &'w [&'a [u8]],
    times: Option<&'w Times>,
    codes: &'w [String],
}

impl Writer<'_, '_> {
    /// One report for each kind, in the order of the best ghost of each. A clock that stopped is a
    /// report of its own.
    fn reports(&self, label: Label, ghosts: &[Ghost], seed: Seed, out: &mut Vec<Report>) {
        let mut known: Map<Kind, usize> = seed.map();
        // Which lines lie in a long gap?
        let long = ghosts.iter().filter(|ghost| numbers_of(ghost).is_some());
        let long = Shelf::new(long.map(|ghost| (*ghost, 0)));
        for ghost in ghosts {
            let absent = self.absent(ghost);
            let is_counted = long.overlapping(ghost.gap.lo, ghost.gap.hi).next().is_some();
            let count = match (absent.numbers, ghost.numbers) {
                _ if is_stopped_clock(ghost) => 0,
                (Some(_), Some(numbers)) => u64::from(numbers.lines),
                _ => u64::from(!is_counted),
            };
            let silent = is_stopped_clock(ghost).then(|| self.silence(ghost));
            let new = |out: &mut Vec<Report>| {
                let reason = Reason::new(ghost, self.model);
                out.push(Report {
                    label,
                    code: code_of(self.codes, ghost.kind()).into(),
                    count: 0,
                    silent,
                    why: why(&reason, silent),
                    because: reason.because().collect(),
                    held: ghost.held,
                    of: ghost.of,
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

    /// How long a clock that stopped was not heard.
    fn silence(&self, ghost: &Ghost) -> i64 {
        let Some(times) = self.times else { return 0 };
        let last = self.lines.len() - 1;
        let at = |line: Option<u32>| times.ms[line.map_or(last, |line| line as usize)];
        at(ghost.gap.right) - at(ghost.gap.left)
    }

    fn absent(&self, ghost: &Ghost) -> Absent {
        let gap = ghost.gap;
        let time = |line: Option<u32>| {
            let times = self.times?;
            let stamp = |at: usize| Some((at, times.stamps[at]?));
            // A line without a time has the time of the line above it.
            let (at, stamp) = (0..=line? as usize).rev().find_map(stamp)?;
            let text = string(&self.lines[at][stamp.from as usize..stamp.to as usize]);
            Some((times.ms[at], text))
        };
        let last = self.lines.len() as u32;
        let (from, to) = (gap.lo.checked_sub(1), Some(gap.hi - 1).filter(|&line| line < last));
        // Times may run backwards.
        let time = time(from).zip(time(to));
        let time = time.map(|(x, y)| if x.0 > y.0 { (y.1, x.1) } else { (x.1, y.1) });
        Absent {
            name: match (ghost.kind(), ghost.numbers) {
                (ANY, Some(numbers)) => self.numbered(ghost, numbers),
                (kind, _) => self.name(kind, !ghost.is_clear()),
            },
            or: ghost.others().map(|kind| self.name(kind, false)).collect(),
            place: (gap.lo, gap.hi),
            numbers: numbers_of(ghost),
            time,
            likely: match gap.left {
                Some(line) => (line + 1).max(gap.lo),
                None => gap.hi - 1,
            },
            before: [ghost.before, gap.left].into_iter().flatten().map(|line| line + 1).collect(),
            after: gap.right.map(|line| line + 1),
        }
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
        pieces.push(Piece::Value(written(numbers.first, like)));
        pieces.extend(parts.get(at + 1).filter(|part| is_mark(part)).map(text));
        pieces.push(Piece::Unknown);
        Name(pieces)
    }

    /// `vague` leaves open the words in which the sisters of the kind differ.
    fn name(&self, kind: Kind, vague: bool) -> Name {
        let kinds = &self.model.kinds;
        let mut pieces: Vec<Piece> = Vec::new();
        for part in kinds.parts(kind) {
            match (part, pieces.last_mut()) {
                (Part::Differs(_), _) if vague => pieces.push(Piece::Unknown),
                (Part::Fixed(text) | Part::Differs(text), Some(Piece::Fixed(last))) => {
                    last.extend(text);
                }
                (Part::Fixed(text) | Part::Differs(text), _) => {
                    pieces.push(Piece::Fixed(text.to_vec()));
                }
                (Part::Slot(slot), _) => pieces.push(match kinds.only_value(kind, slot, 0) {
                    Some(value) => Piece::Value(value.to_vec()),
                    None => Piece::Unknown,
                }),
            }
        }
        Name(pieces)
    }

    fn vanish(&self, noticed: &[bool]) -> Vec<Vanish> {
        let kinds = &self.model.kinds;
        let lost = |kind: Kind| {
            let lines = kinds.lines_of(kind).iter();
            lines.filter(|&&line| !noticed[line as usize]).count() as u32
        };
        let mut found: Vec<(u32, Kind)> =
            (0..kinds.count() as Kind).map(|kind| (lost(kind), kind)).collect();
        found.retain(|(lines, _)| *lines > 0);
        found.sort_unstable_by_key(|&(lines, kind)| (u32::MAX - lines, kind));
        let about = |(lines, kind)| Vanish {
            code: self.codes[kind as usize].clone(),
            text: self.name(kind, false).text(),
            lines,
        };
        found.into_iter().map(about).collect()
    }

    fn span(&self) -> Option<(String, String)> {
        let stamps = &self.times?.stamps;
        let mut timed = self.lines.iter().zip(stamps).filter_map(|(line, stamp)| {
            stamp.map(|stamp| string(&line[stamp.from as usize..stamp.to as usize]))
        });
        let first = timed.next()?;
        let last = timed.next_back().unwrap_or_else(|| first.clone());
        Some((first, last))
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

fn is_stopped_clock(ghost: &Ghost) -> bool {
    ghost.is_stop && ghost.rule.family == Family::Clock
}

/// Bytes that are not UTF-8 become U+FFFD here. The JSON cannot hold them.
fn string(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

impl Name {
    pub fn text(&self) -> String {
        let piece = |piece: &Piece| match piece {
            Piece::Fixed(text) | Piece::Value(text) => string(text),
            Piece::Unknown => "{?}".to_string(),
        };
        self.0.iter().map(piece).collect()
    }
}

/// So many seconds, minutes or hours.
fn duration(ms: i64) -> String {
    let units = [(3_600_000, "hour"), (60_000, "minute"), (1000, "second")];
    let (unit, name) = units.into_iter().find(|unit| ms >= 2 * unit.0).unwrap_or((1000, "second"));
    let count = (ms + unit / 2) / unit;
    let s = if count == 1 { "" } else { "s" };
    format!("{count} {name}{s}")
}

/// One sentence that a reader can check. `held` counts lines like any that the report names.
/// `silent` is how long a clock that stopped was not heard.
pub fn why(reason: &Reason, silent: Option<i64>) -> String {
    let Reason { held, of, step, lines: [before, left, right], .. } = *reason;
    let not = of - held;
    let often = |count: u32| match count {
        1 => String::from("once"),
        count => format!("{count} times"),
    };
    match (reason.family, silent) {
        (Family::After, _) => {
            return match left {
                1.. => format!("{held} of {of} lines like {left} are followed by this one."),
                0 => format!("{held} of {of} groups begin with this one."),
            };
        }
        (Family::Before, _) => {
            return match right {
                1.. => format!("{held} of {of} lines like {right} come after this one."),
                0 => format!("{held} of {of} groups end with this one."),
            };
        }
        (Family::Clock, silent) => {
            let every = duration(step);
            let start = format!("Lines like {left} come every {every}, {held} times out of {of}");
            return match silent {
                Some(ms) => format!("{start}, and then not for {}.", duration(ms)),
                None => format!("{start}."),
            };
        }
        (Family::Number(_), _) => {
            return format!(
                "The number moves by {step} after line {left}, {held} times out of {of}."
            );
        }
        _ => {}
    }
    if reason.family == Family::BetweenAfterTwo {
        let start = match before {
            1.. => format!("After lines like {before} and {left}"),
            0 => format!("After a line like {left} that begins a group"),
        };
        let end = match right {
            1.. => format!("one like {right} came {}", often(not)),
            0 => format!("the group ended {}", often(not)),
        };
        return format!("{start}, this one came {}, and {end}.", often(held));
    }
    if held == 0 {
        return match (left, right) {
            (1.., 0) => {
                format!("This one often follows lines like {left}, and ends groups.")
            }
            (0, _) => format!("This one often begins groups, and precedes lines like {right}."),
            _ => {
                format!("This one often follows lines like {left} and precedes lines like {right}.")
            }
        };
    }
    let times = format!("{held} of {of} times");
    match (left, right) {
        (1.., 1..) => {
            format!("{times}, this one stands between lines like {left} and {right}.")
        }
        (1.., 0) => {
            format!("{times}, this one comes after a line like {left} and ends its group.")
        }
        _ => format!("{times}, this one comes before a line like {right} and begins its group."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_that_clash_get_longer() {
        // The fifth letter stands for the fifth digit in base 27.
        let fifth = 27u64.pow(4);
        assert_eq!(codes([0, 1].into_iter()), ["2222", "3222"]);
        assert_eq!(codes([0, fifth, 1].into_iter()), ["22222", "22223", "3222"]);
        assert_eq!(codes([0, 27 * fifth, fifth].into_iter()), ["222222", "222223", "22223"]);
        assert_eq!(codes([5, 5].into_iter()).len(), 2);
    }
}
