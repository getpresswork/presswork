"""Draws the pictures of a training video: the window, the pointer, and the captions."""

import itertools
import re
from functools import lru_cache

import numpy as np
from PIL import Image, ImageDraw

import look
from check import cut_sides, side_of
from moves import WIDE, camera_at, eased
from plan import time_of
from window import Window

PART = re.compile(r"\*\*(.+?)\*\*|\[(.+?)\]")
COMES = 200
KEY_SIDE = 16
KEY_SPACE = 10
KEY_RADIUS = 9
KEY_EDGE = 2
KEY_TEXT = 0.85
NEARER = 0.97
LINES = 1
CLEAR = 8
ROOM = 20
LARGE = 0.88
CUT = 10
SHIFTS = range(-48, 49, 8)


def parts_in(words):
    """Gives the parts of a caption, and how each one shows. `**Save**` is the name of a
    control, and `[Ctrl+S]` is a key."""
    found, place = [], 0
    for match in PART.finditer(words):
        if match.start() > place:
            found.append(("font", words[place : match.start()]))
        kind = "strong" if match[1] else "key"
        found.append((kind, match[1] or match[2]))
        place = match.end()
    if place < len(words):
        found.append(("font", words[place:]))
    return found


def plain(words):
    """Gives the caption as text only."""
    return "".join(part for _, part in parts_in(words))


def caption_of(style, words):
    """Draws a caption. Gives the picture and its mask."""
    size, pieces, width = style["size"], [], 0
    for kind, part in parts_in(words):
        high = round(size * KEY_TEXT) if kind == "key" else size
        font = look.font_of(style["strong" if kind == "strong" else "font"], high)
        side = KEY_SIDE if kind == "key" else 0
        long = font.getlength(part) + 2 * side
        pieces.append((kind, part, font, width, long))
        width += long
    height, middle = 2 * size, size
    picture = Image.new("RGB", (int(np.ceil(width)) + 8, height), style["ink"])
    mask = Image.new("L", picture.size)
    for kind, part, font, left, long in pieces:
        if kind != "key":
            ImageDraw.Draw(mask).text((left + 4, middle), part, font=font, fill=255, anchor="lm")
            continue
        box = (left + 4, KEY_SPACE, left + 4 + long, height - KEY_SPACE)
        drawn = ImageDraw.Draw(picture)
        drawn.rounded_rectangle(box, KEY_RADIUS, style["key"], style["ink"], KEY_EDGE)
        drawn.text((left + 4 + long / 2, middle), part, font=font, fill=style["ink"], anchor="mm")
        ImageDraw.Draw(mask).rounded_rectangle(box, KEY_RADIUS, fill=255)
    return picture, mask


def view_for(plan, area):
    """Gives the view of the camera that shows a part of the window, as near as possible. Of a
    high part, it shows the top, so that the text stays large."""
    if area is None:
        return WIDE
    frame, window, camera = plan["frame"], plan["window"], plan["camera"]
    wide, high = frame[0] / window["shown"], plan["caption"]["floor"] / window["shown"]
    left, top, right, bottom = area
    inside = (left > 0) + (right < window["units"][0])
    zooms = [wide / (right - left + inside * camera["margin"]), camera["nearest"]]
    complete = high / (bottom - top + 2 * camera["margin"])
    zoom = min(zooms) if complete < camera["near"] else min(*zooms, complete)
    shown = min(bottom - top, high / zoom - 2 * camera["margin"])
    return in_window(plan, ((left + right) / 2, top + shown / 2, max(1.0, zoom)))


def with_clicks(plan, view, area, clicks):
    """Makes the area larger if its view has the place of a click at an edge."""
    edges = edges_of(plan, view)
    for x, y in clicks if area else ():
        if side_of(edges, (x, y)):
            first = [min(area[0], x - ROOM), min(area[1], y - ROOM)]
            area = first + [max(area[2], x + ROOM), max(area[3], y + ROOM)]
    return area


def in_window(plan, view):
    """Moves a view so that it shows only the window, if the window is large enough."""
    window, place = plan["window"], []
    sizes = (plan["frame"][0], plan["caption"]["floor"])
    for axis, (size, unit) in enumerate(zip(sizes, window["units"])):
        half = size / (2 * window["shown"] * view[2])
        middle = min(max(view[axis], half), unit - half) if 2 * half < unit else unit / 2
        place.append(middle + (window["focus"][axis] - size / 2) / (window["shown"] * view[2]))
    return (*place, view[2])


def edges_of(plan, view):
    """Gives the part of the window that a view shows above the caption."""
    window = plan["window"]
    scale, floor = window["shown"] * view[2], plan["caption"]["floor"]
    corners = ((0, 0), (plan["frame"][0], floor))
    return [
        view[axis] + (corner[axis] - window["focus"][axis]) / scale
        for corner in corners
        for axis in (0, 1)
    ]


def shown_part(plan, view, area):
    """Gives the part of an area that a view shows."""
    edges = edges_of(plan, view)
    first = [max(sides) for sides in zip(area[:2], edges[:2])]
    return first + [min(sides) for sides in zip(area[2:], edges[2:])]


def faults_at(plan, view, pictures):
    """Counts the edges of a view that go through words, and the ones with words very near."""
    edges, units = edges_of(plan, view), plan["window"]["units"]
    first = [edge + CLEAR if edge > 0 else edge for edge in edges[:2]]
    last = [edge - CLEAR if edge < unit else edge for edge, unit in zip(edges[2:], units)]
    cut, near = (
        sum(len(cut_sides(plan, picture, sides, LINES)) for picture in pictures)
        for sides in (edges, [*first, *last])
    )
    return CUT * cut + near


def without_cut_words(plan, view, area, pictures):
    """Moves a view a little, until its edges have a clear space between them and the words."""
    if view == WIDE:
        return view
    best, least = view, faults_at(plan, view, pictures)
    zoom, part = view[2], shown_part(plan, view, area)
    while least and zoom >= max(1, LARGE * view[2]):
        for across, down in sorted(itertools.product(SHIFTS, SHIFTS), key=far):
            trial = in_window(plan, (view[0] + across, view[1] + down, zoom))
            if shown_part(plan, trial, part) != part:
                continue
            faults = faults_at(plan, trial, pictures)
            if faults < least:
                best, least = trial, faults
            if not faults:
                break
        zoom *= NEARER
    return best


def far(shift):
    return abs(shift[0]) + abs(shift[1])


class Lesson(Window):
    """Draws each picture of a video from its number."""

    def __init__(self, plan, scenes):
        super().__init__(plan, scenes)
        self.record = self.scene(plan["name"])
        self.caption = lru_cache(maxsize=2)(lambda words: caption_of(plan["caption"], words))

    def view(self, time):
        return camera_at(self.plan["moves"], time)

    def frame(self, number):
        time = time_of(self.plan, number)
        picture = self.record.picture(time)
        pointer = (self.record, time, 0)
        frame = self.window_frame(picture, self.view(time), pointer=pointer)
        self.put_caption(frame, time)
        return frame

    def put_caption(self, frame, time):
        since, words = [one for one in self.plan["captions"] if one[0] <= time][-1]
        picture, mask = self.caption(words)
        strength = eased((time - since) / COMES) if since else 1
        place = ((frame.width - mask.width) // 2, self.plan["caption"]["middle"] - mask.height // 2)
        frame.paste(picture, place, look.faded(mask, strength))
