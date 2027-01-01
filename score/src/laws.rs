//! Laws 1 and 5 of docs/code.md section 7. The others are in tests/laws.rs. These two need what
//! only the scorer has: its made-up logs, its other words, and above all its judge. A second judge,
//! written for a test, could be wrong in a way that nobody notices.
//!
//! Each law has a list of the logs in which nor is known to break it, with how often. A test
//! accepts exactly this list. To write a list anew, run `cargo test -p score laws` and copy the one
//! that is printed. A list may only get shorter, unless the commit says why.

use crate::corpus::{Origin, Sample, Time, is_table, renamed, rows, small};
use crate::engine::{Engine, Nor};
use crate::measure::in_parallel;
use crate::trial::{Intact, Rules};
use serde_json::Value;

/// Logs that `cargo score` does not measure: its row `small` has the seeds 0 to 19.
const SEEDS: (u32, u32) = (30, 39);

/// The name of a log, and how many promises are broken in it.
const BROKEN: &[(&str, usize)] = &[("small/jobs-33", 1)];

/// The name of a log, and how many things nor says otherwise when its words are others.
const WORDS_MATTER: &[(&str, usize)] = &[];

/// Law 1: a line marked rebuild or notice is reported when it is deleted.
#[test]
fn a_promise_is_kept() {
    let samples = (small(SEEDS.0, SEEDS.1).samples)().unwrap();
    let open = |s: usize| Intact::open(&Nor, &samples[s], Rules::default()).unwrap();
    let intact = in_parallel(samples.len(), open);
    let lines = |s: usize| (0..intact[s].len()).map(move |i| (s, i));
    let promised: Vec<(usize, usize)> =
        (0..samples.len()).flat_map(lines).filter(|&(s, i)| intact[s].mark(i) != b'v').collect();
    let broken = in_parallel(promised.len(), |at| {
        let (s, i) = promised[at];
        intact[s].delete_one(i).unwrap().broken
    });

    let of_log = |s: usize| {
        let all =
            promised.iter().zip(&broken).filter(move |(line, broken)| line.0 == s && **broken);
        let lines: Vec<String> =
            all.map(|((_, i), _)| format!("{}:{}", samples[s].name, i + 1)).collect();
        (samples[s].name.clone(), lines)
    };
    println!("{} promises tried", promised.len());
    compare("BROKEN", BROKEN, (0..samples.len()).map(of_log).collect());
}

/// Each node writes two lines in each round, and one node left the first out twice running. So every
/// other loss gives the gap there one more vote, and a rule at its limit one more ghost.
#[test]
fn a_loss_that_brings_a_ghost_elsewhere() {
    for other in [(6, 0), (8, 4), (11, 2)] {
        let lost = [(9, 3), (10, 3), other];
        let mut log = String::new();
        for round in 0..17 {
            for (n, node) in ["ash", "birch", "cedar", "elm", "fir"].iter().enumerate() {
                if !lost.contains(&(round, n)) {
                    log += &format!("{node} loaded {}\n", (round * 37 + n * 101) % 211);
                }
                log += &format!("{node} copied {}\n", (round * 53 + n * 67) % 197);
            }
        }
        all_is_kept(&log);
    }
}

/// Each guest knocks several times, and the line in between names nobody. Without one guest it
/// stands twice in a row so often that the rule for it says nothing any more.
#[test]
fn a_group_whose_loss_silences_a_rule() {
    for knocks in 4..10 {
        let mut log = String::new();
        for guest in 0..90 / knocks {
            for knock in 0..knocks {
                log += "bell rang\n";
                if (guest, knock) != (3, 1) && (guest, knock) != (7, 2) {
                    log += &format!("guest g{}x turned away\n", 100 + guest * 7);
                }
            }
            log += &format!("porter wrote {}\n", guest * 31 % 17);
        }
        all_is_kept(&log);
    }
}

/// Deletes each promised line and each promised group.
fn all_is_kept(log: &str) {
    let sample = Sample {
        name: "made-up".into(),
        bytes: log.into(),
        time: Time(None),
        labels: None,
        protectable: None,
    };
    let intact = Intact::open(&Nor, &sample, Rules::default()).unwrap();
    let promised = (0..intact.len()).filter(|&line| intact.mark(line) != b'v');
    let broken: Vec<usize> =
        promised.filter(|&line| intact.delete_one(line).unwrap().broken).collect();
    assert!(broken.is_empty(), "broken: {broken:?} in\n{log}");
    for group in intact.groups().iter().filter(|group| group.noticed) {
        let lines = &group.lines;
        assert!(intact.delete_many(lines).unwrap().any, "group {lines:?} in\n{log}");
    }
}

/// Law 5: with other fixed words, nor says the same about every line.
#[test]
fn other_words_change_nothing() {
    // The logs from LogHub are measured by `cargo score`.
    let rows = rows().into_iter().filter(|row| row.origin != Origin::Fetched);
    let rows = rows.filter(|row| !row.name.starts_with("renamed-"));
    // In a table a word such as "Total" has a meaning.
    let rows = rows.filter(|row| !is_table(&row.name));
    let samples: Vec<Sample> = rows.flat_map(|row| (row.samples)().unwrap()).collect();
    let found = in_parallel(samples.len(), |s| {
        let other = renamed(&samples[s]).unwrap();
        (samples[s].name.clone(), differences(&says(&samples[s]), &says(&other)))
    });
    compare("WORDS_MATTER", WORDS_MATTER, found);
}

/// Everything in the JSON.
fn says(sample: &Sample) -> Value {
    serde_json::from_str(&Nor.json(&sample.bytes, true).unwrap()).unwrap()
}

/// What two answers say about lines, compared without the words.
fn differences(old: &Value, new: &Value) -> Vec<String> {
    let marks = |answer: &Value| answer["marks"].as_str().unwrap().to_string();
    let (old_marks, new_marks) = (marks(old), marks(new));
    assert_eq!(old_marks.len(), new_marks.len());
    let marks = old_marks.chars().zip(new_marks.chars()).zip(1..);
    let marks = marks.filter(|((old, new), _)| old != new);
    let mut out: Vec<String> =
        marks.map(|((old, new), line)| format!("line {line}: {old} or {new}")).collect();
    let reports = |answer: &Value| -> Vec<String> {
        let all = answer["reports"].as_array().unwrap();
        all.iter().map(|report| wordless(report).to_string()).collect()
    };
    let (old, new) = (reports(old), reports(new));
    out.extend(old.iter().filter(|x| !new.contains(x)).map(|x| format!("only before: {x}")));
    out.extend(new.iter().filter(|x| !old.contains(x)).map(|x| format!("only after: {x}")));
    out
}

/// The same with an `x` for each letter in it. A code is made from words, so it goes.
fn wordless(value: &Value) -> Value {
    match value {
        Value::String(text) => Value::String(text.replace(|c: char| c.is_ascii_alphabetic(), "x")),
        Value::Array(all) => all.iter().map(wordless).collect(),
        Value::Object(all) => {
            let kept = all.iter().filter(|(key, _)| *key != "code");
            let wordless = |(key, value): (&String, &Value)| {
                let value = if key == "label" { value.clone() } else { wordless(value) };
                (key.clone(), value)
            };
            Value::Object(kept.map(wordless).collect())
        }
        other => other.clone(),
    }
}

/// Fails if the logs in which something is wrong are not exactly the known ones.
fn compare(list: &str, known: &[(&str, usize)], found: Vec<(String, Vec<String>)>) {
    let found: Vec<(String, Vec<String>)> =
        found.into_iter().filter(|(_, wrong)| !wrong.is_empty()).collect();
    let short: Vec<(&str, usize)> =
        found.iter().map(|(name, wrong)| (name.as_str(), wrong.len())).collect();
    if short == known {
        return;
    }
    let is_new = |name: &str, n: usize| !known.contains(&(name, n));
    for (name, wrong) in found.iter().filter(|(name, wrong)| is_new(name, wrong.len())) {
        println!("{name}:");
        wrong.iter().take(5).for_each(|what| println!("  {what}"));
    }
    println!("\nconst {list}: &[(&str, usize)] = &[");
    short.iter().for_each(|(name, n)| println!("    ({name:?}, {n}),"));
    println!("];\n");
    panic!("{list} in score/src/laws.rs is not this list any more");
}
