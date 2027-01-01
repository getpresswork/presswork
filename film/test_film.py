import copy
import json
import tempfile
import unittest
import wave
from pathlib import Path
from unittest import mock

import numpy as np

from PIL import Image

import build
import check
import moves
import pages
import plan as plans
import sound
import window

CLICK = 200


def click_track(file, seconds, times):
    """Writes a sound with a short click at each time."""
    track = np.zeros(seconds * sound.HERTZ, np.int16)
    for time in times:
        start = round(time * sound.HERTZ)
        track[start : start + CLICK] = 20_000 * np.resize([1, 1, 1, -1, -1, -1], CLICK)
    with wave.open(str(file), "wb") as opened:
        opened.setnchannels(1)
        opened.setsampwidth(2)
        opened.setframerate(sound.HERTZ)
        opened.writeframes(track.tobytes())


class Folder(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.folder = Path(folder.name)


class MusicTest(Folder):
    def setUp(self):
        super().setUp()
        self.local = self.folder / "local"
        self.local.mkdir()
        self.copy = self.local / "copy.mp3"
        self.copy.write_bytes(b"music")
        self.music = {
            "source": "https://127.0.0.1:1/a.mp3",
            "sha256": sound.digest_of(self.copy),
        }

    def test_a_local_copy_with_the_correct_digest_is_the_music(self):
        self.assertEqual(sound.get_music(self.music, self.folder, self.local), self.copy)

    def test_a_folder_without_the_correct_digest_stops_the_film(self):
        self.copy.write_bytes(b"noise")

        for folder in (self.local, self.folder / "none"):
            with self.assertRaisesRegex(sound.FilmError, "has no file with the digest"):
                sound.get_music(self.music, self.folder, folder)

    def test_a_download_that_fails_tells_about_the_local_copy(self):
        with (
            mock.patch("urllib.request.urlopen", side_effect=OSError("no network")),
            self.assertRaisesRegex(sound.FilmError, "no network(.|\n)*--music FOLDER"),
        ):
            sound.get_music(self.music, self.folder)

    def test_a_download_with_a_wrong_digest_does_not_stay_on_the_disk(self):
        folder = self.folder / "music"
        wrong = mock.patch("sound.download", side_effect=lambda _, file: file.write_bytes(b"x"))

        with wrong, self.assertRaisesRegex(sound.FilmError, "https://127.0.0.1:1/a.mp3 is wrong"):
            sound.get_music(self.music, folder)

        self.assertEqual(list(folder.iterdir()), [])

    def test_a_correct_download_occurs_one_time(self):
        right = mock.patch("sound.download", side_effect=lambda _, file: file.write_bytes(b"music"))

        with right as download:
            first = sound.get_music(self.music, self.folder)
            second = sound.get_music(self.music, self.folder)

        self.assertEqual(first, second)
        download.assert_called_once()

    def test_an_address_without_https_stops_the_film(self):
        with self.assertRaisesRegex(sound.FilmError, "https"):
            sound.download("http://127.0.0.1:1/a.mp3", self.copy)


class CutTest(Folder):
    def test_a_part_of_the_sound_has_its_length(self):
        whole, part = self.folder / "whole.wav", self.folder / "part.wav"
        click_track(whole, 3, [1.0])

        sound.cut_sound(whole, 0.5, 1.75, part)

        with wave.open(str(part), "rb") as opened:
            self.assertEqual(opened.getnframes(), round(1.25 * sound.HERTZ))


class PlanTest(unittest.TestCase):
    def setUp(self):
        self.plan = copy.deepcopy(plans.read_plan())

    def wrong(self, words):
        return self.assertRaisesRegex(sound.FilmError, words)

    def clip(self, name):
        return next(clip for clip, *_ in plans.scenes_of(self.plan) if clip["scene"] == name)

    def test_the_parts_follow_each_other_to_the_end_of_the_film(self):
        plans.check_plan(self.plan)

        parts = plans.parts_of(self.plan)
        self.assertEqual([end for *_, end in parts[:-1]], [start for _, start, _ in parts[1:]])
        self.assertEqual(parts[-1][2], self.plan["length"])

    def test_a_part_starts_at_the_picture_nearest_to_its_time(self):
        self.plan["rate"] = 30

        times = [plans.picture_at(self.plan, time) for time in (0, 1016, 1017)]
        self.assertEqual(times, [0, 30, 31])

    def test_a_clip_can_start_after_its_screen(self):
        screen = next(one for one in self.plan["rush"] if one["form"] == "quad")

        found = [
            start for clip, _, start, _ in plans.scenes_of(self.plan) if clip in screen["clips"]
        ]
        delays = [clip.get("delay", 0) for clip in screen["clips"]]
        self.assertGreater(max(delays), 0)
        self.assertEqual([start - screen["start"] for start in found], delays)

    def test_the_first_shot_starts_with_the_film(self):
        self.plan["shots"][0]["start"] = 5

        with self.wrong("start at 0"):
            plans.check_plan(self.plan)

    def test_each_caption_has_four_seconds(self):
        self.plan["shots"][1]["start"] = self.plan["shots"][2]["start"] - 3999

        with self.wrong("together has less than 4.0 s"):
            plans.check_plan(self.plan)

    def test_each_function_of_the_fast_part_has_time(self):
        self.plan["rush"][-1]["clips"][3]["delay"] = 4000

        with self.wrong("barcode has less than 1.2 s"):
            plans.check_plan(self.plan)

    def test_the_camera_does_one_move_at_a_time(self):
        self.plan["shots"][0]["camera"] = [[0, 900, 600, 296, 1.2], [800, 900, 600, 296, 1.4]]

        with self.wrong("two moves at 800 ms"):
            plans.check_plan(self.plan)

    def test_a_scene_occurs_one_time(self):
        self.clip("tables")["scene"] = "images"

        with self.wrong("only one time"):
            plans.check_plan(self.plan)

    def test_the_words_in_a_part_of_the_window_are_large(self):
        self.clip("chat")["view"][2] = 540

        with self.wrong("letters of chat have only 20.0 pixels"):
            plans.check_plan(self.plan)

    def test_a_part_does_not_go_out_of_the_window(self):
        self.clip("doi")["pan"][2] = 200

        with self.wrong("part of doi is not in the window"):
            plans.check_plan(self.plan)

    def test_the_wall_has_different_scenes_of_the_film(self):
        for name in ("ink", self.plan["wall"]["scenes"][1]):
            self.plan["wall"]["scenes"][0] = name

            with self.subTest(name), self.wrong("The wall must have different scenes"):
                plans.check_plan(self.plan)

    def test_a_part_of_the_window_goes_to_its_second_place(self):
        clip = {"view": [100, 100, 200], "pan": [500, 400, 300, 150, 100]}
        plan = {"forms": {"pair": {"panel": [880, 440]}}}

        found = [plans.view_in(plan, "pair", clip, time) for time in (500, 700, 900)]
        self.assertEqual(found, [(100, 100, 200, 100), (200, 125, 150, 75), (300, 150, 100, 50)])


class MovesTest(unittest.TestCase):
    def test_the_camera_stands_at_the_end_of_each_move(self):
        way = [(100, 200, (300.0, 200.0, 2.0)), (500, 0, (900.0, 400.0, 1.5))]

        self.assertEqual(moves.camera_at(way, 99), moves.WIDE)
        self.assertEqual(moves.camera_at(way, 300), (300, 200, 2))
        self.assertEqual(moves.camera_at(way, 499), (300, 200, 2))
        self.assertEqual(moves.camera_at(way, 500), (900, 400, 1.5))

    def test_the_camera_goes_back_on_a_long_way(self):
        near, far = (200.0, 300.0, 3.0), (1000.0, 300.0, 3.0)

        self.assertAlmostEqual(moves.between(near, far, 0.5)[0], 600)
        self.assertLess(moves.between(near, far, 0.5)[2], 2)
        self.assertAlmostEqual(moves.between(near, near, 0.5)[2], 3)

    def test_a_clip_stands_still_before_and_after_its_move(self):
        clip = {"from": [600, 296, 1.0], "to": [900, 300, 3.0], "move": [500, 400]}

        found = [moves.view_of(clip, time) for time in (0, 500, 900, 2000)]
        self.assertEqual(found, [(600, 296, 1)] * 2 + [(900, 300, 3)] * 2)

    def test_a_long_rest_has_a_time_in_its_middle(self):
        way = [(1000, 200, None), (1500, 200, None), (9000, 200, None)]

        self.assertEqual(moves.rests_of(way, 0, 4000), [500, 2850])


class SceneTest(Folder):
    def test_the_pointer_comes_and_goes_slowly(self):
        place = {"x": 5, "y": 6, "held": False}
        shown = [None, *[place] * 3, *[None] * 3]
        track = {"rate": 10, "pictures": [{"file": 1, "pointer": pointer} for pointer in shown]}
        (self.folder / "track.json").write_text(json.dumps(track), encoding="utf-8")

        scene = window.Scene(self.folder, 3)

        found = [scene.pointer(100 * number) for number in range(len(shown))]
        soft = (5, 6, 0.5)
        self.assertEqual(found, [None, soft, (5, 6, 1), (5, 6, 1), soft, None, None])

    def test_the_pages_can_move_by_a_part_of_a_unit(self):
        shown = np.zeros((40, 40, 3), np.uint8)
        shown[20:], shown[:, :10] = 200, 90
        Image.fromarray(shown).save(self.folder / "00001.png")
        pictures = [{"file": 1, "pointer": None, "rest": rest} for rest in (0, 1 / 3)]
        track = {"rate": 10, "area": [10.0, 5.0, 40.0, 35.0], "pictures": pictures}
        (self.folder / "track.json").write_text(json.dumps(track), encoding="utf-8")
        scene = window.Scene(self.folder, 3)

        still, moved = (np.asarray(scene.picture(time))[..., 0] for time in (0, 100))

        self.assertTrue((still == shown[..., 0]).all())
        self.assertEqual(moved[17:22, 30].tolist(), [0, 0, 200, 200, 200])
        self.assertTrue((moved[:, :10] == 90).all())


class PagesTest(unittest.TestCase):
    def setUp(self):
        self.canvas = np.zeros((120, 200, 3), np.float32)
        self.cover = np.zeros((120, 200), np.float32)

    def test_a_flat_page_has_its_own_size_and_place(self):
        page = Image.new("RGB", (60, 80), "#ffffff")

        pages.put_page(self.canvas, self.cover, page, (100, 60, 1), 0)

        self.assertAlmostEqual(self.cover.sum(), 60 * 80, delta=1)
        self.assertAlmostEqual(self.canvas[60, 100, 0], 255, delta=0.1)
        self.assertEqual(self.cover[60, 69], 0)

    def test_a_turned_leaf_shows_its_other_side_on_the_left(self):
        colors = ("#ff0000", "#00ff00", "#0000ff", "#ffffff")
        sheets = [Image.new("RGB", (60, 80), color) for color in colors]

        for share, left in ((0, 0), (1, 2)):
            pages.put_spread(self.canvas, self.cover, sheets, share, (100, 60, 1), 0, 0)
            self.assertEqual(self.canvas[60, 60].argmax(), left)


class CheckTest(Folder):
    def plan(self, starts):
        return {
            "rate": 60,
            "length": 3000,
            "shots": [{"scene": "a", "start": starts[0]}],
            "rush": [{"form": "window", "start": starts[1], "clips": [{"scene": "b"}]}],
            "wall": {"start": starts[2]},
            "end": {"start": 2500},
        }

    def beats(self, clicks):
        file, report = self.folder / "clicks.wav", check.Report()
        click_track(file, 3, clicks)
        check.check_beats(self.plan([0, 1000, 2000]), file, report)
        return report

    def test_a_shot_that_starts_with_a_note_is_correct(self):
        self.assertTrue(self.beats([1.0, 2.0, 2.5]).good)

    def test_a_shot_that_starts_before_its_note_is_wrong(self):
        report = self.beats([1.0, 2.05, 2.5])

        self.assertFalse(report.good)
        self.assertEqual([line[:7] for line in report.lines], ["Correct", "WRONG  ", "Correct"])

    def steps(self, scrolled):
        report = check.Report()
        pictures = [{"pointer": None, "scrolled": top} for top in scrolled]
        check.check_steps({"rate": 60}, "a", {"pictures": pictures}, report)
        return report

    def click(self, at, camera, place=(600, 296)):
        """Does the check of a click in a shot of four seconds."""
        plan = plans.read_plan() | {"length": 9000, "rush": []}
        plan["shots"] = [{"scene": "a", "start": 0, "camera": camera}]
        plan |= {"wall": {"start": 4000}, "end": {"start": 6000}}
        pointer = {"x": place[0], "y": place[1], "held": False}
        shown = [{"pointer": pointer | {"held": time >= at}} for time in range(0, 4000, 50)]
        report = check.Report()
        check.check_actions(plan, {"a": {"rate": 20, "pictures": shown}}, report)
        return report

    def test_a_click_while_the_camera_goes_is_wrong(self):
        camera = [[1000, 800, 600, 296, 2.0]]

        self.assertTrue(self.click(900, camera).good)
        self.assertTrue(self.click(2100, camera).good)
        report = self.click(1500, camera)
        self.assertFalse(report.good)
        self.assertRegex(report.lines[0], "a at 1.5 s: .* pixels each second")

    def test_a_click_at_the_edge_of_the_picture_is_wrong(self):
        report = self.click(2100, [[1000, 800, 600, 296, 2.0]], (290, 296))

        self.assertRegex(report.lines[0], "a at 2.1 s: the click is at the edge")

    def test_a_soft_scroll_is_correct(self):
        self.assertTrue(self.steps([0, 1, 4, 11, 21, 31, 38, 41, 42]).good)

    def test_a_scroll_in_one_picture_is_a_jump(self):
        report = self.steps([0, 1, 4, 11, 81, 88, 91])

        self.assertFalse(report.good)
        self.assertIn("jumps at the pictures [5]", report.lines[1])

    def test_a_picture_that_shows_for_one_moment_is_a_flash(self):
        still = np.full((40, 40), 100, np.int16)
        other, small = still.copy(), still.copy()
        other[:20] = 0
        small[:2] = 0

        self.assertTrue(check.is_flash(still, other, still))
        self.assertFalse(check.is_flash(still, other, other))
        self.assertFalse(check.is_flash(still, small, still))

    def test_light_that_changes_three_times_in_one_second_is_too_fast(self):
        dark, light = [60] * 15, [200] * 15

        self.assertEqual(check.hard_changes([*light, *dark, *light, *dark, *dark], 60), 3)
        self.assertEqual(check.hard_changes([*light * 4, *dark * 4], 60), 1)
        self.assertEqual(check.hard_changes([100, 105, 110, 105, 100], 60), 0)

    def test_an_edge_of_the_frame_must_not_go_through_words(self):
        plan = plans.read_plan()
        picture = np.full((1776, 3600), 255, np.int16)
        picture[600:900:12, 300:600:8] = 0

        for view, sides in (((600, 296, 1), []), ((440, 296, 2), ["left"]), ((472, 296, 2), [])):
            edges = check.edges_of(plan, view)
            self.assertEqual(check.cut_sides(plan, picture, edges), sides)

    def test_only_a_clear_difference_is_movement(self):
        still = np.full((4, 4), 100, np.int16)
        noise, moved = still + check.CHANGED, still.copy()
        moved[0] = 0

        self.assertEqual([check.changed(still, other) for other in (noise, moved)], [0, 4])

    def test_a_picture_that_stands_still_for_too_long_is_a_fault(self):
        plan = {"rate": 2, "size": [4, 10], "frame": [4, 10], "caption": {"floor": 8}}
        still = np.full((10, 4), 100, np.int16)
        moved, caption = still + 1, still.copy()
        caption[9] = 0

        for shown, good in (([still, caption, moved, still], True), ([still, caption] * 3, False)):
            rests, report = check.Rests(plan, {"a": 0}), check.Report()
            for number, picture in enumerate(shown):
                rests.see(number, picture)
            rests.report(plan["rate"], report)
            self.assertEqual(report.good, good, report.lines)


class BuildTest(unittest.TestCase):
    def test_only_one_version_of_ffmpeg_makes_the_film(self):
        build.check_tools("ffmpeg version 6.1.1-3ubuntu5 Copyright")

        with self.assertRaisesRegex(sound.FilmError, "needs ffmpeg 6.1.1, .* has 7.1"):
            build.check_tools("ffmpeg version 7.1 Copyright")

    def test_the_rate_has_a_limit(self):
        self.assertEqual(build.read_options(["--rate", "2"]).rate, 2)
        with mock.patch("sys.stderr"), self.assertRaises(SystemExit):
            build.read_options(["--rate", "61"])

    def test_one_shot_is_a_part_of_the_film(self):
        plan = plans.read_plan()

        self.assertEqual(len(build.choose(plan, None)), len(plans.parts_of(plan)))
        self.assertEqual(list(build.choose(plan, "together")), [1])
        self.assertEqual(build.choose(plan, "doi"), build.choose(plan, "import"))
        with self.assertRaisesRegex(sound.FilmError, "no shot ink. It has: write, "):
            build.choose(plan, "ink")

    def test_a_part_needs_the_scenes_that_it_shows(self):
        plan = plans.read_plan()
        every = [scene["scene"] for scene, *_ in plans.scenes_of(plan)]

        def needed(scene):
            return build.scenes_for(plan, build.choose(plan, scene))

        self.assertEqual(needed("together"), ["together"])
        self.assertEqual(needed("tables"), ["changed", "book", "tables", "equations"])
        self.assertLessEqual(set(plan["wall"]["scenes"]), set(needed("wall")))
        self.assertEqual(needed(None), every)


if __name__ == "__main__":
    unittest.main()
