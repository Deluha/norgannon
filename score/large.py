"""Makes four large logs and measures nor on them: the figures of docs/code.md section 6.

    cargo build --release
    python3 score/large.py             make them in target/large, run nor on each, print time and memory
    python3 score/large.py jobs        only this one
    NOR=path python3 score/large.py    another copy of the command

million     1,000,000 lines, 95 MB: jobs, requests, queues and a heartbeat, all at once
jobs        50 MB of short lines. Each job has six of them
short       50 MB of shorter lines. Each job has three of them
postgres    50 MB: score/files/postgres.log, over and over

The files are the same on every run and every machine. The times are not: run it on a quiet one. The
memory is the most that the whole program held at once, and is known on Linux only.
"""

import os
import random
import subprocess
import sys
import time
from datetime import datetime, timedelta
from pathlib import Path

HERE = Path(__file__).resolve().parent
FOLDER = HERE.parent / "target" / "large"
SIZE = 50_000_000
START = datetime(2026, 12, 1)  # noqa: DTZ001 - the times in these logs carry no zone, on purpose.
# nor may take so many seconds, and for a million lines so many MB: docs/code.md section 6.
TARGETS = {"million": (10, 500), "jobs": (6, None), "short": (6, None), "postgres": (6, None)}


def stamp(ms: int) -> str:
    return f"{START + timedelta(milliseconds=ms):%Y-%m-%d %H:%M:%S}.{ms % 1000:03}"


def million() -> bytes:
    rng = random.Random(1)
    queues = ["api", "worker", "scheduler", "mailer", "billing", "search"]
    paths = ["/orders", "/cart", "/users", "/login", "/search", "/invoices", "/reports"]
    lines, running = [], []  # for each job its number, its worker, and how far it is
    now, beat, job = 0, 0, 1_000_000
    while len(lines) < 1_000_000:
        now += rng.randint(5, 60)
        if now >= beat:
            lines.append(f"{stamp(beat or now)} INFO scheduler heartbeat from node-01")
            beat += 60_000
        what = rng.random()
        if what < 0.12 or not running:
            job += 1
            worker = rng.randint(1, 16)
            running.append([job, worker, 0])
            text = f"accepted from queue {rng.choice(queues)} with priority {rng.randint(1, 9)}"
            text = f"INFO worker-{worker} job {job} {text}"
        elif what < 0.66:
            at = rng.randrange(len(running))
            one = running[at]
            one[2] += 1
            if one[2] == 1:
                text = f"started, {rng.randint(10, 9999)} records to read"
            elif one[2] == 2:
                text = f"checkpoint written to /var/lib/jobs/{one[0]}/state after {rng.randint(5, 900)} ms"
            elif one[2] == 3:
                text = f"uploaded {rng.randint(1000, 999_999)} bytes to the archive"
            else:
                text = f"finished in {rng.randint(100, 99_999)} ms with status ok"
                running[at] = running[-1]
                running.pop()
            text = f"INFO worker-{one[1]} job {one[0]} {text}"
        elif what < 0.95:
            number = f"{rng.getrandbits(32):08x}"
            page = f"{rng.choice(paths)}/{rng.randint(1, 50_000)}"
            address = f"10.{rng.randint(0, 3)}.{rng.randint(0, 255)}.{rng.randint(1, 254)}"
            text = f"INFO api request {number} GET {page} from {address} status 200 in {rng.randint(1, 900)} ms"
        else:
            text = f"WARN queue {rng.choice(queues)} depth {rng.randint(1, 500)} is above its usual level"
        lines.append(f"{stamp(now)} {text}")
    return ("\n".join(lines) + "\n").encode()


def jobs(steps: list[str], seed: int) -> bytes:
    rng = random.Random(seed)
    lines, running = [], []  # for each job its number, and how many of its lines are written
    now, job, size = 0, 9000, 0
    while size < SIZE - 60:
        now += rng.randint(50, 900)
        if len(running) < 3 or (len(running) < 40 and rng.random() < 1 / len(steps)):
            job += 1
            running.append([job, 0])
            at = len(running) - 1
        else:
            at = rng.randrange(len(running))
        one = running[at]
        lines.append(f"{stamp(now)} job {one[0]} {steps[one[1]]}")
        size += len(lines[-1]) + 1
        one[1] += 1
        if one[1] == len(steps):
            running[at] = running[-1]
            running.pop()
    return ("\n".join(lines) + "\n").encode()


def postgres() -> bytes:
    log = (HERE / "files" / "postgres.log").read_bytes()
    return log * (SIZE // len(log))


MADE = {
    "million": million,
    "jobs": lambda: jobs(["opened", "started", "read its input", "wrote part", "saved", "closed"], 2),
    "short": lambda: jobs(["started", "saved", "done"], 3),
    "postgres": postgres,
}


def measure(command: str, path: Path) -> tuple[float, float]:
    """Seconds, and the most memory in MB."""
    began = time.monotonic()
    nor = subprocess.Popen([command, "--json", "--", path], stdout=subprocess.DEVNULL)
    if not hasattr(os, "wait4"):
        code, memory = nor.wait(), 0
    else:
        _, status, used = os.wait4(nor.pid, 0)
        code, memory = os.waitstatus_to_exitcode(status), used.ru_maxrss / 1000
    if code not in (0, 1):
        sys.exit(f"nor ended with exit code {code} on {path}")
    return time.monotonic() - began, memory


def main() -> None:
    if sys.argv[1:2] == ["--make"]:
        Path(sys.argv[3]).write_bytes(MADE[sys.argv[2]]())
        return
    names = sys.argv[1:] or list(MADE)
    if unknown := [name for name in names if name not in MADE]:
        sys.exit(f"there is no {unknown[0]}. Choose from: {', '.join(MADE)}")
    command = os.environ.get("NOR", str(HERE.parent / "target" / "release" / "nor"))
    FOLDER.mkdir(parents=True, exist_ok=True)
    print("file            MB       lines  seconds  target    memory  target")
    for name in names:
        path = FOLDER / f"{name}.log"
        if not path.exists():
            part = path.with_suffix(".part")
            # In a process of its own: what this one has held counts as memory of the command.
            subprocess.run([sys.executable, __file__, "--make", name, part], check=True)
            part.rename(path)
        seconds, memory = measure(command, path)
        text = path.read_bytes()
        most, most_memory = TARGETS[name]
        room = f"{most_memory} MB" if most_memory else ""
        size, lines = len(text) / 1e6, text.count(b"\n")
        print(f"{name:10} {size:7.1f} {lines:11,} {seconds:8.1f} {most:7} {memory:6.0f} MB {room:>7}", flush=True)
        del text


main()
