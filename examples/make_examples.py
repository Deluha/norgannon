"""Makes the invented example files that the documents quote. They are the same on every run.

    python3 make_examples.py            write them beside this script
    python3 make_examples.py FOLDER     write them into another folder
    python3 make_examples.py --check    write nothing, and fail if a file here differs

checkout.log        an order service: numbered jobs, a gauge every 30 seconds, and some noise
auth.log            an SSH server: sessions of four users, and failed logins for root
sales.csv           one row per store per day
good-1 to 5.log     five runs of a deployment, as `gh run view --log` prints them
bad.log             a sixth run, which failed
beats.log           a mail server for two days, with a heartbeat every two minutes

What was left out on purpose, and nor should find:

checkout.log        the end of job 9128, and four readings of the gauge
auth.log            one "session opened" and one "session closed"
sales.csv           store 107 on one day, store 131 on three days in a row
bad.log             the migration 0042_ledger. A test fails because of it, and the run stops
beats.log           three hours of heartbeats, while the other lines went on
"""

# ruff: noqa: DTZ001 - the times in these logs carry no zone, on purpose.

import hashlib
import random
import sys
from datetime import date, datetime, timedelta
from pathlib import Path

# What docs/command.md was written from. If a hash differs, its line numbers do not apply.
EXPECTED = {
    "checkout.log": "fdc362b9ed38263a",
    "auth.log": "8ff0d629368b95dc",
    "sales.csv": "a1a5398db7183724",
    "good-1.log": "f7032967d0211487",
    "good-2.log": "83bb27194c5e03dc",
    "good-3.log": "dd17c18bba077cca",
    "good-4.log": "48a7a6248e1bd0b4",
    "good-5.log": "4daa46e4298e9515",
    "bad.log": "b7e257c8c8e7540a",
    "beats.log": "4227c53b1e1f29f6",
}


def stamped(events: list[tuple], start: datetime = datetime(2026, 12, 19, 14)) -> str:
    """Events are (seconds since the start, text)."""
    times = [(start + timedelta(seconds=e[0])).isoformat(" ", "microseconds") for e in events]
    return "".join(f"{time[:23]} {e[1]}\n" for time, e in zip(times, events, strict=True))


def checkout_log(rng: random.Random) -> str:
    lost_job, lost_readings = 9128, range(41, 45)
    events = []
    now, job = 0.0, 8600
    while now < 1900:
        worker, seconds = rng.randint(1, 6), rng.uniform(0.2, 9)
        name = f"worker-{worker} job {job}"
        events.append((now, f"{name} started"))
        if job != lost_job:
            events.append((now + seconds, f"{name} finished in {int(seconds * 1000)} ms"))
        if rng.random() < 0.5:
            at = now + rng.random()
            events.append((at, f"api POST /orders 201 {rng.randint(9, 80)}ms"))
        if rng.random() < 0.05:
            at = now + rng.random()
            events.append((at, f"cache evicted {rng.randint(100, 999)} entries"))
        job += 1
        now += rng.expovariate(1 / 2.3)
    events = [e for e in events if e[0] < 1890]
    for k in range(63):
        reading = (30 * k + rng.uniform(0, 0.4), f"queue depth {rng.randint(3, 40)}")
        if k not in lost_readings:
            events.append(reading)
    return stamped(sorted(events))


def auth_log(rng: random.Random) -> str:
    never_opened, never_closed = 171, 88  # sessions, counted from 0
    events = []
    now, pid = 0.0, 20110
    for session in range(260):
        user = rng.choice(["deploy", "maria", "backup", "jonas"])
        address = f"10.4.{rng.randint(0, 3)}.{rng.randint(2, 250)}"
        port = rng.randint(30000, 60999)
        pid += rng.randint(1, 9)
        end = now + rng.uniform(5, 300)
        events.append(
            (now, f"sshd[{pid}]: Accepted publickey for {user} from {address} port {port}")
        )
        if session != never_opened:
            events.append((now + 0.05, f"sshd[{pid}]: session opened for user {user}"))
        events.append((end, f"sshd[{pid}]: Disconnected from {address} port {port}"))
        if session != never_closed:
            events.append((end + 0.04, f"sshd[{pid}]: session closed for user {user}"))
        for _ in range(rng.choice([0, 0, 1, 2, 3])):
            at = now + rng.uniform(0, 60)
            stranger = f"203.0.113.{rng.randint(2, 250)} port {rng.randint(30000, 60999)}"
            events.append((at, f"sshd[{pid + 1000}]: Failed password for root from {stranger}"))
        now += rng.expovariate(1 / 110)
    return stamped(sorted(e for e in events if e[0] < 30000))


def sales_csv(rng: random.Random) -> str:
    holes = {(30, 107), (74, 131), (75, 131), (76, 131)}  # day, store
    rows = ["date,store,orders,revenue\n"]
    for k in range(92):
        day = date(2026, 9, 1) + timedelta(k)
        for store in range(101, 149):
            if (k, store) not in holes:
                orders = rng.randint(20, 400)
                rows.append(f"{day},{store},{orders},{orders * rng.uniform(18, 42):.2f}\n")
    return "".join(rows)


TESTS = [
    "cart adds item",
    "cart removes item",
    "cart applies coupon",
    "cart rejects expired coupon",
    "orders creates order",
    "orders cancels order",
    "orders lists orders",
    "ledger posts entry",
    "ledger balances to zero",
    "ledger closes month",
]
MIGRATIONS = [
    "0039_orders_index",
    "0040_coupons",
    "0041_refunds",
    "0042_ledger",
    "0043_ledger_view",
]


def deployment(rng: random.Random, run: int, broken: bool) -> str:
    lines = []
    seconds = 0.0

    def say(step: str, text: str) -> None:
        nonlocal seconds
        seconds += rng.uniform(0.05, 3)
        time = datetime(2026, 12, 1 + run, 9) + timedelta(seconds=seconds)
        lines.append(f"test\t{step}\t{time.isoformat()}0Z {text}\n")

    say("Checkout", f"HEAD is now at {rng.getrandbits(28):07x}")
    say("Install", f"added {812 if run < 3 else 815} packages in {rng.randint(9, 15)}s")
    for name in MIGRATIONS:
        if not (broken and name == "0042_ledger"):
            say("Migrate", f"applied {name} ({rng.randint(8, 90)} ms)")
    say("Migrate", "schema is up to date")
    say("Seed", "seeded 12 accounts")
    for name in TESTS:
        failed = broken and name == "ledger posts entry"
        say("Test", f"{'FAIL' if failed else 'PASS'} {name} ({rng.randint(2, 60)} ms)")
        if failed:
            say("Test", 'Error: relation "ledger" does not exist')
            say("Test", "Process completed with exit code 1.")
            return "".join(lines)
    say("Test", f"10 passed in {rng.randint(2, 5)}.{rng.randint(0, 9)}s")
    for name in ("build", "scan", "push"):
        say("Image", f"{name} done in {rng.randint(3, 50)}s")
    say("Image", f"pushed sha256:{rng.getrandbits(48):012x}")
    say("Deploy", "staging is live")
    return "".join(lines)


def beats_log(rng: random.Random) -> str:
    """Only the heartbeat has a habit. Everything else comes when it likes."""
    every, lost = 120, range(600, 690)  # seconds, and beats counted from 0
    days = 2 * 24 * 3600
    events = []
    for k in range(days // every):
        at = k * every + 27 + rng.uniform(-0.2, 0.2)
        if k not in lost:
            events.append((at, "heartbeat ok"))
    now = rng.expovariate(1 / 140)
    while now < days:
        number = rng.randint(1000, 999999)
        text = rng.choice(
            [
                f"mail {number} accepted",
                f"mail {number} delivered",
                f"mail {number} deferred",
                f"mail {number} bounced",
                f"spam filter scored {number}",
                f"queue scanned, {number} bytes",
            ]
        )
        events.append((now, text))
        now += rng.expovariate(1 / 140)
    return stamped(sorted(events), datetime(2026, 12, 19))


def main() -> int:
    arguments = sys.argv[1:]
    check = arguments == ["--check"]
    if len(arguments) > 1 or (not check and arguments and arguments[0].startswith("-")):
        print(__doc__, file=sys.stderr)
        return 2
    here = Path(__file__).resolve().parent
    folder = Path(arguments[0]) if arguments and not check else here
    rng = random.Random(7)  # every file continues where the one before stopped
    files = {
        "checkout.log": checkout_log(rng),
        "auth.log": auth_log(rng),
        "sales.csv": sales_csv(rng),
    }
    for run in range(5):
        files[f"good-{run + 1}.log"] = deployment(rng, run, broken=False)
    files["bad.log"] = deployment(rng, 5, broken=True)
    # This one has random numbers of its own, so the files above stay as they were without it.
    files["beats.log"] = beats_log(random.Random(8))
    if not check:
        folder.mkdir(parents=True, exist_ok=True)
    differs = 0
    for name, text in files.items():
        found = hashlib.sha256(text.encode()).hexdigest()[:16]
        notes = [] if found == EXPECTED[name] else ["DIFFERS from the file the documents quote"]
        path = folder / name
        if not check:
            path.write_bytes(text.encode())
        elif not path.is_file():
            notes.append("MISSING in this folder")
        elif path.read_bytes() != text.encode():
            notes.append("DIFFERS from the file in this folder")
        differs += bool(notes)
        print("  ".join([f"{name:14} {found}", *notes]))
    return int(differs > 0)


if __name__ == "__main__":
    sys.exit(main())
