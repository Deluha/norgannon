//! Kinds of line: which words are fixed, and which positions are slots.
//!
//! Works on the set of different lines, never in reading order, so that deleting one line almost
//! never changes the kinds.

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::hash::{Map, Seed, mix};
use crate::settings::{FILLERS, NUMBER_COUNTS_AS, SURE_TENTHS};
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
    pub values: Vec<&'a [u8]>,
    about: Vec<About>,
    pieces: Vec<Piece<'a>>,
    /// Without this line some slot would have too few different words, and the kinds would change.
    pub needed: Vec<bool>,
    /// The slots that few different words have opened, for when many lines go at once.
    openings: Vec<Opening>,
    /// Which openings each skeleton takes part in.
    opened_by: Map<u32, Vec<u32>>,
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
    pub fn find(lines: &[[&'a [u8]; 2]], seed: Seed) -> Kinds<'a> {
        let mut fixed = Fixed::new(seed);
        let mut known: Map<Box<[Token]>, u32> = seed.map();
        let mut skeletons: Vec<Skeleton> = Vec::new();
        let mut of_line = Vec::with_capacity(lines.len());
        let (mut cut, mut tokens) = (Vec::new(), Vec::new());
        for line in lines {
            cut.clear();
            line.iter().for_each(|part| words::cut(part, &mut cut));
            tokens.clear();
            tokens.extend(cut.iter().map(|&piece| fixed.token(piece)));
            let id = match known.get(&tokens[..]) {
                Some(&id) => id,
                None => {
                    let id = skeletons.len() as u32;
                    let tokens: Box<[Token]> = tokens.as_slice().into();
                    known.insert(tokens.clone(), id);
                    skeletons.push(Skeleton { tokens, lines: 0, needed: false });
                    id
                }
            };
            skeletons[id as usize].lines += 1;
            of_line.push(id);
        }
        drop(known);
        let mut openings = Vec::new();
        while open_words(&mut skeletons, &fixed.pieces, &mut openings, seed) {}
        let mut opened_by: Map<u32, Vec<u32>> = seed.map();
        for (at, opening) in (0..).zip(&openings) {
            let Opening { words, numbers } = opening;
            for &skeleton in words.iter().chain(numbers).flatten() {
                opened_by.entry(skeleton).or_default().push(at);
            }
        }
        let skeleton_of = of_line.clone();
        let lines_like = skeletons.iter().map(|skeleton| skeleton.lines).collect();

        // Two skeletons may be cut differently and still have the same text.
        let mut kinds: Map<Vec<u8>, Kind> = seed.map();
        let mut about: Vec<About> = Vec::new();
        let mut kind_of = Vec::with_capacity(skeletons.len());
        for skeleton in &skeletons {
            let text = fixed.text(&skeleton.tokens);
            let kind = *kinds.entry(text).or_insert_with_key(|text| {
                about.push(About {
                    skeleton: skeleton.tokens.clone(),
                    text: text.clone(),
                    lines: Vec::new(),
                    sisters: Vec::new(),
                    differ: Vec::new(),
                    constant: Vec::new(),
                });
                about.len() as Kind - 1
            });
            kind_of.push(kind);
        }
        find_sisters(&mut about, &fixed.pieces);

        // The slots are known only now, so every line is cut a second time.
        let mut ids: Map<&'a [u8], Value> = seed.map();
        let mut values = Vec::new();
        let mut slots = Vec::new();
        let mut first_slot = Vec::with_capacity(lines.len() + 1);
        for (line, skeleton) in lines.iter().zip(&of_line) {
            first_slot.push(slots.len() as u32);
            cut.clear();
            line.iter().for_each(|part| words::cut(part, &mut cut));
            let tokens = &skeletons[*skeleton as usize].tokens;
            for (piece, _) in cut.iter().zip(tokens).filter(|(_, token)| **token == SLOT) {
                slots.push(*ids.entry(piece.text).or_insert_with(|| {
                    values.push(piece.text);
                    values.len() as Value - 1
                }));
            }
        }
        first_slot.push(slots.len() as u32);
        let needed = of_line.iter().map(|&s| skeletons[s as usize].needed).collect();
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
            pieces: fixed.pieces,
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
        skeletons.sort_unstable();
        let all_gone = skeletons.chunk_by(|x, y| x == y);
        let all_gone = all_gone.filter(|x| x.len() as u32 == self.lines_like[x[0] as usize]);
        let all_gone: Vec<u32> = all_gone.map(|x| x[0]).collect();
        let mut openings: Vec<u32> =
            all_gone.iter().filter_map(|x| self.opened_by.get(x)).flatten().copied().collect();
        openings.sort_unstable();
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

    /// The lines of a kind, in the order of the file.
    pub fn lines_of(&self, kind: Kind) -> &[u32] {
        &self.about[kind as usize].lines
    }

    /// The value of a slot, if it is the same in every line of the kind, and there would still be
    /// enough of them to claim it with `fewer` lines: `n` right out of `n` is a confidence of
    /// `(n + 1/2) / (n + 1)`.
    pub fn only_value(&self, kind: Kind, slot: usize, fewer: u64) -> Option<&'a [u8]> {
        let about = &self.about[kind as usize];
        let n = (about.lines.len() as u64).saturating_sub(fewer);
        let is_sure = 10 * (2 * n + 1) >= SURE_TENTHS * 2 * (n + 1);
        let value = self.slots(about.lines[0])[slot];
        (is_sure && about.constant[slot]).then(|| self.values[value as usize])
    }

    pub fn sisters(&self, kind: Kind) -> &[Kind] {
        &self.about[kind as usize].sisters
    }

    /// The text of a kind, for its code: unlike any other kind of the file.
    pub fn text(&self, kind: Kind) -> &[u8] {
        &self.about[kind as usize].text
    }

    pub fn parts(&self, kind: Kind) -> impl Iterator<Item = Part<'a>> {
        let about = &self.about[kind as usize];
        let mut slot = 0;
        about.skeleton.iter().enumerate().map(move |(at, &token)| {
            if token == SLOT {
                slot += 1;
                return Part::Slot(slot - 1);
            }
            let text = self.pieces[token as usize].text;
            match about.differ.binary_search(&at) {
                Ok(_) => Part::Differs(text),
                Err(_) => Part::Fixed(text),
            }
        })
    }
}

/// The fixed pieces, each once.
struct Fixed<'a> {
    pieces: Vec<Piece<'a>>,
    ids: Map<(bool, &'a [u8]), Token>,
}

impl<'a> Fixed<'a> {
    fn new(seed: Seed) -> Self {
        // SLOT and COVER take the first two numbers.
        let none = Piece { text: &[SLOT_BYTE], shape: Shape::Mark };
        Fixed { pieces: Vec::from([none; 2]), ids: seed.map() }
    }

    fn token(&mut self, piece: Piece<'a>) -> Token {
        if piece.shape == Shape::Value {
            return SLOT;
        }
        *self.ids.entry((piece.shape == Shape::Word, piece.text)).or_insert_with(|| {
            self.pieces.push(piece);
            self.pieces.len() as Token - 1
        })
    }

    fn text(&self, tokens: &[Token]) -> Vec<u8> {
        tokens.iter().flat_map(|&token| self.pieces[token as usize].text).copied().collect()
    }
}

/// A line with a mark in place of each slot.
struct Skeleton {
    tokens: Box<[Token]>,
    lines: u32,
    needed: bool,
}

/// The hash of a skeleton is the sum of these, so covering one position is cheap.
fn share_of(at: usize, token: Token) -> u64 {
    mix(mix(at as u64) ^ u64::from(token))
}

/// One position of one skeleton, covered.
struct Covered {
    /// The hash of everything else, the position included.
    frame: u64,
    token: Token,
    owner: u32,
    at: u32,
}

/// Every position that `wanted` accepts, covered. Those with the same surroundings stand together,
/// and among them those with the same token.
fn cover<'s>(
    skeletons: impl Iterator<Item = &'s [Token]>,
    wanted: impl Fn(Token) -> bool,
) -> Vec<Covered> {
    let mut out = Vec::new();
    for (owner, tokens) in (0..).zip(skeletons) {
        let all = tokens.iter().enumerate();
        let all = all.fold(0u64, |sum, (at, &token)| sum.wrapping_add(share_of(at, token)));
        for (at, &token) in tokens.iter().enumerate().filter(|(_, token)| wanted(**token)) {
            let frame = all.wrapping_sub(share_of(at, token)).wrapping_add(share_of(at, COVER));
            out.push(Covered { frame, token, owner, at: at as u32 });
        }
    }
    out.sort_unstable_by_key(|x| (x.frame, x.token, x.owner, x.at));
    out
}

/// Turns each position into a slot in which enough different words are seen while all else is
/// equal. Says whether there was one. A word on a single line that could not be spared makes that
/// line `needed`.
fn open_words(
    skeletons: &mut [Skeleton],
    pieces: &[Piece],
    openings: &mut Vec<Opening>,
    seed: Seed,
) -> bool {
    // Skeletons that have become equal count once.
    let mut classes: Map<&[Token], u32> = seed.map();
    let mut members: Vec<Vec<u32>> = Vec::new();
    for (id, skeleton) in (0..).zip(&*skeletons) {
        let class = *classes.entry(&skeleton.tokens).or_insert_with(|| {
            members.push(Vec::new());
            members.len() as u32 - 1
        });
        members[class as usize].push(id);
    }
    drop(classes);
    let first = |members: &Vec<u32>| &*skeletons[members[0] as usize].tokens;
    let can_vary = |token: Token| token == SLOT || pieces[token as usize].shape == Shape::Word;
    let covered = cover(members.iter().map(first), can_vary);

    let mut open: Vec<(u32, u32)> = Vec::new();
    let mut needed: Vec<u32> = Vec::new();
    for frame in covered.chunk_by(|a, b| a.frame == b.frame) {
        // SLOT is the smallest token, so a number comes first.
        let has_number = frame[0].token == SLOT;
        let words = &frame[usize::from(has_number)..];
        let bonus = if has_number { NUMBER_COUNTS_AS } else { 0 };
        if words.is_empty() || words.len() + bonus < FILLERS {
            continue;
        }
        open.extend(words.iter().map(|word| (word.owner, word.at)));
        if words.len() <= MANY_FILLERS {
            let like = |word: &Covered| members[word.owner as usize].clone();
            openings.push(Opening {
                words: words.iter().map(like).collect(),
                numbers: has_number.then(|| like(&frame[0])),
            });
        }
        if words.len() + bonus == FILLERS {
            needed.extend(words.iter().map(|word| word.owner));
        }
        if has_number && words.len() < FILLERS {
            needed.push(frame[0].owner);
        }
    }
    for class in needed {
        // A word that stands on two lines is there without either of them.
        if let [only] = members[class as usize][..]
            && skeletons[only as usize].lines == 1
        {
            skeletons[only as usize].needed = true;
        }
    }
    for &(class, at) in &open {
        for &id in &members[class as usize] {
            skeletons[id as usize].tokens[at as usize] = SLOT;
        }
    }
    !open.is_empty()
}

fn find_sisters(kinds: &mut [About], pieces: &[Piece]) {
    let is_word = |token: Token| token != SLOT && pieces[token as usize].shape == Shape::Word;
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
        kind.sisters.sort_unstable();
        kind.sisters.dedup();
        kind.differ.sort_unstable();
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
        let kinds = Kinds::find(&lines, Seed(7));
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

    #[test]
    fn a_line_that_could_not_be_spared() {
        let needed = |lines: &[&str]| {
            let lines: Vec<[&[u8]; 2]> = lines.iter().map(|line| [line.as_bytes(), b""]).collect();
            Kinds::find(&lines, Seed(7)).needed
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
        let kinds = Kinds::find(&lines, Seed(7));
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
        let kinds = Kinds::find(&lines, Seed(7));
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
        let kinds = Kinds::find(&lines, Seed(7));
        assert_eq!(kinds.values, [b"5", b"7"]);
        assert_eq!((kinds.slots(0), kinds.slots(1)), (&[0, 1][..], &[1][..]));
    }
}
