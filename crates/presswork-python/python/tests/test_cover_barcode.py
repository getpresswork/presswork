"""The bars of an ISBN."""

import pytest

from presswork.cover import barcode


def test_an_isbn_has_thirteen_digits_and_a_correct_last_digit() -> None:
    assert barcode.digits_of("978-3-16-148410-0") == "9783161484100"
    with pytest.raises(barcode.IsbnError, match="must be 0"):
        _ = barcode.digits_of("978-3-16-148410-1")
    with pytest.raises(barcode.IsbnError, match="13 digits"):
        _ = barcode.digits_of("3-16-148410-X")


def test_the_symbol_has_three_guards_and_thirty_bars() -> None:
    bars = barcode.bars("978-3-16-148410-0")
    assert len(bars) == 30
    assert [bar.left for bar in bars if bar.is_guard] == [11, 13, 57, 59, 103, 105]


def test_no_bar_is_in_a_quiet_zone() -> None:
    bars = barcode.bars("979-10-343-0425-7")
    assert min(bar.left for bar in bars) == barcode.QUIET_LEFT
    assert max(bar.left + bar.width for bar in bars) == barcode.WIDTH - barcode.QUIET_RIGHT
