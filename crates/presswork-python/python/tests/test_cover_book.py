"""The facts of the book for a cover, and the cover that a new project gets."""

import json
import os
import subprocess
import sys
from pathlib import Path
from typing import cast

import pytest

from presswork.cover import Book, BookError, book, inch

TEMPLATE = Path(__file__).parents[2] / "templates" / "cover.py"
FACTS: dict[str, object] = {
    "title": "Candle Making",
    "author": "Ann Lee",
    "publisher": "Field Press",
    "isbn": "978-3-16-148410-0",
    "trim": [396.0, 612.0],
    "pages": 212,
}


def test_the_facts_of_the_book_come_from_the_file_of_presswork(tmp_path: Path) -> None:
    _ = (tmp_path / "book.json").write_text(json.dumps(FACTS), encoding="utf-8")
    expected = Book(
        "Candle Making", "Ann Lee", "Field Press", "978-3-16-148410-0", (396.0, 612.0), 212
    )
    assert book(tmp_path) == expected
    assert book(tmp_path).trim == (inch(5.5), inch(8.5))


def test_a_folder_without_the_file_names_presswork(tmp_path: Path) -> None:
    with pytest.raises(BookError, match="Presswork writes it"):
        _ = book(tmp_path)


def test_a_file_without_the_pages_is_a_clear_error(tmp_path: Path) -> None:
    facts = {name: value for name, value in FACTS.items() if name != "pages"}
    _ = (tmp_path / "book.json").write_text(json.dumps(facts), encoding="utf-8")
    with pytest.raises(BookError, match="pages"):
        _ = book(tmp_path)


def build(folder: Path, facts: dict[str, object], fonts: Path) -> subprocess.CompletedProcess[str]:
    (folder / "fonts").mkdir(parents=True, exist_ok=True)
    for font in fonts.iterdir():
        _ = (folder / "fonts" / font.name).write_bytes(font.read_bytes())
    _ = (folder / "cover.py").write_text(TEMPLATE.read_text(encoding="utf-8"), encoding="utf-8")
    _ = (folder / "book.json").write_text(json.dumps(facts), encoding="utf-8")
    command = [sys.executable, "-m", "presswork.cover", str(folder / "cover.py")]
    environment = os.environ | {"PRESSWORK_COVER_EVENTS": "1", "SOURCE_DATE_EPOCH": "946684800"}
    return subprocess.run(command, capture_output=True, text=True, env=environment, check=False)


def report_of(done: subprocess.CompletedProcess[str]) -> dict[str, object]:
    assert done.returncode == 0, done.stderr
    event = cast("dict[str, dict[str, object]]", json.loads(done.stderr.splitlines()[-1]))
    return event["cover"]


def test_the_cover_of_a_new_book_has_no_problem(tmp_path: Path, book_fonts: Path) -> None:
    done = build(tmp_path, FACTS, book_fonts)

    report = report_of(done)
    assert report["problems"] == []
    assert cast("dict[str, str]", report["facts"])["barcode"] == "9783161484100"
    assert sorted(path.name for path in (tmp_path / "out").iterdir()) == [
        "cover.pdf",
        "cover.png",
        "front.png",
    ]


def test_a_thin_book_without_an_isbn_has_an_empty_spine(tmp_path: Path, book_fonts: Path) -> None:
    facts = FACTS | {"isbn": "", "pages": 24, "publisher": ""}

    done = build(tmp_path, facts, book_fonts)

    report = report_of(done)
    assert report["problems"] == []
    assert "barcode" not in cast("dict[str, str]", report["facts"])


def test_a_long_title_stays_inside_the_safety_lines(tmp_path: Path, book_fonts: Path) -> None:
    title = "A Complete Account of the Making of Candles in the Kitchens of the Old Towns"

    done = build(tmp_path, FACTS | {"title": title}, book_fonts)

    assert report_of(done)["problems"] == []
