# Warnings

What nor may say about failures, for sessions 11 to 13. Nothing here is built, and nothing here belongs in 0.1.0.

## 1. What a warning is

A **warning** says what happened after the same point in earlier runs. It is a count, never a promise:

```
Warning: this run has reached a point that 19 of 20 failed runs reached, and none of 40 good ones.
```

1. Say what was counted, and in how many runs. Never print a percentage of risk, and never write "will fail".
2. A warning never changes the exit code, the audit, or the words *missing* and *unusual*. The rules of [engine.md](engine.md) never see it.
3. "nor cannot tell" is an answer, with its reason: too few failed runs, no error in the file, a log cut short. Never let it look like "all is well".
4. No setting for sensitivity.
5. Every rule in [CLAUDE.md](../CLAUDE.md) still holds: whole numbers, no clock, same bytes in and out, no language model.

**Left out on purpose:** a forecast from one log alone, such as "failure likely in the next hour". It was tried and did not work: section 2.

## 2. What was tried

On 31 December 2026, with [`research/predict/`](../research/predict/), on two public logs. Rules were learned on the first half and tested on the second. [EVIDENCE.md](EVIDENCE.md) section 9 has the figures.

- **Signs before errors, in one log: no.** In 4.7 million lines of a supercomputer's log, no rule that had held at least half the time spoke again within an hour of an alert. Looking six hours ahead, 17 of 32 warnings came true, and they covered 9 of 347 alerts.
- **Learning from jobs known to have failed: perhaps.** Of 8,174 warnings, 6,560 were right, and they found 6,560 of 6,668 failed jobs. Only half of those came before the job's last line. Of the warnings that did come early, 3,274 of 4,410 were right: 74%.
- **A job that is silent for too long: no, as a sign of failure.** 1,411 right and 2,775 wrong at best.

The second result is flattering for two reasons. That log is known to be easy. And a warning before the last line may still come after the failure itself has shown.

## 3. The test comes first (session 11)

It is built before any warning, for the reason the scoreboard was: a feature that defines its own success always succeeds.

**How it is scored**

1. **Learn on the past, test on the future.** Never split at random. Leave out of the learning every run that had not ended when the test begins. Forgetting this once made 1,614 wrong warnings look like 228.
2. **A warning counts only before the failure shows.** The answer key marks the first line that shows it. Say how many lines and how much time were left.
3. **Tell causes from consequences.** Naming the second line of the same crash earns nothing.
4. **Beat two simple rivals:** warnings given at random as often as failures occur, and "an error follows an error".
5. **Count silence too:** how many failures had a warning, not only how many warnings were right.

**The files.** Made from fixed seeds, with an answer key that the generator writes and nor never sees:

| Name | What it tests |
|---|---|
| `omen` | Runs that fail some time after a real sign |
| `sudden` | Runs that fail without any sign. The right answer is silence |
| `busy` | Runs as hectic as the failing ones, or restarted on purpose, that end well. A sign found here shows activity, not trouble |
| `cascade` | One cause and many errors after it |
| `noise`, `shuffled` | From [scoreboard.md](scoreboard.md) section 5. The right answer is silence |

Then real runs: builds and tests recorded by us, good and failed, and the logs of the owner's own GitHub Actions if enough failed runs exist and hold nothing private. Read those projects, never change them. Keep a third of the real runs aside, unopened, for the verdict in session 13. LogHub stays download-only.

**Fake predictors** get the scores they deserve, as in scoreboard.md section 4: silent, always warning, one that knows the future, one that speaks only after the failure, one that repeats the last error, and one that learned from the test runs.

**The marks.** A feature ships only if, on the runs kept aside:

| Mark | Limit |
|---|---|
| Warnings that were right | at least 90% |
| Failures warned of before they show | at least 25% |
| Better than the better rival, on both | by at least 10 points |
| Warnings on `noise`, `shuffled` and `sudden` | 0 |
| Warnings on `busy` | at most 1 in 100 runs |
| Fewer than 30 failed runs kept aside | no verdict: it stays a trial |

They were chosen before anything was built. The one result above, 74%, would not pass. Session 11 may correct a mark that cannot be measured, with the owner's agreement, and commits them before session 12 starts. After that, nobody loosens one. For comparing two versions, resample whole runs, not lines, with a fixed seed, in the scorer only.

## 4. Learning from failed runs (session 12)

```
nor now.log --like good-*.log --failed bad-*.log
```

`--failed` needs `--like`. Names and layout are proposals.

- A **point** is the latest kind of line together with the set of kinds seen so far in the run.
- Find points that failed runs reached and good runs did not. Report the earliest one this run has reached, with its line number, and what usually came next in the failed runs.
- **Do not be fooled by luck.** Somebody with three failed runs and a hundred points will find a pattern by chance. If all `b` failed and none of `g` good runs reached a point, chance alone does that once in `C(b+g, b)` ways. Speak only if that number is at least 20 times the count of points tried. Work out the matching sum when only most failed runs reached it. Whole numbers, no setting. Untested.
- With too few runs, say how many more would be needed.

**On trial: slowing down.** With `--like`, compare the time each step took with the good runs: `This step took 2 seconds at most in 12 good runs, and 9 here.` State the fact. Build it only as far as the test needs, and ship it only if it passes.

## 5. Could this log have warned you? (session 13)

```
nor app.log --errors
```

For each kind of error in the file, it says what reliably came before it, or that nothing did:

```
disk {?} write failed   14 times
  Before 12 of the last 14: "disk {?} retry {?}", between 2 and 9 minutes earlier.
connection refused      31 times
  Nothing in this log came before these. You could not have known from here.
```

- The second answer will be the usual one, and is worth having. It is the audit's question again: what can this file not tell you?
- Learn from the first half of the errors, test on the second, and print only what held in both.
- What counts as an error: a line with a severity word such as `ERROR`, `FATAL` or `CRITICAL`, from one fixed list. This is the only place where nor knows any words. Keep the list out of the engine, so that law 5 of [code.md](code.md) still holds there. If the file has no such line, say so.

**On trial: overdue.** Today a job still open at the end of the file goes under "not counted". Say instead: `Job 9128 has not finished. 845 of 846 others did within 9 seconds.` Take "now" from the last time in the file, never from the clock. This is a fact and not a sign of failure: as a sign it was wrong twice as often as right. Its mark is therefore a different one: of the jobs called overdue in the made-up logs and our recordings, cut short at many places, at least 95% must not finish within twice the usual time.

## 6. Whose ideas these are

Read during planning: [LogMaster](https://arxiv.org/pdf/1003.0951) counts which events come before others, with good precision and low recall. [Le and Zhang](https://arxiv.org/pdf/2202.04301) show scores that collapse once the split follows time. [Landauer and others](https://arxiv.org/pdf/2309.02854) show that the usual test logs are too easy. [Hadadi and others](https://arxiv.org/pdf/2303.07230) predict failures very well, on average under two seconds ahead.

From the owner's other projects, as ideas only: committing the test before the result (Mirrormere), a busy but healthy control (Khuzdul), resampling to tell gain from luck (Karazhan), and causes apart from consequences (Nightwell). None of them needs to change, and nor depends on none of them.
