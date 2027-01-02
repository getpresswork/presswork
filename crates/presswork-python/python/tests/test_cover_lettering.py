# pyright: basic
"""The measures of a line of letters."""

from typing import TYPE_CHECKING

import pytest
from fontTools.ttLib import TTFont

from presswork.cover import Face

if TYPE_CHECKING:
    from pathlib import Path


def test_tracking_goes_between_the_letters_and_not_after_the_last(sans: Face) -> None:
    plain = sans.advance("AVA", 100)
    assert sans.advance("AVA", 100, tracking=0.1) == pytest.approx(plain + 20)


def test_the_font_applies_its_kerning(sans: Face) -> None:
    assert sans.advance("AV", 100) < sans.advance("A", 100) + sans.advance("V", 100)


def test_a_fitted_line_fills_the_measure_with_its_ink(sans: Face) -> None:
    size = sans.fit(["Candle", "Candle Making"], 280)
    left, _, right, _ = sans.ink("Candle Making")
    assert (right - left) * size == pytest.approx(280)


def test_a_font_without_a_recorded_cap_height_measures_its_capital(
    sans: Face, tmp_path: Path
) -> None:
    font = TTFont(sans.path)
    font["OS/2"].version = 1
    font.save(tmp_path / "old.ttf")
    old = Face(tmp_path / "old.ttf")
    assert old.cap == pytest.approx(sans.cap, abs=0.001)


def test_a_paragraph_breaks_into_lines_inside_the_measure(sans: Face) -> None:
    text = "The flame melts the fuel, the wick draws it up, and the heat turns it to gas."
    lines = sans.lines(text, 12, 200)
    assert " ".join(lines) == text
    assert len(lines) == 3
    assert all(sans.advance(line, 12) <= 200 for line in lines)


def test_a_word_longer_than_the_measure_gets_its_own_line(sans: Face) -> None:
    assert sans.lines("a incomprehensibilities b", 12, 40) == ["a", "incomprehensibilities", "b"]
