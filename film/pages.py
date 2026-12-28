"""Draws pages that stand in front of the window, and a leaf that turns."""

import math

import numpy as np
from PIL import Image, ImageFilter

DISTANCE = 5000.0
STEPS = 160
BEND = 0.5
STEEP = 0.3
SPINE = 0.2
SHADOW_SIZE = 4


def flat(width):
    """Gives a page that lies to the right of the spine."""
    along = np.linspace(0, width, STEPS + 1)
    return along, along.copy(), np.zeros_like(along)


def turned(width, share):
    """Gives a leaf on its way from the right side to the left side."""
    along = np.linspace(0, width, STEPS + 1)
    angle = math.pi * share
    middle = (along[1:] + along[:-1]) / 2 / width
    angles = np.clip(angle + BEND * math.sin(2 * angle) * (middle - 0.2), 0, math.pi)
    step = width / STEPS
    across = np.concatenate([[0], np.cumsum(np.cos(angles)) * step])
    height = np.concatenate([[0], np.cumsum(np.sin(angles)) * step])
    return along, across, height


def seen(across, height, yaw, place):
    """Gives the places in the frame and the sizes of the parts of a leaf. `place` has
    the middle of the page or the spine, and the scale."""
    places = across * math.cos(yaw) + height * math.sin(yaw)
    near = height * math.cos(yaw) - across * math.sin(yaw)
    sizes = DISTANCE / (DISTANCE - near)
    return place[0] + places * sizes * place[2], sizes * place[2]


def columns_of(sums, first, last):
    """Gives the mean color of the page between two places, for many pairs."""

    def until(place):
        whole = np.clip(place.astype(np.int32), 0, sums.shape[1] - 2)
        share = (place - whole).astype(np.float32)[None, :, None]
        return sums[:, whole] * (1 - share) + sums[:, whole + 1] * share

    wide = np.maximum(last - first, 1e-3).astype(np.float32)
    return (until(last) - until(first)) / wide[None, :, None]


def put_sheet(canvas, cover, page, shape, middle, light):
    """Draws one side of a leaf. `shape` has the places in the frame, the sizes, and
    the places on the page, from left to right."""
    places, sizes, along = shape
    left, right = max(0, math.floor(places[0])), min(canvas.shape[1], math.ceil(places[-1]))
    if right - left < 1:
        return
    edges = np.arange(left, right + 1, dtype=np.float64)
    inside = np.clip(edges, places[0], places[-1])
    share = np.diff(inside)
    on_page = np.interp(inside, places, along)
    first, last = np.minimum(on_page[1:], on_page[:-1]), np.maximum(on_page[1:], on_page[:-1])
    page = np.asarray(page, np.float32)
    sums = np.concatenate([np.zeros_like(page[:, :1]), np.cumsum(page, axis=1)], axis=1)
    colors = columns_of(sums, first, last)
    centers = (inside[1:] + inside[:-1]) / 2
    size = np.interp(centers, places, sizes)
    shade = np.interp(centers, places, light).astype(np.float32)
    high = page.shape[0]
    top, bottom = middle - high * size / 2, middle + high * size / 2
    above, below = max(0, math.floor(top.min())), min(canvas.shape[0], math.ceil(bottom.max()))
    rows = np.arange(above, below)[:, None]
    down = np.clip((rows + 0.5 - middle) / size + high / 2 - 0.5, 0, high - 1.001)
    whole = down.astype(np.int32)
    part = (down - whole).astype(np.float32)[..., None]
    column = np.arange(right - left)[None, :]
    color = colors[whole, column] * (1 - part) + colors[whole + 1, column] * part
    strength = np.clip(rows + 1 - top, 0, 1) * np.clip(bottom - rows, 0, 1) * share
    strength = strength.astype(np.float32)[..., None]
    where = (slice(above, below), slice(left, right))
    canvas[where] += (color * shade[None, :, None] - canvas[where]) * strength
    cover[where] = np.maximum(cover[where], strength[..., 0])


def put_flat(canvas, cover, page, side, place, yaw, light):
    """Draws a page that lies to the right (1) or to the left (-1) of the spine."""
    along, across, height = flat(page.width)
    places, sizes = seen(side * across, height, yaw, place)
    on_page = along if side > 0 else page.width - along
    shape = [places, sizes, on_page, light]
    if side < 0:
        shape = [values[::-1] for values in shape]
    put_sheet(canvas, cover, page, shape[:3], place[1], shape[3])


def put_leaf(canvas, cover, front, back, share, place, yaw):
    """Draws a leaf that turns. Its two sides can be in the picture at the same time."""
    along, across, height = turned(front.width, share)
    places, sizes = seen(across, height, yaw, place)
    steep = np.gradient(height) / (front.width / STEPS)
    light = 1 - STEEP * np.clip(steep, 0, 1) ** 1.5
    ways = np.sign(np.diff(places))
    begin = 0
    parts = []
    for end in range(1, STEPS + 1):
        if end == STEPS or ways[end] != ways[begin]:
            parts.append((begin, end + 1, ways[begin]))
            begin = end
    for begin, end, way in parts:
        part = slice(begin, end)
        page, on_page = (front, along) if way > 0 else (back, front.width - along)
        shape = [places[part], sizes[part], on_page[part], light[part]]
        if way < 0:
            shape = [values[::-1] for values in shape]
        put_sheet(canvas, cover, page, shape[:3], place[1], shape[3])


def put_page(canvas, cover, page, place, yaw):
    """Draws one page that turns about its own middle."""
    along, across, height = flat(page.width)
    places, sizes = seen(across - page.width / 2, height, yaw, place)
    put_sheet(canvas, cover, page, (places, sizes, along), place[1], np.ones_like(along))


def spine_light(width, strength):
    along = np.linspace(0, 1, STEPS + 1)
    return 1 - SPINE * strength * np.exp(-along / 0.06)


def put_spread(canvas, cover, pages, share, place, yaw, strength):
    """Draws two facing pages. With a share between 0 and 1, the leaf between the first
    two pages and the last two pages turns."""
    light = spine_light(pages[0].width, strength)
    dark = np.linspace(0, 1, STEPS + 1)
    lean = math.sin(math.pi * share)
    fall = 0.36 * lean * np.exp(-dark * 2.5)
    left, right = pages[0], pages[-1]
    put_flat(canvas, cover, left, -1, place, yaw, light * (1 - fall * share))
    put_flat(canvas, cover, right, 1, place, yaw, light * (1 - fall * (1 - share)))
    if share > 0:
        put_leaf(canvas, cover, pages[1], pages[2], share, place, yaw)


def shadow_under(canvas, cover, color, down, blur, strength):
    """Gives the picture with a soft shadow in the shape of `cover`."""
    if strength <= 0:
        return
    shape = Image.fromarray((cover * 255).astype(np.uint8), "L").reduce(SHADOW_SIZE)
    moved = Image.new("L", shape.size)
    moved.paste(shape, (0, round(down / SHADOW_SIZE)))
    moved = moved.filter(ImageFilter.GaussianBlur(blur / SHADOW_SIZE))
    soft = moved.resize((cover.shape[1], cover.shape[0]), Image.Resampling.BICUBIC)
    share = np.asarray(soft, np.float32)[..., None] * (strength / 255)
    canvas += (np.asarray(color, np.float32) - canvas) * share
