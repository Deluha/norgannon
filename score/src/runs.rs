//! Comparing with good runs, on recorded builds: `cargo score --like FOLDER`. docs/compare.md
//! section 5 says what each figure means.
//!
//! Lines are really deleted from good runs, and the judge reads only what a person would: the lines
//! with a `?` on the screen. Of the JSON it uses the promise made beforehand for each line.

use crate::corpus::Random;
use crate::measure::in_parallel;
use norgannon::{Good, Look, Options, examine};
use regex::bytes::Regex;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// The time that `score/runs/record.sh` puts before every line.
static TIME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?-u)^(?:\xef\xbb\xbf)?\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d+Z ?").unwrap()
});
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u)\s+").unwrap());

/// Good runs, one broken run, and what nor says.
pub struct Said {
    pub missing: u64,
    pub screen: String,
    pub json: Value,
}

impl Said {
    /// Missing lines, whether they are called missing or unusual.
    fn told(&self) -> u64 {
        let reports = self.json["reports"].as_array().unwrap();
        reports.iter().map(|report| report["count"].as_u64().unwrap()).sum()
    }

    fn places(&self) -> usize {
        self.json["reports"].as_array().unwrap().len()
    }
}

pub fn compare(file: &[u8], good: &[&[u8]], marks: bool) -> Result<Said, String> {
    let names: Vec<String> = (1..=good.len()).map(|at| format!("good-{at}.log")).collect();
    let good: Vec<Good> =
        good.iter().zip(&names).map(|(bytes, name)| Good { name, bytes }).collect();
    let options = Options { like: &good, ..Options::default() };
    let found = examine(file, &options).map_err(|problem| problem.message("bad.log"))?;
    let look = Look { name: "bad.log", again: "nor bad.log", width: None, colour: false };
    Ok(Said {
        missing: found.missing(),
        screen: found.screen(&look),
        json: serde_json::from_str(&found.json("bad.log", marks)).map_err(|e| e.to_string())?,
    })
}

static COLOUR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?-u)\x1b\[[0-9;]*[A-Za-z]").unwrap());

/// A line as it is compared here: no time, no colour, and every space the same.
fn plain(line: &[u8]) -> Vec<u8> {
    let line = TIME.replace(line, &b""[..]);
    let line = COLOUR.replace_all(&line, &b""[..]);
    SPACES.replace_all(&line, &b" "[..]).trim_ascii().to_vec()
}

fn lines(file: &[u8]) -> Vec<&[u8]> {
    file.split_inclusive(|&byte| byte == b'\n').collect()
}

fn joined<'a>(lines: impl IntoIterator<Item = &'a [u8]>) -> Vec<u8> {
    lines.into_iter().flatten().copied().collect()
}

fn contains(line: &[u8], part: &[u8]) -> bool {
    part.is_empty() || line.windows(part.len()).any(|window| window == part)
}

/// Is this line one of those that the screen calls missing? A `{?}` may stand for anything, but what
/// is left must be half of the letters and digits at least.
fn is_shown(screen: &str, line: &[u8]) -> bool {
    let line = plain(line);
    screen.lines().filter_map(|row| row.trim_start().strip_prefix("?  ")).any(|row| {
        // A duration in brackets is not there in every run.
        let row = row.replace(" ({?})", "\u{1}").replace("\\x0d", " ");
        let row = String::from_utf8(plain(row.as_bytes())).unwrap();
        let known = row.replace("{?}", "");
        // Most rows are about quite another line, and a pattern is slow to make.
        let has = |part: &str| contains(&line, part.as_bytes());
        if !known.is_empty() && !row.replace("{?}", "\u{1}").split('\u{1}').all(has) {
            return false;
        }
        let count = |text: &[u8]| text.iter().filter(|byte| byte.is_ascii_alphanumeric()).count();
        let hidden = Regex::new(r"(?-u)[0-9][0-9a-z:.,-]*|\b[0-9a-f]{7,}\b")
            .unwrap()
            .replace_all(&line, &b""[..]);
        if 2 * count(known.as_bytes()) < count(&hidden) {
            return false;
        }
        let pattern = regex::escape(&row).replace(r"\{\?\}", ".*").replace('\u{1}', r"( \(.*\))?");
        // The shown line may have no duration where this one has.
        let pattern = format!(r"^(?s-u:{pattern}( \((in )?[0-9][0-9a-z. ]*\))?)$");
        Regex::new(&pattern).is_ok_and(|pattern| pattern.is_match(&line))
    })
}

#[derive(Default, Clone, Debug)]
pub struct Tally {
    pub clean: u64,
    pub clean_false: u64,
    pub lines: u64,
    pub required: u64,
    pub deleted: u64,
    pub shown: u64,
    pub broken: u64,
    /// Deleted although nor had said that it would not notice.
    pub open: u64,
    pub open_shown: u64,
    pub several: u64,
    pub several_named: u64,
    pub trace: u64,
    pub trace_shown: u64,
    pub cut: u64,
    pub cut_stopped: u64,
    pub cut_lines: u64,
    pub cut_folded: u64,
    pub notes: Vec<String>,
}

impl Tally {
    pub fn add(&mut self, other: Tally) {
        self.clean += other.clean;
        self.clean_false += other.clean_false;
        self.lines += other.lines;
        self.required += other.required;
        self.deleted += other.deleted;
        self.shown += other.shown;
        self.broken += other.broken;
        self.open += other.open;
        self.open_shown += other.open_shown;
        self.several += other.several;
        self.several_named += other.several_named;
        self.trace += other.trace;
        self.trace_shown += other.trace_shown;
        self.cut += other.cut;
        self.cut_stopped += other.cut_stopped;
        self.cut_lines += other.cut_lines;
        self.cut_folded += other.cut_folded;
        self.notes.extend(other.notes);
    }
}

/// How much is tried on each good run.
#[derive(Clone, Copy)]
pub struct Effort {
    /// Lines deleted one at a time, or all.
    pub single: usize,
    pub several: usize,
    pub traces: usize,
}

fn stack_trace(random: &mut Random, size: usize) -> Vec<u8> {
    const WORDS: [&str; 16] = [
        "at", "in", "of", "error", "left", "right", "none", "thread", "panicked", "called",
        "index", "out", "bounds", "frame", "core", "ops",
    ];
    let mut out = String::new();
    for _ in 0..size {
        for _ in 0..3 + random.index(9) {
            out += &format!("{}{} ", WORDS[random.index(16)], random.index(999));
        }
        out.push('\n');
    }
    out.into_bytes()
}

/// Checks one good run against others: as it is, and after each of many losses.
pub fn check(name: &str, run: &[u8], others: &[&[u8]], effort: Effort, seed: &str) -> Tally {
    let mut random = Random::named(seed);
    let mut tally = Tally::default();
    let all = lines(run);
    let solid: Vec<usize> = (0..all.len()).filter(|&at| !plain(all[at]).is_empty()).collect();
    let whole = match compare(run, others, true) {
        Ok(said) => said,
        Err(error) => {
            tally.notes.push(format!("{name}: {error}"));
            return tally;
        }
    };
    // A promise is about lines called missing. With one good run nothing is.
    let counted = |said: &Said| if others.len() > 1 { said.missing } else { said.told() };
    let found = |said: &Said| !said.json["reports"].as_array().unwrap().is_empty();
    tally.clean = 1;
    if found(&whole) {
        tally.clean_false = 1;
        tally.notes.push(format!("{name} is a clean run, and nor said:\n{}", whole.screen));
    }
    // With one good run nor promises nothing, but says that every line is required.
    let marks = match others.len() {
        1 => vec![b'n'; all.len()],
        _ => whole.json["marks"].as_str().unwrap().as_bytes().to_vec(),
    };
    let without = |from: usize, to: usize| {
        compare(&joined(all[..from].iter().chain(&all[to..]).copied()), others, false)
    };
    tally.lines = solid.len() as u64;
    tally.required = solid.iter().filter(|&&at| marks[at] != b'v').count() as u64;

    let step = solid.len().div_ceil(effort.single).max(1);
    for &at in solid.iter().skip(random.index(step)).step_by(step) {
        let Ok(said) = without(at, at + 1) else { continue };
        let is_shown = is_shown(&said.screen, all[at]);
        let is_open = marks[at] == b'v';
        *if is_open { &mut tally.open } else { &mut tally.deleted } += 1;
        *if is_open { &mut tally.open_shown } else { &mut tally.shown } += u64::from(is_shown);
        let line = String::from_utf8_lossy(all[at]).trim_end().to_string();
        if !is_open && counted(&said) <= counted(&whole) {
            tally.broken += 1;
            tally.notes.push(format!("{name}:{} promise broken: {line}", at + 1));
        } else if !is_open && !is_shown {
            tally.notes.push(format!("{name}:{} not shown: {line}", at + 1));
        }
    }
    for turn in 0..effort.several {
        let count = [3, 10][turn % 2];
        let from = random.index(all.len().saturating_sub(count).max(1));
        let to = (from + count).min(all.len());
        let Ok(said) = without(from, to) else { continue };
        // The screen shortens a long block, so this asks the JSON.
        let reports = said.json["reports"].as_array().unwrap().iter();
        let named = reports.flat_map(|report| report["absent"].as_array().unwrap());
        let named: String =
            named.map(|x| format!("?  {}\n", x["text"].as_str().unwrap())).collect();
        for at in (from..to).filter(|&at| marks[at] != b'v') {
            tally.several += 1;
            tally.several_named += u64::from(is_shown(&named, all[at]));
        }
    }
    for _ in 0..effort.traces {
        let required: Vec<usize> = solid.iter().copied().filter(|&at| marks[at] != b'v').collect();
        if required.is_empty() {
            break;
        }
        let at = required[random.index(required.len())];
        let trace = stack_trace(&mut random, 5000);
        let parts = all[..at].iter().copied().chain([&trace[..]]);
        let file = joined(parts.chain(all[at + 1..].iter().copied()));
        tally.trace += 1;
        let is_shown = compare(&file, others, false).is_ok_and(|x| is_shown(&x.screen, all[at]));
        tally.trace_shown += u64::from(is_shown);
    }
    for quarter in 1..4 {
        let end = all.len() * quarter / 4;
        tally.cut += 1;
        let Ok(said) = without(end, all.len()) else { continue };
        for report in said.json["reports"].as_array().unwrap() {
            let count = report["count"].as_u64().unwrap();
            tally.cut_lines += count;
            if report["stopped_early"] == true {
                tally.cut_stopped += 1;
                tally.cut_folded += count;
            }
        }
    }
    tally
}

/// The runs of one project, each with its name: `good1`, `dropstep`.
type Runs = Vec<(String, Vec<u8>)>;

/// `NAME.good1.log` and so on, by project.
pub fn projects(folder: &Path) -> Result<BTreeMap<String, Runs>, String> {
    let error = |error: std::io::Error| format!("{}: {error}", folder.display());
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(folder).map_err(error)? {
        paths.push(entry.map_err(error)?.path());
    }
    paths.sort();
    let mut projects: BTreeMap<String, Runs> = BTreeMap::new();
    for path in paths {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let Some((project, run)) = name.strip_suffix(".log").and_then(|x| x.split_once('.')) else {
            continue;
        };
        let bytes = fs::read(&path).map_err(error)?;
        projects.entry(project.into()).or_default().push((run.into(), bytes));
    }
    projects.retain(|_, runs| good(runs).len() > 1);
    if projects.is_empty() {
        return Err(format!("{}: no NAME.good1.log and NAME.good2.log", folder.display()));
    }
    Ok(projects)
}

pub fn good(runs: &[(String, Vec<u8>)]) -> Vec<&[u8]> {
    runs_like(runs, "good")
}

fn runs_like<'a>(runs: &'a [(String, Vec<u8>)], start: &str) -> Vec<&'a [u8]> {
    runs.iter().filter(|(run, _)| run.starts_with(start)).map(|(_, bytes)| &bytes[..]).collect()
}

/// What each run with a defect lacks, as `record.sh` writes it down: the project, the run, and a text
/// that every good run has and this one has not.
fn defects(folder: &Path) -> BTreeMap<String, String> {
    let text = fs::read_to_string(folder.join("defects.txt")).unwrap_or_default();
    let line = |line: &str| {
        let mut words = line.splitn(3, ' ');
        let run = format!("{}.{}", words.next()?, words.next()?);
        Some((run, words.next()?.to_string()))
    };
    text.lines().filter_map(line).collect()
}

/// A run in which a whole step was left out. Is the command line of that step the title of one block,
/// the line that is shown first?
pub fn dropped_step(run: &[u8], others: &[&[u8]]) -> Result<(String, bool), String> {
    let steps = |file: &[u8]| -> Vec<Vec<u8>> {
        lines(file).into_iter().map(plain).filter(|x| x.starts_with(b"##[group]Run ")).collect()
    };
    let here = steps(run);
    let gone: Vec<Vec<u8>> = steps(others[0]).into_iter().filter(|x| !here.contains(x)).collect();
    let [gone] = &gone[..] else { return Err(format!("{} steps are gone, not one", gone.len())) };
    let screen = compare(run, others, false)?.screen;
    let mut titles = 0;
    let rows: Vec<&str> = screen.lines().collect();
    for pair in rows.windows(2) {
        let missing = |row: &str| row.trim_start().starts_with("?  ");
        titles += u64::from(!missing(pair[0]) && missing(pair[1]) && is_shown(pair[1], gone));
    }
    Ok((String::from_utf8_lossy(gone).into_owned(), titles == 1))
}

/// Is this text in a line that the screen calls missing, or in what it says of several?
fn names(screen: &str, word: &str) -> bool {
    let word = plain(word.as_bytes());
    let is_about = |row: &str| row.contains(" places, ") && row.contains("about ");
    let rows = screen.lines().filter(|row| row.trim_start().starts_with("?  ") || is_about(row));
    rows.map(|row| plain(row.as_bytes())).any(|row| contains(&row, &word))
}

fn share(part: u64, all: u64) -> String {
    format!("{part} of {all}")
}

/// Prints the tables. True if every target of docs/compare.md section 7 is met.
pub fn run(folder: &Path, effort: Effort) -> Result<bool, String> {
    let mut projects = projects(folder)?;
    projects.retain(|project, runs| {
        let good = good(runs);
        // Any of them may hold what nor refuses, such as a zero byte.
        let refused = runs.iter().find_map(|(_, run)| compare(run, &good[..1], false).err());
        if let Some(refused) = &refused {
            println!("{project} is left out: {refused}");
        }
        refused.is_none()
    });
    let mut is_met = true;
    for given in 1..=3 {
        let mut jobs: Vec<(&str, usize, Vec<&[u8]>)> = Vec::new();
        for (project, runs) in &projects {
            let good = good(runs);
            if good.len() > given {
                jobs.extend((0..good.len()).map(|at| (&project[..], at, good.clone())));
            }
        }
        // With one or three good runs less is tried: the targets are about two.
        let effort = match given {
            2 => effort,
            _ => Effort { single: effort.single.min(40), several: 2, traces: 1 },
        };
        let tallies = in_parallel(jobs.len(), |job| {
            let (project, at, good) = &jobs[job];
            let others: Vec<&[u8]> =
                (1..=given).map(|step| good[(at + step) % good.len()]).collect();
            let name = format!("{project}.good{}", at + 1);
            check(&name, good[*at], &others, effort, &format!("{name} {given}"))
        });
        println!("\n{given} good run{}", if given > 1 { "s" } else { "" });
        println!(
            "{:<12} {:>6} {:>8} {:>9} {:>14} {:>7} {:>12} {:>9} {:>9} {:>7}",
            "project",
            "lines",
            "false",
            "required",
            "shown",
            "broken",
            "several",
            "trace",
            "stopped",
            "folded"
        );
        let mut by_project: BTreeMap<&str, Tally> = BTreeMap::new();
        for ((project, ..), tally) in jobs.iter().zip(tallies) {
            by_project.entry(project).or_default().add(tally);
        }
        let mut all = Tally::default();
        for (project, tally) in &by_project {
            print_row(project, tally);
            if given == 2 && 100 * tally.required < 95 * tally.lines {
                println!("FAILS: under 95% of the lines of {project} are required");
                is_met = false;
            }
            all.add(tally.clone());
        }
        print_row("all", &all);
        if given == 2 {
            all.notes.iter().for_each(|note| println!("  {note}"));
            let is_quiet = 60 * all.clean_false <= 3 * all.clean;
            let is_complete = all.shown == all.deleted && all.broken == 0;
            is_met &= is_quiet && is_complete;
        }
    }

    println!("\nReal defects, 2 good runs");
    let words = defects(folder);
    let (mut steps, mut titles) = (0, 0);
    let (mut others, mut named) = (0, 0);
    for (project, runs) in &projects {
        let good = good(runs);
        for (name, bytes) in runs {
            let name = format!("{project}.{name}");
            let word = words.get(&name);
            if word.is_none() && !name.ends_with("dropstep") {
                continue;
            }
            let said = compare(bytes, &good[..2], false)?;
            let result = if name.ends_with("dropstep") {
                let (step, is_title) = dropped_step(bytes, &good[..2])?;
                steps += 1;
                titles += u64::from(is_title);
                format!("{}: {step}", if is_title { "title of one block" } else { "NO TITLE" })
            } else {
                let word = word.map_or("", String::as_str);
                let is_named = names(&said.screen, word);
                others += 1;
                named += u64::from(is_named);
                format!("{}: {word}", if is_named { "shown" } else { "NOT SHOWN" })
            };
            println!(
                "{name:<22} {:>5} lines in {:>2} places, {result}",
                said.told(),
                said.places()
            );
        }
    }
    println!("A step left out is the title of one block: {}", share(titles, steps));
    println!("A test or a test file left out is shown: {}", share(named, others));
    is_met &= 10 * titles >= 9 * steps;

    println!("\nGood runs of other commits, and with an empty cache");
    let count = |what: String, file: &[u8], others: &[&[u8]]| -> Result<(), String> {
        let said = compare(file, others, false)?;
        let shared = &said.json["like"]["shared_percent"];
        let (told, places) = (said.told(), said.places());
        println!("{what}: {told} lines in {places} places. {shared}% of the lines are shared");
        Ok(())
    };
    for (project, runs) in &projects {
        let good = good(runs);
        if let [first, second, third, ..] = runs_like(runs, "older")[..] {
            count(format!("{project}, against the two commits before"), good[0], &[first, second])?;
            count(
                format!("{project}, one commit before, in the same way"),
                first,
                &[second, third],
            )?;
        }
        if let [cold] = runs_like(runs, "coldcache")[..] {
            count(format!("{project}, against one run with an empty cache"), good[0], &[cold])?;
            count(
                format!("{project}, and against one without as well"),
                good[0],
                &[cold, good[1]],
            )?;
        }
    }
    println!(
        "\nThe targets of docs/compare.md section 7: {}",
        if is_met { "met" } else { "MISSED" }
    );
    Ok(is_met)
}

fn print_row(name: &str, tally: &Tally) {
    let required = 1000 * tally.required / tally.lines.max(1);
    println!(
        "{name:<12} {:>6} {:>8} {:>8}% {:>14} {:>7} {:>12} {:>9} {:>9} {:>6}%",
        tally.lines / tally.clean.max(1),
        share(tally.clean_false, tally.clean),
        format!("{}.{}", required / 10, required % 10),
        share(tally.shown, tally.deleted),
        tally.broken,
        share(tally.several_named, tally.several),
        share(tally.trace_shown, tally.trace),
        share(tally.cut_stopped, tally.cut),
        100 * tally.cut_folded / tally.cut_lines.max(1),
    );
}

/// Quarters of service logs, each compared with the two after it: `cargo score --habits`. How many
/// lines are called unusual in the untouched quarter, and how many of 100 deleted ones are noticed?
pub fn habits() -> Result<bool, String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<PathBuf> = Vec::new();
    for name in ["postgres", "redis", "php", "git", "auth", "checkout"] {
        files.push(folder.join("files").join(format!("{name}.log")));
    }
    for name in ["OpenSSH", "Spark", "Hadoop", "OpenStack", "Linux", "Apache", "HDFS", "Zookeeper"]
    {
        files.push(folder.join("fetched").join(format!("{name}_2k.log")));
    }
    println!(
        "{:<14} {:>6} {:>8} {:>16} {:>14}",
        "file", "lines", "shared", "said, untouched", "noticed"
    );
    let rows = in_parallel(files.len(), |at| -> Result<String, String> {
        let name = files[at].file_stem().unwrap().to_string_lossy().into_owned();
        let Ok(file) = fs::read(&files[at]) else {
            return Ok(format!("{name:<14} not there: cargo score --fetch"));
        };
        let all = lines(&file);
        let size = all.len() / 4;
        let quarter = |nth: usize| joined(all[nth % 4 * size..][..size].iter().copied());
        let quarters = [0, 1, 2, 3].map(quarter);
        let mut random = Random::named(&name);
        let (mut told, mut noticed, mut refused, mut shared) = (0, 0, 0, Vec::new());
        for nth in 0..4 {
            let good = [1, 2].map(|step| &quarters[(nth + step) % 4][..]);
            let Ok(said) = compare(&quarters[nth], &good, false) else {
                refused += 1;
                continue;
            };
            told += said.told();
            shared.push(said.json["like"]["shared_percent"].as_u64().unwrap());
            let all = lines(&quarters[nth]);
            for _ in 0..25 {
                let gone = random.index(all.len());
                let rest = joined(all[..gone].iter().chain(&all[gone + 1..]).copied());
                noticed += u64::from(compare(&rest, &good, false)?.told() > said.told());
            }
        }
        let shared = match (shared.iter().min(), shared.iter().max()) {
            (Some(least), Some(most)) => format!("{least}-{most}%"),
            _ => "-".into(),
        };
        let tried = (4 - refused) * 25;
        let note = if refused > 0 { format!("  {refused} refused") } else { String::new() };
        let noticed = share(noticed, tried);
        Ok(format!("{name:<14} {:>6} {shared:>8} {told:>16} {noticed:>14}{note}", 4 * size))
    });
    for row in rows {
        println!("{}", row?);
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The judge must not be fooled by a row that says too little, or another thing.
    #[test]
    fn what_counts_as_shown() {
        let line = b"2026-12-19T14:00:00.123456Z [ 42%] Building  a.o (12ms)\n";
        let shown = |row: &str| is_shown(&format!("Missing: 1 line\n     ?  {row}\n"), line);
        assert!(shown("[{?}] Building a.o ({?})"));
        assert!(shown("[{?}] Building a.o"));
        assert!(!shown("[{?}] Building b.o"));
        assert!(!shown("[{?}] Building"));
        assert!(!shown("{?}"));
        // A line of the file is not a missing one.
        assert!(!is_shown("    12  [ 42%] Building a.o\n", line));
    }

    const QUICK: Effort = Effort { single: 25, several: 4, traces: 1 };

    /// The small builds that we recorded, in score/runs: no false report, every required line that is
    /// deleted is shown, and a step left out is the title of one block.
    #[test]
    fn our_own_builds() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("runs/logs");
        let projects = projects(&folder).unwrap();
        assert_eq!(projects.len(), 3);
        for (project, runs) in projects {
            let good = good(&runs);
            for at in 0..good.len() {
                let others = [1, 2].map(|step| good[(at + step) % good.len()]);
                let tally = check(&project, good[at], &others, QUICK, &format!("{project} {at}"));
                assert_eq!(tally.notes, Vec::<String>::new());
                assert_eq!((tally.clean_false, tally.broken), (0, 0), "{project}");
                assert_eq!(tally.shown, tally.deleted, "{project}");
                assert!(tally.deleted > 20 && 100 * tally.required >= 95 * tally.lines);
                assert_eq!(tally.trace_shown, tally.trace, "{project}");
                assert_eq!(tally.cut_stopped, tally.cut, "{project}");
            }
            let (_, bad) = runs.iter().find(|(run, _)| run == "dropstep").unwrap();
            let (step, is_title) = dropped_step(bad, &good[..2]).unwrap();
            assert!(is_title, "{project}: {step}");
        }
    }
}
