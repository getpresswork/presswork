"""Runs the commands that the film shows, and compares their output with its words."""

import shlex
import subprocess

from sound import FilmError


def commands_in(lines):
    """Gives each command and the words below it. Some lines of the output are too long
    for the picture, so only the words count and not the ends of the lines."""
    commands = []
    for _, _, words in lines:
        if words.startswith("$ "):
            commands.append((words[2:], []))
        elif words:
            commands[-1][1].extend(words.split())
    return [(command, " ".join(words)) for command, words in commands]


def output_of(command, programs, folder):
    names = {"typst": programs.typst, "presswork-cli": programs.tool}
    name, *arguments = shlex.split(command)
    told = subprocess.run(
        [str(names.get(name, name)), *arguments], cwd=folder, capture_output=True, text=True
    )
    return " ".join((told.stdout + told.stderr).split())


def check(shot, programs, folder):
    for side in ("official", "patched"):
        for command, words in commands_in(shot[side]):
            told = output_of(command, programs, folder)
            if words not in told:
                raise FilmError(f"The film shows a different output of {command!r}:\n{told}")
