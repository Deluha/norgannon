//! The screen and the JSON.

use alloc::format;
use alloc::string::{String, ToString};

use crate::text::{self, printable, push_printable};
use crate::{Findings, Problem};

/// Line numbers are at least this wide, so that they stand in one column in most files.
const NUMBER: usize = 6;

pub fn screen(found: &Findings, name: &str) -> String {
    let unit = if found.lines == 1 { "line" } else { "lines" };
    format!("{}  {} {unit}\n", printable(name.as_bytes()), thousands(found.lines))
}

pub fn marks(found: &Findings) -> String {
    let width = found.lines.to_string().len().max(NUMBER);
    let mut out = String::new();
    for (line, number) in text::lines(found.text).zip(1u32..) {
        out.push_str(&format!("{:<7} {number:>width$}  ", "vanish"));
        push_printable(&mut out, line);
        out.push('\n');
    }
    out
}

pub fn json(found: &Findings, name: &str, marks: bool) -> String {
    let lines = found.lines;
    let mut out = String::from(r#"{"schema":1,"file":"#);
    push_json(&mut out, name);
    out.push_str(&format!(
        concat!(
            r#","format":"log","lines":{},"from":null,"to":null,"#,
            r#""audit":{{"one_line":{{"rebuild":0,"notice":0,"vanish":{}}},"#,
            r#""vanish_kinds":[],"groups":[]}},"missing":{},"reports":[],"ignored":[]"#,
        ),
        lines,
        lines,
        found.missing(),
    ));
    if marks {
        out.push_str(r#","marks":""#);
        out.extend((0..lines).map(|_| 'v'));
        out.push_str(r#"","held_by":["#);
        for line in 0..lines {
            out.push_str(if line == 0 { "" } else { "," });
            out.push_str(r#"{"reasons":[],"more":0}"#);
        }
        out.push(']');
    }
    out.push('}');
    out
}

pub fn problem(problem: &Problem, name: &str) -> String {
    let name = printable(name.as_bytes());
    match *problem {
        Problem::Empty => format!("{name} is empty"),
        Problem::Binary { at } => {
            format!("{name} looks binary (zero byte at position {at}). Nothing was read.")
        }
        Problem::TooLong { limit } => {
            let limit = thousands(limit);
            format!("{name} has more than {limit} lines. Split it by time and check each part.")
        }
    }
}

/// `2229` as `2,229`.
fn thousands(number: u32) -> String {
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
        let shown = [0, 999, 1000, 2229, 100_000, u32::MAX].map(thousands);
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
