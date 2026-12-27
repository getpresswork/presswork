# The preview

The preview at the right of the editor shows the typeset pages. After each change to the text, Presswork compiles the document again. The status bar shows the time of the last compilation. If the text has errors, it shows **Not compiled** and the number of errors. Click this text to go to the first error.

If the text has an error, the preview keeps the last good pages. A bar above the pages shows the first error, its file, and its line. The editor underlines errors and warnings.

## Toolbar

| Button | Function |
| --- | --- |
| Thumbnails (a panel) | Shows small images of all pages at the left. Click a thumbnail to go to its page. |
| Spreads (a book) | Shows facing pages side by side, as in a printed book. The first page is a right-hand page. |
| Guides (a frame) | Shows the bleed, the trim line, and the text area of each page, and the baseline grid of the project. |
| Problems (a warning triangle) | Shows or hides the boxes around typesetting problems and preflight problems. |
| Lock pages (a lock) | Opens the [page locks](page-locks.md). The button is on if the page in the preview is locked. |
| Zoom out and zoom in | Changes the zoom from 25% to 400%. |
| Fit width | Fits the pages to the width of the preview. |
| Open in a window | Moves the preview into its own window, for example on a second screen. Close that window to bring the preview back. |

## Go between the text and the pages

- Click a point on a page. The editor opens the file of that text and puts the cursor on it.
- Click a link to a label in the pages to go to its target.
- Move the cursor in the editor. The preview marks the place on the pages for a short time, and scrolls to it if necessary.

## Right pane

At the right edge of the window, the icons **Preview**, **Docs**, and **Packages** select what the right pane shows. Click the icon of the open item to close the pane and give more space to the editor. Refer to [Typst documentation and packages](docs-and-packages.md). If a project is open, the **History** icon also shows. Refer to [Revisions and history](history.md).

## Limits

The guides, the problem marks, the page locks, the jumps between the text and the pages, and the outline need the built-in Typst engine. If your project uses a different Typst version, these functions are not available. Refer to [Typst versions](typst-versions.md).
