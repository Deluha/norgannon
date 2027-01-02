# Evidence

What was measured during planning, how to repeat it, and what nobody has tested. All of it comes from throwaway experiments, now in [`research/`](../research/), run in a four-core Linux container on 24 December 2026. None of it is product code.

A number belongs here only if a script produced it. The figures of section 1 are the prototype's. Those of the real engine are in [`score/results.txt`](../score/results.txt), and section 1.1 has what session 3 measured beside them.

Where a document says "first prototype", the figure comes from an earlier version that is not in the repository. It could not be measured again with the final one, or was not worth it.

## 1. The engine

The scorer deletes one line, learns what is left from nothing, and looks for a new report that names the same kind of line in the right place. It does this for every line of a file. The main table is in [engine.md](engine.md) section 14. The rest of the same runs:

| Question | Result |
|---|---|
| Were promises kept? | All of them: 6,035 on six LogHub logs, 4,755 on our own recordings, 2,775 on the two example logs, 590 on the page's two records, and 15,563 on the numbered copies below |
| Does one lost line give one report, the right one? | In 1,194 of 1,211 noticed deletions on six logs, and in 623 of 628 on the two example logs |
| Can a deletion produce only a wrong report? | In 7 of 2,400 deletions on six logs, and in 25 of 1,940 on our recordings, 20 of them in git's log |
| How often does a report also fit a line that is still there? | Tried against 20 such lines for each deletion: 0.14% in OpenSSH, 0.5% in the example login log, never elsewhere |
| Are the words right that nor claims to know? | At least one was wrong in 1.9% of the lines noticed in Spark, 1.2% in pip's log, 0.6% in Hadoop, 0.5% in OpenSSH, and 0.4% or less elsewhere |
| Three neighbours deleted: how many are named? | 41%, five-file average, when each report stands for one line. Something is noticed in 62% of the gaps. Ten neighbours: 28% and 73% |
| Whole groups: does the quick answer match a real deletion? | 675 of 677 groups on six logs, 295 of 295 on the examples, 109 of 110 on our recordings. One group was promised and not noticed |
| Whole SSH sessions in the OpenSSH log | 32 of 200 noticed, against 94% of single lines |
| A tenth of one kind of line lost at once, 38 trials | 4 noticed as missing. 24 if *unusual* counts too |
| Limit of 10, 20 or 50 guards for each ghost | 61%, 59% or 46% noticed. 22, 15 or 12 reports on 10,000 untouched lines |
| Were promises kept on small random logs, 80 to 500 lines? | At first not: 334 of 24,018 broken on 240 logs. After the corrections in [engine.md](engine.md) section 6, none on those, and 38 of 41,719 on 520 new ones, all in 7 logs (`small.py small 300 340`, then `laws`) |
| The same files with their lines shuffled | Nothing noticed, nothing reported |
| The same files with every word swapped for a made-up one | The same counts of rebuild, notice, vanish and reports, on five files |
| 2,000 random lines | Nothing reported, and every line marked as one that could vanish |
| A running number at the start of every line, eight logs | Only the first and the last line could vanish. All others noticed, and the same reports as without numbers |
| Harder numbers, 40 files: neighbours swapped, restarts, only some kinds numbered, or the number at the end | The same reports as without numbers in 37 files. In two, one missing line is reported twice. In one, small numbers that restart look like shared keys, which adds three unusual reports |
| A piece of 60, 100 or 300 lines deleted at once | Noticed in 85%, 90% and 70% of 40 tries, five-file average. On numbered copies always, in 1,280 tries, with the exact number of missing lines in 1,273 |
| A made-up heartbeat, every minute for a day | One stop of 3 hours gives one unusual report. A stop every night gives none. Half an hour of lost beats gives 30 missing lines |
| One million made-up lines, one thread | 21 seconds, 1.5 GB |

### Logs it had never seen

LogHub's samples are real, but nobody knows what is missing from them, and the rules were made while looking at them. So real programs were run in the planning container, and their complete logs kept: [`score/files/`](../score/files/). Every report on those is false, because nothing was deleted.

| Recorded | Lines | False "missing" | "Unusual" | Noticed when deleted | Promises broken |
|---|---|---|---|---|---|
| PostgreSQL 16, small orders and pgbench | 1,823 | 1 | 0 | 97.7% | 0 of 1,776 |
| Redis 7, clients that connect and leave | 825 | 2 | 0 | 76.8% | 0 of 617 |
| PHP's own web server | 1,273 | 0 | 0 | 98.9% | 0 of 1,250 |
| git, 45 small commits seen through `GIT_TRACE2` | 1,680 | 0 | 0 | 65.0% | 0 of 1,091 |
| Redis, a second server copying one that keeps restarting | 342 | 0 | 0 | 6.2% | 0 of 21 |
| pip, installing with full detail | 2,000 | 0 | 14 | 4.2% | 0 of 82 |

The table shows the finished prototype. The story behind it matters more:

1. **PostgreSQL and Redis came first**, when the prototype was thought to be finished. It broke 2 of 634 promises in Redis, and called 9 lines missing that were not, 7 and 2. The broken promises were a plain mistake. Four new checks came out of the nine false reports: [engine.md](engine.md) sections 7 and 8. So these two logs now flatter it.
2. **The other four were recorded afterwards**, and no rule against false reports was changed because of them. Naming several kinds for one gap ([engine.md](engine.md) section 9) was added after PHP's log showed the need, so its 98.9% flatters: before that it was 86.1%. No false "missing", no broken promise, 14 unusual reports in pip.
3. **A third round found the noise again.** Three more logs, recorded last and used for nothing: Java's garbage collector (2,000 lines) gave no false report. A trace of system calls (`strace`, 2,000 lines) gave 5 false "missing" and 2 unusual. The debug log of `cargo` (975 lines) gave 2 false "missing". All 1,744 promises on the three were kept. In the last two, several processes write at once or one record spans several lines. Expect false reports there.

Nine logs from one container are few, and all nine programs did made-up work. pip's log and the three of the third round are not kept: they are full of that machine's paths, or were only a test. `record.sh` makes a new one.

### To repeat it

The prototype was deleted in session 3, when the real engine had replaced it. `git checkout 0c7e78b -- research/engine` brings it back. Then, in that folder:

```
./fetch.sh                             downloads the LogHub samples. Research use only: never commit them
python3 -I prep.py samples lines       turns them into the prototype's input
python3 -I prep.py recordings lines    the same for our own recordings
cargo build --release
./target/release/reference-engine counts lines/*.tsv
./target/release/reference-engine score lines/OpenSSH.tsv
```

`counts` prints one row per file in seconds. `score` really deletes every line and takes up to two minutes for each file. The other commands are `audit`, `marks`, `broken`, `extra`, `groups`, `accidents`, `chunks`, `adds`, `visits`, `kinds` and `bench`. The comment at the top of `src/main.rs` says what each one does. `prep.py` also makes the numbered, renamed, random and heartbeat files.

### 1.1 The real engine, session 3

All the figures of the scoreboard are in [`score/results.txt`](../score/results.txt). Beside them, on 31 December 2026:

| Question | Result |
|---|---|
| Were promises kept on small logs with seeds nobody had looked at? | All but 3 of about 41,900, on 520 logs of 111,934 lines (`cargo score --every small:500-539`). Whole groups there: none broken |
| And on real logs that already lack lines? The logs of `score/files` and LogHub, cut to halves or thirds, with 1, 2, 5 or 10% of the lines taken out, or numbered and then thinned out | At first not: up to 78 of 456 promises broke in one file. After the corrections at the end of "The promise" in [engine.md](engine.md) section 6, none broke in the 13 worst of these files, with 200 to 450 deletions in each, and in 4 of them with every line deleted. Those files served to find the faults, so this flatters |
| Does nor crash or contradict itself on hostile input? | One crash and four wrong counts in about 14,000 made-up files, now fixed. The same bytes with four different orders of storing. Session 4 added law 2 to `tests/laws.rs`: hostile characters in every place, random bytes, and the slow shapes of engine.md section 13, each with a time limit. It found one more crash, where times run backwards inside a silence, now fixed |
| One million made-up lines, 94 MB, one thread | 18 seconds and 1.3 GB, with or without `--audit --json`. Since session 9 about 6 seconds and 353 MB: [code.md](code.md) section 6 |

**Promises that are still broken, found in session 4.** About 1,800 made-up logs were searched for broken promises. These were there before session 4, and are not repaired:

- *The last key that links two columns.* Two columns belong together if they share three keys. If a log has exactly three, each line that holds one of them is needed for the link, and nor does not ask for that. In one log of 134 lines, 3 of 21 promises broke this way: after the loss, nor found no habits at all. With a fourth shared key none broke.
- *The right line in the wrong place.* When several lines have the same second, or jobs take turns, nor names the lost line but puts it one gap too early or too late. That counts as broken. In the worst log, 19 of 40 did.
- *One report takes the place of another.* In a log that lacked lines already, the loss of one more turned an unusual report into a missing one, while another missing one disappeared: 2 of 153 promises.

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
- That table comes from a first script. A second one replaced it. It also hid short commit hashes, read GitHub's own log format, and asked the good runs whether they repeat each other. With two good runs it gave no false report in 126 clean checks of 42 different runs, and showed 627 of 630 deleted lines. To see it: `git checkout a1ac7cc -- research/compare`.
- Session 5 built the feature and repeated the trial on sixteen projects, with two reviews that looked for faults. Those results are in [compare.md](compare.md) section 5.
- The first script asked instead how much of the checked log was familiar, and gave up below 80%. With 500 lines of stack trace in a broken run, that share fell as low as 14%.
- What to compare matters most. Hiding every number and ignoring counts noticed 43% of removals on click. Keeping names and counting copies noticed 100%.
- Independent check: 629 of 630 removed lines named, 1,326 of 1,351 lines in runs of three or ten.

## 3. Tables

The main results are in [tables.md](tables.md) section 5, measured with the real engine. The script that came before (`git checkout c11c872 -- research/tables`) had found the same holes in all five files. The calendar gives the exact truth for the weather stations, so that result was checked twice, the second time without using any of the tool's own judgements about what should be there.

[tables.md](tables.md) section 5 also names the six collections of ordinary tables. Two results on them come from the version before it, by reading every report:

| Ordinary public tables | With reported holes | Wrong |
|---|---|---|
| 3,239, used for tuning | 26 | About 2 clearly, 5 arguable |
| 1,843 others | 5 | None: all 5 are real grids |

In the example `sales.csv`, deleting every row of one day was noticed for 90 of 92 days, and deleting every row of one store for none of 48. The real engine says the same on its screen.

## 4. The page

- **Privacy.** A policy in the page is not enough. In the planning session it stopped five of ten ways to send a line of the file away in Chromium, and let the other five through. A sandboxed frame stopped four of those, and removing WebRTC the last. `web/leak.mjs` measures each lock by itself: [page.md](page.md) section 8. It also found a gap that no lock closes. A worker loaded from an ordinary address ignored the policy altogether.
- **Length of the sample.** With 7 to 21 visits, one removal changed about a tenth of the other marks, which looks random. With 32 it changes 6%, and with 48 under 1%.
- **Whole visits.** The night has 32 visits. When every line of one visit was removed, the prototype noticed 0 of the 32. Once the visits were numbered, it noticed 31: nothing comes before the first.
- **The duel.** In 48 of 48 levels a solver could prove, one of two fixed tricks reached the best score.

**A visitor's own file, as built in session 8.** `node web/same.mjs`, `web/file.mjs` and `web/leak.mjs` repeat it.

| Question | Answer |
|---|---|
| Does the page say the same as the command? | 741 answers about 107 files, real and hostile: none differs by a byte |
| How large is it? | In session 8 257 KB compressed in all: 56.0 KB for the page and 199.5 KB for the engine |
| How long for 2,000 lines? | Missing lines and the whole audit together in 0.2 to 0.3 s in all three browsers, on the machines of CI |
| How do the ten ways out fare? | All fail in Chromium 159, Firefox 155 and WebKit 26.6, and all work once the locks are open |
| What gets out all the same? | In Chromium, a connection when the page tries to go elsewhere, and a whole request after `prerender`. In WebKit, a connection after `preconnect` and after a link to a new tab. In Firefox nothing was seen, but the hints did nothing there without locks either |

**What only other browsers showed.** In WebKit, `WebAssembly.instantiate` in a worker never answered, 3 times in 240. In Firefox, a window that came to the front scrolled the record back to an old row. Neither happened in Chromium. And Firefox loses a click if another window comes to the front between press and release. Test pages side by side did that to each other, so there each has a browser of its own.

**The page as built in session 7.** One night at Corrow House, 353 lines in two copies, with the predictions of the real engine. `node web/build.mjs` removes every line and compares; `node web/check.mjs` does the same by clicking in a browser.

| Question | Answer |
|---|---|
| Were the marks right? | All 353, and again all 353 in the numbered copy |
| What do they say? | 260 would be written back, 50 would be noticed, 43 would vanish |
| Whole visits noticed | 0 of 32, and 31 of 32 once they are numbered |
| Where does the missing line appear? | Where the line stood and with the right minute, 310 times out of 310. nor itself often names a place several lines wide; inside it, `web/about.mjs` goes by the usual distance |
| How many other marks change when one line goes? | 5.9% on average, 48 at most |
| How long until the missing line starts to appear? | About 0.58 s in Chromium, and at once with reduced motion |
| How large is it? | One file, 37 KB compressed, no other request |

**The prototype's night did not survive the real engine.** On its 339 lines, nor marked 61 as lost and noticed 16 of them all the same. Nearly all stood beside a bell that rang between two short steps of a visit, and there nor promises less than it does. So the night was rewritten, and no result was touched: bells keep clear of those steps, and the line about a disc says who heard it. Of 24 seeds, none then gave a wrong mark in either copy. But in one of them, 24 removals silenced the line that was missing before, so that night could not be used.

**The sketch before it**, one night of 339 lines with the prototype's predictions. To see it: `git checkout 540c6f7 -- research/page`.

| Question | Answer |
|---|---|
| Were the marks right? | All 339, and again all 339 in the numbered copy of the night |
| What do they say? | 205 would be written back, 90 would be noticed, 44 would vanish |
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
- **[logfold](https://github.com/AndreyKilanov/logfold)** is the nearest neighbour of `--like`. We ran it on the same defects: [compare.md](compare.md) section 6.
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
- A log from a real service at work, with nothing known to be missing. LogHub's samples are real but may lack lines, and our recordings are complete but come from made-up work. The reports on five of the samples were judged in session 9: section 10. Those on Apache's were not.
- Real logs longer than 2,000 lines. The million-line runs used a made-up log.
- Records that span several lines, such as stack traces.
- Numbers that count down, and silences of many steps, except in small made-up files.
- The page on a real phone or with a real screen reader, and Safari itself: CI runs WebKit on Linux. So the ten ways out were never tried in Safari or on a phone either. Dropping and pasting by hand: the tests make up those events.
- Logs downloaded from GitHub Actions.
- Tables that spread a date over several columns, and totals in real files: the totals rule never fired on 5,629 public tables.
- Somebody who deletes lines cleverly, rather than at random.
- Whether people understand the screens, or enjoy the page. Nobody was watched while using either.
- Warnings from whole runs, one log for each. In section 9 the jobs share one file.

## 9. Warnings

Measured on 31 December 2026 with [`research/predict/`](../research/predict/), on the full BGL and HDFS logs of LogHub. A copy on Hugging Face was used, because Zenodo refused the originals; it was not compared with them. Always learned on the first half and tested on the second.

**Signs before an error, in one log** (`signs.py`, BGL, 4.7 million lines). A rule was kept if it held five times, for the share given, and three times as often as chance.

| Alert within | Rule had held | Rules kept, spoke again | Right | By chance | Alerts warned of |
|---|---|---|---|---|---|
| 10 minutes | 20% or more | 0 | | | 0 of 474 |
| 1 hour | 20% or more | 4, 2 | 7 of 80 | 0.4% | 5 of 474 |
| 1 hour | 50% or more | 1, 0 | | | 0 of 474 |
| 6 hours | 20% or more | 28, 19 | 23 of 498 | 2% | 13 of 347 |
| 6 hours | 50% or more | 10, 2 | 17 of 32 | 19% | 9 of 347 |
| 6 hours | 80% or more | 7, 0 | | | 0 of 347 |
| 1 hour, same part of the machine | 20% or more | 18, 5 | 0 of 16 | under 0.1% | 0 of 6,904 |

**The fate of a job** (`fate.py`, HDFS, 287,531 jobs tested, 6,668 of them failed).

| Method | Right | Wrong | Before the job's last line: right, wrong |
|---|---|---|---|
| Points that known failures had reached | 6,560 | 1,614 | 3,274, 1,136 |
| Silent for longer than 99 of 100 | 1,779 | 17,346 | 665, 7,761 |
| Silent for twice that | 1,411 | 2,775 | 299, 2,595 |

Half of the early, right warnings of the first method came at least 19 minutes before the last line, a quarter within a minute of it. Whether the failure had already shown by then was not checked.

**A mistake worth keeping.** The first version learned from every job that *started* in the first half, though some ended after the test had begun. It gave 228 wrong warnings instead of 1,614, so 97% right instead of 80%.

## 10. Session 9: the frozen engine

On 2 January 2027 the engine was frozen at commit `cc046297d2939cac07860cc1fc3d5132e19bb1cf`. Two sessions that had not read it then tested it, one after the other. Nothing in it was changed afterwards.

### The unseen test

Seven programs were drawn by lot, recorded, committed, and scored once: [SOURCES.md](../score/files/SOURCES.md) says how. One that was drawn, Robot Framework, writes too many lines without a time to be scored. Ansible, the next on the list, took its place before anything was scored. The table is in the [README](../README.md#how-far-to-trust-it). The command is `cargo score --every haproxy rabbitmq unbound dovecot supervisor rclone ansible`.

- **Clearly worse than on the logs we developed against.** 47.7% of the deleted lines were noticed, and 35.0% put back. On the five public logs it is 59.0% and 44.9%, and on our own five recordings 68.7% noticed.
- **Every promise was kept,** 3,550 of them. The README had said 3,551 for a while, which was added up wrongly.
- **6 false reports in 6,550 lines,** 0.9 in 1,000: three in Unbound, two in rclone, one in Dovecot.
- **Groups:** 11.0% noticed on average.

### The judged round

The reports on five of LogHub's samples were judged by reading. The judge worked with [`scoreboard.md`](scoreboard.md) section 6. Result: [`cards-0.1.0.result.txt`](../score/judged/cards-0.1.0.result.txt). Verdicts with their reasons: [`cards-0.1.0.txt`](../score/judged/cards-0.1.0.txt).

- All 66 cards with a known answer were judged right, so the round counts.
- **2 of 18 real reports were right:** 0 of 9 *missing* and 2 of 9 *unusual*. Both are in Hadoop's log.
- It is one round with one judge, on samples that may have been cut out of longer logs. Apache, HDFS and Zookeeper were refused, because nor notices too few of their lines for a fair round.

What was wrong with the other 16:

| Mistake | Cards | Labels |
|---|---|---|
| The line stands in the place, with an address where nor expected the host name, or the other way round | 003, 009, 016, 026, 031 | 2 missing, 3 unusual |
| The event stands in the place, in the other usual form of the same message. That client gets this form every time | 017, 022 | 1 missing, 1 unusual |
| The line stands just outside the place | 039 | missing |
| The report ties the words of one client to the process of another | 020 | missing |
| The first error of a series lacks the notice that comes before each later one | 056 | missing |
| A counter skips a value only because it is rounded | 060 | missing |
| The program sometimes does without the line | 004, 018 | unusual |
| The line may lie after the end of the file | 001 | missing |
| The judge could not tell. Probably the step was over too soon to be written down | 065, 066 | 1 missing, 1 unusual |

The cards about deleted lines show the other side: each of the 33 was recognised as a real loss. So nor says the right thing when something is really gone. The trouble is what it says about a log that may have lost nothing.

### Known faults that wait

The engine is frozen. Whether these are repaired before 0.1.0 is for the owner to decide: [DECISIONS.md](DECISIONS.md), "Open, for the owner".

1. **A report on a line that stands there in another form.** The first two rows of the table above, 7 of 16 wrong reports. *Missing* means that a habit held, and not that nor looked for the same event in other words.
2. **The other mistakes in that table.**
3. **The six false reports of the unseen test.**
   - *Unbound, 3.* The answer of another server arrived, and no line says that it was passed on to the client. Nearly always there is one.
   - *rclone, 2.* A file was copied, and moved away before the next backup. So no line says that this copy is unchanged, and nor expected two such lines. A new file of the same name came later.
   - *Dovecot, 1.* The login that was called missing stands a little above the place, with three lines in between.
4. **Two forms of time are not read:** `02-Jan-2027 10:11:12` and `01/02/2027 10:11:12`. nor takes the clock alone and leaves the date in the text.
5. **The place can be vague.** In rclone's log, only 12.7% of the noticed lines were placed within 50 lines or fewer (column *close*). Between two lines about one file lies a whole backup. In the other logs in which nor noticed anything it was 74% or more.
6. **A subtraction that could overflow,** with `--like` by habits only. `is_hopeless` in `src/rules/neighbours.rs` subtracts one count from a total that should never be smaller. Overflow checks are on, so nor would stop instead of giving a wrong answer. It was reached only with lowered limits, and not in about 75,000 cases with the real ones. The likely cause: `Grouping::marks` in `src/groups.rs` goes by the edges of the joined text, and not by those of each run.
7. **Three sentences on the screen say too much.** `Nothing missing that nor can prove` sounds as if a report were proof. The heading `Missing:` and the help's `what is missing` have no word of doubt either. The page was corrected, and the command has to wait.

### The logs we developed against

From `cargo score --every`, in [`score/results.txt`](../score/results.txt). Public samples of 2,000 lines each, of 100 deleted lines:

| Log | nor puts back | nor notices, but not every word | nor never knows |
|---|---|---|---|
| OpenSSH | 65 | 28 | 6 |
| Hadoop | 67 | 13 | 20 |
| Spark | 36 | 15 | 49 |
| OpenStack | 31 | 12 | 57 |
| Linux | 25 | 3 | 72 |
| Apache | 5 | 2 | 93 |
| HDFS, Zookeeper | 0 | 0 | 100 |

- **Promises.** In these logs 1 of 5,858 was broken, and in the small made-up logs 2 of 21,389.
- **False reports.** nor calls 18 lines missing in these 16,000, with nothing deleted. In our own five recordings, 5,944 lines in which nothing is missing, it called 3 lines missing.
- **Whole groups.** In the SSH log it notices 94 of 100 single lines, but only 37 of 100 whole sessions and addresses.
- **Large losses.** When a tenth of all lines of one kind went at once, nor called it missing in 7 of 37 trials, and unusual in 20 more, in the first six logs of the table.
