"""Examples of tests for a package. Presswork adds one of them to a test file."""

from presswork import Package, Typeset, about
from presswork.typst import mm


def test_the_text_has_its_font(typeset: Typeset, package: Package) -> None:
    sample = typeset(package.imports, "Good ink dries slowly.")
    assert sample.line("Good ink").font == "Libertinus Serif"


def test_the_page_has_its_width(typeset: Typeset, package: Package) -> None:
    sample = typeset(package.imports, "Good ink dries slowly.")
    assert sample.pages[0].width == about(mm(210))


def test_the_heading_has_its_space(typeset: Typeset, package: Package) -> None:
    sample = typeset(package.imports, "= Ink\nGood ink dries slowly.")
    assert sample.line("Good ink").space_above == about(mm(2.9))
