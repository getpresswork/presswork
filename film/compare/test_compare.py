import copy
import io
import json
import subprocess
import tarfile
import tempfile
import unittest
from itertools import pairwise
from pathlib import Path
from unittest import mock

import numpy as np
import pymupdf
from PIL import Image

import compare
import arrangement
import books
import boards
import canvas
import faults
import gibbon
import handbook
import programs
import race
import render
import sheets
import shots
import sources
import terminals
import times
import tune
from sound import FilmError, digest_of

PAGE = (360, 540)
GIBBON = """<h1>Contents</h1>
<h2><a name="chap01.1"></a>Chapter I: The Empire.—Part I.</h2>
<p class="letter">The Heading</p>
<p>In the <i>second</i> century
<a href="#linknote-101" name="linknoteref-101">101</a>
the Empire # was large.<a href="#linknote-101">101</a></p>
<p><a
name="linknote-101">101</a> </p>
<p class="foot">101 (<a href="#linknoteref-101">return</a>)<br /> [ Dion, l. liv. ]</p>
<h2>Chapter I: The Empire.—Part II.</h2>
<p>The end.</p>
*** END OF THE PROJECT GUTENBERG EBOOK"""
SENTENCES = [
    ["returns", "another", "element", "without", "changes", "and", "without", "another", "copy"],
    ["another", "element", "returns", "without", "another", "element", "and", "changes", "values"],
] * 3


class Folder(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)

    def pdf(self, *pages):
        """Writes a PDF file. A line has its place, its size, and its words."""
        document = pymupdf.open()
        for lines in pages:
            page = document.new_page(width=PAGE[0], height=PAGE[1])
            for left, base, size, words in lines:
                page.insert_text((left, base), words, fontsize=size)
        file = self.folder / "pages.pdf"
        document.save(file)
        return file


class SourceTest(Folder):
    def setUp(self):
        super().setUp()
        self.original = self.folder / "original.txt"
        self.original.write_text("words")
        source = sources.Source(self.original.as_uri(), digest_of(self.original))
        self.use(source)

    def use(self, source):
        patched = mock.patch.dict(sources.SOURCES, {"words": source})
        patched.start()
        self.addCleanup(patched.stop)

    def test_downloads_a_file_one_time(self):
        file = sources.get("words", self.folder / "work")
        self.assertEqual(file.read_text(), "words")
        self.original.unlink()
        self.assertEqual(sources.get("words", self.folder / "work"), file)

    def test_finds_a_local_copy_by_its_digest(self):
        local = self.folder / "local"
        local.mkdir()
        (local / "a").write_text("different")
        (local / "b").write_text("words")
        self.assertEqual(sources.get("words", self.folder / "work", local), local / "b")

    def test_a_wrong_digest_stops_the_work(self):
        self.use(sources.Source(self.original.as_uri(), "0" * 64))
        with self.assertRaisesRegex(FilmError, "digest"):
            sources.get("words", self.folder / "work")
        self.assertEqual(list((self.folder / "work" / "words").iterdir()), [])

    def test_tells_the_address_if_the_download_fails(self):
        self.original.unlink()
        with self.assertRaisesRegex(FilmError, "original.txt"):
            sources.get("words", self.folder / "work")

    def test_takes_only_the_program_from_the_archive(self):
        archive = self.folder / "typst.tar.xz"
        with tarfile.open(archive, "w:xz") as opened:
            for name, content in (("typst-x/README.md", b"text"), ("typst-x/typst", b"program")):
                member = tarfile.TarInfo(name)
                member.size = len(content)
                opened.addfile(member, io.BytesIO(content))
        program = sources.unpack_typst(archive, self.folder / "typst")
        self.assertEqual(program.read_bytes(), b"program")
        self.assertTrue(program.stat().st_mode & 0o100)
        self.assertEqual(list(program.parent.iterdir()), [program])


class GibbonTest(unittest.TestCase):
    def test_puts_each_footnote_at_its_first_number(self):
        [(title, paragraphs)] = gibbon.chapters_of(GIBBON)
        self.assertEqual(title, "The Empire")
        heading, text, end = paragraphs
        self.assertEqual(heading, "== The Heading")
        self.assertIn("#emph[second] century#footnote[Dion, l. liv.] the Empire \\# was", text)
        self.assertTrue(text.endswith("large."))
        self.assertEqual(end, "The end.")


class HandbookTest(Folder):
    def test_takes_sentences_from_the_documentation(self):
        code = '"""Too short. This sentence has more than six words in it."""\nx = "no text"\n'
        found = handbook.sentences_of(code)
        self.assertEqual(found, ["this sentence has more than six words in it".split()])

    def test_each_word_follows_a_word_of_a_real_sentence(self):
        words = handbook.Words(SENTENCES, handbook.Random(1)).sentence(12)
        pairs = {pair for sentence in SENTENCES for pair in pairwise(sentence)}
        first = {sentence[0] for sentence in SENTENCES}
        for one, following in pairwise(words):
            self.assertTrue((one, following) in pairs or following in first)

    def test_makes_the_same_book_in_each_run(self):
        read = []
        with mock.patch.multiple(handbook, SECTIONS=1, PHOTOS=1, CHARTS=2, TABLES=2):
            for name in ("one", "two"):
                folder = self.folder / name
                handbook.Handbook(SENTENCES, chapters=1, works=5).write(folder)
                files = sorted(file for file in folder.rglob("*") if file.is_file())
                read.append([(str(file.relative_to(folder)), file.read_bytes()) for file in files])
        self.assertEqual(*read)


class BookTest(Folder):
    def test_the_race_starts_with_the_words_of_faraday(self):
        speech = (books.CANDLE / "chapters" / "1-the-flame.typ").read_text(encoding="utf-8")
        labels = [f"Old text {number} @ref{number} @ref{number + 20}." for number in range(20)]
        rest = "\n\n".join(f"{label} {'a' * 900}" for label in labels)
        text = f'#import "x"\n\n= Old title <old>\n\n== Old section <old-1>\n\n{rest}\n'
        changed = books.race_chapter(text, speech)
        self.assertIn("= A Candle: The Flame <ch5>", changed)
        self.assertIn("there is no more door by which", changed)
        for label in labels:
            self.assertEqual(changed.count(label), 1)
        self.assertLess(changed.index("Old text 15"), changed.index("Old text 1 "))

    def test_each_third_sentence_gets_a_citation(self):
        text = "First one. Second one. Third one. Fourth one. Fifth one. Sixth one."
        cited = books.cite(text, iter(["@ref1", "@ref2"]))
        self.assertEqual(
            cited, "First one. Second one @ref1. Third one. Fourth one. Fifth one @ref2. Sixth one."
        )

    def test_only_a_text_that_is_there_one_time_changes(self):
        file = self.folder / "a.typ"
        file.write_text("one two two")
        books.replace(file, ("one", "three"))
        self.assertEqual(file.read_text(), "three two two")
        with self.assertRaises(ValueError):
            books.replace(file, ("two", "four"))

    def test_the_examples_change_the_book_of_the_first_film(self):
        books.make_engravings(self.folder / "engravings")
        main = (self.folder / "engravings" / "main.typ").read_text(encoding="utf-8")
        self.assertIn("[Engravings]", main)
        books.make_title_note(self.folder / "note")
        chapter = self.folder / "note" / "chapters" / "platinum.typ"
        self.assertIn("= On Platinum#footnote[Delivered before", chapter.read_text("utf-8"))

    def test_the_film_shows_the_project_file_of_the_printer(self):
        plan, _ = arrangement.read_arrangement()
        shot = next(shot for shot in plan["shots"] if shot["kind"] == "terminals")
        shown = terminals.commands_in(shot["patched"])[0][1]
        self.assertIn(shown, " ".join(books.PRINTER.split()))


class ProgramTest(Folder):
    def test_each_patch_for_speed_exists(self):
        patches = programs.ROOT / "third-party" / "typst" / "patches"
        missing = [name for name in programs.SPEED_PATCHES if not (patches / name).is_file()]
        self.assertEqual(missing, [])

    def test_a_missing_program_stops_the_command(self):
        with self.assertRaisesRegex(FilmError, "presswork-official is missing"):
            programs.programs_in(self.folder, self.folder / "typst")


class SheetTest(Folder):
    def test_joins_the_parts_of_a_line(self):
        file = self.pdf([(40, 100, 11, "The text"), (120, 100, 11, "of a line"), (40, 97, 6, "1")])
        [line] = sheets.lines_of(pymupdf.open(file)[0])
        self.assertEqual((line.left, line.size), (40, 11))
        self.assertGreater(line.right, 150)

    def test_draws_a_page_and_writes_its_lines(self):
        file = self.pdf([(40, 50 + 15 * number, 11, "Words") for number in range(6)])
        sheets.draw({("official", "book"): file}, {("book", 1, "official")}, self.folder / "out")
        with Image.open(self.folder / "out" / "book-1-official.png") as picture:
            self.assertEqual(picture.size, (PAGE[0] * sheets.SCALE, PAGE[1] * sheets.SCALE))
        places = json.loads((self.folder / "out" / "places.json").read_text())
        self.assertEqual([line[3] for line in places["book-1-official"]], [50, 65, 80, 95])


class FaultTest(Folder):
    def test_counts_the_pages_of_gibbon(self):
        title = [(40, 60, 11, "Title")]
        wide = "A line of text that is as long as all of the lines on this page"
        full = [(40, 60 + 14 * number, 11, wide) for number in range(9)]
        notes = [(40, 400 + 10 * number, 8.5, wide + " and in the notes") for number in range(5)]
        last_line = [(40, 60, 11, "the end."), (56, 74, 11, wide), *full[2:]]
        file = self.pdf(title, title, full, notes, [full[0], *notes], last_line)
        with mock.patch.object(faults, "INDENT", 8):
            found = faults.count_gibbon(file)
        self.assertEqual(found, {"empty": [4], "single": [5], "alone": [6]})

    def test_finds_wrong_page_numbers_in_a_list(self):
        entry = "Fig. {}. A candle \u2060{}"
        listed = [["Fig. 1. A candle \u20602", "Fig. 2. A lamp with a long", "title \u20603"]]
        pages = [*listed, ["Fig. 1. A candle"], ["No figure"], ["Fig. 2. A lamp"]]
        self.assertTrue(faults.in_outline([entry.format(1, 2)]))
        with (
            mock.patch.object(faults.pymupdf, "open", return_value=pages),
            mock.patch.object(faults, "words_of", side_effect=lambda page: page),
        ):
            self.assertEqual(faults.count_engravings("x.pdf"), {"wrong": [2], "all": 2})

    def test_finds_a_title_that_is_alone(self):
        text = [(40, 60 + 14 * number, 11, "Words of Gibbon") for number in range(5)]
        self.assertTrue(faults.stays_alone(self.pdf([*text, (40, 300, 13, "The emperors")])))
        self.assertFalse(faults.stays_alone(self.pdf(text)))

    def test_a_different_count_stops_the_work(self):
        published = arrangement.read("facts")["faults"]
        faults.compare(published, published)
        found = copy.deepcopy(published)
        found["official"]["gibbon"]["empty"].append(100)
        with self.assertRaisesRegex(FilmError, "official, gibbon"):
            faults.compare(found, published)


class ArrangementTest(unittest.TestCase):
    def setUp(self):
        self.plan, self.facts = arrangement.read_arrangement()
        self.beats = arrangement.Beats(self.plan["music"])

    def test_the_words_have_all_their_numbers(self):
        self.assertNotRegex(json.dumps(self.plan, ensure_ascii=False), r"\{[a-z-]+\}")
        table = next(shot for shot in self.plan["shots"] if shot["kind"] == "table")
        self.assertEqual(table["rows"][0][1:], ["37.8 s", "2.6 s"])
        self.assertEqual(table["rows"][2][1:], ["6 of 875", "0"])

    def test_the_shots_and_the_captions_are_in_order(self):
        starts = [shot["start"] for shot in self.plan["shots"]]
        self.assertEqual(starts, sorted(set(starts)))
        self.assertEqual(starts[0], 0)
        for shot, end in zip(self.plan["shots"], arrangement.ends_of(self.plan)):
            captions = shot.get("captions", [])
            for start, last, _ in captions:
                self.assertLessEqual(shot["start"], start)
                self.assertLess(start, last)
                self.assertLessEqual(last, end)
            for (_, last, _), (start, _, _) in pairwise(captions):
                self.assertLessEqual(last, start)

    def test_each_caption_is_in_the_picture_long_enough(self):
        letters = canvas.font(40)
        for shot in self.plan["shots"]:
            for start, last, words in shot.get("captions", []):
                time = (last - start) * self.beats.length
                self.assertGreater(time, 1.6, words)
                for line in words.split("\n"):
                    self.assertLess(letters.getlength(line), canvas.WIDTH - 100, line)

    def test_a_caption_goes_away_before_the_next_one(self):
        shot = {"captions": [[0, 10, "one"], [10, 20, "two"]]}
        change = self.beats.at(10)
        self.assertEqual(arrangement.caption_at(shot, self.beats, change - 0.01), ("", 0))
        self.assertEqual(arrangement.caption_at(shot, self.beats, change - 1), ("one", 1))
        self.assertEqual(arrangement.caption_at(shot, self.beats, change + 1), ("two", 1))

    def test_the_first_shot_starts_before_the_first_beat(self):
        self.assertIs(arrangement.shot_at(self.plan, self.beats, 0), self.plan["shots"][0])

    def test_the_camera_stands_at_the_end_of_a_move(self):
        moves = [[0, 0, 10, 20], [4, 2, 30, 40]]
        view = self.beats.camera(self.beats.at(3), moves)
        self.assertEqual(view, [10, 20])
        view = self.beats.camera(self.beats.at(6), moves)
        for found, expected in zip(view, (30, 40)):
            self.assertAlmostEqual(found, expected)

    def test_gives_times_and_memory_in_a_short_form(self):
        self.assertEqual(arrangement.seconds(0.3205), "0.32 s")
        self.assertEqual(arrangement.seconds(37.8415), "37.8 s")
        self.assertEqual(arrangement.gigabytes(9082), "8.9 GB")


class RaceTest(Folder):
    PLACE = (40, 10, 60, 14)
    PARTS = {"TEXT": (0, 0, 30, 40), "PREVIEW": (30, 0, 70, 40), "STATUS_BAR": (0, 40, 70, 50)}

    def setUp(self):
        super().setUp()
        patched = mock.patch.multiple(race, CARET=5, NEAR=1, **self.PARTS)
        patched.start()
        self.addCleanup(patched.stop)

    def pictures(self, place=PLACE):
        """The caret changes alone, and also at the same time as the page."""
        caret, typed, bar = (8, 5, 9, 9), (4, 20, 25, 24), (3, 42, 20, 45)
        picture = np.zeros((50, 70, 3), np.uint8)
        yield 0, picture
        for moment, *boxes in (
            (1, caret),
            (2.5, typed, bar),
            (3, caret),
            (6.75, caret, place),
            (9.75, bar),
        ):
            picture = picture.copy()
            for left, top, right, bottom in boxes:
                picture[top : bottom + 1, left : right + 1] += 1
            yield moment, picture

    def test_finds_the_four_pictures(self):
        found, seconds = race.choose(self.pictures(), self.PLACE)
        self.assertEqual(set(found), set(race.STATES))
        self.assertEqual(seconds, {"word": 4.25, "ready": 7.25})
        in_text = {name: int(picture[21, 5, 0]) for name, picture in found.items()}
        self.assertEqual(in_text, {"before": 0, "typed": 1, "word": 1, "ready": 1})
        on_page = {name: int(picture[12, 50, 0]) for name, picture in found.items()}
        self.assertEqual(on_page, {"before": 0, "typed": 0, "word": 1, "ready": 1})

    def test_the_word_must_be_at_its_place(self):
        with self.assertRaisesRegex(FilmError, "changed at"):
            race.choose(self.pictures((40, 30, 60, 34)), self.PLACE)

    def test_a_short_recording_stops_the_work(self):
        with self.assertRaisesRegex(FilmError, "ready"):
            race.choose(list(self.pictures())[:5], self.PLACE)

    def test_does_not_wait_without_end(self):
        with self.assertRaisesRegex(FilmError, "The start did not occur"):
            race.wait_for(lambda: None, 0.01, "The start")
        self.assertEqual(race.wait_for(lambda: 3, 1, "The start"), 3)

    def test_does_not_wait_for_an_application_that_stopped(self):
        stopped = mock.Mock(**{"poll.return_value": -9})
        with self.assertRaisesRegex(FilmError, "stopped before this: the first compilation"):
            race.wait_for(lambda: None, 60, "The first compilation", stopped)

    def test_the_race_needs_free_memory(self):
        self.assertGreater(race.free_memory(), 0)
        tools = mock.patch.object(race.shutil, "which", return_value="tool")
        with tools, mock.patch.object(race, "free_memory", side_effect=[12, 9.4]):
            race.check_computer()
            with self.assertRaisesRegex(FilmError, "needs 10 GB of free memory.* 9.4 GB"):
                race.check_computer()


class TerminalTest(Folder):
    SHOT = {
        "official": [
            [0, "ink", "$ typst compile a.typ"],
            [1, "red", "error: a long"],
            [1, "red", "message"],
        ],
        "patched": [[0, "ink", "$ cat a.typ"], [1, "muted", "words"]],
    }

    def programs(self, words):
        typst = self.folder / "typst"
        typst.write_text(f"#!/bin/sh\necho '{words}'\n")
        typst.chmod(0o755)
        (self.folder / "a.typ").write_text("words\n")
        return programs.Programs({}, {}, Path("presswork-cli"), typst)

    def test_joins_the_lines_of_the_output(self):
        self.assertEqual(
            terminals.commands_in(self.SHOT["official"]),
            [("typst compile a.typ", "error: a long message")],
        )

    def test_compares_the_words_with_a_real_run(self):
        terminals.check(self.SHOT, self.programs("error: a long message"), self.folder)
        with self.assertRaisesRegex(FilmError, "typst compile"):
            terminals.check(self.SHOT, self.programs("no error"), self.folder)


class TuneTest(unittest.TestCase):
    MUSIC = {
        "first": 0,
        "per_minute": 60,
        "parts": [[0, 2], [4, 8]],
        "move": 0,
        "joint": 0.01,
        "fade": 0.5,
    }

    def test_the_beat_goes_on_at_the_joint(self):
        samples = np.full((8 * tune.HERTZ, 2), 0.1, np.float32)
        beats = arrangement.Beats(self.MUSIC)
        for beat in range(8):
            samples[beat * tune.HERTZ : beat * tune.HERTZ + 20] = 0.5 + beat / 20
        sound = tune.joined(samples, self.MUSIC, beats, 5)
        self.assertEqual(len(sound), 5 * tune.HERTZ)
        found = [round(float(sound[beat * tune.HERTZ, 0]), 2) for beat in (1, 3, 4)]
        self.assertEqual(found, [0.55, 0.75, 0.8])
        self.assertAlmostEqual(float(sound[-1, 0]), 0)


class TimeTest(unittest.TestCase):
    def test_the_first_word_does_not_count(self):
        run = {"open": 2, "words": [9, 1, 2, 3], "memory": 100, "pages": 5}
        self.assertEqual(times.result_of([run]), {"word": 2, "open": 2, "memory": 100})

    def test_the_two_programs_run_in_turn(self):
        order = []

        def once(program, folder, side):
            order.append(program)
            return {"open": 1, "words": [1, 1], "memory": 1, "pages": 7}

        with mock.patch.object(times, "run_once", once), mock.patch("builtins.print"):
            timers = {"official": "o", "patched": "p"}
            found = times.measure_book(timers, Path("book"), 3)
        self.assertEqual("".join(order), "oppoop")
        self.assertEqual(found["pages"], 7)
        self.assertEqual(found["word"], {"official": 1, "patched": 1})


class CompareTest(Folder):
    def test_reads_the_options(self):
        options = compare.read_options(["--rate", "10", "--small"])
        self.assertEqual((options.rate, options.small, options.measure), (10, True, False))
        with self.assertRaises(SystemExit), mock.patch("sys.stderr", io.StringIO()):
            compare.read_options(["--rate", "90"])
        with self.assertRaises(SystemExit), mock.patch("sys.stderr", io.StringIO()):
            compare.read_options(["--measure", "--race", "folder"])

    def test_writes_the_facts_in_their_form(self):
        text = (compare.HERE / "facts.json").read_text(encoding="utf-8")
        self.assertEqual(compare.lines_of(json.loads(text)) + "\n", text)

    def test_a_missing_program_stops_the_work(self):
        with self.assertRaisesRegex(FilmError, "presswork"):
            programs.programs_in(self.folder, self.folder / "typst")

    def film(self, rate):
        file = self.folder / "film.mp4"
        command = ["ffmpeg", "-nostdin", "-y", "-v", "error"]
        command += ["-f", "lavfi", "-i", f"color=s=64x36:r={rate}:d=1"]
        command += ["-f", "lavfi", "-i", "anoisesrc=r=48000:a=0.5:d=1:seed=1"]
        command += ["-af", "loudnorm=I=-14:TP=-2", "-ar", "48000", "-ac", "2", "-shortest"]
        command += ["-pix_fmt", "yuv420p", "-c:v", "libx264", "-c:a", "aac", str(file)]
        subprocess.run(command, check=True)
        return file

    def test_examines_the_finished_film(self):
        music = {"first": 0, "per_minute": 60, "loudness": -14}
        plan = {"size": [64, 36], "rate": 10, "end": 1, "music": music}
        report = render.examine(plan, self.film(10))
        for name in ("size", "picture rate", "pictures", "sound", "folder names in the file"):
            self.assertRegex("\n".join(report.lines), rf"(?m)^Correct  {name}: ")
        report = render.examine(plan | {"rate": 20}, self.film(10))
        self.assertFalse(report.good)


class ShotTest(Folder):
    def setUp(self):
        super().setUp()
        self.plan, self.facts = arrangement.read_arrangement()
        lines = [[60, 300, 11, 60 + 14 * number] for number in range(4)]
        names = [
            f"{book}-{page}-{side}" for book, page, side in sheets.sheets_of(self.plan, self.facts)
        ]
        self.save(Image.new("RGB", (1464, 2244), "white"), [f"sheets/{name}" for name in names])
        places = json.dumps(dict.fromkeys(names, lines))
        (self.folder / "sheets" / "places.json").write_text(places)
        states = [f"race/{side}-{state}" for side in programs.SIDES for state in race.STATES]
        self.save(Image.new("RGB", race.WINDOW, "white"), states)
        window = Image.new("RGB", [side * boards.SCALE for side in boards.WINDOW], "white")
        for scene in ("space", "guides", "versions"):
            self.save(window, [f"scenes/{scene}/00000"])
            track = {"rate": 20, "pictures": [{"file": 0, "pointer": None}]}
            (self.folder / "scenes" / scene / "track.json").write_text(json.dumps(track))
        folders = [self.folder / name for name in ("sheets", "race", "scenes")]
        self.film = shots.Film(self.plan, self.facts, *folders)

    def save(self, picture, names):
        packed = io.BytesIO()
        picture.save(packed, "png", compress_level=1)
        for name in names:
            file = self.folder / f"{name}.png"
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(packed.getvalue())

    def test_draws_each_shot(self):
        empty = canvas.ground()
        for shot, end in zip(self.plan["shots"], arrangement.ends_of(self.plan)):
            for beat in (shot["start"], end - 2):
                picture = self.film.frame(self.film.beats.at(beat))
                self.assertEqual(picture.size, (canvas.WIDTH, canvas.HEIGHT))
                if beat > shot["start"]:
                    self.assertNotEqual(picture.tobytes(), empty.tobytes(), shot["kind"])

    def test_the_clocks_show_the_measured_times(self):
        edit = self.film.beats.at(5)
        word = self.facts["race"]["word"]
        self.assertEqual(self.film.clock_words("patched", edit + 2), "2.0 s")
        self.assertEqual(self.film.clock_words("patched", edit + 5), f"{word['patched']:.1f} s")
        self.assertEqual(self.film.clock_words("official", edit + 39), "38.9 s")
        self.assertEqual(self.film.clock_words("official", edit + 45), "")
        self.assertEqual(self.film.clock_words("patched", edit - 1), "")

    def test_each_application_shows_the_word_at_its_time(self):
        edit = self.film.beats.at(5)
        states = [self.film.state_at("patched", edit + time) for time in (-1, 0, 4.2, 4.3, 8)]
        self.assertEqual(states, ["before", "typed", "typed", "word", "ready"])
        self.assertEqual(self.film.state_at("official", edit + 8), "typed")


if __name__ == "__main__":
    unittest.main()
