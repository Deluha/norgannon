//! What would be noticed if every line of one group went, worked out from the counts of the intact
//! file: take the group's lines out of the counts, look only at the gaps they leave, price the
//! rules again, and put everything back.

use crate::model::*;
use crate::price::{hear, settle, Opened};
use crate::rules::{Ghost, Suspects};
use crate::score::{name_of, Intact, Reopened, Sighting};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

/// Most groups tried for each grouping.
pub const TRIES: usize = 200;

type Touched = BTreeMap<(usize, Value), Vec<u32>>;

/// Swaps groups for shorter versions of themselves, or back.
fn swap(model: &mut Model, from: &Touched, to: &Touched) {
    for (groups, sign) in [(from, -1), (to, 1)] {
        for (&(g, key), group) in groups.iter().filter(|x| !x.1.is_empty()) {
            for (beat, regular, total) in model.tally_steps(g, group, sign as i64) {
                let rhythm = model.groupings[g].rhythms.get_mut(&beat).unwrap();
                rhythm.regular = (rhythm.regular as i64 + regular) as usize;
                rhythm.total = (rhythm.total as i64 + total) as usize;
            }
            let mut table = std::mem::take(&mut model.groupings[g]);
            model.tally(&mut table, group, sign);
            table.groups.insert(key, group.clone());
            model.groupings[g] = table;
        }
    }
    for (&(g, key), _) in to.iter().filter(|x| x.1.is_empty()) {
        model.groupings[g].groups.insert(key, vec![]);
    }
}

/// The ghosts that would speak up if the lines `gone` were deleted. `model` is a copy of the one
/// in `opened`; it is changed and put back.
pub fn without(model: &mut Model, opened: &Opened, gone: &BTreeSet<usize>) -> Vec<Ghost> {
    let mut old = Touched::new();
    let mut accounts = opened.accounts.clone();
    for &i in gone {
        for p in &model.places_of[i] {
            let group = &model.groupings[p.grouping].groups[&p.key];
            old.entry((p.grouping, p.key)).or_insert_with(|| group.clone());
        }
        for rule in &opened.guards[i] {
            accounts.get_mut(rule).unwrap().guards -= 1;
        }
    }
    let stays = |i: &u32| !gone.contains(&(*i as usize));
    let shorter = |x: (&(usize, Value), &Vec<u32>)| {
        (*x.0, x.1.iter().copied().filter(stays).collect::<Vec<u32>>())
    };
    let new: Touched = old.iter().map(shorter).collect();
    swap(model, &old, &new);
    let mut raw: Vec<Ghost> = vec![];
    for (&(g, key), group) in new.iter().filter(|x| !x.1.is_empty()) {
        // Only gaps that the deletion made in this very group.
        let before = &old[&(g, key)];
        let look = |left: i64, right: i64| {
            let inside = before.iter().map(|&i| i as i64).filter(|&i| left < i && i < right);
            inside.into_iter().any(|i| gone.contains(&(i as usize)))
        };
        model.missing_in(g, key, group, &look, &mut raw, &mut Suspects::default());
    }
    swap(model, &new, &old);
    let whole = |x: &Option<usize>| x.is_none_or(|i| !gone.contains(&i));
    raw.extend(opened.raw.iter().filter(|g| whole(&g.left) && whole(&g.right)).cloned());
    let ghosts = settle(model, hear(&raw, &mut accounts));
    let new_ones = |g: &Ghost| gone.iter().any(|&i| covers(g, i) && model.fits(g, i));
    ghosts.into_iter().filter(new_ones).collect()
}

fn covers(ghost: &Ghost, i: usize) -> bool {
    (ghost.lo < i || ghost.lo == 0) && i < ghost.hi
}

/// The groups of a grouping that can be tried: two lines or more, not touching either end of the
/// file. At most TRIES of them, evenly spread.
pub fn to_try(model: &Model, g: usize) -> Vec<BTreeSet<usize>> {
    let last = model.lines.len() - 1;
    let all: Vec<&Vec<u32>> = model.groupings[g]
        .groups
        .values()
        .filter(|x| x.len() >= 2 && x[0] != 0 && x[x.len() - 1] as usize != last)
        .collect();
    let tries = all.len().min(TRIES);
    let lines = |k: usize| all[k * all.len() / tries].iter().map(|&i| i as usize).collect();
    (0..tries).map(lines).collect()
}

/// Checks `without` against really deleting each group and learning everything again.
pub fn groups(paths: &[String]) {
    println!("file            groups  same | noticed  promised only  noticed only | ms each");
    for path in paths {
        let intact = Intact::open(path);
        let mut model = Model::learn(&intact.record);
        let (mut tried, mut real, mut only_fast, mut only_real, mut spent) = (0, 0, 0, 0, 0.0);
        for g in 1..model.groupings.len() {
            let all = to_try(&model, g);
            for gone in all.iter().step_by(all.len().div_ceil(40).max(1)) {
                let start = Instant::now();
                let fast = !without(&mut model, &intact.opened, gone).is_empty();
                spent += start.elapsed().as_secs_f64();
                let after = Reopened::without(&intact.record, gone);
                let fits = |s: &Sighting| {
                    let mut lines = gone.iter();
                    !intact.known.contains(s) && lines.any(|&i| intact.names(s, i))
                };
                let truly = after.opened.ghosts.iter().any(|x| fits(&after.sighting(x)));
                tried += 1;
                real += truly as usize;
                only_fast += (fast && !truly) as usize;
                only_real += (truly && !fast) as usize;
            }
        }
        println!(
            "{:15} {tried:6} {:5} | {real:7} {only_fast:14} {only_real:13} | {:.1}",
            name_of(path),
            tried - only_fast - only_real,
            1e3 * spent / tried.max(1) as f64
        );
    }
}
