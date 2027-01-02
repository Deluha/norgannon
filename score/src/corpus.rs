//! The files nor is measured on. docs/scoreboard.md section 5 says what each one tests.

mod change;
mod line;
mod loghub;
mod made;
mod random;
mod small;
mod tables;

use crate::trial::without_colour;
#[cfg(test)]
pub use change::renamed;
use made::Numbers;
pub use random::Random;
use regex::Regex;
use std::fs;
pub use tables::is_table;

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
    /// For patterns written in this program.
    fn like(pattern: &str) -> Self {
        Self(Some(Regex::new(pattern).expect("a pattern of ours")))
    }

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

impl Row {
    /// A row with a single log.
    fn one(
        name: impl Into<String>,
        origin: Origin,
        sample: impl Fn() -> Result<Sample, String> + 'static,
    ) -> Self {
        let samples = Box::new(move || Ok(vec![sample()?]));
        Self { name: name.into(), origin, complete: false, expected: None, samples }
    }

    fn complete(self) -> Self {
        Self { complete: true, ..self }
    }

    fn expect(self, missing: u64, unusual: u64) -> Self {
        Self { expected: Some((missing, unusual)), ..self }
    }
}

/// Every row, in the order it is printed. A row whose file is not there is listed all the same;
/// asking for its samples then gives an error that names the command to fetch it.
pub fn rows() -> Vec<Row> {
    let fetched = |name| Row::one(name, Origin::Fetched, move || loghub::load(name));
    let mut rows: Vec<Row> = loghub::names().map(fetched).collect();
    for file in &FILES {
        let row = Row::one(file.name, Origin::Committed, move || load(file));
        rows.push(if file.complete { row.complete() } else { row });
    }
    rows.extend(generated());

    let five = || loghub::names().take(5);
    for name in five() {
        let make = move || change::shuffled(&loghub::load(name)?);
        rows.push(Row::one(format!("shuffled-{name}"), Origin::Fetched, make));
    }
    let make = || change::shuffled(&load(&FILES[0])?);
    rows.push(Row::one("shuffled-postgres", Origin::Committed, make).complete());
    for name in five() {
        let make = move || change::renamed(&loghub::load(name)?);
        rows.push(Row::one(format!("renamed-{name}"), Origin::Fetched, make));
    }
    let make = || change::renamed(&load(&FILES[0])?);
    rows.push(Row::one("renamed-postgres", Origin::Committed, make).complete());
    rows.extend(tables::rows());
    rows
}

fn generated() -> Vec<Row> {
    let made = |name, make: fn() -> Sample| Row::one(name, Origin::Generated, move || Ok(make()));
    let numbered = |name, how| {
        Row::one(name, Origin::Generated, move || Ok(made::numbered(name, how))).complete()
    };
    vec![
        made("sessions", made::sessions).complete(),
        numbered("numbered", Numbers::Running),
        numbered("numbered-swapped", Numbers::Swapped),
        numbered("numbered-restart", Numbers::Restart),
        numbered("numbered-some", Numbers::Some),
        numbered("numbered-end", Numbers::End),
        made("heartbeat-steady", made::heartbeat_steady).complete().expect(0, 0),
        made("heartbeat-lost-30min", made::heartbeat_lost_30min).expect(30, 0),
        made("heartbeat-lost-3h", made::heartbeat_lost_3h).expect(0, 1),
        made("heartbeat-ends", made::heartbeat_ends).expect(0, 1),
        // In these four the whole program was down, so no line was lost.
        made("heartbeat-stops-once", made::heartbeat_stops_once).complete().expect(0, 1),
        made("heartbeat-stops-twice", made::heartbeat_stops_twice).complete().expect(0, 2),
        made("heartbeat-short-stop", made::heartbeat_short_stop).complete().expect(0, 1),
        made("heartbeat-nights", made::heartbeat_nights).complete().expect(0, 0),
        small(0, 19),
        made("noise", made::noise).complete().expect(0, 0),
        made("drift", made::drift).complete(),
    ]
}

/// Downloads what may not be committed. Files that are already there and right are left alone.
pub fn fetch() -> Result<(), String> {
    loghub::fetch()
}

/// Has `cargo score --fetch` been run?
pub fn is_fetched() -> bool {
    loghub::is_fetched()
}

/// The row of that name. `small:300-340` names small logs of other seeds, and
/// `small-tables:300-340` small tables.
pub fn find(name: &str) -> Option<Row> {
    for (prefix, make) in
        [("small:", small as fn(u32, u32) -> Row), ("small-tables:", tables::small)]
    {
        if let Some((first, last)) = name.strip_prefix(prefix).and_then(|x| x.split_once('-')) {
            let (first, last) = (first.parse().ok()?, last.parse().ok()?);
            return (first <= last).then(|| make(first, last));
        }
    }
    rows().into_iter().find(|row| row.name == name)
}

/// Thirteen small logs for each seed, from the first to the last, both included.
pub fn small(first: u32, last: u32) -> Row {
    let name = match (first, last) {
        (0, 19) => "small".to_string(),
        _ => format!("small:{first}-{last}"),
    };
    let samples = Box::new(move || Ok((first..=last).flat_map(small::small).collect()));
    // Some of their shapes make mistakes on purpose.
    Row { name, origin: Origin::Generated, complete: false, expected: None, samples }
}

/// The usual ways to write a time. The brackets around it belong to it.
const ANY_TIME: &str = r"(?x) \[? (
      [0-9]{4} [-/] [0-9]{2} [-/] [0-9]{2} [T\ ] CLOCK (Z | \ ?[-+][0-9]{2}:?[0-9]{2} | \ UTC)?
    | [0-9]{2} [-/] [0-9]{2} ([-/][0-9]{2})? \  CLOCK
    | ([A-Z][a-z]{2}\ )? [A-Z][a-z]{2} \  [\ 0-9][0-9] \  CLOCK (\ [0-9]{4})?
    | [0-9]{2} [-/\ ] [A-Z][a-z]{2} [-/\ ] [0-9]{4} [:\ ] CLOCK (\ [-+][0-9]{4})?
    | [0-9]{4} \  CLOCK
    | ^[0-9]{6} \  [0-9]{6}
    | ^1[0-9]{9} ([0-9]{3} | [.][0-9]+)?
    | ^\[1[0-9]{9}
    | ^CLOCK
    | ^[0-9]{2}:[0-9]{2}
    ) \]?";
const CLOCK: &str = "[0-9]{2}:[0-9]{2}:[0-9]{2}([.,][0-9]+)?";

/// A log given by its path.
pub fn from_path(path: &str) -> Row {
    let name = path.to_string();
    Row::one(path, Origin::Committed, move || {
        let bytes = fs::read(&name).map_err(|e| format!("{name}: {e}"))?;
        let any = Time::like(&ANY_TIME.replace("CLOCK", CLOCK));
        // A log that only mentions times here and there has none of its own.
        let text = without_colour(&String::from_utf8_lossy(&bytes));
        let lines: Vec<&str> = text.lines().filter(|line| !line.is_empty()).take(1000).collect();
        let near = |line: &&&str| {
            any.0.as_ref().and_then(|time| time.find(line)).is_some_and(|found| found.start() <= 60)
        };
        let timed = lines.iter().filter(near).count();
        let time = if timed * 10 >= lines.len() * 8 { any } else { Time(None) };
        Ok(Sample { name: name.clone(), bytes, time, labels: None, protectable: None })
    })
}

/// A log in score/files. SOURCES.md there says where each one is from.
struct File {
    name: &'static str,
    time: &'static str,
    labels: Option<&'static str>,
    complete: bool,
}

const FILES: [File; 16] = [
    File {
        name: "postgres",
        time: "^[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2}[.][0-9]{3} UTC",
        labels: None,
        complete: true,
    },
    File { name: "redis", time: REDIS, labels: None, complete: true },
    // One line of it, from a signal handler, has no time that a person could read.
    File { name: "replica", time: REDIS, labels: None, complete: true },
    File {
        name: "php",
        time: r"\[[A-Z][a-z]{2} [A-Z][a-z]{2} [ 0-9][0-9] [0-9]{2}:[0-9]{2}:[0-9]{2} [0-9]{4}\]",
        labels: None,
        complete: true,
    },
    File {
        name: "git",
        time: "^[0-9]{2}:[0-9]{2}:[0-9]{2}[.][0-9]{6}",
        labels: None,
        complete: true,
    },
    File { name: "checkout", time: line::STAMP, labels: None, complete: false },
    File { name: "auth", time: line::STAMP, labels: None, complete: false },
    File { name: "corrow-plain", time: MINUTES, labels: Some("corrow.labels"), complete: false },
    File { name: "corrow-numbered", time: MINUTES, labels: Some("corrow.labels"), complete: false },
    // Recorded for the unseen test: docs/scoreboard.md, section 7.
    File {
        name: "haproxy",
        time: r"^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}[.][0-9]{6}[+]00:00",
        labels: None,
        complete: true,
    },
    File {
        name: "rabbitmq",
        time: r"^[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2}[.][0-9]{6}[+]00:00",
        labels: None,
        complete: true,
    },
    File { name: "unbound", time: r"^\[[0-9]{10}\]", labels: None, complete: true },
    File {
        name: "dovecot",
        time: r"^[A-Z][a-z]{2} [0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2}",
        labels: None,
        complete: true,
    },
    File {
        name: "supervisor",
        time: r"^[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2},[0-9]{3}",
        labels: None,
        complete: true,
    },
    File {
        name: "rclone",
        time: r"^[0-9]{4}/[0-9]{2}/[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2}",
        labels: None,
        complete: true,
    },
    File {
        name: "ansible",
        time: r"^[0-9]{4}-[0-9]{2}-[0-9]{2} [0-9]{2}:[0-9]{2}:[0-9]{2},[0-9]{3}",
        labels: None,
        complete: true,
    },
];
const REDIS: &str = "[0-9]{2} [A-Z][a-z]{2} [0-9]{4} [0-9]{2}:[0-9]{2}:[0-9]{2}[.][0-9]{3}";
const MINUTES: &str = "^[0-9]{2}:[0-9]{2}";

fn load(file: &File) -> Result<Sample, String> {
    let read = |name: &str| {
        let path = format!("{}/files/{name}", env!("CARGO_MANIFEST_DIR"));
        fs::read(path).map_err(|e| format!("score/files/{name}: {e}"))
    };
    let bytes = read(&format!("{}.log", file.name))?;
    let labels = match file.labels {
        None => None,
        Some(name) => {
            let text = String::from_utf8(read(name)?).map_err(|e| format!("{name}: {e}"))?;
            let labels: Vec<String> = text.lines().map(str::to_string).collect();
            let lines = bytes.split_inclusive(|&byte| byte == b'\n').count();
            if labels.len() != lines {
                return Err(format!("{name} has {} labels for {lines} lines", labels.len()));
            }
            Some(labels)
        }
    };
    let time = Time::like(file.time);
    Ok(Sample { name: file.name.to_string(), bytes, time, labels, protectable: None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    pub fn text(sample: &Sample) -> &str {
        std::str::from_utf8(&sample.bytes).unwrap()
    }

    pub fn committed() -> Vec<Sample> {
        FILES.iter().map(|file| load(file).unwrap()).collect()
    }

    /// Everything that can be made here. LogHub's rows only if their files were downloaded.
    fn samples() -> Vec<(Row, Vec<Sample>)> {
        let mut all = vec![];
        for row in rows() {
            match (row.samples)() {
                Ok(samples) => all.push((row, samples)),
                Err(error) if row.origin == Origin::Fetched => {
                    assert!(error.contains("cargo score --fetch"), "{error}");
                }
                Err(error) => panic!("{}: {error}", row.name),
            }
        }
        all
    }

    #[test]
    fn every_file_shows_its_time_and_fits_its_lists() {
        for (row, samples) in samples() {
            for sample in samples {
                let name = &sample.name;
                let lines: Vec<&str> = text(&sample).lines().collect();
                let Some(time) = &sample.time.0 else {
                    assert!(is_table(&row.name), "{name}");
                    continue;
                };
                let timed = lines.iter().filter(|line| time.is_match(line)).count();
                assert!(timed * 100 >= lines.len() * 99, "{name}: {timed} of {}", lines.len());
                assert!(
                    sample.labels.as_ref().is_none_or(|labels| labels.len() == lines.len()),
                    "{name}"
                );
                let marks = sample.protectable.as_ref();
                assert!(marks.is_none_or(|marks| marks.len() == lines.len()), "{name}");
            }
        }
    }

    #[test]
    fn the_general_pattern_agrees_with_the_one_of_each_file() {
        for sample in committed() {
            let path = format!("{}/files/{}.log", env!("CARGO_MANIFEST_DIR"), sample.name);
            let other = &(from_path(&path).samples)().unwrap()[0];
            // Of the line from a signal handler, only the general pattern might make something.
            for line in text(&sample).lines() {
                assert_eq!(sample.time.cut(line), other.time.cut(line), "{}", sample.name);
            }
        }
        let any = Time::like(&ANY_TIME.replace("CLOCK", CLOCK));
        for line in [
            "2026-12-19T14:19:16Z x",
            "2026-12-19 14:19:16,601 x",
            "2026-12-19T14:19:16.601+01:00 x",
            "2026/12/19 14:19:16 x",
            "26/12/19 14:19:16 x",
            "Dec  9 14:19:16 x",
            "[19/Dec/2026:14:19:16 +0100] x",
            "19-Dec-2026 14:19:16.601 x",
            "[Sat Dec 19 14:19:16 2026] x",
            "12-19 14:19:16.601 x",
            "261219 141916 x",
            "1797689956 x",
            "1797689956.601 x",
            "1797689956601 x",
            "[1797689956] x",
            "14:19:16.601 x",
            "14:19 x",
        ] {
            assert_eq!(any.cut(line), "x", "{line}");
        }
        assert_eq!(any.cut("I1219 14:19:16.601234 x"), "Ix");
        assert_eq!(any.cut("1.2.3.4 - - [19/Dec/2026:14:19:16 +0100] x"), "1.2.3.4 - - x");
    }

    /// A program that colours its lines often colours the time as well.
    #[test]
    fn a_coloured_time_is_found() {
        let path = std::env::temp_dir().join(format!("nor-coloured-{}.log", std::process::id()));
        fs::write(&path, "\x1b[32m14:19:13\x1b[0m step 3 done\n".repeat(5)).unwrap();
        let sample = (from_path(path.to_str().unwrap()).samples)().unwrap().remove(0);
        fs::remove_file(&path).unwrap();
        let first = crate::trial::split(&sample.bytes)[0];
        assert_eq!(crate::trial::cut(first, &sample.time), "step 3 done");
    }

    #[test]
    fn names_are_unique_and_can_be_found() {
        let names: Vec<String> = rows().into_iter().map(|row| row.name).collect();
        for name in &names {
            assert_eq!(names.iter().filter(|other| *other == name).count(), 1, "{name}");
            assert_eq!(&find(name).unwrap().name, name);
        }
        let row = find("small:300-301").unwrap();
        let samples = (row.samples)().unwrap();
        assert_eq!((row.name.as_str(), samples.len()), ("small:300-301", 26));
        assert_eq!(samples[13].name, "small/chain-301");
        assert!(find("small:5-4").is_none() && find("nothing").is_none());
    }

    /// Another system must make the same logs, and a careless change must be seen.
    #[test]
    fn made_logs_never_change() {
        let mut found = vec![];
        for (row, samples) in samples() {
            if row.origin == Origin::Fetched {
                continue;
            }
            let mut hash = Sha256::new();
            for sample in samples {
                hash.update(&sample.bytes);
                hash.update(format!("{:?}{:?}", sample.labels, sample.protectable));
            }
            let hash = format!("{:x}", hash.finalize());
            found.push((row.name, hash[..16].to_string()));
        }
        let found: Vec<(&str, &str)> = found.iter().map(|(n, h)| (&n[..], &h[..])).collect();
        assert_eq!(found, PINNED);
    }

    const PINNED: [(&str, &str); 43] = [
        ("postgres", "27aedc54ea441c11"),
        ("redis", "70a18bec3f4b82a9"),
        ("replica", "d6ae163b7c1234f1"),
        ("php", "c9b93b1bde95a3fb"),
        ("git", "8f52e593a28f11fe"),
        ("checkout", "b1192e1c24f6814f"),
        ("auth", "3f1840c2f6145885"),
        ("corrow-plain", "a7ad48fd349c3b88"),
        ("corrow-numbered", "e780083b98c822de"),
        ("haproxy", "7530cb7ebd6fbeda"),
        ("rabbitmq", "900614fa81dd22a8"),
        ("unbound", "d35671f9128ce706"),
        ("dovecot", "21aaa89633ea0403"),
        ("supervisor", "d395c894c185b552"),
        ("rclone", "307cac8b20eee7cf"),
        ("ansible", "d4535fa22007912f"),
        ("sessions", "9a64018dbc8d06fb"),
        ("numbered", "0d931aae856c0682"),
        ("numbered-swapped", "983d8f9a67044a54"),
        ("numbered-restart", "0b6d86ad9458b2ef"),
        ("numbered-some", "1ebe8b54572b784f"),
        ("numbered-end", "ccdf432a6070538e"),
        ("heartbeat-steady", "92f50c4f8e41953c"),
        ("heartbeat-lost-30min", "7396ef4ae300f4ff"),
        ("heartbeat-lost-3h", "c8b39fdaea3cac82"),
        ("heartbeat-ends", "2a9208244c121c3c"),
        ("heartbeat-stops-once", "820b37f0b1b922c9"),
        ("heartbeat-stops-twice", "8cee37c3d34a7e5c"),
        ("heartbeat-short-stop", "3f2a909c2823b595"),
        ("heartbeat-nights", "92a5a72d3c324813"),
        ("small", "c0339d42ef7f6613"),
        ("noise", "a18aa97be5c5cd7a"),
        ("drift", "7e62381df3354d95"),
        ("shuffled-postgres", "19ddd6da0bb5239b"),
        ("renamed-postgres", "5f9c4b7f6b1ee98c"),
        ("sales", "15f1eb8e05f4bc72"),
        ("weather", "5cd7fec9f26dd8b7"),
        ("rivers", "f938bc9fbdddedd5"),
        ("bikes", "8d6d8cf0c271f17f"),
        ("gauges", "9a0a9acfeab5f898"),
        ("shops", "46b8e256c8f9377d"),
        ("shop-totals", "69cf8c2999488510"),
        ("small-tables", "fd4fbc8af0a41ee4"),
    ];
}
