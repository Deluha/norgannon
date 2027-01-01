//! `cargo score --calendar FILE:KEY:STEP:EVERY`: real tables, checked against the calendar.
//!
//! Every step between a key's own first and last row that has no row is a true hole. That is plain
//! counting and uses nothing of nor, so it shows holes that nor does not see, and holes that are none.

use crate::corpus::{Random, Sample, from_path};
use crate::engine::{Answer, Engine, Label, Table};
use crate::measure::in_parallel;
use crate::rows::Rows;
use crate::trial::{Intact, Rules, safe};
use std::collections::{BTreeMap, BTreeSet};

/// Rows deleted together, or one in twenty if that is fewer.
const TOGETHER: usize = 300;
/// Rows deleted one at a time: of those nor promises to notice, and of those it says would vanish.
const PROMISED: usize = 200;
const VANISHING: usize = 40;
/// A wrong distance on the command line must not fill the memory.
const MOST_STEPS: i64 = 10_000_000;
/// Wrong holes shown of each kind.
const SHOWN: usize = 5;

/// What a person asks for.
struct Wanted<'a> {
    path: &'a str,
    /// Empty for a file with one row for each step and no key.
    key: &'a str,
    step: &'a str,
    every: i64,
}

/// A step can be a day, a month, a second or a plain number, and is counted in those.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Unit {
    Day,
    Month,
    Second,
    Number,
}

type Hole = (String, i64);

/// The steps of one key.
struct Key {
    holes: BTreeSet<i64>,
    /// Steps from its first row to its last, both included.
    due: usize,
}

/// Returns whether every file is as it should be.
pub fn run(engine: &dyn Engine, files: &[&str]) -> Result<bool, String> {
    let mut passes = true;
    for which in files {
        let (text, is_right) = check(engine, &Wanted::read(which)?)?;
        print!("{text}");
        passes &= is_right;
    }
    Ok(passes)
}

impl<'a> Wanted<'a> {
    fn read(which: &'a str) -> Result<Self, String> {
        let wrong = || {
            format!(
                "{which}: write FILE:KEY:STEP:EVERY, such as shops.csv:shop:date:1. KEY may be empty"
            )
        };
        let mut words = which.rsplitn(4, ':');
        let mut next = || words.next().ok_or_else(wrong);
        let (every, step, key, path) = (next()?, next()?, next()?, next()?);
        let every = every.parse().ok().filter(|&every| every > 0).ok_or_else(wrong)?;
        Ok(Wanted { path, key, step, every })
    }
}

impl Key {
    fn is_full(&self, percent: usize) -> bool {
        100 * (self.due - self.holes.len()) >= percent * self.due
    }
}

fn check(engine: &dyn Engine, wanted: &Wanted) -> Result<(String, bool), String> {
    let path = wanted.path;
    let sample = (from_path(path).samples)()?.remove(0);
    let intact = Intact::open(engine, &sample, Rules::default())?;
    let Some(table) = intact.table() else {
        return Ok((format!("\n{path}\n  WRONG: nor takes it for a log\n"), false));
    };
    let book = Book::open(&sample.bytes, table, wanted).map_err(|e| format!("{path}: {e}"))?;
    let mut said = Said { out: format!("\n{path}\n"), problems: 0 };
    said.out += &book.describe(table);
    let mut chance = Random::named(&format!("rows of {}", file_name(path)));
    untouched(engine, &sample, &book, &mut said)?;
    together(engine, &sample, &book, &mut chance, &mut said)?;
    one_by_one(&intact, &mut chance, &mut said)?;
    if said.problems == 0 {
        said.out += "  all as it should be\n";
    }
    Ok((said.out, said.problems == 0))
}

/// The table, with the step that each row stands for.
struct Book {
    rows: Rows,
    columns: Columns,
    unit: Unit,
    every: i64,
    /// For each row its key and step, if they can be read.
    steps: Vec<Option<Hole>>,
    keys: BTreeMap<String, Key>,
}

impl Book {
    fn open(file: &[u8], table: &Table, wanted: &Wanted) -> Result<Book, String> {
        let rows = Rows::read(file, table.separator, table.header);
        let column = |name: &str| {
            let place = rows.header.iter().position(|is| is == name);
            place.ok_or_else(|| format!("no column is called {name:?}"))
        };
        let key = if wanted.key.is_empty() { None } else { Some(column(wanted.key)?) };
        let columns = Columns { key, step: column(wanted.step)? };
        let first = rows.rows.iter().find_map(|row| read_step(row.get(columns.step)?));
        let (unit, _) = first.ok_or_else(|| format!("no step in {:?} can be read", wanted.step))?;
        let hole = |row: &Vec<String>| columns.hole(|column| row.get(column).cloned(), unit);
        let steps: Vec<Option<Hole>> = rows.rows.iter().map(hole).collect();
        let keys = truth(steps.iter().flatten(), wanted.every)?;
        Ok(Book { rows, columns, unit, every: wanted.every, steps, keys })
    }

    fn describe(&self, table: &Table) -> String {
        let full = self.keys.values().filter(|key| key.is_full(90)).count();
        let (rows, keys) = (self.rows.rows.len(), self.keys.len());
        let mut out = format!("  {rows} rows, {keys} keys, {full} of them at least 90% full\n");
        let unread = self.steps.iter().filter(|step| step.is_none()).count();
        if unread > 0 {
            out += &format!("  {unread} rows without a step that can be read\n");
        }
        out += &match &table.grid {
            None => "  nor found no grid\n".to_string(),
            Some(grid) => format!("  grid: {}\n", safe(&grid.words())),
        };
        out
    }

    /// The true holes of all keys that are at least so full.
    fn holes(&self, percent: usize) -> BTreeSet<Hole> {
        let keys = self.keys.iter().filter(|(_, key)| key.is_full(percent));
        keys.flat_map(|(name, key)| key.holes.iter().map(|&step| (name.clone(), step))).collect()
    }

    /// The keys and steps that nor calls missing in this file. A missing row without a key or a step
    /// can be checked by nobody.
    fn called(
        &self,
        engine: &dyn Engine,
        file: &[u8],
        said: &mut Said,
    ) -> Result<BTreeSet<Hole>, String> {
        let answer = Answer::read(&engine.json(file, false)?, false)?;
        let missing = answer.reports.iter().filter(|report| report.label == Label::Missing);
        let rows = missing.flat_map(|report| &report.absent);
        let (mut holes, mut unclear) = (BTreeSet::new(), vec![]);
        for entry in rows {
            let cell = |column: usize| entry.row.as_ref()?.cells.get(column)?.clone();
            match self.columns.hole(cell, self.unit) {
                Some(hole) => _ = holes.insert(hole),
                None => unclear.push(safe(&entry.name.text)),
            }
        }
        said.wrong("missing, without a key and a step", unclear.into_iter());
        Ok(holes)
    }

    fn show(&self, (key, step): &Hole) -> String {
        let comma = if key.is_empty() { "" } else { ", " };
        format!("{}{comma}{}", safe(key), write_step(self.unit, *step))
    }
}

/// Is every hole found, and is every one that is found a hole?
fn untouched(
    engine: &dyn Engine,
    sample: &Sample,
    book: &Book,
    said: &mut Said,
) -> Result<(), String> {
    let (every, due) = (book.holes(0), book.holes(90));
    let found = book.called(engine, &sample.bytes, said)?;
    let both = due.intersection(&found).count();
    said.out += &format!(
        "  true holes of those keys {}, called missing {}, both {both}\n",
        due.len(),
        found.len()
    );
    let others = found.intersection(&every).count() - both;
    if others > 0 {
        said.out += &format!("  {others} more are true holes of keys that are less full\n");
    }
    let show = |hole| book.show(hole);
    said.wrong("called missing, but no hole", found.difference(&every).map(show));
    said.wrong("a true hole, but not called missing", due.difference(&found).map(show));
    Ok(())
}

/// Many rows at once, of keys that stay regular without them.
fn together(
    engine: &dyn Engine,
    sample: &Sample,
    book: &Book,
    chance: &mut Random,
    said: &mut Said,
) -> Result<(), String> {
    let solid = |&at: &usize| {
        let key = book.steps[at].as_ref().and_then(|(key, _)| book.keys.get(key));
        book.rows.lines[at].is_some() && key.is_some_and(|key| key.is_full(95))
    };
    let mut gone: Vec<usize> = (0..book.steps.len()).filter(solid).collect();
    chance.shuffle(&mut gone);
    gone.truncate(TOGETHER.min(gone.len() / 20));
    let gone: BTreeSet<usize> = gone.into_iter().collect();
    let left = book.steps.iter().enumerate().filter(|(at, _)| !gone.contains(at));
    let later = truth(left.filter_map(|(_, step)| step.as_ref()), book.every)?;
    let lines: BTreeSet<usize> = gone.iter().filter_map(|&at| book.rows.lines[at]).collect();
    let found = book.called(engine, &without(&sample.bytes, &lines), said)?;

    let is_true = |(key, step): &Hole| later.get(key).is_some_and(|key| key.holes.contains(step));
    let wrong: Vec<&Hole> = found.iter().filter(|hole| !is_true(hole)).collect();
    let lost: BTreeSet<&Hole> = gone.iter().filter_map(|&at| book.steps[at].as_ref()).collect();
    let seen = lost.iter().filter(|hole| found.contains(**hole)).count();
    said.out += &format!(
        "  {} rows deleted together: {seen} reported, {} false\n",
        gone.len(),
        wrong.len()
    );
    said.wrong("false once many rows were gone", wrong.into_iter().map(|hole| book.show(hole)));
    Ok(())
}

/// Single rows, those that nor promises to notice and some of the others.
fn one_by_one(intact: &Intact, chance: &mut Random, said: &mut Said) -> Result<(), String> {
    let mut some = |marks: &[u8], most: usize| {
        let wanted = |&i: &usize| intact.is_judged(i) && marks.contains(&intact.mark(i));
        let mut lines: Vec<usize> = (0..intact.len()).filter(wanted).collect();
        chance.shuffle(&mut lines);
        lines.truncate(most);
        lines
    };
    let (promised, vanishing) = (some(b"rn", PROMISED), some(b"v", VANISHING));
    let chosen = [promised.as_slice(), vanishing.as_slice()].concat();
    let trials = in_parallel(chosen.len(), |at| intact.delete_one(chosen[at]));
    let trials = trials.into_iter().collect::<Result<Vec<_>, _>>()?;
    let (kept, unpromised) = trials.split_at(promised.len());
    let broken = promised.iter().zip(kept).filter(|(_, one)| one.broken);
    let broken: Vec<String> = broken.map(|(line, _)| (line + 1).to_string()).collect();
    said.out += &format!(
        "  deleted one at a time: {} promised to be noticed, {} broken. {} said to vanish, {} \
         noticed after all\n",
        kept.len(),
        broken.len(),
        unpromised.len(),
        unpromised.iter().filter(|one| one.noticed).count()
    );
    said.wrong("promise broken, line", broken.into_iter());
    Ok(())
}

/// What is printed about one file, and how much in it is wrong.
struct Said {
    out: String,
    problems: usize,
}

impl Said {
    fn wrong(&mut self, what: &str, which: impl Iterator<Item = String>) {
        let all: Vec<String> = which.collect();
        for one in all.iter().take(SHOWN) {
            self.out += &format!("  WRONG: {what}: {one}\n");
        }
        if all.len() > SHOWN {
            self.out += &format!("  and {} more\n", all.len() - SHOWN);
        }
        self.problems += all.len();
    }
}

/// Where the key and the step stand, from 0.
struct Columns {
    key: Option<usize>,
    step: usize,
}

impl Columns {
    fn hole(&self, cell: impl Fn(usize) -> Option<String>, unit: Unit) -> Option<Hole> {
        let (is, step) = read_step(&cell(self.step)?)?;
        let key = self.key.map_or(Some(String::new()), cell)?;
        (is == unit).then_some((key, step))
    }
}

fn truth<'a>(
    rows: impl Iterator<Item = &'a Hole>,
    every: i64,
) -> Result<BTreeMap<String, Key>, String> {
    let mut have: BTreeMap<&str, BTreeSet<i64>> = BTreeMap::new();
    for (key, step) in rows {
        have.entry(key).or_default().insert(*step);
    }
    let mut keys = BTreeMap::new();
    for (key, steps) in have {
        let (first, last) = (*steps.first().unwrap_or(&0), *steps.last().unwrap_or(&0));
        if last.checked_sub(first).is_none_or(|span| span / every > MOST_STEPS) {
            return Err(format!("{every} is too short a distance between steps"));
        }
        let due = || (0..=(last - first) / every).map(|n| first + n * every);
        let holes = due().filter(|step| !steps.contains(step)).collect();
        keys.insert(key.to_string(), Key { holes, due: due().count() });
    }
    Ok(keys)
}

fn without(file: &[u8], lines: &BTreeSet<usize>) -> Vec<u8> {
    let all = file.split_inclusive(|&byte| byte == b'\n').enumerate();
    all.filter(|(at, _)| !lines.contains(at)).flat_map(|(_, line)| line).copied().collect()
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// `2026-11-14`, `2026-11`, `2026-11-14 08:00`, `2026-11-14T08:00:00Z` or a whole number. A zone
/// other than Z is not read.
fn read_step(text: &str) -> Option<(Unit, i64)> {
    let digits = |text: &str| -> Option<i64> {
        text.bytes().all(|byte| byte.is_ascii_digit()).then(|| text.parse().ok())?
    };
    if let Some(number) = digits(text) {
        return Some((Unit::Number, number));
    }
    let (date, time) = match text.split_once(['T', ' ']) {
        Some((date, time)) => (date, Some(time)),
        None => (text, None),
    };
    let parts: Vec<&str> = date.split('-').collect();
    let lengths: Vec<usize> = parts.iter().map(|part| part.len()).collect();
    let (year, month) = (digits(parts[0])?, digits(parts.get(1)?)?);
    if !(1..=12).contains(&month) {
        return None;
    }
    if lengths == [4, 2] && time.is_none() {
        return Some((Unit::Month, year * 12 + month - 1));
    }
    if lengths != [4, 2, 2] {
        return None;
    }
    let day = days(year, month, digits(parts[2])?)?;
    let Some(time) = time else { return Some((Unit::Day, day)) };
    let time = time.strip_suffix('Z').unwrap_or(time);
    let time: Option<Vec<i64>> =
        time.split(':').map(|part| digits(part).filter(|&n| part.len() == 2 && n < 60)).collect();
    let seconds = match time?.as_slice() {
        [hour, minute] => hour * 3600 + minute * 60,
        [hour, minute, second] => hour * 3600 + minute * 60 + second,
        _ => return None,
    };
    (seconds < 86_400).then_some((Unit::Second, day * 86_400 + seconds))
}

fn write_step(unit: Unit, step: i64) -> String {
    match unit {
        Unit::Number => step.to_string(),
        Unit::Month => format!("{:04}-{:02}", step.div_euclid(12), step.rem_euclid(12) + 1),
        Unit::Day => {
            // Guess the year, then walk. No year is longer than 366 days.
            let mut year = step / 366;
            while first_day(year + 1) <= step {
                year += 1;
            }
            let of_year = |month: i64| first_day(year) + days_before(year, month);
            let month = (1..=12).rev().find(|&month| of_year(month) <= step).unwrap_or(1);
            format!("{year:04}-{month:02}-{:02}", step - of_year(month) + 1)
        }
        Unit::Second => {
            let (day, rest) = (step.div_euclid(86_400), step.rem_euclid(86_400));
            let (hour, minute, second) = (rest / 3600, rest / 60 % 60, rest % 60);
            format!("{} {hour:02}:{minute:02}:{second:02}", write_step(Unit::Day, day))
        }
    }
}

/// Days from the first of January in the year 0 to this one.
fn days(year: i64, month: i64, day: i64) -> Option<i64> {
    let length = days_before(year, month + 1) - days_before(year, month);
    (1..=length).contains(&day).then(|| first_day(year) + days_before(year, month) + day - 1)
}

fn first_day(year: i64) -> i64 {
    // The leap years before this one. The year 0 is one.
    let leap = if year == 0 { 0 } else { (year - 1) / 4 - (year - 1) / 100 + (year - 1) / 400 + 1 };
    365 * year + leap
}

/// Days of the year before this month. The 13th month is the next year.
fn days_before(year: i64, month: i64) -> i64 {
    let is_leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    const BEFORE: [i64; 13] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334, 365];
    BEFORE[month as usize - 1] + (is_leap && month > 2) as i64
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::fakes::{SayRow, table_answer};
    use serde_json::{Value, json};
    use std::path::PathBuf;

    /// Reads a table of `date,shop,n` as nor should: every day between a shop's first and last.
    #[derive(Clone, Copy, PartialEq)]
    pub enum Clerk {
        Honest,
        /// Says nothing of one hole.
        Forgetful,
        /// Calls a day missing on which the shop was not there yet.
        Inventive,
        /// Promises the first and the last rows as well.
        Boastful,
        /// Gives the days but no shop.
        Vague,
    }

    impl Engine for Clerk {
        fn json(&self, file: &[u8], marks: bool) -> Result<String, String> {
            let rows = Rows::read(file, b',', true);
            if rows.header != ["date", "shop", "n"] {
                return Err("not for me".into());
            }
            let columns = Columns { key: Some(1), step: 0 };
            let step =
                |row: &Vec<String>| columns.hole(|c| row.get(c).cloned(), Unit::Day).unwrap();
            let steps: Vec<Hole> = rows.rows.iter().map(step).collect();
            let keys = truth(steps.iter(), 1).unwrap();
            let mut holes: Vec<Hole> = keys
                .iter()
                .flat_map(|(name, key)| key.holes.iter().map(|&step| (name.clone(), step)))
                .collect();
            match self {
                Clerk::Forgetful => _ = holes.pop(),
                Clerk::Inventive => holes.push(("ada".into(), 7)),
                _ => {}
            }
            let say = |(shop, step): &Hole| {
                let shop = (*self != Clerk::Vague).then(|| shop.clone());
                SayRow {
                    label: Label::Missing,
                    by: vec![1, 0],
                    cells: vec![Some(write_step(Unit::Day, *step)), shop, None],
                    place: (0, 1),
                    stretch: None,
                }
            };
            let says: Vec<SayRow> = holes.iter().map(say).collect();
            let is_end = |at: usize| {
                let of_shop = || steps.iter().filter(|step| step.0 == steps[at].0);
                of_shop().max() == Some(&steps[at]) || of_shop().min() == Some(&steps[at])
            };
            let mut marked = vec![b'v'; rows.count_lines()];
            for (at, line) in rows.lines.iter().enumerate() {
                if *self == Clerk::Boastful || !is_end(at) {
                    marked[line.unwrap()] = b'n';
                }
            }
            let marked = marks.then_some(&marked[..]);
            let mut answer: Value =
                serde_json::from_str(&table_answer(&rows.header, b',', &rows, &says, marked))
                    .unwrap();
            answer["table"]["grid"] = json!({
                "key": ["shop"], "step": "date", "every": "day", "one_row": true,
                "keys": keys.len(), "steps": 40, "not_judged": [], "stopped": [],
            });
            Ok(answer.to_string())
        }
    }

    /// A file for one test, which is gone afterwards.
    pub struct TestFile(pub PathBuf);

    impl TestFile {
        pub fn new(name: &str, text: &str) -> TestFile {
            // The rows to delete are drawn by the name of the file, so that must not change.
            let folder = std::env::temp_dir().join(format!("nor-{}", std::process::id()));
            std::fs::create_dir_all(&folder).unwrap();
            let path = folder.join(name);
            std::fs::write(&path, text).unwrap();
            TestFile(path)
        }
    }

    impl Drop for TestFile {
        fn drop(&mut self) {
            _ = std::fs::remove_file(&self.0);
        }
    }

    /// Four shops and 40 days over the end of a February. Two rows are missing, and the last shop
    /// has only every other day.
    pub fn shops() -> String {
        let mut text = String::from("date,shop,n\n");
        let first = days(2024, 2, 10).unwrap();
        for day in 0..40 {
            for shop in ["ada", "ben", "cleo", "dov"] {
                let lost = [(19, "ada"), (20, "ben")].contains(&(day, shop));
                if !lost && (shop != "dov" || day % 2 == 0) {
                    text += &format!(
                        "{},{shop},{}\n",
                        write_step(Unit::Day, first + day),
                        day * 7 % 10
                    );
                }
            }
        }
        text
    }

    #[test]
    fn the_calendar_finds_who_is_wrong() {
        let file = TestFile::new("calendar.csv", &shops());
        let which = format!("{}:shop:date:1", file.0.display());
        let check = |clerk: Clerk| check(&clerk, &Wanted::read(&which).unwrap()).unwrap();
        let (text, passes) = check(Clerk::Honest);
        assert!(passes, "{text}");
        for line in [
            "138 rows, 4 keys, 3 of them at least 90% full",
            "grid: shop by date, every day: 4 keys, 40 steps",
            "true holes of those keys 2, called missing 21, both 2",
            "19 more are true holes of keys that are less full",
            // One of the five is the first row of ada. Without it she begins a day later, and nobody
            // can know that.
            "5 rows deleted together: 4 reported, 0 false",
            "130 promised to be noticed, 0 broken. 8 said to vanish, 0 noticed after all",
        ] {
            assert!(text.contains(line), "{line} is not in {text}");
        }
        for (clerk, words) in [
            (Clerk::Inventive, "called missing, but no hole: ada, 0000-01-08"),
            (Clerk::Inventive, "false once many rows were gone: ada, 0000-01-08"),
            (Clerk::Boastful, "promise broken, line: "),
            (Clerk::Vague, "a true hole, but not called missing: ada, 2024-02-29"),
            (Clerk::Vague, "missing, without a key and a step: 2024-02-29,{?},{?}"),
        ] {
            let (text, passes) = check(clerk);
            assert!(!passes && text.contains(words), "{words} is not in {text}");
        }
        // Dov is not full, so his hole may be left out.
        assert!(check(Clerk::Forgetful).1);
        let wanted = Wanted { path: file.0.to_str().unwrap(), key: "till", step: "date", every: 1 };
        assert!(super::check(&Clerk::Honest, &wanted).is_err_and(|e| e.contains("till")));
    }

    #[test]
    fn a_log_fails_and_a_wrong_call_is_explained() {
        let file = TestFile::new("log.csv", "one\ntwo\n");
        let which = format!("{}::date:1", file.0.display());
        let log = crate::fakes::Fake::new(
            crate::fakes::Act::Silent,
            b"one\ntwo\n",
            &crate::corpus::Time(None),
        );
        let (text, passes) = check(&log, &Wanted::read(&which).unwrap()).unwrap();
        assert!(!passes && text.contains("takes it for a log"));
        for which in ["a.csv", "a.csv:x:1", "a.csv:k:s:0", "a.csv:k:s:x"] {
            assert!(
                Wanted::read(which).is_err_and(|e| e.contains("FILE:KEY:STEP:EVERY")),
                "{which}"
            );
        }
        let wanted = Wanted::read(r"C:\x.csv::s:4").unwrap();
        assert_eq!((wanted.path, wanted.key, wanted.step, wanted.every), (r"C:\x.csv", "", "s", 4));
    }

    #[test]
    fn steps_are_read_and_written() {
        for (text, unit) in [
            ("2024-02-29", Unit::Day),
            ("2000-12-31", Unit::Day),
            ("1900-03-01", Unit::Day),
            ("0000-01-01", Unit::Day),
            ("2026-11", Unit::Month),
            ("2026-12-19 14:00:07", Unit::Second),
            ("1948", Unit::Number),
        ] {
            let (is, step) = read_step(text).unwrap();
            assert_eq!((is, write_step(unit, step).as_str()), (unit, text));
        }
        assert_eq!(read_step("2026-12-19T14:00Z"), read_step("2026-12-19 14:00:00"));
        let day = |text: &str| read_step(text).unwrap().1;
        assert_eq!(day("1970-01-01") + 20_000, day("2024-10-04"));
        for text in [
            "",
            "x",
            "2023-02-29",
            "2026-13",
            "2026-1-1",
            "2026-01-01 25:00",
            "1.5",
            "-3",
            "2026-01-01 ",
        ] {
            assert!(read_step(text).is_none(), "{text}");
        }
    }
}
