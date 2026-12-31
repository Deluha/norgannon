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
        ghosts.clear();
        ghosts.extend(speaking.iter().map(|guard| guard.ghost));
        // What is reported here already competes with them.
        let mut old: Vec<(Ghost, u32)> = Vec::new();
        for guard in &speaking {
            old.extend(shelf.overlapping(&guard.ghost).copied());
        }
        old.sort_by_key(|(ghost, _)| ghost.place());
        old.dedup_by_key(|(ghost, _)| ghost.place());
        ghosts.extend(old.iter().map(|(ghost, _)| *ghost));
        let keep = settle(&ghosts, &model.kinds, seed);
        let from = held_back.partition_point(|(other, _)| *other < line);
        let released = held_back[from..].iter().take_while(|(other, _)| *other == line);
        let released: Vec<&Ghost> = released.map(|(_, ghost)| ghost).collect();
        let said: Vec<&&Guard> =
            speaking.iter().zip(keep).filter(|(_, keep)| *keep).map(|(guard, _)| guard).collect();
        out[line as usize] = said.iter().any(|guard| {
            let ghost = &guard.ghost;
            // Of several names, the loss can change which one leads. Its rule then answers for
            // the ghosts of the others too.
            let ghosts_of = |expects| accounts.get(&Rule { expects, ..ghost.rule });
            let rivals: u32 = ghost.others().filter_map(ghosts_of).map(|a| a.ghosts).sum();
            let more = released.iter().filter(|other| other.rule == ghost.rule).count() as u32;
            // Another rule may see the same line and speak in place of this one.
            let mut spokesmen = said
                .iter()
                .map(|other| &other.ghost)
                .filter(|other| is_same_line(ghost, other) && who_speaks(other, ghost).is_lt());
            says_enough(ghost, line, &model.kinds)
                && guard.firm
                && accounts[&ghost.rule].affords(rivals + guard.gaps + more, guard.kin)
                && !is_ignored(ghost)
                && spokesmen.all(|other| says_enough(other, line, &model.kinds))
                && !released.iter().any(|other| is_same_line(ghost, other))
                && !old.iter().any(|(other, at)| {
                    // A line that is missing already must not swallow this one, nor may the new
                    // report merely take the place of one right beside it.
                    let is_beside = [other.gap.left, other.gap.right].contains(&Some(line));
                    missing[*at as usize].accepts(ghost)
                        || is_beside && other.kind() == ghost.kind()
                })
        });
    }
    out
}

/// Would a reader recognise the line in the report? At least half of its letters must be there. If
/// `open door` is reported as `open {?}`, nobody can tell which line it was.
fn says_enough(ghost: &Ghost, line: u32, kinds: &Kinds) -> bool {
    let kind = kinds.of(line);
    if !ghost.names(kind, kinds) {
        return false;
    }
    // Among several names, the one that fits is whole. A sister is known but for the words in which
    // the sisters differ.
    let is_vague = !ghost.is_clear() && !ghost.others().any(|other| other == kind);
    let known = known_letters(kinds, if is_vague { ghost.kind() } else { kind }, is_vague);
    let in_slots = kinds.slots(line).iter().map(|&value| letters(kinds.values[value as usize]));
    let all = kinds.parts(kind).map(|part| match part {
        Part::Fixed(text) | Part::Differs(text) => letters(text),
        Part::Slot(_) => 0,
    });
    let all = all.sum::<usize>() + in_slots.sum::<usize>();
    known > 0 && 2 * known >= all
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
