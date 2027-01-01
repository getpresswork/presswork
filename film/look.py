"""Makes the parts of a picture that do not come from the application."""

from functools import lru_cache

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont, ImageOps

from plan import FILM

ARROW = ((0, 0), (0, 17), (4, 13.4), (6.6, 19.4), (9.4, 18.2), (6.8, 12.3), (12.2, 12.3))
ARROW_BOX = (13, 20)
FINE = 4
GRAIN = 1.1


@lru_cache(maxsize=None)
def font_of(file, size):
    return ImageFont.truetype(FILM.parent / file, size)


def ground_of(plan):
    """Gives the ground: one color, or paper in a soft light with a large and soft engraving."""
    look = plan["ground"]
    if "engraving" not in look:
        return Image.new("RGB", plan["frame"], look["color"])
    width, height = (round(side * look["size"]) for side in plan["frame"])
    with Image.open(FILM / look["engraving"]) as engraving:
        ink = ImageOps.invert(engraving.convert("L"))
    ink = ink.resize([round(side * look["scale"]) for side in ink.size], Image.Resampling.BICUBIC)
    drawn = Image.new("L", (width, height))
    drawn.paste(ink, look["place"])
    drawn = drawn.filter(ImageFilter.GaussianBlur(look["blur"]))
    across, down = np.meshgrid(np.linspace(-1, 1, width), np.linspace(-1, 1, height))
    light = 1 + look["light"] * (-0.6 * across - 0.8 * down)
    light -= look["ink"] * np.asarray(drawn, dtype=np.float32) / 255
    grain = np.random.default_rng(1861).normal(0, GRAIN, (height, width))
    color = np.array(Image.new("RGB", (1, 1), look["color"]))[0, 0]
    paper = light[..., None] * color + grain[..., None]
    return Image.fromarray(np.clip(paper + 0.5, 0, 255).astype(np.uint8), "RGB")


def corners(size, radius, margin):
    """Gives a mask with round corners and an empty margin."""
    wide, high = size
    mask = Image.new("L", (wide + 2 * margin, high + 2 * margin))
    box = (margin, margin, margin + wide - 1, margin + high - 1)
    ImageDraw.Draw(mask).rounded_rectangle(box, radius, fill=255)
    return mask


def shadow_of(size, look, share):
    """Gives a soft shadow in a smaller size, and its margin."""
    margin = round(look["blur"] * 3 * share)
    box = [round(side * share) for side in size]
    shadow = corners(box, look["corner"] * share, margin)
    shadow = shadow.filter(ImageFilter.GaussianBlur(look["blur"] * share))
    return shadow.point(lambda value: round(value * look["strength"])), margin


def arrow(height):
    """Gives the pointer as two masks: its edge and its body."""
    unit = height * FINE / ARROW_BOX[1]
    margin = 2 * FINE
    size = tuple(round(side * unit) + 2 * margin for side in ARROW_BOX)
    points = [(x * unit + margin, y * unit + margin) for x, y in ARROW]
    body = Image.new("L", size)
    ImageDraw.Draw(body).polygon(points, fill=255)
    edge = body.copy()
    ImageDraw.Draw(edge).line([*points, *points[:2]], fill=255, width=2 * margin, joint="curve")
    return edge, body


def moved(mask, left, top, share=1.0):
    """Gives a mask in the size of `share`, and its place, with parts of a pixel."""
    whole = (int(np.floor(left)), int(np.floor(top)))
    size = tuple(int(np.ceil(side * share)) + 1 for side in mask.size)
    way = (1 / share, 0, -(left - whole[0]) / share, 0, 1 / share, -(top - whole[1]) / share)
    if share < 0.6:
        steps = round(1 / share)
        mask = mask.reduce(steps)
        way = tuple(value / steps for value in way)
    return mask.transform(size, Image.Transform.AFFINE, way, Image.Resampling.BICUBIC), whole


def ring(radius, width):
    """Gives the mask of a ring."""
    side = int(np.ceil(radius + width)) * 2 + 2
    large = Image.new("L", (side * FINE, side * FINE))
    middle = side * FINE / 2
    box = [middle - radius * FINE] * 2 + [middle + radius * FINE] * 2
    ImageDraw.Draw(large).ellipse(box, outline=255, width=round(width * FINE))
    return large.reduce(FINE)


def faded(mask, strength):
    return mask if strength >= 1 else mask.point(lambda value: round(value * strength))


@lru_cache(maxsize=64)
def words_mask(file, size, words):
    """Gives the mask of a line of text."""
    font = font_of(file, size)
    width = int(np.ceil(font.getlength(words))) + 8
    mask = Image.new("L", (width, 2 * size))
    ImageDraw.Draw(mask).text((width / 2, size), words, font=font, fill=255, anchor="mm")
    return mask
