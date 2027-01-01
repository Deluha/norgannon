//! Deletes lines, asks the engine again, and compares.
//!
//! docs/scoreboard.md section 1 defines every word used here. Places are pairs of line numbers
//! counted from 1, as in the JSON. The lines given to the functions count from 0.

mod damage;
mod explain;
mod fit;
mod pairs;
mod rules;
mod table;
#[cfg(test)]
mod tests;

pub use damage::{Damaged, Seen};
pub use explain::safe;
pub use fit::digits;
pub use rules::{Rule, Rules};

use crate::corpus::{Sample, Time};
use crate::engine::{Absent, Answer, Engine, Label, Table};
use fit::{Fit, Holders, Line, fit};
use pairs::pair_off;
use std::collections::BTreeMap;
use table::Sheet;

/// The widest place that still counts as close, in lines.
pub const CLOSE: usize = 50;
/// Lines that were not deleted and are held against the new reports.
pub const PLACEBOS: usize = 20;

/// The untouched file, and what the engine says about it.
pub struct Intact<'a> {
    engine: &'a dyn Engine,
    rules: Rules,
    /// The lines as they are in the file, without their line ends.
    raw: Vec<&'a [u8]>,
    /// The last line has a line end.
    whole_end: bool,
    lines: Vec<Line>,
    /// The rows, if the engine takes the file for a table.
    sheet: Option<Sheet>,
    holders: Holders,
    /// For each line, the first and the last number of the run of equal lines it stands in.
    runs: Vec<(usize, usize)>,
    answer: Answer,
    known: Vec<Entry>,
}

/// One absent line of a report, with its place in numbers of the untouched file.
struct Entry {
    label: Label,
    absent: Absent,
    place: (usize, usize),
    /// Lines still there between the two ends.
    width: usize,
    /// It is the very first line that the engine names.
    first: bool,
    /// Which report it belongs to, and the code of that report.
    report: usize,
    code: String,
}

/// One line was deleted.
#[derive(Clone, Debug)]
pub struct One {
    pub noticed: bool,
    pub close: bool,
    /// Like `noticed`, counting reports labelled unusual as well.
    pub mentioned: bool,
    pub rebuilt: bool,
    /// Noticed, with a wrong word.
    pub wrong: bool,
    pub first: bool,
    /// New lines called missing that are not the deleted one.
    pub extra: usize,
    pub only_wrong: bool,
    /// Of `PLACEBOS` lines that are still there, how many the new reports name as well.
    pub placebo: usize,
    /// What the engine promised for the line: `r`, `n` or `v`.
    pub mark: u8,
    /// The promise was not kept.
    pub broken: bool,
}

/// Several lines were deleted together.
#[derive(Clone, Debug)]
pub struct Many {
    /// How many of them are named, if each report stands for one line only.
    pub named: usize,
    /// At least one is named by a report labelled missing.
    pub any: bool,
    /// The same, counting reports labelled unusual as well.
    pub any_mentioned: bool,
}

/// A group whose loss the engine tried out by itself.
pub struct Tried {
    /// Counted from 0.
    pub lines: Vec<usize>,
    /// The engine says that it would notice.
    pub noticed: bool,
}

/// The lines of a file, without their line ends.
pub fn split(file: &[u8]) -> Vec<&[u8]> {
    let mut lines: Vec<&[u8]> = file.split(|&byte| byte == b'\n').collect();
    if lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    lines
}

pub fn cut(raw: &[u8], time: &Time) -> String {
    time.cut(&readable(raw))
}

fn readable(raw: &[u8]) -> String {
    let raw = raw.strip_prefix(b"\xef\xbb\xbf").unwrap_or(raw);
    without_colour(&String::from_utf8_lossy(raw.strip_suffix(b"\r").unwrap_or(raw)))
}

/// The codes with which programs colour their lines are no part of what a line says. Each begins
/// with an escape character and a bracket, and ends with a letter.
pub fn without_colour(text: &str) -> String {
    let mut pieces = text.split("\x1b[");
    let mut out = pieces.next().unwrap_or_default().to_string();
    for piece in pieces {
        let code = piece.trim_start_matches(|c: char| matches!(c, ' '..='?'));
        match code.chars().next() {
            Some('@'..='~') => out += &code[1..],
            _ => out.extend(["\x1b[", piece]),
        }
    }
    out
}

impl<'a> Intact<'a> {
    pub fn open(engine: &'a dyn Engine, sample: &'a Sample, rules: Rules) -> Result<Self, String> {
        let raw = split(&sample.bytes);
        let answer = engine.json(&sample.bytes, true).and_then(|json| Answer::read(&json, true));
        let answer = answer.and_then(|answer| same_lines(answer, raw.len()));
        let mut answer = answer.map_err(|error| format!("{}: {error}", sample.name))?;
        let sheet = answer.table.as_ref().map(|table| Sheet::read(&sample.bytes, table));
        // In a table the time is a cell like any other.
        let whole = Time(None);
        let cuts = rules.on(Rule::TimeCut) && sheet.is_none();
        let time = if cuts { &sample.time } else { &whole };
        let lines: Vec<Line> = raw.iter().map(|raw| Line::new(cut(raw, time), &rules)).collect();
        let numbers: Vec<usize> = (0..=raw.len() + 1).collect();
        let known = entries(&mut answer, &numbers);
        Ok(Intact {
            engine,
            rules,
            whole_end: sample.bytes.ends_with(b"\n"),
            holders: Holders::count(&lines),
            runs: runs(&lines),
            raw,
            lines,
            sheet,
            answer,
            known,
        })
    }

    /// How many lines the file has.
    pub fn len(&self) -> usize {
        self.lines.len()
    }

    /// What the engine says about the table, if it takes the file for one.
    pub fn table(&self) -> Option<&Table> {
        self.answer.table.as_ref()
    }

    /// Is this a line whose loss is counted? In a table the header is not, nor is a blank line, nor
    /// a row that is no whole line with a cell for each column.
    pub fn is_judged(&self, i: usize) -> bool {
        self.sheet.as_ref().is_none_or(|sheet| sheet.row(i).is_some())
    }

    pub fn mark(&self, i: usize) -> u8 {
        self.answer.marks[i]
    }

    /// Lines called missing although nothing was deleted.
    pub fn missing(&self) -> u64 {
        self.answer.missing
    }

    /// Reports labelled unusual although nothing was deleted.
    pub fn unusual(&self) -> u64 {
        self.answer.reports.iter().filter(|r| r.label == Label::Unusual).count() as u64
    }

    pub fn groups(&self) -> Vec<Tried> {
        let groups = self.answer.groups.iter();
        let from_0 = |lines: &[usize]| lines.iter().map(|line| line - 1).collect();
        groups.map(|g| Tried { lines: from_0(&g.lines), noticed: g.noticed }).collect()
    }

    pub fn delete_one(&self, i: usize) -> Result<One, String> {
        let shown = self.without(&[i])?;
        let fresh = self.fresh(&shown);
        Ok(self.judge(i, &shown, &fresh))
    }

    fn judge(&self, i: usize, shown: &[Entry], fresh: &[bool]) -> One {
        let new = || shown.iter().zip(fresh).filter(|x| *x.1).map(|x| x.0);
        let missing = || new().filter(|entry| self.says_missing(entry.label));
        let hits: Vec<(Fit, &Entry)> =
            missing().filter_map(|entry| Some((self.names(entry, i)?, entry))).collect();
        let noticed = !hits.is_empty();
        let mentioned = noticed || self.mentions(new(), i);
        let best = if self.rules.on(Rule::Best) {
            hits.iter().map(|hit| hit.0).min_by_key(|fit| fit.order(&self.rules))
        } else {
            hits.first().map(|hit| hit.0)
        };
        let first = if self.rules.on(Rule::First) {
            hits.iter().any(|(_, entry)| entry.first)
        } else {
            new().next().is_some_and(|entry| hits.iter().any(|hit| std::ptr::eq(hit.1, entry)))
        };
        let extra = if self.rules.on(Rule::Extra) { missing().count() - hits.len() } else { 0 };
        let others = if self.rules.on(Rule::Placebo) { self.placebos(i) } else { vec![] };
        let fooled = |j: &&usize| missing().any(|entry| self.names(entry, **j).is_some());
        let mark = self.mark(i);
        let promised = mark != b'v';
        One {
            noticed,
            close: hits.iter().any(|hit| self.any_place(hit.0) || self.is_close(hit.1)),
            mentioned,
            rebuilt: best.is_some_and(|fit| self.is_rebuilt(fit, i)),
            wrong: best.is_some_and(|fit| fit.wrong > 0),
            first,
            extra,
            only_wrong: extra > 0 && !(mentioned && self.rules.on(Rule::OnlyWrong)),
            placebo: others.iter().filter(fooled).count(),
            mark,
            broken: (promised && !noticed && self.rules.on(Rule::Promise))
                || (!promised && noticed && !self.rules.on(Rule::Modest)),
        }
    }

    pub fn delete_many(&self, gone: &[usize]) -> Result<Many, String> {
        let mut gone = gone.to_vec();
        gone.sort_unstable();
        gone.dedup();
        let shown = self.without(&gone)?;
        let fresh = self.fresh(&shown);
        let new = || shown.iter().zip(&fresh).filter(|x| *x.1).map(|x| x.0);
        let missing: Vec<&Entry> = new().filter(|entry| self.says_missing(entry.label)).collect();
        let named_by = |&i: &usize| {
            let naming = |&e: &usize| self.names(missing[e], i).is_some();
            (0..missing.len()).filter(naming).collect()
        };
        let fits: Vec<Vec<usize>> = gone.iter().map(named_by).collect();
        let room = |entry: &&Entry| match self.rules.on(Rule::OneLineEach) {
            true if self.rules.on(Rule::LongGap) => {
                usize::try_from(entry.absent.stands_for()).unwrap_or(usize::MAX)
            }
            true => 1,
            false => usize::MAX,
        };
        let room: Vec<usize> = missing.iter().map(room).collect();
        let named = pair_off(&fits, &room).iter().flatten().count();
        let any = named > 0;
        let any_mentioned = any || gone.iter().any(|&i| self.mentions(new(), i));
        Ok(Many { named, any, any_mentioned })
    }

    /// What the engine says when these lines are gone, which must rise. An engine may refuse what
    /// is left, such as an empty file. Then it reports nothing.
    fn without(&self, gone: &[usize]) -> Result<Vec<Entry>, String> {
        if let Some(i) = gone.iter().find(|&&i| i >= self.len()) {
            return Err(format!("there is no line {}, only {}", i + 1, self.len()));
        }
        let kept: Vec<usize> = (0..self.len()).filter(|i| gone.binary_search(i).is_err()).collect();
        let mut file = kept.iter().map(|&i| self.raw[i]).collect::<Vec<_>>().join(&b'\n');
        // A last line without a line end may be half written. Deleting another must not mend it.
        let last_is_whole = self.whole_end || kept.last() != Some(&(self.len() - 1));
        if last_is_whole && !kept.is_empty() {
            file.push(b'\n');
        }
        let Ok(json) = self.engine.json(&file, false) else {
            return Ok(vec![]);
        };
        let answer = Answer::read(&json, false).and_then(|answer| same_lines(answer, kept.len()));
        let mut answer = answer.map_err(|error| match gone {
            [i] => format!("without line {}: {error}", i + 1),
            _ => format!("without {} lines: {error}", gone.len()),
        })?;
        let mut numbers = vec![0];
        numbers.extend(kept.iter().map(|i| i + 1));
        numbers.push(self.len() + 1);
        Ok(entries(&mut answer, &numbers))
    }

    /// Which entries did the untouched file not have? Each old one excuses only one, and together
    /// they excuse as many as they can. One that has not moved at all is excused first, then one that
    /// has moved at one end only: the open end of a report moves when any line before it goes.
    fn fresh(&self, shown: &[Entry]) -> Vec<bool> {
        if !self.rules.on(Rule::Old) {
            return vec![true; shown.len()];
        }
        let mut old: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for (at, entry) in self.known.iter().enumerate() {
            old.entry(self.kind(entry)).or_default().push(at);
        }
        // A long gap that has grown is news, even if its first number is the same.
        let holds = |old: &Entry, new: &Entry| match (old.absent.numbers, new.absent.numbers) {
            (Some(old), Some(new)) if self.rules.on(Rule::OldNumbers) => {
                old.0 <= new.0 && new.1 <= old.1
            }
            (old, new) => old.is_some() == new.is_some() || !self.rules.on(Rule::OldNumbers),
        };
        // The order of the rows in a table often means nothing.
        let may_move = self.sheet.is_some() && self.rules.on(Rule::OldRow);
        let overlap = |x: &Entry, y: &Entry| {
            let (from, to) = (x.place.0.max(y.place.0), x.place.1.min(y.place.1));
            from < to || !self.rules.on(Rule::OldPlace) || may_move
        };
        let excuses = |entry: &Entry| -> Vec<usize> {
            let same = old.get(&self.kind(entry)).into_iter().flatten().copied();
            let known =
                |&at: &usize| overlap(entry, &self.known[at]) && holds(&self.known[at], entry);
            same.filter(known).collect()
        };
        let mut order: Vec<(usize, usize, Vec<usize>)> = (shown.iter().enumerate())
            .map(|(at, entry)| {
                let excuses = excuses(entry);
                let moved = |&old: &usize| {
                    let ((from, to), old) = (entry.place, self.known[old].place);
                    usize::from(from != old.0) + usize::from(to != old.1)
                };
                (excuses.iter().map(moved).min().unwrap_or(2), at, excuses)
            })
            .collect();
        order.sort_unstable();
        let fits: Vec<Vec<usize>> = order.iter_mut().map(|x| std::mem::take(&mut x.2)).collect();
        let room = if self.rules.on(Rule::OldOnce) { 1 } else { usize::MAX };
        let excused = pair_off(&fits, &vec![room; self.known.len()]);
        let mut fresh = vec![true; shown.len()];
        for ((_, at, _), excuse) in order.iter().zip(excused) {
            fresh[*at] = excuse.is_none();
        }
        fresh
    }

    /// What an old report must have in common with a new one, beside its place.
    fn kind<'e>(&self, entry: &'e Entry) -> (Option<Label>, Option<&'e str>) {
        let text = entry.absent.name.text.as_str();
        let label = self.rules.on(Rule::OldLabel).then_some(entry.label);
        (label, self.rules.on(Rule::OldText).then_some(text))
    }

    fn says_missing(&self, label: Label) -> bool {
        match label {
            Label::Missing => true,
            Label::Unusual => !self.rules.on(Rule::Missing),
            Label::Edge => !self.rules.on(Rule::Edge),
        }
    }

    /// Does one of these new reports, not counted as missing, name the line?
    fn mentions<'e>(&self, mut new: impl Iterator<Item = &'e Entry>, i: usize) -> bool {
        let unusual = |entry: &Entry| entry.label == Label::Unusual;
        self.rules.on(Rule::Mentioned)
            && new.any(|entry| unusual(entry) && self.names(entry, i).is_some())
    }

    /// Does this report name line `i`, in its place?
    fn names(&self, entry: &Entry, i: usize) -> Option<Fit> {
        self.fit(entry, i).ok().filter(|fit| self.any_place(*fit) || self.holds(entry.place, i))
    }

    fn fit(&self, entry: &Entry, i: usize) -> Result<Fit, Rule> {
        if let Some(sheet) = &self.sheet {
            // Once a line is gone, the engine may take the rest for a log, and name no cells.
            let row = entry.absent.row.as_ref().ok_or(Rule::KeyClaimed)?;
            return table::fit(row, i, sheet, &self.rules);
        }
        fit(&entry.absent, &self.lines[i], &self.holders, &self.rules)
    }

    /// A row of a table is known by its key and step, and its place does not matter.
    fn any_place(&self, fit: Fit) -> bool {
        self.sheet.is_some() && fit.keyed && self.rules.on(Rule::KeyPlace)
    }

    /// In a run of equal lines nobody can tell which one went, so any place in the run will do.
    fn holds(&self, (from, to): (usize, usize), i: usize) -> bool {
        let (first, last) = self.runs[i];
        let in_run = first < last && from <= last && first <= to;
        (from < i + 1 && i + 1 < to)
            || (in_run && self.rules.on(Rule::EqualLines))
            || !self.rules.on(Rule::Place)
    }

    fn is_close(&self, entry: &Entry) -> bool {
        let width = match self.rules.on(Rule::Standing) {
            true => entry.width,
            false => entry.place.1 - entry.place.0 - 1,
        };
        width <= CLOSE || !self.rules.on(Rule::CloseWidth)
    }

    fn is_rebuilt(&self, fit: Fit, i: usize) -> bool {
        // Of a row the key and the step are enough, unless nor promised all of it.
        let is_enough = self.sheet.is_some()
            && self.rules.on(Rule::KeyEnough)
            && (self.mark(i) != b'r' || !self.rules.on(Rule::KeyWhole));
        fit.wrong == 0
            && (fit.unknown == 0 || is_enough || !self.rules.on(Rule::EveryWord))
            && (fit.names == 1 || !self.rules.on(Rule::OneName))
            && (fit.keyed || !self.rules.on(Rule::TotalVague))
    }

    /// Other lines, the same ones each time. A line equal to the deleted one and beside it is left
    /// out, because a right report fits it too. A very short file gives some lines twice.
    fn placebos(&self, i: usize) -> Vec<usize> {
        let same = |j: usize| match self.rules.on(Rule::PlaceboRun) {
            true => self.runs[j] == self.runs[i],
            false => i == j,
        };
        let mut others: Vec<usize> = (0..self.len()).filter(|&j| !same(j)).collect();
        let draws = PLACEBOS.min(others.len());
        for at in 0..draws {
            let left = (others.len() - at) as u64;
            let pick = at + (scramble((i * PLACEBOS + at) as u64) % left) as usize;
            others.swap(at, pick);
        }
        others.truncate(draws);
        others.iter().copied().cycle().take(PLACEBOS).collect()
    }
}

/// Turns a small number into a large one that looks random. The steps are those of SplitMix64.
fn scramble(seed: u64) -> u64 {
    let mut x = seed.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn same_lines(answer: Answer, lines: usize) -> Result<Answer, String> {
    if answer.lines == lines {
        return Ok(answer);
    }
    Err(format!("the engine counts {} lines in a file of {lines}", answer.lines))
}

/// Takes the absent lines out of an answer. `numbers` gives, for each line number of that file and
/// for its two ends, the number in the untouched file.
fn entries(answer: &mut Answer, numbers: &[usize]) -> Vec<Entry> {
    let reports = answer.reports.iter_mut();
    let mut all = vec![];
    for (report, of) in reports.enumerate() {
        for absent in std::mem::take(&mut of.absent) {
            let (from, to) = absent.place;
            let place = (numbers[from], numbers[to]);
            let (width, first, code) = (to - from - 1, all.is_empty(), of.code.clone());
            all.push(Entry { label: of.label, place, width, first, report, code, absent });
        }
    }
    all
}

fn runs(lines: &[Line]) -> Vec<(usize, usize)> {
    let mut first = 1;
    let mut runs = vec![];
    for run in lines.chunk_by(|x, y| x.text == y.text) {
        let last = first + run.len() - 1;
        runs.extend(run.iter().map(|_| (first, last)));
        first = last + 1;
    }
    runs
}
