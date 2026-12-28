"""Makes the sound of the film from two parts of the recording."""

import json
import subprocess

import numpy as np

HERTZ = 48_000


def samples_of(file):
    command = ["ffmpeg", "-nostdin", "-loglevel", "error", "-i", str(file), "-f", "f32le"]
    command += ["-ac", "2", "-ar", str(HERTZ), "-"]
    told = subprocess.run(command, check=True, capture_output=True).stdout
    return np.frombuffer(told, np.float32).reshape(-1, 2)


def joined(samples, music, beats, end):
    """Joins the two parts on a beat, with the same power across the joint."""
    (_, leave), (enter, _) = music["parts"]
    joint = round(music["joint"] * HERTZ)
    move = round(music["move"] * HERTZ)
    out = int(beats.at(leave) * HERTZ) - joint // 2
    back = int(beats.at(enter) * HERTZ) + move - joint // 2
    share = np.linspace(0, 1, joint)[:, None]
    across = samples[out : out + joint] * np.cos(share * np.pi / 2)
    across += samples[back : back + joint] * np.sin(share * np.pi / 2)
    sound = np.concatenate([samples[:out], across, samples[back + joint :]])
    sound = sound[: int(beats.at(end) * HERTZ)].astype(np.float32)
    fade = int(music["fade"] * HERTZ)
    sound[-fade:] *= np.linspace(1, 0, fade)[:, None]
    return sound


def raw_input(file):
    return ["-f", "f32le", "-ar", str(HERTZ), "-ac", "2", "-i", str(file)]


def level_filter(file, music):
    """Measures the sound, and gives the filter that sets its loudness with one gain."""
    target = f"loudnorm=I={music['loudness']}:TP={music['peak']}:LRA={music['range']}"
    command = ["ffmpeg", "-nostdin", "-hide_banner", *raw_input(file)]
    command += ["-af", f"{target}:print_format=json", "-f", "null", "-"]
    told = subprocess.run(command, check=True, capture_output=True, text=True).stderr
    found = json.loads(told[told.rindex("{") : told.rindex("}") + 1])
    measured = {
        "measured_I": found["input_i"],
        "measured_TP": found["input_tp"],
        "measured_LRA": found["input_lra"],
        "measured_thresh": found["input_thresh"],
        "offset": found["target_offset"],
    }
    values = ":".join(f"{name}={value}" for name, value in measured.items())
    return f"{target}:{values}:linear=true"


def make_sound(recording, plan, beats, into):
    sound = joined(samples_of(recording), plan["music"], beats, plan["end"])
    raw = into.with_suffix(".raw")
    sound.tofile(raw)
    command = ["ffmpeg", "-nostdin", "-hide_banner", "-loglevel", "error", "-y", *raw_input(raw)]
    command += ["-af", level_filter(raw, plan["music"]), "-ar", str(HERTZ)]
    command += ["-fflags", "+bitexact", "-c:a", "pcm_s24le", str(into)]
    subprocess.run(command, check=True)
    raw.unlink()
    return into
