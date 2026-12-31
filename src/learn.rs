//! From the text of a file to all that nor has to say about it.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::audit;
use crate::groups::Groups;
use crate::hash::{self, Map, Seed};
use crate::kinds::{Kind, Kinds, Part};
use crate::rules::neighbours::{Neighbours, count_guards};
use crate::rules::{Family, Ghost, Label, Model, hear, merge, rank};
use crate::text;
use crate::time::{self, Times};

/// Everything is ready to be printed.
pub struct Learned {
    pub reports: Vec<Report>,
    /// For each line, whether nor would notice if it were gone.
    pub noticed: Vec<bool>,
    /// The kinds that have lines which could vanish, commonest first.
    pub vanish: Vec<Vanish>,
    /// The first and the last time, as the file writes them.
    pub span: Option<(String, String)>,
    /// The codes to be left out that some kind of line in the file has, each with the lines that
    /// were left out for it.
    pub ignored: Vec<(String, u64)>,
}

pub struct Vanish {
    pub code: String,
    pub text: String,
    pub lines: u32,
}

/// All missing lines of one kind.
pub struct Report {
    pub label: Label,
    pub code: String,
    /// One sentence, about the first of them.
    pub why: String,
    pub because: Vec<u32>,
    pub held: u32,
    pub of: u32,
    pub absent: Vec<Absent>,
}

/// One missing line. All line numbers count from 1.
pub struct Absent {
    pub name: Name,
    /// Other lines that may be missing instead.
    pub or: Vec<Name>,
    /// It belongs after the first and before the second.
    pub place: (u32, u32),
    pub time: Option<(String, String)>,
    pub likely: u32,
    /// The lines around the gap that the rule looked at.
    pub before: Vec<u32>,
    pub after: Option<u32>,
}

pub struct Name(pub Vec<Piece>);

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Piece {
    Fixed(Vec<u8>),
    Value(Vec<u8>),
    Unknown,
}

pub fn learn(file: &[u8], ignore: &[&str], seed: Seed) -> Learned {
    let plain = text::without_colour(file);
    let mut lines: Vec<&[u8]> = text::lines(&plain).collect();
    let all = lines.len();
    if !plain.ends_with(b"\n") {
        // The last line may be half written. So the file is treated as if it ended before it.
        lines.pop();
    }
    let times = time::read(&lines);
    let parts: Vec<[&[u8]; 2]> = (lines.iter().enumerate())
        .map(|(at, line)| match times.as_ref().and_then(|times| times.stamps[at]) {
            Some(stamp) => [&line[..stamp.start as usize], &line[stamp.end as usize..]],
            None => [*line, &[][..]],
        })
        .collect();
    let kinds = Kinds::find(&parts, seed);
    drop(parts);
    let groups = Groups::find(&kinds, seed);
    let model = Model { kinds, groups };
    let hash = |kind| hash::of_bytes(model.kinds.text(kind));
    let codes = codes((0..model.kinds.count() as Kind).map(hash));
    let is_ignored = |ghost: &Ghost| ignore.contains(&codes[ghost.kind() as usize].as_str());

    let mut rules = Neighbours::new(&model, seed);
    let raw = rules.missing_now();
    let held_back = rules.held_back();
    let guards = rules.guards();
    drop(rules);
    let mut accounts = count_guards(&guards, &model, seed);
    let verdict = hear(&raw, &mut accounts, &model.kinds, seed);
    let [missing, unusual] = [verdict.missing, verdict.unusual].map(|ghosts| merge(&ghosts, seed));
    let mut noticed =
        audit::promises(&model, &guards, &accounts, &missing, &held_back, is_ignored, seed);
    noticed.resize(all, false);

    let mut ignored: Vec<(String, u64)> = Vec::new();
    for code in codes.iter().filter(|code| ignore.contains(&code.as_str())) {
        ignored.push((code.clone(), 0));
    }
    ignored.sort_unstable();
    let writer = Writer { model: &model, lines: &lines, times: times.as_ref(), codes: &codes };
    let mut reports = Vec::new();
    for (label, mut lines) in [(Label::Missing, missing), (Label::Unusual, unusual)] {
        rank(&mut lines, &accounts);
        let mut ghosts: Vec<Ghost> = lines.iter().map(|line| line.ghosts[0]).collect();
        for ghost in ghosts.iter().filter(|ghost| is_ignored(ghost)) {
            let code = &codes[ghost.kind() as usize];
            if let Ok(at) = ignored.binary_search_by(|x| x.0.cmp(code)) {
                ignored[at].1 += 1;
            }
        }
        ghosts.retain(|ghost| !is_ignored(ghost));
        writer.reports(label, &ghosts, seed, &mut reports);
    }
    let vanish = writer.vanish(&noticed);
    let span = writer.span();
    Learned { reports, noticed, vanish, span, ignored }
}

/// A short name for each kind, made from its fixed words only, so it stays the same while the file
/// grows. If two kinds have the same one, both get a longer one.
fn codes(hashes: impl Iterator<Item = u64>) -> Vec<String> {
    const LETTERS: &[u8; 27] = b"23456789bcdfghjkmnpqrstvwxz";
    let long: Vec<String> = hashes
        .map(|mut hash| {
            let letter = |_| {
                let letter = LETTERS[(hash % 27) as usize];
                hash /= 27;
                char::from(letter)
            };
            (0..13).map(letter).collect()
        })
        .collect();
    let mut order: Vec<usize> = (0..long.len()).collect();
    order.sort_unstable_by(|&x, &y| long[x].cmp(&long[y]));
    let shared = |x: usize, y: usize| {
        long[x].bytes().zip(long[y].bytes()).take_while(|(a, b)| a == b).count()
    };
    let mut length = vec![4; long.len()];
    for pair in order.windows(2) {
        let needed = shared(pair[0], pair[1]) + 1;
        length[pair[0]] = needed.max(length[pair[0]]);
        length[pair[1]] = needed.max(length[pair[1]]);
    }
    long.into_iter().zip(length).map(|(code, length)| code[..length.min(13)].into()).collect()
}

impl Learned {
    /// Lines labelled missing.
    pub fn missing(&self) -> u64 {
        self.count(Label::Missing)
    }

    pub fn count(&self, label: Label) -> u64 {
        let reports = self.reports.iter().filter(|report| report.label == label);
        reports.map(|report| report.absent.len() as u64).sum()
    }
}

struct Writer<'w, 'a> {
    model: &'w Model<'a>,
    lines: &'w [&'a [u8]],
    times: Option<&'w Times>,
    codes: &'w [String],
}

impl Writer<'_, '_> {
    /// One report for each kind, in the order of the best ghost of each.
    fn reports(&self, label: Label, ghosts: &[Ghost], seed: Seed, out: &mut Vec<Report>) {
        let mut known: Map<Kind, usize> = seed.map();
        for ghost in ghosts {
            let absent = self.absent(ghost);
            let at = *known.entry(ghost.kind()).or_insert_with(|| {
                let numbers = [ghost.before, ghost.gap.left, ghost.gap.right];
                out.push(Report {
                    label,
                    code: self.codes[ghost.kind() as usize].clone(),
                    why: why(ghost),
                    because: numbers.into_iter().flatten().map(|line| line + 1).collect(),
                    held: ghost.held,
                    of: ghost.of,
                    absent: Vec::new(),
                });
                out.len() - 1
            });
            out[at].absent.push(absent);
        }
    }

    fn absent(&self, ghost: &Ghost) -> Absent {
        let gap = ghost.gap;
        let time = |line: Option<u32>| {
            let times = self.times?;
            let stamp = |at: usize| Some((at, times.stamps[at]?));
            // A line without a time has the time of the line above it.
            let (at, stamp) = (0..=line? as usize).rev().find_map(stamp)?;
            let text = string(&self.lines[at][stamp.from as usize..stamp.to as usize]);
            Some((times.ms[at], text))
        };
        let last = self.lines.len() as u32;
        let (from, to) = (gap.lo.checked_sub(1), Some(gap.hi - 1).filter(|&line| line < last));
        // Times may run backwards.
        let time = time(from).zip(time(to));
        let time = time.map(|(x, y)| if x.0 > y.0 { (y.1, x.1) } else { (x.1, y.1) });
        Absent {
            name: self.name(ghost.kind(), !ghost.is_clear()),
            or: ghost.others().map(|kind| self.name(kind, false)).collect(),
            place: (gap.lo, gap.hi),
            time,
            likely: gap.left.map_or_else(|| gap.hi - 1, |line| line + 1),
            before: [ghost.before, gap.left].into_iter().flatten().map(|line| line + 1).collect(),
            after: gap.right.map(|line| line + 1),
        }
    }

    /// `vague` leaves open the words in which the sisters of the kind differ.
    fn name(&self, kind: Kind, vague: bool) -> Name {
        let kinds = &self.model.kinds;
        let mut pieces: Vec<Piece> = Vec::new();
        for part in kinds.parts(kind) {
            match (part, pieces.last_mut()) {
                (Part::Differs(_), _) if vague => pieces.push(Piece::Unknown),
                (Part::Fixed(text) | Part::Differs(text), Some(Piece::Fixed(last))) => {
                    last.extend(text);
                }
                (Part::Fixed(text) | Part::Differs(text), _) => {
                    pieces.push(Piece::Fixed(text.to_vec()));
                }
                (Part::Slot(slot), _) => pieces.push(match kinds.only_value(kind, slot, 0) {
                    Some(value) => Piece::Value(value.to_vec()),
                    None => Piece::Unknown,
                }),
            }
        }
        Name(pieces)
    }

    fn vanish(&self, noticed: &[bool]) -> Vec<Vanish> {
        let kinds = &self.model.kinds;
        let lost = |kind: Kind| {
            let lines = kinds.lines_of(kind).iter();
            lines.filter(|&&line| !noticed[line as usize]).count() as u32
        };
        let mut found: Vec<(u32, Kind)> =
            (0..kinds.count() as Kind).map(|kind| (lost(kind), kind)).collect();
        found.retain(|(lines, _)| *lines > 0);
        found.sort_unstable_by_key(|&(lines, kind)| (u32::MAX - lines, kind));
        let about = |(lines, kind)| Vanish {
            code: self.codes[kind as usize].clone(),
            text: self.name(kind, false).text(),
            lines,
        };
        found.into_iter().map(about).collect()
    }

    fn span(&self) -> Option<(String, String)> {
        let stamps = &self.times?.stamps;
        let mut timed = self.lines.iter().zip(stamps).filter_map(|(line, stamp)| {
            stamp.map(|stamp| string(&line[stamp.from as usize..stamp.to as usize]))
        });
        let first = timed.next()?;
        let last = timed.next_back().unwrap_or_else(|| first.clone());
        Some((first, last))
    }
}

/// Bytes that are not UTF-8 become U+FFFD here. The JSON cannot hold them.
fn string(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

impl Name {
    pub fn text(&self) -> String {
        let piece = |piece: &Piece| match piece {
            Piece::Fixed(text) | Piece::Value(text) => string(text),
            Piece::Unknown => "{?}".to_string(),
        };
        self.0.iter().map(piece).collect()
    }
}

/// One sentence that a reader can check. `held` counts lines like any that the report names.
fn why(ghost: &Ghost) -> String {
    let (held, not) = (ghost.held, ghost.of - ghost.held);
    let line = |line: Option<u32>| line.map_or(0, |line| line + 1);
    let (before, left, right) = (line(ghost.before), line(ghost.gap.left), line(ghost.gap.right));
    let often = |count: u32| match count {
        1 => String::from("once"),
        count => format!("{count} times"),
    };
    if ghost.rule.family == Family::BetweenAfterTwo {
        let start = match ghost.before {
            Some(_) => format!("After lines like {before} and {left}"),
            None => format!("After a line like {left} that begins a group"),
        };
        let end = match ghost.gap.right {
            Some(_) => format!("one like {right} came {}", often(not)),
            None => format!("the group ended {}", often(not)),
        };
        return format!("{start}, this one came {}, and {end}.", often(held));
    }
    if held == 0 {
        return match (ghost.gap.left, ghost.gap.right) {
            (Some(_), None) => {
                format!("This one often follows lines like {left}, and ends groups.")
            }
            (None, _) => format!("This one often begins groups, and precedes lines like {right}."),
            _ => {
                format!("This one often follows lines like {left} and precedes lines like {right}.")
            }
        };
    }
    let times = format!("{held} of {} times", ghost.of);
    match (ghost.gap.left, ghost.gap.right) {
        (Some(_), Some(_)) => {
            format!("{times}, this one stands between lines like {left} and {right}.")
        }
        (Some(_), None) => {
            format!("{times}, this one comes after a line like {left} and ends its group.")
        }
        _ => format!("{times}, this one comes before a line like {right} and begins its group."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_that_clash_get_longer() {
        // The fifth letter stands for the fifth digit in base 27.
        let fifth = 27u64.pow(4);
        assert_eq!(codes([0, 1].into_iter()), ["2222", "3222"]);
        assert_eq!(codes([0, fifth, 1].into_iter()), ["22222", "22223", "3222"]);
        assert_eq!(codes([0, 27 * fifth, fifth].into_iter()), ["222222", "222223", "22223"]);
        assert_eq!(codes([5, 5].into_iter()).len(), 2);
    }
}
