//! The JSON for a table. docs/command.md section 9.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::Findings;
use crate::screen::why_lost;
use crate::table::Sheet;
use crate::table::tell::{Entry, Finding, Shape, Summary};

use super::{push_each, push_json, push_list, push_marks};

pub fn json(found: &Findings, sheet: &Sheet, name: &str, marks: bool) -> String {
    let mut out = String::from(r#"{"schema":1,"file":"#);
    push_json(&mut out, name);
    out.push_str(&format!(r#","format":"csv","lines":{},"from":"#, found.lines));
    let span = sheet.shape.grid.as_ref().and_then(|grid| grid.span.as_ref());
    push_or_null(&mut out, span.map(|span| &span.0));
    out.push_str(r#","to":"#);
    push_or_null(&mut out, span.map(|span| &span.1));
    let [rebuild, notice, vanish] = sheet.counts;
    out.push_str(&format!(
        r#","audit":{{"one_line":{{"rebuild":{rebuild},"notice":{notice},"vanish":{vanish}}},"vanish_kinds":[],"groups":"#
    ));
    push_list(&mut out, &sheet.groupings, |out, group| {
        let noticed = group.tried.iter().filter(|tried| tried.noticed).count();
        out.push_str(r#"{"by":"#);
        push_json(out, &group.by);
        out.push_str(&format!(r#","tried":{},"noticed":{noticed}"#, group.tried.len()));
        if marks {
            push_each(out, &group.tried);
        }
        out.push('}');
    });
    out.push_str(&format!(r#"}},"missing":{},"reports":"#, sheet.missing()));
    push_list(&mut out, &sheet.findings, |out, finding| push_finding(out, finding, &sheet.shape));
    out.push_str(r#","ignored":"#);
    push_list(&mut out, &sheet.ignored, |out, (code, rows, _)| {
        out.push_str(&format!(r#"{{"code":"{code}","lines":{rows}}}"#));
    });
    push_table(&mut out, sheet);
    if marks {
        push_marks(&mut out, &sheet.promises);
    }
    out.push('}');
    out
}

fn push_or_null(out: &mut String, text: Option<&String>) {
    match text {
        Some(text) => push_json(out, text),
        None => out.push_str("null"),
    }
}

fn push_texts(out: &mut String, all: &[String]) {
    push_list(out, all, |out, text| push_json(out, text));
}

fn push_table(out: &mut String, sheet: &Sheet) {
    let shape = &sheet.shape;
    out.push_str(r#","table":{"columns":"#);
    push_texts(out, &shape.columns);
    out.push_str(r#","header":true,"separator":"#);
    push_json(out, &char::from(shape.separator).to_string());
    out.push_str(&format!(r#","rows":{},"not_read":"#, shape.rows));
    push_list(out, &shape.unread, |out, (first, _)| out.push_str(&first.to_string()));
    out.push_str(r#","vanish":"#);
    push_list(out, &sheet.fates, |out, &(fate, rows)| {
        out.push_str(r#"{"why":"#);
        push_json(out, &why_lost(fate, sheet));
        out.push_str(&format!(r#","rows":{rows}}}"#));
    });
    out.push_str(r#","grid":"#);
    let Some(grid) = &shape.grid else {
        return out.push_str("null}");
    };
    let Summary { key_names, step_name, every, one_row, keys, steps, .. } = grid;
    out.push_str(r#"{"key":"#);
    push_texts(out, key_names);
    out.push_str(r#","step":"#);
    push_json(out, step_name);
    out.push_str(r#","every":"#);
    push_or_null(out, every.map(String::from).as_ref());
    out.push_str(&format!(r#","one_row":{one_row},"keys":{keys},"steps":{steps},"not_judged":"#));
    push_texts(out, &grid.irregular);
    out.push_str(r#","stopped":"#);
    push_list(out, &grid.stopped, |out, (key, last)| {
        out.push_str(r#"{"key":"#);
        push_json(out, key);
        out.push_str(r#","last":"#);
        push_json(out, last);
        out.push('}');
    });
    out.push_str("}}");
}

fn push_finding(out: &mut String, finding: &Finding, shape: &Shape) {
    let label = if finding.is_missing { "missing" } else { "unusual" };
    let Finding { code, count, held, of, why, .. } = finding;
    out.push_str(&format!(r#"{{"label":"{label}","code":"{code}","count":{count},"by":"#));
    push_list(out, &finding.by, |out, column| out.push_str(&(column + 1).to_string()));
    out.push_str(r#","why":"#);
    push_json(out, why);
    out.push_str(r#","because":"#);
    let because: Vec<u32> = finding.shown.into_iter().filter(|&line| line > 0).collect();
    push_list(out, &because, |out, line| out.push_str(&line.to_string()));
    out.push_str(&format!(r#","held":{held},"of":{of},"absent":"#));
    push_list(out, &finding.entries, |out, entry| push_entry(out, entry, shape.separator));
    out.push('}');
}

fn push_entry(out: &mut String, entry: &Entry, separator: u8) {
    // The pieces of the line: what is claimed, and what stands around it.
    let mut pieces: Vec<(&str, String)> = Vec::new();
    let fixed = |pieces: &mut Vec<(&str, String)>, text: String| match pieces.last_mut() {
        Some(("fixed", before)) => before.push_str(&text),
        _ => pieces.push(("fixed", text)),
    };
    for (at, cell) in entry.cells.iter().enumerate() {
        if at > 0 {
            fixed(&mut pieces, char::from(separator).into());
        }
        let Some([raw, _]) = cell else {
            pieces.push(("unknown", String::new()));
            continue;
        };
        let inner = raw.strip_prefix(b"\"").and_then(|raw| raw.strip_suffix(b"\""));
        let inner = inner.filter(|_| raw.len() > 1);
        if inner.is_some() {
            fixed(&mut pieces, "\"".into());
        }
        pieces.push(("value", String::from_utf8_lossy(inner.unwrap_or(raw)).into_owned()));
        if inner.is_some() {
            fixed(&mut pieces, "\"".into());
        }
    }
    let text =
        |(key, text): &(&str, String)| if *key == "unknown" { "{?}".into() } else { text.clone() };
    out.push_str(r#"{"text":"#);
    push_json(out, &pieces.iter().map(text).collect::<String>());
    out.push_str(r#","parts":"#);
    push_list(out, &pieces, |out, (key, text)| match *key {
        "unknown" => out.push_str(r#"{"unknown":true}"#),
        key => {
            out.push_str(&format!(r#"{{"{key}":"#));
            push_json(out, text);
            out.push('}');
        }
    });
    out.push_str(r#","cells":"#);
    push_list(out, &entry.cells, |out, cell| match cell {
        Some([_, text]) => push_json(out, &String::from_utf8_lossy(text)),
        None => out.push_str("null"),
    });
    let (from, to) = entry.place;
    out.push_str(&format!(r#","place":[{from},{to}],"time":null,"likely":{from}"#));
    if let Some((steps, until)) = &entry.stretch {
        out.push_str(&format!(r#","steps":{steps},"until":"#));
        push_json(out, until);
    }
    out.push('}');
}
