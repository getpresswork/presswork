"""The facts of the book that its cover needs.

Presswork writes them in `book.json` next to the cover script before each build. So the spine
follows the count of pages, and the cover has the title and the ISBN of the book.
"""

import json
from dataclasses import dataclass
from pathlib import Path
from typing import cast

FILE = "book.json"


@dataclass(frozen=True)
class Book:
    """The book of a cover."""

    title: str
    author: str
    publisher: str
    isbn: str
    """Empty if the book has no ISBN."""
    trim: tuple[float, float]
    """The width and the height of a page in points."""
    pages: int


class BookError(Exception):
    """The facts of the book are not there, or a fact has the wrong form."""


def book(folder: str | Path) -> Book:
    """Read the facts that Presswork wrote in the folder of the cover."""
    path = Path(folder) / FILE
    try:
        facts = cast("dict[str, object]", json.loads(path.read_text(encoding="utf-8")))
        width, height = cast("list[float]", facts["trim"])
        return Book(
            title=str(facts["title"]),
            author=str(facts["author"]),
            publisher=str(facts["publisher"]),
            isbn=str(facts["isbn"]),
            trim=(float(width), float(height)),
            pages=int(cast("int", facts["pages"])),
        )
    except FileNotFoundError:
        message = f"{path} is not there. Presswork writes it when it builds the cover."
        raise BookError(message) from None
    except (KeyError, TypeError, ValueError) as error:
        message = f"{path} does not give the facts of a book: {error}"
        raise BookError(message) from error
