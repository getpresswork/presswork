"""Records the two applications while a person adds one word to the largest test book.

The film uses four pictures of each application and shows them at the times in facts.json.
So each run gives the same film, and a slow computer does not change it.
"""

import json
import os
import shutil
import subprocess
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path

import numpy as np
from PIL import Image

from books import RACE_CHAPTER
from programs import SIDES
from sound import FilmError

STATES = ("before", "typed", "word", "ready")
TIMED = ("word", "ready")
WINDOW = (2670, 2400)
SCALE = "3"
RATE = 20
TOOLS = ("Xvfb", "openbox", "xdotool", "xclip", "ffmpeg")
WORD = "open "
COMPILED = '"message":"Compiled"'
# The places in the window: the start of the page, the missing word, and an empty place.
SEE_PAGE = (1920, 261)
BEFORE_WORD = (561, 1977)
AWAY = (1250, 2360)
# The parts of the window. A narrow change in the text is the caret.
TEXT = (0, 0, 1335, 2290)
PREVIEW = (1345, 0, 2670, 2290)
STATUS_BAR = (0, 2290, 2670, 2400)
CARET = 40
NEAR = 6
START_LIMIT = 60
# The seconds between two actions, before the edit, and after the page is there.
REST = 3
LEAD = 2.5
TAIL = 8
LIMIT = 600
# The free memory in GB. The largest book needs 9 GB with the engine of the official Typst.
LEAST_MEMORY = 10


def check_computer():
    """Without sufficient memory, Linux stops the application or a different program."""
    missing = [tool for tool in TOOLS if shutil.which(tool) is None]
    if missing:
        raise FilmError(f"Install {', '.join(missing)}. The film records the applications.")
    memory = free_memory()
    if memory < LEAST_MEMORY:
        raise FilmError(
            f"The race needs {LEAST_MEMORY} GB of free memory, and this computer has "
            f"{memory:.1f} GB. Close other programs, or give a recorded race with --race FOLDER."
        )


def free_memory():
    with open("/proc/meminfo", encoding="ascii") as told:
        line = next(line for line in told if line.startswith("MemAvailable:"))
    return int(line.split()[1]) / 2**20


def wait_for(ready, limit, what, process=None):
    """Waits until the function gives a value, but not longer than the process operates."""
    end = time.monotonic() + limit
    while time.monotonic() < end:
        value = ready()
        if value:
            return value
        if process and process.poll() is not None:
            raise FilmError(f"The application stopped before this: {what[0].lower()}{what[1:]}.")
        time.sleep(0.2)
    raise FilmError(f"{what} did not occur in {limit} s.")


@contextmanager
def running(command, **options):
    process = subprocess.Popen(command, **options)
    try:
        yield process
    finally:
        process.terminate()
        process.wait()


@contextmanager
def display():
    """Gives the name of a display that only this run uses."""
    reader, writer = os.pipe()
    size = "{}x{}x24".format(*WINDOW)
    command = ["Xvfb", "-displayfd", str(writer), "-screen", "0", size, "+extension", "GLX"]
    quiet = {"stdout": subprocess.DEVNULL, "stderr": subprocess.DEVNULL}
    with running(command, pass_fds=[writer], **quiet):
        os.close(writer)
        with open(reader, encoding="ascii") as told:
            name = f":{told.readline().strip()}"
        with running(["openbox"], env=os.environ | {"DISPLAY": name}, **quiet):
            yield name


class Application:
    """Controls one application on its display."""

    def __init__(self, home, screen):
        self.home = home
        self.variables = os.environ | {
            "DISPLAY": screen,
            "HOME": str(home),
            "XDG_CONFIG_HOME": str(home / "config"),
            "XDG_DATA_HOME": str(home / "data"),
            "XDG_CACHE_HOME": str(home / "cache"),
            "XDG_STATE_HOME": str(home / "state"),
            "WINIT_UNIX_BACKEND": "x11",
            "WINIT_X11_SCALE_FACTOR": SCALE,
            "LIBGL_ALWAYS_SOFTWARE": "1",
            "PRESSWORK_UPDATE_CHECK": "off",
            "PRESSWORK_LOG": "debug",
        }

    def do(self, *actions):
        command = ["xdotool", *(str(action) for action in actions)]
        told = subprocess.run(command, env=self.variables, capture_output=True, text=True)
        return told.stdout.split()

    def window(self):
        found = self.do("search", "--onlyvisible", "--class", "presswork")
        return found[-1] if found else None

    def click(self, place):
        self.do("mousemove", *place, "click", 1)

    def compiled(self):
        """Returns how many times the application has made the pages."""
        logs = (self.home / "data" / "presswork" / "logs").glob("*")
        return sum(log.read_text(encoding="utf-8").count(COMPILED) for log in logs)

    def copy(self, words):
        """Fills the clipboard. On a busy computer, this can be later than the command."""
        clipboard = ["xclip", "-selection", "clipboard"]
        quiet = {"stdout": subprocess.DEVNULL, "stderr": subprocess.DEVNULL}
        subprocess.run(
            [*clipboard, "-in"], input=words.encode(), env=self.variables, check=True, **quiet
        )

        def filled():
            told = subprocess.run([*clipboard, "-out"], env=self.variables, capture_output=True)
            return told.stdout.decode() == words

        wait_for(filled, START_LIMIT, "The copy of the word")


def record(program, book, video):
    """Records the application from a short time before the edit until the page is there."""
    with tempfile.TemporaryDirectory() as home, display() as screen:
        app = Application(Path(home), screen)
        command = [str(program), str(book / "chapters" / RACE_CHAPTER)]
        quiet = {"stdout": subprocess.DEVNULL, "stderr": subprocess.DEVNULL}
        with running(command, env=app.variables, **quiet) as process:
            window = wait_for(app.window, START_LIMIT, "The start of Presswork", process)
            time.sleep(REST)
            app.do("windowsize", window, *WINDOW, "windowmove", window, 0, 0)
            wait_for(app.compiled, LIMIT, "The first compilation", process)
            time.sleep(REST)
            app.click(SEE_PAGE)
            time.sleep(REST)
            app.click(BEFORE_WORD)
            time.sleep(REST)
            app.do("mousemove", *AWAY)
            app.copy(WORD)
            time.sleep(REST)
            after = app.compiled() + 1
            with running(grab(screen, video)):
                time.sleep(LEAD)
                app.do("key", "ctrl+v")
                changed = "The compilation after the edit"
                wait_for(lambda: app.compiled() >= after, LIMIT, changed, process)
                time.sleep(TAIL)


def grab(screen, video):
    command = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-nostdin", "-y"]
    command += ["-f", "x11grab", "-framerate", str(RATE), "-draw_mouse", "0"]
    command += ["-video_size", "{}x{}".format(*WINDOW), "-i", screen]
    return [*command, "-c:v", "libx264rgb", "-preset", "ultrafast", "-qp", "0", str(video)]


def pictures_in(video):
    """Gives each different picture of the recording and its time."""
    width, height = WINDOW
    command = ["ffmpeg", "-nostdin", "-loglevel", "error", "-i", str(video), "-f", "rawvideo"]
    command += ["-pix_fmt", "rgb24", "-"]
    last, number = None, 0
    with subprocess.Popen(command, stdout=subprocess.PIPE) as process:
        try:
            while len(data := process.stdout.read(width * height * 3)) == width * height * 3:
                picture = np.frombuffer(data, np.uint8).reshape(height, width, 3)
                if last is None or not np.array_equal(picture, last):
                    yield number / RATE, picture
                last = picture
                number += 1
        finally:
            process.kill()


def change(part, before, after):
    """Gives the box in the window in which a part of it changed."""
    left, top, right, bottom = part
    different = (before[top:bottom, left:right] != after[top:bottom, left:right]).any(axis=2)
    rows, columns = np.nonzero(different)
    if not rows.size:
        return None
    ends = (columns.min() + left, rows.min() + top, columns.max() + left, rows.max() + top)
    return tuple(int(end) for end in ends)


def choose(pictures, place):
    """Gives the picture and the time of each state. `place` is the box on the page that
    changes with the new word. The caret can change at any time, but only in the text."""
    chosen, seconds, last, start = {}, {}, None, 0
    for moment, picture in pictures:
        if last is None:
            last = picture
            continue
        if "typed" not in chosen:
            box = change(TEXT, last, picture)
            if box and box[2] - box[0] > CARET:
                chosen["before"], chosen["typed"], start = last, picture, moment
        elif "word" not in chosen:
            box = change(PREVIEW, last, picture)
            if box and any(abs(side - end) > NEAR for side, end in zip(box, place)):
                raise FilmError(
                    f"The page changed at {box} and not at {tuple(place)}. On a busy computer, "
                    "the page can be white for a short time. Close other programs and try again."
                )
            if box:
                chosen["word"], seconds["word"] = picture, round(moment - start, 2)
        elif "ready" not in chosen and change(STATUS_BAR, last, picture):
            chosen["ready"], seconds["ready"] = picture, round(moment - start, 2)
        last = picture
    missing = [state for state in STATES if state not in chosen]
    if missing:
        raise FilmError(f"The recording does not have these pictures: {', '.join(missing)}.")
    return chosen, seconds


def run_race(programs, books, folder, place):
    """Records both applications, one after the other. Gives the seconds of each one."""
    check_computer()
    folder.mkdir(parents=True, exist_ok=True)
    seconds = {}
    for side in SIDES:
        video = folder / f"{side}.mkv"
        record(programs.apps[side], books[side], video)
        pictures, seconds[side] = choose(pictures_in(video), place)
        for state, picture in pictures.items():
            Image.fromarray(picture).save(folder / f"{side}-{state}.png")
        video.unlink()
    (folder / "times.json").write_text(json.dumps(seconds) + "\n", encoding="utf-8")
    return seconds
