//! What nor's JSON says only for a table: the table itself, and a row cell by cell.

use super::{
    Label, Name, Object, Part, check_sum, each, field, line_number, list, object, text, whole,
};
use serde_json::Value;

pub struct Table {
    /// Their names.
    pub columns: Vec<String>,
    /// The first record holds the names of the columns.
    pub header: bool,
    pub separator: u8,
    pub rows: u64,
    /// Every row was read.
    all_read: bool,
    /// Rows that could vanish and have a reason given.
    vanish: u64,
    pub grid: Option<Grid>,
}

/// One row for each key and step.
pub struct Grid {
    pub key: Vec<String>,
    pub step: String,
    pub every: Option<String>,
    pub keys: u64,
    pub steps: u64,
}

/// A row that is not there, or a stretch of steps that no key has.
pub struct Row {
    /// The columns, from 0, that say which row is meant. The last one is the step. None for a total
    /// that does not match.
    pub by: Vec<usize>,
    /// One for each column. `None` is not known.
    pub cells: Vec<Option<String>>,
    /// For a stretch of steps: how many there are, and the last one.
    pub stretch: Option<(u64, String)>,
}

impl Table {
    pub fn read(value: &Value) -> Result<Table, String> {
        let of = object(value, "table")?;
        let columns = each(of, "columns", |x| as_text(x, "a column"))?;
        if columns.is_empty() {
            return Err("a table without columns".into());
        }
        let separator = match text(of, "separator")? {
            "," => b',',
            ";" => b';',
            "\t" => b'\t',
            other => return Err(format!("unknown separator {other:?}")),
        };
        let vanish = each(of, "vanish", |x| {
            let of = object(x, "a reason to vanish")?;
            text(of, "why")?;
            whole(of, "rows")
        })?;
        let grid = field(of, "grid")?;
        Ok(Table {
            header: yes_or_no(of, "header")?,
            separator,
            rows: whole(of, "rows")?,
            all_read: list(of, "not_read")?.is_empty(),
            vanish: vanish.into_iter().fold(0, u64::saturating_add),
            grid: if grid.is_null() { None } else { Some(Grid::read(grid, &columns)?) },
            columns,
        })
    }

    /// The promises are about the rows. A row that was not read may be counted or not.
    pub fn check_promises(&self, promised: [u64; 3], lines: usize) -> Result<(), String> {
        let sum = check_sum(promised);
        let rows = self.rows;
        if sum < rows || (self.all_read && sum > rows) {
            return Err(format!("one_line adds up to {sum}, but there are {rows} rows"));
        }
        if sum.saturating_add(self.header as u64) > lines as u64 {
            return Err(format!("{sum} rows do not fit in {lines} lines"));
        }
        if self.vanish > promised[2] {
            return Err(format!(
                "{} rows have a reason to vanish, not {}",
                self.vanish, promised[2]
            ));
        }
        Ok(())
    }

    /// The columns that a report goes by. They count from 1 in the JSON.
    pub fn by(&self, report: &Object) -> Result<Vec<usize>, String> {
        let by = each(report, "by", |x| line_number(x, self.columns.len()))
            .map_err(|error| format!("by must name columns: {error}"))?;
        if (1..by.len()).any(|at| by[..at].contains(&by[at])) {
            return Err("by names a column twice".into());
        }
        Ok(by.into_iter().map(|column| column - 1).collect())
    }

    pub fn row(&self, of: &Object, name: &Name, label: Label, by: &[usize]) -> Result<Row, String> {
        if let Some(field) = ["or", "numbers"].into_iter().find(|key| of.contains_key(*key)) {
            return Err(format!("a row of a table has no {field}"));
        }
        let cells = each(of, "cells", |x| match x {
            Value::Null => Ok(None),
            _ => as_text(x, "a cell").map(Some),
        })?;
        if cells.len() != self.columns.len() {
            return Err(format!("{} cells for {} columns", cells.len(), self.columns.len()));
        }
        if !is_written(name, &cells, self.separator) {
            return Err(format!("the text {:?} is not the cells {cells:?}", name.text));
        }
        let stretch = match (of.contains_key("steps"), of.contains_key("until")) {
            (false, false) => None,
            (true, true) => Some((whole(of, "steps")?, text(of, "until")?.to_string())),
            _ => return Err("steps and until belong together".into()),
        };
        if let Some((steps, _)) = stretch {
            if label != Label::Unusual {
                return Err("only an unusual report has steps".into());
            }
            let knows = |column: &usize| cells[*column].is_some();
            let only_the_step =
                by.split_last().is_some_and(|(step, key)| knows(step) && !key.iter().any(knows));
            if steps == 0 || !only_the_step {
                return Err("a stretch has at least one step, and knows no key".into());
            }
        }
        Ok(Row { by: by.to_vec(), cells, stretch })
    }
}

impl Row {
    /// How many missing rows it counts for.
    pub fn stands_for(&self) -> u64 {
        self.stretch.as_ref().map_or(1, |(steps, _)| *steps)
    }
}

impl Grid {
    /// Such as `store by date, every day: 48 keys, 92 steps`.
    pub fn words(&self) -> String {
        let key = if self.key.is_empty() { "no key".into() } else { self.key.join(" and ") };
        let Grid { step, every, keys, steps, .. } = self;
        let every = every.as_ref().map(|every| format!(", every {every}")).unwrap_or_default();
        format!("{key} by {step}{every}: {keys} keys, {steps} steps")
    }

    fn read(value: &Value, columns: &[String]) -> Result<Grid, String> {
        let of = object(value, "grid")?;
        let column = |name: String| match columns.contains(&name) {
            true => Ok(name),
            false => Err(format!("the grid names {name:?}, which is no column")),
        };
        yes_or_no(of, "one_row")?;
        list(of, "not_judged")?;
        list(of, "stopped")?;
        Ok(Grid {
            key: each(of, "key", |x| column(as_text(x, "a key column")?))?,
            step: column(text(of, "step")?.into())?,
            every: match field(of, "every")? {
                Value::Null => None,
                _ => Some(text(of, "every")?.into()),
            },
            keys: whole(of, "keys")?,
            steps: whole(of, "steps")?,
        })
    }
}

fn as_text(value: &Value, what: &str) -> Result<String, String> {
    value.as_str().map(str::to_string).ok_or_else(|| format!("{what} must be a text"))
}

fn yes_or_no(of: &Object, key: &str) -> Result<bool, String> {
    field(of, key)?.as_bool().ok_or_else(|| format!("{key} must be true or false"))
}

/// Are these the cells, written as one row? The fixed parts may hold separators and quotes only, so
/// that no cell is claimed in passing.
fn is_written(name: &Name, cells: &[Option<String>], separator: u8) -> bool {
    // For each cell of the text: is something in it known, and is something not known?
    let mut seen = vec![(false, false)];
    for part in &name.parts {
        let last = seen.len() - 1;
        match part {
            Part::Value(_) => seen[last].0 = true,
            Part::Unknown => seen[last].1 = true,
            Part::Fixed(text) => {
                for c in text.chars() {
                    match c {
                        '"' => {}
                        _ if c == separator as char => seen.push((false, false)),
                        _ => return false,
                    }
                }
            }
        }
    }
    let fits = |(&(known, unknown), cell): (&(bool, bool), &Option<String>)| match cell {
        None => unknown && !known,
        Some(_) => !unknown,
    };
    if seen.len() != cells.len() || !seen.iter().zip(cells).all(fits) {
        return false;
    }
    let mut reader = csv::ReaderBuilder::new();
    let reader = reader.delimiter(separator).has_headers(false).flexible(true);
    let records: Result<Vec<_>, _> = reader.from_reader(name.text.as_bytes()).records().collect();
    let wanted = || cells.iter().map(|cell| cell.as_deref().unwrap_or("{?}"));
    records.is_ok_and(|records| match records.as_slice() {
        [] => wanted().eq([""]),
        [record] => wanted().eq(record),
        _ => false,
    })
}
