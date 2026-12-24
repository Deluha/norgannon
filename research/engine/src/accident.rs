//! A tenth of the lines of one kind goes at once, as when one worker of ten loses its log. Is that
//! noticed, and with which label?

use crate::model::Kind;
use crate::price::{merge, Label, Opened};
use crate::rules::Ghost;
use crate::score::{in_parallel, name_of, Intact, Reopened, Sighting};
use std::collections::BTreeSet;

/// Kinds with fewer lines are not tried.
const MIN_LINES: usize = 50;

fn of_label(opened: &Opened, label: Label) -> &Vec<Ghost> {
    if label == Label::Missing {
        &opened.ghosts
    } else {
        &opened.unusual
    }
}

pub fn accidents(paths: &[String]) {
    println!("blocks: different kinds reported in the untouched file, as missing and as unusual");
    println!("accidents: how many were tried, then noticed as missing, then with either label");
    println!("lines: how many went, then named as missing, then with either label\n");
    println!("file               blocks          accidents              lines");
    for path in paths {
        let intact = Intact::open(path);
        let model = &intact.opened.model;
        let kinds: Vec<usize> =
            (0..model.kinds.len()).filter(|&k| model.lines_of[k].len() >= MIN_LINES).collect();
        let rows = in_parallel(&kinds, |k| {
            let all = &model.lines_of[k];
            let tenth = all.len() / 10;
            let gone: BTreeSet<usize> =
                (0..tenth).map(|q| all[q * all.len() / tenth + (q * 7) % 10]).collect();
            let after = Reopened::without(&intact.record, &gone);
            let named = |labels: &[Label]| {
                let seen: Vec<Sighting> = labels
                    .iter()
                    .flat_map(|&l| of_label(&after.opened, l))
                    .map(|g| after.sighting(g))
                    .collect();
                let hit = |i: &&usize| seen.iter().any(|s| intact.names(s, **i));
                gone.iter().filter(hit).count()
            };
            (gone.len(), named(&[Label::Missing]), named(&[Label::Missing, Label::Unusual]))
        });
        let blocks = |label| {
            let kinds: BTreeSet<Kind> =
                merge(of_label(&intact.opened, label).clone()).iter().map(|g| g.kind()).collect();
            kinds.len()
        };
        println!(
            "{:15} {:4} {:4} | {:5} {:5} {:5} | {:6} {:5} {:5}",
            name_of(path),
            blocks(Label::Missing),
            blocks(Label::Unusual),
            rows.len(),
            rows.iter().filter(|r| r.1 > 0).count(),
            rows.iter().filter(|r| r.2 > 0).count(),
            rows.iter().map(|r| r.0).sum::<usize>(),
            rows.iter().map(|r| r.1).sum::<usize>(),
            rows.iter().map(|r| r.2).sum::<usize>(),
        );
    }
}
