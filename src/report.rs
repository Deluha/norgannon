//! The JSON, and the messages about files that cannot be examined.

mod table;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::audit::Promise;
use crate::learn::Learned;
use crate::like::{Change, Form, Like, Lines, Missing};
use crate::rules::Label;
use crate::tell::{self, Absent, Name, Piece, Reason, Report, thousands};
use crate::text::{self, printable};
use crate::whole::Tried;
use crate::{Findings, Problem};

pub fn json(found: &Findings, name: &str, marks: bool) -> String {
    if let Some(sheet) = &found.table {
        return table::json(found, sheet, name, marks);
    }
    let Learned { reports, vanish, span, ignored, .. } = &found.learned;
    let promises = found.promises();
    let mut out = String::from(r#"{"schema":1,"file":"#);
    push_json(&mut out, name);
    out.push_str(&format!(r#","format":"log","lines":{}"#, found.lines));
    for (key, time) in
        [("from", span.as_ref().map(|x| &x.0.text)), ("to", span.as_ref().map(|x| &x.1.text))]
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
        out.push_str(&format!(r#","lines":{},"of":{}}}"#, kind.lines, kind.of));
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
            push_each(out, tried);
        }
        out.push('}');
    });
    out.push_str(&format!(r#"}},"missing":{},"reports":"#, found.missing()));
    match found.compared() {
        Some((like, lines)) => push_missing(&mut out, like, lines),
        None => push_list(&mut out, reports, push_report),
    }
    out.push_str(r#","ignored":"#);
    let ignored: Vec<(&String, u64)> = match found.compared() {
        Some((_, lines)) => lines.ignored.iter().map(|x| (&x.0, x.1)).collect(),
        None => ignored.iter().map(|x| (&x.0, x.1)).collect(),
    };
    push_list(&mut out, &ignored, |out, (code, lines)| {
        out.push_str(&format!(r#"{{"code":"{code}","lines":{lines}}}"#));
    });
    if let Some(like) = found.like() {
        push_like(&mut out, like);
    }
    if marks {
        push_marks(&mut out, promises);
    }
    if marks && found.like().is_none() {
        out.push_str(r#","held_by":["#);
        for line in 0..found.learned.more.len() {
            out.push_str(if line == 0 { "" } else { "," });
            push_held_by(&mut out, &found.learned, line);
        }
        out.push(']');
    }
    out.push('}');
    out
}

/// What holds one line, which is counted from 1, if the JSON of this file says it.
pub fn held_by(found: &Findings, line: u32) -> Option<String> {
    if found.table.is_some() || found.like().is_some() {
        return None;
    }
    let line = (line as usize).checked_sub(1).filter(|&line| line < found.learned.more.len())?;
    let mut out = String::new();
    push_held_by(&mut out, &found.learned, line);
    Some(out)
}

/// What holds one line, which is counted from 0.
fn push_held_by(out: &mut String, learned: &Learned, line: usize) {
    out.push_str(r#"{"reasons":"#);
    push_list(out, &learned.reasons_of(line), |out, reason| push_reason(out, reason, learned));
    out.push_str(&format!(r#","more":{}}}"#, u32::from(learned.more[line])));
}

/// Every group that was tried.
fn push_each(out: &mut String, tried: &[Tried]) {
    out.push_str(r#","each":"#);
    push_list(out, tried, |out, group| {
        out.push_str(r#"{"lines":"#);
        push_list(out, &group.lines, |out, line| out.push_str(&(line + 1).to_string()));
        out.push_str(&format!(r#","noticed":{}}}"#, group.noticed));
    });
}

/// One letter for each line.
pub fn letters(promises: &[Promise]) -> impl Iterator<Item = char> {
    promises.iter().map(|promise| match promise {
        Promise::Rebuild => 'r',
        Promise::Notice => 'n',
        Promise::Vanish => 'v',
    })
}

fn push_marks(out: &mut String, promises: &[Promise]) {
    out.push_str(r#","marks":""#);
    out.extend(letters(promises));
    out.push('"');
}

/// What was compared, and how.
fn push_like(out: &mut String, like: &Like) {
    let (runs, percent) = (like.runs, like.shared.percent());
    out.push_str(&format!(r#","like":{{"runs":{runs},"shared_percent":{percent},"by":"#));
    match &like.lines {
        None => out.push_str(r#""habits""#),
        Some(lines) => {
            let Lines { places, required, changed, .. } = lines;
            let stopped = lines.stopped();
            out.push_str(&format!(
                r#""lines","places":{places},"required":{required},"stopped_early":{stopped},"changed":"#
            ));
            push_list(out, changed, |out, Change { from, to, .. }| {
                for (key, text) in [("{\"from\":", from), (",\"to\":", to)] {
                    out.push_str(key);
                    push_json(out, &String::from_utf8_lossy(text));
                }
                out.push('}');
            });
        }
    }
    out.push('}');
}

/// One report for each place where something is missing, and one for the end of a run that stopped.
fn push_missing(out: &mut String, like: &Like, lines: &Lines) {
    let all: Vec<&Missing> = lines.found.iter().chain(&lines.stopped).collect();
    let label = if like.runs > 1 { "missing" } else { "unusual" };
    push_list(out, &all, |out, missing| {
        let code = missing.code.as_ref().map_or("null".into(), |code| format!("\"{code}\""));
        let (count, runs) = (missing.lines.len(), like.runs);
        out.push_str(&format!(r#"{{"label":"{label}","code":{code},"count":{count},"why":"#));
        push_json(out, &missing.why(like));
        out.push_str(&format!(
            r#","because":[],"held":{runs},"of":{runs},"stopped_early":{},"absent":"#,
            missing.form == Form::Stopped
        ));
        let (lo, hi) = missing.place;
        push_list(out, &missing.lines, |out, absent| {
            out.push('{');
            push_json_name(out, &absent.name);
            out.push_str(&format!(
                r#","place":[{lo},{hi}],"time":null,"likely":{lo},"is_gone":{},"at":"#,
                absent.is_gone
            ));
            push_list(out, &absent.at, |out, line| match line {
                0 => out.push_str("null"),
                line => out.push_str(&line.to_string()),
            });
            out.push('}');
        });
        out.push('}');
    });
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
    let label = match report.label {
        Label::Missing => "missing",
        Label::Unusual => "unusual",
        Label::Edge => "edge",
    };
    let Report { code, count, silent, absent, .. } = report;
    out.push_str(&format!(r#"{{"label":"{label}","code":"{code}","count":{count},"#));
    if let Some(ms) = silent {
        out.push_str(&format!(r#""silent_ms":{ms},"#));
    }
    out.push_str(r#""why":"#);
    let Absent { why, remark, reason, .. } = &absent[0];
    match remark {
        Some(remark) => push_json(out, &format!("{why} {remark}")),
        None => push_json(out, why),
    }
    out.push_str(r#","because":"#);
    push_because(out, reason);
    out.push_str(&format!(r#","held":{},"of":{},"absent":"#, reason.held, reason.of));
    push_list(out, absent, push_absent);
    out.push('}');
}

/// The lines that a reason rests on.
fn push_because(out: &mut String, reason: &Reason) {
    push_list(out, &reason.because().collect::<Vec<u32>>(), |out, line| {
        out.push_str(&line.to_string());
    });
}

/// Why a line would be missed.
fn push_reason(out: &mut String, reason: &Reason, learned: &Learned) {
    out.push_str(&format!(r#"{{"rule":"{}","why":"#, reason.rule()));
    push_json(out, &tell::why(reason, &learned.groupings, None));
    out.push_str(r#","because":"#);
    push_because(out, reason);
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
        Some((from, to)) => push_list(out, &[from, to], |out, time| push_json(out, &time.text)),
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
    push_list(out, &name.pieces, |out, piece| {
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
        Problem::Unlike { percent } => format!(
            "{name} shares only {percent}% of its lines with the good runs. \
             It looks like a log of something else."
        ),
        Problem::Good { ref problem, .. } => problem.message(&name),
    }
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
    fn too_many_lines() {
        let expected =
            "big.log has more than 4,294,967,295 lines. Split it by time and check each part.";
        assert_eq!(Problem::TooLong { limit: u32::MAX }.message("big.log"), expected);
    }
}
