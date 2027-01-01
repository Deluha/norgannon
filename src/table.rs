//! Missing rows in a CSV. In a table every row is of the same kind, so the neighbours of a row say
//! nothing. What says something is that every shop has a row for nearly every day.
//! docs/tables.md has the rules.

pub mod audit;
pub mod grid;
pub mod read;
pub mod tell;
#[cfg(test)]
mod tests;
pub mod totals;

use alloc::borrow::Cow;
use alloc::string::String;
use alloc::vec::Vec;

use crate::Part;
use crate::audit::Promise;
use crate::hash::{Map, Seed};
use crate::sort::Sort;
use crate::whole::{TRIED, Tried};

use audit::Fate;
use grid::{Grid, NONE, View};
use read::{Decimal, Table, Unit};
use tell::{Finding, Numbering, Shape};
use totals::{Block, Totals};

/// Every row of one day deleted: for that everything is worked out anew. That is done so many times
/// that about so many cells are looked at, but at least a few times. A try of one choice of columns
/// costs as much as so many cells of each row.
const WORK: u64 = 400_000_000;
const CHOICE: u64 = 3;
const LEAST_TRIED: u64 = 4;

/// What nor found in some rows of a table.
pub struct Analysis<'t, 'a> {
    /// The rows without the totals.
    pub view: View<'t, 'a>,
    /// For each row of the table, its position in `view.rows`.
    pub at: Vec<u32>,
    pub totals: Option<Totals>,
    /// One row less could turn other rows into totals.
    pub is_close: bool,
    pub grid: Option<Grid>,
}

/// `unread` is worked out if it is not known yet.
fn analyse<'t, 'a>(
    table: &'t Table<'a>,
    rows: Vec<u32>,
    unread: &mut Option<Unread>,
    seed: Seed,
) -> Analysis<'t, 'a> {
    let totals::Sorted { plain, totals, is_close } = totals::sort(table, rows);
    let view = View::new(table, plain, seed);
    let mut grid = view.grid().or_else(|| view.series());
    if let Some(grid) = &mut grid {
        let unread = unread.get_or_insert_with(|| Unread::new(&view, grid));
        // What is found in another grid is not used by whoever asks.
        let is_same = unread.by.0 == grid.keys.columns && unread.by.1 == grid.steps.column;
        grid.raw_holes = grid.holes.len() as u64;
        let holes = core::mem::take(&mut grid.holes);
        let is_empty = |hole: &(u32, i64)| !is_same || !unread.fills(table, grid, *hole);
        grid.holes = holes.into_iter().filter(is_empty).collect();
    }
    let mut at = alloc::vec![NONE; table.rows.len()];
    for (position, &row) in view.rows.iter().enumerate() {
        at[row as usize] = position as u32;
    }
    Analysis { view, at, totals, is_close, grid }
}

impl Analysis<'_, '_> {
    fn number(&self, row: u32, column: usize) -> Option<Decimal> {
        let column = &self.view.table.columns[column];
        Decimal::read(&column.values[column.ids[row as usize] as usize].text)
    }

    /// The total less the rows above it, or less all of them but one.
    fn lack(&self, block: &Block, column: usize, without: Option<u32>) -> Option<Decimal> {
        let rows = block.rows.iter().filter(|row| Some(**row) != without);
        let mut numbers = rows.map(|&row| self.number(row, column));
        numbers.try_fold(self.number(block.total, column)?, |left, number| left.minus(number?))
    }
}

/// What stands in the rows that have the wrong number of cells. Such a row is there all the same: it
/// fills the hole whose key and step are in it.
pub struct Unread {
    /// The columns of the grid that it was made for.
    by: (Vec<usize>, usize),
    /// For each key column, the rows in which each of its values stands. Then the same for steps.
    keys: Vec<Map<u32, Vec<u32>>>,
    steps: Map<i64, Vec<u32>>,
}

impl Unread {
    /// Only what could be a key or a step of this grid is kept.
    fn new(view: &View, grid: &Grid) -> Unread {
        let (table, seed) = (view.table, view.seed);
        let mut unread = Unread {
            by: (grid.keys.columns.clone(), grid.steps.column),
            keys: grid.keys.columns.iter().map(|_| seed.map()).collect(),
            steps: seed.map(),
        };
        if table.unread.is_empty() {
            return unread;
        }
        let ids = |&column: &usize| {
            let mut ids: Map<&[u8], u32> = seed.map();
            ids.extend((0..).zip(&table.columns[column].values).map(|(id, x)| (&x.text[..], id)));
            ids
        };
        let ids: Vec<Map<&[u8], u32>> = grid.keys.columns.iter().map(ids).collect();
        fn put(rows: &mut Vec<u32>, row: u32) {
            if rows.last() != Some(&row) {
                rows.push(row);
            }
        }
        for (row, &span) in (0..).zip(&table.unread) {
            for cell in table.cells_of(span) {
                for (ids, rows) in ids.iter().zip(&mut unread.keys) {
                    if let Some(&id) = ids.get(&cell.text[..]) {
                        put(rows.entry(id).or_default(), row);
                    }
                }
                let text = cell.text.trim_ascii();
                let step = match grid.steps.unit {
                    Unit::Whole => read::whole(text),
                    unit => read::moment(text).filter(|found| found.0 == unit).map(|x| x.1),
                };
                if let Some(step) = step {
                    put(unread.steps.entry(step).or_default(), row);
                }
            }
        }
        unread
    }

    /// The rows with this step, and those with each part of this key. `None` if there are none.
    fn lists(&self, table: &Table, grid: &Grid, (key, step): (u32, i64)) -> Option<Vec<&[u32]>> {
        let mut lists = alloc::vec![&self.steps.get(&step)?[..]];
        let example = grid.keys.examples[key as usize] as usize;
        for (rows, &column) in self.keys.iter().zip(&grid.keys.columns) {
            lists.push(rows.get(&table.columns[column].ids[example])?);
        }
        lists.order_stably_by_key(|rows| rows.len());
        Some(lists)
    }

    fn fills(&self, table: &Table, grid: &Grid, hole: (u32, i64)) -> bool {
        let Some(lists) = self.lists(table, grid, hole) else { return false };
        let is_in_all = |row| lists[1..].iter().all(|rows| rows.binary_search(row).is_ok());
        lists[0].iter().any(is_in_all)
    }

    /// Could it fill this hole? Without going through long lists, which nobody could do for every
    /// row of a large table.
    fn may_fill(&self, table: &Table, grid: &Grid, hole: (u32, i64)) -> bool {
        const LONG: usize = 100;
        let lists = self.lists(table, grid, hole);
        lists.is_some_and(|lists| lists[0].len() > LONG || self.fills(table, grid, hole))
    }
}

/// Every row of one day, or of one shop.
pub struct Grouping {
    /// The names of its columns.
    pub by: String,
    /// What one of them is called on the screen, such as `day`.
    pub word: String,
    pub tried: Vec<Tried>,
}

/// All that is said about a table.
pub struct Sheet {
    pub shape: Shape,
    pub findings: Vec<Finding>,
    /// For each line of the file.
    pub promises: Vec<Promise>,
    /// Rows by promise: rebuild, notice, vanish.
    pub counts: [u64; 3],
    /// Why rows could vanish, and how many.
    pub fates: Vec<(Fate, u64)>,
    pub groupings: Vec<Grouping>,
    /// The code of what was ignored, how many were left out, and of what: rows, days or numbers.
    pub ignored: Vec<(String, u64, String)>,
    /// The first and the last line of the header.
    pub header: (u32, u32),
    /// The same for each other record that stands on several lines, in the order of the file.
    pub long: Vec<(u32, u32)>,
}

impl Sheet {
    /// The record on this line, and its first and last line. `None` if the line must be looked at:
    /// it is a record of its own, or blank.
    pub fn record(&self, line: u32) -> Option<(u32, u32, Part)> {
        let (first, last) = self.header;
        if line < first {
            return Some((line, line, Part::Nothing));
        }
        if line <= last {
            return Some((first, last, Part::Header));
        }
        let at = self.long.partition_point(|record| record.1 < line);
        let &(first, last) = self.long.get(at).filter(|record| record.0 <= line)?;
        Some((first, last, Part::Row))
    }

    /// Rows labelled missing.
    pub fn missing(&self) -> u64 {
        let missing = self.findings.iter().filter(|finding| finding.is_missing);
        missing.map(|finding| finding.count).sum()
    }
}

/// Reads the file as a table, if it is one.
pub fn examine(
    file: &[u8],
    lines: u32,
    ignore: &[&str],
    done: &dyn Fn(u32),
    seed: Seed,
) -> Option<Sheet> {
    let table = Table::read(file, seed)?;
    done(30);
    let mut unread = None;
    let found = analyse(&table, (0..table.rows.len() as u32).collect(), &mut unread, seed);
    let claims = audit::Claims::new(&found);
    done(60);
    let numberings = Numbering::find(&found);
    let codes = tell::Codes::new(&found, &numberings);
    let is_ignored =
        |code: &Option<String>| code.as_ref().is_some_and(|code| ignore.contains(&code.as_str()));
    let watch = [!is_ignored(&codes.grid), !is_ignored(&codes.totals)];
    let marks = audit::audit(&found, unread.as_ref(), &claims, watch);
    done(70);
    let groupings = if watch[0] { groupings(&found, &mut unread, done, seed) } else { Vec::new() };
    let findings = tell::findings(&found, &numberings, &codes, &claims.holes, lines);
    let (ignored, findings): (Vec<Finding>, Vec<Finding>) =
        findings.into_iter().partition(|finding| ignore.contains(&finding.code.as_str()));

    let mut promises = alloc::vec![Promise::Vanish; lines as usize];
    let mut counts = [0; 3];
    let mut fates = alloc::collections::BTreeMap::new();
    for (span, &(promise, fate)) in table.rows.iter().zip(&marks) {
        if promise == Promise::Vanish {
            *fates.entry(fate).or_default() += 1;
        } else {
            promises[span.first as usize - 1] = promise;
        }
        counts[Promise::Rebuild as usize - promise as usize] += 1;
    }
    if !table.unread.is_empty() {
        let count = table.unread.len() as u64;
        *fates.entry(Fate::Unread).or_default() += count;
        counts[2] += count;
    }
    let mut fates: Vec<(Fate, u64)> = fates.into_iter().collect();
    fates.order_stably_by_key(|&(fate, count)| (u64::MAX - count, fate));
    let words = found.grid.as_ref().map(|grid| tell::Words::new(&found, grid));
    let what = |finding: &Finding| match (finding.form, &words) {
        (tell::Form::Stretches, Some(words)) => words.step.clone(),
        (tell::Form::Numbers, _) => "number".into(),
        _ => "row".into(),
    };
    let mut known: Vec<(String, u64, String)> =
        ignored.iter().map(|x| (x.code.clone(), x.count, what(x))).collect();
    // A grid without a hole can be left out as well.
    for code in [&codes.grid, &codes.totals].into_iter().flatten() {
        if ignore.contains(&code.as_str()) && !known.iter().any(|x| x.0 == *code) {
            known.push((code.clone(), 0, "row".into()));
        }
    }
    known.order();
    done(100);
    let shape = Shape::new(&found);
    let records = table.rows.iter().chain(&table.unread).map(|span| (span.first, span.last));
    let mut long: Vec<(u32, u32)> = records.filter(|(first, last)| first < last).collect();
    long.order();
    Some(Sheet {
        shape,
        findings,
        promises,
        counts,
        fates,
        groupings,
        ignored: known,
        header: table.header_lines(),
        long,
    })
}

/// Deletes every row of one step, and then every row of one key, and works everything out anew.
fn groupings(
    found: &Analysis,
    unread: &mut Option<Unread>,
    done: &dyn Fn(u32),
    seed: Seed,
) -> Vec<Grouping> {
    let Some(grid) = found.grid.as_ref().filter(|grid| grid.one_row) else { return Vec::new() };
    if grid.keys.columns.is_empty() {
        return Vec::new();
    }
    let words = tell::Words::new(found, grid);
    let table = found.view.table;
    let steps = (grid.steps.ids.iter().copied(), grid.steps.values.len());
    let keys = (grid.keys.ids.iter().copied(), grid.keys.examples.len());
    let of_steps = groups(steps.0, steps.1);
    let of_keys = groups(keys.0, keys.1);
    // A try goes through every cell, and through every row some times for each choice of columns.
    let choices = found.view.tries(grid.keys.columns.len());
    let once = table.rows.len() as u64 * (table.columns.len() as u64 + CHOICE * choices);
    let most = (WORK / once.max(1)).clamp(LEAST_TRIED, TRIED as u64) as usize;
    let mut out = Vec::new();
    for (is_steps, by, word, all, start) in [
        (true, words.step_name.clone(), words.step.clone(), of_steps, 70),
        (false, words.key.clone(), words.key.clone(), of_keys, 85),
    ] {
        // Nothing has to be worked out for keys.
        let tries = all.len().min(if is_steps { most } else { TRIED });
        let mut tried = Vec::new();
        for at in 0..tries {
            let gone = &all[at * all.len() / tries];
            let rows: Vec<u32> = gone.iter().map(|&at| found.view.rows[at as usize]).collect();
            tried.push(Tried {
                lines: rows.iter().map(|&row| table.rows[row as usize].first - 1).collect(),
                // Without a single row a key has no first and no last, so nobody can say that it is
                // missing.
                noticed: is_steps && is_noticed(found, grid, unread, &rows, seed),
            });
            done(start + (15 * at / tries) as u32);
        }
        // Lines that stand in several rows are in two groups, or twice in one.
        for group in &mut tried {
            group.lines.dedup();
        }
        out.push(Grouping { by, word, tried });
    }
    out
}

/// The positions with each number.
fn groups(ids: impl Iterator<Item = u32>, count: usize) -> Vec<Vec<u32>> {
    let mut out = alloc::vec![Vec::new(); count];
    for (at, id) in (0..).zip(ids).filter(|(_, id)| *id != NONE) {
        out[id as usize].push(at);
    }
    out.retain(|group: &Vec<u32>| !group.is_empty());
    out
}

/// Would one of these rows, which rise, be called missing if all of them were gone?
fn is_noticed(
    found: &Analysis,
    grid: &Grid,
    unread: &mut Option<Unread>,
    gone: &[u32],
    seed: Seed,
) -> bool {
    let table = found.view.table;
    let spans: Vec<read::Span> = gone.iter().map(|&row| table.rows[row as usize]).collect();
    let is_alone = |&row: &u32| table.is_alone[row as usize];
    if !gone.iter().all(is_alone) || !table.stays_without(&spans) {
        return false;
    }
    let kept = (0..table.rows.len() as u32).filter(|row| gone.binary_search(row).is_err());
    let left = analyse(table, kept.collect(), unread, seed);
    let Some(after) = left.grid.as_ref().filter(|after| after.one_row) else { return false };
    if after.keys.columns != grid.keys.columns || after.steps.column != grid.steps.column {
        return false;
    }
    let key_of = |row: u32| {
        let id = |&column: &usize| table.columns[column].ids[row as usize];
        (grid.keys.columns.first().map(id), grid.keys.columns.get(1).map(id))
    };
    let was = gone.iter().filter_map(|&row| {
        let step = grid.steps.ids[found.at[row as usize] as usize];
        (step != NONE).then(|| (key_of(row), grid.steps.values[step as usize]))
    });
    let mut was: Vec<_> = was.collect();
    was.order();
    after.holes.iter().any(|&(key, step)| {
        was.binary_search(&(key_of(after.keys.examples[key as usize]), step)).is_ok()
    })
}

/// A cell's text, to be printed or compared.
pub type Text<'a> = Cow<'a, [u8]>;
