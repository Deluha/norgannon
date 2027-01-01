//! The screen and the JSON.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::audit::Promise;
use crate::learn::{self, Absent, Learned, Name, Piece, Reason, Report};
use crate::rules::Label;
use crate::text::{self, printable, push_printable};
use crate::{Findings, Problem};

/// Line numbers are at least this wide, so that they stand in one column in most files.
const NUMBER: usize = 6;

/// A plain list of what is missing. The proper screen comes in session 4.
pub fn screen(found: &Findings, name: &str) -> String {
    let lines = u64::from(found.lines);
    let mut out = format!("{}  {}\n", printable(name.as_bytes()), lines_of(lines));
    let file = Numbered::new(found);
    for (label, title) in [(Label::Missing, "Missing"), (Label::Unusual, "Unusual")] {
        let count = found.learned.count(label);
        if found.learned.reports.iter().any(|report| report.label == label) {
            out.push_str(&format!("\n{title}: {}\n", lines_of(count)));
        }
        let reports = found.learned.reports.iter().filter(|report| report.label == label);
        for (at, report) in reports.enumerate() {
            out.push_str(if at == 0 { "" } else { "\n" });
            report.absent.iter().for_each(|absent| file.push(&mut out, absent));
            file.push_why(&mut out, report);
        }
    }
    for (code, lines) in &found.learned.ignored {
        out.push_str(&format!("\nIgnored: {code} ({})\n", lines_of(*lines)));
    }
    out
}

pub fn why(found: &Findings, code: &str) -> Option<String> {
    let file = Numbered::new(found);
    let mut reports = found.learned.reports.iter().filter(|report| report.code == code).peekable();
    let first = reports.peek()?;
    let mut out = format!("{code}  ");
    push_name(&mut out, &first.absent[0].name);
    out.push('\n');
    for report in reports {
        let title = if report.label == Label::Missing { "Missing" } else { "Unusual" };
        out.push_str(&format!("\n{title}: {}\n", lines_of(report.count)));
        report.absent.iter().for_each(|absent| file.push(&mut out, absent));
        file.push_why(&mut out, report);
    }
    Some(out)
}

fn lines_of(count: u64) -> String {
    format!("{} {}", thousands(count), if count == 1 { "line" } else { "lines" })
}

/// The lines of the file, to be shown by their numbers.
struct Numbered<'a> {
    lines: Vec<&'a [u8]>,
    width: usize,
}

impl<'a> Numbered<'a> {
    fn new(found: &Findings<'a>) -> Self {
        let is_needed = !found.learned.reports.is_empty();
        let lines = if is_needed { text::lines(found.text).collect() } else { Vec::new() };
        Numbered { lines, width: found.lines.to_string().len().max(NUMBER) }
    }

    /// The missing line between those that it was judged by.
    fn push(&self, out: &mut String, absent: &Absent) {
        let width = self.width;
        let show = |out: &mut String, number: u32| {
            out.push_str(&format!("{number:>width$}  "));
            push_printable(out, self.lines[number as usize - 1]);
            out.push('\n');
        };
        absent.before.iter().for_each(|&number| show(out, number));
        out.push_str(&format!("{:>width$}  ", "?"));
        push_name(out, &absent.name);
        for name in &absent.or {
            out.push_str(&format!("\n{:width$}    or ", ""));
            push_name(out, name);
        }
        out.push('\n');
        absent.after.iter().for_each(|&number| show(out, number));
    }

    fn push_why(&self, out: &mut String, report: &Report) {
        out.push_str(&format!(
            "{:1$}Why: {2} [{3}]\n",
            "",
            self.width + 2,
            report.why,
            report.code
        ));
    }
}

fn push_name(out: &mut String, name: &Name) {
    for piece in &name.0 {
        match piece {
            Piece::Fixed(text) | Piece::Value(text) => push_printable(out, text),
            Piece::Unknown => out.push_str("{?}"),
        }
    }
}

pub fn marks(found: &Findings) -> String {
    let width = found.lines.to_string().len().max(NUMBER);
    let mut out = String::new();
    let lines = text::lines(found.text).zip(&found.learned.promises);
    for ((line, promise), number) in lines.zip(1u32..) {
        let mark = match promise {
            Promise::Rebuild => "rebuild",
            Promise::Notice => "notice",
            Promise::Vanish => "vanish",
        };
        out.push_str(&format!("{mark:<7} {number:>width$}  "));
        push_printable(&mut out, line);
        out.push('\n');
    }
    out
}

pub fn json(found: &Findings, name: &str, marks: bool) -> String {
    let Learned { reports, promises, vanish, span, ignored, .. } = &found.learned;
    let mut out = String::from(r#"{"schema":1,"file":"#);
    push_json(&mut out, name);
    out.push_str(&format!(r#","format":"log","lines":{}"#, found.lines));
    for (key, time) in [("from", span.as_ref().map(|x| &x.0)), ("to", span.as_ref().map(|x| &x.1))]
    {
        out.push_str(&format!(",\"{key}\":"));
        match time {
            Some(time) => push_json(&mut out, time),
            None => out.push_str("null"),
        }
    }
    let count = |of: Promise| promises.iter().filter(|promise| **promise == of).count();
    out.push_str(&format!(
        r#","audit":{{"one_line":{{"rebuild":{},"notice":{},"vanish":{}}},"vanish_kinds":"#,
        count(Promise::Rebuild),
        count(Promise::Notice),
        count(Promise::Vanish),
    ));
    push_list(&mut out, vanish, |out, kind| {
        out.push_str(&format!(r#"{{"code":"{}","text":"#, kind.code));
        push_json(out, &kind.text);
        out.push_str(&format!(r#","lines":{}}}"#, kind.lines));
    });
    out.push_str(r#","groups":"#);
    // The first grouping is the whole file.
    let tried = found.learned.groupings.iter().skip(1).zip(&found.learned.tried);
    let tried: Vec<_> = tried.filter(|(_, tried)| !tried.is_empty()).collect();
    push_list(&mut out, &tried, |out, (by, tried)| {
        let noticed = tried.iter().filter(|group| group.noticed).count();
        out.push_str(r#"{"by":"#);
        push_json(out, by.as_deref().unwrap_or_default());
        out.push_str(&format!(r#","tried":{},"noticed":{noticed}"#, tried.len()));
        if marks {
            out.push_str(r#","each":"#);
            push_list(out, tried, |out, group| {
                out.push_str(r#"{"lines":"#);
                push_list(out, &group.lines, |out, line| out.push_str(&(line + 1).to_string()));
                out.push_str(&format!(r#","noticed":{}}}"#, group.noticed));
            });
        }
        out.push('}');
    });
    out.push_str(&format!(r#"}},"missing":{},"reports":"#, found.missing()));
    push_list(&mut out, reports, push_report);
    out.push_str(r#","ignored":"#);
    push_list(&mut out, ignored, |out, (code, lines)| {
        out.push_str(&format!(r#"{{"code":"{code}","lines":{lines}}}"#));
    });
    if marks {
        out.push_str(r#","marks":""#);
        out.extend(promises.iter().map(|promise| match promise {
            Promise::Rebuild => 'r',
            Promise::Notice => 'n',
            Promise::Vanish => 'v',
        }));
        out.push_str(r#"","held_by":"#);
        out.push('[');
        for (line, more) in found.learned.more.iter().enumerate() {
            out.push_str(if line == 0 { r#"{"reasons":"# } else { r#",{"reasons":"# });
            push_list(&mut out, found.learned.reasons_of(line), |out, reason| {
                push_reason(out, reason, &found.learned);
            });
            out.push_str(&format!(r#","more":{more}}}"#));
        }
        out.push(']');
    }
    out.push('}');
    out
}

fn push_list<T>(out: &mut String, all: &[T], mut push: impl FnMut(&mut String, &T)) {
    out.push('[');
    for (at, one) in all.iter().enumerate() {
        out.push_str(if at == 0 { "" } else { "," });
        push(out, one);
    }
    out.push(']');
}

fn push_report(out: &mut String, report: &Report) {
    let label = if report.label == Label::Missing { "missing" } else { "unusual" };
    let Report { code, count, silent, held, of, absent, .. } = report;
    out.push_str(&format!(r#"{{"label":"{label}","code":"{code}","count":{count},"#));
    if let Some(ms) = silent {
        out.push_str(&format!(r#""silent_ms":{ms},"#));
    }
    out.push_str(r#""why":"#);
    push_json(out, &report.why);
    out.push_str(r#","because":"#);
    push_list(out, &report.because, |out, line| out.push_str(&line.to_string()));
    out.push_str(&format!(r#","held":{held},"of":{of},"absent":"#));
    push_list(out, absent, push_absent);
    out.push('}');
}

/// Why a line would be missed.
fn push_reason(out: &mut String, reason: &Reason, learned: &Learned) {
    out.push_str(&format!(r#"{{"rule":"{}","why":"#, reason.rule()));
    push_json(out, &learn::why(reason, None));
    out.push_str(r#","because":"#);
    push_list(out, &reason.because().collect::<Vec<u32>>(), |out, line| {
        out.push_str(&line.to_string());
    });
    out.push_str(&format!(r#","held":{},"of":{}"#, reason.held, reason.of));
    let kind = |kind: u32| learned.kinds.get(kind as usize);
    let by = learned.groupings[reason.grouping as usize].as_ref();
    for (key, text) in [("by", by), ("after", kind(reason.after)), ("before", kind(reason.before))]
    {
        out.push_str(&format!(",\"{key}\":"));
        match text {
            Some(text) => push_json(out, text),
            None => out.push_str("null"),
        }
    }
    out.push('}');
}

fn push_absent(out: &mut String, absent: &Absent) {
    out.push('{');
    push_json_name(out, &absent.name);
    if !absent.or.is_empty() {
        out.push_str(r#","or":"#);
        push_list(out, &absent.or, |out, name| {
            out.push('{');
            push_json_name(out, name);
            out.push('}');
        });
    }
    out.push_str(&format!(r#","place":[{},{}],"time":"#, absent.place.0, absent.place.1));
    match &absent.time {
        Some((from, to)) => push_list(out, &[from, to], |out, time| push_json(out, time)),
        None => out.push_str("null"),
    }
    if let Some((first, last)) = absent.numbers {
        out.push_str(&format!(r#","numbers":[{first},{last}]"#));
    }
    out.push_str(&format!(r#","likely":{}}}"#, absent.likely));
}

fn push_json_name(out: &mut String, name: &Name) {
    out.push_str(r#""text":"#);
    push_json(out, &name.text());
    out.push_str(r#","parts":"#);
    push_list(out, &name.0, |out, piece| {
        let (key, text) = match piece {
            Piece::Fixed(text) => ("fixed", text),
            Piece::Value(text) => ("value", text),
            Piece::Unknown => return out.push_str(r#"{"unknown":true}"#),
        };
        out.push_str(&format!(r#"{{"{key}":"#));
        push_json(out, &String::from_utf8_lossy(text));
        out.push('}');
    });
}

pub fn problem(problem: &Problem, name: &str) -> String {
    let name = printable(name.as_bytes());
    match *problem {
        Problem::Empty => format!("{name} is empty"),
        Problem::Binary { at } => {
            format!("{name} looks binary (zero byte at position {at}). Nothing was read.")
        }
        Problem::TooLong { limit } => {
            let limit = thousands(u64::from(limit));
            format!("{name} has more than {limit} lines. Split it by time and check each part.")
        }
    }
}

/// `2229` as `2,229`.
fn thousands(number: u64) -> String {
    let digits = number.to_string();
    let mut out = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

/// A JSON string. JSON is often printed in a terminal, so what is hostile there is escaped too.
fn push_json(out: &mut String, text: &str) {
    out.push('"');
    let is_plain = |byte: u8| matches!(byte, b' '..=b'~') && byte != b'"' && byte != b'\\';
    if text.bytes().all(is_plain) {
        // Nearly every text is.
        out.push_str(text);
        out.push('"');
        return;
    }
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            _ if text::is_hostile(c) => {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
            _ => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Options, examine};

    #[test]
    fn numbers_have_commas() {
        let shown = [0, 999, 1000, 2229, 100_000, u64::from(u32::MAX)].map(thousands);
        assert_eq!(shown, ["0", "999", "1,000", "2,229", "100,000", "4,294,967,295"]);
    }

    #[test]
    fn json_strings() {
        let quoted = |text| {
            let mut out = String::new();
            push_json(&mut out, text);
            out
        };
        assert_eq!(quoted("caf\u{e9}.log"), "\"caf\u{e9}.log\"");
        assert_eq!(quoted("a\"b\\c"), r#""a\"b\\c""#);
        assert_eq!(quoted("\n\t\x1b\x7f\u{9b}"), r#""\u000a\u0009\u001b\u007f\u009b""#);
        assert_eq!(quoted("\u{202e}\u{e0041}"), r#""\u202e\udb40\udc41""#);
    }

    #[test]
    fn the_columns_fit_the_largest_number() {
        let last = |lines: usize| {
            let file = "x\n".repeat(lines);
            let marks = examine(file.as_bytes(), &Options::default()).unwrap().marks();
            assert_eq!(marks.lines().map(str::len).max(), marks.lines().map(str::len).min());
            marks.lines().last().map(String::from)
        };
        assert_eq!(last(2).as_deref(), Some("vanish       2  x"));
        assert_eq!(last(999_999).as_deref(), Some("vanish  999999  x"));
        assert_eq!(last(1_000_000).as_deref(), Some("vanish  1000000  x"));
    }

    #[test]
    fn too_many_lines() {
        let expected =
            "big.log has more than 4,294,967,295 lines. Split it by time and check each part.";
        assert_eq!(Problem::TooLong { limit: u32::MAX }.message("big.log"), expected);
    }
}
