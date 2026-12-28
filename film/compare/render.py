"""Draws the film, joins it with its sound, and examines the result."""

import itertools
import subprocess
from multiprocessing import Pool

from arrangement import Beats
from build import encoder
from check import Report, check_metadata, probe
from shots import Film
from sound import HERTZ, FilmError, loudness_of

BATCH = 64
CHUNK = 8
LOUDNESS_LIMIT = 0.5
PEAK_LIMIT = -1.0
LENGTH_LIMIT = 0.03


class Drawer:
    """Keeps the film in each process that draws."""

    film = None
    rate = 0

    @classmethod
    def start(cls, rate, *parts):
        cls.film, cls.rate = Film(*parts), rate

    @classmethod
    def draw(cls, number):
        return cls.film.frame(number / cls.rate).tobytes()


def pictures_of(plan):
    """Gives the number of pictures in the film."""
    return int(Beats(plan["music"]).at(plan["end"]) * plan["rate"])


def render(plan, parts, sound, film, jobs=None):
    """Draws the pictures in their order and sends them to ffmpeg."""
    count = pictures_of(plan)
    command = encoder(plan, sound, count / plan["rate"], film)
    with (
        Pool(jobs, initializer=Drawer.start, initargs=(plan["rate"], plan, *parts)) as pool,
        subprocess.Popen(command, stdin=subprocess.PIPE) as process,
    ):
        try:
            for batch in itertools.batched(range(count), BATCH):
                for picture in pool.map(Drawer.draw, batch, chunksize=CHUNK):
                    process.stdin.write(picture)
            process.stdin.close()
        except BrokenPipeError as fault:
            raise FilmError("ffmpeg stopped before the last picture.") from fault
        if process.wait() != 0:
            raise FilmError("ffmpeg did not write the film.")


def examine(plan, film):
    """Gives a report on the form, the sound, and the data of the finished film."""
    report = Report()
    told = probe(film)
    kinds = [(stream["codec_type"], stream["codec_name"]) for stream in told["streams"]]
    report.add("streams", kinds, kinds == [("video", "h264"), ("audio", "aac")])
    if not report.good:
        return report
    video, audio = told["streams"]
    size, rate = [video["width"], video["height"]], video["avg_frame_rate"]
    report.add("size", size, size == plan["size"])
    report.add("picture rate", rate, rate == f"{plan['rate']}/1")
    pictures, expected = int(video["nb_read_frames"]), pictures_of(plan)
    report.add("pictures", pictures, pictures == expected)
    for name, part in (("picture", video), ("sound", audio), ("film", told["format"])):
        length = float(part["duration"])
        good = abs(length - expected / plan["rate"]) < LENGTH_LIMIT
        report.add(f"length of the {name}", f"{length:.3f} s", good)
    form = [int(audio["sample_rate"]), audio["channels"]]
    report.add("sound", form, form == [HERTZ, 2])
    loudness, peak = loudness_of(film)
    good = abs(loudness - plan["music"]["loudness"]) <= LOUDNESS_LIMIT
    report.add("loudness", f"{loudness:.1f} LUFS", good)
    report.add("true peak", f"{peak:.1f} dB", peak <= PEAK_LIMIT)
    check_metadata(film, report)
    return report
