//! Writes everything the web page shows as one JSON object. For each record it holds the marks
//! and the reasons behind them, worked out from the intact file, and beside them what was really
//! reported once each line had been deleted and the rest learnt from nothing.
//!
//! Times are minutes since the midnight before; line numbers count from 0.

use crate::model::{Kind, Model, ANY, END, START, WHOLE};
use crate::price::{merge, Opened};
use crate::rules::{Family, Ghost};
use crate::score::*;
use std::collections::BTreeSet;

const MINUTE: i64 = 60_000;
/// Whose visit the page takes out whole.
const VISITOR: &str = "Quill";

/// A missing line, placed in the intact file.
struct Shown {
    text: String,
    /// It is drawn directly after this line, and belongs somewhere between `lo` and `hi`.
    place: usize,
    lo: usize,
    hi: usize,
    time: i64,
    /// The rule behind it.
    why: String,
}

/// What the page needs to know about one line.
struct Row {
    fate: &'static str,
    reasons: Vec<(String, Vec<usize>)>,
    more: usize,
    outcome: &'static str,
    /// Ghosts that the untouched file does not show, the removed line's own first.
    ghosts: Vec<Shown>,
    /// The ghosts that the untouched file shows too, if their words or places are now different.
    others: Option<Vec<Shown>>,
    /// How many other lines would now be marked differently.
    flips: usize,
}

pub fn write(args: &[String]) {
    let mut records = vec![];
    for arg in args {
        let (name, path) = arg.split_once('=').expect("NAME=FILE");
        let intact = Intact::open(path);
        let lines: Vec<usize> = (0..intact.record.lines.len()).collect();
        let marks: Vec<&'static str> = lines.iter().map(|&i| fate(&intact, i)).collect();
        let rows = in_parallel(&lines, |i| row(&intact, &marks, i));
        report(name, &rows);
        records.push(format!("{}:{}", quote(name), record(&intact, &rows)));
    }
    println!("{{{}}}", records.join(",\n"));
}

/// The verdict for one line, worked out from the intact file.
fn fate(intact: &Intact, i: usize) -> &'static str {
    match (intact.opened.promises[i].is_empty(), intact.says_rebuild(i)) {
        (true, _) => "vanish",
        // The audit still has the line, so it knows when what it would write is wrong.
        (false, Some(true)) => "rebuild",
        (false, _) => "notice",
    }
}

fn row(intact: &Intact, marks: &[&'static str], i: usize) -> Row {
    let gone = BTreeSet::from([i]);
    let trial = intact.delete_one(i);
    let after = Reopened::without(&intact.record, &gone);
    let (ghosts, others) = news(intact, &after, &gone);
    // The strict scorer has the last word on what happened to the line itself. A line that would
    // vanish must leave no new ghost at all.
    let outcome = match (trial.noticed, trial.rebuilt) {
        (true, Some(true)) => "rebuild",
        (true, _) => "notice",
        (false, _) if ghosts.is_empty() => "vanish",
        (false, _) => "something else",
    };
    let now = Intact {
        opened: after.opened,
        record: intact.record.without(&gone).0,
        known: BTreeSet::new(),
    };
    let flips = after.was.iter().enumerate().filter(|&(at, &was)| fate(&now, at) != marks[was]);
    let flips = flips.count();
    let (reasons, more) = reasons(&intact.opened, i);
    Row { fate: marks[i], reasons, more, outcome, ghosts, others, flips }
}

/// The ghosts that appeared with a deletion, and those of the untouched file if they changed.
fn news(
    intact: &Intact,
    after: &Reopened,
    gone: &BTreeSet<usize>,
) -> (Vec<Shown>, Option<Vec<Shown>>) {
    // A ghost is known by its kind and key. Its window may shift by a line or two, because the
    // reach of a group is learnt again.
    let is_known = |g: &Ghost| {
        let s = after.sighting(g);
        intact.known.iter().any(|k| k.same_as(&s) && k.key == s.key && k.lo < s.hi && s.lo < k.hi)
    };
    let (old, new): (Vec<Ghost>, Vec<Ghost>) =
        after.opened.ghosts.iter().cloned().partition(is_known);
    let mut shown = show(after, new);
    shown.sort_by_key(|s| !gone.iter().any(|&i| s.lo < i && i < s.hi));
    let whole = Reopened::without(&intact.record, &BTreeSet::new());
    let others = show(after, old);
    let words = |s: &[Shown]| -> Vec<_> { s.iter().map(|s| (s.text.clone(), s.place)).collect() };
    let same = words(&others) == words(&show(&whole, whole.opened.ghosts.clone()));
    (shown, (!same).then_some(others))
}

/// One entry for each missing line, written from the witness the scorer would choose.
fn show(after: &Reopened, ghosts: Vec<Ghost>) -> Vec<Shown> {
    let model = &after.opened.model;
    let one_each = merge(ghosts.clone());
    let entry = |best: &Ghost| {
        // The other ghosts that `merge` took for the same line.
        let same: Vec<&Ghost> =
            ghosts.iter().filter(|&g| merge(vec![best.clone(), g.clone()]).len() == 1).collect();
        let witness = best_witness(&same).unwrap_or(best);
        // Every one of them is right about the window, so the line stands where they overlap.
        let lo = same.iter().map(|g| g.lo).max().unwrap();
        let hi = same.iter().map(|g| g.hi).min().unwrap().max(lo + 1);
        // How many lines are missing from the same silence.
        let alike = |g: &&Ghost| g.rule == witness.rule && g.left == witness.left;
        let missing = ghosts.iter().filter(alike).map(|g| g.nth).max().unwrap_or(1);
        let (time, early) = due(model, witness, missing, lo, hi);
        // Among lines of the same minute it stands as close to its witness as it can.
        let ahead = |j: usize| model.lines[j].time < time || !early && model.lines[j].time == time;
        let place = (lo + 1..hi).take_while(|&j| ahead(j)).last().unwrap_or(lo);
        let was = |i: usize| after.was.get(i).copied().unwrap_or(after.before);
        Shown {
            text: text_of(model, witness),
            place: was(place),
            lo: was(lo),
            hi: was(hi),
            time: time / MINUTE,
            why: say(model, witness),
        }
    };
    one_each.iter().map(entry).collect()
}

/// When a missing line probably happened. In a rhythm: evenly spread between the two lines that
/// frame the silence. Otherwise: the usual distance from the witness that usually stands nearer.
/// Also says whether that witness is the line before.
fn due(model: &Model, ghost: &Ghost, missing: usize, lo: usize, hi: usize) -> (i64, bool) {
    let time = |i: usize| model.lines[i].time;
    let grouping = &model.groupings[ghost.rule.grouping];
    let usual = |a: Kind, b: Kind| {
        let places = grouping.places.get(&(a, b)).into_iter().flatten();
        let mut steps: Vec<i64> =
            places.map(|&(x, y)| time(y as usize) - time(x as usize)).collect();
        steps.sort_unstable();
        steps.get(steps.len() / 2).copied()
    };
    let kind = ghost.kind();
    // A line placed after others that are missing too: add up the usual distances.
    let chain: Vec<_> = ghost.via.iter().chain([&ghost.rule]).collect();
    let forward = chain.iter().all(|r| r.family == Family::After);
    let guess = match (ghost.rule.family, ghost.left, ghost.right) {
        _ if chain.len() > 1 && forward => {
            let steps: Option<Vec<i64>> = chain.iter().map(|r| usual(r.beside, r.kind)).collect();
            steps.map(|s| (time(lo) + s.iter().sum::<i64>(), true))
        }
        (Family::Number | Family::Clock, Some(l), Some(r)) => {
            Some((time(l) + ghost.nth as i64 * (time(r) - time(l)) / (missing as i64 + 1), false))
        }
        _ => {
            let from_left =
                ghost.left.and_then(|l| usual(model.kind(l), kind).map(|d| (d, time(l) + d, true)));
            let from_right = ghost
                .right
                .and_then(|r| usual(kind, model.kind(r)).map(|d| (d, time(r) - d, false)));
            from_left.into_iter().chain(from_right).min_by_key(|x| x.0).map(|x| (x.1, x.2))
        }
    };
    let end = time(hi.min(model.lines.len() - 1));
    let (guess, early) = guess.unwrap_or((time(lo), true));
    (guess.clamp(time(lo), end.max(time(lo))), early)
}

/// At most two reasons for a mark, each with the lines it rests on, and how many more there are.
fn reasons(opened: &Opened, i: usize) -> (Vec<(String, Vec<usize>)>, usize) {
    let model = &opened.model;
    let promises = &opened.promises[i];
    if promises.is_empty() {
        let alike = &model.lines_of[model.kind(i) as usize];
        let same = alike.len();
        let why = if i == 0 || i + 1 == model.lines.len() {
            "It stands at the edge of the record. I need something on both sides.".to_string()
        } else if same == 1 {
            "This line was written once. Nothing tells me when to expect it.".to_string()
        } else if alike[0] == i || alike[same - 1] == i {
            let end = if alike[0] == i { "first" } else { "last" };
            format!("It is the {end} of {same} lines like it. A gap needs one on both sides.")
        } else {
            format!("There are {same} lines like it, but no habit strong enough to miss this one.")
        };
        return (vec![(why, vec![])], 0);
    }
    let mut order: Vec<&Ghost> = promises.iter().collect();
    // The plainest first: a rule about one neighbour, or a rhythm, before a rule about two.
    let two_sided = |g: &Ghost| matches!(g.rule.family, Family::Between | Family::BetweenAfterTwo);
    order.sort_by(|a, b| two_sided(a).cmp(&two_sided(b)).then(b.score.total_cmp(&a.score)));
    let mut out: Vec<(String, Vec<usize>)> = vec![];
    for ghost in order {
        let reason = (say(model, ghost), ghost.left.into_iter().chain(ghost.right).collect());
        if !out.iter().any(|x| habit(&x.0) == habit(&reason.0)) {
            out.push(reason);
        }
    }
    let more = out.len().saturating_sub(2);
    out.truncate(2);
    (out, more)
}

/// A sentence without its count and its "For the same name": the same habit is told only once,
/// although it may be found both in the whole file and among lines sharing a name.
fn habit(sentence: &str) -> &str {
    let words = sentence.rsplit_once(". ").map_or(sentence, |x| x.0);
    words.strip_prefix("For the same ").and_then(|w| w.split_once(", ")).map_or(words, |x| x.1)
}

/// A rule as a sentence, with how often it held in this file.
fn say(model: &Model, ghost: &Ghost) -> String {
    let grouping = &model.groupings[ghost.rule.grouping];
    let pair = |a, b| grouping.pairs.get(&(a, b)).copied().unwrap_or(0);
    let kind = ghost.kind();
    let name = |k: Kind| match k {
        ANY => "a line".to_string(),
        k => format!("\"{}\"", model.kinds[k as usize].replace("<*>", "...")),
    };
    // Lines are tied together by a shared value: say whether it is a name or a number.
    let tie = match ghost.key {
        WHOLE => "",
        key if model.numbers[key as usize].is_some() => "For the same number, ",
        _ => "For the same name, ",
    };
    let me = name(kind);
    let of = |n: u32, all: u32| format!("{n} of {all} times.");
    let side = |line: Option<usize>, edge: Kind| line.map_or(edge, |l| model.kind(l));
    let (mut a, mut b) = (side(ghost.left, START), side(ghost.right, END));
    // Beside a line that was only placed, its kind is known to the rule alone.
    match ghost.rule.family {
        Family::After => a = ghost.rule.beside,
        Family::Before => b = ghost.rule.beside,
        _ => {}
    }
    let followed = |a| grouping.followed.get(&a).copied().unwrap_or(0);
    let preceded = |b| grouping.preceded.get(&b).copied().unwrap_or(0);
    let triple = |x, y, z| grouping.triples.get(&(x, y, z)).copied().unwrap_or(0);
    let text = match ghost.rule.family {
        Family::Number => {
            let slot = ghost_slot(model, ghost);
            let rhythm = slot.map(|s| grouping.rhythms[&s]).expect("a rhythm has a column");
            let by = if rhythm.step == 1 { "one".into() } else { rhythm.step.to_string() };
            format!("{me} counts up by {by}. {}", of(rhythm.regular as u32, rhythm.total as u32))
        }
        Family::Clock => {
            let rhythm = grouping.rhythms[&(kind, crate::model::Beat::Clock)];
            let every = rhythm.step / MINUTE;
            format!(
                "{me} comes every {every} minutes. {}",
                of(rhythm.regular as u32, rhythm.total as u32)
            )
        }
        Family::After if a == START => {
            format!("the first line is {me}. {}", of(pair(START, kind), followed(START)))
        }
        Family::After => {
            format!("{} is followed by {me}. {}", name(a), of(pair(a, kind), followed(a)))
        }
        Family::Before if b == END => {
            format!("the last line is {me}. {}", of(pair(kind, END), preceded(END)))
        }
        Family::Before => {
            format!("{} comes after {me}. {}", name(b), of(pair(kind, b), preceded(b)))
        }
        Family::Between | Family::BetweenAfterTwo => {
            let held = triple(a, kind, b);
            let count = of(held, held + pair(a, b));
            match (a, b) {
                (START, b) => format!("{me} comes first, before {}. {count}", name(b)),
                (a, END) => format!("{me} comes last, after {}. {count}", name(a)),
                (a, b) => format!("{me} comes between {} and {}. {count}", name(a), name(b)),
            }
        }
    };
    if tie.is_empty() {
        text[..1].to_uppercase() + &text[1..]
    } else {
        tie.to_string() + &text
    }
}

/// The column whose numbers a promise of the Number family counts on: the first one of its kind
/// that is regular enough.
fn ghost_slot(model: &Model, ghost: &Ghost) -> Option<(Kind, crate::model::Beat)> {
    let rhythms = &model.groupings[ghost.rule.grouping].rhythms;
    let slots = (0..8).map(|s| (ghost.kind(), crate::model::Beat::Number(s)));
    slots.filter(|s| rhythms.contains_key(s)).max_by_key(|s| {
        (rhythms[s].regular * 1000 / rhythms[s].total.max(1), std::cmp::Reverse(s.1))
    })
}

fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c < ' ' => out += &format!("\\u{:04x}", c as u32),
            c => out.push(c),
        }
    }
    out + "\""
}

fn list<T>(items: &[T], show: impl Fn(&T) -> String) -> String {
    format!("[{}]", items.iter().map(show).collect::<Vec<_>>().join(","))
}

fn shown(s: &Shown) -> String {
    let Shown { text, place, lo, hi, time, why } = s;
    let (text, why) = (quote(text), quote(why));
    format!(
        "{{\"text\":{text},\"place\":{place},\"lo\":{lo},\"hi\":{hi},\"time\":{time},\"why\":{why}}}"
    )
}

/// The ghosts of the untouched file after a removal: `null` when they are the same as before.
fn others(ghosts: &Option<Vec<Shown>>) -> String {
    ghosts.as_ref().map_or("null".into(), |g| list(g, shown))
}

fn record(intact: &Intact, rows: &[Row]) -> String {
    let line = |i: &usize| {
        let row = &rows[*i];
        let why = list(&row.reasons, |(say, on)| {
            format!("{{\"say\":{},\"on\":{}}}", quote(say), list(on, |n| n.to_string()))
        });
        format!(
            "\n{{\"time\":{},\"text\":{},\"fate\":{},\"why\":{why},\"more\":{},\"outcome\":{},\
             \"kept\":{},\"ghosts\":{},\"others\":{},\"flips\":{}}}",
            intact.record.times[*i] / MINUTE,
            quote(&intact.record.lines[*i]),
            quote(row.fate),
            row.more,
            quote(row.outcome),
            row.fate == row.outcome,
            list(&row.ghosts, shown),
            others(&row.others),
            row.flips
        )
    };
    let numbers: Vec<usize> = (0..rows.len()).collect();
    let whole = Reopened::without(&intact.record, &BTreeSet::new());
    let ghosts = show(&whole, whole.opened.ghosts.clone());
    let visit = visit(intact, VISITOR);
    let after = Reopened::without(&intact.record, &visit);
    let (found, changed) = news(intact, &after, &visit);
    let visit: Vec<usize> = visit.into_iter().collect();
    // The same for every visitor but the last, who stands too near the end to be judged.
    let mut who = visitors(intact);
    who.pop();
    let taken = |w: &&String| {
        let gone = self::visit(intact, w);
        !news(intact, &Reopened::without(&intact.record, &gone), &gone).0.is_empty()
    };
    let noticed = who.iter().filter(taken).count();
    format!(
        "{{\"ghosts\":{},\n\"visit\":{{\"who\":{},\"gone\":{},\"ghosts\":{},\"others\":{}}},\n\
         \"visits\":{{\"all\":{},\"noticed\":{noticed}}},\n\"lines\":{}}}",
        list(&ghosts, shown),
        quote(VISITOR),
        list(&visit, |n| n.to_string()),
        list(&found, shown),
        others(&changed),
        who.len(),
        list(&numbers, line)
    )
}

/// Everyone the door was opened by, in order.
fn visitors(intact: &Intact) -> Vec<String> {
    let doors = intact.record.lines.iter().filter_map(|l| l.strip_prefix("door: opened by "));
    doors.filter_map(|l| l.split(' ').next()).map(String::from).collect()
}

/// The lines of one visit, from the door opening to the door closing. Bells and remarks stay:
/// they do not belong to the visitor.
fn visit(intact: &Intact, who: &str) -> BTreeSet<usize> {
    let is = |i: &usize, label: &str| intact.record.labels[*i] == label;
    let n = intact.record.lines.len();
    let named = |i: &usize| intact.record.lines[*i].split([' ', ',']).any(|w| w == who);
    let start = (0..n).find(|i| is(i, "open") && named(i)).expect("the visitor comes");
    let end = (start..n).find(|i| is(i, "close")).expect("and leaves");
    (start..=end).filter(|i| !is(i, "bell") && !is(i, "note")).collect()
}

/// A summary for the person at the terminal, on the error stream.
fn report(name: &str, rows: &[Row]) {
    let n = rows.len();
    let count = |f: &dyn Fn(&Row) -> bool| rows.iter().filter(|r| f(r)).count();
    let share = |fate: &str| 100.0 * count(&|r| r.fate == fate) as f64 / n as f64;
    eprintln!(
        "{name}: {n} lines; rebuild {:.1}%, notice {:.1}%, vanish {:.1}%; {} marks kept; \
         {} removals change another ghost, {} show more than one; marks flipped by one removal: \
         {:.2}% on average, {} at most",
        share("rebuild"),
        share("notice"),
        share("vanish"),
        count(&|r| r.fate == r.outcome),
        count(&|r| r.others.is_some()),
        count(&|r| r.ghosts.len() > 1),
        100.0 * rows.iter().map(|r| r.flips).sum::<usize>() as f64 / (n * (n - 1)) as f64,
        rows.iter().map(|r| r.flips).max().unwrap_or(0)
    );
    for (i, row) in
        rows.iter().enumerate().filter(|(_, r)| r.fate != r.outcome || r.others.is_some())
    {
        eprintln!(
            "  line {}: marked {}, was {}, others stay {}",
            i + 1,
            row.fate,
            row.outcome,
            row.others.is_none()
        );
    }
}
