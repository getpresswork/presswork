"""Draws each picture of the film. The official Typst is on the left side."""

import json
from functools import lru_cache

from PIL import Image, ImageDraw

import canvas
from arrangement import Beats, caption_at, gigabytes, last_started, seconds, shot_at
from boards import Board, Scene
from canvas import (
    AMBER,
    BLUE,
    GRAY,
    INK,
    LINE,
    MUTED,
    RED,
    ROOT,
    SKY,
    WHITE,
    WIDTH,
    box,
    card,
    ground,
    mark,
    place,
    write,
)
from moves import arrived, eased
from race import STATES, WINDOW

SIDES = {"official": (50, GRAY, AMBER), "patched": (980, BLUE, SKY)}
TOP = 128
PANEL = (890, 800)
WIDE_LEFT = 149
WIDE_PANEL = (1622, 800)
INKS = {"ink": INK, "muted": MUTED, "blue": BLUE, "red": RED}
LETTER_TIME = 0.022
APPEAR = 0.15


def clear_at(time, start, length=APPEAR):
    return min(1, max(0, (time - start) / length))


class Film:
    """Draws the picture of any time. It takes the pages from the folder `sheets`, the
    pictures of the two applications from `race`, and the scenes from `scenes`."""

    def __init__(self, plan, facts, sheets, race, scenes):
        self.plan, self.facts = plan, facts
        self.beats = Beats(plan["music"])
        self.sheets, self.race, self.scenes = sheets, race, scenes
        self.places = json.loads((sheets / "places.json").read_text(encoding="utf-8"))
        self.board = lru_cache(maxsize=2)(self.read_board)
        self.scene = lru_cache(maxsize=1)(lambda name: Scene(self.scenes / name))
        self.window = lru_cache(maxsize=2)(self.read_window)
        self.window_panel = lru_cache(maxsize=2)(self.read_window_panel)
        self.late = self.read_late()

    def frame(self, time):
        picture = ground().copy()
        shot = shot_at(self.plan, self.beats, time)
        if shot.get("sides"):
            self.draw_heads(picture, time)
        getattr(self, f"draw_{shot['kind']}")(picture, shot, time)
        self.draw_caption(picture, *caption_at(shot, self.beats, time))
        self.draw_late(picture, time)
        return picture

    def draw_heads(self, picture, time):
        for side, (left, color, _) in SIDES.items():
            name, words = self.plan["sides"][side]
            box(picture, left, 40, PANEL[0], 66, WHITE, 16)
            box(picture, left + 18, 60, 26, 26, color, 8)
            write(picture, (left + 60, 74), name, 34, INK, "SemiBold", "lm")
            clock = self.clock_words(side, time)
            if clock:
                ink = BLUE if side == "patched" else INK
                right = left + PANEL[0] - 26
                write(picture, (right, 74), clock, 38, ink, "SemiBold", "rm")
            else:
                after = left + 78 + canvas.font(34, "SemiBold").getlength(name)
                write(picture, (after, 76), words, 24, MUTED, "Regular", "lm")

    def draw_caption(self, picture, words, clear):
        lines = words.split("\n")
        top = 1006 - (len(lines) - 1) * 24
        for number, line in enumerate(lines):
            write(picture, (WIDTH / 2, top + number * 50), line, 40, alpha=clear)

    # The race: the same word in both applications

    def read_window(self, side, state):
        with Image.open(self.race / f"{side}-{state}.png") as picture:
            return picture.convert("RGB")

    def read_window_panel(self, side, state):
        return self.window(side, state).resize(PANEL, Image.Resampling.LANCZOS)

    def since_edit(self, time):
        return time - self.beats.at(self.plan["shots"][0]["edit"])

    def state_at(self, side, time):
        """Gives the name of the picture that the application shows."""
        race, now = self.facts["race"], self.since_edit(time) + 1e-6
        starts = (0, race["word"][side], race["ready"][side])
        return STATES[sum(start <= now for start in starts)]

    def clock_words(self, side, time):
        """The left clock goes on for a time after the race, until the page is there."""
        edit = self.plan["shots"][0]["edit"]
        end = self.facts["race"]["word"][side]
        last = self.beats.at(edit) + end + 4 * self.beats.length
        if side == "patched":
            last = self.beats.at(self.plan["shots"][1]["start"])
        if not self.beats.at(edit) <= time < last:
            return ""
        return f"{min(self.since_edit(time), end):.1f} s"

    def new_line(self, side, state, size):
        """Gives the lines around the new word in a larger size, and their scale."""
        lens = self.plan["shots"][0]["lens"]
        part = self.window(side, state).crop(lens).resize(size, Image.Resampling.LANCZOS)
        return part, size[0] / (lens[2] - lens[0])

    def mark_word(self, part, scale, color, share=1.0):
        shot = self.plan["shots"][0]
        corner = shot["lens"][:2] * 2
        word = [(side - start) * scale for side, start in zip(shot["word"], corner)]
        mark(part, word, color, 1, share)

    def draw_race(self, picture, shot, time):
        for side, (left, color, felt) in SIDES.items():
            state = self.state_at(side, time)
            panel = self.window_panel(side, state).copy()
            grown = arrived(self.beats.share(time, *shot["grow"][side]))
            if grown > 0:
                self.draw_lens(panel, shot, side, state, time, grown, color, felt)
            place(picture, panel, left, TOP)

    def draw_lens(self, panel, shot, side, state, time, grown, color, felt):
        left, top, right, bottom = shot["lens"]
        scale = PANEL[0] / WINDOW[0]
        larger = 1 + (shot["zoom"] - 1) * grown
        size = tuple(round(length * scale * larger) for length in (right - left, bottom - top))
        across, down = (left + right) / 2 * scale, (top + bottom) / 2 * scale
        across += (PANEL[0] / 2 - across) * grown
        down += (520 - down) * grown
        part, letters = self.new_line(side, state, size)
        waited = self.since_edit(time) - self.facts["race"]["word"][side]
        if waited >= 0:
            self.mark_word(part, letters, felt, min(1, waited / 0.12))
        frame = (left * scale - 2, top * scale - 2, right * scale + 2, bottom * scale + 2)
        ImageDraw.Draw(panel).rectangle(frame, outline=canvas.rgb(color), width=2)
        place(panel, part, across - size[0] / 2, down - size[1] / 2, 10, 18, 0.38, 8)

    def read_late(self):
        """Gives the card for the moment when the official Typst has the page."""
        late = self.plan["shots"][0]["late"]
        left, top, right, bottom = self.plan["shots"][0]["lens"]
        width = PANEL[0] - 70
        height = round((bottom - top) * width / (right - left))
        part, letters = self.new_line("official", "word", (width, height))
        self.mark_word(part, letters, AMBER)
        note = Image.new("RGB", (width, height + 64), WHITE)
        note.paste(part, (0, 58))
        write(note, (28, 34), late["words"], 27, INK, "SemiBold", "lm")
        return note

    def draw_late(self, picture, time):
        race = self.plan["shots"][0]
        start = self.beats.at(race["edit"]) + self.facts["race"]["word"]["official"]
        end = start + race["late"]["beats"] * self.beats.length
        if start <= time < end:
            clear = arrived((time - start) / self.beats.length) * min(1, (end - time) / 0.12)
            left, top = SIDES["official"][0] + 35, TOP + 330 + 30 * (1 - clear)
            place(picture, self.late, left, top, 12, 22, 0.42, 10, clear)

    # The charts

    def draw_bars(self, picture, shot, time):
        """Shows two bars for each book. The last pair grows with its number, and the
        scale of all bars follows it."""
        left, longest = 690, 1620 - 690
        place(picture, Image.new("RGB", (1820, PANEL[1]), WHITE), 50, TOP)
        first, each, run = shot["rows"]
        unit = gigabytes if shot["value"] == "memory" else seconds
        books = list(self.facts["books"].items())
        *others, (_, largest) = [(name, book[shot["value"]]) for name, book in books]
        share = min(1, max(0, self.beats.share(time, first + each * len(others), run)))
        now = largest["official"] * share
        most = max(now, *(value for _, values in others for value in values.values()))
        for number, (name, book) in enumerate(books):
            start = first + each * number
            clear = clear_at(time, self.beats.at(start) - 0.05, 0.12)
            if clear <= 0:
                continue
            values, grown = book[shot["value"]], 1
            if book is books[-1][1]:
                values = {"official": now, "patched": min(largest["patched"], now)}
            else:
                grown = arrived(self.beats.share(time, start, 1.2))
            top = 170 + number * 150
            words = shot["names"].get(name, f"{book['pages']:,} pages")
            write(picture, (650, top + 47), words, 34, INK, "SemiBold", "rm", clear)
            for side, down, ink, weight in (
                ("official", 2, INK, "Medium"),
                ("patched", 50, BLUE, "SemiBold"),
            ):
                width = max(6, longest * values[side] / most * grown)
                box(picture, left, top + down, width, 42, SIDES[side][1], 6)
                end = (left + width + 16, top + down + 21)
                write(picture, end, unit(values[side]), 30, ink, weight, "lm", clear)

    # Pages side by side

    def read_board(self, *names):
        return Board([self.sheets / f"{name}.png" for name in names])

    def draw_pages(self, picture, shot, time):
        view = last_started(shot["views"], self.beats, time)
        for side, (left, _, felt) in SIDES.items():
            moves = view["camera"]
            across, down, high = self.beats.camera(
                time, moves[side] if isinstance(moves, dict) else moves
            )
            if "settle" in view:
                beat, length, more = view["settle"]
                high += more * self.beats.settled(time, beat, length)
            marks = [
                (where, one.get("strength", 1), self.pen(time, one["at"], one["beats"]))
                for one in view["marks"]
                if side in one
                for where in self.marked(view[side][0], side, one[side])
            ]
            part = self.page_part([f"{name}-{side}" for name in view[side]], across, down, high)
            place(picture, self.with_marks(part, marks, felt), left, TOP)
            if "cards" in view:
                self.draw_card(picture, view["cards"], side, time)

    def pen(self, time, beat, length):
        return min(1, max(0, self.beats.share(time, beat, length)))

    def page_part(self, names, across, down, high):
        return self.board(*names).view(PANEL, (across, down, high))

    def with_marks(self, view, marks, felt):
        part, pixels = view
        for (left, top, right, bottom), strength, share in marks:
            mark(part, (*pixels(left, top), *pixels(right, bottom)), felt, strength, share)
        return part

    def marked(self, name, side, what):
        """Gives the boxes of a mark: one box, or the first lines of the page."""
        if isinstance(what, list):
            return [what]
        lines = self.places[f"{name}-{side}"][:what]
        return [
            (left - 2, base - size * 0.86, right + 2, base + size * 0.34)
            for left, right, size, base in lines
        ]

    def draw_card(self, picture, cards, side, time):
        clear = clear_at(time, self.beats.at(cards["at"]))
        if clear > 0:
            middle, _, _ = SIDES[side]
            middle += PANEL[0] / 2
            card(picture, (500, 160), middle - 250, TOP + PANEL[1] - 195, clear)
            ink = BLUE if side == "patched" else INK
            number, words = TOP + PANEL[1] - 133, TOP + PANEL[1] - 71
            write(picture, (middle, number), cards[side], 72, ink, "SemiBold", "mm", clear)
            write(picture, (middle, words), cards["words"], 30, MUTED, "Medium", "mm", clear)

    def draw_lines(self, picture, shot, time):
        """Shows one page with a lonely last line in each beat, and counts them."""
        pages = self.facts["faults"]["official"]["gibbon"]["alone"]
        started = self.beats.reached(time, shot["first"])
        beats_since = (time - self.beats.at(shot["first"])) / self.beats.length
        number = min(len(pages) - 1, max(0, int(beats_since + 1e-6)))
        across, down, high = shot["camera"]
        length, more = shot["settle"]
        if started:
            high += more * self.beats.settled(time, shot["first"] + number, length)
        share = self.pen(time, shot["first"] + number, shot["mark"])
        for side, lines in (("official", 1), ("patched", 2)):
            left, _, felt = SIDES[side]
            name = f"gibbon-{pages[number]}"
            marks = [(where, 1, share) for where in self.marked(name, side, lines)]
            part = self.page_part([f"{name}-{side}"], across, down, high)
            place(picture, self.with_marks(part, marks, felt), left, TOP)
        for side, count in (("official", number + 1 if started else 0), ("patched", 0)):
            left = SIDES[side][0] + PANEL[0] - 210
            card(picture, (180, 130), left, TOP + PANEL[1] - 165)
            ink = BLUE if side == "patched" else INK
            write(picture, (left + 90, TOP + PANEL[1] - 100), str(count), 96, ink, "SemiBold")

    # Scenes that the application recorded

    def draw_window(self, picture, shot, time):
        view = last_started(shot["views"], self.beats, time)
        start, lead = view["from"]
        now = max(0, lead + time - self.beats.at(start))
        if "hold" in view:
            at, length = view["hold"]
            now = now if now < at else max(at, now - length)
        pointer = None
        if "pointer" in view:
            beat, length, first, last = view["pointer"]
            share = eased(self.beats.share(time, beat, length))
            pointer = [old + (new - old) * share for old, new in zip(first, last)]
        camera = self.beats.camera(time, view["camera"])
        part = self.scene(view["scene"]).view(WIDE_PANEL, camera, now, pointer)
        place(picture, part, WIDE_LEFT, TOP)

    def draw_terminals(self, picture, shot, time):
        """A command appears letter by letter, and its output comes in one step."""
        for side, (left, _, _) in SIDES.items():
            panel = Image.new("RGB", PANEL, WHITE)
            draw = ImageDraw.Draw(panel)
            for number, (beat, ink, words) in enumerate(shot[side]):
                since = time - self.beats.at(beat)
                if since < 0:
                    continue
                shown = 2 + int(since / LETTER_TIME) if words.startswith("$") else len(words)
                line_start = (36, 44 + 40 * number)
                draw.text(line_start, words[:shown], font=canvas.code_font(25), fill=INKS[ink])
            place(picture, panel, left, TOP)

    # The result and the end

    def draw_table(self, picture, shot, time):
        place(picture, Image.new("RGB", (1720, PANEL[1]), WHITE), 100, TOP)
        columns = ((1190, "official", INK), (1570, "patched", BLUE))
        clear = clear_at(time, self.beats.at(shot["start"]))
        for across, side, _ in columns:
            ink = BLUE if side == "patched" else MUTED
            name = self.plan["sides"][side][0]
            write(picture, (across, TOP + 64), name, 32, ink, "SemiBold", "mm", clear)
        for number, (words, *values) in enumerate(shot["rows"]):
            start = shot["start"] + shot["each"] * (number + 1)
            clear, top = clear_at(time, self.beats.at(start)), TOP + 64 + (number + 1) * 112
            box(picture, 150, top - 57, 1620, 2, LINE, 1, clear)
            write(picture, (160, top), words, 36, INK, "Medium", "lm", clear)
            for (across, _, ink), value in zip(columns, values):
                ink = INK if number == shot["slower"] else ink
                write(picture, (across, top), value, 46, ink, "SemiBold", "mm", clear)

    def draw_end(self, picture, shot, time):
        clear = clear_at(time, self.beats.at(shot["start"]), 0.2)
        icon = program_icon()
        mask = icon.getchannel("A").point(lambda value: int(value * clear))
        picture.paste(icon, ((WIDTH - icon.width) // 2, 130), mask)
        for beat, down, size, weight, ink, words in shot["lines"]:
            clear = clear_at(time, self.beats.at(beat), 0.2)
            write(picture, (WIDTH / 2, down), words, size, INKS[ink], weight, "mm", clear)


@lru_cache(maxsize=None)
def program_icon():
    with Image.open(ROOT / "crates" / "presswork" / "icons" / "presswork-512.png") as icon:
        return icon.convert("RGBA").resize((230, 230), Image.Resampling.LANCZOS)
