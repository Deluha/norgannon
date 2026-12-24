//! A file as read from disk. Each row of a prepared file holds, separated by tabs: the time in
//! milliseconds, a label (used only by the `visits` and `kinds` commands, never by the engine),
//! an unused field, and the line itself without its timestamp.

use std::collections::BTreeSet;

#[derive(Default)]
pub struct Record {
    pub times: Vec<i64>,
    pub labels: Vec<String>,
    pub lines: Vec<String>,
}

impl Record {
    pub fn read(path: &str) -> Record {
        let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        let mut record = Record::default();
        for row in text.split('\n').filter(|r| !r.is_empty()) {
            let mut fields = row.splitn(4, '\t');
            let mut next = || fields.next().unwrap_or_else(|| panic!("{path}: short row"));
            record.times.push(next().parse().expect("a time in milliseconds"));
            record.labels.push(next().into());
            next();
            record.lines.push(next().into());
        }
        record
    }

    /// The record with some lines really deleted, and where each remaining line used to be.
    pub fn without(&self, gone: &BTreeSet<usize>) -> (Record, Vec<usize>) {
        let kept: Vec<usize> = (0..self.lines.len()).filter(|i| !gone.contains(i)).collect();
        let record = Record {
            times: kept.iter().map(|&i| self.times[i]).collect(),
            labels: vec![],
            lines: kept.iter().map(|&i| self.lines[i].clone()).collect(),
        };
        (record, kept)
    }
}
