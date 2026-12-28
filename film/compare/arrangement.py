"""Reads arrangement.json and gives the time of each part. Its times are beats of the music."""

import json
from pathlib import Path

from moves import arrived, eased

HERE = Path(__file__).resolve().parent
APPEAR = 0.14
GO = 0.10
EARLY = 0.02
# A picture at the start of a shot must not show the shot before it.
NEARLY = 1e-6


def read(name):
    return json.loads((HERE / f"{name}.json").read_text(encoding="utf-8"))


class Beats:
    """Changes beats to seconds."""

    def __init__(self, music):
        self.first = music["first"]
        self.length = 60 / music["per_minute"]

    def at(self, beat):
        return self.first + beat * self.length

    def reached(self, time, beat):
        return time >= self.at(beat) - NEARLY

    def share(self, time, beat, length):
        """Gives how much of a move from a beat is complete. It can be more than 1."""
        return (time - self.at(beat)) / (length * self.length)

    def camera(self, time, moves):
        """Gives the camera. A move has a beat, a length, and the values at its end."""
        view = moves[0][2:]
        for beat, length, *to in moves[1:]:
            if time < self.at(beat):
                break
            share = eased(self.share(time, beat, length))
            view = [old + (new - old) * share for old, new in zip(view, to)]
        return view

    def settled(self, time, beat, length):
        """Gives how far a new view is still from its last size, from 1 to 0."""
        return 1 - arrived(self.share(time, beat, length))


def shot_at(plan, beats, time):
    """Gives the shot that a time is in. The first shot starts before the first beat."""
    started = [shot for shot in plan["shots"] if beats.reached(time, shot["start"])]
    return started[-1] if started else plan["shots"][0]


def ends_of(plan):
    starts = [shot["start"] for shot in plan["shots"]]
    return [*starts[1:], plan["end"]]


def last_started(parts, beats, time):
    """Gives the last part that has started."""
    return [part for part in parts if beats.reached(time, part["start"])][-1]


def caption_at(shot, beats, time):
    """Gives the words of a caption and how clear they are. A caption goes away a little
    early if another caption follows it in the same shot."""
    captions = shot.get("captions", [])
    for number, (first, last, words) in enumerate(captions):
        start, end = beats.at(first), beats.at(last)
        if number < len(captions) - 1:
            end -= EARLY
        clear = min(1, max(0, (time - start) / APPEAR)) * min(1, max(0, (end - time) / GO))
        if clear > 0:
            return words, clear
    return "", 0


def seconds(value):
    return f"{value:.1f} s" if value >= 1.995 else f"{value:.2f} s"


def gigabytes(value):
    return f"{value / 1024:.1f} GB"


def values_of(facts):
    """Gives the measured numbers that the words of the film can use."""
    values = {f"race-{side}": f"{time:.1f}" for side, time in facts["race"]["word"].items()}
    for book, measured in facts["books"].items():
        values[f"pages-{book}"] = f"{measured['pages']:,}"
        for kind in ("word", "open"):
            for side, time in measured[kind].items():
                values[f"{kind}-{book}-{side}"] = seconds(time)
    for side, found in facts["faults"].items():
        gibbon, engravings = found["gibbon"], found["engravings"]
        values[f"bad-{side}"] = len(gibbon["empty"]) + len(gibbon["single"])
        values[f"alone-{side}"] = len(gibbon["alone"])
        values[f"wrong-{side}"] = len(engravings["wrong"])
        values[f"note-{side}"] = found["title-note"]["number"]
    for side in ("official", "patched"):
        values[f"version-{side}"] = facts["versions"][side]
    values["engravings"] = facts["faults"]["official"]["engravings"]["all"]
    values["tests"] = f"{facts['typst_tests']:,}"
    return values


def filled(value, values):
    """Puts the numbers into all words of the arrangement."""
    if isinstance(value, str):
        return value.format(**values)
    if isinstance(value, list):
        return [filled(one, values) for one in value]
    if isinstance(value, dict):
        return {key: filled(one, values) for key, one in value.items()}
    return value


def read_arrangement():
    """Gives the arrangement with its numbers, and the facts."""
    facts = read("facts")
    return filled(read("arrangement"), values_of(facts)), facts
