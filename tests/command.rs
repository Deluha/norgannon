//! The nor command as docs/command.md describes it: flags, messages, JSON and exit codes.

mod common;

use std::fs;

use common::{Folder, few, good, jobs, refused};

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
    let refused_pipe = "only the file to check can be a pipe: command | nor - --like good.log";
    assert_eq!(dir.nor(&["app.log", "--like", "a", "-"]), refused(refused_pipe));
    let screen = |args: &[&str]| dir.nor(args).1;
    let expected = screen(&["app.log", "--like", "app.log", "app.log"]);
    assert!(expected.contains("compared with 2 good runs"), "{expected}");
    assert_eq!(screen(&["--like", "app.log", "app.log", "--", "app.log"]), expected);
    assert_eq!(screen(&["--like", "app.log", "app.log", "--audit", "app.log"]).lines().count(), 2);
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
    assert_eq!((0, out), (code, few("app.log  2 lines")));
    let expected = "nor: --ignore m3xf did nothing: no line of this file has that code\n\
                    nor: --ignore q7d2 did nothing: no line of this file has that code\n";
    assert_eq!(err, expected);
}

/// Job 4210 lacks its second line, and nothing else is missing.
const FOUND: &str = "app.log  239 lines, 2026-12-19 00:00:00 to 00:03:59

If any one line were deleted:
  rebuild   98%    235 lines  nor would put it back, all but the exact time
  notice     0%      0 lines  nor would know it was gone, not all it said
  vanish     2%      4 lines  nor would never know
                      2 of 59  job {?} read 7 rows
                      1 of 60  job {?} started
                      1 of 60  job {?} finished
If every line sharing one \"job {?}\" were deleted, nor would notice 100% (58 of 58 tried)

Missing: 1 line
   121  2026-12-19 00:02:00 job 4210 started
     ?  2026-12-19 {00:02:00..00:02:01} job 4210 read 7 rows
   122  2026-12-19 00:02:02 job 4210 wrote the caf\u{e9} report
        Why: 59 of 60 times, this one stands between lines like 121 and 122. [CODE]

More on one of these: nor app.log --why CODE
";

const EVIDENCE: &str = "CODE  job {?} read 7 rows

Expected after      job {?} started
Expected before     job {?} wrote the caf\u{e9} report
Same in all         the job number
Held                59 of 60 times
Delay               1 second at most
Cannot be known     the exact time

Missing: 1 line
   120  2026-12-19 00:01:59 job 4203 finished
   121  2026-12-19 00:02:00 job 4210 started
     ?  2026-12-19 {00:02:00..00:02:01} job 4210 read 7 rows
   122  2026-12-19 00:02:02 job 4210 wrote the caf\u{e9} report
   123  2026-12-19 00:02:03 job 4210 finished

If this is a false report: nor app.log --ignore CODE
";

/// The code that the last line of a screen suggests.
fn code_in(screen: &str) -> &str {
    screen.rsplit_once("--why ").unwrap().1.trim_end()
}

#[test]
fn a_missing_line() {
    let dir = folder("a_missing_line");
    dir.put("app.log", jobs(60, &[122]).join("\n") + "\n");
    let (exit, screen, err) = dir.nor(&["app.log"]);
    let code = code_in(&screen);
    assert_eq!((exit, err.as_str()), (1, ""));
    assert_eq!(screen, FOUND.replace("CODE", code));
    assert_eq!(dir.nor(&["app.log", "--why", code]), good(&EVIDENCE.replace("CODE", code)));

    // Nothing is left to report, and no line of that kind is promised any more.
    let (exit, ignored, _) = dir.nor(&["app.log", "--ignore", code]);
    assert_eq!(exit, 0);
    assert!(ignored.contains("  vanish    26%     61 lines"), "{ignored}");
    assert!(ignored.contains("\nNothing missing that nor can prove.\n61 lines could"), "{ignored}");
    assert!(ignored.ends_with(&format!("\n\nIgnored: {code} (1 line)\n")), "{ignored}");
    let (exit, marked, _) = dir.nor(&["app.log", "--audit", "--ignore", code]);
    assert_eq!(exit, 0);
    let mut of_kind = marked.lines().filter(|line| line.contains("read 7 rows")).peekable();
    assert!(of_kind.peek().is_some() && of_kind.all(|line| line.starts_with("vanish ")));
    assert!(marked.contains("rebuild "), "{marked}");
}

/// The commands that nor suggests work as they stand, whatever the file is called.
#[test]
fn suggested_commands() {
    let dir = folder("suggested_commands");
    let lines = jobs(60, &[122]).join("\n") + "\n";
    fs::create_dir(dir.0.join("my logs")).unwrap();
    dir.put("my logs/a b.log", &lines);
    let (_, out, _) = dir.nor(&["my logs/a b.log"]);
    assert!(out.starts_with("a b.log  239 lines"), "{out}");
    assert!(out.contains("\nMore on one of these: nor 'my logs/a b.log' --why "), "{out}");
    let (_, out, _) = dir.nor(&["my logs/a b.log", "--lines"]);
    assert!(out.contains("nor 'my logs/a b.log' --lines --why "), "{out}");
    let (_, out, _) = dir.pipe(lines.as_bytes(), &["-"]);
    assert!(out.contains("\nMore on one of these: ... | nor --why "), "{out}");
}

/// Typed in again as it is printed, such a name would be another one.
#[cfg(unix)]
#[test]
fn no_command_for_a_name_that_cannot_be_typed() {
    let dir = folder("no_command_for_a_name");
    dir.put("e\x1b[31m.log", jobs(60, &[122]).join("\n") + "\n");
    let (_, out, _) = dir.nor(&["e\x1b[31m.log"]);
    assert!(out.contains("\nMore on one of these: nor FILE --why "), "{out}");
}

/// Every line has a number, and the packets have one more of their own. The line before the gap would
/// have the next number after that of the last packet, but another line has it already.
#[test]
fn a_missing_line_gets_the_number_that_is_absent() {
    let dir = folder("a_missing_line_gets_the_number");
    let (mut lines, mut packet) = (Vec::new(), 500);
    for n in 1..=230 {
        if n % 9 == 8 {
            lines.push(format!("#{n} cache ok"));
        } else {
            lines.push(format!("#{n} packet #{packet} received"));
            packet += 1;
        }
    }
    let gone = lines.remove(107);
    assert_eq!(lines[106], "#107 cache ok");
    dir.put("app.log", lines.join("\n") + "\n");
    let (exit, out, _) = dir.nor(&["app.log"]);
    assert_eq!(exit, 1, "{out}");
    assert!(out.contains(&format!("\n     ?  {gone}\n")), "{gone}\n{out}");
}

/// More numbers than are listened to in each group: the first ones still are.
#[test]
fn a_wide_line_is_still_heard_in_its_group() {
    let dir = folder("a_wide_line");
    let (mut lines, mut next) = (Vec::new(), [0; 6]);
    for n in 0..300usize {
        let job = (n * n + n / 7) % 6;
        next[job] += 1;
        let sizes: Vec<String> =
            (0..26).map(|at| ((n + 3) * (at + 11) * 7919 % 97).to_string()).collect();
        let block = 10_000 * (job + 1) + next[job];
        lines.push(format!("job {} block {block} sizes {}", 5000 + 37 * job, sizes.join(" ")));
        if n % 3 == 0 {
            lines.push("all quiet".to_string());
        }
    }
    lines.remove(200);
    dir.put("app.log", lines.join("\n") + "\n");
    let (exit, out, _) = dir.nor(&["app.log"]);
    assert_eq!(exit, 1, "{out}");
    assert!(out.contains("Missing: 1 line\n"), "{out}");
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
    assert!(out.contains("\nNothing missing that nor can prove.\n\nUnusual: 4 lines\n"), "{out}");
    assert!(out.contains("\n        and 3 more like this: nor app.log --why "), "{out}");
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
    assert!(out.contains("\n\nMissing: 1 line\n"), "{out}");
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
    let (exit, out, err) = dir.nor(&["app.log", "--ignore", code]);
    assert_eq!((exit, err.as_str()), (0, ""));
    assert!(out.ends_with(&format!("\n\nIgnored: {code} (0 lines)\n")), "{out}");
}

#[test]
fn flags_that_change_nothing_yet() {
    let dir = folder("flags_that_change_nothing_yet");
    let flags = [&["--lines"][..], &["--color", "auto"], &["--color=always"], &["--color=never"]];
    for flags in flags {
        assert_eq!(dir.nor(&[flags, &["app.log"]].concat()), good(&few("app.log  2 lines")));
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
        r#"{"code":"mxp8","text":"one","lines":1,"of":1},{"code":"whmc","text":"two","lines":1,"of":1}],"groups":[]},"#,
        r#""missing":0,"reports":[],"ignored":[]"#,
    );
    assert_eq!(dir.nor(&["app.log", "--json"]), good(&format!("{start}}}\n")));
    let marks = r#","marks":"vv","held_by":[{"reasons":[],"more":0},{"reasons":[],"more":0}]"#;
    let expected = good(&format!("{start}{marks}}}\n"));
    assert_eq!(dir.nor(&["app.log", "--audit", "--json"]), expected);
    let (_, out, _) = dir.pipe(b"one\n", &["--json"]);
    assert!(out.starts_with(r#"{"schema":1,"file":"standard input","#), "{out}");
}

/// Every reason in the JSON counts the file as it stands. The bell never missed a step, so all its
/// steps held, and not all but the two beside the line that is asked about.
#[test]
fn a_reason_counts_the_file_as_it_stands() {
    let dir = folder("a_reason_counts_the_file_as_it_stands");
    let bell = |at| format!("{:02}:{:02} bell {}\n", at / 2, at % 2 * 30, 4112 + at);
    dir.put("bells.log", (0..40).map(bell).collect::<Vec<_>>().concat());
    let (_, out, _) = dir.nor(&["bells.log", "--audit", "--json"]);
    assert!(out.contains(r#""held":39,"of":39"#), "{out}");
    assert!(out.contains("come every 30 minutes, 39 times out of 39."), "{out}");
    assert!(!out.contains(r#""held":37"#), "{out}");
}

#[test]
fn the_folder_is_shown_only_in_messages() {
    let dir = folder("the_folder_is_shown_only_in_messages");
    fs::create_dir(dir.0.join("logs")).unwrap();
    dir.put("logs/app.log", "one\n");
    dir.put("logs/empty.log", "");
    assert_eq!(dir.nor(&["logs/app.log"]), good(&few("app.log  1 line")));
    let (_, out, _) = dir.nor(&["logs/app.log", "--json"]);
    assert!(out.starts_with(r#"{"schema":1,"file":"app.log","#), "{out}");
    assert_eq!(dir.nor(&["logs/empty.log"]), refused("logs/empty.log is empty"));
}

#[test]
fn a_name_that_starts_with_a_dash() {
    let dir = folder("a_name_that_starts_with_a_dash");
    dir.put("-x.log", "one\n");
    assert_eq!(dir.nor(&["--", "-x.log"]), good(&few("-x.log  1 line")));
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
    assert_eq!(dir.nor(&["a\n\u{1b}[2J\"b"]), good(&few("a\\x0a\\x1b[2J\"b  1 line")));
    let (_, out, _) = dir.nor(&["a\n\u{1b}[2J\"b", "--json"]);
    assert!(out.starts_with(r#"{"schema":1,"file":"a\u000a\u001b[2J\"b","#), "{out}");

    let name = OsStr::from_bytes(b"caf\xe9.log");
    dir.put(name, "one\n");
    assert_eq!(dir.nor(&[name]), good(&few("caf\\xe9.log  1 line")));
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
    assert!(out.contains("lines like 200 come every minute, 398 times out of 399."), "{out}");

    dir.put("stops.log", beats(&[(100, 630), (200, 600), (250, 750), (300, 1530)]));
    let (code, out, _) = dir.nor(&["stops.log"]);
    assert_eq!(code, 0);
    assert!(out.contains("\nNothing missing that nor can prove.\n10 lines could"), "{out}");

    dir.put("once.log", beats(&[(200, 630)]));
    let (code, out, _) = dir.nor(&["once.log", "--json"]);
    assert_eq!(code, 0);
    assert!(out.contains(r#""label":"unusual""#) && out.contains(r#""silent_ms":630000"#), "{out}");
    let (_, out, _) = dir.nor(&["once.log"]);
    let expected = "\n\nUnusual: 1 silence
   200  2026-12-19 03:20:00 alive
     ?  2026-12-19 {03:20:00..03:30:30} alive   (silent for 11 minutes)
   201  2026-12-19 03:30:30 alive
        Why: lines like 200 come every minute, 398 times out of 399.
        Nothing else was written meanwhile, so the program may have been stopped. [";
    assert!(out.contains(expected), "{out}");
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

/// The example log without so many of its 845 `finished` lines, spread evenly.
fn without_endings(count: usize) -> String {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/checkout.log");
    let text = fs::read_to_string(path).unwrap();
    let all = text.matches(" finished in ").count();
    assert_eq!(all, 845);
    let mut seen = 0;
    let stays = |line: &&str| {
        let is_one = line.contains(" finished in ");
        seen += usize::from(is_one);
        // True for `count` of them.
        let removed = |seen: usize| (seen * count + all / 2) / all;
        !(is_one && removed(seen) > removed(seen - 1))
    };
    text.lines().filter(stays).map(|line| format!("{line}\n")).collect()
}

/// The larger an incident, the more it looks like a choice.
#[test]
fn thirty_are_missing_eighty_unusual_and_a_hundred_say_nothing() {
    let dir = folder("thirty_are_missing");
    let title = |count: usize| {
        dir.put("app.log", without_endings(count));
        // The four readings of the gauge are missing in any case, and not counted here.
        let (code, out, _) = dir.nor(&["app.log", "--ignore", "qmm6"]);
        let titles = ["Missing: ", "Unusual: ", "Nothing missing"];
        let mut of_kind = out.lines().filter(|x| titles.iter().any(|title| x.starts_with(title)));
        let first = of_kind.next().unwrap().to_string();
        (code, first, of_kind.next().map(String::from))
    };
    let nothing = || "Nothing missing that nor can prove.".to_string();
    // Job 9128 never had its ending.
    assert_eq!(title(30), (1, "Missing: 31 lines".into(), None));
    assert_eq!(title(80), (0, nothing(), Some("Unusual: 81 lines".into())));
    assert_eq!(title(100), (0, nothing(), None));
}

/// Jobs of so many sorts. Each does other things and now and then leaves one out, which one that is
/// depends on the sort.
fn many_habits(sorts: usize) -> String {
    let letters = |sort: usize| {
        ["alpha", "bravo", "copper", "delta", "echo", "fox", "golf", "hotel", "india", "juno"]
            [sort % 10]
            .to_string()
            + ["", "-two", "-three", "-four"][sort / 10]
    };
    let mut lines = Vec::new();
    for round in 0..120 {
        for sort in 0..sorts {
            let (number, name) = (10_000 + 7 * (round * sorts + sort) + round % 3, letters(sort));
            // Every second sort does so nine times more, and is only unusual.
            let is_short = round == 60 || sort % 2 == 1 && round % 12 == 7;
            lines.push(format!("{name} {number} begins"));
            lines.push(format!("{name} {number} loads its {name} page"));
            if !is_short {
                lines.push(format!("{name} {number} stores its {name} page"));
            }
            lines.push(format!("{name} {number} ends its {name} work"));
        }
    }
    lines.join("\n") + "\n"
}

/// At most 70 lines for up to eight kinds of report, and at most a few more for any number.
#[test]
fn the_screen_stays_short() {
    let dir = folder("the_screen_stays_short");
    for sorts in [1, 2, 7, 8, 9, 40] {
        dir.put("app.log", many_habits(sorts));
        let (_, out, _) = dir.nor(&["app.log"]);
        let (height, blocks) = (out.lines().count(), out.matches("\n        Why: ").count());
        assert!(height <= 70 + if sorts > 8 { 30 } else { 0 }, "{sorts}: {height}\n{out}");
        assert!((1..=8).contains(&blocks), "{out}");
        let (_, json, _) = dir.nor(&["app.log", "--json"]);
        let codes: Vec<&str> = json
            .split(r#""label":""#)
            .skip(1)
            .filter(|report| !report.starts_with("edge"))
            .map(|report| report.split('"').nth(4).unwrap())
            .collect();
        assert_eq!(codes.len(), sorts, "{out}");
        if sorts <= 20 {
            // Every code is on the screen.
            let is_there = |code: &&&str| {
                out.contains(&format!("[{code}]")) || out.contains(&format!("\n  {code}  "))
            };
            assert_eq!(codes.iter().filter(is_there).count(), sorts, "{out}");
        } else {
            assert!(out.contains("more kinds. To see them all: nor app.log --json\n"), "{out}");
        }
    }
}

#[test]
fn colour() {
    let dir = folder("colour");
    dir.put("app.log", jobs(60, &[122]).join("\n") + "\n");
    let plain = dir.nor(&["app.log"]).1;
    assert!(!plain.contains('\x1b'));
    assert_eq!(dir.nor(&["app.log", "--color", "never"]).1, plain);
    let (_, out, _) = dir.nor(&["app.log", "--color", "always"]);
    let parts = [
        "\n  \x1b[31mvanish\x1b[0m     2%      4 lines  nor would never know\n",
        "\n\x1b[2m   121  \x1b[0m2026-12-19 00:02:00 job 4210 started\n",
        "\n\x1b[33m     ?  2026-12-19 {00:02:00..00:02:01} job 4210 read 7 rows\x1b[0m\n",
        "\n        \x1b[2mWhy:\x1b[0m 59 of 60 times",
    ];
    for part in parts {
        assert!(out.contains(part), "{out:?}");
    }
    let without: String = ["\x1b[31m", "\x1b[33m", "\x1b[2m", "\x1b[0m"]
        .iter()
        .fold(out, |out, x| out.replace(x, ""));
    assert_eq!(without, plain);
    let marks = dir.nor(&["app.log", "--audit", "--color=always"]).1;
    assert!(marks.starts_with("\x1b[31mvanish \x1b[0m\x1b[2m      1  \x1b[0m2026"), "{marks:?}");
    // An explicit wish comes before the variable.
    let run = |args: &[&str]| dir.command(args).env("NO_COLOR", "1").output().unwrap().stdout;
    assert!(run(&["app.log", "--color=always"]).contains(&0x1b));
    assert!(!run(&["app.log"]).contains(&0x1b));
}

/// What a log does to a terminal, it must not do through nor: not on the screen, in the evidence,
/// in the list of all lines or in the JSON.
#[test]
fn a_log_full_of_escape_codes() {
    let dir = folder("a_log_full_of_escape_codes");
    let hostile = |line: String| {
        line.replace("job ", "\x1b]0;title\x07job\u{202e} \x1b[2J")
            .replace("read", "\x1b[31mread\x1b[0m\x08")
            .replace("started", "\u{9b}2Jstarted\r")
    };
    let lines: Vec<String> = jobs(60, &[122]).into_iter().map(hostile).collect();
    dir.put("app.log", lines.join("\n") + "\n");
    let screen = dir.nor(&["app.log"]).1;
    let code = code_in(&screen);
    let outputs = [
        screen.clone(),
        dir.nor(&["app.log", "--why", code]).1,
        dir.nor(&["app.log", "--audit"]).1,
        dir.nor(&["app.log", "--audit", "--json"]).1,
    ];
    for out in outputs {
        let is_bad = |c: char| c.is_control() && c != '\n' || c == '\u{202e}';
        assert!(!out.contains(is_bad), "{out:?}");
        assert!(out.contains("title"), "{out:?}");
    }
    assert!(screen.contains("     ?  2026-12-19 {00:02:00..00:02:01} \\x1b]0;title"), "{screen}");
}

/// Brackets around the time, or words before it, stay where they are.
#[test]
fn the_time_stands_where_the_file_writes_it() {
    let dir = folder("the_time_stands_where_the_file_writes_it");
    let shown = |form: fn(&str, &str) -> String| {
        let line = |line: String| {
            let (time, text) = line.split_at(20);
            form(time.trim_end(), text)
        };
        let lines: Vec<String> = jobs(60, &[122]).into_iter().map(line).collect();
        dir.put("app.log", lines.join("\n") + "\n");
        let out = dir.nor(&["app.log"]).1;
        out.lines().find(|line| line.starts_with("     ?")).unwrap().to_string()
    };
    let bracketed = shown(|time, text| format!("[{time}] {text}"));
    assert_eq!(bracketed, "     ?  [2026-12-19 {00:02:00..00:02:01}] job 4210 read 7 rows");
    let behind = shown(|time, text| format!("web-server main {time} {text}"));
    assert_eq!(
        behind,
        "     ?  web-server main 2026-12-19 {00:02:00..00:02:01} job 4210 read 7 rows"
    );
}

/// A long gap in the running numbers is one report, and so are a few in a row.
#[test]
fn running_numbers_are_shown_from_the_first_to_the_last() {
    let dir = folder("running_numbers");
    let line = |n: usize| format!("#{n} {}", ["walk", "talk", "sing", "rest"][n * 7919 % 1009 % 4]);
    let file = |gone: std::ops::Range<usize>| {
        let lines = (1000..1700).filter(|n| !gone.contains(n)).map(line);
        lines.collect::<Vec<_>>().join("\n") + "\n"
    };
    dir.put("app.log", file(1234..1534));
    let (code, out, _) = dir.nor(&["app.log"]);
    assert_eq!(code, 1);
    assert!(out.contains("\n     ?  #1234 to #1533 {?}   (300 lines)\n"), "{out}");
    assert!(!out.contains("Start each line with"), "{out}");
    dir.put("app.log", file(1234..1238));
    let out = dir.nor(&["app.log"]).1;
    assert!(out.contains("\n     ?  #1234 to #1237 {?}   (4 lines)\n"), "{out}");
}

/// `(time in seconds, text)`, written in the order of the times.
fn timed(mut events: Vec<(f64, String)>) -> String {
    events.sort_by(|x, y| x.0.total_cmp(&y.0));
    let line = |(at, text): (f64, String)| {
        let ms = (at * 1000.0).round() as u64;
        let (hour, minute, second) = (ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60);
        format!("2026-12-19 {hour:02}:{minute:02}:{second:02}.{:03} {text}\n", ms % 1000)
    };
    events.into_iter().map(line).collect()
}

/// Sixty sessions, 70 seconds apart. Session 10 is short and lacks its second line, and session 40
/// lacks the first two.
#[test]
fn the_time_is_not_taken_from_a_pair_that_the_rule_never_saw() {
    let dir = folder("the_time_is_not_taken_from_a_pair");
    let mut events = Vec::new();
    for n in 0..60usize {
        let start = (70 * n + n * n * 37 % 23) as f64;
        let end = if n == 10 { 2.0 } else { 20.0 + (n * 7 % 40) as f64 };
        for (step, (after, text)) in
            [(0.0, "accepted"), (0.3, "opened"), (end, "closed")].into_iter().enumerate()
        {
            if !(n == 10 && step == 1 || n == 40 && step < 2) {
                events.push((start + after, format!("sshd[{}]: {text}", 20_000 + 3 * n)));
            }
        }
    }
    dir.put("app.log", timed(events));
    let out = dir.nor(&["app.log"]).1;
    // Session 40 began at 2,800 seconds and 21 more.
    let line = out.lines().find(|x| x.contains("?  ") && x.contains("sshd[20120]: accepted"));
    let (_, times) = line.unwrap().split_once('{').unwrap();
    assert!(&times[..8] <= "00:47:01" && &times[10..18] >= "00:47:01", "{out}");
}

/// Two users have sessions of their own, and both are counted in one sentence.
#[test]
fn groupings_with_one_name_are_counted_together() {
    let dir = folder("groupings_with_one_name");
    let mut events = Vec::new();
    for n in 0..150usize {
        let user = if n % 2 == 0 { "ann" } else { "bob" };
        for (step, text) in ["accepted key for", "opened for", "closed for"].iter().enumerate() {
            let at = 20.0 * n as f64 + step as f64;
            events.push((at, format!("sshd[{}]: {text} {user}", 20_000 + 3 * n + n % 3)));
        }
    }
    dir.put("app.log", timed(events));
    let out = dir.nor(&["app.log"]).1;
    assert_eq!(out.matches("If every line sharing one").count(), 1, "{out}");
    // All but the first and the last.
    assert!(out.contains(" of 148 tried)"), "{out}");
}

/// Each of two silences has its own length in the evidence, and none of them counts as a line.
#[test]
fn a_clock_that_stopped_twice() {
    let dir = folder("a_clock_that_stopped_twice");
    dir.put("app.log", beats(&[(100, 630), (250, 7230)]));
    let (code, screen, _) = dir.nor(&["app.log"]);
    assert_eq!(code, 0);
    assert!(screen.contains("\nUnusual: 2 silences\n"), "{screen}");
    let name = code_in(&screen);
    let why = dir.nor(&["app.log", "--why", name]).1;
    for out in [&screen, &why] {
        assert!(out.contains("(silent for 11 minutes)"), "{out}");
        assert!(out.contains("(silent for 2 hours)"), "{out}");
    }
    let out = dir.nor(&["app.log", "--ignore", name]).1;
    assert!(out.ends_with(&format!("\nIgnored: {name} (2 silences)\n")), "{out}");
    assert!(out.contains("Apart from what was ignored, nor found no habits"), "{out}");
}

/// CI tools often end with the code that takes the colour back.
#[test]
fn a_colour_code_behind_the_last_line() {
    let dir = folder("a_colour_code_behind_the_last_line");
    dir.put("app.log", jobs(60, &[122]).join("\n") + "\n\x1b[0m");
    let (_, out, _) = dir.nor(&["app.log"]);
    assert!(out.starts_with("app.log  240 lines") && out.contains("      5 lines  nor"), "{out}");
    let (_, marks, _) = dir.nor(&["app.log", "--audit"]);
    assert!(marks.ends_with("\nvanish     240  \\x1b[0m\n"), "{marks}");
    let (_, json, _) = dir.nor(&["app.log", "--audit", "--json"]);
    let marks = json.split(r#""marks":""#).nth(1).unwrap().split('"').next().unwrap();
    assert_eq!(marks.len(), 240);
}

/// The clock of one machine is behind that of the other. Then a delay says nothing.
#[test]
fn clocks_that_disagree() {
    let dir = folder("clocks_that_disagree");
    let mut out = String::new();
    for n in 0..60usize {
        let line = |at: usize, text: &str| {
            format!("2026-12-19 {:02}:{:02}:{:02} {text}\n", at / 3600, at / 60 % 60, at % 60)
        };
        let (at, job) = (100 + 40 * n + n * 7 % 20, 7000 + 7 * n);
        if n != 30 {
            out += &line(at, &format!("request {job} begins"));
        }
        out += &line(at - 30, &format!("request {job} works"));
        out += &line(at + 1, &format!("request {job} ends"));
    }
    dir.put("app.log", out);
    let out = dir.nor(&["app.log"]).1;
    assert!(out.contains("request 7210 begins") && !out.contains("within"), "{out}");
}

/// Words after a space that takes more than one byte, as before a colon in French.
#[test]
fn spaces_of_more_than_one_byte() {
    let dir = folder("spaces_of_more_than_one_byte");
    for space in ["\u{a0}: ", "\u{3000}", "\u{2003}x"] {
        let lines = jobs(60, &[122]).join("\n").replace("job ", &format!("travail{space}")) + "\n";
        dir.put("app.log", lines);
        let (code, out, _) = dir.nor(&["app.log"]);
        assert_eq!(code, 1, "{out}");
        assert_eq!(dir.nor(&["app.log", "--why", code_in(&out)]).0, 0);
    }
}

/// The blocks are as tall as they can be, and the last kind is only unusual.
#[test]
fn eight_tall_blocks_fit_into_seventy_lines() {
    let dir = folder("eight_tall_blocks");
    let steps = ["sent mail", "wrote page", "made backup copy"];
    let mut lines = Vec::new();
    for round in 0..180usize {
        for (sort, name) in
            ["alpha", "bravo", "copper", "delta", "echo", "fox", "golf", "hotel"].iter().enumerate()
        {
            let number = 10_000 + 71 * (8 * round + sort) + round * round % 11;
            let is_short = if sort < 7 { [60, 90].contains(&round) } else { round % 11 == 5 };
            lines.push(format!("{name} {number} started for {name}"));
            lines.push(format!("{name} {number} loaded for {name}"));
            if !is_short {
                let step = steps[(round * 7919 + sort) % 1009 % 3];
                lines.push(format!("{name} {number} {step} for {name}"));
            }
            lines.push(format!("{name} {number} finished for {name}"));
        }
    }
    dir.put("app.log", lines.join("\n") + "\n");
    let out = dir.nor(&["app.log"]).1;
    assert!(out.contains("          or ") && out.contains("One line for each"), "{out}");
    assert!(out.lines().count() <= 70, "{} lines\n{out}", out.lines().count());
}
