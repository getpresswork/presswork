# Typst versions

![The Toolchains panel with the installed and the available Typst versions](../images/toolchains.png)

Presswork has a built-in Typst engine. A project can also need a different Typst version, for example an older version for an older document.

## Pin a version

Add `typst` to the `[project]` table of `presswork.toml`:

```toml
[project]
name = "Field Notes"
typst = "0.14"
```

The value is a version requirement. `0.14` accepts each 0.14 release. `=0.14.2` accepts only 0.14.2. Presswork selects the version in this sequence:

1. If the project has no pin, or the pin accepts the built-in version, Presswork uses the built-in engine.
2. If not, Presswork uses the newest installed version that agrees with the pin.
3. If no installed version agrees, the status bar shows a warning. Click it to open the Toolchains panel.

## Install a version

1. Select **Typst versions and dictionaries** in the Presswork menu, or click the Typst version in the status bar.
2. The panel lists the installed versions and the versions that are available on GitHub.
3. Click **Install** next to a version. Presswork downloads it, checks its digest, and installs it.
4. Click the row of the version. Presswork writes an exact pin into `presswork.toml`, and the row shows a check mark. Presswork keeps the comments and the layout of the file.

**Remove** deletes an installed version. Presswork lists Typst 0.11.0 and later.

## Official pages or corrected pages

The built-in engine is Typst 0.15.1 with corrections from Presswork. The language is the same, so each document also compiles with the official Typst. Each project selects one of these:

| In the panel | Pages |
| --- | --- |
| **0.15.1-pw**, built in, with corrections | A footnote stays with its reference, a split table keeps all its text, and the list of figures has the correct pages. New projects use this. |
| **0.15.1**, built in, official pages | Each page is the same as with the official Typst 0.15.1, also if it has one of the faults below. |

1. Click the Typst version in the status bar.
2. Click the row of the pages that you want.

The preview, the exports, the Structure panel, and the typesetting QA report work with both. The status bar shows **Typst 0.15.1-pw** for the corrected pages, and **Typst 0.15.1, official pages** for the official ones. The suffix is only a name for people. The pin has no suffix, and `sys.version` in a document is the same with both. Presswork keeps the choice in `presswork.toml`:

```toml
[project]
name = "Field Notes"
typst = "=0.15.1"
typst-corrections = false
```

Select the official pages if a different person also compiles the book with the Typst program or the Typst web app, or if a finished book must keep its page breaks.

With the official pages, the result is different in these conditions:

- A footnote moves its reference to the next page. The footnote can then stay on the page before its reference. A heading can stay alone at the end of a page.
- A footnote that is in a different footnote does not fit on the page. The page can then become larger than the paper, or the footnote is not in the document.
- A figure across all columns has a footnote in its caption. The footnote does not show.
- A table or a block goes across two pages and has a long footnote. Some of its text can then be on no page.
- A floating figure moves to the next page. The list of figures then gives the page before it, and a link to the figure goes to that page.
- A long table has its caption above it. The caption and the heading before it can then stay alone at the end of a page.
- The first entry of an outline does not fit on the page. The title of the outline then stays there alone.
- The last line of a paragraph has a footnote that does not fit. This line then moves to the next page alone.
- A long footnote takes the space of the text. A page can then have only one or two lines of text above it, or no text.
- A heading or a caption has a footnote, and the document has an outline. The footnote is then also on the page of the outline, and the numbers of all footnotes change.
- An e-book has text with a position on the page, for example a date on the right. This text is then not in the e-book.

With both selections, Presswork also corrects some faults that do not change a page:

- A link has only the first part of a word, and the line breaks in that part. The export to PDF then stopped with an error.
- A link contains a different link and goes across two paragraphs. The export to PDF then stopped with an error.
- A show rule for equations matches its own output. The program then stopped.
- A file uses `eval` to import itself. The program then used all the memory.
- A figure has an alternative description. The e-book then did not have it.

An installed version is always the official program, without the corrections. If a new Presswork has a newer built-in Typst, a project with an exact pin needs the installed version. A project with the official pages then keeps its pages. A project with the corrections can get different page breaks.

## Changes with a different version

With a version that is not built in, the preview and the exports use that version. Completion, tooltips, and go to definition use the built-in engine, because they need only the text. These functions need the pages of the built-in engine, and are not available then:

- Jumps between the text and the pages, and the outline.
- The guides, the problem marks, the typesetting QA report, and page compare.
- The preflight checks of exports.
