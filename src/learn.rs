//! From the text of a file to all that nor has to say about it.

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::Cell;

#[cfg(feature = "like")]
use memchr::memrchr;

use crate::audit::{self, Heard, Letters, Promise, Promises, best_known};
use crate::groups::{ANY, Files, Groups};
use crate::hash::{self, Map, Seed};
use crate::kinds::{Kind, Kinds};
use crate::rebuild::Sources;
use crate::recount::{self, Evidence};
use crate::rules::guards::Guards;
use crate::rules::neighbours::{Neighbours, count_guards};
use crate::rules::rhythm::Rhythms;
use crate::rules::{
    Accounts, Family, Gap, Ghost, Label, Line, Model, Rule, Shelf, Verdict, hear, merge, price,
    rank,
};
use crate::sort::Sort;
use crate::tell::{Brief, Reason, Report, Said, Vanish, Writer, shared_values};
use crate::text;
use crate::time::{self, Moment};
use crate::whole::{self, Tried};
#[cfg(feature = "like")]
use crate::{Good, Problem};

/// Everything is ready to be printed.
#[derive(Default)]
pub struct Learned {
    pub reports: Vec<Report>,
    /// For each line, what nor would say if it were gone.
    pub promises: Vec<Promise>,
    /// For each line at most two reasons why it would be missed, and how many more there are. The
    /// reasons of line `i` are `reasons[first_reason[i]..first_reason[i + 1]]`. What many of them have in
    /// common stands in `habits`, and the kind of each line in `kind_of`.
    pub reasons: Vec<Brief>,
    pub habits: Vec<Reason>,
    pub kind_of: Vec<Kind>,
    pub first_reason: Vec<u32>,
    pub more: Vec<u8>,
    /// The text of each kind of line.
    pub kinds: Vec<String>,
    /// The shared value of each grouping, such as `job {?}`. `None` for the whole file.
    pub groupings: Vec<Option<String>>,
    /// How many lines of each grouping share their value with another one. 0 if the grouping is not
    /// worth naming: if it ties no two kinds of line together, or most of its values are seen once.
    pub tied: Vec<u32>,
    /// For each grouping but the whole file, the groups that were tried.
    pub tried: Vec<Vec<Tried>>,
    /// The kinds that have lines which could vanish, commonest first.
    pub vanish: Vec<Vanish>,
    /// The first and the last time, as the file writes them.
    pub span: Option<(Moment, Moment)>,
    /// Every line has a number already, and they run on.
    pub is_numbered: bool,
    /// The codes to be left out that some kind of line in the file has, each with the lines that
    /// were left out for it, and the silences.
    pub ignored: Vec<(String, u64, u64)>,
    /// For each grouping, how many groups of two lines or more it has.
    pub large: Vec<u32>,
    /// Some rule could call a line missing. Only known if several logs were read.
    pub has_habits: bool,
    /// How often a rule was asked.
    pub asked: u64,
}

/// Applies the habits of good runs to a log: the runs do not repeat each other, so it makes no sense to
/// compare their lines. Everything found is only unusual. Nothing is promised. docs/compare.md
/// section 2.
#[cfg(feature = "like")]
pub fn with_habits_of(
    good: &[Good],
    file: &[u8],
    ignore: &[&str],
    done: &dyn Fn(u32),
    seed: Seed,
) -> Result<Learned, Problem> {
    // The checked log comes first, so that its lines keep their numbers.
    let mut joined: Vec<u8> = Vec::new();
    let mut starts: Vec<u32> = Vec::new();
    let mut lines = 0;
    for text in core::iter::once(file).chain(good.iter().map(|run| run.bytes)) {
        // A last line that may be half written is left out.
        let text = text.strip_prefix(b"\xef\xbb\xbf").unwrap_or(text);
        let text = &text[..memrchr(b'\n', text).map_or(0, |end| end + 1)];
        starts.push(lines);
        joined.extend(text);
        lines += text::count(text, u32::MAX - lines)?;
    }
    let files = Files::several(starts, lines);
    let mut learned = match files.checked() {
        0 => Learned::default(),
        _ => learn_from(&joined, lines, Some(files), ignore, done, seed),
    };
    for report in &mut learned.reports {
        report.label = Label::Unusual;
    }
    // Nothing is promised, and the good runs are not spoken of.
    learned.promises = vec![Promise::Vanish; text::count(file, u32::MAX)? as usize];
    learned.vanish.clear();
    Ok(learned)
}

/// The first and the last time in a log.
#[cfg(feature = "like")]
pub fn span_of(file: &[u8]) -> Option<(Moment, Moment)> {
    let plain = text::without_colour(file);
    let mut lines: Vec<&[u8]> = text::lines(&plain).collect();
    if !plain.ends_with(b"\n") {
        lines.pop();
    }
    time::Reader::new(lines.iter().copied())?.times.span(&lines)
}

/// `all` is the number of lines in the file. A colour code behind the last one counts as one more.
/// `done` is told from time to time how much of the work is behind, in percent. The shares were
/// measured on a log of a million lines.
pub fn learn(file: &[u8], all: u32, ignore: &[&str], done: &dyn Fn(u32), seed: Seed) -> Learned {
    learn_from(file, all, None, ignore, done, seed)
}

/// If there are several logs, the first one is checked. The habits are learned from the others, and
/// only what is missing from the first is told.
fn learn_from(
    file: &[u8],
    all: u32,
    files: Option<Files>,
    ignore: &[&str],
    done: &dyn Fn(u32),
    seed: Seed,
) -> Learned {
    let plain = text::without_colour(file);
    let all = all as usize;
    // The last line may be half written. So the file is treated as if it ended before it.
    let end = plain.iter().rposition(|&byte| byte == b'\n').map_or(0, |end| end + 1);
    let text = &plain[..end];
    done(1);
    let mut reader = time::Reader::new(text::lines(text));
    let parts = text::lines(text).map(|line| match &mut reader {
        Some(reader) => reader.cut(line),
        None => [line, &[][..]],
    });
    let kinds = Kinds::find(parts, seed);
    let times = reader.and_then(time::Reader::finish);
    let files = &files.unwrap_or_else(|| Files::one(kinds.lines()));
    let checked = files.checked();
    done(10);
    let mut rhythms = Rhythms::new(&kinds, times.as_ref(), files);
    let groups = Groups::find(&kinds, rhythms.counter.map(|counter| counter.slot), files, seed);
    let mut model = Model { kinds, groups, asked: Cell::default() };

    let hash = |kind| hash::of_bytes(model.kinds.text(kind));
    let numbered = rhythms.counter.map(|_| hash::of_bytes(NUMBERED));
    let codes = codes((0..model.kinds.count() as Kind).map(hash).chain(numbered));
    let is_ignored = |ghost: &Ghost| ignore.contains(&code_of(&codes, ghost.kind()));

    done(18);
    let mut rules = Neighbours::new(&model, &[], seed);
    let mut raw = rules.missing_now();
    done(33);
    let placed = rules.placed();
    let nearly = rules.nearly_seen();
    let close = rules.close();
    let mut guards = Guards::new(seed);
    rules.guards(&mut guards);
    done(57);
    let held_back = rules.held_back();
    let at_the_edge = rules.at_the_edge();
    drop(rules);
    raw.extend(rhythms.listen(&model, &mut guards));
    let is_torn = |gap: &Gap| match (gap.left, gap.right) {
        (Some(left), Some(right)) => !files.are_together(left, right),
        _ => false,
    };
    raw.retain(|ghost| !is_torn(&ghost.gap));
    done(65);
    if files.count() > 1 {
        guards.keep(|left, right| files.are_together(left, right));
    }
    guards.sort();
    let guards_here = guards.split(checked);
    let mut accounts = count_guards(&guards, guards.of_lines(), &model, seed);
    for rule in &nearly {
        accounts.entry(*rule).or_default().nearly += 1;
    }
    for ghost in &close {
        accounts.entry(ghost.rule).or_default().close += 1;
    }
    let Verdict { mut missing, mut unusual, mut edge } =
        hear(&raw, &placed, &at_the_edge, &mut accounts, &model.kinds, files, seed);
    if checked > 0 {
        // Only what the good runs hold 20 times as often as not. A weaker habit of theirs is no news.
        missing.retain(|ghost| is_inside(ghost, checked, &model));
        let here = guards_here.chunk_by(|a, b| a.line == b.line);
        let here = count_guards(&guards, here, &model, seed);
        let holds_here = habits_that_hold(&raw, here, checked, &model, seed);
        missing.retain(|ghost| holds_here(&ghost.rule));
        // Where a job ends, nothing but the end of its log limits the place. The good runs begin there.
        missing.iter_mut().for_each(|ghost| ghost.gap.hi = ghost.gap.hi.min(checked));
        // But a clock that stops is never more than unusual.
        unusual.retain(|ghost| ghost.is_stop && is_inside(ghost, checked, &model));
        unusual.iter_mut().for_each(|ghost| ghost.gap.hi = ghost.gap.hi.min(checked + 1));
        edge.clear();
    }
    let has_habits = accounts.iter().any(|(rule, account)| {
        u64::from(account.guards) >= price(rule.family, account.ghosts.max(1))
    });
    let [missing, unusual, edge] = [missing, unusual, edge].map(|ghosts| merge(&ghosts));
    done(68);
    let recount = recount::count_anew(&mut model, [&raw, &close], &guards, &accounts, seed);
    let evidence = Evidence::new(&model, [&raw, &close], &guards, &accounts, seed);
    // Nobody asks for these any more, and some are long.
    drop((raw, close, placed, at_the_edge, nearly, guards_here));
    done(69);
    let letters = Letters::new(&model.kinds);
    let heard = Heard {
        recount: &recount,
        rhythms: &rhythms,
        guards: &guards,
        accounts: &accounts,
        missing: &missing,
        held_back: &held_back,
        letters: &letters,
    };
    let mut sources = Sources::new(&model, seed);
    let is_promised = checked == 0;
    let Promises { all: mut promises, reasons, habits, mut first_reason, mut more } =
        match is_promised {
            true => audit::promises(&model, &heard, is_ignored, &mut sources),
            false => Promises::default(),
        };
    done(88);
    let tried = match is_promised {
        true => whole::try_groups(&mut model, &heard, &evidence, is_ignored, seed),
        false => Vec::new(),
    };
    done(98);
    promises.resize(all, Promise::Vanish);
    first_reason.resize(all + 1, reasons.len() as u32);
    more.resize(all, 0);

    let mut ignored: Vec<(String, u64, u64)> = Vec::new();
    for code in codes.iter().filter(|code| ignore.contains(&code.as_str())) {
        ignored.push((code.clone(), 0, 0));
    }
    ignored.order();
    let groupings = shared_values(&model, seed);
    let stamped = times.as_ref().map_or(&[][..], |times| &times.stamped);
    let stamped: Vec<u32> = (0..).zip(stamped).filter(|x| *x.1).map(|x| x.0).collect();
    let lines: Vec<&[u8]> = text::lines(text).collect();
    let ms = times.as_ref().map_or(&[][..], |times| &times.ms);
    let has_fractions = ms.iter().any(|ms| ms % 1000 != 0);
    let writer = Writer {
        unit: times.as_ref().filter(|_| !has_fractions).map_or(0, |times| times.unit()),
        stamped: &stamped,
        model: &model,
        rhythms: &rhythms,
        lines: &lines,
        times: times.as_ref(),
        codes: &codes,
        groupings: &groupings,
    };
    let mut reports = Vec::new();
    for (label, mut lines) in
        [(Label::Missing, missing), (Label::Unusual, unusual), (Label::Edge, edge)]
    {
        rank(&mut lines, &accounts);
        // Each ghost comes with the one whose gap knows most about its words.
        let first = |line: &Line| {
            let known = line.ghosts.iter().min_by(|x, y| best_known(x, y));
            (line.ghosts[0], *known.unwrap_or(&line.ghosts[0]))
        };
        let with_all = |line| {
            let (ghost, known): (Ghost, Ghost) = first(line);
            (ghost, known, &line.ghosts[..])
        };
        let mut ghosts: Vec<Said> = lines.iter().map(with_all).collect();
        // A line inside a long gap is counted with the gap.
        let long = ghosts.iter().filter(|x| x.0.is_long()).map(|x| (x.0, 0));
        let long = Shelf::new(long);
        for (ghost, ..) in ghosts.iter().filter(|x| label != Label::Edge && is_ignored(&x.0)) {
            let mut around = long.overlapping(ghost.gap.lo, ghost.gap.hi);
            let is_inside =
                !ghost.is_long() && around.any(|(x, _)| [ANY, ghost.kind()].contains(&x.kind()));
            let code = code_of(&codes, ghost.kind());
            if let Ok(at) = ignored.binary_search_by(|x| x.0.as_str().cmp(code)) {
                if is_stopped_clock(ghost) {
                    ignored[at].2 += 1;
                } else if !is_inside {
                    ignored[at].1 += ghost.numbers.map_or(1, |numbers| u64::from(numbers.lines));
                }
            }
        }
        ghosts.retain(|x| !is_ignored(&x.0));
        drop_nested(&mut ghosts);
        writer.reports(label, &ghosts, &mut sources, seed, &mut reports);
    }
    let vanish = writer.vanish(&promises);
    let span = writer.whole_span();
    let kinds = (0..model.kinds.count() as Kind).map(|kind| writer.common_name(kind).text());
    let kinds = kinds.collect();
    let tied = model.groups.all.iter().map(|table| table.tied(&model.kinds)).collect();
    Learned {
        reports,
        promises,
        reasons,
        habits,
        kind_of: (0..model.kinds.lines()).map(|line| model.kinds.of(line)).collect(),
        first_reason,
        more,
        kinds,
        groupings,
        tied,
        large: model.groups.all.iter().map(|table| table.large()).collect(),
        tried,
        vanish,
        span,
        is_numbered: rhythms.counter.is_some(),
        has_habits,
        ignored,
        asked: model.asked.get(),
    }
}

/// Traffic changes: the login attempts of one hour come every two seconds, and those of another do not.
/// A habit of the good runs that fails in the checked log more often than it holds there is none of
/// its habits. But if it has no such line at all, they have all been lost, or are not written any more,
/// and that is worth a word.
fn habits_that_hold(
    raw: &[Ghost],
    here: Accounts,
    checked: u32,
    model: &Model,
    seed: Seed,
) -> impl Fn(&Rule) -> bool {
    let mut balance: Map<Rule, (u32, u32)> = seed.map();
    for (rule, account) in here {
        balance.entry(rule).or_default().0 = account.guards;
    }
    for ghost in raw.iter().filter(|ghost| ghost.gap.lo < checked && !ghost.is_stop) {
        balance.entry(ghost.rule).or_default().1 += 1;
    }
    let is_here = |kind: Kind| kind == ANY || model.kinds.lines_of(kind)[0] < checked;
    balance.retain(|rule, (held, failed)| held < failed && is_here(rule.expects));
    move |rule| !balance.contains_key(rule)
}

/// Does this line belong into the log that is checked, and does the reasoning rest on its lines only?
fn is_inside(ghost: &Ghost, checked: u32, model: &Model) -> bool {
    let Gap { left, right, .. } = ghost.gap;
    let is_in = left.or(right).is_some_and(|line| line < checked);
    is_in
        && ghost.gap.lo < checked
        && Reason::new(ghost, model).because().all(|line| line <= checked)
}

/// Where every line has a number, a long gap in the numbers tells of all lines that are missing. A long
/// gap in the numbers of one kind of line, in the same place, would count some of them again.
fn drop_nested(ghosts: &mut Vec<Said>) {
    let long = ghosts.iter().map(|x| &x.0).filter(|ghost| ghost.is_long() && ghost.kind() == ANY);
    let long = Shelf::new(long.map(|ghost| (*ghost, 0)));
    let lines = |ghost: &Ghost| ghost.numbers.map_or(0, |numbers| numbers.lines);
    ghosts.retain(|(ghost, ..)| {
        let mut around = long.overlapping(ghost.gap.lo, ghost.gap.hi);
        !ghost.is_long() || ghost.kind() == ANY || !around.any(|x| lines(&x.0) >= lines(ghost))
    });
}

/// What the code is made from if only the number of a line is known. No kind has this text.
const NUMBERED: &[u8] = b"\nrunning number";

/// The code for a missing number stands behind those of the kinds.
pub fn code_of(codes: &[String], kind: Kind) -> &str {
    if kind == ANY { &codes[codes.len() - 1] } else { &codes[kind as usize] }
}

/// A short name for each kind, made from its fixed words only, so it stays the same while the file
/// grows. If two kinds have the same one, both get a longer one.
pub fn codes(hashes: impl Iterator<Item = u64>) -> Vec<String> {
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
    order.order_by(|&x, &y| long[x].cmp(&long[y]));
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

pub fn is_stopped_clock(ghost: &Ghost) -> bool {
    ghost.is_stop && ghost.rule.family == Family::Clock
}

impl Learned {
    pub fn reasons_of(&self, line: usize) -> Vec<Reason> {
        let [from, to] = [self.first_reason[line], self.first_reason[line + 1]];
        let kind = |line: u32| self.kind_of[line as usize];
        let reasons = self.reasons[from as usize..to as usize].iter();
        reasons.map(|brief| self.habits[brief.habit as usize].at(brief, kind)).collect()
    }

    /// Lines labelled missing.
    pub fn missing(&self) -> u64 {
        self.count(Label::Missing)
    }

    pub fn count(&self, label: Label) -> u64 {
        let reports = self.reports.iter().filter(|report| report.label == label);
        reports.map(|report| report.count).sum()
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
