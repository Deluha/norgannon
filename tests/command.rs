//! The nor command as docs/command.md describes it: flags, messages, JSON and exit codes.

mod common;

use std::fs;

use common::{Folder, good, jobs, refused};

const HELP: &str = "\
nor: grep for what isn't there

Usage: nor FILE                     what is missing, and what could be
       nor FILE --like GOOD...      what good runs have and this one lacks
       command | nor                read a pipe

FILE is a log or a CSV. Use - to read a pipe together with --like.

  --like GOOD...   learn from these files instead of from FILE
  --why CODE       show all the evidence behind one report
  --ignore CODE    leave out a report you know is false (repeatable)
  --audit          print every line marked rebuild, notice or vanish
  --lines          read a CSV as plain lines, not as a table
  --json           print everything as one JSON object
  --color WHEN     auto, always or never
  -h, --help       -V, --version

Exit code: 0 nothing missing, 1 something missing, 2 nor could not do the job.
nor never changes a file and never uses the network.
";

const NONE: &[&str] = &[];

/// A folder with one ordinary file of two lines.
fn folder(test: &str) -> Folder {
    let dir = Folder::new(test);
    dir.put("app.log", "one\ntwo\n");
    dir
}

#[test]
fn help_and_version() {
    let dir = folder("help_and_version");
    for args in [&["--help"][..], &["-h"], &["app.log", "--audit", "-h"]] {
        assert_eq!(dir.nor(args), good(HELP));
    }
    let version = format!("norgannon {}\n", env!("CARGO_PKG_VERSION"));
    for flag in ["--version", "-V"] {
        assert_eq!(dir.nor(&[flag]), good(&version));
    }
}

/// A new terminal, opened without any extra crate.
#[test]
#[cfg(target_os = "linux")]
fn no_file_on_a_terminal() {
    let dir = folder("no_file_on_a_terminal");
    let terminal = fs::File::open("/dev/ptmx").unwrap();
    let output = dir.command(NONE).stdin(terminal).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout, b"");
    assert_eq!(output.stderr, HELP.as_bytes());
}

#[test]
fn files_that_cannot_be_checked() {
    let dir = folder("files_that_cannot_be_checked");
    dir.put("empty.log", "");
    fs::create_dir(dir.0.join("logs")).unwrap();
    assert_eq!(dir.nor(&["gone.log"]), refused("gone.log: no such file"));
    assert_eq!(dir.nor(&["logs/gone.log"]), refused("logs/gone.log: no such file"));
    assert_eq!(dir.nor(&["app.log/x"]), refused("app.log/x: no such file"));
    assert_eq!(dir.nor(&["empty.log"]), refused("empty.log is empty"));
    assert_eq!(dir.nor(NONE), refused("standard input is empty"));
    assert_eq!(dir.nor(&["logs"]), refused("logs is a folder. nor checks one file at a time."));
    // The same with every kind of output.
    assert_eq!(dir.nor(&["empty.log", "--json"]), refused("empty.log is empty"));
    assert_eq!(dir.nor(&["empty.log", "--audit"]), refused("empty.log is empty"));
}

#[test]
fn wrong_arguments() {
    let dir = folder("wrong_arguments");
    let cases = [
        (
            &["app.log.1", "app.log"][..],
            "one file at a time. For rotated logs: cat app.log.1 app.log | nor",
        ),
        (&["--lik"], "unknown option --lik. See nor --help"),
        (&["app.log", "-x"], "unknown option -x. See nor --help"),
        (&["app.log", "--\u{1b}[2J"], "unknown option --\\x1b[2J. See nor --help"),
        (&["app.log", "--why"], "--why needs a value. See nor --help"),
        (&["app.log", "--like"], "--like needs a value. See nor --help"),
        (&["app.log", "--json=yes"], "--json takes no value. See nor --help"),
        (&["app.log", "--color", "red"], "--color takes auto, always or never, not red"),
    ];
    for (args, message) in cases {
        assert_eq!(dir.nor(args), refused(message));
    }
}

#[test]
fn like() {
    let dir = folder("like");
    let no_file = "no file to check. Put it first: nor bad.log --like good.log";
    assert_eq!(dir.nor(&["--like", "app.log", "app.log"]), refused(no_file));
    let not_built = "--like is not built yet";
    assert_eq!(dir.nor(&["app.log", "--like", "a", "b"]), refused(not_built));
    assert_eq!(dir.nor(&["--like", "a", "b", "--json", "app.log"]), refused(not_built));
    assert_eq!(dir.nor(&["--like", "a", "--", "app.log"]), refused(not_built));
    assert_eq!(dir.nor(&["-", "--like", "a"]), refused(not_built));
}

#[test]
fn why() {
    let dir = folder("why");
    let message = "no report has the code q7d9 in this file";
    assert_eq!(dir.nor(&["app.log", "--why", "q7d9"]), refused(message));
}

#[test]
fn ignoring_a_code_that_matches_nothing() {
    let dir = folder("ignoring_a_code_that_matches_nothing");
    let (code, out, err) = dir.nor(&["app.log", "--ignore", "m3xf", "--ignore", "q7d2"]);
    assert_eq!((code, out.as_str()), (0, "app.log  2 lines\n"));
    let expected = "nor: --ignore m3xf did nothing: no line of this file has that code\n\
                    nor: --ignore q7d2 did nothing: no line of this file has that code\n";
    assert_eq!(err, expected);
}

/// Job 4210 lacks its second line, and nothing else is missing.
const FOUND: &str = "app.log  239 lines

Missing: 1 line
   121  2026-12-19 00:02:00 job 4210 started
     ?  job 4210 read 7 rows
   122  2026-12-19 00:02:02 job 4210 wrote the caf\u{e9} report
        Why: 59 of 60 times, this one stands between lines like 121 and 122. [CODE]
";

fn code_in(screen: &str) -> &str {
    let (_, code) = screen.rsplit_once('[').unwrap();
    code.trim_end().trim_end_matches(']')
}

#[test]
fn a_missing_line() {
    let dir = folder("a_missing_line");
    dir.put("app.log", jobs(60, &[122]).join("\n") + "\n");
    let (exit, screen, err) = dir.nor(&["app.log"]);
    let code = code_in(&screen);
    assert_eq!((exit, err.as_str()), (1, ""));
    assert_eq!(screen, FOUND.replace("CODE", code));

    let (exit, why, _) = dir.nor(&["app.log", "--why", code]);
    let expected = FOUND.replace("CODE", code);
    let expected =
        expected.replacen("app.log  239 lines", &format!("{code}  job 4210 read 7 rows"), 1);
    assert_eq!((exit, why), (0, expected));

    // Nothing is left to report, and no line of that kind is promised any more.
    let ignored = format!("app.log  239 lines\n\nIgnored: {code} (1 line)\n");
    assert_eq!(dir.nor(&["app.log", "--ignore", code]), good(&ignored));
    let (exit, marked, _) = dir.nor(&["app.log", "--audit", "--ignore", code]);
    assert_eq!(exit, 0);
    let mut of_kind = marked.lines().filter(|line| line.contains("read 7 rows")).peekable();
    assert!(of_kind.peek().is_some() && of_kind.all(|line| line.starts_with("vanish ")));
    assert!(marked.contains("rebuild "), "{marked}");
}

#[test]
fn an_audit_never_fails() {
    let dir = folder("an_audit_never_fails");
    dir.put("app.log", jobs(60, &[122]).join("\n") + "\n");
    assert_eq!(dir.nor(&["app.log"]).0, 1);
    assert_eq!(dir.nor(&["app.log", "--audit"]).0, 0);
}

/// A habit that held 58 times and failed 4 times may be a choice.
#[test]
fn something_unusual() {
    let dir = folder("something_unusual");
    dir.put("app.log", jobs(62, &[42, 90, 138, 186]).join("\n") + "\n");
    let (code, out, _) = dir.nor(&["app.log"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("app.log  244 lines\n\nUnusual: 4 lines\n"), "{out}");
    let (_, out, _) = dir.nor(&["app.log", "--json"]);
    assert!(out.contains(r#""missing":0,"reports":[{"label":"unusual""#), "{out}");
}

/// Ninety jobs with one of three steps in the middle. That of job 30 is missing.
fn jobs_with_a_choice(number: impl Fn(usize) -> usize) -> String {
    let steps = ["sent mail", "wrote page", "made backup copy"];
    let job = |job: usize| {
        let number = number(job);
        ["started", steps[job % 3], "finished"].map(|step| format!("job {number} {step}"))
    };
    let mut lines: Vec<String> = (0..90).flat_map(job).collect();
    lines.remove(91);
    lines.join("\n") + "\n"
}

/// Any of three lines may stand in one gap. That is one missing line, not one for each rule.
#[test]
fn several_names_for_one_line() {
    let dir = folder("several_names_for_one_line");
    dir.put("app.log", jobs_with_a_choice(|job| 4000 + 10 * job + 7 * job * job % 10));
    let (code, out, _) = dir.nor(&["app.log"]);
    assert_eq!(code, 1);
    assert!(out.starts_with("app.log  269 lines\n\nMissing: 1 line\n"), "{out}");
    assert_eq!(out.matches("\n          or job 4300 ").count(), 2, "{out}");
    assert!(out.contains("89 of 90 times"), "{out}");
    let (_, out, _) = dir.nor(&["app.log", "--json"]);
    assert!(
        out.contains(r#""missing":1"#) && out.contains(r#"],"or":[{"text":"job 4300 "#),
        "{out}"
    );
}

/// If the jobs are numbered evenly, every third one sends mail, and nor knows whose turn it was.
#[test]
fn a_counter_knows_which_of_several_lines_is_missing() {
    let dir = folder("a_counter_knows");
    dir.put("app.log", jobs_with_a_choice(|job| 4000 + 7 * job));
    let (code, out, _) = dir.nor(&["app.log"]);
    assert_eq!(code, 1);
    assert!(out.contains("Missing: 1 line\n"), "{out}");
    assert!(out.contains("     ?  job 4210 sent mail\n"), "{out}");
    assert!(!out.contains("  or job"), "{out}");
}

/// What came instead of the missing line may be named in the report too. It must not count as a
/// time when the line was there.
#[test]
fn what_came_instead_is_not_counted_as_the_missing_line() {
    let dir = folder("what_came_instead");
    // One letter for each job. `a` and `b` run and stop for ann or for ben, `x` and `y` run for one
    // and stop for the other, `A` and `B` are resumed and only stop. `G` lacks its third line.
    let jobs = "bAbbbAxayBabxBybyAxxyBaaxAxybAGxyByyaAbaaAxyxBbyyByayAybaAaa";
    let mut lines = Vec::new();
    for (at, job) in jobs.chars().enumerate() {
        let mut push = |step: String| lines.push(format!("job-{} {step}", 1000 + 7 * at));
        push(if "AB".contains(job) { "resume" } else { "begin" }.into());
        push("open".into());
        if !"ABG".contains(job) {
            push(format!("run for {}", if "ax".contains(job) { "ann" } else { "ben" }));
        }
        push(format!("stop for {}", if "ayA".contains(job) { "ann" } else { "ben" }));
    }
    dir.put("app.log", lines.join("\n") + "\n");
    let out = dir.nor(&["app.log"]).1;
    assert!(out.contains("this one came 44 times, and one like 115 came once."), "{out}");
}

/// Times may run backwards, but `time` is always the earliest and the latest.
#[test]
fn the_earliest_time_comes_first() {
    let dir = folder("the_earliest_time_comes_first");
    let mut lines = jobs(60, &[122]);
    lines[121] = lines[121].replace("00:02:02", "00:01:57");
    dir.put("app.log", lines.join("\n") + "\n");
    let (_, out, _) = dir.nor(&["app.log", "--json"]);
    let expected = r#""time":["2026-12-19 00:01:57","2026-12-19 00:02:00"]"#;
    assert!(out.contains(expected), "{out}");
}

/// The code of a kind is made from its words, so it is the same in another file.
#[test]
fn a_code_stays_the_same() {
    let dir = folder("a_code_stays_the_same");
    let code = |count: usize| {
        dir.put("app.log", jobs(count, &[122]).join("\n") + "\n");
        code_in(&dir.nor(&["app.log"]).1).to_string()
    };
    assert_eq!(code(60), code(90));
}

/// A code that no report has, but that some line of the file has, is not worth a complaint: teams
/// keep the flag in their CI file.
#[test]
fn ignoring_what_is_not_missing_today() {
    let dir = folder("ignoring_what_is_not_missing_today");
    dir.put("app.log", jobs(60, &[122]).join("\n") + "\n");
    let screen = dir.nor(&["app.log"]).1;
    dir.put("app.log", jobs(60, &[]).join("\n") + "\n");
    let code = code_in(&screen);
    let ignored = format!("app.log  240 lines\n\nIgnored: {code} (0 lines)\n");
    assert_eq!(dir.nor(&["app.log", "--ignore", code]), good(&ignored));
}

#[test]
fn flags_that_change_nothing_yet() {
    let dir = folder("flags_that_change_nothing_yet");
    let flags = [&["--lines"][..], &["--color", "auto"], &["--color=always"], &["--color=never"]];
    for flags in flags {
        assert_eq!(dir.nor(&[flags, &["app.log"]].concat()), good("app.log  2 lines\n"));
    }
}

#[test]
fn audit() {
    let dir = folder("audit");
    let marked = "vanish       1  one\nvanish       2  two\n";
    assert_eq!(dir.nor(&["app.log", "--audit"]), good(marked));
}

#[test]
fn json() {
    let dir = folder("json");
    let start = concat!(
        r#"{"schema":1,"file":"app.log","format":"log","lines":2,"from":null,"to":null,"#,
        r#""audit":{"one_line":{"rebuild":0,"notice":0,"vanish":2},"vanish_kinds":["#,
        r#"{"code":"mxp8","text":"one","lines":1},{"code":"whmc","text":"two","lines":1}],"groups":[]},"#,
        r#""missing":0,"reports":[],"ignored":[]"#,
    );
    assert_eq!(dir.nor(&["app.log", "--json"]), good(&format!("{start}}}\n")));
    let marks = r#","marks":"vv","held_by":[{"reasons":[],"more":0},{"reasons":[],"more":0}]"#;
    let expected = good(&format!("{start}{marks}}}\n"));
    assert_eq!(dir.nor(&["app.log", "--audit", "--json"]), expected);
    let (_, out, _) = dir.pipe(b"one\n", &["--json"]);
    assert!(out.starts_with(r#"{"schema":1,"file":"standard input","#), "{out}");
}

#[test]
fn the_folder_is_shown_only_in_messages() {
    let dir = folder("the_folder_is_shown_only_in_messages");
    fs::create_dir(dir.0.join("logs")).unwrap();
    dir.put("logs/app.log", "one\n");
    dir.put("logs/empty.log", "");
    assert_eq!(dir.nor(&["logs/app.log"]), good("app.log  1 line\n"));
    let (_, out, _) = dir.nor(&["logs/app.log", "--json"]);
    assert!(out.starts_with(r#"{"schema":1,"file":"app.log","#), "{out}");
    assert_eq!(dir.nor(&["logs/empty.log"]), refused("logs/empty.log is empty"));
}

#[test]
fn a_name_that_starts_with_a_dash() {
    let dir = folder("a_name_that_starts_with_a_dash");
    dir.put("-x.log", "one\n");
    assert_eq!(dir.nor(&["--", "-x.log"]), good("-x.log  1 line\n"));
}

#[test]
fn hostile_content() {
    let dir = folder("hostile_content");
    dir.put("app.log", "\u{1b}]0;x\u{7}\tred\u{9b}31m\nabc\u{202e}def\rghi\n");
    let marked = "vanish       1  \\x1b]0;x\\x07\tred\\u{9b}31m\n\
                  vanish       2  abc\\u{202e}def\\x0dghi\n";
    assert_eq!(dir.nor(&["app.log", "--audit"]), good(marked));
}

#[test]
fn hostile_names_that_do_not_exist() {
    let dir = folder("hostile_names_that_do_not_exist");
    let message = r"a\x1b[2J\u{202e}b: no such file";
    assert_eq!(dir.nor(&["a\u{1b}[2J\u{202e}b"]), refused(message));
}

#[test]
#[cfg(target_os = "linux")]
fn hostile_names() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let dir = folder("hostile_names");
    dir.put("a\n\u{1b}[2J\"b", "one\n");
    assert_eq!(dir.nor(&["a\n\u{1b}[2J\"b"]), good("a\\x0a\\x1b[2J\"b  1 line\n"));
    let (_, out, _) = dir.nor(&["a\n\u{1b}[2J\"b", "--json"]);
    assert!(out.starts_with(r#"{"schema":1,"file":"a\u000a\u001b[2J\"b","#), "{out}");

    let name = OsStr::from_bytes(b"caf\xe9.log");
    dir.put(name, "one\n");
    assert_eq!(dir.nor(&[name]), good("caf\\xe9.log  1 line\n"));
    assert_eq!(dir.nor(&[OsStr::from_bytes(b"\xff")]), refused("\\xff: no such file"));

    dir.put("a; reboot.gz", b"\x1f\x8b");
    let message = "a; reboot.gz is compressed. Try: zcat 'a; reboot.gz' | nor";
    assert_eq!(dir.nor(&["a; reboot.gz"]), refused(message));
}

#[test]
fn a_reader_that_stops_early() {
    let dir = folder("a_reader_that_stops_early");
    // Far more than a pipe holds, so that writing must fail.
    dir.put("app.log", "a line\n".repeat(200_000));
    for flags in [&["--audit"][..], &["--audit", "--json"]] {
        let mut child = dir.command(&[&["app.log"], flags].concat()).spawn().unwrap();
        drop(child.stdout.take());
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(String::from_utf8(output.stderr).unwrap(), "");
    }
}

#[test]
#[cfg(target_os = "linux")]
fn output_that_cannot_be_written() {
    let dir = folder("output_that_cannot_be_written");
    let full = fs::File::options().write(true).open("/dev/full").unwrap();
    let output = dir.command(&["app.log"]).stdout(full).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stderr, b"nor: the output could not be written\n");
}

/// The number that runs through all lines stands between words. Then it names no line by itself, and
/// it must not be taken for a kind of line.
#[test]
fn a_running_number_between_words() {
    let dir = folder("a_running_number_between_words");
    let lines: Vec<String> = (100..160).map(|n| format!("block {n} written")).collect();
    dir.put("app.log", lines.join("\n") + "\n");
    let (code, out, _) = dir.nor(&["app.log", "--json"]);
    assert_eq!(code, 0);
    let code = out.split(r#""code":""#).nth(1).unwrap().split('"').next().unwrap();
    assert_eq!(dir.nor(&["app.log", "--ignore", code]).0, 0);
}

fn beats(gaps: &[(usize, i64)]) -> String {
    let mut out = String::new();
    let mut second = 0;
    for beat in 0..400 {
        second += gaps.iter().find(|gap| gap.0 == beat).map_or(60, |gap| gap.1);
        let (hour, minute) = (second / 3600, second / 60 % 60);
        out += &format!("2026-12-19 {hour:02}:{minute:02}:{:02} alive\n", second % 60);
    }
    out
}

/// A program that stops often comes back in step now and then. That is no row of lost lines.
#[test]
fn a_clock_with_a_habit_of_stopping() {
    let dir = folder("a_clock_with_a_habit_of_stopping");
    dir.put("lost.log", beats(&[(200, 600)]));
    let (code, out, _) = dir.nor(&["lost.log"]);
    assert_eq!(code, 1);
    assert!(out.contains("Missing: 9 lines\n"), "{out}");
    assert!(out.contains("Lines like 200 come every 60 seconds, 398 times out of 399."), "{out}");

    dir.put("stops.log", beats(&[(100, 630), (200, 600), (250, 750), (300, 1530)]));
    assert_eq!(dir.nor(&["stops.log"]), good("stops.log  400 lines\n"));

    dir.put("once.log", beats(&[(200, 630)]));
    let (code, out, _) = dir.nor(&["once.log", "--json"]);
    assert_eq!(code, 0);
    assert!(out.contains(r#""label":"unusual""#) && out.contains(r#""silent_ms":630000"#), "{out}");
}

/// A long gap in the numbers of one kind has no room for lines of another.
#[test]
fn a_long_gap_counts_its_own_lines_only() {
    let dir = folder("a_long_gap_counts_its_own_lines_only");
    let copy = |numbers: std::ops::Range<usize>| numbers.map(|n| format!("copy {n} written"));
    let mut lines: Vec<String> = copy(0..120).collect();
    for task in 0..300 {
        for step in ["opened", "checked", "closed"] {
            if task % 60 != 30 || step != "checked" {
                lines.push(format!("task {} {step}", 5000 + 7 * task + task * task % 5));
            }
        }
    }
    lines.extend(copy(180..300));
    dir.put("app.log", lines.join("\n") + "\n");
    let (code, out, _) = dir.nor(&["app.log"]);
    assert_eq!(code, 1);
    assert!(out.contains("Missing: 65 lines\n"), "{out}");
}

/// Numbers that fall back again and again are no count of all lines, whatever the steps between.
#[test]
fn no_more_lines_are_missing_than_the_file_has() {
    let dir = folder("no_more_lines_are_missing");
    let mut lines = Vec::new();
    for round in 1..200 {
        lines.push(format!("tick {}", round + 1000));
        lines.extend((100..130).map(|worker| format!("worker {worker} up")));
    }
    dir.put("app.log", lines.join("\n") + "\n");
    let (code, out, _) = dir.nor(&["app.log"]);
    assert_eq!(code, 0, "{out}");
}

/// Whoever logs in and out many times has a `logout` before each `login`, but not before the first.
#[test]
fn the_first_and_the_last_line_of_a_user() {
    let dir = folder("the_first_and_the_last_line_of_a_user");
    let mut lines = Vec::new();
    for noise in 0..40 {
        lines.push(format!("started part {noise}"));
    }
    for round in 0..30 {
        for user in 0..8 {
            if (round + user) % 7 != 0 {
                lines.push(format!("login u{}", 100 + 13 * user));
                lines.push(format!("load {}", (round * 7919 + user * 104_729) % 1000));
                lines.push(format!("logout u{}", 100 + 13 * user));
            }
        }
    }
    for noise in 0..400 {
        lines.push(format!("stopped part {}", noise * 7919 % 1000));
    }
    dir.put("app.log", lines.join("\n") + "\n");
    let (code, out, _) = dir.nor(&["app.log"]);
    assert_eq!(code, 0, "{out}");
}
