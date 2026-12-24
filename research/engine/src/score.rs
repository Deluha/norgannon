//! The strict scorer. It really deletes lines, learns the damaged file from nothing, and compares
//! what is then reported with what was promised for the intact file.

use crate::model::{Model, ANY, NONE, WHOLE};
use crate::price::{merge, Account, Opened};
use crate::rebuild::rebuild;
use crate::record::Record;
use crate::rules::{Family, Ghost, Rule};
use crate::settings::*;
use std::collections::BTreeSet;

/// A ghost in terms that survive relearning: texts and the line numbers of the intact file.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Sighting {
    /// The kind of line named, or all it may be where one word is not known.
    pub kinds: Vec<String>,
    /// Where the kind is not known: the running number of the line, and its position.
    pub number: Option<(usize, i64)>,
    /// For a long gap in the numbers: the last of them.
    pub last: Option<i64>,
    pub key: String,
    pub lo: usize,
    pub hi: usize,
}

impl Sighting {
    /// Do both name the same kind of line, or the same number?
    pub fn same_as(&self, other: &Sighting) -> bool {
        (&self.kinds, self.number, self.last) == (&other.kinds, other.number, other.last)
    }

    /// Could this be line `i`?
    pub fn covers(&self, i: usize) -> bool {
        (self.lo < i || self.lo == 0) && i < self.hi
    }
}

/// The record opened again with some lines gone.
pub struct Reopened {
    pub opened: Opened,
    pub was: Vec<usize>,
    pub before: usize,
}

impl Reopened {
    pub fn without(record: &Record, gone: &BTreeSet<usize>) -> Reopened {
        let (damaged, was) = record.without(gone);
        let opened = Opened::new(Model::learn(&damaged));
        Reopened { opened, was, before: record.lines.len() }
    }

    pub fn sighting(&self, ghost: &Ghost) -> Sighting {
        let model = &self.opened.model;
        let mut kinds = match ghost.kind() {
            ANY => vec![],
            kind => vec![model.kinds[kind as usize].clone()],
        };
        if ghost.kind() < NONE && !ghost.clear() {
            let sisters = model.sisters[ghost.kind() as usize].iter();
            kinds.extend(sisters.map(|&s| model.kinds[s as usize].clone()));
        }
        kinds.extend(ghost.others.iter().map(|&k| model.kinds[k as usize].clone()));
        kinds.sort();
        let key = match ghost.key {
            WHOLE => "-".to_string(),
            key => format!("{}:{}", ghost.rule.grouping, model.values[key as usize]),
        };
        let lo = self.was[ghost.lo.min(self.was.len() - 1)];
        let hi = self.was.get(ghost.hi).copied().unwrap_or(self.before);
        let number = ghost.number.filter(|_| ghost.kind() == ANY);
        let last = ghost.last.filter(|_| number.is_some());
        Sighting { kinds, number, last, key, lo, hi }
    }
}

/// The ghost to rebuild a line from: one raised by the neighbours in a keyed group if there is
/// one, else the best scored.
pub fn best_witness<'a>(ghosts: &[&'a Ghost]) -> Option<&'a Ghost> {
    let in_group =
        |g: &Ghost| g.rule.grouping > 0 && !matches!(g.rule.family, Family::Clock | Family::Number);
    let known = |g: &Ghost| (g.single() && g.kind() != ANY, in_group(g));
    let order = |x: &&Ghost, y: &&Ghost| known(x).cmp(&known(y)).then(x.score.total_cmp(&y.score));
    ghosts.iter().copied().max_by(order)
}

/// Rebuilds a line from the ghosts that name it within CLOSE lines. `None` when there are none or
/// when some value is not known with confidence; else whether every value is right.
fn claim(
    model: &Model,
    (kind, truth): (&str, &[&str]),
    ghosts: &[&Ghost],
    leave_out: Option<usize>,
) -> Option<bool> {
    let ghosts: Vec<&Ghost> = ghosts.iter().copied().filter(|g| is_close(g)).collect();
    let witness = best_witness(&ghosts).filter(|g| g.single() && g.kind() < NONE)?;
    let guesses = rebuild(model, witness, leave_out);
    let sure = guesses.iter().all(|g| g.confidence >= SURE);
    let right = || guesses.iter().map(|g| g.value.as_str()).eq(truth.iter().copied());
    sure.then(|| model.kinds[witness.kind() as usize] == kind && right())
}

/// Is some word wrong that the report on the screen claims to know?
fn is_wrong(model: &Model, (kind, truth): (&str, &[&str]), ghosts: &[&Ghost]) -> bool {
    let Some(witness) = best_witness(ghosts).filter(|g| g.single() && g.kind() < NONE) else {
        return false;
    };
    let guesses = rebuild(model, witness, None);
    let mut words = guesses.iter().zip(truth);
    model.kinds[witness.kind() as usize] != kind
        || words.any(|(g, &word)| g.confidence >= SURE && g.value != word)
}

fn is_close(ghost: &Ghost) -> bool {
    ghost.hi.saturating_sub(ghost.lo + 1) <= CLOSE
}

/// The intact file: what it showed, and what it promised.
pub struct Intact {
    pub record: Record,
    pub opened: Opened,
    /// What the untouched file shows already.
    pub known: BTreeSet<Sighting>,
}

/// What happened when one line was deleted.
pub struct Trial {
    pub noticed: bool,
    close: bool,
    /// As `claim`.
    pub rebuilt: Option<bool>,
    /// As `is_wrong`.
    wrong: bool,
    /// Of PLACEBOS lines that are still there, how many the new reports would fit as well.
    placebo: usize,
}

/// Lines that were not deleted and are held against each new report.
const PLACEBOS: usize = 20;

/// What a run of missing lines left to see.
struct RunTrial {
    /// Lines whose kind is named at the gap.
    named: usize,
    /// The same, letting each reported ghost stand for one line only.
    matched: usize,
}

impl Intact {
    pub fn open(path: &str) -> Intact {
        Intact::open_with(path, &|_| true)
    }

    pub fn open_with(path: &str, wanted: &dyn Fn(&Rule) -> bool) -> Intact {
        let record = Record::read(path);
        let opened = Opened::with(Model::learn(&record), wanted);
        let whole =
            Reopened { opened, was: (0..record.lines.len()).collect(), before: record.lines.len() };
        let known = whole.opened.ghosts.iter().map(|g| whole.sighting(g)).collect();
        Intact { record, opened: whole.opened, known }
    }

    pub fn kind(&self, i: usize) -> &str {
        &self.opened.model.kinds[self.opened.model.kind(i) as usize]
    }

    /// Does this name line `i`, in its place? By its kind, or by its own running number.
    pub fn names(&self, s: &Sighting, i: usize) -> bool {
        let numbered = |(slot, first): (usize, i64)| {
            let last = s.last.unwrap_or(first);
            let all = first.min(last)..=first.max(last);
            self.opened.model.number(i, slot).is_some_and(|n| all.contains(&n))
        };
        s.covers(i) && (s.kinds.iter().any(|k| k == self.kind(i)) || s.number.is_some_and(numbered))
    }

    fn values(&self, i: usize) -> Vec<&str> {
        let model = &self.opened.model;
        model.lines[i].values.iter().map(|&v| model.values[v as usize].as_str()).collect()
    }

    fn truth<'a>(&'a self, i: usize, values: &'a [&'a str]) -> (&'a str, &'a [&'a str]) {
        (self.kind(i), values)
    }

    /// Deletes some lines and returns the ghosts that name one of them in its place and that the
    /// untouched file did not show.
    fn delete(&self, gone: &BTreeSet<usize>) -> (Reopened, Vec<(Ghost, Sighting)>) {
        let after = Reopened::without(&self.record, gone);
        let ghosts = after.opened.ghosts.iter().map(|g| (g.clone(), after.sighting(g)));
        let is_news =
            |s: &Sighting| !self.known.contains(s) && gone.iter().any(|&i| self.names(s, i));
        let news = ghosts.filter(|x| is_news(&x.1)).collect();
        (after, news)
    }

    pub fn delete_one(&self, i: usize) -> Trial {
        let (after, news) = self.delete(&BTreeSet::from([i]));
        let ghosts: Vec<&Ghost> = news.iter().map(|x| &x.0).collect();
        let n = self.record.lines.len();
        let others = (1..=PLACEBOS).map(|k| (i + k * n / (PLACEBOS + 1)) % n);
        let fits = |j: &usize| news.iter().any(|x| self.names(&x.1, *j));
        Trial {
            wrong: is_wrong(&after.opened.model, self.truth(i, &self.values(i)), &ghosts),
            placebo: others.filter(fits).count(),
            noticed: !ghosts.is_empty(),
            close: ghosts.iter().any(|g| is_close(g)),
            rebuilt: claim(&after.opened.model, self.truth(i, &self.values(i)), &ghosts, None),
        }
    }

    fn delete_run(&self, start: usize, length: usize) -> RunTrial {
        let run = start..start + length;
        let (after, news) = self.delete(&run.clone().collect());
        let named = run.clone().filter(|&i| news.iter().any(|x| self.names(&x.1, i))).count();
        let mut free: Vec<usize> = run.collect();
        for ghost in merge(news.into_iter().map(|x| x.0).collect()) {
            let sighting = after.sighting(&ghost);
            if let Some(at) = free.iter().position(|&i| self.names(&sighting, i)) {
                free.remove(at);
            }
        }
        RunTrial { named, matched: length - free.len() }
    }

    /// What the audit of the untouched file says about rebuilding line `i`.
    pub fn says_rebuild(&self, i: usize) -> Option<bool> {
        let ghosts: Vec<&Ghost> = self.opened.promises[i].iter().collect();
        claim(&self.opened.model, self.truth(i, &self.values(i)), &ghosts, Some(i))
    }
}

/// Runs `work` for every item on WORKERS threads and returns the results in order.
pub fn in_parallel<T: Send>(items: &[usize], work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let mut out: Vec<(usize, T)> = std::thread::scope(|scope| {
        let start = |w: usize| {
            let work = &work;
            let share = items.iter().enumerate().skip(w).step_by(WORKERS);
            scope.spawn(move || share.map(|(at, &item)| (at, work(item))).collect::<Vec<_>>())
        };
        let workers: Vec<_> = (0..WORKERS).map(start).collect();
        workers.into_iter().flat_map(|w| w.join().expect("a worker failed")).collect()
    });
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| x.1).collect()
}

pub fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path).trim_end_matches(".tsv")
}

/// One row for each file. Percentages of lines, but for: ghosts and broken promises (counts), wrong
/// (of the lines noticed, how many come with a wrong word), placebo (how often a report also fits a
/// line that is still there),
/// right (of the lines rebuilt with every value claimed, how many are exact), kept (of the lines
/// the audit says it can rebuild, how many are), and gaps (runs with at least one line named).
pub fn score(paths: &[String]) {
    println!(
        "{:15} ghosts promised noticed close rebuilt broken | wrong placebo | claimed right% | said kept% | \
         run3 named matched gaps | run10 named matched gaps",
        "file"
    );
    for path in paths {
        let intact = Intact::open(path);
        let n = intact.record.lines.len();
        // The first and the last line have nothing on one side and are not scored.
        let lines: Vec<usize> = (1..n - 1).collect();
        let trials = in_parallel(&lines, |i| intact.delete_one(i));
        let said = in_parallel(&lines, |i| intact.says_rebuild(i));
        let promised = |k: usize| !intact.opened.promises[lines[k]].is_empty();
        let count = |f: &dyn Fn(usize) -> bool| (0..lines.len()).filter(|&k| f(k)).count();
        let share = |k: usize, of: usize| 100.0 * k as f64 / of.max(1) as f64;
        let percent = |f: &dyn Fn(usize) -> bool| share(count(f), lines.len());
        let rebuilt = |k: usize| trials[k].rebuilt == Some(true);
        let claimed = count(&|k| trials[k].rebuilt.is_some());
        let says = count(&|k| said[k].is_some());
        print!(
            "{:15} {:6} {:8.1} {:7.1} {:5.1} {:7.1} {:6} | {:5.1} {:7.2} | {claimed:7} {:6.1} | {says:4} {:5.1}",
            name_of(path),
            merge(intact.opened.ghosts.clone()).len(),
            percent(&promised),
            percent(&|k| trials[k].noticed),
            percent(&|k| trials[k].close),
            percent(&rebuilt),
            count(&|k| promised(k) && !trials[k].noticed),
            share(count(&|k| trials[k].wrong), count(&|k| trials[k].noticed)),
            share(trials.iter().map(|t| t.placebo).sum(), lines.len() * PLACEBOS),
            share(count(&rebuilt), claimed),
            share(count(&|k| said[k].is_some() && rebuilt(k)), says),
        );
        for length in [3, 10] {
            let start = |k| 1 + k * (n - length - 2) / RUN_TRIALS;
            let starts: Vec<usize> = (0..RUN_TRIALS).map(start).collect();
            let runs = in_parallel(&starts, |s| intact.delete_run(s, length));
            let lines = RUN_TRIALS * length;
            let named = share(runs.iter().map(|r| r.named).sum(), lines);
            let matched = share(runs.iter().map(|r| r.matched).sum(), lines);
            let gaps = share(runs.iter().filter(|r| r.named > 0).count(), RUN_TRIALS);
            print!(" | {named:5.1} {matched:5.1} {gaps:5.1}");
        }
        println!();
    }
}

/// Lists the ghosts of the untouched file and every broken promise.
pub fn broken(paths: &[String]) {
    for path in paths {
        let intact = Intact::open(path);
        let opened = &intact.opened;
        let show = |ghost: &Ghost| {
            let Account { guards, ghosts, .. } = opened.accounts[&ghost.rule];
            let kind = opened.model.kinds.get(ghost.kind() as usize).map_or("?", |k| k.as_str());
            let (lo, hi) = (ghost.lo + 1, ghost.hi + 1);
            let family = ghost.rule.family;
            println!("  {lo}..{hi} {family:?} guards {guards} ghosts {ghosts}: {kind}");
        };
        println!("{}: ghosts of the untouched file", name_of(path));
        merge(opened.ghosts.clone()).iter().for_each(show);
        let lines: Vec<usize> = (1..intact.record.lines.len() - 1)
            .filter(|&i| !opened.promises[i].is_empty())
            .collect();
        let trials = in_parallel(&lines, |i| intact.delete_one(i));
        for (&i, _) in lines.iter().zip(&trials).filter(|x| !x.1.noticed) {
            println!("{}: broken promise at line {}, made by", name_of(path), i + 1);
            opened.promises[i].iter().for_each(show);
        }
    }
}

/// For a record of visits: removes each whole visit, from the line labelled `open` to the line
/// labelled `close` but for the lines labelled `bell`, and asks whether anything is noticed.
pub fn visits(paths: &[String]) {
    for path in paths {
        let intact = Intact::open(path);
        let label = |i: usize| intact.record.labels[i].as_str();
        let n = intact.record.lines.len();
        let (mut visits, mut noticed) = (0, 0);
        for start in (1..n).filter(|&i| label(i) == "open") {
            let end = (start..n).find(|&i| label(i) == "close");
            // A visit too close to the end of the file cannot be judged.
            let Some(end) = end.filter(|end| end + 12 < n) else { continue };
            let gone: BTreeSet<usize> = (start..=end).filter(|&i| label(i) != "bell").collect();
            let after = Reopened::without(&intact.record, &gone);
            let is_new = |s: &Sighting| {
                !intact.known.iter().any(|k| k.same_as(s) && k.key == s.key)
                    && gone.iter().any(|&i| s.covers(i))
            };
            visits += 1;
            noticed += after.opened.ghosts.iter().any(|g| is_new(&after.sighting(g))) as usize;
        }
        println!("{}: noticed {noticed} of {visits} whole visits", name_of(path));
        for ghost in merge(intact.opened.ghosts.clone()) {
            println!("  ghost of the untouched file: {}", text_of(&intact.opened.model, &ghost));
        }
    }
}

/// The text of a missing line, with `?` for the values that are not known.
pub fn text_of(model: &Model, ghost: &Ghost) -> String {
    if let (Some((_, first)), Some(last)) = (ghost.number, ghost.last) {
        let kind =
            if ghost.kind() == ANY { "any kind" } else { &model.kinds[ghost.kind() as usize] };
        return format!("{} lines, numbers {first} to {last}: {kind}", ghost.lines);
    }
    if ghost.soft {
        return format!("a silence: {}", model.kinds[ghost.kind() as usize]);
    }
    if ghost.kind() == ANY {
        return ghost.number.map_or("?".into(), |(_, n)| format!("number {n}, the rest unknown"));
    }
    let guesses = rebuild(model, ghost, None);
    let mut values = guesses.iter().map(|g| if g.confidence >= SURE { &g.value } else { "?" });
    let kind = ghost.kind();
    let text = if ghost.clear() { model.kinds[kind as usize].clone() } else { model.vague(kind) };
    let mut parts = text.split("<*>");
    let first = parts.next().unwrap_or_default().to_string();
    let filled = parts.fold(first, |text, part| text + values.next().unwrap_or("?") + part);
    let others = ghost.others.iter().map(|&k| model.kinds[k as usize].replace("<*>", "?"));
    others.fold(filled.replace("<?>", "?"), |text, other| text + "\n        or  " + &other)
}
