"""The sheet of a cover: back, spine, and front, with the bleed round them.

All lengths are in points. The origin is the bottom left corner of the sheet, as in a PDF file.
"""

from dataclasses import dataclass
from typing import TYPE_CHECKING

from presswork.cover.ingramspark import PAPERS as _INGRAMSPARK
from presswork.cover.ingramspark import spine as _ingramspark_spine

if TYPE_CHECKING:
    from collections.abc import Callable, Iterable

POINTS_IN_INCH = 72.0


def inch(length: float) -> float:
    """Give a length in inches as points."""
    return length * POINTS_IN_INCH


def mm(length: float) -> float:
    """Give a length in millimeters as points."""
    return length / 25.4 * POINTS_IN_INCH


@dataclass(frozen=True)
class Printer:
    """The rules of a printer for a paperback cover."""

    name: str
    bleed: float
    """The printer cuts this much off each edge of the sheet."""
    safety: float
    """Letters stay this far inside the trim."""
    spine: Callable[[int], float]
    """The width of the spine for a count of pages."""
    spine_margin: float
    """Letters on the spine stay this far from each fold, because the fold can move."""
    thin_spine: tuple[float, float] | None = None
    """A spine that is thinner than the first length has the second length as its margin."""
    spine_text_from: int = 0
    """The printer prints letters on the spine only for a book with this count of pages or more."""

    def margin(self, spine_width: float) -> float:
        """Give the distance between the letters on a spine of this width and each fold."""
        if self.thin_spine is not None and spine_width < self.thin_spine[0]:
            return self.thin_spine[1]
        return self.spine_margin


LULU = Printer(
    "Lulu",
    bleed=inch(0.125),
    safety=inch(0.5),
    spine=lambda pages: round(inch(pages / 444 + 0.06), 2),
    spine_margin=inch(0.125),
)
"""The rules in the book creation guide of Lulu for a paperback."""

_KDP = {
    "white": 0.002252,
    "cream": 0.0025,
    "standard color": 0.002252,
    "premium color": 0.002347,
}
"""The thickness of one page in inches for each paper of Amazon KDP."""


def _paper(name: str, papers: Iterable[str], printer: str) -> str:
    paper = name.strip().lower()
    if paper not in papers:
        known = ", ".join(sorted(papers))
        message = f"{printer} does not have the paper “{name}”. Its papers are: {known}."
        raise ValueError(message)
    return paper


def amazon_kdp(paper: str = "white") -> Printer:
    """Give the rules of Amazon KDP for a paperback cover.

    The papers are `white`, `cream`, `standard color`, and `premium color`.

    Raises:
        ValueError: Amazon KDP does not have this paper.
    """
    page = _KDP[_paper(paper, _KDP, "Amazon KDP")]
    return Printer(
        f"Amazon KDP, {paper.strip().lower()}",
        bleed=inch(0.125),
        safety=inch(0.125),
        spine=lambda pages: inch(pages * page),
        spine_margin=inch(0.0625),
        spine_text_from=79,
    )


def ingramspark(paper: str = "white 50") -> Printer:
    """Give the rules of IngramSpark for a paperback cover with a perfect binding.

    The papers are `white 50`, `white 70`, `creme`, `groundwood`, `standard color 50`,
    `standard color 70`, `premium color`, and `ultra premium color`. The width of the spine is
    the width that the spine calculator of IngramSpark gives, to 0.001 inch. The safety is the
    recommended 0.25 inch. The template of IngramSpark permits 0.125 inch.

    Raises:
        ValueError: IngramSpark does not have this paper.
    """
    name = _paper(paper, _INGRAMSPARK, "IngramSpark")
    return Printer(
        f"IngramSpark, {name}",
        bleed=inch(0.125),
        safety=inch(0.25),
        spine=lambda pages: inch(_ingramspark_spine(name, pages)),
        spine_margin=inch(0.0625),
        thin_spine=(inch(0.35), inch(0.03125)),
        spine_text_from=48,
    )


@dataclass(frozen=True)
class Panel:
    """One part of the sheet after the trim: the back, the spine, or the front."""

    name: str
    left: float
    right: float
    foot: float
    head: float
    safety_at_sides: float
    safety: float

    @property
    def width(self) -> float:
        """The width after the trim."""
        return self.right - self.left

    @property
    def height(self) -> float:
        """The height after the trim."""
        return self.head - self.foot

    @property
    def center(self) -> float:
        """The vertical axis of the panel."""
        return (self.left + self.right) / 2

    @property
    def safe(self) -> tuple[float, float, float, float]:
        """The area for letters: left, foot, right, and head."""
        side = self.safety_at_sides
        return (
            self.left + side,
            self.foot + self.safety,
            self.right - side,
            self.head - self.safety,
        )


@dataclass(frozen=True)
class Sheet:
    """The full sheet that the printer gets."""

    trim_width: float
    trim_height: float
    spine_width: float
    bleed: float
    safety: float
    spine_margin: float = 0.0
    spine_text: bool = True
    """The printer prints letters on a spine of this book."""
    printer: str = ""

    @classmethod
    def for_book(cls, trim: tuple[float, float], pages: int, printer: Printer = LULU) -> Sheet:
        """Make the sheet for a book with this trim in points and this count of pages."""
        width = printer.spine(pages)
        return cls(
            trim[0],
            trim[1],
            width,
            printer.bleed,
            printer.safety,
            printer.margin(width),
            spine_text=pages >= printer.spine_text_from,
            printer=printer.name,
        )

    @property
    def width(self) -> float:
        """The width with the bleed."""
        return 2 * self.trim_width + self.spine_width + 2 * self.bleed

    @property
    def height(self) -> float:
        """The height with the bleed."""
        return self.trim_height + 2 * self.bleed

    @property
    def fold_left(self) -> float:
        """The fold between the back and the spine."""
        return self.bleed + self.trim_width

    @property
    def fold_right(self) -> float:
        """The fold between the spine and the front."""
        return self.fold_left + self.spine_width

    @property
    def foot(self) -> float:
        """The foot of the trim."""
        return self.bleed

    @property
    def head(self) -> float:
        """The head of the trim."""
        return self.bleed + self.trim_height

    def _panel(self, name: str, left: float, right: float, side: float) -> Panel:
        return Panel(name, left, right, self.foot, self.head, side, self.safety)

    @property
    def back(self) -> Panel:
        """The back cover."""
        return self._panel("back", self.bleed, self.fold_left, self.safety)

    @property
    def spine(self) -> Panel:
        """The spine. Its letters stay away from the two folds."""
        return self._panel("spine", self.fold_left, self.fold_right, self.spine_margin)

    @property
    def front(self) -> Panel:
        """The front cover."""
        return self._panel("front", self.fold_right, self.width - self.bleed, self.safety)

    @property
    def panels(self) -> tuple[Panel, Panel, Panel]:
        """The back, the spine, and the front."""
        return (self.back, self.spine, self.front)
