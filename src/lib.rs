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
mod screen;
mod settings;
mod tell;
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

#[derive(Clone, Copy, Default)]
pub struct Options<'a> {
    /// Good runs, already read.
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
    let done = |percent| {
        if let Some(progress) = options.progress {
            progress(percent);
        }
    };
    let learned = learn::learn(text, lines, options.ignore, &done, hash::Seed(seed));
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
        self.learned.ignored.iter().any(|(known, ..)| known == code)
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
}
