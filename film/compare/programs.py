"""Builds the programs of the film and typesets books with them."""

import os
import shutil
import subprocess
from pathlib import Path
from typing import NamedTuple

from sound import FilmError

ROOT = Path(__file__).resolve().parents[2]
SIDES = ("official", "patched")
SPEED_PATCHES = (
    "typst/patches/0001-Compute-the-hash-of-a-query-result-one-time.patch",
    "typst/patches/0002-Share-the-glyphs-of-a-text-item.patch",
    "typst/patches/0020-Keep-the-pixels-of-an-image-only-while-they-are-need.patch",
    "typst/patches/0026-Use-the-lines-of-a-paragraph-again.patch",
    "typst/patches/0027-Find-the-breakpoints-of-a-paragraph-one-time.patch",
    "typst/patches/0028-Shape-only-the-edges-of-a-divided-text.patch",
    "typst/patches/0029-Look-for-the-hyphen-of-a-text-one-time.patch",
    "typst/patches/0030-Compute-only-the-sums-that-a-line-needs.patch",
    "typst/patches/0031-Find-the-script-of-ASCII-characters-without-a-search.patch",
    "typst/patches/0032-Shape-each-edge-of-a-text-one-time.patch",
    "typst/patches/0034-Find-the-source-of-a-letter-without-a-search.patch",
    "typst/patches/0038-Read-only-the-changed-lines-after-an-edit.patch",
    "comemo/patches/0001-Keep-the-parts-of-a-result-as-long-as-the-result.patch",
)


class Programs(NamedTuple):
    """The two applications, the two timing programs, the command-line tool of Presswork,
    and the official release of Typst."""

    apps: dict
    timers: dict
    tool: Path
    typst: Path


def programs_in(folder, typst):
    names = {side: "" if side == "patched" else "-official" for side in SIDES}
    programs = Programs(
        apps={side: folder / f"presswork{end}" for side, end in names.items()},
        timers={side: folder / f"engine_times{end}" for side, end in names.items()},
        tool=folder / "presswork-cli",
        typst=typst,
    )
    for file in (*programs.apps.values(), programs.tool, typst):
        if not file.is_file():
            raise FilmError(f"The program {file} is missing.")
    return programs


def build(work):
    """Builds Presswork from this checkout, and one more time with the engine of the
    official Typst. Gives the folder with the programs."""
    folder = work / "programs"
    folder.mkdir(parents=True, exist_ok=True)
    official = official_checkout(work / "official-checkout")
    for side, root, end in (("patched", ROOT, ""), ("official", official, "-official")):
        target = work / f"build-{side}"
        tool = ("--package", "presswork-cli") if side == "patched" else ()
        cargo(root, target, "--package", "presswork", *tool)
        cargo(root, target, "--package", "presswork-typst", "--example", "engine_times")
        release = target / "release"
        shutil.copy2(release / "presswork", folder / f"presswork{end}")
        shutil.copy2(release / "examples" / "engine_times", folder / f"engine_times{end}")
        if side == "patched":
            shutil.copy2(release / "presswork-cli", folder / "presswork-cli")
    return folder


def official_checkout(folder):
    """Gives a checkout without the patches for speed and memory. The other patches
    correct the pages, and a setting of the project selects the official pages."""
    if not folder.is_dir():
        run("git", "clone", "--quiet", "--shared", "--no-checkout", str(ROOT), str(folder))
    run("git", "checkout", "--quiet", "--force", "--detach", revision(), cwd=folder)
    for patch in SPEED_PATCHES:
        (folder / "third-party" / patch).unlink()
    run("bash", ".github/scripts/typst-patches.sh", "build", cwd=folder)
    return folder


def revision():
    told = subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=ROOT, check=True, capture_output=True, text=True
    )
    return told.stdout.strip()


def cargo(root, target, *what):
    run("cargo", "build", "--release", "--locked", *what, cwd=root, CARGO_TARGET_DIR=str(target))


def run(*command, cwd=None, **variables):
    subprocess.run(command, cwd=cwd, env=os.environ | variables, check=True)


def typeset(programs, side, book):
    """Makes the pages of a book and gives the PDF file. The project file of the book must
    have an export profile with the name Pages."""
    pdf = book / "out" / f"{side}.pdf"
    pdf.parent.mkdir(exist_ok=True)
    if side == "official":
        options = ("--ignore-system-fonts", "--root", str(book))
        run(str(programs.typst), "compile", *options, str(book / "main.typ"), str(pdf))
    else:
        run(str(programs.tool), "build", "--profile", "Pages", str(book))
        (book / "out" / "pages.pdf").replace(pdf)
    return pdf
