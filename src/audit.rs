//! What nor promises for each line, worked out without deleting anything.
//! docs/engine.md section 6, "The promise".

use alloc::vec;
use alloc::vec::Vec;

use crate::hash::Seed;
use crate::kinds::{Kind, Kinds, Part};
use crate::rules::neighbours::Guard;
use crate::rules::{Accounts, Ghost, Line, Model, Rule, Shelf, is_same_line, settle, who_speaks};

/// Says for each line whether nor would call it missing if it were gone. `missing` is what is
/// reported now, and `held_back` what else each line would let speak if it were gone. A rule that expects a kind which `is_ignored` accepts promises nothing.
pub fn promises(
    model: &Model,
    guards: &[Guard],
    accounts: &Accounts,
    missing: &[Line],
    held_back: &[(u32, Ghost)],
    is_ignored: impl Fn(&Ghost) -> bool,
    seed: Seed,
) -> Vec<bool> {
    let mut out = vec![false; model.kinds.lines() as usize];
    let shelf = (0..).zip(missing);
    let shelf = Shelf::new(shelf.flat_map(|(at, line)| line.ghosts.iter().map(move |x| (*x, at))));
    let mut ghosts: Vec<Ghost> = Vec::new();
    for of_line in guards.chunk_by(|a, b| a.line == b.line) {
        let line = of_line[0].line;
        // Without a line that a slot needs, the kinds would be others.
        if model.kinds.needed[line as usize] {
            continue;
        }
        let may =
            |guard: &&Guard| accounts.get(&guard.ghost.rule).is_some_and(|a| a.might_afford());
        let speaking: Vec<&Guard> = of_line.iter().filter(may).collect();
        if speaking.is_empty() {
            continue;
        }
        // What is reported here already competes with them.
        let lo = speaking.iter().map(|guard| guard.ghost.gap.lo).min().unwrap_or(0);
        let hi = speaking.iter().map(|guard| guard.ghost.gap.hi).max().unwrap_or(0);
        let old: Vec<(Ghost, u32)> = shelf.overlapping(lo, hi).copied().collect();
        ghosts.clear();
        ghosts.extend(speaking.iter().map(|guard| guard.ghost));
        ghosts.extend(old.iter().map(|(ghost, _)| *ghost));
        let keep = settle(&ghosts, &model.kinds, seed);
        let from = held_back.partition_point(|(other, _)| *other < line);
        let released = held_back[from..].iter().take_while(|(other, _)| *other == line);
        let released: Vec<&Ghost> = released.map(|(_, ghost)| ghost).collect();
        let said: Vec<&&Guard> =
            speaking.iter().zip(keep).filter(|(_, keep)| *keep).map(|(guard, _)| guard).collect();
        let reader = Reader::new(line, &model.kinds);
        let is_kept = |guard: &Guard| {
            let ghost = &guard.ghost;
            // Of several names, the loss can change which one leads. Its rule then answers for
            // the ghosts of the others too.
            let ghosts_of = |expects| accounts.get(&Rule { expects, ..ghost.rule });
            let rivals: u32 = ghost.others().filter_map(ghosts_of).map(|a| a.ghosts).sum();
            let more = released.iter().filter(|other| other.rule == ghost.rule).count() as u32;
            guard.holds
                && guard.inside
                && guard.firm
                && accounts[&ghost.rule].affords(rivals + guard.gaps + more, guard.kin)
                && !is_ignored(ghost)
                && model.groups.all[ghost.gap.grouping as usize].survives(ghost.gap.group)
                && reader.recognises(ghost)
        };
        let is_said = |ghost: &Ghost| {
            // Another rule may see the same line and speak in place of this one.
            let mut spokesmen = said.iter().filter(|other| {
                is_same_line(ghost, &other.ghost) && who_speaks(&other.ghost, ghost).is_lt()
            });
            spokesmen.all(|other| other.holds && other.inside && reader.recognises(&other.ghost))
                && !released.iter().any(|other| is_same_line(ghost, other))
                && !old.iter().any(|(other, at)| {
                    // A line that is missing already must not swallow this one, nor may the new
                    // report merely take the place of one that goes.
                    let goes = [other.gap.left, other.gap.right].contains(&Some(line))
                        || may_fall_silent(other, model);
                    missing[*at as usize].accepts(ghost) || goes && is_like(other, ghost)
                })
        };
        out[line as usize] = said.iter().any(|guard| is_kept(guard) && is_said(&guard.ghost));
    }
    out
}

fn is_like(x: &Ghost, y: &Ghost) -> bool {
    x.kind() == y.kind() && x.gap.lo < y.gap.hi && y.gap.lo < x.gap.hi
}

/// If the reach of a grouping grows by the loss, nor is no longer sure that a group near the end
/// of the file is complete, and says nothing about it.
fn may_fall_silent(ghost: &Ghost, model: &Model) -> bool {
    let reach = model.groups.all[ghost.gap.grouping as usize].most_reach;
    let is_near = |lines: u32| lines <= reach + 1;
    match (ghost.gap.left, ghost.gap.right) {
        (None, Some(right)) => is_near(right),
        (Some(left), None) => is_near(model.kinds.lines() - left),
        _ => false,
    }
}

/// Somebody who looks for one line among the reports.
struct Reader<'k, 'a> {
    kinds: &'k Kinds<'a>,
    kind: Kind,
    /// How many letters the line has.
    letters: usize,
    /// How many of them a report on its kind says.
    known: usize,
}

impl<'k, 'a> Reader<'k, 'a> {
    fn new(line: u32, kinds: &'k Kinds<'a>) -> Self {
        let kind = kinds.of(line);
        let fixed = kinds.parts(kind).map(|part| match part {
            Part::Fixed(text) | Part::Differs(text) => letters(text),
            Part::Slot(_) => 0,
        });
        let in_slots = kinds.slots(line).iter().map(|&value| letters(kinds.values[value as usize]));
        let letters = fixed.chain(in_slots).sum();
        Reader { kinds, kind, letters, known: known_letters(kinds, kind, false) }
    }

    /// Would they recognise it? At least half of its letters must be there. If `open door` is
    /// reported as `open {?}`, nobody can tell which line it was.
    fn recognises(&self, ghost: &Ghost) -> bool {
        if !ghost.names(self.kind, self.kinds) {
            return false;
        }
        // Among several names, the one that fits is whole. A sister is known but for the words in
        // which the sisters differ.
        let is_vague = !ghost.is_clear() && !ghost.others().any(|other| other == self.kind);
        let known =
            if is_vague { known_letters(self.kinds, ghost.kind(), true) } else { self.known };
        known > 0 && 2 * known >= self.letters
    }
}

/// The letters in a report on this kind, once one of its lines is gone.
fn known_letters(kinds: &Kinds, kind: Kind, is_vague: bool) -> usize {
    let parts = kinds.parts(kind).map(|part| match part {
        Part::Fixed(text) => letters(text),
        Part::Differs(text) if !is_vague => letters(text),
        Part::Differs(_) => 0,
        Part::Slot(slot) => kinds.only_value(kind, slot, 1).map_or(0, letters),
    });
    parts.sum()
}

fn letters(text: &[u8]) -> usize {
    let chars = text.utf8_chunks().flat_map(|chunk| chunk.valid().chars());
    chars.filter(|c| c.is_alphabetic()).count()
}
