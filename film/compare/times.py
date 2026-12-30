"""Measures how long Typst needs for each book, and how much memory it uses."""

import json
import os
import platform
import statistics
import subprocess
from datetime import date

from programs import SIDES

PAGES = {"official": "official", "patched": "corrected"}
RUNS = 3
RUNS_OF_LARGEST = 1


def run_once(program, folder, side):
    command = [str(program), str(folder), PAGES[side]]
    told = subprocess.run(command, check=True, capture_output=True, text=True).stdout
    return json.loads(told)


def result_of(runs):
    """Gives the medians. The first word after the start of the program does not count."""
    return {
        "word": round(statistics.median(time for run in runs for time in run["words"][1:]), 4),
        "open": round(statistics.median(run["open"] for run in runs), 3),
        "memory": round(statistics.median(run["memory"] for run in runs)),
    }


def measure_book(timers, folder, runs):
    """Runs both programs in turn, so that other work on the computer changes both."""
    found = {side: [] for side in SIDES}
    for number in range(runs):
        for side in SIDES if number % 2 == 0 else reversed(SIDES):
            found[side].append(run_once(timers[side], folder, side))
            print(f"  {folder.name}, {side}: {json.dumps(found[side][-1])}", flush=True)
    results = {side: result_of(found[side]) for side in SIDES}
    values = {kind: {side: results[side][kind] for side in SIDES} for kind in results["official"]}
    return {"pages": found["official"][0]["pages"], "runs": runs} | values


def measure(timers, books):
    """Measures the books from the smallest to the largest."""
    names = list(books)
    return {
        name: measure_book(timers, books[name], RUNS_OF_LARGEST if name == names[-1] else RUNS)
        for name in names
    }


def machine():
    """Returns what the times depend on: the processor, the memory, and the system."""
    model = platform.machine()
    with open("/proc/cpuinfo", encoding="utf-8") as told:
        for line in told:
            if line.startswith("model name"):
                model = " ".join(line.split(":", 1)[1].split())
                break
    memory = os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES") / 2**30
    return f"{os.cpu_count()} processors, {model}, {memory:.0f} GB of memory, {platform.system()}"


def today():
    return date.today().isoformat()
