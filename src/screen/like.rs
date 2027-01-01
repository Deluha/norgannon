//! The screen for a log that was compared with good runs, and the evidence behind one of its
//! reports. docs/command.md section 5.

use super::*;
use crate::like::{Absent, Form, Like, Lines, Missing, shown};

/// Blocks that are shown, and missing lines of each.
const BLOCKS: usize = 10;
const SHOWN: usize = 3;
/// Changed lines that are shown.
const CHANGED: usize = 3;

pub fn screen(found: &Findings, like: &Like, look: &Look) -> String {
    let name = printable(look.name.as_bytes());
    let runs = count_of(like.runs.into(), "good run");
    let lines = lines_of(found.lines.into());
    let mut rows = vec![Row::of(format!("{name}  {lines}, compared with {runs}"))];
    let share = match like.shared.percent() {
        99 => "over 99%".into(),
        percent => format!("{percent}%"),
    };
    match &like.lines {
        Some(lines) => rows.extend(compared(found, like, lines, &share, look)),
        None => {
            let whose = if like.runs > 1 { "The good runs" } else { "These two logs" };
            rows.push(Row::of(format!(
                "{whose} share only {share} of their lines, so nor compared habits, not lines."
            )));
            rows.push(Row::default());
            let tail = tail(found, look);
            let reports = reports(found, look, TALL.saturating_sub(rows.len() + tail.len()));
            if reports.is_empty() {
                rows.extend(no_habit_fails(found, like));
            }
            rows.extend(reports);
            rows.extend(tail);
        }
    }
    written(&rows, look)
}

/// Silence must not pass for a check that was made.
fn no_habit_fails(found: &Findings, like: &Like) -> Vec<Row> {
    if found.lines < TOO_FEW {
        let few = lines_of(found.lines.into());
        let are = if found.lines == 1 { "is" } else { "are" };
        return vec![Row::of(format!("Nothing to report. {few} {are} too few to compare habits."))];
    }
    if !found.learned.has_habits {
        let run = if like.runs == 1 { "run" } else { "runs" };
        return vec![Row::of(format!(
            "Nothing to report. nor found no habits in the good {run}, so any line could vanish."
        ))];
    }
    let but = if found.learned.ignored.is_empty() { "" } else { ", apart from what was ignored" };
    let none = Row::of(format!("Nothing unusual{but}."));
    vec![none, Row::of("That does not show that the file is complete.")]
}

fn compared(found: &Findings, like: &Like, lines: &Lines, share: &str, look: &Look) -> Vec<Row> {
    let mut rows = Vec::new();
    let has_several = like.runs > 1;
    if has_several {
        let differ = match lines.places {
            0 => String::new(),
            places => format!(" and differ in {}", count_of(places, "place")),
        };
        rows.push(Row::of(format!("The good runs share {share} of their lines{differ}.")));
    } else {
        rows.push(Row::of(
            "With only one good run, anything that happens once, such as a download, is listed too. \
             Add a second good run to remove these.",
        ));
    }
    let every = if has_several { "every good run" } else { "the good run" };
    let required = lines_of(lines.required);
    let (are, one) = if lines.required == 1 { ("is", "it") } else { ("are", "any of them") };
    rows.push(Row::of(if has_several {
        format!("{required} {are} in {every}. nor would notice if {one} went missing.")
    } else {
        format!("{required} {are} in {every}. If {one} went missing, nor would call that unusual.")
    }));

    let file = Printed::new(found);
    if !lines.found.is_empty() {
        let label = if has_several { "Missing" } else { "Unusual" };
        let places = match lines.found.len() as u64 {
            1 => String::new(),
            places => format!(" in {} places", thousands(places)),
        };
        rows.push(Row::default());
        rows.push(Row::of(format!("{label}: {}{places}", lines_of(lines.missing()))));
        for (at, missing) in lines.found.iter().take(BLOCKS).enumerate() {
            rows.extend((at > 0).then(Row::default));
            rows.extend(file.block(missing));
            rows.push(file.why(missing, like));
        }
        let more = lines.found.len().saturating_sub(BLOCKS) as u64;
        if more > 0 {
            let more = count_of(more, "more place");
            let again = printable(look.again.as_bytes());
            rows.push(Row::default());
            rows.push(Row::of(format!("and {more}. To see them all: {again} --json")));
        }
    }
    if let Some(stopped) = &lines.stopped {
        let end = if lines.stopped() == 1 { "ends" } else { "end" };
        let count = lines_of(lines.stopped());
        rows.push(Row::default());
        rows.push(Row::of(format!("Stopped early: {count} that {end} {every} never came")));
        rows.extend(file.before(stopped));
        let all = &stopped.lines;
        if all.len() <= SHOWN + 1 {
            rows.extend(all.iter().map(|absent| file.missing(absent)));
        } else {
            // The first two, and the very last.
            rows.extend(all[..2].iter().map(|absent| file.missing(absent)));
            rows.push(file.hidden(all.len() - 3));
            rows.push(file.missing(&all[all.len() - 1]));
        }
    }
    if lines.found.is_empty() && lines.stopped.is_none() {
        rows.push(Row::default());
        rows.push(Row::of(if lines.ignored.iter().any(|(_, lines)| *lines > 0) {
            "Nothing missing, apart from what was ignored.".into()
        } else if lines.changed.is_empty() {
            format!("Nothing missing. Every line that is in {every} is here too.")
        } else {
            "Nothing missing. Some lines have other numbers.".into()
        }));
    }
    if !lines.changed.is_empty() {
        rows.push(Row::default());
        rows.push(Row::of(format!("Changed: {}", lines_of(lines.changed.len() as u64))));
        for change in lines.changed.iter().take(CHANGED) {
            rows.push(Row::of(" ".repeat(file.width + 2) + &text_of(&change.name)).cut_before(""));
        }
        let more = lines.changed.len().saturating_sub(CHANGED);
        if more > 0 {
            rows.push(Row::of(format!("{:1$}... {2} more ...", "", file.width + 2, more)));
        }
    }
    if !lines.ignored.is_empty() {
        let each = lines.ignored.iter();
        let each = each.map(|(code, lines)| format!("{code} ({})", lines_of(*lines)));
        rows.push(Row::default());
        rows.push(Row::of(format!("Ignored: {}", each.collect::<Vec<_>>().join(", "))));
    }
    rows
}

pub fn why(
    found: &Findings,
    like: &Like,
    lines: &Lines,
    code: &str,
    look: &Look,
) -> Option<String> {
    let of_code = || lines.found.iter().filter(|missing| missing.code.as_deref() == Some(code));
    let first = of_code().next()?;
    let file = Printed::new(found);
    let title = text_of(&first.lines[first.title].name);
    let mut rows = vec![Row::of(format!("{code}  {title}")).cut_before("")];
    for missing in of_code() {
        rows.push(Row::default());
        let label = if like.runs > 1 { "Missing" } else { "Unusual" };
        rows.push(Row::of(format!("{label}: {}", lines_of(missing.lines.len() as u64))));
        rows.extend(file.about(missing));
        rows.extend(file.before(missing));
        rows.extend(missing.lines.iter().map(|absent| file.missing(absent)));
        if matches!(missing.form, Form::Block) && missing.place.1 <= found.lines {
            rows.push(file.line(missing.place.1));
        }
        rows.push(file.why(missing, like));
    }
    rows.push(Row::default());
    let again = printable(look.again.as_bytes());
    rows.push(Row::of(format!("If this is a false report: {again} --ignore {code}")));
    Some(written(&rows, look))
}

/// A missing line, made safe to print. Here the columns of a log need not line up, and the places of
/// a tab would differ from those in the file.
fn text_of(name: &Name) -> String {
    let text = |piece: &Piece| match piece {
        Piece::Fixed(text) | Piece::Value(text) => printable(text).replace('\t', "  "),
        Piece::Unknown => "{?}".into(),
    };
    name.pieces.iter().map(text).collect()
}

/// The lines of the checked log, without the time at their start: the runs differ in it.
struct Printed<'a> {
    lines: Vec<&'a [u8]>,
    width: usize,
}

impl<'a> Printed<'a> {
    fn new(found: &Findings<'a>) -> Self {
        Printed { lines: text::lines(found.text).collect(), width: number_width(found) }
    }

    fn line(&self, number: u32) -> Row {
        let line = text::without_colour(self.lines[number as usize - 1]);
        let text = printable(&shown(&line)).replace('\t', "  ");
        let number = format!("{number:>0$}  ", self.width);
        Row::default().and(Style::Dim, number).and(Style::Plain, text).cut_before("")
    }

    fn before(&self, missing: &Missing) -> Option<Row> {
        let is_placed = matches!(missing.form, Form::Block | Form::Stopped) && missing.place.0 > 0;
        is_placed.then(|| self.line(missing.place.0))
    }

    fn missing(&self, absent: &Absent) -> Row {
        let text = format!("{:>1$}  {2}", "?", self.width, text_of(&absent.name));
        Row::default().and(Style::Yellow, text).cut_before("")
    }

    fn hidden(&self, count: usize) -> Row {
        let text = format!("{:>1$}  ... {2} more ...", "?", self.width, thousands(count as u64));
        Row::default().and(Style::Yellow, text)
    }

    /// What the blocks have in common that were joined.
    fn about(&self, missing: &Missing) -> Option<Row> {
        let Form::File(name, mentions, blocks) = &missing.form else { return None };
        let count = missing.lines.len() as u64;
        let mostly = if *mentions == count { "" } else { "mostly " };
        let name = printable(name.as_bytes());
        let text = format!("{} from {blocks} places, {mostly}about {name}", lines_of(count));
        Some(Row::of(" ".repeat(self.width + 2) + &text).cut_before(""))
    }

    /// The title first, then what follows it, then how many are not shown.
    fn block(&self, missing: &Missing) -> Vec<Row> {
        let all = &missing.lines;
        let mut rows: Vec<Row> = self.about(missing).into_iter().collect();
        rows.extend(self.before(missing));
        // One more line takes no more room than to say that it is hidden.
        let (from, to) = match all.len() {
            count if count <= SHOWN + 1 => (0, count),
            count => (missing.title, (missing.title + SHOWN).min(count)),
        };
        rows.extend(all[from..to].iter().map(|absent| self.missing(absent)));
        let hidden = all.len() - (to - from);
        rows.extend((hidden > 0).then(|| self.hidden(hidden)));
        rows
    }

    fn why(&self, missing: &Missing, like: &Like) -> Row {
        let why = missing.why(like);
        let code = missing.code.as_deref().unwrap_or_default();
        let row = Row::of(" ".repeat(self.width + 2)).and(Style::Dim, "Why:");
        row.and(Style::Plain, format!(" {} [{code}]", printable(why.as_bytes())))
    }
}
