"""Explain in words why an assertion about the pages is false.

Pytest shows the numbers and the names of an assertion. A person who writes a book wants to
know which line of which page is wrong, and how far. So this module reads the assertion again,
finds the line or the page that it measures, and gives the facts for a sentence.
"""

import ast
import operator
from collections.abc import Mapping
from dataclasses import dataclass
from typing import TYPE_CHECKING, Literal, NotRequired, TypedDict, cast

from presswork.layout import MM, Area, Label, Layout, Line, Margin, Page, Paragraph, shortened
from presswork.values import Length

if TYPE_CHECKING:
    from collections.abc import Callable, Container
    from types import FrameType

type Scope = Mapping[str, object]
type Relation = Literal["equal", "different", "more", "at-least", "less", "at-most"]

_MOST_DIGITS = 3
_POSITIONS = {"left", "right", "center", "top", "bottom", "baseline"}
_LENGTHS = {*_POSITIONS, "width", "height", "indent", "space_above"}
_SEARCHES = {"line", "page", "paragraph"}
_UNITS = {"pt", "mm", "cm", "inch"}
_RELATIONS: dict[type[ast.cmpop], Relation] = {
    ast.Eq: "equal",
    ast.Is: "equal",
    ast.NotEq: "different",
    ast.IsNot: "different",
    ast.Gt: "more",
    ast.GtE: "at-least",
    ast.Lt: "less",
    ast.LtE: "at-most",
}
_SIGNS: dict[type[ast.cmpop], object] = {
    ast.Eq: operator.eq,
    ast.NotEq: operator.ne,
    ast.Is: operator.is_,
    ast.IsNot: operator.is_not,
    ast.Gt: operator.gt,
    ast.GtE: operator.ge,
    ast.Lt: operator.lt,
    ast.LtE: operator.le,
}
_MIRRORED: dict[Relation, Relation] = {
    "more": "less",
    "at-least": "at-most",
    "less": "more",
    "at-most": "at-least",
}


class Finding(TypedDict):
    """What a test measured, and what it wants. Lengths are in millimeters.

    The measure is the name of the attribute, `space` for the space between two places,
    `words` for a search, or `value` for all other expressions.
    """

    measure: str
    value: str | float | bool
    source: str
    """The expression in the test."""
    unit: NotRequired[Literal["mm", "pt"]]
    digits: NotRequired[int]
    words: NotRequired[str]
    """The start of the text of the line or the paragraph."""
    page: NotRequired[str]
    other: NotRequired[str]
    """The words of the second line, for the space between two lines."""
    relation: NotRequired[Relation]
    wanted: NotRequired[str | float]


@dataclass(frozen=True)
class Explanation:
    """The facts about an assertion, and the place on the page that it measures."""

    finding: Finding
    page: Page | None = None
    marks: tuple[Area, ...] = ()


@dataclass(frozen=True)
class _Read:
    """An attribute of a part of the document that the test reads."""

    subject: Line | Page | Paragraph | Label
    name: str


class _Unknown(Exception):  # noqa: N818  # It is not a fault. The sentence is then a simple one.
    """The expression has a part that this module does not calculate again."""


def explain(frame: FrameType, statement: ast.Assert) -> Explanation | None:
    """Give the facts about a false assertion, or nothing if it does not measure the pages."""
    scope = {**frame.f_globals, **frame.f_locals}
    return _find(statement.test, scope)


def measured(frame: FrameType, statement: ast.Assert) -> Finding | None:
    """Give the measurement of an assertion that is true or false.

    There is none if the test already has the value, as in `page.label == "12"`.
    """
    scope = {**frame.f_globals, **frame.f_locals}
    match statement.test:
        case ast.Compare(left=left, ops=ops, comparators=comparators):
            sides = [left, *comparators]
        case _:
            return None
    try:
        for first, sign, second in zip(sides, ops, sides[1:], strict=False):
            if isinstance(sign, ast.In | ast.NotIn):
                return None
            is_written = isinstance(sign, ast.Eq | ast.Is) and _is_written(second)
            if is_written and _holds(sign, _value(first, scope), _value(second, scope)):
                continue
            if (found := _comparison(first, sign, second, scope)) is not None:
                return found.finding
    except _Unknown, AttributeError, LookupError, TypeError, ValueError:
        pass
    return None


def result(node: ast.expr, value: object, scope: Scope) -> Finding | None:
    """Give the measurement that a test keeps in a name, as in `space = after.top - line.bottom`."""
    is_length = isinstance(value, float | int) and not isinstance(value, bool)
    is_measured = _read(node, scope) is not None or _space(node, scope) is not None
    if not is_length or not is_measured:
        return None
    found = _measured(node, value, "different", 0, scope)
    return None if found is None else found.finding


def _is_written(node: ast.expr) -> bool:
    """Whether the test has this value in its text."""
    return not any(isinstance(part, ast.Attribute) for part in ast.walk(node))


def _find(test: ast.expr, scope: Scope) -> Explanation | None:
    match test:
        case ast.BoolOp(op=ast.And(), values=values):
            # The first false part ends the assertion.
            return next((found for value in values if (found := _false(value, scope))), None)
        case _:
            return _false(test, scope)


def _false(test: ast.expr, scope: Scope) -> Explanation | None:
    """Give the facts if this part is false."""
    try:
        match test:
            case ast.Compare(left=left, ops=ops, comparators=comparators):
                sides = [left, *comparators]
                for first, sign, second in zip(sides, ops, sides[1:], strict=False):
                    if not _holds(sign, _value(first, scope), _value(second, scope)):
                        return _comparison(first, sign, second, scope)
                return None
            case ast.UnaryOp(op=ast.Not(), operand=operand):
                return _truth(operand, scope, wanted=False)
            case _:
                return _truth(test, scope, wanted=True)
    except _Unknown, AttributeError, LookupError, TypeError, ValueError:
        return None


def _holds(sign: ast.cmpop, left: object, right: object) -> bool:
    if isinstance(sign, ast.In | ast.NotIn):
        return (left in cast("Container[object]", right)) == isinstance(sign, ast.In)
    compare = cast("Callable[[object, object], object]", _SIGNS[type(sign)])
    return bool(compare(left, right))


def _truth(test: ast.expr, scope: Scope, *, wanted: bool) -> Explanation | None:
    read = _read(test, scope)
    value = _value(test, scope)
    if read is None or not isinstance(value, bool) or value == wanted:
        return None
    found: Finding = {"measure": read.name, "value": value, "source": ast.unparse(test)}
    return _explained({**found, **_place(read)}, read)


def _comparison(
    first: ast.expr, sign: ast.cmpop, second: ast.expr, scope: Scope
) -> Explanation | None:
    left, right = _value(first, scope), _value(second, scope)
    if isinstance(sign, ast.In | ast.NotIn):
        return _search(first, sign, right, left)
    relation = _RELATIONS[type(sign)]
    if _read(first, scope) is None and _read(second, scope) is not None:
        # `20 < line.left` measures the line.
        first, left, right = second, right, left
        relation = _MIRRORED.get(relation, relation)
    if isinstance(left, Page) and isinstance(right, Page):
        found: Finding = {"measure": "page", "value": left.label, "source": ast.unparse(first)}
        read = _read(first, scope)
        if read is not None and not isinstance(read.subject, Page):
            found["words"] = _words(read.subject)
        found = {**found, "relation": relation, "wanted": right.label}
        return _explained(found, read or _Read(left, "page"))
    return _measured(first, left, relation, right, scope)


def _search(first: ast.expr, sign: ast.cmpop, right: object, left: object) -> Explanation | None:
    if not isinstance(left, str) or not isinstance(right, Line | Page | Paragraph):
        return None
    found: Finding = {
        "measure": "words",
        "value": isinstance(sign, ast.NotIn),
        "source": ast.unparse(first),
        "wanted": left,
        **_place(read := _Read(right, "words")),
    }
    return _explained(found, read)


def _measured(
    first: ast.expr, left: object, relation: Relation, right: object, scope: Scope
) -> Explanation | None:
    read = _read(first, scope)
    if read is not None and read.name == "label":
        read = _on_page(first, scope) or read
    space = _space(first, scope)
    reads = (read,) if read is not None else space or ()
    if not isinstance(left, str | float | int):
        return None
    found: Finding = {"measure": "value", "value": left, "source": ast.unparse(first)}
    if read is not None and read.name == "page":
        found = {**found, "measure": "page", "words": _words(read.subject)}
    elif read is not None:
        found = {**found, "measure": read.name, **_place(read)}
    elif space is not None:
        found = {**found, "measure": "space", **_place(space[0])}
        if _words(space[0].subject) != (other := _words(space[1].subject)):
            found["other"] = other
    found["relation"] = relation
    wanted = _number(right)
    if wanted is None or isinstance(left, str | bool):
        found["wanted"] = right if isinstance(right, str) else repr(right)
        return _explained(found, *reads)
    is_length = space is not None or (read is not None and read.name in _LENGTHS)
    factor = 1 / MM if is_length else 1
    if is_length:
        found["unit"] = "mm"
    elif read is not None and read.name == "size":
        found["unit"] = "pt"
    value, wanted = left * factor, wanted * factor
    digits = _digits(value, wanted, whole=isinstance(left, int) and not is_length)
    found["value"], found["wanted"] = round(value, digits), round(wanted, digits)
    found["digits"] = digits
    return _explained(found, *reads)


def _explained(finding: Finding, *reads: _Read) -> Explanation:
    """Add the page that the test measured, with the places on it."""
    pages = [_page(read.subject) for read in reads]
    page = pages[0] if pages else None
    on_page = [read for read, other in zip(reads, pages, strict=True) if other is page]
    marks = [mark for read in on_page if (mark := _area(read.subject)) is not None]
    return Explanation(finding, page, tuple(marks))


def _page(subject: Line | Page | Paragraph | Label) -> Page:
    if isinstance(subject, Page):
        return subject
    return subject.pages[0] if isinstance(subject, Paragraph) else subject.page


def _area(subject: Line | Page | Paragraph | Label) -> Area | None:
    """Give the rectangle around a part of a page. A label is only a point."""
    if isinstance(subject, Page):
        return None
    if isinstance(subject, Label):
        return Area(subject.x, subject.y, subject.x, subject.y)
    if isinstance(subject, Line):
        lines = [subject]
    else:
        lines = [line for line in subject.lines if line.page is subject.pages[0]]
    return Area(
        left=min(line.left for line in lines),
        top=min(line.top for line in lines),
        right=max(line.right for line in lines),
        bottom=max(line.bottom for line in lines),
    )


def _digits(value: float, wanted: float, *, whole: bool) -> int:
    """Give the number of decimals that shows the difference."""
    first = 0 if whole and float(wanted).is_integer() else 1
    for digits in range(first, _MOST_DIGITS):
        if round(value, digits) != round(wanted, digits):
            return digits
    return first if value == wanted else _MOST_DIGITS


def _number(value: object) -> float | None:
    """Give a number, also of `pytest.approx` and of a length."""
    if isinstance(value, Length):
        return value.measured()
    if isinstance(value, float | int) and not isinstance(value, bool):
        return value
    expected: object = getattr(value, "expected", None)
    return expected if isinstance(expected, float | int) else None


def _space(node: ast.expr, scope: Scope) -> tuple[_Read, _Read] | None:
    """Give the two places of a space, for `second.top - first.bottom`."""
    match node:
        case ast.BinOp(op=ast.Sub(), left=second, right=first):
            pass
        case _:
            return None
    start, end = _read(first, scope), _read(second, scope)
    if start is None or end is None or not {start.name, end.name} <= _POSITIONS:
        return None
    return start, end


def _read(node: ast.expr, scope: Scope) -> _Read | None:
    match node:
        case ast.Attribute(value=owner, attr=name):
            pass
        case _:
            return None
    try:
        subject = _value(owner, scope)
    except _Unknown:
        return None
    if isinstance(subject, Line | Page | Paragraph | Label):
        return _Read(subject, name)
    return None


def _on_page(first: ast.expr, scope: Scope) -> _Read | None:
    """Give the line for `line.page.label`, because its words say more than a page number."""
    owner = first.value if isinstance(first, ast.Attribute) else first
    read = _read(owner, scope)
    return read if read is not None and read.name == "page" else None


def _place(read: _Read) -> Finding:
    """Give the words and the page of a part of the document."""
    subject = read.subject
    if isinstance(subject, Page):
        found = {"page": subject.label}
    else:
        found = {"words": _words(subject), "page": _page(subject).label}
    return cast("Finding", cast("object", found))


def _words(subject: Line | Page | Paragraph | Label) -> str:
    if isinstance(subject, Page):
        return ""
    text = subject.name if isinstance(subject, Label) else " ".join(subject.text.split())
    return shortened(text)


def _value(node: ast.expr, scope: Scope) -> object:
    """Calculate an expression again, if this can have no side effect."""
    match node:
        case ast.Constant(value=value):
            found: object = value
        case ast.Name(id=name) if name in scope:
            found = scope[name]
        case ast.Attribute(value=owner, attr=name):
            found = _attribute(_value(owner, scope), name)
        case ast.Subscript(value=owner, slice=index):
            found = _item(_value(owner, scope), _value(index, scope))
        case ast.UnaryOp(op=ast.USub(), operand=operand):
            found = _negative(_value(operand, scope))
        case ast.BinOp(left=left, op=sign, right=right):
            found = _calculate(sign, _value(left, scope), _value(right, scope))
        case ast.Call(func=function, args=args, keywords=[]):
            found = _call(function, [_value(arg, scope) for arg in args], scope)
        case _:
            raise _Unknown(ast.unparse(node))
    return found


def _item(owner: object, index: object) -> object:
    if isinstance(owner, dict | list | tuple):
        return cast("dict[object, object]", owner)[index]
    raise _Unknown(repr(index))


def _attribute(owner: object, name: str) -> object:
    if isinstance(owner, Layout | Line | Page | Paragraph | Label | Margin | Area):
        return cast("object", getattr(owner, name))
    raise _Unknown(name)


def _call(function: ast.expr, args: list[object], scope: Scope) -> object:
    match function:
        case ast.Attribute(value=owner, attr=name) if name in _SEARCHES:
            layout = _value(owner, scope)
            if isinstance(layout, Layout):
                return cast("object", getattr(layout, name)(*args))
        case ast.Name(id="len") if len(args) == 1 and isinstance(args[0], list | tuple):
            return len(cast("list[object]", args[0]))
        case ast.Name(id=name) if name == "about" or name in _UNITS:
            ours = _value(function, scope)
            if getattr(ours, "__module__", "").startswith("presswork.") and callable(ours):
                return ours(*args)
        case _:
            pass
    raise _Unknown(ast.unparse(function))


def _negative(value: object) -> object:
    return -value if isinstance(value, Length) else -_numeric(value)


def _numeric(value: object) -> float:
    if isinstance(value, float | int):
        return value
    if isinstance(value, Length):
        return value.measured()
    raise _Unknown(repr(value))


def _calculate(sign: ast.operator, left: object, right: object) -> float:
    first, second = _numeric(left), _numeric(right)
    match sign:
        case ast.Add():
            return first + second
        case ast.Sub():
            return first - second
        case ast.Mult():
            return first * second
        case ast.Div() if second:
            return first / second
        case _:
            raise _Unknown(ast.dump(sign))


_SENTENCES = {
    "left": "{it} starts {value} from the left edge of the page.",
    "right": "{it} ends {value} from the left edge of the page.",
    "center": "The middle of {it} is {value} from the left edge of the page.",
    "top": "The top of {it} is {value} from the top edge of the page.",
    "bottom": "The bottom of {it} is {value} from the top edge of the page.",
    "baseline": "The baseline of {it} is {value} from the top edge of the page.",
    "width": "{it} is {value} wide.",
    "height": "{it} is {value} high.",
    "indent": "{it} has an indent of {value}.",
    "space_above": "The space above {it} is {value}.",
    "size": "{it} has a type size of {value}.",
    "font": "{it} has the font {value}.",
    "weight": "{it} has the font weight {value}.",
    "style": "{it} has the font style {value}.",
    "color": "{it} has the color {value}.",
    "number": "{it} is page {value} of the file.",
    "label": "{it} has the page number {value}.",
    "page": "{it} is on {value}.",
    "space": "The space between {it} and {other} is {value}.",
    "words": "{it} does not have the words {wanted}.",
    "is_right_hand": "{it} is not a right-hand page.",
    "is_empty": "{it} is not empty.",
    "is_first": "{it} is not the first line of its paragraph.",
    "is_last": "{it} is not the last line of its paragraph.",
    "is_hyphenated": "{it} does not end with a hyphen.",
}
_WANTS: dict[Relation, str] = {
    "equal": "The test wants {wanted}.",
    "different": "The test wants a different value.",
    "more": "The test wants more than {wanted}.",
    "at-least": "The test wants {wanted} or more.",
    "less": "The test wants less than {wanted}.",
    "at-most": "The test wants {wanted} or less.",
}
_OPPOSITES = {"is not": "is", "does not have": "has", "does not end": "ends"}


def in_words(finding: Finding) -> str:
    """Give the sentences about a finding, as the application shows them."""
    page, words = finding.get("page"), finding.get("words")
    place = f"page {page}" if page else ""
    it = f"\u201c{words}\u201d" + (f" on {place}" if place else "") if words else place.capitalize()
    sentence = _SENTENCES.get(finding["measure"], "{source} is {value}.")
    if finding["value"] is True:
        for negative, positive in _OPPOSITES.items():
            sentence = sentence.replace(negative, positive)
    wanted = finding.get("wanted")
    values = {
        "it": it or finding["source"],
        "source": finding["source"],
        "other": f"\u201c{other}\u201d" if (other := finding.get("other")) else "the next line",
        "value": _shown(finding, finding["value"]),
        "wanted": "" if wanted is None else _shown(finding, wanted),
    }
    relation = finding.get("relation")
    sentences = [sentence, _WANTS[relation]] if relation else [sentence]
    return " ".join(sentences).format_map(values)


def _shown(finding: Finding, value: str | float) -> str:
    if isinstance(value, str):
        return f"page {value}" if finding["measure"] == "page" else f"\u201c{value}\u201d"
    unit = finding.get("unit")
    return f"{value:.{finding.get('digits', 0)}f}" + (f" {unit}" if unit else "")
