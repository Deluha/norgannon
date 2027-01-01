# Roadmap

Ten sessions from an empty repository to version 0.1.0, then three more to 0.2.0. Each one ends with something that runs.

If you own this project, read the table, and under each session *You will see* and *Your part*. The rest is for the session that does the work.

**To start a session**, open a new one on this repository and paste its prompt. The prompt is one line, because everything the session needs is in these files.

**To finish a session**, it shows you what was promised under *You will see*. It ticks its box below, and updates the "Now" paragraph in [`CLAUDE.md`](../CLAUDE.md) and the note at the top of the README. It says plainly what passed and what did not, and opens a pull request.

**Merge that pull request before the next session.** A new session starts from the `main` branch and sees nothing else.

**If a session stops half-way**, open a new one and paste: `Continue session N in docs/ROADMAP.md, then open a pull request.` Tell it the name of the branch the first one worked on.

| | Session | What you can see at the end | Needs |
|---|---|---|---|
| [x] | 1. The measuring stick | A scoreboard on which nor finds nothing and a cheat finds everything | |
| [x] | 2. Learning | nor points at its first missing line by itself | 1 |
| [x] | 3. The promise | nor says which lines it would miss, and is right | 2 |
| [ ] | 4. The screen | The real tool, on your own log | 3 |
| [ ] | 5. Good runs | Which step of a failed build never ran | 4 |
| [ ] | 6. Tables | The rows missing from a spreadsheet export | 4 |
| [ ] | 7. The page: the dare | A public address where a stranger removes a line, and nor already knew | 4 |
| [ ] | 8. The page: your own file | The same page opens your own log, and nothing leaves your browser | 7 |
| [ ] | 9. The truth check | One honest table of how good it is on logs it has never seen | 5, 6, 8 |
| [ ] | 10. Release | `cargo install norgannon` | 9 |
| [ ] | 11. The warning test | A table on which a fortune-teller fails and a cheat is caught | 10 |
| [ ] | 12. Failed runs | nor says that this run has reached a point where earlier ones failed | 11 |
| [ ] | 13. Could it have warned you? | For each kind of error, what came before it, or that nothing did. Then version 0.2.0 | 12 |

Sessions 11 to 13 were added on 31 December 2026 and change nothing in the ten before them. Sessions 5, 6 and 7 can be done in any order, one after another. The riskiest work comes first: if nor cannot learn from real logs, sessions 2 and 3 will show it before any time goes into screens and pages.

**If the engine disappoints.** Suppose session 3 misses its limits, and so does one further attempt. Then stop, and tell the owner. Do not loosen the limits. The way out is a smaller tool without the engine: good runs and tables hardly use it, and both already work in the experiments. In that case drop the engine and sessions 7, 8 and 9. Do session 4 for the screens of those two only, then sessions 5 (without service logs), 6 and 10. Ask the owner before starting 11 to 13, which need kinds of line. Begin each prompt with `The engine was dropped.`

---

## Session 1: the measuring stick

> Do session 1 in docs/ROADMAP.md, then open a pull request.

**You will see** a table that says nor notices 0% of deleted lines, and beside it a cheat that notices 100%. It proves the measuring works before there is anything to measure.

**Read first:** [code.md](code.md) sections 1 to 5, 7 and 9. [scoreboard.md](scoreboard.md) sections 1 to 5. [command.md](command.md) sections 1, 2, 8, 9 and 12.

**Build**

1. The workspace with the `norgannon` package and the `score` crate. Leave `web` until session 7, and its crate until session 8.
2. `nor FILE` reads any input in the table of code.md section 5, prints the first line of the screen (name, line count), and exits with 0 or 2. `--json` prints a complete object with no reports, and `--audit --json` marks every line `v`. `--help` and `--version` are final.
3. The scorer, its fourteen fake engines, the made-up files, the LogHub download, and `score/results.txt`. Move `research/recordings/` into `score/files/`.
4. CI on Linux, macOS and Windows.

**Done when**

- The fourteen fakes get exactly the scores in scoreboard.md section 4, and taking out any one rule of the scorer makes a fake fail.
- `cargo score` prints 0.0% noticed and 0 promises broken for the silent engine, on every file, in about a minute.
- Every row of the input table that changes the exit code or the number of lines has a test. The other rows get theirs in session 2.
- CI is green on all three systems.

**If it goes wrong:** reduce what the quick mode runs, never what `--every` runs. If CI fails only on Windows, check line endings first.

---

## Session 2: learning

> Do session 2 in docs/ROADMAP.md, then open a pull request.

**You will see** `nor` name a line that is missing from an ordinary server log, with no rule written by anyone.

**Read first:** [engine.md](engine.md) sections 1 to 6, 8 and 9. `research/engine/` for how the prototype did it.

**Build**

1. Words and slots, and timestamps in every format listed in engine.md. The prototype was handed its timestamps by a script, so this is new work.
2. Kinds of line, keys and groups.
3. The neighbour rules, with the limit of 20 and the excuse, and the checks of engine.md section 8 that ask whether a line is really missing. All of it both for speaking up and for promising. Section 9 belongs to this too, because the limit of 20 counts ghosts after merging.
4. A plain list of missing lines on the screen. The proper screen comes in session 4.
5. Law 3 in `tests/laws.rs`: the order in which equal things are stored never changes the output.

**Done when**

- Timestamps are found in at least 99% of lines in each LogHub sample that has them, read from the raw `.log` files.
- On the five LogHub files: at least 45% noticed on average, at most 2.5 lines called missing per 1,000 untouched ones. With these rules and checks alone, the prototype notices 52% and calls 1.0 in 1,000 missing. Without the checks of section 8 it would be over 4.
- Shuffled files give 0% noticed and at most 1 report.
- Two runs on the same file print the same bytes, on all three systems.

**If it goes wrong:** compare kinds of line with the prototype's (`research/engine`, command `kinds`) before touching any rule. Nearly every bad score in the experiments came from kinds that were merged, or keys that were not found.

---

## Session 3: the promise

> Do session 3 in docs/ROADMAP.md, then open a pull request.

**You will see** the claim at the heart of the project hold: nor says in advance which lines somebody could get away with deleting, then every line really is deleted, and it was right.

**Read first:** [engine.md](engine.md) from section 6 on. [scoreboard.md](scoreboard.md) sections 1 and 2.

**Build**

1. The rules of engine.md section 7: one side only, several lines in one gap, clocks and running numbers.
2. The promise for every line, and for whole groups. Use the made-up `small` logs from the first day: section 6 of engine.md lists seven ways a promise broke there and nowhere else.
3. Rebuilding the words of a missing line, with unknown words left unknown.
4. Laws 1 and 5 in `score/src/laws.rs`: a promise is kept, and other words get the same verdict.
5. When the limits pass, make `cargo score --check` fail if one of them no longer does. Until then it only prints them.

**Done when**

- Every limit in scoreboard.md section 2 passes with `cargo score --every`.
- A made-up log of one million lines is audited in at most 20 seconds. Session 9 brings that to 10.

**If it goes wrong:** run `cargo score --line FILE:N` on a broken promise and find the rule behind it. In the experiments the cause was a rule judged by its own missing line, a search that counted the missing line as one of its places, or a loss that changed more than one count. Do not raise a limit to pass. If the limits are out of reach after a second session, follow "If the engine disappoints" above.

---

## Session 4: the screen

> Do session 4 in docs/ROADMAP.md, then open a pull request.

**You will see** the finished command-line tool, on your own log. This is the first version worth showing to anyone.

**Read first:** [command.md](command.md), all of it.

**Build**

1. The full screen, `--why`, `--audit`, `--ignore`, `--lines`, `--json` and colour. Sections 5 and 6 of command.md belong to sessions 5 and 6.
2. The example files in `examples/`, made by a script with a fixed seed. Start from `research/examples/`.
3. The two labels, missing and unusual, checked with 30, 80 and 100 deletions of one kind.
4. A test for every screen in command.md except those of sections 5 and 6.
5. Law 2 in `tests/laws.rs`: no input makes nor crash, hang or print a raw control character. [engine.md](engine.md) section 13 names two shapes of file that still take too long.

**Done when**

- Those screens match exactly. Where the real engine disagrees with a number in command.md, correct command.md.
- The default screen is at most 70 lines for a file with up to eight kinds of report.
- A log containing terminal escape codes prints none of them.
- nor runs on three logs found on the machine itself, and the session shows you what it said.

**Your part**

1. Try it on a log you know well, and say where the screen confused you. On your own computer: install Rust from [rustup.rs](https://rustup.rs), then run `cargo install --git https://github.com/deluha/norgannon`, then `nor your.log`. Or attach a log to the session, if there is nothing private in it.
2. This is a good moment to reserve the name on crates.io, as version 0.0.1. Sign in there with GitHub, confirm your e-mail address, and make a token. Then, in a copy of this repository on your own computer, run `cargo login` and `cargo publish`. **Never paste the token into a chat.** Merge the pull request first, because the README is uploaded too.

---

## Session 5: good runs

> Do session 5 in docs/ROADMAP.md, then open a pull request.

**You will see** `nor bad.log --like good-1.log good-2.log` name the step that never ran.

**Read first:** [compare.md](compare.md). [command.md](command.md) sections 2 and 5. `research/compare/`, a working script with the same method.

**Build:** everything in compare.md, a committed set of small build logs we recorded ourselves, and a widened trial of at least ten projects. Run [logfold](https://github.com/AndreyKilanov/logfold) on the same defects and record what each tool names.

**Done when**

- The three targets in compare.md section 7 pass.
- The screen in command.md section 5 matches exactly.
- `[ 99%]` against `[100%]`, and a line with and without `(12ms)`, are both tests.
- The comparison with logfold is written down, whichever way it goes.

**If it goes wrong:** ship the comparison for build and test logs only, and print one honest sentence when the good runs do not repeat each other.

---

## Session 6: tables

> Do session 6 in docs/ROADMAP.md, then open a pull request.

**You will see** `nor sales.csv` say which store has no row for which day, without being told which column is the store.

**Read first:** [tables.md](tables.md). [command.md](command.md) sections 2 and 6. [code.md](code.md) sections 3 and 7. `research/tables/`, a working script with the same method.

**Build:** everything in tables.md, law 4 in `tests/laws.rs` (our CSV reader agrees with the `csv` crate), and the three public-domain and CC BY tables from [scoreboard.md](scoreboard.md) section 5, with their credits. The scorer judges a CSV as plain lines so far: give it the rule for tables in scoreboard.md section 1.

**Done when**

- The targets in tables.md section 6 pass.
- The screen in command.md section 6 matches exactly.
- The seasonal river gauges produce a summary, not thousands of rows.

**If it goes wrong:** drop two-column keys first, then totals rows. One key, one date and an exact answer are worth more than a clever guess.

---

## Session 7: the page, the dare

> Do session 7 in docs/ROADMAP.md, then open a pull request.

**Before you start it:** turn on GitHub Pages for this repository, under Settings, Pages, Source: GitHub Actions. And say whether you are happy with the story of Corrow House: see the end of [DECISIONS.md](DECISIONS.md).

**You will see** the page at a public address: a record, a prediction beside every line, and a line that writes itself back after you remove it.

**Read first:** [page.md](page.md) sections 1 to 4, 6, 7 and 9. Open `research/page/index.html` and use it for a minute.

**Build:** the sample record, with its marks, reasons and outcomes worked out at build time by the real engine; everything in page.md section 4; light and dark, phone and keyboard; publishing to GitHub Pages when a pull request is merged. No WebAssembly yet: the sample does not need it. No way to open a file yet: that waits for the locks of session 8.

**Done when** an automated browser test removes every line of the sample and every prediction holds, and every point in page.md section 9 that concerns the sample passes.

**If it goes wrong:** if a prediction breaks, change the sample record, never the result.

**Your part:** merge the pull request, then open the address on your phone. The session tells you what it is.

---

## Session 8: the page, your own file

> Do session 8 in docs/ROADMAP.md, then open a pull request.

**You will see** the same page open a log of your own. Nothing you open leaves your browser, and the session shows you a test that tries ten ways to send it away and fails.

**Read first:** [page.md](page.md) sections 5, 8 and 9. [code.md](code.md) section 8. `research/page/leak.mjs`.

**Build:** the engine as WebAssembly; the three locks of page.md section 8; opening, dropping and pasting a file; every state in the table; copying the report and showing the picture; the test of the ten ways out in three browsers.

**Done when** all of page.md section 9 passes except the test with five people.

**If it goes wrong:** if one of the ten ways cannot be closed in some browser, do not promise it there. Change the sentence on the page before anything else.

**Your part:** show the page to five people who have never heard of nor. Say nothing. Watch for two things: do they remove a line within 20 seconds, and can they say afterwards what the half-filled box beside a line means? Write down what each one did, and give the notes to the next session. If fewer than four of the five manage both, have the page changed before session 9.

---

## Session 9: the truth check

> Do session 9 in docs/ROADMAP.md, then open a pull request.

**You will see** one table that says how good nor is on logs it had never seen, whatever the answer.

**Read first:** [scoreboard.md](scoreboard.md) sections 6 to 9. [code.md](code.md) section 6. [command.md](command.md) sections 2, 8 and 14. [compare.md](compare.md) section 6. [EVIDENCE.md](EVIDENCE.md) section 7. [DECISIONS.md](DECISIONS.md).

**Build**

1. Reach the speed and memory targets, then freeze the engine and tag it.
2. `cargo score --cards`.
3. After the two extra sessions below: the finished README, with real output and their numbers.

**Done when** the README quotes only measured numbers, and each one can be reproduced with a command it names.

**If it goes wrong:** if the unseen logs score far below the open ones, publish that. Then decide with the owner whether to fix it before 0.1.0 or to say where nor works and where it does not.

**Your part:** the judges must not know the engine, so this session needs two more. When it says the engine is frozen, merge its pull request and open two new sessions, one after the other:

> Read docs/scoreboard.md sections 1 and 3 to 8, and nothing about the engine: not docs/engine.md, src/ or research/. Then carry out section 7, and open a pull request.

> Read docs/scoreboard.md sections 1 and 3 to 8, and nothing about the engine: not docs/engine.md, src/ or research/. Then carry out section 6, and open a pull request.

Merge both, and paste `Continue session 9 in docs/ROADMAP.md, then open a pull request.` into a last one. Then decide whether the result is good enough to release.

---

## Session 10: release

> Do session 10 in docs/ROADMAP.md, then open a pull request.

**You will see** `cargo install norgannon` work, and downloads for Linux, macOS and Windows.

**Read first:** [code.md](code.md) sections 2, 9 and 10.

**Build:** the release workflow, the third-party notices, the changelog, and the version number 0.1.0.

**Done when** each download starts on its own system in CI, and the page's install instructions are true.

**Your part:** the first upload to crates.io, if it was not done after session 4. Then the word to go.

---

## Session 11: the warning test

> Do session 11 in docs/ROADMAP.md, then open a pull request.

**You will see** a table that says how good a warning has to be, and six fake predictors that get the scores they deserve. Nothing predicts yet.

**Read first:** [predict.md](predict.md). [scoreboard.md](scoreboard.md) sections 1, 4, 5 and 9. [EVIDENCE.md](EVIDENCE.md) section 9.

**Build:** everything in predict.md section 3: the made-up files, the recorded runs, the fakes, the two rivals, and the marks.

**Done when**

- Each fake gets its score, and taking out any one rule of the test makes a fake fail.
- A third of the real runs is set aside, its hashes are committed, and nothing but the verdict of session 13 opens it.
- The marks are committed. `cargo score` and every limit of the engine are as before.

**If it goes wrong:** if there are too few failed runs, record more by planting faults in builds of our own. Do not lower the number needed.

---

## Session 12: failed runs

> Do session 12 in docs/ROADMAP.md, then open a pull request.

**You will see** `nor now.log --like good-*.log --failed bad-*.log` say that this run has reached a point where earlier ones failed, or that it cannot tell.

**Read first:** [predict.md](predict.md) sections 1 to 4. [compare.md](compare.md). [command.md](command.md) sections 2 and 5.

**Build:** predict.md section 4, with slowing down as a trial.

**Done when**

- It is scored on the open runs, with both rivals beside it, and the table is in the pull request.
- Three failed runs of pure noise give no warning, whatever their number of points.
- The exit code and every screen without `--failed` are the same, byte for byte.

**If it goes wrong:** say so in [EVIDENCE.md](EVIDENCE.md) and take it out again. An honest "this does not work" finishes the session.

---

## Session 13: could it have warned you?

> Do session 13 in docs/ROADMAP.md, then open a pull request.

**You will see** `nor app.log --errors` name what came before each kind of error, or say that nothing did. Then one table with the verdict on every warning.

**Read first:** [predict.md](predict.md), all of it. [code.md](code.md) section 10.

**Build**

1. predict.md section 5, with overdue jobs as a trial.
2. The verdict: open the runs set aside in session 11, once, and score every feature on them.
3. Take out what failed. Write down what was measured, whichever way it went. Prepare 0.2.0.

**Done when** each feature has passed its marks or is gone, the README quotes only measured numbers with their commands, and 0.2.0 is ready to tag.

**If it goes wrong:** if every warning fails, `--errors` may stay as a plain history of the file, without the word *warning*, if what it prints is true. Otherwise there is no 0.2.0.

**Your part:** the word to go.

---

## After these

In rough order of value:

1. **The second copy** on the page: a corrected record whose corrections show. It uses `--like`.
2. **A GitHub Action** that runs nor on a failed job against the last good ones.
3. **Compressed logs**, including files joined from several gzip parts.
4. **Dates that are not ISO** in tables, and records that span several lines in logs.
5. **Telling a lost heartbeat from a stopped program**, by asking whether the rest of the log went on. And running numbers at the end of a line, not only at its start.
6. **Source code.** A function with a lock and no unlock is the same problem.
7. **A fair contest with a language model**: only the damaged file, same number of guesses, published even if the model wins.
8. **The duel** on the page, only if it passes the test in [page.md](page.md) section 10.
