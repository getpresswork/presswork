"""The words about a false assertion."""

import ast
import inspect
from typing import TYPE_CHECKING, override

import pytest

from presswork import MM, Layout, about
from presswork.explain import Explanation, explain, in_words
from presswork.typst import cm, mm

if TYPE_CHECKING:
    from presswork.facts import LineFacts, PageFacts


def line(text: str, *, x: float = 50.0, baseline: float = 100.0) -> LineFacts:
    """Make a line of 120 points with the font Inter."""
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
                "width": 120.0,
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
    """Make a page of 300 by 400 points. The first page has the number 11."""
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
        "pages": [
            page(1, line("Black ink"), line("dries slowly", baseline=120.0)),
            page(2, line("Good paper", x=20 * MM)),
        ],
        "labels": [],
    }
)
LONG = "A long line about a printer who waits for the ink"


def explained(statement: str, **names: object) -> Explanation | None:
    """Explain an assertion that a test makes about the book."""
    node = ast.parse(statement).body[0]
    assert isinstance(node, ast.Assert)
    book = BOOK
    names |= {"book": book, "about": about, "MM": MM}
    frames: list[object] = []

    def run() -> None:
        # A frame with these names, as in a test.
        scope: dict[str, object] = {**names, "keep": frames.append, "here": inspect.currentframe}
        exec("def test(): keep(here())\ntest()", scope)  # noqa: S102  # The text is in this file.

    run()
    frame = frames[0]
    assert inspect.isframe(frame)
    return explain(frame, node)


def words(statement: str, **names: object) -> str | None:
    """Give the sentences about an assertion."""
    explanation = explained(statement, **names)
    return in_words(explanation.finding) if explanation else None


@pytest.mark.parametrize(
    ("statement", "expected"),
    [
        (
            'assert book.line("Black ink").left > 60 * MM',
            [
                "\u201cBlack ink\u201d on page 11 starts 17.6 mm from the left edge of the page.",
                "The test wants more than 60.0 mm.",
            ],
        ),
        (
            'assert 60 * MM < book.line("Black ink").left',
            [
                "\u201cBlack ink\u201d on page 11 starts 17.6 mm from the left edge of the page.",
                "The test wants more than 60.0 mm.",
            ],
        ),
        (
            'assert book.line("Good paper").left == about(20.04 * MM)',
            [
                "\u201cGood paper\u201d on page 12 starts 20.00 mm from the left edge of the page.",
                "The test wants 20.04 mm.",
            ],
        ),
        (
            'assert book.line("dries").top - book.line("Black").bottom > 5 * MM',
            [
                "The space between \u201cBlack ink\u201d on page 11 and",
                "\u201cdries slowly\u201d is 3.9 mm.",
                "The test wants more than 5.0 mm.",
            ],
        ),
        (
            'assert book.line("Black ink").page == book.line("Good paper").page',
            ["\u201cBlack ink\u201d is on page 11.", "The test wants page 12."],
        ),
        (
            'assert book.line("Black ink").size == about(10)',
            [
                "\u201cBlack ink\u201d on page 11 has a type size of 10.5 pt.",
                "The test wants 10.0 pt.",
            ],
        ),
        (
            'assert book.line("Black ink").font == "Libertinus Serif"',
            [
                "\u201cBlack ink\u201d on page 11 has the font \u201cInter\u201d.",
                "The test wants \u201cLibertinus Serif\u201d.",
            ],
        ),
        (
            "assert book.pages[1].is_right_hand",
            ["Page 12 is not a right-hand page."],
        ),
        (
            "assert not book.pages[0].is_right_hand",
            ["Page 11 is a right-hand page."],
        ),
        (
            'assert "Good paper" in book.pages[0]',
            ["Page 11 does not have the words \u201cGood paper\u201d."],
        ),
        (
            'assert "Good paper" not in book.pages[1]',
            ["Page 12 has the words \u201cGood paper\u201d."],
        ),
        ("assert len(book.pages) == 3", ["len(book.pages) is 2.", "The test wants 3."]),
    ],
)
def test_a_false_assertion_has_a_sentence(statement: str, expected: list[str]) -> None:
    assert words(statement) == " ".join(expected)


def test_only_the_false_part_has_a_sentence() -> None:
    found = words("assert book.pages[0].is_right_hand and book.pages[0].number == 3")

    assert found == "Page 11 is page 1 of the file. The test wants 3."


def test_the_name_of_a_line_in_a_loop_is_the_line_that_failed() -> None:
    found = words("assert line.left >= 22 * MM", line=BOOK.pages[1].lines[0])

    assert found is not None
    assert found.startswith("\u201cGood paper\u201d on page 12 starts 20.0 mm")


def test_a_long_line_is_short_in_the_sentence() -> None:
    book = Layout(
        {"messages": [], "problems": [], "pages": [page(1, line(LONG))], "labels": []},
    )

    found = words("assert line.left == 0", line=book.pages[0].lines[0])

    assert found is not None
    assert found.startswith("\u201cA long line about a printer who waits\u2026\u201d on page 11")


@pytest.mark.parametrize(
    "statement",
    [
        "assert 1 == 2 if book else False",
        "assert make_a_file() == 1",
        "assert unknown.left > 3",
        'assert book.line("not in the book").left > 3',
        "assert book.pages[0].left > 3",
        "assert [line for line in book.lines] == []",
        "assert book.pages[0].number == 1",
    ],
)
def test_an_assertion_that_is_true_or_unknown_has_no_sentence(statement: str) -> None:
    assert words(statement) is None


def test_no_function_of_the_test_runs_again() -> None:
    calls: list[int] = []

    def count() -> int:
        calls.append(1)
        return len(calls)

    assert words("assert count() == 5", count=count) is None
    assert calls == []


def test_the_frame_can_have_a_value_that_refuses_a_comparison() -> None:
    class Refuses:
        @override
        def __eq__(self, other: object) -> bool:
            raise TypeError

        @override
        def __hash__(self) -> int:
            return 0

    assert words("assert value == 5", value=Refuses()) is None


def test_the_lines_of_a_space_are_the_marks_on_the_page() -> None:
    found = explained('assert book.line("dries").top - book.line("Black").bottom > 5 * MM')

    assert found is not None
    assert found.page is BOOK.pages[0]
    assert [(mark.top, mark.bottom) for mark in found.marks] == [(93.0, 102.0), (113.0, 122.0)]


def test_a_mark_on_a_different_page_does_not_show() -> None:
    found = explained('assert book.line("Good").top - book.line("Black").bottom > 5 * MM')

    assert found is not None
    assert (found.page, len(found.marks)) == (BOOK.pages[0], 1)


def test_a_page_has_no_mark() -> None:
    found = explained("assert book.pages[1].is_right_hand")

    assert found is not None
    assert (found.page, found.marks) == (BOOK.pages[1], ())


def test_a_length_of_typst_is_the_wanted_value() -> None:
    assert words('assert book.line("Black").left > cm(6)', cm=cm) == (
        "\u201cBlack ink\u201d on page 11 starts 17.6 mm from the left edge of the page. "
        "The test wants more than 60.0 mm."
    )


def test_about_a_length_of_typst_is_the_wanted_value() -> None:
    sentence = words('assert book.line("Black").left == about(mm(30))', mm=mm)

    assert sentence is not None
    assert sentence.endswith("The test wants 30.0 mm.")


def test_a_page_number_belongs_to_the_line() -> None:
    explanation = explained("assert book.line('Good paper').page.label == '11'", book=BOOK)

    assert explanation is not None
    assert in_words(explanation.finding) == (
        "\u201cGood paper\u201d is on page 12. The test wants page 11."
    )
