# /// script
# requires-python = ">=3.14"
# dependencies = ["numpy==2.3.5", "pillow==12.0.0"]
# ///
"""Draw the pictures of a release from the plate in `plate.jpg`.

`splash.png` is the background of the splash screen, and `news.png` is at the top of the news
on the Home page. The front page of the website has a wide `news.png` of its own.

Run `uv run draw.py` after a change to a number in this file. Presswork writes the name and
the version on the background when it starts, so a new version does not need a new background.
"""

from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

type Pixels = np.ndarray[tuple[int, ...], np.dtype[np.float64]]
type Points = list[tuple[float, float]]

FOLDER = Path(__file__).parent
SITE = FOLDER.parents[2] / "site" / "images"
WIDTH, HEIGHT = 1600, 1000

BLUE = "#3871e1"
BLUE_SHADE = "#2759c6"
PAPER = "#e9f0fd"
PAPER_INK = "#2c57ba"
RED = "#ee5a3f"
RED_INK = "#a02f1c"

PLATE_LEFT, PLATE_TOP = 520, -245
SIGN_LEFT, SIGN_TOP, SIGN_SCALE = 588, -70, 2.3
BOTTOM = 760
NEWS_PART, NEWS_SIZE = (540, 341, 1276, 581), (442, 144)
SITE_PART = (100, 268, 1580, 638)


def curve(start: tuple[float, float], *rest: tuple[float, float]) -> Points:
    """Return points on the cubic curve through its two ends."""
    corners = np.array([start, *rest], dtype=np.float64)
    points: Points = []
    for t in np.linspace(0, 1, 60):
        weights = np.array([(1 - t) ** 3, 3 * (1 - t) ** 2 * t, 3 * (1 - t) * t**2, t**3])
        x, y = weights @ corners
        points.append((float(x), float(y)))
    return points


# The sign of the icon, with stems that go below the lower edge.
BOWL_AND_STEM: Points = [
    (160, 0),
    (440, 0),
    (440, 60),
    (300, 60),
    (300, BOTTOM),
    (230, BOTTOM),
    (230, 320),
    *curve((160, 320), (60, 320), (0, 250), (0, 160)),
    *curve((0, 160), (0, 70), (60, 0), (160, 0)),
]
LAST_STEM: Points = [(370, 0), (440, 0), (440, BOTTOM), (370, BOTTOM)]


def mask(shape: Points) -> Pixels:
    """Return how much of each pixel the shape covers."""
    image = Image.new("L", (WIDTH * 2, HEIGHT * 2))
    corners = [
        ((SIGN_LEFT + x * SIGN_SCALE) * 2, (SIGN_TOP + y * SIGN_SCALE) * 2) for x, y in shape
    ]
    ImageDraw.Draw(image).polygon(corners, fill=255)
    small = image.resize((WIDTH, HEIGHT), Image.Resampling.LANCZOS)
    return np.asarray(small, dtype=np.float64)[..., None] / 255


def printed(paper: str, ink: str, amount: Pixels) -> Pixels:
    """Return the picture in one ink on one paper."""
    colors = [np.array([int(color[i : i + 2], 16) for i in (1, 3, 5)]) for color in (paper, ink)]
    return colors[0] * (1 - amount) + colors[1] * amount


def draw() -> Image.Image:
    """Return the background."""
    plate = Image.open(FOLDER / "plate.jpg").convert("L").filter(ImageFilter.GaussianBlur(0.6))
    page = Image.new("L", (WIDTH, HEIGHT), 255)
    page.paste(plate, (PLATE_LEFT, PLATE_TOP))
    engraving = (1 - np.asarray(page, dtype=np.float64)[..., None] / 255) ** 0.95 * 0.86

    step = np.clip((np.arange(WIDTH) - PLATE_LEFT - 20) / 320, 0, 1)
    fade = (step**2 * (3 - 2 * step))[None, :, None]
    picture = printed(BLUE, BLUE_SHADE, engraving * fade)
    for shape, paper, ink, strength in (
        (BOWL_AND_STEM, PAPER, PAPER_INK, 1.0),
        (LAST_STEM, RED, RED_INK, 0.85),
    ):
        cover = mask(shape)
        picture = picture * (1 - cover) + printed(paper, ink, engraving * strength) * cover
    return Image.fromarray(picture.round().astype(np.uint8))


def save(picture: Image.Image, file: Path) -> None:
    """Write a picture with 256 colors, which makes the file a third as large."""
    colors = picture.quantize(256, Image.Quantize.MEDIANCUT, dither=Image.Dither.NONE)
    colors.save(file, optimize=True)


def main() -> None:
    """Write the pictures."""
    background = draw()
    save(background, FOLDER / "splash.png")
    news = background.crop(NEWS_PART).resize(NEWS_SIZE, Image.Resampling.LANCZOS)
    save(news, FOLDER / "news.png")
    save(background.crop(SITE_PART), SITE / "news.png")


if __name__ == "__main__":
    main()
