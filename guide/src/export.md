# Export and preflight

![The Publish workspace with an export profile and its result](../images/publish.png)

## Before you publish

The **Publish** workspace starts with a list of the open problems of the document. Click a line to go to the first problem. Below **Problems for the export profiles** and **Problems in the Typst source**, each problem shows with its page or its file. Click a problem to go to its place in the text. If a problem occurs on more than one page, its row shows the number of pages. Click the row to see the page numbers, then click a number to go to that page.

| Line | Meaning |
| --- | --- |
| Errors | The document does not compile, so an export is not possible. |
| Problems for the export profiles | [Preflight](#preflight) found colors, images, or pages that a profile does not permit. |
| Problems in the layout | The [typesetting QA](typesetting-qa.md) found for example widows or loose lines. |
| Spelling and house style | The [spell checker and the house style](spelling.md) found words in any file of the project. |
| Problems in the Typst source | The [checks of the source](source-checks.md#checks-of-the-source) found for example a variable that nothing uses. |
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

If some pages changed after the last complete export, their numbers show below the profile. Click **Export only these pages** to make a PDF file with only these pages. Refer to [Send only the changed pages](page-locks.md#send-only-the-changed-pages).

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

If a value is not correct, the form shows the problem in the place of the hint, and Presswork does not save the profile. A warning shows if two profiles write the same file.

To remove a profile, click **Remove**, and then click the button **Remove** with the name of the profile. **Keep** stops the removal. The files of earlier exports stay in the folder.

A right-click on a profile shows the commands of its buttons. A right-click on a problem, in the list above the profiles or below a profile, copies its text.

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
| `icc-profile` | The color profile of your printer, for example `"print/coated.icc"`. The standard `x-4` needs this key. Refer to [Files for a printer](#files-for-a-printer). | None |
| `cover` | The cover image of an e-book, for example `"art/cover.png"`. The value `"cover.typ"` uses the front of the [print cover](cover.md). | No cover |
| `image-ppi` | Preflight: the lowest resolution of images. | No check |
| `page-size` | Preflight: the trim size of each page, for example `"6in x 9in"`. | No check |
| `bleed` | Preflight: the smallest bleed on each side of each page, for example `"3mm"`. Set the bleed of the pages with `#set page(bleed: 3mm)`. | No check |
| `safe-margin` | Preflight: the smallest distance between a text and the edge of the page, for example `"0.5in"`. | No check |
| `max-ink` | Preflight: the largest sum of the four inks of a color in percent, for example `240`. Ask your printer for this limit. The check does not include images. | No check |
| `colors` | Preflight: `cmyk` permits cyan, magenta, yellow, and black (CMYK), gray, and spot colors. `gray` permits only gray. | No check |

The standards are `1.4`, `1.5`, `1.6`, `1.7`, `2.0`, `a-1b`, `a-1a`, `a-2b`, `a-2u`, `a-2a`, `a-3b`, `a-3u`, `a-3a`, `a-4`, `a-4f`, `a-4e`, `ua-1`, and `x-4`.

## Files for a printer

Many printers ask for a PDF/X-4 file. This standard makes sure that the file contains all that the printer needs: the fonts, the trim size of each page, and the colors of the printing process.

1. Ask your printer for the International Color Consortium (ICC) profile of the printing process. It is a file with the extension `.icc` or `.icm`.
2. Put the file into the project folder.
3. In the **Publish** workspace, click **Edit** next to the profile for the printer.
4. Select **Make a file for a printer (PDF/X-4)**.
5. In **ICC profile**, type the path of the file, for example `print/coated.icc`.
6. Click **Save**, then click **Export**.
7. Send the file to your printer for a test before you order the book.

The document needs a title, for example `#set document(title: [Field Notes])`.

A PDF/X-4 file is different from other PDF files:

- Black and gray text uses only the black ink. Without PDF/X-4, a printer can mix it from all four inks.
- Colors from `cmyk(…)` go to the printer without a change. The printer converts red, green, and blue (RGB) colors with the ICC profile. This includes black and gray colors in SVG images. To find RGB colors in your document, set **Colors** of the profile to CMYK.
- The file has no links and no tags for screen readers. For a file to read on a screen, make a second profile.
- The file cannot contain an image that is a PDF file. Preflight shows these images. Use an SVG file in its place.
- The file cannot also be a PDF/A or a PDF/UA file.

Presswork makes these files only with its built-in Typst engine. If the project uses a [different Typst version](typst-versions.md), the export gives an error.

## E-books

A profile with the format electronic publication (EPUB) makes one file for e-book readers. This function is new, and the HTML output of Typst that it uses is not complete yet. Read the file in an e-book reader before you sell it.

- Each heading of level 1 starts a chapter. The headings of levels 1 and 2 are in the table of contents of the reader.
- Footnotes are in a chapter at the end, with links in both directions. An e-book reader can show a footnote in a small window when you touch its number. References between chapters are links.
- Math, tables, images, lists, code, and quotations are in the file. The reader selects the font, the size of the text, and the margins.
- The title, the authors, and the description come from `#set document(…)`. The language comes from `#set text(lang: …)`.

An e-book does not have fixed pages, so the page settings, page breaks, and vertical spaces do nothing there. Presswork keeps the text of each element that has a place on the page:

- Aligned text and text with a margin (`align`, `pad`) keep their position. A title in the center stays in the center.
- The parts of a grid or a stack stay together, for example two images side by side in one figure.
- Text that is moved, turned, or in a shape is in its place in the sequence of the source, without the shape.

If the project uses the [official pages](typst-versions.md#official-pages-or-corrected-pages), this text is not in the e-book.

Lines and shapes without text are not in the file. The export result lists each part that is not there, with its place in the source. To keep a drawing, put it in a frame. It then becomes an image:

```typst
#let figure-frame(body) = context {
  if target() == "html" { html.frame(body) } else { body }
}
```

Then write `#figure-frame[…]` around the drawing. PDF files get the drawing itself, and the e-book gets an image of it.

### Details of the book

Shops and e-book readers show details that are not in the text of your book. In the **Publish** workspace, click **Book details…** and fill in the fields that you know. An e-book gets the publisher, the date, the subjects, the description, the rights, and its International Standard Book Number (ISBN).

![The dialog with the details of the book](../images/book-details.png)

If the book is in a project of a server, each ISBN field has the button **Take a number**. It puts the next free number of your organization into the field. Click **Save** to keep the number. An administrator adds the numbers in **Administration**.

Presswork writes the details to the table `[publication]` in `presswork.toml`. Your text can use them too, for example on the copyright page:

```typst
#let book = toml("presswork.toml").publication

#book.rights \
Published by #book.publisher \
ISBN #book.isbn
```

| Key | Value |
| --- | --- |
| `publisher` | The name of the publisher. |
| `isbn` | The ISBN of the printed book. The barcode on the cover uses it. |
| `ebook-isbn` | The ISBN of the e-book. |
| `published` | The date of publication: a year, a month, or a day, for example `"2027-03"`. |
| `subjects` | A list of subjects, for example `["Printing", "Paper"]`. |
| `description` | The text that shops show next to the book. |
| `rights` | The copyright line, for example `"© 2027 Ann Field"`. |
| `subtitle` | The subtitle of the book. |
| `thema` | A list of Thema subject codes, for example `["WFH"]`. |
| `bisac` | A list of subject codes of the Book Industry Standards and Communications (BISAC) list, for example `["CRA049000"]`. |
| `prices` | The prices of the printed book, for example `["24.00 EUR", "26.00 USD"]`. |
| `ebook-prices` | The prices of the e-book. |
| `[[publication.contributor]]` | A person of the book, with a `name` and a `role`: `author`, `editor`, `translator`, `illustrator`, `photographer`, `foreword`, `introduction`, or `afterword`. |
| `binding` | The binding for the [price of one copy](#the-price-of-one-copy): `"paperback"` or `"hardcover"`. |
| `ink` | The ink of the pages for that price: `"black"`, `"standard-color"`, or `"premium-color"`. |
| `currency` | The currency of that price: `"USD"`, `"EUR"`, `"GBP"`, `"CAD"`, or `"AUD"`. |

### The data for shops

Shops and distributors get the data of a book as a file in the format ONline Information eXchange (ONIX) for Books 3.0. Presswork writes this file from the details of the book.

![The part Data for shops of the Publish workspace, with the written file](../images/shop-data.png)

1. Click **Book details…**, and fill in the ISBN, the publisher, and the date of publication. The group **For shops** has the subtitle, the persons, the subject codes, and the prices.
2. In the part **Data for shops**, click **Export**. Presswork writes the file next to your main file. The name of the file is the ISBN.
3. Send the file to your distributor.

The title, the authors, and the language come from your book. The number of pages and the page size come from the typeset pages. If the book has an ISBN for the e-book too, the file describes the two products, and each product names the other one.

Presswork shows the part only for a book with an ISBN. If a necessary detail is missing, the part shows its name and writes no file.

## The price of one copy

The **Publish** workspace shows what one printed copy costs at Amazon KDP, IngramSpark, and Lulu. The price follows your book: when the number of pages changes, the price changes too.

![The price of one copy at three printers](../images/price.png)

1. Select the binding, the ink of the pages, and the currency. Presswork writes them to `presswork.toml`.
2. Read the price of each printer. If a printer cannot make the book, its line shows the reason, for example **Not in this page size**.

The line below the prices shows the number of pages, the page size, and the day of the rates. A sheet has two sides, so an odd number of pages counts as one page more. The prices do not include the shipment and the taxes.

In a project on a server, only administrators see the price. Other members can write a reason and click **Ask an administrator**. The administrators get the request in the [inbox](tickets.md#the-inbox), and allow it for a day or a week. The answer comes to your inbox too.

### Accessibility

Presswork writes the accessibility data into each e-book. It describes the table of contents, the reading order, and the math. If all images have an alternative text, it also says that a screen reader can read the full book. Shops in the European Union ask for this data.

## Check the file against its standard

Presswork can check a finished file with the reference program of its standard. Shops and archives often use the same program.

| File | Program |
| --- | --- |
| PDF/A and PDF/UA | veraPDF |
| E-book (EPUB) | EPUBCheck |

1. Export the file. The profile then shows if a program can check it.
2. The first time, click **Download and check**. Presswork downloads the program and a Java runtime for it. The text next to the button shows the size.
3. Read the result below the profile. If the file does not agree with the standard, each problem has its rule and its pages, or its place in the e-book.

After the first download, Presswork checks each new export without a click. The [build report](#build-reports) contains the full result.

To remove a program, open the [Typst versions and dictionaries](typst-versions.md) panel, and click **Remove** next to the program.

Other PDF files, such as PDF/X-4, have no free reference program. [Preflight](#preflight) examines these files.

## Preflight

Preflight examines each export for the limits of its profile. It finds images with a lower resolution, pages with a different size, and pages with less bleed. It also finds text that is too near to the edge of the page. It finds colors with too much ink and colors that the profile does not permit. It also finds fonts and characters that are missing. In the Write workspace, the preview puts a box in the error color around each preflight problem.

Preflight also examines the document for readers who use a screen reader. It finds images without alternative text and tables without a header row. It also finds headings that skip a level, for example a level 3 heading after a level 1 heading. Add the header row with `table.header()`. The table builder adds it for you. Presswork makes tagged PDF files, which screen readers can use.

## Build reports

Each export writes a build report, `<profile name>.report.json`, next to the export files. It records the versions of Presswork and Typst, the profile, the time, and the number of pages. It also records the fonts, the warnings, the preflight problems, and the size and the SHA-256 digest of each file. If a program [checked the file](#check-the-file-against-its-standard), the report has the name and the version of the program and all problems that it found.

## The command-line tool

`presswork-cli` uses the same profiles without a window, for example in CI. Refer to [Install Presswork](install.md#the-command-line-tool).

| Command | Result |
| --- | --- |
| `presswork-cli build` | Compiles the project in the current folder and writes the files of all export profiles. |
| `presswork-cli build --profile print` | Writes only the files of the profile `print`. Give the option again for more profiles. |
| `presswork-cli build --verify` | Also checks each PDF/A, PDF/UA, and EPUB file with veraPDF or EPUBCheck. It fails if a file does not agree with its standard. The first check downloads these programs. |
| `presswork-cli build --shop-data` | Also writes the [data for shops](#the-data-for-shops). It fails if a necessary detail is missing. |
| `presswork-cli check` | Compiles the project and finds preflight problems, spelling problems, and house style problems. It writes no files. |
| `presswork-cli check books/field-notes` | Checks the project in a different folder. |
| `presswork-cli format` | Writes all Typst files of the project in the [standard format](source-checks.md#format-a-file) and shows the files that changed. |
| `presswork-cli format --check` | Shows the files that need a format and changes no files. It fails if there are such files. |
| `presswork-cli test` | Runs the [Python tests](tests.md) of the project. It fails if a test fails. The first run downloads uv and Python. |
| `presswork-cli test --set-up` | Writes the first tests, and the files that they need. |

`check` fails when it finds a preflight problem, a misspelled word, or a house style problem. It lists the typesetting QA problems and the problems in the Typst source too, but they do not make it fail. It uses the word list of the project, but not your personal dictionary.

### Packages from a Git repository

If `presswork.toml` names the [Git repository of a package](docs-and-packages.md#packages-from-a-git-repository), `presswork-cli` downloads the version that the document imports. It does not ask first, so read the `[packages]` part of a project that you do not know. Git must be on the computer.

### Packages of your team

A document can use the [packages of your team](docs-and-packages.md#packages-of-your-team) without the desktop application. Make an access token in [your account](connect.md), and set two environment variables:

| Variable | Value |
| --- | --- |
| `PRESSWORK_SERVER` | The address of the server, for example `https://presswork.example.com`. |
| `PRESSWORK_TOKEN` | The access token. |

`presswork-cli` then downloads the packages that the computer does not have.

An administrator can also publish a package:

| Command | Result |
| --- | --- |
| `presswork-cli publish-package letterhead` | Publishes the package in the folder `letterhead`. |
| `presswork-cli publish-package --organization "Field Press"` | Publishes the package in the current folder for this organization. The option is necessary if you are an administrator of more than one. |
