# nor

`nor` is "grep for what isn't there". It learns the habits of a log or CSV file with no configuration, reports lines that should exist and do not, and says in advance which lines could vanish without it noticing. The package is `norgannon`, the command is `nor`.

## Where things are

- `docs/ROADMAP.md`: thirteen sessions, ten to version 0.1.0 and three to 0.2.0. When asked to do session N, read its "Read first" list, build it, and meet "Done when".
- `docs/DECISIONS.md`: what was decided and why. These are settled. If one turns out to be wrong, show the evidence and ask the owner before changing it.
- `docs/engine.md`, `compare.md`, `tables.md`, `command.md`, `page.md`, `scoreboard.md`, `code.md`: what to build.
- `docs/predict.md`: warnings about failures, for sessions 11 to 13 only.
- `docs/EVIDENCE.md`: what was measured, how to repeat it, and what was never tested.
- `score/`: the scoreboard. `score/results.txt` holds the latest figures, `score/files/SOURCES.md` says where each file is from.
- `score/judged/`: verdicts on cards. The cards themselves are never committed.
- `examples/`: the invented files that the screens in the documents come from, and the script that makes them.
- `score/runs/`: recorded builds for `--like`, and the script that records them.
- `web/`: the page, and the small crate that puts nor into it. `record.mjs` writes the sample, `build.mjs` asks nor about every line of it, `story.js` has its words, `own.js` and `plain.js` are for a visitor's own file. `check.mjs`, `file.mjs` and `leak.mjs` are the tests in a browser.
- `research/`: experiments from the planning session. Read them for behaviour; do not copy the code. Delete each one when a session replaces it.

## Words

- **Kind**: lines with the same fixed words, such as `job {?} started`.
- **Slot**: a part that varies. **Key**: a slot that ties lines together, such as a job number. **Group**: the lines sharing one key.
- **Rule**: a habit nor learned. A rule **guards** a line if it would speak up when that line goes missing.
- **Ghost**: a line that should be there and is not. Use this word in code and docs. The screen says "missing".
- **Sisters**: kinds that differ in one word only, such as the same line for two users.
- **Promise**: what nor says about one line before anything is deleted: rebuild, notice or vanish.

## Rules that must not break

1. **A promise is kept.** If nor says it would rebuild or notice a line, then it does, when that line is really deleted and everything is learned again. If the two disagree, the fast calculation is wrong.
2. A broken promise is worse than a missed line. When unsure, promise less: a line marked vanish may still be noticed.
3. The library reads no files and uses no network, clock, threads, floats or `unsafe`.
4. Same bytes in, same bytes out, on every machine. Never let hash map order reach the output.
5. nor never edits a file, never helps a removal look natural, sends nothing anywhere, and contains no language model.
6. Never commit LogHub data, in tests, docs or examples. Its licence allows research use only. Invent examples instead.
7. File contents are hostile. Escape control characters in the terminal; use only `textContent` on the page.
8. A number in the README must come from a command that is named beside it.
9. A new run-time dependency needs the owner's agreement.
10. A warning about a failure is a count of what happened before, never a promise. It changes neither the audit nor the exit code.

## Working

- After any engine change, run `cargo score` and put the before and after table in the commit message or pull request.
- Change the engine and the scorer, a limit or a corpus file in separate commits. Never loosen a limit to pass.
- Never bless expected output without reading the difference.
- Keep any single command to about a minute. Split longer work into parts that run side by side.
- Write for a person who has not read the code: short sentences, plain words, no jargon on screen.

## Commands

```
cargo test --workspace         all tests. For one part: -p norgannon, or -p score
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo run -- FILE              the nor command. Files to try it on are in examples/
NOR_BLESS=1 cargo test --test screens    write the expected output anew. Then read the difference
cargo score                    200 deletions in each file, and the limits
cargo score --every [FILE...]  every line deleted. Rewrites score/results.txt
cargo score --check            what CI runs: is score/results.txt still true, and does every limit hold?
cargo test -p score laws       law 1 and law 5. Prints the lists of known exceptions anew if they changed
cargo score --fetch            download LogHub into score/fetched, once for each new machine
cargo score --line FILE:N      one deletion explained
cargo score --like FOLDER      good runs: the trial of docs/compare.md section 5. score/runs/record.sh records a folder
cargo score --calendar FILE:KEY:STEP:EVERY   a real table checked against the calendar
cargo score --ordinary LIST    what nor says about many tables, for a person to read
cargo score --cards FILE...    cards for judging reports by hand, in target/cards: docs/scoreboard.md section 6
cargo score --judged VERDICTS  what the verdicts on these cards are worth, and how many real reports are right
cargo build -p page-engine --profile page --target wasm32-unknown-unknown    the engine inside the page
node web/build.mjs             the page: web/dist/index.html. Needs both: cargo build --release, and the engine above. Needs xz
node web/same.mjs              is the engine in the finished page the same as the command, byte for byte?
node web/check.mjs             the page's sample in Chromium. CI adds firefox and webkit. --pictures FOLDER saves screenshots
node web/file.mjs              a visitor's own file in the page: every state, removals, hostile files. --pictures as well
node web/leak.mjs              ten ways to send a visitor's file out of the page, with each lock open once
node web/install.mjs           installs nor with the command that the page shows, and runs it
node web/record.mjs            writes the page's sample into score/files anew, after a change to it
python3 score/large.py         four large logs: time and memory of the command, and the targets of docs/code.md section 6
node web/speed.mjs             the same for the engine of the page, on the logs that large.py made
cargo score --habits           good runs that do not repeat each other: quarters of service logs
```

After a change to `src/like` or `src/like.rs`, run `cargo score --like` on recorded builds as well.

After a change to `src/table.rs` or `src/table/`, also run `FROM=9000000 TABLES=5000 cargo test --release --lib a_promise_about -- --nocapture`, with a FROM nobody has used. It takes a minute and must say `0 broken`.

After a change to `src/` or `web/`, run `node web/build.mjs`, and then `same`, `check`, `file` and `leak`. The engine inside the page has about 1 KB left of its 200 KB, and less with some compilers: docs/code.md section 8. If it says that a mark is wrong, change the record in `web/record.mjs`, never the result; then follow docs/scoreboard.md section 5, "Written by our own scripts".

After a change to `src/` or `score/`: `cargo score --fetch` if it was never run here, commit the change, then run `cargo score --every` and commit `score/results.txt` by itself. That way each row names a commit that exists.

## Now

Sessions 1 to 9 are done. nor learns all the rules of `docs/engine.md`, and prints the whole screen of `docs/command.md`: what could vanish, what is missing and when it was due, what is only unusual, what may lie outside the file. `--like` compares a log with good runs: line by line if they repeat each other, and otherwise by their habits. `--why`, `--audit`, `--ignore`, `--json` and `--color` work with and without it. A CSV is read as a table: nor finds the grid by itself, names the missing rows, and audits every row (`docs/tables.md`). `--lines` reads it as a log. Every screen in the README and in command.md is run as a test. Every limit in `score/results.txt` holds, and `cargo score --check` fails if one no longer does. The targets of `docs/compare.md` section 7 and of `docs/tables.md` section 6 are met. The four public tables are described in `score/files/SOURCES.md`. The page shows one invented night, removes any line of it, and says what nor had promised: CI builds it from the real command, tests it in three browsers, and publishes it from `main` to <https://deluha.github.io/norgannon/>. The same page opens a visitor's own log or CSV, with the same engine as WebAssembly, in a sandboxed frame. Ten ways to send the file away are tried in three browsers and fail. One gap is left that we know of no way to close, and the page says so (`docs/page.md` section 8). The test with five people, at the end of `docs/page.md` section 9, is the owner's and has not been done. The targets for speed and memory are met without threads (`docs/code.md` section 6), and `tests/growth.rs` guards them.

In session 9 the engine was frozen and tested by others. On seven logs that nor had never seen, it noticed 47.7% of the deleted lines and kept all 3,550 promises. Of the 18 reports that it gives on five public logs, a judge found 2 right. So a promise can be relied on, and a report is a clue: the README, the page and `docs/command.md` say so, and no text may claim more. The known faults are in `docs/EVIDENCE.md` section 10.

**The engine stays frozen until the owner decides** whether those faults are repaired before 0.1.0: `docs/DECISIONS.md`, "Open, for the owner", point 4. Until then change nothing in `src/`, `Cargo.toml` or `Cargo.lock`. The frozen engine is commit `cc046297d2939cac07860cc1fc3d5132e19bb1cf` on `main`, and `git diff --stat cc046297d2939cac07860cc1fc3d5132e19bb1cf -- src Cargo.toml Cargo.lock` must print nothing.

nor is not released. Next is session 10, the release, after the owner agrees. Its version number changes `Cargo.toml` and `Cargo.lock`, and that ends the freeze for these two files.
