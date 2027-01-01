//! The scoreboard: how much does nor find, and does it keep its promises?
//! docs/scoreboard.md says what is measured and why.

mod board;
mod calendar;
mod cards;
mod corpus;
mod engine;
mod fakes;
#[cfg(test)]
mod laws;
mod measure;
mod ordinary;
mod rows;
mod runs;
mod trial;

use board::{Board, Entry};
use corpus::{Origin, Row, Sample};
use engine::Nor;
use std::collections::BTreeMap;
use std::io::{IsTerminal, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

const HELP: &str = "\
cargo score [FILE...]          200 real deletions in each file, and what nor promised
cargo score --every [FILE...]  delete every line in turn, and several at once, and write
                               the result into score/results.txt
cargo score --check            measure again all that needs no download, and compare it
                               with score/results.txt. Every limit in there must hold
cargo score --fetch            download the files that may not be committed
cargo score --line FILE:N      delete one line and explain what came of it
cargo score --like FOLDER      compare recorded builds with each other, and with lines deleted from
                               them. score/runs/record.sh records such a folder. With --every,
                               each line is deleted, and not only 100 of each run
cargo score --habits           compare quarters of service logs, in which no two lines are alike
cargo score --calendar FILE:KEY:STEP:EVERY [...]
                               check a real table against the calendar. KEY and STEP are columns,
                               and KEY may be empty. EVERY is the distance between two steps: in
                               days for dates, in seconds for dates with a time, else in numbers
cargo score --ordinary LIST    what nor says about each table of a list of paths, to be read by you
cargo score --cards FILE...    write cards into target/cards, for judging reports by hand
cargo score --judged VERDICTS  compare the verdicts on these cards with what is known

FILE is a name from the scoreboard, small:300-340 for small logs with other seeds, or the path
of a log or table. small-tables:300-340 are small tables. Without a file, all are measured. A
line may also be asked for as small/chain-3:17, or in a table as shops/plain-2:17.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match words.as_slice() {
        ["-h" | "--help"] => {
            println!("{HELP}");
            Ok(true)
        }
        ["--fetch"] => corpus::fetch().map(|()| true),
        ["--check"] => check(),
        ["--line", which] => explain(which),
        ["--habits"] => runs::habits(),
        ["--calendar", files @ ..] if !files.is_empty() && no_flags(files) => {
            calendar::run(&Nor, files)
        }
        ["--ordinary", list] => ordinary::run(&Nor, list),
        ["--cards", files @ ..] if !files.is_empty() && no_flags(files) => cards(files),
        ["--judged", verdicts] => cards::judged(verdicts.as_ref()),
        ["--like", folder] => {
            runs::run(folder.as_ref(), runs::Effort { single: 100, several: 10, traces: 3 })
        }
        ["--like", folder, "--every"] => {
            runs::run(folder.as_ref(), runs::Effort { single: usize::MAX, several: 20, traces: 3 })
        }
        ["--every", files @ ..] if no_flags(files) => every(files),
        files if no_flags(files) => quick(files),
        _ => Err(format!("this cannot be read: {}\n\n{HELP}", words.join(" "))),
    };
    match done {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(error) => {
            eprintln!("score: {error}");
            ExitCode::from(2)
        }
    }
}

fn no_flags(words: &[&str]) -> bool {
    !words.iter().any(|word| word.starts_with('-'))
}

fn results_file() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("results.txt")
}

/// The row a person means by one word on the command line.
fn find(word: &str) -> Result<Row, String> {
    if let Some(row) = corpus::find(word) {
        return Ok(row);
    }
    if Path::new(word).is_file() {
        return Ok(corpus::from_path(word));
    }
    Err(format!("{word}: neither a file nor a name from the scoreboard"))
}

/// The rows asked for, or all of them but those that wait for a download. Of all rows, the ones
/// left out are named, so that nobody takes an average for more than it is.
fn chosen(words: &[&str]) -> Result<Vec<Row>, String> {
    if !words.is_empty() {
        return words.iter().map(|word| find(word)).collect();
    }
    let (mut there, mut absent) = (vec![], vec![]);
    for row in corpus::rows() {
        if row.origin == Origin::Fetched && !corpus::is_fetched() {
            absent.push(row.name);
        } else {
            there.push(row);
        }
    }
    if !absent.is_empty() {
        eprintln!("Left out until you run cargo score --fetch: {}\n", absent.join(", "));
    }
    Ok(there)
}

/// What the generators know must be reported, by row.
fn expected() -> BTreeMap<String, (u64, u64)> {
    corpus::rows().into_iter().filter_map(|row| Some((row.name, row.expected?))).collect()
}

fn cards(files: &[&str]) -> Result<bool, String> {
    print!("{}", cards::write(&Nor, &chosen(files)?)?);
    Ok(true)
}

fn order() -> Vec<String> {
    corpus::rows().into_iter().map(|row| row.name).collect()
}

fn measured(rows: &[Row], every: bool, commit: &str) -> Result<Vec<(String, Entry)>, String> {
    let progress = |name: &str| {
        if std::io::stderr().is_terminal() {
            eprint!("\r{name:40}\r");
        }
    };
    let mut entries = vec![];
    for row in rows {
        progress(&format!("{} ...", row.name));
        let counts = measure::measure(&Nor, row, every)?;
        // The Oracle knows what was deleted. If the scorer does not believe it, trust no figure.
        // With several lines gone at once it may be wrong: where the same lines stand twice in a
        // file, down to the last byte, nobody can say which ones went.
        if counts.cheat != counts.deleted {
            let missed = counts.deleted - counts.cheat;
            return Err(format!("{}: the scorer turned down {missed} right answers", row.name));
        }
        entries.push((row.name.clone(), Entry { counts, commit: commit.into() }));
    }
    progress("");
    Ok(entries)
}

fn quick(words: &[&str]) -> Result<bool, String> {
    let board = Board { rows: measured(&chosen(words)?, false, "-")? };
    println!("200 lines of each file deleted, one at a time. The cheat knows the answers: it");
    println!("shows that everything there is to find would be counted. A sample can be 4 points");
    println!("off, so quote only what cargo score --every says.\n");
    print!("{}", board.tables());
    if words.is_empty() {
        print!("{}", board.limits(&expected()));
    }
    Ok(true)
}

fn every(words: &[&str]) -> Result<bool, String> {
    let rows = chosen(words)?;
    let order = order();
    // With every row measured again, nothing in the old file is needed. Otherwise find out now
    // whether it can be read, and not after all the work.
    let all = order.iter().all(|name| rows.iter().any(|row| row.name == *name));
    if !all && rows.iter().any(|row| order.contains(&row.name)) {
        read_results()?;
    }
    let new = measured(&rows, true, &commit())?;
    print!("{}", Board { rows: new.clone() }.tables());
    // A log of somebody's own is measured, but the committed results are about our files only.
    let ours: Vec<_> = new.into_iter().filter(|(name, _)| order.contains(name)).collect();
    if ours.is_empty() {
        return Ok(true);
    }
    write_down(ours, &order, all)?;
    println!("Written to score/results.txt");
    Ok(true)
}

/// Several files may be measured side by side, so each waits until it has the results for itself.
/// `all` says that the new rows are all there are.
fn write_down(rows: Vec<(String, Entry)>, order: &[String], all: bool) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("score/results.txt: {e}");
    let mut open = std::fs::OpenOptions::new();
    let open = open.read(true).write(true).create(true).truncate(false);
    let mut file = open.open(results_file()).map_err(failed)?;
    file.lock().map_err(failed)?;
    let mut text = String::new();
    file.read_to_string(&mut text).map_err(failed)?;
    let mut board = if all || text.is_empty() { Board::default() } else { Board::read(&text)? };
    board.update(rows, order);
    file.rewind().and_then(|()| file.set_len(0)).map_err(failed)?;
    file.write_all(board.file(&expected()).as_bytes()).map_err(failed)
}

/// The committed results, or an empty board if there are none yet.
fn read_results() -> Result<Board, String> {
    match std::fs::read_to_string(results_file()) {
        Ok(text) if !text.is_empty() => Board::read(&text),
        _ => Ok(Board::default()),
    }
}

/// The commit the engine was built from, with a `+` if the engine has been changed since.
fn commit() -> String {
    let git = |args: &[&str]| {
        let output =
            Command::new("git").args(args).current_dir(env!("CARGO_MANIFEST_DIR")).output();
        let output = output.ok().filter(|output| output.status.success())?;
        Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
    };
    let Some(commit) = git(&["rev-parse", "--short=10", "HEAD"]) else {
        return "unknown".into();
    };
    let changed = git(&["status", "--porcelain", "--", "../src", "src", "files", "../examples"]);
    let clean = changed.is_some_and(|text| text.is_empty());
    format!("{commit}{}", if clean { "" } else { "+" })
}

fn check() -> Result<bool, String> {
    let text = std::fs::read_to_string(results_file())
        .map_err(|e| format!("score/results.txt: {e}. Run cargo score --every"))?;
    let board = Board::read(&text)?;
    let mut problems = vec![];
    // The tables are worked out from the counts. Somebody may have edited them all the same.
    if board.file(&expected()) != text {
        problems.push("the tables do not follow from the counts below them".to_string());
    }
    let (known, order) = (corpus::rows(), order());
    for name in order.iter().filter(|name| board.get(name).is_none()) {
        problems.push(format!("{name}: has no row"));
    }
    for (name, _) in board.rows.iter().filter(|(name, _)| !order.contains(name)) {
        problems.push(format!("{name}: there is no such file any more"));
    }
    let here: Vec<Row> = known.into_iter().filter(|row| row.origin != Origin::Fetched).collect();
    let mut same = 0;
    for (name, Entry { counts, .. }) in measured(&here, true, "-")? {
        let Some(old) = board.get(&name) else { continue };
        let values = counts.values().into_iter().zip(old.values()).zip(measure::Counts::NAMES);
        let changed: Vec<String> = values
            .filter(|((new, old), _)| new != old)
            .map(|((new, old), what)| format!("{what} was {old}, is {new}"))
            .collect();
        if changed.is_empty() {
            same += 1;
        } else {
            problems.push(format!("{name}: {}", changed.join("; ")));
        }
    }
    println!("{same} rows measured again are as score/results.txt says.");
    println!("Not measured again, because they need a download: the rows made from LogHub.");
    let (verdict, passes) = verdict(&problems, &board.not_held(&expected()));
    print!("{verdict}");
    Ok(passes)
}

/// What `--check` says at its end, and whether it passes. The limits are judged by the committed
/// counts, so those of LogHub are judged as well.
fn verdict(problems: &[String], not_held: &[String]) -> (String, bool) {
    let mut out = String::new();
    for problem in problems {
        out += &format!("DIFFERS  {problem}\n");
    }
    if !problems.is_empty() {
        out += "If the change is meant, run cargo score --every and commit score/results.txt.\n";
    }
    for limit in not_held {
        out += &format!("FAILS    {limit}\n");
    }
    match not_held.len() {
        0 => out += "Every limit holds.\n",
        1 => out += "1 limit does not hold in score/results.txt.\n",
        n => out += &format!("{n} limits do not hold in score/results.txt.\n"),
    }
    (out, problems.is_empty() && not_held.is_empty())
}

/// `cargo score --line FILE:N`. A file with several logs in it takes the name of one of them, as
/// in small/chain-3:17.
fn explain(which: &str) -> Result<bool, String> {
    let wrong = || format!("{which}: write it like OpenSSH:120, counting lines from 1");
    let (name, line) = which.rsplit_once(':').ok_or_else(wrong)?;
    let line: usize = line.parse().map_err(|_| wrong())?;
    let sample = one_sample(name)?;
    let intact = trial::Intact::open(&Nor, &sample, trial::Rules::default())?;
    if line == 0 || line > intact.len() {
        return Err(format!("{name} has {} lines", intact.len()));
    }
    print!("{}", intact.explain(line - 1)?);
    Ok(true)
}

fn one_sample(name: &str) -> Result<Sample, String> {
    let row = match name.strip_prefix("small/").and_then(|rest| rest.rsplit_once('-')) {
        Some((_, seed)) => {
            let seed = seed.parse().map_err(|_| format!("{name}: no such log"))?;
            corpus::small(seed, seed)
        }
        // Such as shops/plain-2. A small table may have any seed.
        None => match name.split_once('/').filter(|(row, _)| corpus::is_table(row)) {
            Some(("small-tables", seed)) => find(&format!("small-tables:{seed}-{seed}"))?,
            Some((row, _)) => find(row)?,
            None => find(name)?,
        },
    };
    let mut samples = (row.samples)()?;
    let at = if samples.len() == 1 { Some(0) } else { samples.iter().position(|s| s.name == name) };
    at.map(|at| samples.swap_remove(at)).ok_or_else(|| format!("{name}: no such log"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_check_fails_for_a_difference_and_for_a_limit() {
        let some = |text: &str| vec![text.to_string()];
        assert_eq!(verdict(&[], &[]), ("Every limit holds.\n".into(), true));
        let (text, passes) = verdict(&[], &some("Placebo, worst log: too much"));
        assert!(
            !passes && text.contains("FAILS    Placebo, worst log: too much\n1 limit"),
            "{text}"
        );
        let (text, passes) = verdict(&some("git: noticed was 1, is 2"), &[]);
        assert!(!passes && text.contains("DIFFERS  git: noticed was 1, is 2\n"), "{text}");
    }
}
