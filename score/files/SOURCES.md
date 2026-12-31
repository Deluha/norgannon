# Where these files are from

The logs in this folder are measured by `cargo score`. All of them are our own work, under the licence of this repository. The scoreboard also downloads logs that may not be kept here: see [LogHub](#loghub-only-downloaded) below. Every line ends with a line feed, and git must not change that: see `.gitattributes`.

## Recorded from real programs, and complete

On 24 December 2026 these programs did made-up work in a Linux container, and their logs were kept whole. **No line was deleted from any of them.** So every line that nor calls missing here is a false report.

| File | Program | What it did | Lines |
|---|---|---|---|
| `postgres.log` | PostgreSQL 16.16 | A small shop: orders lock a row, take from the stock and commit. A new connection for each one | 1,823 |
| `redis.log` | Redis 7.0.15 | Clients come and go while the server saves to disk every two seconds | 825 |
| `replica.log` | Redis 7.0.15 | A second server copies a first one that keeps going away | 343 |
| `php.log` | PHP 8.3.6, its own web server | Three visitors at a time, now and then a page that is not there | 1,273 |
| `git.log` | git 2.43.0, seen through `GIT_TRACE2` | Forty-five rounds of ordinary work in a small repository | 1,680 |

[`record.sh`](record.sh) records such logs anew, in about a minute: `./record.sh FOLDER`. It needs the programs it runs. Its logs differ each time, so the figures will differ a little too.

- **Probably an earlier form of the script.** The paths in these logs begin with `/srv/shop`, and the first line of `git.log` that names its caller names `git.sh`. Today's `record.sh` works in a temporary folder and would write other paths. What the programs do is described from today's script.
- **One line without a readable time.** Line 339 of `replica.log` was written by a signal handler. The prototype's `prep.py` skips it, so older figures say 342 lines.
- **Not kept.** `record.sh` can also record pip, which downloads something different every time. That log is full of the paths of the machine it ran on.

## Written by our own scripts, with lines left out on purpose

Everything in them is invented. They were written once, on 31 December 2026, and are the same on every run.

| File | Written by | Lines | Left out |
|---|---|---|---|
| `checkout.log` | [`research/examples/make_examples.py`](../../research/examples/make_examples.py) | 2,229 | The end of job 9128, and four readings of the gauge |
| `auth.log` | The same | 1,350 | One "session opened" and one "session closed" |
| `corrow-plain.log` | [`research/page/record.mjs`](../../research/page/record.mjs), seed 1 | 339 | Nothing was deleted, but the story leaves gaps: the last visitor never puts her disc back |
| `corrow-numbered.log` | The same. Each opening of the door also has a visit number | 339 | The same |

`record.mjs` writes the time as minutes since midnight, and the night runs past the next one. Here each line begins with that time as `HH:MM`, so after `23:59` comes `00:00`.

`corrow.labels` holds the kind of each line of both Corrow logs, as `record.mjs` names it, one per line. nor is never shown it.

## LogHub, only downloaded

The samples OpenSSH, Spark, Hadoop, OpenStack, Linux, Apache, HDFS and Zookeeper are part of [LogHub](https://github.com/logpai/loghub). LogHub is "freely available for research or academic work", and that does not allow us to pass it on. **Never commit these files or quote lines from them.** Some copies elsewhere carry a freer licence: do not trust it.

`cargo score --fetch` downloads two files for each sample into `score/fetched/`, which git ignores: the log, `NAME_2k.log`, and the table with the kind of each line, `NAME_2k.log_structured.csv`. They come from commit `dd61d0952749ee7963bde24220d1be5ede023033`. The SHA-256 of every file is written in `score/src/corpus/loghub.rs`, and any other file is refused.

Cite: Jieming Zhu, Shilin He, Pinjia He, Jinyang Liu, Michael R. Lyu. *Loghub: A Large Collection of System Log Datasets for AI-driven Log Analytics.* IEEE International Symposium on Software Reliability Engineering (ISSRE), 2023.
