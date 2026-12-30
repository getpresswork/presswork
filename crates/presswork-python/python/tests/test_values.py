"""The source that values and content give to Typst."""

from datetime import date
from decimal import Decimal
from pathlib import PurePath

import pytest

from presswork import typst
from presswork.typst import Element, cm, em, function, mm, percent, pt
from presswork.values import Value, call, escape, source


@pytest.mark.parametrize(
    ("value", "expected"),
    [
        (None, "none"),
        (typst.auto, "auto"),
        (True, "true"),
        (3, "3"),
        (0.5, "0.5"),
        (float("inf"), "float.inf"),
        ('a "b"\n', r'"a \"b\"\n"'),
        (b"\x01\xff", "bytes((1, 255))"),
        (Decimal("1.50"), 'decimal("1.50")'),
        (PurePath("images") / "press.jpg", '"images/press.jpg"'),
        (date(1861, 1, 5), "datetime(year: 1861, month: 1, day: 5)"),
        ([1], "(1,)"),
        ((1, 2), "(1, 2)"),
        ([], "()"),
        ({}, "(:)"),
        ({"x": mm(2), "two words": 1}, '(x: 2mm, "two words": 1)'),
        (mm(20), "20mm"),
        (pt(1) + em(2), "(1pt + 2em)"),
        (percent(100) - pt(4), "(100% + -4pt)"),
        (pt(0.5) + typst.red, "0.5pt + red"),
        (typst.left + typst.top, "left + top"),
        (typst.label("a b"), 'label("a b")'),
        (typst.label("fig:press"), "<fig:press>"),
        (typst.table.cell, "table.cell"),
    ],
)
def test_a_value_has_its_source(value: Value, expected: str) -> None:
    assert source(value) == expected


def test_an_argument_that_nobody_gave_is_not_in_the_call() -> None:
    assert call("f", [typst.DEFAULT, 1], {"a": typst.DEFAULT, "b": None}) == "f(1, b: none)"


@pytest.mark.parametrize(
    ("text", "expected"),
    [
        ("We are #1 for $5", r"We are \#1 for \$5"),
        ("a_b *c* `d` <e> [f] ~g @h \\", r"a\_b \*c\* \`d\` \<e> \[f\] \~g \@h \\"),
        ("https://a.b /* c", r"https:\//a.b \/\* c"),
        ("1861. A year", r"\1861. A year"),
        ("- a\n + b\n= c", "\\- a\n \\+ b\n\\= c"),
        ('It\'s -- "so"...', 'It\'s -- "so"...'),
    ],
)
def test_plain_text_keeps_its_signs(text: str, expected: str) -> None:
    assert escape(text) == expected


def test_content_and_text_go_together() -> None:
    text = "Black " + typst.strong("ink") + " & 5" + [" *", typst.emph("dry")]

    assert str(text) == r"Black #strong([ink]); & 5 \*#emph([dry]);"


def test_an_element_makes_its_plain_text_to_content() -> None:
    figure = typst.figure(typst.rect(width=mm(20)), caption="Press #1", kind=typst.table)

    assert figure.code == r"figure(rect(width: 20mm), caption: [Press \#1], kind: table)"
    assert str(figure.label("press")) == f"#{figure.code};<press>"


def test_the_items_of_a_list_are_arguments() -> None:
    cells = ["a", 2, typst.table.cell("c", colspan=2)]

    assert typst.table(*cells, columns=2).code == (
        "table([a], [2], table.cell([c], colspan: 2), columns: 2)"
    )
    assert typst.terms(("Ink", "a fluid")).code == "terms(terms.item([Ink], [a fluid]))"
    with pytest.raises(TypeError, match=r"Put a \* before the list: table\(\*items\)"):
        _ = typst.table(["a", "b"])  # pyright: ignore[reportArgumentType]


def test_rules_change_the_elements_that_follow() -> None:
    red = typst.text.set(fill=typst.red)

    assert str(typst.align.set(typst.center)) == "#set align(center);"
    assert str(red) == "#set text(fill: red);"
    assert str(typst.heading.show(red)) == "#show heading: set text(fill: red);"
    assert str(typst.heading.where(level=1).show("Ink")) == (
        "#show heading.where(level: 1): [Ink];"
    )


def test_a_function_of_the_document_takes_values() -> None:
    note = function("note")

    assert note(typst.text("Ink"), first_line=mm(2)).code == "note(text([Ink]), first-line: 2mm)"
    assert str(typst.template("letter")) == "#show: letter;"
    assert str(typst.template(note, color=typst.red)) == "#show: note.with(color: red);"
    assert note.with_(color=typst.red)("a").code == 'note.with(color: red)("a")'


def test_each_element_knows_its_name() -> None:
    elements = Element.__subclasses__()

    assert {typst.heading, typst.table, typst.table.cell} < set(elements)
    assert all(element.typst_name for element in elements)


def test_a_measurement_in_points_compares_with_a_length() -> None:
    left = 56.693

    assert left == cm(2)
    assert left >= cm(2)
    assert left <= cm(2)
    assert not left > cm(2)
    assert not left < cm(2)
    assert left > mm(19)
    assert left < mm(21)
    assert left != mm(21)


def test_two_lengths_compare_with_each_other() -> None:
    assert cm(1) < cm(2)
    assert cm(1) == mm(10)
    assert len({cm(1), mm(10), mm(11)}) == 2


def test_a_length_that_depends_on_the_type_size_refuses_a_measurement() -> None:
    with pytest.raises(TypeError, match="1em depends on the type size"):
        _ = em(1) > 12.0


def test_a_length_goes_to_a_measurement() -> None:
    assert 10.0 + pt(2) == pytest.approx(12.0)
    assert 10.0 - pt(2) == pytest.approx(8.0)
