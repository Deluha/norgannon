//! Small made-up logs in thirteen shapes, on which rules stand at their limits far more often than
//! on large ones. The first six shapes were written by someone who had read the plan only, to find
//! promises that break. The other seven were written after those were mended, to find more.

use super::Sample;
use super::line::{Line, START, line, sample, sort};
use super::random::Random;

type Shape = fn(&mut Random) -> Vec<Line>;

const SHAPES: [(&str, Shape); 13] = [
    ("chain", chain),
    ("cycle", cycle),
    ("jobs", jobs),
    ("users", users),
    ("clock", clock),
    ("counter", counter),
    ("runs", runs),
    ("fewjobs", few_jobs),
    ("five", five),
    ("twoclocks", two_clocks),
    ("counted", counted),
    ("sessions", sessions),
    ("mix", mix),
];

/// All shapes for one seed.
pub fn small(seed: u32) -> impl Iterator<Item = Sample> {
    SHAPES.iter().map(move |(shape, make)| {
        let name = format!("small/{shape}-{seed}");
        let mut random = Random::named(&name);
        // Some shapes can come out with a few dozen lines or with 800: then the dice are thrown
        // again. Outside these limits a log is no test of rules that barely hold.
        let mut lines = make(&mut random);
        while !(80..=500).contains(&lines.len()) {
            lines = make(&mut random);
        }
        sort(&mut lines);
        sample(&name, &lines, None)
    })
}

const KINDS: [&str; 6] =
    ["alpha started", "beta reads", "gamma wrote", "delta checks", "epsilon done", "zeta sleeps"];
const WORDS: [&str; 10] =
    ["amber", "birch", "cedar", "daisy", "elder", "fern", "grove", "hazel", "iris", "juniper"];

fn six_digits(r: &mut Random) -> i64 {
    r.range(100_000..1_000_000)
}

fn five_digits(r: &mut Random) -> i64 {
    r.range(10_000..1_000_000)
}

fn any_kind(r: &mut Random, time: i64) -> Line {
    let kind = r.pick(&KINDS);
    line(time, kind, format!("{kind} {}", six_digits(r)))
}

/// One process with a random habit: after each kind come one or two others.
fn chain(r: &mut Random) -> Vec<Line> {
    let kinds = r.index(4) + 3;
    let mut next = vec![];
    for _ in 0..kinds {
        let first = r.index(kinds);
        let second = (first + 1 + r.index(kinds - 1)) % kinds;
        next.push((first, second, r.pick(&[1000, 1000, 970, 900, 700, 500])));
    }
    let (mut lines, mut time, mut at) = (vec![], START, 0);
    for _ in 0..r.range(150..400) {
        time += r.spread();
        lines.push(line(time, KINDS[at], format!("{} {}", KINDS[at], six_digits(r))));
        let (first, second, often) = next[at];
        at = if r.chance(often) { first } else { second };
        if r.chance(10) {
            at = r.index(kinds);
        }
    }
    lines
}

fn random_steps(r: &mut Random, kinds: usize, count: i64) -> Vec<usize> {
    (0..count).map(|_| r.index(kinds)).collect()
}

/// A fixed round of 2 to 7 steps, with few mistakes.
fn cycle(r: &mut Random) -> Vec<Line> {
    let kinds = r.index(3) + 2;
    let count = r.range(2..8);
    let steps = random_steps(r, kinds, count);
    let mistakes = r.pick(&[0, 0, 10, 30]);
    let (mut lines, mut time) = (vec![], START);
    let enough = r.index(250) + 150;
    while lines.len() < enough {
        for &step in &steps {
            if !r.chance(mistakes) {
                time += r.spread();
                lines.push(line(time, KINDS[step], format!("{} {}", KINDS[step], six_digits(r))));
            }
        }
    }
    lines
}

/// Jobs that overlap, each with the same steps and its own number.
fn jobs(r: &mut Random) -> Vec<Line> {
    let kinds = r.index(3) + 3;
    let count = r.range(2..6);
    let steps = random_steps(r, kinds, count);
    let mistakes = r.pick(&[0, 0, 10, 30]);
    let (mut lines, mut start) = (vec![], START);
    for job in 0..r.range(40..90) {
        start += r.spread();
        let mut time = start;
        for &step in &steps {
            if !r.chance(mistakes) {
                let text = format!("job {}: {} {}", 4000 + 7 * job, KINDS[step], six_digits(r));
                lines.push(line(time, KINDS[step], text));
            }
            time += r.range(10..60_000);
        }
    }
    lines
}

/// An ordinary round in which a name varies, some names far more common than others.
fn users(r: &mut Random) -> Vec<Line> {
    const NAMES: [&str; 7] = ["anna", "boris", "carla", "deniz", "emil", "fatou", "goran"];
    let names = &NAMES[..r.index(5) + 3];
    let mut weights = vec![];
    for _ in names {
        let share = r.range(0..1000);
        weights.push(share * share + 10_000);
    }
    let (mut lines, mut time) = (vec![], START);
    for _ in 0..r.range(50..110) {
        let mut at = r.range(0..weights.iter().sum());
        let mut who = 0;
        while at >= weights[who] {
            at -= weights[who];
            who += 1;
        }
        for did in ["login", "opened mail for", "bye"] {
            time += r.spread();
            lines.push(line(time, did, format!("{did} {} {}", names[who], six_digits(r))));
        }
    }
    lines
}

/// A beat with mistakes, among random lines.
fn clock(r: &mut Random) -> Vec<Line> {
    let mistakes = r.pick(&[0, 20, 60, 100, 120]);
    let (mut lines, mut time) = (vec![], START);
    for _ in 0..r.range(80..200) {
        time += 60_000 + r.range(-300..300);
        if r.chance(mistakes) {
            time += r.range(5000..50_000);
        }
        lines.push(line(time, "queue depth", format!("queue depth {}", r.range(0..100))));
        if r.chance(700) {
            let later = time + r.range(1000..50_000);
            lines.push(any_kind(r, later));
        }
    }
    lines
}

/// Tickets numbered in order, with jumps.
fn counter(r: &mut Random) -> Vec<Line> {
    let mistakes = r.pick(&[0, 20, 60, 100]);
    let (mut lines, mut time, mut ticket) = (vec![], START, 1000);
    for _ in 0..r.range(80..200) {
        time += r.spread();
        ticket += if r.chance(mistakes) { r.range(-3..9) } else { 1 };
        lines.push(line(time, "ticket", format!("ticket {ticket} printed")));
        if r.chance(700) {
            lines.push(any_kind(r, time + 5));
        }
    }
    lines
}

/// Rounds with equal lines side by side.
fn runs(r: &mut Random) -> Vec<Line> {
    let mut steps = vec![];
    for word in &WORDS[..r.index(2) + 2] {
        for _ in 0..r.pick(&[1, 2, 2, 3]) {
            steps.push(*word);
        }
    }
    if r.chance(300) {
        r.shuffle(&mut steps);
    }
    let mistakes = r.pick(&[0, 0, 10, 40]);
    let (mut lines, mut time) = (vec![], START);
    for _ in 0..r.range(18..60) {
        for word in &steps {
            time += r.range(5..90_000);
            if r.chance(mistakes) {
                continue;
            }
            lines.push(if r.chance(1) {
                line(time, "odd", format!("{word} odd"))
            } else {
                line(time, word, format!("{word} step {}", five_digits(r)))
            });
        }
    }
    lines
}

/// Five to fifteen jobs, some long, so that there are only just enough groups.
fn few_jobs(r: &mut Random) -> Vec<Line> {
    let kinds = r.index(3) + 3;
    let count = r.range(3..12);
    let steps = random_steps(r, kinds, count);
    let mistakes = r.pick(&[0, 0, 20]);
    let (mut lines, mut start) = (vec![], START);
    for job in 0..r.range(5..16) {
        start += r.range(100..400_000);
        let mut time = start;
        for &step in &steps {
            if !r.chance(mistakes) {
                let word = WORDS[step];
                let text = format!("{word} task {} took {} us", 700 + job, five_digits(r));
                lines.push(line(time, word, text));
            }
            time += r.range(10..90_000);
        }
    }
    for _ in 0..r.range(0..40) {
        let time = START + r.range(1..(start - START).max(2));
        lines.push(line(time, "note", format!("note {} {}", r.pick(&WORDS), r.pick(&WORDS))));
    }
    lines
}

/// Slots with four to seven different words.
fn five(r: &mut Random) -> Vec<Line> {
    let from = &WORDS[..r.index(4) + 4];
    let to = &WORDS[2..r.index(4) + 6];
    let (mut lines, mut time) = (vec![], START);
    for _ in 0..r.range(25..90) {
        let x = if r.chance(800) { r.pick(from) } else { from[0] };
        let y = r.pick(to);
        for (kind, text) in [
            ("open", format!("open {x}")),
            ("pass", format!("pass {x} to {y}")),
            ("shut", format!("shut {y}")),
        ] {
            time += r.range(5..60_000);
            lines.push(line(time, kind, text));
            if r.chance(50) {
                lines.push(line(time + 1, "retry", format!("retry {}", five_digits(r))));
            }
        }
    }
    lines
}

/// Two beats with mistakes, and noise.
fn two_clocks(r: &mut Random) -> Vec<Line> {
    let mut lines = vec![];
    let mut end = START;
    for (kind, steps) in [("poll", [5000, 60_000]), ("flush", [30_000, 90_000])] {
        let step = r.pick(&steps);
        let mut time = START + r.range(0..5000);
        let mistakes = r.pick(&[0, 30, 70, 110]);
        for _ in 0..r.range(25..120) {
            time += step + r.range(-step / 12..step / 12);
            if r.chance(mistakes) {
                time += r.range(step / 2..4 * step);
            }
            lines.push(line(time, kind, format!("{kind} ok")));
        }
        end = end.max(time);
    }
    for _ in 0..r.range(0..80) {
        let time = r.range(START..end);
        lines.push(line(time, "said", format!("{} said {}", r.pick(&WORDS), r.pick(&WORDS))));
    }
    lines
}

/// A number on nine lines of ten or on all, in steps of 1 or 10, with some gaps.
fn counted(r: &mut Random) -> Vec<Line> {
    let mut n = r.range(100..5000);
    let step = r.pick(&[1, 1, 10]);
    let has_number = r.pick(&[1000, 970, 930, 900]);
    let mistakes = r.pick(&[0, 20, 60]);
    let (mut lines, mut time) = (vec![], START);
    for _ in 0..r.range(40..200) {
        time += r.range(1..90_000);
        let next = n + step * if r.chance(mistakes) { r.range(2..5) } else { 1 };
        let words = r.index(6) + 3;
        let (who, what) = (r.pick(&WORDS[..words]), r.pick(&["this", "that"]));
        let text = format!("{who} did {what} {}", five_digits(r));
        if r.chance(has_number) {
            n = next;
            lines.push(line(time, "did", format!("#{n} {text}")));
        } else {
            n = next - step;
            lines.push(line(time, "did", text));
        }
    }
    lines
}

/// Visits that overlap, with a number of steps that differs, and visitors that return.
fn sessions(r: &mut Random) -> Vec<Line> {
    let mistakes = r.pick(&[0, 20]);
    let (mut lines, mut start) = (vec![], START);
    for visit in 5000..5000 + r.range(15..60) {
        start += r.range(100..120_000);
        let visitors = r.pick(&[8, 30, 400]);
        let who = r.range(100..100 + visitors);
        let mut steps = vec![("hello", format!("s{visit} hello u{who}"))];
        for _ in 0..r.range(0..5) {
            let text = format!("s{visit} get /p{} {}", r.range(1..9), five_digits(r));
            steps.push(("get", text));
        }
        steps.push(("bye", format!("s{visit} bye u{who}")));
        if r.chance(500) {
            steps.insert(1, ("check", format!("s{visit} check u{who}")));
        }
        let mut time = start;
        for (kind, text) in steps {
            if !r.chance(mistakes) {
                lines.push(line(time, kind, text));
            }
            time += r.range(5..40_000);
        }
    }
    lines
}

/// Two of the others at the same time.
fn mix(r: &mut Random) -> Vec<Line> {
    let mut parts: [Shape; 5] = [runs, few_jobs, five, two_clocks, sessions];
    r.shuffle(&mut parts);
    let mut lines = parts[0](r);
    lines.extend(parts[1](r));
    lines
}

#[cfg(test)]
mod tests {
    use super::super::tests::text;
    use super::*;

    #[test]
    fn small_logs_are_small_and_differ() {
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..40 {
            for sample in small(seed) {
                let lines = text(&sample).lines().count();
                assert!((80..=500).contains(&lines), "{}: {lines} lines", sample.name);
                assert_eq!(sample.labels.as_ref().unwrap().len(), lines);
                assert!(seen.insert(sample.bytes), "{} twice", sample.name);
            }
        }
        assert_eq!(seen.len(), 520);
        assert_eq!(small(12).next().unwrap().name, "small/chain-12");
    }
}
