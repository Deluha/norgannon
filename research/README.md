# Experiments

The evidence behind the plan. **None of this is product code.** It was written to find out whether the idea holds, and to choose the rules and limits in [`docs/`](../docs/). Read it for behaviour, do not copy it, and delete each folder when a session replaces it: [`docs/ROADMAP.md`](../docs/ROADMAP.md) says which.

| Folder | What it shows | Replaced by |
|---|---|---|
| `page/` | A test of ten ways to get a file out of a web page | Session 8 |
| `predict/` | Whether failures can be told in advance, on two public logs | Session 13 |

## Running them

**The engine.** Sessions 1 to 3 have replaced the prototype of the engine, and it was deleted. To see it: `git checkout 0c7e78b -- research/engine`. Its own `src/main.rs` says how to run it. The figures in [`docs/EVIDENCE.md`](../docs/EVIDENCE.md) section 1 are the prototype's. Those of the real engine are in [`score/results.txt`](../score/results.txt).

**The recordings.** Our own logs of real programs, and the script that records such logs anew, are in [`score/files/`](../score/files/SOURCES.md).

**Good runs.** Session 5 has replaced the script, and it was deleted. To see it: `git checkout a1ac7cc -- research/compare`. The builds it was tried on, and more, are recorded by [`score/runs/record.sh`](../score/runs/SOURCES.md).

**Tables.** Session 6 has replaced the script, and it was deleted. To see it: `git checkout c11c872 -- research/tables`. Its test against the calendar is now `cargo score --calendar`, and [`score/files/fetch_tables.sh`](../score/files/fetch_tables.sh) downloads the weather records.

**The page.** Session 7 has replaced the sketch, and it was deleted. To see it: `git checkout 540c6f7 -- research/page`, then open `index.html`. `node page/leak.mjs` tries to send a file out of a page.

**Warnings.** Needs `pyarrow`. `predict/fetch.sh` downloads about 550 MB for research use only. Then, inside `predict/`: `python3 signs.py 3600` and `python3 fate.py`, each in about a minute.
