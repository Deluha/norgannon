"""Check tables.py. The truth comes from the calendar or from the generator, never from it.

    python3 check_tables.py                                  invented tables only
    python3 check_tables.py FILE:KEY:STEP:EVERY [...]        real files as well

KEY may be empty for a file with one row per day and no key. EVERY is the true distance between steps: 1 for a row per day, 4 for a row every 4 years.
    python3 check_tables.py data/vermont.csv:station:date:1 data/australia.csv:station:date:1
    python3 check_tables.py elections.csv:state:year:4 hour.csv:hr:dteday:1

For each real file:
  - every step between a key's own first and last row that has no row is a true hole;
  - the holes reported must be exactly those of the keys that are at least 90% full;
  - 300 more rows are deleted together: how many are reported, and is anything false?
  - rows are deleted one at a time and everything is run again: does the audit's promise,
    "would notice" or "would never know", come true?
"""

from __future__ import annotations

import csv
import io
import random
import re
import sys
from collections import Counter, defaultdict
from concurrent.futures import ProcessPoolExecutor
from datetime import date, timedelta
from functools import lru_cache
from pathlib import Path

from tables import Result, Table, analyse, read_table, report, show_step

SEED = 20261224
SINGLES = 40  # rows deleted one at a time for each file, half of them promised "notice"

Hole = tuple[str, str]  # key and step as they are written in the file


def reported(result: Result) -> set[Hole]:
    """Holes of one key, and for a step nobody has, one hole for each judged key."""
    grid = result.grid
    if not grid:
        return set()
    holes = {(key[0], show_step(grid.kind, step)) for key, step in grid.holes}
    for step in grid.nobody:
        for key in grid.regular:
            if grid.span[key][0] < step < grid.span[key][1]:
                holes.add((key[0] if key else "", show_step(grid.kind, step)))
    return holes


def true_holes(rows: list[Hole], every: int) -> tuple[dict[str, set[str]], dict[str, float]]:
    """Per key: the steps without a row, and how full it is between its first and last."""
    have: dict[str, set[str]] = defaultdict(set)
    for key, step in rows:
        have[key].add(step)
    holes, full = {}, {}
    for key, steps in have.items():
        first, last = min(steps), max(steps)
        if "-" in first:
            days = (date.fromisoformat(last) - date.fromisoformat(first)).days
            due = [
                (date.fromisoformat(first) + timedelta(days=d)).isoformat()
                for d in range(0, days + 1, every)
            ]
        else:
            due = [str(n) for n in range(int(first), int(last) + 1, every)]
        holes[key] = set(due) - steps
        full[key] = 1 - len(holes[key]) / len(due)
    return holes, full


def without(table: Table, gone: set[int]) -> Table:
    keep = [i for i in range(len(table.rows)) if i not in gone]
    rows, lines = [table.rows[i] for i in keep], [table.line[i] for i in keep]
    return Table(table.columns, rows, lines)


@lru_cache(maxsize=1)
def analyse_file(path: str) -> tuple[Table, Result]:
    table = read_table(path)
    return table, analyse(table)


def delete_one(path: str, i: int) -> bool:
    """Delete one row, start again from nothing, and see whether the report changes for it."""
    table, before = analyse_file(path)
    after = analyse(without(table, {i}))
    if reported(after) - reported(before):
        return True
    absent = [
        sum(len(run.absent) for run in result.numbering) - (0 if result.numbering else 1)
        for result in (before, after)
    ]
    return absent[1] > absent[0]


def check_file(argument: str, pool: ProcessPoolExecutor) -> int:
    path, key, step, every = argument.rsplit(":", 3)
    with open(path, newline="", encoding="utf-8-sig") as handle:
        rows = [(row[key] if key else "", row[step]) for row in csv.DictReader(handle)]
    holes, full = true_holes(rows, int(every))
    due = {(k, s) for k, steps in holes.items() if full[k] >= 0.9 for s in steps}

    table = read_table(path)
    result = analyse(table)
    found = reported(result)
    print(
        f"\n{Path(path).name}: {len(rows):,} rows, {len(holes)} keys, {sum(f >= 0.9 for f in full.values())} of them 90% full"
    )
    if not result.grid:
        print("  NO GRID FOUND")
        return 1
    names = [table.columns[i] for i in result.grid.key_columns]
    print(
        f"  grid found: {' and '.join(names) or 'no key'} by {table.columns[result.grid.step_column]}"
    )
    print(
        f"  true holes of those keys {len(due):,}, reported {len(found):,}, both {len(due & found):,}"
    )
    if len(due) <= 5:
        print(f"  {sorted(found)}")

    rng = random.Random(SEED)
    solid = [i for i, (k, _) in enumerate(rows) if full[k] >= 0.95]
    gone = set(rng.sample(solid, min(300, len(solid) // 20)))
    left = [row for i, row in enumerate(rows) if i not in gone]
    later, _ = true_holes(left, int(every))
    again = reported(analyse(without(table, gone)))
    false = sum(s not in later[k] for k, s in again)
    seen = len({rows[i] for i in gone} & again)
    print(f"  {len(gone)} rows deleted together: {seen} reported, false reports {false}")

    verdict = result.audit.verdict
    kept = Counter()
    chosen = []
    for words in (("notice", "rebuild"), ("vanish",)):
        some = [i for i, word in enumerate(verdict) if word in words]
        chosen += rng.sample(some, min(SINGLES // 2, len(some)))
    outcome = pool.map(delete_one, [path] * len(chosen), chosen)
    for i, noticed in zip(chosen, outcome, strict=True):
        kept[verdict[i], noticed] += 1
    broken = kept["notice", False] + kept["rebuild", False]
    promised = broken + kept["notice", True] + kept["rebuild", True]
    print(f"  deleted one at a time: {promised} promised to be noticed, {broken} broken; "
          f"{kept['vanish', False] + kept['vanish', True]} said to vanish, "
          f"{kept['vanish', True]} noticed after all")  # fmt: skip
    return int(found != due or false or broken)


# --- invented tables ------------------------------------------------------------------


def shops(rng: random.Random, layout: str) -> tuple[Table, set[Hole]]:
    """A row per shop per day for 120 days, 12 shops, with 1% of the rows taken out."""
    rows, holes = [], set()
    for s in range(1, 13):
        shop = f"shop {s:02d}"
        first = 40 if layout == "one opens later" and s == 5 else 0
        for d in range(first, 120):
            day = date(2026, 1, 1) + timedelta(days=d)
            if layout == "closed on Sundays" and day.weekday() == 6:
                continue
            row = [day.isoformat(), shop, str(rng.randint(5, 400)), f"{900 * rng.random():.2f}"]
            bad_day = layout == "one bad day" and d == 60 and s <= 8
            dark = layout == "nobody for a day" and d == 60
            if bad_day or dark or (first < d < 119 and rng.random() < 0.01):
                holes.add((shop, day.isoformat()))
            else:
                rows.append(row)
    # A key's first and last rows cannot be missed: it just starts later or ends sooner.
    span: dict[str, list[str]] = defaultdict(list)
    for day, shop, *_ in rows:
        span[shop].append(day)
    holes = {(k, d) for k, d in holes if min(span[k]) < d < max(span[k])}
    rows.sort()
    return Table(["date", "shop", "units", "revenue"], rows, list(range(2, len(rows) + 2))), holes


def check_invented() -> int:
    print("invented tables, 20 of each layout: true holes, reported, both")
    wrong = 0
    layouts = ("plain", "one opens later", "closed on Sundays", "one bad day", "nobody for a day")
    for layout in layouts:
        t = Counter()
        for n in range(20):
            table, holes = shops(random.Random(f"{SEED} {layout} {n}"), layout)
            found = reported(analyse(table))
            t.update(true=len(holes), found=len(found), both=len(holes & found))
        wrong += t["true"] != t["found"] or t["true"] != t["both"]
        print(f"  {layout:<18} {t['true']:>5} {t['found']:>5} {t['both']:>5}")
    return int(wrong > 0)


def with_totals(rng: random.Random) -> list[list[str]]:
    """30 days, 12 shops, a Total row after each day and a Grand total at the end."""
    rows, all_units, all_cents = [], 0, 0
    for d in range(30):
        day = (date(2026, 6, 1) + timedelta(days=d)).isoformat()
        amounts = [(rng.randint(5, 400), rng.randint(0, 90000)) for _ in range(12)]
        for s, (units, cents) in enumerate(amounts, 1):
            rows.append([day, f"shop {s:02d}", str(units), f"{cents / 100:.2f}"])
        units, cents = (sum(column) for column in zip(*amounts, strict=True))
        rows.append([day, "Total", str(units), f"{cents / 100:.2f}"])
        all_units, all_cents = all_units + units, all_cents + cents
    return [*rows, ["", "Grand total", str(all_units), f"{all_cents / 100:.2f}"]]


def check_totals() -> int:
    """Delete one row: is it reported with the very numbers it had?"""
    found = exact = quiet = promised = 0
    for n in range(200):
        rng = random.Random(f"{SEED} totals {n}")
        rows = with_totals(rng)
        table = Table(["date", "shop", "units", "revenue"], rows, list(range(2, len(rows) + 2)))
        whole = analyse(table)
        quiet += report("t.csv", whole)[0] == 0
        i = rng.choice([i for i, row in enumerate(rows) if row[1].startswith("shop")])
        promised += whole.audit.verdict[i] == "rebuild"
        day, shop, units, revenue = rows[i]
        code, text = report("t.csv", analyse(without(table, {i})))
        found += code == 1 and f"units {units}, revenue {revenue}" in text
        line = rf"{shop}  {day}   units {units}, revenue {re.escape(revenue)}   rebuilt"
        exact += bool(re.search(line, text))
    print(f"totals rows, 200 tables: quiet when complete {quiet}, difference found {found}, "
          f"row and both numbers rebuilt exactly {exact} (promised {promised})")  # fmt: skip
    return int(quiet < 200 or exact < promised)


def main() -> int:
    if any(argument.startswith("-") for argument in sys.argv[1:]):
        print(__doc__)
        return 2
    sys.stdout = io.TextIOWrapper(sys.stdout.buffer, line_buffering=True)
    bad = check_invented() + check_totals()
    with ProcessPoolExecutor(4) as pool:
        for argument in sys.argv[1:]:
            bad += check_file(argument, pool)
    print("\nall as expected" if not bad else f"\n{bad} checks did not come out as expected")
    return int(bad > 0)


if __name__ == "__main__":
    sys.exit(main())
