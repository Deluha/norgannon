# The command

`nor` is one command with no subcommands. This page fixes its flags, screens, exit codes and JSON. Every screen here becomes a test that must match exactly.

Words used on screen: line, kind of line, missing, unusual, rebuild, notice, vanish. Words never used on screen: template, anomaly, confidence, support, invariant, score.

## 1. Help

```
nor: grep for what isn't there

Usage: nor FILE                     what is missing, and what could be
       nor FILE --like GOOD...      what good runs have and this one lacks
       command | nor                read a pipe

FILE is a log or a CSV. Use - to read a pipe together with --like.

  --like GOOD...   learn from these files instead of from FILE
  --why CODE       show all the evidence behind one report
  --ignore CODE    leave out a report you know is false (repeatable)
  --audit          print every line marked rebuild, notice or vanish
  --lines          read a CSV as plain lines, not as a table
  --json           print everything as one JSON object
  --color WHEN     auto, always or never
  -h, --help       -V, --version

Exit code: 0 nothing missing, 1 something missing, 2 nor could not do the job.
nor never changes a file and never uses the network.
```

`--like` takes every file up to the next flag, so `nor bad.log --like good-*.log` works. If that leaves no FILE: `nor: no file to check. Put it first: nor bad.log --like good.log`, exit 2.

`nor --version` prints the name of the package and the version in `Cargo.toml`, such as `norgannon 0.1.0`, because an unrelated npm package also installs a command called `nor`.

## 2. The main screen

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

Every screen on this page that begins with `$ nor` is what the command prints in the folder [`examples/`](../examples/README.md). A test runs them all.

The order never changes: the file, the audit, what is missing, what is unusual, what was not counted, what to do next, what was ignored. The audit comes first because it says how much silence is worth. The missing lines come last because that is where the eye rests, just above the prompt.

**The audit block**

- Three rows: rebuild, notice, vanish. Counts add up to the number of lines, percentages to 100.
- Never round to 0% or 100%. Print `under 1%` and `over 99%`, unless it is exactly none or all. Half a percent counts as under 1%.
- Under `vanish`, at most three kinds of line, commonest first, then `and 12 more kinds. To see every line: nor FILE --audit`.
- Then one sentence for each of the two largest kinds of group: what happens if every line sharing one job, session or address is deleted. Try every group up to 200, otherwise 200 spread evenly, and say how many were tried. This number is often 0%, and hiding it would mislead the reader who needs it most.
- Use only groups worth naming: the key ties at least two kinds of line together, and at least half of its values are seen twice. Otherwise the screen talks about lines that share a duration. Groups with the same name are counted together: each user's sessions may be a kind of group of their own. The largest are those with the most lines in groups of two or more.
- When more than 5% of lines could vanish, one piece of advice, as above. Leave it out if the lines are numbered already, and below 23 lines: a rule must guard more than 20 lines to promise anything, and the first and last never count. Say *start each line*, because nor looks for the number near the beginning.
- Every line is audited, at any size. Only the group test may sample.

**A report block**

1. Print only the lines the reasoning rests on, with their line numbers. If that is the line before the gap, the line after it is not shown, and the other way round. More context belongs in `--why`.
2. Real lines are copied byte for byte. With `--like` the time at the start is left out, because the runs differ in it, and a tab becomes two spaces. A missing line has `?` where a real one has its number, so it reads without colour and cannot be pasted somewhere as a real line.
3. Braces hold whatever nor cannot know: `{?}` for a word or for the rest of a line, as in `#1234 {?}`, `{14:19:16..14:19:25}` for a time. The time runs from the line before the gap to the line after it, but no further than the longest delay ever seen. For lines due on a clock it runs from the first moment to the last. If both ends fall in the same second, print it once. The time stands where the file writes it, and the date outside the braces if it is the same at both ends.
4. Several missing lines of one kind in one place fold into one, with `(4 lines)`. A long gap in running numbers is one report too: `?  #1234 to #1533 {?}   (300 lines)`. If another rule names some of those lines, they are printed as well but counted once. For a clock that stopped, show the last beat, the next one, and the length of the silence between them. Section 2.1 has an example.
5. Several rules pointing at the same missing line make one report. Quote the rule with the narrowest time. The `place` in the JSON stays that of the rule with the best odds, because the promise rests on it.
6. `Why` is one sentence in a fixed shape, and it points at a line number the reader can check: followed by, comes after, every N seconds, numbers run in order, every X has a row for every Y, all N good runs have this line. Where the time is known, it says `within 9 seconds`: no such line ever took longer. That is rounded up. If the clocks of two lines disagree, so that the later one has the earlier time, no delay is given. Some end with a second sentence. A stopped clock: `Nothing else was written meanwhile, so the program may have been stopped.` or, if there are other lines in the silence, `122 other lines were written meanwhile.` A line whose neighbours are numbered without a gap: `The line numbers have no gap here, so it was probably never written.`
7. One full block per code, or per silence, then `and 13 more like this: nor FILE --why ch2m`. After eight blocks, one line per code, which stands where a real line has its number; after twenty of those, a count. The first block is always whole. Fewer than eight are if the screen would otherwise pass 70 lines. So the screen has a greatest height, whatever the file, and one with up to eight kinds of report never has more than 70 lines. Tables list their other holes differently: see section 6.
8. Groups are named by the characters beside the shared value: `job {?}`, `sshd[{?}]`. If there are none: `lines sharing one value, such as 9128`.

**Labels**

| Label | Meaning | Exit code |
|---|---|---|
| Missing | The habit held at least 20 times for each time it failed | 1 |
| Unusual | It held 5 to 20 times for each time it failed, and at least 20 times in all. nor cannot tell a broken habit from a rare choice. Also: a clock that stopped once or twice, and a jump in the numbers larger than the file | 0 |
| Not counted | The line may simply lie before the start or after the end of the file | 0 |

[engine.md](engine.md) section 6 defines "held" and "failed" exactly. The larger an incident, the more it looks like a choice: with 30 closing lines lost out of 845, nor says missing; with 80 lost, it says unusual, which does not fail a check; with 100 lost, it says nothing. So a check in CI should compare with good runs, and the README must say so.

**What a label is worth.** It says how well a habit held, and not that a loss was proved. On five public logs in which nobody knew of a loss, 0 of 9 reports called missing and 2 of 9 called unusual were right: [EVIDENCE.md](EVIDENCE.md) section 10. So a report is a clue, and somebody has to look at the place. The sentence `Nothing missing that nor can prove` in section 2.1 promises too much; it waits until the engine may be changed.

The audit counts *missing* only. `notice` is a promise that nor would say **missing**, not merely unusual.

### 2.1 Something unusual

The last part of the screen for a made-up mail server whose heartbeat stopped for three hours. Nothing is missing, so the exit code is 0:

```
$ nor beats.log
...
Nothing missing that nor can prove.

Unusual: 1 silence
  1095  2026-12-19 19:58:26.850 heartbeat ok
     ?  2026-12-19 {19:58:26..23:00:26} heartbeat ok   (silent for 3 hours)
  1153  2026-12-19 23:00:26.808 heartbeat ok
        Why: lines like 1095 come every 2 minutes, 1,348 times out of 1,349.
        57 other lines were written meanwhile. [jnft]

More on one of these: nor beats.log --why jnft
```

The heading counts lines, silences, or both: `Unusual: 3 lines and 1 silence`.

## 3. The evidence

```
$ nor checkout.log --why ch2m
ch2m  worker-{?} job {?} finished in {?} ms

Expected after      worker-{?} job {?} started
Same in both        the worker number and the job number
Held                845 of 846 times
Delay               9.0 seconds at most
Cannot be known     the exact time; {?} ms

Missing: 1 line
  1391  2026-12-19 14:19:14.918 worker-4 job 9127 finished in 3570 ms
  1392  2026-12-19 14:19:16.601 worker-6 job 9128 started
     ?  2026-12-19 {14:19:16..14:19:25} worker-6 job 9128 finished in {?} ms
  1393  2026-12-19 14:19:17.238 worker-5 job 9125 finished in 8576 ms

After the end of the file: 1 line
  2222  2026-12-19 14:31:23.152 worker-2 job 9445 started
     ?  2026-12-19 {14:31:23..14:31:32} worker-2 job 9445 finished in {?} ms

If this is a false report: nor checkout.log --ignore ch2m
```

## 4. A log you may not be able to trust

```
$ nor auth.log
auth.log  1,350 lines, 2026-12-19 14:00:00 to 21:39:08

If any one line were deleted:
  rebuild   75%  1,021 lines  nor would put it back, all but the exact time
  notice     1%      9 lines  nor would know it was gone, not all it said
  vanish    24%    320 lines  nor would never know
                   312 of 312  sshd[{?}]: Failed password for root from {?} port {?}
                     6 of 260  sshd[{?}]: Disconnected from {?} port {?}
                      1 of 76  sshd[{?}]: Accepted publickey for jonas from {?} port {?}
                   and 1 more kind. To see every line: nor auth.log --audit
If every line sharing one "sshd[{?}]" were deleted, nor would notice 0% (0 of 200 tried)
If every line sharing one "from {?}" were deleted, nor would notice 100% (200 of 200 tried)
Start each line with a running number, and hardly any line could vanish.
That catches accidents, not forgers.

Missing: 2 lines
   882  2026-12-19 19:00:56.276 sshd[20979]: Accepted publickey for jonas from 10.4.3.44 port 31390
     ?  2026-12-19 {19:00:56} sshd[20979]: session opened for user jonas
        Why: 75 of 76 lines like 882 are followed by this one within 1 second. [44wc]

   460  2026-12-19 16:41:12.807 sshd[20573]: session opened for user deploy
   470  2026-12-19 16:44:11.101 sshd[20573]: Disconnected from 10.4.3.18 port 48747
     ?  2026-12-19 {16:44:11} sshd[20573]: session closed for user deploy
        Why: after lines like 460 and 470, this one came 66 times within 1 second, and nothing more came once. [d7h2]

More on one of these: nor auth.log --why 44wc
```

This is the most persuasive screen in the tool. Single lines look well protected. But all 312 failed logins could go, and so could any whole session, and the log would still look complete.

`--audit` prints every line of the file with its mark and its number, in order, and nothing else:

```
$ nor auth.log --audit
vanish       1  2026-12-19 14:00:00.000 sshd[20117]: Accepted publickey for jonas from 10.4.3.56 port 33222
rebuild      2  2026-12-19 14:00:00.050 sshd[20117]: session opened for user jonas
notice       3  2026-12-19 14:00:29.040 sshd[20121]: Accepted publickey for jonas from 10.4.3.212 port 47367
rebuild      4  2026-12-19 14:00:29.090 sshd[20121]: session opened for user jonas
...
```

So this lists the 320 lines somebody could get away with deleting:

```
nor auth.log --audit | grep ^vanish
```

## 5. Comparing with good runs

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

The rules behind this screen are in [compare.md](compare.md).

- With two or more good runs, an absent line is **missing** and the exit code is 1.
- In a missing line, everything that varies between runs is printed as `{?}`, unit included.
- With one good run, every absent line is **unusual** and the exit code is 0, even if the run stopped early, with this sentence: `With only one good run, anything that happens once, such as a download, is listed too. Add a second good run to remove these.`
- Everything absent after the last line shared with the good runs folds into one `Stopped early` block. A failed run always lacks its ending. The cause is usually the single absent line before it.
- A number that changed is not a missing line. It is written as `running 36 -> 30 tests`, and only three are shown. Then `... 46 more ...`.
- Several places are counted in the heading: `Missing: 12 lines in 3 places`. At most ten are shown, the largest first, with three lines each, beginning with the line that gives the block its name. Then `and 13 more places. To see them all: nor ... --json`.
- Several places that speak of one file are one block. It begins with `34 lines from 17 places, about tests/test_chain.py`.
- Nothing missing: `Nothing missing. Every line that is in every good run is here too.` If only numbers changed: `Nothing missing. Some lines have other numbers.`
- `--why CODE` prints every line of that block, and the line of the checked log on either side.
- With one good run, the third line is `25 lines are in the good run. If any of them went missing, nor would call that unusual.`
- If all that is missing was ignored: `Nothing missing, apart from what was ignored.`
- `--audit` marks each line of the checked log as before. With one good run every mark is `vanish`, because nor then never says *missing*.

If the good runs do not repeat each other, nor compares habits. The second line of the screen says so, everything found is *unusual*, and the blocks look as in section 2:

```
The good runs share only 46% of their lines, so nor compared habits, not lines.
```

With one good run it begins `These two logs share only 46% of their lines`. Nothing is promised then, so there is no audit. Without a finding it says `Nothing unusual.` and `That does not show that the file is complete.`, or that nor found no habits in the good runs, or that the checked log is too short. `--audit` marks every line `vanish`, and the exit code is 0.

## 6. A table with missing rows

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

The number on the left is the line number in the file, header included. Only the first hole is shown between its neighbours. The others follow as `Also:`, one line for each key and stretch of time, or for each day if that takes fewer lines, at most ten, then `and 13 more places: nor sales.csv --why jgzn`, which lists them all. The rules are in [tables.md](tables.md).

- If rows could vanish for other reasons than being the first or the last, up to three reasons stand under `vanish`, each with its number of rows.
- Below the first line: `16 rows not read: wrong number of cells, line 5475, ...`. Without a grid the next line is `No grid found: no column has a row for nearly every step of another.`, followed by the dates that nor cannot read, if there are any.
- `Most at once: 2012-10-29, 23 of 24 judged.` if a quarter of the keys, and at least three, lack a row at the same step.
- Steps that nobody has, if they are too many to be called missing, are one unusual report: `Unusual: no site has a row for 240 days, in 2 stretches`, and then at most ten stretches.
- A gap in running numbers is one line: `Unusual: id skips 5 numbers: 10, 41, 58, 66, 71`.
- A total that does not match is a report of its own, unless one missing row explains it. Then that row is shown with its numbers, and for a row under `Also:` they stand in a line of their own.
- At the end: keys that stopped before the last step are `Not counted`, and keys with too many holes or too few rows are `Not judged`. Both are named: up to six, and of more the first five and how many more.
- There is no advice about running numbers, and `More on one of these` is left out.

## 7. When there is little to say

Three lines:

```
$ nor notes.txt
notes.txt  3 lines, no times

Nothing to report. 3 lines are too few to learn from; any of them could vanish.
```

So short a file is one with fewer than 23 lines. Nothing missing:

```
$ nor checkout.log --ignore ch2m --ignore qmm6
...

Nothing missing that nor can prove.
1,385 lines could vanish without a trace, so this does not show that the file is complete.

Ignored: ch2m (1 line), qmm6 (4 lines)
```

The second sentence is left out if something is unusual. No habits found:

```
$ nor good-1.log
good-1.log  25 lines, 2026-12-01T09:00:01Z to 09:00:36

Nothing to report. nor found no habits in this file, so any line could vanish.
```

## 8. Exit codes

| Code | Meaning |
|---|---|
| 0 | Nothing labelled missing, including when nothing could be learned. Always for `--why` and `--audit` |
| 1 | At least one line labelled missing or, with two or more good runs, a run that stopped early |
| 2 | nor could not do the job |

A check in CI that stays green because nothing was learned is a trap. The README shows the stricter form: `nor --json app.log | jq -e '.missing == 0 and .audit.one_line.vanish < 100'`. Both halves are needed, because a pipe hides nor's own exit code.

**Messages for exit 2**, on standard error:

```
nor: app.log: no such file
nor: dump.bin looks binary (zero byte at position 132). Nothing was read.
nor: app.log.gz is compressed. Try: zcat app.log.gz | nor
nor: one file at a time. For rotated logs: cat app.log.1 app.log | nor
nor: big.log is 6.1 GiB. nor reads up to 4 GiB. Split it by time and check each part.
nor: big.log has more than 4,294,967,295 lines. Split it by time and check each part.
nor: empty.log is empty
nor: logs is a folder. nor checks one file at a time.
nor: unknown option --lik. See nor --help
nor: no report has the code q7d9 in this file
nor: bad.log shares only 4% of its lines with the good runs. It looks like a log of something else.
nor: good-1.log.gz is compressed. Unpack it first: gunzip -k good-1.log.gz
nor: only the file to check can be a pipe: command | nor - --like good.log
```

If the fault lies with a good run, the message names that file. Positions count from 0. For a pipe, the name is `standard input`. The words are always ours, never the operating system's, because those differ from one system to the next.

## 9. JSON

`--json` prints one object. Agents and scripts can also read the plain screen, which has the same words on a terminal and in a pipe.

```json
{
  "schema": 1,
  "file": "checkout.log",
  "format": "log",
  "lines": 2229,
  "from": "2026-12-19 14:00:00.000",
  "to": "2026-12-19 14:31:29.717",
  "audit": {
    "one_line": {"rebuild": 835, "notice": 901, "vanish": 493},
    "vanish_kinds": [{"code": "p8ms", "text": "api POST /orders 201 {?}", "lines": 431, "of": 431}],
    "groups": [{"by": "job {?}", "tried": 200, "noticed": 200}]
  },
  "missing": 5,
  "reports": [
    {
      "label": "missing",
      "code": "ch2m",
      "count": 1,
      "why": "845 of 846 lines like 1392 are followed by this one within 9 seconds.",
      "because": [1392],
      "held": 845,
      "of": 846,
      "absent": [
        {
          "text": "worker-6 job 9128 finished in {?} ms",
          "parts": [{"fixed": "worker-"}, {"value": "6"}, {"fixed": " job "}, {"value": "9128"},
                    {"fixed": " finished in "}, {"unknown": true}, {"fixed": " ms"}],
          "place": [1392, 1415],
          "time": ["2026-12-19 14:19:16.601", "2026-12-19 14:19:25.601"],
          "likely": 1397
        }
      ]
    }
  ],
  "ignored": []
}
```

| Field | Meaning |
|---|---|
| `file` | The name without its folder, or `standard input` |
| `format` | `log` or `csv` |
| `lines` | Lines in the file. In a CSV these include the header |
| `from`, `to` | The first and the last time as the file writes them, or `null` if the lines carry no time. A last line without a line end may be half written, so it is left out here and in `vanish_kinds` |
| `missing` | Lines labelled missing, without those left out by `--ignore`. More than 0 means exit code 1 |
| `label` | `missing`, `unusual` or `edge`. On the screen, `edge` is *not counted* |
| `count` | How many missing lines the report stands for. 0 for a clock that stopped: it has `silent_ms` instead, the length of the silence. Also 0 if every line of the report lies in a long gap of running numbers with the same label, because the gap has counted them already |
| `vanish_kinds` | The kinds that have lines which could vanish, commonest first: how many `lines` could, `of` how many of that kind |
| `because` | The lines the reasoning rests on |
| `absent` | One entry for each missing line, also when the screen folds them into one. The scorer compares these with the line it deleted. A gap of more than 50 running numbers has one entry, with `numbers`: the first and the last that are missing |
| `text`, `parts` | The missing line without its time, first whole and then in pieces: `fixed` words of this kind of line, a `value` nor claims to know, or `unknown` |
| `or` | Only when several quite different kinds fit one gap: up to two more, each with its `text` and `parts`. The screen writes them after "or" |
| `time` | The earliest and the latest moment, or `null`. For a line that was due on a clock, both are the moment when it was due |
| `place` | The line belongs after the first number and before the second. 0 is the start of the file; `lines` + 1 is its end |
| `likely` | The line it most likely followed, judging by the usual distance from its nearest witness. The page uses it to draw the line: [page.md](page.md) section 4 |
| `ignored` | One entry for each code given with `--ignore` that names a kind of line in the file: `{"code": "qmm6", "lines": 4}`, with the missing lines left out for it. A silence counts for none, nor does a line that a long gap in the numbers has counted |
| `like` | Only with `--like`: `{"runs": 2, "shared_percent": 100, "by": "lines", "places": 0, "required": 25, "stopped_early": 9, "changed": [{"from": "added 812 packages in 12s", "to": "added 815 packages in 15s"}]}`. `places` says in how many places the good runs differ. If `by` is `habits`, only the first three are there |
| `table` | Only for a CSV: see below |

With `--audit --json` there is more, for the page and the scorer:

| Field | Meaning |
|---|---|
| `marks` | One string with one letter per line: `r`, `n` or `v`. The header of a CSV gets `v` |
| `held_by` | A list with one entry per line: `{"reasons": [...], "more": 0}`. At most two reasons why the line would be missed, and how many more there are. Each reason has its `why`, `because`, `held` and `of`, which count the file as it stands, and the pieces to word it differently: the `rule` (`between`, `after`, `before`, `clock` or `number`), the shared value it goes `by`, such as `job {?}`, and the kinds it stands `after` and `before` |
| `groups` | Each group tried also has `each`: a list of `{"lines": [12, 15], "noticed": true}`, with its lines, and whether nor would notice if all of them went. Groups with the same name have an entry each here, while the screen counts them together |

**For a CSV:**

- `lines` counts every line of the file, `one_line` only the rows. `vanish_kinds` is empty, and there is no `held_by`. `from` and `to` are the first and the last step of the grid, if they are dates or months. `missing` and `count` are numbers of rows. So is `lines` under `ignored`, which also counts what was only unusual. For steps that nobody has, and for running numbers, all three count steps and numbers.
- `table` has the names of the `columns`, `header` (always true), the `separator`, the number of `rows`, the lines that were `not_read`, and under `vanish` each reason why rows could vanish, with how many. `grid` is `null` or has the names of its `key` columns and its `step` column, `every` (`day`, `week`, `hour`, `minute`, `month` or `null`), `one_row` (false if several rows may share a key and a step), the number of `keys` and `steps`, the keys that are `not_judged`, and those that `stopped` before the end, each with its `last` step.
- Each report also has `by`: the numbers, from 1, of the columns that say which row is meant, the key first and then the step. It is empty for a total that does not match.
- Each entry of `absent` also has `cells`, one for each column: its text without quotes, or `null` if nor does not know it. `text` and `parts` are the same row as a line of the file. `time` is `null`.
- Steps that nobody has, if they are too many to be called missing, are one unusual report with an entry for each stretch. Such an entry also has `steps`, how many there are, and `until`, the last. Its key is `null`, and `count` adds up the steps.

**With `--like`**, if lines were compared:

- `reports` has one entry for each place, then one for a run that stopped early. That one has `"stopped_early": true` and the `code` `null`. `held` and `of` are the number of good runs, and `because` is empty.
- Each entry of `absent` also has `at`, its first line number in each good run, `null` where that run has other numbers in it, and `is_gone`, false if other copies of the line are left. `time` is `null`. `place` is where the first good run had the line. Jobs that run side by side end in a different order each time, so the line may belong elsewhere.
- `audit` counts the promises for the checked log. `vanish_kinds` and `groups` are empty, and so they are if habits were compared.
- With `--audit`, `marks` is there and `held_by` is not.

The example is cut short: `vanish_kinds` has four more entries, `groups` two and `reports` two. The real JSON never shortens a code or a text. All counts, line numbers and running numbers are whole numbers. Fields may be added under schema 1. Renaming or removing one means schema 2.

## 10. Codes

A code names a kind of missing line, not a report number, so it stays the same while the file grows. It is a hash of the fixed words of that kind, in four characters from `23456789bcdfghjkmnpqrstvwxz`. If two kinds in one file clash, both get five.

| | What the code is made from |
|---|---|
| A log | The fixed words of the kind |
| `--like` | The name of the block's title line, as defined in [compare.md](compare.md) section 1. `Stopped early` has no code |
| A table | The names of the grid's key and step columns. All holes of one grid share a code. For totals, the names of the columns they add up, and for running numbers the name of their column |

With `--like`, `--ignore CODE` leaves out that one line and no other. If it gave a block its name, the rest of the block is still told, under the name of its next line: those lines may be new. To be rid of a whole false block, take a good run that lacks it too.

`nor app.log --ignore qmm6` removes that kind from the reports and also from the audit, because nor no longer watches it. The screen ends with `Ignored: qmm6 (4 lines)`, or `(1 silence)`. If no kind of line in the file has the code, say so on standard error and leave the exit code alone. Teams keep the flag in their CI file, beside a comment that says why.

## 11. Colour and width

Colour has three uses: missing lines yellow, the word `vanish` red, line numbers and `Why` dim. Order of control: `--color`, then `NO_COLOR`, then whether the output is a terminal.

Everything nor writes is plain ASCII. On a terminal, lines with text from the file are cut at the window's edge with `...`; in a pipe they never are. The sentences and commands that nor adds are never cut, because they are needed whole. Rust's library cannot ask a terminal for its width, and a crate for it would be one more dependency, so nor asks `/bin/stty`, which Linux and macOS have. The variable `COLUMNS` comes first if it is set. Without either, as on Windows, the terminal wraps long lines itself. For a file that takes more than a second, show `reading... 62%` on standard error, only on a terminal. The library says after each step how much is behind it. nor itself looks at the time, because the library has no clock.

## 12. Deciding what the file is

- **CSV** if, after leaving out lines at the top that begin with `#`, at least 99 of the first 100 records split into the same two or more columns on comma, tab or semicolon, and the first record looks like names: no cell in it is a number or a date, and at most the first is empty, as in tables exported with a row number. Many logs have one comma in each line, so the first record must not look like a line of a log either: no cell of it begins with `{`, with a bracket that text follows, or with a pair such as `level=info`; none holds a time of day; and none equals the cells below it in most records but for the numbers. And a comma between the seconds and their parts, as in `14:19:16,601 INFO`, is no separator. Otherwise a log. A CSV without a header is therefore read as a log. In a file of 20 to 99 records, one may be odd as well, and in a shorter one none. There must be at least two. The first output line shows the result: `sales.csv  4,412 rows, 4 columns` or `checkout.log  2,229 lines, ...`. `--lines` reads any file as a log.
- **No times:** use line order alone and print `no times`.
- **Colour codes** in CI logs are removed before learning.
- **Standard input** is read when there is no FILE and it is not a terminal. If it is a terminal, print the help on standard error and exit with 2. With `--like` it must be written as `-`, because in CI standard input is often not a terminal and guessing would hang.

## 13. Deliberately left out

A sensitivity flag, a configuration file, an ignore file, `--format`, `--quiet`, `--fail-under`, several files at once, following a live file, gzip, an interactive screen, HTML output, and any mode that needs a server or a language model. Each can be argued for. None is needed to find a missing line.

## 14. The README

Written in session 9. In this order: what nor is, in a few sentences. How far to trust it, before the first screen. The main screen above, and how to read it. How to try it: the page, and the command. Then the tests on new logs and on real reports, where nor works well and where it does not, good runs, and scripts.

Until the release it names the install command that the page shows, because `web/install.mjs` compares the two. Session 10 puts in `cargo install norgannon` and the downloads.
