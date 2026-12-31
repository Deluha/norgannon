# nor

`nor` is "grep for what isn't there". It learns the habits of a log or CSV file with no configuration, reports lines that should exist and do not, and says in advance which lines could vanish without it noticing. The package is `norgannon`, the command is `nor`.

## Where things are

- `docs/ROADMAP.md`: thirteen sessions, ten to version 0.1.0 and three to 0.2.0. When asked to do session N, read its "Read first" list, build it, and meet "Done when".
- `docs/DECISIONS.md`: what was decided and why. These are settled. If one turns out to be wrong, show the evidence and ask the owner before changing it.
- `docs/engine.md`, `compare.md`, `tables.md`, `command.md`, `page.md`, `scoreboard.md`, `code.md`: what to build.
- `docs/predict.md`: warnings about failures, for sessions 11 to 13 only.
- `docs/EVIDENCE.md`: what was measured, how to repeat it, and what was never tested.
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

None yet. Session 1 creates them and lists them here.

## Now

Nothing is built. The plan is complete and session 1 is next.
