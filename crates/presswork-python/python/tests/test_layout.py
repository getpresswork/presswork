"""The pages that a test measures."""

from typing import TYPE_CHECKING

import pytest

from presswork import Layout, NotFoundError

if TYPE_CHECKING:
    from presswork.facts import LineFacts, PageFacts, SettingFacts


def line(
    text: str, *, paragraph: int | None = None, end: str = "word", index: int = 0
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
        "baseline": 100.0,
        "ascent": 7.0,
        "descent": 2.0,
        "text": text,
        "runs": [
            {
                "text": text,
                "x": 50.0,
                "baseline": 100.0,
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
    return Layout({"messages": [], "pages": list(pages), "labels": []})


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
        NotFoundError, match=r"no line with 'Black oil'.*<line 'Black ink' on page 1>"
    ):
        _ = pages.line("Black oil")
    with pytest.raises(NotFoundError, match="more than one line with 'Black'"):
        _ = pages.line("Black")
    with pytest.raises(NotFoundError, match="no page 7"):
        _ = pages.page(7)


def test_a_line_outside_a_paragraph_has_no_indent() -> None:
    found = layout(page(1, "1", line("12"))).line("12")

    with pytest.raises(ValueError, match="not a line of a paragraph"):
        _ = found.indent
