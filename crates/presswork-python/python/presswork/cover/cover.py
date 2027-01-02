# pyright: basic
"""A cover that a script draws with ReportLab.

The script draws pictures and shapes on `Cover.canvas` with all functions of ReportLab. It sets
letters and the barcode with the functions of `Cover`, which keep the place of each of them for
the checks.
"""

from dataclasses import dataclass
from pathlib import Path
from typing import Any

import pymupdf
from reportlab import rl_config
from reportlab.lib.colors import CMYKColor
from reportlab.pdfgen import canvas as reportlab_canvas

from presswork.cover.barcode import BAR, DIGIT_PLACES, GUARD, MODULE_MM, WIDTH, bars, digits_of
from presswork.cover.lettering import Box, Face, outline
from presswork.cover.sheet import Sheet, mm

BLACK = CMYKColor(0, 0, 0, 1)
WHITE = CMYKColor(0, 0, 0, 0)
_EMPTY_TEXT = b"BT /F1 12 Tf 14.4 TL ET"


@dataclass(frozen=True)
class Inked:
    """The box of some letters or of the barcode on the sheet."""

    what: str
    box: Box


class Cover:
    """One PDF page with the size of the sheet."""

    def __init__(self, sheet: Sheet, path: str | Path, title: str = "", author: str = "") -> None:
        """Start the file. `save` completes it."""
        rl_config.useA85 = 0
        self.sheet: Sheet = sheet
        self.path: Path = Path(path)
        # With `invariant`, ReportLab writes no date and no random identifier.
        self.canvas: Any = reportlab_canvas.Canvas(
            str(path), pagesize=(sheet.width, sheet.height), invariant=1
        )
        self.inked: list[Inked] = []
        self.isbn: str | None = None
        if title:
            self.canvas.setTitle(title)
        if author:
            self.canvas.setAuthor(author)

    def text(
        self,
        face: Face,
        text: str,
        size: float,
        at: tuple[float, float],
        fill: Any,
        tracking: float = 0.0,
        stroke: tuple[Any, float] | None = None,
    ) -> Box:
        """Set a line with its pen at this place on the baseline.

        With `stroke`, a color and a width, the letters get an outline and no fill.
        """
        x, y = at
        path = outline(self.canvas, face, text, size, x, y, tracking)
        if stroke:
            self.canvas.setStrokeColor(stroke[0])
            self.canvas.setLineWidth(stroke[1])
            self.canvas.setLineJoin(1)
            self.canvas.drawPath(path, stroke=1, fill=0)
        else:
            self.canvas.setFillColor(fill)
            self.canvas.drawPath(path, stroke=0, fill=1, fillMode=1)
        left, bottom, right, top = face.ink(text, tracking)
        box = (x + left * size, y + bottom * size, x + right * size, y + top * size)
        self.inked.append(Inked(text, box))
        return box

    def centered(
        self,
        face: Face,
        text: str,
        size: float,
        at: tuple[float, float],
        fill: Any,
        tracking: float = 0.0,
    ) -> Box:
        """Set a line with the center of its ink at `at[0]`.

        The advance of a line has the side bearings of its first and last letter, so a line
        that is centered on its advance looks off its axis.
        """
        left, _, right, _ = face.ink(text, tracking)
        return self.text(
            face, text, size, (at[0] - (left + right) / 2 * size, at[1]), fill, tracking
        )

    def paragraph(
        self,
        face: Face,
        text: str,
        size: float,
        at: tuple[float, float],
        measure: float,
        fill: Any,
        leading: float = 1.35,
    ) -> float:
        """Set a paragraph with an even left edge, from its first baseline down.

        `leading` is the distance between two baselines, as a multiple of the size.

        Returns:
            The baseline for the first line of a paragraph after this one.
        """
        x, y = at
        for line in face.lines(text, size, measure):
            self.text(face, line, size, (x, y), fill)
            y -= size * leading
        return y

    def down_the_spine(
        self, face: Face, text: str, size: float, top: float, fill: Any, tracking: float = 0.0
    ) -> Box:
        """Set a line that reads from the head to the foot, on the axis of the spine."""
        left, bottom, right, ink_top = face.ink(text, tracking)
        center = self.sheet.spine.center
        self.canvas.saveState()
        self.canvas.translate(center, top)
        self.canvas.rotate(-90)
        path = outline(
            self.canvas, face, text, size, -left * size, -(bottom + ink_top) / 2 * size, tracking
        )
        self.canvas.setFillColor(fill)
        self.canvas.drawPath(path, stroke=0, fill=1, fillMode=1)
        self.canvas.restoreState()
        depth = (ink_top - bottom) * size
        box = (center - depth / 2, top - (right - left) * size, center + depth / 2, top)
        self.inked.append(Inked(text, box))
        return box

    def barcode(
        self,
        isbn: str,
        digits: Face,
        right: float,
        foot: float,
        pad: tuple[float, float] = (3.0, 1.2),
    ) -> Box:
        """Draw the barcode of the ISBN on a white field, with its bottom right corner here.

        `digits` is the font for the digits below the bars, usually OCR-B.
        """
        module = mm(MODULE_MM)
        width, height = WIDTH * module, GUARD * module + sum(pad)
        left, base = right - width, foot + pad[1]
        canvas = self.canvas
        canvas.setFillColor(WHITE)
        canvas.rect(left, foot, width, height, stroke=0, fill=1)
        canvas.setFillColor(BLACK)
        for bar in bars(isbn):
            low = 0.0 if bar.is_guard else GUARD - BAR
            canvas.rect(
                left + bar.left * module,
                base + low * module,
                bar.width * module,
                (GUARD - low) * module,
                stroke=0,
                fill=1,
            )
        size = 7.6 * module / digits.cap
        for digit, place in zip(digits_of(isbn), DIGIT_PLACES, strict=True):
            ink_left, _, ink_right, _ = digits.ink(digit)
            at = (left + place * module - (ink_left + ink_right) / 2 * size, base + 0.9 * module)
            canvas.setFillColor(BLACK)
            canvas.drawPath(outline(canvas, digits, digit, size, *at), stroke=0, fill=1, fillMode=1)
        self.isbn = isbn
        box = (left, foot, right, foot + height)
        self.inked.append(Inked("barcode", box))
        return box

    def save(self) -> Path:
        """Write the file with the boxes for the trim and the bleed, and without a font."""
        self.canvas.showPage()
        self.canvas.save()
        sheet, path = self.sheet, str(self.path)
        document = pymupdf.open(path)
        page = document[0]
        for content in page.get_contents():
            # ReportLab names Helvetica on each page, also when the page has no text.
            document.update_stream(
                content, (document.xref_stream(content) or b"").replace(_EMPTY_TEXT, b"")
            )
        kind, value = document.xref_get_key(page.xref, "Resources")
        xref, key = (
            (int(value.split()[0]), "Font") if kind == "xref" else (page.xref, "Resources/Font")
        )
        document.xref_set_key(xref, key, "null")
        document.xref_set_key(page.xref, "BleedBox", f"[0 0 {sheet.width:g} {sheet.height:g}]")
        trim = (sheet.bleed, sheet.bleed, sheet.width - sheet.bleed, sheet.height - sheet.bleed)
        document.xref_set_key(
            page.xref, "TrimBox", "[" + " ".join(f"{value:g}" for value in trim) + "]"
        )
        document.save(path + ".tmp", garbage=4, deflate=True, no_new_id=True)
        document.close()
        Path(path + ".tmp").replace(path)
        return self.path
