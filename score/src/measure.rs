//! Runs an engine on one row of files and counts what happens.

use crate::corpus::{Random, Row, Sample};
use crate::engine::Engine;
use crate::fakes::oracle;
use crate::trial::{Intact, PLACEBOS, Rules};
use std::sync::atomic::{AtomicUsize, Ordering};

macro_rules! counts {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => {
        /// All that is kept of a row. Every figure on the scoreboard is worked out from these.
        #[derive(Clone, Default, PartialEq, Eq, Debug)]
        pub struct Counts { $($(#[$doc])* pub $name: u64),* }

        impl Counts {
            pub const NAMES: &'static [&'static str] = &[$(stringify!($name)),*];

            pub fn values(&self) -> Vec<u64> {
                vec![$(self.$name),*]
            }

            pub fn from_values(values: &[u64]) -> Option<Counts> {
                let mut next = values.iter().copied();
                let counts = Counts { $($name: next.next()?),* };
                next.next().is_none().then_some(counts)
            }

            fn add(&mut self, other: &Counts) {
                $(self.$name += other.$name;)*
            }
        }
    };
}

counts! {
    lines,
    /// On the untouched file: lines called missing, and reports called unusual.
    missing, unusual,
    /// Lines called missing in a file known to be complete.
    false_reports,
    /// Lines of which the generator knows whether a habit protects them, and those it does.
    known, protectable,
    /// One line deleted at a time. What each word means is in docs/scoreboard.md section 1.
    deleted, noticed, close, mentioned, rebuilt, wrong, first,
    /// Noticed, and nothing else was reported.
    alone,
    extra, only_wrong,
    placebo, placebo_tried,
    promised, broken,
    /// Lines marked rebuild, and how many of them were rebuilt.
    claimed, claimed_right,
    /// How many the Oracle notices. All, unless the scorer is at fault.
    cheat,
    /// Neighbours deleted together: gaps tried, gaps in which a line is named, lines named.
    three, three_gaps, three_named,
    ten, ten_gaps, ten_named,
    hundred, hundred_gaps,
    three_hundred, three_hundred_gaps,
    /// Pieces of 10 to 300 lines, on numbered logs only.
    pieces, pieces_gaps,
    groups, groups_noticed, groups_promised, groups_broken,
    /// A tenth of the lines of one kind deleted together.
    accidents, accidents_missing, accidents_mentioned,
    /// Times that several lines went at once, and how often the Oracle notices.
    together, together_cheat,
}

/// Deletions per row in the quick mode, and tries with neighbours in the full one.
const TRIES: usize = 200;
/// Tries with pieces of 100 and of 300 lines.
const PIECES: usize = 40;
/// A kind needs this many lines before a tenth of it is worth losing.
const COMMON: usize = 50;

enum Task {
    One(usize),
    Three(Vec<usize>),
    Ten(Vec<usize>),
    Hundred(Vec<usize>),
    ThreeHundred(Vec<usize>),
    Piece(Vec<usize>),
    Group { lines: Vec<usize>, promised: bool },
    Accident(Vec<usize>),
}

impl Task {
    /// The lines, if several go at once.
    fn together(&self) -> Option<&[usize]> {
        match self {
            Task::One(_) => None,
            Task::Three(lines)
            | Task::Ten(lines)
            | Task::Hundred(lines)
            | Task::ThreeHundred(lines)
            | Task::Piece(lines)
            | Task::Group { lines, .. }
            | Task::Accident(lines) => Some(lines),
        }
    }
}

/// Measures one row. With `every`, each line is deleted in turn, and then several at once.
pub fn measure(engine: &dyn Engine, row: &Row, every: bool) -> Result<Counts, String> {
    let samples = (row.samples)()?;
    let open = |engine, s: usize| Intact::open(engine, &samples[s], Rules::default());
    let reals = in_parallel(samples.len(), |s| open(engine, s));
    let reals = reals.into_iter().collect::<Result<Vec<_>, _>>()?;
    // The cheat takes the file for a table only if the engine does, so both are judged alike.
    let oracles = samples.iter().zip(&reals).map(|(sample, real)| oracle(sample, real.table()));
    let oracles: Vec<Box<dyn Engine>> = oracles.collect();
    let cheats = in_parallel(samples.len(), |s| open(&*oracles[s], s));
    let cheats = cheats.into_iter().collect::<Result<Vec<_>, _>>()?;
    let opened: Vec<(Intact, Intact)> = reals.into_iter().zip(cheats).collect();

    let mut total = Counts::default();
    let mut tasks = vec![];
    for (s, (real, _)) in opened.iter().enumerate() {
        total.lines += real.len() as u64;
        total.missing += real.missing();
        total.false_reports += if row.complete { real.missing() } else { 0 };
        total.unusual += real.unusual();
        let known = samples[s].protectable.as_deref().unwrap_or_default();
        total.known += known.len() as u64;
        total.protectable += known.iter().filter(|&&is| is).count() as u64;
        let judged = (0..real.len()).filter(|&i| real.is_judged(i));
        tasks.extend(judged.map(|i| (s, Task::One(i))));
    }
    // A renamed file loses the same lines as the original, so that the two can be compared.
    let original = row.name.strip_prefix("renamed-").unwrap_or(&row.name);
    let mut chance = Random::named(&format!("what is deleted from {original}"));
    if every {
        for (s, sample) in samples.iter().enumerate() {
            let (real, _) = &opened[s];
            let share = |tries: usize| tries.div_ceil(samples.len());
            let numbered = row.name.starts_with("numbered");
            tasks.extend(together(sample, real, &share, numbered, &mut chance).map(|t| (s, t)));
        }
    } else {
        chance.shuffle(&mut tasks);
        tasks.truncate(TRIES);
    }

    let done = in_parallel(tasks.len(), |t| {
        let (s, task) = &tasks[t];
        run(&opened[*s], task).map_err(|error| format!("{}: {error}", samples[*s].name))
    });
    for counts in done {
        total.add(&counts?);
    }
    Ok(total)
}

/// Everything that takes several lines of one file at once.
fn together(
    sample: &Sample,
    real: &Intact,
    share: &dyn Fn(usize) -> usize,
    numbered: bool,
    chance: &mut Random,
) -> impl Iterator<Item = Task> {
    let n = real.len();
    let mut tasks = vec![];
    let mut cut = |tries: usize, shortest: usize, longest: usize, task: fn(Vec<usize>) -> Task| {
        // A piece that is a large part of the file says little about nor.
        if n < 4 * longest {
            return;
        }
        for _ in 0..share(tries) {
            let length = shortest + chance.index(longest - shortest + 1);
            // The first and the last line stay, so that there is a gap to find.
            let start = 1 + chance.index(n - length - 1);
            tasks.push(task((start..start + length).collect()));
        }
    };
    cut(TRIES, 3, 3, Task::Three);
    cut(TRIES, 10, 10, Task::Ten);
    cut(PIECES, 100, 100, Task::Hundred);
    cut(PIECES, 300, 300, Task::ThreeHundred);
    if numbered {
        cut(TRIES, 10, 300, Task::Piece);
    }
    let groups = real.groups().into_iter();
    tasks.extend(groups.map(|group| Task::Group { lines: group.lines, promised: group.noticed }));
    if let Some(labels) = &sample.labels {
        let mut kinds = std::collections::BTreeMap::<&str, Vec<usize>>::new();
        for (i, label) in labels.iter().enumerate() {
            kinds.entry(label).or_default().push(i);
        }
        for mut lines in kinds.into_values().filter(|lines| lines.len() >= COMMON) {
            chance.shuffle(&mut lines);
            lines.truncate(lines.len() / 10);
            lines.sort_unstable();
            tasks.push(Task::Accident(lines));
        }
    }
    tasks.into_iter()
}

fn run((real, cheat): &(Intact<'_>, Intact<'_>), task: &Task) -> Result<Counts, String> {
    let mut zero = Counts::default();
    if let Some(lines) = task.together() {
        zero.together = 1;
        zero.together_cheat = cheat.delete_many(lines)?.any as u64;
    }
    Ok(match task {
        Task::One(i) => {
            let one = real.delete_one(*i)?;
            let count = |is: bool| is as u64;
            let promised = one.mark != b'v';
            let claimed = one.mark == b'r';
            Counts {
                deleted: 1,
                noticed: count(one.noticed),
                close: count(one.close),
                mentioned: count(one.mentioned),
                rebuilt: count(one.rebuilt),
                wrong: count(one.wrong),
                first: count(one.first),
                alone: count(one.noticed && one.extra == 0),
                extra: one.extra as u64,
                only_wrong: count(one.only_wrong),
                placebo: one.placebo as u64,
                placebo_tried: PLACEBOS as u64,
                promised: count(promised),
                broken: count(one.broken),
                claimed: count(claimed),
                claimed_right: count(claimed && one.rebuilt),
                cheat: count(cheat.delete_one(*i)?.noticed),
                ..zero
            }
        }
        Task::Three(lines) => {
            let (gaps, named, _) = many(real, lines)?;
            Counts { three: 1, three_gaps: gaps, three_named: named, ..zero }
        }
        Task::Ten(lines) => {
            let (gaps, named, _) = many(real, lines)?;
            Counts { ten: 1, ten_gaps: gaps, ten_named: named, ..zero }
        }
        Task::Hundred(lines) => Counts { hundred: 1, hundred_gaps: many(real, lines)?.0, ..zero },
        Task::ThreeHundred(lines) => {
            Counts { three_hundred: 1, three_hundred_gaps: many(real, lines)?.0, ..zero }
        }
        Task::Piece(lines) => Counts { pieces: 1, pieces_gaps: many(real, lines)?.0, ..zero },
        Task::Group { lines, promised } => {
            let noticed = many(real, lines)?.0;
            let promised = *promised as u64;
            Counts {
                groups: 1,
                groups_noticed: noticed,
                groups_promised: promised,
                groups_broken: promised.saturating_sub(noticed),
                ..zero
            }
        }
        Task::Accident(lines) => {
            let (missing, _, mentioned) = many(real, lines)?;
            Counts {
                accidents: 1,
                accidents_missing: missing,
                accidents_mentioned: mentioned,
                ..zero
            }
        }
    })
}

/// Was any line named as missing, how many were, and was any at least mentioned?
fn many(real: &Intact, lines: &[usize]) -> Result<(u64, u64, u64), String> {
    let result = real.delete_many(lines)?;
    Ok((result.any as u64, result.named as u64, result.any_mentioned as u64))
}

/// Runs `work` for every number below `n` on all cores. The results keep their order, so nothing
/// that is printed depends on which thread was faster.
pub fn in_parallel<T: Send>(n: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let mut done: Vec<(usize, T)> = std::thread::scope(|scope| {
        let worker = || {
            let mut mine = vec![];
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n {
                    return mine;
                }
                mine.push((i, work(i)));
            }
        };
        let workers: Vec<_> = (0..cores.min(n)).map(|_| scope.spawn(worker)).collect();
        workers.into_iter().flat_map(|w| w.join().expect("a worker panicked")).collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, result)| result).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::corpus;
    use crate::fakes::table_answer;
    use crate::rows::Rows;

    /// Takes every file for a table, and says nothing about it.
    struct Quiet;

    impl Engine for Quiet {
        fn json(&self, file: &[u8], marks: bool) -> Result<String, String> {
            let lines = crate::trial::split(file);
            let heading = lines.iter().find(|line| !line.is_empty() && line[0] != b'#');
            let heading = heading.ok_or("no heading")?;
            let has = |separator: &u8| heading.contains(separator);
            let separator = b",;\t".iter().copied().find(has).ok_or("one column")?;
            let rows = Rows::read(file, separator, true);
            let marked = vec![b'v'; rows.count_lines()];
            Ok(table_answer(&rows.header, separator, &rows, &[], marks.then_some(&marked[..])))
        }
    }

    /// The Oracle must be believed about every row, also about one that stands there twice. The
    /// heading, a remark and a blank line are not deleted.
    #[test]
    fn the_cheat_is_believed_about_every_row_of_a_table() {
        let row = corpus::find("small-tables").unwrap();
        let counts = measure(&Quiet, &row, true).unwrap();
        assert!(counts.deleted > 8000 && counts.lines > counts.deleted + 120, "{counts:?}");
        assert_eq!((counts.cheat, counts.noticed, counts.promised), (counts.deleted, 0, 0));
        assert_eq!((counts.together_cheat, counts.groups), (counts.together, 0));
        for name in ["sales", "shops", "shop-totals"] {
            let counts = measure(&Quiet, &corpus::find(name).unwrap(), false).unwrap();
            assert_eq!((counts.deleted, counts.cheat), (TRIES as u64, TRIES as u64), "{name}");
        }
    }
}
