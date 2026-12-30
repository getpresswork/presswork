"""The pages of the book.

Each function with a name that starts with "test_" is a test. The guide of Presswork
describes what a test can measure: https://getpresswork.github.io/presswork/guide/tests.html
"""

from presswork import Layout, Recorded


def test_typst_has_no_warnings(book: Layout) -> None:
    assert book.warnings == []


def test_all_pages_have_the_same_size(book: Layout) -> None:
    sizes = {(round(page.width, 2), round(page.height, 2)) for page in book}
    assert len(sizes) == 1


def test_no_line_of_a_paragraph_is_alone_on_a_page(book: Layout) -> None:
    alone = []
    for paragraph in book.paragraphs:
        pages = [line.page for line in paragraph.lines]
        on_first, on_last = pages.count(pages[0]), pages.count(pages[-1])
        if len(pages) > 3 and 1 in (on_first, on_last):
            alone.append(paragraph)
    assert alone == []


def test_the_headings_stay_on_their_pages(book: Layout, recorded: Recorded) -> None:
    """The first run saves the pages. The later runs compare with them."""
    recorded("headings", [[line.text, line.page.label] for line in book.headings])
