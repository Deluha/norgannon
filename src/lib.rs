//! nor learns the habits of a log or CSV file and reports the lines that should exist and do not.
//!
//! Only the command line and the JSON are promised to stay as they are. This library may change
//! with any version.
#![no_std]
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

extern crate alloc;

mod audit;
mod groups;
mod hash;
mod kinds;
mod learn;
#[cfg_attr(not(feature = "like"), allow(dead_code))]
mod like;
pub mod name;
mod rebuild;
mod recount;
mod report;
mod rules;
mod screen;
mod settings;
mod sort;
mod table;
mod tell;
mod text;
mod time;
mod whole;
mod words;

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::OnceCell;

use learn::Learned;
use like::{Like, Lines};
pub use text::{from_utf16, is_utf16, printable};

/// A good run to learn from: a complete log of the same program.
pub struct Good<'a> {
    /// The name shown on the screen, as in "first at good-1.log:6".
    pub name: &'a str,
    pub bytes: &'a [u8],
}

#[derive(Clone, Copy, Default)]
pub struct Options<'a> {
    /// Good runs, already read. Without this feature the program is smaller: the page has no use for it.
    #[cfg(feature = "like")]
    pub like: &'a [Good<'a>],
    /// Codes of the reports to leave out.
    pub ignore: &'a [&'a str],
    /// Read a CSV as plain lines.
    pub lines: bool,
    /// Told from time to time how much of the work is behind, in percent.
    pub progress: Option<&'a dyn Fn(u32)>,
}

/// How to print something for a person.
#[derive(Clone, Copy)]
pub struct Look<'a> {
    /// The name of the file.
    pub name: &'a str,
    /// The start of a command that looks at the same file again, such as `nor app.log`.
    pub again: &'a str,
    /// Lines with text from the file are cut at this width, if there is one.
    pub width: Option<usize>,
    pub colour: bool,
}

/// Why a file cannot be examined.
#[derive(Debug, PartialEq, Eq)]
pub enum Problem {
    Empty,
    /// A zero byte, counted from the start of the file, which is position 0.
    Binary {
        at: u64,
    },
    /// More lines than nor can count.
    TooLong {
        limit: u32,
    },
    /// It shares hardly a line with the good runs, although they repeat each other.
    Unlike {
        percent: u32,
    },
    /// The fault lies with a good run, the first of which is 0.
    Good {
        at: usize,
        problem: Box<Problem>,
    },
}

impl Problem {
    /// The sentence shown to a person, starting with the name of the file. For a fault in a good run
    /// that is the name of the good run.
    pub fn message(&self, name: &str) -> String {
        report::problem(self, name)
    }

    /// The same problem, with the place in the file that the person has. If that was UTF-16, nor
    /// saw it converted.
    pub fn placed_in(self, file: &[u8]) -> Problem {
        match (self, text::zero_in_utf16(file)) {
            (Problem::Binary { .. }, Some(at)) => Problem::Binary { at },
            (problem, _) => problem,
        }
    }
}

/// What nor found out about one file.
pub struct Findings<'a> {
    text: &'a [u8],
    lines: u32,
    /// What was learned from the file itself, or from good runs that do not repeat each other.
    learned: Learned,
    /// Only if it was compared with good runs.
    like: Option<Like>,
    /// Only if it is a CSV, read as a table.
    table: Option<table::Sheet>,
    /// Made when the first line is asked for.
    index: OnceCell<text::Index>,
}

/// What stands on a line of a CSV.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Header,
    /// A row, also one that could not be read. In a log every line is one.
    Row,
    /// Nothing that belongs to the table: a blank line, or a note above the header.
    Nothing,
}

pub fn examine<'a>(file: &'a [u8], options: &Options) -> Result<Findings<'a>, Problem> {
    examine_with_seed(file, options, 0)
}

/// Only for a test. The seed changes the order in which equal things are stored, and must never
/// change the answer.
#[doc(hidden)]
pub fn examine_with_seed<'a>(
    file: &'a [u8],
    options: &Options,
    seed: u64,
) -> Result<Findings<'a>, Problem> {
    let text = text::open(file)?;
    let lines = text::count(text, u32::MAX)?;
    let done = |percent| {
        if let Some(progress) = options.progress {
            progress(percent);
        }
    };
    let seed = hash::Seed(seed);
    #[cfg(feature = "like")]
    if !options.like.is_empty() {
        return compare(text, lines, options, &done, seed);
    }
    let table =
        if options.lines { None } else { table::examine(text, lines, options.ignore, &done, seed) };
    let learned = match table {
        Some(_) => Learned::default(),
        None => learn::learn(text, lines, options.ignore, &done, seed),
    };
    Ok(Findings { text, lines, learned, like: None, table, index: OnceCell::new() })
}

/// The same with good runs to learn from.
#[cfg(feature = "like")]
fn compare<'a>(
    text: &'a [u8],
    lines: u32,
    options: &Options,
    done: &dyn Fn(u32),
    seed: hash::Seed,
) -> Result<Findings<'a>, Problem> {
    let like = like::compare(text, options.like, options.ignore, done, seed)?;
    let learned = match &like.lines {
        Some(_) => Learned::default(),
        None => learn::with_habits_of(options.like, text, options.ignore, done, seed)?,
    };
    let learned = Learned { span: learn::span_of(text), ..learned };
    Ok(Findings { text, lines, learned, like: Some(like), table: None, index: OnceCell::new() })
}

/// Only for a test, which compares our reader with the `csv` crate. Where each record of a CSV
/// begins and ends, in bytes, and its cells.
#[doc(hidden)]
pub fn records(text: &[u8], separator: u8) -> Vec<(usize, usize, Vec<Vec<u8>>)> {
    let mut reader = table::read::Reader::new(text, separator);
    let (mut cells, mut out) = (Vec::new(), Vec::new());
    while let Some(span) = reader.next(&mut cells) {
        out.push((span.from, span.to, cells.iter().map(|cell| cell.text.to_vec()).collect()));
    }
    out
}

impl Findings<'_> {
    /// What came of comparing with good runs, if there were any.
    fn like(&self) -> Option<&Like> {
        // Without the feature there never are. Said like this, the compiler leaves out the rest.
        if cfg!(feature = "like") { self.like.as_ref() } else { None }
    }

    /// What came of comparing lines, if that made sense.
    fn compared(&self) -> Option<(&Like, &Lines)> {
        let like = self.like()?;
        Some((like, like.lines.as_ref()?))
    }

    /// For each line, what nor would say if it were gone.
    fn promises(&self) -> &[audit::Promise] {
        if let Some(sheet) = &self.table {
            return &sheet.promises;
        }
        self.compared().map_or(&self.learned.promises, |(_, lines)| &lines.promises)
    }

    /// Lines labelled missing. More than 0 means exit code 1.
    pub fn missing(&self) -> u64 {
        if let Some(sheet) = &self.table {
            return sheet.missing();
        }
        match self.compared() {
            // One good run cannot tell always from once.
            Some((like, lines)) if like.runs > 1 => lines.missing() + lines.stopped(),
            Some(_) => 0,
            None => self.learned.missing(),
        }
    }

    /// Whether some kind of line in this file has this code, which was to be ignored. If not,
    /// ignoring it did nothing.
    pub fn ignored(&self, code: &str) -> bool {
        if let Some(sheet) = &self.table {
            return sheet.ignored.iter().any(|(known, ..)| known == code);
        }
        match self.compared() {
            Some((_, lines)) => lines.ignored.iter().any(|(known, _)| known == code),
            None => self.learned.ignored.iter().any(|(known, ..)| known == code),
        }
    }

    /// The report for a person.
    pub fn screen(&self, look: &Look) -> String {
        screen::screen(self, look)
    }

    /// The evidence behind the report with this code, or `None` if no report has it.
    pub fn why(&self, code: &str, look: &Look) -> Option<String> {
        screen::why(self, code, look)
    }

    /// Every line of the file with its promise and its number.
    pub fn marks(&self, look: &Look) -> String {
        screen::marks(self, look)
    }

    /// One JSON object on one line. With `marks` it also has the promise for every line.
    pub fn json(&self, name: &str, marks: bool) -> String {
        report::json(self, name, marks)
    }
    /// One letter for each line: r for rebuild, n for notice, v for vanish. The same as in the JSON.
    pub fn letters(&self) -> String {
        report::letters(self.promises()).collect()
    }

    /// What holds this line, as it stands in the JSON with marks. Lines are counted from 1. `None`
    /// if the JSON would not say.
    pub fn held_by(&self, line: u32) -> Option<String> {
        report::held_by(self, line)
    }

    /// Only for a test: how often a rule was asked. 0 for a table.
    #[doc(hidden)]
    pub fn asked(&self) -> u64 {
        self.learned.asked
    }

    /// The line with this number, counted from 1, safe to print.
    pub fn line(&self, number: u32) -> Option<String> {
        let index = self.index.get_or_init(|| text::Index::new(self.text));
        index.line(self.text, number).map(printable)
    }

    /// The first and the last line of what this line belongs to: in a table the record, in a log
    /// the line alone.
    pub fn record(&self, line: u32) -> (u32, u32, Part) {
        let Some(sheet) = &self.table else { return (line, line, Part::Row) };
        if let Some((first, last, part)) = sheet.record(line).filter(|_| line <= self.lines) {
            return (first, last.min(self.lines), part);
        }
        let index = self.index.get_or_init(|| text::Index::new(self.text));
        let text = index.line(self.text, line).unwrap_or_default();
        let is_blank = text.iter().all(|&byte| byte == b'\r');
        (line, line, if is_blank { Part::Nothing } else { Part::Row })
    }
}
