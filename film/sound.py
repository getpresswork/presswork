"""Gets the music of the film and sets its level and its length."""

import hashlib
import json
import shutil
import subprocess
import urllib.request
from pathlib import Path

HERTZ = 48_000
TRIALS = 6
NEAR = 0.05
WAIT = 60
SOFT = 0.4


class FilmError(Exception):
    """A fault that the person who makes the film can correct."""


def digest_of(file):
    with open(file, "rb") as opened:
        return hashlib.file_digest(opened, "sha256").hexdigest()


def get_music(music, folder, local=None):
    """Gives the file with the recording. A local copy must have the correct digest too."""
    if local:
        folder = Path(local)
        for file in sorted(folder.glob("*")) if folder.is_dir() else ():
            if file.is_file() and digest_of(file) == music["sha256"]:
                return file
        raise FilmError(f"The folder {folder} has no file with the digest {music['sha256']}.")
    file = folder / f"{music['sha256']}.audio"
    if not file.is_file():
        folder.mkdir(parents=True, exist_ok=True)
        part = file.with_suffix(".part")
        download(music["source"], part)
        try:
            compare(part, music["sha256"], music["source"])
        except FilmError:
            part.unlink()
            raise
        part.replace(file)
    compare(file, music["sha256"], file)
    return file


def compare(file, expected, origin):
    found = digest_of(file)
    if found != expected:
        raise FilmError(
            f"The digest of the music from {origin} is wrong.\n"
            f"  Expected: {expected}\n  Found:    {found}"
        )


def download(source, file):
    if not source.startswith("https://"):
        raise FilmError(f"The address of the music does not start with https: {source}")
    request = urllib.request.Request(source, headers={"User-Agent": "Mozilla/5.0"})
    try:
        with urllib.request.urlopen(request, timeout=WAIT) as answer, open(file, "wb") as opened:
            shutil.copyfileobj(answer, opened)
    except OSError as trouble:
        file.unlink(missing_ok=True)
        raise FilmError(
            f"The download of the music failed: {trouble}\n"
            f"  Address: {source}\n"
            "  Examine the network, or give a folder with local copies with --music FOLDER."
        ) from trouble


def filters_of(music, seconds, gain):
    """Gives the ffmpeg graph that makes the sound of the film from parts of the recording.

    The parts keep their speed. Each one goes a short time into the next one, with the
    same power.
    """
    samples, joint = round(seconds * HERTZ), music["joint"]
    limit = 10 ** ((music["peak"] - 1) / 20)
    graph = []
    for number, (start, end) in enumerate(music["parts"]):
        first, last = (round(time * HERTZ) for time in (start, end + joint))
        steps = [
            f"[0:a:0]aresample={HERTZ}",
            "aformat=sample_fmts=fltp:channel_layouts=stereo",
            f"atrim=start_sample={first}:end_sample={last}",
            f"asetpts=PTS-STARTPTS[p{number}]",
        ]
        graph.append(",".join(steps))
    name = "p0"
    for number in range(1, len(music["parts"])):
        cross = f"acrossfade=nb_samples={round(joint * HERTZ)}:c1=qsin:c2=qsin"
        graph.append(f"[{name}][p{number}]{cross}[j{number}]")
        name = f"j{number}"
    last = [
        f"[{name}]volume={gain:.3f}dB",
        f"apad=whole_len={samples}",
        f"atrim=end_sample={samples}",
        f"afade=t=out:st={seconds - music['fade']}:d={music['fade']}",
        f"alimiter=limit={limit:.4f}:attack=5:release=80:level=disabled",
    ]
    return ";".join([*graph, ",".join(last)])


def loudness_of(file):
    """Gives the loudness in LUFS and the true peak in dB."""
    command = ["ffmpeg", "-hide_banner", "-nostats", "-i", str(file)]
    command += ["-map", "0:a", "-af", "loudnorm=print_format=json", "-f", "null", "-"]
    told = subprocess.run(command, capture_output=True, check=True, text=True).stderr
    result = json.loads(told[told.rindex("{") : told.rindex("}") + 1])
    return float(result["input_i"]), float(result["input_tp"])


def make_sound(music, file, seconds, into):
    """Changes the gain of the music until the loudness is correct."""
    gain = 0.0
    for _ in range(TRIALS):
        command = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-i", str(file)]
        command += ["-filter_complex", filters_of(music, seconds, gain)]
        command += ["-map_metadata", "-1", "-fflags", "+bitexact", "-c:a", "pcm_s24le", str(into)]
        subprocess.run(command, check=True)
        loudness, _ = loudness_of(into)
        if abs(loudness - music["loudness"]) <= NEAR:
            return
        gain += music["loudness"] - loudness
    raise FilmError(f"The loudness stays at {loudness} LUFS and not at {music['loudness']} LUFS.")


def cut_sound(sound, start, end, into):
    """Takes one part of the sound. Both ends are soft."""
    length = end - start
    soft = min(SOFT, length / 4)
    filters = f"atrim=start={start}:end={end},asetpts=PTS-STARTPTS"
    filters += f",afade=t=in:d={soft},afade=t=out:st={length - soft}:d={soft}"
    command = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-i", str(sound)]
    command += ["-af", filters, "-fflags", "+bitexact", "-c:a", "pcm_s24le", str(into)]
    subprocess.run(command, check=True)
