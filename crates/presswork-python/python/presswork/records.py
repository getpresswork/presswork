"""Measurements that a test compares with the ones of an earlier run."""

import json
import os
from difflib import SequenceMatcher
from pathlib import Path
from typing import TypeGuard, cast

FOLDER = "recorded"
SAVED = "PRESSWORK_RECORDS"
TOLERANCE = 0.01

type Value = float | str | bool | list[Value] | dict[str, Value] | None
type Row = tuple[str, Value]


class Records:
    """The measurements of one test file, in a JSON file next to it.

    The tests cannot change the project. So the new measurements go into a folder that
    Presswork gives, and Presswork copies them into the project after the tests.
    """

    def __init__(self, root: Path, test_file: Path) -> None:
        """Read the measurements, if there are any."""
        path = test_file.parent / FOLDER / f"{test_file.stem}.json"
        self.path: Path = Path(os.environ.get(SAVED) or root) / path.relative_to(root)
        self._values: dict[str, dict[str, Value]] = {}
        # An earlier test of this run can have new measurements.
        file = self.path if self.path.is_file() else path
        if file.is_file():
            text = file.read_text(encoding="utf-8")
            self._values = cast("dict[str, dict[str, Value]]", json.loads(text))

    def known(self, test: str) -> dict[str, Value]:
        """Give the measurements of a test."""
        return self._values.get(test, {})

    def write(self, test: str, name: str, value: Value) -> None:
        """Save a measurement."""
        self._values.setdefault(test, {})[name] = value
        self.path.parent.mkdir(parents=True, exist_ok=True)
        text = json.dumps(self._values, indent=2, sort_keys=True, ensure_ascii=False)
        _ = self.path.write_text(f"{text}\n", encoding="utf-8", newline="\n")


def moves(name: str, before: Value, now: Value) -> list[str]:
    """Give each difference between two measurements, on a line of its own."""
    if isinstance(before, dict) and isinstance(now, dict):
        return _moves_of_rows(name, list(before.items()), list(now.items()))
    if isinstance(before, list) and isinstance(now, list):
        return _moves_of_list(name, before, now)
    if _is_length(before) and _is_length(now):
        change = now - before
        if abs(change) <= TOLERANCE:
            return []
        return [f"{name}: {before:.2f} -> {now:.2f} ({change:+.2f})"]
    return [] if before == now else [f"{name}: {_shown(before)} -> {_shown(now)}"]


def _moves_of_list(name: str, before: list[Value], now: list[Value]) -> list[str]:
    old_rows, new_rows = _rows(before), _rows(now)
    if old_rows is not None and new_rows is not None:
        return _moves_of_rows(name, old_rows, new_rows)
    if len(before) != len(now):
        return [f"{name}: {len(before)} values before, {len(now)} now"]
    return [
        move
        for index, (old, new) in enumerate(zip(before, now, strict=True))
        for move in moves(f"{name}[{index}]", old, new)
    ]


def _rows(values: list[Value]) -> list[Row] | None:
    """Read a list where each item is a name with its value."""
    rows: list[Row] = []
    for value in values:
        match value:
            case [str() as name, item]:
                rows.append((name, item))
            case _:
                return None
    return rows


def _moves_of_rows(name: str, before: list[Row], now: list[Row]) -> list[str]:
    """Compare the rows with the same name, also if there are new rows between them."""
    old_names, new_names = ([row[0] for row in rows] for rows in (before, now))
    found: list[str] = []
    matcher = SequenceMatcher(None, old_names, new_names, autojunk=False)
    for kind, old_start, old_end, new_start, new_end in matcher.get_opcodes():
        old, new = before[old_start:old_end], now[new_start:new_end]
        if kind == "equal":
            for (row, was), (_, is_now) in zip(old, new, strict=True):
                found.extend(moves(f"{name}, {row}", was, is_now))
            continue
        found.extend(f"{name}, {row}: gone, it was {_shown(value)}" for row, value in old)
        found.extend(f"{name}, {row}: new, {_shown(value)}" for row, value in new)
    return found


def _shown(value: Value) -> str:
    return value if isinstance(value, str) and value.strip() else repr(value)


def _is_length(value: Value) -> TypeGuard[float]:
    return isinstance(value, float | int) and not isinstance(value, bool)
