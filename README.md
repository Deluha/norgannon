# nor

**grep for what isn't there.**

A log shows you what happened. It does not show you the job that started and never finished, the heartbeat that stopped, or the line somebody deleted. `nor` reads a log, learns its habits without any setup, and points at the lines that should be there and are not.

It also tells you how far to trust it. Before it reports anything, it says which lines of your file could disappear without it noticing.

> **Nothing is built yet.** This repository holds the plan, and the experiments the plan rests on. The screen below is a design. The numbers on it are real: they come from a prototype.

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
```

## Does it work?

The prototype was tested on public sample logs, 2,000 lines each. Every line was deleted in turn, everything was learned again from the damaged file, and the result was compared with what had been promised beforehand.

| Log | Noticed | Put back word for word |
|---|---|---|
| OpenSSH | 92% | 67% |
| Hadoop | 80% | 67% |
| Spark | 51% | 36% |
| OpenStack | 42% | 31% |
| Linux | 27% | 25% |
| Apache | 7% | 5% |
| HDFS, Zookeeper | 0% | 0% |

These figures come from `reference-engine score` in [`research/engine`](research/engine). They show two things.

- **It depends on the log.** Some have strong habits and some have none. That is why nor starts by telling you which kind yours is.
- **The promises hold.** About 5,950 times nor promised to notice a line's absence in these logs. It kept every one.

## What it cannot see

- **Whole stories.** Lines of one session vouch for each other. Delete all of them, and no witness is left. In the SSH log, nor noticed 32 of 200 whole sessions.
- **A careful forger.** Somebody who knows the habits can delete around them, and somebody who can edit the file can renumber it. nor finds accidents and careless edits. It proves nothing about tampering.
- **Things that happen once.** A line without a habit leaves no gap.

## What else is planned

- **`nor bad.log --like good.log`** compares a failed run with good ones and says what never happened: the step that was skipped, the test that did not run.
- **CSV files.** If every shop has a row for every day, nor finds the shop and the day without one.
- **A web page** where you remove a line yourself and see whether nor was right. Files you open there never leave your browser.

![A sketch of the web page. On the left: "Remove any line. I have already written down whether I will notice." On the right, a record of one night in which a removed line has been written back.](docs/pictures/page-sketch.png)

This sketch already works, with one made-up record. Download [`research/page/index.html`](research/page/index.html) and open it.

## The plan

- [`docs/ROADMAP.md`](docs/ROADMAP.md): ten sessions, from an empty project to a first release.
- [`docs/DECISIONS.md`](docs/DECISIONS.md): what was decided, why, and what was turned down.
- [`docs/EVIDENCE.md`](docs/EVIDENCE.md): what was measured, how to repeat it, and what nobody has tested.

## The name

`nor` is the logic gate that is true only when nothing is there. It is also the start of *Norgannon*, the keeper of lore in World of Warcraft, whose discs hold the record of a world. A tool that reads a record and notices what was taken out seemed like something he would keep on a shelf.

This is an independent project. It uses no art or text from the game, and has no connection with Blizzard Entertainment.

[MIT licence](LICENSE).
