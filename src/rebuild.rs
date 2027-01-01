//! Filling in the words of a missing line. docs/engine.md section 11.
//!
//! Every source of a word is tried on the other lines of that kind, where the answer is known. How
//! often each was right is counted once, with all examples. For a line under test, the few
//! examples that it takes part in are taken out again, and the ones that its loss would make are
//! added. So the answer is the same as after a real loss.
//!
//! Only sources that are right nine times in ten matter. Whatever is right that often is right in
//! more than half of all examples, also before the few are taken out. So only the words and steps
//! with such a majority are kept, and finding a majority needs no table of all that was seen.

use alloc::vec;
use alloc::vec::Vec;

use crate::hash::{self, Map, Seed};
use crate::kinds::{Kind, Value};
use crate::rules::{Fraction, Gap, Model};
use crate::settings::{FEW_EXAMPLES, MOVED, SAMPLED_GROUPS, SURE_TENTHS, TRIED_SLOTS};
use crate::sort::Sort;

/// A value that is no whole number, or too long for one. All others are so short that the
/// difference of two always fits.
const NO_NUMBER: i64 = i64::MIN;
const LONGEST_NUMBER: usize = 18;

/// Which source a word comes from. Of two that are equally sure, the first in this list wins.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Source {
    /// The commonest value in this position.
    Commonest,
    /// The line before the gap, and the one after it.
    Left,
    Right,
    /// The previous and the next line of the same kind.
    Previous,
    Next,
    /// Those two, where they agree.
    Agreeing,
    /// The nearest lines of the same group, one of each kind.
    SameGroup,
    /// A rule that counts. It has the last word.
    Counted,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Word {
    Seen(Value),
    /// Written with zeros in front until it is so wide.
    Number(i64, usize),
}

/// A word that is sure enough to be printed.
#[derive(Clone, Copy, Debug)]
struct Guess {
    word: Word,
    source: Source,
    right: u32,
    tried: u32,
}

/// So often right out of so many: `(right + 1/2) / (tried + 1)`.
fn confidence(right: u32, tried: u32) -> Fraction {
    Fraction(2 * u64::from(right) + 1, 2 * (u64::from(tried) + 1))
}

fn is_sure(right: u32, tried: u32) -> bool {
    confidence(right, tried).compare(Fraction(SURE_TENTHS, 10)).is_ge()
}

/// Two lines, the second of which is or could be a line of the kind to be filled in.
type Example = (u32, u32);

/// In most examples, slot `y` of the second line is slot `x` of the first, plus `step`. If the
/// step is 0, it is the very same word.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Habit {
    x: u32,
    y: u32,
    step: i64,
    held: u32,
}

/// What a number of examples say.
enum Tally {
    /// So few that they are counted anew each time.
    Few(Vec<Example>),
    Many {
        tried: u32,
        habits: Vec<Habit>,
    },
}

/// While habits are counted: one pair of slots.
#[derive(Clone, Copy, Default)]
struct Cell {
    same: u32,
    step: i64,
    votes: u32,
    held: u32,
}

/// The examples that go with the line under test, and those that its loss makes.
#[derive(Default)]
struct Change {
    gone: Vec<Example>,
    new: Vec<Example>,
}

/// How often three lines of a kind that follow each other had, in one slot, ...
#[derive(Clone, Copy, Default)]
struct Between {
    /// ... the same word in the first and the last, ...
    agree: u32,
    /// ... and in the middle too.
    all_agree: u32,
    /// ... different words in the first and the last, ...
    differ: u32,
    /// ... and in the middle that of the first, or that of the last.
    as_first: u32,
    as_last: u32,
}

impl Between {
    fn count(&mut self, first: Value, middle: Value, last: Value) {
        if first == last {
            self.agree += 1;
            self.all_agree += u32::from(middle == first);
        } else {
            self.differ += 1;
            self.as_first += u32::from(middle == first);
            self.as_last += u32::from(middle == last);
        }
    }

    fn plus(self, new: Between, gone: Between) -> Between {
        Between {
            agree: self.agree + new.agree - gone.agree,
            all_agree: self.all_agree + new.all_agree - gone.all_agree,
            differ: self.differ + new.differ - gone.differ,
            as_first: self.as_first + new.as_first - gone.as_first,
            as_last: self.as_last + new.as_last - gone.as_last,
        }
    }
}

/// What the lines of one kind say about each other. One entry for each slot.
struct OfKind {
    commonest: Vec<(Value, u32)>,
    /// How often a line has the same word as the one before it, and the commonest step from one to
    /// the next.
    same: Vec<u32>,
    steps: Vec<(i64, u32)>,
    between: Vec<Between>,
}

/// All pairs of neighbours in one grouping, sorted by their two kinds.
struct Pairs {
    ids: Map<(Kind, Kind), u32>,
    /// The first lines of pair `i` stand at `at[from[i]..from[i + 1]]` in the list of the grouping.
    from: Vec<u32>,
    at: Vec<u32>,
    tallies: Vec<Option<Tally>>,
}

/// What the nearest lines in a group say about a line of one kind.
struct Near {
    /// How many groups have a line of the kind.
    groups: u32,
    /// The groups that were looked at, with the places of the first and the last line of the kind.
    sampled: Map<u32, (u32, u32)>,
    tallies: Map<Kind, Tally>,
    /// The slots that this source may know.
    helps: Vec<bool>,
}

/// The nearest line of a kind to a line of the kind to be filled in.
type Nearest = (Kind, Example);

/// Everything learned about where words come from. It is learned when it is first asked for.
pub struct Sources {
    pub seed: Seed,
    /// Each value as a number.
    numbers: Vec<i64>,
    /// For each kind, the place among its lines of the one that was last under test. They come in the
    /// order of the file, so the next one is never far.
    rank: Vec<u32>,
    of_kind: Vec<Option<OfKind>>,
    pairs: Vec<Option<Pairs>>,
    near: Map<(u32, Kind), Near>,
    /// Kinds already met on the way from a gap, marked with the number of the search.
    met: Vec<u32>,
    search: u32,
    cells: Vec<Cell>,
    draft: Vec<Option<Guess>>,
    /// If a log is checked against good runs: which values it has itself. A number of another run, such
    /// as that of its process, says nothing about this one.
    own: Option<Vec<bool>>,
}

/// The line that is to be filled in.
#[derive(Clone, Copy)]
pub struct Blank<'g> {
    pub kind: Kind,
    pub gap: &'g Gap,
    /// One of several lines that a stopped clock misses. The other lines of its kind are more than
    /// one step away, so only words that stay the same are taken from them.
    pub in_silence: bool,
    /// A counting rule covers this slot. What it says is final, also that the number is unknown.
    pub counted: [Option<(usize, Option<i64>)>; 2],
    /// The line under test, which is still in the file. All is worked out as if it were gone.
    pub mine: Option<u32>,
    /// Nobody asks for more than whether every word would be right. So think no further once one is
    /// surely wrong or unknown.
    pub is_all_or_none: bool,
}

impl Sources {
    pub fn new(model: &Model, seed: Seed) -> Self {
        let kinds = &model.kinds;
        let own = (model.groups.files.checked() > 0).then(|| {
            let mut own = vec![false; kinds.values.len()];
            let lines = 0..model.groups.files.checked();
            lines.flat_map(|line| kinds.slots(line)).for_each(|&value| own[value as usize] = true);
            own
        });
        Sources {
            own,
            seed,
            numbers: kinds.values.iter().map(|value| number(value)).collect(),
            rank: vec![0; kinds.count()],
            of_kind: (0..kinds.count()).map(|_| None).collect(),
            pairs: model.groups.all.iter().map(|_| None).collect(),
            near: seed.map(),
            met: vec![0; kinds.count()],
            search: 0,
            cells: Vec::new(),
            draft: Vec::new(),
        }
    }

    /// The words of a missing line of this kind, one for each slot. None where unknown.
    pub fn fill(
        &mut self,
        model: &Model,
        kind: Kind,
        gap: &Gap,
        in_silence: bool,
        counted: [Option<(usize, Option<i64>)>; 2],
        mine: Option<u32>,
    ) -> Vec<Option<Vec<u8>>> {
        let is_all_or_none = false;
        self.think(model, Blank { kind, gap, in_silence, counted, mine, is_all_or_none });
        let text = |guess: &Guess| Text::new(guess.word, model).as_bytes().to_vec();
        let is_own = |guess: &&Guess| match (guess.word, &self.own) {
            (Word::Seen(value), Some(own)) => own[value as usize],
            _ => true,
        };
        self.draft.iter().map(|guess| guess.as_ref().filter(is_own).map(text)).collect()
    }

    /// For each slot of the line under test, whether its word would be right. None where unknown.
    /// The kind may be a sister of its own.
    pub fn check(
        &mut self,
        model: &Model,
        blank: Blank,
    ) -> impl ExactSizeIterator<Item = Option<bool>> {
        self.think(model, blank);
        let words = blank.mine.map_or(&[][..], |line| model.kinds.slots(line));
        let right = move |(slot, guess): (usize, &Option<Guess>)| {
            guess.as_ref().map(|guess| is_right(model, words.get(slot), guess))
        };
        self.draft.iter().enumerate().map(right)
    }

    /// Leaves the best word for each slot in `draft`.
    fn think(&mut self, model: &Model, blank: Blank) {
        let Blank { kind, gap, in_silence, counted, mine, is_all_or_none } = blank;
        let kinds = &model.kinds;
        let rows = kinds.lines_of(kind);
        let own = mine.filter(|&line| kinds.of(line) == kind);
        self.draft.clear();
        self.draft.resize(kinds.slots(rows[0]).len(), None);
        if self.draft.is_empty() || rows.len() == usize::from(own.is_some()) {
            return;
        }
        let own = own.map(|line| {
            let rank = &mut self.rank[kind as usize];
            *rank = place_near(rows, *rank as usize, line) as u32;
            *rank as usize
        });
        let files = &model.groups.files;
        let is_near = |line: &u32| {
            gap.left.or(gap.right).is_none_or(|beside| files.are_together(beside, *line))
        };
        let [previous, next] = self.beside(rows, gap, own).map(|line| line.filter(is_near));
        let mut draft = Draft {
            model,
            numbers: &self.numbers,
            guesses: core::mem::take(&mut self.draft),
            beside: [previous, next],
        };
        let of_kind = self.of_kind[kind as usize]
            .get_or_insert_with(|| OfKind::learn(model, &self.numbers, rows));
        of_kind.ask(&mut draft, rows, own, in_silence);

        let mut change = Change::default();
        for (source, line) in [(Source::Left, gap.left), (Source::Right, gap.right)] {
            let Some(line) = line else { continue };
            let is_left = source == Source::Left;
            let ends = if is_left { (kinds.of(line), kind) } else { (kind, kinds.of(line)) };
            let pairs = &mut self.pairs[gap.grouping as usize];
            let pairs = pairs.get_or_insert_with(|| Pairs::find(model, gap.grouping, self.seed));
            if let Some(tally) =
                pairs.tally(model, gap.grouping, ends, &self.numbers, &mut self.cells)
            {
                change.of_pair(model, gap.grouping, ends, mine);
                draft.ask(tally, line, is_left, &change, source, &mut self.cells);
            }
        }
        self.draft = draft.guesses;
        let is_counted = |slot: usize| counted.iter().flatten().any(|x| x.0 == slot);
        if let Some(line) = mine.filter(|_| is_all_or_none) {
            let words = kinds.slots(line);
            let is_wrong = |(slot, guess): (usize, &Option<Guess>)| {
                let is_wrong = |guess| !is_right(model, words.get(slot), guess);
                guess.as_ref().is_some_and(is_wrong) && !is_counted(slot)
            };
            if self.draft.iter().enumerate().any(is_wrong) {
                return;
            }
        }
        // The last source takes the longest, so it is asked only for what is still unknown.
        if gap.grouping > 0 && self.draft.iter().any(Option::is_none) {
            self.ask_same_group(model, blank, is_counted, [previous, next]);
        }
        for (slot, number) in counted.into_iter().flatten() {
            if slot >= self.draft.len() {
                continue;
            }
            let word = number.map(|number| {
                Word::Number(number, width(model, &self.numbers, [previous, next], slot))
            });
            self.draft[slot] =
                word.map(|word| Guess { word, source: Source::Counted, right: 1, tried: 1 });
        }
    }

    /// The previous and the next line of the kind, seen from the gap. `own` is the place among the
    /// `rows` of the line under test, which is passed over.
    fn beside(&self, rows: &[u32], gap: &Gap, own: Option<usize>) -> [Option<u32>; 2] {
        // If the start is open, its place is only an estimate. The end is not.
        let from = match (gap.left, gap.right) {
            (None, Some(right)) => right,
            _ => gap.lo,
        };
        let mut at = place_near(rows, own.unwrap_or(0), from);
        let mut before = at.checked_sub(1);
        if before == own && own.is_some() {
            before = at.checked_sub(2);
        }
        if Some(at) == own {
            at += 1;
        }
        [before.map(|at| rows[at]), rows.get(at).copied()]
    }

    /// Learns from the other groups of the grouping what the nearest lines around a line of this
    /// kind know about it, and asks those around the gap.
    fn ask_same_group(
        &mut self,
        model: &Model,
        blank: Blank,
        is_counted: impl Fn(usize) -> bool,
        beside: [Option<u32>; 2],
    ) {
        let Blank { kind, gap, mine, is_all_or_none, .. } = blank;
        let table = &model.groups.all[gap.grouping as usize];
        if !self.near.contains_key(&(gap.grouping, kind)) {
            let near = self.learn_near(model, gap.grouping, kind);
            self.near.insert((gap.grouping, kind), near);
        }
        let near = &self.near[&(gap.grouping, kind)];
        let mut open = (0..).zip(self.draft.iter().zip(&near.helps)).filter(|x| x.1.0.is_none());
        let is_hopeless = |(slot, (_, helps)): (usize, (_, &bool))| !helps && !is_counted(slot);
        if open.clone().all(|(_, (_, helps))| !helps) || is_all_or_none && open.any(is_hopeless) {
            return;
        }
        // Fewer groups may have the kind after the loss, and then others are looked at.
        let mine_in = places_of(model, mine, gap.grouping).filter(|&(group, _)| group != gap.group);
        let most_gone = mine_in.clone().count() as u32;
        if level(near.groups) != level(near.groups.saturating_sub(most_gone + 1)) && mine.is_some()
        {
            return;
        }

        // The group of the gap must not vouch for itself. The line may be in other groups too.
        let mut gone: Vec<Nearest> = Vec::new();
        let mut new: Vec<Nearest> = Vec::new();
        let (met, search) = (&mut self.met, &mut self.search);
        let mut look =
            |group: u32, at: u32, row: u32, mine: Option<u32>, out: &mut Vec<Nearest>| {
                *search += 1;
                let lines = table.lines(&table.groups[group as usize]);
                around(model, lines, at as usize, [Some(row), mine], met, *search, |k, line| {
                    out.push((k, (line, row)));
                });
            };
        let row_at = |group: u32, at: u32| table.lines(&table.groups[group as usize])[at as usize];
        for (group, mine) in
            core::iter::once((gap.group, None)).chain(mine_in.map(|(group, at)| (group, Some(at))))
        {
            let Some(&(first, last)) = near.sampled.get(&group) else { continue };
            for at in ends_of(first, last) {
                look(group, at, row_at(group, at), None, &mut gone);
            }
            // Its other groups stay, without it.
            let Some(own) = mine else { continue };
            let lines = table.lines(&table.groups[group as usize]);
            let is_row = |&at: &u32| at != own && model.kinds.of(lines[at as usize]) == kind;
            let first = (first..=last).find(is_row);
            let last = (first.unwrap_or(last)..=last).rev().find(is_row);
            if let (Some(first), Some(last)) = (first, last) {
                for at in ends_of(first, last) {
                    look(group, at, row_at(group, at), Some(lines[own as usize]), &mut new);
                }
            }
        }
        let mut here: Vec<(Kind, u32)> = Vec::new();
        *search += 1;
        let lines = table.lines(&table.groups[gap.group as usize]);
        let from = gap.left.map_or(gap.right.unwrap_or(gap.lo), |left| left + 1);
        let own = places_of(model, mine, gap.grouping).find(|x| x.0 == gap.group);
        let at = place_near(lines, own.map_or(0, |(_, at)| at as usize), from);
        around(model, lines, at, [mine, None], met, *search, |k, line| here.push((k, line)));

        let mut draft = Draft {
            model,
            numbers: &self.numbers,
            guesses: core::mem::take(&mut self.draft),
            beside,
        };
        let is_open: Vec<bool> = draft.guesses.iter().map(Option::is_none).collect();
        let known = draft.guesses.clone();
        let mut change = Change::default();
        for (k, line) in here {
            let Some(tally) = near.tallies.get(&k) else { continue };
            for (list, all) in [(&mut change.gone, &gone), (&mut change.new, &new)] {
                list.clear();
                list.extend(all.iter().filter(|x| x.0 == k).map(|x| x.1));
            }
            draft.ask(tally, line, true, &change, Source::SameGroup, &mut self.cells);
        }
        for ((guess, known), is_open) in draft.guesses.iter_mut().zip(known).zip(is_open) {
            if !is_open {
                *guess = known;
            }
        }
        self.draft = draft.guesses;
    }

    fn learn_near(&mut self, model: &Model, grouping: u32, kind: Kind) -> Near {
        let table = &model.groups.all[grouping as usize];
        let rows = model.kinds.lines_of(kind).iter();
        let mut places: Vec<(u32, u32)> =
            rows.flat_map(|&row| places_of(model, Some(row), grouping)).collect();
        places.order();
        let of_groups = || places.chunk_by(|a, b| a.0 == b.0);
        let groups = of_groups().count() as u32;
        let mask = (1u64 << level(groups)) - 1;
        let mut sampled: Map<u32, (u32, u32)> = self.seed.map();
        let mut found: Vec<Nearest> = Vec::new();
        for of_group in of_groups() {
            let group = of_group[0].0;
            let about = &table.groups[group as usize];
            // Chosen by the key, so that a loss elsewhere does not change the choice.
            if hash::of_bytes(model.kinds.values[about.key as usize]) & mask != 0 {
                continue;
            }
            let lines = table.lines(about);
            let ends = (of_group[0].1, of_group[of_group.len() - 1].1);
            sampled.insert(group, ends);
            for at in ends_of(ends.0, ends.1) {
                let row = lines[at as usize];
                self.search += 1;
                let out = |k, line| found.push((k, (line, row)));
                around(
                    model,
                    lines,
                    at as usize,
                    [Some(row), None],
                    &mut self.met,
                    self.search,
                    out,
                );
            }
        }
        found.order();
        let mut tallies: Map<Kind, Tally> = self.seed.map();
        let mut helps = vec![false; model.kinds.slots(model.kinds.lines_of(kind)[0]).len()];
        for of_kind in found.chunk_by(|a, b| a.0 == b.0) {
            let examples = of_kind.iter().map(|x| x.1).collect();
            let tally = Tally::new(model, examples, &self.numbers, &mut self.cells);
            match &tally {
                Tally::Few(_) => helps.fill(true),
                Tally::Many { habits, .. } => {
                    habits.iter().for_each(|habit| helps[habit.y as usize] = true);
                }
            }
            tallies.insert(of_kind[0].0, tally);
        }
        Near { groups, sampled, tallies, helps }
    }
}

/// Is this what stands in the slot? `None` if the line has no such slot.
fn is_right(model: &Model, word: Option<&Value>, guess: &Guess) -> bool {
    word.is_some_and(|&word| match guess.word {
        Word::Seen(value) => word == value,
        number => model.kinds.values[word as usize] == Text::new(number, model).as_bytes(),
    })
}

/// How many of these lines stand before this one. They are sorted, and it is not far from the place
/// `near`: so the search begins there, and takes steps that double.
fn place_near(lines: &[u32], near: usize, line: u32) -> usize {
    let (mut from, mut to, mut step) = (near, near, 1);
    while from > 0 && lines[from - 1] >= line {
        to = from - 1;
        from = from.saturating_sub(step);
        step *= 2;
    }
    while to < lines.len() && lines[to] < line {
        from = to + 1;
        to = lines.len().min(to + step);
        step *= 2;
    }
    from + lines[from..to].partition_point(|&other| other < line)
}

/// One in 2 to the power of this many groups is looked at.
fn level(groups: u32) -> u32 {
    (0..32).find(|&level| groups >> level <= SAMPLED_GROUPS).unwrap_or(32)
}

/// Both, or the one if they are the same.
fn ends_of(first: u32, last: u32) -> impl Iterator<Item = u32> {
    [first, last].into_iter().take(1 + usize::from(first != last))
}

/// The places of a line in the groups of one grouping: the group, and the place in it.
fn places_of(
    model: &Model,
    line: Option<u32>,
    grouping: u32,
) -> impl Iterator<Item = (u32, u32)> + Clone {
    let whole = line.filter(|_| grouping == 0).map(|line| (0, line));
    let places = line.map_or(&[][..], |line| model.groups.places(line));
    let places = places.iter().filter(move |place| place.grouping == grouping);
    whole.into_iter().chain(places.map(|place| (place.group, place.at)))
}

/// The nearest line of each kind around a place in a group: before it if there is one, else after.
/// Lines to be `skipped` are not counted among the places searched.
fn around(
    model: &Model,
    lines: &[u32],
    at: usize,
    skipped: [Option<u32>; 2],
    met: &mut [u32],
    search: u32,
    mut found: impl FnMut(Kind, u32),
) {
    let is_kept = |line: &&u32| !skipped.contains(&Some(**line));
    let before = lines[..at].iter().rev().filter(is_kept).take(MOVED);
    for &line in before.chain(lines[at..].iter().filter(is_kept).take(MOVED)) {
        let kind = model.kinds.of(line);
        if core::mem::replace(&mut met[kind as usize], search) != search {
            found(kind, line);
        }
    }
}

fn number(text: &[u8]) -> i64 {
    let (sign, digits) = match text.strip_prefix(b"-") {
        Some(rest) => (-1, rest),
        None => (1, text),
    };
    if digits.is_empty() || digits.len() > LONGEST_NUMBER || !digits.iter().all(u8::is_ascii_digit)
    {
        return NO_NUMBER;
    }
    sign * digits.iter().fold(0, |sum, digit| 10 * sum + i64::from(digit - b'0'))
}

/// A column that writes zeros in front, such as `007`, always writes so many digits.
fn width(model: &Model, numbers: &[i64], beside: [Option<u32>; 2], slot: usize) -> usize {
    let values = beside.into_iter().flatten().map(|line| model.kinds.slots(line)[slot]);
    let mut values = values.filter(|&value| numbers[value as usize] != NO_NUMBER);
    let wide = values.find_map(|value| {
        let text = model.kinds.values[value as usize];
        text.starts_with(b"0").then_some(text.len())
    });
    wide.unwrap_or(0)
}

/// A word as it is written.
enum Text<'a> {
    Seen(&'a [u8]),
    Written([u8; Text::LONGEST], usize),
}

impl<'a> Text<'a> {
    const LONGEST: usize = 24;

    fn new(word: Word, model: &Model<'a>) -> Text<'a> {
        let (number, width) = match word {
            Word::Seen(value) => return Text::Seen(model.kinds.values[value as usize]),
            Word::Number(number, width) => (number, width),
        };
        let sign = usize::from(number < 0);
        let (mut out, mut at) = ([b'0'; Text::LONGEST], Text::LONGEST);
        let mut rest = number.unsigned_abs();
        while rest > 0 || at == Text::LONGEST {
            at -= 1;
            out[at] = b'0' + (rest % 10) as u8;
            rest /= 10;
        }
        at = at.min(Text::LONGEST - width.min(Text::LONGEST).saturating_sub(sign));
        if sign > 0 {
            at = at.max(1) - 1;
            out[at] = b'-';
        }
        Text::Written(out, at)
    }

    fn as_bytes(&self) -> &[u8] {
        match self {
            Text::Seen(text) => text,
            Text::Written(text, at) => &text[*at..],
        }
    }
}

/// The best word so far for each slot of a missing line.
struct Draft<'d, 'a> {
    model: &'d Model<'a>,
    numbers: &'d [i64],
    guesses: Vec<Option<Guess>>,
    /// The previous and the next line of its kind.
    beside: [Option<u32>; 2],
}

impl Draft<'_, '_> {
    fn offer(&mut self, slot: usize, word: Word, source: Source, right: u32, tried: u32) {
        if !is_sure(right, tried) {
            return;
        }
        let new = Guess { word, source, right, tried };
        if let Some(old) = &self.guesses[slot] {
            let order = confidence(right, tried).compare(confidence(old.right, old.tried));
            let wins = order.is_gt()
                || order.is_eq() && old.source == source && old.word != word && {
                    let (new, old) = (Text::new(word, self.model), Text::new(old.word, self.model));
                    new.as_bytes() < old.as_bytes()
                };
            if !wins {
                return;
            }
        }
        self.guesses[slot] = Some(new);
    }

    /// The value of another line, or a number so many steps away from it.
    fn offer_from(&mut self, given: Value, step: i64, slot: usize, source: Source, held: [u32; 2]) {
        let word = match (step, self.numbers[given as usize]) {
            (0, _) => Word::Seen(given),
            (_, NO_NUMBER) => return,
            (step, number) => {
                Word::Number(number + step, width(self.model, self.numbers, self.beside, slot))
            }
        };
        self.offer(slot, word, source, held[0], held[1]);
    }

    /// Asks one line what a tally says about it. `line` is the first line of the examples, or, if
    /// not `is_first`, the second.
    fn ask(
        &mut self,
        tally: &Tally,
        line: u32,
        is_first: bool,
        change: &Change,
        source: Source,
        cells: &mut Vec<Cell>,
    ) {
        let (model, numbers) = (self.model, self.numbers);
        let given = model.kinds.slots(line);
        let mut offer = |habit: &Habit, held: u32, tried: u32| {
            let (from, to, step) = match is_first {
                true => (habit.x, habit.y, habit.step),
                false => (habit.y, habit.x, -habit.step),
            };
            self.offer_from(given[from as usize], step, to as usize, source, [held, tried]);
        };
        let (gone, new) = (change.gone.len() as u32, change.new.len() as u32);
        match tally {
            Tally::Few(examples) => {
                let tried = (examples.len() as u32 + new).saturating_sub(gone);
                if !is_sure(tried, tried) {
                    return;
                }
                let mut left = examples.clone();
                for example in &change.gone {
                    if let Some(at) = left.iter().position(|other| other == example) {
                        left.swap_remove(at);
                    }
                }
                left.extend(&change.new);
                for habit in habits(model, &left, numbers, cells) {
                    offer(&habit, habit.held, tried);
                }
            }
            Tally::Many { tried, habits } => {
                let tried = (tried + new).saturating_sub(gone);
                // With more changes than this, a habit without a majority before could now hold.
                if 4 * u64::from(tried) + 4 <= 5 * u64::from(gone + new) {
                    return;
                }
                for habit in habits {
                    let count = |examples: &[Example]| {
                        let holds = |x: &&Example| habit.holds(model, numbers, **x);
                        examples.iter().filter(holds).count() as u32
                    };
                    let held =
                        (habit.held + count(&change.new)).saturating_sub(count(&change.gone));
                    offer(habit, held, tried);
                }
            }
        }
    }
}

/// How far a number moved, or 0 if one of them is none.
fn step_between(numbers: &[i64], x: Value, y: Value) -> i64 {
    match (numbers[x as usize], numbers[y as usize]) {
        (NO_NUMBER, _) | (_, NO_NUMBER) => 0,
        (x, y) => y - x,
    }
}

impl Habit {
    fn holds(&self, model: &Model, numbers: &[i64], (first, second): Example) -> bool {
        let x = model.kinds.slots(first)[self.x as usize];
        let y = model.kinds.slots(second)[self.y as usize];
        match self.step {
            0 => x == y,
            step => step_between(numbers, x, y) == step,
        }
    }
}

/// Finds what holds in more than half of the examples.
fn habits(
    model: &Model,
    examples: &[Example],
    numbers: &[i64],
    cells: &mut Vec<Cell>,
) -> Vec<Habit> {
    let kinds = &model.kinds;
    let Some(&(first, second)) = examples.first() else { return Vec::new() };
    // A hostile file could have thousands of slots in each line.
    let count = |line: u32| kinds.slots(line).len().min(TRIED_SLOTS);
    let (across, down) = (count(first), count(second));
    if across == 0 || down == 0 {
        return Vec::new();
    }
    cells.clear();
    cells.resize(across * down, Cell::default());
    let mut ys = [(0, 0); TRIED_SLOTS];
    let numbered = |value: Value| (value, numbers[value as usize]);
    for &(first, second) in examples {
        for (y, &value) in ys.iter_mut().zip(kinds.slots(second)) {
            *y = numbered(value);
        }
        for (row, &x) in cells.chunks_exact_mut(down).zip(kinds.slots(first)) {
            let (x, x_number) = numbered(x);
            for (cell, &(y, y_number)) in row.iter_mut().zip(&ys) {
                cell.same += u32::from(x == y);
                let is_number = x_number != NO_NUMBER && y_number != NO_NUMBER;
                let step = if is_number { y_number - x_number } else { 0 };
                cell.vote(step);
            }
        }
    }
    let mut out = Vec::new();
    let more_than_half = |held: u32| 2 * u64::from(held) > examples.len() as u64;
    for x in 0..across {
        for y in 0..down {
            let cell = cells[x * down + y];
            let (x, y) = (x as u32, y as u32);
            if more_than_half(cell.same) {
                out.push(Habit { x, y, step: 0, held: cell.same });
            } else if cell.votes > 0 {
                let mut habit = Habit { x, y, step: cell.step, held: 0 };
                habit.held =
                    examples.iter().filter(|x| habit.holds(model, numbers, **x)).count() as u32;
                if more_than_half(habit.held) {
                    out.push(habit);
                }
            }
        }
    }
    out
}

impl Cell {
    /// The step that has more than half of the votes, if there is one, is left standing when every
    /// other vote takes one away.
    fn vote(&mut self, step: i64) {
        if step != 0 && step == self.step {
            self.votes += 1;
        } else if self.votes > 0 {
            self.votes -= 1;
        } else if step != 0 {
            (self.step, self.votes) = (step, 1);
        }
    }
}

impl Tally {
    fn new(model: &Model, examples: Vec<Example>, numbers: &[i64], cells: &mut Vec<Cell>) -> Tally {
        if examples.len() <= FEW_EXAMPLES {
            return Tally::Few(examples);
        }
        let habits = habits(model, &examples, numbers, cells);
        Tally::Many { tried: examples.len() as u32, habits }
    }
}

impl Change {
    /// What the loss of the line changes for neighbours of these two kinds.
    fn of_pair(&mut self, model: &Model, grouping: u32, ends: (Kind, Kind), mine: Option<u32>) {
        self.gone.clear();
        self.new.clear();
        let table = &model.groups.all[grouping as usize];
        for (group, at) in places_of(model, mine, grouping) {
            let lines = table.lines(&table.groups[group as usize]);
            let at = at as usize;
            let (previous, next) = (at.checked_sub(1).map(|i| lines[i]), lines.get(at + 1));
            let next = next.copied();
            let pair = |x: Option<u32>, y: Option<u32>| {
                let pair = (x?, y?);
                ((model.kinds.of(pair.0), model.kinds.of(pair.1)) == ends).then_some(pair)
            };
            self.gone.extend(pair(previous, mine));
            self.gone.extend(pair(mine, next));
            self.new.extend(pair(previous, next));
        }
    }
}

impl Pairs {
    fn find(model: &Model, grouping: u32, seed: Seed) -> Pairs {
        let table = &model.groups.all[grouping as usize];
        let lines = table.every_line();
        let mut ids: Map<(Kind, Kind), u32> = seed.map();
        let mut count: Vec<u32> = Vec::new();
        // The last line of a group has no neighbour after it.
        const NONE: u32 = u32::MAX;
        let mut of_place: Vec<u32> = Vec::with_capacity(lines.len());
        for group in &table.groups {
            for pair in table.lines(group).windows(2) {
                let pair = (model.kinds.of(pair[0]), model.kinds.of(pair[1]));
                let id = *ids.entry(pair).or_insert_with(|| {
                    count.push(0);
                    count.len() as u32 - 1
                });
                count[id as usize] += 1;
                of_place.push(id);
            }
            of_place.push(NONE);
        }
        let mut from = Vec::with_capacity(count.len() + 1);
        from.push(0);
        for count in &count {
            from.push(from[from.len() - 1] + count);
        }
        let mut at = vec![0; from[count.len()] as usize];
        let mut next = from.clone();
        for (place, id) in (0..).zip(of_place).filter(|&(_, id)| id != NONE) {
            let next = &mut next[id as usize];
            at[*next as usize] = place;
            *next += 1;
        }
        let tallies = count.iter().map(|_| None).collect();
        Pairs { ids, from, at, tallies }
    }

    fn tally(
        &mut self,
        model: &Model,
        grouping: u32,
        ends: (Kind, Kind),
        numbers: &[i64],
        cells: &mut Vec<Cell>,
    ) -> Option<&Tally> {
        let id = *self.ids.get(&ends)? as usize;
        let tally = self.tallies[id].get_or_insert_with(|| {
            let lines = model.groups.all[grouping as usize].every_line();
            let places = &self.at[self.from[id] as usize..self.from[id + 1] as usize];
            let examples = places.iter().map(|&at| at as usize);
            let examples = examples.map(|at| (lines[at], lines[at + 1])).collect();
            Tally::new(model, examples, numbers, cells)
        });
        Some(tally)
    }
}

impl OfKind {
    fn learn(model: &Model, numbers: &[i64], rows: &[u32]) -> OfKind {
        let slots = |line: u32| model.kinds.slots(line);
        let all = 0..slots(rows[0]).len();
        let mut same = vec![0; all.len()];
        let mut between = vec![Between::default(); all.len()];
        // The value and the step that may have more than half of the votes.
        let mut leading: Vec<(Value, u32)> = vec![(0, 0); all.len()];
        let mut steps = vec![Cell::default(); all.len()];
        for (at, &row) in rows.iter().enumerate() {
            let row = slots(row);
            for (leading, &value) in leading.iter_mut().zip(row) {
                match leading {
                    (_, 0) => *leading = (value, 1),
                    (known, votes) if *known == value => *votes += 1,
                    (_, votes) => *votes -= 1,
                }
            }
            let Some(before) = at.checked_sub(1).map(|i| slots(rows[i])) else { continue };
            for slot in all.clone() {
                same[slot] += u32::from(before[slot] == row[slot]);
                steps[slot].vote(step_between(numbers, before[slot], row[slot]));
            }
            let Some(first) = at.checked_sub(2).map(|i| slots(rows[i])) else { continue };
            for slot in all.clone() {
                between[slot].count(first[slot], before[slot], row[slot]);
            }
        }
        for leading in &mut leading {
            leading.1 = 0;
        }
        for (at, &row) in rows.iter().enumerate() {
            let row = slots(row);
            for (leading, &value) in leading.iter_mut().zip(row) {
                leading.1 += u32::from(leading.0 == value);
            }
            let Some(before) = at.checked_sub(1).map(|i| slots(rows[i])) else { continue };
            for (slot, cell) in steps.iter_mut().enumerate().filter(|(_, cell)| cell.votes > 0) {
                let step = step_between(numbers, before[slot], row[slot]);
                cell.held += u32::from(step == cell.step);
            }
        }
        // A step that lost all its votes was not counted.
        let steps =
            steps.iter().map(|cell| (if cell.votes > 0 { cell.step } else { 0 }, cell.held));
        let steps = steps.collect();
        OfKind { commonest: leading, same, steps, between }
    }

    /// `own` is the place of the line under test among the rows.
    fn ask(&self, draft: &mut Draft, rows: &[u32], own: Option<usize>, in_silence: bool) {
        let (model, numbers) = (draft.model, draft.numbers);
        let slots = |line: u32| model.kinds.slots(line);
        let row = |at: usize| rows.get(at).map(|&line| slots(line));
        let fewer = u32::from(own.is_some());
        let tried = rows.len() as u32 - fewer;
        let mine = own.map(|own| slots(rows[own]));
        // The two rows on either side of the line under test.
        let near = own.map(|own| {
            [own.checked_sub(2), own.checked_sub(1), Some(own + 1), Some(own + 2)]
                .map(|at| at.and_then(row))
        });
        let near = near.unwrap_or_default();
        let [previous, next] = draft.beside.map(|line| line.map(slots));
        for slot in 0..draft.guesses.len() {
            let (value, held) = self.commonest[slot];
            let is_mine = mine.is_some_and(|mine| mine[slot] == value);
            let held = held - u32::from(is_mine);
            draft.offer(slot, Word::Seen(value), Source::Commonest, held, tried);

            let [z, a, b, c] = near.map(|row| row.map(|row| row[slot]));
            let m = mine.map(|mine| mine[slot]);
            // One pair fewer than there are lines.
            let pairs = tried.saturating_sub(1);
            let count = |holds: &dyn Fn(Value, Value) -> bool| {
                let is = |x: Option<Value>, y: Option<Value>| {
                    u32::from(x.zip(y).is_some_and(|(x, y)| holds(x, y)))
                };
                (is(a, m) + is(m, b), is(a, b))
            };
            let (gone, new) = count(&|x, y| x == y);
            let same = [self.same[slot] + new - gone, pairs];
            let (step, held) = self.steps[slot];
            let (gone, new) = count(&|x, y| step_between(numbers, x, y) == step);
            let moved = if step == 0 { [0, pairs] } else { [held + new - gone, pairs] };
            let sides = [(Source::Previous, previous), (Source::Next, next)];
            let sides = sides.map(|(source, given)| (source, given.map(|given| given[slot])));
            if !in_silence && step != 0 {
                for ((source, given), step) in sides.into_iter().zip([step, -step]) {
                    if let Some(given) = given {
                        draft.offer_from(given, step, slot, source, moved);
                    }
                }
            }
            let [(_, previous), (_, next)] = sides;
            let (Some(first), Some(last)) = (previous, next) else {
                for (source, given) in sides {
                    if let Some(given) = given {
                        draft.offer(slot, Word::Seen(given), source, same[0], same[1]);
                    }
                }
                continue;
            };
            // Both are known, so what counts is how it was when two agreed like these, or did not.
            let mut now = self.between[slot];
            if let Some(m) = m {
                let mut count = [Between::default(); 2];
                let gone = [(z, a, Some(m)), (a, Some(m), b), (Some(m), b, c)];
                for (count, threes) in count.iter_mut().zip([&[(z, a, b), (a, b, c)][..], &gone]) {
                    for &(first, middle, last) in threes {
                        if let (Some(first), Some(middle), Some(last)) = (first, middle, last) {
                            count.count(first, middle, last);
                        }
                    }
                }
                now = now.plus(count[0], count[1]);
            }
            if first == last {
                draft.offer(slot, Word::Seen(first), Source::Agreeing, now.all_agree, now.agree);
            } else {
                draft.offer(slot, Word::Seen(first), Source::Previous, now.as_first, now.differ);
                draft.offer(slot, Word::Seen(last), Source::Next, now.as_last, now.differ);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use alloc::format;
    use alloc::string::{String, ToString};

    use super::*;
    use crate::groups::{Grouping, Groups};
    use crate::kinds::Kinds;

    fn model<'a>(lines: &[&'a str]) -> Model<'a> {
        let lines: Vec<[&[u8]; 2]> = lines.iter().map(|line| [line.as_bytes(), b""]).collect();
        let kinds = Kinds::find(&lines, Seed(7));
        let groups = Groups::find(&kinds, None, &crate::groups::Files::one(kinds.lines()), Seed(7));
        Model { kinds, groups }
    }

    fn gap(lines: &[u32], grouping: u32, group: u32, at: usize) -> Gap {
        let left = at.checked_sub(1).map(|i| lines[i]);
        let right = lines.get(at).copied();
        let lo = left.map_or(0, |line| line + 1);
        let hi = right.map_or(u32::MAX, |line| line + 1);
        Gap { grouping, group, left, right, lo, hi }
    }

    fn shown(words: &[Option<Vec<u8>>]) -> Vec<String> {
        let word = |word: &Option<Vec<u8>>| {
            word.as_ref().map_or("?".into(), |word| String::from_utf8_lossy(word).into_owned())
        };
        words.iter().map(word).collect()
    }

    /// The words of line `gone`, which is taken out of the file first. Seen from the whole file.
    fn filled(lines: &[&str], gone: usize) -> Vec<String> {
        let all = model(lines);
        let text = all.kinds.text(all.kinds.of(gone as u32)).to_vec();
        let mut left: Vec<&str> = lines.to_vec();
        left.remove(gone);
        let model = model(&left);
        let kind = (0..model.kinds.count() as Kind).find(|&k| model.kinds.text(k) == text);
        let every: Vec<u32> = (0..model.kinds.lines()).collect();
        let gap = gap(&every, 0, 0, gone);
        let mut sources = Sources::new(&model, Seed(1));
        shown(&sources.fill(&model, kind.unwrap(), &gap, false, [None; 2], None))
    }

    fn borrowed(lines: &[String]) -> Vec<&str> {
        lines.iter().map(String::as_str).collect()
    }

    #[test]
    fn numbers_are_read_and_written() {
        let read = ["7", "-7", "007", "", "-", "7a", "+7", "9999999999999999999"];
        let read = read.map(|text| number(text.as_bytes()));
        let none = NO_NUMBER;
        assert_eq!(read, [7, -7, 7, none, none, none, none, none]);
        let model = model(&[]);
        let written = |number: i64, width: usize| {
            let text = Text::new(Word::Number(number, width), &model);
            String::from_utf8(text.as_bytes().to_vec()).unwrap()
        };
        assert_eq!([written(8, 3), written(-8, 3), written(0, 0)], ["008", "-08", "0"]);
        assert_eq!([written(1000, 3), written(i64::MIN, 0)], ["1000", "-9223372036854775808"]);
        assert_eq!(written(5, 900).len(), Text::LONGEST);
    }

    #[test]
    fn a_step_and_a_constant() {
        // The number goes up by 5, the port never changes, and the size cannot be known.
        let line = |i: u64| format!("part {:03} on 8080 took {}", 5 * i, hash::mix(i) % 9973);
        let lines: Vec<String> = (0..30).map(line).collect();
        assert_eq!(filled(&borrowed(&lines), 12), ["060", "8080", "?"]);
    }

    #[test]
    fn a_word_from_the_neighbour() {
        let mut lines = Vec::new();
        for i in 0..20 {
            let id = hash::mix(i) % 90_000 + 10_000;
            lines.push(format!("open {id} as {}", id + 1));
            lines.push(format!("close {id}"));
        }
        let id = hash::mix(9) % 90_000 + 10_000;
        assert_eq!(filled(&borrowed(&lines), 19), [id.to_string()]);
        assert_eq!(filled(&borrowed(&lines), 18), [id.to_string(), (id + 1).to_string()]);
    }

    #[test]
    fn a_counting_rule_has_the_last_word() {
        let lines: Vec<String> = (0..30).map(|i| format!("part {i:04} on 80")).collect();
        let model = model(&borrowed(&lines));
        let every: Vec<u32> = (0..30).collect();
        let gap = gap(&every, 0, 0, 10);
        let mut sources = Sources::new(&model, Seed(1));
        let mut ask =
            |in_silence, counted| shown(&sources.fill(&model, 0, &gap, in_silence, counted, None));
        assert_eq!(ask(false, [Some((0, Some(77))), None]), ["0077", "80"]);
        assert_eq!(ask(false, [None, Some((0, None))]), ["?", "80"]);
        assert_eq!(ask(false, [Some((9, Some(1))), None]), ["0010", "80"]);
        assert_eq!(ask(true, [None; 2])[1], "80");
    }

    fn groups_of(table: &Grouping) -> Vec<Vec<u32>> {
        let mut groups: Vec<Vec<u32>> =
            table.groups.iter().map(|group| table.lines(group).to_vec()).collect();
        groups.sort_unstable();
        groups
    }

    struct Chance(u64);

    impl Chance {
        fn below(&mut self, n: u64) -> u64 {
            self.0 += 1;
            hash::mix(self.0) % n
        }
    }

    /// Jobs that overlap, with values of every sort: keys, numbers that rise, numbers that depend
    /// on another line, words that nearly never change, and noise.
    fn made_up(jobs: u64, chance: &mut Chance) -> Vec<String> {
        let (overlap, noise) = (1 + chance.below(3), chance.below(12));
        let two_keys = chance.below(3) == 0;
        let mut waiting: Vec<(u64, String)> = Vec::new();
        let mut at = 0;
        for job in 0..jobs {
            let id = 500 + 7 * job;
            let other = if two_keys { 500 + 7 * chance.below(jobs) } else { 100 + chance.below(3) };
            let port = chance.below(60_000);
            let host = if chance.below(20) == 0 { 9 } else { 4 };
            at += 1 + chance.below(6);
            let mut when = at;
            let mut say = |line: String| {
                waiting.push((when, line));
                when += overlap;
            };
            say(format!("job {id} opened from 10.0.0.{host} port {port}"));
            for round in 0..chance.below(4) {
                say(format!("job {id} did part {round:02} of {other}"));
            }
            if chance.below(12) > 0 {
                say(format!("job {id} asks {other} with {}", port + 3));
            }
            say(format!("job {id} closed after {} by {host}", chance.below(5)));
            if chance.below(12) < noise {
                waiting.push((at, format!("load is {}", chance.below(3))));
            }
        }
        waiting.sort_by_key(|x| x.0);
        waiting.into_iter().map(|x| x.1).collect()
    }

    /// The promise in small: what is worked out for a line that is still there equals what is
    /// found once it is gone and everything is learned again.
    #[test]
    fn as_if_it_were_gone() {
        let mut chance = Chance(1);
        let (mut compared, mut known, mut whole) = (0, 0, 0);
        for log in 0..42 {
            // In the last two, some groups are looked at and others are not.
            let (jobs, step) = if log < 40 { (4 + chance.below(40), 1) } else { (700, 29) };
            let lines = made_up(jobs, &mut chance);
            let lines = borrowed(&lines);
            let file = &lines;
            let before = model(&lines);
            let mut early = Sources::new(&before, Seed(1));
            for mine in (0..before.kinds.lines()).step_by(step) {
                if before.kinds.needed[mine as usize] {
                    continue;
                }
                let mut left = lines.clone();
                left.remove(mine as usize);
                let after = model(&left);
                let mut late = Sources::new(&after, Seed(2));
                let text = before.kinds.text(before.kinds.of(mine));
                let kinds = 0..after.kinds.count() as Kind;
                let Some(kind) = kinds.into_iter().find(|&k| after.kinds.text(k) == text) else {
                    continue;
                };
                let shift = |line: u32| line - u32::from(line > mine);
                let groups_without = |table: &Grouping| {
                    let lines = |group| table.lines(group).iter().filter(|&&line| line != mine);
                    let groups = table.groups.iter();
                    let groups = groups.map(|group| lines(group).map(|&x| shift(x)).collect());
                    let mut groups: Vec<Vec<u32>> = groups.collect();
                    groups.retain(|group| !group.is_empty());
                    groups.sort_unstable();
                    groups
                };
                let whole_file = [(0, 0, mine)].into_iter();
                let places = before.groups.places(mine).iter();
                let places = places.map(|place| (place.grouping, place.group, place.at));
                for (grouping, group, at) in whole_file.chain(places) {
                    let table = &before.groups.all[grouping as usize];
                    let lines = table.lines(&table.groups[group as usize]);
                    let mut others = lines.to_vec();
                    others.remove(at as usize);
                    if others.is_empty() {
                        continue;
                    }
                    let now = gap(&others, grouping, group, at as usize);
                    // The same group, after the loss. The columns may be linked otherwise then.
                    let shifted: Vec<u32> = others.iter().map(|&line| shift(line)).collect();
                    let groups = groups_without(table);
                    let is_same = |table: &&Grouping| groups_of(table) == groups;
                    let is_same_kind =
                        |table: &&Grouping| (grouping == 0) == (table.most_reach == 0);
                    let mut same = (0..).zip(&after.groups.all);
                    let same = same.find(|(_, table)| is_same_kind(table) && is_same(table));
                    let Some((grouping, table)) = same else { continue };
                    let mut same = (0..).zip(&table.groups);
                    let same = same.find(|(_, group)| table.lines(group) == shifted);
                    let Some((group, _)) = same else { continue };
                    let then = gap(&shifted, grouping, group, at as usize);
                    let own = before.kinds.of(mine);
                    let promised = early.fill(&before, own, &now, false, [None; 2], Some(mine));
                    let found = late.fill(&after, kind, &then, false, [None; 2], None);
                    assert_eq!(
                        shown(&promised),
                        shown(&found),
                        "line {mine} of {grouping} {then:?} {file:#?}"
                    );
                    compared += 1;
                    known += found.iter().flatten().count();
                    whole += usize::from(found.iter().all(Option::is_some));
                }
            }
        }
        // Enough was tried for this to mean something.
        assert!(compared > 5000 && known > 5000 && whole > 500, "{compared} {known} {whole}");
    }
}
