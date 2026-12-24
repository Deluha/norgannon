"""Delete every row of one key at once, and see whether tables.py says so.

    python3 check_groups.py FILE.csv

It takes each value of the first column in turn, then each value of the second. In the example
file those are the days and the stores:

    python3 ../examples/make_examples.py OUT
    python3 check_groups.py OUT/sales.csv
"""

from __future__ import annotations

import csv
import sys
from concurrent.futures import ProcessPoolExecutor
from functools import partial

from tables import Table, analyse, report


def named(rows: list[list[str]], column: int, value: str) -> bool:
    """Is this value among the missing ones, once all of its rows are gone?"""
    kept = [row for row in rows[1:] if row[column] != value]
    table = Table(rows[0], kept, list(range(2, len(kept) + 2)))
    text = report("t.csv", analyse(table))[1]
    return value in text.partition("Missing")[2]


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    with open(sys.argv[1], newline="", encoding="utf-8-sig") as handle:
        rows = list(csv.reader(handle))
    with ProcessPoolExecutor(4) as pool:
        for column in (0, 1):
            values = sorted({row[column] for row in rows[1:]})
            hits = list(pool.map(partial(named, rows, column), values, chunksize=8))
            quiet = [value for value, hit in zip(values, hits, strict=True) if not hit]
            print(f"every row of one {rows[0][column]}: noticed {sum(hits)} of {len(values)}")
            print(f"  not noticed: {', '.join(quiet[:5]) or 'none'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
