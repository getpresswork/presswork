"""Examples of tests for a book. Presswork adds one of them to a test file."""

from presswork import Layout, Typeset, about
from presswork.typst import mm


def test_the_chapter_starts_on_a_right_hand_page(book: Layout) -> None:
    chapter = book.line("HEADING", part="heading")
    assert chapter.page.is_right_hand


def test_the_heading_is_on_its_page(book: Layout) -> None:
    heading = book.line("HEADING", part="heading")
    assert heading.page.label == "PAGE"


def test_the_table_stays_on_one_page(book: Layout) -> None:
    first = book.line("First words of the table")
    last = book.line("Last words of the table")
    assert first.page == last.page


def test_the_figure_is_on_its_page(book: Layout) -> None:
    figure = book.labels["LABEL"]
    assert figure.page.label == "LABEL PAGE"


def test_the_headings_have_the_same_space_above(book: Layout) -> None:
    size = book.line("HEADING", part="heading").size
    for heading in book.headings:
        if heading.size == size and heading.space_above:
            assert heading.space_above == about(mm(9))


def test_no_line_goes_into_the_margin(book: Layout) -> None:
    for page in book:
        for line in page.body:
            assert line.right < page.area.right + mm(1)


def test_the_text_has_one_font(book: Layout) -> None:
    for paragraph in book.paragraphs:
        for line in paragraph.lines:
            assert line.font == "Libertinus Serif"


def test_the_pages_fill_complete_sheets(book: Layout) -> None:
    assert len(book.pages) % 16 == 0


def test_a_quotation_has_an_indent(typeset: Typeset) -> None:
    sample = typeset("#quote(block: true)[Good ink dries slowly.]")
    quotation = sample.line("Good ink")
    assert quotation.left > quotation.page.margin.left
