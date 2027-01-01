//! What nor would say if a row were deleted. docs/tables.md section 4.
//!
//! Each rule of grid.rs is applied to the counts as they would be without the row. Where one row
//! less could change which grid is found, nothing is promised.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use crate::audit::Promise;

use super::grid::{self, Grid, Keys, LEAST_ROWS, NONE, days_off, is_regular, is_share, weekday};
use super::totals::{Block, is_enough};
use super::{Analysis, Unread};
use crate::sort::Sort;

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
pub fn audit(
    found: &Analysis,
    unread: Option<&Unread>,
    claims: &Claims,
    watch: [bool; 2],
) -> Vec<(Promise, Fate)> {
    let table = found.view.table;
    let mut out = vec![(Promise::Vanish, Fate::Total); table.rows.len()];
    let loss = Loss::new(found, unread, claims, watch);
    for (at, &row) in found.view.rows.iter().enumerate() {
        out[row as usize] = loss.of(at, row);
    }
    out
}

/// The keys and steps among which a row of one block must lie: what its rows have in common, and the
/// time they span.
struct Common {
    step: Trait,
    keys: [Trait; 2],
    /// The first and the last step. `None` if a row has no step.
    range: Option<[u32; 2]>,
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
        let steps = || block.rows.iter().map(|row| step(row).1);
        let range = steps().min().zip(steps().max()).filter(|(_, last)| *last != NONE);
        Common {
            range: range.map(|(first, last)| [first, last]),
            step: Trait::of(block.rows.iter().map(step)),
            keys: [value(grid.keys.columns.first()), value(grid.keys.columns.get(1))],
        }
    }

    /// Could this hole belong to the block?
    fn holds(&self, found: &Analysis, grid: &Grid, (key, step): (u32, i64)) -> bool {
        let Some(range) = self.range else { return false };
        let [first, last] = range.map(|at| grid.steps.values[at as usize]);
        let example = grid.keys.examples[key as usize] as usize;
        let same_key = |(column, of_key): (&usize, &Trait)| {
            let id = found.view.table.columns[*column].ids[example];
            of_key.only.is_none_or(|only| only == id)
        };
        (first..=last).contains(&step) && grid.keys.columns.iter().zip(&self.keys).all(same_key)
    }

    fn of_keys(&self) -> [Option<u32>; 2] {
        self.keys.map(|key| key.only)
    }
}

/// Counts blocks by what their rows have in common, to tell how many could hold the same row.
struct Tally(BTreeMap<[Option<Option<u32>>; 2], u64>);

impl Tally {
    /// Each block is counted under what it has, and under "anything" in its place.
    fn add(&mut self, [a, b]: [Option<u32>; 2]) {
        for key in [[Some(a), Some(b)], [Some(a), None], [None, Some(b)], [None, None]] {
            *self.0.entry(key).or_default() += 1;
        }
    }

    /// Blocks that could hold a row of a block like this one.
    fn like(&self, [a, b]: [Option<u32>; 2]) -> u64 {
        // The same value or none. If this block has none itself, anything will do.
        let fits = |x: Option<u32>| match x {
            Some(_) => vec![Some(x), Some(None)],
            None => vec![None],
        };
        let pairs = fits(a).into_iter().flat_map(|a| fits(b).into_iter().map(move |b| [a, b]));
        pairs.filter_map(|key| self.0.get(&key)).sum()
    }
}

/// For each block, whether no other could hold the same row.
fn are_alone(all: &[Common]) -> Vec<bool> {
    let boxes: Vec<(usize, [u32; 2], [Option<u32>; 2])> = (all.iter().enumerate())
        .filter_map(|(at, common)| Some((at, common.range?, common.of_keys())))
        .collect();
    let sorted = |by: fn(&[u32; 2]) -> u32| {
        let mut order: Vec<usize> = (0..boxes.len()).collect();
        order.order_stably_by_key(|&at| by(&boxes[at].1));
        order
    };
    let (by_start, by_end) = (sorted(|range| range[0]), sorted(|range| range[1]));
    // Those that begin before this one ends, less those that end before it begins.
    let mut others = vec![0; boxes.len()];
    let (mut begun, mut ended) = (Tally(BTreeMap::new()), Tally(BTreeMap::new()));
    let mut next = by_start.iter().peekable();
    for &at in &by_end {
        while let Some(&other) = next.next_if(|&&other| boxes[other].1[0] <= boxes[at].1[1]) {
            begun.add(boxes[other].2);
        }
        others[at] = begun.like(boxes[at].2);
    }
    let mut next = by_end.iter().peekable();
    for &at in &by_start {
        while let Some(&other) = next.next_if(|&&other| boxes[other].1[1] < boxes[at].1[0]) {
            ended.add(boxes[other].2);
        }
        others[at] -= ended.like(boxes[at].2);
    }
    let mut alone = vec![false; all.len()];
    for (block, others) in boxes.iter().zip(others) {
        alone[block.0] = others == 1;
    }
    alone
}

/// What the totals have to do with the holes of the grid.
#[derive(Default)]
pub struct Claims {
    /// For each block, the holes that belong to it and to no other.
    pub holes: Vec<Vec<(u32, i64)>>,
    /// Some hole could belong to it.
    may_have: Vec<bool>,
    is_alone: Vec<bool>,
    common: Vec<Common>,
}

impl Claims {
    pub fn new(found: &Analysis) -> Claims {
        /// Holes that are looked at for all blocks together, before nor gives up.
        const MOST: usize = 50_000_000;
        let Some(totals) = &found.totals else { return Claims::default() };
        let blocks = &totals.blocks;
        let Some(grid) = found.grid.as_ref().filter(|grid| grid.one_row) else {
            let none = vec![false; blocks.len()];
            let holes = vec![Vec::new(); blocks.len()];
            return Claims { holes, may_have: none.clone(), is_alone: none, common: Vec::new() };
        };
        let common: Vec<Common> =
            blocks.iter().map(|block| Common::of(found, grid, block)).collect();
        let is_alone = are_alone(&common);
        let mut by_step: Vec<(i64, u32)> =
            grid.holes.iter().map(|&(key, step)| (step, key)).collect();
        by_step.order();
        let width = grid.keys.columns.len();
        let mut work = 0;
        let mut possible = |(block, common): (&Block, &Common)| -> Option<Vec<(u32, i64)>> {
            let Some(range) = common.range else { return Some(Vec::new()) };
            let holds = |hole: &(u32, i64)| common.holds(found, grid, *hole);
            if width > 0 && common.keys[..width].iter().all(|key| key.only.is_some()) {
                // All rows of the block have one key.
                let key = grid.keys.ids[found.at[block.rows[0] as usize] as usize];
                let here = &grid.holes[grid.holes.partition_point(|hole| hole.0 < key)..];
                let here = here.iter().take_while(|hole| hole.0 == key);
                return Some(here.copied().filter(holds).collect());
            }
            let [first, last] = range.map(|at| grid.steps.values[at as usize]);
            let from = by_step.partition_point(|hole| hole.0 < first);
            let to = by_step.partition_point(|hole| hole.0 <= last);
            work += to - from;
            let here = by_step[from..to].iter().map(|&(step, key)| (key, step));
            (work <= MOST).then(|| here.filter(holds).collect())
        };
        let possible: Vec<_> = blocks.iter().zip(&common).map(&mut possible).collect();
        let may_have =
            possible.iter().map(|holes| holes.as_ref().is_none_or(|x| !x.is_empty())).collect();
        let own = possible.into_iter().zip(blocks).zip(&is_alone).map(|((holes, block), alone)| {
            // If the rows are too many, or of too large amounts, no missing row explains it.
            let is_less = block.lacks.iter().flatten().any(|lack| lack.mantissa < 0);
            holes.filter(|_| *alone && !is_less).unwrap_or_default()
        });
        Claims { holes: own.collect(), may_have, is_alone, common }
    }
}

struct Loss<'f, 't, 'a> {
    found: &'f Analysis<'t, 'a>,
    unread: Option<&'f Unread>,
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
    claims: &'f Claims,
}

impl<'f, 't, 'a> Loss<'f, 't, 'a> {
    fn new(
        found: &'f Analysis<'t, 'a>,
        unread: Option<&'f Unread>,
        claims: &'f Claims,
        [grid, totals]: [bool; 2],
    ) -> Self {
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
            claims,
        }
    }

    fn of(&self, at: usize, row: u32) -> (Promise, Fate) {
        let table = self.found.view.table;
        let span = table.rows[row as usize];
        if !table.is_alone[row as usize] {
            return (Promise::Vanish, Fate::Lines);
        }
        let in_grid = self.in_grid(at);
        // With a row less, a key may be judged that was not before, and then the total would seem to
        // speak of one of its old holes.
        let is_told = || match in_grid {
            Fate::Kept => true,
            Fate::Edge => self.keeps_edge(at),
            _ => self.found.grid.is_none(),
        };
        let by_total = self.by_total(row).map(|differs| differs && is_told());
        // What holds for both.
        let stays = || {
            self.is_settled && self.found.view.is_same_without(row) && table.stays_without(&[span])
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
        let fills = |unread: &Unread| unread.may_fill(self.found.view.table, grid, (id, value));
        if self.unread.is_some_and(fills) {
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

    /// Would everything stay as it is without this first or last row of a key, but for the total?
    fn keeps_edge(&self, at: usize) -> bool {
        let Some(grid) = self.grid else { return false };
        let (id, step) = (grid.keys.ids[at], grid.steps.ids[at]);
        let key = &grid.of_key[id as usize];
        let rows = (self.found.view.rows.len() - 1) as u64;
        !grid.keys.columns.is_empty()
            && key.to - key.from > 6
            && key.has == key.due
            && grid.is_expected(step)
            && self.keeps_step(grid, step)
            && is_share(grid.cells.len() as u64 - 1, rows, 995)
            && self.keeps_others(grid, key, step)
    }

    /// With one key less at the steps between this first or last row of a key and its next one, would
    /// each of them be as unexpected as it is now?
    fn keeps_others(&self, grid: &Grid, key: &grid::Key, step: u32) -> bool {
        let of_key = &grid.cells[key.from..key.to];
        let (from, to) = match step == key.first {
            true => (step + 1, of_key[1] as u32),
            false => (of_key[of_key.len() - 2] as u32 + 1, step),
        };
        (from..to).all(|at| {
            let (present, active) = (grid.present[at as usize], grid.active[at as usize]);
            2 * present >= active || 2 * present < active - 1
        })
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
            && grid::are_few(grid.weak + 1, grid.base - 1)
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
        let (mut differs, mut is_clear) = (false, true);
        for ((&column, &right), lack) in totals.columns.iter().zip(&totals.right).zip(&block.lacks)
        {
            let amount = self.found.number(row, column);
            let (Some(amount), Some(lack)) = (amount, lack) else { continue };
            if amount.is_zero() {
                continue;
            }
            // Without an amount below zero the total seems to have rows too many, which has other
            // explanations.
            is_clear &= amount.mantissa > 0;
            differs = true;
            if !is_enough(right - usize::from(lack.is_zero()), totals.blocks.len()) {
                return None;
            }
        }
        let is_told =
            self.watches_totals && !self.claims.may_have[at as usize] && !block.is_short();
        Some(differs && is_clear && is_told)
    }

    /// Are all its cells known: from the key, the step and the total?
    fn is_rebuilt(&self, at: usize, row: u32) -> bool {
        let (Some(grid), Some(totals)) = (self.grid, &self.found.totals) else { return false };
        let of = self.block_of[row as usize] as usize;
        let (block, common) = (&totals.blocks[of], &self.claims.common[of]);
        let is_odd = |x: &Trait| x.odd == Some(row);
        if !self.claims.is_alone[of]
            || block.rows.len() < 3
            || is_odd(&common.step)
            || common.keys.iter().any(is_odd)
        {
            return false;
        }
        let of_step = grid.steps.ids[at];
        // Without it, would the block still span its step?
        let is_within = common.range.is_some_and(|[first, last]| {
            let steps =
                block.rows.iter().map(|&row| grid.steps.ids[self.found.at[row as usize] as usize]);
            let mut same = steps.filter(|&step| step == of_step);
            (first < of_step && of_step < last) || same.nth(1).is_some()
        });
        if !is_within {
            return false;
        }
        let columns = &self.found.view.table.columns;
        let step = of_step as usize;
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
