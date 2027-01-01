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
use alloc::collections::BTreeSet;
use alloc::string::String;
use alloc::vec::Vec;

use crate::audit::Promise;
use crate::hash::{Map, Seed};
use crate::whole::{TRIED, Tried};

use audit::Fate;
use grid::{Grid, NONE, View};
use read::{Decimal, Table, Unit};
use tell::{Finding, Numbering, Shape};
use totals::{Block, Totals};

/// Every row of one day deleted: for that everything is worked out anew. That is done so many times
/// that about so many cells are looked at, but at least a few times. A try of one choice of columns
/// costs as much as so many cells of each row.
const WORK: u64 = 1_000_000_000;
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

fn analyse<'t, 'a>(
    table: &'t Table<'a>,
    rows: Vec<u32>,
    unread: &Unread,
    seed: Seed,
) -> Analysis<'t, 'a> {
    let totals::Sorted { plain, totals, is_close } = totals::sort(table, rows);
    let view = View::new(table, plain, seed);
    let mut grid = view.grid().or_else(|| view.series());
    if let Some(grid) = &mut grid {
        let holes = core::mem::take(&mut grid.holes);
        let is_empty = |hole: &(u32, i64)| !unread.fills(table, grid, *hole);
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
    /// For each text, and each step, the rows it stands in.
    texts: Map<Vec<u8>, Vec<u32>>,
    steps: Map<(u8, i64), Vec<u32>>,
}

impl Unread {
    fn new(table: &Table, seed: Seed) -> Unread {
        let mut unread = Unread { texts: seed.map(), steps: seed.map() };
        for (row, record) in (0..).zip(&table.unread) {
            let mut steps = BTreeSet::new();
            for cell in &record.cells {
                unread.texts.entry(cell.to_vec()).or_default().push(row);
                let text = cell.trim_ascii();
                steps.extend(read::moment(text).map(|(unit, step)| (unit as u8, step)));
                steps.extend(read::whole(text).map(|step| (Unit::Whole as u8, step)));
            }
            steps.into_iter().for_each(|step| unread.steps.entry(step).or_default().push(row));
        }
        unread
    }

    fn fills(&self, table: &Table, grid: &Grid, (key, step): (u32, i64)) -> bool {
        if self.texts.is_empty() {
            return false;
        }
        let Some(mut rows) = self.steps.get(&(grid.steps.unit as u8, step)) else { return false };
        let example = grid.keys.examples[key as usize] as usize;
        let mut others = Vec::new();
        for &column in &grid.keys.columns {
            let column = &table.columns[column];
            let text = &column.values[column.ids[example] as usize].text;
            let Some(with_text) = self.texts.get(&text[..]) else { return false };
            others.push(with_text);
        }
        // Go through the shortest list.
        for other in &mut others {
            if other.len() < rows.len() {
                core::mem::swap(other, &mut rows);
            }
        }
        rows.iter().any(|row| others.iter().all(|other| other.binary_search(row).is_ok()))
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
    /// Code and missing rows of what was ignored.
    pub ignored: Vec<(String, u64)>,
}

impl Sheet {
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
    let unread = Unread::new(&table, seed);
    let found = analyse(&table, (0..table.rows.len() as u32).collect(), &unread, seed);
    done(60);
    let numberings = Numbering::find(&found);
    let codes = tell::Codes::new(&found, &numberings);
    let is_ignored =
        |code: &Option<String>| code.as_ref().is_some_and(|code| ignore.contains(&code.as_str()));
    let watch = [!is_ignored(&codes.grid), !is_ignored(&codes.totals)];
    let marks = audit::audit(&found, &unread, watch);
    done(70);
    let groupings = if watch[0] { groupings(&found, &unread, done, seed) } else { Vec::new() };
    let findings = tell::findings(&found, &numberings, &codes, lines);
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
    fates.sort_by_key(|&(fate, count)| (u64::MAX - count, fate));
    let missing = |finding: &Finding| if finding.is_missing { finding.count } else { 0 };
    let mut known: Vec<(String, u64)> =
        ignored.iter().map(|finding| (finding.code.clone(), missing(finding))).collect();
    // A grid without a hole can be left out as well.
    for code in [&codes.grid, &codes.totals].into_iter().flatten() {
        if ignore.contains(&code.as_str()) && !known.iter().any(|(other, _)| other == code) {
            known.push((code.clone(), 0));
        }
    }
    known.sort();
    known.dedup_by(|next, first| {
        let is_same = next.0 == first.0;
        first.1 += if is_same { next.1 } else { 0 };
        is_same
    });
    done(100);
    let shape = Shape::new(&found);
    Some(Sheet { shape, findings, promises, counts, fates, groupings, ignored: known })
}

/// Deletes every row of one step, and then every row of one key, and works everything out anew.
fn groupings(found: &Analysis, unread: &Unread, done: &dyn Fn(u32), seed: Seed) -> Vec<Grouping> {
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
fn is_noticed(found: &Analysis, grid: &Grid, unread: &Unread, gone: &[u32], seed: Seed) -> bool {
    let table = found.view.table;
    let spans: Vec<read::Span> = gone.iter().map(|&row| table.rows[row as usize]).collect();
    if spans.iter().any(|span| span.first != span.last) || !table.stays_without(&spans) {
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
    let was: BTreeSet<_> = was.collect();
    after
        .holes
        .iter()
        .any(|&(key, step)| was.contains(&(key_of(after.keys.examples[key as usize]), step)))
}

/// A cell's text, to be printed or compared.
pub type Text<'a> = Cow<'a, [u8]>;
