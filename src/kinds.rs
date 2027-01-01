//! Kinds of line: which words are fixed, and which positions are slots.
//!
//! Works on the set of different lines, never in reading order, so that deleting one line almost
//! never changes the kinds.

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;
use core::hash::BuildHasher;
use core::ops::Index;

use crate::hash::{Map, Seed, mix};
use crate::settings::{FILLERS, NUMBER_COUNTS_AS, SURE_TENTHS};
use crate::sort::Sort;
use crate::words::{self, Piece, Shape};

/// A kind of line, in the order in which the kinds first appear.
pub type Kind = u32;
/// A different text of a slot, in the order in which the texts first appear.
pub type Value = u32;

/// A fixed piece of text, or one of these two.
type Token = u32;
const SLOT: Token = 0;
/// Covers a position while the lines that differ only there are compared.
const COVER: Token = 1;
/// Stands for a slot in the text of a kind. No line has a newline in it.
const SLOT_BYTE: u8 = b'\n';

pub struct Kinds<'a> {
    of_line: Vec<Kind>,
    /// The slots of line `i` are `slots[first_slot[i]..first_slot[i + 1]]`.
    first_slot: Vec<u32>,
    slots: Vec<Value>,
    pub values: Texts<'a>,
    about: Vec<About>,
    fixed: Fixed<'a>,
    /// Without this line some slot would have too few different words, and the kinds would change.
    pub needed: Vec<bool>,
    /// The slots that few different words have opened, for when many lines go at once.
    openings: Vec<Opening>,
    /// Each skeleton with an opening that it takes part in, sorted.
    opened_by: Vec<(u32, u32)>,
    /// The skeleton of each line, and how many lines each skeleton has.
    skeleton_of: Vec<u32>,
    lines_like: Vec<u32>,
}

/// A position that became a slot. For each different word in it, the skeletons that show it.
struct Opening {
    words: Vec<Vec<u32>>,
    numbers: Option<Vec<u32>>,
}

/// If so many words opened a position, no group is likely to hold enough of them to close it again.
const MANY_FILLERS: usize = 4 * FILLERS;

#[derive(Default)]
struct About {
    skeleton: Box<[Token]>,
    text: Vec<u8>,
    lines: Vec<u32>,
    /// The kinds that differ from this one in a single fixed word, sorted.
    sisters: Vec<Kind>,
    /// Where in the skeleton they differ, sorted.
    differ: Vec<usize>,
    /// For each slot, whether every line has the same value in it.
    constant: Vec<bool>,
}

/// What stands in one position of a kind.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part<'a> {
    Fixed(&'a [u8]),
    Slot(usize),
    /// A fixed word in which a sister of the kind differs.
    Differs(&'a [u8]),
}

impl<'a> Kinds<'a> {
    /// Each line comes in two parts, before and after its time.
    pub fn find(lines: impl Iterator<Item = [&'a [u8]; 2]>, seed: Seed) -> Kinds<'a> {
        let mut fixed = Fixed::new(seed);
        let mut classes = Classes::new(seed);
        let mut of_line: Vec<u32> = Vec::new();
        let mut lines_like: Vec<u32> = Vec::new();
        let mut cut = Vec::new();
        // Most lines look like one before them. So the words are asked for only where a line has a new
        // look, and elsewhere only the values.
        let mut looks: Map<Vec<u8>, u32> = seed.map();
        let mut look = Vec::new();
        // The skeleton of each look.
        let mut known_as: Vec<u32> = Vec::new();
        let mut values = Texts::new(seed);
        let (mut slots, mut first_slot) = (Vec::new(), Vec::from([0]));
        for line in lines {
            cut.clear();
            look.clear();
            for part in line {
                if !look.is_empty() && !part.is_empty() {
                    look.extend([SLOT_BYTE, BETWEEN]);
                }
                let known = cut.len();
                words::cut(part, &mut cut);
                // What stands before a UUID is one piece, and elsewhere it would be several. So how long
                // the piece before a value is belongs to the look.
                let (mut before, mut from, mut at) = (0, 0, 0);
                for &Piece { text, shape } in &cut[known..] {
                    if shape == Shape::Value {
                        look.extend_from_slice(&part[from..at]);
                        look.extend([SLOT_BYTE, before]);
                        from = at + text.len();
                        slots.push(values.find_or_add(text));
                    }
                    at += text.len();
                    before = text.len().min(2) as u8;
                }
                look.extend_from_slice(&part[from..]);
            }
            first_slot.push(slots.len() as u32);
            let mut tokens = || cut.iter().map(|&piece| fixed.token(piece)).collect::<Vec<_>>();
            let at = find_or_add(&mut looks, &look, known_as.len()) as usize;
            if at == known_as.len() {
                known_as.push(classes.find_or_add(&tokens()));
            }
            let id = known_as[at];
            debug_assert_eq!(tokens()[..], *classes.all[id as usize].tokens);
            if id as usize == lines_like.len() {
                lines_like.push(0);
            }
            lines_like[id as usize] += 1;
            of_line.push(id);
        }
        drop((cut, looks));
        values.cells = Vec::new();
        let Opened { openings, needed } = classes.open_words(&lines_like, seed);
        let mut opened_by: Vec<(u32, u32)> = Vec::new();
        for (at, opening) in (0..).zip(&openings) {
            let Opening { words, numbers } = opening;
            let all = words.iter().chain(numbers).flatten();
            opened_by.extend(all.map(|&skeleton| (skeleton, at)));
        }
        opened_by.order();
        let skeleton_of = of_line.clone();
        let class_of = classes.of_skeletons(lines_like.len());
        let tokens_of = |skeleton: u32| &classes.all[class_of[skeleton as usize] as usize].tokens;

        // Two skeletons may be cut differently and still have the same text.
        let mut kinds: Map<Vec<u8>, Kind> = seed.map();
        let mut about: Vec<About> = Vec::new();
        let mut kind_of = Vec::with_capacity(lines_like.len());
        for skeleton in 0..lines_like.len() as u32 {
            let tokens = tokens_of(skeleton);
            let text: Vec<u8> =
                tokens.iter().flat_map(|&token| fixed.text(token)).copied().collect();
            let kind = find_or_add(&mut kinds, &text, about.len());
            if kind as usize == about.len() {
                about.push(About { skeleton: tokens.clone(), text, ..About::default() });
            }
            kind_of.push(kind);
        }
        find_sisters(&mut about);

        // Some words are values after all. So all values are numbered anew, in the order of the file.
        // No word is the same as a value from before: it has no digit.
        if class_of.iter().zip(0..).any(|(&class, skeleton)| class != skeleton) {
            let words = &fixed.0[1];
            let old_values = core::mem::replace(&mut values, Texts::new(seed));
            let old_slots = core::mem::take(&mut slots);
            let mut old_slots = old_slots.into_iter();
            let mut of_old = vec![Value::MAX; old_values.len()];
            let mut of_word = vec![Value::MAX; words.len()];
            for (&skeleton, end) in of_line.iter().zip(&mut first_slot[1..]) {
                let tokens = classes.all[skeleton as usize].tokens.iter().zip(tokens_of(skeleton));
                for (&old, _) in tokens.filter(|x| *x.1 == SLOT) {
                    let is_word = old != SLOT;
                    let old =
                        if is_word { old / 2 } else { old_slots.next().unwrap_or(0) } as usize;
                    let new = if is_word { &mut of_word[old] } else { &mut of_old[old] };
                    if *new == Value::MAX {
                        *new = values.len() as Value;
                        values.add(if is_word { words } else { &old_values }.get(old));
                    }
                    slots.push(*new);
                }
                *end = slots.len() as u32;
            }
        }
        let needed = of_line.iter().map(|&skeleton| needed[skeleton as usize]).collect();
        of_line.iter_mut().for_each(|id| *id = kind_of[*id as usize]);
        let slots_of = |line: u32| {
            let (from, to) = (first_slot[line as usize], first_slot[line as usize + 1]);
            &slots[from as usize..to as usize]
        };
        for (line, &kind) in (0..).zip(&of_line) {
            let kind = &mut about[kind as usize];
            kind.lines.push(line);
            let (first, own) = (slots_of(kind.lines[0]), slots_of(line));
            kind.constant.resize(own.len(), true);
            for ((constant, first), own) in kind.constant.iter_mut().zip(first).zip(own) {
                *constant &= first == own;
            }
        }
        Kinds {
            of_line,
            first_slot,
            slots,
            values,
            about,
            fixed,
            needed,
            openings,
            opened_by,
            skeleton_of,
            lines_like,
        }
    }

    /// Would the kinds be the same if all these lines were gone? If too few different words are left
    /// in a position, it is no slot any more.
    pub fn stay_without(&self, gone: &[u32]) -> bool {
        let mut skeletons: Vec<u32> =
            gone.iter().map(|&line| self.skeleton_of[line as usize]).collect();
        skeletons.order();
        let all_gone = skeletons.chunk_by(|x, y| x == y);
        let all_gone = all_gone.filter(|x| x.len() as u32 == self.lines_like[x[0] as usize]);
        let all_gone: Vec<u32> = all_gone.map(|x| x[0]).collect();
        let mut openings: Vec<u32> = Vec::new();
        for &skeleton in &all_gone {
            let from = self.opened_by.partition_point(|x| x.0 < skeleton);
            let own = self.opened_by[from..].iter().take_while(|x| x.0 == skeleton);
            openings.extend(own.map(|x| x.1));
        }
        openings.order();
        openings.dedup();
        let stays = |word: &&Vec<u32>| word.iter().any(|x| all_gone.binary_search(x).is_err());
        openings.into_iter().all(|at| {
            let Opening { words, numbers } = &self.openings[at as usize];
            let bonus = numbers.iter().filter(stays).count() * NUMBER_COUNTS_AS;
            words.iter().filter(stays).count() + bonus >= FILLERS
        })
    }

    /// How many lines there are.
    pub fn lines(&self) -> u32 {
        self.of_line.len() as u32
    }

    pub fn count(&self) -> usize {
        self.about.len()
    }

    pub fn of(&self, line: u32) -> Kind {
        self.of_line[line as usize]
    }

    pub fn slots(&self, line: u32) -> &[Value] {
        let line = line as usize;
        &self.slots[self.first_slot[line] as usize..self.first_slot[line + 1] as usize]
    }

    /// How many slots the lines from `from` on have together, without line `to`.
    pub fn slots_between(&self, from: u32, to: u32) -> usize {
        (self.first_slot[to as usize] - self.first_slot[from as usize]) as usize
    }

    /// The lines of a kind, in the order of the file.
    pub fn lines_of(&self, kind: Kind) -> &[u32] {
        &self.about[kind as usize].lines
    }

    /// The value of a slot, if it is the same in every line of the kind, and there would still be
    /// enough of them to claim it with `fewer` lines: `n` right out of `n` is a confidence of
    /// `(n + 1/2) / (n + 1)`.
    pub fn only_value(&self, kind: Kind, slot: usize, fewer: u64) -> Option<&[u8]> {
        let about = &self.about[kind as usize];
        let n = (about.lines.len() as u64).saturating_sub(fewer);
        let is_sure = 10 * (2 * n + 1) >= SURE_TENTHS * 2 * (n + 1);
        let value = self.slots(about.lines[0])[slot];
        (is_sure && about.constant[slot]).then(|| &self.values[value as usize])
    }

    pub fn sisters(&self, kind: Kind) -> &[Kind] {
        &self.about[kind as usize].sisters
    }

    /// The text of a kind, for its code: unlike any other kind of the file.
    pub fn text(&self, kind: Kind) -> &[u8] {
        &self.about[kind as usize].text
    }

    pub fn parts(&self, kind: Kind) -> impl Iterator<Item = Part<'_>> {
        let about = &self.about[kind as usize];
        let mut slot = 0;
        about.skeleton.iter().enumerate().map(move |(at, &token)| {
            if token == SLOT {
                slot += 1;
                return Part::Slot(slot - 1);
            }
            let text = self.fixed.text(token);
            match about.differ.binary_search(&at) {
                Ok(_) => Part::Differs(text),
                Err(_) => Part::Fixed(text),
            }
        })
    }
}

/// The number of a text. A new one gets the next number.
fn find_or_add(known: &mut Map<Vec<u8>, u32>, text: &[u8], next: usize) -> u32 {
    if let Some(&id) = known.get(text) {
        return id;
    }
    known.insert(text.to_vec(), next as u32);
    next as u32
}

/// Stands between the two parts of a line in its look, behind a `SLOT_BYTE`.
const BETWEEN: u8 = 3;

/// Different texts, each once. Nearly all of them are short. A short one is kept here itself, because
/// to look it up in the file each time would take longer than all the rest.
pub struct Texts<'a> {
    all: Vec<Short>,
    long: Vec<&'a [u8]>,
    /// Finds the number of a text. Each cell holds half of the hash of a text, and the number, counted
    /// from 1. If a cell is taken, the one behind it is tried, then the second behind that, then the
    /// third, and so on: values chosen to do harm could fill a long stretch, and this leaves it quickly.
    /// It comes to every cell, because their number is a power of two. Nearly always one look into the
    /// memory finds the cell, and one more the text.
    cells: Vec<u64>,
    seed: Seed,
}

/// The bytes of a text, zeros, and how many bytes there are. Or its place in `long`, and `LONG`.
type Short = [u8; 16];
const LONG: u8 = u8::MAX;

impl<'a> Texts<'a> {
    fn new(seed: Seed) -> Self {
        Texts { all: Vec::new(), long: Vec::new(), cells: Vec::new(), seed }
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = &[u8]> {
        (0..self.len()).map(|at| &self[at])
    }

    fn find_or_add(&mut self, text: &'a [u8]) -> u32 {
        if 8 * self.len() >= 7 * self.cells.len() {
            self.grow();
        }
        let mut short = [0; 16];
        let is_short = text.len() < short.len();
        let half = if is_short {
            short[..text.len()].copy_from_slice(text);
            short[15] = text.len() as u8;
            let number = u128::from_le_bytes(short);
            mix(mix(number as u64) ^ (number >> 64) as u64 ^ self.seed.0) >> 32
        } else {
            self.seed.hash_one(text) >> 32
        };
        let (mut at, mut further) = (half as usize, 0);
        loop {
            at &= self.cells.len() - 1;
            let cell = self.cells[at];
            if cell == 0 {
                break;
            }
            let id = (cell as u32 - 1) as usize;
            if cell >> 32 == half
                && if is_short { self.all[id] == short } else { self[id] == *text }
            {
                return id as u32;
            }
            further += 1;
            at += further;
        }
        self.add(if is_short { Ok(short) } else { Err(text) });
        self.cells[at] = half << 32 | self.len() as u64;
        self.len() as u32 - 1
    }

    /// Adds a short text or a long one.
    fn add(&mut self, text: Result<Short, &'a [u8]>) {
        let short = text.unwrap_or_else(|text| {
            self.long.push(text);
            let mut short = [LONG; 16];
            short[..4].copy_from_slice(&(self.long.len() as u32 - 1).to_le_bytes());
            short
        });
        self.all.push(short);
    }

    fn get(&self, at: usize) -> Result<Short, &'a [u8]> {
        match self.all[at] {
            [a, b, c, d, .., LONG] => Err(self.long[u32::from_le_bytes([a, b, c, d]) as usize]),
            short => Ok(short),
        }
    }

    fn grow(&mut self) {
        let size = (2 * self.cells.len()).max(64);
        let old = core::mem::replace(&mut self.cells, vec![0; size]);
        for cell in old.into_iter().filter(|&cell| cell != 0) {
            let (mut at, mut further) = ((cell >> 32) as usize & (size - 1), 0);
            while self.cells[at] != 0 {
                further += 1;
                at = (at + further) & (size - 1);
            }
            self.cells[at] = cell;
        }
    }
}

impl Index<usize> for Texts<'_> {
    type Output = [u8];

    fn index(&self, at: usize) -> &[u8] {
        match self.get(at) {
            Ok(short) => &self.all[at][..usize::from(short[15])],
            Err(long) => long,
        }
    }
}

/// The fixed pieces: the marks and the words. The token of a mark is even, and that of a word is odd.
struct Fixed<'a>([Texts<'a>; 2]);

impl<'a> Fixed<'a> {
    fn new(seed: Seed) -> Self {
        // SLOT and COVER take the first two numbers.
        Fixed([(); 2].map(|()| {
            let mut texts = Texts::new(seed);
            texts.find_or_add(&[SLOT_BYTE]);
            texts
        }))
    }

    fn token(&mut self, piece: Piece<'a>) -> Token {
        let is_word = match piece.shape {
            Shape::Value => return SLOT,
            Shape::Mark => 0,
            Shape::Word => 1,
        };
        2 * self.0[is_word].find_or_add(piece.text) + is_word as Token
    }

    fn text(&self, token: Token) -> &[u8] {
        &self.0[token as usize % 2][token as usize / 2]
    }
}

fn is_word(token: Token) -> bool {
    token % 2 == 1
}

/// The hash of a skeleton is the sum of these, so covering one position is cheap.
fn share_of(at: usize, token: Token) -> u64 {
    mix(mix(at as u64) ^ u64::from(token))
}

/// One position of one skeleton, covered.
#[derive(Clone, Copy)]
struct Covered {
    /// The hash of everything else, the position included.
    frame: u64,
    token: Token,
    owner: u32,
    at: u32,
}

/// Every position that `wanted` accepts, covered, one after the other.
fn cover_one(owner: u32, tokens: &[Token], wanted: impl Fn(Token) -> bool, out: &mut Vec<Covered>) {
    let all = tokens.iter().enumerate();
    let all = all.fold(0u64, |sum, (at, &token)| sum.wrapping_add(share_of(at, token)));
    for (at, &token) in tokens.iter().enumerate().filter(|(_, token)| wanted(**token)) {
        let frame = all.wrapping_sub(share_of(at, token)).wrapping_add(share_of(at, COVER));
        out.push(Covered { frame, token, owner, at: at as u32 });
    }
}

/// The same for all of them. Those with the same surroundings stand together, and among them those
/// with the same token.
fn cover<'s>(
    skeletons: impl Iterator<Item = &'s [Token]>,
    wanted: impl Fn(Token) -> bool,
) -> Vec<Covered> {
    let mut out = Vec::new();
    for (owner, tokens) in (0..).zip(skeletons) {
        cover_one(owner, tokens, &wanted, &mut out);
    }
    out.order_by_key(|x| (x.frame, x.token, x.owner, x.at));
    out
}

/// Lines that look alike once their slots are marked. At first each skeleton is a class of its own.
/// A class whose words are opened becomes another one, or joins one that is there already.
struct Classes {
    all: Vec<Class>,
    ids: Map<Box<[Token]>, u32>,
}

struct Class {
    tokens: Box<[Token]>,
    /// Empty once it has become another class.
    skeletons: Vec<u32>,
}

/// What opening the words has found out.
struct Opened {
    openings: Vec<Opening>,
    /// For each skeleton, whether one of its words could not be spared.
    needed: Vec<bool>,
}

/// What one round of opening finds.
#[derive(Default)]
struct Round {
    /// A class, and a position that becomes a slot in it.
    open: Vec<(u32, u32)>,
    /// Classes with a word that could not be spared.
    needed: Vec<u32>,
}

impl Classes {
    fn new(seed: Seed) -> Classes {
        Classes { all: Vec::new(), ids: seed.map() }
    }

    fn find_or_add(&mut self, tokens: &[Token]) -> u32 {
        if let Some(&id) = self.ids.get(tokens) {
            return id;
        }
        let id = self.all.len() as u32;
        self.add(tokens.into(), Vec::from([id]))
    }

    fn add(&mut self, tokens: Box<[Token]>, skeletons: Vec<u32>) -> u32 {
        let id = self.all.len() as u32;
        self.ids.insert(tokens.clone(), id);
        self.all.push(Class { tokens, skeletons });
        id
    }

    /// The class of each skeleton in the end.
    fn of_skeletons(&self, skeletons: usize) -> Vec<u32> {
        let mut out = vec![0; skeletons];
        for (id, class) in (0..).zip(&self.all) {
            class.skeletons.iter().for_each(|&skeleton| out[skeleton as usize] = id);
        }
        out
    }

    /// Turns each position into a slot in which enough different words are seen while all else is
    /// equal, until there is none left. A word on a single line that could not be spared makes that
    /// line `needed`.
    ///
    /// A slot can make lines alike that were not, and so open another position. Only the classes that
    /// have just changed can do so, and only they are looked at again. In a file made to do harm each
    /// slot opens the next, and looking at everything each time would take forever.
    fn open_words(&mut self, lines_like: &[u32], seed: Seed) -> Opened {
        let can_vary = |token: Token| token == SLOT || is_word(token);
        let mut out = Opened { openings: Vec::new(), needed: vec![false; lines_like.len()] };
        let first = cover(self.all.iter().map(|class| &*class.tokens), can_vary);
        let mut round = Round::default();
        for frame in first.chunk_by(|a, b| a.frame == b.frame) {
            self.look_at(frame, &mut round, &mut out.openings);
        }
        // The frames that a changed class has touched, with the classes that they still have.
        let mut touched: Map<u64, Vec<Covered>> = seed.map();
        let mut new: Vec<Covered> = Vec::new();
        while !round.open.is_empty() {
            for &class in &round.needed {
                // A word that stands on two lines is there without either of them.
                if let [only] = self.all[class as usize].skeletons[..]
                    && lines_like[only as usize] == 1
                {
                    out.needed[only as usize] = true;
                }
            }
            new.clear();
            for class in self.change(&mut round.open) {
                cover_one(class, &self.all[class as usize].tokens, can_vary, &mut new);
            }
            new.order_by_key(|x| (x.frame, x.token, x.owner, x.at));
            round = Round::default();
            for new in new.chunk_by(|a, b| a.frame == b.frame) {
                let frame = touched.entry(new[0].frame).or_insert_with(|| {
                    let from = first.partition_point(|x| x.frame < new[0].frame);
                    let same = first[from..].iter().take_while(|x| x.frame == new[0].frame);
                    same.copied().collect()
                });
                frame.extend(new);
                frame.retain(|x| !self.all[x.owner as usize].skeletons.is_empty());
                frame.order_by_key(|x| (x.token, x.owner));
                self.look_at(frame, &mut round, &mut out.openings);
            }
        }
        out
    }

    /// Lines that differ in one position only, sorted by what stands there: is it a slot?
    fn look_at(&self, frame: &[Covered], round: &mut Round, openings: &mut Vec<Opening>) {
        // SLOT is the smallest token, so a number comes first.
        let has_number = frame[0].token == SLOT;
        let words = &frame[usize::from(has_number)..];
        let bonus = if has_number { NUMBER_COUNTS_AS } else { 0 };
        if words.is_empty() || words.len() + bonus < FILLERS {
            return;
        }
        round.open.extend(words.iter().map(|word| (word.owner, word.at)));
        if words.len() <= MANY_FILLERS {
            let like = |word: &Covered| self.all[word.owner as usize].skeletons.clone();
            openings.push(Opening {
                words: words.iter().map(like).collect(),
                numbers: has_number.then(|| like(&frame[0])),
            });
        }
        if words.len() + bonus == FILLERS {
            round.needed.extend(words.iter().map(|word| word.owner));
        }
        if has_number && words.len() < FILLERS {
            round.needed.push(frame[0].owner);
        }
    }

    /// Opens these positions. Gives the classes that were not there before.
    fn change(&mut self, open: &mut [(u32, u32)]) -> Vec<u32> {
        open.order();
        // None of them is there any more, so none may be joined.
        for of_class in open.chunk_by(|a, b| a.0 == b.0) {
            self.ids.remove(&self.all[of_class[0].0 as usize].tokens);
        }
        let mut new = Vec::new();
        for of_class in open.chunk_by(|a, b| a.0 == b.0) {
            let old = &mut self.all[of_class[0].0 as usize];
            // The old ones are asked for once more, for the words that were opened.
            let mut tokens = old.tokens.clone();
            let mut skeletons = core::mem::take(&mut old.skeletons);
            of_class.iter().for_each(|&(_, at)| tokens[at as usize] = SLOT);
            let Some(&same) = self.ids.get(&tokens) else {
                new.push(self.add(tokens, skeletons));
                continue;
            };
            // The shorter list goes to the longer one.
            let known = &mut self.all[same as usize].skeletons;
            if known.len() < skeletons.len() {
                core::mem::swap(known, &mut skeletons);
            }
            known.append(&mut skeletons);
        }
        new
    }
}

fn find_sisters(kinds: &mut [About]) {
    let covered = cover(kinds.iter().map(|kind| &*kind.skeleton), is_word);
    for frame in covered.chunk_by(|a, b| a.frame == b.frame).filter(|frame| frame.len() > 1) {
        for one in frame {
            let kind = &mut kinds[one.owner as usize];
            kind.differ.push(one.at as usize);
            let others = frame.iter().map(|other| other.owner).filter(|&other| other != one.owner);
            kind.sisters.extend(others);
        }
    }
    for kind in kinds {
        kind.sisters.order();
        kind.sisters.dedup();
        kind.differ.order();
        kind.differ.dedup();
    }
}

#[cfg(test)]
mod tests {
    use alloc::format;
    use alloc::string::String;

    use super::*;

    fn found(lines: &[&str]) -> Vec<String> {
        let lines: Vec<[&[u8]; 2]> = lines.iter().map(|line| [line.as_bytes(), b""]).collect();
        let kinds = Kinds::find(lines.iter().copied(), Seed(7));
        (0..kinds.count() as Kind)
            .map(|kind| {
                let text = String::from_utf8(kinds.text(kind).to_vec()).unwrap();
                format!("{} {}", kinds.lines_of(kind).len(), text.replace('\n', "{?}"))
            })
            .collect()
    }

    #[test]
    fn numbers_are_slots() {
        let lines = ["job 1 started", "job 2 started", "job 1 done", "job 3 started"];
        assert_eq!(found(&lines), ["3 job {?} started", "1 job {?} done"]);
    }

    #[test]
    fn five_different_words_open_a_position() {
        let lines = ["for ann", "for ben", "for cid", "for dan"];
        assert_eq!(found(&lines).len(), 4);
        let lines = ["for ann", "for ben", "for cid", "for dan", "for eve", "for ann"];
        assert_eq!(found(&lines), ["6 for {?}"]);
        // A number counts as three.
        assert_eq!(found(&["for ann", "for ben", "for 7"]), ["3 for {?}"]);
        assert_eq!(found(&["for ann", "for 8", "for 7"]).len(), 2);
    }

    #[test]
    fn opening_one_position_may_open_another() {
        let mut lines = Vec::new();
        for user in ["ann", "ben", "cid", "dan", "eve"] {
            for host in ["ash", "bay", "elm", "fir", "oak"] {
                lines.push(format!("{user} at {host}"));
            }
        }
        let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        assert_eq!(found(&lines), ["25 {?} at {?}"]);
    }

    /// The first word of `start` can be opened at once, and each slot makes the next five lines alike.
    #[test]
    fn each_slot_opens_the_next() {
        const LONG: usize = 40;
        let word = |at: usize, which: char| format!("{}{which}", "xyz".repeat(at % 7 + 1));
        let end = |from: usize| (from..LONG).map(|at| format!(" {}", word(at, 'e')));
        let mut lines = vec![end(0).collect::<String>()];
        for at in 0..LONG {
            for which in ['a', 'b', 'c', 'd'] {
                let start = " 1".repeat(at);
                lines.push(format!(
                    "{start} {}{}",
                    word(at, which),
                    end(at + 1).collect::<String>()
                ));
            }
        }
        let mut lines: Vec<&str> = lines.iter().map(String::as_str).collect();
        let expected = [format!("{} {}", lines.len(), " {?}".repeat(LONG))];
        assert_eq!(found(&lines), expected);
        lines.reverse();
        assert_eq!(found(&lines), expected);
        // Without one of the words nothing opens from there on.
        lines.retain(|line| {
            *line != format!("{} {}{}", " 1".repeat(20), word(20, 'a'), end(21).collect::<String>())
        });
        assert!(found(&lines).len() > 1);
    }

    #[test]
    fn a_line_that_could_not_be_spared() {
        let needed = |lines: &[&str]| {
            let lines: Vec<[&[u8]; 2]> = lines.iter().map(|line| [line.as_bytes(), b""]).collect();
            Kinds::find(lines.iter().copied(), Seed(7)).needed
        };
        let five = ["for ann", "for ben", "for cid", "for dan", "for eve", "for ann"];
        assert_eq!(needed(&five), [false, true, true, true, true, false]);
        let six = ["for ann", "for ben", "for cid", "for dan", "for eve", "for fay"];
        assert_eq!(needed(&six), [false; 6]);
        assert_eq!(needed(&["for ann", "for ben", "for 7"]), [true; 3]);
    }

    #[test]
    fn a_slot_closes_when_too_many_words_go() {
        let lines = ["for ann", "for ben", "for cid", "for dan", "for eve", "for fay", "for ann"];
        let lines: Vec<[&[u8]; 2]> = lines.iter().map(|line| [line.as_bytes(), b""]).collect();
        let kinds = Kinds::find(lines.iter().copied(), Seed(7));
        assert!(kinds.stay_without(&[1]));
        assert!(!kinds.stay_without(&[1, 2]));
        // `ann` stands on another line too.
        assert!(kinds.stay_without(&[0, 1]));
        assert!(!kinds.stay_without(&[0, 1, 6]));
    }

    #[test]
    fn sisters_differ_in_one_word() {
        let lines = ["closed for ann", "closed for ben", "opened for ann", "opened by ben"];
        let lines: Vec<[&[u8]; 2]> = lines.iter().map(|line| [line.as_bytes(), b""]).collect();
        let kinds = Kinds::find(lines.iter().copied(), Seed(7));
        let sisters: Vec<&[Kind]> = (0..4).map(|kind| kinds.sisters(kind)).collect();
        assert_eq!(sisters, [&[1, 2][..], &[0], &[0], &[]]);
        let parts: Vec<Part> = kinds.parts(0).collect();
        let [closed, space, ann] = [&b"closed"[..], b" ", b"ann"];
        let expected = [
            Part::Differs(closed),
            Part::Fixed(space),
            Part::Fixed(b"for"),
            Part::Fixed(space),
            Part::Differs(ann),
        ];
        assert_eq!(parts, expected);
    }

    #[test]
    fn slots_and_values() {
        let lines: [[&[u8]; 2]; 2] = [[b"5 ", b"a 7"], [b"7 ", b"b"]];
        let kinds = Kinds::find(lines.iter().copied(), Seed(7));
        assert_eq!(kinds.values.iter().collect::<Vec<_>>(), [b"5", b"7"]);
        assert_eq!((kinds.slots(0), kinds.slots(1)), (&[0, 1][..], &[1][..]));
    }

    /// Words that became values are numbered with the others, in the order of the file.
    #[test]
    fn words_among_the_values() {
        let long = "a_word_that_is_longer_than_the_others";
        let names = ["7", "ann", long, "7", "123456789012345", "ann", "12345678901234", long];
        let lines = names.map(|name| [&b"for "[..], name.as_bytes()]);
        let kinds = Kinds::find(lines.into_iter(), Seed(7));
        assert_eq!(kinds.count(), 1);
        let expected = [names[0], names[1], names[2], names[4], names[6]].map(str::as_bytes);
        assert_eq!(kinds.values.iter().collect::<Vec<_>>(), expected);
        let slots: Vec<&[Value]> = (0..8).map(|line| kinds.slots(line)).collect();
        assert_eq!(slots, [[0], [1], [2], [0], [3], [1], [4], [2]]);
    }

    #[test]
    fn many_texts() {
        let all: Vec<String> = (0..3000).map(|n| "x".repeat(n % 20) + &format!("{n}")).collect();
        let mut texts = Texts::new(Seed(7));
        for _ in 0..2 {
            for (text, at) in all.iter().zip(0..) {
                assert_eq!(texts.find_or_add(text.as_bytes()), at);
            }
        }
        assert!(texts.iter().eq(all.iter().map(|text| text.as_bytes())));
    }

    /// Where the line was parted, and how a word was cut, must not be mixed up with another line.
    #[test]
    fn lines_that_only_look_alike() {
        let uuid = "req-0123abcd-0123-0123-0123-0123456789ab";
        let lines = [["a ", "b"], ["a b", ""], ["I", "x"], ["Ix", ""], [uuid, ""], ["req-5", ""]];
        let kinds = Kinds::find(lines.iter().map(|x| x.map(str::as_bytes)), Seed(7));
        let found: Vec<Kind> = (0..6).map(|line| kinds.of(line)).collect();
        assert_eq!(found, [0, 0, 1, 1, 2, 2]);
        let parts = |line| kinds.parts(kinds.of(line)).count();
        assert_eq!([0, 2, 4].map(parts), [3, 2, 2]);
    }
}
