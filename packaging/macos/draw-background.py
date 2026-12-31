# /// script
# requires-python = ">=3.12"
# dependencies = ["pillow==12.0.0"]
# ///
"""Draws the background of the DMG window: `uv run draw-background.py`.

The file has one picture for usual screens and one for Retina screens. Pillow cannot write a
different resolution for each of them, so this script writes the TIFF file itself.
"""

import struct
import zlib
from pathlib import Path

from PIL import Image, ImageDraw

SIZE = (600, 360)
GROUND = "#f4f3f1"
ARROW = "#8b8780"
LINES = [((264, 160), (334, 160)), ((321, 147), (334, 160), (321, 173))]
SMOOTH = 4


def draw(scale: int) -> Image.Image:
    unit = scale * SMOOTH
    image = Image.new("RGB", (SIZE[0] * unit, SIZE[1] * unit), GROUND)
    pen = ImageDraw.Draw(image)
    width = 3 * unit
    for line in LINES:
        points = [(x * unit, y * unit) for x, y in line]
        pen.line(points, fill=ARROW, width=width, joint="curve")
        for x, y in points:
            pen.ellipse((x - width / 2, y - width / 2, x + width / 2, y + width / 2), fill=ARROW)
    return image.resize((SIZE[0] * scale, SIZE[1] * scale), Image.Resampling.LANCZOS)


def tiff(pictures: list[tuple[Image.Image, int]]) -> bytes:
    """Writes the pictures, each with its number of dots for each inch."""
    data = bytearray(b"II*\0\0\0\0\0")
    link = 4
    for image, dots in pictures:
        width, height = image.size
        pixels = zlib.compress(image.tobytes(), 9)
        start = len(data)
        data += pixels + b"\0" * (len(pixels) % 2)
        depth = len(data)
        data += struct.pack("<3H", 8, 8, 8)
        resolution = len(data)
        data += struct.pack("<2I", dots, 1)
        # Each entry has a tag, a type (3 short, 4 long, 5 rational), a count, and a value.
        entries = [
            (256, 3, 1, width),
            (257, 3, 1, height),
            (258, 3, 3, depth),
            (259, 3, 1, 8),
            (262, 3, 1, 2),
            (273, 4, 1, start),
            (277, 3, 1, 3),
            (278, 3, 1, height),
            (279, 4, 1, len(pixels)),
            (282, 5, 1, resolution),
            (283, 5, 1, resolution),
            (284, 3, 1, 1),
            (296, 3, 1, 2),
        ]
        data[link : link + 4] = struct.pack("<I", len(data))
        data += struct.pack("<H", len(entries))
        for entry in entries:
            data += struct.pack("<HHII", *entry)
        link = len(data)
        data += b"\0\0\0\0"
    return bytes(data)


if __name__ == "__main__":
    file = Path(__file__).with_name("background.tiff")
    file.write_bytes(tiff([(draw(1), 72), (draw(2), 144)]))
