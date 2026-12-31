//! The files nor is measured on. docs/scoreboard.md section 5 says what each one tests.

use regex::Regex;

/// One log, and what is known about it that nor is not told.
pub struct Sample {
    /// Such as `OpenSSH`, or `small/chain-12`.
    pub name: String,
    pub bytes: Vec<u8>,
    pub time: Time,
    /// The kind of each line, as LogHub or our own generator names it.
    pub labels: Option<Vec<String>>,
    /// Whether some habit could protect the line, where the generator knows. Else `None`.
    pub protectable: Option<Vec<bool>>,
}

/// How this file writes the time. The scorer never uses nor's own reader.
#[derive(Clone)]
pub struct Time(pub Option<Regex>);

impl Time {
    /// The line without its time and without one space after it.
    pub fn cut(&self, line: &str) -> String {
        let Some(found) = self.0.as_ref().and_then(|pattern| pattern.find(line)) else {
            return line.to_string();
        };
        let after = &line[found.end()..];
        format!("{}{}", &line[..found.start()], after.strip_prefix(' ').unwrap_or(after))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    /// In score/files, or made from such a file.
    Committed,
    /// Made at run time from a fixed seed.
    Generated,
    /// From LogHub, or made from such a file: `--check` leaves these out.
    Fetched,
}

/// One row of the scoreboard: one log, or several whose counts are added up.
pub struct Row {
    pub name: String,
    pub origin: Origin,
    /// Nothing was deleted from it, so every line called missing is a false report.
    pub complete: bool,
    /// How many lines must be called missing, and how many reports unusual, on the untouched file.
    pub expected: Option<(u64, u64)>,
    pub samples: Box<dyn Fn() -> Result<Vec<Sample>, String>>,
}

/// Every row, in the order it is printed. A row whose file is not there is listed all the same;
/// asking for its samples then gives an error that names the command to fetch it.
pub fn rows() -> Vec<Row> {
    vec![]
}
