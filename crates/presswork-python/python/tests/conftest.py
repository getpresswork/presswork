"""The plugins of these tests, and the fonts for the tests of the cover library."""

from pathlib import Path

import pytest

from presswork.cover import Face, Sheet, inch

pytest_plugins = ["pytester"]

FONTS = Path(__file__).parents[3] / "presswork-ui" / "fonts"


@pytest.fixture(scope="session")
def sans() -> Face:
    """A font of the interface, with curves of the second degree."""
    return Face(FONTS / "Inter-SemiBold.ttf")


@pytest.fixture
def sheet() -> Sheet:
    """The sheet of a book with 243 pages of 5.5 x 8.5 inches."""
    return Sheet.for_book((inch(5.5), inch(8.5)), 243)
