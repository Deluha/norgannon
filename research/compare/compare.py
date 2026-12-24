"""Say what known-good runs of a log have and this run lacks.

    python3 compare.py BAD --like GOOD [GOOD...]

How it works, in the order of the code below:

1. Every line gets a "name key" (the text with times, durations, percentages and long
   hex strings hidden) and a "digit key" (the name key with every number hidden).
2. A line is expected when its name key is in every good run. If it is not, its digit key
   is tried. If that is not in every good run either, the line is optional and is ignored.
3. Keys are counted, never put in order: parallel jobs shuffle clean runs.
4. A line that is absent, while a line of the same shape with another number is new, is
   "changed", not missing.
5. Absent lines that are neighbours in the first good run form one block.
6. Everything absent after the last line the two runs share is one block, "Stopped early".

This only makes sense for a job that does the same thing every time. The good runs answer
that: they must share 80% of their lines with each other. The checked run is not asked,
because a failing run may print a stack trace of thousands of new lines.

Exit code: 0 nothing missing (or only one good run), 1 something missing, 2 cannot compare.
"""

from __future__ import annotations

import argparse
import re
import sys
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from functools import lru_cache
from itertools import combinations
from pathlib import Path

REPEATS_ENOUGH = 0.80  # share of lines that good runs must have in common
SAME_JOB = 0.20  # below this the checked log is probably from another job
MOST_BLOCKS = 10
LINES_SHOWN = 3  # lines printed for one block before "... N more ..."

# --- 1. line keys ---------------------------------------------------------------------

COLOUR = re.compile(r"\x1b\[[0-9;]*[A-Za-z]")
TIME = r"\d{4}[-/]\d\d[-/]\d\d[T ]\d\d:\d\d:\d\d(?:[.,]\d+)?(?:Z|[+-]\d\d:?\d\d)?"
# GitHub prints "job<tab>step<tab>time text". The job and the step stay.
LEADING_TIME = re.compile(rf"^((?:[^\t]+\t){{0,2}})\s*\[?{TIME}\]?\s*")
UNIT = r"(?:ns|us|µs|ms|secs?|seconds?|minutes?|mins?|hours?|[smh])"
NUMBER_AND_UNIT = rf"\d+(?:\.\d+)?\s?{UNIT}"
DURATION = rf"\b{NUMBER_AND_UNIT}(?:\s?{NUMBER_AND_UNIT})*\b"
VOLATILE = [
    (re.compile(TIME), "<time>"),
    (re.compile(r"\b[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}\b"), "<uuid>"),
    (re.compile(r"\b(?=[0-9a-f]*\d)[0-9a-f]{8,}\b|0x[0-9a-f]+"), "<hex>"),
    # A short commit hash: seven characters, digits and letters mixed.
    (re.compile(r"\b(?=[0-9a-f]*\d)(?=\d*[a-f])[0-9a-f]{7}\b"), "<hex>"),
    # Test runners print "(12 ms)" only when a test is slow, so it goes completely.
    (re.compile(rf"\s*\((?:in )?{DURATION}\)"), ""),
    (re.compile(DURATION), "<duration>"),
    # The spaces go too, or "[ 99%]" would differ from "[100%]".
    (re.compile(r"\s*\b\d+(?:\.\d+)?\s?%"), "<percent>"),
    (re.compile(r"\[gw\d+\]"), "[worker]"),
    (re.compile(r"\s+"), " "),
]


def text_of(raw: str) -> str:
    """The line without colour codes and without its leading time."""
    return LEADING_TIME.sub(r"\1", COLOUR.sub("", raw)).replace("\t", "  ").rstrip()


@lru_cache(maxsize=1_000_000)
def name_key(text: str) -> str:
    for pattern, replacement in VOLATILE:
        text = pattern.sub(replacement, text)
    return text


VERSION = r"\d+(?:\.\d+)*"


def digit_key(name: str) -> str:
    """Every run of digits becomes one 0. A digit is kept so that shape() still sees it."""
    return re.sub(r"\d+", "0", name)


def shape(key: str) -> str:
    """The key with every number hidden, a version such as 1.2.3 counting as one number."""
    return re.sub(VERSION, "0", key)


# A key is ("name", text) or ("digit", text).
Key = tuple[str, str]


class Run:
    """One log: the lines that are not blank, their keys and how often each key occurs."""

    def __init__(self, label: str, raw_lines: list[str]):
        self.label = label
        self.total = len(raw_lines)
        self.text: list[str] = []
        self.number: list[int] = []  # line number in the file, counted from 1
        for number, raw in enumerate(raw_lines, 1):
            if text := text_of(raw):
                self.text.append(text)
                self.number.append(number)
        self.name = [name_key(text) for text in self.text]
        self.digit = [digit_key(name) for name in self.name]
        self.count: Counter[Key] = Counter(("name", key) for key in self.name)
        self.count.update(("digit", key) for key in self.digit)

    def keys(self, i: int) -> tuple[Key, Key]:
        return ("name", self.name[i]), ("digit", self.digit[i])


def read_run(path: str) -> Run:
    text = Path(path).read_text(encoding="utf-8", errors="replace")
    return Run(Path(path).name, text.split("\n")[: -1 if text.endswith("\n") else None])


# --- 2. learning ----------------------------------------------------------------------


def learn(good: list[Run]) -> dict[Key, int]:
    """Expected number of copies of every key that is in all good runs."""
    expected: dict[Key, int] = {}
    for i in range(len(good[0].text)):
        for key in good[0].keys(i):
            counts = {run.count[key] for run in good}
            if 0 not in counts:
                expected[key] = counts.pop() if len(counts) == 1 else 1
                break
    return expected


def watched_key(run: Run, i: int, expected: dict[Key, int]) -> Key | None:
    """The key that would fall short if line i of this run were deleted, if any."""
    for key in run.keys(i):
        if key in expected and run.count[key] - 1 < expected[key]:
            return key
    return None


# --- 3. checking ----------------------------------------------------------------------


@dataclass
class Shortfall:
    """What the checked run lacks."""

    short: dict[Key, int]  # copies lacking
    gone: set[Key]  # keys with no copy left at all
    changed: list[tuple[str, str]]  # (good text, new text)


def compare(good: list[Run], bad: Run, expected: dict[Key, int]) -> Shortfall:
    short = {k: n - bad.count[k] for k, n in expected.items() if bad.count[k] < n}

    # A lacking "test 7 ok" also makes "test 0 ok" lack one. Report it once.
    explained: Counter[str] = Counter()
    for (level, key), n in short.items():
        if level == "name":
            explained[digit_key(key)] += n
    for level, key in list(short):
        if level == "digit" and explained[key]:
            short[level, key] -= explained[key]
            if short[level, key] <= 0:
                del short[level, key]

    # Lines never seen in a good run, by shape. A line that an expected digit key already
    # accounts for is normal variation and must not excuse a missing line.
    known = {key for run in good for key in run.name}
    new: dict[str, list[str]] = defaultdict(list)
    for i, name in enumerate(bad.name):
        if name not in known and ("digit", bad.digit[i]) not in expected:
            new[shape(name)].append(name)
    changed = []
    gone = set()
    for key in list(short):
        candidates = new[shape(key[1])]
        while short[key] and candidates and re.search(r"\w", shape(key[1])):
            changed.append((key[1], candidates.pop(0)))
            short[key] -= 1
        if not short[key]:
            del short[key]
        elif not bad.count[key]:
            gone.add(key)
    return Shortfall(short, gone, changed)


# --- 4. blocks ------------------------------------------------------------------------


@dataclass
class Finding:
    """Lines of the first good run that the checked run lacks, reported together."""

    kind: str  # "block", "file" (joined by a shared file name), "copies" or "stopped"
    lines: list[int]  # positions in the first good run
    title: str
    after: int | None = None  # position in the checked run of the shared line before it
    note: str = field(default="")


def pick_title(first: Run, lines: list[int], gone: set[Key]) -> str:
    """The first absent line that occurs once in the good run, never '##[endgroup]'."""
    absent = [i for i in lines if any(key in gone for key in first.keys(i))]
    once = [i for i in absent if first.count["name", first.name[i]] == 1]
    return first.text[(once or absent or lines)[0]].strip()


def place(first: Run, bad: Run) -> list[int | None]:
    """For each line of the good run, its position in the checked run, copy by copy."""
    where: dict[str, list[int]] = defaultdict(list)
    for i, name in enumerate(bad.name):
        where[name].append(i)
    used: Counter[str] = Counter()
    result = []
    for name in first.name:
        spots = where[name]
        result.append(spots[used[name]] if used[name] < len(spots) else None)
        used[name] += 1
    return result


def file_like(token: str) -> bool:
    return len(token) >= 6 and bool(re.search(r"[/.]", token) and re.search(r"[A-Za-z]", token))


def merge_by_file(first: Run, blocks: list[list[int]], gone: set[Key]) -> list[Finding]:
    """Join blocks whose lines mostly mention one file that is absent everywhere."""
    mentions: dict[str, set[int]] = defaultdict(set)
    for i, text in enumerate(first.text):
        for token in set(re.split(r"\s+|::", text)):
            if file_like(token):
                mentions[token].add(i)
    findings = []
    absent = {i for block in blocks for i in block}
    absent = {i for i in absent if any(key in gone for key in first.keys(i))}
    wholly = {t: v for t, v in mentions.items() if len(v) >= 3 and v <= absent}
    while wholly:
        best: tuple[int, str, list[list[int]]] = (0, "", [])
        for token, lines in sorted(wholly.items()):
            joined = [b for b in blocks if 2 * len(lines.intersection(b)) > len(b)]
            size = sum(map(len, joined))
            if len(joined) >= 2 and size > best[0]:
                best = (size, token, joined)
        size, token, joined = best
        if not joined:
            break
        lines = sorted(i for block in joined for i in block)
        findings.append(Finding("file", lines, token, note=f"from {len(joined)} places"))
        blocks[:] = [b for b in blocks if b not in joined]
        del wholly[token]
    return findings


def group(first: Run, bad: Run, lack: Shortfall) -> list[Finding]:
    """Turn the lacking keys into findings: stopped early first, then the largest."""
    size = len(first.text)
    left = Counter(lack.short)
    spot = place(first, bad)

    def key_in(i: int, keys) -> Key | None:
        return next((key for key in first.keys(i) if key in keys), None)

    def gone(i: int) -> bool:
        return key_in(i, lack.gone) is not None

    findings = []

    # The last line both runs share. Everything expected after it never came. A tail that
    # only lacks copies of repeated lines is not proof of a stop, so one line must be gone.
    excused = {old for old, _ in lack.changed}
    shared = [
        i
        for i in range(size)
        if spot[i] is not None or not excused.isdisjoint((first.name[i], first.digit[i]))
    ]
    end = shared[-1] + 1 if shared else 0
    tail = [i for i in range(end, size) if key_in(i, left)]
    if any(gone(i) for i in tail):
        for i in tail:
            left[key_in(i, left)] -= 1
        after = spot[shared[-1]] if shared else None
        findings.append(Finding("stopped", tail, pick_title(first, tail, lack.gone), after))
    else:
        end = size

    # Neighbouring absent lines. A gap of one line is allowed, and a block runs on over
    # lines that still have some copies elsewhere, such as "##[endgroup]".
    blocks: list[list[int]] = []
    i = 0
    while i < end:
        if not gone(i):
            i += 1
            continue
        block = [i]
        while True:
            i = block[-1]
            if i + 1 < end and gone(i + 1):
                block.append(i + 1)
            elif i + 2 < end and gone(i + 2):
                block.append(i + 2)
            elif i + 1 < end and (key := key_in(i + 1, +left)) and key not in lack.gone:
                left[key] -= 1
                block.append(i + 1)
            else:
                break
        blocks.append(block)
        i += 1

    located = merge_by_file(first, blocks, lack.gone)
    for block in blocks:
        before = [spot[i] for i in range(block[0]) if spot[i] is not None]
        title = pick_title(first, block, lack.gone)
        located.append(Finding("block", block, title, before[-1] if before else None))

    # What is left has other copies in the checked run, so nor cannot say which one went.
    for key, n in (+left).items():
        if key not in lack.gone:
            where = [i for i in range(size) if key in first.keys(i)]
            note = f"{n} of {len(where)} copies"
            located.append(Finding("copies", where[:n], first.text[where[0]].strip(), note=note))
    return findings + sorted(located, key=lambda f: (-len(f.lines), f.lines[0]))


# --- 5. the report --------------------------------------------------------------------


@dataclass
class Report:
    exit_code: int
    text: str
    findings: list[Finding]
    changed: list[tuple[str, str]]


def many(n: int, thing: str) -> str:
    return f"{n:,} {thing}" + ("" if n == 1 else "s")


def show_change(old: str, new: str) -> str:
    """'running 36 tests' and 'running 30 tests' give 'running 36 -> 30 tests'."""
    a, b = (re.findall(rf"{VERSION}|\D+", key) for key in (old, new))
    if len(a) != len(b):
        return f"{old} -> {new}"
    return "".join(x if x == y else f"{x} -> {y}" for x, y in zip(a, b, strict=True))


def share_inside(a: Run, b: Run) -> float:
    """The share of a's lines that b has too."""
    names = set(b.name)
    return sum(name in names for name in a.name) / len(a.name)


def repeats(good: list[Run]) -> float:
    """How far the good runs repeat each other, going by the two that are least alike.
    The larger share counts: a run that also filled an empty cache still holds the other."""
    return min(max(share_inside(a, b), share_inside(b, a)) for a, b in combinations(good, 2))


def alike(good: Run, bad: Run) -> float:
    """The same for a run that may have failed. New lines after the last shared one are left
    out, and so is the difference in length: it may have stopped early or printed a trace."""
    names = set(good.name)
    shared = [i for i, name in enumerate(bad.name) if name in names]
    return max(len(shared) / (shared[-1] + 1), share_inside(good, bad)) if shared else 0.0


def good_runs_differ(good: list[Run]) -> int:
    """How many findings the good runs give when each is checked against the others."""
    places = 0
    for i, run in enumerate(good):
        others = good[:i] + good[i + 1 :]
        places += len(group(others[0], run, compare(others, run, learn(others))))
    return places


def show_block(first: Run, finding: Finding) -> list[str]:
    """Title first, then the lines after it, then how many are not shown."""
    texts = [first.text[i].strip() for i in finding.lines]
    start = texts.index(finding.title) if finding.title in texts else 0
    shown = texts[start : start + LINES_SHOWN]
    hidden = len(texts) - len(shown)
    lines = [f"     ?  {text}" for text in shown]
    if hidden == 1:  # as short to print as to count
        lines.insert(0 if start else len(lines), f"     ?  {texts[0 if start else -1]}")
    elif hidden:
        lines.append(f"     ?  ... {hidden:,} more ...")
    return lines


def report(good: list[Run], bad: Run) -> Report:
    first = good[0]
    several = len(good) > 1
    runs = f"{len(good)} good runs" if several else "1 good run"
    every = {1: "the good run", 2: "both good runs"}.get(len(good), f"all {runs}")
    out = [f"{bad.label}  {many(bad.total, 'line')}, compared with {runs}"]

    same = max(alike(run, bad) for run in good)
    if same < SAME_JOB:
        out.append(f"It shares almost nothing with {every}. Is it a log of the same job?")
        return Report(2, "\n".join(out), [], [])
    steady = repeats(good) if several else same
    if steady < REPEATS_ENOUGH:
        whose = "The good runs share" if several else "These two logs share"
        out.append(f"{whose} only {100 * steady:.0f}% of their lines: no two runs are alike.")
        out.append("So nor compared habits, not lines. (This script cannot; it stops here.)")
        return Report(0, "\n".join(out), [], [])

    if not several:
        out.append("With only one good run, anything that happens once, such as a download,")
        out.append("is listed too. Add a second good run to remove these.")
    else:
        places = good_runs_differ(good)
        noise = f" and differ in {many(places, 'place')}" if places else ""
        out.append(f"The good runs share {100 * steady:.0f}% of their lines{noise}.")

    expected = learn(good)
    watched = sum(watched_key(first, i, expected) is not None for i in range(len(first.text)))
    out.append(
        f"{many(watched, 'line')} {'is' if watched == 1 else 'are'} in "
        f"{'every' if several else 'the'} good run. nor would notice if any of them went missing."
    )
    out.append("")

    lack = compare(good, bad, expected)
    findings = group(first, bad, lack)
    stopped = [f for f in findings if f.kind == "stopped"]
    others = [f for f in findings if f.kind != "stopped"]
    if others:
        total = sum(len(f.lines) for f in others)
        label = "Missing" if several else "Unusual"
        out += [f"{label}: {many(total, 'line')} in {many(len(others), 'place')}", ""]
        for finding in others[:MOST_BLOCKS]:
            line = first.number[finding.lines[0]]
            seen = f"first at {first.label}:{line}"
            one = len(finding.lines) == 1
            if finding.kind == "copies":
                out.append(f"     ?  {finding.title}")
                out.append(f"        Why: {finding.note} did not come; {seen}.")
            else:
                if finding.after is not None:
                    out.append(f"{bad.number[finding.after]:>6}  {bad.text[finding.after]}")
                if finding.kind == "file":
                    n = sum(finding.title in first.text[i] for i in finding.lines)
                    mostly = "" if n == len(finding.lines) else "mostly "
                    mention = f"{len(finding.lines):,} lines {mostly}mentioning {finding.title}"
                    out.append(f"     ?  {mention}, {finding.note}")
                out += show_block(first, finding)
                has = "has" if len(good) == 1 else "have"
                out.append(
                    f"        Why: {every} {has} {'this line' if one else 'these lines'}, {seen}."
                )
            out.append("")
        if len(others) > MOST_BLOCKS:
            out += [f"and {len(others) - MOST_BLOCKS} more places", ""]
    for finding in stopped:
        n = len(finding.lines)
        what = f"{many(n, 'line')} that end{'s' if n == 1 else ''}"
        out.append(f"Stopped early: {what} {'every good run' if several else every} never came")
        if finding.after is not None:
            out.append(f"{bad.number[finding.after]:>6}  {bad.text[finding.after]}")
        texts = [first.text[i].strip() for i in finding.lines]
        if n > LINES_SHOWN + 1:  # the first two and the very last
            texts[2:-1] = [f"... {n - 3:,} more ..."]
        out += [f"     ?  {text}" for text in texts] + [""]
    if lack.changed:
        out.append(f"Changed only in its numbers: {many(len(lack.changed), 'line')}")
        out += [f"        {show_change(*pair)}" for pair in lack.changed[:LINES_SHOWN]]
        if len(lack.changed) > LINES_SHOWN:
            out.append(f"        ... {len(lack.changed) - LINES_SHOWN} more ...")
        out.append("")
    if not findings:
        out.append(f"Everything that happened in {every} happened here too.")
    return Report(int(several and bool(findings)), "\n".join(out).rstrip(), findings, lack.changed)


def main() -> int:
    parser = argparse.ArgumentParser(description="What do good runs have that this one lacks?")
    parser.add_argument("bad", help="the log to check")
    parser.add_argument("--like", nargs="+", required=True, metavar="GOOD", help="good runs")
    args = parser.parse_args()
    try:
        bad, good = read_run(args.bad), [read_run(path) for path in args.like]
    except OSError as error:
        print(f"nor: {error.filename}: {error.strerror}", file=sys.stderr)
        return 2
    for run in [bad, *good]:
        if not run.text:
            print(f"nor: {run.label} is empty", file=sys.stderr)
            return 2
    result = report(good, bad)
    print(result.text)
    return result.exit_code


if __name__ == "__main__":
    sys.exit(main())
