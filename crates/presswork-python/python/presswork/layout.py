"""The pages of a document, as Presswork typeset them.

All lengths are in points. A place on a page starts at the top left corner.
"""

import re
from collections import defaultdict
from dataclasses import dataclass, field
from difflib import get_close_matches
from functools import cached_property, lru_cache
from typing import TYPE_CHECKING, override

if TYPE_CHECKING:
    from collections.abc import Iterator, Mapping, Sequence

    from presswork.facts import (
        Answer,
        LineFacts,
        MessageFacts,
        PageFacts,
        PlaceFacts,
        ProblemFacts,
    )

MM = 72 / 25.4
"""One millimeter in points."""

_SHOWN_LETTERS = 40
_SHOWN_ITEMS = 5
_SHOWN_SOURCE = 100
_SHOWN_BEFORE = 60
_HYPHENS = ("\u00ad", "\u2010", "-")
_SPACES = re.compile(r"\s+")
# The signs that a test can write as in Typst, and the signs that Typst prints.
_WRITTEN = re.compile(r"\s+|---|--|\.\.\.|-|'|\"")
_PRINTED = {
    "---": "(?:---|\u2014)",
    "--": "(?:--|\u2013)",
    "...": r"(?:\.\.\.|\u2026)",
    "-": "[-\u2010\u2212]",
    "'": "['\u2018\u2019\u201a\u2039\u203a]",
    '"': '["\u201c\u201d\u201e\u00ab\u00bb]',
}


def _plain(text: str) -> str:
    return _SPACES.sub(" ", text).strip()


@lru_cache
def _search(words: str) -> re.Pattern[str]:
    """Find words as a test writes them.

    A straight quotation mark, `--`, `---`, and `...` also find the typographic signs.
    A typographic sign finds only itself.
    """
    words = words.strip()
    pattern: list[str] = []
    end = 0
    for sign in _WRITTEN.finditer(words):
        pattern += [re.escape(words[end : sign.start()]), _PRINTED.get(sign[0], r"\s+")]
        end = sign.end()
    return re.compile("".join([*pattern, re.escape(words[end:])]))


def _has(text: str, words: str) -> bool:
    return _search(words).search(text) is not None


def shortened(text: str) -> str:
    """Give the start of a text, with complete words."""
    if len(text) <= _SHOWN_LETTERS:
        return text
    start = text[:_SHOWN_LETTERS]
    words = start.rpartition(" ")[0] or start[:-1]
    return f"{words.rstrip(' .,;:')}…"


def _short(text: str) -> str:
    return repr(shortened(_plain(text)))


@dataclass(frozen=True)
class Place:
    """A place in a source file. The first line and the first column are 1."""

    file: str
    line: int
    column: int

    @override
    def __str__(self) -> str:
        return f"{self.file}:{self.line}"


@dataclass(frozen=True)
class Run:
    """A piece of text with one font."""

    text: str
    x: float
    baseline: float
    width: float
    size: float
    font: str
    weight: int
    style: str
    color: str | None

    @property
    def right(self) -> float:
        """The right edge."""
        return self.x + self.width


@dataclass(frozen=True)
class Setting:
    """How Typst set a line of a paragraph."""

    index: int
    count: int
    x: float
    width: float
    natural: float
    ratio: float
    extra: float
    end: str


@dataclass(frozen=True, eq=False)
class Line:
    """A line of text.

    The part shows where the line is: "text", "heading", "caption", "contents",
    "note", "header", or "footer".
    """

    page: Page
    part: str
    text: str
    baseline: float
    ascent: float
    descent: float
    runs: tuple[Run, ...]
    setting: Setting | None
    source: Place | None
    paragraph_number: int | None

    @override
    def __repr__(self) -> str:
        return f"<line {_short(self.text)} on page {self.page.label}>"

    def __contains__(self, words: str) -> bool:
        """Return whether the line has these words."""
        return _has(self.text, words)

    @cached_property
    def _printed(self) -> tuple[Run, ...]:
        return tuple(run for run in self.runs if run.text.strip()) or self.runs

    @cached_property
    def _main(self) -> Run:
        # The number of a note can have a different font.
        return max(self._printed, key=lambda run: len(run.text))

    @property
    def left(self) -> float:
        """The left edge of the text."""
        return min(run.x for run in self._printed)

    @property
    def right(self) -> float:
        """The right edge of the text."""
        return max(run.right for run in self._printed)

    @property
    def width(self) -> float:
        """The width of the text."""
        return self.right - self.left

    @property
    def center(self) -> float:
        """The middle between the left and the right edge of the text."""
        return (self.left + self.right) / 2

    @property
    def top(self) -> float:
        """The top edge of the line."""
        return self.baseline - self.ascent

    @property
    def space_above(self) -> float | None:
        """The space to the line before it. The first line of a page or a column has none."""
        before = None
        for line in self.page.body:
            if line is self:
                break
            before = line
        if before is None or before.baseline >= self.baseline:
            return None
        return self.top - before.bottom

    @property
    def bottom(self) -> float:
        """The bottom edge of the line."""
        return self.baseline + self.descent

    @property
    def size(self) -> float:
        """The type size of most of the text."""
        return self._main.size

    @property
    def font(self) -> str:
        """The font of most of the text."""
        return self._main.font

    @property
    def weight(self) -> int:
        """The font weight of most of the text. Regular is 400 and bold is 700."""
        return self._main.weight

    @property
    def style(self) -> str:
        """The font style of most of the text: "normal", "italic", or "oblique"."""
        return self._main.style

    @property
    def color(self) -> str | None:
        """The color of most of the text."""
        return self._main.color

    @property
    def indent(self) -> float:
        """The space between the left edge of the column and the text."""
        return self.left - self._in_paragraph.x

    @property
    def ratio(self) -> float:
        """The change of the spaces in a justified line.

        -1 is the smallest permitted space, 0 is the natural space, and 1 is the
        largest permitted space.
        """
        return self._in_paragraph.ratio

    @property
    def is_first(self) -> bool:
        """The line starts its paragraph."""
        return self._in_paragraph.index == 0

    @property
    def is_last(self) -> bool:
        """The line ends its paragraph."""
        return self._in_paragraph.index == self._in_paragraph.count - 1

    @property
    def is_hyphenated(self) -> bool:
        """The line ends in the middle of a word."""
        return self._in_paragraph.end == "hyphen"

    @property
    def _in_paragraph(self) -> Setting:
        if self.setting is None:
            message = f"{self!r} is not a line of a paragraph"
            raise ValueError(message)
        return self.setting


@dataclass(frozen=True, eq=False)
class Paragraph:
    """The lines of a paragraph. They can be on two or more pages."""

    lines: tuple[Line, ...]

    @override
    def __repr__(self) -> str:
        return f"<paragraph {_short(self.text)} on page {self.pages[0].label}>"

    def __contains__(self, words: str) -> bool:
        """Return whether the paragraph has these words. They can go across lines."""
        return _has(self.text, words)

    @cached_property
    def text(self) -> str:
        """The text without the hyphens that the layout added."""
        parts: list[str] = []
        for line in self.lines:
            text = line.text
            end = line.setting.end if line.setting else "word"
            if end == "hyphen" and text.endswith(_HYPHENS):
                text = text[:-1]
            elif end in {"word", "break"}:
                text += " "
            parts.append(text)
        return _plain("".join(parts))

    @property
    def pages(self) -> list[Page]:
        """The pages with lines of this paragraph."""
        return list(dict.fromkeys(line.page for line in self.lines))


@dataclass(frozen=True)
class Space:
    """A vertical space between two lines or blocks.

    The cause is the setting that gives the space: "leading", "paragraph",
    "above", "below", or "v".
    """

    x: float
    y: float
    amount: float
    cause: str
    source: Place | None


@dataclass(frozen=True)
class Drawing:
    """An image, a line, a rectangle, or a curve."""

    kind: str
    x: float
    y: float
    width: float
    height: float


@dataclass(frozen=True)
class Margin:
    """The margins of a page."""

    left: float
    top: float
    right: float
    bottom: float


@dataclass(frozen=True)
class Area:
    """A rectangle on a page."""

    left: float
    top: float
    right: float
    bottom: float

    @property
    def width(self) -> float:
        """The space between the left and the right edge."""
        return self.right - self.left

    @property
    def height(self) -> float:
        """The space between the top and the bottom edge."""
        return self.bottom - self.top


@dataclass(frozen=True, eq=False)
class Page:
    """A page.

    The number is the place of the page in the document. The label is the page
    number that a reader sees.
    """

    number: int
    label: str
    width: float
    height: float
    margin: Margin
    spaces: tuple[Space, ...]
    drawings: tuple[Drawing, ...]
    lines: list[Line] = field(default_factory=list)

    @override
    def __repr__(self) -> str:
        return f"<page {self.label}>"

    def __contains__(self, words: str) -> bool:
        """Return whether a line of the page has these words."""
        return any(words in line for line in self.lines)

    @property
    def area(self) -> Area:
        """The area for the text, between the margins."""
        margin = self.margin
        return Area(
            left=margin.left,
            top=margin.top,
            right=self.width - margin.right,
            bottom=self.height - margin.bottom,
        )

    def _part(self, *parts: str) -> list[Line]:
        return [line for line in self.lines if line.part in parts]

    @property
    def body(self) -> list[Line]:
        """The lines without the notes, the header, and the footer."""
        return self._part("text", "heading", "caption", "contents")

    @property
    def headings(self) -> list[Line]:
        """The lines of the headings."""
        return self._part("heading")

    @property
    def notes(self) -> list[Line]:
        """The lines of the footnotes."""
        return self._part("note")

    @property
    def header(self) -> list[Line]:
        """The lines above the text area."""
        return self._part("header")

    @property
    def footer(self) -> list[Line]:
        """The lines below the text area."""
        return self._part("footer")

    @property
    def is_right_hand(self) -> bool:
        """The page is at the right in a book that opens to the left."""
        return self.number % 2 == 1

    @property
    def is_empty(self) -> bool:
        """The page has only a header or a footer, or no content."""
        return not self.body and not self.notes and not self.drawings


@dataclass(frozen=True)
class Label:
    """An element with a label, and its place."""

    name: str
    page: Page
    x: float
    y: float
    text: str


@dataclass(frozen=True)
class Message:
    """A warning or an error from Typst."""

    severity: str
    text: str
    hints: tuple[str, ...]
    place: Place | None
    source: str | None
    length: int

    @property
    def file(self) -> str | None:
        """The file with the fault."""
        return self.place.file if self.place else None

    @property
    def line(self) -> int | None:
        """The line with the fault. The first line is 1."""
        return self.place.line if self.place else None

    @override
    def __str__(self) -> str:
        place = f"{self.place}: " if self.place else ""
        parts = [f"{place}{self.severity}: {self.text}", *self._shown_source()]
        parts += [f"  hint: {hint}" for hint in self.hints]
        return "\n".join(parts)

    def _shown_source(self) -> list[str]:
        """Show the line, with a mark below the fault."""
        if self.source is None or self.place is None:
            return []
        before = self.place.column - 1
        start = max(0, before - _SHOWN_BEFORE)
        mark = " " * (before - start) + "^" * max(1, self.length)
        line = self.source.replace("\t", " ")[start:]
        return [f"  {text[:_SHOWN_SOURCE].rstrip()}" for text in (line, mark)]


@dataclass(frozen=True, eq=False)
class Problem:
    """A fault that the typesetting checks of Presswork found.

    The kind is the name of the check, for example "widow" or "outside-margins".
    """

    kind: str
    page: Page | None
    source: Place | None
    measured: dict[str, str | int]

    @override
    def __repr__(self) -> str:
        page = f" on page {self.page.label}" if self.page else ""
        source = f" from {self.source}" if self.source else ""
        measured = "".join(f" {name}={value}" for name, value in self.measured.items())
        return f"<{self.kind}{page}{source}{measured}>"


class NotFoundError(LookupError):
    """No part of the document, or more than one part, agrees with the search."""


class Layout:
    """All pages of a document."""

    def __init__(self, answer: Answer) -> None:
        """Read the answer of the Presswork program."""
        self.messages: list[Message] = [_message(message) for message in answer["messages"]]
        self.pages: list[Page] = [_page(page) for page in answer["pages"]]
        self.labels: Mapping[str, Label] = _Labels(
            (
                label["name"],
                Label(
                    name=label["name"],
                    page=self.pages[label["page"] - 1],
                    x=label["x"],
                    y=label["y"],
                    text=label["text"],
                ),
            )
            for label in answer["labels"]
        )
        self.problems: list[Problem] = [
            _problem(self.pages, problem) for problem in answer["problems"]
        ]
        """The faults that the typesetting checks of the project found."""

    @override
    def __repr__(self) -> str:
        return f"<layout with {len(self.pages)} pages>"

    def __iter__(self) -> Iterator[Page]:
        """Go through the pages."""
        return iter(self.pages)

    @property
    def warnings(self) -> list[Message]:
        """The warnings from Typst."""
        return [message for message in self.messages if message.severity == "warning"]

    @property
    def errors(self) -> list[Message]:
        """The errors from Typst. A document with an error has no pages."""
        return [message for message in self.messages if message.severity == "error"]

    @cached_property
    def lines(self) -> list[Line]:
        """All lines, page by page."""
        return [line for page in self.pages for line in page.lines]

    @cached_property
    def paragraphs(self) -> list[Paragraph]:
        """All paragraphs of the text."""
        lines: defaultdict[int, list[Line]] = defaultdict(list)
        for line in self.lines:
            if line.paragraph_number is not None:
                lines[line.paragraph_number].append(line)
        return [Paragraph(tuple(group)) for group in lines.values()]

    @property
    def headings(self) -> list[Line]:
        """The lines of the headings."""
        return [line for page in self.pages for line in page.headings]

    def page(self, label: str | int) -> Page:
        """Find the page with this printed page number.

        Raises:
            NotFoundError: No page, or more than one page, has this number.
        """
        found = [page for page in self.pages if page.label == str(label)]
        return _only(found, f"page {label}", self.pages)

    def line(self, words: str, part: str | None = None) -> Line:
        """Find the only line with these words.

        Args:
            words: Words of the line. Each kind of space is the same.
            part: The part of the page, if the words are also in a different part.

        Raises:
            NotFoundError: No line, or more than one line, has the words.
        """
        found = [line for line in self.lines_with(words) if part in {None, line.part}]
        if not found and any(words in paragraph for paragraph in self.paragraphs):
            message = (
                f"No line has all the words {_quoted(words)}, because they go across two lines. "
                "Search for fewer words, or use paragraph()."
            )
            raise NotFoundError(message)
        headings = [line for line in found if line.part == "heading"]
        if part is None and len(found) > 1 and len(headings) == 1:
            message = (
                f"There is more than one line with {_quoted(words)}. "
                'Write part="heading" to find only the heading.'
            )
            raise NotFoundError(message)
        return _only(found, f"line with {_quoted(words)}", self._near(words))

    def lines_with(self, words: str) -> list[Line]:
        """Find all lines with these words."""
        return [line for line in self.lines if words in line]

    def paragraph(self, words: str) -> Paragraph:
        """Find the only paragraph with these words. They can go across lines.

        Raises:
            NotFoundError: No paragraph, or more than one, has the words.
        """
        found = [paragraph for paragraph in self.paragraphs if words in paragraph]
        return _only(found, f"paragraph with {_quoted(words)}", self._near(words))

    def _near(self, words: str) -> list[Line]:
        first = _plain(words).split(" ")[0]
        return [line for line in self.lines if first and first in line]


class _Labels(dict[str, Label]):
    """The labels of a document. A search for an unknown label names the nearest one."""

    def __missing__(self, name: str) -> Label:
        """Report that the document does not have this label."""
        near = get_close_matches(name, self, n=1) or list(self)[:_SHOWN_ITEMS]
        message = f"There is no label <{name}>."
        if near:
            message += f" The nearest are: {', '.join(f'<{label}>' for label in near)}"
        raise NotFoundError(message)


def _only[T](found: Sequence[T], what: str, near: Sequence[object]) -> T:
    if len(found) == 1:
        return found[0]
    if found:
        message = f"There is more than one {what}: {_list(found)}"
    else:
        message = f"There is no {what}."
        if near:
            message += f" The nearest are: {_list(near)}"
    raise NotFoundError(message)


def _list(items: Sequence[object]) -> str:
    return ", ".join(_in_words(item) for item in items[:_SHOWN_ITEMS])


def _in_words(item: object) -> str:
    match item:
        case Line(text=text, page=page):
            return f"{_quoted(shortened(_plain(text)))} on page {page.label}"
        case Paragraph(text=text, pages=pages):
            return f"{_quoted(shortened(_plain(text)))} on page {pages[0].label}"
        case Page(label=label):
            return f"page {label}"
        case _:
            return repr(item)


def _quoted(words: str) -> str:
    return f"\u201c{words}\u201d"


def _place(facts: PlaceFacts | None) -> Place | None:
    return Place(**facts) if facts else None


def _message(facts: MessageFacts) -> Message:
    return Message(
        severity=facts["severity"],
        text=facts["text"],
        hints=tuple(facts["hints"]),
        place=_place(facts["place"]),
        source=facts["source"],
        length=facts["length"],
    )


def _problem(pages: Sequence[Page], facts: ProblemFacts) -> Problem:
    known = {"kind", "page", "source"}
    return Problem(
        kind=facts["kind"],
        page=pages[facts["page"] - 1] if facts["page"] else None,
        source=_place(facts["source"]),
        measured={
            name: value
            for name, value in facts.items()
            if name not in known and isinstance(value, str | int)
        },
    )


def _page(facts: PageFacts) -> Page:
    page = Page(
        number=facts["number"],
        label=facts["label"],
        width=facts["width"],
        height=facts["height"],
        margin=Margin(**facts["margin"]),
        spaces=tuple(
            Space(
                x=space["x"],
                y=space["y"],
                amount=space["amount"],
                cause=space["cause"],
                source=_place(space["source"]),
            )
            for space in facts["spaces"]
        ),
        drawings=tuple(Drawing(**drawing) for drawing in facts["drawings"]),
    )
    page.lines.extend(_line(page, line) for line in facts["lines"])
    return page


def _line(page: Page, facts: LineFacts) -> Line:
    return Line(
        page=page,
        part=facts["part"],
        text=facts["text"].replace("\u00ad", "-"),
        baseline=facts["baseline"],
        ascent=facts["ascent"],
        descent=facts["descent"],
        runs=tuple(Run(**run) for run in facts["runs"]),
        setting=Setting(**facts["setting"]) if facts["setting"] else None,
        source=_place(facts["source"]),
        paragraph_number=facts["paragraph"],
    )
