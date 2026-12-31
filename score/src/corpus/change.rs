//! Copies of a real log in which one thing is destroyed and the rest kept.

use super::Sample;
use super::random::Random;
use std::collections::{BTreeMap, BTreeSet};

/// The parts of a line: before its time, its time, after it, and the end of the line.
fn parts<'a>(sample: &Sample, line: &'a str) -> (&'a str, &'a str, &'a str, &'a str) {
    let body = line.trim_end_matches(['\r', '\n']);
    let time = sample.time.0.as_ref().and_then(|pattern| pattern.find(body));
    let (from, to) = time.map_or((0, 0), |found| (found.start(), found.end()));
    (&body[..from], &body[from..to], &body[to..], &line[body.len()..])
}

/// The lines in another order, under times that stay where they were. Whatever habit is found here
/// is an accident. A line without a time stays where it is.
pub fn shuffled(sample: &Sample) -> Result<Sample, String> {
    let name = format!("shuffled-{}", sample.name);
    let text = std::str::from_utf8(&sample.bytes).map_err(|e| format!("{name}: {e}"))?;
    let lines: Vec<_> = text.split_inclusive('\n').map(|line| parts(sample, line)).collect();
    let timed: Vec<usize> = (0..lines.len()).filter(|&i| !lines[i].1.is_empty()).collect();
    let mut order = timed.clone();
    Random::named(&name).shuffle(&mut order);
    // Which line now stands at each place.
    let mut from: Vec<usize> = (0..lines.len()).collect();
    for (to, source) in timed.into_iter().zip(order) {
        from[to] = source;
    }

    let mut bytes = vec![];
    for ((_, time, _, end), &source) in lines.iter().zip(&from) {
        let (before, _, after, _) = lines[source];
        for part in [before, time, after, end] {
            bytes.extend_from_slice(part.as_bytes());
        }
    }
    let labels = sample.labels.as_ref();
    let labels = labels.map(|labels| from.iter().map(|&i| labels[i].clone()).collect());
    Ok(Sample { name, bytes, time: sample.time.clone(), labels, protectable: None })
}

/// Every word swapped for a made-up one of the same length, the same word always for the same one.
/// Two words never become one. Times and digits stay.
pub fn renamed(sample: &Sample) -> Result<Sample, String> {
    let name = format!("renamed-{}", sample.name);
    let text = std::str::from_utf8(&sample.bytes).map_err(|e| format!("{name}: {e}"))?;
    let mut words =
        Words { random: Random::named(&name), known: BTreeMap::new(), used: BTreeSet::new() };
    let mut bytes = String::new();
    for line in text.split_inclusive('\n') {
        let (before, time, after, end) = parts(sample, line);
        words.swap(before, &mut bytes);
        bytes.push_str(time);
        words.swap(after, &mut bytes);
        bytes.push_str(end);
    }
    Ok(Sample {
        name,
        bytes: bytes.into_bytes(),
        time: sample.time.clone(),
        labels: sample.labels.clone(),
        protectable: sample.protectable.clone(),
    })
}

struct Words<'a> {
    random: Random,
    known: BTreeMap<&'a str, String>,
    used: BTreeSet<String>,
}

impl<'a> Words<'a> {
    fn swap(&mut self, text: &'a str, out: &mut String) {
        let mut rest = text;
        while let Some(from) = rest.find(|c: char| c.is_ascii_alphabetic()) {
            let word = &rest[from..];
            let len = word.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(word.len());
            out.push_str(&rest[..from]);
            out.push_str(self.other(&word[..len]));
            rest = &word[len..];
        }
        out.push_str(rest);
    }

    fn other(&mut self, word: &'a str) -> &str {
        if !self.known.contains_key(word) {
            let mut new = self.invent(word);
            while !self.used.insert(new.clone()) {
                new = self.invent(word);
            }
            self.known.insert(word, new);
        }
        &self.known[word]
    }

    fn invent(&mut self, word: &str) -> String {
        const SOUNDS: [&[u8]; 2] = [b"bcdfgklmnprstvz", b"aeiou"];
        // Of short words there would be too few that can be spoken for each to get its own.
        const ANY: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
        let short = word.len() < 4;
        let mut letters: Vec<u8> = (0..word.len())
            .map(|i| self.random.pick(if short { ANY } else { SOUNDS[i % 2] }))
            .collect();
        if word.as_bytes()[0].is_ascii_uppercase() {
            letters[0] = letters[0].to_ascii_uppercase();
        }
        letters.into_iter().map(char::from).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{committed, text};
    use super::*;

    /// Every committed log, and one whose lines end in the Windows way, with one line cut short.
    fn samples() -> Vec<Sample> {
        let mut samples = committed();
        let mut windows = committed().into_iter().find(|s| s.name == "checkout").unwrap();
        let text = text(&windows).replace('\n', "\r\n") + "no time here\r\nnor an end";
        windows.bytes = text.into_bytes();
        samples.push(windows);
        samples
    }

    #[test]
    fn shuffling_keeps_the_times_and_the_lines() {
        for sample in samples() {
            let other = shuffled(&sample).unwrap();
            let split = |s: &Sample| -> (Vec<String>, Vec<String>, Vec<String>) {
                let (mut times, mut lines, mut ends) = (vec![], vec![], vec![]);
                for line in text(s).split_inclusive('\n') {
                    let (before, time, after, end) = parts(s, line);
                    times.push(time.to_string());
                    lines.push(format!("{before}|{after}"));
                    ends.push(end.to_string());
                }
                (times, lines, ends)
            };
            let (times, mut lines, ends) = split(&sample);
            let (new_times, mut new_lines, new_ends) = split(&other);
            assert_eq!((times, ends), (new_times, new_ends), "{}", sample.name);
            let moved = lines.iter().zip(&new_lines).filter(|(a, b)| a != b).count();
            assert!(moved * 3 > lines.len(), "{}: only {moved} lines moved", sample.name);
            lines.sort();
            new_lines.sort();
            assert_eq!(lines, new_lines, "{}", sample.name);
        }
    }

    #[test]
    fn labels_move_with_their_lines() {
        let sample = committed().into_iter().find(|s| s.name == "corrow-plain").unwrap();
        let other = shuffled(&sample).unwrap();
        for (line, label) in text(&other).lines().zip(other.labels.as_ref().unwrap()) {
            assert_eq!(line.contains(" clock: bell"), label == "bell", "{line}");
        }
    }

    #[test]
    fn renaming_keeps_lengths_and_what_is_equal() {
        for sample in samples() {
            let other = renamed(&sample).unwrap();
            assert_eq!(sample.bytes.len(), other.bytes.len());
            let words = |s: &Sample| -> Vec<String> {
                let mut words = vec![];
                for line in text(s).split_inclusive('\n') {
                    let (before, time, after, _) = parts(s, line);
                    words.push(format!("time {time}"));
                    let split = |c: char| !c.is_ascii_alphabetic();
                    words.extend(before.split(split).map(String::from));
                    words.extend(after.split(split).map(String::from));
                }
                words
            };
            let (mut there, mut back) = (BTreeMap::new(), BTreeMap::new());
            let (old, new) = (words(&sample), words(&other));
            assert_eq!(old.len(), new.len());
            for (a, b) in old.iter().zip(&new) {
                assert_eq!(a.len(), b.len());
                assert_eq!(a.starts_with("time "), a == b && !a.is_empty() && b.contains(' '));
                assert_eq!(there.entry(a).or_insert(b), &b, "{a} has two new names");
                assert_eq!(back.entry(b).or_insert(a), &a, "{b} stands for two words");
            }
            let others = |s: &Sample| text(s).replace(|c: char| c.is_ascii_alphabetic(), "");
            assert_eq!(others(&sample), others(&other), "only letters change");
        }
    }
}
