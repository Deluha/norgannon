"""Can a job's fate be told before it ends? HDFS says which of its 575,061 blocks went wrong.

    python3 fate.py

A block is a job: the lines that share its number. Blocks are taken in the order in which they
start. Learned from the first half, but only from blocks that had ended before the second half
began, and tested on the second half.

A block's point is its latest kind of line with the set of kinds it has shown so far.
Known failures: warn at a point, at once or after a silence, that 20 failed blocks reached and
at least 19 failed for each one that did not.
Silence only, no failures known: warn when a point that was nearly always followed by another line
has been silent for longer than 99 of 100 were, or for twice as long, and at least a minute.
"""

import re
from collections import Counter, defaultdict

from pyarrow import parquet

VALUES = re.compile(r"blk_-?\d+|/?\d+\.\d+\.\d+\.\d+(:\d+)?|\d+|/\S+")
ids, blocks, failed = {}, defaultdict(list), defaultdict(int)
for part in range(5):
    names = ["date", "time", "content", "block_id", "anomaly"]
    for batch in parquet.ParquetFile(f"data/hdfs{part}.parquet").iter_batches(columns=names):
        for date, time, text, block, bad in zip(*(c.to_pylist() for c in batch.columns)):
            kind = ids.setdefault(VALUES.sub("#", text[:300]), len(ids))
            clock = int(time[:2]) * 3600 + int(time[2:4]) * 60 + int(time[4:])
            blocks[block].append((kind, int(date[-2:]) * 86400 + clock))
            failed[block] |= bad

order = list(blocks)
tested = order[len(order) // 2 :]
half = blocks[tested[0]][0][1]
learned = [b for b in order[: len(order) // 2] if blocks[b][-1][1] < half]
end = max(lines[-1][1] for lines in blocks.values())
bad = sum(failed[b] for b in tested)
print(f"{len(learned)} blocks learned, {sum(failed[b] for b in learned)} of them failed")
print(f"{len(tested)} blocks tested, {bad} of them failed")


def points(block):
    """Each point of a block, its time, and the silence after it: None after the last line."""
    seen, lines = frozenset(), blocks[block]
    for (kind, time), after in zip(lines, [*lines[1:], None]):
        seen |= {kind}
        yield (kind, seen), time, after and after[1] - time


def test(limits, title):
    count, leads = Counter(), []
    for block in tested:
        for point, time, silence in points(block):
            limit = limits.get(point)
            if limit is None or time + limit >= end or silence is not None and silence <= limit:
                continue
            lead = blocks[block][-1][1] - time - max(0, limit)
            count[bool(failed[block]), lead > 0] += 1
            if failed[block] and lead > 0:
                leads.append(lead)
            break
    leads.sort()
    quarters = [leads[len(leads) * q // 4] for q in (1, 2, 3)] if leads else []
    print(
        f"{title}: {len(limits)} points, right {count[True, True] + count[True, False]}, "
        f"wrong {count[False, True] + count[False, False]}; before the last line: right "
        f"{count[True, True]}, wrong {count[False, True]}, quartiles of the lead {quarters} s"
    )


silences, stopped = defaultdict(list), Counter()
for block in learned:
    for point, _, silence in points(block):
        silences[point].append((float("inf") if silence is None else silence, failed[block]))
        stopped[point] += silence is None

limits = {}
for point, seen in silences.items():
    seen.sort(reverse=True)
    lost = fine = 0
    for at, (_, fate) in enumerate(seen):
        lost, fine = lost + fate, fine + 1 - fate
        shorter = seen[at + 1][0] if at + 1 < len(seen) else -1
        if shorter != seen[at][0] and lost >= 20 and lost >= 19 * fine:
            limits[point] = shorter
test(limits, "known failures")

for times in (1, 2):
    limits = {}
    for point, seen in silences.items():
        went_on = sorted(s for s, _ in seen if s != float("inf"))
        if len(went_on) >= max(20, 20 * stopped[point]):
            limits[point] = max(60, times * went_on[len(went_on) * 99 // 100])
    test(limits, f"silence only, limit x{times}")
