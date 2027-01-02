"""The rules of Amazon KDP and IngramSpark for the sheet of a cover."""

import pytest

from presswork.cover import BLACK, Cover, Face, Sheet, amazon_kdp, check, inch, ingramspark
from presswork.cover.ingramspark import PAPERS, spine

TRIM = (inch(6), inch(9))
THOUSANDTH = inch(0.0011)


@pytest.mark.parametrize(
    ("paper", "page"),
    [
        ("white", 0.002252),
        ("cream", 0.0025),
        ("standard color", 0.002252),
        ("premium color", 0.002347),
    ],
)
def test_the_spine_of_amazon_kdp_is_the_pages_multiplied_by_the_paper(
    paper: str, page: float
) -> None:
    assert amazon_kdp(paper).spine(300) == pytest.approx(inch(300 * page))


def test_the_sheet_of_amazon_kdp_has_its_bleed_and_its_margins() -> None:
    sheet = Sheet.for_book(TRIM, 200, amazon_kdp("cream"))

    assert sheet.width == pytest.approx(inch(0.125 + 6 + 0.5 + 6 + 0.125))
    assert sheet.front.safe[0] == pytest.approx(sheet.fold_right + inch(0.125))
    assert sheet.spine.safe[0] == pytest.approx(sheet.fold_left + inch(0.0625))


def test_amazon_kdp_prints_letters_on_the_spine_from_79_pages() -> None:
    assert not Sheet.for_book(TRIM, 78, amazon_kdp()).spine_text
    assert Sheet.for_book(TRIM, 79, amazon_kdp()).spine_text


@pytest.mark.parametrize(
    ("paper", "pages", "width"),
    [
        ("white 50", 106, 0.22),
        ("white 50", 300, 0.629),
        ("white 50", 1200, 2.344),
        ("standard color 50", 250, 0.526),
        ("creme", 64, 0.153),
        ("creme", 500, 1.114),
        ("groundwood", 36, 0.097),
        ("groundwood", 640, 1.586),
        ("white 70", 250, 0.679),
        ("standard color 70", 640, 1.739),
        ("premium color", 420, 1.091),
        ("ultra premium color", 18, 0.047),
    ],
)
def test_the_spine_of_ingramspark_agrees_with_its_calculator(
    paper: str, pages: int, width: float
) -> None:
    assert ingramspark(paper).spine(pages) == pytest.approx(inch(width), abs=THOUSANDTH)


@pytest.mark.parametrize("paper", PAPERS)
def test_the_spine_of_ingramspark_grows_with_the_pages(paper: str) -> None:
    widths = [spine(paper, pages) for pages in range(18, 901, 2)]

    assert widths == sorted(widths)


def test_an_odd_count_of_pages_gets_one_more_page_at_ingramspark() -> None:
    assert spine("white 70", 249) == spine("white 70", 250)


@pytest.mark.parametrize(("paper", "pages"), [("white 70", 902), ("creme", 1052), ("creme", 16)])
def test_ingramspark_refuses_a_count_of_pages_that_it_does_not_print(
    paper: str, pages: int
) -> None:
    with pytest.raises(ValueError, match="IngramSpark prints a paperback"):
        _ = ingramspark(paper).spine(pages)


def test_a_thin_spine_of_ingramspark_has_a_smaller_margin() -> None:
    thin = Sheet.for_book(TRIM, 100, ingramspark("white 50"))
    thick = Sheet.for_book(TRIM, 300, ingramspark("white 50"))

    assert thin.spine.safe[0] == pytest.approx(thin.fold_left + inch(0.03125))
    assert thick.spine.safe[0] == pytest.approx(thick.fold_left + inch(0.0625))


def test_ingramspark_prints_letters_on_the_spine_from_48_pages() -> None:
    assert not Sheet.for_book(TRIM, 46, ingramspark()).spine_text
    assert Sheet.for_book(TRIM, 48, ingramspark()).spine_text


@pytest.mark.parametrize("printer", [amazon_kdp, ingramspark])
def test_a_paper_that_the_printer_does_not_have_names_its_papers(printer: object) -> None:
    assert callable(printer)
    with pytest.raises(ValueError, match="Its papers are: "):
        _ = printer("vellum")


def test_the_check_finds_letters_on_a_spine_that_the_printer_leaves_empty(
    tmp_path_factory: pytest.TempPathFactory, sans: Face
) -> None:
    sheet = Sheet.for_book(TRIM, 60, amazon_kdp())
    cover = Cover(sheet, tmp_path_factory.mktemp("thin") / "cover.pdf", "Thin", "Ann Lee")
    _ = cover.down_the_spine(sans, "THIN", 5, sheet.spine.safe[3], BLACK)
    _ = cover.save()

    problems = check(cover).problems

    rule = "Amazon KDP, white does not print letters on the spine of a book this thin."
    assert problems == [f"“THIN” is on the spine. {rule}"]
