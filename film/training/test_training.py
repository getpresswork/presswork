import json
import tempfile
import unittest
from pathlib import Path

import numpy as np
from PIL import Image

import training
from lesson import (
    Lesson,
    caption_of,
    edges_of,
    in_window,
    parts_in,
    plain,
    shown_part,
    side_of,
    view_for,
    with_clicks,
    without_cut_words,
)
from moves import WIDE
from sound import FilmError

BUTTON = [40.0, 300.0, 140.0, 330.0]


def places(command, option):
    return [place for place, word in enumerate(command) if word == option]


class CaptionTest(unittest.TestCase):
    def test_a_caption_has_names_and_keys(self):
        words = "Push [Ctrl+S], or click **Save**."

        self.assertEqual(
            parts_in(words),
            [
                ("font", "Push "),
                ("key", "Ctrl+S"),
                ("font", ", or click "),
                ("strong", "Save"),
                ("font", "."),
            ],
        )
        self.assertEqual(plain(words), "Push Ctrl+S, or click Save.")

    def test_a_key_has_a_light_cap(self):
        style = training.read_series()["caption"]

        picture, mask = caption_of(style, "[A]")

        middle = (20, picture.height // 2)
        self.assertEqual(picture.getpixel(middle), (255, 255, 255))
        self.assertEqual(mask.getpixel(middle), 255)
        self.assertEqual(mask.getpixel((mask.width // 2, 0)), 0)


class CameraTest(unittest.TestCase):
    def setUp(self):
        self.plan = training.read_series()

    def test_without_a_thing_the_camera_shows_the_window(self):
        self.assertEqual(view_for(self.plan, None), WIDE)

    def test_the_camera_shows_all_of_a_thing_and_only_the_window(self):
        for area in (BUTTON, [0, 0, 700, 380], [1100, 500, 1200, 592]):
            view = view_for(self.plan, area)
            edges = edges_of(self.plan, view)

            self.assertEqual(shown_part(self.plan, view, area), area)
            self.assertLessEqual(view[2], self.plan["camera"]["nearest"])
            if view[2] > 1.1:
                self.assertGreaterEqual(min(edges[:2]), -0.01)
                self.assertLessEqual(edges[2], 1200.01)
                self.assertLessEqual(edges[3], 592.01)

    def test_the_camera_moves_away_from_words_at_its_edge(self):
        fine = self.plan["window"]["scale"]
        picture = np.full((592 * fine, 1200 * fine), 250, np.int16)
        view = in_window(self.plan, (300, 296, 2.0))
        edge = round(edges_of(self.plan, view)[2] * fine)
        for line in range(200, 1500, 24):
            picture[line : line + 9, edge - 12 : edge + 12 : 6] = 20

        moved = without_cut_words(self.plan, view, BUTTON, [picture])

        self.assertNotEqual(moved, view)
        self.assertEqual(shown_part(self.plan, moved, BUTTON), BUTTON)

    def test_the_camera_shows_the_place_of_a_click(self):
        below, view = (90, 480), view_for(self.plan, BUTTON)

        area = with_clicks(self.plan, view, BUTTON, [below])

        larger = edges_of(self.plan, view_for(self.plan, area))
        self.assertTrue(side_of(edges_of(self.plan, view), below))
        self.assertFalse(side_of(larger, below))
        self.assertEqual(with_clicks(self.plan, view, BUTTON, [(90, 315)]), BUTTON)
        self.assertIsNone(with_clicks(self.plan, WIDE, None, [below]))

    def test_of_a_high_part_the_camera_shows_the_top_with_large_text(self):
        high = [330, 50, 800, 580]

        view = view_for(self.plan, high)

        part = shown_part(self.plan, view, high)
        self.assertGreaterEqual(view[2], self.plan["camera"]["near"])
        self.assertEqual(part[:3], high[:3])
        self.assertLess(part[3], high[3])

    def test_only_a_view_of_a_part_has_an_edge(self):
        pointer = {"x": 1180, "y": 510, "held": True}
        track = {"rate": 30, "pictures": [{"file": 1, "pointer": pointer}]}

        faults = [
            training.faults_at_the_actions(self.plan | {"moves": [[-9000, 0, view]]}, track)
            for view in (WIDE, (670, 300, 1.2))
        ]

        self.assertEqual(faults, [[], ["the click at 0.0 s is at the edge"]])


class SeriesTest(unittest.TestCase):
    def test_a_name_chooses_one_video(self):
        series = {"videos": [{"name": "start"}, {"name": "write"}]}

        self.assertEqual(training.choose(series, ["write"]), [{"name": "write"}])
        self.assertEqual(training.choose(series, []), series["videos"])
        with self.assertRaisesRegex(FilmError, "no video ink. It has: start, write."):
            training.choose(series, ["ink"])

    def test_each_video_has_the_length_of_the_series(self):
        series = training.read_series()

        self.assertEqual(series["length"], 60_000)
        self.assertEqual(series["size"], [1920, 1080])
        self.assertEqual(len({video["name"] for video in series["videos"]}), len(series["videos"]))

    def test_a_video_has_no_sound(self):
        command = training.build.encoder(training.read_series(), None, 60, "start.mp4")

        self.assertEqual([command[place + 1] for place in places(command, "-map")], ["0:v"])
        self.assertNotIn("-c:a", command)


class DrawTest(unittest.TestCase):
    def test_a_picture_has_the_window_and_the_caption(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        scenes = Path(folder.name)
        (scenes / "start").mkdir()
        window = Image.new("RGB", (3600, 1776), "#40a060")
        window.save(scenes / "start" / "00001.png")
        pointer = {"x": 600, "y": 200, "held": False}
        track = {"rate": 30, "pictures": [{"file": 1, "pointer": pointer}]}
        (scenes / "start" / "track.json").write_text(json.dumps(track), encoding="utf-8")
        plan = training.read_series() | {"name": "start", "moves": []}
        plan["captions"] = [[0, "**Start a book**"]]

        frame = np.asarray(Lesson(plan, scenes).frame(0))

        self.assertEqual(frame.shape, (1080, 1920, 3))
        self.assertEqual(frame[700, 400].tolist(), [0x40, 0xA0, 0x60])
        self.assertLess(frame[985:1055, 700:1220].min(), 60)


if __name__ == "__main__":
    unittest.main()
