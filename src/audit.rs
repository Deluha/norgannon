//! What nor promises for each line, worked out without deleting anything.
//! docs/engine.md section 6, "The promise".

use alloc::vec;
use alloc::vec::Vec;

use crate::hash::Seed;
use crate::rules::neighbours::Guard;
use crate::rules::{Accounts, Ghost, Model, Rule, Shelf, settle};

/// Says for each line whether nor would call it missing if it were gone. `missing` is what is
/// reported now. A rule that expects a kind which `is_ignored` accepts promises nothing.
pub fn promises(
    model: &Model,
    guards: &[Guard],
    accounts: &Accounts,
    missing: &[Ghost],
    is_ignored: impl Fn(&Ghost) -> bool,
    seed: Seed,
) -> Vec<bool> {
    let mut out = vec![false; model.kinds.lines() as usize];
    let shelf = Shelf::new(missing.iter().copied());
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
        let mut old: Vec<Ghost> = Vec::new();
        for guard in &speaking {
            old.extend(shelf.overlapping(&guard.ghost).copied());
        }
        old.sort_by_key(Ghost::place);
        old.dedup_by_key(|ghost| ghost.place());
        ghosts.extend(old);
        let keep = settle(&ghosts, &model.kinds, seed);
        let kind = model.kinds.of(line);
        out[line as usize] = speaking.iter().zip(keep).any(|(guard, keep)| {
            let ghost = &guard.ghost;
            // Of several names, the loss can change which one leads. Its rule then answers for
            // the ghosts of the others too.
            let ghosts_of = |expects| accounts.get(&Rule { expects, ..ghost.rule });
            let rivals: u32 = ghost.others().filter_map(ghosts_of).map(|a| a.ghosts).sum();
            keep && ghost.names(kind, &model.kinds)
                && guard.firm
                && accounts[&ghost.rule].affords(rivals + guard.gaps, guard.kin)
                && !is_ignored(ghost)
        });
    }
    out
}
