"""Turns logs into the files the prototype reads. It cannot read timestamps by itself.

    python3 -I prep.py samples OUT               the LogHub samples that fetch.sh put in loghub/
    python3 -I prep.py recordings OUT            our own recordings in ../../score/files
    python3 -I prep.py log IN.log OUT.tsv        a log whose lines begin 2026-12-19 14:00:00.000
    python3 -I prep.py numbered IN.tsv OUT.tsv   the same log with a running number on every line
    python3 -I prep.py renamed IN.tsv OUT.tsv    the same with every word swapped for a made-up one
    python3 -I prep.py harder IN.tsv OUT         five copies in folder OUT, numbered in awkward ways
    python3 -I prep.py beats OUT                 seven logs in folder OUT with a line every minute
    python3 -I prep.py noise OUT.tsv             2,000 independent random lines

Each row written holds, separated by tabs: the time in milliseconds, a name for the kind of line,
an empty field, and the line without its timestamp. The engine never looks at the name.
For the five samples the averages are taken over, NAME_shuf.tsv holds the same lines in random
order under the same times: whatever the engine finds there is noise.
"""

import csv
import random
import re
import sys
from datetime import datetime
from pathlib import Path


def ms(text, form):
    return int((datetime.strptime(text, form) - datetime(1970, 1, 1)).total_seconds() * 1000)


# For each sample: how to read the time (a year is supplied where the log has none), and the line.
SAMPLES = {
    "Apache": (
        lambda r: ms(r["Time"], "%a %b %d %H:%M:%S %Y"),
        "[{Level}] {Content}",
    ),
    "HDFS": (
        lambda r: ms(r["Date"].zfill(6) + r["Time"].zfill(6), "%y%m%d%H%M%S"),
        "{Pid} {Level} {Component}: {Content}",
    ),
    "Hadoop": (
        lambda r: ms(r["Date"] + r["Time"], "%Y-%m-%d%H:%M:%S,%f"),
        "{Level} [{Process}] {Component}: {Content}",
    ),
    "Linux": (
        lambda r: ms("2005" + r["Month"] + r["Date"] + " " + r["Time"], "%Y%b%d %H:%M:%S"),
        "{Level} {Component}{Bracketed}: {Content}",
    ),
    "OpenSSH": (
        lambda r: ms("2015Dec" + r["Day"] + " " + r["Time"], "%Y%b%d %H:%M:%S"),
        "{Component} sshd[{Pid}]: {Content}",
    ),
    "OpenStack": (
        lambda r: ms(r["Date"] + r["Time"], "%Y-%m-%d%H:%M:%S.%f"),
        "{Logrecord} {Pid} {Level} {Component} [{ADDR}] {Content}",
    ),
    "Spark": (
        lambda r: ms(r["Date"] + r["Time"], "%y/%m/%d%H:%M:%S"),
        "{Level} {Component}: {Content}",
    ),
    "Zookeeper": (
        lambda r: ms(r["Date"] + r["Time"], "%Y-%m-%d%H:%M:%S,%f"),
        "- {Level} [{Node}:{Component}@{Id}] - {Content}",
    ),
}
SHUFFLED = ["Hadoop", "Linux", "OpenSSH", "OpenStack", "Spark"]


def read(path):
    """Rows of (time, kind, line)."""
    rows = [row.split("\t") for row in Path(path).read_text(encoding="utf8").split("\n") if row]
    return [(time, kind, line) for time, kind, _, line in rows]


def write(path, rows):
    text = "".join(f"{time}\t{kind}\t\t{line}\n" for time, kind, line in rows)
    Path(path).write_text(text, encoding="utf8")
    print(f"{path}: {len(rows)} lines")


def samples(folder):
    target = Path(folder)
    target.mkdir(exist_ok=True)
    for name, (time_of, form) in SAMPLES.items():
        times, lines = [], []
        source = Path("loghub", f"{name}_2k.log_structured.csv")
        with open(source, encoding="utf8", newline="") as file:
            for r in csv.DictReader(file):
                r["Bracketed"] = f"[{r['PID']}]" if r.get("PID") else ""
                times.append(time_of(r))
                line = form.format(**r).replace("\t", " ").replace("\n", " ")
                lines.append((r["EventId"], line))
        write(target / f"{name}.tsv", [(t, *line) for t, line in zip(times, lines)])
        if name in SHUFFLED:
            random.Random(1).shuffle(lines)
            write(target / f"{name}_shuf.tsv", [(t, *line) for t, line in zip(times, lines)])


# For each recording: what to put before the time, the time, and the line around it.
RECORDINGS = {
    "postgres": ("", r"()(\S+ \S+) UTC (.*)", "%Y-%m-%d %H:%M:%S.%f"),
    "redis": ("", r"(\d+:\w )(\d\d \w{3} \d{4} \S+) (.*)", "%d %b %Y %H:%M:%S.%f"),
    "replica": ("", r"(\d+:\w )(\d\d \w{3} \d{4} \S+) (.*)", "%d %b %Y %H:%M:%S.%f"),
    "php": ("", r"(\[\d+\] )\[(\w{3} \w{3} +\d+ \S+ \d{4})\] (.*)", "%a %b %d %H:%M:%S %Y"),
    "git": ("2026-12-24 ", r"()(\d\d:\d\d:\d\d\.\d{6}) (.*)", "%Y-%m-%d %H:%M:%S.%f"),
}


def kind_of(line):
    return re.sub(r"\S*\d\S*", "#", line)


def recordings(folder):
    target = Path(folder)
    target.mkdir(exist_ok=True)
    for name, (day, shape, form) in RECORDINGS.items():
        rows = []
        source = Path(__file__).parent / "../../score/files" / f"{name}.log"
        # Lines that do not begin like the others, such as one from a signal handler, are left out.
        for match in re.finditer(f"^{shape}$", source.read_text(encoding="utf8"), re.MULTILINE):
            line = (match[1] + match[3]).replace("\t", " ")
            rows.append((ms(day + match[2], form), kind_of(line), line))
        write(target / f"{name}.tsv", rows)


def log(source, target):
    rows = []
    for text in Path(source).read_text(encoding="utf8").splitlines():
        line = text[24:]
        rows.append((ms(text[:23], "%Y-%m-%d %H:%M:%S.%f"), kind_of(line), line))
    write(target, rows)


def numbered(source, target):
    write(target, [(t, k, f"#{n} {line}") for n, (t, k, line) in enumerate(read(source), 1000)])


def harder(source, folder):
    rows, name = read(source), Path(source).stem
    target = Path(folder)
    target.mkdir(exist_ok=True)
    rng = random.Random(3)

    def copy(tag, lines):
        write(target / f"{name}_{tag}.tsv", [(t, k, line) for (t, k, _), line in zip(rows, lines)])

    # Two lines written at the same moment often swap places: here one pair in fifty.
    order = list(range(1000, 1000 + len(rows)))
    i = 0
    while i < len(rows) - 1:
        if rng.random() < 0.02:
            order[i], order[i + 1] = order[i + 1], order[i]
            i += 1
        i += 1
    copy("swap", [f"#{n} {line}" for n, (_, _, line) in zip(order, rows)])
    copy("restart", [f"#{1 + i % 300} {line}" for i, (_, _, line) in enumerate(rows)])
    copy("tail", [f"{line} seq={n}" for n, (_, _, line) in enumerate(rows, 1000)])

    # Only some kinds carry the number, as when one part of a program does the counting.
    counts = {kind: rng.random() < 0.6 for kind in sorted({kind for _, kind, _ in rows})}
    front, back, n = [], [], 1000
    for _, kind, line in rows:
        front.append(f"#{n} {line}" if counts[kind] else line)
        back.append(f"{line} seq={n}" if counts[kind] else line)
        n += counts[kind]
    copy("part", front)
    copy("tailpart", back)


def beats(folder):
    target = Path(folder)
    target.mkdir(exist_ok=True)
    rng = random.Random(4)
    verbs = ["opened", "closed", "read", "wrote", "sent", "found", "moved", "kept"]

    def make(name, hours, stops=(), lost=None):
        """`stops`: from and to, in hours, when the program is down. `lost`: only its beats go."""
        rows, time = [], rng.uniform(0, 60)
        while time < hours * 3600:
            until = [b for a, b in stops if a <= time / 3600 < b]
            if until:
                time = until[0] * 3600 + rng.uniform(1, 59)
                continue
            rows.append((time, "beat", "heartbeat ok"))
            time += 60 + rng.uniform(-0.2, 0.2)
        time = 0
        while time < hours * 3600:
            time += rng.expovariate(1 / 90)
            if not any(a <= time / 3600 < b for a, b in stops):
                line = f"job {rng.choice(verbs)} item {rng.randrange(10**6)}"
                rows.append((time, "work", line))
        rows.sort()
        if lost:
            gone = [row for row in rows if row[1] == "beat" and lost[0] <= row[0] / 3600 < lost[1]]
            rows = [row for row in rows if row not in gone]
        write(target / f"{name}.tsv", [(int(t * 1000), kind, line) for t, kind, line in rows])

    make("steady", 24)
    make("stops_once", 24, [(10, 13)])
    make("stops_twice", 24, [(5, 6.5), (15, 18)])
    make("off_at_night", 24 * 8, [(24 * d + 20, 24 * d + 30) for d in range(7)])
    make("beats_lost_30min", 24, lost=(10, 10.5))
    make("beats_lost_3h", 24, lost=(10, 13))
    make("short_stop_10min", 24, [(10, 10.17)])


def renamed(source, target):
    rng = random.Random(5)
    known, used = {}, set()

    def other(match):
        word = match[0]
        while word not in known:
            letters = ["bcdfgklmnprstvz", "aeiou"]
            new = "".join(rng.choice(letters[i % 2]) for i in range(len(word)))
            new = new.capitalize() if word[0].isupper() else new
            # There are too few short words for each to get its own.
            if new not in used or len(word) < 3:
                known[word] = new
                used.add(new)
        return known[word]

    write(target, [(t, k, re.sub(r"[A-Za-z]+", other, line)) for t, k, line in read(source)])


def noise(target):
    rng = random.Random(11)
    verbs = ["read", "wrote", "sent", "queued", "loaded", "checked", "opened", "scanned"]
    things = ["page", "block", "mail", "frame", "ticket", "index", "parcel", "table"]
    time, rows = 1_700_000_000_000, []
    for _ in range(2000):
        time += int(rng.expovariate(1 / 900))
        what = f"{rng.choice(verbs)} {rng.choice(things)}"
        line = f"{what} {rng.randrange(10**6)} in {rng.randrange(1, 900)} ms"
        rows.append((time, what, line))
    write(target, rows)


COMMANDS = {
    "samples": (samples, 1),
    "recordings": (recordings, 1),
    "log": (log, 2),
    "numbered": (numbered, 2),
    "harder": (harder, 2),
    "beats": (beats, 1),
    "renamed": (renamed, 2),
    "noise": (noise, 1),
}

if __name__ == "__main__":
    command, *paths = sys.argv[1:] or [""]
    work, wanted = COMMANDS.get(command, (None, 0))
    if work is None or len(paths) != wanted:
        sys.exit(__doc__)
    work(*paths)
