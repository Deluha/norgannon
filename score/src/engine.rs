//! What the scorer knows of an engine: bytes go in, and nor's public JSON comes out.

mod answer;

pub use answer::{Absent, Answer, Label, Name, Part, Row, Table};

pub trait Engine: Sync {
    /// The output of `nor --json`, or of `nor --audit --json` if `marks` is set. A file that the
    /// engine refuses, such as an empty one, gives an error.
    fn json(&self, file: &[u8], marks: bool) -> Result<String, String>;
}

/// The real one.
pub struct Nor;

impl Engine for Nor {
    fn json(&self, file: &[u8], marks: bool) -> Result<String, String> {
        let findings = norgannon::examine(file, &norgannon::Options::default());
        findings.map(|found| found.json("log", marks)).map_err(|problem| format!("{problem:?}"))
    }
}
