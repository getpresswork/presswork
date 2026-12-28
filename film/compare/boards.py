"""Shows pages and recorded scenes through a camera."""

import json
import math
from functools import lru_cache

from PIL import Image

from canvas import DESK, SHADOW, point, shadow
from sheets import SCALE

GAP = 16
EDGE = 260
LEVELS = 3
WINDOW = (1200, 592)


def level_for(scale):
    """Gives the smallest copy of a picture that is large enough for this scale."""
    return min(LEVELS - 1, max(0, int(math.log2(max(1, SCALE / scale)))))


def copies_of(picture):
    return [picture, picture.reduce(2), picture.reduce(4)]


def inside(low, high, limit):
    """Moves a range into the picture. A range that is too long becomes shorter."""
    move = max(0, -low) - max(0, high - limit)
    return max(0, low + move), min(limit, high + move)


class Board:
    """One page, or two pages side by side, on a desk. Its places are in points."""

    def __init__(self, files):
        pages = [Image.open(file).convert("RGB") for file in files]
        widths = [page.width / SCALE for page in pages]
        self.width = sum(widths) + GAP * (len(pages) - 1)
        self.height = pages[0].height / SCALE
        size = [round((side + 2 * EDGE) * SCALE) for side in (self.width, self.height)]
        desk = Image.new("RGB", size, DESK)
        self.lefts, left = [], EDGE
        for page, width in zip(pages, widths):
            at = (round(left * SCALE), round(EDGE * SCALE))
            dark = shadow(*page.size, 4, 40, 0.28)
            desk.paste(SHADOW, (at[0] - 120, at[1] - 110), dark)
            desk.paste(page, at)
            self.lefts.append(left - EDGE)
            left += width + GAP
        self.copies = copies_of(desk)

    def view(self, size, camera):
        """Gives the part around a middle, and the function from its points to pixels."""
        across, down, high = camera
        width, height = size
        scale = height / high
        wide = width / scale
        level = level_for(scale)
        unit = SCALE / 2**level
        picture = self.copies[level]
        left, top = (across + EDGE - wide / 2) * unit, (down + EDGE - high / 2) * unit
        left, right = inside(left, left + wide * unit, picture.width)
        top, bottom = inside(top, top + high * unit, picture.height)
        part = picture.resize(size, Image.Resampling.BICUBIC, box=(left, top, right, bottom))

        def pixels(x, y):
            return (x - across) * scale + width / 2, (y - down) * scale + height / 2

        return part, pixels


class Scene:
    """A scene that the application recorded. Its places are in units of the window."""

    def __init__(self, folder):
        self.folder = folder
        self.track = json.loads((folder / "track.json").read_text(encoding="utf-8"))
        self.copies = lru_cache(maxsize=2)(self.read)

    def read(self, number):
        with Image.open(self.folder / f"{number:05}.png") as picture:
            return copies_of(picture.convert("RGB"))

    def view(self, size, camera, seconds, pointer=None):
        across, down, wide = camera
        scale = size[0] / wide
        high = size[1] / scale
        pictures = self.track["pictures"]
        number = max(0, int(seconds * self.track["rate"] + 0.5))
        shown = pictures[min(len(pictures) - 1, number)]
        level = level_for(scale)
        unit = SCALE / 2**level
        picture = self.copies(shown["file"])[level]
        left = min(WINDOW[0] - wide, max(0, across - wide / 2))
        top = min(WINDOW[1] - high, max(0, down - high / 2))
        ends = (left + wide) * unit, (top + high) * unit
        area = (left * unit, top * unit, min(picture.width, ends[0]), min(picture.height, ends[1]))
        part = picture.resize(size, Image.Resampling.BICUBIC, box=area)
        places = [(shown["pointer"]["x"], shown["pointer"]["y"])] if shown.get("pointer") else []
        for x, y in places + ([pointer] if pointer else []):
            point(part, (x - left) * scale, (y - top) * scale)
        return part
