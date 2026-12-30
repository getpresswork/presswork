"""Values, content, and rules of Typst, written from Python.

Each value knows its Typst source. So a test does not put quotation marks, brackets,
or units together from strings.
"""

import re
from collections.abc import Collection, Mapping, Sequence
from dataclasses import dataclass, field
from datetime import date, datetime
from decimal import Decimal
from difflib import get_close_matches
from pathlib import PurePath
from typing import ClassVar, Never, cast, final, overload, override

type Item = str | float | Content
"""One piece of content. A string is plain text: Typst prints each of its signs."""

type Body = Item | Sequence[Body]
"""Content of a page. The pieces of a list follow each other without a space."""

type Value = (
    bool
    | float
    | str
    | bytes
    | date
    | Decimal
    | PurePath
    | Auto
    | Length
    | Ratio
    | Relative
    | Fraction
    | Angle
    | Color
    | Alignment
    | Direction
    | Label
    | Content
    | type[Element]
    | Sequence[Value]
    | Mapping[str, Value]
    | None
)
"""A value that Typst can read."""

_MM = 72 / 25.4
_INCH = 72.0
_DIGITS = 6

# A backslash before these signs makes them normal text. Quotation marks, dashes, and
# dots stay as in a chapter, where Typst makes the typographic signs from them.
_SIGNS = re.compile(r"[\\*_`$#@<\[\]~]|/(?=[/*])|-(?=\?)")
_ITEMS = re.compile(r"^([^\S\n]*)(?=(?:[-+/]|=+|\d+\.)(?:\s|\Z))", re.MULTILINE)
_LABEL = re.compile(r"[\w.:-]*[\w-]")
_NAME = re.compile(r"[^\W\d][\w-]*")


@final
class _Default:
    """The mark for an argument that the caller did not give."""

    @override
    def __repr__(self) -> str:
        return "DEFAULT"


_MISSING = _Default()
DEFAULT = cast("Never", _MISSING)
"""The argument is not in the call, so Typst uses its own default."""


NEAR = 0.05
"""The largest difference in points between two equal measurements."""


def _points(length: float | Length) -> float:
    return length.measured() if isinstance(length, Length) else length


def _number(value: float) -> str:
    text = f"{value:.{_DIGITS}f}".rstrip("0").rstrip(".")
    return "0" if text == "-0" else text


def _sum(*parts: tuple[float, str]) -> str:
    terms = [f"{_number(value)}{unit}" for value, unit in parts if value]
    if not terms:
        return f"0{parts[0][1]}"
    return terms[0] if len(terms) == 1 else f"({' + '.join(terms)})"


@final
@dataclass(frozen=True)
class Auto:
    """The value `auto`: Typst selects the best value."""

    @override
    def __str__(self) -> str:
        return "auto"


@final
@dataclass(frozen=True)
class Length:
    """A length. `pt`, `mm`, `cm`, `inch`, and `em` make one.

    A test can compare a measurement with it, for example `line.left > cm(3)`. Measurements
    that differ by less than 0.05 points are equal.
    """

    points: float = 0
    ems: float = 0
    _source: str | None = field(default=None, repr=False, compare=False)

    @override
    def __eq__(self, other: object) -> bool:
        if isinstance(other, Length):
            return (self.points, self.ems) == (other.points, other.ems)
        if isinstance(other, float | int):
            return abs(self.measured() - other) <= NEAR
        return NotImplemented

    @override
    def __hash__(self) -> int:
        return hash((self.points, self.ems))

    def __lt__(self, other: float | Length) -> bool:
        """Compare with a measurement in points, or with a length."""
        return self.measured() < _points(other) - NEAR

    def __le__(self, other: float | Length) -> bool:
        """Compare with a measurement in points, or with a length."""
        return self.measured() <= _points(other) + NEAR

    def __gt__(self, other: float | Length) -> bool:
        """Compare with a measurement in points, or with a length."""
        return self.measured() > _points(other) + NEAR

    def __ge__(self, other: float | Length) -> bool:
        """Compare with a measurement in points, or with a length."""
        return self.measured() >= _points(other) - NEAR

    def __radd__(self, measurement: float) -> float:
        """Add the length to a measurement in points."""
        return measurement + self.measured()

    def __rsub__(self, measurement: float) -> float:
        """Subtract the length from a measurement in points."""
        return measurement - self.measured()

    def measured(self) -> float:
        """Give the length in points, as the pages have it."""
        if self.ems:
            message = f"{self} depends on the type size. Multiply line.size by the number."
            raise TypeError(message)
        return self.points

    @override
    def __str__(self) -> str:
        return self._source or _sum((self.points, "pt"), (self.ems, "em"))

    @overload
    def __add__(self, other: Length) -> Length: ...
    @overload
    def __add__(self, other: Ratio | Relative) -> Relative: ...
    @overload
    def __add__(self, other: Color) -> Code: ...
    def __add__(self, other: Length | Ratio | Relative | Color) -> Length | Relative | Code:
        """Add a length, or a part of the available space. With a color, it is a stroke."""
        if isinstance(other, Color):
            return Code(f"{self} + {other}")
        if isinstance(other, Length):
            return Length(self.points + other.points, self.ems + other.ems)
        return Relative(self) + other

    @overload
    def __sub__(self, other: Length) -> Length: ...
    @overload
    def __sub__(self, other: Ratio | Relative) -> Relative: ...
    def __sub__(self, other: Length | Ratio | Relative) -> Length | Relative:
        """Subtract a length, or a part of the available space."""
        return self + -other

    def __neg__(self) -> Length:
        """Change the direction."""
        return self * -1

    def __mul__(self, factor: float) -> Length:
        """Multiply the length."""
        return Length(self.points * factor, self.ems * factor)

    __rmul__ = __mul__

    def __truediv__(self, divisor: float) -> Length:
        """Divide the length."""
        return self * (1 / divisor)


@final
@dataclass(frozen=True)
class Ratio:
    """A part of the available space. `percent` makes one."""

    percent: float

    @override
    def __str__(self) -> str:
        return f"{_number(self.percent)}%"

    def __add__(self, other: Length | Ratio | Relative) -> Relative:
        """Add a length, or a part of the available space."""
        return Relative(ratio=self) + other

    def __sub__(self, other: Length | Ratio | Relative) -> Relative:
        """Subtract a length, or a part of the available space."""
        return self + -other

    def __neg__(self) -> Ratio:
        """Change the direction."""
        return Ratio(-self.percent)


@final
@dataclass(frozen=True)
class Relative:
    """The sum of a length and a part of the available space."""

    length: Length = Length()
    ratio: Ratio = Ratio(0)

    @override
    def __str__(self) -> str:
        return _sum((self.ratio.percent, "%"), (self.length.points, "pt"), (self.length.ems, "em"))

    def __add__(self, other: Length | Ratio | Relative) -> Relative:
        """Add a length, or a part of the available space."""
        match other:
            case Length():
                return Relative(self.length + other, self.ratio)
            case Ratio():
                return Relative(self.length, Ratio(self.ratio.percent + other.percent))
            case Relative():
                return self + other.length + other.ratio

    def __sub__(self, other: Length | Ratio | Relative) -> Relative:
        """Subtract a length, or a part of the available space."""
        return self + -other

    def __neg__(self) -> Relative:
        """Change the direction."""
        return Relative(-self.length, -self.ratio)


@final
@dataclass(frozen=True)
class Fraction:
    """A share of the space that is left. `fr` makes one."""

    amount: float

    @override
    def __str__(self) -> str:
        return f"{_number(self.amount)}fr"


@final
@dataclass(frozen=True)
class Angle:
    """An angle. `deg` makes one."""

    degrees: float

    @override
    def __str__(self) -> str:
        return f"{_number(self.degrees)}deg"

    def __neg__(self) -> Angle:
        """Change the direction."""
        return Angle(-self.degrees)


@final
@dataclass(frozen=True)
class Color:
    """A color. `rgb`, `luma`, and `cmyk` make one, and names such as `red` are colors."""

    source: str

    @override
    def __str__(self) -> str:
        return self.source

    def lighten(self, ratio: Ratio) -> Color:
        """Make the color lighter."""
        return Color(f"{self}.lighten({ratio})")

    def darken(self, ratio: Ratio) -> Color:
        """Make the color darker."""
        return Color(f"{self}.darken({ratio})")


@final
@dataclass(frozen=True)
class Alignment:
    """A side or the center. `left + top` is a corner."""

    source: str

    @override
    def __str__(self) -> str:
        return self.source

    def __add__(self, other: Alignment) -> Alignment:
        """Put a horizontal and a vertical alignment together."""
        return Alignment(f"{self} + {other}")


@final
@dataclass(frozen=True)
class Direction:
    """The direction of text or of a stack."""

    source: str

    @override
    def __str__(self) -> str:
        return self.source


@final
@dataclass(frozen=True)
class Label:
    """The name of an element, for a reference or a link. `label` makes one."""

    name: str

    @override
    def __str__(self) -> str:
        return f"<{self.name}>" if _LABEL.fullmatch(self.name) else f"label({_string(self.name)})"


class Content:
    """Something that Typst can put on a page.

    `code` is its source in a function call, and `str(content)` its source in a text.
    `+` puts content and plain text together.
    """

    def __init__(self, code: str, markup: str | None = None) -> None:
        """Keep the source of the content.

        Args:
            code: The source in a function call.
            markup: The source in a text. The default is the code after a `#`.
        """
        self.code: str = code
        self.markup: str = f"#{code};" if markup is None else markup

    @override
    def __str__(self) -> str:
        return self.markup

    @override
    def __repr__(self) -> str:
        return f"<{type(self).__name__} {self.code}>"

    @override
    def __eq__(self, other: object) -> bool:
        return isinstance(other, Content) and self.code == other.code

    @override
    def __hash__(self) -> int:
        return hash(self.code)

    def __add__(self, other: Body) -> Content:
        """Put more content after this."""
        return join(self, other)

    def __radd__(self, other: Body) -> Content:
        """Put more content before this."""
        return join(other, self)

    def label(self, name: str) -> Content:
        """Give the element a label, so that `ref` and `layout.labels` find it."""
        return markup(f"{self}{Label(name)}")


class Code(Content):
    """An expression in the language of Typst. `code` makes one."""

    def __init__(self, source: str) -> None:
        """Keep the expression."""
        super().__init__(source, f"#({source});")


@final
@dataclass(frozen=True)
class Params:
    """The arguments that a function has."""

    positional: Collection[str]
    named: Collection[str]
    has_rest: bool


@final
class Function(Code):
    """A function of a package or of the document. A call gives its content.

    A string in the call stays a string. `text("Ink")` and `markup("*Ink*")` are content.
    """

    def __init__(
        self,
        name: str,
        *,
        package: str | None = None,
        params: Params | None = None,
        source: str | None = None,
    ) -> None:
        """Keep the name of the function.

        Args:
            name: The name of the function.
            package: The name and the version of the package with the function.
            params: Its arguments, if they are known.
            source: The function with some of its arguments. The default is the name.
        """
        self.name: str = name
        self._package: str | None = package
        self._params: Params | None = params
        self._source: str = source or name
        super().__init__(self._imported(self._source))

    def __call__(self, *positional: Value, **named: Value) -> Content:
        """Call the function. An underscore in the name of an argument becomes a hyphen."""
        return Content(self._imported(call(self._source, positional, self._typst_names(named))))

    def with_(self, *positional: Value, **named: Value) -> Function:
        """Set some arguments of the function, and call it later."""
        source = call(f"{self._source}.with", positional, self._typst_names(named))
        return Function(self.name, package=self._package, params=self._params, source=source)

    def _imported(self, code: str) -> str:
        if self._package is None:
            return code
        return f'{{ import "{self._package}": {self.name}; {code} }}'

    def _typst_names(self, named: Mapping[str, Value]) -> dict[str, Value]:
        return {self._typst_name(name): value for name, value in named.items()}

    def _typst_name(self, name: str) -> str:
        typst = typst_name(name)
        params = self._params
        if params is None or typst in params.named:
            return typst
        if name in params.named:
            return name
        if typst in params.positional or name in params.positional:
            message = f"{typst} has no name in a call of {self.name}. Write only its value."
            raise TypeError(message)
        if params.has_rest:
            return typst
        message = f"{self.name} has no argument {typst}.{suggestion(typst, params.named)}"
        raise TypeError(message)


def typst_name(name: str) -> str:
    """Write a name of Python as Typst has it. `first_line` is `first-line`."""
    return name.removesuffix("_").replace("_", "-")


def suggestion(name: str, known: Collection[str]) -> str:
    """Report which known name is the nearest one, or all of them."""
    near = get_close_matches(name, known, n=1)
    if near:
        return f" Is it {near[0]}?"
    return f" It has: {', '.join(known)}." if known else ""


@final
class Selector(Code):
    """The elements that a show rule changes."""

    def show(self, rule: Rule | Body) -> Rule:
        """Change these elements.

        Args:
            rule: A set rule for the elements, the content that replaces them, or a
                function, for example `code("it => emph(it.body)")`.
        """
        change = rule.code if isinstance(rule, Rule) else source(as_body(rule))
        return Rule(f"show {self.code}: {change}")


@final
class Rule(Content):
    """A set rule or a show rule. It changes the content that follows it."""

    def __init__(self, source: str) -> None:
        """Keep the rule."""
        super().__init__(source, f"#{source};")


class Element(Content):
    """An element of Typst."""

    typst_name: ClassVar[str] = ""

    @classmethod
    def show(cls, rule: Rule | Body) -> Rule:
        """Change each element of this kind.

        Args:
            rule: A set rule for the elements, the content that replaces them, or a
                function, for example `code("it => emph(it.body)")`.
        """
        return Selector(cls.typst_name).show(rule)

    @classmethod
    def where(cls, **fields: Value) -> Selector:
        """Select only the elements with these values.

        Args:
            **fields: The values, for example `heading.where(level=1)`.
        """
        named = {typst_name(name): value for name, value in fields.items()}
        return Selector(call(f"{cls.typst_name}.where", [], named))


def call(name: str, positional: Sequence[Value], named: Mapping[str, Value]) -> str:
    """Write a function call without the arguments that nobody gave.

    Args:
        name: The name of the function.
        positional: The arguments without a name.
        named: The arguments with a name.
    """
    arguments = [source(value) for value in positional if value is not _MISSING]
    arguments += [
        f"{key}: {source(value)}" for key, value in named.items() if value is not _MISSING
    ]
    return f"{name}({', '.join(arguments)})"


def set_rule(name: str, positional: Sequence[Value], named: Mapping[str, Value]) -> Rule:
    """Write a set rule without the arguments that nobody gave."""
    return Rule(f"set {call(name, positional, named)}")


def as_body(value: Value) -> Value:
    """Make plain text and lists to content, and keep each other value."""
    if isinstance(value, str) or (isinstance(value, int | float) and not isinstance(value, bool)):
        return markup(escape(str(value)))
    if isinstance(value, Sequence) and not isinstance(value, bytes):
        return join(*cast("Sequence[Body]", value))
    return value


def as_items(name: str, values: Sequence[Value]) -> list[Value]:
    """Make each argument to content.

    Raises:
        TypeError: An argument is a list, and Typst has no place for it.
    """
    for value in values:
        if isinstance(value, list | tuple):
            message = f"Each item is an argument. Put a * before the list: {name}(*items)"
            raise TypeError(message)
    return [as_body(value) for value in values]


def as_pairs(values: Sequence[Value]) -> list[Value]:
    """Make each argument to content, and each pair to a term with its description."""
    return [
        Code(call("terms.item", [as_body(part) for part in value], {}))
        if isinstance(value, list | tuple)
        else as_body(value)
        for value in values
    ]


def as_label(value: Value) -> Value:
    """Make a name to a label, and keep each other value."""
    return Label(value) if isinstance(value, str) else value


def escape(text: str) -> str:
    """Write a text so that Typst prints each of its signs.

    Straight quotation marks, `--`, and `...` become typographic signs, as in a
    chapter.
    """
    return _ITEMS.sub(r"\1\\", _SIGNS.sub(r"\\\g<0>", text))


def _string(text: str) -> str:
    signs = {"\\": "\\\\", '"': '\\"', "\n": "\\n", "\r": "\\r", "\t": "\\t"}
    return '"' + "".join(signs.get(sign, sign) for sign in text) + '"'


def source(value: Value) -> str:
    """Write a value as an argument of a Typst function."""
    match value:
        case Rule():
            return f"[{value}]"
        case Content():
            return value.code
        case str():
            return _string(value)
        case bytes() | Mapping() | Sequence():
            return _group(value)
        case type():
            return value.typst_name
        case _:
            return _plain(value)


def _group(value: bytes | Mapping[str, Value] | Sequence[Value]) -> str:
    if isinstance(value, bytes):
        return f"bytes({_array(list(value))})"
    return _dictionary(value) if isinstance(value, Mapping) else _array(value)


def _plain(value: object) -> str:
    match value:
        case None | bool():
            return {None: "none", True: "true", False: "false"}[value]
        case float():
            return _float(value)
        case Decimal():
            return f"decimal({_string(str(value))})"
        case PurePath():
            return _string(value.as_posix())
        case date():
            return _date(value)
        case _:
            return str(value)


def _float(value: float) -> str:
    text = repr(value)
    return {"inf": "float.inf", "-inf": "-float.inf", "nan": "float.nan"}.get(text, text)


def _date(value: date) -> str:
    parts: dict[str, Value] = {"year": value.year, "month": value.month, "day": value.day}
    if isinstance(value, datetime):
        parts |= {"hour": value.hour, "minute": value.minute, "second": value.second}
    return call("datetime", [], parts)


def _array(values: Sequence[Value]) -> str:
    items = [source(value) for value in values]
    return f"({items[0]},)" if len(items) == 1 else f"({', '.join(items)})"


def _dictionary(values: Mapping[str, Value]) -> str:
    if not values:
        return "(:)"
    items = [
        f"{key if _NAME.fullmatch(key) else _string(key)}: {source(value)}"
        for key, value in values.items()
    ]
    return f"({', '.join(items)})"


def join(*parts: Body) -> Content:
    """Put content and plain text together, without a space between them."""
    texts: list[str] = []
    for part in parts:
        if isinstance(part, Content):
            texts.append(str(part))
        elif isinstance(part, str | int | float):
            texts.append(escape(str(part)))
        else:
            texts.append(str(join(*part)))
    return markup("".join(texts))


def markup(text: str) -> Content:
    """Use text in the language of Typst, for example `markup("*bold*")`."""
    return Content(f"[{text}]", text)


def math(formula: str, *, block: bool = False) -> Content:
    """Use a formula in the language of Typst, for example `math("x^2")`.

    Args:
        formula: The formula without dollar signs.
        block: Put the formula on its own line.
    """
    space = " " if block else ""
    text = f"${space}{formula}{space}$"
    return Content(text, text)


def code(expression: str) -> Code:
    """Use an expression in the language of Typst, for example a function."""
    return Code(expression)


def function(name: str) -> Function:
    """Use a function of the document, for example `function("note")("Ink", color=red)`."""
    return Function(name)


def template(function: str | Function, **arguments: Value) -> Rule:
    """Give the content that follows to a function, as a template does.

    `template("letter", to="Ann")` is `#show: letter.with(to: "Ann")`.

    Args:
        function: The function, or its name.
        **arguments: Its arguments. An underscore in a name becomes a hyphen.
    """
    used = Function(function) if isinstance(function, str) else function
    return Rule(f"show: {(used.with_(**arguments) if arguments else used).code}")


def label(name: str) -> Label:
    """Name an element for a link. The name has no angle brackets."""
    return Label(name)


def pt(points: float) -> Length:
    """Make a length in points."""
    return Length(points, 0, f"{_number(points)}pt")


def mm(millimeters: float) -> Length:
    """Make a length in millimeters."""
    return Length(millimeters * _MM, 0, f"{_number(millimeters)}mm")


def cm(centimeters: float) -> Length:
    """Make a length in centimeters."""
    return Length(centimeters * _MM * 10, 0, f"{_number(centimeters)}cm")


def inch(inches: float) -> Length:
    """Make a length in inches."""
    return Length(inches * _INCH, 0, f"{_number(inches)}in")


def em(ems: float) -> Length:
    """Make a length that is relative to the type size."""
    return Length(0, ems)


def fr(amount: float) -> Fraction:
    """Make a share of the space that is left."""
    return Fraction(amount)


def percent(amount: float) -> Ratio:
    """Make a part of the available space. All of it is 100."""
    return Ratio(amount)


def deg(degrees: float) -> Angle:
    """Make an angle in degrees."""
    return Angle(degrees)


@overload
def rgb(red: str, /) -> Color: ...
@overload
def rgb(red: int, green: int, blue: int, /) -> Color: ...
def rgb(red: str | int, green: int = 0, blue: int = 0, /) -> Color:
    """Make a color from red, green, and blue.

    Args:
        red: The red part from 0 to 255, or the color in hexadecimal digits, for
            example "#1d2a44".
        green: The green part from 0 to 255.
        blue: The blue part from 0 to 255.
    """
    parts: list[Value] = [red] if isinstance(red, str) else [red, green, blue]
    return Color(call("rgb", parts, {}))


def luma(lightness: Ratio) -> Color:
    """Make a gray. 0% is black, and 100% is white."""
    return Color(f"luma({lightness})")


def cmyk(cyan: Ratio, magenta: Ratio, yellow: Ratio, key: Ratio) -> Color:
    """Make a color for print from cyan, magenta, yellow, and black."""
    return Color(call("cmyk", [cyan, magenta, yellow, key], {}))


auto = Auto()

start = Alignment("start")
left = Alignment("left")
center = Alignment("center")
right = Alignment("right")
end = Alignment("end")
top = Alignment("top")
horizon = Alignment("horizon")
bottom = Alignment("bottom")

ltr = Direction("ltr")
rtl = Direction("rtl")
ttb = Direction("ttb")
btt = Direction("btt")

black = Color("black")
gray = Color("gray")
silver = Color("silver")
white = Color("white")
navy = Color("navy")
blue = Color("blue")
aqua = Color("aqua")
teal = Color("teal")
eastern = Color("eastern")
purple = Color("purple")
fuchsia = Color("fuchsia")
maroon = Color("maroon")
red = Color("red")
orange = Color("orange")
yellow = Color("yellow")
olive = Color("olive")
green = Color("green")
lime = Color("lime")
