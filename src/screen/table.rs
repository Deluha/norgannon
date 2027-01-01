//! The screen for a table, and the evidence behind one of its reports. docs/command.md section 6.

use super::*;
use crate::table::Sheet;
use crate::table::audit::Fate;
use crate::table::tell::{Entry, Finding, Form, Summary, count_of, named, rows_of};

/// Places that are listed after the first, lines that could not be read, and reasons under `vanish`.
const PLACES: usize = 10;
const UNREAD: usize = 5;
const FATES: usize = 3;
/// In a shorter table nor looks for nothing.
const TOO_FEW: u64 = 20;

pub fn screen(found: &Findings, sheet: &Sheet, look: &Look) -> String {
    let shape = &sheet.shape;
    let name = printable(look.name.as_bytes());
    let columns = count_of(shape.columns.len() as u64, "column");
    let mut rows = vec![Row::of(format!("{name}  {}, {columns}", rows_of(shape.rows)))];
    rows.extend(unread(sheet));
    rows.extend(shape.grid.as_ref().map(grid));
    let is_short = shape.rows < TOO_FEW;
    if shape.grid.is_none() && !is_short {
        rows.push(Row::of("No grid found: no column has a row for nearly every step of another."));
        rows.extend(shape.notes.iter().map(|note| own(note)));
    }
    rows.push(Row::default());
    let again = printable(look.again.as_bytes());
    let [.., vanish] = sheet.counts;
    if sheet.findings.is_empty() && vanish == shape.rows {
        rows.push(Row::of(match shape.rows {
            1 => "Nothing to report. 1 row is too few to learn from; it could vanish.".to_owned(),
            count if is_short => format!(
                "Nothing to report. {count} rows are too few to learn from; any of them could vanish."
            ),
            _ if !sheet.ignored.is_empty() => {
                "Nothing to report. Apart from what was ignored, any row could vanish.".to_owned()
            }
            _ => "Nothing to report, and any row could vanish.".to_owned(),
        }));
        if shape.grid.is_none() {
            rows.push(Row::of(format!("To read it line by line, as a log: {again} --lines")));
        }
        rows.extend(tail(sheet));
        return written(&rows, look);
    }
    rows.extend(audit(sheet));
    rows.push(Row::default());

    let is_any = |missing: bool| sheet.findings.iter().any(|x| x.is_missing == missing);
    if !is_any(true) {
        rows.push(Row::of("Nothing missing that nor can prove."));
        if !is_any(false) && vanish > 0 {
            rows.push(Row::of(format!(
                "{} could vanish without a trace, so this does not show that the table is complete.",
                rows_of(vanish)
            )));
        }
    }
    let file = Numbered::new(found);
    for (at, finding) in sheet.findings.iter().enumerate() {
        if at > 0 || !is_any(true) {
            rows.push(Row::default());
        }
        rows.extend(block(&file, finding, sheet, &again));
    }
    rows.extend(tail(sheet));
    written(&rows, look)
}

/// A sentence with names from the file in it. They are made safe. It is needed whole, so it is never
/// cut.
fn own(text: &str) -> Row {
    Row::of(printable(text.as_bytes()))
}

fn unread(sheet: &Sheet) -> Option<Row> {
    let unread = &sheet.shape.unread;
    if unread.is_empty() {
        return None;
    }
    let line = |&(first, last): &(u32, u32)| match first == last {
        true => first.to_string(),
        false => format!("{first} to {last}"),
    };
    let lines: Vec<String> = unread.iter().take(UNREAD).map(line).collect();
    let dots = if unread.len() > UNREAD { ", ..." } else { "" };
    Some(Row::of(format!(
        "{} not read: wrong number of cells, line {}{dots}",
        rows_of(unread.len() as u64),
        lines.join(", ")
    )))
}

/// `One row per store per day: 48 stores, 92 days, 99.9% full.`
fn grid(grid: &Summary) -> Row {
    let Summary { words, held, of, .. } = grid;
    let start = if grid.one_row { "One row" } else { "At least one row" };
    let (per, keys) = match words.key.is_empty() {
        true => (String::new(), String::new()),
        false => (format!(" per {}", words.key), format!("{}, ", words.keys(grid.keys))),
    };
    // Rounded, but never up to full.
    let tenths = ((2000 * held + of) / (2 * of)).min(if held < of { 999 } else { 1000 });
    own(&format!(
        "{start}{per} per {}: {keys}{}, {}.{}% full.",
        words.step,
        count_of(grid.steps, &words.step),
        tenths / 10,
        tenths % 10
    ))
}

/// What would happen if something were deleted.
fn audit(sheet: &Sheet) -> Vec<Row> {
    let mut rows = vec![Row::of("If any one row were deleted:")];
    let is_edge = sheet.fates.first().is_some_and(|(fate, _)| *fate == Fate::Edge);
    let only_edge = is_edge && sheet.fates.len() == 1;
    let meanings = [
        "nor would put it back".into(),
        "nor would know it was gone, not all it said".into(),
        match only_edge {
            true => {
                let why = why_lost(Fate::Edge, sheet);
                format!("nor would never know: {}", printable(why.as_bytes()))
            }
            false => "nor would never know".into(),
        },
    ];
    let (table, column) = promise_rows(sheet.counts, "row", &meanings);
    rows.extend(table);
    if !only_edge {
        // Under the counts above.
        let row = |count: u64, text: &str| {
            let s = if count == 1 { " " } else { "s" };
            own(&format!("{:>1$} row{s}  {text}", thousands(count), column + 3))
        };
        let fates = sheet.fates.iter();
        rows.extend(fates.clone().take(FATES).map(|x| row(x.1, &why_lost(x.0, sheet))));
        let more = fates.skip(FATES).map(|fate| fate.1).sum::<u64>();
        rows.extend((more > 0).then(|| row(more, "for other reasons")));
    }
    for group in sheet.groupings.iter().filter(|group| !group.tried.is_empty()) {
        let all = group.tried.len() as u64;
        let noticed = group.tried.iter().filter(|tried| tried.noticed).count() as u64;
        let [share, _] = percentages([noticed, all - noticed]);
        rows.push(own(&format!(
            "If every row of one {} were deleted, nor would notice {share} ({} of {} tried)",
            group.word,
            thousands(noticed),
            thousands(all),
        )));
    }
    rows
}

/// Which rows nobody would miss, in the words of the screen.
pub fn why_lost(fate: Fate, sheet: &Sheet) -> String {
    let words = sheet.shape.grid.as_ref().map(|grid| (&grid.words.key, &grid.words.step));
    let (key, step) = words.map_or(("key", "step"), |(key, step)| (key, step));
    let has_key = !key.is_empty();
    match fate {
        Fate::Edge if has_key => format!("the first and the last row of each {key}"),
        Fate::Edge => "the first and the last row".into(),
        Fate::Irregular => {
            format!("too many holes, or too few rows, for the same {key}")
        }
        Fate::Unexpected => format!("hardly any {key} has a row for that {step}"),
        Fate::Shared if has_key => format!("another row has the same {key} and {step}"),
        Fate::Shared => format!("another row has the same {step}"),
        Fate::Several => format!("a {key} may have several rows for one {step}"),
        Fate::Limit | Fate::Kept => "with one row less, nor could no longer be sure".into(),
        Fate::Total => "a total".into(),
        Fate::Unread => "the wrong number of cells, here or in a row with the same content".into(),
        Fate::Lines => "a row on several lines".into(),
        Fate::NoGrid => "nothing says that it must be there".into(),
    }
}

/// One report: the first place in full, the others in short.
fn block(file: &Numbered, finding: &Finding, sheet: &Sheet, again: &str) -> Vec<Row> {
    let code = format!(" [{}]", finding.code);
    let label = if finding.is_missing { "Missing" } else { "Unusual" };
    let indent = file.width + 2;
    match finding.form {
        Form::Numbers => {
            return finding
                .also
                .iter()
                .map(|text| own(&format!("{label}: {text}{code}")))
                .collect();
        }
        Form::Stretches => {
            let words = sheet.shape.grid.as_ref().map(|grid| &grid.words);
            let (key, step) = words.map_or(("", ""), |words| (&words.key, &words.step));
            let (steps, count) = (count_of(finding.count, step), finding.all.len() as u64);
            let places = count_of(count, "stretch");
            let mut rows =
                vec![own(&format!("{label}: no {key} has a row for {steps}, in {places}{code}"))];
            rows.extend(
                finding.all.iter().take(PLACES).map(|text| own(&format!("{:indent$}{text}", ""))),
            );
            rows.extend(and_more(finding.all.len(), PLACES, indent, again, &finding.code));
            return rows;
        }
        Form::Holes | Form::Totals => {}
    }
    let mut rows = vec![Row::of(format!("{label}: {}", rows_of(finding.count)))];
    let [before, after] = finding.shown;
    rows.extend((before > 0).then(|| file.line(before)));
    rows.extend(finding.entries.first().map(|entry| missing_row(file, entry, sheet)));
    rows.extend((after > 0).then(|| file.line(after)));
    rows.push(file.why(&finding.why, &code));
    // One more place takes no more room than saying that there is one.
    for text in finding.also.iter().take(PLACES) {
        rows.push(own(&format!("{:indent$}Also: {text}", "")));
    }
    rows.extend(and_more(finding.also.len(), PLACES, indent, again, &finding.code));
    rows.extend(finding.remarks.iter().map(|remark| own(&format!("{:indent$}{remark}", ""))));
    rows
}

fn and_more(all: usize, shown: usize, indent: usize, again: &str, code: &str) -> Option<Row> {
    let more = all.saturating_sub(shown) as u64;
    let more = (more > 0).then(|| count_of(more, "more place"))?;
    Some(Row::of(format!("{:indent$}and {more}: {again} --why {code}", "")))
}

fn missing_row(file: &Numbered, entry: &Entry, sheet: &Sheet) -> Row {
    let cell = |cell: &Option<[Vec<u8>; 2]>| match cell {
        Some([raw, _]) => printable(raw),
        None => "{?}".into(),
    };
    let cells: Vec<String> = entry.cells.iter().map(cell).collect();
    let text = cells.join(&char::from(sheet.shape.separator).to_string());
    let text = format!("{:>1$}  {text}", "?", file.width);
    Row::default().and(Style::Yellow, text).cut_before("")
}

/// Keys that are not judged, and what was ignored.
fn tail(sheet: &Sheet) -> Vec<Row> {
    let mut rows = Vec::new();
    if let Some(grid) = &sheet.shape.grid {
        let Summary { irregular, stopped, words, .. } = grid;
        if !stopped.is_empty() {
            let text = |(key, step): &(String, String)| format!("{key} ({step})");
            let names: Vec<String> = stopped.iter().map(text).collect();
            rows.push(own(&format!(
                "Not counted: {} stopped before the end of the file: {}",
                words.keys(names.len() as u64),
                named(&names, ", ")
            )));
        }
        if !irregular.is_empty() {
            rows.push(own(&format!(
                "Not judged, because of too many holes or too few rows: {}: {}",
                words.keys(irregular.len() as u64),
                named(irregular, if grid.key_names.len() > 1 { "; " } else { ", " })
            )));
        }
    }
    if !sheet.ignored.is_empty() {
        let each = sheet.ignored.iter();
        let each = each.map(|(code, count, what)| format!("{code} ({})", count_of(*count, what)));
        rows.push(own(&format!("Ignored: {}", each.collect::<Vec<_>>().join(", "))));
    }
    let blank = (!rows.is_empty()).then(Row::default);
    blank.into_iter().chain(rows).collect()
}

/// All that lies behind the reports with this code: every place, and every key that is not judged.
pub fn why(found: &Findings, sheet: &Sheet, code: &str, look: &Look) -> Option<String> {
    let of_code: Vec<&Finding> = sheet.findings.iter().filter(|x| x.code == code).collect();
    let first = of_code.first()?;
    let file = Numbered::new(found);
    let columns = |by: &[usize]| {
        let names: Vec<String> = by.iter().map(|&at| sheet.shape.names[at].clone()).collect();
        names.join(", ")
    };
    let title = match first.form {
        Form::Holes | Form::Stretches => {
            sheet.shape.grid.as_ref().map(|x| grid(x).parts[0].1.clone()).unwrap_or_default()
        }
        Form::Totals => "Totals that do not match the rows above them".into(),
        Form::Numbers => format!("Running numbers in {}", printable(columns(&first.by).as_bytes())),
    };
    let mut rows = vec![Row::of(format!("{code}  {title}")).cut_before(""), Row::default()];
    let mut line = |name: &str, text: String| rows.push(own(&format!("{name:<20}{text}")));
    if !first.by.is_empty() {
        line("Found by", columns(&first.by));
    }
    line("Held", format!("{} of {} times", thousands(first.held), thousands(first.of)));
    if let Some(entry) = first.entries.first() {
        let unknown: Vec<usize> =
            (0..entry.cells.len()).filter(|&at| entry.cells[at].is_none()).collect();
        if !unknown.is_empty() {
            line("Cannot be known", columns(&unknown));
        }
    }
    for finding in &of_code {
        let label = if finding.is_missing { "Missing" } else { "Unusual" };
        let what = match (finding.form, &sheet.shape.grid) {
            (Form::Stretches, Some(grid)) => count_of(finding.count, &grid.words.step),
            (Form::Numbers, _) => count_of(finding.count, "number"),
            _ => rows_of(finding.count),
        };
        rows.extend([Row::default(), own(&format!("{label}: {what}"))]);
        let [before, after] = finding.shown;
        if before > 0 {
            rows.push(file.line(before));
            rows.extend(finding.entries.first().map(|entry| missing_row(&file, entry, sheet)));
            rows.extend((after > 0).then(|| file.line(after)));
            rows.push(file.why(&finding.why, ""));
        }
        rows.extend(finding.all.iter().map(|text| own(&format!("  {text}"))));
        rows.extend(finding.remarks.iter().map(|text| own(&format!("  {text}"))));
    }
    let is_of_grid = matches!(first.form, Form::Holes | Form::Stretches);
    let grid = sheet.shape.grid.as_ref().filter(|grid| is_of_grid && !grid.irregular.is_empty());
    if let Some(grid) = grid {
        rows.extend([
            Row::default(),
            Row::of("Not judged, because of too many holes or too few rows:"),
        ]);
        rows.extend(grid.irregular.iter().map(|key| own(&format!("  {key}"))));
    }
    let again = printable(look.again.as_bytes());
    let again = format!("If this is a false report: {again} --ignore {code}");
    rows.extend([Row::default(), Row::of(again)]);
    Some(written(&rows, look))
}
