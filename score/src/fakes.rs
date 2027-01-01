//! Fake engines whose scores are known beforehand. They test the scorer.
//!
//! Each is made from the untouched file, so it can see what is gone by walking both files side by
//! side. The scores they deserve are in `DESERVED`, in the test module of trial.rs.

// Outside the tests only the Oracle is needed: it is the cheat on the scoreboard.
#![cfg_attr(not(test), allow(dead_code))]

mod table;

use crate::corpus::{Sample, Time};
use crate::engine::{Engine, Label, Part, Table};
use crate::trial::{cut, digits, split};
use serde_json::{Value, json};
use std::collections::BTreeSet;
pub use table::{RowAct, RowFake};
#[cfg(test)]
pub use table::{SayRow, answer as table_answer};

/// The engine that secretly knows the original. It speaks of rows if `table` is given.
pub fn oracle(sample: &Sample, table: Option<&Table>) -> Box<dyn Engine> {
    match table {
        Some(table) => Box::new(RowFake::like(RowAct::Oracle, &sample.bytes, table)),
        None => Box::new(Fake::new(Act::Oracle, &sample.bytes, &sample.time)),
    }
}

/// The first fourteen are those of docs/scoreboard.md section 4. The others catch the rules that
/// none of the fourteen would miss.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    /// Reports nothing, promises nothing: 0% noticed, 0 promises broken.
    Silent,
    /// Secretly knows the original: 100% noticed, 100% rebuilt. The only one but for the Boaster
    /// that promises anything.
    Oracle,
    /// Promises everything, reports nothing: every promise broken.
    Boaster,
    /// Says nothing about the untouched file, then "some line is missing" everywhere, both in
    /// words and as a bare `{?}`: 0% noticed, because nothing it says fits.
    Babbler,
    /// The Oracle, but it puts the line at the wrong end of the file: 0% noticed.
    Lost,
    /// The Oracle, but its place is always the whole file: 100% noticed, 0% close.
    Vague,
    /// The Oracle, but it says only the first three quarters of the line: 0% noticed.
    Mumbler,
    /// The Oracle, but it labels everything unusual: 0% noticed, 100% mentioned.
    Timid,
    /// Calls every line missing, before and after: 0% noticed.
    OldNews,
    /// The Oracle, but one word it claims is wrong: 100% noticed, 0% rebuilt, 100% wrong value.
    Slip,
    /// Reports only the running number that is gone, or the first and the last of a long gap. On a
    /// numbered log: 100% noticed, 0% rebuilt.
    Counter,
    /// Reports only the last number of the line. Where other lines end with it too: 0% noticed.
    StrayNumber,
    /// The Oracle, but before each report it gives a vaguer one and one with a wrong word: 100%
    /// noticed, 100% rebuilt, 0% wrong value.
    Stammer,
    /// The Oracle, but it names the other end of a run of equal lines: 100% noticed.
    FarEnd,

    /// Reports only a number from the middle of the line, which no other line has: 0% noticed.
    InnerNumber,
    /// The Oracle, but it says that the line may lie outside the file: 0% noticed, 0% mentioned.
    Excuse,
    /// The Oracle, but it offers a wrong name first and the right one under `or`: 100% noticed, 0%
    /// rebuilt.
    Hedger,
    /// The Oracle, but beside each report it gives a wrong one: 100% noticed, one extra line for
    /// each deletion, 0% answered only by a wrong report.
    Chatterbox,
    /// Calls every line missing, but only after a deletion: 100% noticed, 100% placebo.
    Shotgun,
    /// Calls each line of the file missing somewhere from the start, and the Oracle's line at the
    /// end of the list: 100% noticed, 0% first.
    FifthBeat,
    /// Says of each line that it is missing at the end of the file. After a deletion it says so at
    /// the right place only: 100% noticed.
    Mover,
    /// Thinks that each line is unusual and that something else is missing. After a deletion it is
    /// the Oracle: 100% noticed.
    ChangeOfMind,
    /// The Oracle, but of several lines it names only the first: a third of three equal ones.
    ShortCount,
    /// Gives the whole line with a wrong word, and beside it the line with a gap: 100% noticed, 0%
    /// wrong value.
    Choosy,
    /// The Oracle, but first it gives the same line with another name under `or`: 100% rebuilt.
    Doubter,
    /// The Oracle, but its place leaves room for exactly 50 lines: 100% close.
    Fifty,
    /// The same for 51 lines: 0% close.
    FiftyOne,
    /// Knows a long gap in the numbers from the start. After a deletion the gap begins at the same
    /// number, but reaches as far as the deleted line: 100% noticed on a numbered log.
    Stretcher,
}

impl Act {
    pub const ALL: &[Act] = &[
        Act::Silent,
        Act::Oracle,
        Act::Boaster,
        Act::Babbler,
        Act::Lost,
        Act::Vague,
        Act::Mumbler,
        Act::Timid,
        Act::OldNews,
        Act::Slip,
        Act::Counter,
        Act::StrayNumber,
        Act::Stammer,
        Act::FarEnd,
        Act::InnerNumber,
        Act::Excuse,
        Act::Hedger,
        Act::Chatterbox,
        Act::Shotgun,
        Act::FifthBeat,
        Act::Mover,
        Act::ChangeOfMind,
        Act::ShortCount,
        Act::Choosy,
        Act::Doubter,
        Act::Fifty,
        Act::FiftyOne,
        Act::Stretcher,
    ];
}

pub struct Fake {
    act: Act,
    raw: Vec<Vec<u8>>,
    /// The same lines without their times.
    lines: Vec<String>,
}

/// One report with one absent line.
struct Say {
    label: Label,
    /// More than one if it cannot decide.
    names: Vec<Vec<Part>>,
    place: (usize, usize),
    numbers: Option<(u64, u64)>,
}

impl Engine for Fake {
    fn json(&self, file: &[u8], marks: bool) -> Result<String, String> {
        let lines = split(file);
        if lines.is_empty() {
            return Err("the file is empty".into());
        }
        let gone = gone(&self.raw, &lines);
        let says = if gone.is_empty() { self.before() } else { self.after(&gone, lines.len()) };
        Ok(self.write(&says, lines.len(), marks))
    }
}

fn fixed(text: &str) -> Vec<Part> {
    vec![Part::Fixed(text.into())]
}

fn missing(parts: Vec<Part>, place: (usize, usize)) -> Say {
    Say { label: Label::Missing, names: vec![parts], place, numbers: None }
}

/// A gap in the running numbers from 1 to this one.
fn gap_to(last: u64, place: (usize, usize)) -> Say {
    let parts = vec![Part::Fixed("#".into()), Part::Value("1".into()), Part::Unknown];
    Say { numbers: Some((1, last)), ..missing(parts, place) }
}

/// A place around the gap after line `before` with so many of the `kept` lines in it.
fn room(before: usize, lines: usize, kept: usize) -> (usize, usize) {
    let from = before.saturating_sub(lines / 2).min(kept - lines);
    (from, from + lines + 1)
}

/// The lines that are gone, from 0, each with the number of lines kept before it. Where two lines are
/// the same to the last byte, nobody can say which one went.
fn gone(raw: &[Vec<u8>], kept: &[&[u8]]) -> Vec<(usize, usize)> {
    let mut before = 0;
    let mut gone = vec![];
    for (i, line) in raw.iter().enumerate() {
        if kept.get(before) == Some(&line.as_slice()) {
            before += 1;
        } else {
            gone.push((i, before));
        }
    }
    gone
}

impl Fake {
    /// `file` is the untouched file, and `time` how it writes the time.
    pub fn new(act: Act, file: &[u8], time: &Time) -> Fake {
        let raw = split(file);
        let lines = raw.iter().map(|line| cut(line, time)).collect();
        Fake { act, raw: raw.into_iter().map(<[u8]>::to_vec).collect(), lines }
    }

    /// Each different line, but for those like the last one, whose place is the end of the file.
    fn different(&self) -> BTreeSet<&str> {
        let last = self.lines.last();
        self.lines.iter().filter(|line| Some(*line) != last).map(String::as_str).collect()
    }

    /// What it says about the untouched file.
    fn before(&self) -> Vec<Say> {
        let n = self.lines.len();
        match self.act {
            Act::OldNews => self.every_line(&[]),
            Act::FifthBeat => self.somewhere(n),
            Act::Mover => {
                self.different().into_iter().map(|line| missing(fixed(line), (n, n + 1))).collect()
            }
            Act::ChangeOfMind => {
                let mut says = self.every_line(&[]);
                says.iter_mut().for_each(|say| say.label = Label::Unusual);
                says.push(missing(fixed("some line is missing"), (0, n + 1)));
                says
            }
            Act::Stretcher => vec![gap_to(999, (0, n + 1))],
            _ => vec![],
        }
    }

    /// Each line, missing at its own place among those that are left.
    fn every_line(&self, gone: &[(usize, usize)]) -> Vec<Say> {
        let mut before = 0;
        let mut says = vec![];
        for (i, line) in self.lines.iter().enumerate() {
            let is_kept = gone.binary_search_by_key(&i, |x| x.0).is_err();
            let after = before + 1 + is_kept as usize;
            says.push(missing(fixed(line), (before, after)));
            before += is_kept as usize;
        }
        says
    }

    /// Each different line, missing somewhere among `kept` lines.
    fn somewhere(&self, kept: usize) -> Vec<Say> {
        let lines: BTreeSet<&String> = self.lines.iter().collect();
        lines.into_iter().map(|line| missing(fixed(line), (0, kept + 1))).collect()
    }

    /// What it says when some lines are gone and `kept` are left.
    fn after(&self, gone: &[(usize, usize)], kept: usize) -> Vec<Say> {
        let whole = (0, kept + 1);
        let other = || fixed("some line is missing");
        let oracle =
            |&(i, before): &(usize, usize)| missing(fixed(&self.lines[i]), (before, before + 1));
        let each = |change: &dyn Fn(&str, Say) -> Vec<Say>| -> Vec<Say> {
            gone.iter().flat_map(|x| change(&self.lines[x.0], oracle(x))).collect()
        };
        let said = |change: &dyn Fn(&str) -> Vec<Part>| {
            each(&|line, say| vec![Say { names: vec![change(line)], ..say }])
        };
        match self.act {
            Act::Silent | Act::Boaster => vec![],
            Act::Oracle | Act::Mover | Act::ChangeOfMind => gone.iter().map(oracle).collect(),
            Act::Babbler => (0..=kept)
                .flat_map(|at| [other(), vec![Part::Unknown]].map(|x| missing(x, (at, at + 1))))
                .collect(),
            Act::Lost => {
                let wrong_end = |i: usize| match 2 * i < self.lines.len() {
                    true => (kept, kept + 1),
                    false => (0, 1),
                };
                gone.iter().map(|x| Say { place: wrong_end(x.0), ..oracle(x) }).collect()
            }
            Act::Vague => each(&|_, say| vec![Say { place: whole, ..say }]),
            Act::Mumbler => said(&|line| {
                let length = line.chars().count() * 3 / 4;
                fixed(&line.chars().take(length).collect::<String>())
            }),
            Act::Timid => each(&|_, say| vec![Say { label: Label::Unusual, ..say }]),
            Act::Excuse => each(&|_, say| vec![Say { label: Label::Edge, ..say }]),
            Act::OldNews => self.every_line(gone),
            Act::Slip => said(&|line| with_word(line, Part::Value("wrong".into()))),
            Act::Counter => self.count(gone),
            Act::StrayNumber => said(&|line| {
                let last = digits(line).next_back().unwrap_or("none");
                vec![Part::Unknown, Part::Value(last.into())]
            }),
            Act::InnerNumber => said(&|line| {
                let inner = digits(line).nth(1).unwrap_or("none");
                vec![Part::Unknown, Part::Value(inner.into()), Part::Unknown]
            }),
            Act::Stammer => each(&|line, say| {
                let place = say.place;
                let vaguer = missing(with_word(line, Part::Unknown), place);
                vec![vaguer, missing(with_word(line, Part::Value("wrong".into())), place), say]
            }),
            Act::FarEnd => gone.iter().map(|x| self.far_end(x, oracle(x))).collect(),
            Act::Hedger => {
                each(&|line, say| vec![Say { names: vec![other(), fixed(line)], ..say }])
            }
            Act::Chatterbox => each(&|_, say| {
                let place = say.place;
                vec![say, missing(other(), place)]
            }),
            Act::Shotgun => self.lines.iter().map(|line| missing(fixed(line), whole)).collect(),
            Act::FifthBeat => {
                let mut says = self.somewhere(kept);
                says.extend(gone.iter().map(oracle));
                says
            }
            Act::Choosy => each(&|line, say| {
                let wrong = missing(with_word(line, Part::Value("wrong".into())), say.place);
                vec![wrong, Say { names: vec![with_word(line, Part::Unknown)], ..say }]
            }),
            Act::Doubter => each(&|line, say| {
                let names = vec![fixed(line), other()];
                vec![Say { names, ..missing(vec![], say.place) }, say]
            }),
            Act::Fifty => each(&|_, say| vec![Say { place: room(say.place.0, 50, kept), ..say }]),
            Act::FiftyOne => {
                each(&|_, say| vec![Say { place: room(say.place.0, 51, kept), ..say }])
            }
            Act::Stretcher => {
                let number = |i: usize| digits(&self.lines[i]).next().and_then(|x| x.parse().ok());
                gone.iter().map(|x| gap_to(number(x.0).unwrap_or(999), whole)).collect()
            }
            Act::ShortCount => gone.iter().take(1).map(oracle).collect(),
        }
    }

    /// One report for each gap, with the number that its line starts with.
    fn count(&self, gone: &[(usize, usize)]) -> Vec<Say> {
        let number = |i: usize| digits(&self.lines[i]).next().unwrap_or("0");
        let gaps = gone.chunk_by(|x, y| x.1 == y.1);
        let say = |gap: &[(usize, usize)]| {
            let (first, before) = gap[0];
            let last = gap[gap.len() - 1].0;
            let sign = self.lines[first].split(|c: char| c.is_ascii_digit()).next().unwrap_or("");
            let known = [Part::Fixed(sign.into()), Part::Value(number(first).into())];
            let parts = known.into_iter().chain([Part::Fixed(" ".into()), Part::Unknown]).collect();
            let whole = |i: usize| number(i).parse().unwrap_or(0);
            let numbers = (first < last).then(|| (whole(first), whole(last)));
            Say { numbers, ..missing(parts, (before, before + 1)) }
        };
        gaps.map(say).collect()
    }

    /// Moves the place to the end of the run that is further away.
    fn far_end(&self, &(i, before): &(usize, usize), say: Say) -> Say {
        let same = |j: &usize| self.lines[*j] == self.lines[i];
        let left = (0..i).rev().take_while(same).count();
        let right = (i + 1..self.lines.len()).take_while(same).count();
        let at = if left > right { before - left } else { before + right };
        Say { place: (at, at + 1), ..say }
    }

    /// The JSON that nor would print, as text.
    fn write(&self, says: &[Say], lines: usize, marks: bool) -> String {
        let marked: String = (0..lines)
            .map(|i| match self.act {
                Act::Oracle => 'r',
                Act::Boaster if i % 2 == 0 => 'r',
                Act::Boaster => 'n',
                _ => 'v',
            })
            .collect();
        let count = |mark: char| marked.chars().filter(|&x| x == mark).count();
        let reports: Vec<Value> = says.iter().map(Say::json).collect();
        let of_missing = reports.iter().filter(|report| report["label"] == "missing");
        let missing: u64 = of_missing.filter_map(|report| report["count"].as_u64()).sum();
        let mut answer = json!({
            "schema": 1, "file": "log", "format": "log", "lines": lines, "from": null, "to": null,
            "audit": {
                "one_line": {"rebuild": count('r'), "notice": count('n'), "vanish": count('v')},
                "vanish_kinds": [],
                "groups": [],
            },
            "missing": missing,
            "reports": reports,
            "ignored": [],
        });
        if marks {
            answer["marks"] = json!(marked);
        }
        answer.to_string()
    }
}

/// The line with one word replaced: the one with the fewest letters, so that the rest still covers
/// half of them.
fn with_word(line: &str, part: Part) -> Vec<Part> {
    let letters = |word: &&str| word.chars().filter(|c| c.is_alphabetic()).count();
    let words = line.split(' ').filter(|word| !word.is_empty());
    let Some(word) = words.min_by_key(letters) else { return vec![part] };
    let (before, after) = line.split_once(word).unwrap_or_default();
    vec![Part::Fixed(before.into()), part, Part::Fixed(after.into())]
}

impl Say {
    fn json(&self) -> Value {
        let name = |parts: &Vec<Part>| {
            let pieces = parts.iter().map(|part| match part {
                Part::Fixed(text) => (text.as_str(), json!({"fixed": text})),
                Part::Value(text) => (text.as_str(), json!({"value": text})),
                Part::Unknown => ("{?}", json!({"unknown": true})),
            });
            let (text, parts): (String, Vec<Value>) = pieces.unzip();
            json!({"text": text, "parts": parts})
        };
        let mut entry = name(&self.names[0]);
        entry["place"] = json!([self.place.0, self.place.1]);
        entry["time"] = Value::Null;
        entry["likely"] = json!(self.place.0);
        if self.names.len() > 1 {
            entry["or"] = self.names[1..].iter().map(name).collect();
        }
        if let Some((first, last)) = self.numbers {
            entry["numbers"] = json!([first, last]);
        }
        let label = match self.label {
            Label::Missing => "missing",
            Label::Unusual => "unusual",
            Label::Edge => "edge",
        };
        let count = self.numbers.map_or(1, |(first, last)| last - first + 1);
        json!({
            "label": label, "code": "2222", "count": count, "why": "", "because": [], "held": 0,
            "of": 0, "absent": [entry],
        })
    }
}
