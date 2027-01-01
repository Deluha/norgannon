//! Prints the scoreboard, and keeps it in score/results.txt.
//!
//! The file ends with the bare counts, one line for each row. Everything above them is worked out
//! from them again each time, so nobody can type a flattering average in by hand.

use crate::corpus::is_table;
use crate::measure::Counts;
use std::collections::BTreeMap;
use std::fmt::Write;

/// The files the averages and the limits are taken over.
pub const FIVE: [&str; 5] = ["OpenSSH", "Spark", "Hadoop", "OpenStack", "Linux"];
/// Written by real programs, with nothing deleted.
pub const RECORDINGS: [&str; 5] = ["postgres", "redis", "replica", "php", "git"];
const OTHERS: [&str; 7] =
    ["Apache", "HDFS", "Zookeeper", "checkout", "auth", "corrow-plain", "corrow-numbered"];

/// The files on which "the worst file" makes sense. In noise and shuffled files, finding nothing
/// is right.
fn is_a_log(name: &str) -> bool {
    FIVE.contains(&name) || RECORDINGS.contains(&name) || OTHERS.contains(&name)
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    pub counts: Counts,
    /// The commit whose engine produced the counts. A `+` means there were changes on top of it.
    pub commit: String,
}

/// The rows by name, in the order they are printed.
#[derive(Default)]
pub struct Board {
    pub rows: Vec<(String, Entry)>,
}

struct Column {
    title: &'static str,
    /// The part and the whole of a percentage.
    share: fn(&Counts) -> (u64, u64),
    /// Is a larger share the worse one?
    high_is_bad: bool,
}

const fn good(title: &'static str, share: fn(&Counts) -> (u64, u64)) -> Column {
    Column { title, share, high_is_bad: false }
}
const fn bad(title: &'static str, share: fn(&Counts) -> (u64, u64)) -> Column {
    Column { title, share, high_is_bad: true }
}

const ONE: [Column; 13] = [
    good("noticed", |c| (c.noticed, c.deleted)),
    good("rebuilt", |c| (c.rebuilt, c.deleted)),
    good("mentioned", |c| (c.mentioned, c.deleted)),
    good("promised", |c| (c.promised, c.deleted)),
    good("claim right", |c| (c.claimed_right, c.claimed)),
    good("close", |c| (c.close, c.noticed)),
    good("alone", |c| (c.alone, c.noticed)),
    good("first", |c| (c.first, c.deleted)),
    bad("wrong value", |c| (c.wrong, c.noticed)),
    bad("only wrong", |c| (c.only_wrong, c.deleted)),
    bad("placebo", |c| (c.placebo, c.placebo_tried)),
    good("best", |c| (c.protectable, c.known)),
    good("cheat", |c| (c.cheat, c.deleted)),
];

const MANY: [Column; 14] = [
    good("3 lines", |c| (c.three_named, 3 * c.three)),
    good("gaps", |c| (c.three_gaps, c.three)),
    good("10 lines", |c| (c.ten_named, 10 * c.ten)),
    good("gaps", |c| (c.ten_gaps, c.ten)),
    good("100", |c| (c.hundred_gaps, c.hundred)),
    good("300", |c| (c.three_hundred_gaps, c.three_hundred)),
    good("10-300", |c| (c.pieces_gaps, c.pieces)),
    good("groups", |c| (c.groups_noticed, c.groups)),
    good("promised", |c| (c.groups_promised, c.groups)),
    bad("broken", |c| (c.groups_broken, c.groups_promised)),
    good("tenth missing", |c| (c.accidents_missing, c.accidents)),
    good("mentioned", |c| (c.accidents_mentioned, c.accidents)),
    good("kinds", |c| (c.accidents, 0)),
    good("cheat", |c| (c.together_cheat, c.together)),
];

/// Of a table the same figures are shown, but for those that say nothing there: a row is known by its
/// key and not by its place, and no generator lists kinds.
const ONE_NOT_FOR_TABLES: [&str; 3] = ["close", "first", "best"];
const MANY_NOT_FOR_TABLES: [&str; 4] = ["10-300", "tenth missing", "mentioned", "kinds"];

type Count = fn(&Counts) -> u64;

/// What the first table shows as bare counts.
const PLAIN: [(&str, Count); 6] = [
    ("lines", |c| c.lines),
    ("missing", |c| c.missing),
    ("false", |c| c.false_reports),
    ("unusual", |c| c.unusual),
    ("broken", |c| c.broken),
    ("extra", |c| c.extra),
];

fn percent((part, whole): (u64, u64)) -> Option<f64> {
    (whole > 0).then_some(100.0 * part as f64 / whole as f64)
}

/// One decimal. 0.0 and 100.0 are kept for exactly none and exactly all.
fn show(value: Option<f64>) -> String {
    match value {
        None => "-".into(),
        Some(x) if x > 0.0 && x < 0.1 => "0.1".into(),
        Some(x) if x > 99.9 && x < 100.0 => "99.9".into(),
        Some(x) => format!("{x:.1}"),
    }
}

impl Board {
    pub fn get(&self, name: &str) -> Option<&Counts> {
        self.rows.iter().find(|(is, _)| is == name).map(|(_, entry)| &entry.counts)
    }

    /// Puts new rows in place of the old ones of the same name. `order` holds every known name.
    pub fn update(&mut self, new: Vec<(String, Entry)>, order: &[String]) {
        let mut all: BTreeMap<String, Entry> = std::mem::take(&mut self.rows).into_iter().collect();
        all.extend(new);
        let place = |name: &String| order.iter().position(|is| is == name).unwrap_or(order.len());
        self.rows = all.into_iter().collect();
        self.rows.sort_by_key(|(name, _)| place(name));
    }

    /// The tables a person reads.
    pub fn tables(&self) -> String {
        let mut out = String::new();
        let (tables, logs): (Vec<_>, Vec<_>) =
            self.rows.iter().partition(|(name, _)| is_table(name));
        let several = |rows: &[&(String, Entry)]| rows.iter().any(|(_, x)| x.counts.three > 0);
        let but = |columns: &'static [Column], left_out: &[&str]| -> Vec<&Column> {
            columns.iter().filter(|column| !left_out.contains(&column.title)).collect()
        };
        if !logs.is_empty() || tables.is_empty() {
            self.table(&mut out, "One line deleted", &logs, &but(&ONE, &[]), true);
        }
        if several(&logs) {
            self.table(&mut out, "Several lines deleted at once", &logs, &but(&MANY, &[]), false);
        }
        if !tables.is_empty() {
            let columns = but(&ONE, &ONE_NOT_FOR_TABLES);
            self.table(&mut out, "Tables: one row deleted", &tables, &columns, true);
        }
        if several(&tables) {
            let columns = but(&MANY, &MANY_NOT_FOR_TABLES);
            self.table(&mut out, "Tables: several rows deleted at once", &tables, &columns, false);
        }
        out
    }

    /// One table, and for logs the average and the worst below it.
    fn table(
        &self,
        out: &mut String,
        title: &str,
        shown: &[&(String, Entry)],
        columns: &[&Column],
        one: bool,
    ) {
        let mut rows: Vec<Vec<String>> = vec![];
        let mut head = vec![title.to_string()];
        if one {
            head.extend(PLAIN.map(|(title, _)| title.to_string()));
        }
        head.extend(columns.iter().map(|column| column.title.to_string()));
        rows.push(head);
        let cells = |column: &Column, counts: &Counts| match (column.share)(counts) {
            (n, 0) if column.title == "kinds" => n.to_string(),
            share => show(percent(share)),
        };
        for (name, Entry { counts, .. }) in shown {
            let mut row = vec![name.clone()];
            if one {
                row.extend(PLAIN.map(|(_, count)| count(counts).to_string()));
            }
            row.extend(columns.iter().map(|column| cells(column, counts)));
            rows.push(row);
        }

        if shown.iter().all(|(name, _)| is_table(name)) && !shown.is_empty() {
            layout(out, &rows);
            out.push('\n');
            return;
        }
        let blank = if one { PLAIN.len() } else { 0 };
        let summary = |name: String, figure: &dyn Fn(&Column) -> Option<f64>| {
            let mut row = vec![name];
            row.extend(std::iter::repeat_n(String::new(), blank));
            row.extend(columns.iter().map(|column| show(figure(column))));
            row
        };
        let five: Vec<&Counts> = FIVE.iter().filter_map(|name| self.get(name)).collect();
        if five.len() == FIVE.len() {
            rows.push(summary("average of five".into(), &|column| {
                average(&five.iter().map(|c| percent((column.share)(c))).collect::<Vec<_>>())
            }));
        }
        let logs = || self.rows.iter().filter(|(name, _)| is_a_log(name));
        if logs().count() > 1 {
            rows.push(summary("worst log".into(), &|column| {
                let all = logs().filter_map(|(_, e)| percent((column.share)(&e.counts)));
                all.reduce(if column.high_is_bad { f64::max } else { f64::min })
            }));
        }
        // Logs that are measured by themselves, such as those of the unseen test.
        if five.is_empty() && shown.len() > 1 && logs().count() == 0 {
            let all = |column: &Column| -> Vec<Option<f64>> {
                shown.iter().map(|(_, e)| percent((column.share)(&e.counts))).collect()
            };
            rows.push(summary(format!("average of these {}", shown.len()), &|c| average(&all(c))));
            rows.push(summary("worst of these".into(), &|column| {
                let worse = if column.high_is_bad { f64::max } else { f64::min };
                all(column).into_iter().flatten().reduce(worse)
            }));
        }
        layout(out, &rows);
        out.push('\n');
    }

    /// The limits of docs/scoreboard.md section 2, each with what was measured.
    pub fn limits(&self, expected: &BTreeMap<String, (u64, u64)>) -> String {
        let limits = Limits { board: self, expected }.all();
        let mut rows = vec![["Limit", "allowed", "measured", ""].map(String::from).to_vec()];
        for (what, allowed, measured, holds) in &limits {
            let verdict = match holds {
                Some(true) => "holds",
                Some(false) => "FAILS",
                None => "nothing to judge",
            };
            rows.push(vec![what.clone(), allowed.clone(), measured.clone(), verdict.into()]);
        }
        let mut out = String::new();
        layout(&mut out, &rows);
        let holding = limits.iter().filter(|limit| limit.3 == Some(true)).count();
        writeln!(out, "{holding} of {} limits hold.", limits.len()).unwrap();
        out
    }

    /// The limits that do not hold, each as one line. A limit for which there is nothing to judge
    /// does not hold either: an engine that promises nothing breaks no promise.
    pub fn not_held(&self, expected: &BTreeMap<String, (u64, u64)>) -> Vec<String> {
        let limits = Limits { board: self, expected }.all().into_iter();
        let failing = limits.filter(|limit| limit.3 != Some(true));
        let line = |(what, allowed, measured, holds): Limit| match holds {
            Some(_) => format!("{what}: allowed {allowed}, measured {measured}"),
            None => format!("{what}: allowed {allowed}, but there is nothing to judge"),
        };
        failing.map(line).collect()
    }

    /// The whole of score/results.txt.
    pub fn file(&self, expected: &BTreeMap<String, (u64, u64)>) -> String {
        let mut out = String::from(
            "Written by `cargo score --every`. Do not edit this file.\n\
             docs/scoreboard.md says what the words mean. Percentages, but for lines, missing,\n\
             false, unusual, broken, extra and kinds, which are counts.\n\n",
        );
        out += &self.tables();
        out += &self.limits(expected);
        out += "\nCOUNTS\n";
        writeln!(out, "file commit {}", Counts::NAMES.join(" ")).unwrap();
        for (name, Entry { counts, commit }) in &self.rows {
            let values: Vec<String> = counts.values().iter().map(u64::to_string).collect();
            writeln!(out, "{name} {commit} {}", values.join(" ")).unwrap();
        }
        out
    }

    /// Reads the counts back.
    pub fn read(text: &str) -> Result<Board, String> {
        let bad = |what: &str| {
            format!("score/results.txt: {what}. Run cargo score --fetch, then cargo score --every")
        };
        let (_, counts) = text.split_once("\nCOUNTS\n").ok_or_else(|| bad("no counts"))?;
        let mut lines = counts.lines();
        if lines.next() != Some(&format!("file commit {}", Counts::NAMES.join(" "))) {
            return Err(bad("the counts have other columns than the scorer has now"));
        }
        let mut rows = vec![];
        for line in lines {
            let row = || {
                let mut words = line.split(' ');
                let (name, commit) = (words.next()?, words.next()?);
                let values: Option<Vec<u64>> = words.map(|word| word.parse().ok()).collect();
                let counts = Counts::from_values(&values?)?;
                Some((name.to_string(), Entry { counts, commit: commit.to_string() }))
            };
            let row = row().ok_or_else(|| bad("a line of counts cannot be read"))?;
            if rows.iter().any(|(name, _)| *name == row.0) {
                return Err(bad(&format!("{} is there twice", row.0)));
            }
            rows.push(row);
        }
        Ok(Board { rows })
    }
}

fn average(values: &[Option<f64>]) -> Option<f64> {
    let known: Vec<f64> = values.iter().copied().flatten().collect();
    (!known.is_empty()).then(|| known.iter().sum::<f64>() / known.len() as f64)
}

/// Lines the cells up: the first column to the left, the others to the right.
fn layout(out: &mut String, rows: &[Vec<String>]) {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let width = |c: usize| rows.iter().filter_map(|row| row.get(c)).map(String::len).max();
    let widths: Vec<usize> = (0..columns).map(|c| width(c).unwrap_or(0)).collect();
    for row in rows {
        let mut line = String::new();
        for (c, cell) in row.iter().enumerate() {
            let width = widths[c];
            if c == 0 {
                write!(line, "{cell:width$}").unwrap();
            } else {
                write!(line, "  {cell:>width$}").unwrap();
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
}

/// What is limited, what is allowed, what was measured, and whether it holds.
type Limit = (String, String, String, Option<bool>);

struct Limits<'a> {
    board: &'a Board,
    expected: &'a BTreeMap<String, (u64, u64)>,
}

impl Limits<'_> {
    fn named(&self, wanted: impl Fn(&str) -> bool) -> Vec<(&str, &Counts)> {
        let all = self.board.rows.iter().map(|(name, entry)| (name.as_str(), &entry.counts));
        all.filter(|(name, _)| wanted(name)).collect()
    }

    /// The counts of several rows, or nothing if one of the rows is not there.
    fn exactly(&self, names: &[&str]) -> Option<Vec<&Counts>> {
        names.iter().map(|name| self.board.get(name)).collect()
    }

    /// One share over all the lines of several rows.
    fn overall(rows: &[(&str, &Counts)], share: fn(&Counts) -> (u64, u64)) -> Option<f64> {
        let sum = |(a, b): (u64, u64), (c, d): (u64, u64)| (a + c, b + d);
        percent(rows.iter().map(|(_, c)| share(c)).fold((0, 0), sum))
    }

    fn worst(
        rows: &[(&str, &Counts)],
        share: fn(&Counts) -> (u64, u64),
        high_is_bad: bool,
    ) -> Option<(f64, String)> {
        let all = rows.iter().filter_map(|(name, c)| Some((percent(share(c))?, name.to_string())));
        all.reduce(|a, b| if (b.0 > a.0) == high_is_bad && b.0 != a.0 { b } else { a })
    }

    fn all(&self) -> Vec<Limit> {
        let at_least = |what: &str, limit: f64, value: Option<f64>| -> Limit {
            let holds = value.map(|x| x >= limit);
            (what.into(), format!("at least {limit}%"), show(value), holds)
        };
        let at_most = |what: &str, limit: f64, value: Option<f64>| -> Limit {
            let holds = value.map(|x| x <= limit);
            (what.into(), format!("at most {limit}%"), show(value), holds)
        };
        let worst = |limit: Limit, found: &Option<(f64, String)>| match found {
            Some((_, name)) => (limit.0, limit.1, format!("{} {name}", limit.2), limit.3),
            None => limit,
        };
        let thousandth = |what: &str, limit: f64, part: u64, whole: Option<u64>| -> Limit {
            let value = whole.filter(|&n| n > 0).map(|n| 1000.0 * part as f64 / n as f64);
            let text = value.map_or("-".into(), |x| format!("{x:.2}"));
            (what.into(), format!("at most {limit} in 1,000"), text, value.map(|x| x <= limit))
        };
        let must = |what: &str, allowed: &str, measured: String, holds: Option<bool>| -> Limit {
            (what.into(), allowed.into(), measured, holds)
        };

        let five = self.exactly(&FIVE);
        let mean = |share: fn(&Counts) -> (u64, u64)| {
            let shares: Vec<_> = five.as_ref()?.iter().map(|c| percent(share(c))).collect();
            average(&shares)
        };
        let sum = |rows: &Option<Vec<&Counts>>, of: fn(&Counts) -> u64| {
            rows.as_ref().map(|rows| rows.iter().map(|c| of(c)).sum::<u64>())
        };
        let recordings = self.exactly(&RECORDINGS);
        let logs = self.named(is_a_log);
        let tables = self.named(is_table);
        let large = self.named(|name| !name.starts_with("small") && !is_table(name));
        let small = self.named(|name| name.starts_with("small") && !is_table(name));
        let total = |rows: &[(&str, &Counts)], of: fn(&Counts) -> u64| {
            rows.iter().map(|(_, c)| of(c)).sum::<u64>()
        };

        let mut all = vec![
            at_least("Noticed, average of the five", 54.0, mean(|c| (c.noticed, c.deleted))),
            at_least("Rebuilt, average of the five", 41.0, mean(|c| (c.rebuilt, c.deleted))),
            thousandth(
                "Lines called missing in the five, untouched",
                2.5,
                sum(&five, |c| c.missing).unwrap_or(0),
                sum(&five, |c| c.lines),
            ),
            thousandth(
                "Lines called missing in our complete recordings",
                1.0,
                sum(&recordings, |c| c.missing).unwrap_or(0),
                sum(&recordings, |c| c.lines),
            ),
            thousandth(
                "Promises broken, all but the small logs",
                1.0,
                total(&large, |c| c.broken),
                Some(total(&large, |c| c.promised)),
            ),
            thousandth(
                "Promises broken, small logs",
                1.0,
                total(&small, |c| c.broken),
                Some(total(&small, |c| c.promised)),
            ),
        ];
        let page = self.named(|name| name.starts_with("corrow"));
        for (what, rows) in
            [("Promises broken, the page's records", &page), ("Promises broken, tables", &tables)]
        {
            let broken = total(rows, |c| c.broken);
            let holds = (total(rows, |c| c.promised) > 0).then_some(broken == 0);
            all.push(must(what, "none", broken.to_string(), holds));
        }
        let not_rebuilt = total(&tables, |c| c.claimed - c.claimed_right);
        let holds = (total(&tables, |c| c.claimed) > 0).then_some(not_rebuilt == 0);
        let what = "Rows of tables not rebuilt as promised";
        all.push(must(what, "none", not_rebuilt.to_string(), holds));

        let close = Self::worst(&logs, |c| (c.close, c.noticed), false);
        let limit =
            at_least("Close, of lines noticed, worst log", 90.0, close.as_ref().map(|x| x.0));
        all.push(worst(limit, &close));
        let alone = Self::overall(&logs, |c| (c.alone, c.noticed));
        all.push(at_least("The right line and nothing else, of lines noticed", 95.0, alone));
        let only = Self::worst(&logs, |c| (c.only_wrong, c.deleted), true);
        // If nor says nothing at all, there is nothing wrong to judge.
        let only = only.filter(|_| total(&logs, |c| c.noticed + c.extra) > 0);
        let limit =
            at_most("Answered only by a wrong report, worst log", 8.0, only.as_ref().map(|x| x.0));
        all.push(worst(limit, &only));
        let wrong = Self::worst(&logs, |c| (c.wrong, c.noticed), true);
        let limit =
            at_most("Wrong value, of lines noticed, worst log", 3.0, wrong.as_ref().map(|x| x.0));
        all.push(worst(limit, &wrong));
        let right = Self::overall(&logs, |c| (c.claimed_right, c.claimed));
        all.push(at_least("Claims to rebuild that are right", 98.0, right));
        let placebo = Self::worst(&logs, |c| (c.placebo, c.placebo_tried), true);
        let placebo = placebo.filter(|_| total(&logs, |c| c.noticed + c.extra) > 0);
        let limit = at_most("Placebo, worst log", 1.0, placebo.as_ref().map(|x| x.0));
        all.push(worst(limit, &placebo));

        let shuffled = self.named(|name| name.starts_with("shuffled"));
        let noticed = total(&shuffled, |c| c.noticed);
        let most = shuffled.iter().map(|(_, c)| c.missing + c.unusual).max();
        all.push(must(
            "Shuffled files: noticed, and reports in the worst",
            "0, at most 1",
            format!("{noticed}, {}", most.map_or("-".into(), |n| n.to_string())),
            most.map(|n| noticed == 0 && n <= 1),
        ));

        let numbered = self.named(|name| name == "numbered");
        all.push(must(
            "Numbered log: lines that could go unnoticed",
            "at most 2",
            total(&numbered, |c| c.deleted - c.noticed).to_string(),
            (!numbered.is_empty())
                .then(|| numbered.iter().all(|(_, c)| c.noticed + 2 >= c.deleted)),
        ));
        all.push(must(
            "Numbered log: pieces of 10 to 300 lines noticed",
            "all",
            show(Self::overall(&numbered, |c| (c.pieces_gaps, c.pieces))),
            (total(&numbered, |c| c.pieces) > 0)
                .then(|| numbered.iter().all(|(_, c)| c.pieces_gaps == c.pieces)),
        ));
        let reports = |c: &Counts| (c.missing, c.unusual);
        let copies = self.named(|name| name.starts_with("numbered"));
        let plain = self.board.get("sessions").map(reports);
        let more = |c: &Counts| {
            let plain = plain.unwrap_or_default();
            c.missing.saturating_sub(plain.0) + c.unusual.saturating_sub(plain.1)
        };
        let most = copies.iter().map(|(_, c)| more(c)).max().filter(|_| plain.is_some());
        all.push(must(
            "Numbered logs: reports the plain copy does not give",
            "0",
            most.map_or("-".into(), |n| n.to_string()),
            most.map(|n| n == 0),
        ));

        let noise = self.board.get("noise");
        all.push(must(
            "Noise: noticed, and lines called missing",
            "at most 1%, 0",
            noise.map_or("-".into(), |c| {
                format!("{}, {}", show(percent((c.noticed, c.deleted))), c.missing)
            }),
            noise.map(|c| 100 * c.noticed <= c.deleted && c.missing == 0),
        ));

        let differences = self.named(|name| name.starts_with("renamed-"));
        let differences = differences.iter().filter_map(|(name, renamed)| {
            let real = self.board.get(name.strip_prefix("renamed-")?)?;
            let share = |c: &Counts| percent((c.noticed, c.deleted));
            (real.noticed + renamed.noticed > 0).then_some(())?;
            Some(((share(real)? - share(renamed)?).abs(), name.to_string()))
        });
        let most = differences.reduce(|a, b| if b.0 > a.0 { b } else { a });
        all.push(must(
            "Made-up words: points of difference, worst file",
            "at most 2",
            most.as_ref().map_or("-".into(), |(x, name)| format!("{x:.1} {name}")),
            most.map(|(x, _)| x <= 2.0),
        ));

        // Noise has its own limit above.
        for (name, counts) in self.named(|name| self.expected.contains_key(name) && name != "noise")
        {
            let (missing, unusual) = self.expected[name];
            all.push(must(
                &format!("{name}: missing, unusual"),
                &format!("{missing}, {unusual}"),
                format!("{}, {}", counts.missing, counts.unusual),
                Some(reports(counts) == (missing, unusual)),
            ));
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board() -> Board {
        let entry = |noticed| {
            let counts = Counts { lines: 200, deleted: 200, noticed, cheat: 200, ..<_>::default() };
            Entry { counts, commit: "abc1234".into() }
        };
        let names = FIVE.iter().enumerate();
        Board { rows: names.map(|(i, name)| (name.to_string(), entry(100 + i as u64))).collect() }
    }

    #[test]
    fn what_is_written_can_be_read_back() {
        let board = board();
        let text = board.file(&BTreeMap::new());
        let again = Board::read(&text).unwrap();
        assert_eq!(board.rows, again.rows);
        assert_eq!(text, again.file(&BTreeMap::new()));
    }

    #[test]
    fn a_row_cannot_be_there_twice() {
        let mut board = board();
        board.rows.push(board.rows[0].clone());
        let error = Board::read(&board.file(&BTreeMap::new())).err().unwrap();
        assert!(error.contains("OpenSSH is there twice"), "{error}");
    }

    #[test]
    fn a_changed_count_shows_in_the_average() {
        let board = board();
        assert!(board.tables().contains("average of five"));
        let row = board.tables().lines().find(|l| l.starts_with("average")).unwrap().to_string();
        assert!(row.contains("51.0"), "{row}");
    }

    #[test]
    fn nothing_is_rounded_to_none_or_all() {
        assert_eq!(show(percent((1, 10_000))), "0.1");
        assert_eq!(show(percent((9_999, 10_000))), "99.9");
        assert_eq!(show(percent((0, 10_000))), "0.0");
        assert_eq!(show(percent((7, 7))), "100.0");
        assert_eq!(show(percent((0, 0))), "-");
    }

    #[test]
    fn every_limit_that_does_not_hold_is_named() {
        let expected = BTreeMap::from([("Spark".to_string(), (0, 0))]);
        let named = |board: &Board, what: &str| {
            let lines = board.not_held(&expected);
            let found: Vec<String> = lines.into_iter().filter(|x| x.starts_with(what)).collect();
            found.join("\n")
        };
        let mut board = board();
        let noticed = "Noticed, average of the five";
        assert_eq!(
            named(&board, noticed),
            format!("{noticed}: allowed at least 54%, measured 51.0")
        );
        assert_eq!(named(&board, "Spark"), "");
        assert!(named(&board, "Claims to rebuild").ends_with("nothing to judge"));
        for (_, entry) in &mut board.rows {
            entry.counts.noticed = 108;
            entry.counts.missing = 1;
        }
        assert_eq!(named(&board, noticed), "", "exactly the limit is enough");
        assert_eq!(named(&board, "Spark"), "Spark: missing, unusual: allowed 0, 0, measured 1, 0");

        // The table and the list never disagree.
        let table = board.limits(&expected);
        let holding = table.lines().filter(|line| line.ends_with("  holds")).count();
        let all = table.lines().count() - 2;
        assert_eq!(holding + board.not_held(&expected).len(), all);
    }

    /// Tables have a block and a limit of their own, and change no figure about logs.
    #[test]
    fn tables_stay_apart() {
        let limits = |board: &Board| board.limits(&BTreeMap::new());
        let (mut with, without) = (board(), board());
        let counts = Counts {
            lines: 50,
            deleted: 50,
            three: 1,
            promised: 50,
            broken: 50,
            only_wrong: 50,
            ..<_>::default()
        };
        for name in ["sales", "small-tables"] {
            let counts = counts.clone();
            with.rows.push((name.into(), Entry { counts, commit: "abc1234".into() }));
        }
        let (before, after) = (without.tables(), with.tables());
        assert!(after.starts_with(&before), "{after}");
        assert!(after[before.len()..].starts_with("Tables: one row deleted"), "{after}");
        let (before, after) = (limits(&without), limits(&with));
        let changed: Vec<(&str, &str)> =
            before.lines().zip(after.lines()).filter(|(old, new)| old != new).collect();
        // The last line counts the limits that hold.
        assert_eq!(changed.len(), 1, "{changed:?}");
        assert!(changed[0].0.contains("nothing to judge") && changed[0].1.ends_with("FAILS"));
        assert!(Board::read(&with.file(&BTreeMap::new())).unwrap().rows == with.rows);
    }

    #[test]
    fn a_limit_without_data_does_not_hold() {
        let text = Board::default().limits(&BTreeMap::new());
        assert!(text.contains("\n0 of "), "{text}");
        assert!(!text.contains("holds") && !text.contains("FAILS"), "{text}");
    }
}
