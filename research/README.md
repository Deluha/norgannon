# Experiments

The evidence behind the plan. **None of this is product code.** It was written to find out whether the idea holds, and to choose the rules and limits in [`docs/`](../docs/). Read it for behaviour, do not copy it, and delete each folder when a session replaces it: [`docs/ROADMAP.md`](../docs/ROADMAP.md) says which.

| Folder | What it shows | Replaced by |
|---|---|---|
| `engine/` | The prototype of the engine and its strict scorer, in Rust. Behind every figure in [`docs/engine.md`](../docs/engine.md) | Sessions 1 to 3 |
| `recordings/` | Five complete logs written by real programs: PostgreSQL, Redis twice, PHP and git. Nothing was deleted from them, so every report about them is false | Session 1, which keeps them in `score/files/` |
| `examples/` | Writes the example files that every screen in [`docs/command.md`](../docs/command.md) uses | Session 4 |
| `compare/` | `--like`: what good runs have and this run lacks, and the test that deletes lines from real build logs | Session 5 |
| `tables/` | Missing rows in CSV files, and the test against the calendar | Session 6 |
| `page/` | A working sketch of the web page, with its test in a real browser, and a test of ten ways to get a file out of it | Sessions 7 and 8 |
| `predict/` | Whether failures can be told in advance, on two public logs | Session 13 |

## Running them

**The engine.** Needs Rust and Python 3.

```
cd research/engine
./fetch.sh                                   # LogHub samples, for research use only: never commit them
python3 -I prep.py samples lines             # the form the prototype reads
python3 -I prep.py recordings lines          # the same for our own recordings
cargo build --release
target/release/reference-engine counts lines/*.tsv
target/release/reference-engine score lines/OpenSSH.tsv
```

`counts` takes seconds, `score` up to two minutes for each file. `python3 -I small.py small 0 40` makes 520 small random logs, and `reference-engine laws small/*.tsv` deletes every line of each, in about two minutes. `marks` prints every line of a file with its promise. Run the program without a command to see the others.

**The recordings.** `recordings/record.sh FOLDER` records such logs anew, in about a minute. It needs the programs it runs. Its logs differ each time, so the figures will differ a little too.

**The examples.** `python3 examples/make_examples.py FOLDER` writes nine files and checks them against known sums. To put one through the engine: `python3 -I prep.py log FOLDER/checkout.log checkout.tsv`.

**Good runs.** `python3 compare/compare.py compare/example/skipped.log --like compare/example/good*.log`. The comment at the top of `capture.sh` explains how the real build logs were recorded.

**Tables.** `python3 tables/tables.py tables/example/shops.csv`. `fetch_ghcn.sh` downloads the weather records, `check_tables.py` tests against the calendar, and `check_groups.py` deletes whole days and whole stores.

**The page.** Open `page/index.html`. To build and test it again: `page/make.sh`, which needs `engine/`, Rust, Node, and Playwright with Chromium. `node page/leak.mjs` tries to send a file out of a page like this one. Once a session has deleted `engine/`, only the finished `index.html` still works.

**Warnings.** Needs `pyarrow`. `predict/fetch.sh` downloads about 550 MB for research use only. Then, inside `predict/`: `python3 signs.py 3600` and `python3 fate.py`, each in about a minute.
