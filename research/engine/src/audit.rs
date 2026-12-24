//! Prints what `nor FILE` will one day say on its main screen: how many lines could be put back,
//! noticed or lost, what happens when a whole group goes, what is missing, and what was not counted.

use crate::group::{to_try, without};
use crate::model::*;
use crate::price::{merge, Label};
use crate::rules::{Ghost, Suspects};
use crate::score::{name_of, text_of, Intact};
use std::collections::BTreeMap;

/// Kinds listed among those that could vanish.
const LISTED: usize = 6;

pub fn audit(paths: &[String]) {
    for path in paths {
        let intact = Intact::open(path);
        println!("{path}  {} lines", intact.record.lines.len());
        one_line(&intact);
        whole_groups(&intact);
        ghosts(&intact, Label::Missing);
        ghosts(&intact, Label::Unusual);
        not_counted(&intact);
    }
}

/// One row for each file: what would become of each line, and what is reported now.
pub fn counts(paths: &[String]) {
    println!("file              rebuild  notice  vanish | missing  unusual");
    for path in paths {
        let intact = Intact::open(path);
        let (rebuild, notice, lost) = fates(&intact);
        let vanish: usize = lost.values().sum();
        let missing = merge(intact.opened.ghosts.clone()).len();
        let unusual = merge(intact.opened.unusual.clone()).len();
        let name = name_of(path);
        println!("{name:18}{rebuild:7} {notice:7} {vanish:7} | {missing:7} {unusual:8}");
    }
}

/// Every line with what would become of it, as `nor FILE --audit` will print it.
pub fn marks(paths: &[String]) {
    for path in paths {
        let intact = Intact::open(path);
        for (i, promise) in intact.opened.promises.iter().enumerate() {
            let mark = match (intact.says_rebuild(i) == Some(true), promise.is_empty()) {
                (true, _) => "rebuild",
                (_, false) => "notice",
                _ => "vanish",
            };
            println!("{mark:7} {:6}  {}", i + 1, intact.record.lines[i]);
        }
    }
}

/// How many lines could be rebuilt, how many would be noticed, and how many of each kind lost.
fn fates(intact: &Intact) -> (usize, usize, BTreeMap<Kind, usize>) {
    let (model, promises) = (&intact.opened.model, &intact.opened.promises);
    let (mut rebuild, mut notice) = (0, 0);
    let mut lost: BTreeMap<Kind, usize> = BTreeMap::new();
    for (i, promise) in promises.iter().enumerate() {
        // The line is still here, so nor can check its own guess before promising it.
        if intact.says_rebuild(i) == Some(true) {
            rebuild += 1;
        } else if !promise.is_empty() {
            notice += 1;
        } else {
            *lost.entry(model.kind(i)).or_default() += 1;
        }
    }
    (rebuild, notice, lost)
}

fn one_line(intact: &Intact) {
    let model = &intact.opened.model;
    let (rebuild, notice, lost) = fates(intact);
    println!(
        "\n  If any one line were deleted: rebuild {rebuild}, notice {notice}, vanish {}",
        model.lines.len() - rebuild - notice
    );
    let mut lost: Vec<_> = lost.into_iter().collect();
    lost.sort_by_key(|x| (std::cmp::Reverse(x.1), x.0));
    for (kind, lines) in lost.iter().take(LISTED) {
        let all = model.lines_of[*kind as usize].len();
        println!("    could vanish: {lines} of {all}  {}", model.kinds[*kind as usize]);
    }
}

fn whole_groups(intact: &Intact) {
    let mut model = Model::learn(&intact.record);
    println!("\n  If every line of one group were deleted:");
    for g in 1..model.groupings.len() {
        let all = to_try(&model, g);
        let noticed =
            all.iter().filter(|gone| !without(&mut model, &intact.opened, gone).is_empty()).count();
        // The slot that holds the most keys gives the grouping its name.
        let groups = &model.groupings[g].groups;
        let mut columns: BTreeMap<Column, usize> = BTreeMap::new();
        for (&key, group) in groups {
            for &i in group {
                let line = &model.lines[i as usize];
                for (at, _) in line.values.iter().enumerate().filter(|x| *x.1 == key) {
                    *columns.entry((line.kind, at)).or_default() += 1;
                }
            }
        }
        let (kind, at) = *columns.iter().max_by_key(|x| (x.1, std::cmp::Reverse(x.0))).unwrap().0;
        let kinds: std::collections::BTreeSet<Kind> = columns.keys().map(|c| c.0).collect();
        let lines: usize = groups.values().map(|x| x.len()).sum();
        println!(
            "    notice {noticed} of {} tried; {} groups, {lines} lines, {} kinds; slot {} of {}",
            all.len(),
            groups.len(),
            kinds.len(),
            at + 1,
            model.kinds[kind as usize]
        );
    }
}

fn ghosts(intact: &Intact, label: Label) {
    let opened = &intact.opened;
    let shown = if label == Label::Missing { &opened.ghosts } else { &opened.unusual };
    let shown = merge(shown.clone());
    println!("\n  {label:?}: {}", shown.len());
    for ghost in shown {
        let account = opened.accounts[&ghost.rule];
        let lines = &intact.record.lines;
        let show = |i: usize| println!("    {:6}  {}", i + 1, lines[i]);
        ghost.left.into_iter().for_each(show);
        println!("         ?  {}", text_of(&opened.model, &ghost));
        ghost.right.into_iter().for_each(show);
        println!(
            "            {:?}, lines {} to {}, guards {}, ghosts {}",
            ghost.rule.family,
            ghost.lo + 1,
            ghost.hi + 1,
            account.guards,
            account.ghosts
        );
    }
}

/// Groups near the end of the file whose next line may simply not have been written yet.
fn not_counted(intact: &Intact) {
    let (model, opened) = (&intact.opened.model, &intact.opened);
    let mut found: Vec<Ghost> = vec![];
    for (g, grouping) in model.groupings.iter().enumerate().skip(1) {
        for (&key, group) in &grouping.groups {
            let sequence = model.sequence(grouping, group);
            if sequence[group.len() + 1].is_some() {
                continue;
            }
            let last = group.len() - 1;
            let gap = model.gap(g, key, Some(group[last]), None);
            let ends = (sequence[last], model.kind(group[last] as usize), END);
            let judged = model.judge(&gap, group.len(), ends, None, &Suspects::default());
            found.extend(judged.into_iter().map(|x| x.1));
        }
    }
    found.retain(|x| {
        opened.accounts.get(&x.rule).is_some_and(|a| a.label(&x.rule) == Some(Label::Missing))
    });
    println!(
        "\n  Not counted, because the file ends too soon after it: {}",
        merge(found.clone()).len()
    );
    for ghost in merge(found) {
        println!("    after line {}: {}", ghost.lo + 1, text_of(model, &ghost));
    }
}
