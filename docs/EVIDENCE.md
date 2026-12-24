# Evidence

What was measured during planning, how to repeat it, and what nobody has tested. All of it comes from throwaway experiments, now in [`research/`](../research/), run in a four-core Linux container on 24 December 2026. None of it is product code.

A number belongs here only if a script produced it. Later sessions replace these figures with their own.

Where a document says "first prototype", the figure comes from an earlier version that is not in the repository. It could not be measured again with the final one, or was not worth it.

## 1. The engine

The scorer deletes one line, learns what is left from nothing, and looks for a new report that names the same kind of line in the right place. It does this for every line of a file. The main table is in [engine.md](engine.md) section 14. The rest of the same runs:

| Question | Result |
|---|---|
| Were promises kept? | All of them: 5,954 on six LogHub logs, 2,775 on the two example logs, 592 on the page's record, and 15,563 on the numbered copies below |
| Does one lost line give one report, the right one? | In 1,172 of 1,193 noticed deletions on six logs, and in 623 of 628 on the two example logs |
| Can a deletion produce only a wrong report? | In 22 of 2,400 deletions |
| How often does a report also fit a line that is still there? | Tried against 20 such lines for each deletion: 0.14% in OpenSSH, 0.5% in the example login log, never elsewhere |
| Are the words right that nor claims to know? | At least one was wrong in 1.9% of the lines noticed in Spark, 0.7% in OpenSSH, 0.6% in Hadoop, and 0.2% or less elsewhere |
| Three neighbours deleted: is anything noticed? | In 62% of the gaps, five-file average. Ten neighbours: 73% |
| Whole groups: does the quick answer match a real deletion? | 674 of 677 groups on six logs, 295 of 295 on the examples |
| Whole SSH sessions in the OpenSSH log | 32 of 200 noticed, against 92% of single lines |
| A tenth of one kind of line lost at once, 38 trials | 4 noticed as missing. 24 if *unusual* counts too |
| Limit of 10, 20 or 50 guards for each ghost | 60%, 58% or 46% noticed. 33, 20 or 18 reports on 10,000 untouched lines |
| The same files with their lines shuffled | Nothing noticed, nothing reported |
| The same files with every word swapped for a made-up one | The same counts of rebuild, notice, vanish and reports, on five files |
| 2,000 random lines | Nothing reported, and every line marked as one that could vanish |
| A running number at the start of every line, eight logs | Only the first and the last line could vanish. All others noticed, and the same reports as without numbers |
| Harder numbers, 40 files: neighbours swapped, restarts, only some kinds numbered, or the number at the end | The same reports as without numbers in 37 files. In two, one missing line is reported twice. In one, small numbers that restart look like shared keys, which adds three unusual reports |
| A piece of 60, 100 or 300 lines deleted at once | Noticed in 85%, 91% and 71% of 40 tries, five-file average. On numbered copies always, in 1,280 tries, with the exact number of missing lines in 1,273 |
| A made-up heartbeat, every minute for a day | One stop of 3 hours gives one unusual report. A stop every night gives none. Half an hour of lost beats gives 30 missing lines |
| One million made-up lines, one thread | 21 seconds, 1.5 GB |

To repeat it, in `research/engine`:

```
./fetch.sh                          downloads the LogHub samples. Research use only: never commit them
python3 -I prep.py samples lines    turns them into the prototype's input
cargo build --release
./target/release/reference-engine counts lines/*.tsv
./target/release/reference-engine score lines/OpenSSH.tsv
```

`counts` prints one row per file in seconds. `score` really deletes every line and takes up to two minutes for each file. The other commands are `audit`, `broken`, `extra`, `groups`, `accidents`, `chunks`, `adds`, `visits`, `kinds` and `bench`. The comment at the top of `src/main.rs` says what each one does. `prep.py` also makes the numbered, renamed, random and heartbeat files.

## 2. Comparing with good runs

Eight public projects were built from scratch, four to six clean runs each, with their real tools. Two of the fixes that matter most, padded percentages and optional durations, were found on the first five projects. The last three were run afterwards without further changes.

| Project | Lines | Removed line noticed, one good run | Two good runs | A plain diff of two clean runs reported |
|---|---|---|---|---|
| zlib (cmake) | 163 | 96.0% | 100% | 70 lines |
| cobra (go test) | 934 | 99.8% | 100% | 52 |
| click (pytest, 4 workers) | 5,445 | 100% | 100% | 4,428 |
| express (mocha) | 1,908 | 100% | 100% | 4 |
| ripgrep (cargo) | 4,560 | 100% | 100% | 1,284 |
| hexyl (cargo) | 232 | 98.9% | 100% | 74 |
| commander.js (jest) | 1,823 | 100% | 100% | 291 |
| lz4 (make) | 251 | 92.4% | 100% | 30 |

- 450 single removals per cell. With two good runs, 126 clean checks over 42 different runs gave no false report.
- That table comes from a first script. The one in `research/compare` replaced it, and its results are in [compare.md](compare.md) section 5. It also hides short commit hashes, reads GitHub's own log format, and asks the good runs whether they repeat each other.
- The first script asked instead how much of the checked log was familiar, and gave up below 80%. With 500 lines of stack trace in a broken run, that share fell as low as 14%.
- What to compare matters most. Hiding every number and ignoring counts noticed 43% of removals on click. Keeping names and counting copies noticed 100%.
- Independent check: 629 of 630 removed lines named, 1,326 of 1,351 lines in runs of three or ten.

## 3. Tables

The main results are in [tables.md](tables.md) section 5. They come from the script in `research/tables`. The calendar gives the exact truth for the weather stations, so that result was checked twice, the second time without using any of the tool's own judgements about what should be there.

Two results come from the version before it, by reading every report:

| Ordinary public tables | With reported holes | Wrong |
|---|---|---|
| 3,239, used for tuning | 26 | About 2 clearly, 5 arguable |
| 1,843 others | 5 | None: all 5 are real grids |

In the example `sales.csv`, deleting every row of one day was noticed for 90 of 92 days, and deleting every row of one store for none of 48 (`check_groups.py`).

## 4. The page

- **Privacy.** In Chromium, a policy of `connect-src 'none'` blocked requests from the page and from a worker created from a blob. A worker loaded from an ordinary address **could still reach the network**. WebAssembly ran in both.
- **Length of the sample.** With 7 to 13 visits, one removal changed about 10% of the other marks, which looks random. With 21 it changed under 1%.
- **Whole visits.** The night has 32 visits. When every line of one visit was removed, the prototype noticed 0 of the 32. Once the visits were numbered, it noticed 31: nothing comes before the first.
- **The duel.** In 48 of 48 levels a solver could prove, one of two fixed tricks reached the best score.

`research/page` is a working sketch of the page: one night at Corrow House, 339 lines, with the prototype's own predictions. `make.sh` builds it and tests it in Chromium.

| Question | Answer |
|---|---|
| Were the marks right? | All 339, and again all 339 in the numbered copy of the night |
| What do they say? | 205 would be written back, 91 would be noticed, 43 would vanish |
| Is something missing before anyone touches it? | One line, "shelf: disc 001 put back", and nothing else |
| How many other marks change when one line goes? | 6% of them on average, and 43 marks at most. With 48 visits, 0.9% and 41. With 64 visits, 0.1% and 3 |
| Does what appears on a click equal the mark? | 678 of 678 clicks |
| How long until the missing line starts to appear? | About 0.55 s, and at once with reduced motion |
| Can it be used by keyboard alone? | Every row is reached with the arrow keys and stays in view |
| Does it fit? | No sideways scrolling at 1280, 820 and 390 pixels wide |
| How large is it? | 169 KB, 28 KB compressed, one file, no requests |

The same night was then written from twelve seeds, two copies each: 8,412 removals, no broken promise. But in three of the twelve, one line marked "would vanish" caused a report about some other line when it was removed. The page may only ship a seed where that never happens. Seed 1 is one.

## 5. Building and shipping

| Probe | Result |
|---|---|
| A toy engine as WebAssembly | 46 KB, 17 KB compressed |
| The same as one HTML file | 64 KB, 25 KB compressed. Worked from a web server and from disk |
| `ln` and `powf`, native against WebAssembly | Different bits |
| Scores as whole numbers in `u128` against exact arithmetic | 400,000 of 400,000 random cases ranked the same. At 50 million lines the largest product needs 105 of the 128 bits |
| The planned dependencies | Licences, known vulnerabilities and sources all pass; `cargo publish --dry-run` passes |
| Reading a 1 GB file into memory | About 0.4 s |

## 6. What already exists

- **[NegaLog](https://github.com/ccollicutt/negalog)** has the same aim, "find the logs that should exist but don't". Its user writes every rule. It has no learning and no audit.
- **[logfold](https://github.com/AndreyKilanov/logfold)** is the nearest neighbour of `--like`. See [compare.md](compare.md) section 6.
- **[Epok](https://dev.to/epok/silent-failures-the-bug-that-wont-page-you-52pl)** learns when each service usually logs and raises an alert when one goes quiet. It watches live services, not a file.
- Commercial log products have features for "what changed". None was found that says, for one file and with no setup, which lines are missing or which could vanish unnoticed. That is an absence of findings after several searches, not proof.
- **AbsenceBench** ([arXiv 2506.11440](https://arxiv.org/abs/2506.11440)) shows language models doing badly at spotting what was removed. Its models see both the original and the damaged text, a task plain `diff` solves. So it supports one sentence only: models are unreliable even at the easier version.

## 7. Credits

Ideas nor builds on. Items marked * were checked online during planning. The others are from memory: check them before the README quotes them.

- Finding kinds of line: Drain* (He, Zhu, Zheng and Lyu, ICWS 2017), IPLoM, Logram.
- Habits in event logs: Perracotta* (Yang, Evans, Bhardwaj, Bhat and Das, ICSE 2006), Synoptic* (Beschastnikh and others, 2011), Lou and others (USENIX ATC 2010), Texada.
- Repairing event logs: process mining, and graph-based repair* ([arXiv 2508.05145](https://arxiv.org/abs/2508.05145)).
- Judging a rule with one item left out, without fitting again: the PRESS statistic (Allen, 1974).
- Adding a half to small counts: Krichevsky and Trofimov (1981).
- Test data: LogHub* (Zhu, He, He, Liu and Lyu, ISSRE 2023), downloaded for research use and never committed.

## 8. Never tested

- Timestamps read by nor itself. The prototype was given them by a script.
- Any log outside the eight LogHub samples. The rules were chosen on six of them, and the other two gave no reports at all, so neither says how well nor does on a log it has never seen.
- Real logs longer than 2,000 lines. The million-line runs used a made-up log.
- Records that span several lines, such as stack traces.
- Numbers that count down, and silences of many steps, except in small made-up files.
- Windows, macOS, Firefox, Safari, a real phone, or a screen reader.
- Logs downloaded from GitHub Actions.
- Tables that spread a date over several columns, and totals in real files: the totals rule never fired on 5,629 public tables.
- Somebody who deletes lines cleverly, rather than at random.
- Whether people understand the screens, or enjoy the page. No person has seen either.
