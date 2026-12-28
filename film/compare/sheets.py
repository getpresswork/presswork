"""Reads the pages of a PDF file and draws them for the film. All places are in points."""

import json
from typing import NamedTuple

import pymupdf

from programs import SIDES

SCALE = 4
NEAR = 4
LINES = 4


class Line(NamedTuple):
    left: float
    right: float
    size: float
    base: float
    words: str


def lines_of(page):
    """Gives the lines of text from the top to the bottom. A line has the size of its
    longest part, so a footnote number does not change it."""
    parts = []
    for block in page.get_text("dict")["blocks"]:
        for line in block.get("lines", []):
            spans = [span for span in line["spans"] if span["text"].strip()]
            if spans:
                longest = max(spans, key=lambda span: len(span["text"]))
                left, _, right, _ = line["bbox"]
                words = "".join(span["text"] for span in spans)
                size = round(longest["size"], 1)
                parts.append(Line(left, right, size, longest["origin"][1], words))
    lines = []
    for part in sorted(parts, key=lambda part: (part.base, part.left)):
        if lines and abs(lines[-1].base - part.base) < NEAR:
            before = lines[-1]
            left, right = min(before.left, part.left), max(before.right, part.right)
            longest = max(before, part, key=lambda one: len(one.words))
            words = f"{before.words} {part.words}"
            lines[-1] = longest._replace(left=left, right=right, words=words)
        else:
            lines.append(part)
    return lines


def draw(files, sheets, folder):
    """Draws the sheets and writes the places of their first lines. A sheet has the name
    of a book, a page number, and a side."""
    folder.mkdir(parents=True, exist_ok=True)
    opened = {key: pymupdf.open(file) for key, file in files.items()}
    places = {}
    for book, number, side in sorted(sheets):
        page = opened[side, book][number - 1]
        name = f"{book}-{number}-{side}"
        picture = page.get_pixmap(matrix=pymupdf.Matrix(SCALE, SCALE), alpha=False)
        picture.save(folder / f"{name}.png")
        places[name] = [
            [round(line.left, 1), round(line.right, 1), line.size, round(line.base, 1)]
            for line in lines_of(page)[:LINES]
        ]
    text = json.dumps(places, indent=1)
    (folder / "places.json").write_text(text + "\n", encoding="utf-8")


def sheets_of(plan, facts):
    """Gives each page that the film shows."""
    alone = facts["faults"]["official"]["gibbon"]["alone"]
    sheets = {("gibbon", page, side) for page in alone for side in SIDES}
    for shot in plan["shots"]:
        for view in shot.get("views", []) if shot["kind"] == "pages" else []:
            for side in SIDES:
                for name in view[side]:
                    book, _, page = name.rpartition("-")
                    sheets.add((book, int(page), side))
    return sheets
