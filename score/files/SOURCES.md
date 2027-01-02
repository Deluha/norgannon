# Where these files are from

The logs and tables in this folder are measured by `cargo score`. All of them but the four public tables are our own work, under the licence of this repository. The scoreboard also downloads logs that may not be kept here: see [LogHub](#loghub-only-downloaded) below. Every line ends with a line feed, and git must not change that: see `.gitattributes`.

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

## Recorded for the unseen test

The test is described in section 7 of [scoreboard.md](../../docs/scoreboard.md). **The programs were chosen on 2 January 2027, before any of them was recorded,** and this list was committed first. None of them had been tried with nor.

So that nobody could prefer a program that nor might do well on, the choice was drawn. For each sort of program there were three candidates, in the order of the alphabet and counted from 0. The first eight hexadecimal digits of the SHA-256 of `cc046297d2939cac07860cc1fc3d5132e19bb1cf SORT`, which is the commit of the frozen engine, a space and the sort as it stands here, give a number. Its remainder after division by 3 says which one. If that one cannot be recorded, the next in the row takes its place, and after the last comes the first.

| Sort | Candidates | Drawn |
|---|---|---|
| `web server or proxy` | HAProxy, nginx, Squid | HAProxy |
| `queue` | Mosquitto, NATS, RabbitMQ | RabbitMQ |
| `name server` | BIND, dnsmasq, Unbound | Unbound |
| `mail server` | Dovecot, Exim, Postfix | Dovecot |
| `scheduler` | Celery, Huey, Supervisor | Supervisor |
| `backup tool` | BorgBackup, rclone, rsync | rclone |
| `build or test tool` | Ansible, Buildbot, Robot Framework | Robot Framework |

Each keeps the form of time that it writes by default.

**Robot Framework was given up.** Three in ten lines of its debug file carry no time, and its system log has a block of fifty such lines. The scorer needs a time in 99 of 100. So Ansible took its place, as the rule says.

On 2 January 2027 the seven programs did made-up work in a Linux container, for about fifty seconds. [`record_unseen.sh`](record_unseen.sh) recorded them, all in one run: `sudo ./record_unseen.sh FOLDER`. **No line was deleted, and no word was replaced.** Each log begins when its program starts and ends when it has stopped.

| File | Program | What it did | Lines |
|---|---|---|---|
| `haproxy.log` | HAProxy 2.8.30, written down by rsyslog 8.2312.0 | A web shop with three visitors at a time. One of its servers goes away three times | 875 |
| `rabbitmq.log` | RabbitMQ 3.12.1 | Shops send orders, two packers fetch them. Some break off or have a wrong password | 1,478 |
| `unbound.log` | Unbound 1.19.2 | Looks up the shop's names at two other servers, one of which is away for some of the time | 833 |
| `dovecot.log` | Dovecot 2.3.21 | Six people read their mail while new mail comes in. One of them often mistypes the password | 1,038 |
| `supervisor.log` | Supervisor 4.3.0 | Keeps the shop's programs running and starts short jobs. Some crash, and one never starts | 360 |
| `rclone.log` | rclone 1.60.1 | Fourteen backups of a folder in which files come, change and go. Twice the folder is not there | 1,562 |
| `ansible.log` | ansible-core 2.22.1 | Sets up five tills and a depot, seven times over. Some tills are closed, and printers need a second try | 404 |

- **Recorded more than once.** Three trial runs came first, before anything was scored. nor was not run on them, and none is kept. Mail was not delivered in the first, and two logs named a folder of the machine. Ansible quoted its source in lines without a time after each task that failed, so its tasks now fail only for a moment. rclone's log was made shorter and Supervisor's longer. Then all seven were recorded together, for the last time.
- **No line was dropped by a program.** HAProxy counts the lines it drops, and said 0. rsyslog, which could hold lines back when there are many, had that turned off. In the others the lines that belong together were counted: connections opened and closed, logins and their ends, programs started and ended. They agree.
- **Names.** The machine and its user are both called `shop`, and everything lies in `/srv/shop`, a folder in memory. Nothing in the logs belongs to a person. The "cookie hash" in `rabbitmq.log` is of a random cookie that was made for this run and is gone.
- **A second time in each request.** A line of HAProxy also says when the request came in. The scorer cuts out only the first time of a line, so the second one counts as a word of it.

## Written by our own scripts, with lines left out on purpose

Everything in them is invented, and the same on every run. The first two were written on 31 December 2026, the night at Corrow House on 1 January 2027.

| File | Written by | Lines | Left out |
|---|---|---|---|
| `checkout.log` | [`examples/make_examples.py`](../../examples/make_examples.py) | 2,229 | The end of job 9128, and four readings of the gauge |
| `auth.log` | The same | 1,350 | One "session opened" and one "session closed" |
| `corrow-plain.log` | [`web/record.mjs`](../../web/record.mjs), seed 2 | 353 | Nothing was deleted, but the story leaves gaps: the last visitor never puts her disc back |
| `corrow-numbered.log` | The same. Each opening of the door also has a visit number | 353 | The same |

Both are the sample of the page, and `web/build.mjs` stops if they are not what `record.mjs` writes. The night runs past midnight, so after `23:59` comes `00:00`.

`corrow.labels` holds the kind of each line of both Corrow logs, as `record.mjs` names it, one per line. nor is never shown it.

## Public tables

The MIT licence of this repository does not cover these four. `cargo score --calendar` checks them against the calendar. [`fetch_tables.sh`](fetch_tables.sh) cuts them out of their sources anew: `./fetch_tables.sh FOLDER`.

| File | Rows | SHA-256 | Retrieved |
|---|---|---|---|
| `weather.csv` | 5,803 | `c2873e8fe4aaf7b0f4693c23aac5e41e3b27b0b8f9c713595ae6d4b5a2422f21` | 1 January 2027 |
| `rivers.csv` | 5,710 | `d2c2b5db59080bf56688a00f2dfa0d54b5f6118b29ae863012285b823eff0712` | 1 January 2027 |
| `bikes.csv` | 2,168 | `35ca279da692be9cf55c99bfe8fc7fc9fd98e58e1468a87a98a4947aa02e9185` | 1 January 2027 |
| `gauges.csv` | 5,094 | `061ca7dc3bb49f37f96257238b37a4e6e3b41b6b5acbbf75e1f614faa28e17e4` | 1 January 2027 |

**`weather.csv`: weather stations in Vermont, 2023.** Cut from the Global Historical Climatology Network Daily of NOAA, version 3.35, in the public bucket `https://noaa-ghcn-pds.s3.amazonaws.com/csv/by_station/`.

- *What was done to it.* It is no longer NOAA's original data. Of the 46 stations in the script, the second half of the list. Of each, every day of 2023 that has a highest or a lowest temperature or a fall of rain, and these three values: tenths of a degree and of a millimetre. NOAA's flags are left out, and so are its other measurements. Five of the 23 stations have no such day.
- *What a hole means.* On such a day none of the three was recorded. Another measurement may have been.
- *Licence.* CC0 1.0: "There are no restrictions on the use of the data." Read on 1 January 2027 in the file from which the [Registry of Open Data on AWS](https://registry.opendata.aws/noaa-ghcn/) is made, [`noaa-ghcn.yaml`](https://github.com/awslabs/open-data-registry/blob/main/datasets/noaa-ghcn.yaml). The network refused the registry's own page and NOAA's. NOAA asks to be named, and does not endorse this project.
- *Credit.* Menne, M.J., I. Durre, B. Korzeniewski, S. McNeill, K. Thomas, X. Yin, S. Anthony, R. Ray, R.S. Vose, B.E. Gleason, and T.G. Houston, 2012: Global Historical Climatology Network - Daily (GHCN-Daily), Version 3.35. NOAA National Climatic Data Center. http://doi.org/10.7289/V5D21VHZ, 1 January 2027.

**`rivers.csv`: river gauges in New Jersey, 1977.** Mean flow of each day in cubic feet per second, from the National Water Information System of the U.S. Geological Survey. Taken from a package that the USGS publishes: [`DOI-USGS/EflowStats`](https://github.com/DOI-USGS/EflowStats), commit `b7766ed974b4c8f49d5fee03208273fe7abf87c7`, file `inst/extdata/old_code_example/ObservedStreamflowByBasin.zip`.

- *What was done to it.* The 18 gauges that have days in 1977, and every one of these days. The codes that say whether a value was approved are left out. The USGS calls some of its values provisional.
- *Licence.* Its file DESCRIPTION says that it "is in the public domain because it contains materials that originally came from the United States Geological Survey", and waives all rights with CC0 1.0. Read in that repository. The network refused the pages of the USGS itself.
- *Credit.* U.S. Geological Survey, National Water Information System, https://doi.org/10.5066/F7P55KJN.
- *No gauge here has a gap.* `gauges.csv` has some that are silent every winter.

**`bikes.csv`: bike hire in Washington, D.C., by the hour, October to December 2012.** From the [Bike Sharing Dataset](https://archive.ics.uci.edu/dataset/275/bike+sharing+dataset) of the UCI Machine Learning Repository, file `hour.csv`, whose SHA-256 is `e03de4ee4ef4dc376ac6e04bf829673c6269e8eba5c60fa121640fa2f829504f`.

- *What was done to it.* The header and every row from 1 October 2012 on, unchanged, with all columns. Its lines end with a carriage return and a line feed, as in the original. The whole file, two years, would take too long to check each time: every row of a table here is deleted once.
- *What a hole means.* No row for that hour. By the calendar 40 of 2,208 hours have none. 36 of them are on 29 and 30 October, during Hurricane Sandy.
- *Licence.* "This dataset is licensed under a Creative Commons Attribution 4.0 International (CC BY 4.0) license." Read on 1 January 2027 on the page of the dataset, linked above. The Readme in the download asks to cite the article below.
- *Credit.* Fanaee-T, Hadi, and Gama, Joao, "Event labeling combining ensemble detectors and background knowledge", Progress in Artificial Intelligence (2013): pp. 1-15, Springer Berlin Heidelberg, https://doi.org/10.1007/s13748-013-0040-3.

**`gauges.csv`: river gauges in Alaska, 2021 to 2023.** Mean flow of each day in cubic feet per second, from the [daily values service](https://waterservices.usgs.gov/nwis/dv/) of the U.S. Geological Survey.

- *What was done to it.* The six gauges with the numbers from 15238648 to 15239060, and every day that they have. The service knows 116 in Alaska. The codes beside each value are left out: they say whether it was estimated and whether it was approved. If a gauge has two instruments, the first value of a day is taken.
- *What a hole means.* The service gives no value for that day. Two of the six gauges measure nothing for about seven months, every winter. They are less than 90% full, so nor must not list those days. Of the other four, two have holes: 95 days at 15239060, and one day at 15238986.
- *Provisional values.* The USGS marks some values as provisional: they may still be revised, and nobody is liable for them. On the day of the download all of this part were marked as approved.
- *Licence.* A work of the United States Government, in the public domain. The network refused the page of the USGS that says so, as in session 6. The service's own answers state no restriction. They say only what stands above about provisional values.
- *Credit.* U.S. Geological Survey, National Water Information System, https://doi.org/10.5066/F7P55KJN.

## LogHub, only downloaded

The samples OpenSSH, Spark, Hadoop, OpenStack, Linux, Apache, HDFS and Zookeeper are part of [LogHub](https://github.com/logpai/loghub). LogHub is "freely available for research or academic work", and that does not allow us to pass it on. **Never commit these files or quote lines from them.** Some copies elsewhere carry a freer licence: do not trust it.

`cargo score --fetch` downloads two files for each sample into `score/fetched/`, which git ignores: the log, `NAME_2k.log`, and the table with the kind of each line, `NAME_2k.log_structured.csv`. They come from commit `dd61d0952749ee7963bde24220d1be5ede023033`. The SHA-256 of every file is written in `score/src/corpus/loghub.rs`, and any other file is refused.

Cite: Jieming Zhu, Shilin He, Pinjia He, Jinyang Liu, Michael R. Lyu. *Loghub: A Large Collection of System Log Datasets for AI-driven Log Analytics.* IEEE International Symposium on Software Reliability Engineering (ISSRE), 2023.
