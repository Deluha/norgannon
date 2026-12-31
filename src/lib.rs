//! nor learns the habits of a log or CSV file and reports the lines that should exist and do not.
//!
//! Only the command line and the JSON are promised to stay as they are. This library may change
//! with any version.
#![no_std]
#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

extern crate alloc;

mod report;
mod text;

use alloc::string::String;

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

/// What nor found out about one file.
pub struct Findings {
    lines: u32,
}

pub fn examine(file: &[u8], options: &Options) -> Result<Findings, Problem> {
    let _ = (file, options);
    Ok(Findings { lines: 0 })
}

impl Findings {
    /// Lines labelled missing. More than 0 means exit code 1.
    pub fn missing(&self) -> u64 {
        0
    }

    pub fn json(&self, name: &str, marks: bool) -> String {
        let _ = (name, marks, self.lines);
        String::new()
    }
}
