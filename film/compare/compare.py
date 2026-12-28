"""Makes the film that compares the official Typst with the Typst of Presswork."""

import argparse
import json
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(1, str(Path(__file__).resolve().parents[1]))

import books
import build
import faults
import programs
import race
import render
import sheets
import sources
import terminals
import times
import tune
from arrangement import HERE, Beats, read_arrangement
from plan import read_plan
from sound import FilmError

WORK = programs.ROOT / "target" / "film" / "compare"
TYPESET = ("gibbon", "engravings", "title-note", "table", "contents")
LEAST_CITATIONS = 15_000
LEAST_PAGES = 5_000


def read_options(arguments=None):
    parser = argparse.ArgumentParser(prog="bash film/compare/make", description=__doc__)
    parser.add_argument("--rate", type=int, help="pictures for each second, for a fast look")
    parser.add_argument("--small", action="store_true", help="make the pictures half as large")
    parser.add_argument(
        "--measure", action="store_true", help="measure again, write facts.json, and make no film"
    )
    parser.add_argument("--programs", metavar="FOLDER", help="use the programs in this folder")
    parser.add_argument("--sources", metavar="FOLDER", help="use local copies of the sources")
    parser.add_argument("--scenes", metavar="FOLDER", help="use the recorded scenes in this folder")
    parser.add_argument("--race", metavar="FOLDER", help="use the recorded race in this folder")
    parser.add_argument("--jobs", type=int, help="how many pictures to draw at the same time")
    options = parser.parse_args(arguments)
    if options.rate is not None and not 1 <= options.rate <= 60:
        parser.error("the rate must be from 1 to 60")
    if options.measure and options.race:
        parser.error("--measure records the race again, so --race has no use")
    return options


class Maker:
    """Does the steps in their order. Each step keeps its files in the work folder."""

    def __init__(self, options):
        self.options = options
        self.plan, self.facts = read_arrangement()
        self.books = WORK / "books"
        self.programs = None

    def source(self, name):
        return sources.get(name, WORK / "sources", self.options.sources)

    def prepare_programs(self):
        typst = sources.unpack_typst(self.source("typst"), WORK / "typst")
        folder = self.options.programs or programs.build(WORK)
        self.programs = programs.programs_in(Path(folder), typst)

    def typeset(self):
        """Makes the pages of both sides. Gives the PDF files by side and book."""
        books.make_gibbon(self.source("gibbon"), self.books / "gibbon")
        books.make_engravings(self.books / "engravings")
        books.make_title_note(self.books / "title-note")
        for name in ("table", "contents"):
            books.make_example(name, self.books / name)
        return {
            (side, name): programs.typeset(self.programs, side, self.books / name)
            for side in programs.SIDES
            for name in TYPESET
        }

    def count_faults(self, files):
        return {
            side: faults.count({name: files[side, name] for name in TYPESET})
            for side in programs.SIDES
        }

    def check_terminals(self):
        printer = books.make_printer(self.source("profile"), self.books / "printer")
        shot = next(shot for shot in self.plan["shots"] if shot["kind"] == "terminals")
        terminals.check(shot, self.programs, printer)

    def race(self):
        """Records the race. Gives the folder with the pictures and the seconds."""
        if self.options.race:
            return Path(self.options.race), None
        folders = {}
        for side in programs.SIDES:
            folders[side] = books.make_race(self.source("python"), self.books / f"race-{side}")
        citations = citations_in(folders["official"])
        if citations <= LEAST_CITATIONS:
            raise FilmError(f"The largest book has only {citations} citations.")
        project = folders["official"] / "presswork.toml"
        with open(project, "a", encoding="utf-8") as opened:
            opened.write("typst-corrections = false\n")
        shot = self.plan["shots"][0]
        folder = WORK / "race"
        return folder, race.run_race(self.programs, folders, folder, shot["changes"])

    def scenes(self):
        """The recorder of the first film records three scenes of the application."""
        if self.options.scenes:
            return Path(self.options.scenes)
        views = [view for shot in self.plan["shots"] for view in shot.get("views", [])]
        names = [view["scene"] for view in views if "scene" in view]
        folder = WORK / "scenes"
        build.record(read_plan() | {"rate": self.plan["scene_rate"]}, names, folder)
        return folder

    def measure(self):
        """Measures all numbers of the film again."""
        folders = {"gibbon": self.books / "gibbon"}
        for name in books.HANDBOOKS:
            folder = self.books / name
            folders[name] = books.make_handbook(name, self.source("python"), folder)
        order = {name: folders[name] for name in self.facts["books"]}
        files = self.typeset()
        found = self.count_faults(files)
        measured = times.measure(self.programs.timers, order)
        _, seconds = self.race()
        pages = measured[list(order)[-1]]["pages"]
        if pages <= LEAST_PAGES:
            raise FilmError(f"The largest book has only {pages} pages.")
        facts = self.facts | {
            "measured": times.today(),
            "machine": times.machine(),
            "books": measured,
            "race": {kind: {side: seconds[side][kind] for side in seconds} for kind in race.TIMED},
            "faults": found,
        }
        (HERE / "facts.json").write_text(lines_of(facts) + "\n", encoding="utf-8")
        print("facts.json has the new numbers. Compare the captions in arrangement.json with them.")

    def film(self):
        files = self.typeset()
        faults.compare(self.count_faults(files), self.facts["faults"])
        self.check_terminals()
        folder = WORK / "sheets"
        sheets.draw(files, sheets.sheets_of(self.plan, self.facts), folder)
        recorded, _ = self.race()
        scenes = self.scenes()
        sound = tune.make_sound(
            self.source("music"), self.plan, Beats(self.plan["music"]), WORK / "sound.wav"
        )
        look = self.options.small or self.options.rate not in (None, self.plan["rate"])
        self.plan["rate"] = self.options.rate or self.plan["rate"]
        half = 2 if self.options.small else 1
        self.plan["size"] = [side // half for side in self.plan["frame"]]
        film = WORK.parent / f"presswork-typst-comparison{'-look' if look else ''}.mp4"
        parts = (self.facts, folder, recorded, scenes)
        render.render(self.plan, parts, sound, film, self.options.jobs)
        sound.unlink()
        return film


def citations_in(book):
    chapters = sorted((book / "chapters").glob("*.typ"))
    return sum(len(re.findall(r"@ref\d", file.read_text(encoding="utf-8"))) for file in chapters)


def lines_of(value, indent=""):
    """Writes JSON with one line for each group of numbers."""
    if isinstance(value, dict) and any(isinstance(one, dict) for one in value.values()):
        more = indent + "  "
        inner = (f"{more}{json.dumps(key)}: {lines_of(one, more)}" for key, one in value.items())
        return "{\n" + ",\n".join(inner) + f"\n{indent}}}"
    return json.dumps(value, ensure_ascii=False)


def run(options):
    started = time.monotonic()
    build.check_tools()
    if not options.race:
        race.check_computer()
    WORK.mkdir(parents=True, exist_ok=True)
    maker = Maker(options)
    maker.prepare_programs()
    if options.measure:
        maker.measure()
        return
    film = maker.film()
    report = render.examine(maker.plan, film)
    text = "\n".join(report.lines) + "\n"
    film.with_suffix(".txt").write_text(text, encoding="utf-8")
    print(text, end="")
    print(f"{film}: {film.stat().st_size / 1e6:.1f} MB in {time.monotonic() - started:.0f} s")
    if not report.good:
        raise FilmError("A check of the film failed.")
    shutil.rmtree(WORK / "sheets")


if __name__ == "__main__":
    try:
        run(read_options())
    except FilmError as fault:
        sys.exit(str(fault))
    except subprocess.CalledProcessError as fault:
        sys.exit(f"{fault.cmd[0]} stopped with the code {fault.returncode}.")
