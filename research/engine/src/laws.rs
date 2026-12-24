//! Is every promise kept? Deletes every line of many small files, which reach the limits of a rule
//! far more often than large ones do.

use crate::score::{in_parallel, name_of, Intact};
use std::collections::BTreeMap;

pub fn laws(paths: &[String]) {
    // Files, lines, promised, broken; and the rules that broke them.
    let mut rows: BTreeMap<String, [usize; 4]> = BTreeMap::new();
    let mut blame: BTreeMap<String, usize> = BTreeMap::new();
    for path in paths {
        let intact = Intact::open(path);
        let lines: Vec<usize> = (0..intact.record.lines.len()).collect();
        let noticed = in_parallel(&lines, |i| intact.delete_one(i).noticed);
        let promised = |i: usize| !intact.opened.promises[i].is_empty();
        let broken: Vec<usize> =
            lines.iter().copied().filter(|&i| promised(i) && !noticed[i]).collect();
        let name = name_of(path);
        let group = name.split('_').next().unwrap_or(name).to_string();
        let kept = lines.iter().filter(|&&i| promised(i)).count();
        for (cell, add) in
            rows.entry(group).or_default().iter_mut().zip([1, lines.len(), kept, broken.len()])
        {
            *cell += add;
        }
        for &i in &broken {
            let mut families: Vec<String> =
                intact.opened.promises[i].iter().map(|g| format!("{:?}", g.rule.family)).collect();
            families.sort();
            families.dedup();
            *blame.entry(families.join("+")).or_default() += 1;
        }
        if !broken.is_empty() {
            let first: Vec<usize> = broken.iter().take(5).map(|i| i + 1).collect();
            println!("  {name}: {} of {kept} broken, first at {first:?}", broken.len());
        }
    }
    println!("logs            files  lines  promised  broken");
    let mut all = [0; 4];
    for (group, row) in &rows {
        println!("{group:15} {:5} {:6} {:9} {:7}", row[0], row[1], row[2], row[3]);
        all.iter_mut().zip(row).for_each(|(a, b)| *a += b);
    }
    println!("{:15} {:5} {:6} {:9} {:7}", "all", all[0], all[1], all[2], all[3]);
    blame.iter().for_each(|(rule, n)| println!("  broken by {rule}: {n}"));
}
