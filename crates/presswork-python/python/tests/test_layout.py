"""The pages that a test measures."""

from typing import TYPE_CHECKING

import pytest

from presswork import Layout, NotFoundError, about, typst
from presswork.layout import shortened

if TYPE_CHECKING:
    from presswork.facts import (
        LabelFacts,
        LineFacts,
        MessageFacts,
        PageFacts,
        ProblemFacts,
        SettingFacts,
    )


def line(
    text: str,
    *,
    paragraph: int | None = None,
    end: str = "word",
    index: int = 0,
    baseline: float = 100.0,
) -> LineFacts:
    """Make a line with one font."""
    setting: SettingFacts | None = None
    if paragraph is not None:
        setting = {
            "index": index,
            "count": 2,
            "x": 40.0,
            "width": 200.0,
            "natural": 190.0,
            "ratio": 0.5,
            "extra": 0.0,
            "end": end,
        }
    return {
        "part": "text",
        "paragraph": paragraph,
        "baseline": baseline,
        "ascent": 7.0,
        "descent": 2.0,
        "text": text,
        "runs": [
            {
                "text": text,
                "x": 50.0,
                "baseline": baseline,
                "width": 120.0,
                "size": 10.0,
                "font": "Libertinus Serif",
                "weight": 400,
                "style": "normal",
                "color": "#000000",
            }
        ],
        "setting": setting,
        "source": {"file": "main.typ", "line": 3, "column": 1},
    }


def page(number: int, label: str, *lines: LineFacts) -> PageFacts:
    """Make a page of 300 by 400 points."""
    return {
        "number": number,
        "label": label,
        "width": 300.0,
        "height": 400.0,
        "margin": {"left": 40.0, "top": 40.0, "right": 40.0, "bottom": 40.0},
        "lines": list(lines),
        "spaces": [],
        "drawings": [],
    }


def layout(*pages: PageFacts) -> Layout:
    """Make a document without messages."""
    return Layout({"messages": [], "problems": [], "pages": list(pages), "labels": []})


def test_a_line_has_its_edges() -> None:
    found = layout(page(1, "i", line("Black ink", paragraph=0))).line("Black\u00a0ink")

    assert (found.left, found.right, found.top, found.bottom) == (50.0, 170.0, 93.0, 102.0)
    assert (found.indent, found.is_first, found.is_last) == (10.0, True, False)
    assert (found.page.label, str(found.source)) == ("i", "main.typ:3")


def test_a_paragraph_goes_across_pages_without_its_hyphens() -> None:
    pages = layout(
        page(1, "1", line("The print\u00ad", paragraph=4, end="hyphen")),
        page(2, "2", line("er waits.", paragraph=4, end="paragraph", index=1)),
    )

    paragraph = pages.paragraph("printer waits")

    assert paragraph.text == "The printer waits."
    assert [page.label for page in paragraph.pages] == ["1", "2"]
    assert paragraph.lines[1].is_last


def test_a_search_without_one_result_names_the_nearest_lines() -> None:
    pages = layout(page(1, "1", line("Black ink"), line("Black paper")))

    with pytest.raises(
        NotFoundError, match=r"no line with “Black oil”.*“Black ink” on page 1, “Black paper”"
    ):
        _ = pages.line("Black oil")
    with pytest.raises(NotFoundError, match="more than one line with “Black”"):
        _ = pages.line("Black")
    with pytest.raises(NotFoundError, match="no page 7"):
        _ = pages.page(7)


def test_words_that_are_also_in_the_contents_have_a_message_of_their_own() -> None:
    contents, heading = line("Ink"), line("Ink")
    contents["part"], heading["part"] = "contents", "heading"
    pages = layout(page(1, "1", contents), page(2, "2", heading))

    with pytest.raises(NotFoundError, match='Write part="heading"'):
        _ = pages.line("Ink")
    assert pages.line("Ink", part="heading").page.label == "2"


def test_words_across_two_lines_have_a_message_of_their_own() -> None:
    pages = layout(
        page(1, "1", line("Good ink dries", paragraph=1), line("slowly in winter.", paragraph=1))
    )

    with pytest.raises(NotFoundError, match="they go across two lines"):
        _ = pages.line("dries slowly")


def test_a_search_for_an_unknown_label_names_the_nearest_one() -> None:
    label: LabelFacts = {"name": "plates", "page": 1, "x": 0.0, "y": 0.0, "text": "Plate 1"}
    pages = Layout(
        {"pages": [page(1, "1", line("Ink"))], "messages": [], "labels": [label], "problems": []}
    )

    assert pages.labels["plates"].text == "Plate 1"
    with pytest.raises(NotFoundError, match=r"no label <plate>\. The nearest are: <plates>"):
        _ = pages.labels["plate"]


def test_a_line_has_the_space_above_it() -> None:
    first, second = line("Ink", baseline=100.0), line("Paper", baseline=120.0)
    lines = layout(page(1, "1", first, second, line("Column", baseline=100.0))).pages[0].lines

    assert lines[0].space_above is None
    assert lines[1].space_above == lines[1].top - lines[0].bottom
    assert lines[2].space_above is None


@pytest.mark.parametrize(
    "words", ["\"It's", "dry--or wet...", "\u201cIt\u2019s", "a---b", "3 -5", "It's   dry"]
)
def test_a_search_finds_the_typographic_signs(words: str) -> None:
    text = "\u201cIt\u2019s dry\u2013or wet\u2026\u201d a\u2014b 3 \u22125"

    assert words in layout(page(1, "1", line(text))).pages[0]


@pytest.mark.parametrize("words", ["It\u2019s", "a--b", "a\u2013b", "1861.1865"])
def test_a_search_knows_the_difference_between_signs(words: str) -> None:
    text = "It's 1861-1865 a-b"

    assert words not in layout(page(1, "1", line(text))).pages[0]


def test_a_measurement_can_have_a_small_difference() -> None:
    first = layout(page(1, "1", line("Ink"))).pages[0]

    assert first.lines[0].center == about(110.04)
    assert first.lines[0].width != about(120.1)
    assert first.area.width == about(typst.inch(3) + typst.pt(4))
    assert first.area.height == about(typst.mm(112.9), within=0.1)
    with pytest.raises(TypeError, match=r"2em depends on the type size"):
        _ = about(typst.em(2))


def test_a_message_shows_the_line_of_the_source() -> None:
    facts: MessageFacts = {
        "severity": "error",
        "text": "unknown variable: inc",
        "hints": ["is it ink?"],
        "place": {"file": "a.typ", "line": 2, "column": 9},
        "source": "\tBlack #inc",
        "length": 3,
    }

    errors = Layout({"messages": [facts], "problems": [], "pages": [], "labels": []}).errors

    assert str(errors[0]).splitlines() == [
        "a.typ:2: error: unknown variable: inc",
        "   Black #inc",
        "          ^^^",
        "  hint: is it ink?",
    ]


def test_a_problem_has_its_page_and_its_measurements() -> None:
    facts: ProblemFacts = {
        "kind": "loose-line",
        "page": 1,
        "source": {"file": "a.typ", "line": 2, "column": 7},
        "spacing": 180,
    }

    found = Layout(
        {"messages": [], "problems": [facts], "pages": [page(1, "iv")], "labels": []}
    ).problems

    assert repr(found) == "[<loose-line on page iv from a.typ:2 spacing=180>]"
    assert found[0].measured == {"spacing": 180}


def test_a_line_outside_a_paragraph_has_no_indent() -> None:
    found = layout(page(1, "1", line("12"))).line("12")

    with pytest.raises(ValueError, match="not a line of a paragraph"):
        _ = found.indent


@pytest.mark.parametrize(
    ("text", "shown"),
    [
        ("Good ink dries slowly.", "Good ink dries slowly."),
        ("Good books start with good paper. The weight", "Good books start with good paper. The…"),
        ("Good books start with very good paper, and it", "Good books start with very good paper…"),
        ("x" * 50, "x" * 39 + "…"),
    ],
)
def test_a_long_text_ends_with_a_complete_word(text: str, shown: str) -> None:
    assert shortened(text) == shown
