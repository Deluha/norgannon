//! Twice the lines may take a little more than twice the work, and no more. docs/code.md section 6.
//!
//! Work is counted in questions to the rules and not in seconds, so the answer is the same on every
//! machine.

use std::fmt::Write;
use std::thread;

use norgannon::{Options, examine};

/// When the lines double, the count may grow at most by this much, in hundredths.
const MOST: u64 = 220;

/// The same numbers on every run.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 =
            self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % limit
    }
}

fn time(seconds: u64) -> String {
    let (day, rest) = (seconds / 86_400, seconds % 86_400);
    format!("2026-12-{:02} {:02}:{:02}:{:02}", day + 1, rest / 3600, rest / 60 % 60, rest % 60)
}

/// Thirty jobs at a time, each with four lines in order, and some other lines between them. One line in
/// `lost` is left out.
fn jobs(lines: usize, lost: u64) -> String {
    let (mut random, mut out) = (Random(7), String::new());
    let (mut running, mut next, mut now): (Vec<(u64, usize)>, u64, u64) = (Vec::new(), 9000, 0);
    for _ in 0..lines {
        now += random.below(3);
        if random.below(6) == 0 {
            writeln!(out, "{} queue depth {}", time(now), random.below(500)).unwrap();
            continue;
        }
        if running.len() < 30 {
            next += 1;
            running.push((next, 0));
        }
        let at = random.below(running.len() as u64) as usize;
        let (job, step) = running[at];
        if lost == 0 || random.below(lost) > 0 {
            let what = ["started", "read its input", "saved", "closed"][step];
            writeln!(out, "{} job {job} {what}", time(now)).unwrap();
        }
        running[at].1 += 1;
        if step == 3 {
            running.swap_remove(at);
        }
    }
    out
}

/// A clock for each of eight machines, and a number that runs through all lines. Some are lost.
fn clocks(lines: usize) -> String {
    let (mut random, mut out) = (Random(8), String::new());
    for at in 0..lines as u64 {
        if random.below(300) > 0 {
            writeln!(out, "{at} {} node-{} is alive", time(at * 5), at % 8).unwrap();
        }
    }
    out
}

/// Three hundred kinds of line in no order at all.
fn chaos(lines: usize) -> String {
    let (mut random, mut out) = (Random(9), String::new());
    for _ in 0..lines {
        let kind = random.below(300) as usize;
        // They differ in their punctuation, or else they would become one kind.
        out.extend(
            [1, 8, 64].map(|part| ['!', '$', '%', '&', '*', '+', '/', '='][kind / part % 8]),
        );
        writeln!(out, " {}", random.below(1_000_000)).unwrap();
    }
    out
}

/// A log of ours, as often as it takes to have so many lines.
fn repeated(log: &str, lines: usize) -> String {
    log.split_inclusive('\n').cycle().take(lines).collect()
}

/// Writes a log of so many lines.
type Make = Box<dyn Fn(usize) -> String + Sync>;

#[test]
fn twice_the_lines_is_twice_the_work() {
    const LINES: usize = 20_000;
    let made: [(&str, Make); 6] = [
        ("jobs", Box::new(|lines| jobs(lines, 0))),
        ("jobs that lack lines", Box::new(|lines| jobs(lines, 200))),
        ("clocks", Box::new(clocks)),
        ("chaos", Box::new(chaos)),
        ("postgres", Box::new(|n| repeated(include_str!("../score/files/postgres.log"), n))),
        ("git", Box::new(|n| repeated(include_str!("../score/files/git.log"), n))),
    ];
    let count = |text: String| examine(text.as_bytes(), &Options::default()).ok().unwrap().asked();
    thread::scope(|scope| {
        let count = &count;
        let all: Vec<_> = (made.iter())
            .map(|(name, make)| {
                (name, [LINES, 2 * LINES].map(|lines| scope.spawn(move || count(make(lines)))))
            })
            .collect();
        for (name, both) in all {
            let [once, twice] = both.map(|one| one.join().unwrap());
            println!(
                "{name}: {once} questions, then {twice}: {} of 100",
                100 * twice / once.max(1)
            );
            assert!(once > 4 * LINES as u64, "{name}: {once} questions are too few to count");
            assert!(100 * twice <= MOST * once, "{name}: {once} questions became {twice}");
        }
    });
}
