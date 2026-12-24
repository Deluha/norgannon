"""Small made-up logs, on which rules stand at their limits far more often than on large ones.

usage: python3 -I small.py OUT FIRST LAST        then: reference-engine laws OUT/*.tsv

The first six shapes were written by someone who had read the plan only, to find promises that
break. The other seven were written after those were mended, to find more.
"""

import random
import sys
from pathlib import Path

T0 = 1_797_638_400_000


def num(r):
    return r.randrange(10**5, 10**6)


def small(r):
    return r.randrange(10**4, 10**6)


KIND = [
    "alpha started {}",
    "beta reads {}",
    "gamma wrote {}",
    "delta checks {}",
    "epsilon done {}",
    "zeta sleeps {}",
]


def wait(r, t):
    return t + int(100 * 600 ** r.random())


def chain(r):
    """one process, a random habit: each kind has one or two usual successors"""
    k = r.randrange(3, 7)
    nxt = {}
    for a in range(k):
        x = r.sample(range(k), 2)
        nxt[a] = (x[0], x[1], r.choice([1, 1, 0.97, 0.9, 0.7, 0.5]))
    rows, t, a = [], T0, 0
    for _ in range(r.randrange(150, 400)):
        t = wait(r, t)
        rows.append((t, KIND[a].format(num(r))))
        x, y, p = nxt[a]
        a = x if r.random() < p else y
        if r.random() < 0.01:
            a = r.randrange(k)
    return rows


def cycle(r):
    """a fixed round of 2 to 7 steps, with few mistakes"""
    k = r.randrange(2, 5)
    steps = [r.randrange(k) for _ in range(r.randrange(2, 8))]
    e = r.choice([0, 0, 0.01, 0.03])
    rows, t = [], T0
    while len(rows) < r.randrange(150, 400):
        for a in steps:
            if r.random() < e:
                continue
            t = wait(r, t)
            rows.append((t, KIND[a].format(num(r))))
    return rows


def jobs(r):
    """jobs that overlap, each with the same steps and its own number"""
    k = r.randrange(3, 6)
    steps = [r.randrange(k) for _ in range(r.randrange(2, 6))]
    e = r.choice([0, 0, 0.01, 0.03])
    rows, t = [], T0
    for j in range(r.randrange(40, 90)):
        t = wait(r, t)
        s = t
        for a in steps:
            if r.random() >= e:
                rows.append((s, f"job {4000 + 7 * j}: " + KIND[a].format(num(r))))
            s += r.randrange(10, 60000)
    return rows


def users(r):
    """an ordinary round in which a name varies"""
    names = ["anna", "boris", "carla", "deniz", "emil", "fatou", "goran"][: r.randrange(3, 8)]
    w = [r.random() ** 2 + 0.01 for _ in names]
    rows, t = [], T0
    for j in range(r.randrange(50, 110)):
        u = r.choices(names, w)[0]
        for s in ("login {}", "opened mail for {}", "bye {}"):
            t = wait(r, t)
            rows.append((t, s.format(u) + f" {num(r)}"))
    return rows


def clock(r):
    """a beat with mistakes among random lines"""
    p, e = 60_000, r.choice([0, 0.02, 0.06, 0.1, 0.12])
    rows, t = [], T0
    for _ in range(r.randrange(80, 200)):
        t += p + r.randrange(-300, 300) + (r.randrange(5000, 50000) if r.random() < e else 0)
        rows.append((t, f"queue depth {r.randrange(100)}"))
        if r.random() < 0.7:
            rows.append((t + r.randrange(1000, 50000), r.choice(KIND).format(num(r))))
    return rows


def counter(r):
    """tickets numbered in order, with jumps"""
    e = r.choice([0, 0.02, 0.06, 0.1])
    rows, t, c = [], T0, 1000
    for _ in range(r.randrange(80, 200)):
        t = wait(r, t)
        c += 1 if r.random() >= e else r.randrange(-3, 9)
        rows.append((t, f"ticket {c} printed"))
        if r.random() < 0.7:
            rows.append((t + 5, r.choice(KIND).format(num(r))))
    return rows


W = "amber birch cedar daisy elder fern grove hazel iris juniper".split()


def runs(r):
    """rounds with equal lines side by side"""
    steps = []
    for a in range(r.randrange(2, 4)):
        steps += [a] * r.choice([1, 2, 2, 3])
    r.shuffle(steps) if r.random() < 0.3 else None
    e = r.choice([0, 0, 0.01, 0.04])
    rows = []
    t = T0
    for k in range(r.randrange(18, 60)):
        for a in steps:
            t += r.randrange(5, 90000)
            if r.random() >= e:
                rows.append((t, f"{W[a]} step {small(r)}" if r.random() < 0.999 else f"{W[a]} odd"))
    return rows


def fewjobs(r):
    """five to fifteen jobs, some long, so that groups are only just enough"""
    k = r.randrange(3, 6)
    steps = [r.randrange(k) for _ in range(r.randrange(3, 12))]
    rows = []
    t = T0
    e = r.choice([0, 0, 0.02])
    for j in range(r.randrange(5, 16)):
        t += r.randrange(100, 400000)
        s = t
        for a in steps:
            if r.random() >= e:
                rows.append((s, f"{W[a]} task {700 + j} took {small(r)} us"))
            s += r.randrange(10, 90000)
    for _ in range(r.randrange(0, 40)):
        rows.append((T0 + r.randrange(1, max(2, t - T0)), f"note {r.choice(W)} {r.choice(W)}"))
    return rows


def five(r):
    """slots with four to seven different words"""
    rows = []
    t = T0
    a = W[: r.randrange(4, 8)]
    b = W[2 : 2 + r.randrange(4, 8)]
    for _ in range(r.randrange(25, 90)):
        x = r.choice(a) if r.random() < 0.8 else a[0]
        y = r.choice(b)
        for s in (f"open {x}", f"pass {x} to {y}", f"shut {y}"):
            t += r.randrange(5, 60000)
            rows.append((t, s))
            if r.random() < 0.05:
                rows.append((t + 1, f"retry {small(r)}"))
    return rows


def twoclocks(r):
    """two beats with mistakes, and noise"""
    rows = []
    for name, p in (("poll", r.choice([5000, 60000])), ("flush", r.choice([30000, 90000]))):
        t = T0 + r.randrange(0, 5000)
        e = r.choice([0, 0.03, 0.07, 0.11])
        for _ in range(r.randrange(25, 120)):
            t += (
                p
                + r.randrange(-p // 12, p // 12)
                + (r.randrange(p // 2, 4 * p) if r.random() < e else 0)
            )
            rows.append((t, f"{name} ok"))
    end = max(x[0] for x in rows)
    for _ in range(r.randrange(0, 80)):
        rows.append((r.randrange(T0, end), f"{r.choice(W)} said {r.choice(W)}"))
    return rows


def counted(r):
    """a number on nine lines of ten or on all, steps of 1 or 10, some gaps"""
    rows = []
    t = T0
    n = r.randrange(100, 5000)
    step = r.choice([1, 1, 10])
    p = r.choice([1, 0.97, 0.93, 0.9])
    e = r.choice([0, 0.02, 0.06])
    for _ in range(r.randrange(40, 200)):
        t += r.randrange(1, 90000)
        n += step * (1 if r.random() >= e else r.randrange(2, 5))
        s = f"{r.choice(W[: r.randrange(3, 9)])} did {r.choice(['this', 'that'])} {small(r)}"
        if r.random() < p:
            s = f"#{n} " + s
        else:
            n -= step
        rows.append((t, s))
    return rows


def sessions(r):
    """visits that overlap, with a number of steps that differs, and visitors that return"""
    rows = []
    t = T0
    e = r.choice([0, 0.02])
    for j in range(r.randrange(15, 60)):
        t += r.randrange(100, 120000)
        s = t
        u = f"u{r.randrange(100, 100 + r.choice([8, 30, 400]))}"
        key = f"s{5000 + j}"
        steps = (
            [f"{key} hello {u}"]
            + [f"{key} get /p{r.randrange(1, 9)} {small(r)}" for _ in range(r.randrange(0, 5))]
            + [f"{key} bye {u}"]
        )
        if r.random() < 0.5:
            steps.insert(1, f"{key} check {u}")
        for x in steps:
            if r.random() >= e:
                rows.append((s, x))
            s += r.randrange(5, 40000)
    return rows


def mix(r):
    """parts of two of the others at the same time"""
    a, b = r.sample([runs, fewjobs, five, twoclocks, sessions], 2)
    return a(r) + b(r)


FIRST_SET = [chain, cycle, jobs, users, clock, counter]
SECOND_SET = [runs, fewjobs, five, twoclocks, counted, sessions, mix]


def main():
    out, first, last = Path(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3])
    out.mkdir(parents=True, exist_ok=True)
    for shape in FIRST_SET + SECOND_SET:
        between = "" if shape in FIRST_SET else "/"
        for seed in range(first, last):
            rows = shape(random.Random(f"{shape.__name__}{between}{seed}"))
            rows.sort(key=lambda row: row[0])
            text = "".join(f"{time}\tx\t\t{line}\n" for time, line in rows)
            (out / f"{shape.__name__}_{seed:03}.tsv").write_text(text, encoding="utf8")


main()
