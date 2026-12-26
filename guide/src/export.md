# Export and preflight

![The Publish workspace with an export profile and its result](../images/publish.png)

## Before you publish

The **Publish** workspace starts with a list of the open problems of the document. Click a line to go to the first problem. Below **Problems for the export profiles**, each problem shows with its page. Click a problem to go to its place in the text.

| Line | Meaning |
| --- | --- |
| Errors | The document does not compile, so an export is not possible. |
| Problems for the export profiles | [Preflight](#preflight) found colors, images, or pages that a profile does not permit. |
| Problems in the layout | The [typesetting QA](typesetting-qa.md) found for example widows or loose lines. |
| Spelling and house style | The [spell checker and the house style](spelling.md) found words in any file of the project. |
| Quotations | The words or the page are different in the [library](tasks-chat-library.md#check-the-quotations). |
| Tickets | The project has open [tickets](tickets.md) on the server. |
| Number and cover | The [details of the book](#details-of-the-book) and the [cover](cover.md) are not complete. |

You can export with open problems, except errors.

## Export

1. Select the **Publish** workspace. It shows the export profiles of the project.
2. Click **Export** next to a profile.
3. Read the result below the profile. It shows the files, the build report, and the preflight problems.
4. Click **Open** to open the file in its program, or **Show in folder** to see it in the file manager.
5. Click a problem to open its source in the Write workspace.

**Export all** makes the files of all profiles, for example the book, the cover, and the e-book.

The export uses the text in the editor, also the changes that you did not save. Presswork writes export files only in the project folder.

If the project uses a different Typst version, that version does the export. Then:

- The export uses the unsaved changes of the main file only. Save the other files before you export.
- Presswork does not do the preflight checks.
- The build report gives the engine as `program` and has no fonts. For a PDF file, it has no number of pages.

Refer to [Typst versions](typst-versions.md).

If the project has no export profiles, the Publish workspace shows one PDF profile.

If the project is on a server, its proof links show below the export profiles. Refer to [Send a proof](proofs.md).

## Export profiles

An export profile keeps the settings of one export, for example the file for the printer.

1. In the **Publish** workspace, click **Add profile**. To change a profile, click **Edit** next to it.
2. Type a name, and select the format.
3. Fill in only the fields that you need. An empty field uses the default value.
4. Click **Save**.

If a value is not correct, the form shows the problem below the field, and Presswork does not save the profile. A warning shows if two profiles write the same file.

To remove a profile, click **Remove**, and then click the button **Remove** with the name of the profile. **Keep** stops the removal. The files of earlier exports stay in the folder.

If `presswork.toml` is open in the editor with changes that you did not save, save it first.

## Profiles in the manifest

The form writes the profiles to `presswork.toml`. It keeps your comments and the other content of the file. A comment directly above a profile goes away with the profile.

You can also write the profiles by hand. Each `[[export]]` table is one profile:

```toml
[[export]]
name = "print"
standards = ["a-2b"]
image-ppi = 300
page-size = "148mm x 210mm"
colors = "cmyk"
output = "out/field-notes-print.pdf"

[[export]]
name = "pages"
format = "png"
output = "out/pages/page-{0p}.png"
```

| Key | Value | Default |
| --- | --- | --- |
| `name` | The name of the profile. This key is necessary. | |
| `format` | `pdf`, `png`, `svg`, or `epub`. | `pdf` |
| `main` | A different Typst file of the project, for example `"cover.typ"`. It gets the number of pages of the book as `sys.inputs.pages`. While this file is open in the editor, the preview shows it. | The main file |
| `standards` | PDF standards, for example `["a-2b", "ua-1"]`. | None |
| `output` | The path of the file in the project folder. For PNG and SVG, `{p}` is the page number, and `{0p}` is the page number with zeros at the start. | Next to the main file |
| `ppi` | The resolution of PNG files. | `144` |
| `cover` | The cover image of an e-book, for example `"art/cover.png"`. The value `"cover.typ"` uses the front of the [print cover](cover.md). | No cover |
| `image-ppi` | Preflight: the lowest resolution of images. | No check |
| `page-size` | Preflight: the trim size of each page, for example `"6in x 9in"`. | No check |
| `bleed` | Preflight: the smallest bleed on each side of each page, for example `"3mm"`. Set the bleed of the pages with `#set page(bleed: 3mm)`. | No check |
| `safe-margin` | Preflight: the smallest distance between a text and the edge of the page, for example `"0.5in"`. | No check |
| `max-ink` | Preflight: the largest sum of the four inks of a color in percent, for example `240`. Your printer tells this limit. The check does not include images. | No check |
| `colors` | Preflight: `cmyk` permits cyan, magenta, yellow, and black (CMYK), gray, and spot colors. `gray` permits only gray. | No check |

The standards are `1.4`, `1.5`, `1.6`, `1.7`, `2.0`, `a-1b`, `a-1a`, `a-2b`, `a-2u`, `a-2a`, `a-3b`, `a-3u`, `a-3a`, `a-4`, `a-4f`, `a-4e`, and `ua-1`.

## E-books

A profile with the format electronic publication (EPUB) makes one file for e-book readers. This function is new, and the HTML output of Typst that it uses is not complete yet. Read the file in an e-book reader before you sell it.

- Each heading of level 1 starts a chapter. The headings of levels 1 and 2 are in the table of contents of the reader.
- Footnotes are in a chapter at the end, with links in both directions. An e-book reader can show a footnote in a small window when you touch its number. References between chapters are links.
- Math, tables, images, lists, code, and quotations are in the file. The reader selects the font, the size of the text, and the margins.
- The title, the authors, and the description come from `#set document(…)`. The language comes from `#set text(lang: …)`.

An e-book has no fixed pages. So page settings, alignment, spacing, shapes, and drawings are not in the file. The export result lists each such part with its place in the source. To keep a drawing, put it in a frame. It then becomes an image:

```typst
#let figure-frame(body) = context {
  if target() == "html" { html.frame(body) } else { body }
}
```

Then write `#figure-frame[…]` around the drawing. PDF files get the drawing itself, and the e-book gets an image of it.

### Details of the book

Shops and e-book readers show details that are not in the text of your book. In the **Publish** workspace, click **Book details…** and fill in the fields that you know. An e-book gets the publisher, the date, the subjects, the description, the rights, and its International Standard Book Number (ISBN).

![The dialog with the details of the book](../images/book-details.png)

Presswork writes the details to the table `[publication]` in `presswork.toml`. Your text can use them too, for example on the copyright page:

```typst
#let book = toml("presswork.toml").publication

#book.rights \
Published by #book.publisher \
ISBN #book.isbn
```

### Accessibility

Presswork writes the accessibility data into each e-book. It tells the reader about the table of contents, the reading order, and the math. If all images have an alternative text, it also tells that a screen reader can read the full book. Shops in the European Union ask for this data.

## Preflight

Preflight examines each export for the limits of its profile. It finds images with a lower resolution, pages with a different size, and pages with less bleed. It also finds text that is too near to the edge of the page. It finds colors with too much ink and colors that the profile does not permit. It also finds fonts and characters that are missing. In the Write workspace, the preview puts a box in the error color around each preflight problem.

Preflight also examines the document for readers who use a screen reader. It finds images without alternative text and tables without a header row. It also finds headings that skip a level, for example a level 3 heading after a level 1 heading. Add the header row with `table.header()`. The table builder adds it for you. Presswork makes tagged PDF files, which screen readers can use.

## Build reports

Each export writes a build report, `<profile name>.report.json`, next to the export files. It records the versions of Presswork and Typst, the profile, the time, and the number of pages. It also records the fonts, the warnings, the preflight problems, and the size and the SHA-256 digest of each file.

## The command-line tool

`presswork-cli` uses the same profiles without a window, for example in CI. Refer to [Install Presswork](install.md#the-command-line-tool).

| Command | Result |
| --- | --- |
| `presswork-cli build` | Compiles the project in the current folder and writes the files of all export profiles. |
| `presswork-cli build --profile print` | Writes only the files of the profile `print`. Give the option again for more profiles. |
| `presswork-cli check` | Compiles the project and finds preflight problems, spelling problems, and house style problems. It writes no files. |
| `presswork-cli check books/field-notes` | Checks the project in a different folder. |

`check` fails when it finds a preflight problem, a misspelled word, or a house style problem. It lists the typesetting QA problems too, but they do not make it fail. It uses the word list of the project, but not your personal dictionary.
