//! Logs of about 2,000 lines, each made to ask one question to which the answer is known.

use super::Sample;
use super::line::{Line, START, line, sample, sort};
use super::random::Random;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

/// Sessions that open, work and close, among lines of no session. Every opening has its closing
/// and the other way round. Nothing else has a habit: after each line a session goes on with the
/// same chance, whatever it did before, and all numbers are drawn anew. So with one work line
/// less, the log is as likely as before.
///
/// The log starts long before the first session and goes on long after the last. Otherwise a
/// session without its opening might have opened before the log began, and one without its closing
/// might still be running.
fn session_lines() -> Vec<Line> {
    const NAMES: [&str; 5] = ["anna", "boris", "carla", "deniz", "emil"];
    const WORK: [(&str, &str); 5] = [
        ("read", "pages"),
        ("sent", "letters"),
        ("found", "maps"),
        ("saved", "drafts"),
        ("dropped", "photos"),
    ];
    const OTHER: [&str; 4] = ["cache holds", "disk wrote", "mail waits for", "clock is off by"];

    let mut random = Random::named("sessions");
    let mut lines = vec![];
    let mut used = BTreeSet::new();
    let (mut start, mut end, mut longest) = (START, START, 0);
    for _ in 0..330 {
        start += 1 + random.wait(4000);
        // Not one after the other: a counter would be a second habit.
        let mut id = random.range(10_000..100_000);
        while !used.insert(id) {
            id = random.range(10_000..100_000);
        }
        let name = random.pick(&NAMES);
        lines.push(line(start, "opened", format!("session {id} opened for {name}")));
        let mut time = start + 1 + random.wait(3000);
        while random.chance(750) {
            let ((did, what), n) = (random.pick(&WORK), random.range(1..1000));
            lines.push(line(time, did, format!("session {id} {did} {n} {what}")));
            time += 1 + random.wait(3000);
        }
        lines.push(line(time, "closed", format!("session {id} closed for {name}")));
        longest = longest.max(time - start);
        end = end.max(time);
    }

    let mut time = START - 2 * longest;
    while time < end + 2 * longest {
        let (what, n) = (random.pick(&OTHER), random.range(1..1000));
        lines.push(line(time, what, format!("{what} {n}")));
        time += 1 + random.wait(4000);
    }
    sort(&mut lines);
    lines
}

fn opens_or_closes(line: &Line) -> bool {
    line.kind == "opened" || line.kind == "closed"
}

pub fn sessions() -> Sample {
    let lines = session_lines();
    let protectable = lines.iter().map(opens_or_closes).collect();
    sample("sessions", &lines, Some(protectable))
}

/// How the lines of `sessions` are numbered.
#[derive(Clone, Copy, PartialEq)]
pub enum Numbers {
    Running,
    /// Some neighbours have changed numbers, as when two threads write at the same moment.
    Swapped,
    /// Now and then the count starts again at 1.
    Restart,
    /// Only some kinds are counted, as when one part of a program does the counting.
    Some,
    /// At the end of the line.
    End,
}

pub fn numbered(name: &str, how: Numbers) -> Sample {
    let mut lines = session_lines();
    let mut random = Random::named(name);
    // For each line that has a number: which count it belongs to, and the number.
    let mut numbers: Vec<Option<(usize, i64)>> = vec![];
    let (mut count, mut next, mut left) = (0, 1000, random.range(200..400));
    if how == Numbers::Restart {
        next = 1;
    }
    for line in &lines {
        if how == Numbers::Some && !["opened", "read", "sent", "cache holds"].contains(&line.kind) {
            numbers.push(None);
            continue;
        }
        if how == Numbers::Restart && left == 0 {
            (count, next, left) = (count + 1, 1, random.range(200..400));
        }
        numbers.push(Some((count, next)));
        next += 1;
        left -= 1;
    }
    if how == Numbers::Swapped {
        let mut i = 0;
        while i + 1 < numbers.len() {
            if random.chance(20) {
                numbers.swap(i, i + 1);
                i += 1;
            }
            i += 1;
        }
    }

    // A lost number leaves a hole, except the last of a count and the first of the whole log.
    // A later count without its 1 stands out, because all the others begin with 1.
    let mut last = BTreeMap::new();
    for (count, n) in numbers.iter().flatten() {
        last.entry(*count)
            .and_modify(|last: &mut i64| *last = n.max(last).to_owned())
            .or_insert(*n);
    }
    let first = numbers.iter().flatten().min().copied();
    let leaves_a_hole = |own: &(usize, i64)| Some(*own) != first && own.1 < last[&own.0];
    let protectable = lines
        .iter()
        .zip(&numbers)
        .map(|(line, number)| opens_or_closes(line) || number.as_ref().is_some_and(leaves_a_hole))
        .collect();

    for (line, number) in lines.iter_mut().zip(&numbers) {
        if let Some((_, n)) = number {
            line.text = match how {
                Numbers::End => format!("{} seq={n}", line.text),
                _ => format!("#{n} {}", line.text),
            };
        }
    }
    sample(name, &lines, Some(protectable))
}

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;

/// A line on a clock among random ones.
struct Beats {
    hours: i64,
    step: i64,
    /// From when to when the whole program is down, in milliseconds from the start.
    down: Vec<(i64, i64)>,
    /// Which beats are taken out, counted from 0. The other lines stay.
    lost: Range<usize>,
}

/// A day with a beat every minute.
const DAY: Beats = Beats { hours: 24, step: MINUTE, down: vec![], lost: 0..0 };

fn beats(name: &str, beats: Beats) -> Sample {
    const DID: [&str; 8] = ["opened", "closed", "read", "wrote", "sent", "found", "moved", "kept"];
    let Beats { hours, step, down, lost } = beats;
    let within = |stop: &(i64, i64), time| stop.0 <= time && time < stop.1;
    let mut random = Random::named(name);
    let mut lines = vec![];
    let mut time = random.range(0..step);
    let mut count = 0;
    while time < hours * HOUR {
        if let Some(stop) = down.iter().find(|stop| within(stop, time)) {
            // The program starts again half a step off its old rhythm: nobody can then take the
            // silence for a row of lost beats.
            let steps = (stop.1 - time + step - 1) / step;
            time += steps * step + step / 2;
        }
        if !lost.contains(&count) {
            lines.push(line(START + time, "beat", "heartbeat ok".to_string()));
        }
        count += 1;
        time += step + random.range(-200..201);
    }
    let mut time = random.wait(step * 3 / 2);
    while time < hours * HOUR {
        if !down.iter().any(|stop| within(stop, time)) {
            let (did, n) = (random.pick(&DID), random.range(0..1_000_000));
            lines.push(line(START + time, did, format!("job {did} item {n}")));
        }
        time += 1 + random.wait(step * 3 / 2);
    }
    sort(&mut lines);
    sample(name, &lines, None)
}

pub fn heartbeat_steady() -> Sample {
    beats("heartbeat-steady", DAY)
}

pub fn heartbeat_lost_30min() -> Sample {
    beats("heartbeat-lost-30min", Beats { lost: 600..630, ..DAY })
}

pub fn heartbeat_lost_3h() -> Sample {
    beats("heartbeat-lost-3h", Beats { lost: 600..780, ..DAY })
}

/// The beats end after 15 hours, and the program goes on.
pub fn heartbeat_ends() -> Sample {
    beats("heartbeat-ends", Beats { lost: 900..usize::MAX, ..DAY })
}

pub fn heartbeat_stops_once() -> Sample {
    beats("heartbeat-stops-once", Beats { down: vec![(10 * HOUR, 13 * HOUR)], ..DAY })
}

pub fn heartbeat_stops_twice() -> Sample {
    let down = vec![(5 * HOUR, 13 * HOUR / 2), (15 * HOUR, 18 * HOUR)];
    beats("heartbeat-stops-twice", Beats { down, ..DAY })
}

pub fn heartbeat_short_stop() -> Sample {
    let down = vec![(10 * HOUR, 10 * HOUR + 10 * MINUTE)];
    beats("heartbeat-short-stop", Beats { down, ..DAY })
}

/// Eight days, switched off from 20:00 to 06:00. A beat every five minutes, because one every
/// minute would make 12,000 lines and test nothing more.
pub fn heartbeat_nights() -> Sample {
    let down = (0..8).map(|day| ((24 * day + 6) * HOUR, (24 * day + 16) * HOUR)).collect();
    beats("heartbeat-nights", Beats { hours: 8 * 24, step: 5 * MINUTE, down, lost: 0..0 })
}

pub fn noise() -> Sample {
    const DID: [&str; 8] =
        ["read", "wrote", "sent", "queued", "loaded", "checked", "opened", "scanned"];
    const THING: [&str; 8] =
        ["page", "block", "mail", "frame", "ticket", "index", "parcel", "table"];
    let mut random = Random::named("noise");
    let (mut lines, mut time) = (vec![], START);
    for _ in 0..2000 {
        time += random.wait(900);
        let (did, thing) = (random.pick(&DID), random.pick(&THING));
        let (n, took) = (random.range(0..1_000_000), random.range(1..900));
        lines.push(line(time, did, format!("{did} {thing} {n} in {took} ms")));
    }
    let nothing = vec![false; lines.len()];
    sample("noise", &lines, Some(nothing))
}

/// Six hundred orders among random lines. The first three hundred are taken, packed and sent.
/// Then the program changes, and the rest are only taken and sent.
pub fn drift() -> Sample {
    const OTHER: [&str; 4] = ["cache holds", "disk wrote", "mail waits for", "clock is off by"];
    let mut random = Random::named("drift");
    let (mut lines, mut start, mut end) = (vec![], START, START);
    let mut used = BTreeSet::new();
    for order in 0..600 {
        start += 1 + random.wait(5000);
        let mut id = random.range(10_000..100_000);
        while !used.insert(id) {
            id = random.range(10_000..100_000);
        }
        let mut time = start;
        for step in ["taken", "packed", "sent"] {
            if step != "packed" || order < 300 {
                lines.push(line(time, step, format!("order {id} {step}")));
                time += 1 + random.wait(2000);
            }
        }
        end = end.max(time);
    }
    let mut time = START + random.wait(6000);
    while time < end {
        let (what, n) = (random.pick(&OTHER), random.range(1..1000));
        lines.push(line(time, what, format!("{what} {n}")));
        time += 1 + random.wait(6000);
    }
    sort(&mut lines);
    sample("drift", &lines, None)
}

#[cfg(test)]
mod tests {
    use super::super::tests::text;
    use super::*;

    fn count(sample: &Sample, kind: &str) -> usize {
        sample.labels.iter().flatten().filter(|label| *label == kind).count()
    }

    #[test]
    fn every_session_opens_works_and_closes() {
        let lines = session_lines();
        assert!((1900..2200).contains(&lines.len()), "{}", lines.len());
        let mut open = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let (mut first, mut last, mut longest) = (None, 0, 0);
        for line in &lines {
            let Some(rest) = line.text.strip_prefix("session ") else {
                continue;
            };
            let id = &rest[..5];
            if line.kind == "opened" {
                assert!(seen.insert(id), "{id} opens twice");
                open.insert(id, (line.time, rest.rsplit(' ').next()));
                first.get_or_insert(line.time);
            } else if line.kind == "closed" {
                let (time, name) = open.remove(id).expect("it was open");
                assert_eq!(name, rest.rsplit(' ').next());
                longest = longest.max(line.time - time);
                last = line.time;
            } else {
                assert!(open.contains_key(id), "work outside a session");
            }
        }
        assert!(open.is_empty());
        assert_eq!(seen.len(), 330);
        // The log runs for longer than any session, before the first and after the last.
        assert!(first.unwrap() - lines[0].time > longest);
        assert!(lines.last().unwrap().time - last > longest);
    }

    #[test]
    fn only_the_right_lines_can_be_protected() {
        let marks = |sample: &Sample| sample.protectable.clone().unwrap();
        let plain = sessions();
        assert_eq!(marks(&plain).iter().filter(|mark| **mark).count(), 660);

        for how in [Numbers::Running, Numbers::End] {
            let marks = marks(&numbered("numbered", how));
            assert!(!marks[0] && !marks[marks.len() - 1]);
            assert!(marks[1..marks.len() - 1].iter().all(|mark| *mark));
        }
        // One for each count, and the first line of the log.
        let restart = numbered("numbered-restart", Numbers::Restart);
        let starts = text(&restart).lines().filter(|line| line[24..].starts_with("#1 ")).count();
        let ends = marks(&restart).iter().filter(|mark| !**mark).count();
        assert!(starts >= 5 && ends <= starts + 1, "{starts} {ends}");
    }

    #[test]
    fn numbered_logs_are_the_same_log() {
        let plain = sessions();
        let bare = |sample: &Sample| -> Vec<String> {
            let strip = |line: &str| match line[24..].split_once(' ') {
                Some((n, rest)) if n.starts_with('#') => format!("{} {rest}", &line[..23]),
                _ => line.split(" seq=").next().unwrap().to_string(),
            };
            text(sample).lines().map(strip).collect()
        };
        for how in
            [Numbers::Running, Numbers::Swapped, Numbers::Restart, Numbers::Some, Numbers::End]
        {
            let copy = numbered("numbered", how);
            assert_eq!(bare(&plain), bare(&copy));
            assert_eq!(plain.labels, copy.labels);
        }
        let swapped = numbered("numbered-swapped", Numbers::Swapped);
        let running = numbered("numbered", Numbers::Running);
        let moved = text(&swapped).lines().zip(text(&running).lines()).filter(|(a, b)| a != b);
        assert!((40..160).contains(&moved.count()));
    }

    #[test]
    fn beats_are_lost_as_promised() {
        let beat = |sample: &Sample| -> Vec<i64> {
            let line = |line: &str| {
                let field = |at: Range<usize>| line[at].parse::<i64>().unwrap();
                let day = field(8..10) * 24 * HOUR + field(11..13) * HOUR;
                let time = day + field(14..16) * MINUTE + field(17..19) * 1000 + field(20..23);
                line.ends_with("heartbeat ok").then_some(time)
            };
            text(sample).lines().filter_map(line).collect()
        };
        let gaps = |sample: &Sample, step: i64| -> Vec<i64> {
            let beats = beat(sample);
            let steps = beats.windows(2).map(|two| two[1] - two[0]);
            steps.filter(|gap| (gap - step).abs() > 200).collect()
        };
        assert!(gaps(&heartbeat_steady(), MINUTE).is_empty());
        assert_eq!(count(&heartbeat_steady(), "beat"), 1440);

        let half_hour = gaps(&heartbeat_lost_30min(), MINUTE);
        assert_eq!(half_hour.len(), 1);
        assert!((half_hour[0] - 31 * MINUTE).abs() < 6000, "30 beats lost: {half_hour:?}");
        let three_hours = gaps(&heartbeat_lost_3h(), MINUTE);
        assert_eq!(three_hours.len(), 1);
        assert!((three_hours[0] - 181 * MINUTE).abs() < 6000);

        assert!(gaps(&heartbeat_ends(), MINUTE).is_empty());
        assert_eq!(count(&heartbeat_ends(), "beat"), 900);
        assert!(text(&heartbeat_ends()).lines().rev().take(300).all(|line| line.contains("job")));

        assert_eq!(gaps(&heartbeat_stops_once(), MINUTE).len(), 1);
        assert_eq!(gaps(&heartbeat_stops_twice(), MINUTE).len(), 2);
        assert_eq!(gaps(&heartbeat_nights(), 5 * MINUTE).len(), 8);
        let short = gaps(&heartbeat_short_stop(), MINUTE);
        assert_eq!(short.len(), 1);
        assert!(short[0] > 10 * MINUTE && short[0] < 13 * MINUTE);
        assert!((25_000..35_000).contains(&(short[0] % MINUTE)), "out of step: {short:?}");
    }

    #[test]
    fn the_habit_of_drift_stops_halfway() {
        let drift = drift();
        let labels = drift.labels.as_ref().unwrap();
        let last = labels.iter().rposition(|label| label == "packed").unwrap();
        assert!((labels.len() * 2 / 5..labels.len() * 3 / 5).contains(&last));
        assert_eq!((count(&drift, "packed"), count(&drift, "sent")), (300, 600));
    }
}
