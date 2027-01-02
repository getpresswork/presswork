# pyright: basic
"""Pictures of a cover, and the checks before it goes to the printer."""

import json
import os
import sys
from dataclasses import dataclass, field
from typing import TYPE_CHECKING

import numpy as np
import pymupdf
import zxingcpp
from PIL import Image, ImageCms

from presswork.cover.barcode import digits_of
from presswork.cover.sheet import POINTS_IN_INCH, Sheet

if TYPE_CHECKING:
    from pathlib import Path

    from presswork.cover.cover import Cover

EVENTS = "PRESSWORK_COVER_EVENTS"
"""With this variable, `check` also writes its report as one line of JSON for Presswork."""
_TOLERANCE = 0.6
_SAME_SIZE = 0.01
"""Points. The outline of a letter can go this far over a line because of its curves."""


def picture(path: str | Path, dpi: int, profile: str | Path | None = None) -> Image.Image:
    """Draw the cover as the press prints it.

    With the color profile of the press, the picture shows the printed colors on a screen.
    """
    page = pymupdf.open(str(path))[0]
    pixels = page.get_pixmap(dpi=dpi, alpha=False, colorspace=pymupdf.csCMYK)
    image = Image.frombytes("CMYK", (pixels.width, pixels.height), pixels.samples)
    if profile is None:
        return image.convert("RGB")
    shown = ImageCms.profileToProfile(
        image,
        str(profile),
        ImageCms.createProfile("sRGB"),
        outputMode="RGB",
        renderingIntent=ImageCms.Intent.RELATIVE_COLORIMETRIC,
        flags=ImageCms.Flags.BLACKPOINTCOMPENSATION,
    )
    return shown or image.convert("RGB")


def front(image: Image.Image, sheet: Sheet, dpi: int) -> Image.Image:
    """Cut the front cover out of a picture of the sheet, at the trim."""
    scale = dpi / POINTS_IN_INCH
    left, top = round(sheet.fold_right * scale), round(sheet.bleed * scale)
    return image.crop(
        (left, top, left + round(sheet.trim_width * scale), top + round(sheet.trim_height * scale))
    )


@dataclass
class Report:
    """What the checks found."""

    problems: list[str] = field(default_factory=list)
    facts: dict[str, str] = field(default_factory=dict)

    def __str__(self) -> str:
        """Give the facts, then the problems."""
        lines = [f"{name}: {value}" for name, value in self.facts.items()]
        return "\n".join(lines + [f"PROBLEM: {problem}" for problem in self.problems])


def check(
    cover: Cover, ink_limit: float | None = None, smallest_ppi: float | None = None
) -> Report:
    """Examine the saved file of a cover.

    The checks are: the size of the sheet, no fonts, the barcode, the letters inside the safety
    lines, and with a limit also the total ink and the resolution of the pictures.
    """
    report, sheet = Report(), cover.sheet
    page = pymupdf.open(str(cover.path))[0]
    size = (page.rect.width, page.rect.height)
    report.facts["sheet"] = f"{size[0]:.2f} x {size[1]:.2f} pt"
    if abs(size[0] - sheet.width) > _SAME_SIZE or abs(size[1] - sheet.height) > _SAME_SIZE:
        report.problems.append(
            f"The sheet is {size[0]:.2f} x {size[1]:.2f} pt, "
            f"not {sheet.width:.2f} x {sheet.height:.2f} pt."
        )
    if fonts := page.get_fonts():
        report.problems.append(
            f"The file contains fonts: {', '.join(str(font[3]) for font in fonts)}."
        )
    _check_pictures(page, report, smallest_ppi)
    _check_ink(page, report, ink_limit)
    _check_barcode(cover, report)
    _check_safety(cover, report)
    if os.environ.get(EVENTS):
        event = {"cover": {"facts": report.facts, "problems": report.problems}}
        _ = sys.stderr.write(json.dumps(event) + "\n")
        sys.stderr.flush()
    return report


def _check_pictures(page: pymupdf.Page, report: Report, smallest_ppi: float | None) -> None:
    resolutions = []
    for info in page.get_image_info():
        left, _, right, _ = info["bbox"]
        if right > left:
            resolutions.append(info["width"] / ((right - left) / POINTS_IN_INCH))
    if resolutions:
        report.facts["pictures"] = ", ".join(f"{ppi:.0f} ppi" for ppi in resolutions)
    if smallest_ppi is not None and any(ppi < smallest_ppi for ppi in resolutions):
        report.problems.append(
            f"A picture has {min(resolutions):.0f} ppi, less than {smallest_ppi:.0f} ppi."
        )


def _check_ink(page: pymupdf.Page, report: Report, ink_limit: float | None) -> None:
    pixels = page.get_pixmap(dpi=100, alpha=False, colorspace=pymupdf.csCMYK)
    inks = np.frombuffer(pixels.samples, np.uint8).reshape(pixels.height, pixels.width, 4)
    most = inks.astype(int).sum(2).max() / 2.55
    report.facts["most ink"] = f"{most:.0f} %"
    if ink_limit is not None and most > ink_limit:
        report.problems.append(
            f"The total ink is {most:.0f} % at one place, more than {ink_limit:.0f} %."
        )


def _check_barcode(cover: Cover, report: Report) -> None:
    if cover.isbn is None:
        return
    read = [result.text for result in zxingcpp.read_barcodes(picture(cover.path, 300))]
    report.facts["barcode"] = ", ".join(read) or "not readable"
    if digits_of(cover.isbn) not in read:
        report.problems.append(f"A scanner does not read {cover.isbn} from the barcode.")


def _check_safety(cover: Cover, report: Report) -> None:
    for inked in cover.inked:
        left, bottom, right, top = inked.box
        middle = (left + right) / 2
        panel = next(
            (panel for panel in cover.sheet.panels if panel.left <= middle <= panel.right), None
        )
        if panel is None:
            report.problems.append(f"“{inked.what}” is in the bleed.")
            continue
        if panel.name == "spine" and not cover.sheet.spine_text:
            report.problems.append(
                f"“{inked.what}” is on the spine. "
                f"{cover.sheet.printer} does not print letters on the spine of a book this thin."
            )
            continue
        safe = panel.safe
        over = max(safe[0] - left, safe[1] - bottom, right - safe[2], top - safe[3])
        if over > _TOLERANCE:
            report.problems.append(
                f"“{inked.what}” on the {panel.name} is {over:.1f} pt over the safety line."
            )
