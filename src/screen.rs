//! What a person reads: the screen, the evidence behind one report, and the list of every line.
//! docs/command.md sections 2 to 4 and 7.

mod like;
mod table;
pub use table::why_lost;

use alloc::borrow::ToOwned;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::audit::Promise;
use crate::rules::Label;
use crate::sort::Sort;
use crate::tell::{Absent, Name, Piece, Report, Vanish, duration, string, thousands};
use crate::text::{self, printable};
use crate::{Findings, Look};

/// Line numbers are at least this wide, so that they stand in one column in most files.
const NUMBER: usize = 6;
/// So many reports are shown in full, and so many more with one line each.
const BLOCKS: usize = 8;
const BRIEF: usize = 20;
/// Fewer are shown in full if the screen would have more lines than this.
const TALL: usize = 70;
/// Kinds of line that are named under `vanish`, and groupings that are spoken of.
const KINDS: usize = 3;
const GROUPINGS: usize = 2;
/// Groups that were tried, at most.
const TRIED: u64 = crate::whole::TRIED as u64;
/// In a shorter file no rule can promise anything: it must guard more than 20 lines, and the first
/// and the last line never count.
const TOO_FEW: u32 = 23;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Plain,
    Dim,
    Red,
    Yellow,
}

impl Style {
    fn codes(self) -> [&'static str; 2] {
        match self {
            Style::Plain => ["", ""],
            Style::Dim => ["\x1b[2m", "\x1b[0m"],
            Style::Red => ["\x1b[31m", "\x1b[0m"],
            Style::Yellow => ["\x1b[33m", "\x1b[0m"],
        }
    }
}

/// One line of the screen, made safe to print already.
#[derive(Default)]
struct Row {
    parts: Vec<(Style, String)>,
    /// What stays when the rest is cut at the edge of the window. Only a line with text from the
    /// file is cut: nor's own sentences and commands are needed whole.
    tail: Option<String>,
}

impl Row {
    fn of(text: impl Into<String>) -> Row {
        Row::default().and(Style::Plain, text)
    }

    fn and(mut self, style: Style, text: impl Into<String>) -> Row {
        self.parts.push((style, text.into()));
        self
    }

    fn cut_before(self, tail: impl Into<String>) -> Row {
        Row { tail: Some(tail.into()), ..self }
    }

    fn write(&self, out: &mut String, look: &Look) {
        let tail = self.tail.as_deref().unwrap_or_default();
        let room = look.width.filter(|_| self.tail.is_some());
        let mut room = room.map(|width| width.saturating_sub(width_of(tail, 0)));
        let whole: usize = self.parts.iter().fold(0, |at, (_, text)| at + width_of(text, at));
        // The dots take three places, but only if something is left out.
        let is_cut = room.is_some_and(|room| whole > room);
        if is_cut {
            room = room.map(|room| room.saturating_sub(DOTS.len()));
        }
        let mut at = 0;
        let last = self.parts.last().map_or(Style::Plain, |part| part.0);
        for (style, text) in &self.parts {
            let shown = match room {
                Some(room) if is_cut => cut(text, at, room),
                _ => text,
            };
            at += width_of(shown, at);
            push_styled(out, *style, shown, look.colour);
            if shown.len() < text.len() {
                break;
            }
        }
        push_styled(out, last, if is_cut { DOTS } else { "" }, look.colour);
        push_styled(out, last, tail, look.colour);
        out.push('\n');
    }
}

const DOTS: &str = "...";

fn push_styled(out: &mut String, style: Style, text: &str, colour: bool) {
    let [start, end] = if colour && !text.is_empty() { style.codes() } else { ["", ""] };
    out.push_str(start);
    out.push_str(text);
    out.push_str(end);
}

/// The places that a character takes in a terminal, if it begins at this one. Good enough for
/// cutting a line.
fn places(c: char, at: usize) -> usize {
    match c {
        '\t' => 8 - at % 8,
        '\u{300}'..='\u{36f}' | '\u{fe0e}' | '\u{fe0f}' => 0,
        '\u{1100}'..='\u{115f}'
        | '\u{2e80}'..='\u{a4cf}'
        | '\u{ac00}'..='\u{d7a3}'
        | '\u{f900}'..='\u{faff}'
        | '\u{fe30}'..='\u{fe6f}'
        | '\u{ff00}'..='\u{ff60}'
        | '\u{ffe0}'..='\u{ffe6}'
        | '\u{1f300}'..='\u{1faff}'
        | '\u{20000}'..='\u{3fffd}' => 2,
        _ => 1,
    }
}

fn width_of(text: &str, start: usize) -> usize {
    text.chars().fold(start, |at, c| at + places(c, at)) - start
}

/// As much of a text that begins at `start` as ends before `room`.
fn cut(text: &str, start: usize, room: usize) -> &str {
    let mut at = start;
    for (from, c) in text.char_indices() {
        at += places(c, at);
        if at > room {
            return &text[..from];
        }
    }
    text
}

/// `1 line`, `2,229 lines`.
pub fn lines_of(count: u64) -> String {
    count_of(count, "line")
}

fn count_of(count: u64, what: &str) -> String {
    format!("{} {what}{}", thousands(count), if count == 1 { "" } else { "s" })
}

fn written(rows: &[Row], look: &Look) -> String {
    let mut out = String::new();
    rows.iter().for_each(|row| row.write(&mut out, look));
    out
}

pub fn screen(found: &Findings, look: &Look) -> String {
    if let Some(compared) = found.like() {
        return like::screen(found, compared, look);
    }
    if let Some(sheet) = &found.table {
        return table::screen(found, sheet, look);
    }
    let learned = &found.learned;
    let lines = u64::from(found.lines);
    let times = match &learned.span {
        Some((from, to)) => printable(from.until(to).as_bytes()),
        None => "no times".into(),
    };
    let name = printable(look.name.as_bytes());
    let mut rows = vec![Row::of(format!("{name}  {}, {times}", lines_of(lines))), Row::default()];

    let vanish = learned.promises.iter().filter(|promise| **promise == Promise::Vanish).count();
    let (vanish, tail) = (vanish as u64, tail(found, look));
    if learned.reports.is_empty() && vanish == lines {
        rows.push(Row::of(match lines {
            1 => "Nothing to report. 1 line is too few to learn from; it could vanish.".to_owned(),
            _ if found.lines < TOO_FEW => format!(
                "Nothing to report. {lines} lines are too few to learn from; any of them could vanish."
            ),
            _ if !learned.ignored.is_empty() => "Nothing to report. Apart from what was ignored, \
                nor found no habits in this file, so any line could vanish."
                .to_owned(),
            _ => "Nothing to report. nor found no habits in this file, so any line could vanish."
                .to_owned(),
        }));
        rows.extend(tail);
        return written(&rows, look);
    }

    rows.extend(audit(found, look));
    rows.push(Row::default());
    let missing = learned.missing();
    let is_any = |label: Label| learned.reports.iter().any(|report| report.label == label);
    if missing == 0 && !is_any(Label::Missing) {
        rows.push(Row::of("Nothing missing that nor can prove."));
        if !is_any(Label::Unusual) && vanish > 0 {
            rows.push(Row::of(format!(
                "{} could vanish without a trace, so this does not show that the file is complete.",
                lines_of(vanish)
            )));
        }
        if is_any(Label::Unusual) {
            rows.push(Row::default());
        }
    }
    rows.extend(reports(found, look, TALL.saturating_sub(rows.len() + tail.len())));
    rows.extend(tail);
    written(&rows, look)
}

/// What would happen if something were deleted.
fn audit(found: &Findings, look: &Look) -> Vec<Row> {
    let learned = &found.learned;
    let promised = [Promise::Rebuild, Promise::Notice, Promise::Vanish];
    let counts = promised
        .map(|promise| learned.promises.iter().filter(|other| **other == promise).count() as u64);
    let meanings = [
        "nor would put it back, all but the exact time",
        "nor would know it was gone, not all it said",
        "nor would never know",
    ];
    let mut rows = vec![Row::of("If any one line were deleted:")];
    let (table, column) = promise_rows(counts, "line", &meanings.map(String::from));
    rows.extend(table);
    let counted = |kind: &Vanish| {
        format!("{} of {}", thousands(kind.lines.into()), thousands(kind.of.into()))
    };
    let kinds: Vec<&Vanish> = learned.vanish.iter().take(KINDS).collect();
    let widest = kinds.iter().map(|kind| counted(kind).len()).max().unwrap_or(0);
    for kind in kinds {
        let text = printable(kind.text.as_bytes());
        let count = format!("{:column$}{:>2$}", "", counted(kind), widest.max(10));
        rows.push(Row::of(format!("{count}  {text}")).cut_before(""));
    }
    let more = learned.vanish.len().saturating_sub(KINDS) as u64;
    if more > 0 {
        let more = count_of(more, "more kind");
        let again = printable(look.again.as_bytes());
        rows.push(Row::of(format!("{:column$}and {more}. To see every line: {again} --audit", "")));
    }

    // Sessions of different users may be groupings of their own. Those with one name are spoken of
    // together.
    let mut named: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (at, by) in learned.groupings.iter().enumerate() {
        let is_worth = learned.tied[at] > 0 && at > 0 && !learned.tried[at - 1].is_empty();
        if let Some(by) = by.as_deref().filter(|_| is_worth) {
            named.entry(by).or_default().push(at);
        }
    }
    let mut named: Vec<(&str, Vec<usize>)> = named.into_iter().collect();
    let size = |all: &[usize]| all.iter().map(|&at| u64::from(learned.tied[at])).sum::<u64>();
    named.order_stably_by_key(|(_, all)| (u64::MAX - size(all), all[0]));
    for (by, all) in named.into_iter().take(GROUPINGS) {
        let (noticed, all) = tried_of(found, &all);
        let [share, _] = percentages([noticed, all - noticed]);
        let by = printable(by.as_bytes());
        // `value, such as 9128` is a part of the sentence.
        let by = if by.contains("{?}") { format!("\"{by}\"") } else { format!("{by},") };
        rows.push(Row::of(format!(
            "If every line sharing one {by} were deleted, nor would notice {share} ({} of {} tried)",
            thousands(noticed),
            thousands(all),
        )));
    }

    let [.., vanish] = counts;
    if 20 * vanish > u64::from(found.lines) && found.lines >= TOO_FEW && !learned.is_numbered {
        rows.push(Row::of(
            "Start each line with a running number, and hardly any line could vanish.",
        ));
        rows.push(Row::of("That catches accidents, not forgers."));
    }
    rows
}

/// How many could be rebuilt, would be noticed and could vanish, in three rows. Also the column in
/// which the counts end, less ten places.
fn promise_rows(counts: [u64; 3], what: &str, meanings: &[String; 3]) -> (Vec<Row>, usize) {
    let shares = percentages(counts);
    let wide = if shares.iter().any(|share| share.len() > 4) { 9 } else { 6 };
    let count_width = thousands(counts.into_iter().max().unwrap_or(0)).len().max(5) + 2;
    let mut rows = Vec::new();
    for (at, word) in ["rebuild", "notice", "vanish"].into_iter().enumerate() {
        let (count, share, meaning) = (counts[at], &shares[at], &meanings[at]);
        let style = if at == 2 { Style::Red } else { Style::Plain };
        // `1 line ` keeps the columns straight.
        let s = if count == 1 { " " } else { "s" };
        let rest = format!("{share:>wide$}{:>count_width$} {what}{s}  {meaning}", thousands(count));
        let gap = " ".repeat(7 - word.len());
        rows.push(Row::of("  ").and(style, word).and(Style::Plain, gap + &rest));
    }
    (rows, 2 + 7 + wide + count_width - 3)
}

/// Of the groups in several groupings, how many would be noticed, and how many were tried. Each
/// grouping was tried by itself. Of all together not more are counted than of one, and from each as
/// many as its size demands.
fn tried_of(found: &Findings, groupings: &[usize]) -> (u64, u64) {
    let learned = &found.learned;
    let size = |at: &usize| u64::from(learned.large[*at]);
    let whole: u64 = groupings.iter().map(size).sum();
    let share = |passed: u64| if whole > TRIED { TRIED * passed / whole } else { passed };
    let (mut passed, mut noticed, mut all) = (0, 0, 0);
    for at in groupings {
        let tried = &learned.tried[at - 1];
        let wanted = share(passed + size(at)) - share(passed);
        passed += size(at);
        let wanted = (wanted as usize).min(tried.len());
        // Spread evenly.
        let chosen = (0..wanted).map(|nth| &tried[nth * tried.len() / wanted]);
        noticed += chosen.filter(|group| group.noticed).count() as u64;
        all += wanted as u64;
    }
    (noticed, all)
}

/// Whole percentages that add up to 100. What is not quite none or all is never shown as such.
fn percentages<const N: usize>(counts: [u64; N]) -> [String; N] {
    let all = counts.iter().sum::<u64>();
    // Half a percent would be rounded up, but is called under 1% as well.
    let is_small = |count: u64| count > 0 && 200 * count <= all;
    let mut shares = counts.map(|count| if is_small(count) { 0 } else { 100 * count / all.max(1) });
    // The largest remainders get what rounding down has left. What is rounded up to 1 has had its.
    let mut order: Vec<usize> = (0..N).filter(|&at| shares[at] > 0).collect();
    order.order_stably_by_key(|&at| (u64::MAX - 100 * counts[at] % all, at));
    for at in 0..N {
        if counts[at] > 0 && shares[at] == 0 && !is_small(counts[at]) {
            shares[at] = 1;
        }
    }
    let given: u64 = shares.iter().sum();
    for &at in order.iter().take(100usize.saturating_sub(given as usize)) {
        shares[at] += 1;
    }
    if let Some(most) = (0..N).max_by_key(|&at| shares[at]) {
        shares[most] -= given.saturating_sub(100);
    }
    core::array::from_fn(|at| match counts[at] {
        0 => "0%".into(),
        count if is_small(count) => "under 1%".into(),
        count if count < all && 200 * (all - count) <= all => "over 99%".into(),
        count if count < all => format!("{}%", shares[at].min(99)),
        _ => "100%".into(),
    })
}

/// Everything that is missing or unusual, in at most so many rows if that can be done.
fn reports(found: &Findings, look: &Look, room: usize) -> Vec<Row> {
    let file = Numbered::new(found);
    let all = &found.learned.reports;
    let of_label = |label: Label| all.iter().filter(move |report| report.label == label);
    let count = of_label(Label::Missing).count() + of_label(Label::Unusual).count();
    let is_any_unusual = of_label(Label::Unusual).next().is_some();
    let mut rows: Vec<Row> = Vec::new();
    let (mut shown, mut brief, mut is_full) = (0, 0, true);
    for (label, title) in [(Label::Missing, "Missing"), (Label::Unusual, "Unusual")] {
        let of_label: Vec<&Report> = of_label(label).collect();
        if of_label.is_empty() {
            continue;
        }
        if !rows.is_empty() {
            rows.push(Row::default());
        }
        rows.push(Row::of(title_of(title, &of_label)));
        let first = rows.len();
        let mut is_titled = false;
        for (at, report) in of_label.iter().enumerate() {
            // The others need a row each, and three for what stands around them.
            // And two more if those with another label are still to come.
            let others = (count - shown - 1).min(BRIEF + 1);
            let has_later = label == Label::Missing && is_any_unusual;
            let later = if has_later { 5 } else { 3 };
            let others = if others > 0 { others + later } else { 0 };
            let block = (is_full && shown < BLOCKS).then(|| file.block(report, look));
            let fits = |block: &Vec<Row>| rows.len() + 1 + block.len() + others <= room;
            let block = block.filter(|block| shown == 0 || fits(block));
            is_full = block.is_some();
            shown += 1;
            if let Some(block) = block {
                if rows.len() > first {
                    rows.push(Row::default());
                }
                rows.extend(block);
                continue;
            }
            if brief == BRIEF {
                let more = count_of((of_label.len() - at) as u64, "more kind");
                let again = printable(look.again.as_bytes());
                rows.push(Row::of(format!("and {more}. To see them all: {again} --json")));
                break;
            }
            if !is_titled {
                let has_blocks = rows.len() > first;
                rows.extend(has_blocks.then(Row::default));
                let other = if has_blocks { "other " } else { "" };
                rows.push(Row::of(format!("One line for each {other}kind, with its code:")));
                is_titled = true;
            }
            brief += 1;
            rows.push(file.brief(report));
        }
    }
    rows
}

/// `Unusual: 3 lines and 1 silence`.
fn title_of(title: &str, reports: &[&Report]) -> String {
    let lines: u64 = reports.iter().map(|report| report.count).sum();
    let silences = reports.iter().filter(|report| report.silent.is_some()).count() as u64;
    format!("{title}: {}", lines_and(lines, silences))
}

fn lines_and(lines: u64, silences: u64) -> String {
    let mut counted = Vec::new();
    if lines > 0 || silences == 0 {
        counted.push(lines_of(lines));
    }
    if silences > 0 {
        counted.push(count_of(silences, "silence"));
    }
    counted.join(" and ")
}

/// What was not counted, what to do next, and what was left out.
fn tail(found: &Findings, look: &Look) -> Vec<Row> {
    let learned = &found.learned;
    let mut rows = Vec::new();
    let edge = || learned.reports.iter().filter(|report| report.label == Label::Edge);
    let count: u64 = edge().map(|report| report.count).sum();
    if count > 0 {
        let absent = || edge().flat_map(|report| &report.absent);
        let place = match (absent().any(is_at_the_end), absent().all(is_at_the_end)) {
            (_, true) => "after the end",
            (true, _) => "before the start or after the end",
            _ => "before the start",
        };
        rows.push(format!(
            "Not counted: {} that may just fall {place} of the file.",
            lines_of(count)
        ));
    }
    if let Some(report) = learned.reports.first() {
        let again = printable(look.again.as_bytes());
        rows.push(format!("More on one of these: {again} --why {}", report.code));
    }
    if !learned.ignored.is_empty() {
        let each = learned.ignored.iter();
        let each = each
            .map(|(code, lines, silences)| format!("{code} ({})", lines_and(*lines, *silences)));
        rows.push(format!("Ignored: {}", each.collect::<Vec<_>>().join(", ")));
    }
    let blank = (!rows.is_empty()).then(Row::default);
    blank.into_iter().chain(rows.into_iter().map(Row::of)).collect()
}

fn is_at_the_end(absent: &Absent) -> bool {
    absent.gap.right.is_none()
}

pub fn why(found: &Findings, code: &str, look: &Look) -> Option<String> {
    if let Some((compared, lines)) = found.compared() {
        return like::why(found, compared, lines, code, look);
    }
    if let Some(sheet) = &found.table {
        return table::why(found, sheet, code, look);
    }
    let of_code = || found.learned.reports.iter().filter(|report| report.code == code);
    let first = of_code().next()?;
    let file = Numbered::new(found);
    let mut rows =
        vec![Row::of(format!("{code}  {}", printable(first.title.as_bytes()))).cut_before("")];
    rows.push(Row::default());
    for (name, text) in &first.evidence {
        let row = Row::of(format!("{name:<20}{}", printable(text.as_bytes())));
        // These quote a line of the file.
        let is_line = ["Expected after", "and then", "Expected before"].contains(name);
        rows.push(if is_line { row.cut_before("") } else { row });
    }
    for (label, title) in [(Label::Missing, "Missing"), (Label::Unusual, "Unusual")] {
        let reports: Vec<&Report> = of_code().filter(|report| report.label == label).collect();
        if !reports.is_empty() {
            let mut title = title_of(title, &reports);
            let listed: usize = reports.iter().map(|report| report.absent.len()).sum();
            if reports.iter().all(|report| report.count == 0 && report.silent.is_none()) {
                // `Missing: 0 lines` above a list would be odd.
                let listed = lines_of(listed as u64);
                title = format!("Counted with a long gap in the numbers: {listed}");
            } else {
                // A silence is no line at all.
                let lines = reports.iter().filter(|report| report.silent.is_none());
                let elsewhere: u64 = lines
                    .map(|report| (report.absent.len() as u64).saturating_sub(report.count))
                    .sum();
                if elsewhere > 0 {
                    let elsewhere = lines_of(elsewhere);
                    title += &format!(", and {elsewhere} counted with a long gap in the numbers");
                }
            }
            rows.extend([Row::default(), Row::of(title)]);
        }
        let folds = reports
            .iter()
            .flat_map(|report| folds(&report.absent).map(move |fold| (fold, report.silent)));
        for (at, (fold, silent)) in folds.enumerate() {
            if at > 0 {
                rows.push(Row::default());
            }
            rows.extend(file.with_neighbours(fold, first, silent));
        }
    }
    let edge = of_code().filter(|report| report.label == Label::Edge);
    let edge: Vec<&Absent> = edge.flat_map(|report| &report.absent).collect();
    for (at_end, title) in [(false, "Before the start"), (true, "After the end")] {
        let absent: Vec<&Absent> =
            edge.iter().copied().filter(|absent| is_at_the_end(absent) == at_end).collect();
        if !absent.is_empty() {
            let count = lines_of(absent.len() as u64);
            rows.extend([Row::default(), Row::of(format!("{title} of the file: {count}"))]);
        }
        for absent in absent {
            rows.extend(file.place(core::slice::from_ref(absent), None));
        }
    }
    if first.label != Label::Edge {
        let again = printable(look.again.as_bytes());
        let again = format!("If this is a false report: {again} --ignore {code}");
        rows.extend([Row::default(), Row::of(again)]);
    }
    Some(written(&rows, look))
}

/// Lines of one kind that are missing from one gap.
fn folds(absent: &[Absent]) -> impl Iterator<Item = &[Absent]> {
    let gap = |absent: &Absent| {
        let gap = absent.gap;
        (gap.grouping, gap.group, gap.left, gap.right)
    };
    absent.chunk_by(move |x, y| {
        gap(x) == gap(y)
            && x.numbers.is_none()
            && y.numbers.is_none()
            && x.or.is_empty()
            && y.or.is_empty()
            && x.name.pieces.len() == y.name.pieces.len()
    })
}

/// The lines of the file, to be shown by their numbers.
struct Numbered<'a> {
    lines: Vec<&'a [u8]>,
    width: usize,
}

impl<'a> Numbered<'a> {
    fn new(found: &Findings<'a>) -> Self {
        let is_needed = !found.learned.reports.is_empty() || found.table.is_some();
        let lines = if is_needed { text::lines(found.text).collect() } else { Vec::new() };
        Numbered { lines, width: number_width(found) }
    }

    /// A line of the file, byte for byte.
    fn line(&self, number: u32) -> Row {
        let text = printable(self.lines[number as usize - 1]);
        let number = format!("{number:>0$}  ", self.width);
        Row::default().and(Style::Dim, number).and(Style::Plain, text).cut_before("")
    }

    /// The first place of a report with the lines that the reasoning rests on, and why.
    fn block(&self, report: &Report, look: &Look) -> Vec<Row> {
        let Some(fold) = folds(&report.absent).next() else { return Vec::new() };
        let mut rows = self.place(fold, report.silent);
        let first = &fold[0];
        let code = format!(" [{}]", report.code);
        let (end, second) = match &first.remark {
            Some(_) => ("", code.as_str()),
            None => (code.as_str(), ""),
        };
        rows.push(self.why(&first.why, end));
        if let Some(remark) = &first.remark {
            rows.push(Row::of(format!("{:1$}{remark}{second}", "", self.width + 2)));
        }
        let more = report.count.saturating_sub(fold.iter().map(|absent| absent.lines).sum());
        if more > 0 {
            let again = printable(look.again.as_bytes());
            rows.push(Row::of(format!(
                "{:1$}and {more} more like this: {again} --why {2}",
                "",
                self.width + 2,
                report.code,
                more = thousands(more),
            )));
        }
        rows
    }

    fn why(&self, why: &str, end: &str) -> Row {
        let why = printable(why.as_bytes());
        let row = Row::of(" ".repeat(self.width + 2)).and(Style::Dim, "Why:");
        row.and(Style::Plain, format!(" {why}{end}"))
    }

    fn brief(&self, report: &Report) -> Row {
        let absent = &report.absent[..1];
        let tail = if report.count > 1 {
            format!("   ({})", lines_of(report.count))
        } else {
            silence(report.silent)
        };
        let text = missing_text(absent);
        let code = format!("{:>1$}  ", report.code, self.width);
        Row::default().and(Style::Dim, code).and(Style::Yellow, text).cut_before(tail)
    }

    /// The missing lines between those that they were judged by.
    fn place(&self, fold: &[Absent], silent: Option<i64>) -> Vec<Row> {
        let (before, after) = fold[0].around();
        let mut rows: Vec<Row> =
            before.into_iter().filter(|&line| line > 0).map(|line| self.line(line)).collect();
        rows.extend(self.missing(fold, silent));
        rows.extend((after > 0).then(|| self.line(after)));
        rows
    }

    /// The same for `--why`: each missing line by itself, and the next lines of the file.
    fn with_neighbours(&self, fold: &[Absent], first: &Report, silent: Option<i64>) -> Vec<Row> {
        let reason = &fold[0].reason;
        let ([second, left], right) = fold[0].around();
        let last = self.lines.len() as u32;
        let (mut before, mut after) = (vec![second], Vec::new());
        match (left, right) {
            (0, 0) => {}
            (0, right) => before.push(right - 1),
            (left, _) => before.extend([left - 1, left]),
        }
        match right {
            0 if left > 0 => after.push(left + 1),
            0 => {}
            right => after.extend([right, right + 1]),
        }
        for list in [&mut before, &mut after] {
            list.retain(|&line| line > 0 && line <= last);
            list.order();
            list.dedup();
        }
        let mut rows: Vec<Row> = before.into_iter().map(|line| self.line(line)).collect();
        for absent in fold {
            rows.extend(self.missing(core::slice::from_ref(absent), silent));
        }
        rows.extend(after.into_iter().map(|line| self.line(line)));
        // Another rule may have found this one.
        let of_first = &first.absent[0].reason;
        if (reason.family, reason.after, reason.before)
            != (of_first.family, of_first.after, of_first.before)
        {
            rows.push(self.why(&fold[0].why, ""));
        }
        if let Some(remark) = &fold[0].remark {
            rows.push(Row::of(format!("{:1$}{remark}", "", self.width + 2)));
        }
        rows
    }

    /// The rows for missing lines of one kind in one gap: they fold into one.
    fn missing(&self, fold: &[Absent], silent: Option<i64>) -> Vec<Row> {
        let lines: u64 = fold.iter().map(|absent| absent.lines.max(1)).sum();
        let tail = match lines {
            1 => silence(silent),
            lines => format!("   ({})", lines_of(lines)),
        };
        let text = format!("{:>1$}  {2}", "?", self.width, missing_text(fold));
        let mut rows = vec![Row::default().and(Style::Yellow, text).cut_before(tail)];
        for name in &fold[0].or {
            let text = printable(name.text().as_bytes());
            let text = format!("{:1$}    or {text}", "", self.width);
            rows.push(Row::default().and(Style::Yellow, text).cut_before(""));
        }
        rows
    }
}

fn silence(silent: Option<i64>) -> String {
    silent.map_or_else(String::new, |ms| format!("   (silent for {})", duration(ms)))
}

fn number_width(found: &Findings) -> usize {
    found.lines.to_string().len().max(NUMBER)
}

/// What is missing, with the time it must have had. Of several lines only what they share is shown,
/// but running numbers from the first to the last.
fn missing_text(fold: &[Absent]) -> String {
    let (first, last) = (&fold[0], &fold[fold.len() - 1]);
    let Name { pieces, time, number } = &first.name;
    let moments = first.time.as_ref().zip(last.time.as_ref());
    let moments = moments.map(|((from, _), (_, to))| from.braced(to));
    let time = time.as_ref().zip(moments);
    let time = time.map(|(place, text)| {
        let [before, after] = &place.around;
        (place.piece, place.at, format!("{before}{text}{after}"))
    });
    let text = |piece: &Piece| match piece {
        Piece::Fixed(text) | Piece::Value(text) => printable(text),
        Piece::Unknown => "{?}".into(),
    };
    // The running numbers, if there are several.
    let range = number.as_ref().and_then(|(at, to)| {
        let to = last.name.number.as_ref().map_or(to, |(_, to)| to);
        let Some(Piece::Value(from)) = pieces.get(*at) else { return None };
        let is_far = fold.len() > 1 || first.numbers.is_some();
        (is_far && from != to).then(|| (*at, [from, to].map(|number| string(number))))
    });
    let mut out = String::new();
    for (at, piece) in pieces.iter().enumerate() {
        let is_shared = fold.iter().all(|absent| absent.name.pieces[at] == *piece);
        let mut shown = if is_shared { text(piece) } else { "{?}".into() };
        if let Some((_, [from, to])) = range.as_ref().filter(|range| range.0 == at) {
            let is_mark = |c: char| !c.is_alphanumeric() && !c.is_whitespace();
            // `#1234 to #1533`, `[17] to [29]`
            let start = &out[out.trim_end_matches(is_mark).len()..];
            let end = pieces.get(at + 1).map(text).unwrap_or_default();
            let end = &end[..end.len() - end.trim_start_matches(is_mark).len()];
            let end = if start.is_empty() || end.contains('{') { "" } else { end };
            shown = format!("{from}{end} to {start}{to}");
        }
        match time.as_ref().filter(|time| time.0 == at) {
            Some((_, into, time)) => {
                // The place is counted in bytes of the file, which are all printed as they are or not
                // at all.
                let (before, after) = match piece {
                    Piece::Fixed(text) if *into <= text.len() => {
                        (printable(&text[..*into]), printable(&text[*into..]))
                    }
                    _ => (String::new(), shown),
                };
                out.push_str(&before);
                out.push_str(time);
                out.push_str(&after);
            }
            None => out.push_str(&shown),
        }
    }
    if let Some((_, _, time)) = time.filter(|time| time.0 >= pieces.len()) {
        out.push_str(&time);
    }
    out
}

/// Every line of the file with its promise and its number.
pub fn marks(found: &Findings, look: &Look) -> String {
    let width = number_width(found);
    let mut out = String::new();
    let lines = text::lines(found.text).zip(found.promises());
    for ((line, promise), number) in lines.zip(1u32..) {
        let (mark, style) = match promise {
            Promise::Rebuild => ("rebuild", Style::Plain),
            Promise::Notice => ("notice ", Style::Plain),
            Promise::Vanish => ("vanish ", Style::Red),
        };
        let number = format!(" {number:>width$}  ");
        let row = Row::default().and(style, mark).and(Style::Dim, number);
        row.and(Style::Plain, printable(line)).cut_before("").write(&mut out, look);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Options, examine};

    const LOOK: Look = Look { name: "x", again: "nor x", width: None, colour: false };

    #[test]
    fn percentages_add_up() {
        let cases = [
            ([835, 904, 490], ["37%", "41%", "22%"]),
            ([1027, 9, 314], ["76%", "1%", "23%"]),
            ([0, 0, 7], ["0%", "0%", "100%"]),
            ([0, 1, 999], ["0%", "under 1%", "over 99%"]),
            ([1, 1, 998], ["under 1%", "under 1%", "over 99%"]),
            ([4, 4, 992], ["under 1%", "under 1%", "99%"]),
            ([1, 1, 1], ["34%", "33%", "33%"]),
            ([149, 149, 2], ["50%", "49%", "1%"]),
            ([373, 3, 104], ["78%", "1%", "21%"]),
            ([585, 688, 7], ["45%", "54%", "1%"]),
            ([65, 65, 9870], ["1%", "1%", "98%"]),
            ([504, 492, 4], ["51%", "49%", "under 1%"]),
        ];
        for (counts, expected) in cases {
            assert_eq!(percentages(counts), expected, "{counts:?}");
        }
    }

    fn shown(row: &Row, width: usize, colour: bool) -> String {
        let mut out = String::new();
        row.write(&mut out, &Look { width: Some(width), colour, ..LOOK });
        out
    }

    #[test]
    fn long_lines_are_cut_at_the_edge() {
        let row = |text: &str, tail: &str| Row::of("  ").and(Style::Yellow, text).cut_before(tail);
        assert_eq!(shown(&row("abcdefgh", ""), 10, false), "  abcdefgh\n");
        assert_eq!(shown(&row("abcdefghi", ""), 10, false), "  abcde...\n");
        assert_eq!(shown(&row("abcdefghi", " (2)"), 12, false), "  abc... (2)\n");
        assert_eq!(shown(&row("a\tbcd", ""), 10, false), "  a...\n");
        assert_eq!(
            shown(&row("\u{6f22}\u{6f22}\u{6f22}\u{6f22}\u{6f22}", ""), 10, false),
            "  \u{6f22}\u{6f22}...\n"
        );
        assert_eq!(shown(&row("abcdefghi", ""), 1, false), "...\n");
        let colour = "  \x1b[33mabcde\x1b[0m\x1b[33m...\x1b[0m\n";
        assert_eq!(shown(&row("abcdefghi", ""), 10, true), colour);
        // A sentence of nor's own is never cut.
        assert_eq!(shown(&Row::of("abcdefghi"), 3, false), "abcdefghi\n");
    }

    #[test]
    fn the_columns_fit_the_largest_number() {
        let last = |lines: usize| {
            let file = "x\n".repeat(lines);
            let marks = examine(file.as_bytes(), &Options::default()).unwrap().marks(&LOOK);
            assert_eq!(marks.lines().map(str::len).max(), marks.lines().map(str::len).min());
            marks.lines().last().map(String::from)
        };
        assert_eq!(last(2).as_deref(), Some("vanish       2  x"));
        assert_eq!(last(999_999).as_deref(), Some("vanish  999999  x"));
        assert_eq!(last(1_000_000).as_deref(), Some("vanish  1000000  x"));
    }
}
