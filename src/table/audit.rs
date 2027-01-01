//! What nor would say if a row were deleted. docs/tables.md section 4.
//!
//! Each rule of grid.rs is applied to the counts as they would be without the row. Where one row
//! less could change which grid is found, nothing is promised.

use alloc::vec;
use alloc::vec::Vec;

use crate::audit::Promise;

use super::grid::{self, Grid, Keys, LEAST_ROWS, NONE, days_off, is_regular, is_share, weekday};
use super::read::Span;
use super::totals::{Block, is_enough};
use super::{Analysis, Unread};

/// Why nobody would know that a row is gone.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Fate {
    Kept,
    /// The first or the last row of its key.
    Edge,
    /// Its key has too many holes already, or too few rows.
    Irregular,
    /// Hardly any key has a row at this step, or this one has the day off.
    Unexpected,
    /// Another row has the same key and step.
    Shared,
    /// Several rows may share a key and step, so one less is no proof.
    Several,
    /// A rule would be just below its limit.
    Limit,
    /// It is a total itself.
    Total,
    /// It has the wrong number of cells.
    Unread,
    /// It stands on several lines, or shares one.
    Lines,
    NoGrid,
}

/// The promise for each row, and why not if there is none.
pub fn audit(found: &Analysis, unread: &Unread, watch: [bool; 2]) -> Vec<(Promise, Fate)> {
    let table = found.view.table;
    let mut out = vec![(Promise::Vanish, Fate::Total); table.rows.len()];
    let loss = Loss::new(found, unread, watch);
    for (at, &row) in found.view.rows.iter().enumerate() {
        out[row as usize] = loss.of(at, row);
    }
    out
}

/// What the rows of one block have in common: the step, and the value of each key column.
struct Common {
    step: Trait,
    keys: [Trait; 2],
}

/// One quality of the rows of a block.
#[derive(Clone, Copy, Default)]
struct Trait {
    /// The only value, if there is no other.
    only: Option<u32>,
    /// The row that alone is different, if there is exactly one.
    odd: Option<u32>,
}

impl Trait {
    fn of(values: impl Iterator<Item = (u32, u32)>) -> Trait {
        // Two different values, how often each was seen, and the row of the first time.
        let mut seen: Vec<(u32, u32, u32)> = Vec::new();
        for (row, value) in values {
            match seen.iter().position(|known| known.0 == value) {
                Some(at) => seen[at].1 += 1,
                None if seen.len() == 2 => return Trait::default(),
                None => seen.push((value, 1, row)),
            }
        }
        match seen[..] {
            [(value, ..)] => Trait { only: Some(value), odd: None },
            [(_, 1, row), _] | [_, (_, 1, row)] => Trait { only: None, odd: Some(row) },
            _ => Trait::default(),
        }
    }
}

impl Common {
    fn of(found: &Analysis, grid: &Grid, block: &Block) -> Common {
        let columns = &found.view.table.columns;
        let value = |column: Option<&usize>| match column {
            Some(&column) => {
                Trait::of(block.rows.iter().map(|&row| (row, columns[column].ids[row as usize])))
            }
            None => Trait::default(),
        };
        let step = |&row: &u32| (row, grid.steps.ids[found.at[row as usize] as usize]);
        Common {
            step: Trait::of(block.rows.iter().map(step)),
            keys: [value(grid.keys.columns.first()), value(grid.keys.columns.get(1))],
        }
    }

    /// Does this hole belong to the block?
    fn holds(&self, found: &Analysis, grid: &Grid, (key, step): (u32, i64)) -> bool {
        let Common { step: of_step, keys } = self;
        if of_step.only.is_none() && keys.iter().all(|x| x.only.is_none()) {
            return false;
        }
        let same_step = |&at: &u32| at != NONE && grid.steps.values[at as usize] == step;
        let example = grid.keys.examples[key as usize] as usize;
        let same_key = |(column, of_key): (&usize, &Trait)| {
            let id = found.view.table.columns[*column].ids[example];
            of_key.only.is_none_or(|only| only == id)
        };
        of_step.only.as_ref().is_none_or(same_step)
            && grid.keys.columns.iter().zip(keys).all(same_key)
    }
}

/// For each block of the totals, the holes that belong to it.
pub fn holes_of_blocks(found: &Analysis) -> Vec<Vec<(u32, i64)>> {
    let Some(totals) = &found.totals else { return Vec::new() };
    let Some(grid) = found.grid.as_ref().filter(|grid| grid.one_row) else {
        return vec![Vec::new(); totals.blocks.len()];
    };
    let mut by_step: Vec<(i64, u32)> = grid.holes.iter().map(|&(key, step)| (step, key)).collect();
    by_step.sort_unstable();
    let of_block = |block: &Block| {
        let common = Common::of(found, grid, block);
        let holds = |hole: &(u32, i64)| common.holds(found, grid, *hole);
        match common.step.only {
            Some(NONE) => Vec::new(),
            Some(at) => {
                let step = grid.steps.values[at as usize];
                let here = &by_step[by_step.partition_point(|hole| hole.0 < step)..];
                let here = here.iter().take_while(|hole| hole.0 == step);
                here.map(|&(step, key)| (key, step)).filter(holds).collect()
            }
            None => grid.holes.iter().copied().filter(holds).collect(),
        }
    };
    totals.blocks.iter().map(of_block).collect()
}

struct Loss<'f, 't, 'a> {
    found: &'f Analysis<'t, 'a>,
    unread: &'f Unread,
    /// The grid, if its reports are wanted, and the totals in the same way.
    grid: Option<&'f Grid>,
    watches_totals: bool,
    /// Nothing that is asked for the whole table changes with one row.
    is_settled: bool,
    /// The step before and after each that at least half of the keys have.
    beside: Vec<[u32; 2]>,
    /// Rows with each step.
    with_step: Vec<u32>,
    /// For each row, the block it is added up in.
    block_of: Vec<u32>,
    block_has_holes: Vec<bool>,
    common: Vec<Common>,
}

impl<'f, 't, 'a> Loss<'f, 't, 'a> {
    fn new(found: &'f Analysis<'t, 'a>, unread: &'f Unread, [grid, totals]: [bool; 2]) -> Self {
        let rows = found.view.rows.len();
        let chosen = found.grid.as_ref();
        let mut beside = vec![[NONE; 2]; chosen.map_or(0, |grid| grid.is_base.len())];
        let mut with_step = vec![0; beside.len()];
        if let Some(grid) = chosen {
            let mut last = NONE;
            for at in 0..beside.len() {
                beside[at][0] = last;
                last = if grid.is_base[at] { at as u32 } else { last };
            }
            let mut next = NONE;
            for at in (0..beside.len()).rev() {
                beside[at][1] = next;
                next = if grid.is_base[at] { at as u32 } else { next };
            }
            for &step in grid.steps.ids.iter().filter(|step| **step != NONE) {
                with_step[step as usize] += 1;
            }
        }
        let mut block_of = vec![NONE; found.view.table.rows.len()];
        let blocks = found.totals.as_ref().map_or(&[][..], |totals| &totals.blocks);
        for (at, block) in blocks.iter().enumerate() {
            block.rows.iter().for_each(|&row| block_of[row as usize] = at as u32);
        }
        let holes = holes_of_blocks(found);
        let common = match chosen {
            Some(grid) => blocks.iter().map(|block| Common::of(found, grid, block)).collect(),
            None => Vec::new(),
        };
        let enough_keys = |grid: &Grid| {
            let Keys { columns, examples, .. } = &grid.keys;
            columns.is_empty() || 3 * examples.len() < rows
        };
        let has_promises = chosen.is_some_and(|grid| grid.one_row) || !blocks.is_empty();
        Loss {
            found,
            unread,
            grid: chosen.filter(|chosen| grid && chosen.one_row),
            watches_totals: totals,
            is_settled: has_promises
                && rows > LEAST_ROWS
                && !found.is_close
                && chosen.is_none_or(enough_keys)
                && !found.view.has_rival(chosen),
            beside,
            with_step,
            block_of,
            block_has_holes: holes.iter().map(|holes| !holes.is_empty()).collect(),
            common,
        }
    }

    fn of(&self, at: usize, row: u32) -> (Promise, Fate) {
        let spans = &self.found.view.table.rows;
        let Span { first, last, .. } = spans[row as usize];
        let shares =
            |other: Option<&Span>| other.is_some_and(|x| x.last == first || x.first == last);
        let before = (row as usize).checked_sub(1).and_then(|row| spans.get(row));
        if first != last || shares(before) || shares(spans.get(row as usize + 1)) {
            return (Promise::Vanish, Fate::Lines);
        }
        let in_grid = self.in_grid(at);
        let by_total = self.by_total(row);
        // What holds for both.
        let stays = || {
            self.is_settled
                && self.found.view.is_same_without(row)
                && self.found.view.table.stays_without(&spans[row as usize..=row as usize])
        };
        if (in_grid == Fate::Kept || by_total == Some(true)) && by_total.is_some() && stays() {
            let is_rebuilt =
                in_grid == Fate::Kept && by_total == Some(true) && self.is_rebuilt(at, row);
            return (if is_rebuilt { Promise::Rebuild } else { Promise::Notice }, Fate::Kept);
        }
        (Promise::Vanish, if in_grid == Fate::Kept { Fate::Limit } else { in_grid })
    }

    /// Would the grid have a new hole in its place?
    fn in_grid(&self, at: usize) -> Fate {
        let Some(grid) = self.grid else {
            return match &self.found.grid {
                Some(grid) if !grid.one_row => Fate::Several,
                _ => Fate::NoGrid,
            };
        };
        let (id, step) = (grid.keys.ids[at], grid.steps.ids[at]);
        let key = &grid.of_key[id as usize];
        if step == NONE {
            return Fate::Unexpected;
        }
        if grid.copies_of(id, step) > 1 {
            return Fate::Shared;
        }
        if !key.is_regular {
            return Fate::Irregular;
        }
        if step == key.first || step == key.last {
            return Fate::Edge;
        }
        let value = grid.steps.values[step as usize];
        if !grid.is_expected(step) || !grid.is_open(key, value) {
            return Fate::Unexpected;
        }
        if self.unread.fills(self.found.view.table, grid, (id, value)) {
            return Fate::Unread;
        }
        let rows = (self.found.view.rows.len() - 1) as u64;
        let has_cells = is_share(grid.cells.len() as u64 - 1, rows, 995);
        let holds = if grid.keys.columns.is_empty() {
            self.keeps_time(grid, step)
        } else {
            self.keeps_key(grid, key, value) && self.keeps_step(grid, step)
        };
        if has_cells && holds { Fate::Kept } else { Fate::Limit }
    }

    /// Would the key still be judged, and have this weekday on?
    fn keeps_key(&self, grid: &Grid, key: &grid::Key, step: i64) -> bool {
        let mut less = key.clone();
        let day = if grid.has_days { weekday(step) } else { 0 };
        let Some(has) = less.has_on[day].checked_sub(1) else { return false };
        less.has_on[day] = has;
        let closed = if grid.has_days { days_off(&less.due_on, &less.has_on) } else { 0 };
        let (has, due) = grid::counted(&less);
        // Five rows make a key that is asked at all.
        closed == key.closed && key.to - key.from > 5 && is_regular(has, due, 0)
    }

    /// Would the step still be expected, and the grid still be one?
    fn keeps_step(&self, grid: &Grid, step: u32) -> bool {
        let at = step as usize;
        let (present, active) = (grid.present[at] - 1, grid.active[at]);
        if present == 0 {
            return false;
        }
        let shared = grid.shared - u64::from(present == 1);
        if !is_share(shared, grid.expected(), 800) {
            return false;
        }
        if grid.is_forced[at] || 2 * present >= active {
            return true;
        }
        // Too few keys have it now. Only a steady rhythm can still demand it.
        let Some([before, after]) = self.around(grid, step) else { return false };
        let equal = grid.equal - u64::from(before == grid.size) - u64::from(after == grid.size);
        grid.steps.is_calendar
            && grid.is_steady
            && is_share(equal, grid.gaps - 1, grid::steady_share(grid.steps.unit))
            && grid.base > 5
            && grid::are_few(grid.forced + 1, grid.base - 1)
    }

    /// The same for a file with one row per step: the step would be one that nobody has.
    fn keeps_time(&self, grid: &Grid, step: u32) -> bool {
        let Some([before, after]) = self.around(grid, step) else { return false };
        let equal = grid.equal - u64::from(before == grid.size) - u64::from(after == grid.size);
        is_share(equal, grid.gaps - 1, 950)
            && grid::are_few(grid.absent_for_all() + 1, grid.base - 1)
    }

    /// The distances to the steps before and after, if the rhythm can bridge both together.
    fn around(&self, grid: &Grid, step: u32) -> Option<[i64; 2]> {
        let [before, after] = self.beside[step as usize];
        if before == NONE || after == NONE {
            return None;
        }
        let value = |at: u32| grid.steps.values[at as usize];
        let gaps = [value(step) - value(before), value(after) - value(step)];
        let fits = gaps.iter().all(|gap| gap % grid.size == 0);
        (fits && gaps[0] + gaps[1] < grid::LONGEST_GAP * grid.size).then_some(gaps)
    }

    /// Would a total no longer add up? `None` if so many would be wrong that nor no longer took them
    /// for totals: then their rows would stand among the others.
    fn by_total(&self, row: u32) -> Option<bool> {
        let at = self.block_of[row as usize];
        let (Some(totals), true) = (&self.found.totals, at != NONE) else { return Some(false) };
        let block = &totals.blocks[at as usize];
        if block.rows.len() == 1 {
            return None;
        }
        let mut differs = false;
        for ((&column, &right), lack) in totals.columns.iter().zip(&totals.right).zip(&block.lacks)
        {
            let amount = self.found.number(row, column);
            let (Some(amount), Some(lack)) = (amount, lack) else { continue };
            if amount.is_zero() {
                continue;
            }
            differs = true;
            if !is_enough(right - usize::from(lack.is_zero()), totals.blocks.len()) {
                return None;
            }
        }
        let is_told =
            self.watches_totals && !self.block_has_holes[at as usize] && !block.is_short();
        Some(differs && is_told)
    }

    /// Are all its cells known: from the key, the step and the total?
    fn is_rebuilt(&self, at: usize, row: u32) -> bool {
        let (Some(grid), Some(totals)) = (self.grid, &self.found.totals) else { return false };
        let of = self.block_of[row as usize] as usize;
        let (block, common) = (&totals.blocks[of], &self.common[of]);
        let is_odd = |x: &Trait| x.odd == Some(row);
        if block.rows.len() < 3 || is_odd(&common.step) || common.keys.iter().any(is_odd) {
            return false;
        }
        let columns = &self.found.view.table.columns;
        let step = grid.steps.ids[at] as usize;
        (0..columns.len()).all(|column| {
            let id = columns[column].ids[row as usize] as usize;
            if grid.keys.columns.contains(&column) {
                return true;
            }
            if grid.steps.column == column {
                // Somebody else must show how this moment is written, and all in the same way.
                let same = self.found.view.facts[column].count[id];
                return same >= 2 && same == self.with_step[step];
            }
            let Some(nth) = totals.columns.iter().position(|&x| x == column) else { return false };
            if block.lacks[nth].is_none() {
                return false;
            }
            self.found
                .lack(block, column, Some(row))
                .is_some_and(|lack| lack.written()[..] == columns[column].values[id].text[..])
        })
    }
}
