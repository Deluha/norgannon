//! The laws of docs/code.md section 7, on made-up input. Laws 1 and 5 need the scorer's judge and
//! its logs, so they are in score/src/laws.rs. Law 2 comes in session 4 and law 4 in session 6.

use std::fs;
use std::path::PathBuf;

use norgannon::{Look, Options, examine_with_seed};
use proptest::prelude::*;

const LOOK: Look = Look { name: "log", again: "nor log", width: None, colour: false };

/// All that nor says about a file. The seed changes the order in which equal things are stored.
fn said(file: &[u8], seed: u64) -> String {
    let found = examine_with_seed(file, &Options::default(), seed).unwrap();
    found.screen(&LOOK) + &found.json("log", true)
}

/// One step of a job that is written into a log: which job, which step, which user.
fn steps() -> impl Strategy<Value = Vec<(u8, u8, u8)>> {
    prop::collection::vec((0..40u8, 0..12u8, 0..7u8), 1..300)
}

fn log(steps: &[(u8, u8, u8)], rounds: usize) -> String {
    const USERS: [&str; 7] = ["ann", "ben", "cid", "dan", "eve", "fay", "gus"];
    let mut out = String::new();
    // Few habits hold in random steps, so most lines belong to jobs that do the same each time.
    for round in 0..rounds {
        for step in ["started", "loaded", "stored", "finished"] {
            let (job, step, user) = match steps[(7 * round + step.len()) % steps.len()] {
                (job, 11, user) => (usize::from(job), "failed", user),
                (_, _, user) => (100 + round, step, user),
            };
            let user = USERS[usize::from(user)];
            out += &format!("job-{} {step} for {user}\n", 500 + job);
        }
    }
    for (job, step, user) in steps {
        out += &format!(
            "job-{} step {step} by {}\n",
            500 + u32::from(*job),
            USERS[usize::from(*user)]
        );
    }
    out
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 60, failure_persistence: None, ..<_>::default() })]

    /// Law 3: the order in which equal things are stored never changes the output.
    #[test]
    fn stored_in_any_order(steps in steps(), rounds in 0..90usize, seed in any::<u64>()) {
        let file = log(&steps, rounds);
        prop_assert_eq!(said(file.as_bytes(), 0), said(file.as_bytes(), seed));
    }
}

/// The same on real logs, which have reports of every sort.
#[test]
fn real_logs_stored_in_any_order() {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("score/files");
    let mut tried = 0;
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|end| end == "log") {
            let file = fs::read(&path).unwrap();
            let expected = said(&file, 0);
            for seed in 1..6 {
                assert!(said(&file, seed) == expected, "{} with seed {seed}", path.display());
            }
            tried += 1;
        }
    }
    assert_eq!(tried, 9);
}
