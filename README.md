# nor

**grep for what isn't there.**

A log shows you what happened. It does not show you the job that started and never finished, the heartbeat that stopped, or the line somebody deleted. `nor` reads a log, learns its habits without any setup, and points at the lines that should be there and are not.

It also tells you how far to trust it. Before it reports anything, it says which lines of your file could disappear without it noticing.

> **nor is half built.** The command already learns the habits of a log and points at lines that are missing, with a plain list for a screen. On five public logs that we developed against, it notices 52.5% of the lines when each is deleted in turn (`cargo score --every`, table in [`score/results.txt`](score/results.txt)). It does not fill in the missing words yet, and it does not know clocks or running numbers. The screen below is still a design. The numbers on it are real: a prototype found them in `checkout.log`, an invented file from which five lines were left out on purpose.

```
$ nor checkout.log
checkout.log  2,229 lines, 2026-12-19 14:00:00 to 14:31:29

If any one line were deleted:
  rebuild   37%    835 lines  nor would put it back, all but the exact time
  notice    41%    904 lines  nor would know it was gone, not all it said
  vanish    22%    490 lines  nor would never know
                   431 of 431  api POST /orders 201 {?}
                     47 of 47  cache evicted {?} entries
                     7 of 845  worker-{?} job {?} finished in {?} ms
                   and 2 more kinds. To see every line: nor checkout.log --audit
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
```

How to read it: `1392` is a line of the file, with its number. The line marked `?` is one that is not in the file. `{?}` is a part nor cannot know. `431 of 431` means that every line of that kind could go without a trace. `[q7d2]` is a short name for the report, for asking more about it or for switching it off.

## Does it work?

The prototype was tested on the files we developed against: public sample logs, 2,000 lines each, with their timestamps read by a script. Expect less on yours. Every line was deleted in turn, everything was learned again from the damaged file, and the result was compared with what had been promised beforehand.

| Of 100 deleted lines in | nor puts back | nor notices | nor never knows |
|---|---|---|---|
| OpenSSH | 66 | 28 | 6 |
| Hadoop | 67 | 13 | 20 |
| Spark | 36 | 15 | 49 |
| OpenStack | 31 | 12 | 57 |
| Linux | 25 | 3 | 72 |
| Apache | 5 | 2 | 93 |
| HDFS, Zookeeper | 0 | 0 | 100 |

They show two things.

- **It depends on the log.** Some have strong habits and some have none. That is why nor starts by telling you which kind yours is.
- **The promises hold.** nor promised to notice a line's absence about 6,000 times in these logs, and kept every promise. Small made-up logs are harder on it: there, 38 of 41,719 promises broke (`reference-engine laws`).

**How often is it wrong?** With nothing deleted, the prototype calls 17 lines missing in these 16,000. Nobody has checked whether they really are. So we also recorded five complete logs of our own, about 5,900 lines from PostgreSQL, Redis, PHP and git. Every report there is false, and there were 3.

**On logs it had never seen,** the first two of those recordings, it did worse at first: 2 broken promises and 9 false reports. Both causes were found and fixed. The other three, and one more, were recorded after that, and gave no broken promise and no line falsely called missing. [`docs/EVIDENCE.md`](docs/EVIDENCE.md) has the details.

The table and the promises come from `reference-engine score`, the number of reports from `reference-engine counts`, and the screen above from `reference-engine audit`, all in [`research/engine`](research/engine).

## What it cannot see

- **Whole stories.** Lines of one session vouch for each other. Delete all of them, and no witness is left. In the SSH log, nor noticed 32 of 200 whole sessions (`reference-engine audit`). The jobs in the screen above are an exception, because they are numbered in order.
- **Large losses.** When a tenth of all lines of one kind go at once, it looks like a choice, not an accident. nor called it missing in 4 of 38 trials, and "unusual" in 20 more (`reference-engine accidents`). Comparing with a good run is the better test there.
- **A careful forger.** Somebody who knows the habits can delete around them, and somebody who can edit the file can renumber it. nor finds accidents and careless edits. It proves nothing about tampering.
- **Things that happen once.** A line without a habit leaves no gap.

## What else is planned

- **`nor bad.log --like good.log`** compares a failed run with good ones and says what never happened: the step that was skipped, the test that did not run.
- **CSV files.** If every shop has a row for every day, nor finds the shop and the day without one.
- **A web page** where you remove a line yourself and see whether nor was right. Files you open there never leave your browser.

![A sketch of the web page. On the left: "Remove any line. I have already written down whether I will notice." On the right, a record of one night in which a removed line has been written back.](docs/pictures/page-sketch.png)

This sketch already works, with one made-up record. Download [`research/page/index.html`](research/page/index.html) and open it.

## The plan

- [`docs/ROADMAP.md`](docs/ROADMAP.md): ten sessions, from an empty project to a first release, and three more about warnings.
- [`docs/DECISIONS.md`](docs/DECISIONS.md): what was decided, why, and what was turned down.
- [`docs/EVIDENCE.md`](docs/EVIDENCE.md): what was measured, how to repeat it, and what nobody has tested.

The nearest existing tool with the same aim is [NegaLog](https://github.com/ccollicutt/negalog). There you write every rule yourself. nor learns them, and says what it cannot see.

## The name

`nor` is the logic gate that is true only when nothing is there. It is also the start of *Norgannon*, the keeper of lore in World of Warcraft, whose discs hold the record of a world. A tool that reads a record and notices what was taken out seemed like something he would keep on a shelf.

This is an independent project. It uses no art or text from the game, and has no connection with Blizzard Entertainment.

[MIT licence](LICENSE).
