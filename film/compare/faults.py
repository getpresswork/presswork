"""Counts the faults of the pages, and compares each count with the published film."""

import re

import pymupdf

from sheets import lines_of
from sound import FilmError

TEXT_SIZE = 11
NOTE_SIZE = 8.5
CLOSE = 0.3
INDENT = 8
FRONT = 2
CHAPTER_TOP = 90
HEAD = 40
FOOT = 0.9
ENTRY = re.compile(r"Fig\.\s(\d+)")
TITLE = "On Platinum"
TITLE_NOTE = "Delivered before"
# Typst puts a word joiner before each page number of an outline.
LISTED_PAGE = re.compile("\u2060(\\d+)$")


def words_of(page):
    return [line.words.strip() for line in lines_of(page)]


def of_size(lines, size):
    return [line for line in lines if abs(line.size - size) < CLOSE]


def count_gibbon(pdf):
    """Finds the pages without text, the pages with only one line of text, and the pages
    that start with the last line of a paragraph."""
    empty, single, alone = [], [], []
    for number, page in enumerate(pymupdf.open(pdf), 1):
        lines = [line for line in lines_of(page) if HEAD < line.base < page.rect.height * FOOT]
        text, notes = of_size(lines, TEXT_SIZE), of_size(lines, NOTE_SIZE)
        if number <= FRONT:
            continue
        if notes and not text:
            empty.append(number)
        if len(text) == 1:
            single.append(number)
        if text and starts_with_last_line(text, max(line.right for line in lines)):
            alone.append(number)
    return {"empty": empty, "single": single, "alone": alone}


def starts_with_last_line(text, right):
    """A paragraph starts with an indent, and its last line is usually short. A line at
    the top of a chapter is lower than other first lines."""
    left = min(line.left for line in text)
    first = text[0]
    if first.base > CHAPTER_TOP or first.left > left + INDENT:
        return False
    return text[1].left > left + INDENT if len(text) > 1 else first.right < right - INDENT


def count_engravings(pdf):
    """Finds the figures with a wrong page number in the list of engravings."""
    listed, places = {}, {}
    for number, page in enumerate(pymupdf.open(pdf), 1):
        words = words_of(page)
        entries = [(line, ENTRY.match(line)) for line in words]
        if in_outline(words):
            read_list(entries, listed)
            continue
        for _, entry in entries:
            if entry:
                places.setdefault(int(entry[1]), number)
    return {
        "wrong": [figure for figure, page in listed.items() if page != places[figure]],
        "all": len(listed),
    }


def in_outline(words):
    return any(LISTED_PAGE.search(line) for line in words)


def read_list(entries, listed):
    """Reads the page number at the end of each entry. An entry can have two lines."""
    figure = None
    for line, entry in entries:
        figure = int(entry[1]) if entry else figure
        page = LISTED_PAGE.search(line)
        if figure and page:
            listed[figure] = int(page[1])
            figure = None


def count_title_note(pdf):
    """Finds the number of the title's footnote, and if it is also in the contents."""
    pages = list(pymupdf.open(pdf))
    title = next(number for number, page in enumerate(pages) if has_title(page))
    marks = [line for line in words_of(pages[title]) if TITLE_NOTE in line]
    contents = (page for page in pages[:title] if in_outline(words_of(page)))
    in_contents = any(page.search_for(TITLE_NOTE) for page in contents)
    return {"number": int(re.match(r"(\d+)", marks[0])[1]), "in_contents": in_contents}


def has_title(page):
    words = words_of(page)
    return any(line.startswith(TITLE) for line in words) and not in_outline(words)


def stays_alone(pdf):
    """Returns `True` if the first page ends with a title and not with a part of the list below it."""
    page = pymupdf.open(pdf)[0]
    last = [line for line in lines_of(page) if line.base < page.rect.height * FOOT][-1]
    return last.words.strip().startswith("The emperors") or "years of their reigns" in last.words


def count(files):
    """Counts all faults on the pages of one side."""
    return {
        "gibbon": count_gibbon(files["gibbon"]),
        "engravings": count_engravings(files["engravings"]),
        "title-note": count_title_note(files["title-note"]),
        "alone": {name: stays_alone(files[name]) for name in ("table", "contents")},
    }


def compare(found, published):
    """The film shows these counts, so a different count stops the work."""
    lines = [
        f"  {side}, {book}: {counts} and not {published[side][book]}"
        for side, books in found.items()
        for book, counts in books.items()
        if counts != published[side][book]
    ]
    if lines:
        raise FilmError("\n".join(["The pages have other faults than facts.json:", *lines]))
