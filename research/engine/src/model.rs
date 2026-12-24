//! What the engine learns from a record: kinds, values, groups of lines sharing a key, how often
//! one kind follows another, and rhythms (numbers and clocks that move by a constant step).

use crate::kinds::find_kinds;
use crate::record::Record;
use crate::settings::*;
use crate::tokens::{shape_of, tokens, Shape};
use std::collections::{BTreeMap, HashMap};

pub type Kind = u32;
pub type Value = u32;
/// One value position of one kind of line.
pub type Column = (Kind, usize);

/// Stands before the first line of a group, when the file reaches back far enough to be sure.
pub const START: Kind = u32::MAX - 1;
/// Stands after the last line of a group, when the file goes on long enough to be sure.
pub const END: Kind = u32::MAX;
/// A line that must exist but whose kind is not known.
pub const ANY: Kind = u32::MAX - 2;
/// No kind at all.
pub const NONE: Kind = u32::MAX - 3;
/// The key of the one group that holds every line.
pub const WHOLE: Value = u32::MAX;

pub struct Line {
    pub kind: Kind,
    pub values: Vec<Value>,
    pub time: i64,
}

/// What a rhythm counts.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Beat {
    /// The number in this column.
    Number(usize),
    /// The time of the line.
    Clock,
}

/// The usual step of a rhythm and how many of its steps are regular.
#[derive(Clone, Copy)]
pub struct Rhythm {
    pub step: i64,
    pub regular: usize,
    pub total: usize,
    /// The middle step of a clock can move when a line goes: how far down and up, and the fewest
    /// regular steps there would then be.
    pub range: (i64, i64),
    pub least: usize,
    /// How many more of its irregular steps could then look like missing lines.
    pub more_gaps: usize,
}

/// One way of cutting the file into groups. Grouping 0 is the whole file as a single group; each
/// of the others gathers the lines that share a value in a set of linked key columns.
#[derive(Default)]
pub struct Grouping {
    /// Key value to line numbers, in file order.
    pub groups: BTreeMap<Value, Vec<u32>>,
    /// 95 of 100 steps inside a group are at most this many lines long.
    pub reach: usize,
    /// How often each kind occurs in the groups.
    pub count: HashMap<Kind, u32>,
    /// How often b came directly after a, and c after b after a.
    pub pairs: HashMap<(Kind, Kind), u32>,
    pub triples: HashMap<(Kind, Kind, Kind), u32>,
    /// How often a kind was followed, or preceded, by anything known.
    pub followed: HashMap<Kind, u32>,
    pub preceded: HashMap<Kind, u32>,
    /// The kinds seen directly after, and directly before, each kind. Sorted.
    pub after: HashMap<Kind, Vec<Kind>>,
    pub before: HashMap<Kind, Vec<Kind>>,
    /// Where each pair was seen.
    pub places: HashMap<(Kind, Kind), Vec<(u32, u32)>>,
    pub rhythms: HashMap<(Kind, Beat), Rhythm>,
    /// The two longest steps seen after, and before, a line of each kind, and which line it was.
    pub longest: [HashMap<Kind, [(usize, u32); 2]>; 2],
}

/// Where a line stands in one grouping.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub grouping: usize,
    pub key: Value,
    pub at: usize,
}

pub struct Model {
    pub lines: Vec<Line>,
    pub values: Vec<String>,
    /// The values that are whole numbers.
    pub numbers: Vec<Option<i64>>,
    pub kinds: Vec<String>,
    pub lines_of: Vec<Vec<usize>>,
    pub groupings: Vec<Grouping>,
    /// For each kind, those that differ from it in a single fixed word.
    pub sisters: Vec<Vec<Kind>>,
    pub places_of: Vec<Vec<Place>>,
    /// Lines without which the kinds would be others.
    pub needed: Vec<bool>,
}

impl Grouping {
    /// How far to look for the line that should follow `line` (side 0) or come before it (side 1):
    /// as far as the longest step seen beside another line of its kind. Its own step does not
    /// count, because it would go together with the line that is looked for.
    pub fn longest_step(&self, side: usize, kind: Kind, line: usize) -> usize {
        let two = self.longest[side].get(&kind).copied().unwrap_or_default();
        let other = two.iter().filter(|x| x.1 as usize != line).map(|x| x.0).max();
        self.reach.max(other.unwrap_or(0))
    }
}

impl Model {
    pub fn learn(record: &Record) -> Model {
        let text: Vec<&str> = record.lines.iter().map(|l| l.as_str()).collect();
        let found = find_kinds(&text);
        let mut ids: HashMap<&str, Value> = HashMap::new();
        let mut values: Vec<String> = vec![];
        let mut lines = vec![];
        for (i, words) in found.values.iter().enumerate() {
            let row = words.iter().map(|&w| {
                *ids.entry(w).or_insert_with(|| {
                    values.push(w.to_string());
                    values.len() as Value - 1
                })
            });
            lines.push(Line {
                kind: found.of_line[i],
                values: row.collect(),
                time: record.times[i],
            });
        }
        let mut lines_of = vec![vec![]; found.text.len()];
        for (i, line) in lines.iter().enumerate() {
            lines_of[line.kind as usize].push(i);
        }
        let mut model = Model {
            numbers: values.iter().map(|v| v.parse().ok()).collect(),
            places_of: vec![vec![]; lines.len()],
            lines,
            values,
            sisters: sisters(&found.text),
            kinds: found.text,
            needed: found.needed,
            lines_of,
            groupings: vec![],
        };
        for (index, groups) in find_groupings(&model).into_iter().enumerate() {
            let grouping = model.count(index, groups);
            for (&key, group) in &grouping.groups {
                for (at, &i) in group.iter().enumerate() {
                    model.places_of[i as usize].push(Place { grouping: index, key, at });
                }
            }
            model.groupings.push(grouping);
        }
        model
    }

    pub fn kind(&self, line: usize) -> Kind {
        self.lines[line].kind
    }

    /// The number at one position of a line, if there is one.
    pub fn number(&self, line: usize, slot: usize) -> Option<i64> {
        self.numbers[*self.lines[line].values.get(slot)? as usize]
    }

    /// The rhythms that may run through a group: for each kind of line its times and each of its
    /// numbers, with the line each comes from. ANY stands for a number shared by all kinds.
    pub fn streams(&self, g: usize, group: &[u32]) -> BTreeMap<(Kind, Beat), Vec<(usize, i64)>> {
        let mut out: BTreeMap<(Kind, Beat), Vec<(usize, i64)>> = BTreeMap::new();
        for i in group.iter().map(|&i| i as usize) {
            let line = &self.lines[i];
            out.entry((line.kind, Beat::Clock)).or_default().push((i, line.time));
            for (slot, &v) in line.values.iter().enumerate() {
                let Some(number) = self.numbers[v as usize] else { continue };
                out.entry((line.kind, Beat::Number(slot))).or_default().push((i, number));
                if g == 0 && slot < SHARED_COUNTERS {
                    out.entry((ANY, Beat::Number(slot))).or_default().push((i, number));
                }
            }
        }
        out
    }

    /// The kinds of a group in order, between START and END. `None` where the edge of the file
    /// leaves it unknown whether the group really starts or stops there.
    pub fn sequence(&self, table: &Grouping, group: &[u32]) -> Vec<Option<Kind>> {
        let (first, last) = (group[0] as usize, group[group.len() - 1] as usize);
        let starts = table.reach > 0 && first > table.reach;
        let ends = table.reach > 0 && last + table.reach < self.lines.len();
        let mut out = vec![starts.then_some(START)];
        out.extend(group.iter().map(|&i| Some(self.kind(i as usize))));
        out.push(ends.then_some(END));
        out
    }

    fn count(&self, index: usize, groups: BTreeMap<Value, Vec<u32>>) -> Grouping {
        let mut table = Grouping::default();
        let mut steps: Vec<u32> = vec![];
        for w in groups.values().filter(|_| index > 0).flat_map(|g| g.windows(2)) {
            steps.push(w[1] - w[0]);
            let step = (w[1] - w[0]) as usize;
            for (side, line) in [(0, w[0]), (1, w[1])] {
                let two = table.longest[side].entry(self.kind(line as usize)).or_default();
                if step > two[0].0 {
                    *two = [(step, line), two[0]];
                } else if step > two[1].0 {
                    two[1] = (step, line);
                }
            }
        }
        steps.sort_unstable();
        if index > 0 {
            table.reach = steps.get(steps.len() * 95 / 100).map_or(3, |&s| s.max(3) as usize);
        }
        let mut moves: HashMap<(Kind, Beat), Vec<i64>> = HashMap::new();
        for group in groups.values() {
            self.tally(&mut table, group, 1);
            for (key, stream) in self.streams(index, group) {
                moves.entry(key).or_default().extend(stream.windows(2).map(|w| w[1].1 - w[0].1));
            }
            for w in group.windows(2) {
                let pair = (self.kind(w[0] as usize), self.kind(w[1] as usize));
                table.places.entry(pair).or_default().push((w[0], w[1]));
            }
        }
        moves.retain(|_, steps| !steps.is_empty());
        table.places.values_mut().for_each(|v| v.sort_unstable());
        table.rhythms = moves.into_iter().map(|(k, v)| (k, rhythm(k.1, v))).collect();
        table.groups = groups;
        table
    }

    /// Adds what one group contributes to the counts of neighbours, or takes it away (sign -1).
    pub fn tally(&self, table: &mut Grouping, group: &[u32], sign: i32) {
        fn add<K: std::hash::Hash + Eq>(table: &mut HashMap<K, u32>, key: K, sign: i32) {
            let n = table.entry(key).or_default();
            *n = n.checked_add_signed(sign).expect("a count below zero");
        }
        let list = |table: &mut HashMap<Kind, Vec<Kind>>, at: Kind, new: Kind| {
            let list = table.entry(at).or_default();
            if let Err(place) = list.binary_search(&new) {
                list.insert(place, new);
            }
        };
        let sequence = self.sequence(table, group);
        for pair in sequence.windows(2) {
            let &[Some(a), Some(b)] = pair else { continue };
            add(&mut table.pairs, (a, b), sign);
            add(&mut table.followed, a, sign);
            add(&mut table.preceded, b, sign);
            list(&mut table.after, a, b);
            list(&mut table.before, b, a);
        }
        for triple in sequence.windows(3) {
            if let &[Some(a), Some(b), Some(c)] = triple {
                add(&mut table.triples, (a, b, c), sign);
            }
        }
        for &i in group {
            add(&mut table.count, self.kind(i as usize), sign);
        }
    }

    /// The same for the rhythms of a group. Their usual steps stay as they are.
    pub fn tally_steps(&self, g: usize, group: &[u32], sign: i64) -> Vec<((Kind, Beat), i64, i64)> {
        let mut out = vec![];
        for (key, stream) in self.streams(g, group) {
            let Some(r) = self.groupings[g].rhythms.get(&key) else { continue };
            let steps = stream.windows(2).map(|w| w[1].1 - w[0].1);
            let regular = steps.filter(|&s| match key.1 {
                Beat::Clock => (s - r.step).abs() <= slack(r.step),
                Beat::Number(_) => s == r.step,
            });
            out.push((key, sign * regular.count() as i64, sign * (stream.len() as i64 - 1)));
        }
        out
    }
}

/// How far a clock step may be from its period.
pub fn slack(period: i64) -> i64 {
    (period / 10).max(MIN_CLOCK_SLACK_MS)
}

/// A clock's step is the middle one; a number's step is the commonest one that is not zero.
fn rhythm(beat: Beat, mut steps: Vec<i64>) -> Rhythm {
    steps.sort_unstable();
    let total = steps.len();
    if beat == Beat::Clock {
        let step = steps[total / 2];
        let near = |step: i64| steps.iter().filter(|&&s| (s - step).abs() <= slack(step)).count();
        let middle = (total / 2).saturating_sub(1)..(total / 2 + 3).min(total);
        let least = steps[middle.clone()].iter().map(|&s| near(s)).min().unwrap_or(0);
        let gaps = |step: i64| {
            let gap = |s: i64| {
                let k = (s + step / 2).div_euclid(step.max(1));
                k >= 2 && (s - k * step).abs() <= slack(step)
            };
            steps.iter().filter(|&&s| gap(s)).count()
        };
        let most = steps[middle.clone()].iter().map(|&s| gaps(s)).max().unwrap_or(0);
        let more_gaps = most.saturating_sub(gaps(step));
        let range = (steps[middle.start], steps[middle.end - 1]);
        return Rhythm { step, regular: near(step), total, range, least, more_gaps };
    }
    let (step, regular) = commonest_step(steps.into_iter()).unwrap_or((0, 0));
    Rhythm { step, regular, total, range: (step, step), least: regular, more_gaps: 0 }
}

/// The commonest difference that is not zero, and how often it occurs. Ties go to the smallest.
pub fn commonest_step(steps: impl Iterator<Item = i64>) -> Option<(i64, usize)> {
    let mut count: BTreeMap<i64, usize> = BTreeMap::new();
    for step in steps.filter(|&s| s != 0) {
        *count.entry(step).or_default() += 1;
    }
    count.into_iter().max_by_key(|&(step, n)| (n, -step.abs(), step))
}

/// May this value tie lines together? Not when it is short or a fraction.
fn key_like(value: &str) -> bool {
    value.len() >= MIN_KEY_LEN && !(shape_of(value) == Shape::Number && value.contains('.'))
}

type Groups = BTreeMap<Value, Vec<u32>>;

/// Links columns that hold the same keys, then gathers the lines of each key.
fn find_groupings(model: &Model) -> Vec<Groups> {
    let n = model.lines.len();
    let good: Vec<bool> = model.values.iter().map(|v| key_like(v)).collect();
    // The first line at which each column shows each key.
    let mut first: BTreeMap<Column, BTreeMap<Value, usize>> = BTreeMap::new();
    for (i, line) in model.lines.iter().enumerate() {
        for (at, &v) in line.values.iter().enumerate().filter(|(_, &v)| good[v as usize]) {
            first.entry((line.kind, at)).or_default().entry(v).or_insert(i);
        }
    }
    let columns: Vec<Column> = first.keys().copied().collect();
    let mut holders: BTreeMap<Value, Vec<(usize, usize)>> = BTreeMap::new();
    for (c, column) in columns.iter().enumerate() {
        for (&v, &i) in &first[column] {
            holders.entry(v).or_default().push((c, i));
        }
    }
    let near = (n / 50).max(MIN_KEY_REACH);
    let mut shared: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for list in holders.values() {
        for (k, &(a, seen_a)) in list.iter().enumerate() {
            for &(b, _) in list[k + 1..].iter().filter(|x| x.1.abs_diff(seen_a) <= near) {
                *shared.entry((a, b)).or_default() += 1;
            }
        }
    }
    let mut parent: Vec<usize> = (0..columns.len()).collect();
    for ((a, b), common) in shared {
        let smaller = first[&columns[a]].len().min(first[&columns[b]].len());
        if common >= MIN_SHARED_KEYS.max((smaller * SHARED_KEYS_PERCENT).div_ceil(100)) {
            let (a, b) = (root(&parent, a), root(&parent, b));
            parent[a.max(b)] = a.min(b);
        }
    }
    // Linked columns share a root, and their lines are gathered together.
    let root_of: HashMap<Column, usize> =
        columns.iter().enumerate().map(|(c, &column)| (column, root(&parent, c))).collect();
    let mut linked: BTreeMap<usize, Groups> = BTreeMap::new();
    for (i, line) in model.lines.iter().enumerate() {
        for (at, &v) in line.values.iter().enumerate().filter(|(_, &v)| good[v as usize]) {
            let groups = linked.entry(root_of[&(line.kind, at)]).or_default();
            let group = groups.entry(v).or_default();
            if group.last() != Some(&(i as u32)) {
                group.push(i as u32);
            }
        }
    }
    let mut out = vec![BTreeMap::from([(WHOLE, (0..n as u32).collect())])];
    for mut groups in linked.into_values() {
        groups.retain(|_, g| g.len() <= n / 2);
        if groups.values().filter(|g| g.len() >= 2).count() >= MIN_GROUPS {
            out.push(groups);
        }
    }
    out
}

fn root(parent: &[usize], mut at: usize) -> usize {
    while parent[at] != at {
        at = parent[at];
    }
    at
}

/// For each kind, those equal to it but for one fixed word, such as "closed for jonas" and "closed
/// for maria".
fn sisters(kinds: &[String]) -> Vec<Vec<Kind>> {
    let mut frames: BTreeMap<String, Vec<Kind>> = BTreeMap::new();
    for (k, text) in kinds.iter().enumerate() {
        for at in words(text) {
            frames.entry(with_gap(text, &at)).or_default().push(k as Kind);
        }
    }
    let mut out = vec![vec![]; kinds.len()];
    for list in frames.values().filter(|l| l.len() > 1) {
        for &a in list {
            out[a as usize].extend(list.iter().copied().filter(|&b| b != a));
        }
    }
    for list in &mut out {
        list.sort_unstable();
        list.dedup();
    }
    out
}

/// Where the fixed words of a kind stand.
fn words(text: &str) -> Vec<std::ops::Range<usize>> {
    let mut at = 0;
    let mut out = vec![];
    for token in tokens(text) {
        if token.shape.is_some() {
            out.push(at..at + token.text.len());
        }
        at += token.text.len();
    }
    out
}

fn with_gap(text: &str, at: &std::ops::Range<usize>) -> String {
    format!("{}<?>{}", &text[..at.start], &text[at.end..])
}

impl Model {
    /// The text of a kind with `<?>` for each word in which one of its sisters differs.
    pub fn vague(&self, kind: Kind) -> String {
        let mut text = self.kinds[kind as usize].clone();
        let sisters: Vec<&String> =
            self.sisters[kind as usize].iter().map(|&s| &self.kinds[s as usize]).collect();
        for at in words(&text.clone()).into_iter().rev() {
            let frame = with_gap(&self.kinds[kind as usize], &at);
            let differs = |s: &&String| words(s).iter().any(|other| with_gap(s, other) == frame);
            if sisters.iter().any(differs) {
                text.replace_range(at, "<?>");
            }
        }
        text
    }
}
