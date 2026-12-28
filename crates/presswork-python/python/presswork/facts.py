"""The answer of the Presswork program to a request, as JSON gives it."""

from typing import NotRequired, TypedDict


class Request(TypedDict):
    """A document to typeset. Without `main`, it is the main file of the project."""

    root: str
    main: NotRequired[str]
    text: NotRequired[str]
    inputs: NotRequired[dict[str, str]]


class PlaceFacts(TypedDict):
    """A place in a source file."""

    file: str
    line: int
    column: int


class RunFacts(TypedDict):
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


class SettingFacts(TypedDict):
    """The setting of a line in its paragraph."""

    index: int
    count: int
    x: float
    width: float
    natural: float
    ratio: float
    extra: float
    end: str


class LineFacts(TypedDict):
    """A line of text."""

    part: str
    paragraph: int | None
    baseline: float
    ascent: float
    descent: float
    text: str
    runs: list[RunFacts]
    setting: SettingFacts | None
    source: PlaceFacts | None


class SpaceFacts(TypedDict):
    """A vertical space."""

    x: float
    y: float
    amount: float
    cause: str
    source: PlaceFacts | None


class DrawingFacts(TypedDict):
    """An image or a shape."""

    kind: str
    x: float
    y: float
    width: float
    height: float


class MarginFacts(TypedDict):
    """The margins of a page."""

    left: float
    top: float
    right: float
    bottom: float


class PageFacts(TypedDict):
    """A page with its content."""

    number: int
    label: str
    width: float
    height: float
    margin: MarginFacts
    lines: list[LineFacts]
    spaces: list[SpaceFacts]
    drawings: list[DrawingFacts]


class LabelFacts(TypedDict):
    """An element with a label."""

    name: str
    page: int
    x: float
    y: float
    text: str


class MessageFacts(TypedDict):
    """A warning or an error."""

    severity: str
    text: str
    hints: list[str]
    file: str | None
    line: int | None


class Answer(TypedDict):
    """The pages of a document, or the problem with the request."""

    problem: NotRequired[str]
    messages: list[MessageFacts]
    pages: list[PageFacts]
    labels: list[LabelFacts]
