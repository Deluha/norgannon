//! Rows that add up the rows above them. docs/tables.md section 3, "Totals rows".

use alloc::vec::Vec;

use super::read::{Decimal, Table, flag};

/// Fewer totals prove nothing.
const LEAST: usize = 5;

pub struct Block {
    /// The total, and the rows that it adds up, which all stand above it.
    pub total: u32,
    pub rows: Vec<u32>,
    /// For each of `Totals::columns`: what the rows lack. `None` if a cell is no number.
    pub lacks: Vec<Option<Decimal>>,
}

impl Block {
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
        }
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
        Block { total, rows, lacks }
    });
    let totals = Totals { columns, right, blocks: blocks.collect() };
    Sorted { plain, totals: Some(totals), is_close: false }
}
