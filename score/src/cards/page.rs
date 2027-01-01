//! What a card looks like. Nothing in here knows where a card comes from, so nothing in here can
//! give it away.

use crate::trial::safe;
use std::fmt::Write;
use std::ops::Range;

/// Lines shown before the gap, and after it.
pub const AROUND: usize = 40;
/// Of a wide place, this many lines are shown at each of its ends.
const INSIDE: usize = 20;

/// `place` is as in nor's JSON: the line belongs below the first number and above the second.
/// `lines` are those of the text, already safe to print.
pub fn card(
    number: usize,
    text: &str,
    names: &[String],
    (from, to): (usize, usize),
    lines: &[String],
) -> String {
    let end = lines.len() + 1;
    let place = match (from, to) {
        (0, to) if to == end => "somewhere in the whole text".into(),
        (0, to) => format!("somewhere above line {to}"),
        (from, to) if to == end => format!("somewhere below line {from}"),
        (from, to) => format!("somewhere between lines {from} and {to}"),
    };
    let mut out =
        format!("Card {number:03}\nText {text}\n\nProposed: a line is absent, {place}\n\n");
    for (at, name) in names.iter().enumerate() {
        let _ = writeln!(out, "{}  {}", if at == 0 { " ?" } else { "or" }, safe(name));
    }
    out.push('\n');

    let digits = end.to_string().len();
    let show = |out: &mut String, mark: char, range: Range<usize>| {
        for line in range.filter(|&line| line > 0 && line < end) {
            let _ = writeln!(out, "{mark} {line:digits$}  {}", lines[line - 1]);
        }
    };
    show(&mut out, ' ', (from + 1).saturating_sub(AROUND)..from + 1);
    out += "--- below here\n";
    let hidden = (to - from - 1).saturating_sub(2 * INSIDE);
    if hidden == 0 {
        show(&mut out, '|', from + 1..to);
    } else {
        show(&mut out, '|', from + 1..from + 1 + INSIDE);
        let _ = writeln!(out, "|  {hidden} lines are left out here. The text has them");
        show(&mut out, '|', to - INSIDE..to);
    }
    out += "--- above here\n";
    show(&mut out, ' ', to..to + AROUND);
    out
}

/// A name for the copy of a file, which is not taken yet.
pub fn file_name<'a>(row: &str, taken: impl Iterator<Item = &'a str> + Clone) -> String {
    let name = std::path::Path::new(row).file_name().unwrap_or_default().to_string_lossy();
    let plain = |c: char| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' };
    let name: String = name.chars().map(plain).collect();
    let name = name.strip_suffix(".log").unwrap_or(&name);
    let mut names = std::iter::once(format!("{name}.log"))
        .chain((2..).map(|number| format!("{name}-{number}.log")));
    let free = |name: &String| taken.clone().all(|other| !other.eq_ignore_ascii_case(name));
    names.find(free).expect("there is always another number")
}
