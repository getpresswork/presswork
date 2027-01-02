# pyright: basic
"""Letters as outlines.

HarfBuzz sets each line with the kerning of its font. The cover gets the shapes of the letters,
so the PDF file contains no font. Printers refuse a cover with a font that is not in the file.
"""

from importlib import import_module
from pathlib import Path
from typing import Any

from fontTools.pens.basePen import BasePen
from fontTools.pens.boundsPen import BoundsPen
from fontTools.ttLib import TTFont

hb: Any = import_module("uharfbuzz")
"""HarfBuzz. Its Python module has no types."""
Box = tuple[float, float, float, float]
"""Left, bottom, right, and top."""


class Face:
    """One font file of the cover."""

    def __init__(self, path: str | Path) -> None:
        """Read the font file."""
        self.path: Path = Path(path)
        self._shaper: Any = hb.Font(hb.Face(hb.Blob.from_file_path(str(path))))
        font: Any = TTFont(str(path))
        self.glyphs: Any = font.getGlyphSet()
        self._order: list[str] = font.getGlyphOrder()
        self.upem: int = font["head"].unitsPerEm
        self.cap: float = getattr(font["OS/2"], "sCapHeight", 0) / self.upem
        """The height of a capital letter in em."""
        if not self.cap:
            # An old font file does not record the height.
            self.cap = self.ink("H")[3]

    def shape(
        self, text: str, tracking: float = 0.0
    ) -> tuple[list[tuple[str, float, float]], float]:
        """Give each glyph with its position in em, and the advance of the line.

        The tracking in em goes between the glyphs, and not after the last one.
        """
        buffer = hb.Buffer()
        buffer.add_str(text)
        buffer.guess_segment_properties()
        hb.shape(self._shaper, buffer, {"kern": True, "liga": False})
        glyphs, pen = [], 0.0
        last = len(buffer.glyph_infos) - 1
        for index, (info, position) in enumerate(
            zip(buffer.glyph_infos, buffer.glyph_positions, strict=True)
        ):
            name = self._order[info.codepoint]
            glyphs.append(
                (name, pen + position.x_offset / self.upem, position.y_offset / self.upem)
            )
            pen += position.x_advance / self.upem
            if index < last:
                pen += tracking
        return glyphs, pen

    def advance(self, text: str, size: float, tracking: float = 0.0) -> float:
        """Give the advance of the line in points."""
        return self.shape(text, tracking)[1] * size

    def ink(self, text: str, tracking: float = 0.0) -> Box:
        """Give the box of the ink in em, from the pen at the start of the baseline."""
        box: Box | None = None
        for name, x, y in self.shape(text, tracking)[0]:
            pen = BoundsPen(self.glyphs)
            self.glyphs[name].draw(pen)
            if pen.bounds is None:
                continue
            left, bottom, right, top = (value / self.upem for value in pen.bounds)
            left, bottom, right, top = x + left, y + bottom, x + right, y + top
            if box is None:
                box = (left, bottom, right, top)
            else:
                box = (min(box[0], left), min(box[1], bottom), max(box[2], right), max(box[3], top))
        return box or (0.0, 0.0, 0.0, 0.0)

    def fit(self, lines: list[str], measure: float, tracking: float = 0.0) -> float:
        """Give the size at which the ink of the widest line fills the measure."""
        boxes = [self.ink(line, tracking) for line in lines]
        return measure / max(box[2] - box[0] for box in boxes)

    def lines(self, text: str, size: float, measure: float) -> list[str]:
        """Break a paragraph into lines that are not longer than the measure.

        A word that is longer than the measure gets a line of its own.
        """
        found: list[str] = []
        line = ""
        for word in text.split():
            longer = f"{line} {word}" if line else word
            if line and self.advance(longer, size) > measure:
                found.append(line)
                line = word
            else:
                line = longer
        return [*found, line] if line else found


class OutlinePen(BasePen):
    """Puts the outline of a glyph into a path of ReportLab."""

    def __init__(self, glyphs: Any, path: Any, scale: float, x: float, y: float) -> None:
        """Draw at this place with this scale from font units to points."""
        super().__init__(glyphs)
        self._path, self._scale, self._x, self._y = path, scale, x, y

    def _at(self, point: tuple[float, float]) -> tuple[float, float]:
        return self._x + point[0] * self._scale, self._y + point[1] * self._scale

    def _moveTo(self, pt: tuple[float, float]) -> None:
        self._path.moveTo(*self._at(pt))

    def _lineTo(self, pt: tuple[float, float]) -> None:
        self._path.lineTo(*self._at(pt))

    def _curveToOne(
        self, pt1: tuple[float, float], pt2: tuple[float, float], pt3: tuple[float, float]
    ) -> None:
        self._path.curveTo(*self._at(pt1), *self._at(pt2), *self._at(pt3))

    def _qCurveToOne(self, pt1: tuple[float, float], pt2: tuple[float, float]) -> None:
        start = self._getCurrentPoint() or pt1
        first = (start[0] + 2 / 3 * (pt1[0] - start[0]), start[1] + 2 / 3 * (pt1[1] - start[1]))
        second = (pt2[0] + 2 / 3 * (pt1[0] - pt2[0]), pt2[1] + 2 / 3 * (pt1[1] - pt2[1]))
        self._curveToOne(first, second, pt2)

    def _closePath(self) -> None:
        self._path.close()


def outline(
    canvas: Any, face: Face, text: str, size: float, x: float, y: float, tracking: float = 0.0
) -> Any:
    """Make the path of a line with its pen at this place on the baseline."""
    path = canvas.beginPath()
    for name, glyph_x, glyph_y in face.shape(text, tracking)[0]:
        pen = OutlinePen(
            face.glyphs, path, size / face.upem, x + glyph_x * size, y + glyph_y * size
        )
        face.glyphs[name].draw(pen)
    return path
