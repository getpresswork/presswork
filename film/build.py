"""Makes the film: scenes, arrangement, music, and checks."""

import argparse
import itertools
import os
import shutil
import subprocess
import sys
import time
from multiprocessing import Pool
from pathlib import Path

from check import check, cuts_in, digests_of
from draw import Film
from plan import check_plan, parts_of, picture_at, read_plan, read_track, scenes_of
from sound import FilmError, cut_sound, get_music, make_sound

ROOT = Path(__file__).resolve().parents[1]
WORK = ROOT / "target" / "film"
FFMPEG = "6.1.1"
BATCH = 64
CHUNK = 8
ENCODER_THREADS = 4
RECORDER_LEVEL = "2"
RECORD = ["cargo", "test", "--package", "presswork", "--locked", "--lib"]


def read_options(arguments=None):
    parser = argparse.ArgumentParser(prog="bash film/make", description=__doc__)
    parser.add_argument("--shot", metavar="SCENE", help="make only this shot")
    parser.add_argument("--rate", type=int, help="pictures for each second, for a fast look")
    parser.add_argument("--small", action="store_true", help="make the pictures half as large")
    parser.add_argument("--twice", action="store_true", help="make the film two times and compare")
    parser.add_argument("--music", metavar="FOLDER", help="use local copies of the music")
    parser.add_argument("--scenes", metavar="FOLDER", help="record the scenes in this folder")
    parser.add_argument("--keep", action="store_true", help="keep the recorded pictures")
    options = parser.parse_args(arguments)
    if options.rate is not None and not 1 <= options.rate <= 60:
        parser.error("the rate must be from 1 to 60")
    return options


def check_tools(told=None):
    """Two versions of ffmpeg can make different films from the same pictures."""
    for tool in ("ffmpeg", "ffprobe", "cargo"):
        if told is None and shutil.which(tool) is None:
            raise FilmError(f"Install {tool}.")
    if told is None:
        told = subprocess.run(["ffmpeg", "-version"], capture_output=True, check=True, text=True)
        told = told.stdout
    version = told.split()[2]
    if version.split("-")[0] != FFMPEG:
        raise FilmError(f"The film needs ffmpeg {FFMPEG}, and this computer has {version}.")


def choose(plan, scene):
    """Gives the positions of the parts to make."""
    parts = parts_of(plan)
    if scene is None:
        return range(len(parts))
    names = [name.split("+") for name, _, _ in parts]
    for position, scenes in enumerate(names):
        if scene in scenes:
            return range(position, position + 1)
    names = ", ".join(name for scenes in names for name in scenes)
    raise FilmError(f"film.json has no shot {scene}. It has: {names}.")


def scenes_for(plan, chosen):
    """Gives the scenes that the parts show. The fast part can also show its neighbours,
    and the wall shows scenes from the complete film."""
    first, last, shots = chosen[0], chosen[-1], len(plan["shots"])
    before, after = (2, 1) if last >= shots else (0, 0)
    wall = plan["wall"]["scenes"] if last >= shots + len(plan["rush"]) else []
    return [
        scene["scene"]
        for scene, position, _, _ in scenes_of(plan)
        if first - before <= position <= last + after or scene["scene"] in wall
    ]


def record(plan, names, scenes, tests="record"):
    """Runs the recorder. The scenes come from the code, so no display is necessary."""
    values = {"PRESSWORK_FILM": str(scenes), "PRESSWORK_FILM_RATE": str(plan["rate"])}
    values |= {"ICED_TEST_BACKEND": "tiny-skia", "TZ": "UTC"}
    values |= {"CARGO_PROFILE_DEV_OPT_LEVEL": RECORDER_LEVEL}
    shutil.rmtree(scenes, ignore_errors=True)
    command = [*RECORD, "--", "--ignored", *(f"{tests}::{name}" for name in names)]
    subprocess.run(command, cwd=ROOT, env=os.environ | values, check=True)
    for name in names:
        if not (scenes / name / "track.json").is_file():
            raise FilmError(f"The recorder has no scene {name}.")


class Drawer:
    """Keeps the film in each process that draws."""

    film = None

    @classmethod
    def start(cls, kind, plan, scenes):
        cls.film = kind(plan, scenes)

    @classmethod
    def draw(cls, number):
        return cls.film.frame(number).tobytes()


def encoder(plan, sound, seconds, film, quality=16):
    """Gives the command that makes the film. Without a sound, the film has only the picture."""
    width, height = plan["frame"]
    rate = str(plan["rate"])
    size = "{}:{}".format(*plan["size"])
    command = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y"]
    command += ["-f", "rawvideo", "-pixel_format", "rgb24", "-video_size", f"{width}x{height}"]
    command += ["-framerate", rate, "-i", "pipe:0"]
    command += ["-i", str(sound), "-map", "0:v", "-map", "1:a"] if sound else ["-map", "0:v"]
    command += ["-vf", f"scale={size}:out_color_matrix=bt709:out_range=tv"]
    command += ["-sws_flags", "bicubic+accurate_rnd+full_chroma_int+bitexact"]
    command += ["-c:v", "libx264", "-preset", "slow", "-crf", str(quality), "-profile:v", "high"]
    command += ["-pix_fmt", "yuv420p", "-threads", str(ENCODER_THREADS)]
    command += ["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"]
    command += ["-color_range", "tv"]
    command += ["-c:a", "aac", "-b:a", "256k", "-flags:a", "+bitexact"] if sound else []
    command += ["-map_metadata", "-1", "-map_chapters", "-1", "-fflags", "+bitexact"]
    command += ["-flags:v", "+bitexact", "-movflags", "+faststart"]
    return [*command, "-t", f"{seconds:.6f}", str(film)]


def draw(plan, numbers, scenes, command, kind=Film):
    """Draws the pictures in their order and sends them to ffmpeg."""
    with (
        Pool(initializer=Drawer.start, initargs=(kind, plan, scenes)) as pool,
        subprocess.Popen(command, stdin=subprocess.PIPE) as process,
    ):
        try:
            for batch in itertools.batched(numbers, BATCH):
                for picture in pool.map(Drawer.draw, batch, chunksize=CHUNK):
                    process.stdin.write(picture)
            process.stdin.close()
        except BrokenPipeError as fault:
            raise FilmError("ffmpeg stopped before the last picture.") from fault
        if process.wait() != 0:
            raise FilmError("ffmpeg did not write the film.")


def make(plan, chosen, options, film):
    """Makes the film one time. Gives its digests, the tracks of its scenes, and the
    words that an edge of the picture cuts."""
    scenes = Path(options.scenes or WORK) / "scenes"
    sound = WORK / "sound.wav"
    print("The music comes first.", flush=True)
    recording = get_music(plan["music"], WORK / "music", options.music)
    make_sound(plan["music"], recording, plan["length"] / 1000, sound)
    names = scenes_for(plan, chosen)
    print("Presswork records the scenes.", flush=True)
    record(plan, names, scenes)
    parts = parts_of(plan)
    first, last = picture_at(plan, parts[chosen[0]][1]), picture_at(plan, parts[chosen[-1]][2])
    if len(chosen) == 1:
        part = WORK / "part.wav"
        cut_sound(sound, first / plan["rate"], last / plan["rate"], part)
        part.replace(sound)
    print("The arrangement starts.", flush=True)
    seconds = (last - first) / plan["rate"]
    draw(plan, range(first, last), scenes, encoder(plan, sound, seconds, film))
    sound.unlink()
    tracks = {name: read_track(scenes / name) for name in names}
    cuts = cuts_in(plan, chosen, scenes)
    if not options.keep:
        shutil.rmtree(scenes, ignore_errors=True)
    return digests_of(film), tracks, cuts


def run(options):
    started = time.monotonic()
    plan = read_plan()
    check_plan(plan)
    look = options.small or options.rate not in (None, plan["rate"])
    plan["rate"] = options.rate or plan["rate"]
    plan["size"] = [side // 2 if options.small else side for side in plan["frame"]]
    chosen = choose(plan, options.shot)
    check_tools()
    WORK.mkdir(parents=True, exist_ok=True)
    name = "-".join(filter(None, [options.shot or "presswork", "look" if look else None]))
    film = WORK / f"{name}.mp4"
    digests, tracks, cuts = make(plan, chosen, options, film)
    report = check(plan, chosen, tracks, cuts, film)
    if options.twice:
        same = make(plan, chosen, options, film)[0] == digests
        report.add("second run", "the same" if same else "different", same)
    film.with_suffix(".framemd5").write_text(digests, encoding="utf-8")
    text = "\n".join(report.lines) + "\n"
    film.with_suffix(".txt").write_text(text, encoding="utf-8")
    print(text, end="")
    print(f"{film}: {film.stat().st_size / 1e6:.1f} MB in {time.monotonic() - started:.0f} s")
    if not report.good:
        raise FilmError("A check of the film failed.")


if __name__ == "__main__":
    try:
        run(read_options())
    except FilmError as fault:
        sys.exit(str(fault))
    except subprocess.CalledProcessError as fault:
        sys.exit(f"{fault.cmd[0]} stopped with the code {fault.returncode}.")
