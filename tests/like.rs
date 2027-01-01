//! Comparing with good runs: docs/compare.md. The screens of the documents are in tests/screens.rs.

mod common;

use common::{Folder, Ran, refused};
use norgannon::{Good, Look, Options, examine, examine_with_seed};
use proptest::prelude::*;

/// A build of so many steps, as it runs when nothing goes wrong.
fn build() -> Vec<String> {
    let steps = ["fetch", "configure", "compile", "link", "lint", "unit", "docs", "pack"];
    let lines = steps.iter().flat_map(|step| {
        let work = (1..5).map(move |part| format!("{step} part {step}-{part} is ready"));
        let head = [format!("##[group]Run make {step}")];
        head.into_iter().chain(work).chain(["##[endgroup]".into()])
    });
    lines.collect()
}

fn text(lines: &[String]) -> String {
    lines.iter().map(|line| format!("{line}\n")).collect()
}

fn without(lines: &[String], mut gone: impl FnMut(&str) -> bool) -> Vec<String> {
    lines.iter().filter(|line| !gone(line)).cloned().collect()
}

/// A folder with two good runs, and what nor says about a third one.
fn said(test: &str, good: &[&[String]], bad: &[String]) -> Ran {
    let dir = Folder::new(test);
    let mut args = vec!["bad.log".to_string(), "--like".into()];
    for (at, good) in good.iter().enumerate() {
        let name = format!("good-{}.log", at + 1);
        dir.put(&name, text(good));
        args.push(name);
    }
    dir.put("bad.log", text(bad));
    dir.nor(&args)
}

fn assert_says(ran: &Ran, code: i32, parts: &[&str]) {
    assert_eq!(ran.0, code, "{}{}", ran.1, ran.2);
    for part in parts {
        assert!(ran.1.contains(part), "no {part:?} in\n{}", ran.1);
    }
}

#[test]
fn the_same_run_lacks_nothing() {
    let good = build();
    let all = "The good runs share 100% of their lines.\n\
        48 lines are in every good run. nor would notice if any of them went missing.\n\n\
        Nothing missing. Every line that is in every good run is here too.\n";
    let expected = format!("bad.log  48 lines, compared with 2 good runs\n{all}");
    assert_eq!(said("same", &[&good, &good], &good), (0, expected, String::new()));
}

/// The two traps of docs/compare.md section 1. Together they caused every false report at first.
#[test]
fn padded_percentages_and_optional_durations() {
    let with = |percent: [&str; 2], time: &str| {
        let mut lines = build();
        lines.push(format!("[{}] Building a.o", percent[0]));
        lines.push(format!("[{}] Linking a", percent[1]));
        lines.push(format!("PASS adds item{time}"));
        lines
    };
    let good = [with([" 98%", " 99%"], " (12ms)"), with([" 97%", " 99%"], "")];
    for (at, bad) in
        [with([" 99%", "100%"], ""), with(["  9%", " 10%"], " (1m 3s)")].into_iter().enumerate()
    {
        let ran = said(&format!("traps-{at}"), &[&good[0], &good[1]], &bad);
        assert_says(&ran, 0, &["share 100%", "51 lines are in every", "Nothing missing. Every"]);
    }
    // And when such a line goes, it is missed.
    let bad = without(&with(["100%", "100%"], ""), |line| line.contains("Linking"));
    let ran = said("traps-gone", &[&good[0], &good[1]], &bad);
    assert_says(&ran, 1, &["Missing: 1 line\n", "     ?  [{?}] Linking a\n"]);
}

#[test]
fn a_step_that_never_ran() {
    let good = build();
    let bad = without(&good, |line| line.contains("lint"));
    let ran = said("step", &[&good, &good], &bad);
    let block = "\
Missing: 5 lines
    24  ##[endgroup]
     ?  ##[group]Run make lint
     ?  lint part lint-1 is ready
     ?  lint part lint-2 is ready
     ?  ... 2 more ...
        Why: both good runs have these lines, first at good-1.log:25. [";
    assert_says(&ran, 1, &[block]);
    // The end mark, of which other copies are left, goes into the same block.
    let bad: Vec<String> = [&good[..24], &good[30..]].concat();
    let ran = said("step-with-end", &[&good, &good, &good], &bad);
    assert_says(&ran, 1, &["Missing: 6 lines\n", "Why: all 3 good runs have these lines"]);
}

#[test]
fn one_good_run_is_not_enough_to_fail() {
    let good = build();
    let bad = &good[..30];
    let note = "With only one good run, anything that happens once, such as a download, is listed \
        too. Add a second good run to remove these.\n";
    let ran = said("one", &[&good], bad);
    assert_says(&ran, 0, &["compared with 1 good run\n", note, "are in the good run."]);
    assert_says(&ran, 0, &["Stopped early: 18 lines that end the good run never came\n"]);
    let ran = said("two", &[&good, &good], bad);
    assert_says(&ran, 1, &["Stopped early: 18 lines that end every good run never came\n"]);
    let bad = without(&good, |line| line.contains("unit-2"));
    assert_says(&said("one-line", &[&good], &bad), 0, &["Unusual: 1 line\n", "the good run has"]);
}

/// A run with an empty cache lists downloads that later runs skip.
#[test]
fn a_cold_cache() {
    let warm = build();
    let mut cold = warm.clone();
    for name in ["left-pad", "is-odd", "chalk"] {
        cold.insert(1, format!("Downloading {name}"));
    }
    let ran = said("cold-one", &[&cold], &warm);
    assert_says(&ran, 0, &["Unusual: 3 lines\n", "?  Downloading chalk\n"]);
    let ran = said("cold-two", &[&cold, &warm], &warm);
    assert_says(&ran, 0, &["The good runs share 100%", "48 lines", "Nothing missing. Every"]);
}

#[test]
fn order_does_not_matter() {
    let good = build();
    let mut bad = good.clone();
    bad.reverse();
    let ran = said("order", &[&good, &good], &bad);
    assert_says(&ran, 0, &["Nothing missing. Every line"]);
}

/// 500 new lines brought a broken run down to 14% once, and the comparison was dropped.
#[test]
fn a_stack_trace_does_not_hide_what_is_missing() {
    let good = build();
    let mut bad = without(&good, |line| line.contains("lint-3"));
    for at in 0..2000 {
        bad.insert(20, format!("at frame_{at} in thread x{at}y"));
    }
    let ran = said("trace", &[&good, &good], &bad);
    assert_says(&ran, 1, &["Missing: 1 line\n", "     ?  lint part lint-3 is ready\n"]);
    bad.truncate(1000);
    let ran = said("trace-stopped", &[&good, &good], &bad);
    assert_says(&ran, 1, &["Stopped early: 28 lines"]);
}

#[test]
fn changed_is_not_missing() {
    let with = |lines: &[&str]| {
        let mut all = build();
        all.extend(lines.iter().map(|line| line.to_string()));
        all
    };
    let good = with(&["running 36 tests", "nor v1.2.3"]);
    let ran = said("changed", &[&good, &good], &with(&["running 30 tests", "nor v1.3"]));
    let changed = "Changed: 2 lines\n        running 36 -> 30 tests\n        nor v1.2.3 -> 1.3\n";
    assert_says(&ran, 0, &["Nothing missing. Some lines have other numbers.\n", changed]);

    // One new line excuses one missing copy.
    let good = with(&["test a1 ok", "test a2 ok", "test a3 ok", "the end"]);
    let ran = said("one-for-one", &[&good, &good], &with(&["test a9 ok", "the end"]));
    assert_says(&ran, 1, &["Missing: 2 lines\n", "Changed: 1 line\n"]);

    // Only digits are hidden, not the words that hold them.
    let good = with(&["test_a[x1] ok"]);
    let ran = said("words", &[&good, &good], &with(&["test_b[y2] ok"]));
    assert_says(&ran, 1, &["?  test_a[x1] ok\n"]);

    // A new line whose shape is required anyway excuses nothing.
    let good =
        [with(&["took 5 steps", "done 1", "done 2"]), with(&["took 7 steps", "done 1", "done 2"])];
    let ran = said("required", &[&good[0], &good[1]], &with(&["took 9 steps", "done 1", "done 2"]));
    assert_says(&ran, 0, &["Nothing missing. Every line"]);
}

#[test]
fn numbers_that_the_good_runs_disagree_on_are_not_claimed() {
    let with = |lines: &[&str]| {
        let mut all = build();
        all.extend(lines.iter().map(|line| line.to_string()));
        all.push("the end".into());
        all
    };
    let ran = said(
        "disagree",
        &[&with(&["added 812 packages to v1.2"]), &with(&["added 815 packages to v1.2"])],
        &with(&[]),
    );
    assert_says(&ran, 1, &["     ?  added {?} packages to v{?}\n"]);
}

#[test]
fn copies() {
    let good = build();
    let end = good.iter().rposition(|line| line == "##[endgroup]").unwrap();
    let mut bad = good.clone();
    bad.remove(end - 12);
    let ran = said("copies", &[&good, &good], &bad);
    let block = "Missing: 1 line\n     ?  ##[endgroup]\n        \
        Why: 1 of 8 copies did not come, first at good-1.log:6. [";
    assert_says(&ran, 1, &[block]);
}

#[test]
fn a_test_file_that_never_ran_is_one_item() {
    // Four workers mix the tests of ten files.
    let mut good = build();
    for test in 0..6 {
        for file in ["basic", "chain", "echo", "types", "utils"] {
            good.push(format!("[gw{}] [ 9%] PASSED tests/{file}.py::test_{file}_{test}", test % 4));
        }
    }
    good.push("the end".into());
    let bad = without(&good, |line| line.contains("chain"));
    let ran = said("file", &[&good, &good], &bad);
    let block = "Missing: 6 lines\n        6 lines from 6 places, about tests/chain.py\n     ?  \
        [gw{?}] [{?}] PASSED tests/chain.py::test_chain_0\n";
    let block = block.replace("[gw{?}]", "{?}");
    assert_says(&ran, 1, &[&block, "     ?  ... 3 more ...\n"]);
}

#[test]
fn at_most_ten_places() {
    let mut good = build();
    good.extend((0..60).map(|at| format!("{} was built", ["a", "b", "c"][at % 3].repeat(at + 1))));
    good.push("the end".into());
    let mut at = 0;
    let bad = without(&good, |line| {
        at += 1;
        line.ends_with("built") && at % 4 == 0
    });
    let ran = said("ten", &[&good, &good], &bad);
    let more =
        "and 5 more places. To see them all: nor bad.log --like good-1.log good-2.log --json";
    assert_says(&ran, 1, &["Missing: 15 lines in 15 places\n", more]);
    assert_eq!(ran.1.matches("Why: ").count(), 10);
}

#[test]
fn a_log_of_something_else() {
    let good = build();
    let other: Vec<String> = (0..50).map(|at| format!("{} sailed", "x".repeat(at + 1))).collect();
    let message = "bad.log shares only 0% of its lines with the good runs. \
        It looks like a log of something else.";
    assert_eq!(said("else", &[&good, &good], &other), refused(message));
    // One good run alone cannot know whether the program repeats itself.
    let ran = said("else-one", &[&good], &other);
    let note = "These two logs share only 0% of their lines, so nor compared habits, not lines.\n";
    assert_says(&ran, 0, &[note, "nor found no habits in the good run, so any line"]);
}

/// Three days of a service. No two share a line, but the habits are the same.
#[test]
fn habits_of_a_service() {
    let day = |day: usize, gone: &[usize]| -> Vec<String> {
        let lines = (0..120).flat_map(|job| {
            let steps = ["started", "read its input", "wrote the report", "finished"];
            steps.into_iter().enumerate().map(move |(step, text)| {
                let second = 4 * job + step;
                let time = format!("10:{:02}:{:02}", second / 60, second % 60);
                format!("2026-12-{day:02} {time} job {} {text}", 1000 * day + 7 * job)
            })
        });
        (1..).zip(lines).filter(|(at, _)| !gone.contains(at)).map(|(_, line)| line).collect()
    };
    let note = "The good runs share only 0% of their lines, so nor compared habits, not lines.\n";
    let good = [day(1, &[]), day(2, &[])];
    let ran = said("habits-clean", &[&good[0], &good[1]], &day(3, &[]));
    assert_says(&ran, 0, &["480 lines, compared with 2 good runs\n", note, "Nothing unusual."]);
    let ran = said("habits", &[&good[0], &good[1]], &day(3, &[103, 300]));
    let block = "   102  2026-12-03 10:01:41 job 3175 read its input\n     \
        ?  2026-12-03 {10:01:41..10:01:42} job 3175 wrote the report\n";
    assert_says(&ran, 0, &[note, "Unusual: 2 lines\n", block]);
    // In a file that lost half of its lines of one kind, the habit is known from the good runs.
    let half: Vec<usize> = (0..60).map(|job| 8 * job + 3).collect();
    let ran = said("habits-half", &[&good[0], &good[1]], &day(3, &half));
    assert_says(&ran, 0, &["Unusual: 60 lines\n"]);
}

#[test]
fn faults_of_a_good_run() {
    let dir = Folder::new("faults");
    let good = text(&build());
    dir.put("good.log", &good);
    dir.put("bad.log", &good);
    dir.put("empty.log", "");
    dir.put("blank.log", "\n \n");
    dir.put("binary.log", "ab\0");
    dir.put("old.log.gz", b"\x1f\x8b\x08");
    let wide = |text: &str| text.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
    dir.put("wide.log", [&b"\xff\xfe"[..], &wide(&good)].concat());
    dir.put("wide-binary.log", [&b"\xff\xfe"[..], &wide("a\0")].concat());
    let binary = |name: &str, at: u32| {
        format!("{name} looks binary (zero byte at position {at}). Nothing was read.")
    };
    for (name, message) in [
        ("none.log", "none.log: no such file".into()),
        ("empty.log", "empty.log is empty".into()),
        ("blank.log", "blank.log is empty".into()),
        ("binary.log", binary("binary.log", 2)),
        ("wide-binary.log", binary("wide-binary.log", 4)),
        ("old.log.gz", "old.log.gz is compressed. Unpack it first: gunzip -k old.log.gz".into()),
        ("-", "only the file to check can be a pipe: command | nor - --like good.log".into()),
    ] {
        assert_eq!(dir.nor(&["bad.log", "--like", "good.log", name]), refused(&message));
    }
    let zipped = "old.log.gz is compressed. Try: zcat old.log.gz | nor - --like GOOD...";
    assert_eq!(dir.nor(&["old.log.gz", "--like", "good.log"]), refused(zipped));
    assert_eq!(dir.nor(&["blank.log", "--like", "good.log"]), refused("blank.log is empty"));
    assert_says(&dir.nor(&["bad.log", "--like", "good.log", "wide.log"]), 0, &["Nothing missing"]);
    // Windows line endings, colours and a byte-order mark make no difference.
    let other =
        good.replace("\n", "\r\n").replace("##[", "\x1b[36m##[").replace("ready", "ready\x1b[0m");
    dir.put("windows.log", format!("\u{feff}{other}"));
    let ran = dir.nor(&["windows.log", "--like", "good.log", "wide.log"]);
    assert_says(&ran, 0, &["Nothing missing. Every"]);
    let ran = dir.pipe(good.as_bytes(), &["-", "--like", "good.log", "windows.log"]);
    assert_says(&ran, 0, &["standard input  48 lines", "Nothing missing. Every"]);
}

#[test]
fn why_and_ignore() {
    let dir = Folder::new("why-like");
    let good = build();
    dir.put("good 1.log", text(&good));
    dir.put("good 2.log", text(&good));
    dir.put(
        "bad.log",
        text(&without(&good, |line| line.contains("lint") || line.contains("docs-2"))),
    );
    let args = ["bad.log", "--like", "good 1.log", "good 2.log"];
    let (_, screen, _) = dir.nor(&args);
    let code = screen.split(['[', ']']).find(|code| code.len() == 4).unwrap().to_string();
    let (status, why, _) = dir.nor(&[&args[..], &["--why", &code]].concat());
    let expected = format!(
        "{code}  ##[group]Run make lint\n\nMissing: 5 lines\n    24  ##[endgroup]\n     \
         ?  ##[group]Run make lint\n     ?  lint part lint-1 is ready\n     ?  lint part lint-2 is \
         ready\n     ?  lint part lint-3 is ready\n     ?  lint part lint-4 is ready\n    25  \
         ##[endgroup]\n        Why: both good runs have these lines, first at good 1.log:25. \
         [{code}]\n\nIf this is a false report: nor bad.log --like 'good 1.log' 'good 2.log' \
         --ignore {code}\n"
    );
    assert_eq!((status, why), (0, expected));

    // Only that line is left out. Its neighbours may be new, so they are still told.
    let ran = dir.nor(&[&args[..], &["--ignore", &code]].concat());
    let note = format!("\nIgnored: {code} (1 line)\n");
    assert_says(&ran, 1, &["47 lines are in every", "Missing: 5 lines in 2 places\n", &note]);
    assert!(!ran.1.contains("make lint"));
    // And it is not promised either.
    let audit = ["good 1.log", "--like", "good 1.log", "good 2.log", "--audit", "--ignore", &code];
    let (_, marks, _) = dir.nor(&audit);
    assert!(marks.contains("vanish      25  ##[group]Run make lint\n"), "{marks}");
    assert_eq!(marks.matches("vanish").count(), 1);
    // A code of a line that is there does nothing, but it is known. Another one is not.
    let ran = dir.nor(&[&args[..], &["--ignore", "zzzz"]].concat());
    assert_eq!(ran.2, "nor: --ignore zzzz did nothing: no line of this file has that code\n");
    let ran = dir.nor(&[&args[..], &["--why", "zzzz"]].concat());
    assert_eq!(ran, refused("no report has the code zzzz in this file"));
}

#[test]
fn json() {
    let dir = Folder::new("json-like");
    let good = build();
    dir.put("good.log", text(&good));
    let mut bad = without(&good, |line| line.contains("lint-2"));
    bad.truncate(40);
    dir.put("bad.log", text(&bad));
    let (code, out, _) = dir.nor(&["bad.log", "--json", "--like", "good.log", "good.log"]);
    assert_eq!(code, 1);
    for part in [
        r#"{"schema":1,"file":"bad.log","format":"log","lines":40,"from":null,"to":null,"#,
        r#""vanish_kinds":[],"groups":[]},"missing":8,"reports":[{"label":"missing","code":""#,
        r#""count":1,"why":"both good runs have this line, first at good.log:27.","because":[],"held":2,"of":2,"stopped_early":false,"absent":[{"text":"lint part lint-2 is ready","parts":[{"fixed":"lint part lint-2 is ready"}],"place":[26,27],"time":null,"likely":26,"is_gone":true,"at":[27,27]}]}"#,
        r#""code":null,"count":7,"#,
        r#""ignored":[],"like":{"runs":2,"shared_percent":100,"by":"lines","places":0,"required":48,"stopped_early":7,"changed":[]}}"#,
    ] {
        assert!(out.contains(part), "no {part} in {out}");
    }
}

#[test]
fn all_that_is_ignored_is_not_all_that_is_there() {
    let dir = Folder::new("ignored");
    let good = build();
    dir.put("good.log", text(&good));
    dir.put("bad.log", text(&without(&good, |line| line.contains("docs-2"))));
    let args = ["bad.log", "--like", "good.log", "good.log"];
    let (_, screen, _) = dir.nor(&args);
    let code = screen.rsplit(['[', ']']).nth(1).unwrap();
    let ran = dir.nor(&[&args[..], &["--ignore", code]].concat());
    assert_says(&ran, 0, &["\nNothing missing, apart from what was ignored.\n"]);
}

fn after_build(lines: &[&str]) -> Vec<String> {
    build().into_iter().chain(lines.iter().map(|line| line.to_string())).collect()
}

/// A hash of seven digits looks like a number that has just passed a million.
#[test]
fn a_number_that_passes_a_million() {
    for [a, b, now] in [
        ["wrote 998112 bytes", "wrote 999320 bytes", "wrote 1000145 bytes"],
        ["parse took 987654 ns", "parse took 991234 ns", "parse took 1012345 ns"],
        ["run 100 991234 ns/op", "run 100 981234 ns/op", "run 100 1001234 ns/op"],
        ["HEAD is now at 1234567", "HEAD is now at 12a4567", "HEAD is now at 7654321"],
    ] {
        let good = [a, b].map(|line| after_build(&[line, "the end"]));
        let ran = said("million", &[&good[0], &good[1]], &after_build(&[now, "the end"]));
        assert_says(&ran, 0, &["Nothing missing. Every"]);
    }
    let good = after_build(&["wrote 812 bytes", "the end"]);
    let ran =
        said("million-now", &[&good, &good], &after_build(&["wrote 1000145 bytes", "the end"]));
    assert_says(&ran, 0, &["Changed: 1 line\n        wrote {?} bytes\n"]);
}

/// Two good runs may share a step of a progress bar by chance.
#[test]
fn a_progress_bar() {
    let with = |steps: [usize; 4]| {
        let bar = |step: usize| {
            let (full, empty) = ("\u{2593}".repeat(step / 10), "\u{2591}".repeat(10 - step / 10));
            format!("  {step:>3}/100 [{full}{empty}] {step:>3}%")
        };
        let bars = steps.map(bar);
        after_build(&[&bars[0], &bars[1], &bars[2], &bars[3], "the end"])
    };
    let good = [with([0, 11, 40, 100]), with([0, 11, 52, 100])];
    let ran = said("bar", &[&good[0], &good[1]], &with([0, 17, 46, 100]));
    assert_says(&ran, 0, &["Nothing missing. Some lines have other numbers.\n"]);
    // But one step fewer is one line fewer.
    let bad = without(&with([0, 17, 46, 100]), |line| line.contains(" 46/"));
    assert_says(&said("bar-gone", &[&good[0], &good[1]], &bad), 1, &["Missing: 1 line\n"]);
}

/// A line whose number differs each time is there, so the run has not stopped before it.
#[test]
fn the_place_of_lines_with_other_numbers() {
    let good = [["wrote 812 bytes", "5 items"], ["wrote 815 bytes", "6 items"]]
        .map(|[wrote, items]| after_build(&["before", "uploading", wrote, items]));
    let bad = after_build(&["before", "wrote 819 bytes", "9 items"]);
    let ran = said("numbers-at-the-end", &[&good[0], &good[1]], &bad);
    assert_says(&ran, 1, &["Missing: 1 line\n    49  before\n     ?  uploading\n"]);

    // The last line may say the same as an earlier one.
    let run = |first: &str, lost: &str| after_build(&[first, "packing", lost, "ran 12 tests"]);
    let good = [run("ran 12 tests", "upload"), run("ran 11 tests", "upload")];
    let bad = without(&good[1], |line| line == "upload");
    let ran = said("said-before", &[&good[0], &good[1]], &bad);
    assert_says(&ran, 1, &["Missing: 1 line\n    50  packing\n     ?  upload\n"]);

    let good = after_build(&["running 36 tests", "first passes", "second passes"]);
    let ran = said("stopped-after-change", &[&good, &good], &after_build(&["running 30 tests"]));
    let block =
        "Stopped early: 2 lines that end every good run never came\n    49  running 30 tests\n";
    assert_says(&ran, 1, &[block, "Changed: 1 line\n        running 36 -> 30 tests\n"]);
}

#[test]
fn a_reader_who_counts_gets_the_same() {
    // A whole step and one more end mark are gone: six of eight are left.
    let good = build();
    let mut bad: Vec<String> = [&good[..24], &good[30..]].concat();
    bad.remove(5);
    let ran = said("counting", &[&good, &good], &bad);
    assert_says(&ran, 1, &["Missing: 7 lines in 2 places\n", "Why: 2 of 8 copies did not come"]);

    // The line number is that of the block, not of the first line that says the same.
    let good: Vec<String> = ["make: enter".into()]
        .into_iter()
        .chain(after_build(&["zz", "make: enter", "link", "end"]))
        .collect();
    let bad = without(&good, |line| line.contains("enter") || line == "link");
    let ran = said("first-at", &[&good, &good], &bad);
    assert_says(
        &ran,
        1,
        &["these lines, first at good-1.log:51.", "this line, first at good-1.log:1."],
    );
}

/// One line per second: 12 jobs run at once, and each takes 36 seconds. The log begins and ends in
/// the middle of some.
fn busy_day(day: usize, first_job: usize, gone: &[usize]) -> Vec<String> {
    let lines = (0..300).map(|at| {
        let (job, step) = ((at + 24 - at % 3 * 12) / 3 * 3 / 3, at % 3);
        let text = ["started", "loaded its input", "finished"][step];
        let time = format!("10:{:02}:{:02}", at / 60, at % 60);
        format!("2026-12-{day:02} {time} job {} {text} on host{day}", first_job + job)
    });
    (1..).zip(lines).filter(|(at, _)| !gone.contains(at)).map(|(_, line)| line).collect()
}

/// Each good run is a log of its own: with its own start and end, and its own job 1.
#[test]
fn good_runs_of_a_service_are_kept_apart() {
    for (name, first) in [("same", [1000; 5]), ("other", [1000, 2000, 3000, 4000, 5000])] {
        let good = [1, 2, 3, 4].map(|nth| busy_day(nth, first[nth - 1], &[]));
        let good: Vec<&[String]> = good.iter().map(|run| &run[..]).collect();
        let ran = said(&format!("apart-{name}"), &good, &busy_day(9, first[4], &[150, 152, 201]));
        assert_says(&ran, 0, &["compared habits", "Unusual: 3 lines\n"]);
        let ran = said(&format!("apart-{name}-clean"), &good, &busy_day(9, first[4], &[]));
        assert_says(&ran, 0, &["Nothing unusual.\n"]);
    }
}

/// The step of a clock is that of the good runs, however many beats the checked log lacks.
#[test]
fn clocks_of_good_runs() {
    let beats = |day: usize, count: usize, is_gone: fn(usize) -> bool| -> Vec<String> {
        let time = |at: usize| {
            format!("2026-12-{day:02} {:02}:{:02}:{:02}", at / 120, at / 2 % 60, at % 2 * 30)
        };
        let all = (0..count).filter(|&at| !is_gone(at));
        all.map(|at| format!("{} health check of day {day} is fine", time(at))).collect()
    };
    let good = [beats(1, 100, |_| false), beats(2, 100, |_| false)];
    let bad = beats(3, 300, |at| at % 5 == 2);
    let ran = said("clocks", &[&good[0], &good[1]], &bad);
    assert_says(
        &ran,
        0,
        &["Unusual: 60 lines\n", "come every 30 seconds, 198 times out of 198. ["],
    );
}

/// A habit that fails more often than it holds is none of this log. A line that never comes is told.
#[test]
fn another_day_may_have_other_habits() {
    let day = |day: usize, gone: &dyn Fn(usize) -> bool| -> Vec<String> {
        let gone: Vec<usize> = (0..100).filter(|&at| gone(at)).map(|at| 3 * at + 3).collect();
        busy_day(day, 1000 * day, &gone)
    };
    let good = [day(1, &|_| false), day(2, &|_| false)];
    let ran = said("rare-here", &[&good[0], &good[1]], &day(3, &|at| at % 3 > 0));
    assert_says(&ran, 0, &["Nothing unusual.\n"]);
    let ran = said("never-here", &[&good[0], &good[1]], &day(3, &|_| true));
    assert_says(
        &ran,
        0,
        &[
            "?  2026-12-03 {",
            "finished on host",
            "come after this one within 1 second.",
            "and 98 more like this: ",
        ],
    );
}

/// Words of a good run are no words of this one: its host, its process, its count of blocks.
#[test]
fn nothing_is_taken_from_a_good_run() {
    let run = |host: &str, pid: usize, first: usize, gone: &[usize]| -> Vec<String> {
        let blocks = (0..60).filter(|at| !gone.contains(at)).flat_map(|at| {
            let time = |second: usize| format!("2026-12-09 08:{at:02}:{second:02}");
            [
                format!("{} block {} of {pid} begins", time(1), first + at),
                format!(
                    "{} {host} wrote block {} of {pid} with {} bytes",
                    time(2),
                    first + at,
                    7 * at * at % 97
                ),
                format!("{} block {} of {pid} ends", time(3), first + at),
            ]
        });
        blocks.collect()
    };
    let good = [run("beta", 222, 501, &[]), run("gamma", 333, 901, &[])];
    let mut bad = run("alpha", 111, 1, &[]);
    bad.remove(3 * 30 + 1);
    let one = said("words-one", &[&good[0]], &bad).1;
    let two = said("words-two", &[&good[0], &good[1]], &bad).1;
    let none = without(&bad, |line| line.contains("wrote"));
    let none = said("words-none", &[&good[0], &good[1]], &none).1;
    for said in [one, two, none] {
        let missing: Vec<&str> = said.lines().filter(|line| line.contains(" ?  ")).collect();
        assert!(!missing.is_empty(), "{said}");
        for word in ["beta", "gamma", "222", "333", "block 0 ", "block 500", "block 900"] {
            assert!(missing.iter().all(|line| !line.contains(word)), "{word} in\n{said}");
        }
    }
}

#[test]
fn a_clock_that_stops_for_good() {
    let day = |day: usize, last: usize| -> Vec<String> {
        let beat = |at: usize| {
            let time = format!("2026-12-{day:02} {:02}:{:02}", at / 360, at / 6 % 60);
            let work = format!("{time}:{} request {} of day {day}", at % 6 * 10 + 3, at * at % 977);
            let beat = format!("{time}:{}0 heartbeat of day {day} ok", at % 6);
            if at < last { vec![beat, work] } else { vec![work] }
        };
        (0..600).flat_map(beat).collect()
    };
    let good = [day(1, 600), day(2, 600)];
    let ran = said("stopped-clock", &[&good[0], &good[1]], &day(3, 200));
    assert_says(&ran, 0, &["and 1 silence\n", "(silent for 67 minutes)", "401 other lines were"]);
}

/// A list of numbers was read again from each of them: a line of 160 KB took a minute.
#[test]
fn a_long_list_of_numbers() {
    let good = after_build(&[&vec!["123"; 200_000].join(","), "the end"]);
    assert_says(&said("list", &[&good, &good], &good), 0, &["Nothing missing. Every"]);
}

/// What is rare in the good runs is no habit, even if it never failed there.
#[test]
fn a_few_times_are_no_habit() {
    let day = |day: usize, is_whole: bool| -> Vec<String> {
        let mut out = Vec::new();
        for at in 0..200 {
            out.push(format!(
                "2026-12-{day:02} 10:00:00 request {} took {at} ms",
                day * 7919 + at * 31
            ));
            if at % 60 == 7 {
                out.push(format!("2026-12-{day:02} 10:00:00 cache {day}x{at} is full"));
                if is_whole || at > 100 {
                    out.push(format!("2026-12-{day:02} 10:00:00 cache {day}x{at} is swept"));
                }
            }
        }
        out
    };
    let ran = said("few", &[&day(1, true), &day(2, true)], &day(3, false));
    assert!(!ran.1.contains("swept"), "{}", ran.1);
}

#[test]
fn a_half_written_last_line_counts() {
    let dir = Folder::new("half");
    let day = |nth: usize| text(&busy_day(nth, 1000 * nth, &[]));
    dir.put("bad.log", day(1).trim_end());
    dir.put("good.log", day(2));
    dir.put("short.log", "one line");
    let args = ["bad.log", "--like", "good.log"];
    assert_eq!(dir.nor(&[&args[..], &["--audit"]].concat()).1.lines().count(), 300);
    let (_, json, _) = dir.nor(&[&args[..], &["--audit", "--json"]].concat());
    assert!(json.contains(r#""one_line":{"rebuild":0,"notice":0,"vanish":300}"#), "{json}");
    let few = "Nothing to report. 1 line is too few to compare habits.\n";
    assert_says(&dir.nor(&["short.log", "--like", "good.log"]), 0, &[few]);
    assert_eq!(
        dir.nor(&["short.log", "--like", "good.log", "--audit"]).1,
        "vanish       1  one line\n"
    );
}

#[test]
fn bytes_that_are_not_text() {
    let dir = Folder::new("bytes-like");
    let build = text(&build());
    dir.put("good.log", [b"caf\xe9 opens\n", build.as_bytes()].concat());
    dir.put("bad.log", &build);
    let ran = dir.nor(&["bad.log", "--like", "good.log", "good.log"]);
    assert_says(&ran, 1, &[r"     ?  caf\xe9 opens"]);
}

const WORDS: [&str; 31] = [
    "PASS test_a",
    "PASS test_b (3ms)",
    "PASS test_b",
    "ok 1",
    "ok 2",
    "ok 3",
    "##[endgroup]",
    "[ 99%] Building x",
    "[100%] Building x",
    "step 1 of 4",
    "step 2 of 4",
    "took 3s",
    "took 4s",
    "v1.2.3",
    "v1.3",
    "src/main.rs: fine",
    "src/main.rs: 3 warnings",
    "src/main.rs: done",
    "---",
    "at 0x12ab",
    "  indented",
    "",
    "last line",
    "wrote 999999 bytes",
    "wrote 1000000 bytes",
    "wrote 12 bytes",
    "==== 2 in 3s ====",
    "=== 2 in 10s ====",
    " 7/9 [\u{2593}\u{2591}]  7%",
    " 8/9 [\u{2593}\u{2593}]  8%",
    "\x1b[31mred\x1b[0m \u{202e}\x07",
];

fn run() -> impl Strategy<Value = Vec<usize>> {
    prop::collection::vec(0..WORDS.len(), 1..40)
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 400, failure_persistence: None, ..<_>::default() })]

    /// Laws 1, 2 and 3 for comparing: a promise is kept, nothing hostile is printed, and the order in
    /// which equal things are stored changes nothing.
    #[test]
    fn a_promise_is_kept(
        base in run(),
        changes in prop::collection::vec((0..3usize, 0..40usize, 0..WORDS.len()), 0..9),
        seed in any::<u64>(),
    ) {
        // Three runs that differ here and there from the same plan.
        let mut runs = [base.clone(), base.clone(), base];
        for (which, at, word) in changes {
            let run = &mut runs[which];
            let at = at % run.len();
            match word % 3 {
                0 if run.len() > 1 => { run.remove(at); }
                1 => run.insert(at, word),
                _ => run[at] = word,
            }
        }
        let lines = |run: &[usize]| -> String { run.iter().map(|&at| format!("{}\n", WORDS[at])).collect() };
        let files = runs.each_ref().map(|run| lines(run));
        let good = [&files[1], &files[2]];
        let good = good.map(|file| Good { name: "good", bytes: file.as_bytes() });
        let options = Options { like: &good, ..Options::default() };
        // Now and then something is ignored.
        let Ok(found) = examine(files[0].as_bytes(), &options) else { return Ok(()) };
        let all = found.json("log", false);
        let codes: Vec<&str> = all.split(r#""code":""#).skip(1).map(|x| &x[..4]).collect();
        let ignore: Vec<&str> = codes.into_iter().filter(|_| seed % 2 == 0).step_by(2).collect();
        let options = Options { like: &good, ignore: &ignore, ..Options::default() };
        let found = examine(files[0].as_bytes(), &options).unwrap();
        let look = Look { name: "log", again: "nor log", width: None, colour: false };
        let screen = found.screen(&look);
        let json = found.json("log", true);
        prop_assert!(!screen.contains(['\x1b', '\u{202e}', '\x07']), "{}", screen);
        prop_assert!(!json.contains(['\x1b', '\u{202e}', '\x07']), "{}", json);
        let again = examine_with_seed(files[0].as_bytes(), &options, seed).unwrap();
        prop_assert_eq!(&json, &again.json("log", true));
        prop_assert_eq!(&screen, &again.screen(&look));

        let marks = json.split(r#""marks":""#).nth(1).unwrap().split('"').next().unwrap();
        prop_assert_eq!(marks.len(), runs[0].len());
        for (at, mark) in marks.chars().enumerate().filter(|(_, mark)| *mark != 'v') {
            let mut rest = runs[0].clone();
            let gone = WORDS[rest.remove(at)];
            let rest = lines(&rest);
            let after = examine(rest.as_bytes(), &options);
            let after = after.map_err(|_| TestCaseError::fail("the log is refused after a loss"))?;
            prop_assert!(after.missing() > found.missing(), "{} at {} of {:?}\n{}\n{}", gone, at, runs, screen, after.screen(&look));
            if mark == 'r' && !gone.contains('\x1b') {
                let text = format!("\"text\":\"{gone}\"");
                let count = |json: &str| json.matches(&text).count();
                prop_assert!(count(&after.json("log", false)) > count(&json), "{}", gone);
            }
        }
    }
}
