"""Does any kind of line come reliably before an error? Learn on the first half, test on the second.

    python3 signs.py WINDOW [midplane]      WINDOW in seconds: 600, 3600, 21600

BGL marks some lines as alerts. An alert counts once for each quiet spell of WINDOW (an hour at
least). A sign is right if a new alert starts between one minute and WINDOW after it. A rule is
kept if it held 5 times, held for the given share of its signs, and beat chance three times over.
With "midplane", signs and alerts must come from the same part of the machine.
"""

import bisect
import re
import sys
from collections import defaultdict

from pyarrow import parquet

WINDOW = int(sys.argv[1])
BY_PLACE = sys.argv[2:] == ["midplane"]
LEAD = 60
VALUES = re.compile(r"0x[0-9a-fA-F]+|\b[0-9a-fA-F]{8,}\b|\d+")

kinds = {None: ""}
found = defaultdict(list)
times = []
for part in (0, 1):
    table = parquet.read_table(
        f"data/bgl{part}.parquet", columns=["label", "timestamp", "node", "content"]
    )
    for label, time, node, text in zip(*(c.to_pylist() for c in table.columns)):
        if text not in kinds:
            kinds[text] = VALUES.sub("#", text)
        name = ("line", kinds[text]) if label == "-" else ("alert", label)
        found[name, (node or "")[:6] if BY_PLACE else ""].append(time)
        times.append(time)
start, end = min(times), max(times)
half = (start + end) // 2


def spells(times, quiet):
    """The first moment of each run of lines with no silence longer than `quiet` in it."""
    out, last = [], None
    for time in sorted(times):
        if last is None or time - last > quiet:
            out.append(time)
        last = time
    return out


signs, alerts = defaultdict(dict), defaultdict(dict)
for (name, place), when in found.items():
    signs[name][place] = spells(when, 600)
    if name[0] == "alert":
        alerts[name][place] = spells(when, max(WINDOW, 3600))
places = len({place for _, place in found})


def came(time, onsets):
    at = bisect.bisect_left(onsets, time + LEAD)
    return at < len(onsets) and onsets[at] <= time + WINDOW


def chance(onsets, first, last):
    count = sum(first <= t < last for ts in onsets.values() for t in ts)
    return count * (WINDOW - LEAD) / ((last - first) * places)


for share in (0.2, 0.5, 0.8):
    rules = []
    for alert, onsets in alerts.items():
        before, after = chance(onsets, start, half), chance(onsets, half, end)
        for sign, by_place in signs.items():
            if sign == alert:
                continue
            count = [0, 0, 0, 0]  # learned: right, all; tested: right, all
            for place, when in by_place.items():
                here = onsets.get(place, [])
                for time in when:
                    if time + WINDOW < half:
                        count[0] += came(time, here)
                        count[1] += 1
                    elif half <= time <= end - WINDOW:
                        count[2] += came(time, here)
                        count[3] += 1
            if count[0] >= max(5, share * count[1], 3 * before * count[1]):
                rules.append((alert, sign, *count, after))
    warned = total = 0
    for alert, onsets in alerts.items():
        for place, when in onsets.items():
            shown = sorted(
                t for r in rules if r[0] == alert for t in signs[r[1]].get(place, []) if t >= half
            )
            for onset in when:
                if onset >= half:
                    at = bisect.bisect_left(shown, onset - WINDOW)
                    warned += at < len(shown) and shown[at] <= onset - LEAD
                    total += 1
    right, spoke = sum(r[4] for r in rules), sum(r[5] for r in rules)
    luck = sum(r[6] * r[5] for r in rules) / max(1, spoke)
    print(
        f"held {share:.0%} or more: {len(rules)} rules, {sum(r[5] > 0 for r in rules)} spoke again, "
        f"right {right} of {spoke} (chance {luck:.1%}), alerts warned of {warned} of {total}"
    )
