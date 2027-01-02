# pyright: basic
"""Run a cover script so that the same source always writes the same bytes.

    python -m presswork.cover SCRIPT [ARGUMENT...]

ReportLab takes its dates from SOURCE_DATE_EPOCH. Three other things change from run to run and
are fixed here: the identifier that PyMuPDF makes for a saved PDF file, the date that LittleCMS
puts in a new sRGB profile, and the dates that Pillow writes in a PDF file.
"""

import functools
import os
import runpy
import sys
import time
from pathlib import Path
from typing import Any

import pymupdf
from PIL import ImageCms, PdfImagePlugin

EPOCH = time.gmtime(int(os.environ.get("SOURCE_DATE_EPOCH", "0")))
_MADE: list[Any] = []


def _keep_identifier(method: Any) -> Any:
    @functools.wraps(method)
    def save(*arguments: Any, **options: Any) -> Any:
        options.setdefault("no_new_id", True)
        return method(*arguments, **options)

    return save


def _remember(make: Any) -> Any:
    @functools.wraps(make)
    def profile(*arguments: Any, **options: Any) -> Any:
        _MADE.append(make(*arguments, **options))
        return _MADE[-1]

    return profile


def _dated(write: Any) -> Any:
    @functools.wraps(write)
    def tobytes(self: Any) -> bytes:
        data: bytes = write(self)
        if any(self.profile is made for made in _MADE):
            data = data[:24] + b"".join(part.to_bytes(2, "big") for part in EPOCH[:6]) + data[36:]
        return data

    return tobytes


class _Clock:
    """The time module as the PDF writer of Pillow sees it."""

    gmtime = staticmethod(lambda *_: EPOCH)

    def __getattr__(self, name: str) -> Any:
        return getattr(time, name)


def main() -> None:
    """Run the script that the command line names."""
    pymupdf.Document.save = _keep_identifier(pymupdf.Document.save)
    pymupdf.Document.ez_save = _keep_identifier(pymupdf.Document.ez_save)
    pymupdf.Document.tobytes = _keep_identifier(pymupdf.Document.tobytes)
    ImageCms.createProfile = _remember(ImageCms.createProfile)
    ImageCms.ImageCmsProfile.tobytes = _dated(ImageCms.ImageCmsProfile.tobytes)
    plugin: Any = PdfImagePlugin
    plugin.time = _Clock()
    script = Path(sys.argv[1]).resolve()
    sys.argv = sys.argv[1:]
    sys.path[0] = str(script.parent)
    runpy.run_path(str(script), run_name="__main__")


if __name__ == "__main__":
    main()
