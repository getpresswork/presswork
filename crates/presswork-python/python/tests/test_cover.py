# pyright: basic
"""A cover file, and the checks of it."""

import hashlib
from typing import TYPE_CHECKING

import pymupdf
from reportlab.lib.colors import CMYKColor

from presswork.cover import BLACK, Cover, Face, Sheet, check, front, picture

if TYPE_CHECKING:
    from pathlib import Path

ISBN = "978-3-16-148410-0"
GROUND = CMYKColor(0.1, 0.5, 0.9, 0.1)


def draw(sheet: Sheet, path: Path, sans: Face, title_at: float | None = None) -> Cover:
    cover = Cover(sheet, path, "Candle Making", "Field Press")
    cover.canvas.setFillColor(GROUND)
    cover.canvas.rect(0, 0, sheet.width, sheet.height, stroke=0, fill=1)
    size = sans.fit(["Candle Making"], 280)
    cover.centered(
        sans, "Candle Making", size, (title_at or sheet.front.center, sheet.head - 120), BLACK
    )
    cover.down_the_spine(sans, "Candle Making", 14, sheet.head - sheet.safety, BLACK, 0.05)
    cover.barcode(ISBN, sans, sheet.back.safe[2], sheet.back.safe[1])
    cover.save()
    return cover


def test_the_file_has_the_size_of_the_sheet_and_its_boxes(
    sheet: Sheet, tmp_path: Path, sans: Face
) -> None:
    cover = draw(sheet, tmp_path / "cover.pdf", sans)
    page = pymupdf.open(cover.path)[0]
    assert abs(page.rect.width - sheet.width) < 0.01
    assert abs(page.trimbox.width - (sheet.width - 2 * sheet.bleed)) < 0.01


def test_the_file_has_no_font(sheet: Sheet, tmp_path: Path, sans: Face) -> None:
    cover = draw(sheet, tmp_path / "cover.pdf", sans)
    assert pymupdf.open(cover.path)[0].get_fonts() == []


def test_a_good_cover_has_no_problem_and_a_barcode_that_a_scanner_reads(
    sheet: Sheet, tmp_path: Path, sans: Face
) -> None:
    report = check(draw(sheet, tmp_path / "cover.pdf", sans))
    assert report.problems == []
    assert report.facts["barcode"] == "9783161484100"


def test_a_title_over_the_safety_line_is_a_problem(
    sheet: Sheet, tmp_path: Path, sans: Face
) -> None:
    cover = draw(sheet, tmp_path / "cover.pdf", sans, title_at=sheet.front.right - 100)
    problems = check(cover).problems
    assert len(problems) == 1
    assert "“Candle Making” on the front is" in problems[0]


def test_too_much_ink_is_a_problem_with_a_limit(sheet: Sheet, tmp_path: Path, sans: Face) -> None:
    cover = draw(sheet, tmp_path / "cover.pdf", sans)
    assert check(cover).facts["most ink"] == "159 %"
    assert "more than 150 %" in check(cover, ink_limit=150).problems[0]


def test_the_letters_on_the_spine_are_on_its_axis(sheet: Sheet, tmp_path: Path, sans: Face) -> None:
    cover = draw(sheet, tmp_path / "cover.pdf", sans)
    left, _, right, top = cover.inked[1].box
    assert abs((left + right) / 2 - sheet.spine.center) < 0.01
    assert top == sheet.head - sheet.safety


def test_the_front_is_the_trim_of_the_right_panel(sheet: Sheet, tmp_path: Path, sans: Face) -> None:
    cover = draw(sheet, tmp_path / "cover.pdf", sans)
    assert front(picture(cover.path, 72), sheet, 72).size == (396, 612)


def test_the_same_script_writes_the_same_bytes(sheet: Sheet, tmp_path: Path, sans: Face) -> None:
    digests = set()
    for name in ("one.pdf", "two.pdf"):
        path = draw(sheet, tmp_path / name, sans).path
        digests.add(hashlib.sha256(path.read_bytes()).hexdigest())
    assert len(digests) == 1


def test_letters_too_large_for_the_spine_are_a_problem(
    sheet: Sheet, tmp_path: Path, sans: Face
) -> None:
    cover = Cover(sheet, tmp_path / "cover.pdf")
    _ = cover.down_the_spine(sans, "Candle Making", 40, sheet.head - sheet.safety, BLACK)
    _ = cover.save()
    assert "on the spine is" in check(cover).problems[0]
