//! Finds the kinds of line: which words are fixed and which positions hold values.
//! Works on the set of distinct shapes, so the order of the lines never matters.

use crate::settings::MIN_FILLERS;
use crate::tokens::{tokens, Shape, Token};
use std::collections::{BTreeSet, HashMap, HashSet};

/// A word as a number; the numbers follow alphabetical order.
type Word = u32;
const SLOT: Word = 0;
const HOLE: Word = 1;

pub struct Kinds<'a> {
    /// The kind of each line.
    pub of_line: Vec<u32>,
    /// The text of each kind, with `<*>` where the values go.
    pub text: Vec<String>,
    /// The values of each line, left to right.
    pub values: Vec<Vec<&'a str>>,
    /// Is this line the only one with one of the words that just suffice to make a position a
    /// value? Without it that position would hold a fixed word again.
    pub needed: Vec<bool>,
}

pub fn find_kinds<'a>(lines: &[&'a str]) -> Kinds<'a> {
    let cut: Vec<Vec<Token<'a>>> = lines.iter().map(|l| tokens(l)).collect();
    // A skeleton is a line with its numbers, addresses and the like replaced by SLOT.
    let literal = |t: &Token| matches!(t.shape, None | Some(Shape::Word));
    let words: BTreeSet<&str> =
        cut.iter().flatten().filter(|t| literal(t)).map(|t| t.text).collect();
    let words: Vec<&str> = ["<*>", ""].into_iter().chain(words).collect();
    let id_of: HashMap<&str, Word> =
        words.iter().enumerate().skip(2).map(|(id, &w)| (w, id as Word)).collect();
    let mut index: HashMap<Vec<Word>, usize> = HashMap::new();
    let mut skeletons: Vec<Vec<Word>> = vec![];
    let mut fixed: Vec<Vec<bool>> = vec![]; // true at punctuation
    let mut skeleton_of = vec![];
    for line in &cut {
        let word = |t: &Token| if literal(t) { id_of[t.text] } else { SLOT };
        let skeleton: Vec<Word> = line.iter().map(word).collect();
        let id = *index.entry(skeleton).or_insert_with_key(|s| {
            skeletons.push(s.clone());
            fixed.push(line.iter().map(|t| t.shape.is_none()).collect());
            skeletons.len() - 1
        });
        skeleton_of.push(id);
    }
    let mut lines_of = vec![0; skeletons.len()];
    skeleton_of.iter().for_each(|&s| lines_of[s] += 1);
    let mut needed = vec![false; skeletons.len()];
    while open_single_words(&mut skeletons, &fixed, &lines_of, &mut needed) {}

    let mut ids: HashMap<String, u32> = HashMap::new();
    let mut text = vec![];
    let name = |s: &Vec<Word>| s.iter().map(|&w| words[w as usize]).collect::<String>();
    let kind_of: Vec<u32> = skeletons
        .iter()
        .map(|s| {
            *ids.entry(name(s)).or_insert_with_key(|name| {
                text.push(name.clone());
                text.len() as u32 - 1
            })
        })
        .collect();
    let values = cut.iter().zip(&skeleton_of).map(|(line, &s)| {
        let slots = line.iter().zip(&skeletons[s]).filter(|(_, &w)| w == SLOT);
        slots.map(|(t, _)| t.text).collect()
    });
    Kinds {
        values: values.collect(),
        needed: skeleton_of.iter().map(|&s| needed[s]).collect(),
        of_line: skeleton_of.iter().map(|&s| kind_of[s]).collect(),
        text,
    }
}

fn with_hole(skeleton: &[Word], at: usize) -> Vec<Word> {
    let mut frame = skeleton.to_vec();
    frame[at] = HOLE;
    frame
}

/// A position is a value when at least MIN_FILLERS different words fill it in otherwise equal
/// skeletons. A number seen there counts as MIN_FILLERS - 2 words. Returns whether it changed any.
/// Marks as `needed` what stands on a single line and could not be spared.
fn open_single_words(
    skeletons: &mut [Vec<Word>],
    fixed: &[Vec<bool>],
    lines_of: &[usize],
    needed: &mut [bool],
) -> bool {
    let mut same: HashMap<Vec<Word>, Vec<usize>> = HashMap::new();
    for (id, skeleton) in skeletons.iter().enumerate() {
        same.entry(skeleton.clone()).or_default().push(id);
    }
    let mut fillers: HashMap<Vec<Word>, HashSet<Word>> = HashMap::new();
    for (skeleton, ids) in &same {
        for at in (0..skeleton.len()).filter(|&at| !fixed[ids[0]][at]) {
            let words = fillers.entry(with_hole(skeleton, at)).or_default();
            words.insert(skeleton[at]);
        }
    }
    let mut changed = false;
    for (skeleton, ids) in &same {
        for at in 0..skeleton.len() {
            if fixed[ids[0]][at] || skeleton[at] == SLOT {
                continue;
            }
            let frame = with_hole(skeleton, at);
            let words = &fillers[&frame];
            let has_number = words.contains(&SLOT);
            let count = words.len() - has_number as usize;
            let bonus = if has_number { MIN_FILLERS - 2 } else { 0 };
            if count + bonus < MIN_FILLERS {
                continue;
            }
            ids.iter().for_each(|&id| skeletons[id][at] = SLOT);
            changed = true;
            // The words themselves, then the number: could the position do without it?
            let mut spare = vec![(skeleton[at], count + bonus > MIN_FILLERS)];
            spare.push((SLOT, !has_number || count >= MIN_FILLERS));
            for (word, spare) in spare {
                let mut whole = frame.clone();
                whole[at] = word;
                let Some(ids) = same.get(&whole).filter(|_| !spare) else { continue };
                if ids.iter().map(|&id| lines_of[id]).sum::<usize>() == 1 {
                    needed[ids[0]] = true;
                }
            }
        }
    }
    changed
}
