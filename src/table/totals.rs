//! Rows that add up the rows above them. docs/tables.md section 3, "Totals rows".

use alloc::vec::Vec;

use super::read::{Decimal, Table, flag};

/// Fewer totals prove nothing.
const LEAST: usize = 5;

pub struct Block {
    /// The total, and the rows that it adds up, which all stand above it.
    pub total: u32,
    /// The total before, if there is one.
    pub after: Option<u32>,
    pub rows: Vec<u32>,
    /// For each of `Totals::columns`: what the rows lack. `None` if a cell is no number.
    pub lacks: Vec<Option<Decimal>>,
}

/// Some rows of a block have a total that is not there.
pub struct Split {
    /// Positions in `Block::rows`: the missing total stands after the first and before the second.
    pub between: [usize; 2],
    /// What it must have said, for each of `Totals::columns`.
    pub amounts: Vec<Decimal>,
}

impl Block {
    /// If a total goes missing, the next one seems to have too many rows above it. Then the last of
    /// them add up to it, and the first have none.
    pub fn split(
        &self,
        number: impl Fn(u32, usize) -> Option<Decimal>,
        columns: &[usize],
    ) -> Option<Split> {
        // A row that is missing leaves something lacking. Here is too much of everything. Amounts
        // below zero could do that as well.
        if self.lacks.iter().flatten().any(|lack| lack.mantissa > 0) {
            return None;
        }
        let is_negative = |x: Option<Decimal>| x.is_some_and(|x| x.mantissa < 0);
        let mut below = self.rows.iter().flat_map(|&row| columns.iter().map(move |&x| (row, x)));
        if below.any(|(row, column)| is_negative(number(row, column))) {
            return None;
        }
        let all =
            |row: u32| columns.iter().map(|&x| number(row, x)).collect::<Option<Vec<Decimal>>>();
        let less = |left: Vec<Decimal>, row: u32| -> Option<Vec<Decimal>> {
            left.into_iter().zip(all(row)?).map(|(left, x)| left.minus(x)).collect()
        };
        // Go up from the total until nothing is left of it. Rows of zeros may belong to either side.
        let mut left = all(self.total)?;
        let mut between: Option<[usize; 2]> = None;
        for at in (0..self.rows.len()).rev() {
            left = less(left, self.rows[at])?;
            match &mut between {
                _ if !left.iter().all(|x| x.is_zero()) => {
                    if between.is_some() {
                        break;
                    }
                }
                Some([before, _]) => *before = at.checked_sub(1)?,
                None => between = Some([at.checked_sub(1)?, at]),
            }
        }
        let between = between?;
        // What the first rows add up to, as nothing less all of them, turned around.
        let lacks = self.lacks.iter().map(|lack| lack.map(Decimal::negative));
        let amounts = lacks.collect::<Option<Vec<Decimal>>>()?;
        Some(Split { between, amounts })
    }

    /// Does it not add up?
    pub fn is_short(&self) -> bool {
        self.lacks.iter().flatten().any(|amount| !amount.is_zero())
    }
}

pub struct Totals {
    /// The columns that the totals add up.
    pub columns: Vec<usize>,
    /// For each of them: in how many blocks it is right.
    pub right: Vec<usize>,
    pub blocks: Vec<Block>,
}

pub struct Sorted {
    /// The rows that are no totals.
    pub plain: Vec<u32>,
    /// Totals rows, if they are real.
    pub totals: Option<Totals>,
    /// Some column is so close to adding up that one row less could make its totals real.
    pub is_close: bool,
}

pub fn is_enough(right: usize, blocks: usize) -> bool {
    right >= LEAST && 5 * right >= 4 * blocks
}

/// Takes the totals out of these rows, if they really are sums.
pub fn sort(table: &Table, rows: Vec<u32>) -> Sorted {
    let marks = |row: u32| {
        let columns = &table.columns;
        columns.iter().any(|x| x.flags[x.ids[row as usize] as usize] >> flag::TOTAL & 1 == 1)
    };
    let none = |plain: Vec<u32>, is_close: bool| Sorted { plain, totals: None, is_close };
    // Most tables have no such word in them at all.
    let has_word = |x: &super::read::Column| x.flags.iter().any(|flags| flags >> flag::TOTAL == 1);
    if !table.columns.iter().any(has_word) {
        return none(rows, false);
    }
    let mut blocks: Vec<(u32, Vec<u32>)> = Vec::new();
    let (mut before, mut last) = (Vec::new(), None);
    let (mut open, mut plain, mut marked) = (Vec::new(), Vec::new(), 0);
    for &row in &rows {
        if !marks(row) {
            open.push(row);
            plain.push(row);
            continue;
        }
        marked += 1;
        // A grand total directly below a total has no rows of its own.
        if !open.is_empty() {
            blocks.push((row, core::mem::take(&mut open)));
            before.push(last);
        }
        last = Some(row);
    }
    if marked < LEAST {
        return none(rows, false);
    }
    let (mut columns, mut right, mut lacks, mut is_close) =
        (Vec::new(), Vec::new(), Vec::new(), false);
    for (at, column) in table.columns.iter().enumerate() {
        let number =
            |row: u32| Decimal::read(&column.values[column.ids[row as usize] as usize].text);
        let lack = |(total, rows): &(u32, Vec<u32>)| {
            rows.iter().try_fold(number(*total)?, |left, &row| left.minus(number(row)?))
        };
        let of_blocks: Vec<Option<Decimal>> = blocks.iter().map(lack).collect();
        let exact = of_blocks.iter().flatten().filter(|amount| amount.is_zero()).count();
        is_close |= is_enough(exact + 1, blocks.len().saturating_sub(1));
        if is_enough(exact, blocks.len()) {
            columns.push(at);
            right.push(exact);
            lacks.push(of_blocks);
        }
    }
    if columns.is_empty() {
        return none(rows, is_close);
    }
    let blocks = blocks.into_iter().enumerate().map(|(at, (total, rows))| {
        let lacks = lacks.iter().map(|of_blocks| of_blocks[at]).collect();
        Block { total, after: before[at], rows, lacks }
    });
    let totals = Totals { columns, right, blocks: blocks.collect() };
    Sorted { plain, totals: Some(totals), is_close: false }
}
