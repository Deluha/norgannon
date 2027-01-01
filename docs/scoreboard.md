# The scoreboard

One command that answers two questions: how much does nor find, and does it keep its promises? It was built in session 1, before the engine, so that the engine cannot define its own success. The code is in [`score/`](../score/), and the latest figures are in [`score/results.txt`](../score/results.txt).

## 1. How a file is scored

For every line in the file, one at a time:

1. Run nor on the untouched file. Keep its reports and the promise it makes for each line.
2. Really delete the line. Run nor again on what is left, from nothing.
3. Look only at reports that are new. Compare them with the line that was deleted.

The scorer sees two things only: the raw text, and nor's public JSON. It never sees the engine's own kinds or rules. An engine that defines its own kinds could merge everything into one and always be right.

| Word | Meaning |
|---|---|
| **Noticed** | A new report labelled **missing** fits the deleted line, and its place contains the gap. Rebuilt lines count as noticed |
| **Close** | Noticed, and that place is at most 50 lines wide |
| **Mentioned** | Like noticed, counting reports labelled unusual as well. Shown beside noticed, never instead of it |
| **Rebuilt** | Noticed, and the best fitting report has every word right except the time |
| **Wrong value** | Noticed, but the best fitting report claims a word that is wrong |
| **Promise broken** | nor marked the line rebuild or notice, and it was not noticed. The other way round is allowed: a line marked vanish may still be noticed |
| **Claim right** | Of the deleted lines marked rebuild, the share that was rebuilt |
| **First** | The deleted line is the very first report on the screen, old reports included |
| **Extra** | A new report labelled missing that does not fit the deleted line. One lost line should give one report. If there is no other new report, the line was *answered only by a wrong one* |
| **Placebo** | The same new reports, scored as if one of 20 other random lines had been deleted, place included. A vague report scores here too, so this must stay near zero |
| **False report** | A report labelled missing on a file known to be complete |

These words need exact meanings. In a trial build of the scorer, each of them could be read in two ways that gave very different scores.

- **The time.** The scorer cuts the time, and one space after it, out of every line before comparing. It has its own fixed pattern for each file and never uses nor's reader. The JSON leaves the time out of `text` and `parts` as well.
- **Fits.** Compare a report's `parts` with the whole deleted line. The fixed words must match. An unknown part matches anything, also nothing. A `value` matches any one word, and is wrong if it is a different one. The words that are right must cover at least half of the line's letters. A line without letters is fitted only by a report that knows every part and has every word right.
- **A bare number.** A report that gives only a running number fits if the deleted line begins or ends with that number, and no other line has it in the same place. Elsewhere in a line, the same number is often a port or a duration. Punctuation may stand beside it, as in `#1234`. A report with `numbers`, a long gap, fits by any number in it. Such a report never counts as rebuilt, and its first number is not a wrong word.
- **Colour codes** are cut out as well, because nor removes them before it learns.
- **Its place contains the gap.** Places count the lines of the damaged file, so first turn both ends into line numbers of the untouched file. The deleted line must then lie strictly between them. The width, for *close*, is the number of lines still standing between the two ends.
- **Equal lines.** If the line sat in a run of lines with the same text, whatever their times, any place in that run counts.
- **New.** A report is old if the untouched file has one with the same label and text, and their places overlap. Count both in the line numbers of the untouched file. Each old report excuses only one: where four readings were missing before and five are now, the fifth is new. If one old report could excuse several, it excuses one that has not moved, or else one that has moved at one end only. An old long gap in the numbers excuses a new one only if it held all of its numbers.
- **Several names.** When a report offers other kinds under `or`, it fits if any of them fits. The one that fits best speaks for the report. Such a report never counts as rebuilt, because nor did not decide.
- **Best.** Of several reports that fit, the one with the fewest wrong words, then the one with the fewest unknown parts, then the one that offers the fewest names.
- **Extra** includes a report with the right words in the wrong place. **First** means the first missing line of the first report in the JSON. A report labelled `edge` counts for nothing.
- **Every line counts,** the first and the last too. The prototype left those two out, so its figures are slightly higher.

**Tables.** For a CSV, the row's key and date replace the place, and rebuilt means the key and date are right. The scorer does this if the JSON says `csv`. It reads the rows itself, with the `csv` crate. Of nor's reading it takes only the separator, the header and the number of columns. In exact words:

- **Which lines are deleted.** Every row that stands on one line and has a cell for each column. The header, blank lines, lines at the top that begin with `#`, torn rows and rows over several lines are not counted. nor marks them all `v`.
- **Fits.** The columns in `by` are the key and the step. A report with a `by` names the row if it claims every one of these cells, each equals the row's, and no other row of the untouched file has the same. If another has, the report is vague and names neither. Its place does not matter, and it counts as close.
- **A total** has an empty `by`. It names the row if it claims at least one cell, every cell it claims equals the row's, and its place contains the row. It never counts as rebuilt, because it does not say which row it means.
- **Wrong value.** Any other cell that is claimed and differs.
- **Rebuilt.** The key and the step are right, and nothing that is claimed is wrong. If nor had marked the row rebuild, every cell must be known and right: that word promises the whole row.
- **A stretch of steps** that nobody has, with `steps` and `until`, is always unusual. It names a row if its first or its last step is the row's, and so counts for *mentioned* only. Steps in the middle are not compared.
- **New.** A report is old if the untouched file has one with the same label and the same text. Each old one excuses one. Places are not compared, since the order of rows in a table often means nothing.
- **Best.** As for a log. Of two that are equal, one with a key comes before a total.
- Cells are compared as texts, without their quotes. `12.5` is not `12.50`.

**Also reported, because one deleted line is the easy case**

- Three neighbours and ten neighbours deleted together: the share of the lines named, and the share of gaps where at least one line is named. Each report stands for one deleted line. Letting one report count for every line of its kind flatters: 36% instead of 28% for ten.
- Whole pieces of 100 and 300 lines deleted, as when a disk was full for a while: the share noticed at all.
- Every line of one group deleted: the share of groups noticed, and whether that was promised. The prototype broke 1 such promise in 1,082. `nor --audit --json` lists the lines of each group it tried and what it promised for them.
- A tenth of the lines of one kind deleted together, for every kind with at least 50 lines: the share of these accidents mentioned. The kinds are LogHub's own event labels, or the generator's. They are never nor's.

## 2. The numbers that block a change

| Gate | Limit | Prototype |
|---|---|---|
| Noticed, average of the five LogHub files | at least 54% | 59.2% |
| Rebuilt, same files | at least 41% | 45.1% |
| Lines reported *missing* on those files untouched, per 1,000 lines | at most 2.5 | 1.5 |
| The same, reported *unusual* | no limit, but always shown | 3.9 |
| Lines reported *missing* on our own recordings, where nothing is, per 1,000 lines | at most 1 | 0.5 |
| Promises broken, all files together | at most 1 in 1,000, and none in the page's sample | 0 of 14,155 |
| Promises broken in tables | none | 0 of 100, in the script that came before |
| Rows of tables that were to be rebuilt, and were not in every cell | none | 0 of 187 |
| Promises broken on the made-up `small` logs, seeds nobody has looked at | at most 1 in 1,000 | 0.9 in 1,000 |
| Noticed lines that are close, in the worst file | at least 90% | 99% |
| Noticed deletions where the right line is reported and nothing else | at least 95% | 99.2% |
| Deletions answered only by a wrong report, in the worst file | at most 8% | 5%, in git's log |
| Wrong values, of lines noticed, in the worst file | at most 3% | 1.9% |
| Claims to rebuild that are right | at least 98% | 99.6% |
| Placebo, in the worst file | at most 1% | 0.5% |
| The same files with their lines shuffled | nothing noticed, at most 1 report | 0 and 0 |
| Made-up `numbered` log | every line noticed but the first and the last, 200 random pieces of 10 to 300 lines all noticed, no report that the plain copy does not give | passes, on numbered copies of eight logs |
| Made-up `noise` log | at most 1% noticed, 0 reports labelled missing | 0 and 0 |
| The same file with a made-up vocabulary | within 2 points | no difference, five files |

Tables enter no other limit of this list, no average and no worst file. Each table whose holes are known must report exactly those: see section 5.

The five LogHub files are OpenSSH, Spark, Hadoop, OpenStack and Linux, 2,000 lines each. Apache, HDFS and Zookeeper are also run and always shown. nor finds little or nothing in them, and hiding that would be dishonest.

The limits sit a few points below the prototype, to leave room for real timestamp reading and a clean rewrite. Raise them when the real engine passes them.

## 3. Commands

```
cargo score [FILE...]          promises and untouched reports, plus 200 real deletions per file. About a minute for all
cargo score --every [FILE...]  every line really deleted. Several minutes for all, so run files side by side.
                               Rewrites their rows in score/results.txt
cargo score --check            recompute what is committed or generated, and compare it with score/results.txt.
                               Skips every row made from LogHub. Then every limit of section 2 must hold.
                               Used by CI
cargo score --fetch            download what may not be committed (section 5) into score/fetched
cargo score --line FILE:N      one deletion explained: the line, the new reports, why each counted or not
cargo score --like FOLDER      compare recorded builds with each other, with lines deleted: compare.md section 5
cargo score --habits           the same for quarters of service logs
cargo score --calendar FILE:KEY:STEP:EVERY [...]
                               a real table checked against the calendar (below)
cargo score --ordinary LIST    what nor says about many tables, to be read by a person (below)
cargo score --cards FILE...    cards for judging real reports by hand (section 6). Not built yet: session 9
```

`FILE` is a name from the scoreboard, the path of any log, or `small:300-340` for small logs with seeds nobody has looked at. `--line small/chain-3:17` names one line of one small log. `small-tables:300-340` and `--line shops/plain-2:17` do the same for tables.

**`--calendar`.** KEY and STEP are names of columns, and KEY may be empty for a file with one row for each step: `--calendar hour.csv:hr:dteday:1 temperatures.csv::date:1`. A step is an ISO date, a date with a time, a month or a whole number. EVERY is the true distance between two steps, counted in days, seconds, months or plain numbers. Every step between a key's first and last row that has no row is a true hole. The command

1. compares these with the rows nor calls missing, for the keys that are at least 90% full,
2. deletes 300 rows together, or 5% if that is fewer, from keys that are at least 95% full, and counts what is reported and what of it is false,
3. deletes up to 200 rows one at a time that nor promises to notice, and 40 that it says would vanish.

It ends with exit code 1 if a reported hole is none, if a true hole of a key that is 90% full is not reported, if a report is false after the 300, or if a promise breaks. How many of the 300 are reported is only printed: the limits of nor are cliffs.

**`--ordinary`.** LIST is a text file with a path on each line. For each table with something missing or unusual it prints the path, the grid, the counts and the first six missing rows. At its end it says how many files were read as a table, had a grid, had missing rows and had something unusual. A file that nor refuses is named, and the work goes on. Exit code 1 means that nor's JSON contradicted itself somewhere.

Without the downloaded files, `cargo score` runs the others and says which it left out.

Never sample when quoting a number. Samples of 120 lines vary by about four points either way, which is how the first pitch came to say 77% for a file whose full count was 68%.

`score/results.txt` is committed. It holds one row per file, the averages, the worst file, every limit of section 2 with what was measured, and for each row the commit that produced it. A `+` behind the commit means there were changes on top of it. Nobody types a number into it by hand: the bare counts are at its end, everything above is worked out from them, and `--check` does that again.

Both tables have a column for *the cheat*, the Oracle of section 4: how often it notices what was deleted. For single lines it must read 100%. If the scorer turns down one of those answers, the command stops, because then no other figure can be trusted. For several lines at once it may be slightly less: where the same lines stand twice in a file, down to the last byte, nobody can say which ones went. Tables have a block of their own below the logs, without the columns that say nothing about them. In all blocks, *false* counts false reports, *alone* is the share of noticed lines with nothing extra beside them, and *best* is the share that any engine could notice, where the generator knows it.

A limit that is not met is printed as `FAILS`. `cargo score --check` names each of them and ends with exit code 1, and that stops CI. The limits are judged by the committed counts, so those about LogHub are judged as well, though CI cannot measure them again. A limit with nothing to judge does not hold either: an engine that promises nothing breaks no promise.

## 4. Testing the scorer itself

Fourteen fake engines must get the scores they deserve:

| Fake | What it does | Must score |
|---|---|---|
| Silent | Reports nothing, promises nothing | 0% noticed, 0 promises broken |
| Oracle | Secretly knows the original | 100% noticed, 100% rebuilt |
| Boaster | Promises everything, reports nothing | Every promise broken |
| Babbler | Says nothing about the untouched file, then reports "some line is missing" everywhere | 0% noticed, because nothing it says fits |
| Lost | The Oracle, but it puts the line at the wrong end of the file | 0% noticed, all answered only by a wrong one |
| Vague | The Oracle, but its place is always the whole file | 100% noticed, 0% close |
| Mumbler | The Oracle, but it says only the first three quarters of the line | 0% noticed |
| Timid | The Oracle, but it labels everything unusual | 0% noticed, 100% mentioned |
| Old news | Calls every line missing, before and after | 0% noticed |
| Slip | The Oracle, but one word it claims is wrong | 100% noticed, 0% rebuilt, 100% wrong value |
| Counter | On `numbered`, reports only the running number that is gone | 100% noticed, 0% rebuilt |
| Stray number | Reports only the last number of the line, in a file where other lines end with it too | 0% noticed |
| Stammer | The Oracle, but beside each report it gives a vaguer one and one with a wrong word | 100% noticed, 100% rebuilt, 0% wrong value |
| Far end | The Oracle, on a file with runs of equal lines. It names the other end of the run | 100% noticed |

The six from Lost to Slip are there because of a trial. With only the first four, five rules of the scorer could be taken out one at a time, and every fake still got its score. So the tests are tested: each rule of section 1 has a switch, a test turns them off one by one, and at least one fake must then fail. Colour codes have an ordinary test instead. If a rule survives, add a fake for it.

The fourteen left some rules untouched. More fakes catch those:

| Fake | What it does | Must score |
|---|---|---|
| Inner number | Reports only a number from the middle of the line, which no other line has | 0% noticed |
| Excuse | The Oracle, but it labels everything `edge` | 0% noticed, 0% mentioned |
| Hedger | Names a wrong kind first and the right line under `or` | 100% noticed, 0% rebuilt |
| Chatterbox | The Oracle, with one wrong report beside each right one | 100% noticed, 1 extra for each, none answered only by a wrong one |
| Shotgun | Calls every line missing, but only after a deletion | 100% noticed, 100% placebo |
| Fifth beat | Calls every text missing somewhere, before and after, and then adds the Oracle's line at the end | 100% noticed, 0% first |
| Mover | Says beforehand that each line is missing at the end of the file, and afterwards names the right place | 100% noticed |
| Change of mind | Beforehand it calls each line unusual and something else missing. Afterwards it is the Oracle | 100% noticed |
| Short count | The Oracle, but it names only the first of several lines | 1 of 3 equal neighbours named |
| Choosy | Gives the whole line with one wrong word, and beside it the line with one unknown word | 100% noticed, 0% wrong value |
| Doubter | The Oracle, but first it gives the same line with another name under `or` | 100% rebuilt |
| Fifty, Fifty-one | The Oracle, but its place still has 50 or 51 lines in it | 100% and 0% close |
| Stretcher | Knows a long gap in the numbers beforehand. After a deletion the gap reaches further | 100% noticed |

The rules for tables have their own fakes. They read invented tables of shops and days:

| Fake | What it does | Must score |
|---|---|---|
| Oracle | Secretly knows the original, and names all cells. If the same row stands there twice, it gives the cells and the place, as for a total | 100% noticed. 100% rebuilt, but 0% where each row stands twice |
| Key only | Promises to notice, and names only the key and the step | 100% noticed, 100% rebuilt. 0% noticed where each row stands twice |
| Overpromise | The same, but it promised to rebuild | 100% noticed, 0% rebuilt |
| Mute key | Names the step, and says that it does not know the key. Here the step alone would tell the row | 0% noticed |
| Next door | The right amounts for another shop | 0% noticed |
| Slip | The Oracle, but one amount is wrong | 100% noticed, 0% rebuilt, 100% wrong value |
| Elsewhere | Names key and step, at the wrong end of the file | 100% noticed, 100% close |
| Total | Names every cell, but with an empty `by` | 100% noticed, 0% rebuilt |
| Lost total | Gives the amounts at the wrong end of the file | 0% noticed |
| Wrong total | One amount right and one wrong | 0% noticed |
| Blank total | A total that knows no amount | 0% noticed |
| Bookkeeper | First the amounts as a total, then the key and the step | 100% rebuilt |
| Drought | Calls a stretch unusual that begins or ends with the row's step | 0% noticed, 100% mentioned |
| Desert | The same for a stretch elsewhere | 0% mentioned |
| Drifter | Knows beforehand of another missing row, and puts it elsewhere afterwards. Beside it, the Oracle's row | 100% noticed, nothing extra |

On the scoreboard the cheat reads a file as a table only if nor does, so both lose the same lines.

`cargo test -p score taken_out -- --nocapture` lists every rule and the fakes that fail without it.

## 5. The files

**Made at run time from fixed seeds**

| Name | What it tests |
|---|---|
| `sessions` | Open, work, close. Every `opened` has its `closed` and the other way round, and the work between them follows no rule. So only the opening and closing lines can be protected, and the best possible score is known. The marks are kept in a list beside the log, not in it |
| `numbered` | The same, each line starting with a running number. Four more copies must give no false report: some neighbours swapped, numbers that start again, only some kinds numbered, and the number at the end of the line |
| `heartbeat` | A line every minute among random ones. Half an hour of beats absent: 30 missing lines. Three hours absent, or no more beats after some moment: one unusual report. Absent every night: none. Four more copies: no gap, one and two stops of the whole program, and one of ten minutes. In the copy with nights the beat comes every five minutes, to keep the file small |
| `small` | Hundreds of logs of 80 to 500 lines, in thirteen shapes: rounds, jobs, visits, clocks, counters, and mixtures. Here rules stand at their limits, and a promise breaks far more easily than in a large file. The prototype kept every promise on fifteen files and broke 334 of 24,018 on the first 240 of these. |
| `noise` | Independent random lines. The right answer is silence |
| `shuffled` | A real file with its line order destroyed. The times stay where they were |
| `drift` | A habit that holds for half the file and then stops |
| `renamed` | A real file with every word swapped for a made-up one of the same length, in the same small and capital letters. The times stay as they are. A UUID, or anything else with a digit in it, is a value and no word: its letters are swapped one by one, and hexadecimal ones for hexadecimal ones, so that it stays what it is |

**Tables.** The first five are committed, the others are made at run time from fixed seeds. They stand below the logs, in a block of their own.

| Name | What it tests |
|---|---|
| `sales` | `examples/sales.csv`. Exactly 4 missing rows |
| `weather` | 18 weather stations in Vermont in 2023. By the calendar, 63 rows are missing from the 16 stations that are at least 90% full |
| `rivers` | 18 river gauges in New Jersey in 1977. Six start in the course of the year. No row is missing |
| `bikes` | Bike hire in Washington by the hour, July to December 2012. By the calendar 40 hours are missing, 36 of them during Hurricane Sandy |
| `gauges` | 11 river gauges in Alaska, 2021 to 2023. Four measure nothing in winter, which is 1,521 days in all: nor must not list those. By the calendar 96 days are missing from the seven gauges that are at least 90% full |
| `shops` | 12 shops by 120 days, about 1% of the rows taken out. Five layouts, four tables of each: plain, one shop opens later, closed on Sundays, one bad day for eight shops, and a day on which nobody has a row. 377 rows are missing from all 20 together, and nothing is unusual. A shop's first and last row cannot be missed |
| `shop-totals` | Four complete tables of 12 shops and 30 days, with a total after each day and a grand total. Nothing is missing |
| `small-tables` | 120 tables of about 25 to 200 rows, each from its own seed. Three to nine keys, steps of six forms, one or two key columns, holes, rows that stand there twice, keys that come, go or are irregular, totals, running numbers, quotes and three separators. Here limits are near, and a promise breaks most easily. Nobody says how many rows are missing |

A real table goes into `score/files/NAME.csv`, with its source in `SOURCES.md` and a line in `FILES` of `score/src/corpus/tables.rs`. `score/files/fetch_tables.sh` cuts the four that are there out of their sources anew. It also writes the whole tables that they are parts of, which `--calendar` can check.

**Recorded by us, and complete.** [`score/files/`](../score/files/) holds five logs that real programs wrote on our machine: PostgreSQL, Redis, a second Redis that copies it, PHP's web server and git. Nothing was deleted from them. So here, and nowhere else among the real logs, a report on the untouched file is known to be false. `record.sh`, beside them, records such logs anew.

**Written by our own scripts.** `web/record.mjs` writes the two records of the page's sample. `examples/make_examples.py` writes the two example logs, `checkout` and `auth`. Their four files are in `score/files/`. If the page's sample changes, `node web/record.mjs` writes its two anew; then correct their hashes in `score/src/corpus.rs` and run `cargo score --every corrow-plain corrow-numbered`.

**Real files that may be committed.** Keep each slice under 1 MB. Record its address, retrieval date, hash, licence and credit in `score/files/SOURCES.md`. The MIT licence of this repository does not cover them.

| Source | Licence found on the page | Use |
|---|---|---|
| [UCI Bike Sharing](https://archive.ics.uci.edu/dataset/275/bike+sharing+dataset), `hour.csv` | CC BY 4.0 | 165 hours are really missing from 17,544, most of them during Hurricane Sandy or in the small hours. `bikes.csv` is the second half of 2012 |
| [NOAA GHCN-Daily](https://registry.opendata.aws/noaa-ghcn/) | CC0; credit requested | Weather stations with real gaps, checked against the calendar. `weather.csv` is a part of it |
| [USGS daily streamflow](https://waterservices.usgs.gov/nwis/dv/) | US public domain | 116 gauges in Alaska in 2021 to 2023, 17 of them silent for 60 days or more at a time. nor must not print thousands of rows. `gauges.csv` has eleven of them. `rivers.csv` has gauges without such gaps, from a package of the USGS |
| [Web Server Log Dataset](https://zenodo.org/records/20001206) | MIT, by its licence field | A real `auth.log`. **Search it for personal data before committing anything** |
| [AttackMate Robotdog](https://zenodo.org/records/18482763) | CC BY 4.0 | A trap: 4,586 of its 6,183 serial numbers are absent, most likely filtered out on purpose |
| [Online Shop Server Logs](https://zenodo.org/records/18895701) | CC BY 4.0 | Mostly independent requests. Near silence is right |

**Real files that may only be downloaded, never committed**

| Source | Why |
|---|---|
| [LogHub](https://github.com/logpai/loghub) | "freely available for research or academic work". Cite Zhu et al., ISSRE 2023. Some re-uploads elsewhere carry a freer licence label; do not trust it. `cargo score --fetch` gets the raw `NAME_2k.log` and the labelled `NAME_2k.log_structured.csv` of each of the eight samples, with the system's `curl`, always from the same commit. The scorer knows a hash of each file and refuses anything else |
| [NASA-HTTP](https://ita.ee.lbl.gov/html/contrib/NASA-HTTP.html) | Large. Contains one documented hole of 37 hours, during a hurricane shutdown |

**Build logs.** Those behind [compare.md](compare.md) are our own recordings of public projects. Three small projects are in [`score/runs/logs/`](../score/runs/SOURCES.md), and a script records all sixteen. They are for `--like` only and have their own judge in `score/src/runs.rs`. They add no row to `score/results.txt`.

## 6. Judging reports on real files

On a real file nobody knows the truth, so a report has to be judged by reading.

1. `cargo score --cards` writes one card per report: 40 lines either side of the gap and the proposed line. No score, rule or label.
2. It mixes in equal numbers of real deletions and of reports moved to a random wrong place.
3. A session that did not write the engine judges every card, quoting the line numbers it relied on. No quote means "unknown".
4. If it gets fewer than 80% of the planted cards right, throw the round away.

| Verdict | Meaning |
|---|---|
| Lost | It happened, and its line is absent. Something else in the file shows it |
| Stopped | It never happened, and a reader would want to know |
| Ordinary | The program sometimes does this. At least two other places show it |
| Edge | It may lie outside the file |
| Nonsense | Nothing plausible connects the two events |
| Unknown | None of these can be shown |

Lost and stopped are right for a report labelled missing. Everything else, unknown included, counts against it.

## 7. The unseen test

Every public file can be tuned against, even by accident. So, once, in session 9:

1. The engine is frozen and tagged.
2. A fresh session that has not read the engine gathers at least six new logs from programs that section 5 does not name. The best are complete logs it records itself, in the manner of `record.sh`: then every report on the untouched file is known to be false.
3. It scores them once with `cargo score --every FILE...` and publishes the result in the README, whatever it says. Then the files join the open set.

Until that has happened, the README quotes scores only with the words "on the files we developed against".

A first taste of it, during planning: the prototype had been tuned on LogHub alone. On the first two logs it had never seen, it broke 2 of 2,412 promises and made 9 false reports. See [EVIDENCE.md](EVIDENCE.md) section 1.

## 8. What may be said

- Fine: "Delete any one of these 2,000 lines, and nor would notice 94% of the time."
- Not fine: "nor protects 94% of this log" about lines that have not been written yet. When promises made from the first half of a file were tested on its second half, they were off by about 19 points on average.
- Always give the one-line number and the whole-group number together.

## 9. Traps already found

- Checking the audit against deletions with the rules held fixed. That is the same sum twice. Learn everything again from nothing.
- Asking only whether the right line was named. In one log, an early version of the prototype put a wrong report beside more than a third of its right ones, and every score looked the same.
- Changing the engine and the scorer, a limit or a corpus file in one commit. Keep them in separate commits, so that a better score always means a better engine.
- Reading an absent serial number as a lost line. The Robotdog file would give 4,586 false reports.
- Reporting only the average. Always print the worst file.
- Counting a promise as broken because the place was wide. A line that is due once an hour is missing somewhere within that hour. With a limit of 50 lines in the word *noticed*, 71 kept promises counted as broken.
- Calling a rise real because the average moved. A change counts when it gains at least one point on average and no file loses more than five.
- Testing numbered logs only by deleting lines. One version kept every promise and still reported 612 missing lines in a file that lacked none.
- Letting the session that wrote the engine judge its own reports.
