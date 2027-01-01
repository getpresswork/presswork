"""Examines the finished film."""

import json
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image

from moves import camera_at, rests_of, view_of
from plan import moves_of, parts_of, picture_at, read_track, scenes_of, view_in
from sound import HERTZ, loudness_of

TECHNICAL_TAGS = {
    "major_brand",
    "minor_version",
    "compatible_brands",
    "encoder",
    "language",
    "handler_name",
    "vendor_id",
}
LOUDNESS_LIMIT = 0.5
LISTEN = 22_050
HOP = 128
WINDOW = 1024
SEARCH = 0.06
START = 1.0
CHANGED = 24
CUT_SHARE = 0.03
NOTE = 1 / 30
MOVED = 60
FLASH = 400
CLICK = 0.1
CALM = 300
CALM_SPEED = 60
SIDE = 0.05
PAUSE = 0.7
STEP_FLOOR = 6.0
STEP_SHARE = 1.6
INK = 40
EDGE_STEPS = (2, 4, 6)
EDGE_LINES = 4
BEHIND = 190
BRIGHT = 18
MOTION = 0.25
LONGEST_REST = 1.5
BRIGHT_TIMES = 2


class Report:
    """Keeps the result of each check."""

    def __init__(self):
        self.lines = []
        self.good = True

    def add(self, name, value, good):
        self.good &= bool(good)
        self.lines.append(f"{'Correct' if good else 'WRONG  '}  {name}: {value}")


def check(plan, chosen, tracks, cuts, film):
    """Does all checks and gives the report. One shot has no complete music."""
    report = Report()
    check_form(plan, starts_of(plan, chosen)[1], film, report)
    if len(chosen) > 1:
        check_level(plan, film, report)
        check_beats(plan, film, report)
    for scene, track in tracks.items():
        check_steps(plan, scene, track, report)
    check_camera(plan, report)
    check_actions(plan, tracks, report)
    report.add("words that an edge cuts", ", ".join(cuts) or "none", not cuts)
    check_pictures(plan, chosen, film, report)
    check_metadata(film, report)
    return report


def probe(film):
    command = ["ffprobe", "-v", "error", "-count_frames", "-show_format", "-show_streams"]
    command += ["-of", "json", str(film)]
    return json.loads(subprocess.run(command, capture_output=True, check=True).stdout)


def starts_of(plan, chosen):
    """Gives the first picture of each part, and the picture after the last part."""
    parts = [parts_of(plan)[position] for position in chosen]
    first = picture_at(plan, parts[0][1])
    starts = {name: picture_at(plan, start) - first for name, start, _ in parts}
    return starts, picture_at(plan, parts[-1][2]) - first


def check_form(plan, expected, film, report):
    """Examines the picture and the sound. A plan without music has a film without sound."""
    told = probe(film)
    kinds = [(stream["codec_type"], stream["codec_name"]) for stream in told["streams"]]
    wanted = [("video", "h264"), ("audio", "aac")][: 2 if "music" in plan else 1]
    report.add("streams", kinds, kinds == wanted)
    if not report.good:
        return
    video, *sounds = told["streams"]
    rate = plan["rate"]
    size = [video["width"], video["height"]]
    report.add("size", size, size == plan["size"])
    report.add("colors", video["pix_fmt"], video["pix_fmt"] == "yuv420p")
    report.add("picture rate", video["avg_frame_rate"], video["avg_frame_rate"] == f"{rate}/1")
    pictures = int(video["nb_read_frames"])
    report.add("pictures", pictures, pictures == expected)
    parts = [("picture", video), *(("sound", one) for one in sounds), ("film", told["format"])]
    for name, part in parts:
        length = float(part["duration"])
        report.add(f"length of the {name}", f"{length:.3f} s", abs(length - expected / rate) < 0.03)
    for audio in sounds:
        form = [int(audio["sample_rate"]), audio["channels"]]
        report.add("sound", form, form == [HERTZ, 2])


def check_level(plan, film, report):
    loudness, peak = loudness_of(film)
    music = plan["music"]
    good = abs(loudness - music["loudness"]) <= LOUDNESS_LIMIT
    report.add("loudness", f"{loudness:.1f} LUFS", good)
    report.add("true peak", f"{peak:.1f} dB", peak < music["peak"])


def onsets(film):
    """Gives the strength of the note starts in the sound, for each hop."""
    command = ["ffmpeg", "-v", "error", "-i", str(film), "-map", "0:a", "-ac", "1"]
    command += ["-ar", str(LISTEN), "-f", "f32le", "-"]
    raw = subprocess.run(command, capture_output=True, check=True).stdout
    sound = np.pad(np.frombuffer(raw, np.float32), WINDOW // 2)
    parts = np.lib.stride_tricks.sliding_window_view(sound, WINDOW)[::HOP]
    window = np.hanning(WINDOW)
    last, strength = None, []
    for start in range(0, len(parts), LISTEN):
        spectrum = np.log1p(100 * np.abs(np.fft.rfft(parts[start : start + LISTEN] * window)))
        before = np.vstack([spectrum[:1] if last is None else last, spectrum[:-1]])
        strength.append(np.maximum(0, spectrum - before).sum(axis=1))
        last = spectrum[-1:]
    smooth = np.hanning(9)
    return np.convolve(np.concatenate(strength), smooth / smooth.sum(), "same")


def check_beats(plan, film, report):
    """Each part must start with a strong note. The first part has silence before it."""
    strength = onsets(film)
    times = np.arange(len(strength)) * HOP / LISTEN
    for name, start, _ in parts_of(plan)[1:]:
        cut, beat = picture_at(plan, start) / plan["rate"], start / 1000
        near = np.abs(times - beat) <= SEARCH
        heard = times[near][strength[near].argmax()]
        value = f"plan {beat:.3f} s, note {heard:.3f} s, picture {cut:.3f} s"
        good = abs(heard - beat) <= NOTE and abs(cut - beat) <= 1 / plan["rate"]
        report.add(f"note at the start of {name}", value, good)


def jumps_in(steps, floor):
    """Gives the steps that are much larger than both of their neighbours."""
    around = [0, *steps, 0]
    return [
        number
        for number, step in enumerate(steps)
        if step > floor and step > STEP_SHARE * max(around[number], around[number + 2]) + floor / 2
    ]


def check_steps(plan, scene, track, report):
    """The pointer and the pages must go smoothly. A step in one picture is a jump.
    After a click or a message, the application can show a different page immediately."""
    floor = STEP_FLOOR * 60 / plan["rate"]
    pictures = track["pictures"]
    places = [picture["pointer"] for picture in pictures]
    pointer = [
        np.hypot(new["x"] - old["x"], new["y"] - old["y"]) if old and new else 0
        for old, new in zip(places, places[1:])
    ]
    tops = [picture["scrolled"] for picture in pictures]
    told = set(track.get("told", []))
    held = [bool(place and place["held"]) or number in told for number, place in enumerate(places)]
    near = round(CLICK * plan["rate"])
    pages = [
        0 if None in (old, new) or any(held[max(0, number - near) : number + 2]) else abs(new - old)
        for number, (old, new) in enumerate(zip(tops, tops[1:]))
    ]
    for name, steps in (("pointer", pointer), ("pages", pages)):
        jumps = [number + 2 for number in jumps_in(steps, floor)]
        value = f"largest step {max(steps, default=0):.1f} units"
        value += f", jumps at the pictures {jumps}" if jumps else ""
        report.add(f"{name} in {scene}", value, not jumps)


def check_camera(plan, report):
    """The camera must go smoothly through all shots, also when the shot changes. A move
    without a length is a cut in a shot."""
    moves = moves_of(plan)
    cuts = [start for start, length, _ in moves if not length]
    last = picture_at(plan, parts_of(plan)[len(plan["shots"]) - 1][2])
    views = [camera_at(moves, 1000 * number / plan["rate"]) for number in range(last)]
    steps = [
        np.hypot(new[0] - old[0], new[1] - old[1]) * new[2] for old, new in zip(views, views[1:])
    ]
    for number in range(len(steps)):
        first, last = (1000 * side / plan["rate"] for side in (number, number + 1))
        if any(first < cut <= last for cut in cuts):
            steps[number] = 0
    jumps = [number + 1 for number in jumps_in(steps, STEP_FLOOR * 60 / plan["rate"])]
    report.add("camera", f"jumps at the pictures {jumps}" if jumps else "no jump", not jumps)


def actions_in(track):
    """Gives the time of each click with its place, and of each first letter."""
    rate, found, held, last = track["rate"], [], False, None
    for number, picture in enumerate(track["pictures"]):
        pointer = picture["pointer"]
        if pointer and pointer["held"] and not held:
            found.append((1000 * number / rate, "click", (pointer["x"], pointer["y"])))
        held = bool(pointer and pointer["held"])
    for number in track.get("typed", []):
        if last is None or number - last > PAUSE * rate:
            found.append((1000 * number / rate, "letter", None))
        last = number
    return sorted(found, key=lambda action: action[0])


def check_actions(plan, tracks, report):
    """The camera stands still before each click and each first letter, and the place of
    each click is in the picture and not at its edge."""
    moves, shots, faults = moves_of(plan), len(plan["shots"]), []
    for scene, position, start, end in scenes_of(plan):
        name = scene["scene"]
        for time, kind, place in actions_in(tracks.get(name, {"rate": 1, "pictures": []})):
            if start + time >= end:
                continue
            if position >= shots:
                side = side_of(edges_of_clip(plan, scene, position, time), place)
            else:
                speed = speed_at(plan, moves, start + time)
                if speed > CALM_SPEED:
                    faults.append(f"{name} at {time / 1000:.1f} s: {speed:.0f} pixels each second")
                side = side_of(edges_of(plan, camera_at(moves, start + time)), place)
            if side:
                faults.append(f"{name} at {time / 1000:.1f} s: the {kind} is at the edge")
    report.add("camera at the clicks and the letters", "; ".join(faults) or "still", not faults)


def speed_at(plan, moves, time):
    """Gives the largest speed of a corner of the picture just before an action."""
    width, floor = plan["frame"][0], plan["caption"]["floor"]
    fastest = 0
    for at in range(-CALM, 0, 20):
        old, new = (camera_at(moves, time + at + step) for step in (0, 20))
        places = [place_in(plan, old, corner) for corner in ((0, 0), (width, floor))]
        for corner, (x, y) in zip(((0, 0), (width, floor)), places):
            scale = plan["window"]["shown"] * new[2]
            focus = plan["window"]["focus"]
            now = (focus[0] + (x - new[0]) * scale, focus[1] + (y - new[1]) * scale)
            fastest = max(fastest, float(np.hypot(now[0] - corner[0], now[1] - corner[1])) * 50)
    return fastest


def place_in(plan, view, corner):
    """Gives the place of the window that a camera view shows at a place of the frame."""
    scale, focus = plan["window"]["shown"] * view[2], plan["window"]["focus"]
    return [view[axis] + (corner[axis] - focus[axis]) / scale for axis in (0, 1)]


def edges_of(plan, view):
    """Gives the part of the window that a camera view shows."""
    floor = plan["caption"]["floor"] if view[2] > 1 else plan["frame"][1]
    return [*place_in(plan, view, (0, 0)), *place_in(plan, view, (plan["frame"][0], floor))]


def edges_of_clip(plan, clip, position, time):
    screen = plan["rush"][position - len(plan["shots"])]
    if screen["form"] == "window":
        return edges_of(plan, view_of(clip, time))
    x, y, wide, high = view_in(plan, screen["form"], clip, time)
    return [x - wide / 2, y - high / 2, x + wide / 2, y + high / 2]


def side_of(edges, place):
    """Returns `True` if a place is outside of the part, or too near to its edge."""
    if place is None:
        return False
    left, top, right, bottom = edges
    side, down = SIDE * (right - left), SIDE * (bottom - top)
    across = left + side <= place[0] <= right - side
    return not (across and top + down <= place[1] <= bottom - down)


def cuts_in(plan, chosen, scenes):
    """Finds the words that an edge of the picture cuts while the camera stands still. The
    dark part around a clear place can cut words."""
    moves, found = moves_of(plan), []
    shots = len(plan["shots"])
    for scene, position, start, end in scenes_of(plan):
        if position not in chosen:
            continue
        name = scene["scene"]
        if position < shots:
            rests = [time - start for time in rests_of(moves, start, end)]
            views = [(time, edges_of(plan, camera_at(moves, start + time))) for time in rests]
        else:
            rests = clip_rests(scene, end - start)
            views = [(time, edges_of_clip(plan, scene, position, time)) for time in rests]
        track = read_track(scenes / name)
        pictures = track["pictures"]
        for time, edges in views:
            if any(at <= time < at + long for at, long, *_ in scene.get("spots", ())):
                continue
            number = min(len(pictures) - 1, time * track["rate"] // 1000)
            with Image.open(scenes / name / f"{pictures[number]['file']:05}.png") as picture:
                sides = cut_sides(plan, np.asarray(picture.convert("L"), np.int16), edges)
            found += [f"{name} at {time / 1000:.1f} s ({side})" for side in sides]
    return found


def clip_rests(clip, length):
    """Gives a time before and a time after the move of a clip."""
    at, long = clip.get("move") or clip.get("pan", [length, 0])[:2]
    return [min(at, length) // 2, min(at + long, length) + (length - min(at + long, length)) // 2]


def cut_sides(plan, picture, edges, lines=EDGE_LINES):
    """Gives the sides of a part of the window that go through words. With a small number of
    `lines`, one line of text is sufficient."""
    fine = plan["window"]["scale"]
    high, wide = picture.shape
    left, top, right, bottom = (edge * fine for edge in edges)
    across = slice(round(max(0, left)), round(min(wide, right)))
    down = slice(round(max(0, top)), round(min(high, bottom)))
    cut = {
        "left": left > 0 and words_at(picture[down].T, left, lines),
        "right": right < wide and words_at(picture[down].T, right, lines),
        "top": top > 0 and words_at(picture[:, across], top, lines),
        "bottom": bottom < high and words_at(picture[:, across], bottom, lines),
    }
    return [side for side, words in cut.items() if words]


def words_at(pixels, place, lines=EDGE_LINES):
    """Returns `True` if words go through an edge: they are then on both sides of it. A frame that
    crosses the edge is not a word. Behind a dialog, an edge can cut words."""
    near = {
        step: pixels[min(len(pixels) - 1, max(0, round(place + step)))]
        for step in (*EDGE_STEPS, *(-step for step in EDGE_STEPS))
    }
    ink = {step: np.abs(np.diff(line)) > INK for step, line in near.items()}
    frames = np.logical_and.reduce(list(ink.values()))

    def most(steps):
        bright = [ink[step] for step in steps if near[step].max() > BEHIND]
        return max((int((line & ~frames).sum()) for line in bright), default=0)

    return min(most(EDGE_STEPS), most([-step for step in EDGE_STEPS])) > lines


def pictures(plan, film):
    """Gives the light values of each picture of the finished film."""
    width, height = plan["size"]
    command = ["ffmpeg", "-v", "error", "-i", str(film), "-map", "0:v"]
    command += ["-vf", "format=gray", "-f", "rawvideo", "-"]
    with subprocess.Popen(command, stdout=subprocess.PIPE) as process:
        while len(raw := process.stdout.read(width * height)) == width * height:
            yield np.frombuffer(raw, np.uint8).reshape(height, width).astype(np.int16)


class Rests:
    """Finds the longest time in which the picture above the caption stands still."""

    def __init__(self, plan, starts):
        self.rows = plan["size"][1] * plan["caption"]["floor"] // plan["frame"][1]
        self.names = {start: name for name, start in starts.items()}
        self.name, self.kept, self.since, self.longest = None, None, 0, {}

    def see(self, number, picture):
        upper = picture[: self.rows]
        self.name = self.names.get(number, self.name)
        if self.kept is None or np.abs(upper - self.kept).mean() > MOTION:
            self.kept, self.since = upper, number
        rest = number - self.since
        self.longest[self.name] = max(self.longest.get(self.name, 0), rest)

    def report(self, rate, report):
        for name, rest in self.longest.items():
            if name != "end":
                good = rest <= LONGEST_REST * rate
                report.add(f"longest rest in {name}", f"{rest / rate:.1f} s", good)


def check_pictures(plan, chosen, film, report):
    """Each part is new in one picture, without a fade, and moves soon. Only the end comes
    slowly. No picture may flash or stand still too long."""
    starts, _ = starts_of(plan, chosen)
    late = settles(plan)
    size = plan["size"][0] * plan["size"][1]
    span = round(START * plan["rate"])
    kept, moved, new, flashes, light = {}, dict.fromkeys(starts, 0), {}, [], []
    before, last, rests = None, None, Rests(plan, starts)
    for number, picture in enumerate(pictures(plan, film)):
        rests.see(number, picture)
        for name, start in starts.items():
            if number == start - 1:
                kept[name] = picture
            if number == start + late.get(name, 0):
                new[name] = changed(kept.get(name, picture), picture)
                kept[name] = picture
            if 0 < number - start - late.get(name, 0) <= span:
                moved[name] = max(moved[name], changed(kept[name], picture))
        if before is not None and is_flash(before, last, picture):
            flashes.append(number)
        before, last = last, picture
        light.append(float(picture.mean()))
    for name, start in starts.items():
        if start and name != "end":
            share = new.get(name, 0) / size
            report.add(f"change to {name}", f"{share:.0%} new", share > CUT_SHARE)
        if name != "end":
            pixels = moved[name]
            report.add(f"movement at the start of {name}", f"{pixels} pixels", pixels > MOVED)
    rests.report(plan["rate"], report)
    report.add("pictures that flash", flashes or "none", not flashes)
    hard = hard_changes(light, plan["rate"])
    report.add("hard changes of brightness in one second", hard, hard <= BRIGHT_TIMES)


def settles(plan):
    """Gives the parts that push the one before them away, with the pictures for it."""
    names, form = [name for name, _, _ in parts_of(plan)], plan["forms"]["strip"]
    moving = {}
    for name, screen in zip(names[len(plan["shots"]) :], plan["rush"]):
        length = plan["slide"] if "enter" in screen else 0
        length = form["time"] if screen["form"] == "strip" else length
        moving[name] = picture_at(plan, length)
    return moving


def hard_changes(light, rate):
    """Gives the largest number of large changes of brightness in one second."""
    changes, extreme = [], light[0]
    way = 0
    for number, value in enumerate(light):
        step = value - extreme
        if way and step * way > 0:
            extreme = value
        elif abs(step) > BRIGHT:
            changes.append(number)
            way, extreme = (1 if step > 0 else -1), value
        elif not way:
            extreme = min(max(extreme, value - BRIGHT), value + BRIGHT)
    return max((sum(0 <= one - at < rate for one in changes) for at in changes), default=0)


def is_flash(before, picture, after):
    """A flash is different from both neighbours, and these are almost equal."""
    different = min(changed(before, picture), changed(picture, after))
    return different > FLASH and changed(before, after) < different / 4


def changed(one, other):
    return int((np.abs(one - other) > CHANGED).sum())


def check_metadata(film, report):
    told = probe(film)
    parts = [told["format"], *told["streams"]]
    names = {name.lower() for part in parts for name in part.get("tags", {})}
    report.add("metadata", sorted(names), names <= TECHNICAL_TAGS)
    content = Path(film).read_bytes()
    folder = str(Path(__file__).resolve().parents[1])
    clean = all(path.encode() not in content for path in (folder, str(Path.home())))
    report.add("folder names in the file", "none" if clean else "present", clean)


def digests_of(film):
    """Gives the digest of each decoded picture and of each part of the sound."""
    command = ["ffmpeg", "-v", "error", "-i", str(film), "-map", "0", "-f", "framemd5", "-"]
    return subprocess.run(command, capture_output=True, check=True, text=True).stdout
