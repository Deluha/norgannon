//! Could this report mean that line?

use super::{Rule, Rules};
use crate::engine::{Absent, Name, Part};
use std::collections::{BTreeMap, BTreeSet};

/// One line of the untouched file, without its time.
pub struct Line {
    pub text: String,
    letters: usize,
    numbers: BTreeSet<(Side, u64)>,
}

/// Where in a line a number stands.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Side {
    Start,
    End,
    /// Used only when the rule about the two sides is switched off.
    Anywhere,
}

/// How many lines have a number on that side.
pub struct Holders(BTreeMap<(Side, u64), usize>);

/// How well a report fits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Fit {
    pub wrong: usize,
    pub unknown: usize,
    pub names: usize,
    /// False only for a total in a table, which does not say which row it means.
    pub keyed: bool,
}

impl Fit {
    /// The smallest is the best.
    pub fn order(self, rules: &Rules) -> (usize, usize, usize, usize) {
        let count = |n: usize, rule: Rule| if rules.on(rule) { n } else { 0 };
        (
            count(self.wrong, Rule::FewestWrong),
            count(self.unknown, Rule::FewestUnknown),
            count(self.names, Rule::FewestNames),
            count(!self.keyed as usize, Rule::TotalLast),
        )
    }
}

impl Line {
    pub fn new(text: String, rules: &Rules) -> Line {
        let numbers = if rules.on(Rule::NumberAtEdge) {
            let start = number_at_start(text.chars());
            // Read backwards, the last number of a line is its first.
            let end =
                number_at_start(text.chars().rev()).map(|digits| digits.chars().rev().collect());
            let sides = [(Side::Start, start), (Side::End, end)];
            sides
                .into_iter()
                .filter_map(|(side, digits)| Some((side, digits?.parse().ok()?)))
                .collect()
        } else {
            digits(&text).filter_map(|x| Some((Side::Anywhere, x.parse().ok()?))).collect()
        };
        Line { letters: letters(&text), numbers, text }
    }
}

impl Holders {
    pub fn count(lines: &[Line]) -> Holders {
        let mut holders = BTreeMap::new();
        for number in lines.iter().flat_map(|line| &line.numbers) {
            *holders.entry(*number).or_default() += 1;
        }
        Holders(holders)
    }
}

fn letters(text: &str) -> usize {
    text.chars().filter(|c| c.is_alphabetic()).count()
}

pub fn digits(text: &str) -> impl DoubleEndedIterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_digit()).filter(|x| !x.is_empty())
}

/// The digits before which only punctuation and spaces stand, if no letter follows directly.
fn number_at_start(text: impl Iterator<Item = char>) -> Option<String> {
    let mut rest = text.skip_while(|c| !c.is_alphanumeric()).peekable();
    let digits: String = std::iter::from_fn(|| rest.next_if(char::is_ascii_digit)).collect();
    let ends = rest.peek().is_none_or(|c| !c.is_alphanumeric());
    (ends && !digits.is_empty()).then_some(digits)
}

/// The number, if that is all a report says beside punctuation and what it does not know.
fn bare_number(parts: &[Part]) -> Option<u64> {
    let known = parts.iter().map(|part| match part {
        Part::Fixed(text) | Part::Value(text) => text.as_str(),
        Part::Unknown => " ",
    });
    let known: String = known.collect();
    let mut numbers = digits(&known);
    let only = numbers.next().filter(|_| numbers.next().is_none())?;
    let other = known.chars().any(|c| c.is_alphanumeric() && !c.is_ascii_digit());
    only.parse().ok().filter(|_| !other)
}

/// Any of its names may fit. The best one speaks. If none does, the rule that the first one broke.
pub fn fit(entry: &Absent, line: &Line, holders: &Holders, rules: &Rules) -> Result<Fit, Rule> {
    let names = 1 + entry.or.len();
    let main = fit_name(&entry.name, entry.numbers, line, holders, rules);
    let others = entry.or.iter().filter(|_| rules.on(Rule::AnyName));
    let others = others.filter_map(|name| fit_name(name, None, line, holders, rules).ok());
    let best = main.iter().copied().chain(others).min();
    let fit = best.map(|(wrong, unknown)| Fit { wrong, unknown, names, keyed: true });
    fit.ok_or_else(|| main.unwrap_err())
}

/// How many words are wrong and how many parts unknown.
fn fit_name(
    name: &Name,
    range: Option<(u64, u64)>,
    line: &Line,
    holders: &Holders,
    rules: &Rules,
) -> Result<(usize, usize), Rule> {
    let unknown = name.parts.iter().filter(|part| **part == Part::Unknown).count();
    let range = range.filter(|_| rules.on(Rule::LongGap));
    // Of a line in a long gap the rest is not known, even if the report does not say so.
    let unknown = unknown.max(range.is_some() as usize);
    let by_words = wrong_words(&name.parts, range, line, rules).map(|wrong| (wrong, unknown));
    if by_words.is_ok() || !rules.on(Rule::BareNumber) {
        return by_words;
    }
    let Some((first, last)) = range.or_else(|| bare_number(&name.parts).map(|n| (n, n))) else {
        return by_words;
    };
    let mut same = line.numbers.iter().filter(|(_, n)| (first..=last).contains(n)).peekable();
    if same.peek().is_none() {
        return Err(Rule::NumberAtEdge);
    }
    if rules.on(Rule::NumberUnique) && !same.any(|number| holders.0[number] == 1) {
        return Err(Rule::NumberUnique);
    }
    Ok((0, unknown.max(1)))
}

/// Wrong words, then right letters, counted downwards. The smallest is the best.
type Cost = (usize, isize);

const NEVER: Cost = (usize::MAX, 0);

/// Lays the parts along the line so that the fewest words are wrong, then the most letters right.
/// One step for each part and character, so a hostile report cannot take forever.
///
/// The parts of a long gap show its first number, but each number in its range is as right.
fn wrong_words(
    parts: &[Part],
    range: Option<(u64, u64)>,
    line: &Line,
    rules: &Rules,
) -> Result<usize, Rule> {
    let text: Vec<char> = line.text.chars().collect();
    let mut before = vec![0; text.len() + 1];
    for (at, c) in text.iter().enumerate() {
        before[at + 1] = before[at] + c.is_alphabetic() as isize;
    }
    // The best way to lay the parts so far onto the first `at` characters.
    let mut best = vec![NEVER; text.len() + 1];
    best[0] = (0, 0);
    for part in parts {
        let mut next = vec![NEVER; text.len() + 1];
        match part {
            Part::Unknown => {
                let mut open = NEVER;
                for at in 0..=text.len() {
                    open = open.min(best[at]);
                    next[at] = open;
                }
            }
            Part::Fixed(words) if rules.on(Rule::FixedWords) => lay(words, &text, &best, &mut next),
            Part::Fixed(_) => {
                let mut open = NEVER;
                for at in 0..=text.len() {
                    let (wrong, right) = best[at];
                    open = open.min((wrong, right + before[at]));
                    if open.0 != NEVER.0 {
                        next[at] = (open.0, open.1 - before[at]);
                    }
                }
            }
            Part::Value(word) => {
                if !word.is_empty() && !word.contains(char::is_whitespace) {
                    lay(word, &text, &best, &mut next);
                }
                if let Some(range) = range.filter(|range| word.parse() == Ok(range.0)) {
                    lay_number(range, &text, &best, &mut next);
                }
                let mut open = NEVER;
                for at in 1..=text.len() {
                    let ends = text[at - 1].is_whitespace();
                    open = if ends { NEVER } else { open.min(best[at - 1]) };
                    if open.0 != NEVER.0 {
                        let wrong = open.0 + rules.on(Rule::WrongWord) as usize;
                        next[at] = next[at].min((wrong, open.1));
                    }
                }
            }
        }
        best = next;
    }
    let some_way = best.iter().copied().min().unwrap_or(NEVER);
    let end = if rules.on(Rule::WholeLine) { best[text.len()] } else { some_way };
    if end.0 == NEVER.0 {
        return Err(if some_way == NEVER { Rule::FixedWords } else { Rule::WholeLine });
    }
    let (wrong, right) = end;
    if line.letters == 0 {
        let knows = wrong == 0 && !parts.contains(&Part::Unknown);
        return if knows || !rules.on(Rule::NoLetters) { Ok(wrong) } else { Err(Rule::NoLetters) };
    }
    if rules.on(Rule::HalfTheLetters) && 2 * right.unsigned_abs() < line.letters {
        return Err(Rule::HalfTheLetters);
    }
    Ok(wrong)
}

/// Lays any number of the range wherever one stands in the line.
fn lay_number((first, last): (u64, u64), text: &[char], best: &[Cost], next: &mut [Cost]) {
    let mut start = 0;
    for run in text.chunk_by(|a, b| a.is_ascii_digit() == b.is_ascii_digit()) {
        let end = start + run.len();
        let number = run.iter().collect::<String>().parse::<u64>();
        if best[start].0 != NEVER.0 && number.is_ok_and(|n| (first..=last).contains(&n)) {
            next[end] = next[end].min(best[start]);
        }
        start = end;
    }
}

/// Lays exact words wherever they stand in the line.
fn lay(words: &str, text: &[char], best: &[Cost], next: &mut [Cost]) {
    let right = letters(words) as isize;
    let words: Vec<char> = words.chars().collect();
    for at in (0..best.len()).filter(|&at| best[at].0 != NEVER.0) {
        if text[at..].starts_with(&words) {
            let end = at + words.len();
            next[end] = next[end].min((best[at].0, best[at].1 - right));
        }
    }
}
