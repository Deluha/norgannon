//! A whole piece of the file is gone, as when a disk was full for a while. Is that noticed, and is
//! the number of missing lines right?

use crate::price::merge;
use crate::rules::Ghost;
use crate::score::{in_parallel, name_of, Intact, Reopened};

const LENGTHS: [usize; 4] = [10, 60, 100, 300];
const TRIES: usize = 40;

pub fn chunks(paths: &[String]) {
    println!(
        "of {TRIES} pieces of 10, 60, 100 and 300 lines: noticed as missing, with either label,"
    );
    println!("and with the right number of missing lines\n");
    for path in paths {
        let intact = Intact::open(path);
        let n = intact.record.lines.len();
        let mut row = format!("{:15}", name_of(path));
        for length in LENGTHS {
            let starts: Vec<usize> =
                (0..TRIES).map(|k| 1 + k * (n - length - 2) / (TRIES - 1)).collect();
            let found = in_parallel(&starts, |start| {
                let gone = start..start + length;
                let after = Reopened::without(&intact.record, &gone.clone().collect());
                let news = |ghosts: &[Ghost]| -> Vec<Ghost> {
                    let is_new = |g: &&Ghost| {
                        let s = after.sighting(g);
                        !intact.known.contains(&s) && gone.clone().any(|i| intact.names(&s, i))
                    };
                    ghosts.iter().filter(is_new).cloned().collect()
                };
                let missing = news(&after.opened.ghosts);
                let unusual = news(&after.opened.unusual);
                // A named report inside a long gap in the numbers is one of the lines of that gap.
                let most = |ghosts: Vec<Ghost>| {
                    let ghosts = merge(ghosts);
                    let long = ghosts.iter().map(|g| g.lines).max().unwrap_or(0);
                    if long > 1 {
                        long
                    } else {
                        ghosts.len()
                    }
                };
                let either = !missing.is_empty() || !unusual.is_empty();
                (!missing.is_empty(), either, most(missing) == length)
            });
            let count =
                |f: &dyn Fn(&(bool, bool, bool)) -> bool| found.iter().filter(|x| f(x)).count();
            row += &format!(" | {:3} {:3} {:3}", count(&|x| x.0), count(&|x| x.1), count(&|x| x.2));
        }
        println!("{row}");
    }
}
