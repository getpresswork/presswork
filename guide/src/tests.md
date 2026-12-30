# Python tests

A test measures the pages of your book. It fails if a page is not as it must be, for example if a heading moves to a different page. The tests are Python programs that use [pytest](https://docs.pytest.org). You do not need Python on your computer.

![The Python tests panel with a test that failed. It shows what the test measured and what it wants. The editor shows the measured values at the ends of the lines](../images/tests.png)

## Set up the tests

1. Open a project.
2. Select **Python tests** in the Presswork menu or in [Search everywhere](shortcuts.md).
3. Click **Set up the tests**.

The button shows the size of the first download. Presswork downloads [uv](https://docs.astral.sh/uv/), which then downloads Python and pytest. All other projects use the same copy.

Presswork writes the first tests and runs them:

| File | Contents |
| --- | --- |
| `tests/test_book.py` | The first tests. For a Typst package, the file is `tests/test_package.py`. |
| `tests/recorded/` | The saved measurements |
| `pyproject.toml` and `uv.lock` | The versions of Python and of the Python packages. Each computer uses the same versions. |

Keep these files in the project, also in version control. Presswork installs the packages in a folder of its own, not in the project.

## Run the tests

Click the triangle at the top of the panel. Presswork first saves all open files. Alt+2 opens and closes the panel of a project that has tests.

While the tests run, the list marks the test that runs now. The line above the list shows its name and its number.

Click a test to open its file. If the test failed, the cursor goes to the line that stopped it.

Presswork asks you once for each project, before the first run. Refer to [What a test can do](#what-a-test-can-do).

To run the tests before each export, turn on **Run the tests before each export** at the bottom of the panel. If a test fails, the export waits, and you select what to do.

Below a test that failed, the panel shows what the test measured and what it wants:

> “Good books start with good paper. The…” on page 1 starts 18.0 mm from the left edge of the page. The test wants more than 20.0 mm.

If one saved measurement changed, the panel shows its old and its new value. If Python cannot read a test file, the panel shows the place of the error, for example `Line 9: invalid syntax`.

### See the measured page

Click the reason. The page opens in the pane of the preview, with a mark around the line that the test measured. This also shows the pages of a small document that only the test typesets. When you close the page, the pane shows the preview again.

![The page that a test measured, with a mark around the measured line](../images/tests-page.png)

### See the measured values

After a run, the editor shows in gray what each line of the test measured, at the end of the line. For example, `28.9 mm` after an `assert` line helps you to select the limit for your test. If a line ran more than one time, the editor shows the smallest and the largest value. If a value does not fit in the pane, the editor does not show it. When you change a line, its value goes away.

### See the output

To see all that pytest and the test printed, right-click a test that failed and select **Show the output**. The **Logs** panel opens at the part about this test, in the tab **Python tests**. If a test did not measure a page, a click on its reason opens the same part. The **Show the output** icon at the top of the tests panel opens the same tab. There you can select and copy a part of the output. The **Copy the output** icon copies the selected part, or all of it. The tab keeps the last 5,000 lines of the last run.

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

### Start with an example

1. Click the plus sign at the top of the panel.
2. Select a test in the list, for example **A chapter starts on a right-hand page**.

Presswork writes the test at the end of your test file, together with the lines that it needs at the top of the file. The words come from your book, for example its first heading. The editor selects the first value that you can change.

![The list of examples in the Python tests panel](../images/tests-examples.png)

### Write your own test

A test is a function with a name that starts with `test_`. An `assert` line shows what must be true:

```python
from presswork import Layout
from presswork.typst import cm


def test_the_preface_starts_on_a_right_hand_page(book: Layout) -> None:
    preface = book.line("Preface", part="heading")

    assert preface.page.is_right_hand
    assert preface.top > cm(4)
```

`book` has the pages of the main file of the project. When you type `book.line("`, the editor shows the headings of your book. After `book.labels["`, it shows the labels.

To examine a small document, use `typeset`:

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

### If you write Typst by habit

Python and Typst write some things differently. The editor marks these places and shows what Python needs. Put the cursor on the mark and press Ctrl+. (period) to correct it, or use the right-click menu.

| Typst | Python |
| --- | --- |
| `2cm` | `cm(2)` |
| `first-line-indent: 1em` | `first_line_indent=em(1)` |
| `true`, `false`, `none`, `auto` | `True`, `False`, `None`, `typst.auto` |
| `(left: 1cm, right: 2cm)` | `{"left": cm(1), "right": cm(2)}` |
| `typst.heading[Ink]` | `typst.heading("Ink")` |
| `let width = 2` | `width = 2` |
| `// A comment` | `# A comment` |

If a name of `presswork` is not imported, the same menu adds the `import` line.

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

All lengths are in points, from the left or the top edge of the page. Compare them with a length: `line.left > cm(2)`, `line.size == pt(10)`, or `line.right < page.area.right + mm(1)`. Lengths that differ by less than 0.05 points are equal.

| Item | Measurements |
| --- | --- |
| Line | `page`, `part`, `text`, `left`, `right`, `top`, `bottom`, `baseline`, `space_above`, `size`, `font`, `weight`, `style`, `color` |
| Line of a paragraph | also `indent`, `ratio`, `is_first`, `is_last`, `is_hyphenated` |
| Paragraph | `text`, `lines`, `pages` |
| Page | `number`, `label`, `width`, `height`, `margin`, `lines`, `body`, `notes`, `header`, `footer`, `spaces`, `drawings`, `is_right_hand`, `is_empty` |

The `part` of a line is `text`, `heading`, `caption`, `contents`, `note`, `header`, or `footer`.

## Write Typst in Python

`typst` has all elements of Typst as Python classes, so a test does not need the signs of the Typst language. The editor completes their names and shows their parameters:

```python
from presswork import Typeset, typst
from presswork.typst import cm, percent


def test_the_columns_have_the_same_width(typeset: Typeset) -> None:
    layout = typeset(
        typst.page.set(width=cm(12), margin=cm(2)),
        typst.table("Paper", "Weight", columns=[percent(50), percent(50)], inset=cm(0)),
    )

    assert layout.line("Paper").left == cm(2)
    assert layout.line("Weight").left == cm(6)
```

- `typst.par.set(justify=True)` is a set rule. `typst.heading.show(...)` is a show rule.
- A name with a hyphen in Typst has an underscore in Python: `first_line_indent`.
- Text in an element stays as it is. `typst.heading("100% of #1")` shows these words, because Python writes the signs of Typst correctly.
- A string that you give to `typeset` itself is in the language of Typst. Each part starts on its own line. To put parts on one line, use `+`: `"Refer to " + typst.ref("ink") + "."`.
- `typst.heading("Ink").label("ink")` gives a label.
- `about(cm(2), within=1)` permits a larger difference, here 1 point.

If a name or a parameter is wrong, the test stops at that line. It also shows the nearest correct name: `Did you mean 'columns'?`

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
