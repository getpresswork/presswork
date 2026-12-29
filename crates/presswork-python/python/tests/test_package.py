"""The functions of the package that the tests are for."""

import pytest

from presswork import Package
from presswork.typst import template

PACKAGE = Package(
    {
        "spec": "@preview/ink:1.0.0",
        "items": [
            {"name": "_paper", "params": None},
            {"name": "accent", "params": None},
            {
                "name": "letter-head",
                "params": [
                    {"name": "body", "kind": "position"},
                    {"name": "first-line", "kind": "name"},
                    {"name": "old_style", "kind": "name"},
                ],
            },
            {"name": "note", "params": [{"name": "more", "kind": "rest"}]},
        ],
    }
)


def test_a_function_imports_itself() -> None:
    head = PACKAGE.letter_head

    call = '{ import "@preview/ink:1.0.0": letter-head; letter-head("Ink", first-line: 2) }'
    assert head("Ink", first_line=2).code == call
    assert str(template(head, old_style=True)) == (
        '#show: { import "@preview/ink:1.0.0": letter-head; letter-head.with(old_style: true) };'
    )
    assert str(PACKAGE.imports) == '#import "@preview/ink:1.0.0": *;'


def test_a_wrong_name_tells_the_correct_one() -> None:
    with pytest.raises(AttributeError, match=r"has no leter-head\. Is it letter-head\?"):
        _ = PACKAGE.leter_head
    with pytest.raises(AttributeError, match=r"has no xyz\. It has: accent, letter-head, note\."):
        _ = PACKAGE.xyz


def test_a_wrong_argument_tells_the_correct_one() -> None:
    with pytest.raises(TypeError, match=r"no argument first-lin\. Is it first-line\?"):
        _ = PACKAGE.letter_head("Ink", first_lin=2)
    with pytest.raises(TypeError, match=r"body has no name in a call of letter-head\."):
        _ = PACKAGE.letter_head(body="Ink")
    assert PACKAGE.note(all_day=1).code.endswith("note(all-day: 1) }")


def test_a_package_with_a_fault_lets_typst_tell_it() -> None:
    broken = Package({"spec": "@preview/ink:1.0.0", "items": None})

    assert broken.letter(first_line=1).code.endswith("letter(first-line: 1) }")
