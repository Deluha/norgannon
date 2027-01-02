# nor

**grep for what isn't there.**

A log shows you what happened. It does not show you the job that started and never finished, the heartbeat that stopped, or the line somebody deleted. `nor` reads a log or a CSV table, learns its habits, such as that every job that starts also finishes, and points at places where a line seems to be missing. There are no rules to write, and it sends nothing anywhere.

It also says which lines of your file could vanish without it noticing.

> **Two things to know first.**
> - **When nor says that it would notice the loss of a line, you can rely on that.** In a test on seven new logs it said so of 3,550 lines. Each was deleted in turn, and it noticed every time.
> - **When nor says that a line is missing now, that is a clue, and usually a wrong one.** On five public logs, where nobody knew of a loss, 2 of its 18 reports were right, and none of the 9 that said *missing*. Look around the place before you act.
>
> Both tests are [below](#how-far-to-trust-it), with their commands.

There is no release yet. nor works, but it may still change.

## What it prints

`checkout.log` is an invented log. Five lines were left out of it [on purpose](examples/README.md), and nor finds these five:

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

- **First, what it would notice.** This is the part to rely on, for one line at a time. *Rebuild*, *notice* and *vanish* say what would happen if any one line were deleted. `431 of 431` means that every line of that kind could go without a trace.
- **Then, what seems to be missing.** These are the clues. Lines with a number are in your file. Lines with a `?` are not. `{?}` is a part that nor cannot know.
- **`[ch2m]`** is a short name for a report.

This log is invented and its habits are strict. On real logs most reports were wrong, and nor noticed few losses of whole groups, such as all lines of one job.

**What to do with a report:**

1. `nor checkout.log --why ch2m` shows the evidence, with the lines around the place.
2. Look whether the line stands nearby in other words, or was never due.
3. If the report is wrong, `--ignore ch2m` switches it off.

Some reports are called *unusual* instead of *missing*. The habit behind them is weaker, so they never make a check fail. If nor reports nothing, that does not show that the log is complete.

## Try it

**In the browser.** [The web page](https://deluha.github.io/norgannon/) lets you remove any line from an invented record, and has already written down whether nor will notice. It also opens a log or CSV of your own. The file stays in the tab, and the page explains the one gap that browsers leave.

![The web page. On the left: "Remove any line. I have already written down whether I will notice." On the right, a record of one night in which a removed line has been written back.](docs/pictures/page.png)

**As a command,** for Linux, macOS and Windows. Get Rust from [rustup.rs](https://rustup.rs), then:

```
cargo install --git https://github.com/deluha/norgannon norgannon
nor your.log
```

To run the commands below as well, clone this repository. The public logs may not be passed on, so `cargo score --fetch` downloads them once.

## How far to trust it

### If a line were deleted, would nor notice?

It depends on the log, and nor tells you beforehand. That is about the lines of the file as it stands, and about one line at a time. It says nothing about lines that are written later. This was tried on seven logs that nor had never seen. The engine was frozen, and no log was changed or dropped after the result was known ([how they were chosen](score/files/SOURCES.md#recorded-for-the-unseen-test)). Each line was deleted in turn, and everything was learned again from what was left.

- **Noticed:** nor calls the deleted line missing. **Rebuilt:** it also puts back every word but the time.
- **Promised:** what it had said beforehand. **Broken:** promises that it did not keep. There were none in 3,550. (The counts are in the last part of `results.txt`.)
- **False:** lines called missing in the untouched log. These logs are complete, so all of these are wrong: 6 in 6,550 lines.
- **Groups:** all lines that share one value, such as a connection, deleted together. nor notices few of these.

| Log | Lines | Noticed | Rebuilt | Promised | Broken | False | Groups noticed |
|---|---|---|---|---|---|---|---|
| HAProxy | 875 | 0.0% | 0.0% | 0.0% | 0 | 0 | 0.0% |
| RabbitMQ | 1,478 | 79.7% | 79.7% | 76.5% | 0 | 0 | 7.2% |
| Unbound | 833 | 71.8% | 48.5% | 68.5% | 0 | 3 | 52.2% |
| Dovecot | 1,038 | 45.8% | 28.0% | 45.3% | 0 | 1 | 17.6% |
| Supervisor | 360 | 41.1% | 2.2% | 38.9% | 0 | 0 | 0.0% |
| rclone | 1,562 | 80.6% | 71.9% | 75.4% | 0 | 2 | 0.0% |
| Ansible | 404 | 14.9% | 14.9% | 14.9% | 0 | 0 | 0.0% |
| average of these | | 47.7% | 35.0% | 45.6% | | | 11.0% |
| worst of these: HAProxy | | 0.0% | 0.0% | 0.0% | | | 0.0% |

`cargo score --every haproxy rabbitmq unbound dovecot supervisor rclone ansible` prints this table in about a minute, and writes the counts behind it into [`score/results.txt`](score/results.txt).

On the five public logs that we developed against, it does better: 59.0% noticed, and 31.5% of the groups. It broke 1 of 5,722 promises there (`cargo score --every OpenSSH Spark Hadoop OpenStack Linux`).

### If nor says that a line is missing, is it?

Usually not, in a log where nobody knows of a loss. Five public logs were given to a judge, an AI session that had not seen how nor works. It read the lines around each report and decided whether something was really missing there. Cards with a known answer were mixed in, and it got all 66 of them right.

| nor says | Reports | Right |
|---|---|---|
| missing | 9 | 0 |
| unusual | 9 | 2 |

That is too few to say which of the two is better. Do not trust *missing* more.

In 7 of the 16 wrong ones, the line does stand there, in another form: with an address where nor expected the host name or the other way round, or with the other usual words for the same event. To repeat it: `cargo score --cards OpenSSH Spark Hadoop OpenStack Linux`, then `cargo score --judged score/judged/cards-0.1.0.txt`. The reason for each verdict is in [that file](score/judged/cards-0.1.0.txt).

These two results do not contradict each other. If nor said that it would notice a line, and that line goes, it notices. But a log that lost nothing has odd places too, and nor points at those.

## Where it works well, and where it does not

**Well**

- **Beside good runs of the same build.** See the next section.
- **In tables where nearly every key has a row for every day.** In a year of weather stations, 16 of 18 are at least 90% full. nor named all 63 rows that these lack by the calendar, and no other. In three years of river gauges it was 4 of 6, and all 96 rows. It does not judge the emptier ones, and says so (`cargo score --calendar score/files/weather.csv:station:date:1 score/files/gauges.csv:site:date:1`). [An example](docs/command.md#6-a-table-with-missing-rows).
- **In logs with strict habits.** It noticed 97.5% of the deleted lines in PostgreSQL's log and 98.7% in that of PHP's web server, but none of the whole groups in either. We developed against both (`cargo score --every postgres php`).

**Badly**

- **Logs without habits.** In HAProxy's log it learned nothing. It says so, and then its silence means nothing.
- **Whole groups.** The lines of one session vouch for each other. If all of them go, often no witness is left.
- **Large losses.** When many lines of one kind go at once, it looks like a choice and not like an accident.
- **Things that happen once.** A line without a habit leaves no gap.
- **A careful forger.** Whoever knows the habits can delete around them. nor finds accidents and careless edits. It proves nothing about tampering.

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

The migration in the first report is the cause, and the failed log never mentioned it. Give two or more good runs: with one, anything that happens once is listed too, and nothing fails the check.

On recorded builds of three public projects, nor said of 996 lines that it would notice their loss. Each was deleted, and it named every one. In 3 of 3 builds it named the step that had been left out. In 12 complete builds it reported nothing (`cargo score --like score/runs/logs`, the part about 2 good runs). We developed against these. In a larger trial a few complete builds did get a false report: [docs/compare.md](docs/compare.md#5-what-was-measured).

If the good runs do not repeat each other, as in the log of a service, nor compares habits and calls everything *unusual*.

## In a script

The exit code is 0 if nothing is missing, 1 if something is, and 2 if nor could not do the job. For a check that runs by itself, compare with good runs: `nor build.log --like good-1.log good-2.log`.

With a single log, a wrong report would fail your check, and a log without habits would always pass it. Read the reports first, switch off the wrong ones with `--ignore`, and ask for both. 100 is a number of lines: take what nor prints for your log as *vanish*, and a little more.

```
nor --json app.log | jq -e '.missing == 0 and .audit.one_line.vanish < 100'
```

## More

- [`docs/command.md`](docs/command.md): every option, every screen and the JSON.
- [`docs/EVIDENCE.md`](docs/EVIDENCE.md): what was measured, the faults we know of, and what nobody has tested.
- [`docs/ROADMAP.md`](docs/ROADMAP.md) and [`docs/DECISIONS.md`](docs/DECISIONS.md): the plan, and why it is as it is.

Two other tools are close. In [NegaLog](https://github.com/ccollicutt/negalog) you write every rule yourself. [logfold](https://github.com/AndreyKilanov/logfold) is better at showing what is *new* in a failed run. An npm package also installs a command called `nor`; it has nothing to do with this one.

`nor` is the logic gate that is true only when nothing is there, and the start of *Norgannon*, the keeper of lore in World of Warcraft. This is an independent project, without art or text from the game and without any connection with Blizzard Entertainment.

[MIT licence](LICENSE).
