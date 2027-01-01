"""Draws the window of the application on its ground, with the pointer and its clicks. The film
and the training videos use these parts."""

import math
from functools import cached_property, lru_cache
from pathlib import Path

import numpy as np
from PIL import Image

import look
from moves import WIDE, arrived, eased
from plan import read_track

BICUBIC = Image.Resampling.BICUBIC
BILINEAR = Image.Resampling.BILINEAR
MARGIN = 6
SMALL = 4
POINTER_APPEARS = 200
RING_TIME = 480
RING_SIZE = (9, 30)
SHUTTER = 0.25
SOFT_MOVE = 4.0
SAMPLES = 6
SHADE = "#0c1220"


class Scene:
    """The recorded pictures of a scene."""

    def __init__(self, folder, scale):
        self.folder, self.scale = Path(folder), scale
        track = read_track(self.folder)
        self.pictures, self.rate = track["pictures"], track["rate"]
        self.area = [round(side) for side in track.get("area") or ()]

    @lru_cache(maxsize=3)
    def file(self, number):
        with Image.open(self.folder / f"{number:05}.png") as window:
            return window.convert("RGB")

    def at(self, time):
        return self.pictures[min(len(self.pictures) - 1, int(time * self.rate / 1000 + 0.5))]

    def picture(self, time):
        """The window scrolls its pages by whole units. The rest of the way makes the
        movement even."""
        at = self.at(time)
        window, rest = self.file(at["file"]), at.get("rest", 0) * self.scale
        if not (rest and self.area):
            return window
        left, top, right, bottom = self.area
        size = (right - left, bottom - top)
        part = window.crop(self.area)
        tall = Image.new("RGB", (size[0], size[1] + 2 * MARGIN))
        for line, place in ((0, 0), (size[1] - 1, size[1] + MARGIN)):
            edge = part.crop((0, line, size[0], line + 1))
            tall.paste(edge.resize((size[0], MARGIN)), (0, place))
        tall.paste(part, (0, MARGIN))
        way = (1, 0, 0, 0, 1, MARGIN + rest)
        moved = window.copy()
        moved.paste(tall.transform(size, Image.Transform.AFFINE, way, BICUBIC), (left, top))
        return moved

    def pointer(self, time, since=0):
        """Gives the place and the strength of the pointer after a time. It comes and goes
        softly."""
        steps = POINTER_APPEARS * self.rate / 1000
        last = min(len(self.pictures) - 1, int(time * self.rate / 1000 + 0.5))
        first = max(math.ceil(since * self.rate / 1000), last - 2 * math.ceil(steps))
        place, strength = None, 0
        for picture in self.pictures[first : last + 1]:
            place = picture["pointer"] or place
            strength = min(steps, strength + 1) if picture["pointer"] else max(0, strength - 1)
        return (place["x"], place["y"], strength / steps) if place and strength else None

    @cached_property
    def clicks(self):
        """Gives the time and the place of each click."""
        found, held = [], False
        for number, picture in enumerate(self.pictures):
            pointer = picture["pointer"]
            now = bool(pointer and pointer["held"])
            if now and not held:
                found.append((1000 * number / self.rate, pointer["x"], pointer["y"]))
            held = now
        return found


class Window:
    """Draws the recorded window from the view of a camera."""

    def __init__(self, plan, scenes):
        self.plan = plan
        self.scenes = Path(scenes)
        self.frame_size = tuple(plan["frame"])
        window = plan["window"]
        self.fine = window["scale"]
        self.source = tuple(side * self.fine for side in window["units"])
        self.unit = window["shown"]
        self.focus = window["focus"]
        self.floor = plan["caption"]["floor"]
        self.ground = look.ground_of(plan)
        self.mask = look.corners(self.source, window["corner"] * self.fine, MARGIN)
        half = tuple(side * self.unit for side in window["units"])
        self.shadow, self.shadow_margin = look.shadow_of(half, window, 1 / SMALL)
        self.arrow = look.arrow(plan["pointer"] * 2)

    @lru_cache(maxsize=6)
    def scene(self, name):
        return Scene(self.scenes / name, self.fine)

    def blurred(self, view_at, time, draw):
        """Draws a picture with some motion blur if the camera moves fast."""
        step = SHUTTER * 1000 / self.plan["rate"]
        first, last = view_at(time - step / 2), view_at(time + step / 2)
        way = max(
            math.dist(self.place(x, y, first), self.place(x, y, last))
            for x, y in ((first[0], first[1]), (first[0] + 300 / first[2], first[1]))
        )
        if way < SOFT_MOVE:
            return draw(view_at(time))
        samples = min(SAMPLES, 1 + math.ceil(way / SOFT_MOVE))
        total = np.zeros((self.frame_size[1], self.frame_size[0], 3), np.float32)
        for sample in range(samples):
            share = (sample + 0.5) / samples - 0.5
            total += np.asarray(draw(view_at(time + share * step)), np.float32)
        return Image.fromarray((total / samples + 0.5).astype(np.uint8), "RGB")

    def place(self, x, y, view):
        """Gives the place of a point of the window in the frame."""
        scale = self.unit * view[2]
        return self.focus[0] + (x - view[0]) * scale, self.focus[1] + (y - view[1]) * scale

    def ground_at(self, view):
        """The ground moves less than the window, because it is farther away."""
        depth = self.plan["ground"]["depth"]
        margins = [(big - side) / 2 for big, side in zip(self.ground.size, self.frame_size)]
        shift = [
            max(-margin, min(margin, (view[axis] - WIDE[axis]) * self.unit * view[2] * depth))
            for axis, margin in enumerate(margins)
        ]
        left, top = (margin + way for margin, way in zip(margins, shift))
        box = (left, top, left + self.frame_size[0], top + self.frame_size[1])
        return self.ground.resize(self.frame_size, BILINEAR, box)

    def window_frame(self, picture, view, spots=None, pointer=None):
        ground = self.ground_at(view)
        frame = ground.copy()
        self.put_window(frame, picture, view, spots)
        if pointer:
            self.draw_pointer(frame, *pointer, lambda x, y: self.place(x, y, view), view[2])
        self.put_floor(frame, ground, view[2])
        return frame

    def put_window(self, frame, picture, view, spots=None, strength=1.0):
        """Puts the window with its shadow in the frame."""
        scale = self.unit * view[2]
        left, top = self.place(0, 0, view)
        self.put_shadow(frame, left, top, view[2], strength)
        ratio = scale / self.fine
        box = (left, top, left + self.source[0] * ratio, top + self.source[1] * ratio)
        inner = [
            max(0, math.floor(box[0])),
            max(0, math.floor(box[1])),
            min(frame.width, math.ceil(box[2])),
            min(frame.height, math.ceil(box[3])),
        ]
        size = (inner[2] - inner[0], inner[3] - inner[1])
        if min(size) <= 0:
            return
        part = [
            (inner[0] - left) / ratio + MARGIN,
            (inner[1] - top) / ratio + MARGIN,
            (inner[2] - left) / ratio + MARGIN,
            (inner[3] - top) / ratio + MARGIN,
        ]
        shown = padded(picture).resize(size, BICUBIC, part)
        mask = look.faded(self.mask.resize(size, BICUBIC, part), strength)
        if spots:
            self.darken(shown, inner[:2], view, *spots)
        frame.paste(shown, inner[:2], mask)

    def put_shadow(self, frame, left, top, zoom, strength):
        share = zoom * SMALL
        down = self.plan["window"]["down"] * zoom
        place = [side - self.shadow_margin * share for side in (left, top + down)]
        inner = (
            max(0, math.floor(place[0])),
            max(0, math.floor(place[1])),
            min(frame.width, math.ceil(place[0] + self.shadow.width * share)),
            min(frame.height, math.ceil(place[1] + self.shadow.height * share)),
        )
        size = (inner[2] - inner[0], inner[3] - inner[1])
        if min(size) <= 0:
            return
        part = [
            max(0.0, (inner[0] - place[0]) / share),
            max(0.0, (inner[1] - place[1]) / share),
            min(self.shadow.width, (inner[2] - place[0]) / share),
            min(self.shadow.height, (inner[3] - place[1]) / share),
        ]
        shadow = look.faded(self.shadow.resize(size, BILINEAR, part), strength)
        frame.paste(SHADE, inner[:2], shadow)

    def darken(self, shown, corner, view, box, strength):
        """Makes the window a little darker around a place."""
        first = self.place(box[0], box[1], view)
        last = self.place(box[0] + box[2], box[1] + box[3], view)
        soft = self.plan["spot"]["soft"] * view[2]
        sides = []
        for axis in (0, 1):
            along = (np.arange(math.ceil(shown.size[axis] / SMALL)) + 0.5) * SMALL + corner[axis]
            near = np.minimum(along - first[axis], last[axis] - along)
            share = np.clip(near / soft + 0.5, 0, 1)
            sides.append(share * share * (3 - 2 * share))
        dark = 1 - np.outer(sides[1], sides[0])
        dark *= 255 * self.plan["spot"]["strength"] * strength
        mask = Image.fromarray((dark + 0.5).astype(np.uint8), "L").resize(shown.size, BILINEAR)
        shown.paste(self.plan["spot"]["color"], mask=mask)

    def put_floor(self, frame, ground, zoom):
        """The caption has its place on the ground. A near window goes below it."""
        strength = eased((zoom - 1) / 0.12)
        if strength <= 0:
            return
        size = (frame.width, frame.height - self.floor)
        shade = np.linspace(1, 0, 14)[::-1] ** 2 * 60 * strength
        edge = Image.fromarray(np.tile(shade[:, None], (1, frame.width)).astype(np.uint8), "L")
        frame.paste(SHADE, (0, self.floor - 14), edge)
        part = ground.crop((0, self.floor, *self.frame_size))
        frame.paste(part, (0, self.floor), Image.new("L", size, round(255 * strength)))

    def draw_pointer(self, frame, scene, time, since, place, zoom):
        """The pointer and the ring of a click do not go through a cut of the camera."""
        for at, x, y in scene.clicks:
            share = (time - at) / RING_TIME
            if since <= at and 0 <= share < 1:
                self.draw_ring(frame, place(x, y), arrived(share), 1 - share, zoom)
        pointer = scene.pointer(time, since)
        if not pointer:
            return
        x, y, strength = pointer
        left, top = place(x, y)
        share = (0.7 + 0.3 * zoom) / (2 * look.FINE)
        edge = 2 * look.FINE * share
        for mask, color in zip(self.arrow, ("#ffffff", "#000000")):
            part, corner = look.moved(mask, left - edge, top - edge, share)
            frame.paste(color, corner, look.faded(part, strength))

    def draw_ring(self, frame, place, share, strength, zoom):
        radius = (RING_SIZE[0] + (RING_SIZE[1] - RING_SIZE[0]) * share) * (0.7 + 0.3 * zoom)
        mask = look.faded(look.ring(radius, 3.5), min(1, 1.4 * strength))
        corner = [round(side - mask.width / 2) for side in place]
        frame.paste(self.plan["accent"], corner, mask)

    def draw_words(self, frame, mask, middle, down, strength):
        part, corner = look.moved(mask, middle - mask.width / 2, down - mask.height / 2)
        frame.paste(self.plan["caption"]["ink"], corner, look.faded(part, strength))


last_padded = [None, None]


def padded(picture):
    """Gives the picture with a margin, so that its edge can stand between two pixels."""
    if last_padded[0] is not picture:
        size = tuple(side + 2 * MARGIN for side in picture.size)
        wide = Image.new("RGB", size)
        for place in ((0, 0), (2 * MARGIN, 0), (0, 2 * MARGIN), (2 * MARGIN, 2 * MARGIN)):
            wide.paste(picture, place)
        wide.paste(picture, (MARGIN, MARGIN))
        last_padded[:] = [picture, wide]
    return last_padded[1]
