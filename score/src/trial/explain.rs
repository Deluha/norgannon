//! `cargo score --line FILE:N`: one deletion in plain words.

use super::{Entry, Intact, Rule, readable};
use crate::engine::Label;
use std::fmt::Write;

impl Intact<'_> {
    /// What was deleted, what the engine then said, and why each report counted or not.
    pub fn explain(&self, i: usize) -> Result<String, String> {
        let shown = self.without(&[i])?;
        let fresh = self.fresh(&shown);
        let one = self.judge(i, &shown, &fresh);
        let promise = match one.mark {
            b'r' => "rebuild",
            b'n' => "notice",
            _ => "vanish",
        };
        let mut out = format!("Deleted: line {}, marked {promise}\n", i + 1);
        out += &format!("  {}\n", safe(&readable(self.raw[i])));
        if !self.is_judged(i) {
            out += "  This line holds no whole row of the table, so its loss is not counted.\n";
        }
        let (first, last) = self.runs[i];
        if first < last {
            let _ =
                writeln!(out, "  Lines {first} to {last} are equal, so any place there will do.");
        }

        let new = fresh.iter().filter(|new| **new).count();
        let _ = writeln!(out, "\nNew reports: {new}");
        for (entry, _) in shown.iter().zip(&fresh).filter(|x| *x.1) {
            out += &self.describe(entry, &self.verdict(entry, i));
        }
        let _ = writeln!(out, "\nReports the untouched file has as well: {}", shown.len() - new);
        // Of these, only the ones that would have named the line need a word.
        let old =
            shown.iter().zip(&fresh).filter(|(entry, new)| !**new && entry.label != Label::Edge);
        for (entry, _) in old.filter(|(entry, _)| self.names(entry, i).is_some()) {
            let reason = because("Does not count, though it fits", Rule::Old);
            out += &self.describe(entry, &reason);
        }

        let mut words = vec![match (one.noticed, one.mentioned) {
            (true, _) => "noticed",
            (_, true) => "mentioned, not noticed",
            _ => "not noticed",
        }];
        for (is, word) in [
            (one.noticed && one.close, "close"),
            (one.noticed && !one.close, "not close"),
            (one.rebuilt, "rebuilt"),
            (one.wrong, "with a wrong word"),
            (one.first, "first on the screen"),
            (one.only_wrong, "answered only by a wrong report"),
            (one.broken, "PROMISE BROKEN"),
        ] {
            words.extend(is.then_some(word));
        }
        let _ = writeln!(out, "\nResult: {}", words.join(", "));
        let _ = writeln!(
            out,
            "Extra lines called missing: {}. Other lines these reports would fit: {} of {}",
            one.extra,
            one.placebo,
            super::PLACEBOS
        );
        Ok(out)
    }

    fn describe(&self, entry: &Entry, verdict: &str) -> String {
        let label = match entry.label {
            Label::Missing => "missing",
            Label::Unusual => "unusual",
            Label::Edge => "edge",
        };
        let from = match entry.place.0 {
            0 => "the start".into(),
            line => format!("line {line}"),
        };
        let to = match entry.place.1 {
            line if line > self.len() => "the end".into(),
            line => format!("line {line}"),
        };
        let mut out = format!("  {label}, between {from} and {to}");
        if let Some((first, last)) = entry.absent.numbers {
            let _ = write!(out, ", numbers {first} to {last}");
        }
        if let Some((steps, until)) = entry.absent.row.as_ref().and_then(|row| row.stretch.as_ref())
        {
            let _ = write!(out, ", {steps} steps until {}", safe(until));
        }
        let _ = writeln!(out, "\n    ?  {}", safe(&entry.absent.name.text));
        for name in &entry.absent.or {
            let _ = writeln!(out, "   or  {}", safe(&name.text));
        }
        let _ = writeln!(out, "    {verdict}");
        out
    }

    fn verdict(&self, entry: &Entry, i: usize) -> String {
        let no = match entry.label {
            Label::Missing => "Extra",
            Label::Unusual | Label::Edge => "Does not count",
        };
        if entry.label == Label::Edge {
            return because(no, Rule::Edge);
        }
        let fit = match self.fit(entry, i) {
            Ok(fit) => fit,
            Err(rule) => return because(no, rule),
        };
        if !self.any_place(fit) && !self.holds(entry.place, i) {
            return because(&format!("{no}, though the words fit"), Rule::Place);
        }
        if entry.label == Label::Unusual {
            return because("Counts as mentioned, not as noticed", Rule::Missing);
        }
        let words = if self.sheet.is_some() { "cells" } else { "words" };
        let mut notes = vec![];
        if !self.any_place(fit) && !self.is_close(entry) {
            notes.push(format!("Not close: {} lines wide.", entry.width));
        }
        if fit.wrong > 0 {
            notes.push(format!("Wrong {words}: {}.", fit.wrong));
        }
        if fit.unknown > 0 {
            notes.push(format!("Not known: {}.", fit.unknown));
        }
        if fit.names > 1 {
            notes.push(format!("Offers {} names, so it is not rebuilt.", fit.names));
        }
        if !fit.keyed {
            notes.push("It knows no key, so it is not rebuilt.".into());
        }
        if self.is_rebuilt(fit, i) {
            let right = match (&self.sheet, fit.unknown) {
                (None, _) => "Every word is right.",
                (_, 0) => "Every cell is right.",
                _ => "The key and the step are right.",
            };
            notes.push(right.into());
        }
        format!("Counts as noticed. {}", notes.join(" "))
    }
}

fn because(verdict: &str, rule: Rule) -> String {
    format!("{verdict}: {}.", rule.words())
}

/// File contents are hostile: shows what could move the cursor or turn the text around as a code.
pub fn safe(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        let hidden = matches!(c, '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}' | '\u{feff}');
        if c.is_control() || hidden {
            out.extend(c.escape_unicode());
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn hostile_text_is_shown_as_codes() {
        assert_eq!(super::safe("a\x1b[2Jb\u{202e}c\r"), "a\\u{1b}[2Jb\\u{202e}c\\u{d}");
    }
}
