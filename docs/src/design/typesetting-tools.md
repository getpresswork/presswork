# Typesetting tools

This chapter describes the tools that Presswork gives to typesetters and designers. Each tool writes or examines normal Typst code. So a project stays a normal Typst project.

## Style panel

The style panel has forms for the page size, the margins, the columns, and the running heads. It also has forms for the page numbers, the headings, the paragraphs, and the lists.

- The panel writes `set` rules and `show` rules into a style file of the project.
- The code stays visible. If you edit the code, the panel reads it again.
- If the panel cannot read a rule, it shows the rule as code.

In milestone 2, the panel is a dialog with these properties (D277):

- **Page design…** in the Presswork menu opens it for the open Typst file.
- It has the title, the paper, the four margins, the columns, the page numbers, and the running head. It also has the font, the text size, the language, and the alignment. The last fields are the space between lines, the first line indent, and the heading numbers.
- It reads the `set` rules before the first content of the file. A later `set` rule is for one part of the document, so the dialog does not use it.
- A value that the dialog cannot read, for example a variable, stays as it is. The dialog says that code sets this value.
- **Save** changes only the values that you changed, in one undo step. A new value goes into the rule that is there, or into a new rule after the last one.
- The list of fonts has the fonts that the built-in Typst engine can use.
- The running head is one of two pieces of Typst code. The first shows the chapter title. The second shows the book title on left pages and the chapter title on right pages. The dialog knows its own code when it reads the file again. Different code for the `header` argument stays as it is.
- It has the bullet, the item numbers, and the indents of the lists.
- A separate style file comes later.

## Builders

| Builder | Function |
| --- | --- |
| Table builder | A grid editor for Typst tables, with spans, header rows, and alignment. |
| Math builder | An equation editor with a symbol palette and a live preview. It writes Typst math. |
| Chart builder | A chart from a data file, with the chart type, the axes, and the series. It writes the Typst code for a chart package from Typst Universe. |

Each builder writes normal Typst code. You can open the code again in the builder.

In milestone 2, the table builder does these things (D276):

- **Table…** in the Presswork menu opens the table at the cursor. Without a table at the cursor, it starts a new one with three columns, a header row, and two more rows.
- The builder reads the `columns` and `align` arguments, `table.header`, `table.cell`, and the cells in square brackets. It keeps the text of all other named arguments.
- It does not open a table with other parts, for example `table.hline`, a cell with its own position, comments, or a loop. A notice says so. So the builder never removes a part that it does not know.
- The changes go into the source in one undo step. If the table did not change in the builder, the source stays as it is.
- If a different person changes the table while the builder is open, the builder does not write. It shows a message.
- Text that is not correct markup, for example one `*`, gets a backslash. So a cell cannot break the source after it.
- The width of a column is a length, a ratio, or a fraction. With a different text in a width field, the field has a red border, and the table cannot be saved.
- **Merge cells** starts a mode in which two clicks merge a block of cells. A click on a merged cell divides it. The merged cell keeps the text of all its cells.
- The builder places the cells as Typst does. A merged cell that goes over the edge of the table, or over a different cell, makes the table not editable.

In milestone 2, the math builder does these things (D278):

- **Equation…** in the Presswork menu opens the equation at the cursor. Without an equation at the cursor, it starts a new one.
- The field contains Typst math, without the dollar signs. The palette has structures, Greek letters, operators, relations, arrows, and sets. A click puts the Typst name of the symbol at the cursor.
- The preview shows the equation after each change. It does not know the names that the document defines, so it cannot show an equation with such a name. You can save the equation.
- An equation with incorrect syntax, for example an open text, cannot be saved.
- If a different person changes the equation while the builder is open, the builder does not write. It shows a message.

## Lift from PDF

The lift function rebuilds content from an area of a PDF page as Typst code. The PDF file can be a library file, an asset, or an imported file.

| Content | Method | Result |
| --- | --- | --- |
| Chart | Presswork reads the axes, the ticks, the labels, and the marks in the vector graphics. It finds the chart type and calculates the data values from the positions and the axis scales. | A data file and a Typst chart that uses it. The chart opens in the chart builder. |
| Chart, as a fallback | If Presswork cannot find the chart type, it copies the vector paths and the text. | Typst code for the shapes and the text, which you can edit. |
| Chart in an image | AI assistance reads the image and proposes the data values. A person checks each value. | A draft data file and a Typst chart. |
| Table | Claude reads the cells, the rows, the columns, the spans, and the header rows from the picture. Presswork compares each text with the words of the page (D505). For scanned pages, it uses the optical character recognition (OCR) result. | A Typst table. It opens in the table builder. |
| Equation | Presswork uses the glyphs and their positions in vector PDF files. For images, it uses AI assistance. | Typst math. It opens in the math builder. |

Presswork shows the original area and the result side by side. The result is a suggestion.

If the PDF file is from a different rights holder, Presswork links the result to its source page. It also makes a clearance with the status "necessary". Refer to [Production](production.md).

## Brand kits

- A brand kit is a team package with the fonts, the colors, the page designs, and the series designs of the organization.
- The template gallery shows the brand kits and the templates of the team.
- A new project can start from a template in the gallery.

## Typesetting QA report

The typesetting QA report examines the compiled layout. It shows the problems in groups, with the largest ones first (D383). It finds these problems:

- Widows: the last line of a paragraph at the top of a page.
- Orphans: the first line of a paragraph at the bottom of a page.
- Stacked hyphens: more consecutive hyphenated lines than the limit.
- Loose lines: lines with word spaces wider than the limit.
- Short last lines: last lines with fewer characters than the limit.
- Text outside of the margins.

The preview marks each problem on its page. The QA panel lists the problems, and each item links to its source. It also searches for a small change of the letterspacing that corrects a paragraph (D390). AI assistance can propose small text edits that correct a break.

In milestone 2, the report found the first five problems (D185). It now also finds text outside of the margins:

- The report finds the paragraphs from the tags of the Typst output. So headings, table cells, and other text outside of paragraphs do not count. The lines of a paragraph come from the layout of Typst, so a high formula does not divide its line (D407).
- A widow or an orphan is a line alone on a different page or in a different column. A two-line paragraph across a break has both.
- A line is hyphenated when it ends with a soft hyphen that Typst added, or with a hyphen. By default, more than three hyphenated lines in sequence are one problem.
- A line is loose when one of its word spaces is wider than the limit, by default 150 % of the normal width of the space. The last line of a paragraph is never loose.
- A last line is short when it has fewer characters than the limit, by default five characters, without spaces. Paragraphs with one line do not count.
- The `[typeset]` table of the manifest can change the limits and can switch off widows and orphans (D196). Refer to [Interface](interface.md) for the keys.
- Text outside of the margins is each line that goes into a margin, also in headings and tables (D375). Headers, footers, and text from `place` do not count.

The Typeset workspace shows the report of the last compilation in a panel at the left, and the preview at the right (D192). Each problem gives its page. A click on a problem scrolls the preview to the problem and marks its place.

The pen button at the right of a problem opens the Write workspace and selects the source of the line. The preview puts a box in the warning color around each problem on its page, and the tooltip of the box describes the problem (D191). The report needs the built-in Typst engine. `presswork-cli check` also lists these problems, but they do not change its exit code.

The wand button at the right of a problem searches for a letterspacing that corrects the paragraph (D390). Presswork typesets the document with changes of up to 1 percent of the type size. It shows a maximum of three versions that correct the paragraph and cause no new problem. The preview shows the pages of the selected version, and **Use this version** writes it into the source.

## Baseline grid check

The baseline grid check finds lines of body text that are not on the baseline grid of the page design. The grid comes from the manifest of the project (D194).

In milestone 2, the baseline grid check does these things (D195):

- `baseline-grid` in the `[typeset]` table of `presswork.toml` sets the distance between the grid lines and starts the check. `baseline-start` sets the first grid line, from the top of the page. Without `baseline-start`, the baseline of the first line of body text in the document is the first grid line. With `baseline-from = "margin"`, the grid starts again at the top margin of each page (D375). Refer to [Interface](interface.md) for the keys.
- Body text is the lines of paragraphs in the most frequent text size. So headings, footnotes in a smaller size, and display text do not count.
- A line is on the grid when its baseline is 0.1 pt or less from a grid line. Each other line of body text is a problem in the typesetting QA report. The problem gives the distance to the nearest grid line, in the unit of `baseline-grid`. A line in the middle between two grid lines is below the upper grid line.
- The guides of the preview show the grid lines, from the first grid line to the bottom of the page.
- `presswork-cli check` lists the lines off the grid as warnings, with the other problems of the QA report.

## Soft proof

The soft proof shows the printed colors in the preview. Presswork converts the colors with the International Color Consortium (ICC) profile of the export profile. It also marks colors that are outside of the color range of the profile.

## Hyphenation exceptions

- An organization keeps lists of words with their correct hyphenation, for each language.
- The Presswork helper package applies the lists with Typst `show` rules. So projects still compile with the Typst command-line tool.

## Copyfitting

- Before typesetting, the copyfitting assistant estimates the page count from the word count and the page design.
- After typesetting, it proposes small changes to reach a target page count, for example in the leading, the tracking, or the space between paragraphs.
- Each proposal is a suggestion that shows the new page count.
- The print plan gives the target page count. Refer to [Production](production.md).

## Version migration

The version migration moves a project to a new Typst version in these steps:

1. Install the new Typst version.
2. Compile the project with the old version and with the new version.
3. Compare the pages of the two results visually.
4. List the deprecation warnings and the changed pages.
5. Make suggestions that correct the known syntax changes automatically.
6. Change the pin in the manifest when the team accepts the result.

## Compile profiler

Typst records the time of each step of a compilation. The compile profiler shows these times as a flame chart. Each bar links to its source location.

## Packages and templates

- A package project has a `typst.toml` manifest.
- Presswork tests a package with example documents and page snapshots.
- Presswork sets the version and publishes the package to the team server, or prepares a submission to Typst Universe.

## Scratchpad

The scratchpad is a Typst document outside of projects, with an instant preview. You can test an idea there and then move the content into a project.

In milestone 2, the scratchpad has these properties (D215):

- **Scratchpad** on the Home tab opens it. It closes the open project or server document, and asks about the changes that are not saved first.
- Presswork also starts with the scratchpad in the Write workspace, below the Home tab.
- Presswork saves the text after each change, in the file `scratchpad.typ` in the data folder of Presswork. The first time, the scratchpad shows a sample document.
- The scratchpad reads no other files, so it cannot include files or show images from a folder.
