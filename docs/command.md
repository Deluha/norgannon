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
  --json           print everything as one JSON object
  --color WHEN     auto, always or never
  -h, --help       -V, --version

Exit code: 0 nothing missing, 1 something missing, 2 nor could not do the job.
nor never changes a file and never uses the network.
```

`--like` takes every file up to the next flag, so `nor bad.log --like good-*.log` works. If that leaves no FILE: `nor: no file to check. Put it first: nor bad.log --like good.log`, exit 2.

`nor --version` prints `norgannon 0.1.0`, because an unrelated npm package also installs a command called `nor`.

## 2. The main screen

```
$ nor checkout.log
checkout.log  2,229 lines, 2026-12-19 14:00:00 to 14:31:29

If any one line were deleted, nor would
  rebuild   37%    835 lines  put it back, all but the exact time
  notice    41%    904 lines  know it was gone, not all it said
  vanish    22%    490 lines  never know
                   431 of 431  api POST /orders 201 {?}
                     47 of 47  cache evicted {?} entries
                     7 of 845  worker-{?} job {?} finished in {?} ms
                   and 2 more kinds: nor checkout.log --audit
If every line sharing one "job {?}" were deleted, nor would notice 100% (200 of 200 tried)
Start each line with a running number, and only the first and last could vanish.
That catches accidents, not forgers.

Missing: 5 lines
  1392  2026-12-19 14:19:16.601 worker-6 job 9128 started
     ?  2026-12-19 {14:19:16..14:19:25} worker-6 job 9128 finished in {?} ms
        Why: 845 of 846 lines like 1392 are followed by this one within 9 seconds. [q7d2]

  1451  2026-12-19 14:20:00.160 queue depth 33
     ?  2026-12-19 {14:20:30..14:22:00} queue depth {?}   (4 lines)
  1608  2026-12-19 14:22:30.294 queue depth 11
        Why: lines like 1451 come every 30 seconds, 57 times out of 58. [m3xf]

Not counted: 1 line that may just fall after the end of the file.
More on one of these: nor checkout.log --why q7d2
```

Every number on this page is what the prototype found in the example files of [`research/examples/`](../research/examples/). The layout is a design, printed by nothing yet, and the four-character codes are made up.

The order never changes: the file, the audit, what is missing, what is unusual, what was not counted, what to do next. The audit comes first because it says how much silence is worth. The missing lines come last because that is where the eye rests, just above the prompt.

**The audit block**

- Three rows: rebuild, notice, vanish. Counts add up to the number of lines, percentages to 100.
- Never round to 0% or 100%. Print `under 1%` and `over 99%`, unless it is exactly none or all.
- Under `vanish`, at most three kinds of line, commonest first, then `and 12 more kinds: nor FILE --audit`.
- Then one sentence for each of the two largest kinds of group: what happens if every line sharing one job, session or address is deleted. Try every group up to 200, otherwise 200 spread evenly, and say how many were tried. This number is often 0%, and hiding it would mislead the reader who needs it most.
- Use only groups worth naming: the key ties at least two kinds of line together, and at least half of its values are seen twice. Otherwise the screen talks about lines that share a duration.
- When more than 5% of lines could vanish, one piece of advice, as above. Leave it out below 23 lines: a rule must guard more than 20 lines to promise anything, and the first and last never count. Say *start each line*, because nor looks for the number near the beginning.
- Every line is audited, at any size. Only the group test may sample.

**A report block**

1. Print only the lines the reasoning rests on, with their line numbers. More context belongs in `--why`.
2. Real lines are copied byte for byte. A missing line has `?` where a real one has its number, so it reads without colour and cannot be pasted somewhere as a real line.
3. Braces hold whatever nor cannot know: `{?}` for a word or for the rest of a line, as in `#1234 {?}`, `{14:19:16..14:19:25}` for a time. The time runs from the line before the gap to the line after it, but no further than the longest delay ever seen. For lines due on a clock it runs from the first moment to the last. If both ends fall in the same second, print it once.
4. Several missing lines of one kind in one place fold into one, with `(4 lines)`. A long gap in running numbers is one report too: `?  #1234 to #1533 {?}   (300 lines)`. If another rule names some of those lines, they are printed as well but counted once. For a clock that stopped, give the length of the silence: `?  2026-12-19 {10:01:12..13:00:41} heartbeat ok   (silent for 3 hours)`.
5. Several rules pointing at the same missing line make one report. Quote the rule with the narrowest time.
6. `Why` is one sentence in a fixed shape, and it points at a line number the reader can check: followed by, comes after, every N seconds, numbers run in order, every X has a row for every Y, all N good runs have this line. Two of them end with a second sentence. A stopped clock: `The program may have been stopped.` A line whose neighbours are numbered without a gap: `The line numbers have no gap here, so it was probably never written.`
7. One full block per code, then `and 13 more like this: nor FILE --why q7d2`. After eight blocks, one line per code; after twenty of those, a count. So the screen has a greatest height, whatever the file.
8. Groups are named by the characters beside the shared value: `job {?}`, `sshd[{?}]`. If there are none: `lines sharing one value, such as 9128`.

**Labels**

| Label | Meaning | Exit code |
|---|---|---|
| Missing | The habit held at least 20 times for each time it failed | 1 |
| Unusual | It held 5 to 20 times for each time it failed, and at least 20 times in all. nor cannot tell a broken habit from a rare choice. Also: a clock that stopped once or twice, and a jump in the numbers larger than the file | 0 |
| Not counted | The line may simply lie before the start or after the end of the file | 0 |

[engine.md](engine.md) section 6 defines "held" and "failed" exactly. The larger an incident, the more it looks like a choice: with 30 closing lines lost out of 845, nor says missing; with 80 lost, it says unusual, which does not fail a check; with 100 lost, it says nothing. So a check in CI should compare with good runs, and the README must say so.

The audit counts *missing* only. `notice` is a promise that nor would say **missing**, not merely unusual.

## 3. The evidence

```
$ nor checkout.log --why q7d2
q7d2  worker-{?} job {?} finished in {?} ms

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

If this is a false report: nor checkout.log --ignore q7d2
```

## 4. A log you may not be able to trust

```
$ nor auth.log
auth.log  1,350 lines, 2026-12-19 14:00:00 to 21:39:08

If any one line were deleted, nor would
  rebuild   76%  1,027 lines  put it back, all but the exact time
  notice     1%      9 lines  know it was gone, not all it said
  vanish    23%    314 lines  never know
                   312 of 312  sshd[{?}]: Failed password for root from {?} port {?}
                      1 of 76  sshd[{?}]: Accepted publickey for jonas from {?} port {?}
                      1 of 76  sshd[{?}]: session closed for user jonas
If every line sharing one "sshd[{?}]" were deleted, nor would notice under 1% (1 of 200 tried)
If every line sharing one "from {?}" were deleted, nor would notice 100% (200 of 200 tried)
Start each line with a running number, and only the first and last could vanish.
That catches accidents, not forgers.

Missing: 2 lines
   882  2026-12-19 19:00:56.276 sshd[20979]: Accepted publickey for jonas from 10.4.3.44 port 31390
     ?  2026-12-19 {19:00:56} sshd[20979]: session opened for user jonas
        Why: 75 of 76 lines like 882 are followed by this one within 1 second. [h5kc]

   460  2026-12-19 16:41:12.807 sshd[20573]: session opened for user deploy
   470  2026-12-19 16:44:11.101 sshd[20573]: Disconnected from 10.4.3.18 port 48747
     ?  2026-12-19 {16:44:11} sshd[20573]: session closed for user deploy
        Why: 66 of 67 times, 460 and 470 are followed by this one within 1 second. [w2hj]
```

This is the most persuasive screen in the tool. Single lines look well protected. But all 312 failed logins could go, and so could nearly any whole session, and the log would still look complete.

`--audit` prints one mark per input line, in order, and nothing else. So this lists every line somebody could get away with deleting:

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
     ?  test  Migrate  applied 0042_ledger ({?} ms)
        Why: both good runs have this line, first at good-1.log:6. [t8vn]

Stopped early: 9 lines that end every good run never came
    15  test  Test  PASS orders lists orders (14 ms)
     ?  test  Test  PASS ledger posts entry ({?} ms)
     ?  test  Test  PASS ledger balances to zero ({?} ms)
     ?  ... 6 more ...
     ?  test  Deploy  staging is live

Changed: 1 line
        test  Install  added 812 -> 815 packages in {?}
```

The rules behind this screen are in [compare.md](compare.md).

- With two or more good runs, an absent line is **missing** and the exit code is 1.
- With one good run, every absent line is **unusual** and the exit code is 0, with this sentence: `With only one good run, anything that happens once, such as a download, is listed too. Add a second good run to remove these.`
- Everything absent after the last line shared with the good runs folds into one `Stopped early` block. A failed run always lacks its ending. The cause is usually the single absent line before it.
- A number that changed is not a missing line: `Changed: running 36 tests -> running 30 tests`.

## 6. A table with missing rows

```
$ nor sales.csv
sales.csv  4,412 rows, 4 columns
One row per store per day: 48 stores, 92 days, 99.9% full.

If any one row were deleted, nor would
  rebuild    0%      0 rows  put it back
  notice    98%  4,316 rows  know it was gone, not all it said
  vanish     2%     96 rows  never know: the first and the last row of each store
If every row of one day were deleted, nor would notice 98% (90 of 92 tried)
If every row of one store were deleted, nor would notice 0% (0 of 48 tried)

Missing: 4 rows
  1447  2026-10-01,106,336,8903.71
     ?  2026-10-01,107,{?},{?}
  1448  2026-10-01,108,330,11282.65

  3582  2026-11-14,130,174,6147.36
     ?  2026-11-14,131,{?},{?}   (3 rows, one for each day to 2026-11-16)
  3583  2026-11-14,132,225,6831.34
        Why: 48 stores each have a row for nearly all 92 days: 4,412 of 4,416. [c9rk]
```

The number on the left is the line number in the file, header included. The rules are in [tables.md](tables.md).

## 7. When there is little to say

Three lines:

```
$ nor notes.txt
notes.txt  3 lines, no times

Nothing to report. 3 lines are too few to learn from; any of them could vanish.
```

Nothing missing:

```
Nothing missing that nor can prove.
490 lines could vanish without a trace, so this does not show that the file is complete.
```

No habits found:

```
Nothing to report. nor found no habits in this file, so any line could vanish.
```

## 8. Exit codes

| Code | Meaning |
|---|---|
| 0 | Nothing labelled missing, including when nothing could be learned. Always for `--why` and `--audit` |
| 1 | At least one line labelled missing, or a run that stopped early |
| 2 | nor could not do the job |

A check in CI that stays green because nothing was learned is a trap. The README shows the stricter form: `nor --json app.log | jq -e '.audit.one_line.vanish < 100'`.

**Messages for exit 2**, on standard error:

```
nor: app.log: no such file
nor: dump.bin looks binary (zero byte at position 132). Nothing was read.
nor: app.log.gz is compressed. Try: zcat app.log.gz | nor
nor: one file at a time. For rotated logs: cat app.log.1 app.log | nor
nor: big.log is 6.1 GiB. nor reads up to 4 GiB. Split it by time and check each part.
nor: no report has the code q7d9 in this file
nor: bad.log shares only 4% of its lines with the good runs. It looks like a log of something else.
```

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
    "one_line": {"rebuild": 835, "notice": 904, "vanish": 490},
    "vanish_kinds": [{"code": "p4ns", "text": "api POST /orders 201 {?}", "lines": 431}],
    "groups": [{"by": "job {?}", "tried": 200, "noticed": 200}]
  },
  "missing": 5,
  "reports": [
    {
      "label": "missing",
      "code": "q7d2",
      "count": 1,
      "text": "worker-6 job 9128 finished in {?} ms",
      "parts": [{"fixed": "worker-"}, {"value": "6"}, {"fixed": " job "}, {"value": "9128"},
                {"fixed": " finished in "}, {"unknown": true}, {"fixed": " ms"}],
      "time": ["2026-12-19 14:19:16.601", "2026-12-19 14:19:25.601"],
      "place": [1392, 1415],
      "because": [1392],
      "why": "845 of 846 lines like 1392 are followed by this one within 9 seconds.",
      "held": 845,
      "of": 846
    }
  ],
  "ignored": []
}
```

| Field | Meaning |
|---|---|
| `format` | `log` or `csv` |
| `label` | `missing`, `unusual` or `edge` |
| `count` | How many missing lines the report stands for. 0 for a clock that stopped: it has `silent_ms` instead, the length of the silence |
| `numbers` | Only for a gap in running numbers: the first and the last that are missing |
| `place` | The line belongs after the first number and before the second. 0 is the start of the file; `lines` + 1 is its end |
| `because` | The lines the reasoning rests on |
| `parts` | The text in pieces: `fixed` words of this kind of line, a `value` nor claims to know, or `unknown` |
| `marks` | Only with `--audit --json`: one letter per line, `r`, `n` or `v` |
| `held_by` | Only with `--audit --json`: for each line, at most two reasons why it would be missed, each with its `why` and `because`, and how many `more` there are. The page needs these |
| `like` | Only with `--like`: `{"runs": 2, "shared_percent": 100, "required": 25, "stopped_early": 9, "changed": []}` |
| `table` | Only for a CSV with a grid: its key columns, step column, step, and the keys that were not judged |

The example is cut short: `vanish_kinds` has four more entries and `reports` two. The real JSON never shortens a code or a text. Fields may be added under schema 1. Renaming or removing one means schema 2.

## 10. Codes

A code names a kind of missing line, not a report number, so it stays the same while the file grows. It is a hash of the fixed words of that kind, in four characters from `23456789bcdfghjkmnpqrstvwxz`. If two kinds in one file clash, both get five.

`nor app.log --ignore m3xf` removes that kind from the reports and also from the audit, because nor no longer watches it. The screen ends with `Ignored: m3xf (4 lines)`. If a code matches nothing, say so on standard error and leave the exit code alone. Teams keep the flag in their CI file, beside a comment that says why.

## 11. Colour and width

Colour has three uses: missing lines yellow, the word `vanish` red, line numbers and `Why` dim. Order of control: `--color`, then `NO_COLOR`, then whether the output is a terminal.

Everything nor writes is plain ASCII. On a terminal, long lines are cut at the window's edge with `...`; in a pipe they never are. For a file that takes more than a second, show `reading... 62%` on standard error, only on a terminal.

## 12. Deciding what the file is

- **CSV** if the first 100 records split into the same two or more columns on comma, tab or semicolon, and the first record looks like names. Otherwise a log. The first output line shows the result, such as `4,412 rows, 4 columns`.
- **No times:** use line order alone and print `no times`.
- **Colour codes** in CI logs are removed before learning.
- **Standard input** is read when there is no FILE and it is not a terminal. With `--like` it must be written as `-`, because in CI standard input is often not a terminal and guessing would hang.

## 13. Deliberately left out

A sensitivity flag, a configuration file, an ignore file, `--format`, `--quiet`, `--fail-under`, several files at once, following a live file, gzip, an interactive screen, HTML output, and any mode that needs a server or a language model. Each can be argued for. None is needed to find a missing line.

## 14. The finished README's first screen

Written into `README.md` in session 9, with the real output of the real command:

1. `nor`: grep for what isn't there.
2. Two sentences: it learns the habits of a log or CSV, then shows the lines that should be there and are not. No setup, no rules to write, no network.
3. The main screen above.
4. "Numbered lines are in your file. `?` lines are not, and `{?}` is what nor cannot know."
5. `cargo install norgannon`, the download page, and the note about the npm command of the same name.

Then: Compare with good runs. Can I trust this log? What nor cannot see. For agents. Name and credits.
