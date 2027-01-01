//! Could this report mean that row of a table? docs/scoreboard.md section 1, "Tables".

use super::fit::Fit;
use super::{Rule, Rules};
use crate::engine::{Row, Table};
use crate::rows::Rows;

/// The untouched table, as the scorer reads it itself.
pub struct Sheet {
    rows: Rows,
    columns: usize,
}

impl Sheet {
    /// Of nor's reading only the separator, the header and the number of columns are used.
    pub fn read(file: &[u8], table: &Table) -> Sheet {
        let rows = Rows::read(file, table.separator, table.header);
        Sheet { rows, columns: table.columns.len() }
    }

    /// The cells of line `i`, if it holds a row that can be judged.
    pub fn row(&self, i: usize) -> Option<&[String]> {
        self.rows.on(i, self.columns)
    }

    /// Is this the only row with these cells in these columns?
    fn is_alone(&self, cells: &[String], by: &[usize]) -> bool {
        let same = |row: &&Vec<String>| by.iter().all(|&c| row.get(c) == Some(&cells[c]));
        self.rows.rows.iter().filter(same).count() == 1
    }
}

/// How well a report fits the row on line `i`, or the rule that it broke.
pub fn fit(said: &Row, i: usize, sheet: &Sheet, rules: &Rules) -> Result<Fit, Rule> {
    let Some(cells) = sheet.row(i) else { return Err(Rule::KeyRight) };
    let is_known = |c: usize| said.cells[c].is_some();
    let is_right = |c: usize| said.cells[c].as_ref() == Some(&cells[c]);
    let known: Vec<usize> = (0..cells.len()).filter(|&c| is_known(c)).collect();
    let wrong = known.iter().filter(|&&c| !is_right(c)).count();
    let unknown = cells.len() - known.len();
    let keyed = !said.by.is_empty();
    let fit = Fit { wrong, unknown, names: 1, keyed };

    if let (Some((_, until)), Some(&step)) = (&said.stretch, said.by.last())
        && rules.on(Rule::Stretch)
    {
        // Only the two ends are compared. To know which steps lie between them, the scorer would
        // have to read dates as well. So a row in the middle counts as mentioned less often than it
        // could.
        let at_an_end = is_right(step) || *until == cells[step];
        return if at_an_end { Ok(Fit { wrong: 0, ..fit }) } else { Err(Rule::Stretch) };
    }
    if !keyed {
        if rules.on(Rule::TotalClaims) && known.is_empty() {
            return Err(Rule::TotalClaims);
        }
        if rules.on(Rule::TotalRight) && wrong > 0 {
            return Err(Rule::TotalRight);
        }
        return Ok(fit);
    }
    if rules.on(Rule::KeyClaimed) && !said.by.iter().all(|&c| is_known(c)) {
        return Err(Rule::KeyClaimed);
    }
    if rules.on(Rule::KeyRight) && said.by.iter().any(|&c| is_known(c) && !is_right(c)) {
        return Err(Rule::KeyRight);
    }
    if rules.on(Rule::KeyAlone) && !sheet.is_alone(cells, &said.by) {
        return Err(Rule::KeyAlone);
    }
    Ok(fit)
}
