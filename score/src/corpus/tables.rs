//! Tables: one that is committed, and some made from fixed seeds. They follow the logs on the
//! scoreboard and have a block of their own there.

use super::line::{DAY, NEW_YEAR_2026, stamp};
use super::{Origin, Random, Row, Sample, Time};
use crate::rows::written;
use std::collections::BTreeSet;
use std::fs;

/// Tables in score/files, each as `NAME.csv`: its name, and how many rows are missing and how many
/// reports unusual, if somebody knows. To add one, put the file there, its source in SOURCES.md, and
/// a line here. The calendar says how many are missing, for the keys that are at least
/// 90% full: `cargo score --calendar`.
const FILES: &[(&str, Option<(u64, u64)>)] = &[
    ("weather", Some((63, 0))),
    ("rivers", Some((0, 0))),
    ("bikes", Some((40, 0))),
    ("gauges", Some((96, 0))),
];

/// The other rows of the scoreboard that are tables.
const MADE: [&str; 4] = ["sales", "shops", "shop-totals", "small-tables"];

/// Tables of each layout, and tables with totals.
const COPIES: usize = 4;
/// The rows that are missing from all the shops together. A test counts them.
const SHOP_HOLES: u64 = 377;

pub fn is_table(name: &str) -> bool {
    MADE.contains(&name)
        || name.starts_with("small-tables:")
        || FILES.iter().any(|(is, _)| *is == name)
}

pub fn rows() -> Vec<Row> {
    let sales = || load("sales", "../examples/sales.csv");
    let mut rows = vec![Row::one("sales", Origin::Committed, sales).expect(4, 0)];
    for &(name, expected) in FILES {
        let row =
            Row::one(name, Origin::Committed, move || load(name, &format!("files/{name}.csv")));
        rows.push(Row { expected, ..row });
    }
    let made = |name: &str, samples: fn() -> Vec<Sample>| Row {
        name: name.into(),
        origin: Origin::Generated,
        complete: false,
        expected: None,
        samples: Box::new(move || Ok(samples())),
    };
    let all_shops = || all_shops().into_iter().map(|(sample, _)| sample).collect();
    rows.push(made("shops", all_shops).expect(SHOP_HOLES, 0));
    rows.push(
        made("shop-totals", || (0..COPIES).map(with_totals).collect()).complete().expect(0, 0),
    );
    rows.push(small(0, 119));
    rows
}

/// One small table for each seed, from the first to the last, both included.
pub fn small(first: u32, last: u32) -> Row {
    let name = match (first, last) {
        (0, 119) => "small-tables".to_string(),
        _ => format!("small-tables:{first}-{last}"),
    };
    let samples = Box::new(move || Ok((first..=last).map(small_table).collect()));
    Row { name, origin: Origin::Generated, complete: false, expected: None, samples }
}

/// `path` starts in the folder of this crate.
fn load(name: &str, path: &str) -> Result<Sample, String> {
    let bytes = fs::read(format!("{}/{path}", env!("CARGO_MANIFEST_DIR")));
    Ok(table(name.into(), bytes.map_err(|error| format!("{path}: {error}"))?))
}

/// The time in a table is a cell like any other, so the scorer does not cut it out.
fn table(name: String, bytes: Vec<u8>) -> Sample {
    Sample { name, bytes, time: Time(None), labels: None, protectable: None }
}

/// Writes one row, with quotes where they are needed.
fn row<S: AsRef<str>>(cells: &[S], separator: char) -> String {
    let cell = |cell: &S| match written(cell.as_ref(), separator) {
        (text, true) => format!("\"{text}\""),
        (text, false) => text,
    };
    cells.iter().map(cell).collect::<Vec<_>>().join(&separator.to_string())
}

fn day(time: i64) -> String {
    stamp(time)[..10].to_string()
}

fn money(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

// --- shops ----------------------------------------------------------------------------

/// The layouts that the prototype was tried on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Plain,
    OpensLater,
    ClosedOnSundays,
    BadDay,
    NobodyForADay,
}

const LAYOUTS: [(&str, Layout); 5] = [
    ("plain", Layout::Plain),
    ("opens-later", Layout::OpensLater),
    ("closed-sundays", Layout::ClosedOnSundays),
    ("bad-day", Layout::BadDay),
    ("nobody", Layout::NobodyForADay),
];

/// Each with the number of rows that are missing from it.
fn all_shops() -> Vec<(Sample, u64)> {
    let each = |(name, layout): (&'static str, Layout)| {
        (0..COPIES).map(move |copy| shops(&format!("shops/{name}-{copy}"), layout))
    };
    LAYOUTS.into_iter().flat_map(each).collect()
}

/// A row per shop per day: 12 shops, 120 days, and about 1% of the rows taken out.
fn shops(name: &str, layout: Layout) -> (Sample, u64) {
    const DAYS: i64 = 120;
    let mut r = Random::named(name);
    let (mut rows, mut holes) = (vec![], vec![]);
    for shop in 1..=12 {
        let first = if layout == Layout::OpensLater && shop == 5 { 40 } else { 0 };
        for d in first..DAYS {
            // The first of January 2026 was a Thursday.
            if layout == Layout::ClosedOnSundays && d % 7 == 3 {
                continue;
            }
            let (units, cents) = (r.range(5..401), r.range(0..90_000));
            let is_lost = match layout {
                Layout::BadDay if d == 60 => shop <= 8,
                Layout::NobodyForADay if d == 60 => true,
                _ => first < d && d < DAYS - 1 && r.chance(10),
            };
            if is_lost {
                holes.push((shop, d));
            } else {
                rows.push((d, shop, units, cents));
            }
        }
    }
    // A shop whose first rows are gone just opens later, and nobody can tell.
    let is_missed = |&&(shop, d): &&(i64, i64)| {
        let days = || rows.iter().filter(|row| row.1 == shop).map(|row| row.0);
        days().min().is_some_and(|first| first < d) && days().max().is_some_and(|last| d < last)
    };
    let missed = holes.iter().filter(is_missed).count() as u64;
    rows.sort_unstable();
    let mut text = String::from("date,shop,units,revenue\n");
    for (d, shop, units, cents) in rows {
        let date = day(NEW_YEAR_2026 + d * DAY);
        text += &format!("{date},shop {shop:02},{units},{}\n", money(cents));
    }
    (table(name.into(), text.into()), missed)
}

/// 30 days and 12 shops, a total after each day and a grand total at the end. Nothing is missing.
fn with_totals(copy: usize) -> Sample {
    let name = format!("shop-totals/{copy}");
    let mut r = Random::named(&name);
    let mut text = String::from("date,shop,units,revenue\n");
    let mut all = (0, 0);
    for d in 0..30 {
        let date = day(NEW_YEAR_2026 + (151 + d) * DAY);
        let mut sum = (0, 0);
        for shop in 1..=12 {
            let (units, cents) = (r.range(5..401), r.range(0..90_001));
            text += &format!("{date},shop {shop:02},{units},{}\n", money(cents));
            sum = (sum.0 + units, sum.1 + cents);
        }
        text += &format!("{date},Total,{},{}\n", sum.0, money(sum.1));
        all = (all.0 + sum.0, all.1 + sum.1);
    }
    text += &format!(",Grand total,{},{}\n", all.0, money(all.1));
    table(name, text.into())
}

// --- small tables ---------------------------------------------------------------------

/// The steps of a table, or its keys: the names of the columns, and the cells of each.
struct Axis {
    names: Vec<&'static str>,
    cells: Vec<Vec<String>>,
}

struct Record {
    step: usize,
    key: usize,
    /// The running number, if the table shows one.
    id: usize,
    units: i64,
    cents: i64,
    note: &'static str,
}

/// How a small table is written.
struct Style {
    separator: char,
    step_first: bool,
    ids: bool,
    notes: bool,
    quote_all: bool,
}

/// A table of 25 to 200 rows, in which limits are near: few keys, few steps, and holes, rows that
/// stand there twice, keys that come and go.
fn small_table(seed: u32) -> Sample {
    let name = format!("small-tables/{seed}");
    let mut r = Random::named(&name);
    loop {
        let text = small_text(&mut r);
        if (25..=200).contains(&(text.trim_end().lines().count() - 1)) {
            return table(name, text.into());
        }
    }
}

fn small_text(r: &mut Random) -> String {
    let keys = some_keys(r);
    let count = (r.range(30..200) as usize / keys.cells.len()).max(5);
    let steps = some_steps(r, count);
    let style = Style {
        separator: r.pick(&[',', ',', ';', '\t']),
        step_first: r.chance(600),
        ids: r.chance(150),
        notes: r.chance(200),
        quote_all: r.chance(100),
    };
    let has_totals = r.chance(250);
    let several = !has_totals && r.chance(100);
    let mut all = vec![];
    for step in 0..count {
        for key in 0..keys.cells.len() {
            for _ in 0..if several { r.range(1..4) } else { 1 } {
                let (units, cents) = (r.range(1..90), r.range(0..40_000));
                let note = r.pick(&["ok", "", "late, rain", "said \"no\"", "a;b"]);
                all.push(Record { step, key, id: all.len() + 1, units, cents, note });
            }
        }
    }
    let lost = some_losses(r, &steps, keys.cells.len());
    // The totals are those of the whole table: what is lost was lost later.
    let totals = has_totals.then(|| totals(&all, count));
    all.retain(|record| !lost.contains(&(record.key, record.step)));
    if totals.is_none() {
        repeat_some(r, &mut all);
        match r.index(7) {
            0 => r.shuffle(&mut all),
            1 | 2 => all.sort_by_key(|record| record.key),
            _ => {}
        }
    }
    let total_has_step = r.chance(700);
    let mut lines = vec![heading(&keys, &steps, &style)];
    for (at, record) in all.iter().enumerate() {
        lines.push(line(&keys.cells[record.key], &steps.cells[record.step], record, &style));
        let ends = all.get(at + 1).is_none_or(|next| next.step != record.step);
        if let Some(totals) = totals.as_ref().filter(|_| ends) {
            let mut named = vec![String::new(); keys.names.len()];
            named[0] = "Total".into();
            let blank = vec![String::new()];
            let step = if total_has_step { &steps.cells[record.step] } else { &blank };
            lines.push(line(&named, step, &totals[record.step], &style));
        }
    }
    dressed(r, lines)
}

/// Three to nine keys, in one column or now and then in two.
fn some_keys(r: &mut Random) -> Axis {
    const CITIES: [&str; 9] =
        ["Arlow", "Brenn", "Corrow", "Denby", "Esk", "Fallow", "Garth", "Holm", "Ives"];
    const PEOPLE: [&str; 9] = [
        "Ash, Ada",
        "Bell, Ben",
        "Cole, Cleo",
        "Dunn, Dov",
        "Ely, Eve",
        "Fox, Flo",
        "Gray, Gus",
        "Hart, Hal",
        "Ince, Ida",
    ];
    let count = r.range(3..10) as usize;
    if r.chance(200) {
        let pairs =
            (0..9).map(|n| vec![CITIES[n / 3].to_string(), ["tea", "rye", "oil"][n % 3].into()]);
        let mut cells: Vec<Vec<String>> = pairs.collect();
        r.shuffle(&mut cells);
        cells.truncate(count.max(5));
        cells.sort();
        return Axis { names: vec!["town", "goods"], cells };
    }
    let (name, cells): (_, Vec<String>) = match r.index(3) {
        0 => ("town", CITIES.map(String::from).to_vec()),
        1 => ("clerk", PEOPLE.map(String::from).to_vec()),
        _ => ("store", (101..110).map(|n| n.to_string()).collect()),
    };
    Axis {
        names: vec![name],
        cells: cells.into_iter().take(count).map(|cell| vec![cell]).collect(),
    }
}

fn some_steps(r: &mut Random, count: usize) -> Axis {
    let kind = r.index(6);
    let every = match kind {
        0 => r.pick(&[1, 1, 2, 5, 10]),
        1 => r.pick(&[1, 1, 2, 4]),
        2 => r.pick(&[1, 1, 3]),
        3 | 4 => r.pick(&[1, 1, 1, 7]),
        _ => r.pick(&[15, 60, 60, 1440]),
    };
    let start = r.range(0..300);
    let long = r.chance(500);
    let cell = |n: i64| match kind {
        0 => (start + n * every).to_string(),
        1 => (1700 + start + n * every).to_string(),
        2 => {
            let month = start + n * every;
            format!("{}-{:02}", 1990 + month / 12, month % 12 + 1)
        }
        3 | 4 => day(NEW_YEAR_2026 + (start + n * every) * DAY),
        _ => {
            let time = stamp(NEW_YEAR_2026 + start * DAY + n * every * 60_000);
            if long { time[..19].replace(' ', "T") } else { time[..16].to_string() }
        }
    };
    let name = ["round", "year", "month", "date", "date", "time"][kind];
    Axis { names: vec![name], cells: (0..count as i64).map(|n| vec![cell(n)]).collect() }
}

/// The keys and steps that have no row.
fn some_losses(r: &mut Random, steps: &Axis, keys: usize) -> BTreeSet<(usize, usize)> {
    let count = steps.cells.len();
    let mut lost = BTreeSet::new();
    let usual = r.pick(&[0, 0, 10, 20, 50]);
    for key in 0..keys {
        // Near 100 in 1,000 a key stops being regular.
        let rate = if r.chance(120) { r.pick(&[80, 100, 120, 400]) } else { usual };
        let first = if r.chance(100) { r.index(count / 2) } else { 0 };
        let last = if r.chance(100) { count - 1 - r.index(count / 2) } else { count - 1 };
        for step in 0..count {
            if step < first || step > last || r.chance(rate) {
                lost.insert((key, step));
            }
        }
    }
    let mut nobody = vec![];
    if r.chance(200) {
        nobody.extend((0..r.range(1..4)).map(|_| r.index(count)));
    }
    if steps.names[0] == "date" && r.chance(300) {
        // Two days in seven, whichever they are.
        nobody.extend((0..count).filter(|step| step % 7 >= 5));
    }
    for step in nobody {
        lost.extend((0..keys).map(|key| (key, step)));
    }
    lost
}

/// Some rows stand there twice, or the same key and step have another row.
fn repeat_some(r: &mut Random, all: &mut Vec<Record>) {
    if all.is_empty() || !r.chance(200) {
        return;
    }
    for _ in 0..r.range(1..4) {
        let at = r.index(all.len());
        let Record { step, key, id, units, cents, note } = all[at];
        let cents = if r.chance(500) { cents } else { cents + 1 };
        all.insert(at + 1, Record { step, key, id, units, cents, note });
    }
}

/// For each step the sum of its rows.
fn totals(all: &[Record], steps: usize) -> Vec<Record> {
    let of = |step: usize| {
        let rows = || all.iter().filter(move |record| record.step == step);
        let (units, cents) = (rows().map(|x| x.units).sum(), rows().map(|x| x.cents).sum());
        Record { step, key: 0, id: 0, units, cents, note: "" }
    };
    (0..steps).map(of).collect()
}

fn heading(keys: &Axis, steps: &Axis, style: &Style) -> String {
    let names = |axis: &Axis| axis.names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
    let rest = ["units", "revenue", "note"].map(String::from);
    ordered(&names(keys), &names(steps), "id".into(), rest, style)
}

fn line(key: &[String], step: &[String], record: &Record, style: &Style) -> String {
    let id = if record.id == 0 { String::new() } else { record.id.to_string() };
    let rest = [record.units.to_string(), money(record.cents), record.note.into()];
    ordered(key, step, id, rest, style)
}

/// The cells of one line in the order of the columns.
fn ordered(
    key: &[String],
    step: &[String],
    id: String,
    rest: [String; 3],
    style: &Style,
) -> String {
    let mut cells: Vec<String> = if style.ids { vec![id] } else { vec![] };
    let (one, other) = if style.step_first { (step, key) } else { (key, step) };
    cells.extend([one, other].concat());
    cells.extend(rest.into_iter().take(if style.notes { 3 } else { 2 }));
    if style.quote_all {
        let quoted = cells.iter().map(|cell| format!("\"{}\"", cell.replace('"', "\"\"")));
        return quoted.collect::<Vec<_>>().join(&style.separator.to_string());
    }
    row(&cells, style.separator)
}

/// The whole file, now and then with something around the rows that is none.
fn dressed(r: &mut Random, mut lines: Vec<String>) -> String {
    if r.chance(50) {
        lines.insert(1, String::new());
    }
    if r.chance(80) {
        lines.insert(0, "# made up".into());
    }
    let end = if r.chance(100) { "\r\n" } else { "\n" };
    let last = if r.chance(100) { "" } else { end };
    lines.join(end) + last
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rows::Rows;

    #[test]
    fn the_shops_miss_as_many_rows_as_they_say() {
        let holes: u64 = all_shops().iter().map(|(_, holes)| holes).sum();
        assert_eq!(holes, SHOP_HOLES);
    }

    /// Each kind of small table must be there, or it tests nothing.
    #[test]
    fn small_tables_are_of_many_kinds() {
        let samples = (small(0, 119).samples)().unwrap();
        let text = |sample: &Sample| String::from_utf8(sample.bytes.clone()).unwrap();
        let texts: Vec<String> = samples.iter().map(text).collect();
        let count = |has: &dyn Fn(&str) -> bool| texts.iter().filter(|text| has(text)).count();
        let heading = |text: &str| {
            let heading = text.lines().find(|line| !line.starts_with('#')).unwrap();
            heading.replace('"', "")
        };
        for word in
            ["round", "year", "month", "date", "time", "town", "goods", "store", "clerk", "id"]
        {
            let has = |text: &str| heading(text).split([',', ';', '\t']).any(|name| name == word);
            assert!(count(&has) >= 8, "{word}: {}", count(&has));
        }
        for (what, least) in
            [("Total", 15), ("\t", 15), (";", 15), ("\"", 30), ("\r\n", 5), ("#", 4)]
        {
            assert!(count(&|text| text.contains(what)) >= least, "{what:?}");
        }
        for (sample, text) in samples.iter().zip(&texts) {
            let heading = heading(text);
            let separator = b",;\t".iter().copied().find(|&s| heading.contains(s as char));
            let rows = Rows::read(&sample.bytes, separator.unwrap(), true);
            assert!((20..=200).contains(&rows.rows.len()), "{}", sample.name);
            let whole = rows.rows.iter().all(|row| row.len() == rows.header.len());
            assert!(whole, "{}", sample.name);
        }
    }
}
