//! `cargo score --cards`: reports on real files, to be judged by a person who reads. Between them
//! stand reports of lines that were really deleted, and reports moved to a wrong place. Whoever
//! judges is not told which is which. docs/scoreboard.md section 6 says how it is done.
//!
//! All cards of a file speak of one and the same copy of it, from which all the lines are gone. So
//! neither the text nor the line numbers can tell the three apart. What a card looks like is settled
//! in `page`, which does not learn where a card comes from.

mod page;
#[cfg(test)]
mod tests;
mod verdict;

use crate::corpus::{Random, Row, Sample};
use crate::engine::{Engine, Label};
use crate::measure::in_parallel;
use crate::trial::{CLOSE, Damaged, Intact, Rules, Seen, safe};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};
pub use verdict::judged;

/// The most cards of one origin in a file.
const MOST: usize = 20;
/// Files with few reports get a few more of the other two: this many, or up to two more. The number
/// varies, so that the count of a file's cards does not tell how many of them are real.
const LEAST: usize = 5;
/// So many more lines are deleted that get no card, or up to six more. Or else the length of a text,
/// with that of its original, would tell how many of its cards are not real.
const SPARE: usize = 3;
/// How far deleted lines are from each other and from the real reports, in lines. The first that
/// leaves room for all of them is taken.
const APART: [usize; 4] = [80, 40, 20, 10];
const ATTEMPTS: usize = 4;
/// How often nor is run in each attempt, at most.
const TRIALS: usize = 60;

const WARNING: &str = "Whoever judges the cards must not open this file. It says which cards are \
    real. Run cargo score --judged instead.";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Source {
    /// The untouched file has this report too.
    Real,
    /// Its line was deleted for the cards.
    Planted,
    /// Such a report as well, but moved to another place.
    Misplaced,
}

impl Source {
    fn word(self) -> &'static str {
        match self {
            Source::Real => "real",
            Source::Planted => "planted",
            Source::Misplaced => "misplaced",
        }
    }
}

#[derive(Clone, Debug)]
struct Card {
    source: Source,
    names: Vec<String>,
    place: (usize, usize),
    label: Label,
    code: String,
    /// The deleted line, counted from 1 in the untouched file.
    line: Option<usize>,
}

/// The cards of one file, in the order in which they are numbered.
struct Deck {
    name: String,
    lines: Vec<String>,
    cards: Vec<Card>,
    /// Real reports that got no card, because there were too many.
    left_out: usize,
}

/// Writes the cards and the key, and says where they are. Nothing it says tells the mix.
pub fn write(engine: &dyn Engine, rows: &[Row]) -> Result<String, String> {
    let target = target();
    let folder = target.join("cards");
    if folder.exists() {
        return Err(format!(
            "{} is there already, and verdicts may depend on it. Delete it first",
            folder.display()
        ));
    }
    let mut decks: Vec<Deck> = vec![];
    for row in rows {
        let mut deck = deck(engine, row)?;
        deck.name = page::file_name(&row.name, decks.iter().map(|deck| deck.name.as_str()));
        decks.push(deck);
    }
    let (files, key) = pages(&decks);
    let failed = |path: &Path, error: std::io::Error| format!("{}: {error}", path.display());
    let texts = folder.join("texts");
    fs::create_dir_all(&texts).map_err(|error| failed(&texts, error))?;
    for (name, content) in &files {
        let path = folder.join(name);
        fs::write(&path, content).map_err(|error| failed(&path, error))?;
    }
    let path = key_file();
    let text = format!("{key:#}\n");
    fs::write(&path, text).map_err(|error| failed(&path, error))?;

    let mut out = String::new();
    let mut first = 1;
    for deck in &decks {
        let last = first + deck.cards.len() - 1;
        let _ = writeln!(out, "Cards {first:03} to {last:03} are about {}", deck.name);
        first = last + 1;
    }
    let round = key["round"].as_str().unwrap_or_default();
    let _ = write!(
        out,
        "\nWritten to {}. The texts are in its folder texts.\n\
         This is round {round}. The verdicts begin with that line: round {round}\n\
         The key is in {}. Whoever judges must not open it.\n",
        folder.display(),
        path.display()
    );
    Ok(out)
}

fn target() -> PathBuf {
    let score = Path::new(env!("CARGO_MANIFEST_DIR"));
    score.parent().unwrap_or(score).join("target")
}

fn key_file() -> PathBuf {
    target().join("cards-key.json")
}

/// Every file of the folder by its name, and the key.
fn pages(decks: &[Deck]) -> (Vec<(String, String)>, Value) {
    let (mut files, mut keys, mut texts) = (vec![], vec![], vec![]);
    for deck in decks {
        let lines: Vec<String> = deck.lines.iter().map(|line| safe(line)).collect();
        for card in &deck.cards {
            let number = keys.len() + 1;
            let text = page::card(number, &deck.name, &card.names, card.place, &lines);
            files.push((format!("{number:03}.txt"), text));
            keys.push(json!({
                "card": number, "text": deck.name, "source": card.source.word(),
                "label": if card.label == Label::Missing { "missing" } else { "unusual" },
                "code": card.code, "deleted_line": card.line,
                "place": [card.place.0, card.place.1],
            }));
        }
        let text: String = lines.iter().map(|line| format!("{line}\n")).collect();
        files.push((format!("texts/{}", deck.name), text));
        texts.push(
            json!({"name": deck.name, "lines": lines.len(), "real_without_card": deck.left_out}),
        );
    }
    let mut hash = Sha256::new();
    for (name, content) in &files {
        hash.update(format!("{name} {}\n{content}", content.len()));
    }
    let round = format!("{:x}", hash.finalize())[..8].to_string();
    // The capitals come first in the file.
    (files, json!({"DO NOT OPEN": WARNING, "round": round, "texts": texts, "cards": keys}))
}

fn deck(engine: &dyn Engine, row: &Row) -> Result<Deck, String> {
    if row.complete {
        return Err(format!(
            "{}: nothing was deleted from this log, so every report on it is known to be false. \
             There is nothing to judge",
            row.name
        ));
    }
    let samples = (row.samples)()?;
    let [sample] = samples.as_slice() else {
        return Err(format!("{}: cards are made from one log at a time", row.name));
    };
    from_sample(engine, sample)
}

/// One attempt: the copy, and which of its reports name the lines deleted for the cards.
struct Attempt {
    copy: Damaged,
    gone: Vec<usize>,
    planted: Vec<usize>,
    real: Vec<usize>,
}

fn from_sample(engine: &dyn Engine, sample: &Sample) -> Result<Deck, String> {
    // The same file gives the same cards, in whatever folder it lies.
    let name = Path::new(&sample.name).file_name().unwrap_or_default().to_string_lossy();
    let intact = Intact::open(engine, sample, Rules::default())?;
    if intact.table().is_some() {
        return Err(format!("{name}: nor reads this as a table, and cards are for logs only"));
    }
    let mut chance = Random::named(&format!("cards of {name}"));
    let before = intact.damage(&[])?;
    let all_real = real(&before).len();
    let each = all_real.min(MOST).max(LEAST + chance.index(3));
    let wanted = 2 * each + SPARE + chance.index(7);

    let mut best: Option<Attempt> = None;
    for apart in APART {
        let attempts = in_parallel(ATTEMPTS, |n| {
            let chance = Random::named(&format!("lines for the cards of {name}, {apart}, {n}"));
            attempt(&intact, &before, wanted, apart, chance)
        });
        for new in attempts {
            let Some(new) = new? else { continue };
            if best.as_ref().is_none_or(|best| new.planted.len() > best.planted.len()) {
                best = Some(new);
            }
        }
        if best.as_ref().is_some_and(|best| best.planted.len() == wanted) {
            break;
        }
    }
    let cards = best.as_ref().map(|best| deal(best, each, &mut chance)).unwrap_or_default();
    let count = |source| cards.iter().filter(|card: &&Card| card.source == source).count();
    if count(Source::Misplaced) < LEAST || count(Source::Planted) < LEAST {
        return Err(format!("{name}: nor would notice too few lines of this log. Leave it out"));
    }
    let left_out = all_real.saturating_sub(count(Source::Real));
    let lines = best.map(|best| best.copy.lines).unwrap_or_default();
    Ok(Deck { name: name.into(), lines, cards, left_out })
}

/// The reports that the untouched file has as well, each by the first line it names. What may lie
/// outside the file is no report.
fn real(copy: &Damaged) -> Vec<usize> {
    let mut reports = vec![];
    let mut first = vec![];
    for (at, seen) in copy.seen.iter().enumerate() {
        if seen.old && seen.label != Label::Edge && !reports.contains(&seen.report) {
            reports.push(seen.report);
            first.push(at);
        }
    }
    first
}

/// Deletes as many promised lines as are wanted, or as many as there can be, far from each other and
/// from the real reports. Each must be noticed though the others are gone as well, and no real report
/// may be lost. None if there is no room.
fn attempt(
    intact: &Intact,
    before: &Damaged,
    wanted: usize,
    apart: usize,
    mut chance: Random,
) -> Result<Option<Attempt>, String> {
    let mut promised: Vec<usize> = (0..intact.len()).filter(|&i| intact.mark(i) != b'v').collect();
    chance.shuffle(&mut promised);
    // Inside a wide place a deleted line is allowed, or there would often be no room at all.
    let near = |i: usize, seen: &Seen| {
        let (from, to) = seen.place;
        let line = i + 1;
        match seen.width() <= CLOSE {
            true => from < line + apart && line < to + apart,
            false => line.abs_diff(from) < apart || line.abs_diff(to) < apart,
        }
    };
    let reports: Vec<&Seen> = before.seen.iter().filter(|seen| seen.label != Label::Edge).collect();
    promised.retain(|&i| !reports.iter().any(|seen| near(i, seen)));
    let mut room: Vec<usize> = vec![];
    for i in promised {
        if room.iter().all(|j| i.abs_diff(*j) >= apart) {
            room.push(i);
        }
    }
    // With less room between them there may be enough.
    if room.len() < wanted && apart > APART[APART.len() - 1] {
        return Ok(None);
    }
    // A few at a time. If that silences an earlier one or a real report, then fewer.
    let all_real = real(before).len();
    let mut step = wanted.div_ceil(4);
    let mut best: Option<Attempt> = None;
    for _ in 0..TRIALS {
        let have = best.as_ref().map_or(&[][..], |best| &best.gone);
        step = step.min(wanted - have.len()).min(room.len());
        if step == 0 {
            break;
        }
        let more: Vec<usize> = room.drain(..step).collect();
        let mut gone = [have, &more].concat();
        gone.sort_unstable();
        let copy = intact.damage(&gone)?;
        let planted: Vec<usize> =
            (0..copy.seen.len()).filter(|&at| copy.seen[at].gone.is_some()).collect();
        let real = real(&copy);
        if planted.len() == gone.len() && real.len() == all_real {
            best = Some(Attempt { copy, gone, planted, real });
        } else if step > 1 {
            step = step.div_ceil(2);
            room.splice(..0, more);
        }
    }
    Ok(best)
}

/// Half of the deleted lines stay where they are, and the reports of the other half are moved. No
/// report is used twice: of two cards with the same words, one would have to be in a wrong place.
fn deal(from: &Attempt, each: usize, chance: &mut Random) -> Vec<Card> {
    let mut real = from.real.clone();
    chance.shuffle(&mut real);
    real.truncate(MOST);
    let mut planted = from.planted.clone();
    chance.shuffle(&mut planted);

    let wanted = each.min(planted.len() / 2);
    let mut moved = vec![];
    for &at in &planted {
        if moved.len() < wanted
            && let Some(place) = wrong_place(from, at, chance)
        {
            moved.push((at, place));
        }
    }
    planted.retain(|at| moved.iter().all(|(other, _)| other != at));
    planted.truncate(moved.len());

    let card = |source, at: usize, place| {
        let seen = &from.copy.seen[at];
        let line = seen.gone.map(|i| i + 1);
        let (names, label, code) = (seen.names.clone(), seen.label, seen.code.clone());
        Card { source, names, place, label, code, line }
    };
    let stays = |source, at: usize| card(source, at, from.copy.seen[at].place);
    let mut cards: Vec<Card> = real.into_iter().map(|at| stays(Source::Real, at)).collect();
    cards.extend(planted.into_iter().map(|at| stays(Source::Planted, at)));
    cards.extend(moved.into_iter().map(|(at, place)| card(Source::Misplaced, at, place)));
    chance.shuffle(&mut cards);
    cards
}

/// A random place as wide as that of the report, where nothing of its kind is absent. Half of them
/// are close to another report: real ones often stand close together, deleted lines never do.
fn wrong_place(from: &Attempt, at: usize, chance: &mut Random) -> Option<(usize, usize)> {
    let seen = &from.copy.seen;
    let (report, step) = (&seen[at], seen[at].width() + 1);
    let end = from.copy.lines.len() + 1;
    let others: Vec<usize> = from.real.iter().chain(&from.planted).copied().collect();
    let close = chance.chance(500);
    // At first, neither its true place nor another gap of its kind may be seen on the card.
    for room in [2 * page::AROUND, page::AROUND, 10] {
        for _ in 0..200 {
            let start = if close {
                let other = seen[chance.pick(&others)].place.0 as i64;
                usize::try_from(other + chance.range(-40..41)).ok()
            } else {
                Some(chance.index(end))
            };
            let place = start.map(|start| (start, start + step)).filter(|place| place.1 <= end);
            if let Some(place) = place.filter(|&place| is_wrong(from, report, place, room)) {
                return Some(place);
            }
        }
    }
    None
}

/// Nothing in this place, or within so many lines of it, could be what the report means. A narrow
/// place holds no gap at all.
fn is_wrong(from: &Attempt, report: &Seen, place: (usize, usize), room: usize) -> bool {
    let narrow = place.1 - place.0 - 1 <= CLOSE;
    let around = (place.0.saturating_sub(room), place.1 + room);
    let another = |other: &Seen| {
        let alike =
            other.code == report.code || other.names.iter().any(|name| report.names.contains(name));
        // A report may lie anywhere in a wide place, so that lines around it mean little.
        let far = if other.width() <= CLOSE && alike { around } else { place };
        overlap(far, other.place) && (alike || narrow && other.width() <= CLOSE)
    };
    // A deleted line stood below as many lines as are left before it.
    let holds = |(before, line): (usize, &usize)| {
        let gap = line - before;
        let fits = report.fits.contains(line);
        let (first, last) = if fits { around } else { place };
        first <= gap && gap < last && (narrow || fits)
    };
    !from.copy.seen.iter().any(another) && !from.gone.iter().enumerate().any(holds)
}

fn overlap(a: (usize, usize), b: (usize, usize)) -> bool {
    a.0.max(b.0) < a.1.min(b.1)
}
