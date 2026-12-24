//! Reference engine for `nor`, "grep for what isn't there".
//!
//! usage: reference-engine COMMAND FILE...
//!   audit      prints what the main screen of `nor` will say
//!   counts     prints one row for each file: its promises and its reports
//!   marks      prints every line with its mark: rebuild, notice or vanish
//!   score      deletes every line in turn, relearns, and compares with what was promised
//!   broken     lists the ghosts of each file, and the promises that `score` finds broken
//!   laws       deletes every line of many small files and counts broken promises
//!   extra      deletes up to 400 lines, one at a time, and counts the wrong lines reported
//!   groups     compares the quick answer for whole groups with really deleting them
//!   accidents  deletes a tenth of one kind of line at once
//!   chunks     deletes pieces of 10, 60, 100 and 300 lines
//!   adds       shows what each rule adds
//!   visits     removes whole visits from a record labelled for that and counts those noticed
//!   page       writes all that the page sketch shows, as JSON: page NAME=FILE...
//!   kinds      lists the kinds of line
//!   bench      times the opening of each file
//!
//! `./fetch.sh && python3 -I prep.py samples lines` makes the files that `score` was tuned on.
//!
//! From file to verdict: `record` reads, `tokens` and `kinds` find the kinds of line, `model`
//! counts, `rules` says what is missing and what would be missed, `price` decides which rules may
//! speak, `rebuild` fills in the values, `score` checks all of it by really deleting lines.

mod accident;
mod adds;
mod audit;
mod chunk;
mod extra;
mod group;
mod kinds;
mod laws;
mod model;
mod page;
mod price;
mod rebuild;
mod record;
mod rules;
mod score;
mod settings;
mod tokens;

use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let paths: Vec<String> = args.collect();
    match command.as_str() {
        "score" => score::score(&paths),
        "broken" => score::broken(&paths),
        "audit" => audit::audit(&paths),
        "counts" => audit::counts(&paths),
        "marks" => audit::marks(&paths),
        "laws" => laws::laws(&paths),
        "extra" => extra::extra(&paths),
        "groups" => group::groups(&paths),
        "accidents" => accident::accidents(&paths),
        "chunks" => chunk::chunks(&paths),
        "adds" => adds::adds(&paths),
        "visits" => score::visits(&paths),
        "page" => page::write(&paths),
        "bench" => paths.iter().for_each(|p| bench(p)),
        "kinds" => paths.iter().for_each(|p| list_kinds(p)),
        _ => {
            eprintln!(
                "usage: reference-engine COMMAND FILE...\ncommands: audit counts marks score broken laws extra groups accidents chunks adds visits page kinds bench"
            );
            std::process::exit(2);
        }
    }
}

fn bench(path: &str) {
    let start = Instant::now();
    let record = record::Record::read(path);
    let read = start.elapsed().as_secs_f64();
    let model = model::Model::learn(&record);
    let learnt = start.elapsed().as_secs_f64();
    let opened = price::Opened::new(model);
    let done = start.elapsed().as_secs_f64();
    let n = record.lines.len();
    println!(
        "{path}: {n} lines, {} kinds, {} groupings, {} rules; read {read:.2} s, learn {:.2} s, \
         audit {:.2} s, {:.1} us a line in all",
        opened.model.kinds.len(),
        opened.model.groupings.len(),
        opened.accounts.len(),
        learnt - read,
        done - learnt,
        1e6 * done / n as f64
    );
}

fn list_kinds(path: &str) {
    let record = record::Record::read(path);
    let model = model::Model::learn(&record);
    let mut kinds: Vec<usize> = (0..model.kinds.len()).collect();
    kinds.sort_by_key(|&k| std::cmp::Reverse(model.lines_of[k].len()));
    println!("{path}: {} kinds in {} lines", kinds.len(), record.lines.len());
    for k in kinds {
        println!("{:7} {}", model.lines_of[k].len(), model.kinds[k]);
    }
}
