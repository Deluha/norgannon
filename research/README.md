# Experiments

The evidence behind the plan. **None of this is product code.** It was written to find out whether the idea holds, and to choose the rules and limits in [`docs/`](../docs/). Read it for behaviour, do not copy it, and delete each folder when a session replaces it: [`docs/ROADMAP.md`](../docs/ROADMAP.md) says which.

| Folder | What it shows | Replaced by |
|---|---|---|
| `examples/` | Writes the example files that every screen in [`docs/command.md`](../docs/command.md) uses | Session 4 |
| `compare/` | `--like`: what good runs have and this run lacks, and the test that deletes lines from real build logs | Session 5 |
| `tables/` | Missing rows in CSV files, and the test against the calendar | Session 6 |
| `page/` | A working sketch of the web page, with its test in a real browser, and a test of ten ways to get a file out of it | Sessions 7 and 8 |
| `predict/` | Whether failures can be told in advance, on two public logs | Session 13 |

## Running them

**The engine.** Sessions 1 to 3 have replaced the prototype of the engine, and it was deleted. To see it: `git checkout 0c7e78b -- research/engine`. Its own `src/main.rs` says how to run it. The figures in [`docs/EVIDENCE.md`](../docs/EVIDENCE.md) section 1 are the prototype's. Those of the real engine are in [`score/results.txt`](../score/results.txt).

**The recordings.** Our own logs of real programs, and the script that records such logs anew, are in [`score/files/`](../score/files/SOURCES.md).

**The examples.** `python3 examples/make_examples.py FOLDER` writes nine files and checks them against known sums. To put one through the engine: `cargo run -- FOLDER/checkout.log`.

**Good runs.** `python3 compare/compare.py compare/example/skipped.log --like compare/example/good*.log`. The comment at the top of `capture.sh` explains how the real build logs were recorded.

**Tables.** `python3 tables/tables.py tables/example/shops.csv`. `fetch_ghcn.sh` downloads the weather records, `check_tables.py` tests against the calendar, and `check_groups.py` deletes whole days and whole stores.

**The page.** Open `page/index.html`. `page/make.sh` built it with the prototype, which is gone, so only the finished `index.html` still works. `node page/leak.mjs` tries to send a file out of a page like this one.

**Warnings.** Needs `pyarrow`. `predict/fetch.sh` downloads about 550 MB for research use only. Then, inside `predict/`: `python3 signs.py 3600` and `python3 fate.py`, each in about a minute.
