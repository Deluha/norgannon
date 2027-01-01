//! Keys and groups: which lines belong together, and what follows what among them.

use alloc::vec;
use alloc::vec::Vec;

use crate::hash::{Map, Seed};
use crate::kinds::{Kind, Kinds, Value};
use crate::settings::*;
use crate::sort::Sort;
use crate::words::is_fraction;

/// Stands before the first line of a group, if the file begins early enough to be sure of that.
pub const START: Kind = Kind::MAX - 1;
/// Stands after the last line of a group, if the file goes on long enough to be sure of that.
pub const END: Kind = Kind::MAX;
/// No kind at all, or one that nobody can know.
pub const NONE: Kind = Kind::MAX - 2;
/// Stands for every kind: a line that must exist but of which only the number is known.
pub const ANY: Kind = Kind::MAX - 3;

/// Where each log begins, if several were put into one text: the one that is checked, then the good
/// runs. Nothing that reaches from one into the next means anything.
#[derive(Clone)]
pub struct Files {
    starts: Vec<u32>,
    lines: u32,
}

impl Files {
    pub fn one(lines: u32) -> Files {
        Files { starts: Vec::from([0]), lines }
    }

    /// `starts` begins with 0.
    #[cfg(feature = "like")]
    pub fn several(starts: Vec<u32>, lines: u32) -> Files {
        Files { starts, lines }
    }

    /// How many lines are checked against the habits of the others. 0 if there are no others.
    pub fn checked(&self) -> u32 {
        self.starts.get(1).copied().unwrap_or(0)
    }

    /// In which log does this line stand?
    pub fn of(&self, line: u32) -> u32 {
        self.starts.partition_point(|&start| start <= line).saturating_sub(1) as u32
    }

    /// The first line of that log, and the first one behind it.
    pub fn around(&self, line: u32) -> (u32, u32) {
        let at = self.of(line) as usize;
        (self.starts[at], self.starts.get(at + 1).copied().unwrap_or(self.lines))
    }

    pub fn count(&self) -> u32 {
        self.starts.len() as u32
    }

    pub fn are_together(&self, a: u32, b: u32) -> bool {
        self.starts.len() == 1 || self.of(a) == self.of(b)
    }
}

/// The lines that share one key, as a part of `Grouping::lines`. If there are several logs, those of
/// one of them.
pub struct Group {
    /// `Value::MAX` for the group that is the whole file.
    pub key: Value,
    from: u32,
    to: u32,
}

/// One way of cutting the file into groups.
pub struct Grouping {
    pub groups: Vec<Group>,
    files: Files,
    lines: Vec<u32>,
    /// Nearly all steps inside a group are at most this many lines long. 0 for the whole file.
    reach: u32,
    /// What may be left of the reach when a line goes and takes its steps with it.
    least_reach: u32,
    /// What the reach may grow to if the lost steps were short ones.
    pub most_reach: u32,
    /// Groups of two lines or more. With fewer than `GROUPS` there would be no grouping.
    large: usize,
    /// Lines in the largest group.
    largest: u32,
    /// The group with exactly half the lines of the file. With one line fewer in the file it would
    /// be too large.
    half: Option<u32>,
    counts: Counts,
    /// Sorted by kind.
    longest: Vec<(Kind, Longest)>,
}

/// The two longest steps after, and before, a line of one kind, each with that line.
type Longest = [[(u32, u32); 2]; 2];

/// How often things came one after the other.
struct Counts {
    of: Map<Kind, u32>,
    pairs: Map<(Kind, Kind), u32>,
    triples: Map<(Kind, Kind, Kind), u32>,
    /// What came directly after, and directly before, each kind. Sorted.
    after: Map<Kind, Vec<Kind>>,
    /// What came directly after two kinds. Sorted.
    after_two: Map<(Kind, Kind), Vec<Kind>>,
    before: Map<Kind, Vec<Kind>>,
    /// How often each kind was followed, and preceded, by anything known.
    followed: Map<Kind, u32>,
    preceded: Map<Kind, u32>,
}

/// A gap that lines leave in a group when they go.
pub struct Hole {
    /// How many lines of the group stood before its end, the lost ones included.
    pub at: usize,
    /// The line before the left one, and the lines on either side.
    pub before: Option<u32>,
    pub left: Option<u32>,
    pub right: Option<u32>,
    /// Their kinds, START, END or NONE.
    pub ends: [Kind; 3],
}

/// One change of the counts, to be taken back later.
pub enum Change {
    One(Kind, i32),
    Pair([Kind; 2], i32),
    Triple([Kind; 3], i32),
    /// This pair was never seen before.
    New([Kind; 2]),
    /// Nor were these three.
    NewTriple([Kind; 3]),
}

fn change(count: &mut u32, by: i32) {
    *count = count.saturating_add_signed(by);
}

impl Counts {
    fn add_one(&mut self, kind: Kind, by: i32, undo: &mut Vec<Change>) {
        change(self.of.entry(kind).or_default(), by);
        undo.push(Change::One(kind, by));
    }

    fn add_pair(&mut self, pair: [Kind; 2], by: i32, undo: &mut Vec<Change>) {
        let [a, b] = pair;
        if pair.contains(&NONE) {
            return;
        }
        if !self.pairs.contains_key(&(a, b)) {
            for (list, kind) in [(self.after.entry(a), b), (self.before.entry(b), a)] {
                let list = list.or_default();
                if let Err(at) = list.binary_search(&kind) {
                    list.insert(at, kind);
                }
            }
            undo.push(Change::New(pair));
        }
        self.change_pair(pair, by);
        undo.push(Change::Pair(pair, by));
    }

    fn change_pair(&mut self, [a, b]: [Kind; 2], by: i32) {
        change(self.pairs.entry((a, b)).or_default(), by);
        change(self.followed.entry(a).or_default(), by);
        change(self.preceded.entry(b).or_default(), by);
    }

    fn add_triple(&mut self, three: [Kind; 3], by: i32, undo: &mut Vec<Change>) {
        if !three.contains(&NONE) {
            if !self.triples.contains_key(&(three[0], three[1], three[2])) {
                let list = self.after_two.entry((three[0], three[1])).or_default();
                if let Err(at) = list.binary_search(&three[2]) {
                    list.insert(at, three[2]);
                }
                undo.push(Change::NewTriple(three));
            }
            change(self.triples.entry((three[0], three[1], three[2])).or_default(), by);
            undo.push(Change::Triple(three, by));
        }
    }

    fn take_back(&mut self, change_made: Change) {
        match change_made {
            Change::One(kind, by) => change(self.of.entry(kind).or_default(), -by),
            Change::Pair(pair, by) => self.change_pair(pair, -by),
            Change::Triple([a, b, c], by) => {
                change(self.triples.entry((a, b, c)).or_default(), -by);
            }
            Change::NewTriple([a, b, c]) => {
                self.triples.remove(&(a, b, c));
                let list = self.after_two.entry((a, b)).or_default();
                if let Ok(at) = list.binary_search(&c) {
                    list.remove(at);
                }
            }
            Change::New([a, b]) => {
                self.pairs.remove(&(a, b));
                for (list, kind) in [(self.after.entry(a), b), (self.before.entry(b), a)] {
                    let list = list.or_default();
                    if let Ok(at) = list.binary_search(&kind) {
                        list.remove(at);
                    }
                }
            }
        }
    }
}

/// Where a line stands in one grouping.
#[derive(Clone, Copy)]
pub struct Place {
    pub grouping: u32,
    pub group: u32,
    /// Counted from 0 in its group.
    pub at: u32,
}

pub struct Groups {
    /// The first one is the whole file, as a single group.
    pub all: Vec<Grouping>,
    /// The groups of all groupings have numbers that follow each other. These are the first ones.
    first_group: Vec<u32>,
    /// The groups in which line `i` stands are `places[first_place[i]..first_place[i + 1]]`.
    first_place: Vec<u32>,
    places: Vec<u32>,
    /// The keys that stand on other lines too than those of their group, sorted, each with the place
    /// where these lines begin in `holders`.
    spread: Vec<(Value, u32)>,
    holders: Vec<u32>,
    pub files: Files,
}

/// Where a line stands. Only the groups are kept, because there are very many places. The rest is
/// found when it is asked for.
#[derive(Clone, Copy)]
pub struct Places<'g> {
    groups: &'g Groups,
    line: u32,
    of_line: &'g [u32],
}

impl<'g> Places<'g> {
    pub fn len(self) -> usize {
        self.of_line.len()
    }

    /// Sorted by grouping.
    pub fn iter(self) -> impl Iterator<Item = Place> + Clone + 'g {
        let Groups { all, first_group, .. } = self.groups;
        self.of_line.iter().map(move |&number| {
            let grouping = first_group.partition_point(|&first| first <= number) - 1;
            let (table, group) = (&all[grouping], number - first_group[grouping]);
            let before = |&line: &u32| line < self.line;
            let at = table.lines(&table.groups[group as usize]).partition_point(before) as u32;
            Place { grouping: grouping as u32, group, at }
        })
    }
}

impl Groups {
    /// `counted` is the slot with the number that runs through all lines, if there is one. It ties
    /// nothing together: another counter may only happen to pass the same numbers.
    pub fn find(kinds: &Kinds, counted: Option<usize>, files: &Files, seed: Seed) -> Groups {
        let shown = Shown::find(kinds, counted);
        let mut all = Vec::from([Grouping::whole(kinds, files, seed)]);
        let mut numbers = vec![NONE; kinds.count()];
        for (groups, lines) in shown.linked_columns(kinds, seed) {
            // Two programs may both begin with job 1.
            let split = groups.into_iter().flat_map(|Group { key, from, to }| {
                let of_key = &lines[from as usize..to as usize];
                let parts = of_key.chunk_by(|&a, &b| files.are_together(a, b));
                parts.scan(from, move |from, part| {
                    let group = Group { key, from: *from, to: *from + part.len() as u32 };
                    *from = group.to;
                    Some(group)
                })
            });
            let groups = split.collect();
            all.push(Grouping::new(groups, lines, kinds, &mut numbers, files, seed));
        }
        let (spread, holders) = shown.spread(&all[1..]);
        drop(shown);

        let mut first_group = Vec::with_capacity(all.len());
        let mut count = 0;
        for table in &all {
            first_group.push(count);
            count += table.groups.len() as u32;
        }
        let (first_place, places) = gather(kinds.lines() as usize, &|add| {
            for (table, &first) in all.iter().zip(&first_group).skip(1) {
                for (number, group) in (first..).zip(&table.groups) {
                    table.lines(group).iter().for_each(|&line| add(line, number));
                }
            }
        });
        Groups { all, first_group, first_place, places, spread, holders, files: files.clone() }
    }

    /// Does this line stand in so many groups, with so many slots, that it would take too long to ask
    /// what each of its numbers says about it in each of its groups? The loss of a line can change the
    /// answer, so it may only keep nor from promising, never from listening.
    pub fn is_crowded(&self, kinds: &Kinds, line: u32) -> bool {
        self.places(line).len() * kinds.slots(line).len() > MOST_NUMBERS
    }

    /// Where a line stands in each grouping but the whole file.
    pub fn places(&self, line: u32) -> Places<'_> {
        let at = line as usize;
        let of_line = self.first_place[at] as usize..self.first_place[at + 1] as usize;
        Places { groups: self, line, of_line: &self.places[of_line] }
    }

    /// The lines that have the key of a group anywhere, in any grouping or none.
    pub fn holders(&self, grouping: u32, group: u32) -> &[u32] {
        let table = &self.all[grouping as usize];
        let group = &table.groups[group as usize];
        let Ok(at) = self.spread.binary_search_by_key(&group.key, |x| x.0) else {
            return table.lines(group);
        };
        let to = self.spread.get(at + 1).map_or(self.holders.len(), |x| x.1 as usize);
        &self.holders[self.spread[at].1 as usize..to]
    }
}

/// Puts together what belongs to the same owner, without sorting: the things of owner `i` are
/// `things[from[i]..from[i + 1]]`, in the order in which they come. `each` is asked twice and hands
/// over every thing with its owner, both times the same.
pub fn gather<T: Copy + Default>(
    owners: usize,
    each: &dyn Fn(&mut dyn FnMut(u32, T)),
) -> (Vec<u32>, Vec<T>) {
    // While the things are put into their places, `from[i + 1]` is where the next one of `i` goes. In
    // the end that is where the things of `i + 1` begin.
    let mut from = vec![0u32; owners + 2];
    each(&mut |owner, _| from[owner as usize + 2] += 1);
    for at in 2..from.len() {
        from[at] += from[at - 1];
    }
    let mut things = vec![T::default(); from[owners + 1] as usize];
    each(&mut |owner, thing| {
        let next = &mut from[owner as usize + 1];
        things[*next as usize] = thing;
        *next += 1;
    });
    from.pop();
    (from, things)
}

fn may_be_key(value: &[u8]) -> bool {
    value.len() >= KEY_LENGTH && !is_fraction(value)
}

/// The groups of one grouping, and their lines one group after the other.
type Found = (Vec<Group>, Vec<u32>);

/// Every line on which a value stands that may be a key, and the column, sorted by value and then by
/// line. A column is one slot of one kind.
struct Shown {
    from: Vec<u32>,
    /// The column is NONE where the value cannot tie anything together.
    on: Vec<(u32, u32)>,
    columns: u32,
}

impl Shown {
    fn find(kinds: &Kinds, counted: Option<usize>) -> Shown {
        // The slots of a kind have numbers that follow each other, beginning here.
        let mut first_column = Vec::with_capacity(kinds.count());
        let mut columns = 0;
        for kind in 0..kinds.count() as Kind {
            first_column.push(columns);
            columns += kinds.slots(kinds.lines_of(kind)[0]).len() as u32;
        }
        let is_key: Vec<bool> = kinds.values.iter().map(|value| may_be_key(value)).collect();
        let (from, on) = gather(kinds.values.len(), &|add| {
            for line in 0..kinds.lines() {
                let column = first_column[kinds.of(line) as usize];
                for (slot, &value) in kinds.slots(line).iter().enumerate() {
                    if is_key[value as usize] {
                        let ties = slot < KEY_SLOTS && Some(slot) != counted;
                        add(value, (line, if ties { column + slot as u32 } else { NONE }));
                    }
                }
            }
        });
        Shown { from, on, columns }
    }

    fn of(&self, value: Value) -> &[(u32, u32)] {
        &self.on[self.from[value as usize] as usize..self.from[value as usize + 1] as usize]
    }

    /// For the keys that stand on other lines too than those of one of their groups: all their lines.
    fn spread(&self, all: &[Grouping]) -> (Vec<(Value, u32)>, Vec<u32>) {
        let lines = |value| self.of(value).chunk_by(|a, b| a.0 == b.0).map(|same| same[0].0);
        let mut spread: Vec<(Value, u32)> = Vec::new();
        // Counted once, because one key may have very many groups.
        let values = 0..self.from.len() as Value - 1;
        let count: Vec<u32> = values.map(|value| lines(value).count() as u32).collect();
        for table in all {
            let larger = table.groups.iter().filter(|x| count[x.key as usize] > x.to - x.from);
            spread.extend(larger.map(|group| (group.key, 0)));
        }
        spread.order();
        spread.dedup();
        let mut holders = Vec::new();
        for (value, from) in &mut spread {
            *from = holders.len() as u32;
            holders.extend(lines(*value));
        }
        (spread, holders)
    }

    /// Links the columns that hold the same keys, and gathers the lines of each key.
    fn linked_columns(&self, kinds: &Kinds, seed: Seed) -> Vec<Found> {
        let values = || 0..kinds.values.len() as Value;
        let columns = self.columns as usize;
        let near = (kinds.lines() as usize / NEAR_PART).max(NEAR_LINES) as u32;
        let mut shared: Map<(u32, u32), u32> = seed.map();
        let mut keys_in = vec![0u32; columns];
        // The last key that was seen in each column.
        let mut latest = vec![Value::MAX; columns];
        // The first line on which each column shows a key.
        let mut first: Vec<(u32, u32)> = Vec::new();
        for value in values() {
            first.clear();
            for &(line, column) in self.of(value).iter().filter(|x| x.1 != NONE) {
                if core::mem::replace(&mut latest[column as usize], value) != value {
                    first.push((line, column));
                    keys_in[column as usize] += 1;
                }
            }
            for (at, &(line, column)) in first.iter().enumerate() {
                let next = first[at + 1..].iter().take(NEXT_COLUMNS);
                for &(_, other) in next.take_while(|x| x.0 - line <= near) {
                    *shared.entry((column.min(other), column.max(other))).or_default() += 1;
                }
            }
        }
        // Linked columns have the smallest of them as their root, in whatever order they are linked.
        let mut parent: Vec<u32> = (0..self.columns).collect();
        for ((a, b), common) in shared {
            let smaller = keys_in[a as usize].min(keys_in[b as usize]) as usize;
            let common = common as usize;
            if common >= SHARED_KEYS && 100 * common >= SHARED_PERCENT * smaller {
                let (a, b) = (root(&mut parent, a), root(&mut parent, b));
                parent[a.max(b) as usize] = a.min(b);
            }
        }

        // The values come in order, and the lines of each value too. So nothing has to be sorted.
        let mut found: Vec<Found> = Vec::new();
        found.resize_with(columns, Default::default);
        for value in values() {
            for &(line, column) in self.of(value).iter().filter(|x| x.1 != NONE) {
                let (groups, lines) = &mut found[root(&mut parent, column) as usize];
                match groups.last_mut().filter(|group| group.key == value) {
                    // One line may show a key twice.
                    Some(_) if lines.last() == Some(&line) => {}
                    Some(group) => {
                        lines.push(line);
                        group.to += 1;
                    }
                    None => {
                        drop_large(groups, lines, kinds.lines());
                        let from = lines.len() as u32;
                        lines.push(line);
                        groups.push(Group { key: value, from, to: from + 1 });
                    }
                }
            }
        }
        found.retain_mut(|(groups, lines)| {
            drop_large(groups, lines, kinds.lines());
            lines.shrink_to_fit();
            groups.iter().filter(|group| group.to - group.from >= 2).count() >= GROUPS
        });
        found
    }
}

/// A key that is nearly everywhere ties nothing together. Takes the latest group away if it has more
/// than half of all lines.
fn drop_large(groups: &mut Vec<Group>, lines: &mut Vec<u32>, all: u32) {
    if let Some(last) = groups.pop_if(|group| group.to - group.from > all / 2) {
        lines.truncate(last.from as usize);
    }
}

fn root(parent: &mut [u32], mut at: u32) -> u32 {
    while parent[at as usize] != at {
        // Shortens the way for the next one who asks.
        parent[at as usize] = parent[parent[at as usize] as usize];
        at = parent[at as usize];
    }
    at
}

impl Grouping {
    /// The whole file as one group.
    fn whole(kinds: &Kinds, files: &Files, seed: Seed) -> Grouping {
        let n = kinds.lines();
        let all = Group { key: Value::MAX, from: 0, to: n };
        // The only line of a file may be half written. Then there is nothing to learn from.
        let groups = if n > 0 { Vec::from([all]) } else { Vec::new() };
        let mut table = Grouping::empty(groups, (0..n).collect(), files, seed);
        table.count(kinds, seed);
        table
    }

    /// `numbers` has room for a number for each kind, NONE before and after.
    fn new(
        groups: Vec<Group>,
        lines: Vec<u32>,
        kinds: &Kinds,
        numbers: &mut [u32],
        files: &Files,
        seed: Seed,
    ) -> Grouping {
        let mut table = Grouping::empty(groups, lines, files, seed);
        table.measure_steps(kinds, numbers);
        table.count(kinds, seed);
        table
    }

    fn empty(groups: Vec<Group>, lines: Vec<u32>, files: &Files, seed: Seed) -> Grouping {
        let counts = Counts {
            of: seed.map(),
            pairs: seed.map(),
            triples: seed.map(),
            after: seed.map(),
            after_two: seed.map(),
            before: seed.map(),
            followed: seed.map(),
            preceded: seed.map(),
        };
        Grouping {
            groups,
            files: files.clone(),
            lines,
            reach: 0,
            least_reach: 0,
            most_reach: 0,
            large: 0,
            largest: 0,
            half: None,
            counts,
            longest: Vec::new(),
        }
    }

    pub fn lines(&self, group: &Group) -> &[u32] {
        &self.lines[group.from as usize..group.to as usize]
    }

    /// How many groups have two lines or more.
    pub fn large(&self) -> u32 {
        self.large as u32
    }

    /// The lines that share their key with another one, if it is worth speaking of: the keys tie at
    /// least two kinds of line together, and at least half of them are seen twice. Otherwise 0.
    pub fn tied(&self, kinds: &Kinds) -> u32 {
        let large = self.groups.iter().filter(|group| group.to - group.from >= 2);
        let lines = large.map(|group| group.to - group.from).sum();
        let first = self.lines.first().map(|&line| kinds.of(line));
        let is_one_kind = self.lines.iter().all(|&line| Some(kinds.of(line)) == first);
        if is_one_kind || 2 * self.large < self.groups.len() { 0 } else { lines }
    }

    /// The lines of all groups, one group after the other.
    pub fn every_line(&self) -> &[u32] {
        &self.lines
    }

    /// Would this grouping still be there if a line of this group were gone?
    pub fn survives(&self, group: u32) -> bool {
        let is_pair = self.lines(&self.groups[group as usize]).len() == 2;
        (self.large > GROUPS || !is_pair) && self.half.is_none_or(|half| half == group)
    }

    /// Would this grouping still be there if all these lines were gone? If unsure, no. `touched` are
    /// its groups that lose any.
    pub fn survives_without(&self, touched: &[u32], gone: &[u32], lines: u32) -> bool {
        let small = touched.iter().filter(|&&group| {
            let lines = self.lines(&self.groups[group as usize]);
            let left = lines.iter().filter(|line| gone.binary_search(line).is_err());
            lines.len() >= 2 && left.take(2).count() < 2
        });
        self.large >= GROUPS + small.count()
            && 2 * u64::from(self.largest) <= u64::from(lines) - gone.len() as u64
    }

    fn measure_steps(&mut self, kinds: &Kinds, numbers: &mut [u32]) {
        let sizes = || (0..).zip(self.groups.iter().map(|group| group.to - group.from));
        self.large = sizes().filter(|(_, size)| *size >= 2).count();
        self.largest = sizes().map(|(_, size)| size).max().unwrap_or(0);
        let half = sizes().find(|(_, size)| 2 * u64::from(*size) == u64::from(kinds.lines()));
        self.half = half.map(|(group, _)| group);
        let mut steps = Vec::new();
        for group in &self.groups {
            for pair in self.lines[group.from as usize..group.to as usize].windows(2) {
                let step = pair[1] - pair[0];
                steps.push(step);
                for (side, &line) in pair.iter().enumerate() {
                    let kind = kinds.of(line);
                    let number = &mut numbers[kind as usize];
                    if *number == NONE {
                        *number = self.longest.len() as u32;
                        self.longest.push((kind, Longest::default()));
                    }
                    let two = &mut self.longest[*number as usize].1[side];
                    if step > two[0].0 {
                        *two = [(step, line), two[0]];
                    } else if step > two[1].0 {
                        two[1] = (step, line);
                    }
                }
            }
        }
        self.longest.iter().for_each(|(kind, _)| numbers[*kind as usize] = NONE);
        self.longest.order();
        let usual = steps.len() * REACH_PERCENT / 100;
        // Only the few that are looked at have to stand in their right places.
        steps.order_part_by(usual.saturating_sub(2)..usual + 3, Ord::cmp);
        let step = |at: usize| steps.get(at).map_or(0, |&step| step).max(LEAST_REACH);
        self.reach = step(usual);
        // Two steps fewer, and the lost line may have lain inside the one that now counts.
        self.least_reach = step(usual.saturating_sub(2)).saturating_sub(1).max(LEAST_REACH);
        self.most_reach = step((usual + 2).min(steps.len().saturating_sub(1)));
    }

    /// Takes lines out of the counts of one group, and tells which gaps they leave. `undo` can put
    /// them back. The steps and the reach stay as they are. `gone` is sorted.
    ///
    /// The work follows the number of lines that go, not the size of the group.
    pub fn take_out(
        &mut self,
        group: u32,
        kinds: &Kinds,
        gone: &[u32],
        undo: &mut Vec<Change>,
    ) -> Vec<Hole> {
        let about = &self.groups[group as usize];
        let lines = &self.lines[about.from as usize..about.to as usize];
        // Places count from 1 here. START stands at 0 and END behind the last line.
        let end = lines.len() + 1;
        let places: Vec<usize> = if gone.len() < lines.len() {
            gone.iter().filter_map(|line| Some(lines.binary_search(line).ok()? + 1)).collect()
        } else {
            let all = (1..).zip(lines);
            all.filter(|(_, line)| gone.binary_search(line).is_ok()).map(|(at, _)| at).collect()
        };
        let is_line = |at: usize| (1..end).contains(&at);
        let stays = |at: usize| !is_line(at) || places.binary_search(&at).is_err();
        let before = |at: usize| (0..at).rev().find(|&at| stays(at));
        let after = |at: usize| (at + 1..=end).find(|&at| stays(at));

        let old = self.marks(lines, kinds.lines(), &[]);
        let new = self.marks(lines, kinds.lines(), gone);
        let kind = |marks: [Kind; 2], at: usize| match at {
            0 => marks[0],
            at if at == end => marks[1],
            at => kinds.of(lines[at - 1]),
        };

        // What was counted around each line that goes, and around an end that changes.
        let changed = (old[0] != new[0]).then_some(0).into_iter();
        let changed = changed.chain(places.iter().copied());
        let changed = changed.chain((old[1] != new[1]).then_some(end));
        let (mut twos, mut threes) = (Vec::new(), Vec::new());
        for at in changed {
            twos.extend((at.saturating_sub(1)..=at).filter(|&from| from < end));
            threes.extend((at.saturating_sub(2)..=at).filter(|&from| from + 1 < end));
        }
        let counts = &mut self.counts;
        for list in [&mut twos, &mut threes] {
            list.order();
            list.dedup();
        }
        for at in twos.drain(..) {
            counts.add_pair([kind(old, at), kind(old, at + 1)], -1, undo);
        }
        for at in threes.drain(..) {
            let three = [kind(old, at), kind(old, at + 1), kind(old, at + 2)];
            counts.add_triple(three, -1, undo);
        }
        for &at in &places {
            counts.add_one(kinds.of(lines[at - 1]), -1, undo);
        }
        if places.len() == lines.len() {
            return Vec::new();
        }

        // What will be counted where the others meet.
        let mut holes = Vec::new();
        for &at in &places {
            if !stays(at - 1) {
                continue;
            }
            let (left, Some(right)) = (at - 1, after(at)) else { continue };
            twos.push(left);
            threes.push(left);
            threes.extend(before(left));
            let line = |at: usize| is_line(at).then(|| lines[at - 1]);
            holes.push(Hole {
                at: right - 1,
                before: before(left).and_then(line),
                left: line(left),
                right: line(right),
                ends: [
                    before(left).map_or(NONE, |at| kind(new, at)),
                    kind(new, left),
                    kind(new, right),
                ],
            });
        }
        if old[0] != new[0] {
            twos.push(0);
            threes.push(0);
        }
        if old[1] != new[1]
            && let Some(last) = before(end)
        {
            twos.push(last);
            threes.push(last);
            threes.extend(before(last));
        }
        for list in [&mut twos, &mut threes] {
            list.order();
            list.dedup();
        }
        for at in twos {
            if let Some(next) = after(at) {
                counts.add_pair([kind(new, at), kind(new, next)], 1, undo);
            }
        }
        for at in threes {
            if let Some(next) = after(at)
                && let Some(last) = after(next)
            {
                counts.add_triple([kind(new, at), kind(new, next), kind(new, last)], 1, undo);
            }
        }
        holes
    }

    /// START and END of a group, or NONE where nor cannot be sure, once some lines are gone.
    fn marks(&self, lines: &[u32], all: u32, gone: &[u32]) -> [Kind; 2] {
        let stays = |line: &&u32| gone.binary_search(line).is_err();
        let [Some(&first), Some(&last)] =
            [lines.iter().find(stays), lines.iter().rev().find(stays)]
        else {
            return [NONE; 2];
        };
        let less = |line: u32| line - gone.partition_point(|&other| other < line) as u32;
        let all = all - gone.len() as u32;
        let is_start = self.reach > 0 && less(first) > self.reach;
        let is_end = self.reach > 0 && all - less(last) > self.reach;
        [if is_start { START } else { NONE }, if is_end { END } else { NONE }]
    }

    pub fn marks_without(&self, group: u32, kinds: &Kinds, gone: &[u32]) -> [Kind; 2] {
        self.marks(self.lines(&self.groups[group as usize]), kinds.lines(), gone)
    }

    /// The next line of a group that stays.
    pub fn after(&self, group: u32, line: u32, gone: &[u32]) -> Option<u32> {
        let lines = self.lines(&self.groups[group as usize]);
        let from = lines.partition_point(|&other| other <= line);
        lines[from..].iter().find(|line| gone.binary_search(line).is_err()).copied()
    }

    /// The gap before a line of a group, or at its end, as it is when some lines are gone. If the
    /// line itself is gone, the gap is the one that it leaves. The last argument is what stands before
    /// the first line and after the last one.
    pub fn around(
        &self,
        group: u32,
        right: Option<u32>,
        kinds: &Kinds,
        gone: &[u32],
        [start, end]: [Kind; 2],
    ) -> Option<Hole> {
        let lines = self.lines(&self.groups[group as usize]);
        let at = match right {
            Some(right) => lines.binary_search(&right).ok()?,
            None => lines.len(),
        };
        let stays = |line: &&u32| gone.binary_search(line).is_err();
        let mut before = lines[..at].iter().rev().filter(stays).copied();
        let (left, before) = (before.next(), before.next());
        let right = lines[at..].iter().find(stays).copied();
        let kind = |line: Option<u32>, mark: Kind| line.map_or(mark, |line| kinds.of(line));
        // Before the first line stands the mark, and before the mark nothing.
        let z = if left.is_some() { kind(before, start) } else { NONE };
        let ends = [z, kind(left, start), kind(right, end)];
        let at = right.map_or(lines.len(), |right| lines.partition_point(|&line| line < right));
        Some(Hole { at, before, left, right, ends })
    }

    /// Takes back the latest changes first.
    pub fn put_back(&mut self, undo: Vec<Change>) {
        for change in undo.into_iter().rev() {
            self.counts.take_back(change);
        }
    }

    /// The kinds of a group in order, between START and END. The first and the last are NONE if the
    /// edge of the file is so near that more lines may lie beyond it.
    pub fn sequence(&self, group: &Group, kinds: &Kinds) -> Vec<Kind> {
        let lines = self.lines(group);
        let [start, end] = self.edges(lines);
        let mut out = Vec::with_capacity(lines.len() + 2);
        out.push(start);
        out.extend(lines.iter().map(|&line| kinds.of(line)));
        out.push(end);
        out
    }

    fn edges(&self, lines: &[u32]) -> [Kind; 2] {
        let (first, last) = (lines[0], lines[lines.len() - 1]);
        let is_start = self.reach > 0 && first - self.files.around(first).0 > self.reach;
        let is_end = self.reach > 0 && self.files.around(last).1 - last > self.reach;
        [if is_start { START } else { NONE }, if is_end { END } else { NONE }]
    }

    /// START and END of a group for which the first or the last kind of `sequence` is NONE only just:
    /// the reach may shrink by the loss of a line, and nor is then sure that the group is complete.
    pub fn nearly_known(&self, group: &Group) -> [Option<Kind>; 2] {
        let lines = self.lines(group);
        let (first, last) = (lines[0], lines[lines.len() - 1]);
        let steps = [first - self.files.around(first).0, self.files.around(last).1 - last];
        let is_nearly = |step: u32| self.reach > 0 && step <= self.reach && step > self.least_reach;
        [is_nearly(steps[0]).then_some(START), is_nearly(steps[1]).then_some(END)]
    }

    /// Counts what follows what. Of a log that is checked against good runs, each pair counts once, and
    /// only if the good runs do not have it: a log that lacks many lines must not turn that into a
    /// habit. A rule leaves out one pair for the gap that it looks at, so it must find one.
    fn count(&mut self, kinds: &Kinds, seed: Seed) {
        let checked = self.files.checked();
        // Each kind with the two before it, NONE if there are none or if they stand in another log:
        // how often that came in the good runs, and in the log that is checked. All else follows.
        let mut met: Map<(Kind, Kind, Kind), [u32; 2]> = seed.map();
        for group in &self.groups {
            let lines = self.lines(group);
            let [start, end] = self.edges(lines);
            let (mut z, mut a, mut left) = (NONE, start, lines[0]);
            let ends = [(lines[lines.len() - 1], end)].into_iter().filter(|x| x.1 != NONE);
            for (line, b) in lines.iter().map(|&line| (line, kinds.of(line))).chain(ends) {
                if !self.files.are_together(left, line) {
                    (z, a) = (NONE, NONE);
                }
                met.entry((z, a, b)).or_default()[usize::from(line < checked)] += 1;
                (z, a, left) = (a, b, line);
            }
        }
        let counts = &mut self.counts;
        for nth in 0..2 {
            for (&(z, a, b), times) in met.iter().filter(|x| x.1[nth] > 0) {
                // In the checked log only what was not seen before counts.
                let add = |count: &mut u32| {
                    let more = if nth == 0 { times[0] } else { u32::from(*count == 0) };
                    *count += more;
                    more
                };
                if b < NONE {
                    add(counts.of.entry(b).or_default());
                }
                if a != NONE {
                    let more = add(counts.pairs.entry((a, b)).or_default());
                    *counts.followed.entry(a).or_default() += more;
                    *counts.preceded.entry(b).or_default() += more;
                    if z != NONE {
                        add(counts.triples.entry((z, a, b)).or_default());
                    }
                }
            }
        }
        let mut pairs: Vec<(Kind, Kind)> = self.counts.pairs.keys().copied().collect();
        pairs.order();
        let mut triples: Vec<(Kind, Kind, Kind)> = self.counts.triples.keys().copied().collect();
        triples.order();
        for (a, b, c) in triples {
            self.counts.after_two.entry((a, b)).or_default().push(c);
        }
        for (a, b) in pairs {
            self.counts.after.entry(a).or_default().push(b);
            self.counts.before.entry(b).or_default().push(a);
        }
    }

    pub fn count_of(&self, kind: Kind) -> u32 {
        self.counts.of.get(&kind).copied().unwrap_or(0)
    }

    /// How often `b` came directly after `a`.
    pub fn pairs(&self, a: Kind, b: Kind) -> u32 {
        self.counts.pairs.get(&(a, b)).copied().unwrap_or(0)
    }

    pub fn triples(&self, a: Kind, b: Kind, c: Kind) -> u32 {
        self.counts.triples.get(&(a, b, c)).copied().unwrap_or(0)
    }

    /// What came directly after a kind, or directly before it, and how often anything did. Sorted,
    /// with START and END.
    pub fn beside(&self, kind: Kind, is_after: bool) -> (&[Kind], u32) {
        let counts = &self.counts;
        let (lists, all) = match is_after {
            true => (&counts.after, &counts.followed),
            false => (&counts.before, &counts.preceded),
        };
        (lists.get(&kind).map_or(&[], |list| list), all.get(&kind).copied().unwrap_or(0))
    }

    /// What came directly after `a`, or after `z` and `a`, and what came directly before `b`. A loss
    /// can bring any kind after three of one kind, so then `z` does not count.
    fn lists(&self, [z, a, b]: [Kind; 3]) -> [&[Kind]; 2] {
        let counts = &self.counts;
        let after = match z == NONE || z == a && a == b {
            true => counts.after.get(&a),
            false => counts.after_two.get(&(z, a)),
        };
        [after, counts.before.get(&b)].map(|list| list.map_or(&[][..], |list| list))
    }

    /// The kinds seen both directly after `a` and directly before `b`, sorted. With a kind `z` before
    /// `a`, at least those seen after both. Goes through the shorter list: one very common kind and
    /// thousands of rare ones would take too long.
    pub fn fitting(&self, key: [Kind; 3]) -> impl Iterator<Item = Kind> {
        let [after, before] = self.lists(key);
        let (short, long) =
            if after.len() <= before.len() { (after, before) } else { (before, after) };
        let both = short.iter().copied().filter(|kind| long.binary_search(kind).is_ok());
        both.filter(|&kind| kind < NONE)
    }

    /// Is this kind one of them?
    pub fn fits(&self, key: [Kind; 3], kind: Kind) -> bool {
        kind < NONE && self.lists(key).iter().all(|list| list.binary_search(&kind).is_ok())
    }

    /// There are no more of them than this.
    pub fn most_between(&self, key: [Kind; 3]) -> usize {
        let [after, before] = self.lists(key);
        after.len().min(before.len())
    }

    /// How far to look for the line that belongs after `line` (side 0) or before it (side 1): as
    /// far as the longest step beside another line of its kind. Its own step does not count,
    /// because it goes together with the line that is looked for.
    pub fn longest_step(&self, side: usize, kind: Kind, line: u32) -> u32 {
        self.other_step(side, kind, line).max(self.reach)
    }

    /// The same when it is unsure what the loss of a line changes. Not more than will be left.
    pub fn least_step(&self, side: usize, kind: Kind, line: u32) -> u32 {
        self.other_step(side, kind, line).saturating_sub(1).max(self.least_reach)
    }

    fn other_step(&self, side: usize, kind: Kind, line: u32) -> u32 {
        let Ok(at) = self.longest.binary_search_by_key(&kind, |x| x.0) else { return 0 };
        let two = self.longest[at].1[side].iter();
        two.filter(|x| x.1 != line).map(|x| x.0).max().unwrap_or(0)
    }
}
