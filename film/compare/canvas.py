"""Draws words, boxes, and marks on a picture. All places are in pixels."""

import math
from functools import lru_cache
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

import look
import plan

ROOT = Path(__file__).resolve().parents[2]
FONTS = ROOT / "crates" / "presswork-ui" / "fonts"
WIDTH, HEIGHT = 1920, 1080
INK = "#1c2430"
MUTED = "#5a6472"
BLUE = "#2f5fd0"
GRAY = "#7b8594"
RED = "#a33a2a"
WHITE = "#ffffff"
LINE = "#dfe3ea"
AMBER = "#ffd257"
SKY = "#a9c6ff"
DESK = "#c2c8d2"
POINTER = "#10151f"
SHADOW = (12, 18, 32)
FINE = 4
SOFT = 4
ARROW = [(0, 0), (0, 17), (4, 13.4), (6.7, 19.6), (9.6, 18.4), (7, 12.4), (12.3, 12.2)]
ARROW_SCALE = 2.1


@lru_cache(maxsize=None)
def font(size, weight="Medium"):
    return ImageFont.truetype(FONTS / f"Inter-{weight}.ttf", size)


@lru_cache(maxsize=None)
def code_font(size):
    return ImageFont.truetype(FONTS / "JetBrainsMonoNL-Regular.ttf", size)


@lru_cache(maxsize=None)
def ground():
    """Gives the paper of the first film, cut to the size of the picture."""
    paper = look.ground_of(plan.read_plan())
    left, top = (paper.width - WIDTH) // 2, (paper.height - HEIGHT) // 2
    return paper.crop((left, top, left + WIDTH, top + HEIGHT))


def rgb(color):
    return tuple(int(color[at : at + 2], 16) for at in (1, 3, 5))


def write(picture, place, words, size, color=INK, weight="Medium", anchor="mm", alpha=1.0):
    if alpha <= 0 or not words:
        return
    letters, draw = font(size, weight), ImageDraw.Draw(picture)
    if alpha >= 1:
        draw.text(place, words, font=letters, fill=color, anchor=anchor)
        return
    left, top, right, bottom = draw.textbbox(place, words, font=letters, anchor=anchor)
    left, top, right, bottom = int(left) - 2, int(top) - 2, int(right) + 3, int(bottom) + 3
    mask = Image.new("L", (right - left, bottom - top))
    shifted = (place[0] - left, place[1] - top)
    ImageDraw.Draw(mask).text(shifted, words, font=letters, fill=int(255 * alpha), anchor=anchor)
    picture.paste(rgb(color), (left, top), mask)


@lru_cache(maxsize=64)
def rounded(width, height, radius):
    mask = Image.new("L", (width * FINE, height * FINE))
    box = (0, 0, width * FINE - 1, height * FINE - 1)
    ImageDraw.Draw(mask).rounded_rectangle(box, radius * FINE, fill=255)
    return mask.resize((width, height), Image.Resampling.BOX)


@lru_cache(maxsize=16)
def shadow(width, height, radius, blur, strength):
    """Gives a soft shadow with a margin of three times the blur."""
    size = ((width + 6 * blur) // SOFT, (height + 6 * blur) // SOFT)
    mask = Image.new("L", size)
    margin = 3 * blur
    box = [side // SOFT for side in (margin, margin, margin + width, margin + height)]
    fill = int(255 * strength)
    ImageDraw.Draw(mask).rounded_rectangle(box, radius // SOFT + 1, fill=fill)
    mask = mask.filter(ImageFilter.GaussianBlur(blur / SOFT))
    return mask.resize((width + 6 * blur, height + 6 * blur), Image.Resampling.BICUBIC)


def faded(mask, alpha):
    return mask if alpha >= 1 else mask.point(lambda value: int(value * alpha))


def place(picture, part, left, top, radius=14, blur=26, strength=0.3, down=14, alpha=1.0):
    """Puts a part with round corners and a shadow on the picture."""
    left, top = round(left), round(top)
    dark = shadow(*part.size, radius, blur, round(strength * alpha, 2))
    picture.paste(SHADOW, (left - 3 * blur, top - 3 * blur + down), dark)
    picture.paste(part, (left, top), faded(rounded(*part.size, radius), alpha))


def card(picture, size, left, top, alpha=1.0):
    place(picture, Image.new("RGB", size, WHITE), left, top, 18, 16, 0.3, 6, alpha)


def box(picture, left, top, width, height, color, radius=10, alpha=1.0):
    width, height = max(1, round(width)), max(1, round(height))
    mask = rounded(width, height, min(radius, height // 2, max(1, width // 2)))
    picture.paste(rgb(color), (round(left), round(top)), faded(mask, alpha))


def mark(part, box, color, alpha=1.0, share=1.0):
    """Colors a part of a page like a felt pen. `share` is how far the pen is."""
    left, top, right, bottom = box
    right = left + (right - left) * share
    width, height = part.size
    if alpha <= 0 or right <= max(left, 0) or left >= width or bottom <= 0 or top >= height:
        return
    first, last = max(0, int(left)), min(width, math.ceil(right))
    upper, lower = max(0, int(top)), min(height, math.ceil(bottom))
    across, down = np.arange(first, last), np.arange(upper, lower)
    wide = np.clip(np.minimum(across + 1, right) - np.maximum(across, left), 0, 1)
    high = np.clip(np.minimum(down + 1, bottom) - np.maximum(down, top), 0, 1)
    cover = np.outer(high, wide)[..., None] * alpha
    page = np.asarray(part.crop((first, upper, last, lower)), np.float32)
    ink = np.array(rgb(color), np.float32) / 255
    marked = page * (1 - cover) + page * cover * ink + 0.5
    part.paste(Image.fromarray(marked.astype(np.uint8)), (first, upper))


@lru_cache(maxsize=None)
def arrow():
    """Gives the pointer as two masks: its body and its edge."""
    unit = ARROW_SCALE * FINE
    body = Image.new("L", (140, 200))
    points = [(across * unit + 16, down * unit + 16) for across, down in ARROW]
    ImageDraw.Draw(body).polygon(points, fill=255)
    edge = body.filter(ImageFilter.MaxFilter(13))
    return [mask.resize((35, 50), Image.Resampling.BOX) for mask in (body, edge)]


def point(picture, across, down):
    body, edge = arrow()
    at = (round(across), round(down))
    picture.paste(WHITE, at, edge)
    picture.paste(POINTER, at, body)
