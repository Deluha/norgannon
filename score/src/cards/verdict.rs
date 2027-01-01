//! `cargo score --judged`: what the verdicts are worth, and what they say about nor.
//!
//! Nothing is said about a single card until the round is known to count: whoever judges again must
//! not learn anything from a round that was thrown away.

use super::{Source, key_file};
use crate::trial::safe;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

/// Of the cards whose answer is known, this share of each sort must be judged right, in percent. The
/// two are not added up: "unknown" on every card would be right for all that were moved.
const ENOUGH: usize = 80;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Lost,
    Stopped,
    Ordinary,
    Edge,
    Nonsense,
    Unknown,
}

const VERDICTS: [(&str, Verdict); 6] = [
    ("lost", Verdict::Lost),
    ("stopped", Verdict::Stopped),
    ("ordinary", Verdict::Ordinary),
    ("edge", Verdict::Edge),
    ("nonsense", Verdict::Nonsense),
    ("unknown", Verdict::Unknown),
];

impl Verdict {
    /// The report is right.
    fn agrees(self) -> bool {
        matches!(self, Verdict::Lost | Verdict::Stopped)
    }
}

struct Key {
    round: String,
    /// Each text with the number of its lines, and of its real reports that have no card.
    texts: Vec<(String, usize, usize)>,
    cards: Vec<KnownCard>,
}

struct KnownCard {
    text: usize,
    source: Source,
    missing: bool,
}

/// True if the round counts.
pub fn judged(verdicts: &Path) -> Result<bool, String> {
    let read = |path: &Path| {
        std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
    };
    let path = key_file();
    let key = read(&path).map_err(|error| format!("{error}. Run cargo score --cards first"))?;
    let (text, counts) = compare(&key, &read(verdicts)?)?;
    print!("{text}");
    Ok(counts)
}

pub fn compare(key: &str, verdicts: &str) -> Result<(String, bool), String> {
    let key = read_key(key).ok_or("the key cannot be read. Run cargo score --cards again")?;
    let (verdicts, unquoted) = read_verdicts(verdicts, &key)?;
    let pairs = || key.cards.iter().zip(&verdicts);
    let known = |source: Source| {
        let of = || pairs().filter(move |(card, _)| card.source == source);
        let right = |(_, verdict): &(_, &Verdict)| verdict.agrees() == (source == Source::Planted);
        (of().filter(right).count(), of().count())
    };
    let (planted, misplaced) = (known(Source::Planted), known(Source::Misplaced));
    let both = (planted.0 + misplaced.0, planted.1 + misplaced.1);
    let is_enough = |(right, all): (usize, usize)| all > 0 && 100 * right >= ENOUGH * all;
    let counts = is_enough(planted) && is_enough(misplaced);

    let mut out = format!("Round {}: {} cards\n\n", key.round, key.cards.len());
    out += "Cards with a known answer               judged right\n";
    for (what, (right, all)) in [
        ("lines that were really deleted", planted),
        ("reports moved to a wrong place", misplaced),
        ("both together", both),
    ] {
        let share = (100 * right).checked_div(all).unwrap_or(0);
        let _ = writeln!(out, "  {what:<34} {right:>4} of {all:<4} {share:>3}%");
    }
    let _ = writeln!(out, "\nVerdicts without a line number, counted as unknown: {unquoted}");
    if !counts {
        let _ = writeln!(
            out,
            "\nTHE ROUND DOES NOT COUNT: it takes {ENOUGH}% of each of the two. Throw it away.\n\
             What it says about the real reports is not printed."
        );
        return Ok((out, false));
    }
    let _ = writeln!(out, "\nThe round counts: it takes {ENOUGH}% of each of the two.");

    // A label at a time: the cards, and how many of them are right.
    let tally = |text: Option<usize>, missing: bool| {
        let of = || {
            pairs().filter(move |(card, _)| {
                card.source == Source::Real
                    && card.missing == missing
                    && text.is_none_or(|text| card.text == text)
            })
        };
        format!("{:>4} of {:<4}", of().filter(|(_, v)| v.agrees()).count(), of().count())
    };
    let wide = key.texts.iter().map(|text| text.0.len()).max().unwrap_or(0).max(9);
    let _ = writeln!(out, "\nReal reports that are right: lost or stopped\n");
    let _ = writeln!(out, "  {:wide$}  {:<12}  {:<12}  no card", "", "missing", "unusual");
    for (at, (name, _, left_out)) in key.texts.iter().enumerate() {
        let (missing, unusual) = (tally(Some(at), true), tally(Some(at), false));
        let _ = writeln!(out, "  {name:wide$}  {missing:<12}  {unusual:<12}  {left_out}");
    }
    let left_out: usize = key.texts.iter().map(|text| text.2).sum();
    let (missing, unusual) = (tally(None, true), tally(None, false));
    let _ = writeln!(out, "  {:wide$}  {missing:<12}  {unusual:<12}  {left_out}", "all");

    let _ = write!(out, "\nVerdicts on the real reports\n\n  {:<8}", "");
    for (word, _) in VERDICTS {
        let _ = write!(out, "  {word:>8}");
    }
    out.push('\n');
    for (label, missing) in [("missing", true), ("unusual", false)] {
        let _ = write!(out, "  {label:<8}");
        for (_, verdict) in VERDICTS {
            let is = |(card, v): &(&KnownCard, &Verdict)| {
                card.source == Source::Real && card.missing == missing && **v == verdict
            };
            let _ = write!(out, "  {:>8}", pairs().filter(is).count());
        }
        out.push('\n');
    }
    let wrong =
        pairs().enumerate().filter(|(_, (card, v))| card.source == Source::Real && !v.agrees());
    let wrong: Vec<String> = wrong.map(|(at, _)| format!("{:03}", at + 1)).collect();
    if !wrong.is_empty() {
        let _ = writeln!(out, "\nReal reports that are not right, by card: {}", wrong.join(", "));
    }
    Ok((out, true))
}

fn read_key(key: &str) -> Option<Key> {
    let key: Value = serde_json::from_str(key).ok()?;
    let number = |of: &Value, field: &str| Some(of[field].as_u64()? as usize);
    let text = |of: &Value, field: &str| Some(of[field].as_str()?.to_string());
    let texts = key["texts"].as_array()?.iter();
    let texts = texts.map(|of| {
        Some((text(of, "name")?, number(of, "lines")?, number(of, "real_without_card")?))
    });
    let texts: Vec<(String, usize, usize)> = texts.collect::<Option<_>>()?;
    let sources = [Source::Real, Source::Planted, Source::Misplaced];
    let cards = key["cards"].as_array()?.iter().enumerate().map(|(at, of)| {
        let name = text(of, "text")?;
        let word = text(of, "source")?;
        let card = KnownCard {
            text: texts.iter().position(|text| text.0 == name)?,
            source: sources.into_iter().find(|source| source.word() == word)?,
            missing: text(of, "label")? == "missing",
        };
        (number(of, "card") == Some(at + 1)).then_some(card)
    });
    let cards = cards.collect::<Option<_>>()?;
    Some(Key { round: text(&key, "round")?, texts, cards })
}

/// One verdict for each card, in their order, and how many of them had no line number.
fn read_verdicts(text: &str, key: &Key) -> Result<(Vec<Verdict>, usize), String> {
    let plain = |line: &str| line.split('#').next().unwrap_or_default().trim().to_string();
    let first = text.lines().map(plain).find(|line| !line.is_empty()).unwrap_or_default();
    // Before anything else: all other mistakes may only come from this one.
    if first.split_whitespace().ne(["round", key.round.as_str()]) {
        return Err(format!(
            "the verdicts must begin with the line: round {}. If they name another round, they are \
             about other cards",
            key.round
        ));
    }
    let mut found: BTreeMap<usize, Verdict> = BTreeMap::new();
    let (mut begun, mut unquoted) = (false, 0);
    for (at, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or_default();
        let words: Vec<&str> =
            line.split([' ', '\t', ',', '\r']).filter(|x| !x.is_empty()).collect();
        let wrong = |why: &str| Err(format!("line {} of the verdicts: {why}", at + 1));
        let (card, verdict, quoted) = match words.as_slice() {
            [] => continue,
            ["round", _] if !begun => {
                begun = true;
                continue;
            }
            [card, verdict, quoted @ ..] => (*card, *verdict, quoted),
            _ => return wrong("a card, a verdict and line numbers, such as 012 lost 340 352"),
        };
        let Some(card) = card.parse().ok().filter(|n| (1..=key.cards.len()).contains(n)) else {
            return wrong(&format!("there is no card {}", safe(card)));
        };
        let word = verdict.to_lowercase();
        let Some((_, verdict)) = VERDICTS.into_iter().find(|(is, _)| *is == word) else {
            return wrong(&format!("{} is none of the six verdicts", safe(verdict)));
        };
        let (name, lines, _) = &key.texts[key.cards[card - 1].text];
        for quoted in quoted {
            if !quoted.parse().is_ok_and(|n: usize| (1..=*lines).contains(&n)) {
                return wrong(&format!("{name} has no line {}", safe(quoted)));
            }
        }
        unquoted += usize::from(quoted.is_empty());
        let verdict = if quoted.is_empty() { Verdict::Unknown } else { verdict };
        if found.insert(card, verdict).is_some() {
            return wrong(&format!("card {card:03} has a verdict already"));
        }
    }
    let absent = (1..=key.cards.len()).filter(|card| !found.contains_key(card));
    let absent: Vec<String> = absent.map(|card| format!("{card:03}")).collect();
    if !absent.is_empty() {
        return Err(format!("there is no verdict on these cards: {}", absent.join(", ")));
    }
    Ok((found.into_values().collect(), unquoted))
}
