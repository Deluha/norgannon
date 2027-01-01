//! The same for the rules about tables.

use super::{Rule, Rules, differences};
use crate::corpus::{Sample, Time};
use crate::engine::{Engine, Label};
use crate::fakes::{RowAct, RowFake, SayRow, table_answer};
use crate::rows::Rows;
use crate::trial::{Intact, One};

/// Invented tables. Above the header is a remark, and below it a blank line.
fn table(name: &str) -> Sample {
    let day = |i: usize| format!("2026-{:02}-{:02}", 3 + i / 28, 1 + i % 28);
    let shops = ["\"ada; ben\"", "cleo", "dov \"\"", "eve", "flo", "gus"];
    let amounts = |i: usize| format!("{};{}.50", 100 + 7 * i, 3000 - 11 * i);
    let rows: Vec<String> = match name {
        // Six shops, twelve days.
        "shops" => {
            (0..72).map(|i| format!("{};{};{}", day(i / 6), shops[i % 6], amounts(i))).collect()
        }
        // One shop, so a day is enough to tell the row.
        "days" => (0..72).map(|i| format!("{};cleo;{}", day(i), amounts(i))).collect(),
        // Each row stands there twice, to the last byte.
        "twins" => {
            (0..72).map(|i| i % 36).map(|i| format!("{};cleo;{}", day(i), amounts(i))).collect()
        }
        _ => unreachable!(),
    };
    let text = format!("# made up\ndate;shop;units;revenue\n\n{}\n", rows.join("\n"));
    sample(name, &text)
}

fn sample(name: &str, text: &str) -> Sample {
    Sample {
        name: name.into(),
        bytes: text.into(),
        time: Time(None),
        labels: None,
        protectable: None,
    }
}

/// As in the list for logs.
const DESERVED: &[(RowAct, &str, &str)] = &[
    (RowAct::Oracle, "shops", "noticed 100, rebuilt 100, close 100, wrong 0, first 100"),
    (RowAct::Oracle, "shops", "mentioned 100, broken 0, extra 0, placebo 0, three 100"),
    (RowAct::Oracle, "twins", "noticed 100, rebuilt 0, broken 0, extra 0, placebo 0, three 100"),
    (RowAct::KeyOnly, "shops", "noticed 100, rebuilt 100, wrong 0, broken 0, placebo 0, three 100"),
    (RowAct::KeyOnly, "twins", "noticed 0, broken 100"),
    (RowAct::Overpromise, "shops", "noticed 100, rebuilt 0, broken 0"),
    (RowAct::MuteKey, "days", "noticed 0, extra 100"),
    (RowAct::NextDoor, "shops", "noticed 0, only-wrong 100"),
    (RowAct::Slip, "shops", "noticed 100, rebuilt 0, wrong 100"),
    (RowAct::Elsewhere, "shops", "noticed 100, rebuilt 100, close 100"),
    (RowAct::Total, "shops", "noticed 100, rebuilt 0, close 100, wrong 0, placebo 0"),
    (RowAct::LostTotal, "shops", "noticed 0"),
    (RowAct::WrongTotal, "shops", "noticed 0"),
    (RowAct::BlankTotal, "shops", "noticed 0"),
    (RowAct::Bookkeeper, "shops", "noticed 100, rebuilt 100, extra 0"),
    (RowAct::Drought, "shops", "noticed 0, mentioned 100, extra 0"),
    (RowAct::Desert, "shops", "noticed 0, mentioned 0"),
    (RowAct::Drifter, "shops", "noticed 100, extra 0"),
];

/// Each row of the list whose score is not as deserved.
pub fn failing(rules: impl Fn() -> Rules) -> Vec<String> {
    let fails = |&(act, name, deserved): &(RowAct, &str, &str)| {
        let table = table(name);
        let fake = RowFake::new(act, &table.bytes, b';');
        let wrong = differences(&fake, &table, deserved, rules());
        (!wrong.is_empty()).then(|| format!("{act:?} on {name}: {}", wrong.join(", ")))
    };
    DESERVED.iter().filter_map(fails).collect()
}

#[test]
fn every_fake_for_tables_gets_the_score_it_deserves() {
    let failing = failing(Rules::default);
    assert!(failing.is_empty(), "{}", failing.join("\n"));
    for act in RowAct::ALL {
        assert!(DESERVED.iter().any(|row| row.0 == *act), "{act:?} is not tested");
    }
}

/// Says one thing about the untouched file and another once a line is gone.
struct Says {
    before: fn() -> Vec<SayRow>,
    after: fn() -> Vec<SayRow>,
}

impl Engine for Says {
    fn json(&self, file: &[u8], marks: bool) -> Result<String, String> {
        let rows = Rows::read(file, b';', true);
        let says = if marks { self.before } else { self.after }();
        let marked = vec![b'v'; rows.count_lines()];
        Ok(table_answer(&rows.header, b';', &rows, &says, marks.then_some(&marked[..])))
    }
}

/// Columns from 0. An empty cell is not known.
fn say(by: &[usize], cells: [&str; 3]) -> SayRow {
    let cells = cells.map(|cell| (!cell.is_empty()).then(|| cell.to_string())).to_vec();
    SayRow { label: Label::Missing, by: by.to_vec(), cells, place: (0, 1), stretch: None }
}

const SMALL: &str = "day;shop;n\n1;a;5\n1;b;6\n2;a;7\n2;b;8\n2;b;9\n";

/// Deletes line `i` of the small table, counted from 0.
fn judged(i: usize, before: fn() -> Vec<SayRow>, after: fn() -> Vec<SayRow>) -> One {
    let table = sample("small", SMALL);
    let says = Says { before, after };
    let intact = Intact::open(&says, &table, Rules::default());
    intact.unwrap().delete_one(i).unwrap()
}

#[test]
fn a_row_is_named_by_its_key_and_step() {
    let one = judged(2, Vec::new, || vec![say(&[1, 0], ["1", "b", ""])]);
    assert!(one.noticed && one.rebuilt && one.close && !one.wrong);
    let one = judged(2, Vec::new, || vec![say(&[1, 0], ["1", "b", "7"])]);
    assert!(one.noticed && !one.rebuilt && one.wrong);
    // Another day, another shop, and a day that two rows of the shop have.
    assert!(!judged(2, Vec::new, || vec![say(&[1, 0], ["2", "b", "6"])]).noticed);
    assert!(!judged(2, Vec::new, || vec![say(&[1, 0], ["1", "a", "6"])]).noticed);
    assert!(!judged(4, Vec::new, || vec![say(&[1, 0], ["2", "b", "8"])]).noticed);
    // One column may do, as where there is a row for each day and no key.
    assert!(judged(2, Vec::new, || vec![say(&[2], ["", "", "6"])]).noticed);
}

/// Of two rows that were missing before, one old report excuses one new one.
#[test]
fn an_old_report_about_a_row_excuses_one() {
    let two = || vec![say(&[1, 0], ["3", "a", ""]), say(&[1, 0], ["3", "a", ""])];
    assert_eq!(judged(2, two, two).extra, 0);
    assert_eq!(judged(2, || vec![say(&[1, 0], ["3", "a", ""])], two).extra, 1);
    // The same row under another label is news.
    let unusual = || vec![SayRow { label: Label::Unusual, ..say(&[1, 0], ["1", "b", ""]) }];
    let missing = || vec![say(&[1, 0], ["1", "b", ""])];
    assert!(judged(2, unusual, missing).noticed && !judged(2, missing, missing).noticed);
}

/// A header, a blank line, a torn row and a row over two lines are no rows that can be judged. Their
/// loss must be survived all the same, also by an engine that then takes the rest for a log.
#[test]
fn a_line_that_is_no_row_may_go() {
    struct LogAfterwards(RowFake);
    impl Engine for LogAfterwards {
        fn json(&self, file: &[u8], marks: bool) -> Result<String, String> {
            let log = crate::fakes::Fake::new(crate::fakes::Act::Shotgun, b"a\nb\n", &Time(None));
            if marks { self.0.json(file, true) } else { log.json(file, false) }
        }
    }
    let text = "# x\nday;shop;n\n\n1;a;5\n1;b\n2;\"a\nb\";6\n2;b;7";
    let table = sample("odd", text);
    let engine = || RowFake::new(RowAct::Oracle, &table.bytes, b';');
    let fake = engine();
    let intact = Intact::open(&fake, &table, Rules::default()).unwrap();
    let other = LogAfterwards(engine());
    let other = Intact::open(&other, &table, Rules::default()).unwrap();
    let rows: Vec<usize> = (0..intact.len()).filter(|&i| intact.is_judged(i)).collect();
    assert_eq!(rows, [3, 7]);
    for i in 0..intact.len() {
        let one = intact.delete_one(i).unwrap();
        assert_eq!((one.noticed, one.mark), (rows.contains(&i), b"vr"[rows.contains(&i) as usize]));
        assert!(!other.delete_one(i).unwrap().noticed);
        assert!(!intact.explain(i).unwrap().is_empty() && other.explain(i).is_ok());
    }
    assert!(intact.explain(0).unwrap().contains("holds no whole row"));
    assert!(!intact.delete_many(&[0, 1, 2]).unwrap().any);
}

#[test]
fn a_row_is_explained() {
    let explain = |act: RowAct, name: &str| {
        let table = table(name);
        let fake = RowFake::new(act, &table.bytes, b';');
        Intact::open(&fake, &table, Rules::default()).unwrap().explain(4).unwrap()
    };
    let expected = "\
Deleted: line 5, marked notice
  2026-03-01;cleo;107;2989.50

New reports: 1
  missing, between line 4 and line 6
    ?  2026-03-01;cleo;{?};{?}
    Counts as noticed. Not known: 2. The key and the step are right.

Reports the untouched file has as well: 0

Result: noticed, close, rebuilt, first on the screen
Extra lines called missing: 0. Other lines these reports would fit: 0 of 20
";
    assert_eq!(explain(RowAct::KeyOnly, "shops"), expected);
    for (act, name, words) in [
        (RowAct::Oracle, "shops", "Every cell is right."),
        (RowAct::Total, "shops", "It knows no key, so it is not rebuilt."),
        (RowAct::Slip, "shops", "Wrong cells: 1."),
        (RowAct::MuteKey, "days", Rule::KeyClaimed.words()),
        (RowAct::NextDoor, "shops", Rule::KeyRight.words()),
        (RowAct::KeyOnly, "twins", Rule::KeyAlone.words()),
        (RowAct::BlankTotal, "shops", Rule::TotalClaims.words()),
        (RowAct::WrongTotal, "shops", Rule::TotalRight.words()),
        (RowAct::LostTotal, "shops", Rule::Place.words()),
        (RowAct::Desert, "shops", Rule::Stretch.words()),
        (RowAct::Drought, "shops", "2 steps until later"),
    ] {
        let text = explain(act, name);
        assert!(text.contains(words), "{act:?}: {text}");
    }
}
