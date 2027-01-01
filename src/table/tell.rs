//! What is said about a table: the rows that are missing, where they belong, and why.
//! docs/tables.md section 3, and docs/command.md section 6.

use alloc::borrow::ToOwned;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;
use core::cmp::Reverse;

use crate::hash::of_bytes;
use crate::learn;
use crate::tell::thousands;

use super::grid::{COLUMNS, Grid, Kind, LEAST_ROWS, NONE, is_share};
use super::read::{DAY, Unit, looks_like_date, written};
use super::totals::{Block, Split};
use super::{Analysis, Text};
use crate::sort::Sort;

/// Names listed before `and 5 more`.
pub const NAMES: usize = 5;
/// Letters of a column's name.
const LONGEST_NAME: usize = 40;

/// Bytes that are not UTF-8 are written as `\xe9`, so that two names never look the same.
fn string(bytes: &[u8]) -> String {
    let mut out = String::new();
    for chunk in bytes.utf8_chunks() {
        out.push_str(chunk.valid());
        chunk.invalid().iter().for_each(|byte| out.push_str(&format!("\\x{byte:02x}")));
    }
    out
}

/// `1 row`, `4,412 rows`.
pub fn rows_of(count: u64) -> String {
    count_of(count, "row")
}

pub fn count_of(count: u64, what: &str) -> String {
    let what = if count == 1 { what.to_owned() } else { plural(what) };
    format!("{} {what}", thousands(count))
}

/// Each character by itself. The library's own way also knows that a Greek sigma looks different at
/// the end of a word. That does not matter here, and the page would have to download it.
fn lower_case(text: &str) -> String {
    text.chars().flat_map(char::to_lowercase).collect()
}

/// The name of a column, for several of what it holds: `stores`, `countries`, `pairs of a and b`.
fn plural(name: &str) -> String {
    let lower = lower_case(name);
    let is_upper = name.len() > 1 && !name.chars().any(char::is_lowercase);
    match lower.strip_suffix('y') {
        Some(rest) if !rest.is_empty() && !rest.ends_with(['a', 'e', 'i', 'o', 'u']) => {
            format!("{}{}", &name[..name.len() - 1], if is_upper { "IES" } else { "ies" })
        }
        _ if ["ch", "sh", "x", "z"].iter().any(|end| lower.ends_with(end)) => {
            format!("{name}{}", if is_upper { "ES" } else { "es" })
        }
        _ if lower.ends_with('s') || !lower.ends_with(char::is_alphabetic) => name.to_owned(),
        _ => format!("{name}s"),
    }
}

/// How the key and the step are called.
pub struct Words {
    /// The names of the key columns, joined by "and".
    pub key: String,
    /// `day`, `hour` or the name of the column.
    pub step: String,
    pub step_name: String,
    /// The key has two columns.
    pub is_pair: bool,
}

impl Words {
    /// `48 stores`, `96 pairs of store and dept`.
    pub fn keys(&self, count: u64) -> String {
        match self.is_pair {
            true => format!("{} of {}", count_of(count, "pair"), self.key),
            false => count_of(count, &self.key),
        }
    }

    pub fn new(found: &Analysis, grid: &Grid) -> Words {
        let name = |&column: &usize| name_of(found, column);
        let names: Vec<String> = grid.keys.columns.iter().map(name).collect();
        let step_name = name(&grid.steps.column);
        let step = every(grid).map_or_else(
            || match grid.steps.unit {
                Unit::Whole => step_name.clone(),
                _ if grid.steps.values.iter().all(|step| step % DAY == 0) => "date".into(),
                _ => "time".into(),
            },
            String::from,
        );
        Words { is_pair: names.len() > 1, key: names.join(" and "), step, step_name }
    }
}

/// What a column is called. Nobody has to give it a name.
fn name_of(found: &Analysis, column: usize) -> String {
    let name = string(found.view.table.columns[column].name.text.trim_ascii());
    if name.is_empty() {
        return format!("column {}", column + 1);
    }
    // These stand in sentences that are never cut.
    match name.char_indices().nth(LONGEST_NAME) {
        Some((end, _)) => format!("{}...", &name[..end]),
        None => name,
    }
}

fn every(grid: &Grid) -> Option<&'static str> {
    const UNITS: [(i64, &str); 4] =
        [(DAY, "day"), (7 * DAY, "week"), (3600, "hour"), (60, "minute")];
    match grid.steps.unit {
        Unit::Month => Some("month"),
        Unit::Whole => None,
        Unit::Date => UNITS.into_iter().find(|unit| unit.0 == grid.size).map(|unit| unit.1),
    }
}

/// The codes of everything that could be reported.
pub struct Codes {
    pub grid: Option<String>,
    pub totals: Option<String>,
    pub numberings: Vec<String>,
}

impl Codes {
    pub fn new(found: &Analysis, numberings: &[Numbering]) -> Codes {
        let names = |start: &[u8], columns: &[usize]| {
            let mut text = start.to_vec();
            let all = &found.view.table.columns;
            for &column in columns {
                let name = &all[column].name.text;
                text.extend_from_slice(name);
                // Another column may have the same name.
                let same = all[..column].iter().filter(|other| other.name.text == *name).count();
                text.extend((0..same).map(|_| b'\r'));
                text.push(b'\n');
            }
            of_bytes(&text)
        };
        let grid = found
            .grid
            .as_ref()
            .map(|grid| names(b"", &[&grid.keys.columns[..], &[grid.steps.column]].concat()));
        let totals = found.totals.as_ref().map(|totals| names(b"\ntotal ", &totals.columns));
        let numbers = numberings.iter().map(|x| names(b"\nrunning number ", &[x.column]));
        let all: Vec<u64> = grid.into_iter().chain(totals).chain(numbers).collect();
        let mut codes = learn::codes(all.into_iter()).into_iter();
        Codes {
            grid: grid.and_then(|_| codes.next()),
            totals: totals.and_then(|_| codes.next()),
            numberings: codes.collect(),
        }
    }
}

/// What the first lines of the screen say, and the JSON in `table`.
pub struct Shape {
    pub separator: u8,
    pub columns: Vec<String>,
    /// The same for a sentence: short, and never without a name.
    pub names: Vec<String>,
    pub rows: u64,
    /// First and last line of each row with the wrong number of cells.
    pub unread: Vec<(u32, u32)>,
    /// What nor could not make use of.
    pub notes: Vec<String>,
    pub grid: Option<Summary>,
}

pub struct Summary {
    pub key_names: Vec<String>,
    pub step_name: String,
    pub words: Words,
    pub every: Option<&'static str>,
    pub one_row: bool,
    pub keys: u64,
    pub steps: u64,
    /// The cells of the judged keys that have a row, and all that should.
    pub held: u64,
    pub of: u64,
    /// The first and the last step, as the file writes them, if they are times.
    pub span: Option<(String, String)>,
    /// Keys that are not judged, and those that stop before the last step, with their last one.
    pub irregular: Vec<String>,
    pub stopped: Vec<(String, String)>,
}

impl Shape {
    pub fn new(found: &Analysis) -> Shape {
        let table = found.view.table;
        Shape {
            separator: table.separator,
            columns: table.columns.iter().map(|column| string(&column.name.text)).collect(),
            names: (0..table.columns.len()).map(|column| name_of(found, column)).collect(),
            rows: (table.rows.len() + table.unread.len()) as u64,
            unread: table.unread.iter().map(|span| (span.first, span.last)).collect(),
            notes: if found.grid.is_none() { notes(found) } else { Vec::new() },
            grid: found.grid.as_ref().map(|grid| Summary::new(found, grid)),
        }
    }
}

/// Dates that nor does not read.
fn notes(found: &Analysis) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(columns) = found.view.spread {
        let [year, month, day] = columns.map(|column| name_of(found, column));
        out.push(format!(
            "The date is spread over the columns {year}, {month} and {day}. nor does not read that."
        ));
    }
    for (at, column) in found.view.table.columns.iter().enumerate() {
        if matches!(found.view.roles[at].kind, Kind::Step(Unit::Date | Unit::Month)) {
            continue;
        }
        let count = &found.view.facts[at].count;
        let here = column.values.iter().zip(count).filter(|(_, count)| **count > 0);
        let dates = here.filter(|(value, _)| looks_like_date(&value.text));
        let (mut rows, mut example) = (0, None);
        for (value, count) in dates {
            rows += u64::from(*count);
            example = example.or(Some(value));
        }
        let all = found.view.rows.len() as u64;
        if let Some(example) = example.filter(|_| is_share(rows, all, 990)) {
            out.push(format!(
                "{} looks like dates, but nor reads only dates like 2026-12-31, and not {}.",
                name_of(found, at),
                string(example.text.trim_ascii())
            ));
        }
    }
    out
}

impl Summary {
    fn new(found: &Analysis, grid: &Grid) -> Summary {
        // As in the list of all columns.
        let raw = |&column: &usize| string(&found.view.table.columns[column].name.text);
        let writer = Writer::new(found, grid);
        let last = (0..grid.steps.values.len() as u32).rev().find(|&at| grid.is_expected(at));
        let (mut irregular, mut stopped) = (Vec::new(), Vec::new());
        let mut held = 0;
        for (id, key) in (0..).zip(&grid.of_key) {
            if !key.is_regular {
                irregular.push(writer.key_text(id));
                continue;
            }
            held += u64::from(key.has);
            if last.is_some_and(|last| key.last < last) {
                let step = grid.steps.values[key.last as usize];
                stopped.push((writer.key_text(id), string(&writer.step(step))));
            }
        }
        let told = if grid.nobody_is_told() { grid.absent_for_all() } else { 0 };
        let ends = grid.steps.values.first().zip(grid.steps.values.last());
        let ends = ends.filter(|_| grid.steps.unit != Unit::Whole);
        Summary {
            key_names: grid.keys.columns.iter().map(raw).collect(),
            step_name: raw(&grid.steps.column),
            words: Words::new(found, grid),
            every: every(grid),
            one_row: grid.one_row,
            keys: grid.keys.examples.len() as u64,
            steps: grid.expected() + told,
            held,
            of: held + grid.holes.len() as u64,
            span: ends.map(|(from, to)| (string(&writer.step(*from)), string(&writer.step(*to)))),
            irregular,
            stopped,
        }
    }
}

/// A missing row, or a stretch of steps that nobody has.
pub struct Entry {
    /// What is known of each cell: as it would stand in the file, and as it is meant.
    pub cells: Vec<Option<[Vec<u8>; 2]>>,
    /// It belongs after the first line and before the second.
    pub place: (u32, u32),
    /// For a stretch: how many steps, and the last one.
    pub stretch: Option<(u64, String)>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    Holes,
    Stretches,
    Totals,
    Numbers,
}

pub struct Finding {
    pub code: String,
    pub form: Form,
    /// Otherwise it is unusual.
    pub is_missing: bool,
    /// The columns that say which row is meant, counted from 0.
    pub by: Vec<usize>,
    pub count: u64,
    pub held: u64,
    pub of: u64,
    pub why: String,
    pub entries: Vec<Entry>,
    /// The lines on either side of the first entry, or 0.
    pub shown: [u32; 2],
    /// Everything but the first entry in short, and everything at all.
    pub also: Vec<String>,
    pub all: Vec<String>,
    /// More sentences: a day on which many are missing, or what a total says.
    pub remarks: Vec<String>,
}

pub fn findings(
    found: &Analysis,
    numberings: &[Numbering],
    codes: &Codes,
    of_blocks: &[Vec<(u32, i64)>],
    lines: u32,
) -> Vec<Finding> {
    let mut out = Vec::new();
    if let (Some(grid), Some(code)) = (&found.grid, &codes.grid) {
        let writer = Writer::new(found, grid);
        out.extend(writer.holes(code, of_blocks, lines));
        out.extend(writer.stretches(code, lines));
    }
    if let Some(code) = &codes.totals {
        out.extend(totals(found, code, of_blocks));
    }
    for (numbering, code) in numberings.iter().zip(&codes.numberings) {
        out.push(numbering.finding(found, code, lines));
    }
    // What is missing comes first.
    out.order_stably_by_key(|finding| !finding.is_missing);
    out
}

/// Writes keys and steps as the file does, and finds their places in it.
struct Writer<'f, 't, 'a> {
    found: &'f Analysis<'t, 'a>,
    grid: &'f Grid,
    words: Words,
    /// For each step, the first row that has it. For each of the grid's cells too.
    with_step: Vec<u32>,
    with_cell: Vec<u32>,
    /// The last row of each cell.
    last_with_cell: Vec<u32>,
    /// For one step that lacks keys, and each other one that was asked: for each position in the block of
    /// the other, the nearest row further up whose key has the first step too.
    witnesses: RefCell<(u32, BTreeMap<u32, Vec<u32>>)>,
    /// The rows are sorted into blocks of one step, or of one key.
    is_by_step: bool,
}

impl<'f, 't, 'a> Writer<'f, 't, 'a> {
    fn new(found: &'f Analysis<'t, 'a>, grid: &'f Grid) -> Self {
        let mut with_step = vec![NONE; grid.steps.values.len()];
        let mut with_cell = vec![NONE; grid.cells.len()];
        let mut last_with_cell = vec![0; grid.cells.len()];
        let mut changes = 0;
        let mut last = NONE;
        for (at, (&key, &step)) in grid.keys.ids.iter().zip(&grid.steps.ids).enumerate() {
            if step == NONE {
                continue;
            }
            let row = found.view.rows[at];
            let cell = u64::from(key) << 32 | u64::from(step);
            if let Ok(cell) = grid.cells.binary_search(&cell) {
                with_cell[cell] = with_cell[cell].min(row);
                last_with_cell[cell] = row;
            }
            with_step[step as usize] = with_step[step as usize].min(row);
            changes += usize::from(step != last);
            last = step;
        }
        let is_by_step = changes == grid.steps.values.len() && !grid.keys.columns.is_empty();
        let words = Words::new(found, grid);
        let witnesses = RefCell::new((NONE, BTreeMap::new()));
        Writer { found, grid, words, with_step, with_cell, last_with_cell, witnesses, is_by_step }
    }

    /// How the file writes this step. If no row has it, like the one before it.
    fn step(&self, step: i64) -> Vec<u8> {
        let values = &self.grid.steps.values;
        let (at, is_there) = match values.binary_search(&step) {
            Ok(at) => (at, true),
            Err(at) => (at.saturating_sub(1), false),
        };
        let text = self.cell_text(self.with_step[at], self.grid.steps.column);
        let text = text.trim_ascii();
        if is_there { text.to_vec() } else { written(self.grid.steps.unit, step, text) }
    }

    fn cell_text(&self, row: u32, column: usize) -> &'t Text<'a> {
        let column = &self.found.view.table.columns[column];
        &column.values[column.ids[row as usize] as usize].text
    }

    /// `107`, or `107, 4` for two columns.
    fn key_text(&self, key: u32) -> String {
        let row = self.grid.keys.examples[key as usize];
        let text = |&column: &usize| {
            let text = string(self.cell_text(row, column));
            if text.trim().is_empty() { "(blank)".into() } else { text }
        };
        self.grid.keys.columns.iter().map(text).collect::<Vec<String>>().join(", ")
    }

    /// `store 107, dept 4`.
    fn key_named(&self, key: u32) -> String {
        let row = self.grid.keys.examples[key as usize];
        let text = |&column: &usize| {
            let (name, text) = (name_of(self.found, column), string(self.cell_text(row, column)));
            // `shop 3` needs no "shop" before it.
            let is_said = lower_case(&text).starts_with(&lower_case(&name));
            if is_said { text } else { format!("{name} {text}") }
        };
        self.grid.keys.columns.iter().map(text).collect::<Vec<String>>().join(", ")
    }

    fn hole(&self, (key, step): (u32, i64), lines: u32) -> Entry {
        let columns = &self.found.view.table.columns;
        let mut cells = vec![None; columns.len()];
        let row = self.grid.keys.examples[key as usize] as usize;
        for &column in &self.grid.keys.columns {
            let value = &columns[column].values[columns[column].ids[row] as usize];
            cells[column] = Some([value.raw.to_vec(), value.text.to_vec()]);
        }
        cells[self.grid.steps.column] = Some(self.step_cell(step));
        Entry { cells, place: self.place(key, step, lines), stretch: None }
    }

    /// With quotes, if the file writes its steps in them.
    fn step_cell(&self, step: i64) -> [Vec<u8>; 2] {
        let text = self.step(step);
        let column = &self.found.view.table.columns[self.grid.steps.column];
        let is_quoted = column.values.first().is_some_and(|value| value.raw.starts_with(b"\""));
        [if is_quoted { [b"\"", &text[..], b"\""].concat() } else { text.clone() }, text]
    }

    /// The row of a key at the nearest step before this one, or after it.
    fn beside(&self, key: u32, step: i64) -> [Option<u32>; 2] {
        let of_key = &self.grid.of_key[key as usize];
        let cells = &self.grid.cells[of_key.from..of_key.to];
        let values = &self.grid.steps.values;
        let after = cells.partition_point(|&cell| values[cell as u32 as usize] <= step);
        let row = |at: usize| (at < cells.len()).then(|| self.with_cell[of_key.from + at]);
        [after.checked_sub(1).and_then(row), row(after)]
    }

    fn place(&self, key: u32, step: i64, lines: u32) -> (u32, u32) {
        let spans = &self.found.view.table.rows;
        let whole = (0, lines + 1);
        let between = |left: u32, right: u32| {
            let (left, right) = (left.min(right), left.max(right));
            let place = (spans[left as usize].last, spans[right as usize].first);
            if place.0 < place.1 { place } else { whole }
        };
        let [before, after] = self.beside(key, step);
        let at = self.grid.steps.values.binary_search(&step);
        match at {
            Ok(at) if self.is_by_step => {
                // The keys stand in the same order on most days, so look who is before this one on
                // the day before.
                for other in [before, after].into_iter().flatten() {
                    let Some(left) = self.witness(key, at as u32, other) else { continue };
                    let right = spans.get(left as usize + 1).map_or(lines + 1, |x| x.first);
                    let left = spans[left as usize].last;
                    return if left < right { (left, right) } else { whole };
                }
                let first = self.with_step[at];
                let position = self.found.at[first as usize] as usize;
                let left =
                    position.checked_sub(1).map(|at| spans[self.found.view.rows[at] as usize].last);
                // Before the first row stands the header.
                let first = spans[first as usize].first;
                (left.unwrap_or(first - 1), first)
            }
            Err(at) if self.is_by_step && at > 0 && at < self.with_step.len() => {
                // The last row of one block and the first of the next, whichever comes first.
                let [low, high] = [at - 1, at].map(|at| self.with_step[at]);
                let next = self.found.at[low.max(high) as usize] as usize;
                between(self.found.view.rows[next - 1], self.found.view.rows[next])
            }
            _ => match (before, after) {
                (Some(before), Some(after)) => between(before, after),
                _ => whole,
            },
        }
    }

    /// On the day of the row `other`, which key stands above this one and has the step `at` too? Its last
    /// row there.
    fn witness(&self, key: u32, at: u32, other: u32) -> Option<u32> {
        let steps = &self.grid.steps.ids;
        let position = self.found.at[other as usize] as usize;
        debug_assert_eq!(self.grid.keys.ids[position], key);
        let day = steps[position];
        let start = self.found.at[self.with_step[day as usize] as usize] as usize;
        let mut known = self.witnesses.borrow_mut();
        if known.0 != at {
            *known = (at, BTreeMap::new());
        }
        let block = known.1.entry(day).or_insert_with(|| {
            let mut last = NONE;
            // A row whose step cannot be read does not end the day.
            let is_in = |step: u32| step == day || step == NONE;
            let block = (start..steps.len()).take_while(|&next| is_in(steps[next]));
            let witness = |next: usize| {
                let before = last;
                let cell = u64::from(self.grid.keys.ids[next]) << 32 | u64::from(at);
                if let Ok(cell) = self.grid.cells.binary_search(&cell) {
                    last = self.last_with_cell[cell];
                }
                before
            };
            block.map(witness).collect()
        });
        // A day may also stand in two places. The rows of the second have no witness.
        block.get(position - start).copied().filter(|&row| row != NONE)
    }

    fn by(&self) -> Vec<usize> {
        [&self.grid.keys.columns[..], &[self.grid.steps.column]].concat()
    }

    /// The rows that are missing from the grid.
    fn holes(&self, code: &str, of_blocks: &[Vec<(u32, i64)>], lines: u32) -> Option<Finding> {
        let grid = self.grid;
        // Step by step: that way each block of rows is gone through once.
        let mut order = grid.holes.clone();
        order.order_by_key(|&(key, step)| (step, key));
        let mut holes: Vec<(Entry, (u32, i64))> =
            order.iter().map(|&hole| (self.hole(hole, lines), hole)).collect();
        holes.order_stably_by_key(|(entry, (key, step))| (entry.place, *step, *key));
        if holes.is_empty() {
            return None;
        }
        let mut remarks = Vec::new();
        if let Some(totals) = &self.found.totals {
            let mut position: BTreeMap<(u32, i64), usize> = BTreeMap::new();
            for (at, hole) in (0..).zip(&holes) {
                position.insert(hole.1, at);
            }
            for (block, of_block) in totals.blocks.iter().zip(of_blocks) {
                if !block.is_short() || of_block.is_empty() {
                    continue;
                }
                let line = self.found.view.table.rows[block.total as usize].first;
                if let [only] = of_block[..] {
                    let Some(&at) = position.get(&only) else { continue };
                    for (&column, lack) in totals.columns.iter().zip(&block.lacks) {
                        if let Some(lack) = lack.filter(|_| holes[at].0.cells[column].is_none()) {
                            holes[at].0.cells[column] =
                                Some(number_cell(self.found, block, column, lack));
                        }
                    }
                    let (key, step) = only;
                    remarks.push(match at {
                        0 => format!("Its numbers are what the total in line {line} has more than the rows above it."),
                        _ => format!(
                            "{}, {}: {}, by the total in line {line}.",
                            self.key_named(key),
                            string(&self.step(step)),
                            amounts(self.found, totals, block)
                        ),
                    });
                } else {
                    let count = rows_of(of_block.len() as u64);
                    let amounts = amounts(self.found, totals, block);
                    remarks.push(format!(
                        "The total in line {line}: the {count} missing above it have {amounts}."
                    ));
                }
            }
        }
        remarks.truncate(NAMES);
        let judged = || grid.of_key.iter().filter(|key| key.is_regular);
        let held: u64 = judged().map(|key| u64::from(key.has)).sum();
        let of = held + holes.len() as u64;
        let told = if grid.nobody_is_told() { grid.absent_for_all() } else { 0 };
        let steps = grid.expected() + told;
        let plenty = format!("{} of {}", thousands(held), thousands(of));
        let step = &self.words.step;
        let why = if grid.keys.columns.is_empty() {
            format!("{plenty} {} have a row.", plural(step))
        } else {
            let keys = self.words.keys(grid.regular);
            let a_row = if grid.one_row { "a row" } else { "at least one row" };
            let ends = judged().map(|key| (key.first, key.last));
            let is_whole = ends.clone().min() == ends.clone().max();
            if is_whole {
                let steps = count_of(steps, step);
                format!("{keys} each have {a_row} for nearly all {steps}: {plenty}.")
            } else {
                format!(
                    "{keys} each have {a_row} for nearly every {step} from their first to their last: {plenty}."
                )
            }
        };
        if let Some(most) = self.most_at_once() {
            remarks.insert(0, most);
        }
        let of_all: Vec<(u32, i64)> = holes.iter().map(|hole| hole.1).collect();
        let entries: Vec<Entry> = holes.into_iter().map(|hole| hole.0).collect();
        let (left, right) = entries[0].place;
        Some(Finding {
            code: code.into(),
            form: Form::Holes,
            is_missing: grid.one_row,
            by: self.by(),
            count: of_all.len() as u64,
            held,
            of,
            why,
            entries,
            // If nobody knows where it belongs, no line stands beside it.
            shown: if left == 0 { [0, 0] } else { [left, if right > lines { 0 } else { right }] },
            also: self.listed(&of_all[1..]),
            all: self.listed(&of_all),
            remarks,
        })
    }

    fn most_at_once(&self) -> Option<String> {
        let mut of_step: BTreeMap<i64, u64> = BTreeMap::new();
        self.grid.holes.iter().for_each(|hole| *of_step.entry(hole.1).or_default() += 1);
        let (step, most) =
            of_step.into_iter().max_by_key(|&(step, count)| (count, Reverse(step)))?;
        let is_many = most >= 3 && 4 * most >= self.grid.regular;
        let step = string(&self.step(step));
        is_many.then(|| {
            format!(
                "Most at once: {step}, {} of {} judged.",
                thousands(most),
                thousands(self.grid.regular)
            )
        })
    }

    /// One line for each key and range of steps, or for each step if that takes fewer.
    fn listed(&self, holes: &[(u32, i64)]) -> Vec<String> {
        let grid = self.grid;
        let count = |count: u64| match count {
            1 => String::new(),
            count => format!("   ({})", rows_of(count)),
        };
        let mut axis: Vec<i64> = (0..)
            .zip(&grid.steps.values)
            .filter(|(at, _)| grid.is_expected(*at))
            .map(|(_, step)| *step)
            .collect();
        if grid.nobody_is_told() {
            let steps = grid.nobody.iter();
            axis.extend(
                steps.flat_map(|x| (0..x.count as i64).map(|nth| x.first + nth * grid.size)),
            );
            axis.order();
        }
        let position = |step: i64| axis.partition_point(|&other| other < step);
        let mut by_key = holes.to_vec();
        by_key.order();
        let follows = |a: &(u32, i64), b: &(u32, i64)| {
            let key = &grid.of_key[a.0 as usize];
            let between = &axis[position(a.1) + 1..position(b.1).max(position(a.1) + 1)];
            a.0 == b.0 && between.iter().all(|&step| !grid.is_open(key, step))
        };
        let ranges: Vec<&[(u32, i64)]> = by_key.chunk_by(follows).collect();
        let mut by_step: BTreeMap<i64, Vec<u32>> = BTreeMap::new();
        holes.iter().for_each(|&(key, step)| by_step.entry(step).or_default().push(key));
        if ranges.len() <= by_step.len() || grid.keys.columns.is_empty() {
            let line = |range: &[(u32, i64)]| {
                let steps = self.range(range[0].1, range[range.len() - 1].1);
                let key = self.key_named(range[0].0);
                let comma = if key.is_empty() { "" } else { ", " };
                format!("{key}{comma}{steps}{}", count(range.len() as u64))
            };
            return ranges.into_iter().map(line).collect();
        }
        let line = |(step, mut keys): (i64, Vec<u32>)| {
            keys.order();
            let many = count(keys.len() as u64);
            format!("{}, {}{many}", string(&self.step(step)), self.several(&keys))
        };
        by_step.into_iter().map(line).collect()
    }

    /// `hr 0 to 11`, `shop a, b, c and 4 more`.
    fn several(&self, keys: &[u32]) -> String {
        if keys.len() as u64 == self.grid.regular && keys.len() > NAMES {
            return format!("all {}", self.words.keys(keys.len() as u64));
        }
        let texts: Vec<String> = keys.iter().map(|&key| self.key_text(key)).collect();
        // As the file writes them, but `006, 007, 008` is shorter as a range.
        let is_even = texts.iter().all(|text| text.len() == texts[0].len());
        let number = |text: &String| {
            let number: i64 = text.parse().ok()?;
            (is_even || number.to_string() == *text).then(|| (number, text.clone()))
        };
        let numbers: Option<Vec<(i64, String)>> = texts.iter().map(number).collect();
        let parts: Vec<String> = match numbers {
            Some(mut numbers) => {
                numbers.order();
                let runs = numbers.chunk_by(|a, b| a.0.checked_add(1) == Some(b.0));
                runs.map(|run| match run {
                    [one] => one.1.clone(),
                    [one, two] => format!("{}, {}", one.1, two.1),
                    [first, .., last] => format!("{} to {}", first.1, last.1),
                    [] => String::new(),
                })
                .collect()
            }
            None => texts,
        };
        let mark = if self.grid.keys.columns.len() > 1 { "; " } else { ", " };
        let name = &self.words.key;
        let is_said = lower_case(&parts[0]).starts_with(&lower_case(name));
        let names = named(&parts, mark);
        if is_said { names } else { format!("{name} {names}") }
    }

    fn range(&self, first: i64, last: i64) -> String {
        let [from, to] = [first, last].map(|step| string(&self.step(step)));
        if first == last {
            return from;
        }
        // On one day only the time differs.
        let is_same_day = self.grid.steps.unit == Unit::Date && from.is_ascii() && to.is_ascii();
        match is_same_day && to.len() > 11 && from.get(..10) == to.get(..10) {
            true => format!("{from} to {}", &to[11..]),
            false => format!("{from} to {to}"),
        }
    }

    /// Steps that nobody has, if they are too many to be called missing.
    fn stretches(&self, code: &str, lines: u32) -> Option<Finding> {
        let grid = self.grid;
        if grid.nobody_is_told() || grid.nobody.is_empty() {
            return None;
        }
        let count = grid.absent_for_all();
        let steps = |count: u64| count_of(count, &self.words.step);
        let all = grid.nobody.iter().map(|stretch| {
            let count = if stretch.count > 1 {
                format!("   ({})", steps(stretch.count))
            } else {
                String::new()
            };
            format!("{}{count}", self.range(stretch.first, stretch.last))
        });
        let entry = |stretch: &super::grid::Stretch| {
            let mut cells = vec![None; self.found.view.table.columns.len()];
            cells[grid.steps.column] = Some(self.step_cell(stretch.first));
            let until = string(&self.step(stretch.last));
            Entry { cells, place: (0, lines + 1), stretch: Some((stretch.count, until)) }
        };
        let of = grid.expected() + count;
        Some(Finding {
            code: code.into(),
            form: Form::Stretches,
            is_missing: false,
            by: self.by(),
            count,
            held: grid.expected(),
            of,
            why: format!(
                "no {} has a row for {} of {}.",
                self.words.key,
                thousands(count),
                steps(of)
            ),
            entries: grid.nobody.iter().map(entry).collect(),
            shown: [0, 0],
            also: Vec::new(),
            all: all.collect(),
            remarks: Vec::new(),
        })
    }
}

/// At most five names, then how many more.
pub fn named(names: &[String], mark: &str) -> String {
    let more = names.len().saturating_sub(NAMES);
    // `and 1 more` is as long as the name.
    if more <= 1 {
        return names.join(mark);
    }
    format!("{} and {} more", names[..NAMES].join(mark), thousands(more as u64))
}

/// With quotes, if the total is in quotes.
fn number_cell(
    found: &Analysis,
    block: &Block,
    column: usize,
    amount: super::Decimal,
) -> [Vec<u8>; 2] {
    let column = &found.view.table.columns[column];
    let total = &column.values[column.ids[block.total as usize] as usize];
    let text = amount.written();
    let is_quoted = total.raw.starts_with(b"\"");
    [if is_quoted { [b"\"", &text[..], b"\""].concat() } else { text.clone() }, text]
}

/// `units 12, revenue 455.10`, without signs.
fn amounts(found: &Analysis, totals: &super::Totals, block: &Block) -> String {
    let lacks = totals.columns.iter().zip(&block.lacks);
    let lacks = lacks.filter_map(|(&column, lack)| Some((column, lack.filter(|x| !x.is_zero())?)));
    let text = |(column, lack): (usize, super::Decimal)| {
        let amount = if lack.mantissa < 0 { lack.negative() } else { lack };
        format!("{} {}", name_of(found, column), string(&amount.written()))
    };
    lacks.map(text).collect::<Vec<String>>().join(", ")
}

/// Totals that do not match the rows above them, where no hole explains it.
fn totals(found: &Analysis, code: &str, of_blocks: &[Vec<(u32, i64)>]) -> Option<Finding> {
    let totals = found.totals.as_ref()?;
    let rows = &found.view.table.rows;
    let line = |row: u32| rows[row as usize].first;
    let short = totals.blocks.iter().zip(of_blocks);
    let short = short.filter(|(block, holes)| block.is_short() && holes.is_empty());
    let number = |row: u32, column: usize| found.number(row, column);
    let short: Vec<(&Block, Option<Split>)> =
        short.map(|(block, _)| (block, block.split(number, &totals.columns))).collect();
    let (first, split) = short.first()?;
    let entry = |(block, split): &(&Block, Option<Split>)| {
        let mut cells = vec![None; found.view.table.columns.len()];
        for (nth, &column) in totals.columns.iter().enumerate() {
            // A column that does add up says that the row has a zero there, or that it is another
            // matter altogether.
            let amount = match split {
                Some(split) => Some(split.amounts[nth]),
                None => block.lacks[nth].filter(|lack| !lack.is_zero()),
            };
            cells[column] = amount.map(|amount| number_cell(found, block, column, amount));
        }
        let (from, to) = match split {
            Some(Split { between: [before, after], .. }) => {
                (line(block.rows[*before]), line(block.rows[*after]))
            }
            // Anywhere below the total before, or below the header.
            None => (
                block.after.map_or(found.view.table.header, |row| rows[row as usize].last),
                line(block.total),
            ),
        };
        // Two rows may stand on one line.
        Entry { cells, place: (from, to.max(from + 1)), stretch: None }
    };
    let what = |(block, split): &(&Block, Option<Split>)| {
        let above = line(block.total);
        match split {
            Some(Split { between: [before, _], .. }) => {
                let [from, to] = [0, *before].map(|at| line(block.rows[at]));
                format!(
                    "the rows from line {from} to {to} have no total. They add up to {}",
                    amounts(found, totals, block)
                )
            }
            None => {
                let count = rows_of(block.rows.len() as u64);
                let is_less = |x: &super::Decimal| x.mantissa < 0;
                let word =
                    if block.lacks.iter().flatten().any(is_less) { "differ by" } else { "lack" };
                format!(
                    "the total in line {above} is not the sum of the {count} above it. They {word} {}",
                    amounts(found, totals, block)
                )
            }
        }
    };
    let (held, of) = (totals.blocks.len() - short.len(), totals.blocks.len());
    let (held, of) = (held as u64, of as u64);
    Some(Finding {
        code: code.into(),
        form: Form::Totals,
        is_missing: true,
        by: Vec::new(),
        count: short.len() as u64,
        held,
        of,
        why: format!(
            "{}. {} of {} totals are right.",
            what(&short[0]),
            thousands(held),
            thousands(of)
        ),
        entries: short.iter().map(entry).collect(),
        shown: match split {
            Some(split) => split.between.map(|at| line(first.rows[at])),
            None => [first.rows.last().map_or(0, |&row| line(row)), line(first.total)],
        },
        also: short.iter().skip(1).map(what).collect(),
        all: short.iter().map(what).collect(),
        remarks: Vec::new(),
    })
}

/// A column of running numbers with gaps.
pub struct Numbering {
    pub column: usize,
    /// Each number once, with the first row it stands in.
    numbers: Vec<(i64, u32)>,
    absent: Vec<i64>,
}

impl Numbering {
    /// Whole numbers, nearly all different, that use nearly every number between the smallest and
    /// the largest.
    pub fn find(found: &Analysis) -> Vec<Numbering> {
        let view = &found.view;
        let all = view.rows.len();
        let is_used = |column: usize| {
            let uses =
                |grid: &Grid| grid.steps.column == column || grid.keys.columns.contains(&column);
            found.grid.as_ref().is_some_and(uses)
        };
        if all < LEAST_ROWS {
            return Vec::new();
        }
        let whole = view.roles.iter().enumerate();
        let whole =
            whole.filter(|(at, role)| role.kind == Kind::Step(Unit::Whole) && !is_used(*at));
        let find = |(column, _): (usize, _)| {
            let values = &view.table.columns[column];
            let steps: Vec<Option<i64>> =
                (0..values.values.len() as u32).map(|id| values.step(id, Unit::Whole)).collect();
            let number = |&row: &u32| Some((steps[values.ids[row as usize] as usize]?, row));
            let mut numbers: Vec<(i64, u32)> = view.rows.iter().filter_map(number).collect();
            numbers.order();
            numbers.dedup_by_key(|number| number.0);
            let (first, last) = (numbers.first()?.0, numbers.last()?.0);
            let range = (last - first) as u64 + 1;
            let has = numbers.len() as u64;
            if !is_share(has, all as u64, 995) || !is_share(has, range, 950) || has == range {
                return None;
            }
            let gaps = numbers.windows(2).flat_map(|pair| pair[0].0 + 1..pair[1].0);
            Some(Numbering { column, absent: gaps.collect(), numbers })
        };
        // A file can have thousands of columns.
        whole.take(COLUMNS).filter_map(find).collect()
    }

    fn finding(&self, found: &Analysis, code: &str, lines: u32) -> Finding {
        let table = found.view.table;
        let column = &table.columns[self.column];
        let entry = |&number: &i64| {
            let after = self.numbers.partition_point(|known| known.0 < number);
            let [low, high] = [after - 1, after].map(|at| self.numbers[at].1 as usize);
            let (left, right) = (table.rows[low.min(high)].last, table.rows[low.max(high)].first);
            let like = &column.values[column.ids[low] as usize].text;
            let text = written(Unit::Whole, number, like);
            let mut cells = vec![None; table.columns.len()];
            cells[self.column] = Some([text.clone(), text]);
            let place = if left < right { (left, right) } else { (0, lines + 1) };
            Entry { cells, place, stretch: None }
        };
        let count = self.absent.len() as u64;
        let shown: Vec<String> = self.absent.iter().take(NAMES).map(i64::to_string).collect();
        let dots = if self.absent.len() > NAMES { ", ..." } else { "" };
        let name = name_of(found, self.column);
        let numbers =
            if count == 1 { "1 number".into() } else { format!("{} numbers", thousands(count)) };
        let text = format!("{name} skips {numbers}: {}{dots}", shown.join(", "));
        let has = self.numbers.len() as u64;
        Finding {
            code: code.into(),
            form: Form::Numbers,
            is_missing: false,
            by: vec![self.column],
            count,
            held: has,
            of: has + count,
            why: format!("{} of {} numbers are there.", thousands(has), thousands(has + count)),
            entries: self.absent.iter().map(entry).collect(),
            shown: [0, 0],
            also: vec![text],
            all: self.absent.iter().map(i64::to_string).collect(),
            remarks: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_of_them() {
        for (one, many) in [
            ("store", "stores"),
            ("day", "days"),
            ("country", "countries"),
            ("COUNTRY", "COUNTRIES"),
            ("Store ID", "Store IDs"),
            ("address", "address"),
            ("Branch", "Branches"),
            ("BOX", "BOXES"),
            ("x_2", "x_2"),
        ] {
            assert_eq!(plural(one), many);
        }
        assert_eq!(count_of(1, "country"), "1 country");
    }

    #[test]
    fn a_long_list_is_cut() {
        let names: Vec<String> = ["a", "b", "c", "d", "e", "f", "g"].map(String::from).to_vec();
        assert_eq!(named(&names[..6], ", "), "a, b, c, d, e, f");
        assert_eq!(named(&names, ", "), "a, b, c, d, e and 2 more");
    }
}
