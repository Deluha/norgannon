"""Runs the tool logfold on the same bad runs that `nor --like` is tried on.

    python3 -I score/runs/logfold.py LOGFOLD FOLDER DEFECTS [PROJECT...]

LOGFOLD is the logfold program. FOLDER holds NAME.good1.log, NAME.good2.log, ... and
NAME.DEFECT.log. DEFECTS is the defects.txt that record.sh writes, or a JSON file. It says
which word the report must show for each defect, as in
{"cobra.skiptest.log": "TestTraverse"}. A list of words means that any of them will do.
Naming projects runs only those, so that several can run side by side.

logfold is somebody else's program. Run this as a user without rights, without a network.

logfold has many options, so four choices are tried. The table has a part for each:
  default     `logfold diff GOOD BAD`, nothing tuned
  one run     every option that helps it name absent lines: no kind is too rare, two lines are
              not folded for being merely alike (--sim-th 1), nothing is paired away (--matcher
              exact), and --new-values also lists words that are gone. --threshold-ratio is 1.02:
              one lost copy of up to 50 still shows. With 1, nearly every kind would be listed
  three runs  the same with up to three good runs. logfold does not allow --new-values here
  and masks   the same again, with a small file of rules for durations, sizes and commit numbers,
              which logfold does not fold by itself. A user would have to write such a file

The gone part is everything logfold lists that says something went away: its "disappeared"
kinds, its "changed" kinds with fewer lines than in the good runs on average, and, with
--new-values, kinds with a value that is gone. Nothing is cut off, as the JSON report is read.
logfold itself keeps only the ten most frequent gone values of each place in a line.

What counts as named, judged generously:
  a defect    its word is anywhere in the gone part: in the kind, in the example line that the
              report gives with it, or in the kind with a gone value put back in
  a line      some entry of the gone part fits the line. Digits are not compared. A masked or
              varying word fits any word. In the values section a gone value must be in the line
A commit number differs in every run, so its line is always in the gone part. "only then" leaves
out lines that were named just the same before anything was deleted. For a defect, "named, as in
clean runs" says that every entry with its word is also in the gone part of a clean run, digits
not compared: a worker number or a duration made it differ, not the defect. A kind that is gone
and a kind with a gone value are not the same entry.
A step that was left out can be named by any of its lines, as a person would understand "eslint ."
just as well as the header of that step. If the header is not in the gone part and another line
found only in that step is, the result is "named by another line". Its word must then be the whole
start of a header, "##[group]Run ...".
"""

import json
import random
import re
import subprocess
import sys
import tempfile
from collections import defaultdict
from pathlib import Path

SEED = 20261224
DELETIONS = 15  # for each project
TIME = re.compile(r"^\ufeff?\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(\.\d+)?Z ")
MASK = re.compile(r"<(?:\*|[A-Z][A-Z0-9_]*)>")  # how logfold writes a part that varies
TUNED = ["--sim-th", "1", "--matcher", "exact", "--min-count", "1", "--threshold-ratio", "1.02", "--significance", "1"]
VALUES = ["--new-values", "--values-templates", "1000000"]
MASKS = {
    "name": "units",
    "rules": [
        {"name": "unit", "pattern": r"\b[0-9]+(?:\.[0-9]+)?(?:ms|s|m|kB|MB|KiB|MiB)\b", "token": "<UNIT>"},
        {"name": "hash", "pattern": r"\b[0-9a-f]{7,40}\b", "token": "<HASH>"},
    ],
}
# name: options, and how many good runs are given
SETTINGS = {
    "default": ([], 1),
    "one run": (TUNED + VALUES, 1),
    "three runs": (TUNED, 3),
    "and masks": ([*TUNED, "--masks-file", "MASKS"], 3),  # main puts the real path in
}


def diff(program, goods, bad, options):
    """The JSON report of logfold."""
    with open(goods[0], encoding="utf-8", errors="replace") as file:
        kind = "github-actions" if TIME.match(file.readline()) else "plain"
    more = [word for good in goods[1:] for word in ("--baseline", str(good))]
    command = [program, "--no-config", "diff", str(goods[0]), str(bad), *more, "--format", kind, *options, "--json", "--quiet"]
    done = subprocess.run(command, capture_output=True, text=True, encoding="utf-8", timeout=600)
    if done.returncode:
        sys.exit(f"{' '.join(command)}\n{done.stderr}")
    return json.loads(done.stdout)


def gone_part(report, runs):
    """What the report says went away: (kind, example line, gone values by place in the line)."""
    gone = [(e["text"], e["example"] or "", {}) for e in report["disappeared"]]
    # The good runs are added up by logfold, so the count is compared with their average.
    gone += [(e["text"], e["example"] or "", {}) for e in report["changed"] if e["after_count"] * runs < e["before_count"]]
    for e in report.get("value_changes", []):
        places = {p["position"]: [v["value"] for v in p["gone"]] for p in e["positions"] if p["gone"]}
        if places:
            gone.append((e["text"], "", places))
    return gone


def all_listed(report):
    return sum(len(report.get(part, [])) for part in ("new_templates", "disappeared", "changed", "value_changes"))


def word_named(word, gone):
    for kind, example, places in gone:
        texts = [kind, example]
        for place, values in places.items():
            words = kind.split()
            if place < len(words):
                texts += [" ".join(words[:place] + [MASK.sub(lambda _: v, words[place])] + words[place + 1 :]) for v in values]
            texts += values
        if any(word in text for text in texts):
            return True
    return False


def same_digits(text):
    """The text with all numbers alike and single spaces."""
    return re.sub(r"\d+", "0", " ".join(TIME.sub("", text).split()))


def lines_of_step(header, good, bad):
    """The lines of one step of a good run that are nowhere in the bad run."""
    found, inside = set(), False
    for line in good.read_text(encoding="utf-8", errors="replace").split("\n"):
        if "##[group]Run " in line:
            inside = header in line
        elif inside:
            found.add(same_digits(line))
    left = {same_digits(line) for line in bad.read_text(encoding="utf-8", errors="replace").split("\n")}
    return {line for line in found - left if re.search("[A-Za-z]{2}", line)}


def judge(wanted, gone, noise, step):
    """Whether the gone part names the defect. Noise is the gone parts of the clean runs."""

    def entry(e):
        return same_digits(e[0]), bool(e[2])

    usual = {entry(e) for e in noise}
    hits = [e for e in gone if any(word_named(word, [e]) for word in wanted)]
    usual_hits = {entry(e) for e in noise if any(word_named(word, [e]) for word in wanted)}
    if any(entry(e) not in usual_hits for e in hits):
        return "named"
    if any(same_digits(e[1]) in step and entry(e) not in usual for e in gone):
        return "named by another line"
    return "named, as in clean runs" if hits else "NOT named"


def line_named(line, gone):
    line = TIME.sub("", line)
    plain = same_digits(line)
    for kind, example, places in gone:
        if not places and same_digits(example) == plain:
            return True
        if places and not any(value in line for values in places.values() for value in values):
            continue
        parts = re.split(f"({MASK.pattern})", " ".join(kind.split()))
        pattern = "".join(r"\S+" if MASK.fullmatch(p) else re.escape(re.sub(r"\d+", "0", p)) for p in parts)
        if re.fullmatch(pattern, plain):
            return True
    return False


def words_of(path):
    """The word for each run with a defect, by the name of its log."""
    text = path.read_text(encoding="utf-8")
    if path.suffix == ".json":
        return json.loads(text)
    lines = [line.split(" ", 2) for line in text.splitlines()]
    # logfold may cut a line of pytest before the name of the test.
    either = lambda word: [word, word.removeprefix("PASSED ")]
    return {f"{project}.{defect}.log": either(word) for project, defect, word in lines}


def check(program, options, count, goods, defects, words, row):
    """One setting on one project. Prints its rows."""

    def gone_from(path, bad):
        base = [good for good in goods if good != path][:count]
        report = diff(program, base, bad, options)
        return gone_part(report, len(base)), all_listed(report)

    # A clean run against other clean runs: whatever is listed is noise.
    quiet = {}
    for path in goods if len(goods) > 1 else []:
        quiet[path], listed = gone_from(path, path)
        row(path.stem, "clean run", len(quiet[path]), listed)

    for path in defects:
        gone, listed = gone_from(path, path)
        wanted = words.get(path.stem)
        if not wanted:
            result = "no word given"
        else:
            good = next(good for good in goods if good != path)
            headers = [word for word in wanted if word.startswith("##[group]Run ")]
            step = set().union(*(lines_of_step(word, good, path) for word in headers))
            result = judge(wanted, gone, [e for noise in quiet.values() for e in noise], step)
        row(path.stem, result, len(gone), listed)

    # One line deleted from a clean run, against the same other clean runs.
    if not quiet:
        return
    project = goods[0].stem.rpartition(".")[0]
    rng, named, only_then, sizes = random.Random(f"{SEED} {project}"), 0, 0, []
    for _ in range(DELETIONS):
        path = rng.choice(goods)
        lines = path.read_text(encoding="utf-8", errors="replace").split("\n")
        at = rng.choice([i for i, line in enumerate(lines) if TIME.sub("", line).strip()])
        with tempfile.TemporaryDirectory() as temporary:
            shorter = Path(temporary, "shorter.log")
            shorter.write_text("\n".join(lines[:at] + lines[at + 1 :]), encoding="utf-8")
            gone, listed = gone_from(path, shorter)
        sizes.append((len(gone), listed))
        if line_named(lines[at], gone):
            named += 1
            only_then += not line_named(lines[at], quiet[path])
    middle = [sorted(column)[DELETIONS // 2] for column in zip(*sizes)]
    row(f"{project}, one line deleted", f"named {named} of {DELETIONS}, only then {only_then}", *(f"~{n}" for n in middle))


def main():
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    program, folder, words = sys.argv[1], Path(sys.argv[2]), words_of(Path(sys.argv[3]))
    words = {name.removesuffix(".log"): [word] if isinstance(word, str) else word for name, word in words.items()}
    goods, defects = defaultdict(list), defaultdict(list)
    for path in sorted(folder.glob("*.log")):
        project, _, what = path.stem.rpartition(".")
        if not sys.argv[4:] or project in sys.argv[4:]:
            (goods if re.fullmatch(r"good\d+", what) else defects)[project].append(path)
    if not goods:
        sys.exit(f"no NAME.good1.log in {folder}")

    print(f"{'setting':<11} {'case':<36} {'result':<30} {'gone part':>9} {'all listed':>10}")
    with tempfile.TemporaryDirectory() as temporary:
        masks = Path(temporary, "masks.json")
        masks.write_text(json.dumps(MASKS), encoding="utf-8")
        for setting, (options, count) in SETTINGS.items():
            options = [str(masks) if option == "MASKS" else option for option in options]

            def row(case, result, gone, listed, setting=setting):
                print(f"{setting:<11} {case:<36} {result:<30} {gone:>9} {listed:>10}", flush=True)

            for project in sorted(goods):
                check(program, options, count, goods[project], defects[project], words, row)


if __name__ == "__main__":
    main()
