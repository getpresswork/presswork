# Make a cover

![The cover dialog with the picture of the back, the spine, and the front](../images/cover.png)

Presswork makes the full cover of a printed book, with the back, the spine, and the front on one page.

1. Select the **Publish** workspace and click **Cover…**.
2. Fill in the fields. The title, the author, and the page size come from your book. The International Standard Book Number (ISBN) and the text on the back come from the [details of the book](export.md#details-of-the-book).
3. Examine the picture at the right. The dashed lines show the folds of the spine.
4. Click **Save**. Presswork writes the file `cover.typ` and adds the export profile **Cover**.
5. Click **Export** next to the profile **Cover** to make the PDF file for the printer.

To change the cover later, click **Cover…** again.

## Spine

The width of the spine comes from the number of pages and the thickness of the paper. Each export counts the pages of the book again, so the spine is always correct.

Under **Paper**, select the paper of the printer. The list has papers of Amazon KDP, Lulu, and IngramSpark. If your paper is not in the list, ask the printer for the thickness of one sheet and type it under **Sheet thickness**. A sheet has two pages.

For a paper of IngramSpark, Presswork uses the widths of the spine calculator of IngramSpark, and the dialog does not show **Sheet thickness** and **Extra width**. IngramSpark prints each paper only between a smallest and a largest number of pages. Outside these limits, the dialog shows a message, and you select a different paper.

If the printer gives the weight and the volume of the paper, multiply them and divide by 1000. For example, paper of 90 g/m² with a volume of 1.25 has a thickness of 0.1125 mm.

Some printers add a fixed width for the cover itself. Type it under **Extra width**. If the printer gives you a template for your book, compare the width of its spine with the width in the dialog. The template is correct.

If the spine is thinner than 6 mm, it has no text.

## Barcode

Type the ISBN of the printed book with its hyphens. The back then has the barcode for shops, with the ISBN above it. Presswork checks the last digit of the number.

Shops in North America also use a price code of five digits. The first digit is the currency, and 5 is the US dollar. The other four digits are the price, so `51999` is 19.99 US dollars.

## Bleed

The color of the cover goes past the edge of the page on each side. The printer cuts this part off. Most printers ask for 3 mm or 0.125 inches. The PDF file has the size of the page after the cut as its trim box.

## Your own design

The file `cover.typ` is a usual Typst file. Open it in the Write workspace to change the font, move the title, or add an image. The preview then shows the cover instead of the book, and a click on the cover goes to its place in the file. Presswork changes only the values at the start of the file and keeps the other parts.

![The cover file in the editor, with its preview at the right](../images/cover-preview.png)

The function `barcode` in this file draws only the barcode:

```typst
#barcode("978-0-306-40615-7", price: "51999")
```

## A cover that a Python script draws

A cover with a photograph or with drawn letters needs more than a Typst file. For such a cover, a Python script in the project draws the sheet.

![The Publish workspace with the part for the cover](../images/publish-cover.png)

1. Open **Search everywhere** and select **New cover with Python**.
2. Presswork writes the folder `cover` and builds the cover. The first build also installs Python and the libraries.
3. In the **Publish** workspace, click **Edit** in the part **Cover** to change the script `cover/cover.py`.
4. Click **Build**. Presswork writes `cover.pdf`, `cover.png`, and `front.png` into `cover/out`.
5. When the cover is approved, click **Record**.

The script reads the title, the author, the ISBN, the page size, and the count of pages from the book. So the spine is always correct for the current count of pages. The module `presswork.cover` supplies the sheet with its folds, the letters as outlines, the barcode, and the checks. The script can also use Pillow, NumPy, ReportLab, and PyMuPDF.

### The printer

A new script uses the rules of Lulu for the spine, the bleed, and the safety lines. For a different printer, change the line `PRINTER = LULU` in `cover/cover.py`, and add the name to the import line.

| Printer | Line in the script | Papers |
|---|---|---|
| Lulu | `PRINTER = LULU` | One rule for all papers |
| Amazon KDP | `PRINTER = amazon_kdp("cream")` | `white`, `cream`, `standard color`, `premium color` |
| IngramSpark | `PRINTER = ingramspark("white 50")` | `white 50`, `white 70`, `creme`, `groundwood`, `standard color 50`, `standard color 70`, `premium color`, `ultra premium color` |

The paper must be the paper of the book, because each paper has a different thickness. Amazon KDP prints letters on the spine only for a book with 79 pages or more, and IngramSpark for 48 pages or more. For a thinner book, the spine stays empty.

If the printer sends you a template for your book, compare the width of its spine with the built cover. The template is correct.

After each build, the part **Cover** shows what the checks found, for example too much ink or letters outside the safety lines.

The record contains a checksum of each built file, the count of pages, and the page size. If one of them changes later, the part **Cover** shows a warning, and the list **Before you publish** has a line for the cover. Build the cover again, and record it again.

The script runs in the same sandbox as the [tests](tests.md#what-a-test-can-do). It can read the files of the project and write into `cover/out`. It cannot read your other files or use the network. If a different person wrote the script, Presswork asks before the first build if you trust the project.

## Cover of the e-book

A profile for electronic publications (EPUB) can use the front of this cover. In the **Publish** workspace, click **Edit** next to the profile, and type `cover.typ` as the **Cover image**. Presswork then makes an image of the front, without the spine and the back.
