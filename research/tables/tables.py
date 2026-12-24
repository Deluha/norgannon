"""Find rows that should be in a CSV file and are not.

    python3 tables.py FILE.csv

The rule: if every key (a station, a shop) has a row for nearly every step (a day, an
hour), then a missing pair of key and step is a missing row. Nothing is configured; the
key and step columns are found by trying them. In the order of the code below:

1. Read the file and decide what each column holds.
2. Totals rows ("Total") that really sum the rows above them are set aside and used later.
3. Find the best grid of key columns by step column. If there is none, a file with one row
   per day (hour, month) and no key column is a grid with a single key.
4. List the holes, the steps nobody has, and what could not be judged.
5. Compare totals with their parts, and look for gaps in running numbers.
6. The audit: would each row be noticed if it were deleted?

Exit code: 0 nothing missing, 1 something missing, 2 the file cannot be read.
"""

from __future__ import annotations

import csv
import itertools
import re
import sys
from bisect import bisect_left, bisect_right
from collections import Counter, defaultdict
from dataclasses import dataclass, field
from datetime import datetime, timedelta
from decimal import Decimal, InvalidOperation
from pathlib import Path

MIN_ROWS = 20
MIN_KEYS = 3
MIN_STEPS = 5
READABLE = 0.99  # share of a column's cells that must fit its type
ONE_ROW_PER_CELL = 0.995
REGULAR = 0.90  # share of its expected steps a key must have to be judged
REGULAR_KEYS = 0.50  # share of all keys that must be regular
STEP_EXPECTED = 0.50  # share of the active keys that must have a step
EQUAL_GAPS = 0.95  # share of equal gaps between steps for a steady rhythm
FEW_STEPS = 0.05  # steps nobody has are only reported one by one below this share
MOST_SHOWN = 10
DAY = 86400

# --- 1. reading -----------------------------------------------------------------------


@dataclass
class Table:
    columns: list[str]
    rows: list[list[str]]
    line: list[int]  # line number in the file of each row
    odd: list[int] = field(default_factory=list)  # lines with another number of cells
    odd_cells: list[set[str]] = field(default_factory=list)  # and what is in them


def read_table(path: str) -> Table:
    """Comma, semicolon or tab; '#' lines before the header are skipped."""
    with open(path, newline="", encoding="utf-8-sig", errors="replace") as handle:
        lines = handle.read().splitlines(keepends=True)
    skip = 0
    while skip < len(lines) and lines[skip].startswith("#"):
        skip += 1
    head = "".join(lines[skip : skip + 20])
    delimiter = max(",;\t", key=head.count)
    reader = csv.reader(lines[skip:], delimiter=delimiter)
    records = [(skip + reader.line_num, record) for record in reader if record]
    if not records:
        return Table([], [], [])
    header = records[0][1]
    if any(parse_time(cell) or number(cell) is not None for cell in header):
        header = [f"column {i}" for i in range(1, len(header) + 1)]  # there is no header
    else:
        records = records[1:]
    fits = [(n, record) for n, record in records if len(record) == len(header)]
    odd = [(n, set(record)) for n, record in records if len(record) != len(header)]
    lines = [n for n, _ in fits]
    return Table(
        header, [record for _, record in fits], lines, [n for n, _ in odd], [c for _, c in odd]
    )


def number(cell: str) -> Decimal | None:
    if not re.fullmatch(r"\s*-?\d+(\.\d+)?\s*", cell):
        return None
    try:
        return Decimal(cell.strip())
    except InvalidOperation:
        return None


ISO_TIME = re.compile(
    r"(\d{4})-(\d\d)-(\d\d)(?:[T ](\d\d):(\d\d)(?::(\d\d)(?:\.\d+)?)?(?:Z|[+-]\d\d:?\d\d)?)?"
)


def parse_time(cell: str) -> tuple[str, int] | None:
    """("date", seconds) or ("month", months). An offset from UTC is read as written."""
    cell = cell.strip()
    try:
        if match := ISO_TIME.fullmatch(cell):
            parts = [int(x or 0) for x in match.groups()]
            moment = datetime(*parts)
            return "date", moment.toordinal() * DAY + parts[3] * 3600 + parts[4] * 60 + parts[5]
        if re.fullmatch(r"\d{4}-(0[1-9]|1[0-2])", cell):
            return "month", int(cell[:4]) * 12 + int(cell[5:]) - 1
    except ValueError:
        pass
    return None


@dataclass
class Column:
    name: str
    kind: str  # "date", "month", "integer", "decimal", "text" or "patchy" (too many blanks)
    cells: tuple[str, ...]
    values: list[int | None] | None = None  # for date, month and integer
    distinct: int = 0


def describe(name: str, cells: tuple[str, ...]) -> Column:
    distinct = len(set(cells))
    filled = [cell for cell in cells if cell not in ("", "NA")]
    enough = READABLE * len(cells)
    if not cells or len(filled) < enough:
        return Column(name, "patchy", cells, None, distinct)
    sample = filled[:200]
    for kind in ("date", "month"):
        times = [parse_time(cell) for cell in sample]
        if sum(t is not None and t[0] == kind for t in times) >= READABLE * len(sample):
            times = [parse_time(cell) for cell in cells]
            values = [t[1] if t and t[0] == kind else None for t in times]
            if len(values) - values.count(None) >= enough:
                return Column(name, kind, cells, values, distinct)
    whole = [int(c) if re.fullmatch(r"-?\d{1,15}", c) else None for c in cells]
    if len(whole) - whole.count(None) >= enough:
        return Column(name, "integer", cells, whole, distinct)
    numeric = sum(number(cell) is not None for cell in sample)
    return Column(name, "decimal" if numeric > 0.9 * len(sample) else "text", cells, None, distinct)


# --- 2. totals rows -------------------------------------------------------------------

TOTAL_WORDS = {"total", "totals", "grand total", "subtotal", "sum", "all"}


@dataclass
class Totals:
    rows: set[int]  # positions of the totals rows
    summed: list[int]  # columns whose totals are really sums
    block: dict[int, int]  # ordinary row -> its totals row
    short: list[tuple[int, dict[int, Decimal]]]  # totals row, column -> amount lacking


def find_totals(table: Table) -> Totals | None:
    """Totals rows count only if at least 5, and 80% of them, match the rows above."""
    marked = {
        i
        for i, row in enumerate(table.rows)
        if any(cell.strip().lower() in TOTAL_WORDS for cell in row)
    }
    if len(marked) < 5:
        return None
    blocks: list[tuple[int, list[int]]] = []
    open_rows: list[int] = []
    for i in range(len(table.rows)):
        if i not in marked:
            open_rows.append(i)
        elif open_rows:  # a grand total directly below a total has no block of its own
            blocks.append((i, open_rows))
            open_rows = []
    lacking: dict[int, dict[int, Decimal]] = defaultdict(dict)
    summed = []
    for c in range(len(table.columns)):
        differences = {}
        for total, members in blocks:
            parts = [number(table.rows[i][c]) for i in [total, *members]]
            if None not in parts:
                differences[total] = parts[0] - sum(parts[1:])
        matches = sum(d == 0 for d in differences.values())
        if matches >= 5 and matches >= 0.8 * len(blocks):
            summed.append(c)
            for total, d in differences.items():
                if d:
                    lacking[total][c] = d
    if not summed:
        return None
    block = {i: total for total, members in blocks for i in members}
    return Totals(marked, summed, block, sorted(lacking.items()))


# --- 3. the grid ----------------------------------------------------------------------


@dataclass
class Grid:
    key_columns: list[int]
    step_column: int
    kind: str
    one_row: bool  # one row per cell; otherwise several rows may share a cell
    have: dict[tuple, set[int]]  # key -> the steps it has
    span: dict[tuple, tuple[int, int]]  # first and last step of each key
    regular: list[tuple]  # keys that are judged
    fill: dict[tuple, tuple[int, int]]  # key -> (steps present, steps expected)
    closed: dict[tuple, set[int]]  # weekdays on which a key never has rows
    steps: list[int]  # expected steps, sorted
    holes: list[tuple[tuple, int]]
    nobody: list[int]  # steps of the rhythm that no key has
    size: int  # usual distance between steps
    present: Counter  # step -> keys that have it
    active: dict[int, int]  # step -> keys whose own span covers it
    forced: set[int]  # steps expected by the rhythm although under half of the keys have them

    def expects(self, key: tuple, step: int) -> bool:
        return not (self.closed.get(key) and (step // DAY) % 7 in self.closed[key])


def is_years(column: Column) -> bool:
    known = [v for v in column.values if v is not None]
    return column.kind == "integer" and min(known) >= 1700 and max(known) <= 2100


def is_few(n: int, steps: list[int]) -> bool:
    return n <= max(1, FEW_STEPS * len(steps))


def fit(keys: list[tuple], step: Column, step_column: int, key_columns: list[int]) -> Grid | None:
    """Test one choice of key and step columns."""
    timed = step.kind in ("date", "month")
    calendar = timed or is_years(step)
    have: dict[tuple, set[int]] = defaultdict(set)
    for key, value in zip(keys, step.values, strict=True):
        if value is not None:
            have[key].add(value)
    one_row = sum(map(len, have.values())) >= ONE_ROW_PER_CELL * len(keys)
    if not one_row and not timed:
        return None
    long = {key: steps for key, steps in have.items() if len(steps) >= MIN_STEPS}
    if len(long) < MIN_KEYS:
        return None
    span = {key: (min(steps), max(steps)) for key, steps in long.items()}

    # A step is expected when at least half of the keys active at that point have it.
    # Weekends and holidays need no calendar that way.
    present = Counter(t for steps in long.values() for t in steps)
    begins, ends = Counter(a for a, _ in span.values()), Counter(b for _, b in span.values())
    active, running = {}, 0
    for t in sorted(present):
        running += begins[t]
        active[t] = running
        running -= ends[t]
    steps = [t for t in sorted(present) if present[t] >= STEP_EXPECTED * active[t]]
    if len(steps) < MIN_STEPS:
        return None

    # With a steady rhythm, steps that fewer than half of the keys have, or none, are
    # expected as well: they are the bad days, not days off.
    gaps = Counter(b - a for a, b in itertools.pairwise(steps))
    size, equal = gaps.most_common(1)[0]
    nobody, forced = [], set()
    if equal >= (EQUAL_GAPS if step.kind == "date" else 0.9) * gaps.total():
        for a, b in itertools.pairwise(steps):
            if (b - a) % size == 0 and b - a < 1000 * size:
                for t in range(a + size, b, size):
                    if t in present:
                        forced.add(t)
                    else:
                        nobody.append(t)
        if not calendar or not is_few(len(forced), steps):
            forced = set()
        if not calendar and not is_few(len(nobody), steps):
            nobody = []
        steps = sorted([*steps, *forced])

    # Weekdays on which a key is closed, then how full each key is within its own span.
    days_only = step.kind == "date" and all(t % DAY == 0 for t in steps)
    closed: dict[tuple, set[int]] = {}
    fill = {}
    for key, (a, b) in span.items():
        due = steps[bisect_left(steps, a) : bisect_right(steps, b)]
        closed[key] = set()
        if days_only and len(due) >= 56:
            all_days = Counter((t // DAY) % 7 for t in due)
            had = Counter((t // DAY) % 7 for t in due if t in long[key])
            closed[key] = {day for day, n in all_days.items() if had[day] < 0.1 * n}
        due = [t for t in due if not closed[key] or (t // DAY) % 7 not in closed[key]]
        fill[key] = (sum(t in long[key] for t in due), len(due))
    regular = [k for k, (n, due) in fill.items() if due >= MIN_STEPS and n >= REGULAR * due]

    if len(regular) < MIN_KEYS or len(regular) < REGULAR_KEYS * len(have):
        return None
    if sum(present[t] >= 2 for t in steps) < 0.8 * len(steps):
        return None
    if step.kind == "integer" and equal < 0.9 * gaps.total():
        return None
    # A day without a sale is possible, so be stricter when rows can share a cell.
    enough = equal >= 0.9 * gaps.total() and len(regular) >= max(5, 0.8 * len(have))
    if not one_row and not enough:
        return None
    grid = Grid(
        key_columns, step_column, step.kind, one_row, dict(have), span, regular, fill, closed,
        steps, [], nobody, size, present, active, forced,
    )  # fmt: skip
    for key in regular:
        a, b = span[key]
        for t in steps[bisect_left(steps, a) : bisect_right(steps, b)]:
            if t not in long[key] and grid.expects(key, t):
                grid.holes.append((key, t))
    return grid


def find_grid(columns: list[Column]) -> Grid | None:
    n = len(columns[0].cells) if columns else 0
    if n < MIN_ROWS:
        return None
    step_columns = [
        i
        for i, c in enumerate(columns)
        if c.kind in ("date", "month", "integer") and c.distinct >= MIN_STEPS
    ]
    key_columns = [
        i
        for i, c in enumerate(columns)
        if c.kind in ("text", "integer")
        and 2 <= c.distinct <= n / 3
        and max(map(len, c.cells[:200])) <= 60
    ][:14]
    best: tuple[tuple, Grid] | None = None
    for width in (1, 2):
        for chosen in itertools.combinations(key_columns, width):
            keys = list(zip(*(columns[i].cells for i in chosen), strict=True))
            different = len(set(keys))
            if not MIN_KEYS <= different <= n / 3:
                continue
            if width == 2 and different <= max(columns[i].distinct for i in chosen):
                continue  # one column already decides the other
            for s in step_columns:
                column = columns[s]
                timed = column.kind in ("date", "month")
                if s in chosen or (width == 2 and not timed and not is_years(column)):
                    continue
                if grid := fit(keys, column, s, list(chosen)):
                    judged = sum(len(grid.have[key]) for key in grid.regular)
                    score = (grid.one_row, timed, -width, -len(grid.holes) / n, judged)
                    if best is None or score > best[0]:
                        best = (score, grid)
        if best and best[1].one_row:
            break
    return best and best[1]


def find_series(columns: list[Column]) -> Grid | None:
    """Without a grid: one row per day, hour or month, if the rhythm is steady."""
    for i, column in enumerate(columns):
        if column.kind not in ("date", "month") or len(column.cells) < MIN_ROWS:
            continue
        have = {v for v in column.values if v is not None}
        steps = sorted(have)
        gaps = Counter(b - a for a, b in itertools.pairwise(steps))
        if len(have) < ONE_ROW_PER_CELL * len(column.cells):
            continue
        size, equal = gaps.most_common(1)[0]
        lacking = sum(n * (gap // size - 1) for gap, n in gaps.items() if gap % size == 0)
        if equal < EQUAL_GAPS * gaps.total() or not is_few(lacking, steps):
            continue
        nobody = [t for a, b in itertools.pairwise(steps) if (b - a) % size == 0
                  for t in range(a + size, b, size)]  # fmt: skip
        ones = dict.fromkeys(steps, 1)
        only = ()  # the one key, without a name
        return Grid(
            [], i, column.kind, True, {only: have}, {only: (steps[0], steps[-1])}, [only],
            {only: (len(steps), len(steps))}, {}, steps, [], nobody, size, Counter(ones), ones, set(),
        )  # fmt: skip
    return None


# --- 4. running numbers ---------------------------------------------------------------


@dataclass
class Numbering:
    column: int
    count: Counter
    first: int
    last: int
    absent: list[int]


def find_numbering(columns: list[Column]) -> list[Numbering]:
    """Integer columns that are nearly unique and use nearly all numbers in their range."""
    found = []
    for i, c in enumerate(columns):
        if c.kind != "integer" or len(c.cells) < MIN_ROWS:
            continue
        count = Counter(v for v in c.values if v is not None)
        first, last = min(count), max(count)
        dense = len(count) >= 0.95 * (last - first + 1)
        if len(count) >= ONE_ROW_PER_CELL * len(c.cells) and dense:
            absent = [v for v in range(first, last + 1) if v not in count]
            found.append(Numbering(i, count, first, last, absent))
    return found


# --- 5. the audit ---------------------------------------------------------------------


def is_steady(grid: Grid) -> bool:
    gaps = [b - a for a, b in itertools.pairwise(grid.steps)]
    share = EQUAL_GAPS if grid.kind == "date" else 0.9
    room = is_few(len(grid.forced) + 1, grid.steps)
    return room and gaps.count(grid.size) - 2 >= share * len(gaps)


@dataclass
class Audit:
    verdict: list[str]  # "rebuild", "notice" or "vanish" for each row

    def share(self, word: str) -> tuple[int, float]:
        n = self.verdict.count(word)
        return n, 100 * n / max(1, len(self.verdict))


# --- 6. putting it together -----------------------------------------------------------


@dataclass
class Result:
    table: Table
    columns: list[Column]
    plain: list[int]  # positions of the ordinary rows, without totals
    totals: Totals | None
    grid: Grid | None
    numbering: list[Numbering]
    audit: Audit


def analyse(table: Table) -> Result:
    totals = find_totals(table)
    plain = [i for i in range(len(table.rows)) if not totals or i not in totals.rows]
    cells = zip(*(table.rows[i] for i in plain), strict=True)
    columns = [describe(name, column) for name, column in zip(table.columns, cells, strict=False)]
    grid = find_grid(columns) or find_series(columns)
    if grid:
        fill_with_unread(grid, table.odd_cells)
    numbering = find_numbering(columns)

    copies: Counter = Counter()
    where = []
    if grid:
        parts = [columns[i].cells for i in grid.key_columns]
        keys = list(zip(*parts, strict=True)) or [()] * len(plain)
        where = list(zip(keys, columns[grid.step_column].values, strict=True))
        copies = Counter(where)
        steady = is_steady(grid)
    verdict = ["vanish"] * len(table.rows)
    short = {total for total, _ in totals.short} if totals else set()
    for position, i in enumerate(plain):
        placed = False  # would its place be known?
        if grid and copies[where[position]] == 1:
            key, step = where[position]
            placed = judge(grid, key, step, steady)
        # Holes where several rows may share a cell, and gaps in running numbers, are only ever
        # called unusual. A promise to notice means the word missing.
        noticed = placed and grid.one_row
        for run in numbering:
            value = columns[run.column].values[position]
            if value is not None and run.first < value < run.last and run.count[value] == 1:
                dense = len(run.count) - 1 >= 0.95 * (run.last - run.first + 1)
                placed = placed or dense
        if totals and i in totals.block:
            total = totals.block[i]
            differs = any(number(table.rows[i][c]) for c in totals.summed)
            noticed = noticed or differs
            known = set(totals.summed)
            if grid:
                known |= {*grid.key_columns, grid.step_column}
            if placed and total not in short and len(known) == len(columns):
                verdict[i] = "rebuild"
                continue
        if noticed:
            verdict[i] = "notice"
    return Result(table, columns, plain, totals, grid, numbering, Audit(verdict))


def fill_with_unread(grid: Grid, unread: list[set[str]]) -> None:
    """A row with too many or too few cells is there all the same: it fills the hole whose key
    and step stand in it. It is named as unread, never as missing."""
    if not unread:
        return
    times = [{t[1] for cell in cells if (t := parse_time(cell))} for cells in unread]

    def filled(key: tuple, step: int) -> bool:
        return any(
            set(key) <= cells and (step in found or str(step) in cells)
            for cells, found in zip(unread, times, strict=True)
        )

    grid.holes = [(key, step) for key, step in grid.holes if not filled(key, step)]
    if not grid.key_columns:
        grid.nobody = [step for step in grid.nobody if not filled((), step)]


def judge(grid: Grid, key: tuple, step: int | None, steady: bool) -> bool:
    """Apply the rules of fit() to the counts as they would be without this row."""
    if step is None or key not in grid.span or not grid.span[key][0] < step < grid.span[key][1]:
        return False  # without its first or last row a key just starts later or ends sooner
    present, due = grid.fill[key]
    if key not in grid.regular or present - 1 < REGULAR * due or not grid.expects(key, step):
        return False
    if grid.present[step] - 1 >= STEP_EXPECTED * grid.active[step]:
        return True
    return steady and (
        step in grid.forced or grid.present[step] >= STEP_EXPECTED * grid.active[step]
    )


# --- 7. the report --------------------------------------------------------------------


def many(n: int, thing: str) -> str:
    return f"{n:,} {thing}" + ("" if n == 1 else "s")


def plural(n: int, name: str) -> str:
    if " and " in name:
        return f"{n:,} pairs"
    return f"{n:,} {name}" + ("" if n == 1 or name.endswith("s") else "s")


def show_step(kind: str, value: int, with_time: bool = False) -> str:
    if kind == "month":
        return f"{value // 12}-{value % 12 + 1:02d}"
    if kind == "date":
        moment = datetime.fromordinal(value // DAY) + timedelta(seconds=value % DAY)
        return moment.strftime("%Y-%m-%d %H:%M" if with_time or value % DAY else "%Y-%m-%d")
    return str(value)


def ranges(values: list[int], steps: list[int]) -> list[tuple[int, int, int]]:
    """Join values that follow each other in steps: (first, last, how many)."""
    position = {t: i for i, t in enumerate(steps)}
    out: list[tuple[int, int, int]] = []
    for value in sorted(values):
        if out and position[value] == position[out[-1][1]] + 1:
            out[-1] = (out[-1][0], value, out[-1][2] + 1)
        else:
            out.append((value, value, 1))
    return out


def show_ranges(grid: Grid, found: list[tuple[int, int, int]], thing: str) -> list[str]:
    timed = grid.kind == "date" and any(t % DAY for t in grid.steps)
    out = []
    for a, b, n in found:
        first, last = show_step(grid.kind, a, timed), show_step(grid.kind, b, timed)
        if timed and first[:10] == last[:10]:
            last = last[11:]
        out.append(first if n == 1 else f"{first} to {last}  ({many(n, thing)})")
    return out


def show_holes(result: Result) -> list[str]:
    """One line per key and range of steps, or one per step if that takes fewer lines."""
    grid = result.grid
    steps_of: dict[tuple, list[int]] = defaultdict(list)
    keys_of: dict[int, list[tuple]] = defaultdict(list)
    for key, step in grid.holes:
        steps_of[key].append(step)
        keys_of[step].append(key)
    by_key = []
    for key, steps in steps_of.items():
        for span in ranges(steps, grid.steps):
            line = f"  {', '.join(key)}  {show_ranges(grid, [span], 'row')[0]}"
            rebuilt = rebuild_from_total(result, key, span[0]) if span[2] == 1 else None
            by_key.append(line + (f"   {rebuilt}" if rebuilt else ""))
    if len(by_key) <= len(keys_of):
        return by_key
    names = " and ".join(result.table.columns[i] for i in grid.key_columns)
    timed = grid.kind == "date" and any(t % DAY for t in grid.steps)
    by_step = []
    for step, keys in sorted(keys_of.items()):
        if all(re.fullmatch(r"\d+", part) for key in keys for part in key) and len(keys[0]) == 1:
            numbers = [int(key[0]) for key in keys]
            spans = ranges(numbers, list(range(min(numbers), max(numbers) + 1)))
            what = ", ".join(str(a) if n == 1 else f"{a} to {b}" for a, b, n in spans)
        else:
            what = "; ".join(", ".join(key) for key in keys[:3])
            what += f" and {len(keys) - 3} more" if len(keys) > 3 else ""
        count = f"  ({len(keys)} rows)" if len(keys) > 1 else ""
        by_step.append(f"  {show_step(grid.kind, step, timed)}  {names} {what}{count}")
    return by_step


def limited(lines: list[str], what: str) -> list[str]:
    if len(lines) <= MOST_SHOWN + 1:
        return lines
    return [*lines[:MOST_SHOWN], f"  ... {len(lines) - MOST_SHOWN:,} more {what} ..."]


def step_word(grid: Grid, name: str) -> str:
    """'day', 'hour', 'month', 'year' where the data shows it, else the column's name."""
    if grid.kind == "month":
        return "month"
    if grid.kind == "date":
        return {DAY: "day", 3600: "hour", 60: "minute", 7 * DAY: "week"}.get(grid.size, "date")
    return name


def rebuild_from_total(result: Result, key: tuple, step: int) -> str | None:
    """The numbers of a missing row, if the totals row of its block lacks exactly it."""
    grid, totals, table = result.grid, result.totals, result.table
    if not totals or not totals.short:
        return None
    names = [table.columns[c] for c in totals.summed]
    for total, lacking in totals.short:
        members = [i for i, t in totals.block.items() if t == total]
        holes = [hole for hole in grid.holes if belongs(result, hole, members)]
        if holes == [(key, step)]:
            amounts = [
                f"{name} {lacking.get(c, 0)}" for name, c in zip(names, totals.summed, strict=True)
            ]
            line = table.line[total]
            return f"{', '.join(amounts)}   rebuilt from the totals row at line {line}"
    return None


def belongs(result: Result, hole: tuple[tuple, int], members: list[int]) -> bool:
    """A hole belongs to a block when all rows of the block share its key or its step."""
    grid, rows = result.grid, result.table.rows
    keys = {tuple(rows[i][c] for c in grid.key_columns) for i in members}
    cells = {rows[i][grid.step_column] for i in members}
    if len(cells) == 1:
        column = result.columns[grid.step_column]
        return column.values[column.cells.index(next(iter(cells)))] == hole[1]
    return keys == {hole[0]}


def report(path: str, result: Result) -> tuple[int, str]:
    table, grid = result.table, result.grid
    out = [
        f"{Path(path).name}  {many(len(table.rows), 'row')}, {many(len(table.columns), 'column')}"
    ]
    if table.odd:
        lines = ", ".join(map(str, table.odd[:5])) + (", ..." if len(table.odd) > 5 else "")
        out.append(f"{many(len(table.odd), 'row')} not read: wrong number of cells, line {lines}")
    word = "step"
    if grid:
        names = " and ".join(table.columns[i] for i in grid.key_columns)
        word = step_word(grid, table.columns[grid.step_column])
        n = sum(present for present, _ in (grid.fill[key] for key in grid.regular))
        lacking = len(grid.holes) if names else len(grid.nobody)
        full = 100 * n / (n + lacking)
        full = min(full, 99.9) if lacking else full
        per = f" per {names}" if names else ""
        sizes = f"{plural(len(grid.have), names)}, " if names else ""
        out.append(
            f"{'One row' if grid.one_row else 'At least one row'}{per} per {word}: "
            f"{sizes}{plural(len(grid.steps), word)}, {full:.1f}% full."
        )
    else:
        out.append("No grid found: no column has a row for nearly every step of another.")

    out += ["", "If one row were deleted, nor would"]
    meaning = {
        "rebuild": "put it back",
        "notice": "know it was gone, not all it said",
        "vanish": "never know",
    }
    for name, text in meaning.items():
        n, share = result.audit.share(name)
        share = min(share, 99.9) if n < len(table.rows) else share
        out.append(f"  {name:<8}{share:>5.1f}%  {n:>9,} rows   {text}")

    missing = 0
    if grid and grid.holes:
        label = "Missing" if grid.one_row else "Unusual"
        missing += len(grid.holes) if grid.one_row else 0
        out += ["", f"{label}: {many(len(grid.holes), 'row')}"]
        out += limited(show_holes(result), "places")
        # A bad day would otherwise hide among the ranges of its keys.
        worst = Counter(step for _, step in grid.holes).most_common(1)[0]
        if worst[1] >= max(3, 0.25 * len(grid.regular)):
            step = show_step(grid.kind, worst[0])
            out.append(f"  Most at once: {step}, {worst[1]} of {len(grid.regular)} judged.")
    if grid and grid.nobody:
        found = ranges(grid.nobody, sorted([*grid.steps, *grid.nobody]))
        few = is_few(len(grid.nobody), grid.steps)
        missing += len(grid.nobody) if few else 0
        label = "Missing for everyone" if few else "Unusual, absent for everyone"
        if not grid.key_columns:
            label = "Missing"
        out += ["", f"{label}: {many(len(grid.nobody), word)}"]
        out += limited([f"  {line}" for line in show_ranges(grid, found, word)], "places")

    if result.totals and result.totals.short:
        out += ["", "Totals that do not match the rows above them:"]
        lines = []
        for total, lacking in result.totals.short:
            amounts = ", ".join(f"{table.columns[c]} {d}" for c, d in lacking.items())
            lines.append(f"  line {table.line[total]}: the rows lack {amounts}")
        missing += len(lines)
        out += limited(lines, "totals")

    for run in result.numbering:
        if run.absent:
            first = ", ".join(map(str, run.absent[:5])) + (", ..." if len(run.absent) > 5 else "")
            name = table.columns[run.column]
            out += ["", f"Unusual: {name} skips {many(len(run.absent), 'number')}: {first}"]

    if grid:
        last = grid.steps[-1]
        edge = [key for key in grid.regular if grid.span[key][1] < last]
        irregular = [key for key in grid.have if key not in set(grid.regular)]
        if edge:
            shown = [f"{', '.join(k)} ({show_step(grid.kind, grid.span[k][1])})" for k in edge[:5]]
            more = f" and {len(edge) - 5} more" if len(edge) > 5 else ""
            out += ["", f"Not counted: {len(edge)} stopped before the end of the file: "]
            out[-1] += ", ".join(shown) + more
        if irregular:
            shown = ", ".join(", ".join(key) for key in irregular[:5])
            more = f" and {len(irregular) - 5} more" if len(irregular) > 5 else ""
            out += [
                "",
                f"Not judged, rows too irregular or too few: {len(irregular)}: {shown}{more}",
            ]
    if not missing:
        out += ["", "Nothing missing that nor can prove."]
    return int(missing > 0), "\n".join(out)


def main() -> int:
    if len(sys.argv) != 2 or sys.argv[1].startswith("-"):
        print(__doc__, file=sys.stderr)
        return 2
    try:
        table = read_table(sys.argv[1])
    except OSError as error:
        print(f"nor: {error.filename}: {error.strerror}", file=sys.stderr)
        return 2
    if not table.rows:
        print("nor: no rows to check", file=sys.stderr)
        return 2
    code, text = report(sys.argv[1], analyse(table))
    print(text)
    return code


if __name__ == "__main__":
    sys.exit(main())
