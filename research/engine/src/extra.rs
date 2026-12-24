//! After one line is deleted, is the right line named, and nothing else?

use crate::price::merge;
use crate::score::{in_parallel, name_of, Intact, Reopened, Sighting};
use std::collections::{BTreeMap, BTreeSet};

/// Lines tried for each file, evenly spread.
const TRIES: usize = 400;

/// Was the right line named, how many wrong ones at the gap, how many elsewhere, and their texts.
type Row = (bool, usize, usize, Vec<String>);

pub fn extra(paths: &[String]) {
    println!(
        "file            tried  named  alone | wrong lines at the gap, elsewhere | only wrong ones"
    );
    for path in paths {
        let intact = Intact::open(path);
        let n = intact.record.lines.len();
        let tries = TRIES.min(n - 2);
        let lines: Vec<usize> = (0..tries).map(|k| 1 + k * (n - 2) / tries).collect();
        let rows = in_parallel(&lines, |i| {
            let after = Reopened::without(&intact.record, &BTreeSet::from([i]));
            let fits = |s: &Sighting| intact.names(s, i);
            // A report that was there before, in a slightly different place, is not new.
            let old = |s: &Sighting| {
                intact.known.iter().any(|k| k.same_as(s) && k.lo < s.hi && s.lo < k.hi)
            };
            let ghosts = after.opened.ghosts.iter().map(|g| (g.clone(), after.sighting(g)));
            let news = ghosts.filter(|(_, s)| !intact.known.contains(s)).map(|x| x.0).collect();
            let shown = merge(news).into_iter().map(|g| after.sighting(&g));
            let (right, other): (Vec<_>, Vec<_>) =
                shown.filter(|s| fits(s) || !old(s)).partition(|s| fits(s));
            let near = other.iter().filter(|s| s.covers(i)).count();
            let name = |s: &Sighting| s.kinds.first().map_or("?".into(), |k| k.clone());
            let names: Vec<String> = other.iter().map(name).collect();
            (!right.is_empty(), near, other.len() - near, names)
        });
        let count = |f: &dyn Fn(&Row) -> bool| rows.iter().filter(|r| f(r)).count();
        println!(
            "{:15} {:5} {:6} {:6} | {:5} {:5} | {:5}",
            name_of(path),
            rows.len(),
            count(&|r| r.0),
            count(&|r| r.0 && r.1 + r.2 == 0),
            rows.iter().map(|r| r.1).sum::<usize>(),
            rows.iter().map(|r| r.2).sum::<usize>(),
            count(&|r| !r.0 && r.1 + r.2 > 0),
        );
        if std::env::var("TELL").is_ok() {
            let mut times: BTreeMap<(&str, &str), usize> = BTreeMap::new();
            for (&i, row) in lines.iter().zip(&rows) {
                for name in &row.3 {
                    *times.entry((intact.kind(i), name)).or_default() += 1;
                }
            }
            let mut times: Vec<_> = times.into_iter().collect();
            times.sort_by_key(|x| std::cmp::Reverse(x.1));
            for ((gone, named), k) in times.iter().take(8) {
                println!("   {k:4} deleted {gone:.70} | named {named:.70}");
            }
        }
    }
}
