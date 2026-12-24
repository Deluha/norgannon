"""Check compare.py against captured runs by really deleting lines and running it again.

    python3 check_compare.py FOLDER [--jobs 4]

FOLDER holds NAME.good1.log, NAME.good2.log, ... from unchanged code, and optionally
NAME.dropstep.log, NAME.skiptest.log, NAME.dropfile.log, NAME.droptarget.log, which are
runs with a deliberate defect. capture.sh records such a folder.

What is asked:
  clean     a good run against others from the same project: the report must be empty
  one line  a line is deleted from the file: does the printed report show that line?
  promise   the one-line audit said beforehand "would notice" or "would not": was it right?
  several   3 or 10 neighbouring lines are deleted: how many of them are in the findings?
  trace     a line is replaced by a stack trace of 5,000 new lines: is that line shown?
  cut off   the end of the run is deleted: is it one "Stopped early" block?
  defects   is the dropped step the title of exactly one block?
"""

from __future__ import annotations

import argparse
import random
import re
import sys
from collections import Counter, defaultdict
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from compare import Report, Run, digit_key, learn, name_key, report, text_of, watched_key

SEED = 20261224
STEP = "##[group]Run "  # capture.sh prints this before every step

# What the defects made by capture.sh took away, as it should appear in the report.
EXPECTED_WORDS = {
    "cobra.skiptest": "TestTraverseWithTwoSubcommands",
    "click.skiptest": "test_basic_group",
    "ripgrep.skiptest": "regression::r1319",
    "click.dropfile": "tests/test_chain.py",
    "express.dropfile": ".jsonp(object)",
    "commander.dropfile": "command.hook.test.js",
    "ripgrep.droptarget": "globset",
}


def load(path: Path) -> list[str]:
    return path.read_text(encoding="utf-8", errors="replace").splitlines()


def printed(result: Report) -> set[str]:
    """Keys of the lines the reader really sees marked with '?'."""
    shown = re.findall(r"^     \?  (.*)$", result.text, re.MULTILINE)
    keys = {name_key(text) for text in shown}
    return keys | {digit_key(key) for key in keys}


def same_line(raw: str, keys: set[str]) -> bool:
    name = name_key(text_of(raw).strip())
    return name in keys or digit_key(name) in keys


def in_findings(good: Run, result: Report) -> set[str]:
    keys = {name_key(good.text[i].strip()) for f in result.findings for i in f.lines}
    return keys | {digit_key(key) for key in keys}


def stack_trace(rng: random.Random, size: int) -> list[str]:
    """Invented lines that no good run has."""
    words = "at in of error left right none thread panicked called index out bounds frame".split()
    line = lambda: [f"{rng.choice(words)}{rng.randrange(999)}" for _ in range(rng.randrange(3, 12))]
    return [" ".join(line()) for _ in range(size)]


def check_project(folder: Path, project: str, runs_given: int) -> tuple[str, int, Counter]:
    rng = random.Random(f"{SEED} {project} {runs_given}")
    raw = [load(path) for path in sorted(folder.glob(f"{project}.good*.log"))]
    runs = [Run(f"good{i}", lines) for i, lines in enumerate(raw, 1)]
    tally: Counter = Counter()
    for j, lines in enumerate(raw):
        others = [run for run in runs if run is not runs[j]]
        if len(others) < runs_given:
            continue
        solid = [i for i, line in enumerate(lines) if text_of(line)]

        def without(gone: range | list[int], good: list[Run], lines=lines) -> Report:
            hidden = set(gone)
            return report(good, Run("cut", [x for i, x in enumerate(lines) if i not in hidden]))

        for _ in range(3):
            result = report(rng.sample(others, runs_given), runs[j])
            tally["clean"] += 1
            tally["clean, false report"] += bool(result.findings)
            tally["clean, false places"] += len(result.findings)
            tally["clean, only changed numbers"] += bool(result.changed and not result.findings)

        good = rng.sample(others, runs_given)
        expected = learn(good)
        for _ in range(15):
            i = rng.choice(solid)
            result = without([i], good)
            promised = watched_key(runs[j], runs[j].number.index(i + 1), expected) is not None
            noticed = bool(result.findings)
            tally["one line"] += 1
            tally["one line, noticed"] += noticed
            tally["one line, shown"] += same_line(lines[i], printed(result))
            tally["one line, promised"] += promised
            tally["one line, promise broken"] += promised and not noticed
        for _ in range(5):
            n = rng.choice([3, 10])
            i = rng.randrange(len(lines) - n)
            gone = [x for x in range(i, i + n) if text_of(lines[x])]
            found = in_findings(good[0], without(gone, good))
            tally["several"] += len(gone)
            tally["several, found"] += sum(same_line(lines[x], found) for x in gone)
        for _ in range(3):
            i = rng.choice(solid)
            broken = [*lines[:i], *stack_trace(rng, 5000), *lines[i + 1 :]]
            result = report(good, Run("trace", broken))
            tally["trace"] += 1
            tally["trace, shown"] += same_line(lines[i], printed(result))
        for part in (0.25, 0.5, 0.75):
            result = without(range(int(part * len(lines)), len(lines)), good)
            sizes = Counter()
            for finding in result.findings:
                sizes[finding.kind == "stopped"] += len(finding.lines)
            tally["cut off"] += 1
            tally["cut off, says stopped early"] += sizes[True] > 0
            tally["cut off, lines"] += sizes.total()
            tally["cut off, lines folded"] += sizes[True]
            tally["cut off, other places"] += sum(f.kind != "stopped" for f in result.findings)
    return project, len(raw[0]), tally


def check_defects(folder: Path, project: str) -> list[str]:
    good = [Run(p.name, load(p)) for p in sorted(folder.glob(f"{project}.good*.log"))[:3]]
    out = []
    for path in sorted(folder.glob(f"{project}.*.log")):
        name = path.name.removesuffix(".log")
        defect = name.split(".")[1]
        if defect not in ("dropstep", "skiptest", "dropfile", "droptarget"):
            continue
        bad = Run(path.name, load(path))
        result = report(good, bad)
        gone = [t for t in good[0].text if t.startswith(STEP) and t not in bad.text]
        titles = [f.title for f in result.findings]
        notes = [f"{len(result.findings)} places"]
        if defect == "dropstep":
            ok = len(gone) == 1 and titles.count(gone[0]) == 1
            notes.append("dropped step is the title of one block" if ok else "STEP NOT A TITLE")
        if name in EXPECTED_WORDS:
            word = EXPECTED_WORDS[name]
            notes.append(f"{word} {'shown' if word in result.text else 'NOT SHOWN'}")
        elif defect != "dropstep":
            notes.append("command line of the step shown" if gone and gone[0] in titles else "?")
        out.append(f"{name:<20} " + ", ".join(notes))
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description="Delete lines from captured runs; ask compare.py.")
    parser.add_argument("folder", type=Path)
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--given", type=int, nargs="+", default=[1, 2, 3], help="good runs")
    args = parser.parse_args()
    counts = Counter(path.name.split(".")[0] for path in args.folder.glob("*.good*.log"))
    projects = [name for name in counts if counts[name] >= 3]
    if not projects:
        print("need at least NAME.good1.log, NAME.good2.log and NAME.good3.log", file=sys.stderr)
        return 2
    totals: dict[int, Counter] = defaultdict(Counter)
    with ProcessPoolExecutor(args.jobs) as pool:
        for given in args.given:
            print(f"\n{given} good run{'s' if given > 1 else ''} given")
            print(
                "project      lines | clean false | deleted noticed shown broken | cut off folded"
            )
            jobs = [pool.submit(check_project, args.folder, name, given) for name in projects]
            for job in jobs:
                name, size, t = job.result()
                totals[given] += t
                print(
                    f"{name:<11} {size:>6} | {t['clean']:>5} {t['clean, false report']:>5} | "
                    f"{t['one line']:>7} {t['one line, noticed']:>7} {t['one line, shown']:>5} "
                    f"{t['one line, promise broken']:>6} | {t['cut off']:>7} "
                    f"{100 * t['cut off, lines folded'] / max(1, t['cut off, lines']):>5.0f}%"
                )
            print("total:", ", ".join(f"{key} {n:,}" for key, n in totals[given].items()))
        print("\nDeliberate defects, 3 good runs given")
        for lines in pool.map(check_defects, [args.folder] * len(projects), projects):
            print("\n".join(lines))
    two = totals[2]
    return int(bool(two["clean, false report"] or two["one line, promise broken"]))


if __name__ == "__main__":
    sys.exit(main())
