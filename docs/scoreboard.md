# The scoreboard

One command that answers two questions: how much does nor find, and does it keep its promises? It is built in session 1, before the engine, so that the engine cannot define its own success.

## 1. How a file is scored

For every line in the file, one at a time:

1. Run nor on the untouched file. Keep its reports and the promise it makes for each line.
2. Really delete the line. Run nor again on what is left, from nothing.
3. Look only at reports that are new. Compare them with the line that was deleted.

The scorer sees two things only: the raw text, and nor's public JSON. It never sees the engine's own kinds or rules. An engine that defines its own kinds could merge everything into one and always be right.

| Word | Meaning |
|---|---|
| **Noticed** | A new report labelled **missing** fits the deleted line, and its place contains the gap and spans at most 50 lines |
| **Mentioned** | The same, counting reports labelled unusual as well. Shown beside noticed, never instead of it |
| **Rebuilt** | Noticed, and the best fitting report has every word right except the time |
| **Wrong value** | Noticed, but a word nor claimed to know is wrong |
| **Promise broken** | nor said it would notice the line, and did not |
| **First** | The deleted line is the very first report on the screen, old reports included |
| **Extra** | A new report labelled missing that does not fit the deleted line. One lost line should give one report |
| **Placebo** | The same new reports scored against 20 lines that were not deleted. Vague reports score here too, so this must stay near zero |
| **False report** | A report labelled missing on a file known to be complete |

*Fits* means: the report's text matches the whole deleted line, with unknown parts matching anything, and the words nor claims to know cover at least half of the line's letters outside its time. A report that gives only a running number fits too, if the deleted line had that number and no other line has it. If the line sat in a run of identical lines, any place in that run counts.

For a CSV, the row's key and date replace the place, and rebuilt means the key and date are right.

**Also reported, because one deleted line is the easy case**

- Three neighbours and ten neighbours deleted together: the share of the lines named, and the share of gaps where at least one line is named.
- Whole pieces of 100 and 300 lines deleted, as when a disk was full for a while: the share noticed at all.
- Every line of one group deleted: the share of groups noticed, and whether that was promised.
- A tenth of the lines of one kind deleted together, for every kind with at least 50 lines: the share of these accidents mentioned.

## 2. The numbers that block a change

| Gate | Limit | Prototype |
|---|---|---|
| Noticed, average of the five LogHub files | at least 54% | 58.3% |
| Rebuilt, same files | at least 41% | 45.3% |
| Reports on those files untouched, per 1,000 lines | at most 2.5 | 2.0 |
| Promises broken | at most 1 in 1,000, and none in the page's sample | 0 of about 5,800 |
| Noticed deletions where the right line is reported and nothing else | at least 95% | 98.2% |
| Wrong values, of lines noticed, in the worst file | at most 3% | 1.9% |
| Claims to rebuild that are right | at least 98% | 99.2% |
| Placebo, in the worst file | at most 1% | 0.1% |
| The same files with their lines shuffled | nothing noticed, at most 1 report | 0 and 0 |
| Made-up `numbered` log | every line noticed but the first and the last, every piece of 10 to 300 lines noticed, no report that the plain copy does not give | passes, on numbered copies of eight logs |
| Made-up `noise` log | at most 1% noticed, 0 reports labelled missing | 0 and 0 |
| The same file with a made-up vocabulary | within 2 points | no difference, five files |

The five LogHub files are OpenSSH, Spark, Hadoop, OpenStack and Linux, 2,000 lines each. Apache, HDFS and Zookeeper are also run and always shown. nor finds little or nothing in them, and hiding that would be dishonest.

The limits sit a few points below the prototype in `research/engine`, to leave room for real timestamp reading and a clean rewrite. Raise them when the real engine passes them.

## 3. Commands

```
cargo score               every file: promises and untouched reports, plus 200 real deletions per file. About a minute
cargo score --every       every line really deleted. Several minutes. Rewrites score/results.txt
cargo score --check       recompute what is committed or generated, and compare it with score/results.txt. Used by CI
cargo score --line F:N    one deletion explained: the line, the new reports, why each counted or not
cargo score --cards       cards for judging real reports by hand (section 6)
```

Never sample when quoting a number. Samples of 120 lines vary by about four points either way, which is how the first pitch came to say 77% for a file whose full count was 68%.

`score/results.txt` is committed. It holds one row per file, the averages, the worst file, and the commit that produced it. Nobody types a number into it by hand.

## 4. Testing the scorer itself

Before any engine exists, four fake engines must get the scores they deserve:

| Fake | What it does | Must score |
|---|---|---|
| Silent | Reports nothing, promises nothing | 0% noticed, 0 promises broken |
| Oracle | Secretly knows the original | 100% noticed, 100% rebuilt |
| Boaster | Promises everything, reports nothing | Every promise broken |
| Babbler | Reports "some line is missing" everywhere | 0% noticed, because nothing it says fits |

## 5. The files

**Made at run time from fixed seeds**

| Name | What it tests |
|---|---|
| `sessions` | Open, work, close, with known rules. Every line is marked protected or not, so the best possible score is known |
| `numbered` | The same, each line starting with a running number. Four more copies must give no false report: some neighbours swapped, numbers that start again, only some kinds numbered, and the number at the end of the line |
| `heartbeat` | A line every minute among random ones. If it stops once, one unusual report. If it stops every night, none. If half an hour of beats is taken out, 30 missing lines |
| `noise` | Independent random lines. The right answer is silence |
| `shuffled` | A real file with its line order destroyed and its times left in place |
| `drift` | A habit that holds for half the file and then stops |
| `renamed` | A real file with every word swapped for a made-up one of the same length |

**Real files that may be committed.** Keep each slice under 1 MB. Record its address, retrieval date, hash, licence and credit in `score/files/SOURCES.md`. The MIT licence of this repository does not cover them.

| Source | Licence found on the page | Use |
|---|---|---|
| [UCI Bike Sharing](https://archive.ics.uci.edu/dataset/275/bike+sharing+dataset), `hour.csv` | CC BY 4.0 | 165 hours are really missing from 17,544, most of them during Hurricane Sandy or in the small hours |
| [NOAA GHCN-Daily](https://registry.opendata.aws/noaa-ghcn/) | CC0; credit requested | Weather stations with real gaps, checked against the calendar |
| [USGS daily streamflow](https://waterservices.usgs.gov/nwis/dv/) | US public domain | 113 sites in Alaska, 28 with long seasonal gaps. nor must not print thousands of rows |
| [Web Server Log Dataset](https://zenodo.org/records/20001206) | MIT, by its licence field | A real `auth.log`. **Search it for personal data before committing anything** |
| [AttackMate Robotdog](https://zenodo.org/records/18482763) | CC BY 4.0 | A trap: 4,586 of its 6,183 serial numbers are absent, most likely filtered out on purpose |
| [Online Shop Server Logs](https://zenodo.org/records/18895701) | CC BY 4.0 | Mostly independent requests. Near silence is right |

**Real files that may only be downloaded, never committed**

| Source | Why |
|---|---|
| [LogHub](https://github.com/logpai/loghub) | "freely available for research or academic work". Cite Zhu et al., ISSRE 2023. Some re-uploads elsewhere carry a freer licence label; do not trust it |
| [NASA-HTTP](https://ita.ee.lbl.gov/html/contrib/NASA-HTTP.html) | Large. Contains one documented hole of 37 hours, during a hurricane shutdown |

**Recorded by us.** The captured build logs behind [compare.md](compare.md) are our own recordings of public projects. Session 5 commits a small set.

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
2. A fresh session that has not read the engine gathers at least six new logs from programs that appear nowhere in this list.
3. It scores them once and publishes the result in the README, whatever it says. Then the files join the open set.

Until that has happened, the README quotes scores only with the words "on the files we developed against".

## 8. What may be said

- Fine: "Delete any one of these 2,000 lines, and nor would notice 92% of the time."
- Not fine: "nor protects 92% of this log" about lines that have not been written yet. When promises made from the first half of a file were tested on its second half, they were off by about 19 points on average.
- Always give the one-line number and the whole-group number together.

## 9. Traps already found

- Checking the audit against deletions with the rules held fixed. That is the same sum twice. Learn everything again from nothing.
- Asking only whether the right line was named. In one log, an early version of the prototype put a wrong report beside more than a third of its right ones, and every score looked the same.
- Changing the engine and the scorer, a limit or a corpus file in one commit. Keep them in separate commits, so that a better score always means a better engine.
- Reading an absent serial number as a lost line. The Robotdog file would give 4,586 false reports.
- Reporting only the average. Always print the worst file.
- Calling a rise real because the average moved. A change counts when it gains at least one point on average and no file loses more than five.
- Testing numbered logs only by deleting lines. One version kept every promise and still reported 612 missing lines in a file that lacked none.
- Letting the session that wrote the engine judge its own reports.
