# nor

**grep for what isn't there.**

A log shows you what happened. It does not show you the job that started and never finished, the heartbeat that stopped, or the line somebody deleted. `nor` reads a log, learns its habits without any setup, and points at the lines that should be there and are not.

It also tells you how far to trust it. Before it reports anything, it says which lines of your file could disappear without it noticing.

> **nor is not finished.** It reads logs, alone or beside good runs, and CSV tables. [The web page](https://deluha.github.io/norgannon/) lets you remove a line from a record and see that nor already knew, and opens a log of your own. Everything on the screens below is real: the command printed it from the invented files in [`examples/`](examples/README.md). From `checkout.log`, five lines were left out on purpose. On five public logs that we developed against, it notices 59.0% of the lines when each is deleted in turn, and puts back 44.9% in every word but the time (`cargo score --every`, table in [`score/results.txt`](score/results.txt)). A log of 50 MB takes a few seconds. On seven logs that it had never seen, it notices 47.7% and puts back 35.0% ([the table](#on-logs-it-had-never-seen)). There is no release yet.

To try it, install Rust from [rustup.rs](https://rustup.rs), then `cargo install --git https://github.com/deluha/norgannon norgannon`, then `nor your.log`.

```
$ nor checkout.log
checkout.log  2,229 lines, 2026-12-19 14:00:00 to 14:31:29

If any one line were deleted:
  rebuild   38%    835 lines  nor would put it back, all but the exact time
  notice    40%    901 lines  nor would know it was gone, not all it said
  vanish    22%    493 lines  nor would never know
                   431 of 431  api POST /orders 201 {?}
                     47 of 47  cache evicted {?} entries
                     8 of 845  worker-{?} job {?} finished in {?} ms
                   and 2 more kinds. To see every line: nor checkout.log --audit
If every line sharing one "job {?}" were deleted, nor would notice 100% (200 of 200 tried)
Start each line with a running number, and hardly any line could vanish.
That catches accidents, not forgers.

Missing: 5 lines
  1392  2026-12-19 14:19:16.601 worker-6 job 9128 started
     ?  2026-12-19 {14:19:16..14:19:25} worker-6 job 9128 finished in {?} ms
        Why: 845 of 846 lines like 1392 are followed by this one within 9 seconds. [ch2m]

  1451  2026-12-19 14:20:00.160 queue depth 33
     ?  2026-12-19 {14:20:30..14:22:00} queue depth {?}   (4 lines)
  1608  2026-12-19 14:22:30.294 queue depth 11
        Why: lines like 1451 come every 30 seconds, 57 times out of 58. [qmm6]

Not counted: 1 line that may just fall after the end of the file.
More on one of these: nor checkout.log --why ch2m
```

How to read it: `1392` is a line of the file, with its number. The line marked `?` is one that is not in the file. `{?}` is a part nor cannot know. `431 of 431` means that every line of that kind could go without a trace. `[ch2m]` is a short name for the report: `nor checkout.log --why ch2m` shows the evidence, and `--ignore ch2m` switches it off.

## See it for yourself

**[Remove any line](https://deluha.github.io/norgannon/)** from the record of one invented night. The page has already written down whether nor will notice.

![The web page. On the left: "Remove any line. I have already written down whether I will notice." On the right, a record of one night in which a removed line has been written back.](docs/pictures/page.png)

No mark on it was typed by hand. When the page is built, the real command marks each line, every line is really removed, and if one mark was wrong there is no page (`node web/build.mjs`). It loads nothing from anywhere else.

**Then open a log or CSV of your own**, on the same page. It runs the same engine as the command, and gives the same report (`node web/same.mjs`). Your file stays in the tab. Ten ways to send it away are tried in three browsers on every change, and all of them fail (`node web/leak.mjs`). One gap is left that we know of no way to close, and the page says so. If you would rather check than trust, disconnect first.

## Compare with good runs

A build fails because a step never ran. Most tools show what is new in the failed log. `--like` shows what is absent, and where it belonged:

```
$ nor bad.log --like good-1.log good-2.log
bad.log  18 lines, compared with 2 good runs
The good runs share 100% of their lines.
25 lines are in every good run. nor would notice if any of them went missing.

Missing: 1 line
     5  test  Migrate  applied 0041_refunds (89 ms)
     ?  test  Migrate  applied 0042_ledger ({?})
        Why: both good runs have this line, first at good-1.log:6. [rw6s]

Stopped early: 9 lines that end every good run never came
    15  test  Test  PASS orders lists orders (14 ms)
     ?  test  Test  PASS ledger posts entry ({?})
     ?  test  Test  PASS ledger balances to zero ({?})
     ?  ... 6 more ...
     ?  test  Deploy  staging is live

Changed: 1 line
        test  Install  added 812 -> 815 packages in {?}
```

The migration in the first report is the cause, and the line was never in the failed log. Give it two or more good runs: with one, anything that happens once is listed too, and nothing fails the check. nor finds out by itself whether the good runs repeat each other. If they do not, as in the log of a service, it compares habits instead of lines and calls everything *unusual*.

We recorded builds of sixteen public projects, and deleted lines from them (`cargo score --like`, [`docs/compare.md`](docs/compare.md) section 5). With two good runs, nor showed all 8,241 deleted lines that it had called required, and named the step that was left out 15 times out of 15. It reported something in 4 of 90 complete runs. One of the sixteen was not counted, because its log holds a zero byte and nor refuses such files. These are projects we developed against, so expect a few more false reports on yours.

The nearest other tool is [logfold](https://github.com/AndreyKilanov/logfold). It is better at showing what is *new* in a failed run. With the right options it names absent lines as well, but not where they belonged, and they do not fail its check.

## Does it work?

nor was tested on the files we developed against: public sample logs, 2,000 lines each. Expect less on yours. Every line was deleted in turn, everything was learned again from the damaged file, and the result was compared with what had been promised beforehand.

| Of 100 deleted lines in | nor puts back | nor notices | nor never knows |
|---|---|---|---|
| OpenSSH | 65 | 28 | 6 |
| Hadoop | 67 | 13 | 20 |
| Spark | 36 | 15 | 49 |
| OpenStack | 31 | 12 | 57 |
| Linux | 25 | 3 | 72 |
| Apache | 5 | 2 | 93 |
| HDFS, Zookeeper | 0 | 0 | 100 |

They show two things.

- **It depends on the log.** Some have strong habits and some have none. That is why nor starts by telling you which kind yours is.
- **The promises hold.** nor promised to notice a line's absence 5,858 times in these logs, and broke one of these promises. Small made-up logs are harder on it: there, 2 of 21,389 promises broke.

**How often is it wrong?** With nothing deleted, nor calls 18 lines missing in these 16,000. Nobody has checked whether they really are. So we also recorded five complete logs of our own, about 5,900 lines from PostgreSQL, Redis, PHP and git. Every report there is false, and there were 3.

All of these figures come from `cargo score --every`, which writes them into [`score/results.txt`](score/results.txt).

### On logs it had never seen

**nor does clearly worse on new logs.** It noticed 47.7% of the deleted lines, where it noticed 59.0% in the five public logs that we developed against, and 68.7% in our own five recordings. But it kept every promise.

This was a test that can be done only once. The engine was frozen. A session that had not read it drew seven programs by lot, recorded a complete log of each, committed them, and only then ran nor on them for the first time. No log was changed or dropped afterwards.

| Log | Lines | Noticed | Rebuilt | Promised | Broken | False | Groups noticed |
|---|---|---|---|---|---|---|---|
| HAProxy | 875 | 0.0% | 0.0% | 0.0% | 0 | 0 | 0 of 46 |
| RabbitMQ | 1,478 | 79.7% | 79.7% | 76.5% | 0 | 0 | 30 of 419 |
| Unbound | 833 | 71.8% | 48.5% | 68.5% | 0 | 3 | 35 of 67 |
| Dovecot | 1,038 | 45.8% | 28.0% | 45.3% | 0 | 1 | 81 of 460 |
| Supervisor | 360 | 41.1% | 2.2% | 38.9% | 0 | 0 | 0 of 5 |
| rclone | 1,562 | 80.6% | 71.9% | 75.4% | 0 | 2 | 0 of 92 |
| Ansible | 404 | 14.9% | 14.9% | 14.9% | 0 | 0 | 0 of 10 |
| average of these | | 47.7% | 35.0% | 45.6% | | | 11.0% |
| worst of these: HAProxy | | 0.0% | 0.0% | 0.0% | | | 0.0% |

*Noticed* is the share of single lines that nor calls missing once they are deleted, and *rebuilt* the share that it puts back in every word but the time. *Promised* is what it had said beforehand. *False* counts lines that it calls missing though nothing was deleted. *Groups* are all lines that share one value, such as a connection, deleted together.

- **Promises.** nor promised to notice 3,551 single lines, and noticed each of them.
- **False reports.** There were 6 in these 6,550 lines.
- **The place is often vague.** In rclone's log, nor narrowed it down to 50 lines or fewer for only 13 of 100 noticed lines.

The command is `cargo score --every haproxy rabbitmq unbound dovecot supervisor rclone ansible`. [`score/files/SOURCES.md`](score/files/SOURCES.md) says how the programs were drawn and what they did. From now on these logs are among those we develop against.

## Tables

If every store has a row for nearly every day, then a store without a row on one day is a hole, and no cell of the table will tell you so. nor finds out by itself which column is the store and which the day. In [`examples/sales.csv`](examples/README.md), an invented table, four rows were left out:

```
$ nor sales.csv
sales.csv  4,412 rows, 4 columns
One row per store per day: 48 stores, 92 days, 99.9% full.

If any one row were deleted:
  rebuild    0%      0 rows  nor would put it back
  notice    98%  4,316 rows  nor would know it was gone, not all it said
  vanish     2%     96 rows  nor would never know: the first and the last row of each store
If every row of one day were deleted, nor would notice 98% (90 of 92 tried)
If every row of one store were deleted, nor would notice 0% (0 of 48 tried)

Missing: 4 rows
  1447  2026-10-01,106,336,8903.71
     ?  2026-10-01,107,{?},{?}
  1448  2026-10-01,108,330,11282.65
        Why: 48 stores each have a row for nearly all 92 days: 4,412 of 4,416. [jgzn]
        Also: store 131, 2026-11-14 to 2026-11-16   (3 rows)
```

- **On real tables,** the calendar knows which days are absent. In ten years of 46 weather stations in Vermont, 2,004 rows were missing from the 38 stations that are at least 90% full. nor named exactly those, and nothing else (`score/files/fetch_tables.sh OUT`, then `cargo score --calendar OUT/vermont.csv:station:date:1`).
- **With totals,** it can say what the missing row held: the total has just so much more than the rows above it.
- **Its limits are cliffs.** In a file with one row per day, nor names each absent day. But once about one day in twenty is absent, it names none, because then it takes days without a row for normal.
- It needs a header, and dates like `2026-12-31` or `2026-12`. If nor takes your log for a table, add `--lines`.

## In a script

`nor` ends with exit code 0 if nothing is missing, 1 if something is, and 2 if it could not do the job. A check that stays green because nothing was learned is a trap, so ask for both:

```
nor --json app.log | jq -e '.missing == 0 and .audit.one_line.vanish < 100'
```

One log is a weak witness when much goes wrong at once, as the next section says. So a check should rather compare with good runs: `nor build.log --like good-1.log good-2.log` ends with 1 if something is missing.

## What it cannot see

- **Whole stories.** Lines of one session vouch for each other. Delete all of them, and no witness is left. In the SSH log, nor notices 94 of 100 single lines but only 37 of 100 whole sessions and addresses (`cargo score --every`). The jobs in the screen above are an exception, because they are numbered in order.
- **Large losses.** When a tenth of all lines of one kind go at once, it looks like a choice, not an accident. nor called it missing in 7 of 37 trials, and "unusual" in 20 more (`cargo score --every`, the first six logs above). Comparing with good runs is the better test there.
- **A careful forger.** Somebody who knows the habits can delete around them, and somebody who can edit the file can renumber it. nor finds accidents and careless edits. It proves nothing about tampering.
- **Things that happen once.** A line without a habit leaves no gap.

## The plan

- [`docs/ROADMAP.md`](docs/ROADMAP.md): ten sessions, from an empty project to a first release, and three more about warnings.
- [`docs/DECISIONS.md`](docs/DECISIONS.md): what was decided, why, and what was turned down.
- [`docs/EVIDENCE.md`](docs/EVIDENCE.md): what was measured, how to repeat it, and what nobody has tested.

The nearest existing tool with the same aim is [NegaLog](https://github.com/ccollicutt/negalog). There you write every rule yourself. nor learns them, and says what it cannot see.

## The name

`nor` is the logic gate that is true only when nothing is there. It is also the start of *Norgannon*, the keeper of lore in World of Warcraft, whose discs hold the record of a world. A tool that reads a record and notices what was taken out seemed like something he would keep on a shelf.

This is an independent project. It uses no art or text from the game, and has no connection with Blizzard Entertainment.

[MIT licence](LICENSE).
