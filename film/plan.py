"""Reads film.json and gives the place of each part of the film in time."""

import json
from pathlib import Path

from moves import eased
from sound import FilmError

FILM = Path(__file__).resolve().parent
CAPTION_TIME = 4000
LABEL_TIME = 1200


def read_plan():
    return json.loads((FILM / "film.json").read_text(encoding="utf-8"))


def read_track(folder):
    """Reads the pictures and the pointer places of a recorded scene."""
    return json.loads((folder / "track.json").read_text(encoding="utf-8"))


def picture_at(plan, time):
    """Gives the picture that is nearest to a time in milliseconds, from 0."""
    return (2 * time * plan["rate"] // 1000 + 1) // 2


def time_of(plan, number):
    """Gives the time of a picture in milliseconds."""
    return 1000 * number / plan["rate"]


def names_in(screen):
    return "+".join(clip["scene"] for clip in screen["clips"])


def parts_of(plan):
    """Gives the name, the start and the end of each part of the film. A part is a shot,
    a screen of the fast part, the wall, or the end."""
    names = [shot["scene"] for shot in plan["shots"]] + [names_in(one) for one in plan["rush"]]
    starts = [part["start"] for part in plan["shots"] + plan["rush"]]
    starts += [plan["wall"]["start"], plan["end"]["start"], plan["length"]]
    return list(zip([*names, "wall", "end"], starts, starts[1:]))


def scenes_of(plan):
    """Gives each scene with its place in the parts, its start and its end."""
    shots = len(plan["shots"])
    found = []
    for position, (_, start, end) in enumerate(parts_of(plan)[:-2]):
        if position < shots:
            found.append((plan["shots"][position], position, start, end))
            continue
        for clip in plan["rush"][position - shots]["clips"]:
            found.append((clip, position, start + clip.get("delay", 0), end))
    return found


def moves_of(plan):
    """Gives the moves of the camera in the time of the film."""
    moves = []
    for shot in plan["shots"]:
        for at, length, *view in shot["camera"]:
            moves.append((shot["start"] + at, length, tuple(view)))
    return moves


def view_in(plan, form, clip, time):
    """Gives the part of the window that a panel shows: its middle and its width."""
    view, pan = clip["view"], clip.get("pan")
    if pan:
        share = eased((time - pan[0]) / pan[1])
        view = [old + (new - old) * share for old, new in zip(view, pan[2:])]
    wide, high = plan["forms"][form]["panel"]
    return (*view, view[2] * high / wide)


def check_plan(plan):
    """Finds the faults of the data file that the pictures would hide."""
    parts, shots = parts_of(plan), len(plan["shots"])
    if parts[0][1] != 0:
        raise FilmError("The first shot must start at 0.")
    for position, (name, start, end) in enumerate(parts):
        least = LABEL_TIME if shots <= position < len(parts) - 1 else CAPTION_TIME
        if end - start < least:
            raise FilmError(f"{name} has less than {least / 1000:.1f} s.")
    for scene, position, start, end in scenes_of(plan):
        if position >= shots and end - start < LABEL_TIME:
            raise FilmError(f"{scene['scene']} has less than {LABEL_TIME / 1000:.1f} s.")
    moves = moves_of(plan)
    for (start, length, _), (after, _, _) in zip(moves, moves[1:]):
        if start + length > after:
            raise FilmError(f"The camera has two moves at {after} ms.")
    names = [scene["scene"] for scene, *_ in scenes_of(plan)]
    if len(set(names)) < len(names):
        raise FilmError("Each scene can occur only one time.")
    check_sizes(plan)
    wall = plan["wall"]["scenes"]
    if len(set(wall)) < len(wall) or not set(names).issuperset(wall):
        raise FilmError("The wall must have different scenes of the film.")


def check_sizes(plan):
    """A part of the window must be large in the picture, so that people can read it."""
    units = plan["window"]["units"]
    for screen in plan["rush"]:
        if screen["form"] == "window":
            continue
        wide, high = plan["forms"][screen["form"]]["panel"]
        for clip in screen["clips"]:
            larger = clip.get("scale", plan["window"]["scale"]) / plan["window"]["scale"]
            for view in (clip["view"], clip.get("pan", [0, 0, *clip["view"]])[2:]):
                letters = clip.get("letters", plan["forms"]["letters"])
                size = letters * larger * wide / view[2]
                sides = (view[2] / 2, view[2] / 2 * high / wide)
                if any(not side <= at <= unit - side for at, side, unit in zip(view, sides, units)):
                    raise FilmError(f"The part of {clip['scene']} is not in the window.")
                if size < plan["caption"]["size"] / 2:
                    raise FilmError(f"The letters of {clip['scene']} have only {size:.1f} pixels.")
