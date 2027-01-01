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
mod rebuild;
mod recount;
mod report;
mod rules;
mod settings;
mod text;
mod time;
mod whole;
mod words;

use alloc::string::String;

use learn::Learned;
pub use text::printable;

/// A good run to learn from: a complete log of the same program.
pub struct Good<'a> {
    /// The name shown on the screen, as in "first at good-1.log:6".
    pub name: &'a str,
    pub bytes: &'a [u8],
}

#[derive(Default)]
pub struct Options<'a> {
    /// Good runs, already read.
    pub like: &'a [Good<'a>],
    /// Codes of the reports to leave out.
    pub ignore: &'a [&'a str],
    /// Read a CSV as plain lines.
    pub lines: bool,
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
}

impl Problem {
    /// The sentence shown to a person, starting with the name of the file.
    pub fn message(&self, name: &str) -> String {
        report::problem(self, name)
    }
}

/// What nor found out about one file.
pub struct Findings<'a> {
    text: &'a [u8],
    lines: u32,
    learned: Learned,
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
    let learned = learn::learn(text, options.ignore, hash::Seed(seed));
    Ok(Findings { text, lines, learned })
}

impl Findings<'_> {
    /// Lines labelled missing. More than 0 means exit code 1.
    pub fn missing(&self) -> u64 {
        self.learned.missing()
    }

    /// Whether some kind of line in this file has this code, which was to be ignored. If not,
    /// ignoring it did nothing.
    pub fn ignored(&self, code: &str) -> bool {
        self.learned.ignored.iter().any(|(known, _)| known == code)
    }

    /// The report for a person. Lines are cut at `width`, if there is one.
    pub fn screen(&self, name: &str, width: Option<usize>, colour: bool) -> String {
        // The first line is short and has no colour.
        let _ = (width, colour);
        report::screen(self, name)
    }

    /// The evidence behind the report with this code, or `None` if no report has it.
    pub fn why(&self, code: &str) -> Option<String> {
        report::why(self, code)
    }

    /// Every line of the file with its promise and its number.
    pub fn marks(&self) -> String {
        report::marks(self)
    }

    /// One JSON object on one line. With `marks` it also has the promise for every line.
    pub fn json(&self, name: &str, marks: bool) -> String {
        report::json(self, name, marks)
    }
}
