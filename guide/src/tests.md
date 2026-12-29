# Python tests

A test measures the pages of your book. It fails if a page is not as it must be, for example if a heading moves to a different page. The tests are Python programs that use [pytest](https://docs.pytest.org). You do not need Python on your computer.

![The Python tests panel with a test that failed, because two headings moved to a different page](../images/tests.png)

## Set up the tests

1. Open a project.
2. Select **Python tests** in the Presswork menu or in [Search everywhere](shortcuts.md).
3. Click **Set up the tests**.

The button tells the size of the first download. Presswork downloads [uv](https://docs.astral.sh/uv/), which then downloads Python and pytest. All other projects use the same copy.

Presswork writes the first tests and runs them:

| File | Contents |
| --- | --- |
| `tests/test_book.py` | The first tests. For a Typst package, the file is `tests/test_package.py`. |
| `tests/recorded/` | The saved measurements |
| `pyproject.toml` and `uv.lock` | The versions of Python and of the Python packages. Each computer uses the same versions. |

Keep these files in the project, also in version control. Presswork installs the packages in a folder of its own, not in the project.

## Run the tests

Click the triangle at the top of the panel. Presswork first saves all open files. Alt+2 opens and closes the panel of a project that has tests.

While the tests run, the list marks the test that runs now. The line above the list tells its name and its number.

Click a test to open its file. If the test failed, the cursor goes to the line that stopped it.

Below a test that failed, the panel shows the reason in one line. If one measurement changed, the line shows its old and its new value. If Python cannot read a test file, the line tells the place of the error, for example `Line 9: invalid syntax`.

Click the reason to see all that pytest and the test printed. The **Logs** panel opens at the part about this test, in the tab **Python tests**. The **Show the output** icon at the top of the tests panel opens the same tab. There you can select and copy a part of the output. The **Copy the output** icon copies the selected part, or all of it. The tab keeps the last 5,000 lines of the last run.

Presswork asks you once for each project, before the first run. Refer to [What a test can do](#what-a-test-can-do).

To run the tests before each export, turn on **Run the tests before each export** at the bottom of the panel. If a test fails, the export waits, and you select what to do.

### In a project on a server

The tests of a project on a server run on your computer, with the current texts of all persons. The other persons get the new test files and the saved measurements immediately. The question before the first run is for you only. If you trust the project, the tests run also after a different person changes them. The [sandbox](#what-a-test-can-do) limits them in the same way.

## What a test can do

Tests are programs, and a project can come from a different person. So Presswork runs them in a sandbox. The sandbox is a function of the operating system that limits a program:

| A test can | A test cannot |
| --- | --- |
| Read the files of the project, Python, the installed packages, and the programs of the system | Read your other files |
| Write in a temporary folder, which Presswork deletes after the run | Change a file of the project or of your computer |
| Start programs, which have the same limits | Use the network, or reach a program that you use |

Presswork downloads the packages of Typst Universe that the project names before the tests start. If you save measurements, Presswork itself writes them into the project.

The installation also starts no program of the project. So a Python package must have a file for your system that is ready to use (a wheel).

If the sandbox cannot start, the tests do not run. On Linux, the kernel must have version 5.13 or later. An older system, such as AlmaLinux 8, needs the package `bubblewrap`.

A sandbox can have a fault, as each program can. Run the tests only if you trust the project.

## Write a test

A test is a function with a name that starts with `test_`. An `assert` line tells what must be true:

```python
from presswork import MM, Layout


def test_the_preface_starts_on_a_right_hand_page(book: Layout) -> None:
    preface = book.line("Preface", part="heading")

    assert preface.page.is_right_hand
    assert preface.top > 40 * MM
```

`book` has the pages of the main file of the project. To examine a small document, use `typeset`:

```python
from presswork import Typeset


def test_a_quote_has_an_indent_at_both_sides(typeset: Typeset) -> None:
    layout = typeset("""
        #quote(block: true)[Good ink dries slowly.]
    """)
    quote = layout.line("Good ink")

    assert quote.left > layout.pages[0].margin.left
```

The paths in the text start in the folder of the test. A path that starts with `/` starts in the project folder. `typeset(file="appendix.typ")` typesets a file. `inputs={"format": "a5"}` gives values to `sys.inputs`.

### Find a place

| Expression | Result |
| --- | --- |
| `book.line("Good ink")` | The only line with these words. The test fails if there is no such line, or more than one. |
| `book.lines_with("ink")` | All lines with these words |
| `book.paragraph("Good ink dries")` | The only paragraph with these words, also if they go across two lines |
| `book.headings` | The lines of the headings |
| `book.page("iv")` | The page with this printed number |
| `book.pages[0]` | The first page of the file |
| `book.labels["plate"]` | The place of the label `<plate>` |
| `book.warnings` | The warnings from Typst |

### Measure it

All lengths are in points, from the left or the top edge of the page. `MM` is one millimeter in points.

| Item | Measurements |
| --- | --- |
| Line | `page`, `part`, `text`, `left`, `right`, `top`, `bottom`, `baseline`, `size`, `font`, `weight`, `style`, `color` |
| Line of a paragraph | also `indent`, `ratio`, `is_first`, `is_last`, `is_hyphenated` |
| Paragraph | `text`, `lines`, `pages` |
| Page | `number`, `label`, `width`, `height`, `margin`, `lines`, `body`, `notes`, `header`, `footer`, `spaces`, `drawings`, `is_right_hand`, `is_empty` |

The `part` of a line is `text`, `heading`, `caption`, `contents`, `note`, `header`, or `footer`.

## Write Typst in Python

`typst` has all elements of Typst as Python classes, so a test does not need the signs of the Typst language. The editor completes their names and shows their parameters:

```python
from presswork import Typeset, about, typst
from presswork.typst import cm, percent


def test_the_columns_have_the_same_width(typeset: Typeset) -> None:
    layout = typeset(
        typst.page.set(width=cm(12), margin=cm(2)),
        typst.table("Paper", "Weight", columns=[percent(50), percent(50)], inset=cm(0)),
    )

    assert layout.line("Paper").left == about(cm(2))
    assert layout.line("Weight").left == about(cm(6))
```

- `typst.par.set(justify=True)` is a set rule. `typst.heading.show(...)` is a show rule.
- A name with a hyphen in Typst has an underscore in Python: `first_line_indent`.
- Text in an element stays as it is. `typst.heading("100% of #1")` shows these words, because Python writes the signs of Typst correctly.
- A string that you give to `typeset` itself is in the language of Typst. Each part starts on its own line. To put parts on one line, use `+`: `"Refer to " + typst.ref("ink") + "."`.
- `typst.heading("Ink").label("ink")` gives a label.
- `about(cm(2))` permits a difference of 0.05 points.

If a name or a parameter is wrong, the test stops at that line. It also tells the nearest correct name: `Did you mean 'columns'?`

### Test your package

In the tests of a Typst package, `package` has the functions of the package. Presswork reads their names and their parameters from the source:

```python
from presswork import Package, Typeset


def test_a_letter_starts_with_the_name(typeset: Typeset, package: Package) -> None:
    layout = typeset(package.letter("Thank you for the ink.", to="Ann"))

    assert layout.line("Dear Ann").page.number == 1
```

`package.imports` is the `#import` line, for a document in the language of Typst.

## Save measurements

Some values are correct because they do not change. Give them to `recorded`:

```python
from presswork import Layout, Recorded


def test_the_headings_stay_on_their_pages(book: Layout, recorded: Recorded) -> None:
    recorded("headings", [[line.text, line.page.label] for line in book.headings])
```

A later run compares the values with the saved values. If they are different, the test fails and shows each change:

```text
These measurements changed:
headings, Presses: 70 -> 72
```

If the new values are correct, click **Save the new measurements** below the test. If they are not, correct the book.

## Tests without the window

`presswork-cli test` runs the same tests, for example in continuous integration (CI). `presswork-cli test --set-up` writes the first files. The words after `--` go to pytest:

```bash
presswork-cli test -- -k headings
presswork-cli test -- --record
```

The option `--record` saves the measurements. Refer to [The command-line tool](export.md#the-command-line-tool).

## Remove uv and Python

The Toolchains panel shows uv and its version. **Remove** deletes uv. The Python versions and the packages are in the folders of uv, and other programs can use them. [Folders and network access](folders.md) shows these folders.
