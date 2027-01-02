"""The sheet comes from the trim and the count of pages."""

import pytest

from presswork.cover import LULU, Sheet, inch


def test_the_spine_of_lulu_agrees_with_its_templates() -> None:
    assert LULU.spine(147) == pytest.approx(inch(0.391), abs=0.05)
    assert LULU.spine(102) == pytest.approx(inch(0.290), abs=0.05)


def test_the_sheet_has_two_covers_the_spine_and_the_bleed(sheet: Sheet) -> None:
    assert (sheet.width, sheet.height) == pytest.approx((853.73, 630.0))


def test_the_panels_meet_at_the_folds(sheet: Sheet) -> None:
    back, spine, front = sheet.panels
    assert back.right == spine.left == sheet.fold_left
    assert spine.right == front.left == sheet.fold_right
    assert back.width == front.width == inch(5.5)


def test_letters_on_the_spine_stay_away_from_the_folds(sheet: Sheet) -> None:
    assert sheet.spine.safe[0] == sheet.fold_left + inch(0.125)
    assert sheet.front.safe[0] == sheet.fold_right + inch(0.5)
