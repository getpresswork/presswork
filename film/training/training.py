"""Makes the training videos: each one from its script in the code of the application."""

import argparse
import json
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(1, str(Path(__file__).resolve().parents[1]))

import numpy as np
from PIL import Image

import build
import check
from lesson import (
    LINES,
    Lesson,
    caption_of,
    edges_of,
    plain,
    view_for,
    with_clicks,
    without_cut_words,
)
from moves import WIDE, camera_at
from plan import picture_at, read_track, time_of
from sound import FilmError

HERE = Path(__file__).resolve().parent
WORK = build.WORK / "training"
RECORDER = "training::record"
QUALITY = 20
LONGEST_REST = 5.0
CALM = 300
SIDE = 40
SHEET = "fps=1/2,scale=640:-2,tile=5x6"


def read_series():
    return json.loads((HERE / "training.json").read_text(encoding="utf-8"))


def read_options(arguments=None):
    parser = argparse.ArgumentParser(prog="bash film/training/make", description=__doc__)
    parser.add_argument("name", nargs="*", help="make only the videos with these names")
    parser.add_argument("--rate", type=int, help="pictures for each second, for a fast look")
    parser.add_argument("--sheet", action="store_true", help="also write one frame for each 2 s")
    parser.add_argument("--keep", action="store_true", help="keep the recorded pictures")
    parser.add_argument("--kept", action="store_true", help="use the pictures of --keep again")
    options = parser.parse_args(arguments)
    if options.rate is not None and not 1 <= options.rate <= 60:
        parser.error("the rate must be from 1 to 60")
    return options


def choose(series, names):
    """Gives the videos to make, in the order of the series."""
    known = [video["name"] for video in series["videos"]]
    for name in names:
        if name not in known:
            raise FilmError(f"training.json has no video {name}. It has: {', '.join(known)}.")
    return [video for video in series["videos"] if not names or video["name"] in names]


def views_of(plan, track, scenes):
    """Gives the moves of the camera. Each view shows the things that the script names and the
    places of the clicks, and its edges do not cut words."""
    looks, moves = track.get("looks", []), []
    ends = [at for at, _ in looks[1:]] + [plan["length"]]
    length, actions = plan["camera"]["time"], check.actions_in(track)
    for (at, area), end in zip(looks, ends):
        pictures = [light_of(plan, track, scenes, time) for time in rests_in(at + length, end)]
        clicks = [place for time, _, place in actions if place and at <= time < end]
        view = without_cut_words(plan, view_for(plan, area), area, pictures)
        larger = with_clicks(plan, view, area, clicks)
        if larger != area:
            view = without_cut_words(plan, view_for(plan, larger), larger, pictures)
        moves.append((at, length, view))
    return moves


def rests_in(start, end):
    """Gives some times at which the camera stands still. The last part of this time can show
    the next thing already."""
    return [start + share * max(0, end - start) for share in (0, 0.4, 0.8)]


def light_of(plan, track, scenes, time):
    """Gives the light values of the window at a time."""
    pictures = track["pictures"]
    number = min(len(pictures) - 1, max(0, picture_at(plan, round(time))))
    with Image.open(scenes / plan["name"] / f"{pictures[number]['file']:05}.png") as picture:
        return np.asarray(picture.convert("L"), np.int16)


def plan_for(series, video, scenes, rate=None):
    """Adds the recorded times and the camera to the data of one video."""
    plan = series | video | {"rate": rate or series["rate"]}
    track = read_track(scenes / video["name"])
    plan["captions"] = track["captions"]
    plan["moves"] = views_of(plan, track, scenes)
    return plan, track


def report_on(plan, track, scenes, film):
    """Examines a finished video."""
    report = check.Report()
    check.check_form(plan, picture_at(plan, plan["length"]), film, report)
    check.check_steps(plan, plan["name"], track, report)
    check_captions(plan, report)
    check_camera(plan, track, scenes, report)
    check_rests(plan, track, report)
    check.check_metadata(film, report)
    return report


def check_captions(plan, report):
    room = plan["frame"][0] - 2 * SIDE
    wide = [
        plain(words)
        for _, words in plan["captions"]
        if caption_of(plan["caption"], words)[0].width > room
    ]
    report.add("captions that are too wide", "; ".join(wide) or "none", not wide)


def faults_at_the_actions(plan, track):
    """The camera stands still before each click and each first letter, and the place of a click
    is not at an edge. The view of the complete window has no edge."""
    faults = []
    for at, kind, place in check.actions_in(track):
        before, view = (camera_at(plan["moves"], moment) for moment in (at - CALM, at))
        if before != view:
            faults.append(f"the camera moves before the {kind} at {at / 1000:.1f} s")
        if view != WIDE and check.side_of(edges_of(plan, view), place):
            faults.append(f"the {kind} at {at / 1000:.1f} s is at the edge")
    return faults


def check_camera(plan, track, scenes, report):
    faults = faults_at_the_actions(plan, track)
    report.add("camera at the clicks and the letters", "; ".join(faults) or "still", not faults)
    cuts, ends = [], [at for at, _, _ in plan["moves"][1:]] + [plan["length"]]
    for (at, length, view), end in zip(plan["moves"], ends):
        edges = edges_of(plan, view)
        for moment in rests_in(at + length, end):
            picture = light_of(plan, track, scenes, moment)
            sides = check.cut_sides(plan, picture, edges, LINES)
            cuts += [f"{moment / 1000:.1f} s ({side})" for side in sides]
    report.add("words that an edge cuts", ", ".join(cuts) or "none", not cuts)


def check_rests(plan, track, report):
    """A person can read while nothing moves, but not for too long."""
    still, longest, before = 0, 0, None
    for number, picture in enumerate(track["pictures"]):
        pointer = picture["pointer"] or {}
        view = camera_at(plan["moves"], time_of(plan, number))
        now = (picture["file"], pointer.get("x"), pointer.get("y"), view)
        still = still + 1 if now == before else 0
        longest, before = max(longest, still), now
    seconds = longest / plan["rate"]
    report.add("longest rest", f"{seconds:.1f} s", seconds <= LONGEST_REST)


def write_parts(plan, film, sheet):
    """Writes the picture that a page shows before the video starts, the data for the page,
    and the sheet."""
    command = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-i", str(film)]
    last = f"{plan['length'] / 1000 - 1:.3f}"
    still = [*command[:-2], "-ss", last, *command[-2:], "-frames:v", "1", "-q:v", "4"]
    still += ["-vf", "scale=1280:-2", "-map_metadata", "-1", "-fflags", "+bitexact"]
    subprocess.run([*still, str(film.with_suffix(".jpg"))], check=True)
    told = {name: plan[name] for name in ("name", "title", "guide", "length")}
    told["steps"] = [[at, plain(words)] for at, words in plan["captions"][1:]]
    text = json.dumps(told, ensure_ascii=False, indent=2) + "\n"
    film.with_suffix(".json").write_text(text, encoding="utf-8")
    if sheet:
        tiles = [*command, "-vf", SHEET, "-frames:v", "1", "-update", "1"]
        subprocess.run([*tiles, str(film.with_name(f"{plan['name']}-sheet.png"))], check=True)


def make(series, video, options):
    """Makes one video, and removes the recorded pictures. Returns `True` if it is correct."""
    started, name = time.monotonic(), video["name"]
    scenes, film = WORK / "scenes", WORK / f"{name}.mp4"
    rate = options.rate or series["rate"]
    if not options.kept:
        print(f"{video['title']}: Presswork records the work.", flush=True)
        build.record(series | {"rate": rate}, [name], scenes, RECORDER)
    plan, track = plan_for(series, video, scenes, rate)
    print(f"{video['title']}: the pictures go into the video.", flush=True)
    numbers = range(picture_at(plan, plan["length"]))
    command = build.encoder(plan, None, plan["length"] / 1000, film, QUALITY)
    build.draw(plan, numbers, scenes, command, Lesson)
    write_parts(plan, film, options.sheet)
    report = report_on(plan, track, scenes, film)
    film.with_suffix(".framemd5").write_text(check.digests_of(film), encoding="utf-8")
    if not options.keep:
        shutil.rmtree(scenes)
    print("\n".join(report.lines))
    print(f"{film}: {film.stat().st_size / 1e6:.1f} MB in {time.monotonic() - started:.0f} s")
    return report.good


def run(options):
    series = read_series()
    videos = choose(series, options.name)
    build.check_tools()
    WORK.mkdir(parents=True, exist_ok=True)
    wrong = [video["name"] for video in videos if not make(series, video, options)]
    if wrong:
        raise FilmError(f"A check failed for: {', '.join(wrong)}.")


if __name__ == "__main__":
    try:
        run(read_options())
    except FilmError as fault:
        sys.exit(str(fault))
    except subprocess.CalledProcessError as fault:
        sys.exit(f"{fault.cmd[0]} stopped with the code {fault.returncode}.")
