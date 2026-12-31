# The preview

The preview at the right of the editor shows the typeset pages. After each change to the text, Presswork compiles the document again. The status bar shows the time of the last compilation. If the text has errors, it shows **Not compiled** and the number of errors. Click this text to go to the first error.

If the text has an error, the preview keeps the last good pages. A bar above the pages shows the first error, its file, and its line. The editor underlines errors and warnings.

## Toolbar

| Button | Function |
| --- | --- |
| Thumbnails (a panel) | Shows small images of all pages at the left. The list opens at the current page. Click a thumbnail to go to its page. |
| Spreads (a book) | Shows facing pages side by side, as in a printed book. The first page is a right-hand page. |
| Guides (a frame) | Shows the bleed, the trim line, and the text area of each page, and the baseline grid of the project. |
| Problems (a warning triangle) | Shows or hides the boxes around typesetting problems and preflight problems. |
| Lock pages (a lock) | Opens the [page locks](page-locks.md). The button is on if the page in the preview is locked. |
| Zoom out and zoom in | Changes the zoom from 25% to 400%. The first click starts from the size that you see. You can also click the number and type a different one, or turn the wheel while you hold Ctrl (Cmd on macOS). |
| Fit width | Fits the pages to the width of the preview. |
| Open in a window | Moves the preview into its own window, for example on a second screen. Close that window to bring the preview back. |

![The preview with boxes around a loose line, a short last line, and a color that is not correct for print](../images/problem-marks.png)

## Go between the text and the pages

- Click a point on a page. The editor opens the file of that text and puts the cursor on it.
- Click a link to a label in the pages to go to its target.
- Right-click a page to go to its text, to lock the page, or to comment at that point. **Comment here** is for the projects on a server.
- Move the cursor in the editor. The preview marks the place on the pages for a short time, and scrolls to it if necessary.

## Change the size of a picture

1. Point at a picture on a page. A frame with four corners shows around it.
2. Pull a corner. The number below the frame is the new size in the source, for example `62%`.
3. Release the button. Presswork writes the size into the source, and the pages follow.

To stop without a change, press Escape before you release the button. Undo gives back the earlier size.

![A picture on a page with its frame, and the new size below it](../images/picture-size.png)

The size keeps its unit. If the picture has no size in the source, Presswork writes a width. The proportions of the picture stay the same. A picture has no frame if its size comes from a variable or a template, or if it is turned.

## Page numbers

The thumbnails, the problems, and the page locks show the number that is on the page. A number in brackets, for example `[3]`, is the position in the file of a page without a printed number. If two pages have the same number, each of them also has its position, for example `5 [17]`.

## Find why a page has free space

Click the free space below the text of a page. Presswork marks the free space and gives the reason, for example "Figure 3.29 needs 84 mm, and 61 mm are free." The usual reasons are:

- The next figure, table, equation, or line does not fit.
- Lines must stay together, or a heading must stay with the text after it.
- The next line has a footnote that does not fit.
- The source or the template has a page break or a column break.

Click **Show it in the source** to select the content that did not fit. To close the note, click the free space again.

The need includes the space before the content. Presswork gives no reason for the free space if the content is centered or at the bottom of the page.

## Right pane

At the right edge of the window, the icons **Preview**, **Docs**, and **Packages** select what the right pane shows. Click the icon of the open item to close the pane and give more space to the editor. Refer to [Typst documentation and packages](docs-and-packages.md). If a project is open, the **History** icon also shows. Refer to [Revisions and history](history.md).

## Limits

The guides, the problem marks, the page locks, the reasons for free space, the jumps between the text and the pages, and the outline need the built-in Typst engine. If your project uses a different Typst version, these functions are not available. Refer to [Typst versions](typst-versions.md).
