"""The values at the end of the lines of a test."""

import contextlib
import sys
from typing import TYPE_CHECKING, cast

import pytest

from presswork import MM, Layout, about
from presswork.typst import cm, mm
from presswork.watch import Measured, watched

if TYPE_CHECKING:
    from collections.abc import Callable
    from pathlib import Path

    from presswork.facts import LineFacts, PageFacts


def line(text: str, *, x: float, baseline: float) -> LineFacts:
    """Make a line of 100 points."""
    return {
        "part": "text",
        "paragraph": None,
        "baseline": baseline,
        "ascent": 7.0,
        "descent": 2.0,
        "text": text,
        "runs": [
            {
                "text": text,
                "x": x,
                "baseline": baseline,
                "width": 100.0,
                "size": 10.5,
                "font": "Inter",
                "weight": 400,
                "style": "normal",
                "color": "#000000",
            }
        ],
        "setting": None,
        "source": None,
    }


def page(number: int, *lines: LineFacts) -> PageFacts:
    """Make a page. The first page has the number 11."""
    return {
        "number": number,
        "label": str(number + 10),
        "width": 300.0,
        "height": 400.0,
        "margin": {"left": 40.0, "top": 40.0, "right": 40.0, "bottom": 40.0},
        "lines": list(lines),
        "spaces": [],
        "drawings": [],
    }


BOOK = Layout(
    {
        "messages": [],
        "problems": [],
        "labels": [],
        "pages": [
            page(1, line("Ink", x=20 * MM, baseline=100.0)),
            page(2, line("Paper", x=30 * MM, baseline=100.0), line("Oil", x=0.0, baseline=209.0)),
        ],
    }
)


def values(tmp_path: Path, body: str) -> list[Measured]:
    """Run a test with these lines, and give the values. The first line has the number 2."""
    file = tmp_path / "test_values.py"
    lines = [f"    {line}" for line in body.splitlines()]
    text = "\n".join(["def test_a(book):", *lines]) + "\n"
    _ = file.write_text(text, encoding="utf-8")
    scope: dict[str, object] = {"about": about, "cm": cm, "mm": mm}
    exec(compile(text, str(file), "exec"), scope)  # noqa: S102  # The text is in this file.
    test = cast("Callable[[Layout], None]", scope["test_a"])
    found: list[Measured] = []
    with contextlib.suppress(AssertionError), watched(test, file, found):
        test(BOOK)
    return found


def test_an_assertion_has_the_value_that_it_measures(tmp_path: Path) -> None:
    found = values(tmp_path, "assert book.line('Ink').left > cm(1)")

    assert found == [
        {"line": 2, "kind": "number", "least": 20.0, "most": 20.0, "digits": 1, "unit": "mm"}
    ]


def test_a_false_assertion_also_has_its_value(tmp_path: Path) -> None:
    [found] = values(tmp_path, "assert (\n    book.line('Ink').font == 'Libertinus Serif'\n)")

    assert found == {"line": 4, "kind": "words", "words": ["Inter"]}


def test_a_false_assertion_keeps_the_values_before_it(tmp_path: Path) -> None:
    found = values(tmp_path, "ink = book.line('Ink')\nassert ink.left > cm(5)\nlast = ink.page")

    assert [value["line"] for value in found] == [2, 3]


def test_an_assertion_in_a_loop_has_the_smallest_and_the_largest_value(tmp_path: Path) -> None:
    body = "for page in book:\n    for line in page.body:\n        assert line.left >= 0"

    [found] = values(tmp_path, body)

    assert (found["line"], found.get("least"), found.get("most")) == (4, 0.0, 30.0)


def test_a_name_has_the_page_or_the_space(tmp_path: Path) -> None:
    body = "paper = book.line('Paper')\noil = book.line('Oil')\nspace = oil.top - paper.bottom"

    first, _, space = values(tmp_path, body)

    assert first == {"line": 2, "kind": "page", "words": ["12"]}
    assert (space.get("least"), space.get("unit")) == (35.3, "mm")


@pytest.mark.parametrize(
    "body",
    [
        "assert book.line('Ink').page.label == '11'",
        "assert book.line('Ink').left == about(mm(20))",
        "assert 'Ink' in book.pages[0]",
        "assert book.pages[0].is_right_hand or True",
        "count = 3",
    ],
)
def test_a_line_without_a_new_value_has_none(tmp_path: Path, body: str) -> None:
    assert values(tmp_path, body) == []


def test_a_very_long_loop_has_no_value(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr("presswork.watch._MOST_TIMES", 3)
    body = "for number in range(9):\n    assert book.pages[0].width > number"

    assert values(tmp_path, body) == []


def test_the_tool_of_a_debugger_stays(tmp_path: Path) -> None:
    tools = [4, 3]
    for tool in tools:
        sys.monitoring.use_tool_id(tool, "other")
    try:
        assert values(tmp_path, "assert book.line('Ink').left > cm(1)") == []
    finally:
        for tool in tools:
            sys.monitoring.free_tool_id(tool)
