//! Works out the values of a missing line. Every source of a value is tried on other lines of the
//! same kind, where the answer is known; its confidence is (right + 1/2) / (tried + 1). For each
//! position the most trusted source wins.

use crate::model::*;
use crate::rules::Ghost;
use crate::settings::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Guess {
    pub value: String,
    pub confidence: f64,
}

fn confidence(right: usize, tried: usize) -> f64 {
    (right as f64 + 0.5) / (tried as f64 + 1.0)
}

fn sample<T: Copy>(all: Vec<T>) -> Vec<T> {
    let step = (all.len() / MAX_EXAMPLES).max(1);
    all.into_iter().step_by(step).collect()
}

struct Draft<'a> {
    model: &'a Model,
    guesses: Vec<Guess>,
}

/// The values of the line that `ghost` stands for. `leave_out` is the line itself when it is still
/// in the file: it is never learnt from.
pub fn rebuild(model: &Model, ghost: &Ghost, leave_out: Option<usize>) -> Vec<Guess> {
    let kind = ghost.kind();
    let kept = |&i: &usize| Some(i) != leave_out;
    let rows: Vec<usize> = model.lines_of[kind as usize].iter().copied().filter(kept).collect();
    if rows.is_empty() {
        return vec![];
    }
    let mut draft = Draft { model, guesses: vec![] };
    draft.commonest(&rows);

    // The lines on either side of the gap.
    let beside = |a: Kind, b: Kind| -> Vec<(usize, usize)> {
        let places = model.groupings[ghost.rule.grouping].places.get(&(a, b));
        let places = places.into_iter().flatten().map(|&(x, y)| (x as usize, y as usize));
        sample(places.filter(|(x, y)| kept(x) && kept(y)).collect())
    };
    if let Some(left) = ghost.left {
        draft.learn(&beside(model.kind(left), kind), left, Carry::Anywhere);
    }
    if let Some(right) = ghost.right {
        let examples = beside(kind, model.kind(right));
        let examples: Vec<_> = examples.into_iter().map(|(x, y)| (y, x)).collect();
        draft.learn(&examples, right, Carry::Anywhere);
    }
    // The previous and the next line of the same kind. In a long silence they are more than one
    // step away, so only values that stay the same are taken from them.
    let carry = if ghost.repeats() { Carry::Unchanged } else { Carry::InPlace };
    let at = rows.partition_point(|&i| i <= ghost.lo);
    let onward: Vec<_> = rows.windows(2).map(|w| (w[0], w[1])).collect();
    let back: Vec<_> = rows.windows(2).map(|w| (w[1], w[0])).collect();
    if at > 0 {
        draft.learn(&onward, rows[at - 1], carry);
    }
    if at < rows.len() {
        draft.learn(&back, rows[at], carry);
    }
    if at > 0 && at < rows.len() {
        draft.agreeing(&rows, rows[at - 1], rows[at]);
    }
    if ghost.rule.grouping > 0 {
        draft.same_group(ghost, leave_out);
    }
    draft.counted(ghost, rows[0], leave_out);
    draft.guesses
}

/// Which values of one line may be carried over to another.
#[derive(Clone, Copy, PartialEq)]
enum Carry {
    /// From any position to any other, unchanged or a constant step away.
    Anywhere,
    /// To the same position, unchanged or a constant step away.
    InPlace,
    /// To the same position, unchanged.
    Unchanged,
}

/// A number written the way its column writes them: `007` stays three digits wide.
fn padded(number: i64, like: &str) -> String {
    let width = if like.starts_with('0') { like.len() } else { 0 };
    format!("{number:0width$}")
}

impl Draft<'_> {
    fn offer(&mut self, slot: usize, value: String, confidence: f64) {
        if confidence > self.guesses[slot].confidence {
            self.guesses[slot] = Guess { value, confidence };
        }
    }

    /// The commonest value of each position.
    fn commonest(&mut self, rows: &[usize]) {
        let model = self.model;
        for slot in 0..model.lines[rows[0]].values.len() {
            let mut count: BTreeMap<Value, usize> = BTreeMap::new();
            for &row in rows {
                *count.entry(model.lines[row].values[slot]).or_default() += 1;
            }
            let (&value, &n) = count.iter().max_by_key(|x| (x.1, std::cmp::Reverse(x.0))).unwrap();
            self.guesses.push(Guess {
                value: model.values[value as usize].clone(),
                confidence: confidence(n, rows.len()),
            });
        }
    }

    /// When the lines of this kind before and after the gap agree on a value, how often does the
    /// line between two that agree hold it too?
    fn agreeing(&mut self, rows: &[usize], before: usize, after: usize) {
        let model = self.model;
        for slot in 0..self.guesses.len() {
            let value = |line: usize| model.lines[line].values[slot];
            if value(before) != value(after) {
                continue;
            }
            let agree = rows.windows(3).filter(|w| value(w[0]) == value(w[2]));
            let (tried, right) =
                agree.fold((0, 0), |n, w| (n.0 + 1, n.1 + (value(w[1]) == value(w[0])) as usize));
            let found = model.values[value(before) as usize].clone();
            self.offer(slot, found, confidence(right, tried));
        }
    }

    /// Learns from pairs (other line, line of this kind) how values are carried over, unchanged
    /// or a constant step away, and applies that to the line `from`.
    fn learn(&mut self, examples: &[(usize, usize)], from: usize, carry: Carry) {
        if examples.len() < 2 {
            return;
        }
        let model = self.model;
        let tried = examples.len();
        let value = |line: usize, slot: usize| model.lines[line].values[slot];
        for slot in 0..self.guesses.len() {
            for other in 0..model.lines[from].values.len() {
                if carry != Carry::Anywhere && slot != other {
                    continue;
                }
                let given = value(from, other);
                let right =
                    examples.iter().filter(|x| value(x.0, other) == value(x.1, slot)).count();
                let copied = model.values[given as usize].clone();
                self.offer(slot, copied, confidence(right, tried));
                if carry == Carry::Unchanged {
                    continue;
                }
                let Some(number) = model.numbers[given as usize] else {
                    continue;
                };
                let as_number = |line, slot| model.numbers[value(line, slot) as usize];
                let steps = examples
                    .iter()
                    .filter_map(|x| Some(as_number(x.1, slot)? - as_number(x.0, other)?));
                if let Some((step, right)) = commonest_step(steps) {
                    let like = &model.values[value(examples[0].1, slot) as usize];
                    let moved = padded(number + step, like);
                    self.offer(slot, moved, confidence(right, tried));
                }
            }
        }
    }

    /// Learns from the other groups of this grouping: for each kind found in the group of the
    /// ghost, the nearest line of that kind (before the gap if there is one, else after).
    fn same_group(&mut self, ghost: &Ghost, leave_out: Option<usize>) {
        let (model, kind, key) = (self.model, ghost.kind(), ghost.key);
        let grouping = ghost.rule.grouping;
        let groups = &model.groupings[grouping].groups;
        // The nearest line of each kind around position `at`, which itself is left out.
        let around = |group: &[u32], at: usize, skip: Option<usize>| {
            let mut nearest: BTreeMap<Kind, usize> = BTreeMap::new();
            let from = at.saturating_sub(MOVED_REACH);
            let to = (at + MOVED_REACH).min(group.len());
            for &i in group[from..at].iter().rev().chain(&group[at..to]) {
                if Some(i as usize) != skip {
                    nearest.entry(model.kind(i as usize)).or_insert(i as usize);
                }
            }
            nearest
        };
        let group = &groups[&key];
        let here = around(group, group.partition_point(|&i| i as usize <= ghost.lo), leave_out);
        let mut examples: BTreeMap<Kind, Vec<(usize, usize)>> = BTreeMap::new();
        for row in sample(model.lines_of[kind as usize].clone()) {
            for place in &model.places_of[row] {
                if place.grouping == grouping && place.key != key {
                    for (k, line) in around(&groups[&place.key], place.at, Some(row)) {
                        if here.contains_key(&k) {
                            examples.entry(k).or_default().push((line, row));
                        }
                    }
                }
            }
        }
        for (k, examples) in examples {
            self.learn(&examples, here[&k], Carry::Anywhere);
        }
    }

    /// A rhythm of numbers knows the number of each line it misses. Where a number runs through
    /// every line, any other rule may ask it too.
    fn counted(&mut self, ghost: &Ghost, row: usize, leave_out: Option<usize>) {
        let model = self.model;
        let own = ghost.number.and_then(|(slot, number)| {
            let beat = (ghost.rule.kind, Beat::Number(slot));
            let rhythm = *model.groupings[ghost.rule.grouping].rhythms.get(&beat)?;
            Some((slot, rhythm, Some(number)))
        });
        let shared = || model.counted_between(ghost.lo, ghost.hi, leave_out);
        let Some((slot, rhythm, number)) = own.or_else(shared) else { return };
        // A number shared by all kinds may stand where the kind that is expected has no value.
        if slot >= self.guesses.len() {
            return;
        }
        let like = &model.values[model.lines[row].values[slot] as usize];
        self.guesses[slot] = match number {
            Some(number) => Guess {
                value: padded(number, like),
                confidence: confidence(rhythm.regular, rhythm.total),
            },
            None => Guess { value: "?".into(), confidence: 0.0 },
        };
    }
}
