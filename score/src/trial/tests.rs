//! The test of the tests: every fake engine gets exactly the score it deserves, and with any one
//! rule switched off, some fake does not.

mod table;

use super::{Intact, One, PLACEBOS, Rule, Rules};
use crate::corpus::{Sample, Time};
use crate::engine::Engine;
use crate::fakes::{Act, Fake};
use regex::Regex;

fn sample(name: &str, lines: &[String]) -> Sample {
    let stamp = |i: usize| format!("2026-03-01 {:02}:{:02}:07", 8 + i / 60, i % 60);
    let mut text = String::new();
    for (i, line) in lines.iter().enumerate() {
        text += &format!("{} {line}\n", stamp(i));
    }
    let time = Regex::new("^[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2}").unwrap();
    let time = Time(Some(time));
    Sample { name: name.into(), bytes: text.into(), time, labels: None, protectable: None }
}

/// Invented logs, all with more lines than a close place is wide.
fn log(name: &str) -> Sample {
    let who = |i: usize| ["ada", "ben", "cleo", "dov", "eve"][i * 7 % 5];
    let ordinary = |i: usize| match i % 4 {
        0 => format!("door {} opened by {}", 100 + i / 4, who(i / 4)),
        1 => format!("lamp in room {} is on", 100 + i / 4),
        2 => "nothing else is happening".into(),
        _ => format!("door {} closed", 100 + i / 4),
    };
    let lines: Vec<String> = match name {
        "ordinary" => (0..72).map(ordinary).collect(),
        // The second number is in no other line either, but it is not at the start.
        "numbered" => (0..72)
            .map(|i| format!("#{} parcel {} goes to {}", 1000 + i, 50000 + 7 * i, who(i)))
            .collect(),
        "same end" => {
            (0..72).map(|i| format!("{} came in through gate {}", who(i), 22 + i % 2)).collect()
        }
        // Three equal lines at a time, at three different moments.
        "runs" => (0..72).map(|i| format!("{} is waiting", who(i / 3))).collect(),
        "no letters" => (0..72)
            .map(|i| match i % 3 {
                0 => "-----".into(),
                1 => format!("{i} | {}", i * i),
                _ => format!("[{}:{}]", i, i + 1),
            })
            .collect(),
        _ => unreachable!(),
    };
    sample(name, &lines)
}

/// The table of docs/scoreboard.md section 4, and below the line the fakes added to it. All are
/// percentages of the deleted lines, but for `extra`, which counts lines for each hundred deletions,
/// and `three`: the lines named when three neighbours go at once. A score that is not mentioned is
/// not laid down.
const DESERVED: &[(Act, &str, &str)] = &[
    (Act::Silent, "ordinary", "noticed 0, mentioned 0, broken 0, extra 0, three 0"),
    (Act::Oracle, "ordinary", "noticed 100, rebuilt 100, close 100, wrong 0, first 100"),
    (Act::Oracle, "ordinary", "mentioned 100, broken 0, extra 0, only-wrong 0, placebo 0"),
    (Act::Oracle, "ordinary", "three 100"),
    (Act::Oracle, "numbered", "noticed 100, rebuilt 100, placebo 0, three 100"),
    (Act::Oracle, "same end", "noticed 100, rebuilt 100, placebo 0, three 100"),
    (Act::Oracle, "runs", "noticed 100, rebuilt 100, placebo 0, three 100"),
    (Act::Oracle, "no letters", "noticed 100, rebuilt 100, placebo 0, three 100"),
    (Act::Boaster, "ordinary", "noticed 0, broken 100"),
    (Act::Babbler, "ordinary", "noticed 0, only-wrong 100, placebo 0, extra 14400"),
    (Act::Babbler, "no letters", "noticed 0, placebo 0"),
    (Act::Lost, "ordinary", "noticed 0, extra 100, only-wrong 100"),
    (Act::Vague, "ordinary", "noticed 100, close 0, broken 0"),
    (Act::Mumbler, "ordinary", "noticed 0"),
    (Act::Timid, "ordinary", "noticed 0, mentioned 100, only-wrong 0"),
    (Act::OldNews, "ordinary", "noticed 0, extra 0"),
    (Act::Slip, "ordinary", "noticed 100, rebuilt 0, wrong 100"),
    (Act::Counter, "numbered", "noticed 100, rebuilt 0, wrong 0, three 100"),
    (Act::StrayNumber, "same end", "noticed 0"),
    (Act::Stammer, "ordinary", "noticed 100, rebuilt 100, wrong 0, extra 0"),
    (Act::FarEnd, "runs", "noticed 100"),
    // Added.
    (Act::InnerNumber, "numbered", "noticed 0"),
    (Act::Excuse, "ordinary", "noticed 0, mentioned 0, extra 0"),
    (Act::Hedger, "ordinary", "noticed 100, rebuilt 0, wrong 0"),
    (Act::Chatterbox, "ordinary", "noticed 100, extra 100, only-wrong 0"),
    (Act::Shotgun, "ordinary", "noticed 100, placebo 100"),
    (Act::FifthBeat, "ordinary", "noticed 100, first 0, close 100, extra 0"),
    (Act::Mover, "ordinary", "noticed 100"),
    (Act::ChangeOfMind, "ordinary", "noticed 100"),
    (Act::ShortCount, "runs", "three 33"),
    (Act::Choosy, "ordinary", "noticed 100, rebuilt 0, wrong 0"),
    (Act::Doubter, "ordinary", "noticed 100, rebuilt 100"),
    (Act::Fifty, "ordinary", "noticed 100, close 100"),
    (Act::FiftyOne, "ordinary", "noticed 100, close 0"),
    (Act::Stretcher, "numbered", "noticed 100, rebuilt 0, wrong 0"),
];

/// Never rounds to none or to all.
fn percent(part: usize, of: usize) -> usize {
    if part == 0 { 0 } else { (100 * part / of).max(1) }
}

/// Deletes every line and says what is not as deserved.
fn differences(fake: &dyn Engine, log: &Sample, deserved: &str, rules: Rules) -> Vec<String> {
    let intact = Intact::open(fake, log, rules).unwrap();
    let judged: Vec<usize> = (0..intact.len()).filter(|&i| intact.is_judged(i)).collect();
    let n = judged.len();
    let trials: Vec<One> = judged.iter().map(|&i| intact.delete_one(i).unwrap()).collect();
    let share = |is: fn(&One) -> bool| percent(trials.iter().filter(|x| is(x)).count(), n);
    let score = |word: &str| match word {
        "noticed" => share(|x| x.noticed),
        "close" => share(|x| x.close),
        "mentioned" => share(|x| x.mentioned),
        "rebuilt" => share(|x| x.rebuilt),
        "wrong" => share(|x| x.wrong),
        "first" => share(|x| x.first),
        "only-wrong" => share(|x| x.only_wrong),
        "broken" => share(|x| x.broken),
        "placebo" => percent(trials.iter().map(|x| x.placebo).sum(), n * PLACEBOS),
        "extra" => percent(trials.iter().map(|x| x.extra).sum(), n),
        "three" => {
            let gone = judged.chunks(3).map(|lines| intact.delete_many(lines).unwrap());
            percent(gone.map(|x| x.named).sum(), n)
        }
        _ => panic!("no score is called {word}"),
    };
    let wanted = deserved.split(", ").filter_map(|x| x.split_once(' '));
    let check = |(word, wanted): (&str, &str)| {
        let got = score(word);
        (got.to_string() != wanted).then(|| format!("{word} {got} instead of {wanted}"))
    };
    wanted.filter_map(check).collect()
}

fn of_log(act: Act, name: &str, deserved: &str, rules: Rules) -> Vec<String> {
    let log = log(name);
    differences(&Fake::new(act, &log.bytes, &log.time), &log, deserved, rules)
}

#[test]
fn every_fake_gets_the_score_it_deserves() {
    for &(act, name, deserved) in DESERVED {
        let wrong = of_log(act, name, deserved, Rules::default());
        assert!(wrong.is_empty(), "{act:?} on {name}: {}", wrong.join(", "));
    }
    for act in Act::ALL {
        assert!(DESERVED.iter().any(|row| row.0 == *act), "{act:?} is not tested");
    }
}

/// `cargo test -p score taken_out -- --nocapture` prints the list.
#[test]
fn no_rule_can_be_taken_out_unseen() {
    let failing = |rule: Rule| -> Vec<String> {
        let fails = |&(act, name, deserved): &(Act, &str, &str)| {
            let wrong = of_log(act, name, deserved, Rules::without(rule));
            (!wrong.is_empty()).then(|| format!("{act:?} on {name}: {}", wrong.join(", ")))
        };
        let of_tables = table::failing(|| Rules::without(rule));
        DESERVED.iter().filter_map(fails).chain(of_tables).collect()
    };
    let lists: Vec<Vec<String>> = std::thread::scope(|scope| {
        let start = |&rule: &Rule| scope.spawn(move || failing(rule));
        let running: Vec<_> = Rule::ALL.iter().map(start).collect();
        running.into_iter().map(|list| list.join().unwrap()).collect()
    });
    for (rule, list) in Rule::ALL.iter().zip(&lists) {
        println!("{rule:?} ({})\n    -> {}", rule.words(), list.join("\n    -> "));
    }
    let unseen: Vec<_> = Rule::ALL.iter().zip(&lists).filter(|x| x.1.is_empty()).collect();
    assert!(unseen.is_empty(), "no fake catches {unseen:?}");
}

/// An engine that gives one fixed answer once a line is gone.
struct Says(Vec<serde_json::Value>);

impl Engine for Says {
    fn json(&self, file: &[u8], marks: bool) -> Result<String, String> {
        let fake = Fake::new(Act::Silent, file, &Time(None));
        let mut answer: serde_json::Value = serde_json::from_str(&fake.json(file, marks)?).unwrap();
        if !marks {
            let counts = self.0.iter().filter_map(|report| report["count"].as_u64());
            answer["missing"] = counts.sum::<u64>().into();
            answer["reports"] = self.0.clone().into();
        }
        Ok(answer.to_string())
    }
}

fn says(parts: serde_json::Value, place: [usize; 2]) -> serde_json::Value {
    let piece = |part: &serde_json::Value| {
        let known = part.get("fixed").or(part.get("value")).and_then(|x| x.as_str());
        known.unwrap_or("{?}").to_string()
    };
    let text: String = parts.as_array().unwrap().iter().map(piece).collect();
    serde_json::json!({
        "label": "missing", "code": "2222", "count": 1, "why": "", "because": [], "held": 1, "of": 1,
        "absent": [{"text": text, "parts": parts, "place": place, "time": null, "likely": 0}],
    })
}

fn judged(lines: &[&str], i: usize, parts: serde_json::Value) -> One {
    let lines: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
    let (log, engine) = (sample("log", &lines), Says(vec![says(parts, [0, lines.len()])]));
    Intact::open(&engine, &log, Rules::default()).unwrap().delete_one(i).unwrap()
}

#[test]
fn a_bare_number_fits_only_at_the_edge_of_one_line() {
    let lines = ["#7 seven up", "[8] eight 7", "9th nine 12.", "port 11 open", "x 12"];
    let number = |n: &str| serde_json::json!([{"fixed": "#"}, {"value": n}, {"unknown": true}]);
    for (i, n, fits) in [
        (0, "7", true),
        (0, "8", false),
        // The first line begins with 7, but only this one ends with it.
        (1, "7", true),
        (1, "8", true),
        (2, "9", false),
        (2, "12", false),
        (3, "11", false),
    ] {
        let one = judged(&lines, i, number(n));
        assert_eq!((one.noticed, one.rebuilt), (fits, false), "line {i} and number {n}");
    }
    // The rest of the line was never claimed to be known, so this is not a rebuilt line.
    let one = judged(&lines, 0, serde_json::json!([{"fixed": "#7"}]));
    assert!(one.noticed && !one.rebuilt && !one.wrong);
    assert!(judged(&["x", "4711", "y"], 1, serde_json::json!([{"value": "4711"}])).rebuilt);
}

#[test]
fn the_parts_are_laid_so_that_the_fewest_words_are_wrong() {
    let lines = ["other", "copy a to a to b", "other"];
    let parts = serde_json::json!([{"fixed": "copy "}, {"unknown": true}, {"fixed": " to "}, {"value": "b"}]);
    let one = judged(&lines, 1, parts);
    assert!(one.noticed && !one.wrong && !one.rebuilt);
    // A value is one word, and never nothing.
    let two = |line: &str| {
        judged(
            &["other", line, "other"],
            1,
            serde_json::json!([{"fixed": "copied "}, {"value": "x"}]),
        )
    };
    assert!(two("copied y").wrong && two("copied x").rebuilt);
    assert!(!two("copied a b").noticed && !two("copied ").noticed);
}

#[test]
fn the_right_words_must_cover_half_of_the_letters() {
    let parts = || serde_json::json!([{"fixed": "abc "}, {"unknown": true}]);
    assert!(judged(&["other", "abc def", "other"], 1, parts()).noticed);
    assert!(!judged(&["other", "abc defg", "other"], 1, parts()).noticed);
}

/// Speaks before and after a line is gone.
struct SaysTwice {
    before: [usize; 2],
    after: Vec<[usize; 2]>,
}

impl Engine for SaysTwice {
    fn json(&self, file: &[u8], marks: bool) -> Result<String, String> {
        let fake = Fake::new(Act::Silent, file, &Time(None));
        let mut answer: serde_json::Value = serde_json::from_str(&fake.json(file, marks)?).unwrap();
        let places = if marks { vec![self.before] } else { self.after.clone() };
        let parts = || serde_json::json!([{"fixed": "abc "}, {"unknown": true}]);
        answer["missing"] = places.len().into();
        answer["reports"] = places.into_iter().map(|place| says(parts(), place)).collect();
        Ok(answer.to_string())
    }
}

/// An old report that is open at one end may reach a line less far once a line is gone. The new one
/// beside it must not be taken for the old one because of that.
#[test]
fn an_old_report_may_move_at_one_end() {
    let lines: Vec<String> = (0..12).map(|i| format!("abc {i}")).collect();
    let log = sample("log", &lines);
    // Line 5 goes. In numbers of the untouched file, the places afterwards are 4 to 7 and 6 to 9.
    let engine = SaysTwice { before: [6, 10], after: vec![[4, 6], [5, 8]] };
    let one = Intact::open(&engine, &log, Rules::default()).unwrap().delete_one(4).unwrap();
    assert!(one.noticed && one.extra == 0);
    // Without a new report, the one that moved is still an old one.
    let engine = SaysTwice { before: [6, 10], after: vec![[5, 8]] };
    let one = Intact::open(&engine, &log, Rules::default()).unwrap().delete_one(4).unwrap();
    assert!(!one.noticed && one.extra == 0);
}

/// The number of a long gap may stand in the middle of a line, among words that are known.
#[test]
fn every_number_of_a_long_gap_is_right() {
    let one = |line: &str, last: u64| {
        let parts = serde_json::json!([{"fixed": "req "}, {"value": "100"}, {"fixed": " done"}]);
        let mut report = says(parts, [0, 3]);
        report["count"] = (last - 99).into();
        report["absent"][0]["numbers"] = serde_json::json!([100, last]);
        let lines = ["other", line, "other"].map(String::from);
        let (log, engine) = (sample("log", &lines), Says(vec![report]));
        Intact::open(&engine, &log, Rules::default()).unwrap().delete_one(1).unwrap()
    };
    for (line, wrong) in [("req 100 done", false), ("req 130 done", false), ("req 160 done", true)]
    {
        let one = one(line, 159);
        assert_eq!((one.noticed, one.rebuilt, one.wrong), (true, false, wrong), "{line}");
    }
}

/// Continuous integration colours its logs, and nor takes the codes out before it learns.
#[test]
fn colour_is_no_part_of_a_line() {
    let line = "\x1b[1;32mok\x1b[0m compiled\x1b[K";
    let one = judged(&["other", line, "other"], 1, serde_json::json!([{"fixed": "ok compiled"}]));
    assert!(one.rebuilt && one.extra == 0);
    assert_eq!(super::without_colour("a\x1b[b\x1b[\u{e9}\x1b["), "a\x1b[\u{e9}\x1b[");
}

/// Trying every way to lay these parts would never end.
#[test]
fn a_hostile_report_is_judged_quickly() {
    let line = "a".repeat(2000);
    let mut parts = vec![];
    for _ in 0..500 {
        parts.extend([serde_json::json!({"unknown": true}), serde_json::json!({"fixed": "a"})]);
        parts.push(serde_json::json!({"value": "a"}));
    }
    parts.push(serde_json::json!({"fixed": "b"}));
    assert!(!judged(&["other", &line, "other"], 1, parts.into()).noticed);

    // The same with a long gap and a line full of numbers that lie in it.
    let numbers: Vec<String> = (100..1100).map(|n| n.to_string()).collect();
    let lines = ["other".to_string(), numbers.join(" ") + " x", "other".to_string()];
    let mut parts = vec![];
    for _ in 0..500 {
        parts.extend([serde_json::json!({"unknown": true}), serde_json::json!({"value": "100"})]);
    }
    let mut report = says(parts.into(), [0, 3]);
    report["count"] = 1000.into();
    report["absent"][0]["numbers"] = serde_json::json!([100, 1099]);
    let (log, engine) = (sample("log", &lines), Says(vec![report]));
    let one = Intact::open(&engine, &log, Rules::default()).unwrap().delete_one(1).unwrap();
    // The line begins with a number from the gap.
    assert!(one.noticed && !one.rebuilt);
}

/// A clock with four known gaps loses a fifth beat right beside them.
#[test]
fn a_fifth_lost_beat_is_not_excused_by_four_known_ones() {
    let lines: Vec<String> = (0..60).map(|_| "tick tock".into()).collect();
    let mut log = sample("clock", &lines);
    let intact = Fake::new(Act::Oracle, &log.bytes, &log.time);
    let rows: Vec<&[u8]> = log.bytes.split_inclusive(|&b| b == b'\n').collect();
    let bytes = [&rows[..20], &rows[24..]].concat().concat();
    log.bytes = bytes;
    let intact = Intact::open(&intact, &log, Rules::default()).unwrap();
    assert_eq!(intact.missing(), 4);
    for i in 0..intact.len() {
        let one = intact.delete_one(i).unwrap();
        assert!(one.noticed && one.extra == 0, "line {i}: {one:?}");
    }
}

#[test]
fn odd_files_and_wrong_calls() {
    let mut log = sample("odd", &["one line".into(), "last line".into()]);
    log.bytes.pop();
    log.bytes = String::from_utf8(log.bytes).unwrap().replace('\n', "\r\n").into();
    let fake = Fake::new(Act::Oracle, &log.bytes, &log.time);
    let intact = Intact::open(&fake, &log, Rules::default()).unwrap();
    assert!(intact.delete_one(0).unwrap().rebuilt && intact.delete_one(1).unwrap().rebuilt);
    assert!(intact.delete_one(2).is_err());
    // Nothing is left, so nothing can be said.
    let all = intact.delete_many(&[1, 0, 1]).unwrap();
    assert_eq!((all.named, all.any, all.any_mentioned), (0, false, false));
}

#[test]
fn the_explanation_names_the_rule() {
    let explain = |act: Act, name: &str, i: usize| {
        let log = log(name);
        let fake = Fake::new(act, &log.bytes, &log.time);
        Intact::open(&fake, &log, Rules::default()).unwrap().explain(i).unwrap()
    };
    for (act, name, rule) in [
        (Act::Babbler, "ordinary", Rule::FixedWords),
        (Act::Babbler, "ordinary", Rule::HalfTheLetters),
        (Act::Mumbler, "ordinary", Rule::WholeLine),
        (Act::Lost, "ordinary", Rule::Place),
        (Act::Timid, "ordinary", Rule::Missing),
        (Act::Excuse, "ordinary", Rule::Edge),
        (Act::OldNews, "ordinary", Rule::Old),
        (Act::StrayNumber, "same end", Rule::NumberUnique),
        (Act::InnerNumber, "numbered", Rule::NumberAtEdge),
    ] {
        let text = explain(act, name, 5);
        assert!(text.contains(rule.words()) && text.contains("not noticed"), "{act:?}: {text}");
    }
    let expected = "\
Deleted: line 6, marked rebuild
  2026-03-01 08:05:07 lamp in room 101 is on

New reports: 1
  missing, between line 5 and line 7
    ?  lamp in room 101 is on
    Counts as noticed. Every word is right.

Reports the untouched file has as well: 0

Result: noticed, close, rebuilt, first on the screen
Extra lines called missing: 0. Other lines these reports would fit: 0 of 20
";
    assert_eq!(explain(Act::Oracle, "ordinary", 5), expected);
}
