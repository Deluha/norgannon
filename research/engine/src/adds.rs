//! What each rule adds, worked out from the promises alone. `score` shows that those match what
//! really happens to within a fifth of a point, and they take seconds instead of minutes.

use crate::price::merge;
use crate::rules::{Family::*, Rule};
use crate::score::{in_parallel, name_of, Intact};

type Choice = (&'static str, fn(&Rule) -> bool);

const CHOICES: [Choice; 12] = [
    ("both neighbours, whole file only", |r| r.family == Between && r.grouping == 0),
    ("both neighbours, in groups only", |r| r.family == Between && r.grouping > 0),
    ("both neighbours", |r| r.family == Between),
    ("and one more line of history", |r| matches!(r.family, Between | BetweenAfterTwo)),
    ("and one side", |r| !matches!(r.family, Clock | Number)),
    ("and the clock", |r| r.family != Number),
    ("and numbers: everything", |_| true),
    ("all but both neighbours", |r| r.family != Between),
    ("all but history", |r| r.family != BetweenAfterTwo),
    ("all but one side", |r| !matches!(r.family, After | Before)),
    ("all but the clock", |r| r.family != Clock),
    ("all but numbers", |r| r.family != Number),
];

pub fn adds(paths: &[String]) {
    println!("percent of lines noticed, percent rebuilt, ghosts in the untouched file");
    print!("{:32}", "");
    paths.iter().for_each(|p| print!("{:>19}", name_of(p)));
    println!("{:>19}", "average");
    for (name, wanted) in CHOICES {
        print!("{name:32}");
        let mut sum = (0.0, 0.0, 0.0);
        for path in paths {
            let intact = Intact::open_with(path, &wanted);
            let lines: Vec<usize> = (1..intact.record.lines.len() - 1).collect();
            let kept = in_parallel(&lines, |i| {
                (!intact.opened.promises[i].is_empty(), intact.says_rebuild(i) == Some(true))
            });
            let percent = |k: usize| 100.0 * k as f64 / lines.len() as f64;
            let row = (
                percent(kept.iter().filter(|k| k.0).count()),
                percent(kept.iter().filter(|k| k.1).count()),
                merge(intact.opened.ghosts.clone()).len() as f64,
            );
            print!("{:7.1}{:7.1}{:5}", row.0, row.1, row.2);
            sum = (sum.0 + row.0, sum.1 + row.1, sum.2 + row.2);
        }
        let n = paths.len() as f64;
        println!("{:7.1}{:7.1}{:5.1}", sum.0 / n, sum.1 / n, sum.2 / n);
    }
}
