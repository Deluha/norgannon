//! Comparing with good runs, line by line: what every one of them has, and this one lacks.
//! docs/compare.md.

mod names;

use alloc::borrow::Cow;
use alloc::collections::{BTreeMap, BinaryHeap};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Reverse;

use crate::audit::Promise;
use crate::hash::{self, Map, Seed};
use crate::settings::{MENTIONS, REPEATS_PERCENT, SAME_JOB_PERCENT};
use crate::tell::{Name, Piece, thousands};
use crate::{Good, Problem, learn, text};

/// What came of the comparison.
pub struct Like {
    pub runs: u32,
    /// The name of the first good run.
    pub first: String,
    /// The share of their lines that the two good runs have in common that are least alike. With one
    /// good run, what it has in common with the checked log.
    pub shared: Share,
    /// None if no two runs are alike: then habits were compared, and they are told elsewhere.
    pub lines: Option<Lines>,
}

pub struct Lines {
    /// Differences that turn up when each good run is compared with the others.
    pub places: u64,
    /// Lines of the first good run that would be missed, one by one.
    pub required: u64,
    /// What is missing, the largest first.
    pub found: Vec<Missing>,
    pub stopped: Option<Missing>,
    pub changed: Vec<Change>,
    /// For each line of the checked log, what nor would say if it were gone.
    pub promises: Vec<Promise>,
    /// The codes to be left out that a line of the first good run has, and how many missing lines
    /// were left out for each.
    pub ignored: Vec<(String, u64)>,
}

/// So many of so many lines.
#[derive(Clone, Copy, Debug)]
pub struct Share(pub u64, pub u64);

impl Share {
    fn reaches(self, percent: u64) -> bool {
        100 * self.0 >= percent * self.1
    }

    /// Rounded down, so that nearly all is never called all.
    pub fn percent(self) -> u64 {
        100 * self.0 / self.1.max(1)
    }

    fn is_less(self, other: Share) -> bool {
        self.0 * other.1 < other.0 * self.1
    }
}

/// Lines of the first good run that are missing, told together.
pub struct Missing {
    pub form: Form,
    /// None for a run that stopped early.
    pub code: Option<String>,
    pub lines: Vec<Absent>,
    /// Which of them gives the block its name.
    pub title: usize,
    /// Where the first of them stands in the first good run, counted from 1.
    pub from: u32,
    /// The lines of the checked log that it belongs between, counted from 1. 0 is its start.
    pub place: (u32, u32),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Form {
    /// Neighbours in the first good run.
    Block,
    /// Several blocks that speak of one file: its name, how many lines do, and how many blocks.
    File(String, u64, u64),
    /// So many of so many equal lines. Nobody can say which.
    Copies(u64, u64),
    /// All that comes after the last line that the runs share.
    Stopped,
}

pub struct Absent {
    pub name: Name,
    /// Where it stands in each good run for the first time, counted from 1.
    pub at: Vec<u32>,
    /// Not one copy of it is left.
    pub is_gone: bool,
}

pub struct Change {
    pub name: Name,
    pub from: Vec<u8>,
    pub to: Vec<u8>,
}

/// What a line is known by: its name, or its name without the numbers.
type Key = u32;
type Id = u32;

fn by_name(id: Id) -> Key {
    2 * id
}

fn by_shape(id: Id) -> Key {
    2 * id + 1
}

/// The same text has the same number in every run.
struct Words {
    known: Map<Vec<u8>, Id>,
    /// For each name, its shape and its loose shape.
    shapes: Vec<(Id, Id)>,
    /// Does it hold any letter? If not, it is a ruler or a blank form, and explains nothing.
    has_letter: Vec<bool>,
}

const NONE: Id = Id::MAX;

impl Words {
    fn id(&mut self, text: Vec<u8>) -> Id {
        if let Some(&id) = self.known.get(&text) {
            return id;
        }
        let id = self.shapes.len() as Id;
        let has_letter = text.iter().any(|byte| byte.is_ascii_alphabetic() || *byte > 127);
        self.has_letter.push(has_letter);
        self.shapes.push((NONE, NONE));
        self.known.insert(text, id);
        id
    }

    fn name(&mut self, text: Vec<u8>) -> (Id, Id) {
        let known = self.known.get(&text).map(|&id| (id, self.shapes[id as usize].0));
        if let Some(known) = known.filter(|(_, shape)| *shape != NONE) {
            return known;
        }
        let shape = names::shape(&text);
        let loose = names::loose(&text);
        let id = self.id(text);
        let shapes = (self.id(shape), self.id(loose));
        self.shapes[id as usize] = shapes;
        (id, shapes.0)
    }

    fn loose(&self, name: Id) -> Id {
        self.shapes[name as usize].1
    }
}

/// A line that is not blank.
#[derive(Clone, Copy)]
struct Line {
    /// Counted from 1.
    number: u32,
    name: Id,
    shape: Id,
}

impl Line {
    fn keys(&self) -> [Key; 2] {
        [by_name(self.name), by_shape(self.shape)]
    }
}

struct Run<'a> {
    text: Vec<&'a [u8]>,
    lines: Vec<Line>,
    count: Map<Key, u32>,
}

impl<'a> Run<'a> {
    fn new(plain: &'a [u8], words: &mut Words, seed: Seed) -> Run<'a> {
        let text: Vec<&[u8]> = text::lines(plain).collect();
        let mut run = Run { text, lines: Vec::new(), count: seed.map() };
        for (number, line) in (1..).zip(&run.text) {
            let name = names::name(&names::without_time(line).concat());
            if name.is_empty() {
                continue;
            }
            let (name, shape) = words.name(name);
            let line = Line { number, name, shape };
            line.keys().into_iter().for_each(|key| *run.count.entry(key).or_default() += 1);
            run.lines.push(line);
        }
        run
    }

    fn count(&self, key: Key) -> u32 {
        self.count.get(&key).copied().unwrap_or(0)
    }

    fn has(&self, line: &Line) -> bool {
        self.count(by_name(line.name)) > 0
    }

    /// The text of a line without its time.
    fn text(&self, at: usize) -> Vec<u8> {
        names::without_time(self.text[self.lines[at].number as usize - 1]).concat()
    }

    /// How many of its lines the other run has too.
    fn shared_with(&self, other: &Run) -> Share {
        let shared = self.lines.iter().filter(|line| other.has(line)).count();
        Share(shared as u64, self.lines.len() as u64)
    }
}

/// A line that the engine or the comparison has to show, without the time at its start.
pub fn shown(line: &[u8]) -> Vec<u8> {
    names::without_time(line).concat()
}

/// How far the good runs repeat each other, going by the two that are least alike. The larger share
/// counts: a run that also filled an empty cache still holds the other.
fn repeats(good: &[Run]) -> Share {
    let mut least = Share(1, 1);
    for (at, one) in good.iter().enumerate() {
        for other in &good[at + 1..] {
            let (x, y) = (one.shared_with(other), other.shared_with(one));
            let share = if x.is_less(y) { y } else { x };
            if share.is_less(least) {
                least = share;
            }
        }
    }
    least
}

/// The same for a run that may have failed. It may have stopped early, or printed a stack trace after
/// the last line that they share, so neither counts against it.
fn alike(good: &Run, bad: &Run) -> Share {
    let (x, y) = (begun_like(good, bad), good.shared_with(bad));
    if x.is_less(y) { y } else { x }
}

/// Of the checked log up to the last line that it shares with the good run, how much it shares.
fn begun_like(good: &Run, bad: &Run) -> Share {
    let last = bad.lines.iter().rposition(|line| good.has(line));
    let shared = bad.lines.iter().filter(|line| good.has(line)).count();
    Share(shared as u64, last.map_or(1, |last| last as u64 + 1))
}

/// How many copies of each key every good run has. A key whose number differs must be there once.
struct Required {
    copies: Map<Key, u32>,
    /// In the order of the first good run.
    order: Vec<Key>,
}

impl Required {
    fn new(good: &[&Run], seed: Seed) -> Required {
        let mut required = Required { copies: seed.map(), order: Vec::new() };
        for line in &good[0].lines {
            for key in line.keys() {
                if required.copies.contains_key(&key) {
                    break;
                }
                let counts = || good.iter().map(|run| run.count(key));
                if counts().all(|count| count > 0) {
                    let first = good[0].count(key);
                    let copies = if counts().all(|count| count == first) { first } else { 1 };
                    required.copies.insert(key, copies);
                    required.order.push(key);
                    break;
                }
            }
        }
        required
    }

    fn of(&self, key: Key) -> u32 {
        self.copies.get(&key).copied().unwrap_or(0)
    }

    /// The key by which this line is required, if it is.
    fn key(&self, line: &Line) -> Option<Key> {
        line.keys().into_iter().find(|&key| self.of(key) > 0)
    }

    /// Would this line of this run be missed?
    fn guards(&self, run: &Run, line: &Line) -> bool {
        self.key(line).is_some_and(|key| run.count(key) <= self.of(key))
    }
}

/// What the checked run lacks.
struct Lack {
    /// So many copies of each key.
    short: Map<Key, u32>,
    /// Keys with not one copy left.
    gone: Map<Key, ()>,
    /// A line of the first good run, and the line of the checked one that stands in its place.
    changed: Vec<(usize, usize)>,
    /// How many copies of a shape are missing because names of that shape are.
    explained: Map<Id, u32>,
    /// The loose shapes of the lines that no good run has, and that may excuse a missing one.
    new: Map<Id, Vec<usize>>,
}

fn lack(good: &[&Run], bad: &Run, required: &Required, words: &Words, seed: Seed) -> Lack {
    let mut short: Map<Key, u32> = seed.map();
    for &key in &required.order {
        let missing = required.of(key).saturating_sub(bad.count(key));
        if missing > 0 {
            short.insert(key, missing);
        }
    }
    // A missing "test 7 ok" also makes "test 0 ok" short of one. That is one missing line.
    let mut explained: Map<Id, u32> = seed.map();
    for &key in required.order.iter().filter(|&&key| key % 2 == 0) {
        if let Some(missing) = short.get(&key) {
            *explained.entry(words.shapes[key as usize / 2].0).or_default() += missing;
        }
    }
    for &key in required.order.iter().filter(|&&key| key % 2 == 1) {
        let Some(missing) = short.get_mut(&key) else { continue };
        *missing = missing.saturating_sub(explained.get(&(key / 2)).copied().unwrap_or(0));
        if *missing == 0 {
            short.remove(&key);
        }
    }

    // A line that a required shape accounts for is there as it always is, and excuses nothing. Of each
    // such shape, so many lines have another number in every run. Only if there are more, one of them
    // stands for a line that is required by its name.
    let mut usual: Map<Id, u32> = seed.map();
    for &key in required.order.iter().filter(|&&key| key % 2 == 1) {
        let is_steady = required.of(key) == good[0].count(key);
        usual.insert(key / 2, if is_steady { required.of(key) } else { u32::MAX });
    }
    for &key in required.order.iter().filter(|&&key| key % 2 == 0) {
        let usual = usual.get_mut(&words.shapes[key as usize / 2].0);
        if let Some(usual) = usual.filter(|usual| **usual < u32::MAX) {
            *usual = usual.saturating_sub(required.of(key));
        }
    }
    let mut new: Map<Id, Vec<usize>> = seed.map();
    for (at, line) in bad.lines.iter().enumerate() {
        if good.iter().any(|run| run.has(line)) || !words.has_letter[line.name as usize] {
            continue;
        }
        if let Some(usual) = usual.get_mut(&line.shape).filter(|usual| **usual > 0) {
            *usual -= u32::from(*usual < u32::MAX);
        } else {
            new.entry(words.loose(line.name)).or_default().push(at);
        }
    }
    let mut first_at: Map<Key, usize> = seed.map();
    for (at, line) in good[0].lines.iter().enumerate() {
        if let Some(key) = required.key(line) {
            first_at.entry(key).or_insert(at);
        }
    }
    let mut used: Map<Id, usize> = seed.map();
    let (mut changed, mut gone) = (Vec::new(), seed.map());
    for &key in &required.order {
        let (Some(missing), Some(&at)) = (short.get_mut(&key), first_at.get(&key)) else {
            continue;
        };
        let loose = words.loose(good[0].lines[at].name);
        let candidates = new.get(&loose).map_or(&[][..], |lines| lines);
        let used = used.entry(loose).or_default();
        while *missing > 0 && *used < candidates.len() {
            changed.push((at, candidates[*used]));
            *used += 1;
            *missing -= 1;
        }
        if *missing == 0 {
            short.remove(&key);
        } else if bad.count(key) == 0 {
            gone.insert(key, ());
        }
    }
    Lack { short, gone, changed, explained, new }
}

/// Missing lines of the first good run, by their place in it.
struct Found {
    form: Form,
    lines: Vec<usize>,
    title: usize,
    /// The line of the first good run before it that the checked one has too, and the one after it.
    between: (Option<usize>, Option<usize>),
}

/// What is missing, put together from single lines.
struct Gathering<'g> {
    first: &'g Run<'g>,
    lack: &'g Lack,
    /// The key by which each line of the first good run is required.
    keys: Vec<Option<Key>>,
    /// Where each line of the first good run stands in the checked one, copy by copy.
    spot: Vec<Option<u32>>,
}

impl<'g> Gathering<'g> {
    fn new(
        first: &'g Run,
        bad: &Run,
        required: &Required,
        lack: &'g Lack,
        words: &Words,
        seed: Seed,
    ) -> Self {
        let keys: Vec<Option<Key>> = first.lines.iter().map(|line| required.key(line)).collect();
        // Line by line, by name. Then what is left is matched by its shape, where that is all that is
        // required, and last the lines whose numbers changed.
        let mut spot: Vec<Option<u32>> = vec![None; keys.len()];
        let mut is_used = vec![false; bad.lines.len()];
        for by_shapes in [false, true] {
            let key_of = |line: &Line| line.keys()[usize::from(by_shapes)];
            let mut places: Map<Key, Vec<usize>> = seed.map();
            for (at, line) in bad.lines.iter().enumerate().rev().filter(|x| !is_used[x.0]) {
                places.entry(key_of(line)).or_default().push(at);
            }
            for (at, line) in first.lines.iter().enumerate() {
                let key = key_of(line);
                if spot[at].is_some() || by_shapes && keys[at] != Some(key) {
                    continue;
                }
                if let Some(found) = places.get_mut(&key).and_then(Vec::pop) {
                    is_used[found] = true;
                    spot[at] = Some(bad.lines[found].number);
                }
            }
        }
        let mut open: Map<Key, Vec<usize>> = seed.map();
        for (at, key) in keys.iter().enumerate().rev().filter(|(at, _)| spot[*at].is_none()) {
            open.entry(key.unwrap_or(Key::MAX)).or_default().push(at);
        }
        for &(old, new) in &lack.changed {
            let old = keys[old].and_then(|key| open.get_mut(&key)?.pop());
            if let Some(old) = old {
                is_used[new] = true;
                spot[old] = Some(bad.lines[new].number);
            }
        }
        // A last line such as `ran 12 tests` may have said that earlier too, in one of the runs. So what
        // is left on both sides is matched whatever its numbers. This is about places only.
        let mut others: Map<Id, Vec<usize>> = seed.map();
        for (at, line) in bad.lines.iter().enumerate().rev().filter(|x| !is_used[x.0]) {
            others.entry(words.loose(line.name)).or_default().push(at);
        }
        for (spot, line) in spot.iter_mut().zip(&first.lines).filter(|(spot, _)| spot.is_none()) {
            let other = others.get_mut(&words.loose(line.name)).and_then(Vec::pop);
            *spot = other.map(|at| bad.lines[at].number);
        }
        Gathering { first, lack, keys, spot }
    }

    fn key_in<T>(&self, at: usize, keys: &Map<Key, T>) -> Option<Key> {
        self.keys[at].filter(|key| keys.contains_key(key))
    }

    fn is_gone(&self, at: usize) -> bool {
        self.key_in(at, &self.lack.gone).is_some()
    }

    /// The first missing line that stands in the good run only once: a repeated one, such as
    /// `##[endgroup]`, says nothing about the block.
    fn title(&self, lines: &[usize]) -> usize {
        let gone = || (0..lines.len()).filter(|&at| self.is_gone(lines[at]));
        let once = |&at: &usize| self.first.count(by_name(self.first.lines[lines[at]].name)) == 1;
        gone().find(once).or_else(|| gone().next()).unwrap_or(0)
    }

    fn gather(&self, seed: Seed) -> (Option<Found>, Vec<Found>) {
        let size = self.first.lines.len();
        let mut left = self.lack.short.clone();
        // Takes one copy of the key of this line, if one is missing still.
        let take = |left: &mut Map<Key, u32>, at: usize| {
            let Some(key) = self.key_in(at, left) else { return false };
            if let Some(copies) = left.get_mut(&key) {
                *copies -= 1;
                if *copies == 0 {
                    left.remove(&key);
                }
            }
            true
        };

        // The last line that both runs have. All that is required after it never came. If only copies
        // of repeated lines are missing there, that is no proof of a stop.
        let last = (0..size).rev().find(|&at| self.spot[at].is_some());
        let mut end = last.map_or(0, |at| at + 1);
        let mut stopped = None;
        if (end..size).any(|at| self.is_gone(at) && self.key_in(at, &left).is_some()) {
            let lines: Vec<usize> = (end..size).filter(|&at| take(&mut left, at)).collect();
            let title = self.title(&lines);
            stopped = Some(Found { form: Form::Stopped, lines, title, between: (last, None) });
        } else {
            end = size;
        }

        // Neighbours, with one line at most that is there between them. A block runs on over a line of
        // which other copies are left, such as `##[endgroup]`.
        let mut blocks: Vec<Vec<usize>> = Vec::new();
        let mut at = 0;
        while at < end {
            if !self.is_gone(at) || !take(&mut left, at) {
                at += 1;
                continue;
            }
            let mut block = vec![at];
            let is_gone = |at: usize| at < end && self.is_gone(at);
            while at + 1 < end {
                let is_near = is_gone(at + 1) || is_gone(at + 2);
                // Of a line with other copies, one that stands here is more likely the missing one.
                let is_taken = take(&mut left, at + 1);
                block.extend(is_taken.then_some(at + 1));
                if !is_near && !is_taken {
                    break;
                }
                at += 1;
            }
            blocks.push(block);
            at += 1;
        }

        // For each line, the nearest one before it that both runs have.
        let mut nearest = Vec::with_capacity(size + 1);
        nearest.push(None);
        for at in 0..size {
            nearest.push(if self.spot[at].is_some() { Some(at) } else { nearest[at] });
        }
        let mut found = self.join_by_file(&mut blocks, seed);
        found.extend(blocks.into_iter().map(|lines| {
            let title = self.title(&lines);
            let after = lines[lines.len() - 1] + 1;
            let after = (after..size).find(|&at| self.spot[at].is_some());
            Found { form: Form::Block, between: (nearest[lines[0]], after), lines, title }
        }));
        // Other copies of these are left, so nobody can say which one went.
        let mut places: BTreeMap<Key, Vec<usize>> = BTreeMap::new();
        for at in 0..size {
            if let Some(key) = self.key_in(at, &left) {
                places.entry(key).or_default().push(at);
            }
        }
        // Any line of a shape may be the one, also those that are required by their name.
        for at in 0..size {
            let shape = by_shape(self.first.lines[at].shape);
            let others = places.get_mut(&shape).filter(|_| self.keys[at] != Some(shape));
            if let Some(lines) = others {
                lines.push(at);
            }
        }
        for (key, mut lines) in places {
            // A block may have taken some of them, but a reader counts them all.
            let explained = self.lack.explained.get(&(key / 2)).filter(|_| key % 2 == 1);
            let missing = self.lack.short[&key] + explained.copied().unwrap_or(0);
            let form = Form::Copies(missing.into(), self.first.count(key).into());
            lines.truncate(left[&key] as usize);
            found.push(Found { form, lines, title: 0, between: (None, None) });
        }
        found.sort_by_key(|found| (Reverse(found.lines.len()), found.lines[0]));
        (stopped, found)
    }

    /// A test file that never ran leaves a gap wherever one of its tests ended. If a file is spoken of
    /// in missing lines only, and in several of them, the blocks that are mostly about it are one.
    fn join_by_file(&self, blocks: &mut Vec<Vec<usize>>, seed: Seed) -> Vec<Found> {
        let mut block_of: Map<usize, usize> = seed.map();
        for (nth, block) in blocks.iter().enumerate() {
            block_of.extend(block.iter().filter(|&&at| self.is_gone(at)).map(|&at| (at, nth)));
        }
        let mut found = Vec::new();
        if blocks.len() < 2 {
            return found;
        }
        // The files that missing lines speak of, each with those lines. Then no other line may.
        let mut about: BTreeMap<Vec<u8>, Vec<usize>> = BTreeMap::new();
        let mut missing: Vec<usize> = block_of.keys().copied().collect();
        missing.sort_unstable();
        for at in missing {
            for file in files_in(&self.first.text(at)) {
                about.entry(file.to_vec()).or_default().push(at);
            }
        }
        about.retain(|_, lines| {
            lines.dedup();
            lines.len() >= MENTIONS
        });
        for at in (0..self.first.lines.len()).filter(|at| !block_of.contains_key(at)) {
            if about.is_empty() {
                return found;
            }
            for file in files_in(&self.first.text(at)) {
                about.remove(file);
            }
        }

        // The blocks that each file would join, and their lines together.
        let mut is_taken = vec![false; blocks.len()];
        let joined = |lines: &[usize], is_taken: &[bool]| {
            let mut in_block: BTreeMap<usize, usize> = BTreeMap::new();
            for at in lines {
                *in_block.entry(block_of[at]).or_default() += 1;
            }
            in_block.retain(|&nth, count| !is_taken[nth] && 2 * *count > blocks[nth].len());
            let size: usize = in_block.keys().map(|&nth| blocks[nth].len()).sum();
            (size, in_block.into_keys().collect::<Vec<usize>>())
        };
        // The one with the most lines first. What one takes is no longer there for the others, so each
        // is counted again when its turn comes.
        let mut turns: BinaryHeap<(usize, Reverse<&[u8]>)> = BinaryHeap::new();
        turns.extend(
            about.iter().map(|(file, lines)| (joined(lines, &is_taken).0, Reverse(&file[..]))),
        );
        while let Some((expected, Reverse(file))) = turns.pop() {
            let (size, nths) = joined(&about[file], &is_taken);
            if nths.len() < 2 {
                continue;
            }
            if size < expected {
                turns.push((size, Reverse(file)));
                continue;
            }
            let mut lines: Vec<usize> =
                nths.iter().flat_map(|&nth| blocks[nth].iter().copied()).collect();
            lines.sort_unstable();
            nths.iter().for_each(|&nth| is_taken[nth] = true);
            let mentions = about[file].iter().filter(|at| lines.binary_search(at).is_ok()).count();
            let name = crate::tell::string(file);
            let form = Form::File(name, mentions as u64, nths.len() as u64);
            let title = self.title(&lines);
            found.push(Found { form, lines, title, between: (None, None) });
        }
        let mut is_taken = is_taken.into_iter();
        blocks.retain(|_| is_taken.next() == Some(false));
        found
    }
}

/// The words of a line that look like the name or the path of a file.
fn files_in(text: &[u8]) -> Vec<&[u8]> {
    let words = text.split(u8::is_ascii_whitespace).flat_map(|word| {
        // `tests/a.py::test_b`
        let mut rest = Some(word);
        core::iter::from_fn(move || {
            let word = rest?;
            let cut = word.windows(2).position(|pair| pair == b"::");
            rest = cut.map(|cut| &word[cut + 2..]);
            Some(&word[..cut.unwrap_or(word.len())])
        })
    });
    let is_file = |word: &&[u8]| {
        word.len() >= 6
            && word.iter().any(|byte| b"/.".contains(byte))
            && word.iter().any(u8::is_ascii_alphabetic)
    };
    let mut files: Vec<&[u8]> = words.filter(is_file).collect();
    files.sort_unstable();
    files.dedup();
    files
}

/// How many differences there are between each good run and the others.
fn differences(good: &[Run], words: &Words, seed: Seed) -> u64 {
    let each = good.iter().enumerate().map(|(at, run)| {
        let others: Vec<&Run> =
            good.iter().enumerate().filter(|(other, _)| *other != at).map(|x| x.1).collect();
        let required = Required::new(&others, seed);
        let lack = lack(&others, run, &required, words, seed);
        let (stopped, found) =
            Gathering::new(others[0], run, &required, &lack, words, seed).gather(seed);
        found.len() as u64 + u64::from(stopped.is_some())
    });
    each.sum()
}

/// What nor would say of each line of the checked log if it were gone. Only *missing* counts, so
/// with a single good run it promises nothing. If unsure, no.
fn promises(
    ignored: &Map<Key, usize>,
    good: &[Run],
    bad: &Run,
    required: &Required,
    lack: &Lack,
    words: &Words,
) -> Vec<Promise> {
    let mut out = vec![Promise::Vanish; bad.text.len()];
    if good.len() < 2 || bad.lines.len() < 2 {
        return out;
    }
    let shares: Vec<[Share; 2]> =
        good.iter().map(|run| [run.shared_with(bad), begun_like(run, bad)]).collect();
    // The one text that the lines of a name have in the first good run, if it is only one.
    let mut first_text: BTreeMap<Id, Option<Vec<u8>>> = BTreeMap::new();
    for (at, line) in good[0].lines.iter().enumerate() {
        let text = good[0].text(at);
        let known = first_text.entry(line.name).or_insert_with(|| Some(text.clone()));
        if known.as_ref() != Some(&text) {
            *known = None;
        }
    }
    for (at, line) in bad.lines.iter().enumerate() {
        if lack.new.contains_key(&words.loose(line.name)) {
            // That line may then count as a changed one.
            continue;
        }
        // With this line gone, would the log still pass for one of the same job?
        let is_same_job = good.iter().zip(&shares).any(|(run, [whole, begun])| {
            let copies = u64::from(run.count(by_name(line.name)));
            let least = |share: &Share, fewer| Share(share.0.saturating_sub(fewer), share.1);
            least(whole, copies).reaches(SAME_JOB_PERCENT)
                || least(begun, 1).reaches(SAME_JOB_PERCENT)
        });
        let key = required.key(line).filter(|key| is_same_job && !ignored.contains_key(key));
        let Some(key) = key else { continue };
        let is_named = key == by_name(line.name);
        let explained = match is_named {
            true => 0,
            false => lack.explained.get(&line.shape).copied().unwrap_or(0),
        };
        if (required.of(key) + 1).saturating_sub(bad.count(key)) <= explained {
            continue;
        }
        let text = bad.text(at);
        let is_whole = || {
            let known = names::pieces(&text, false);
            let first = first_text.get(&line.name).and_then(Option::as_ref);
            known.iter().all(|piece| *piece != Piece::Unknown) && first == Some(&text)
        };
        let is_last = is_named && bad.count(key) == 1;
        out[line.number as usize - 1] =
            if is_last && is_whole() { Promise::Rebuild } else { Promise::Notice };
    }
    out
}

/// The name of a missing line, as it is shown.
fn missing_name(text: &[u8], is_shape: bool) -> Name {
    Name { pieces: names::pieces(text, is_shape), time: None, number: None }
}

pub fn compare(
    bad: &[u8],
    good: &[Good],
    ignore: &[&str],
    done: &dyn Fn(u32),
    seed: Seed,
) -> Result<Like, Problem> {
    let in_good = |at: usize| move |problem: Problem| Problem::Good { at, problem: problem.into() };
    let mut plain: Vec<Cow<[u8]>> = Vec::new();
    for (at, run) in good.iter().enumerate() {
        let text = text::open(run.bytes).map_err(in_good(at))?;
        text::count(text, u32::MAX).map_err(in_good(at))?;
        plain.push(text::without_colour(text));
    }
    let bad = text::without_colour(bad);
    done(5);
    let mut words = Words { known: seed.map(), shapes: Vec::new(), has_letter: Vec::new() };
    let mut runs: Vec<Run> = Vec::new();
    for (at, plain) in plain.iter().enumerate() {
        runs.push(Run::new(plain, &mut words, seed));
        if runs[at].lines.is_empty() {
            return Err(in_good(at)(Problem::Empty));
        }
        done((5 + 50 * (at + 1) / good.len()) as u32);
    }
    let bad = Run::new(&bad, &mut words, seed);
    if bad.lines.is_empty() {
        return Err(Problem::Empty);
    }
    done(65);

    let count = good.len() as u32;
    let most_alike = runs.iter().map(|run| alike(run, &bad));
    let most_alike =
        most_alike.fold(Share(0, 1), |best, share| if best.is_less(share) { share } else { best });
    let shared = if count > 1 { repeats(&runs) } else { most_alike };
    if !shared.reaches(REPEATS_PERCENT) {
        return Ok(Like { runs: count, first: good[0].name.into(), shared, lines: None });
    }
    if !most_alike.reaches(SAME_JOB_PERCENT) {
        return Err(Problem::Unlike { percent: most_alike.percent() as u32 });
    }

    let all: Vec<&Run> = runs.iter().collect();
    let first = &runs[0];
    let required = Required::new(&all, seed);
    let mut lack = lack(&all, &bad, &required, &words, seed);

    // Every line of the first good run has a code, so that it does not depend on what is missing.
    let mut ids: Vec<Id> = first.lines.iter().map(|line| line.name).collect();
    ids.sort_unstable();
    ids.dedup();
    let mut hashes: Vec<(Id, u64)> = Vec::new();
    for (name, &id) in &words.known {
        if ids.binary_search(&id).is_ok() {
            hashes.push((id, hash::of_bytes(name)));
        }
    }
    hashes.sort_unstable();
    let codes = learn::codes(hashes.iter().map(|x| x.1));
    let code_of = |at: usize| {
        let id = first.lines[at].name;
        &codes[ids.binary_search(&id).unwrap_or(0)][..]
    };
    // What is ignored is taken out line by line. The neighbours in the same block may be new.
    let mut ignored: Vec<(String, u64)> = Vec::new();
    for code in codes.iter().filter(|code| ignore.contains(&code.as_str())) {
        ignored.push((code.to_string(), 0));
    }
    ignored.sort_unstable();
    let mut ignored_keys: Map<Key, usize> = seed.map();
    for (at, line) in first.lines.iter().enumerate() {
        let Ok(nth) = ignored.binary_search_by(|x| x.0.as_str().cmp(code_of(at))) else { continue };
        let Some(key) = required.key(line) else { continue };
        if !ignored_keys.contains_key(&key) {
            ignored_keys.insert(key, nth);
            ignored[nth].1 += u64::from(lack.short.remove(&key).unwrap_or(0));
            lack.gone.remove(&key);
        }
    }
    let gathering = Gathering::new(first, &bad, &required, &lack, &words, seed);
    let (stopped, found) = gathering.gather(seed);
    done(75);

    let mut wanted: BTreeMap<Id, Vec<u32>> = BTreeMap::new();
    for found in found.iter().chain(&stopped) {
        for &at in &found.lines {
            wanted.entry(first.lines[at].name).or_default();
        }
    }
    for run in &runs {
        let mut at: Map<Id, u32> = seed.map();
        for line in run.lines.iter().rev() {
            at.insert(line.name, line.number);
        }
        for (name, places) in &mut wanted {
            places.push(at.get(name).copied().unwrap_or(0));
        }
    }
    let told = |found: Found| {
        // By which key the first line is missing, the others of these copies are too.
        let is_copies = matches!(found.form, Form::Copies(..));
        let is_shape = |at: usize| {
            let at = if is_copies { found.lines[0] } else { at };
            required.of(by_name(first.lines[at].name)) == 0
        };
        let absent = |&at: &usize| {
            let line = &first.lines[at];
            Absent {
                name: missing_name(&first.text(at), is_shape(at)),
                at: wanted[&line.name].clone(),
                is_gone: gathering.is_gone(at),
            }
        };
        let spot = |at: Option<usize>| at.and_then(|at| gathering.spot[at]);
        let after_all = bad.text.len() as u32 + 1;
        let (lo, hi) = (spot(found.between.0), spot(found.between.1));
        let (lo, hi) = (lo.unwrap_or(0), hi.unwrap_or(after_all));
        Missing {
            code: (found.form != Form::Stopped).then(|| code_of(found.lines[found.title]).into()),
            lines: found.lines.iter().map(absent).collect(),
            title: found.title,
            from: first.lines[found.lines[0]].number,
            // Jobs that run side by side may have ended in another order.
            place: (lo, if lo < hi { hi } else { after_all }),
            form: found.form,
        }
    };
    let found = found.into_iter().map(told).collect();
    let stopped = stopped.map(told);
    let changed = lack.changed.iter().map(|&(old, new)| {
        let (from, to) = (first.text(old), bad.text(new));
        let name = Name { pieces: names::change(&from, &to), time: None, number: None };
        Change { name, from, to }
    });
    let changed = changed.collect();
    done(80);
    let promises = promises(&ignored_keys, &runs, &bad, &required, &lack, &words);
    let places = if count > 1 { differences(&runs, &words, seed) } else { 0 };
    done(100);
    let is_watched = |line: &&Line| {
        let is_ignored = required.key(line).is_some_and(|key| ignored_keys.contains_key(&key));
        !is_ignored && required.guards(first, line)
    };
    let required = first.lines.iter().filter(is_watched).count() as u64;
    let lines = Lines { places, required, found, stopped, changed, promises, ignored };
    Ok(Like { runs: count, first: good[0].name.into(), shared, lines: Some(lines) })
}

impl Lines {
    /// Missing lines, without the end of a run that stopped early.
    pub fn missing(&self) -> u64 {
        self.found.iter().map(|missing| missing.lines.len() as u64).sum()
    }

    pub fn stopped(&self) -> u64 {
        self.stopped.as_ref().map_or(0, |stopped| stopped.lines.len() as u64)
    }
}

impl Missing {
    /// One sentence that a reader can check.
    pub fn why(&self, like: &Like) -> String {
        let every = match like.runs {
            1 => "the good run has".into(),
            2 => "both good runs have".into(),
            runs => format!("all {runs} good runs have"),
        };
        let first = format!("first at {}:{}", like.first, self.from);
        match &self.form {
            Form::Copies(missing, all) => {
                let missing = thousands(*missing);
                format!("{missing} of {} copies did not come, {first}.", thousands(*all))
            }
            _ if self.lines.len() == 1 => format!("{every} this line, {first}."),
            _ => format!("{every} these lines, {first}."),
        }
    }
}
