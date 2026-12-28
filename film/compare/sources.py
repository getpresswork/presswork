"""Gets each file from its source and compares it with its digest."""

import shutil
import tarfile
import urllib.request
from pathlib import Path
from typing import NamedTuple

from sound import FilmError, digest_of

WAIT = 60


class Source(NamedTuple):
    address: str
    digest: str


SOURCES = {
    "typst": Source(
        "https://github.com/typst/typst/releases/download/v0.15.1/"
        "typst-x86_64-unknown-linux-musl.tar.xz",
        "a6d077d0a95eed5a2eba715b2dae06be954f624ccbf85758a03f389ded33118c",
    ),
    "gibbon": Source(
        "https://www.gutenberg.org/files/731/731-h/731-h.htm",
        "49a52958ac21e762d63faa30bd8e9341e62f76cd2441e0748cd071e0f058b2c6",
    ),
    "python": Source(
        "https://www.python.org/ftp/python/3.13.18/Python-3.13.18.tgz",
        "99dbc847fb6a3fb26358370fb4c591215864116ebb584f2b89ab0b74c51dfa2a",
    ),
    "profile": Source(
        "https://www.color.org/registry/profiles/SWOP2006_Coated3v2.icc",
        "27dc90dbeb399b76c0f91a6b387fe30c38939f034d2500712f3c43094be15e3b",
    ),
    "music": Source(
        "https://incompetech.com/music/royalty-free/mp3-royaltyfree/Four%20Beers%20Polka.mp3",
        "98c02099456dae508533ecba2673267d600c9f0fe65a1cb52343daf94fb41eef",
    ),
}


def get(name, folder, local=None):
    """Gives the file of a source. The folder `local` can have a copy with any name."""
    source = SOURCES[name]
    if local:
        for file in sorted(Path(local).iterdir()):
            if file.is_file() and digest_of(file) == source.digest:
                return file
    file = folder / name / Path(source.address).name.replace("%20", "-")
    if not file.is_file():
        file.parent.mkdir(parents=True, exist_ok=True)
        part = file.with_name("part")
        download(source.address, part)
        compare(part, source)
        part.replace(file)
    compare(file, source)
    return file


def compare(file, source):
    found = digest_of(file)
    if found != source.digest:
        file.unlink()
        raise FilmError(
            f"The digest of {source.address} is wrong.\n"
            f"  Expected: {source.digest}\n  Found:    {found}"
        )


def download(address, file):
    request = urllib.request.Request(address, headers={"User-Agent": "Mozilla/5.0"})
    try:
        with urllib.request.urlopen(request, timeout=WAIT) as answer, open(file, "wb") as opened:
            shutil.copyfileobj(answer, opened)
    except OSError as trouble:
        file.unlink(missing_ok=True)
        raise FilmError(
            f"The download failed: {trouble}\n  Address: {address}\n"
            "  Examine the network, or give a folder with local copies with --sources FOLDER."
        ) from trouble


def unpack_typst(archive, folder):
    """Takes only the program from the archive of the official release."""
    with tarfile.open(archive) as opened:
        member = next(one for one in opened if Path(one.name).name == "typst" and one.isfile())
        folder.mkdir(parents=True, exist_ok=True)
        program = folder / "typst"
        with opened.extractfile(member) as packed, open(program, "wb") as file:
            shutil.copyfileobj(packed, file)
    program.chmod(0o755)
    return program
