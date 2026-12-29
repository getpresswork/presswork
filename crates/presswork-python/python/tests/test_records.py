"""The measurements of an earlier run."""

from typing import TYPE_CHECKING

import pytest

from presswork.records import SAVED, Records, Value, moves

if TYPE_CHECKING:
    from pathlib import Path


@pytest.mark.parametrize(
    ("before", "now", "expected"),
    [
        (10.0, 10.005, []),
        (10.0, 12.5, ["a: 10.00 -> 12.50 (+2.50)"]),
        ("i", "ii", ["a: i -> ii"]),
        ("i", "", ["a: i -> ''"]),
        ([1, 2], [1, 3], ["a[1]: 2.00 -> 3.00 (+1.00)"]),
        ([1], [1, 2], ["a: 1 values before, 2 now"]),
        ({"x": 1, "y": 2}, {"x": 1, "z": 3}, ["a, y: gone, it was 2", "a, z: new, 3"]),
        ([["Ink", "7"], ["Oil", "9"]], [["Ink", "8"], ["Oil", "9"]], ["a, Ink: 7 -> 8"]),
        (
            [["Ink", "7"], ["Oil", "9"]],
            [["Ink", "7"], ["Paper", "8"], ["Oil", "10"]],
            ["a, Paper: new, 8", "a, Oil: 9 -> 10"],
        ),
        (True, 1, []),
        (None, 4.0, ["a: None -> 4.0"]),
    ],
)
def test_a_move_names_the_old_and_the_new_value(
    before: Value, now: Value, expected: list[str]
) -> None:
    assert moves("a", before, now) == expected


def test_the_measurements_stay_in_a_file_next_to_the_test(tmp_path: Path) -> None:
    test_file = tmp_path / "test_book.py"
    Records(tmp_path, test_file).write("test_a", "gap", [1.5, "é"])

    assert Records(tmp_path, test_file).known("test_a") == {"gap": [1.5, "é"]}
    assert (tmp_path / "recorded" / "test_book.json").read_text(encoding="utf-8").endswith("}\n")


def test_new_measurements_go_into_the_folder_of_presswork(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    root, saved = tmp_path / "book", tmp_path / "saved"
    test_file = root / "tests" / "test_book.py"
    Records(root, test_file).write("test_a", "gap", 1.0)
    monkeypatch.setenv(SAVED, str(saved))

    Records(root, test_file).write("test_a", "gap", 2.0)
    Records(root, test_file).write("test_b", "gap", 3.0)

    known = Records(root, test_file)
    assert (known.known("test_a"), known.known("test_b")) == ({"gap": 2.0}, {"gap": 3.0})
    assert (saved / "tests" / "recorded" / "test_book.json").is_file()
    monkeypatch.delenv(SAVED)
    assert Records(root, test_file).known("test_a") == {"gap": 1.0}
