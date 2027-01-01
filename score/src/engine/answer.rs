//! Reads nor's JSON, as docs/command.md section 9 describes it. Anything that is not as described,
//! or that contradicts itself, is refused: a sloppy answer must not turn into a score.

mod table;

use serde_json::{Map, Value};
pub use table::{Row, Table};

pub struct Answer {
    pub lines: usize,
    /// Only if the engine read the file as a table.
    pub table: Option<Table>,
    /// Lines labelled missing.
    pub missing: u64,
    pub reports: Vec<Report>,
    /// One of `r`, `n` and `v` for each line. Empty if no marks were asked for.
    pub marks: Vec<u8>,
    /// Empty if no marks were asked for.
    pub groups: Vec<Group>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Label {
    Missing,
    Unusual,
    Edge,
}

pub struct Report {
    pub label: Label,
    /// Names the kind of line.
    pub code: String,
    /// How many missing lines it stands for. 0 for a clock that stopped, and for lines that a long
    /// gap in the numbers counts already.
    pub count: u64,
    /// It is about a clock that stopped.
    stopped: bool,
    pub absent: Vec<Absent>,
}

/// One line that nor says is not there.
pub struct Absent {
    pub name: Name,
    /// Other lines that it may be instead.
    pub or: Vec<Name>,
    /// After the first line and before the second. 0 is the start of the file, `lines` + 1 its end.
    pub place: (usize, usize),
    /// For a long gap in running numbers: the first and the last that are absent.
    pub numbers: Option<(u64, u64)>,
    /// Only for a table.
    pub row: Option<Row>,
}

pub struct Name {
    pub text: String,
    pub parts: Vec<Part>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Part {
    Fixed(String),
    /// A word that nor claims to know.
    Value(String),
    Unknown,
}

/// A group whose loss nor tried out.
pub struct Group {
    /// Line numbers, from 1.
    pub lines: Vec<usize>,
    /// Whether nor would notice if all of them went.
    pub noticed: bool,
}

type Object = Map<String, Value>;

impl Answer {
    /// `marks` says whether the answer is that of `--audit --json`.
    pub fn read(json: &str, marks: bool) -> Result<Answer, String> {
        read(json, marks).map_err(|error| format!("the engine's JSON is refused: {error}"))
    }
}

fn read(json: &str, marks: bool) -> Result<Answer, String> {
    let value: Value = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let top = object(&value, "the answer")?;
    if whole(top, "schema")? != 1 {
        return Err("schema is not 1".into());
    }
    text(top, "file")?;
    let format = text(top, "format")?;
    if !["log", "csv"].contains(&format) {
        return Err(format!("unknown format {format:?}"));
    }
    text_or_null(top, "from")?;
    text_or_null(top, "to")?;
    list(top, "ignored")?;
    let lines = place(field(top, "lines")?, "lines")?;
    let table = match (format, top.get("table")) {
        ("csv", _) => Some(Table::read(field(top, "table")?)?),
        (_, None | Some(Value::Null)) => None,
        _ => return Err("a log has no table".into()),
    };
    let reports = each(top, "reports", |x| report(x, lines, table.as_ref()))?;
    if table.is_some() { check_rows(&reports) } else { check_counts(&reports) }?;
    let missing = whole(top, "missing")?;
    let of_reports = reports.iter().filter(|r| r.label == Label::Missing).map(|r| r.count);
    let sum = of_reports.fold(0u64, u64::saturating_add);
    if missing != sum {
        return Err(format!("missing is {missing}, but its reports add up to {sum}"));
    }

    let audit = object(field(top, "audit")?, "audit")?;
    list(audit, "vanish_kinds")?;
    let groups = each(audit, "groups", |x| group(x, lines, marks))?;
    let promised = object(field(audit, "one_line")?, "one_line")?;
    let promised =
        [whole(promised, "rebuild")?, whole(promised, "notice")?, whole(promised, "vanish")?];
    let marks = if marks { text(top, "marks")?.as_bytes().to_vec() } else { vec![] };
    check_marks(&marks, promised, lines, table.as_ref())?;
    let groups = groups.into_iter().flatten().collect();
    Ok(Answer { lines, table, missing, reports, marks, groups })
}

fn check_sum(promised: [u64; 3]) -> u64 {
    promised.iter().fold(0u64, |sum, &x| sum.saturating_add(x))
}

/// In a table the header, a blank line and the lines of a longer row have a mark as well, which is
/// `v`, but they are not among the rows counted.
fn check_marks(
    marks: &[u8],
    promised: [u64; 3],
    lines: usize,
    table: Option<&Table>,
) -> Result<(), String> {
    let sum = check_sum(promised);
    match table {
        Some(table) => table.check_promises(promised, lines)?,
        None if sum != lines as u64 => {
            return Err(format!("one_line adds up to {sum}, but there are {lines} lines"));
        }
        None => {}
    }
    if marks.is_empty() {
        return Ok(());
    }
    if marks.len() != lines {
        return Err(format!("{} marks for {lines} lines", marks.len()));
    }
    if let Some(odd) = marks.iter().find(|mark| !b"rnv".contains(mark)) {
        return Err(format!("unknown mark {:?}", *odd as char));
    }
    let mut counted = b"rnv".map(|x| marks.iter().filter(|&&m| m == x).count() as u64);
    counted[2] = counted[2].saturating_sub(lines as u64 - sum);
    if counted != promised {
        return Err(format!("one_line says {promised:?}, but the marks add up to {counted:?}"));
    }
    Ok(())
}

/// Each entry is one line. A long gap in the numbers stands for as many as it holds, or for fewer if
/// the counter takes larger steps. A line inside such a gap that another report names as well is
/// counted with the gap only, so the gap must have the same label, and count at least as many lines
/// as are left out for its sake.
fn check_counts(reports: &[Report]) -> Result<(), String> {
    for label in [Label::Missing, Label::Unusual, Label::Edge] {
        let reports = || reports.iter().filter(|r| r.label == label && !r.stopped);
        let is_gap = |entry: &&Absent| entry.stands_for() > 1;
        let gaps: Vec<&Absent> = reports().flat_map(|r| &r.absent).filter(is_gap).collect();
        let inside = |entry: &Absent| {
            let (from, to) = entry.place;
            gaps.iter().any(|gap| from.max(gap.place.0) < to.min(gap.place.1))
        };
        let (mut left_out, mut in_gaps) = (0u64, 0u64);
        for Report { count, absent, .. } in reports() {
            let most = absent.iter().map(Absent::stands_for).fold(0u64, u64::saturating_add);
            let least = absent.iter().filter(|x| x.numbers.is_some() || !inside(x)).count() as u64;
            if !(least..=most).contains(count) {
                return Err(format!(
                    "a report counts {count} lines, but its entries stand for {most}"
                ));
            }
            left_out += (absent.len() as u64).saturating_sub(*count);
            if absent.iter().any(|entry| is_gap(&entry)) {
                in_gaps = in_gaps.saturating_add(*count);
            }
        }
        if left_out > in_gaps {
            return Err(format!("{left_out} lines are not counted, but the gaps hold {in_gaps}"));
        }
    }
    Ok(())
}

/// In a table each entry is one row, or a stretch of steps.
fn check_rows(reports: &[Report]) -> Result<(), String> {
    for Report { count, absent, .. } in reports {
        let rows = absent.iter().filter_map(|entry| entry.row.as_ref());
        let sum = rows.map(Row::stands_for).fold(0u64, u64::saturating_add);
        if *count != sum {
            return Err(format!("a report counts {count} rows, but its entries stand for {sum}"));
        }
    }
    Ok(())
}

impl Absent {
    /// How many lines it stands for, at most.
    pub fn stands_for(&self) -> u64 {
        self.numbers.map_or(1, |(first, last)| (last - first).saturating_add(1))
    }
}

fn report(value: &Value, lines: usize, table: Option<&Table>) -> Result<Report, String> {
    let of = object(value, "a report")?;
    let label = match text(of, "label")? {
        "missing" => Label::Missing,
        "unusual" => Label::Unusual,
        "edge" => Label::Edge,
        other => return Err(format!("unknown label {other:?}")),
    };
    let code = text(of, "code")?.to_string();
    text(of, "why")?;
    whole(of, "held")?;
    whole(of, "of")?;
    each(of, "because", |x| line_number(x, lines))?;
    let count = whole(of, "count")?;
    let stopped = of.contains_key("silent_ms");
    if stopped {
        whole(of, "silent_ms")?;
    }
    if stopped && (count, label) != (0, Label::Unusual) {
        return Err("a clock that stopped, with silent_ms, is unusual and has a count of 0".into());
    }
    if table.is_some() && (stopped || label == Label::Edge) {
        return Err("a report about a table is missing or unusual, and about no clock".into());
    }
    let by = table.map(|table| table.by(of)).transpose()?.unwrap_or_default();
    let absent = each(of, "absent", |x| {
        let mut entry = entry(x, lines)?;
        if let Some(table) = table {
            entry.row = Some(table.row(object(x, "an absent row")?, &entry.name, label, &by)?);
        }
        Ok(entry)
    })?;
    if absent.is_empty() {
        return Err("a report without an absent line".into());
    }
    Ok(Report { label, code, count, stopped, absent })
}

fn entry(value: &Value, lines: usize) -> Result<Absent, String> {
    let of = object(value, "an absent line")?;
    let [from, to] = pair(field(of, "place")?, "place")?;
    let (from, to) = (place(from, "place")?, place(to, "place")?);
    if from >= to || to > lines + 1 {
        return Err(format!("place [{from}, {to}] is not possible in {lines} lines"));
    }
    if place(field(of, "likely")?, "likely")? > lines {
        return Err("likely is not a line of the file".into());
    }
    let time = field(of, "time")?;
    if !time.is_null() && !pair(time, "time")?.iter().all(|x| x.is_string()) {
        return Err("time must be two texts or null".into());
    }
    let numbers = of.get("numbers").map(|value| {
        let [first, last] = pair(value, "numbers")?.map(Value::as_u64);
        let range = first.zip(last).filter(|(first, last)| first <= last);
        range.ok_or_else(|| "numbers must be the first and the last whole number".to_string())
    });
    let or = if of.contains_key("or") { each(of, "or", name)? } else { vec![] };
    // Whoever may offer every line of the file as a possibility is always right.
    if of.contains_key("or") && !(1..=2).contains(&or.len()) {
        return Err(format!("or offers {} more names, not one or two", or.len()));
    }
    let numbers = numbers.transpose()?;
    Ok(Absent { name: name(value)?, or, place: (from, to), numbers, row: None })
}

fn name(value: &Value) -> Result<Name, String> {
    let of = object(value, "a name")?;
    let whole = text(of, "text")?;
    let parts = each(of, "parts", part)?;
    let pieces = parts.iter().map(|part| match part {
        Part::Fixed(text) | Part::Value(text) => text.as_str(),
        Part::Unknown => "{?}",
    });
    let joined: String = pieces.collect();
    if joined != whole {
        return Err(format!("the text {whole:?} is not its parts joined, {joined:?}"));
    }
    Ok(Name { text: whole.into(), parts })
}

fn part(value: &Value) -> Result<Part, String> {
    let of = object(value, "a part")?;
    let mut fields = of.iter();
    match (fields.next(), fields.next()) {
        (Some((key, Value::String(text))), None) if key == "fixed" => Ok(Part::Fixed(text.clone())),
        (Some((key, Value::String(text))), None) if key == "value" => Ok(Part::Value(text.clone())),
        (Some((key, Value::Bool(true))), None) if key == "unknown" => Ok(Part::Unknown),
        _ => Err(format!("a part must be fixed, value or unknown, not {value}")),
    }
}

/// With `--audit --json` a group also has `each`, one entry for each group that was tried:
/// `{"lines": [12, 15, 19], "noticed": true}`. The line numbers rise and count from 1. `noticed`
/// says whether nor would notice if all of these lines went.
fn group(value: &Value, lines: usize, marks: bool) -> Result<Vec<Group>, String> {
    let of = object(value, "a kind of group")?;
    let by = text(of, "by")?;
    let (tried, noticed) = (whole(of, "tried")?, whole(of, "noticed")?);
    if noticed > tried {
        return Err(format!("{noticed} groups noticed of {tried} tried"));
    }
    if !marks {
        return Ok(vec![]);
    }
    let groups = each(of, "each", |x| {
        let of = object(x, "a group")?;
        let numbers = each(of, "lines", |x| line_number(x, lines))?;
        if numbers.is_empty() || !numbers.is_sorted_by(|a, b| a < b) {
            return Err("the lines of a group must rise, and there must be one".into());
        }
        let noticed = field(of, "noticed")?.as_bool().ok_or("noticed must be true or false")?;
        Ok(Group { lines: numbers, noticed })
    })?;
    let counted = groups.iter().filter(|group| group.noticed).count() as u64;
    if (groups.len() as u64, counted) != (tried, noticed) {
        return Err(format!("the groups by {by:?} do not add up"));
    }
    Ok(groups)
}

fn object<'a>(value: &'a Value, what: &str) -> Result<&'a Object, String> {
    value.as_object().ok_or_else(|| format!("{what} must be an object"))
}

fn field<'a>(of: &'a Object, key: &str) -> Result<&'a Value, String> {
    of.get(key).ok_or_else(|| format!("{key} is not there"))
}

fn text<'a>(of: &'a Object, key: &str) -> Result<&'a str, String> {
    field(of, key)?.as_str().ok_or_else(|| format!("{key} must be a text"))
}

fn text_or_null(of: &Object, key: &str) -> Result<(), String> {
    if field(of, key)?.is_null() { Ok(()) } else { text(of, key).map(|_| ()) }
}

fn whole(of: &Object, key: &str) -> Result<u64, String> {
    field(of, key)?.as_u64().ok_or_else(|| format!("{key} must be a whole number"))
}

fn list<'a>(of: &'a Object, key: &str) -> Result<&'a Vec<Value>, String> {
    field(of, key)?.as_array().ok_or_else(|| format!("{key} must be a list"))
}

fn each<T>(
    of: &Object,
    key: &str,
    read: impl Fn(&Value) -> Result<T, String>,
) -> Result<Vec<T>, String> {
    list(of, key)?.iter().map(read).collect()
}

fn pair<'a>(value: &'a Value, what: &str) -> Result<[&'a Value; 2], String> {
    match value.as_array().map(Vec::as_slice) {
        Some([first, second]) => Ok([first, second]),
        _ => Err(format!("{what} must be a list of two")),
    }
}

/// A line number, or one of the two ends of the file.
fn place(value: &Value, what: &str) -> Result<usize, String> {
    let number = value.as_u64().and_then(|x| u32::try_from(x).ok());
    number.map(|x| x as usize).ok_or_else(|| format!("{what} must be a line number"))
}

fn line_number(value: &Value, lines: usize) -> Result<usize, String> {
    let number = place(value, "a line")?;
    let there = (1..=lines).contains(&number);
    there.then_some(number).ok_or_else(|| format!("there is no line {number}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn good_name() -> Value {
        json!({"text": "c", "parts": [{"fixed": "c"}]})
    }

    fn good() -> Value {
        json!({
            "schema": 1, "file": "log", "format": "log", "lines": 4, "from": "10:00", "to": null,
            "audit": {
                "one_line": {"rebuild": 1, "notice": 1, "vanish": 2},
                "vanish_kinds": [],
                "groups": [{"by": "job {?}", "tried": 2, "noticed": 1, "each": [
                    {"lines": [1, 3], "noticed": true}, {"lines": [2], "noticed": false}]}],
            },
            "missing": 2,
            "marks": "rnvv",
            "reports": [
                {"label": "missing", "code": "q7d2", "count": 2, "why": "", "because": [4],
                 "held": 40, "of": 42, "absent": [
                    {"text": "job 7 took {?}", "place": [0, 5], "time": null, "likely": 0, "parts":
                        [{"fixed": "job "}, {"value": "7"}, {"fixed": " took "}, {"unknown": true}]},
                    {"text": "a", "parts": [{"fixed": "a"}], "place": [2, 3], "time": ["1", "2"],
                     "likely": 2, "or": [{"text": "{?}", "parts": [{"unknown": true}]}]}]},
                {"label": "unusual", "code": "m3xf", "count": 0, "silent_ms": 9, "why": "",
                 "because": [], "held": 40, "of": 42, "absent": [
                    {"text": "b", "parts": [{"value": "b"}], "place": [4, 5], "time": null,
                     "likely": 4}]},
            ],
            "ignored": [],
        })
    }

    #[test]
    fn reads_what_the_documentation_describes() {
        let answer = Answer::read(&good().to_string(), true).unwrap();
        assert_eq!((answer.lines, answer.missing, answer.marks.as_slice()), (4, 2, &b"rnvv"[..]));
        assert_eq!(answer.reports[0].absent[0].name.parts[1], Part::Value("7".into()));
        assert_eq!(answer.reports[0].absent[1].or[0].text, "{?}");
        assert_eq!(answer.groups[0].lines, [1, 3]);
        let mut plain = good();
        plain.as_object_mut().unwrap().remove("marks");
        assert!(Answer::read(&plain.to_string(), true).is_err());
        assert!(Answer::read(&plain.to_string(), false).is_ok());
    }

    /// Three rows under a header, and a store that lacks one. Then a total and a quiet time.
    fn good_table() -> Value {
        json!({
            "schema": 1, "file": "t.csv", "format": "csv", "lines": 4, "from": null, "to": null,
            "audit": {
                "one_line": {"rebuild": 0, "notice": 1, "vanish": 2}, "vanish_kinds": [],
                "groups": [{"by": "date", "tried": 1, "noticed": 0, "each": [
                    {"lines": [2, 3], "noticed": false}]}],
            },
            "missing": 2, "marks": "vnvv", "ignored": [],
            "reports": [
                {"label": "missing", "code": "c9rk", "count": 1, "by": [2, 1], "why": "",
                 "because": [2], "held": 3, "of": 4, "absent": [
                    {"text": "2026-10-01,\"a, \"\"b\"\"\",{?}", "place": [2, 3], "time": null,
                     "likely": 2, "cells": ["2026-10-01", "a, \"b\"", null], "parts": [
                        {"value": "2026-10-01"}, {"fixed": ",\""}, {"value": "a, \"\"b\"\""},
                        {"fixed": "\","}, {"unknown": true}]}]},
                {"label": "missing", "code": "c9rm", "count": 1, "by": [], "why": "",
                 "because": [], "held": 3, "of": 4, "absent": [
                    {"text": "{?},{?},7", "place": [0, 3], "time": null, "likely": 2,
                     "cells": [null, null, "7"], "parts": [{"unknown": true}, {"fixed": ","},
                        {"unknown": true}, {"fixed": ","}, {"value": "7"}]}]},
                {"label": "unusual", "code": "c9rn", "count": 3, "by": [2, 1], "why": "",
                 "because": [], "held": 3, "of": 4, "absent": [
                    {"text": "2026-11-01,{?},{?}", "place": [3, 4], "time": null, "likely": 3,
                     "steps": 3, "until": "2026-11-03", "cells": ["2026-11-01", null, null],
                     "parts": [{"value": "2026-11-01"}, {"fixed": ","}, {"unknown": true},
                        {"fixed": ","}, {"unknown": true}]}]},
            ],
            "table": {"columns": ["date", "store", "n"], "header": true, "separator": ",",
                "rows": 3, "not_read": [], "vanish": [{"why": "the ends", "rows": 2}],
                "grid": {"key": ["store"], "step": "date", "every": "day", "one_row": true,
                    "keys": 2, "steps": 2, "not_judged": [], "stopped": []}},
        })
    }

    #[test]
    fn reads_a_table() {
        let answer = Answer::read(&good_table().to_string(), true).unwrap();
        let table = answer.table.as_ref().unwrap();
        assert_eq!((table.separator, table.rows, table.columns.len()), (b',', 3, 3));
        assert_eq!(table.grid.as_ref().unwrap().key, ["store"]);
        let row = |report: usize| answer.reports[report].absent[0].row.as_ref().unwrap();
        assert_eq!((&row(0).by[..], row(0).cells[1].as_deref()), (&[1, 0][..], Some("a, \"b\"")));
        assert!(row(1).by.is_empty() && row(1).cells[0].is_none());
        assert_eq!(row(2).stretch, Some((3, "2026-11-03".to_string())));
        let mut no_grid = good_table();
        no_grid["table"]["grid"] = Value::Null;
        assert!(Answer::read(&no_grid.to_string(), true).is_ok());
        // A row that was not read may be among those that could vanish, or not.
        let mut odd = good_table();
        odd["table"]["rows"] = json!(2);
        assert!(Answer::read(&odd.to_string(), true).is_err());
        odd["table"]["not_read"] = json!([{"why": "wrong number of cells", "lines": [4]}]);
        assert!(Answer::read(&odd.to_string(), true).is_ok());
    }

    /// What this program ignores in a log stays ignored, but a log is no table.
    #[test]
    fn a_log_has_no_table() {
        let mut log = good();
        log["reports"][0]["by"] = json!([9]);
        assert!(Answer::read(&log.to_string(), true).unwrap().table.is_none());
        log["table"] = good_table()["table"].clone();
        assert!(Answer::read(&log.to_string(), true).is_err());
    }

    #[test]
    fn refuses_a_table_that_contradicts_itself() {
        for (path, value) in [
            ("/format", json!("log")),
            ("/table", Value::Null),
            ("/table/separator", json!("|")),
            ("/table/separator", json!(";")),
            ("/table/columns", json!(["date", "store"])),
            ("/table/rows", json!(2)),
            ("/table/rows", json!(4)),
            ("/table/header", json!("yes")),
            ("/table/vanish/0/rows", json!(3)),
            ("/table/grid/key", json!(["shop"])),
            ("/table/grid/step", json!("day")),
            ("/marks", json!("nnvv")),
            ("/marks", json!("nnnn")),
            ("/audit/one_line/vanish", json!(3)),
            ("/missing", json!(1)),
            ("/reports/0/label", json!("edge")),
            ("/reports/0/count", json!(2)),
            ("/reports/0/by", json!([0, 1])),
            ("/reports/0/by", json!([2, 4])),
            ("/reports/0/by", json!([2, 2])),
            ("/reports/0/absent/0/cells", json!(["2026-10-01", "a, \"b\""])),
            ("/reports/0/absent/0/cells", json!(["2026-10-01", "a, b", null])),
            ("/reports/0/absent/0/cells", json!(["2026-10-01", "a, \"b\"", "{?}"])),
            ("/reports/0/absent/0/cells", json!(["2026-10-01", null, null])),
            ("/reports/0/absent/0/cells/2", json!(7)),
            ("/reports/0/absent/0/parts/0", json!({"fixed": "2026-10-01"})),
            ("/reports/2/label", json!("missing")),
            ("/reports/2/count", json!(1)),
            ("/reports/2/by", json!([])),
            ("/reports/2/by", json!([1, 2])),
            ("/reports/2/absent/0/steps", json!(0)),
        ] {
            let mut broken = good_table();
            *broken.pointer_mut(path).unwrap() = value.clone();
            if path == "/reports/2/label" {
                broken["missing"] = json!(5);
            }
            assert!(Answer::read(&broken.to_string(), true).is_err(), "{path} as {value}");
        }
        for (field, value) in [
            ("or", json!([good_name()])),
            ("numbers", json!([7, 7])),
            ("steps", json!(1)),
            ("until", json!("2026-10-02")),
        ] {
            let mut broken = good_table();
            broken["reports"][0]["absent"][0][field] = value;
            assert!(Answer::read(&broken.to_string(), true).is_err(), "{field}");
        }
    }

    #[test]
    fn a_long_gap_stands_for_its_numbers() {
        let mut long = good();
        long["reports"][0]["absent"][0]["numbers"] = json!([100, 399]);
        long["reports"][0]["count"] = json!(301);
        long["missing"] = json!(301);
        assert!(Answer::read(&long.to_string(), true).is_ok());
        // The other line of the report lies inside the gap, so it may be counted with it.
        long["reports"][0]["count"] = json!(300);
        long["missing"] = json!(300);
        assert!(Answer::read(&long.to_string(), true).is_ok());
        long["reports"][0]["count"] = json!(302);
        long["missing"] = json!(302);
        assert!(Answer::read(&long.to_string(), true).is_err());

        // A report about nothing but a line inside the gap counts none.
        let mut inside = good();
        let mut gap = inside["reports"][0].clone();
        gap["absent"].as_array_mut().unwrap().truncate(1);
        gap["absent"][0]["numbers"] = json!([100, 399]);
        gap["count"] = json!(300);
        inside["reports"][0]["absent"].as_array_mut().unwrap().remove(0);
        inside["reports"][0]["count"] = json!(0);
        inside["reports"].as_array_mut().unwrap().push(gap);
        inside["missing"] = json!(300);
        assert!(Answer::read(&inside.to_string(), true).is_ok());
        // Not if the gap has another label, because then nobody counts the line as missing.
        let mut unusual = inside.clone();
        unusual["reports"][2]["label"] = json!("unusual");
        unusual["missing"] = json!(0);
        assert!(Answer::read(&unusual.to_string(), true).is_err());
        // Nor if the gap counts fewer lines than hide in it.
        let mut hiding = inside.clone();
        let line = hiding["reports"][0]["absent"][0].clone();
        hiding["reports"][0]["absent"] = json!([line, line, line]);
        hiding["reports"][2]["count"] = json!(2);
        hiding["missing"] = json!(2);
        assert!(Answer::read(&hiding.to_string(), true).is_err());
        // Nor if it lies elsewhere.
        inside["reports"][2]["absent"][0]["place"] = json!([3, 5]);
        assert!(Answer::read(&inside.to_string(), true).is_err());
        // One number is no long gap that could hide other lines.
        inside["reports"][2]["absent"][0]["place"] = json!([0, 5]);
        inside["reports"][2]["absent"][0]["numbers"] = json!([7, 7]);
        inside["reports"][2]["count"] = json!(1);
        inside["missing"] = json!(1);
        assert!(Answer::read(&inside.to_string(), true).is_err());
    }

    #[test]
    fn refuses_every_field_that_is_absent() {
        refuses_what_lacks_a_field(good);
        refuses_what_lacks_a_field(good_table);
    }

    fn refuses_what_lacks_a_field(good: fn() -> Value) {
        fn paths(value: &Value, at: &str, out: &mut Vec<String>) {
            if let Value::Object(fields) = value {
                for (key, inner) in fields {
                    out.push(format!("{at}/{key}"));
                    paths(inner, &format!("{at}/{key}"), out);
                }
            }
            for (index, inner) in value.as_array().into_iter().flatten().enumerate() {
                paths(inner, &format!("{at}/{index}"), out);
            }
        }
        let mut all = vec![];
        paths(&good(), "", &mut all);
        assert!(all.len() > 50);
        for path in all.iter().filter(|path| !path.ends_with("/or")) {
            let (parent, key) = path.rsplit_once('/').unwrap();
            let mut broken = good();
            broken.pointer_mut(parent).unwrap().as_object_mut().unwrap().remove(key);
            assert!(Answer::read(&broken.to_string(), true).is_err(), "{path} was not missed");
        }
    }

    #[test]
    fn refuses_what_contradicts_itself() {
        for (path, value) in [
            ("/schema", json!(2)),
            ("/lines", json!(5)),
            ("/lines", json!(4.5)),
            ("/missing", json!(1)),
            ("/marks", json!("rnv")),
            ("/marks", json!("rrvv")),
            ("/marks", json!("rnvx")),
            ("/audit/one_line/vanish", json!(1)),
            ("/audit/groups/0/noticed", json!(2)),
            ("/audit/groups/0/tried", json!(3)),
            ("/audit/groups/0/each/0/lines", json!([3, 1])),
            ("/audit/groups/0/each/0/lines", json!([5])),
            ("/reports/0/label", json!("lost")),
            ("/reports/0/count", json!(1)),
            ("/reports/0/absent", json!([])),
            ("/reports/0/because", json!([0])),
            ("/reports/0/absent/0/text", json!("job 8 took {?}")),
            ("/reports/0/absent/0/place", json!([0, 6])),
            ("/reports/0/absent/0/place", json!([3, 3])),
            ("/reports/0/absent/0/place", json!([-1, 3])),
            ("/reports/0/absent/0/parts/0", json!({"fixed": "job ", "value": "job "})),
            ("/reports/0/absent/0/parts/3", json!({"unknown": false})),
            ("/reports/0/count", json!(0)),
            ("/reports/0/absent/1/or", json!([])),
            ("/reports/0/absent/1/or", json!([good_name(), good_name(), good_name()])),
            ("/reports/1/count", json!(1)),
            ("/reports/1/label", json!("missing")),
        ] {
            let mut broken = good();
            *broken.pointer_mut(path).unwrap() = value.clone();
            assert!(Answer::read(&broken.to_string(), true).is_err(), "{path} as {value}");
        }
        assert!(Answer::read("", true).is_err());
        assert!(Answer::read("{} {}", true).is_err());
    }
}
