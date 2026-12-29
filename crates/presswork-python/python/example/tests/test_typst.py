"""The Python classes for the elements of Typst, with the Typst of Presswork."""

import inspect
import random
import re
from typing import TYPE_CHECKING, cast

import pytest

from presswork import Typeset, TypstError, about, typst
from presswork.typst import (
    Content,
    Element,
    Rule,
    auto,
    center,
    code,
    deg,
    em,
    fr,
    left,
    math,
    mm,
    percent,
    pt,
    red,
    top,
)

if TYPE_CHECKING:
    from collections.abc import Callable

    from presswork import Package

PAGE = typst.page.set(width=mm(120), height=mm(160), margin=mm(15), numbering="1")
RECT = typst.rect(width=mm(8), height=mm(4), fill=red)
SIGNS = "#$*_`<>@[]\\/~=-+.'\"0123456789 \n(){}|^&%!?:;,aé–—"  # noqa: RUF001

SAMPLES: list[Content] = [
    typst.align(center, "a"),
    typst.block("a", width=percent(50), inset={"x": pt(2)}, stroke=pt(0.5) + red),
    typst.box("a", baseline=percent(20), radius=pt(2)),
    typst.circle("a", radius=mm(5)),
    typst.colbreak(weak=True),
    typst.columns(2, "a"),
    typst.curve(
        typst.curve.move([pt(0), pt(0)]),
        typst.curve.line([pt(9), pt(9)]),
        typst.curve.quad([pt(9), pt(0)], [pt(18), pt(0)]),
        typst.curve.cubic(None, [pt(9), pt(0)], [pt(18), pt(0)]),
        typst.curve.close(),
    ),
    typst.divider(),
    typst.ellipse("a", width=mm(9)),
    typst.emph("a"),
    typst.enum("a", typst.enum.item(4, "b"), numbering="a)"),
    typst.equation(math("x^2"), block=True, numbering="(1)"),
    typst.figure(RECT, caption="a", kind=typst.table, placement=auto),
    typst.footnote("a"),
    typst.grid("a", RECT, typst.grid.cell("b", colspan=2), columns=[fr(1), auto]),
    typst.h(em(1)),
    typst.heading("a", level=2, numbering="1.1"),
    typst.hide("a"),
    typst.highlight("a", fill=typst.yellow),
    typst.image("dot.svg", width=mm(4), alt="a dot"),
    typst.line(length=percent(100), angle=deg(5)),
    typst.linebreak(justify=True),
    typst.link("https://example.org", "a"),
    typst.list("a", typst.list("b"), marker="–"),  # noqa: RUF001
    typst.lorem(20),
    typst.lower("A"),
    typst.metadata({"a": [1, None, "b"]}),
    typst.move("a", dx=mm(1)),
    typst.outline(title="a", target=typst.heading.where(level=1)),
    typst.overline("a"),
    typst.pad("a", x=mm(2)),
    typst.page("a", width=mm(50), height=auto),
    typst.pagebreak(weak=True),
    typst.par("a", justify=True, first_line_indent={"amount": em(1), "all": True}),
    typst.parbreak(),
    typst.place(top + left, "a", float=True, scope="parent"),
    typst.place.flush(),
    typst.polygon([pt(0), pt(0)], [pt(9), pt(0)], [pt(9), pt(9)], fill=red),
    typst.polygon.regular(size=mm(5), vertices=5),
    typst.quote("a", block=True, attribution="b"),
    typst.raw("let a = 1", lang="rust", block=True),
    RECT,
    typst.repeat("."),
    typst.rotate(deg(9), "a", reflow=True),
    typst.scale(percent(90), "a"),
    typst.skew("a", ax=deg(4)),
    typst.smallcaps("a"),
    typst.smartquote(double=False),
    typst.square("a", size=mm(6)),
    typst.stack("a", fr(1), "b", dir=typst.ltr),
    typst.strike("a"),
    typst.strong("a", delta=200),
    typst.sub("a"),
    typst.super("a"),
    typst.table(
        typst.table.header("a", "b"),
        typst.table.cell("c", rowspan=2),
        typst.table.hline(stroke=red),
        typst.table.vline(),
        "d",
        typst.table.footer("e", "f"),
        columns=2,
        align=[left, center],
        fill=code("(x, y) => if y == 0 { silver }"),
    ),
    typst.terms(("a", "b"), typst.terms.item("c", "d")),
    typst.text("a", size=pt(9), weight="bold", font=["Libertinus Serif"], lang="de"),
    typst.title("a"),
    typst.underline("a", offset=pt(1)),
    typst.upper("a"),
    typst.v(mm(2), weak=True),
]
# These elements need others around them, or they have their own test.
APART: set[type[Element]] = {typst.bibliography, typst.cite, typst.document, typst.ref}


def _name(element: type[Element]) -> str:
    return element.typst_name


def _of(sample: Content) -> str:
    return type(sample).__name__


def test_each_element_has_a_sample() -> None:
    public = {element for element in Element.__subclasses__() if "." not in element.typst_name}

    assert public - {type(sample) for sample in SAMPLES} == APART


@pytest.mark.parametrize("sample", SAMPLES, ids=_of)
def test_typst_accepts_the_element(typeset: Typeset, sample: Content) -> None:
    assert typeset(PAGE, "Before", sample, "after").warnings == []


@pytest.mark.parametrize("element", Element.__subclasses__(), ids=_name)
def test_typst_knows_each_argument(typeset: Typeset, element: type[Element]) -> None:
    """A wrong value gives an error about the value, and not about the name."""
    rule = cast("Callable[..., Rule] | None", getattr(element, "set", None))
    for name in inspect.signature(rule).parameters if rule else ():
        change = str(rule(**{name: code("<wrong>")})) if rule else ""
        # Typst has the same error for a wrong value without a name.
        if ": <wrong>" in change:
            errors = typeset(change, check=False).errors
            assert all("unexpected argument" not in error.text for error in errors), name


def test_plain_text_prints_each_sign(typeset: Typeset) -> None:
    signs = random.Random(1861)  # noqa: S311
    for _ in range(200):
        text = "".join(signs.choices(SIGNS, k=30))
        layout = typeset(
            typst.page.set(width=auto), typst.smartquote.set(enabled=False), typst.box(text)
        )

        printed = "".join(line.text for line in layout.lines)
        # Typst makes a dash or dots from two or three signs.
        shown = re.sub(r"[\s\u00ad]", "", printed)
        for sign, written in {
            "\u2014": "---",
            "\u2013": "--",
            "\u2026": "...",
            "\u2212": "-",
        }.items():
            shown = shown.replace(sign, written)
            text = text.replace(sign, written)
        assert shown == re.sub(r"\s", "", text), repr(text)


def test_a_label_a_reference_and_a_citation(typeset: Typeset) -> None:
    layout = typeset(
        typst.heading.set(numbering="1."),
        typst.heading("Ink").label("ink"),
        "See " + typst.ref("ink") + " and " + typst.cite("faraday", form="prose") + ".",
        typst.bibliography("works.bib", style="apa"),
    )

    assert "See Section 1 and Faraday (1861)." in layout.pages[0]
    assert layout.labels["ink"].page.number == 1


def test_rules_change_the_text(typeset: Typeset) -> None:
    layout = typeset(
        typst.heading.show(typst.text.set(fill=red)),
        typst.heading.where(level=2).show(code("it => upper(it.body)")),
        typst.heading("One"),
        typst.heading("Two", level=2),
        typst.text.set(size=pt(14)),
        "Three",
    )

    assert layout.line("One").color == "#ff4136"
    assert "TWO" in layout.pages[0]
    assert layout.line("Three").size == 14


def test_the_package_gives_its_functions(typeset: Typeset, package: Package) -> None:
    layout = typeset(
        typst.template(package.sheet, page_width=mm(80)),
        package.letter_head("Ann", first_line="Dear"),
        typst.parbreak(),
        typst.text("Ink", fill=package.accent),
    )

    assert layout.pages[0].width == about(mm(80))
    assert "Dear Ann" in layout.pages[0]
    assert layout.line("Ink").color == "#0000ff"


def test_an_error_in_the_package_shows_its_line(typeset: Typeset, package: Package) -> None:
    with pytest.raises(TypstError, match=r"lib\.typ:4: error: .*\n .*first-line \+ 1") as error:
        _ = typeset(package.letter_head("Ann", first_line=typst.auto))

    assert error.value.messages[0].file == "lib.typ"
