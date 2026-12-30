"""Compare the recorded times of the actions in the app with their limits.

Usage: python3 check-action-times.py TIMES_FILE

Each line of the file has the time of one action, its limit, and its name, with tabs between
them. Both times are in microseconds. One slow run is not a fault, because the computer has
other work too. So the middle time of each action counts.
"""

import sys
from collections import defaultdict
from pathlib import Path
from statistics import median

SHOWN = 20


def middle_times(lines: list[str]) -> dict[str, tuple[float, float, int]]:
    """Return the middle time and the limit of each action in milliseconds, and its runs."""
    times = defaultdict(list)
    limits = {}
    for line in lines:
        time, limit, action = line.split("\t")
        times[action].append(int(time) / 1000)
        limits[action] = int(limit) / 1000
    return {action: (median(runs), limits[action], len(runs)) for action, runs in times.items()}


def main() -> int:
    """Print the slowest actions, and fail if one is over its limit."""
    actions = middle_times(Path(sys.argv[1]).read_text(encoding="utf-8").splitlines())
    if not actions:
        print("The file has no times.")
        return 1
    order = sorted(actions, key=lambda action: actions[action][0] / actions[action][1])
    slow = [action for action in order if actions[action][0] > actions[action][1]]
    print(f"{len(actions)} actions, {len(slow)} over the limit. The slowest:")
    for action in reversed(order[-max(SHOWN, len(slow)) :]):
        time, limit, runs = actions[action]
        mark = "OVER THE LIMIT" if time > limit else ""
        print(f"{time:9.2f} ms  limit {limit:4.0f} ms  {runs:5} runs  {action}  {mark}".rstrip())
    return 1 if slow else 0


if __name__ == "__main__":
    sys.exit(main())
