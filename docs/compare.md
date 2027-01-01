# Comparing with good runs: `--like`

```
nor bad.log --like good-1.log good-2.log
```

A CI job goes red, and the reason is a step that never ran. Most tools that compare logs show what is new in the bad one. This shows what is absent, and where it belonged.

It does not use the engine's kinds of line. When lines were compared by kind, or with all their numbers hidden, six tests that never ran became a single line, `case_#`. So `--like` compares the text itself and hides only what always varies.

Built in session 5: `src/like.rs`, `src/like/names.rs` and `src/screen/like.rs`. The planning session tried the method with a script, which the program has replaced. To see it: `git checkout a1ac7cc -- research/compare`.

## 1. Preparing a line

Apply these in order. The result is the line's **name**.

1. Remove colour codes and the timestamp. `gh run view --log` writes job, tab, step, tab, time: keep the job and the step. Each line is asked by itself whether it begins with a time, so that no line depends on another.
2. Replace what always varies: other full timestamps, UUIDs, hex strings of seven or more characters that contain a digit, and `0x...`. A short commit hash has seven characters, and one in 27 of them has digits only. GitHub writes some paths with every mark escaped, so `\-` counts as `-` in a UUID.
3. Remove a bracketed duration completely, with the spaces before it: `(12ms)` or `(in 3s)`. Test runners print one only when a test is slow.
4. Replace every other duration. `1m 3s` is one duration, so that a step crossing one minute does not look new.
5. Replace percentages **together with the spaces before them**, so that `[ 99%]` equals `[100%]`.
6. Replace parallel worker labels such as `[gw3]`, and squeeze runs of spaces into one.
7. Replace the last word of a line `Region: westus2`. GitHub begins its log with the place of the machine, and that changes from run to run.

8. Replace a progress bar drawn with block characters, and in a line where something else varies, count no more than three of the same mark behind one another. pytest fills its last line with `=` up to the width of a terminal, so a longer duration leaves fewer of them.

The line's **shape** is its name with every run of digits hidden.

Steps 3 and 5 look like trivia. Together they caused every false report in the first five projects. Make both of them tests.

## 2. Does this job repeat itself?

Comparing line by line only makes sense for a job that does the same thing every time, such as a build. In a service log no two days are alike.

**Ask the good runs, not the checked one.** For each pair of good runs, take the share of one run's lines that the other has too, whichever way round gives more. The two that are least alike must share **80%**.

| | Lines shared |
|---|---|
| Good runs of eight builds, any two of them | 93% to 100% |
| Quarters of seven service logs | 0% to 67% |
| Twelve Hadoop jobs | 9% to 29% |

The first version asked how much of the *checked* log was familiar. That fails when it matters most: 500 new lines from a stack trace brought a broken run down to 14%, and the comparison was dropped.

- **With one good run**, compare it with the checked log in the same way, but leave out whatever the checked log has after the last line they share.
- **Below 80%**, compare habits instead: learn the ordinary rules of [engine.md](engine.md) from the good files, keep those that would say *missing* there, and apply them to the checked file. Label everything unusual, and say so: `The good runs share only 46% of their lines, so nor compared habits, not lines.` Section 2.1 says how.
- **A log of something else.** One good run cannot tell a log of something else from a job that never repeats itself, so it compares habits then. With two or more, if the good runs do repeat each other, but the checked log shares under 20% with every one of them, say that, and stop with exit code 2. Never ask this of service logs: quarters of one and the same OpenSSH log share 0% of their lines.

Never make this a flag that users can get wrong. Line by line, service logs gave 20 to 302 false reports. One Hadoop sample passed the test and still gave 302, which is why the number of printed blocks is capped.

### 2.1 Comparing habits

The checked log and the good runs are read as one text, the checked log first. So its lines keep their numbers, and all files have the same kinds of line, and keys in the same columns. Apart from that each file stands for itself. Two programs may both begin with job 1, a job may be cut off where a file ends, and a clock does not beat from one file into the next.

- What a rule guards, and how often it fails, is counted in the good runs only. Without this, a log that lost many lines would prove that the habit does not hold.
- But a habit that fails in the checked log more often than it holds there is none of its habits, and nothing is said. Traffic changes its character: in one quarter of an SSH log a login was tried every two seconds, in the next it was not, and without this rule nor called 465 lines of the untouched log unusual. If the checked log has no line of that kind at all, it is told.
- What follows what is counted in the good runs too. A pair that only the checked log has counts once. Each rule leaves out one pair for the gap it looks at, so it must find one. Before this was done, a log that had lost half of the lines of one kind was told that nothing was unusual.
- Nothing is promised.

## 3. What the good runs require

Take each line of the first good run:

- If its name is in every good run, require the name.
- Otherwise, if its shape is in every good run, require the shape.
- Otherwise the line is optional. Forget it.

If every good run has the same count, require that count. If the counts differ, require one.

Only a line whose count can fall short is *required* on the screen and promised by `--audit`: if the good runs have a line two and three times, the loss of one copy says nothing. A promise also needs that no new line could pass for the changed form of this one (section 4, rule 2), and that the log would still count as one of the same job.

Ignore order completely. Two clean runs of the same build gave 25 to 43 false lines when order was compared, and thousands with parallel tests.

## 4. What is absent

1. A required name or shape that falls below its count is short by the difference. Take away from a shape what its names already explain.
2. **Changed, not missing.** A line of the checked log that no good run has may excuse *one* missing copy, if the two differ only in their numbers. A version such as `1.2.3` counts as one number. `running 36 tests` became `running 30 tests`. A new line whose shape is itself required excuses nothing, unless there are more such lines than in the good runs: of the steps `11/173` and `29/173` of a progress bar, two good runs may share one by chance.
3. A name or shape with no copy left is **gone**. Join gone lines that stand next to each other in the first good run, allowing a gap of one line. Take in a line between or behind them that is merely short, such as `##[endgroup]`.
4. Title each block with its first gone line that occurs only once in the good run. Never use a repeated line.
5. Join blocks by file: find a file name or path that is mentioned on at least three lines, all of them gone, and join the blocks where most lines mention it, if there are two or more. A test file that never ran went from 17 scattered places to one item, `tests/test_chain.py`.
6. **Stopped early.** Match the two logs copy by copy, from the front. Everything required after the last match is one block, but only if at least one of those lines is gone, not merely short.
7. Report what is left as `1 of 3 copies did not come`.
8. Print the ten largest blocks, three lines each, then `and N more places`.
9. In a missing line, print everything that section 1 replaces or removes as `{?}`, unit included: `applied 0042_ledger ({?})`. If the good runs do not agree on the numbers of a line, they are all `{?}`: `added {?} packages in {?}`.

With two or more good runs, also check each one against the others and say how often they disagree: `The good runs share 98% of their lines and differ in 3 places.` That tells the reader how much noise to expect.

One good run gives the label *unusual* and exit code 0, because a download that happened once would be listed too. Two or more give *missing* and exit code 1. A third good run brought nothing measurable.

## 5. What was measured

On 1 January 2027, sixteen public projects were built from scratch in a container, six clean runs each, with their real compilers and test runners. They use make, cmake, cargo, go, npm, pnpm, uv, Maven, composer and bundler, and most run their tests side by side. All 96 clean runs passed. 40 more runs each lack one thing on purpose. [`score/runs/`](../score/runs/SOURCES.md) says which projects, and holds the script that records them.

`cargo score --like FOLDER` takes each clean run, compares it with one, two or three others, deletes lines from it and compares again. The judge reads only what a person would: the lines with a `?` on the screen. Fifteen projects count. The sixteenth, ufo, prints a zero byte in the name of a test, and nor refuses such a file as binary.

| | 1 good run | 2 good runs | 3 good runs |
|---|---|---|---|
| Clean runs with a false report | 4 of 90 | **4 of 90** | 3 of 90 |
| A required line deleted, and shown | 3,429 of 3,462 | **8,241 of 8,241** | 3,450 of 3,450 |
| Promised beforehand, and not kept | no promise | **0 of 8,241** | 0 of 3,450 |
| 3 or 10 neighbours deleted, required lines named | 1,124 of 1,170 | **5,626 of 5,626** | 1,121 of 1,121 |
| A required line replaced by a stack trace of 5,000 lines, and shown | 89 of 90 | **270 of 270** | 90 of 90 |
| Run cut off at a quarter, half or three quarters, and called "stopped early" | 270 of 270 | **270 of 270** | 270 of 270 |
| Lines that are required, in the project with the fewest | 100% | **98.7%** | 99.1% |

With two good runs, about 100 lines of each run were deleted, spread evenly, or all if it has fewer.

In a run that was cut off, 87% of the absent lines go into the one block. In rack it is 6%, because its tests run in a new random order each time, so some of the last ones have always been there.

Real defects, two good runs:

| Defect | Result |
|---|---|
| A whole step left out, 15 projects | The step's own command line was the title of exactly one block, all 15 times |
| One test skipped or one test file left out, 23 times | Named on the screen, all 23 times |

**The four false reports.** Three are steps of a progress bar in league/csv: two good runs both drew `11/173`, and the third did not. One is commons-cli, where four Java programs wrote into one log at once and tore each other's lines apart.

**Good runs from other commits.** cobra, lz4 and mux were also built at the three commits before. The newest run, compared with the two commits before it, gave no report in any of them. hexyl was also built with an empty cache. As the only good run, that run made 57 lines look missing. With a second one, none.

**Logs downloaded from GitHub.** The six jobs of this repository's own CI, on Linux, macOS and Windows, each from six pull requests. All 3,188 required lines that were deleted were shown. 13 of the 36 clean runs gave a report. Four come from Docker, whose progress is different each time. Seven are tests that were added, renamed or removed between those commits, which is true but not a fault. Two are lines about the machine, which GitHub does not always print. So good runs should be recent ones.

**Service logs,** in which no two days are alike. Each of these logs was cut into quarters, and each quarter compared with the next two (`cargo score --habits`). In each quarter 25 lines were deleted, one at a time.

| Log | Lines | Called unusual, nothing deleted | Deleted lines noticed |
|---|---|---|---|
| PHP, PostgreSQL | 3,092 | 1 | 195 of 200 |
| Redis, git | 2,504 | 2 | 136 of 200 |
| The two examples, `auth` and `checkout` | 3,576 | 7 | 153 of 200 |
| OpenSSH | 2,000 | 73 | 76 of 100 |
| Spark | 2,000 | 25 | 48 of 100 |
| Hadoop | 2,000 | 9 | 37 of 100 |
| OpenStack, Linux, Apache, HDFS, Zookeeper | 10,000 | 32 | 25 of 500 |

Nothing is known to be missing from the recordings in the first two rows. In the examples seven lines are really missing, and nobody knows about the others. The first lines of a quarter lack what came before them, so some of these reports are true.

**Weak spots of this trial.**

- Four rules of section 1 were found on these same logs: numbers that pass a million, lines filled up to the width of a terminal, progress bars, and the region. Before the middle two were added, 5 of 84 clean runs had a false report. Expect more on projects nobody has looked at.
- All runs of a project come from one machine on one day, except those from GitHub.

**Not tested:** logs over 20 MB, and logs of GitLab, Jenkins and other CI services.

To repeat it: `sudo score/runs/record.sh /work/trial LOGS`, then `cargo score --like LOGS`. Three of the projects are in `score/runs/logs`, and `cargo test -p score` checks them each time.

The planning session had tried a script on eight projects. Its figures are in [EVIDENCE.md](EVIDENCE.md) section 2.

## 6. What already exists

Checked on 24 December 2026, and logfold again on 1 January 2027.

| Tool | What it does about absent lines |
|---|---|
| [logfold](https://github.com/AndreyKilanov/logfold) (MIT, alpha) | **The closest neighbour,** and a good one. See below |
| [log-compare](https://pkg.go.dev/github.com/TrailHuang/log-compare) (MIT) | Counts records found on one side only. Needs a configuration file |
| [CiDiff](https://arxiv.org/abs/2504.18182), [ci-log-diff](https://github.com/diffblue/ci-log-diff), [LogJuicer](https://github.com/logjuicer/logjuicer) | Point at what is new or different in the bad run |
| Plain `diff` | Between two clean runs of the same build it reported 4 to 4,428 lines |

**logfold on the same defects.** Version 0.5.1, commit `c4493ad`, on all 16 projects, with [`logfold.py`](../score/runs/logfold.py). Its `diff` folds both runs into kinds of line and lists the kinds that are new, gone or changed. Judged generously: a thing counts as named if it stands anywhere in the part about lines that are gone or fewer.

| | Nothing tuned | Tuned, 1 good run | Tuned, 3 good runs | The same, with a file of masks |
|---|---|---|---|---|
| Step left out, named | 16 of 16 | 16 of 16 | 16 of 16 | 16 of 16 |
| Test skipped, named | 2 of 12 | 11 of 12 | 11 of 12 | 12 of 12 |
| Test file left out, named | 7 of 12 | 12 of 12 | 12 of 12 | 12 of 12 |
| One line deleted, and named only then | 41 of 240 | 214 of 240 | 207 of 240 | 224 of 240 |
| Clean runs that list nothing as gone or fewer | 80 of 96 | 0 of 96 | 48 of 96 | 72 of 96 |
| Kinds listed for a clean run, on average | 1 | 581 | 192 | 85 |

*Tuned* means five options that turn off what it does to keep its output short: every line that differs in a word is a kind of its own, and no kind is too rare to mention. We chose them by looking at the results, and the masks too, which are a file of rules for durations, sizes and hashes.

- **It can name what is absent.** With the right options it named every defect, and nearly every single line. An earlier edition of this page said that one lost copy does not show. That holds only if nothing is tuned.
- **Out of the box it does not name a skipped test.** The test disappears into a kind of line that still exists. And its output is the shortest then: nothing in most clean runs.
- **It says what went, not where.** A step left out is listed as up to a thousand separate kinds, not as one block. It does not say after which line something belonged, or that a run stopped early.
- **Its check for CI fails on new kinds only,** so an absent line never turns a build red.
- **It does much that nor does not:** it shows what is new, folds stack traces, and reads many formats.

Is it enough? No. Whoever asks which step never ran needs an answer without choosing options, in one place, with an exit code. So `--like` stays. For what is new in a failed run, use logfold.

## 7. The targets of session 5, and what came of them

| Target, with two good runs | Result |
|---|---|
| Every required line is shown when it is deleted | Met: 8,241 of 8,241 |
| At least 95% of the lines are required, on every project | Met: 98.7% in zlib and fmt, more elsewhere |
| No false report in at least 57 of 60 clean runs, from ten or more projects | Met: 86 of 90, from 15 projects. That is 57.3 of 60 |
| A step left out is the title of one block in at least 9 of 10 cases | Met: 15 of 15 |

`cargo score --like` ends with exit code 1 if one of them is missed.

## 8. Traps

- **Asking the checked log whether it is familiar.** See section 2.
- **Hiding whole words that contain a digit** when looking for changed lines. It paired unrelated tests such as `test_a[x1]` and `test_b[y2]`, and hid 78 absent tests as "changed". Hide the digits only.
- **Letting one new line excuse every missing copy.** One for one.
- **Equal lines in different words.** A shape may be required although some lines of it are required by name. When a line of the shape is lost, but only the named ones are in the first good run, it must still be counted. The test on made-up runs (`a_promise_is_kept` in `tests/like.rs`) found this, and no recorded build ever showed it.
- **Good runs with a different cache.** A run that started with an empty one lists downloads that later runs skip. With one good run they look missing. `hexyl.coldcache.log` in `score/runs/logs` is such a run.
- **Good runs from the same commit** share hashes and package counts, so these look constant. Suggest good runs from different commits.
- **More good service logs do not always help.** OpenSSH got worse with five, because its traffic changes character.
