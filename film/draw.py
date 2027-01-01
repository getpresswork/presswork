"""Draws the pictures of the film from the recorded scenes and film.json."""

import math
from functools import lru_cache

import numpy as np
from PIL import Image, ImageColor, ImageFilter

import look
import pages
from moves import WIDE, arrived, between, camera_at, eased, view_of
from plan import FILM, moves_of, parts_of, picture_at, scenes_of, time_of, view_in
from window import BICUBIC, BILINEAR, MARGIN, SHADE, SHUTTER, SMALL, Window

SMEAR = 20


class Film(Window):
    """Draws each picture of the film from its number."""

    def __init__(self, plan, scenes):
        super().__init__(plan, scenes)
        self.parts = parts_of(plan)
        self.moves = moves_of(plan)
        self.shots = len(plan["shots"])
        self.screens = len(plan["rush"])

    def part_at(self, number):
        for position, (_, start, end) in enumerate(self.parts):
            if picture_at(self.plan, start) <= number < picture_at(self.plan, end):
                return position
        raise IndexError(number)

    def camera(self, time):
        return camera_at(self.moves, time)

    def frame(self, number):
        time = time_of(self.plan, number)
        position = self.part_at(number)
        if position < self.shots:
            frame = self.shot(position, time)
        elif position < self.shots + self.screens:
            frame = self.screen(position, time)
        elif position == self.shots + self.screens:
            frame = self.wall(time)
        else:
            frame = self.end(time)
        return frame

    # The shots

    def shot(self, position, time):
        name, start, end = self.parts[position]
        scene = self.scene(name)
        picture = scene.picture(time - start)
        shot = self.plan["shots"][position]
        spots = self.spots(shot.get("spots", ()), time - start)
        cuts = [at for at, length, *_ in shot["camera"] if not length and at <= time - start]
        pointer = (scene, time - start, max(cuts, default=0))
        frame = self.blurred(
            self.camera,
            time,
            lambda view: self.window_frame(picture, view, spots, pointer),
        )
        if "lift" in shot:
            frame = self.lift(frame, shot, time - start)
        self.draw_caption(frame, shot["caption"], time - start, end - time)
        return frame

    def spots(self, spots, time):
        """Gives the places that stay clear, and the strength of the dark around them."""
        for at, length, *box in spots:
            strength = eased((time - at) / 500) - eased((time - at - length + 500) / 500)
            if strength > 0:
                return box, strength
        return None

    def lift(self, frame, shot, time):
        """Shows pages in front of the window. They come from their place in it."""
        plan = shot["lift"]
        length = self.end_of(shot["scene"]) - shot["start"]

        def share_at(delay=0):
            return eased((time - plan["at"] - delay) / plan["for"])

        delays = [sheet.get("delay", 0) for sheet in plan["sheets"]]
        amount = max(share_at(delay) for delay in delays)
        if amount <= 0:
            return frame
        view = self.camera(shot["start"] + time)
        canvas = self.behind(frame, view, amount)
        edge = round(self.place(0, plan["edge"], view)[1])
        for sheet, delay in reversed(list(zip(plan["sheets"], delays))):
            share = share_at(delay)
            if share > 0:
                hold = (time - plan["at"]) / (length - plan["at"])
                state = self.sheet_state(sheet, plan["from"], view, share, min(1, max(0, hold)))
                self.put_pages(canvas, shot["scene"], sheet, plan, time, state, edge)
        return Image.fromarray((canvas + 0.5).astype(np.uint8), "RGB")

    def end_of(self, name):
        return next(end for part, _, end in self.parts if part == name)

    def sheet_state(self, sheet, box, view, share, hold):
        """Gives the middle, the height and the turn of a sheet, and how far it is out."""
        middle = self.place(box[0] + box[2] / 2, box[1] + box[3] / 2, view)
        high = box[3] * self.unit * view[2]
        place = [near + (far - near) * share for near, far in zip(middle, sheet["place"])]
        yaw = sheet["yaw"][0] + (sheet["yaw"][1] - sheet["yaw"][0]) * hold
        return *place, high * (sheet["height"] / high) ** share, math.radians(yaw) * share, share

    def put_pages(self, canvas, scene, sheet, plan, time, state, edge):
        """Draws the pages of a sheet. No page shows below the edge of the preview."""
        across, down, high, yaw, share = state
        numbers, turn = sheet["pages"], 0
        for at, length in plan.get("turns", ()):
            turn = eased((time - at) / length)
            if turn < 1:
                break
            numbers, turn = numbers[2:], 0
        numbers = numbers[: 4 if turn > 0 else 2]
        steps = math.ceil(high)
        shown = [self.page(scene, number, steps) for number in numbers]
        layer, cover = canvas.copy(), np.zeros(canvas.shape[:2], np.float32)
        place = (across, down, high / steps)
        if len(sheet["pages"]) > 1:
            pages.put_spread(layer, cover, shown, turn, place, yaw, share)
        else:
            pages.put_page(layer, cover, shown[0], place, yaw)
        cover[edge:] = 0
        pages.shadow_under(
            canvas, cover, ImageColor.getrgb(SHADE), 8 + 30 * share, 6 + 30 * share, 0.42 * share
        )
        canvas += (layer - canvas) * cover[..., None]

    @lru_cache(maxsize=16)
    def page(self, scene, number, high):
        page = self.whole_page(scene, number)
        return page.resize((round(high * page.width / page.height), high), Image.Resampling.LANCZOS)

    @lru_cache(maxsize=12)
    def whole_page(self, scene, number):
        with Image.open(self.scenes / scene / f"page-{number:03}.png") as page:
            return page.convert("RGB")

    def behind(self, frame, view, amount):
        """Gives the window darker and softer, for something in front of it."""
        soft = frame.filter(ImageFilter.GaussianBlur(5 * amount))
        size = (frame.width, self.floor if view[2] > 1 else frame.height)
        scale = self.unit * view[2]
        left, top = self.place(0, 0, view)
        ratio = self.fine / scale
        box = [-left * ratio, -top * ratio, (size[0] - left) * ratio, (size[1] - top) * ratio]
        mask = Image.new("L", (size[0] // SMALL, size[1] // SMALL))
        way = (
            (box[2] - box[0]) / mask.width,
            0,
            box[0],
            0,
            (box[3] - box[1]) / mask.height,
            box[1],
        )
        shape = self.small_mask()
        way = tuple(step / 8 for step in way)
        mask = shape.transform(mask.size, Image.Transform.AFFINE, way, BILINEAR)
        mask = mask.resize(size, BICUBIC)
        frame = frame.copy()
        frame.paste(soft.crop((0, 0, *size)), (0, 0), mask)
        frame.paste(SHADE, (0, 0), look.faded(mask, 0.5 * amount))
        return np.asarray(frame, np.float32).copy()

    @lru_cache(maxsize=1)
    def small_mask(self):
        return self.mask.reduce(8)

    # The fast part

    def screen(self, position, time):
        """Draws a screen. It can push the one before it out of the picture."""
        _, start, _ = self.parts[position]
        screen = self.plan["rush"][position - self.shots]
        enter, length = screen.get("enter"), self.plan["slide"]
        if not enter or time - start >= length:
            return self.screen_picture(position, time)
        step = 1000 / self.plan["rate"]
        done = arrived((time - start + step) / length)
        before = arrived((time - start) / length)
        side = [axis * reach for axis, reach in zip(enter, self.frame_size)]
        frame = self.ground_at(WIDE)
        old = [round(-way * done) for way in side]
        new = [round(way * (1 - done)) for way in side]
        frame.paste(self.screen_before(position), old)
        frame.paste(self.screen_picture(position, time), new)
        fast = [min(SMEAR, abs(way) * (done - before) * SHUTTER / 2) for way in side]
        return frame.filter(ImageFilter.BoxBlur(tuple(fast)))

    @lru_cache(maxsize=1)
    def screen_before(self, position):
        """Gives the last picture of the part before a screen."""
        first = picture_at(self.plan, self.parts[position][1])
        time = time_of(self.plan, first - 1)
        if position == self.shots:
            return self.shot(position - 1, time)
        return self.screen_picture(position - 1, time)

    def screen_picture(self, position, time):
        start = self.parts[position][1]
        screen = self.plan["rush"][position - self.shots]
        time -= start
        if screen["form"] == "window":
            clip = screen["clips"][0]
            picture, pointer = self.clip_picture(clip, time)
            spots = self.spots(clip.get("spots", ()), time)
            frame = self.blurred(
                lambda at: view_of(clip, at - start),
                start + time,
                lambda view: self.window_frame(picture, view, spots, pointer),
            )
            style = self.plan["caption"]
            self.draw_label(
                frame, clip["label"], style["label-size"], frame.width / 2, style["middle"]
            )
        elif screen["form"] == "strip":
            frame = self.strip(position, time)
        else:
            frame = self.ground_at(WIDE)
            for clip, place in zip(screen["clips"], self.plan["forms"][screen["form"]]["places"]):
                asleep = 1 - eased((time - clip.get("delay", 0) + 150) / 300)
                self.put_panel(frame, screen["form"], clip, place, time, asleep)
        return frame

    def strip(self, position, time):
        """The panels stand on one long strip that goes through the picture."""
        plan, rush = self.plan["forms"]["strip"], self.plan["rush"]
        middle = position - self.shots
        share = eased((time + 1000 / self.plan["rate"]) / plan["time"])
        if middle == 0 or rush[middle - 1]["form"] != "strip":
            share = 1
        frame = self.ground_at(WIDE)
        for number in (middle - 2, middle - 1, middle, middle + 1):
            if not 0 <= number < len(rush) or rush[number]["form"] != "strip":
                continue
            start = self.parts[self.shots + number][1]
            way = number - middle + 1 - share
            now = time + self.parts[position][1] - start
            place = (round(plan["places"][0][0] + way * plan["pitch"]), plan["places"][0][1])
            if abs(way) < 2:
                clip = rush[number]["clips"][0]
                self.put_panel(frame, "strip", clip, place, now, min(1, abs(way)))
        return frame

    def put_panel(self, frame, form, clip, corner, time, asleep):
        """Draws a part of the window with a label below it."""
        plan = self.plan["forms"][form]
        size = plan["panel"]
        time -= clip.get("delay", 0)
        picture, pointer = self.clip_picture(clip, time)
        x, y, wide, high = view_in(self.plan, form, clip, time)
        left, top = x - wide / 2, y - high / 2
        box = [side * self.fine for side in (left, top, left + wide, top + high)]
        shown = picture.resize(size, BICUBIC, box)
        scale = size[0] / wide
        if pointer:
            self.draw_pointer(
                shown, *pointer, lambda x, y: ((x - left) * scale, (y - top) * scale), scale / 1.5
            )
        if asleep > 0:
            shade = Image.new("L", shown.size, round(255 * plan["sleep"] * asleep))
            shown.paste(self.plan["spot"]["color"], mask=shade)
        mask, shadow, margin = self.panel_masks(form)
        down = self.plan["window"]["down"]
        frame.paste(SHADE, (corner[0] - margin, corner[1] - margin + down), shadow)
        frame.paste(shown, tuple(corner), mask)
        letters, below = plan["label"]
        middle = corner[0] + size[0] / 2
        self.draw_label(frame, clip["label"], letters, middle, corner[1] + size[1] + below)

    @lru_cache(maxsize=4)
    def panel_masks(self, form):
        size, window = self.plan["forms"][form]["panel"], self.plan["window"]
        mask = look.corners([side * look.FINE for side in size], 14 * look.FINE, 0)
        small, margin = look.shadow_of(size, window, 1 / SMALL)
        shadow = small.resize([side * SMALL for side in small.size], BICUBIC)
        return mask.reduce(look.FINE), shadow, margin * SMALL

    def clip_picture(self, clip, time):
        scene, wipe = self.scene(clip["scene"]), clip.get("wipe")
        time = max(0, time)
        if not wipe:
            return scene.picture(time), (scene, time, 0)
        old, new = (scene.file(scene.pictures[end]["file"]) for end in (0, -1))
        edge = round(self.source[0] * eased((time - wipe[0]) / wipe[1]))
        picture = old.copy()
        picture.paste(new.crop((0, 0, edge, self.source[1])), (0, 0))
        return picture, None

    # The wall and the end

    @lru_cache(maxsize=1)
    def wall_picture(self):
        """Puts the best picture of each scene of the wall in one large picture."""
        plan = self.plan["wall"]
        columns, share = plan["columns"], plan["share"]
        pitch = self.wall_pitch()
        rows = math.ceil(len(plan["scenes"]) / columns)
        size = (round(pitch[0] * columns * share), round(pitch[1] * rows * share))
        wall, mask = Image.new("RGB", size), Image.new("L", size)
        window = [round(side * share) for side in self.source]
        corner = self.mask.resize(
            window, BICUBIC, (MARGIN, MARGIN, *(s + MARGIN for s in self.source))
        )
        scenes = {scene["scene"]: scene for scene, *_ in scenes_of(self.plan)}
        for number, name in enumerate(plan["scenes"]):
            row, column = divmod(number, columns)
            picture = self.scene(name).picture(scenes[name].get("best", 10**6))
            place = [
                round((step + 0.5) * wide * share - side / 2)
                for step, wide, side in zip((column, row), pitch, window)
            ]
            wall.paste(picture.resize(window, BICUBIC, reducing_gap=3), place)
            mask.paste(corner, place)
        return wall, mask

    def wall_pitch(self):
        gap = self.plan["wall"]["gap"]
        return [side + gap * self.fine for side in self.source]

    def wall(self, time):
        """The camera goes back from one window until it shows all of them."""
        plan = self.plan["wall"]
        columns, share = plan["columns"], plan["share"]
        pitch = [side / self.fine for side in self.wall_pitch()]
        rows = math.ceil(len(plan["scenes"]) / columns)
        row, column = divmod(plan["scenes"].index(plan["first"]), columns)
        near = ((column + 0.5) * pitch[0], (row + 0.5) * pitch[1], plan["near"])
        lower = (self.frame_size[1] / 2 - self.focus[1]) / self.unit / plan["far"]
        far = (columns * pitch[0] / 2, rows * pitch[1] / 2 - lower, plan["far"])
        start = plan["start"]

        def view_at(at):
            view = between(near, far, eased((at - start) / plan["back"]))
            gone = eased((at - plan["leaves"]) / plan["away"])
            return (*view[:2], view[2] * (1 - plan["less"] * gone))

        def draw(view):
            frame = self.ground_at(WIDE)
            gone = 1 - eased((time - plan["leaves"]) / plan["away"])
            wall, mask = self.wall_picture()
            self.put_wall(frame, wall, mask, view, share, gone)
            return frame

        return self.blurred(view_at, time, draw)

    def put_wall(self, frame, wall, mask, view, share, strength):
        if strength <= 0:
            return
        ratio = self.unit * view[2] / (self.fine * share)
        left, top = self.place(0, 0, view)
        inner = (
            max(0, math.floor(left)),
            max(0, math.floor(top)),
            min(frame.width, math.ceil(left + wall.width * ratio)),
            min(frame.height, math.ceil(top + wall.height * ratio)),
        )
        size = (inner[2] - inner[0], inner[3] - inner[1])
        part = [
            max(0.0, (inner[0] - left) / ratio),
            max(0.0, (inner[1] - top) / ratio),
            min(wall.width, (inner[2] - left) / ratio),
            min(wall.height, (inner[3] - top) / ratio),
        ]
        shape = look.faded(mask.resize(size, BICUBIC, part), strength)
        shadow = Image.new("L", self.frame_size)
        shadow.paste(shape, (inner[0], inner[1] + round(14 * view[2])))
        shadow = shadow.filter(ImageFilter.GaussianBlur(4 + 12 * view[2]))
        frame.paste(SHADE, mask=look.faded(shadow, self.plan["window"]["strength"]))
        frame.paste(wall.resize(size, BICUBIC, part), inner[:2], shape)

    def end(self, time):
        """Shows the name of the application and its address."""
        card = self.plan["end"]
        wall = self.plan["wall"]
        if time < wall["leaves"] + wall["away"]:
            frame = self.wall(time)
        else:
            frame = self.ground_at(WIDE)
        shown = time - card["start"]
        middle = frame.width / 2
        rise = 16 * (1 - arrived(shown / 700))
        strength = eased(shown / 450)
        icon = self.icon()
        place = (round(middle - icon.width / 2), round(card["top"] + rise))
        frame.paste(icon, place, look.faded(icon.getchannel("A"), strength))
        for number, (words, size, top) in enumerate(card["lines"], start=1):
            later = shown - 80 * number
            mask = look.words_mask(self.plan["caption"]["font"], size, words)
            down = top + 16 * (1 - arrived(later / 700))
            self.draw_words(frame, mask, middle, down, eased(later / 450))
        return frame

    @lru_cache(maxsize=1)
    def icon(self):
        with Image.open(FILM.parent / self.plan["end"]["icon"]) as icon:
            return icon.convert("RGBA").resize((200, 200), Image.Resampling.LANCZOS)

    def draw_caption(self, frame, words, shown, left):
        """The caption comes up in a short time and goes away before the cut."""
        style, comes, goes, late = self.plan["caption"], 450, 220, 180
        strength = min(eased((shown - late + 17) / comes), eased(left / goes))
        if strength > 0:
            rise = 14 * (1 - arrived((shown - late) / (comes * 1.6)))
            mask = look.words_mask(style["font"], style["size"], words)
            self.draw_words(frame, mask, frame.width / 2, style["middle"] + rise, strength)

    def draw_label(self, frame, words, size, middle, down):
        mask = look.words_mask(self.plan["caption"]["label"], size, words)
        self.draw_words(frame, mask, middle, down, 1)
