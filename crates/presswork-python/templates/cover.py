"""The cover of the book: back, spine, and front on one sheet for the printer.

Presswork runs this file and puts the results in `cover/out`. The title, the author, the ISBN,
the size of the pages, and the count of pages come from the book. Change the colors, the sizes,
and the words below. ReportLab draws on `cover.canvas`, so all its functions are available.
"""

from pathlib import Path

from reportlab.lib.colors import CMYKColor

from presswork.cover import LULU, Cover, Face, Sheet, book, check, front, inch, picture

HERE = Path(__file__).parent
OUT = HERE / "out"
BOOK = book(HERE)

BACK = [
    "Write here what the book is about, in two or three sentences.",
    "A second paragraph can say who the book is for.",
]

GROUND = CMYKColor(0.86, 0.62, 0.38, 0.32)
PAPER = CMYKColor(0.03, 0.04, 0.12, 0)
ACCENT = CMYKColor(0, 0.38, 0.86, 0)

REGULAR = Face(HERE / "fonts/LibertinusSerif-Regular.otf")
BOLD = Face(HERE / "fonts/LibertinusSerif-Bold.otf")
ITALIC = Face(HERE / "fonts/LibertinusSerif-Italic.otf")
DIGITS = Face(HERE / "fonts/DejaVuSansMono.ttf")

TRACKING = 0.06
LARGEST = 64
ONE_LINE = 26
"""A title that is smaller than this on one line gets more lines."""
SMALLEST_TITLE = 14
MOST_LINES = 4
SMALLEST = 6
"""Letters on the spine are not smaller than this. A thin book has an empty spine."""
PRINTER = LULU
"""The printer of the book. For a different printer, write `amazon_kdp("cream")` or
`ingramspark("white 50")` here, with the paper of the book."""


def title_lines(title: str, measure: float) -> tuple[list[str], float]:
    """Give the lines of the title and their size. A long title gets more than one line."""
    size = min(BOLD.fit([title], measure, TRACKING), LARGEST)
    if size >= ONE_LINE:
        return [title], size
    lines = [title]
    for size in range(ONE_LINE, SMALLEST_TITLE, -2):
        lines = BOLD.lines(title, size, measure / (1 + TRACKING))
        if len(lines) <= MOST_LINES:
            break
    return lines, size


def draw() -> Cover:
    """Draw the three panels."""
    sheet = Sheet.for_book(BOOK.trim, BOOK.pages, PRINTER)
    cover = Cover(sheet, OUT / "cover.pdf", f"{BOOK.title}, cover", BOOK.author)
    canvas = cover.canvas
    canvas.setFillColor(GROUND)
    canvas.rect(0, 0, sheet.width, sheet.height, stroke=0, fill=1)

    page = sheet.front
    measure = page.width - inch(1.5)
    lines, size = title_lines(BOOK.title.upper(), measure)
    baseline = page.head - inch(2.4)
    for line in lines:
        cover.centered(BOLD, line, size, (page.center, baseline), PAPER, tracking=TRACKING)
        baseline -= 1.25 * size
    baseline += 1.25 * size - 22
    canvas.setStrokeColor(ACCENT)
    canvas.setLineWidth(1.2)
    canvas.line(page.center - measure / 2, baseline, page.center + measure / 2, baseline)
    cover.centered(ITALIC, BOOK.author, 20, (page.center, baseline - 30), PAPER)
    if BOOK.publisher:
        foot = page.safe[1] + 4
        cover.centered(REGULAR, BOOK.publisher.upper(), 10, (page.center, foot), PAPER, 0.12)

    words = f"{BOOK.title}   ·   {BOOK.author}".upper()
    left, foot, right, head = sheet.spine.safe
    ink = BOLD.ink(words, 0.1)
    size = min(11, (right - left) / (ink[3] - ink[1]), (head - foot) / (ink[2] - ink[0]))
    if size >= SMALLEST and sheet.spine_text:
        cover.down_the_spine(BOLD, words, size, head, PAPER, tracking=0.1)

    page = sheet.back
    left, foot, right, head = page.safe
    baseline = head - 60
    for paragraph in BACK:
        baseline = cover.paragraph(REGULAR, paragraph, 12, (left, baseline), right - left, PAPER)
        baseline -= 8
    if BOOK.isbn:
        cover.barcode(BOOK.isbn, DIGITS, right, foot)
    cover.save()
    return cover


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    made = draw()
    print(check(made, ink_limit=300, smallest_ppi=300))
    sheet_picture = picture(made.path, 300)
    sheet_picture.save(OUT / "cover.png", dpi=(300, 300), optimize=True)
    front(sheet_picture, made.sheet, 300).save(OUT / "front.png", optimize=True)
