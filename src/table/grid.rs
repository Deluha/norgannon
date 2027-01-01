//! Finding the grid: the columns that say which row it is, such as a shop and a day, of which
//! nearly every pair has a row. docs/tables.md section 2.

use alloc::vec;
use alloc::vec::Vec;

use crate::hash::{Map, Seed};

use super::read::{Column, DAY, Table, Unit, flag};

/// Fewer rows or steps or keys say nothing.
pub const LEAST_ROWS: usize = 20;
const LEAST_KEYS: u64 = 3;
const LEAST_STEPS: u64 = 5;
/// Of a longer list of columns only the first are tried.
pub const COLUMNS: usize = 14;
/// A step is not looked for in every number of a gap longer than this.
pub const LONGEST_GAP: i64 = 1000;
/// With daily data over so many days, a key may have days off.
const WEEKS: u32 = 56;
/// One row less can move several counts at once, but hardly by more than this.
pub const SLACK: u64 = 2;
/// No step stands in this row.
pub const NONE: u32 = u32::MAX;

/// Is `part` at least so many of 1,000 parts of `whole`?
pub fn is_share(part: u64, whole: u64, thousandths: u64) -> bool {
    1000 * part >= thousandths * whole
}

/// Steps that nobody has are told one by one if they are at most one, or one in twenty.
pub fn are_few(count: u64, steps: u64) -> bool {
    count <= 1 || 20 * count <= steps
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Step(Unit),
    Decimal,
    Text,
    /// More than one cell in a hundred is blank.
    Patchy,
}

/// What a column may be used for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Role {
    pub kind: Kind,
    pub is_key: bool,
    pub is_step: bool,
    /// Whole numbers from 1700 to 2100.
    pub is_years: bool,
}

/// What the cells of one column add up to, over the rows that are looked at.
pub struct Facts {
    tally: [u32; flag::ALL],
    pub count: Vec<u32>,
    distinct: u32,
}

impl Facts {
    fn of(column: &Column, rows: &[u32]) -> Facts {
        let mut count = vec![0u32; column.values.len()];
        rows.iter().for_each(|&row| count[column.ids[row as usize] as usize] += 1);
        let mut tally = [0; flag::ALL];
        for (&count, flags) in count.iter().zip(&column.flags) {
            for (bit, sum) in tally.iter_mut().enumerate() {
                *sum += if flags >> bit & 1 == 1 { count } else { 0 };
            }
        }
        let distinct = count.iter().filter(|&&count| count > 0).count() as u32;
        Facts { tally, count, distinct }
    }

    fn role(&self, rows: usize) -> Role {
        role(&self.tally, self.distinct, rows)
    }

    /// The same if one row less had this value.
    fn role_without(&self, column: &Column, id: u32, rows: usize) -> Role {
        let (mut tally, flags) = (self.tally, column.flags[id as usize]);
        for (bit, sum) in tally.iter_mut().enumerate() {
            *sum -= u32::from(flags >> bit & 1);
        }
        role(&tally, self.distinct - u32::from(self.count[id as usize] == 1), rows - 1)
    }
}

fn role(tally: &[u32; flag::ALL], distinct: u32, rows: usize) -> Role {
    let (rows, distinct) = (rows as u64, u64::from(distinct));
    let count = |flag: usize| u64::from(tally[flag]);
    let nearly_all = |flag: usize| is_share(count(flag), rows, 990);
    let kind = if !nearly_all(flag::FILLED) {
        Kind::Patchy
    } else if nearly_all(flag::DATE) {
        Kind::Step(Unit::Date)
    } else if nearly_all(flag::MONTH) {
        Kind::Step(Unit::Month)
    } else if nearly_all(flag::WHOLE) {
        Kind::Step(Unit::Whole)
    } else if 10 * count(flag::NUMERIC) > 9 * count(flag::FILLED) {
        Kind::Decimal
    } else {
        Kind::Text
    };
    let whole = kind == Kind::Step(Unit::Whole);
    Role {
        kind,
        is_key: (whole || kind == Kind::Text)
            && count(flag::LONG) == 0
            && distinct >= 2
            && 3 * distinct <= rows,
        is_step: matches!(kind, Kind::Step(_)) && distinct >= LEAST_STEPS,
        is_years: whole && count(flag::NO_YEAR) == 0,
    }
}

/// Some rows of a table, and what its columns may be used for because of them.
pub struct View<'t, 'a> {
    pub table: &'t Table<'a>,
    pub rows: Vec<u32>,
    pub facts: Vec<Facts>,
    pub roles: Vec<Role>,
    /// The columns of a date that is spread over a year, a month and a day. They are not read.
    pub spread: Option<[usize; 3]>,
    pub seed: Seed,
}

impl<'t, 'a> View<'t, 'a> {
    pub fn new(table: &'t Table<'a>, rows: Vec<u32>, seed: Seed) -> Self {
        let facts: Vec<Facts> = table.columns.iter().map(|x| Facts::of(x, &rows)).collect();
        let mut roles: Vec<Role> = facts.iter().map(|facts| facts.role(rows.len())).collect();
        let spread = spread_date(&table.columns, &roles);
        for &at in spread.iter().flatten() {
            roles[at] = Role { is_key: false, is_step: false, ..roles[at] };
        }
        View { table, rows, facts, roles, spread, seed }
    }

    /// Could every column be used for the same things without this row?
    pub fn is_same_without(&self, row: u32) -> bool {
        let columns = self.table.columns.iter().zip(&self.facts);
        columns.into_iter().all(|(column, facts)| {
            let without = facts.role_without(column, column.ids[row as usize], self.rows.len());
            without == facts.role(self.rows.len())
        })
    }

    fn keys_of(&self, columns: &[usize]) -> Keys {
        let ids = |column: usize| {
            let ids = &self.table.columns[column].ids;
            self.rows.iter().map(|&row| ids[row as usize])
        };
        let mut known = vec![NONE; columns.first().map_or(0, |&x| self.facts[x].count.len())];
        let mut pairs: Map<u64, u32> = self.seed.map();
        // Columns with few different values need no map, which is much slower.
        let values = |nth: usize| columns.get(nth).map_or(0, |&x| self.facts[x].count.len());
        let is_small = values(0) * values(1) <= 16 * self.rows.len();
        let mut table = vec![NONE; if is_small { values(0) * values(1) } else { 0 }];
        let mut keys = Keys { columns: columns.to_vec(), ids: Vec::new(), examples: Vec::new() };
        let mut number = |known: &mut u32, at: usize| {
            if *known == NONE {
                *known = keys.examples.len() as u32;
                keys.examples.push(self.rows[at]);
            }
            *known
        };
        // Numbered by where they first stand, so that no order in a map matters.
        keys.ids = match *columns {
            [] => {
                number(&mut { NONE }, 0);
                vec![0; self.rows.len()]
            }
            [one] => {
                (ids(one).enumerate()).map(|(at, id)| number(&mut known[id as usize], at)).collect()
            }
            [one, two, ..] if is_small => (ids(one).zip(ids(two)).enumerate())
                .map(|(at, (a, b))| number(&mut table[a as usize * values(1) + b as usize], at))
                .collect(),
            [one, two, ..] => (ids(one).zip(ids(two)).enumerate())
                .map(|(at, (a, b))| {
                    let pair = u64::from(a) << 32 | u64::from(b);
                    number(pairs.entry(pair).or_insert(NONE), at)
                })
                .collect(),
        };
        keys
    }

    fn steps_of(&self, column: usize, unit: Unit) -> Steps {
        let Column { ids, .. } = &self.table.columns[column];
        let count = &self.facts[column].count;
        let step = |id: usize| {
            let is_here = count[id] > 0;
            is_here.then(|| self.table.columns[column].step(id as u32, unit)).flatten()
        };
        let of_id: Vec<Option<i64>> = (0..count.len()).map(step).collect();
        let mut values: Vec<i64> = of_id.iter().flatten().copied().collect();
        values.sort_unstable();
        values.dedup();
        let at = |step: &Option<i64>| {
            step.map_or(NONE, |step| values.binary_search(&step).map_or(NONE, |at| at as u32))
        };
        let of_id: Vec<u32> = of_id.iter().map(at).collect();
        let ids = self.rows.iter().map(|&row| of_id[ids[row as usize] as usize]).collect();
        let is_calendar = unit != Unit::Whole || self.roles[column].is_years;
        Steps { column, unit, is_calendar, values, ids }
    }

    fn all_steps(&self) -> Vec<Steps> {
        let (mut dates, mut numbers) = (0, 0);
        let mut out = Vec::new();
        for (column, role) in self.roles.iter().enumerate().filter(|(_, role)| role.is_step) {
            let Kind::Step(unit) = role.kind else { continue };
            let count = if unit == Unit::Whole { &mut numbers } else { &mut dates };
            *count += 1;
            if *count <= COLUMNS {
                out.push(self.steps_of(column, unit));
            }
        }
        out
    }

    /// Every choice of so many key columns that is worth trying.
    fn all_keys(&self, width: usize, slack: u64) -> impl Iterator<Item = Keys> {
        let columns = self.roles.iter().enumerate().filter(|(_, role)| role.is_key);
        let columns: Vec<usize> = columns.map(|(column, _)| column).take(COLUMNS).collect();
        let chosen: Vec<Vec<usize>> = match width {
            1 => columns.iter().map(|&one| vec![one]).collect(),
            _ => {
                let others = |at: usize| columns[at + 1..].iter().map(move |&two| (at, two));
                let pairs = (0..columns.len()).flat_map(others);
                pairs.map(|(at, two)| vec![columns[at], two]).collect()
            }
        };
        chosen.into_iter().map(|chosen| self.keys_of(&chosen)).filter(move |keys| {
            let different = keys.examples.len() as u64;
            let distinct = |&column: &usize| u64::from(self.facts[column].distinct);
            let most = keys.columns.iter().map(distinct).max().unwrap_or(0);
            let is_decided = keys.columns.len() > 1 && different <= most;
            different >= LEAST_KEYS
                && 3 * different <= self.rows.len() as u64 + 3 * slack
                && !is_decided
        })
    }

    /// How many choices of so many key columns and a step are tried, about.
    pub fn tries(&self, width: usize) -> u64 {
        let keys = self.roles.iter().filter(|role| role.is_key).count().min(COLUMNS) as u64;
        let steps = self.roles.iter().filter(|role| role.is_step).count().min(2 * COLUMNS) as u64;
        // With two columns, each was tried alone before.
        steps * if width == 1 { keys } else { keys * (keys + 1) / 2 }
    }

    /// The best grid, if there is one.
    pub fn grid(&self) -> Option<Grid> {
        if self.rows.len() < LEAST_ROWS {
            return None;
        }
        let steps = self.all_steps();
        if steps.is_empty() {
            return None;
        }
        // One row for each cell is better than several, and a date with one key column is best of all.
        // So the others are not even tried once such a grid is found.
        for one_row in [true, false] {
            let mut best: Option<Grid> = None;
            for width in [1, 2] {
                for keys in self.all_keys(width, 0) {
                    let steps = steps.iter().filter(|x| fits(&keys, x));
                    for steps in steps.filter(|x| one_row || x.unit != Unit::Whole) {
                        let Some(grid) = fit(&keys, steps, one_row, 0) else { continue };
                        if best.as_ref().is_none_or(|best| grid.worth() > best.worth()) {
                            best = Some(grid);
                        }
                    }
                }
                // A date is better than a number, even with two key columns.
                let has_date = |best: &Grid| best.steps.unit != Unit::Whole;
                if one_row && best.as_ref().is_some_and(has_date) {
                    break;
                }
            }
            if best.is_some() {
                return best;
            }
        }
        None
    }

    /// Without a grid: one row per day, hour or month, if the rhythm is steady.
    pub fn series(&self) -> Option<Grid> {
        if self.rows.len() < LEAST_ROWS {
            return None;
        }
        let steps = self.all_steps().into_iter().filter(|steps| steps.unit != Unit::Whole);
        steps.into_iter().find_map(|steps| row_by_row(&self.keys_of(&[]), &steps, 0))
    }

    /// Is there another grid that might be the better one if a row were gone? Then nor cannot tell
    /// what it would say. `chosen` is what it uses now.
    pub fn has_rival(&self, chosen: Option<&Grid>) -> bool {
        let steps = self.all_steps();
        let is_series = |grid: &&Grid| grid.keys.columns.is_empty();
        if chosen.is_none_or(|grid| is_series(&grid)) && self.rows.len() > LEAST_ROWS {
            // An earlier column would be taken first.
            let mut earlier = steps.iter().filter(|steps| steps.unit != Unit::Whole);
            let own = chosen.map(|grid| grid.steps.column);
            let mut earlier = earlier.by_ref().take_while(|steps| Some(steps.column) != own);
            if earlier.any(|steps| row_by_row(&self.keys_of(&[]), steps, SLACK).is_some()) {
                return true;
            }
        }
        // Any grid with one row for each cell is better than none, and than one with several.
        let Some(chosen) = chosen.filter(|grid| grid.one_row && !is_series(grid)) else {
            let any = |keys: Keys| {
                let mut steps = steps.iter().filter(|steps| fits(&keys, steps));
                steps.any(|steps| fit(&keys, steps, true, SLACK).is_some())
            };
            return [1, 2].into_iter().any(|width| self.all_keys(width, SLACK).any(any));
        };
        // A date is taken before a number, and then one key column before two.
        let rank =
            |keys: &Keys, steps: &Steps| (steps.unit != Unit::Whole, keys.columns.len() == 1);
        let own = rank(&chosen.keys, &chosen.steps);
        let widths = if own == (true, true) { &[1][..] } else { &[1, 2] };
        widths.iter().flat_map(|&width| self.all_keys(width, SLACK)).any(|keys| {
            let steps = steps.iter().filter(|steps| {
                fits(&keys, steps) && rank(&keys, steps) >= own && !is_same(&keys, steps, chosen)
            });
            let mut rivals = steps
                .filter_map(|steps| Some((rank(&keys, steps), fit(&keys, steps, true, SLACK)?)));
            let most = chosen.raw_holes + 1;
            rivals.any(|(rank, rival)| rank > own || rival.sure_holes() <= most)
        })
    }
}

/// Two key columns need a step that means a moment.
fn fits(keys: &Keys, steps: &Steps) -> bool {
    !keys.columns.contains(&steps.column) && (keys.columns.len() == 1 || steps.is_calendar)
}

/// A shop's number and its name say the same, and so do the first and the last day of a week. What
/// happens to one grid then happens to the other.
fn is_same(keys: &Keys, steps: &Steps, chosen: &Grid) -> bool {
    let other = &chosen.steps;
    let distance = |steps: &Steps, at: usize| steps.values[at] - steps.values[0];
    keys.ids == chosen.keys.ids
        && steps.unit == other.unit
        && steps.is_calendar == other.is_calendar
        && steps.ids == other.ids
        && steps.values.len() == other.values.len()
        && (0..steps.values.len()).all(|at| distance(steps, at) == distance(other, at))
}

fn spread_date(columns: &[Column], roles: &[Role]) -> Option<[usize; 3]> {
    const NAMES: [&[&[u8]]; 3] = [
        &[b"year", b"yr", b"yyyy"],
        &[b"month", b"mon", b"mnth", b"mm"],
        &[b"day", b"dd", b"mday"],
    ];
    let find = |names: &[&[u8]]| {
        columns.iter().zip(roles).position(|(column, role)| {
            let name = column.name.text.trim_ascii().to_ascii_lowercase();
            role.kind == Kind::Step(Unit::Whole) && names.contains(&&name[..])
        })
    };
    Some([find(NAMES[0])?, find(NAMES[1])?, find(NAMES[2])?])
}

/// The key of each row, as a number.
#[derive(Clone, Default)]
pub struct Keys {
    /// None, one or two.
    pub columns: Vec<usize>,
    pub ids: Vec<u32>,
    /// The first row of each key.
    pub examples: Vec<u32>,
}

/// The step of each row, as its position among all steps.
#[derive(Clone)]
pub struct Steps {
    pub column: usize,
    pub unit: Unit,
    /// Dates, months and years.
    pub is_calendar: bool,
    pub values: Vec<i64>,
    pub ids: Vec<u32>,
}

/// The rows of one key. Steps are positions in `Steps::values`.
#[derive(Clone, Default)]
pub struct Key {
    /// Where its steps begin and end in `Grid::cells`.
    pub from: usize,
    pub to: usize,
    pub first: u32,
    pub last: u32,
    /// Its expected steps between its first and its last, and those it has.
    pub due: u32,
    pub has: u32,
    /// The same by weekday, before days off are taken out.
    pub due_on: [u32; 7],
    pub has_on: [u32; 7],
    /// One bit for each weekday on which it has hardly a row.
    pub closed: u8,
    pub is_regular: bool,
}

/// Steps that nobody has, from the first to the last, each a `size` after the other.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stretch {
    pub first: i64,
    pub last: i64,
    pub count: u64,
}

#[derive(Clone)]
pub struct Grid {
    pub keys: Keys,
    pub steps: Steps,
    /// One row for each key and step. Otherwise several may share them.
    pub one_row: bool,
    /// Key and step of all rows, sorted, each pair once, and how many rows have it.
    pub cells: Vec<u64>,
    pub copies: Vec<u32>,
    pub of_key: Vec<Key>,
    /// For each step: keys that have it, and keys of which it lies between the first and the last
    /// row. Keys with hardly a row are not asked.
    pub present: Vec<u32>,
    pub active: Vec<u32>,
    /// At least half of the keys have it, or the rhythm demands it.
    pub is_base: Vec<bool>,
    pub is_forced: Vec<bool>,
    pub base: u64,
    pub forced: u64,
    /// Steps that only the rhythm demands. If they are too many, none of them is expected.
    pub weak: u64,
    /// The usual distance between steps, how many distances are equal to it, and how many there are.
    pub size: i64,
    pub equal: u64,
    pub gaps: u64,
    pub is_steady: bool,
    /// Every expected step is a whole day, so a key may have weekdays off.
    pub has_days: bool,
    pub nobody: Vec<Stretch>,
    /// How many they are together.
    pub absent: u64,
    /// Keys and steps without a row, where there should be one. Steps that nobody has are among them
    /// if they are few.
    pub holes: Vec<(u32, i64)>,
    /// How many there were before rows with the wrong number of cells filled some of them. Grids are
    /// chosen by these.
    pub raw_holes: u64,
    /// Expected steps that two keys or more have.
    pub shared: u64,
    pub regular: u64,
}

pub fn weekday(step: i64) -> usize {
    step.div_euclid(DAY).rem_euclid(7) as usize
}

fn cell(key: u32, step: u32) -> u64 {
    u64::from(key) << 32 | u64::from(step)
}

impl Grid {
    /// The larger, the better: one row for each, then a moment over a number, then fewer columns,
    /// then fewer holes, then more rows.
    fn worth(&self) -> (bool, bool, usize, usize, u64) {
        let has = self.of_key.iter().filter(|key| key.is_regular);
        let covered = has.map(|key| (key.to - key.from) as u64).sum();
        let narrow = usize::MAX - self.keys.columns.len();
        (
            self.one_row,
            self.steps.unit != Unit::Whole,
            narrow,
            usize::MAX - self.holes.len(),
            covered,
        )
    }

    /// Holes that are left whichever row is deleted: that can make one key irregular, and one step,
    /// or all those that the rhythm demands, unexpected.
    fn sure_holes(&self) -> u64 {
        let most = |counts: Vec<u64>| counts.into_iter().max().unwrap_or(0);
        let mut of_key = vec![0; self.of_key.len()];
        let mut of_step = vec![0; self.steps.values.len()];
        let mut forced = 0;
        // A key that only the slack makes regular has no holes that count.
        let is_sure = |key: u32| {
            let key = &self.of_key[key as usize];
            // One step less, and all those that only the rhythm demands.
            let less = 1 + self.forced as u32;
            is_regular(key.has.saturating_sub(less), key.due.saturating_sub(less), 0)
                && is_regular(key.has.saturating_sub(1), key.due.saturating_sub(1), 0)
                && key.to - key.from > LEAST_STEPS as usize + 1
        };
        let sure = self.holes.iter().filter(|hole| is_sure(hole.0));
        let all = sure.clone().count() as u64;
        for &(key, step) in sure {
            of_key[key as usize] += 1;
            if let Ok(at) = self.steps.values.binary_search(&step) {
                of_step[at] += 1;
                forced += u64::from(self.is_forced[at]);
            } else {
                forced += 1;
            }
        }
        all.saturating_sub(most(of_key) + most(of_step) + forced)
    }

    pub fn is_expected(&self, step: u32) -> bool {
        self.is_base[step as usize] || self.is_forced[step as usize]
    }

    pub fn is_open(&self, key: &Key, step: i64) -> bool {
        key.closed == 0 || key.closed >> weekday(step) & 1 == 0
    }

    /// How many rows have this key and step.
    pub fn copies_of(&self, key: u32, step: u32) -> u32 {
        self.cells.binary_search(&cell(key, step)).map_or(0, |at| self.copies[at])
    }

    /// Expected steps, those that nobody has left out.
    pub fn expected(&self) -> u64 {
        self.base + self.forced
    }

    pub fn absent_for_all(&self) -> u64 {
        self.absent
    }

    pub fn nobody_is_told(&self) -> bool {
        are_few(self.absent_for_all(), self.expected())
    }

    fn steps_by(&self, key: &Key) -> impl Iterator<Item = u32> {
        self.cells[key.from..key.to].iter().map(|&cell| cell as u32)
    }
}

/// Which weekdays are days off: those with under a tenth of their rows.
pub fn days_off(due_on: &[u32; 7], has_on: &[u32; 7]) -> u8 {
    if due_on.iter().sum::<u32>() < WEEKS {
        return 0;
    }
    let is_off = |day: &usize| due_on[*day] > 0 && 10 * has_on[*day] < due_on[*day];
    (0..7).filter(is_off).fold(0, |bits, day| bits | 1 << day)
}

/// Is a key with so many of its steps judged at all?
pub fn is_regular(has: u32, due: u32, slack: u64) -> bool {
    u64::from(due) + slack >= LEAST_STEPS && is_share(u64::from(has) + slack, due.into(), 900)
}

/// What share of the distances must be equal for a steady rhythm.
pub fn steady_share(unit: Unit) -> u64 {
    if unit == Unit::Date { 950 } else { 900 }
}

/// The commonest distance between neighbours, how many have it, and how many there are.
fn rhythm(steps: &[i64]) -> (i64, u64, u64) {
    let mut gaps: Vec<i64> = steps.windows(2).map(|pair| pair[1] - pair[0]).collect();
    gaps.sort_unstable();
    let runs = gaps.chunk_by(|a, b| a == b).map(|run| (run.len() as u64, run[0]));
    let most = runs.max_by_key(|&(count, size)| (count, i64::MAX - size));
    most.map_or((1, 0, 0), |(count, size)| (size, count, gaps.len() as u64))
}

/// How many rows have a pair that stands further up already. Most choices of columns fail here, so it
/// must be quick: it stops when there are more than `most`.
fn count_twice<'p>(
    pairs: impl Iterator<Item = (&'p u32, &'p u32)>,
    keys: usize,
    steps: usize,
    most: Option<u64>,
) -> u64 {
    // One bit for each possible pair, unless that would take much more room than the pairs.
    if keys.saturating_mul(steps) <= 1 << 26 {
        let mut seen = vec![0u64; keys * steps / 64 + 1];
        let mut count = 0;
        for (&key, &step) in pairs {
            let at = key as usize * steps + step as usize;
            let bit = 1 << (at % 64);
            count += u64::from(seen[at / 64] & bit != 0);
            seen[at / 64] |= bit;
            if most.is_some_and(|most| count > most) {
                break;
            }
        }
        return count;
    }
    let mut all: Vec<u64> = pairs.map(|(&key, &step)| cell(key, step)).collect();
    let rows = all.len();
    all.sort_unstable();
    all.dedup();
    (rows - all.len()) as u64
}

/// Tries one choice of key and step columns. `slack` is added to every count that must be large
/// enough, to find out what might pass with one row less.
fn fit(keys: &Keys, steps: &Steps, one_row: bool, slack: u64) -> Option<Grid> {
    let all = keys.ids.len() as u64;
    let pairs = || keys.ids.iter().zip(&steps.ids).filter(|(_, step)| **step != NONE);
    // Rows that may have a pair that another row has already.
    let most = all / 200 + slack;
    let twice =
        count_twice(pairs(), keys.examples.len(), steps.values.len(), one_row.then_some(most));
    let blank = all - pairs().count() as u64;
    if one_row != is_share(all - blank - twice + slack, all, 995) {
        return None;
    }
    let mut cells: Vec<u64> = pairs().map(|(&key, &step)| cell(key, step)).collect();
    cells.sort_unstable();
    let copies: Vec<u32> = cells.chunk_by(|a, b| a == b).map(|run| run.len() as u32).collect();
    cells.dedup();

    let mut of_key = vec![Key::default(); keys.examples.len()];
    let mut from = 0;
    for run in cells.chunk_by(|a, b| a >> 32 == b >> 32) {
        let key = &mut of_key[(run[0] >> 32) as usize];
        (key.from, key.to) = (from, from + run.len());
        (key.first, key.last) = (run[0] as u32, run[run.len() - 1] as u32);
        from = key.to;
    }
    let is_long = |key: &Key| (key.to - key.from) as u64 >= LEAST_STEPS;
    let with_rows = of_key.iter().filter(|key| key.to > key.from).count() as u64;
    if (of_key.iter().filter(|key| is_long(key)).count() as u64) < LEAST_KEYS {
        return None;
    }

    // A step is expected if at least half of the keys active at that moment have it. That way
    // weekends and holidays need no calendar.
    let n = steps.values.len();
    let (mut present, mut active) = (vec![0u32; n], vec![0u32; n]);
    let mut ends = vec![0u32; n];
    for key in of_key.iter().filter(|key| is_long(key)) {
        active[key.first as usize] += 1;
        ends[key.last as usize] += 1;
        cells[key.from..key.to].iter().for_each(|&cell| present[cell as u32 as usize] += 1);
    }
    let mut running = 0;
    for (active, ends) in active.iter_mut().zip(&ends) {
        running += *active;
        *active = running;
        running -= ends;
    }
    let is_base: Vec<bool> =
        present.iter().zip(&active).map(|(&p, &a)| p > 0 && 2 * p >= a).collect();
    let mut grid = Grid {
        keys: keys.clone(),
        steps: steps.clone(),
        one_row,
        cells,
        copies,
        of_key,
        present,
        active,
        is_forced: vec![false; n],
        base: is_base.iter().filter(|is| **is).count() as u64,
        is_base,
        forced: 0,
        weak: 0,
        size: 1,
        equal: 0,
        gaps: 0,
        is_steady: false,
        has_days: false,
        nobody: Vec::new(),
        absent: 0,
        holes: Vec::new(),
        raw_holes: 0,
        shared: 0,
        regular: 0,
    };
    if grid.base + slack < LEAST_STEPS || grid.base < 2 {
        return None;
    }
    grid.keep_time(slack);
    grid.judge_keys(slack);

    let of_all =
        |part: u64, whole: u64, thousandths: u64| is_share(part + slack, whole, thousandths);
    let is_even = of_all(grid.equal, grid.gaps, 900);
    let shared = (0..n as u32).filter(|&at| grid.is_expected(at) && grid.present[at as usize] >= 2);
    grid.shared = shared.count() as u64;
    let passes = grid.regular + slack >= LEAST_KEYS
        && of_all(grid.regular, with_rows, 500)
        && of_all(grid.shared, grid.expected(), 800)
        && (steps.unit != Unit::Whole || is_even)
        // A day without a sale is possible, so more is asked where rows can share a cell.
        && (one_row || (is_even && grid.regular >= 5 && of_all(grid.regular, with_rows, 800)));
    if !passes {
        return None;
    }
    grid.list_holes();
    Some(grid)
}

/// One row for each step, and no key. The single key has no name.
fn row_by_row(keys: &Keys, steps: &Steps, slack: u64) -> Option<Grid> {
    let all = keys.ids.len() as u64;
    let n = steps.values.len();
    let mut cells: Vec<u64> =
        steps.ids.iter().filter(|&&step| step != NONE).map(|&step| cell(0, step)).collect();
    cells.sort_unstable();
    let copies = cells.chunk_by(|a, b| a == b).map(|run| run.len() as u32).collect();
    cells.dedup();
    if !is_share(n as u64 + slack, all, 995) || n < 2 {
        return None;
    }
    let only = Key {
        from: 0,
        to: n,
        first: 0,
        last: n as u32 - 1,
        due: n as u32,
        has: n as u32,
        is_regular: true,
        ..Key::default()
    };
    let mut grid = Grid {
        keys: keys.clone(),
        steps: steps.clone(),
        one_row: true,
        cells,
        copies,
        of_key: vec![only],
        present: vec![1; n],
        active: vec![1; n],
        is_base: vec![true; n],
        is_forced: vec![false; n],
        base: n as u64,
        forced: 0,
        weak: 0,
        size: 1,
        equal: 0,
        gaps: 0,
        is_steady: false,
        has_days: false,
        nobody: Vec::new(),
        absent: 0,
        holes: Vec::new(),
        raw_holes: 0,
        shared: 0,
        regular: 1,
    };
    grid.keep_time(slack);
    let absent = grid.absent_for_all().saturating_sub(slack);
    let is_steady = is_share(grid.equal + slack, grid.gaps, 950) && are_few(absent, grid.base);
    if !is_steady {
        return None;
    }
    grid.list_holes();
    Some(grid)
}

impl Grid {
    /// With a steady rhythm, steps that fewer than half of the keys have, or none, are expected as
    /// well. They are the bad days, not days off.
    fn keep_time(&mut self, slack: u64) {
        let base: Vec<usize> = (0..self.is_base.len()).filter(|&at| self.is_base[at]).collect();
        let values = &self.steps.values;
        let times: Vec<i64> = base.iter().map(|&at| values[at]).collect();
        (self.size, self.equal, self.gaps) = rhythm(&times);
        let share = steady_share(self.steps.unit);
        self.is_steady = is_share(self.equal + slack, self.gaps, share);
        if !self.is_steady {
            return;
        }
        let size = self.size;
        let mut forced = Vec::new();
        for pair in base.windows(2) {
            let (from, to) = (values[pair[0]], values[pair[1]]);
            if to - from == size || (to - from) % size != 0 || to - from >= LONGEST_GAP * size {
                continue;
            }
            // The steps in between that somebody has, and after them the next one.
            let mut last = from;
            for (at, &step) in values.iter().enumerate().take(pair[1] + 1).skip(pair[0] + 1) {
                if (step - from) % size != 0 {
                    continue;
                }
                if step - last > size {
                    let (first, last) = (last + size, step - size);
                    let count = ((last - first) / size + 1) as u64;
                    self.nobody.push(Stretch { first, last, count });
                }
                last = step;
                if at < pair[1] {
                    forced.push(at);
                }
            }
        }
        self.weak = forced.len() as u64;
        if self.steps.is_calendar && are_few(forced.len() as u64, self.base) {
            self.forced = forced.len() as u64;
            forced.into_iter().for_each(|at| self.is_forced[at] = true);
        }
        self.absent = self.nobody.iter().map(|stretch| stretch.count).sum();
        if !self.steps.is_calendar && !self.nobody_is_told() {
            self.nobody.clear();
            self.absent = 0;
        }
    }

    /// How full each key is between its first and its last row.
    fn judge_keys(&mut self, slack: u64) {
        let values = &self.steps.values;
        let is_expected: Vec<bool> =
            (0..values.len() as u32).map(|at| self.is_expected(at)).collect();
        let expected =
            || values.iter().zip(&is_expected).filter(|(_, is)| **is).map(|(step, _)| *step);
        let has_days = self.steps.unit == Unit::Date && expected().all(|step| step % DAY == 0);
        // So many expected steps stand before each step, by weekday if that means anything.
        let mut before = vec![[0u32; 7]; values.len() + 1];
        for (at, &step) in values.iter().enumerate() {
            before[at + 1] = before[at];
            before[at + 1][if has_days { weekday(step) } else { 0 }] += u32::from(is_expected[at]);
        }
        for key in self.of_key.iter_mut().filter(|key| (key.to - key.from) as u64 >= LEAST_STEPS) {
            let (from, to) = (before[key.first as usize], before[key.last as usize + 1]);
            key.due_on = core::array::from_fn(|day| to[day] - from[day]);
            for &cell in &self.cells[key.from..key.to] {
                let at = cell as u32 as usize;
                let day = if has_days { weekday(values[at]) } else { 0 };
                key.has_on[day] += u32::from(is_expected[at]);
            }
            key.closed = if has_days { days_off(&key.due_on, &key.has_on) } else { 0 };
            (key.has, key.due) = counted(key);
            key.is_regular = is_regular(key.has, key.due, slack);
        }
        self.has_days = has_days;
        self.regular = self.of_key.iter().filter(|key| key.is_regular).count() as u64;
    }

    fn list_holes(&mut self) {
        let (values, size) = (&self.steps.values, self.size);
        let expected: Vec<u32> =
            (0..values.len() as u32).filter(|&at| self.is_expected(at)).collect();
        let told = if self.nobody_is_told() { &self.nobody[..] } else { &[] };
        let told: Vec<i64> = told
            .iter()
            .flat_map(|x| (0..x.count as i64).map(move |nth| x.first + nth * size))
            .collect();
        let mut holes = Vec::new();
        for (id, key) in self.of_key.iter().enumerate().filter(|(_, key)| key.is_regular) {
            let mut own = self.steps_by(key).peekable();
            let due = &expected[expected.partition_point(|&at| at < key.first)..];
            for &at in due.iter().take_while(|&&at| at <= key.last) {
                while own.next_if(|&own| own < at).is_some() {}
                if own.next_if_eq(&at).is_none() {
                    let step = values[at as usize];
                    holes.extend(self.is_open(key, step).then_some((id as u32, step)));
                }
            }
            let [first, last] = [key.first, key.last].map(|at| values[at as usize]);
            let here = &told[told.partition_point(|&step| step < first)..];
            let here = here.iter().take_while(|&&step| step < last);
            holes.extend(here.filter(|step| self.is_open(key, **step)).map(|&x| (id as u32, x)));
        }
        holes.sort_unstable();
        self.holes = holes;
    }
}

/// The steps a key has and those it should have, without its days off.
pub fn counted(key: &Key) -> (u32, u32) {
    let open = |counts: &[u32; 7]| {
        (0..7).filter(|day| key.closed >> day & 1 == 0).map(|day| counts[day]).sum::<u32>()
    };
    (open(&key.has_on), open(&key.due_on))
}
