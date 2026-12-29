# Lock pages

At the end of a book project, some pages are already approved. A small edit can move lines on these pages. A page lock tells you about such a change.

## Lock and unlock

1. Click **Lock pages** (the lock) above the preview. You can also type `lock` in [Search everywhere](shortcuts.md).
2. Type the page numbers, for example `1-48, 52`. These are the numbers on the pages. A page without a printed number has its position in the file in brackets, for example `[3]`. Refer to [Page numbers](preview.md#page-numbers).
3. Click **Lock**, or push Enter. **Unlock** removes the lock from these pages.

To lock only one page, right-click it in the preview or in the thumbnails, and select **Lock this page**.

In the thumbnails of the preview, a lock shows next to the number of each locked page. A pencil shows next to each page that the last edit changed.

## If a locked page changes

![Pages 1 and 2 have a lock. A notice tells that the locked page 2 changed](../images/page-locks.png)

The edit stays, and you can continue to type. A notice shows the numbers of the locked pages that changed, and their locks change color.

- **Undo the edit** brings the text back to a version in which all locked pages were correct. It does not leave a part of a word or a sentence. One undo in the editor (Ctrl+Z) brings your edits back.
- **Show the page** replaces this button if Presswork cannot undo the change. An example is a change by a different person or by a different program.
- If you close the notice, it shows again only if one more locked page changes.

If the new page is correct, open **Lock pages** and click **Lock them as they are now**.

An edit that adds a page moves all pages after it. Then each locked page after that place counts as changed.

## Send only the changed pages

Presswork keeps the pages of the last complete export of each PDF profile. If some pages are different now, the [Publish workspace](export.md) shows their numbers and the button **Export only these pages**. The new file has the name of the complete file with `-changed` at the end, for example `book-changed.pdf`. The complete file stays as it is.

The numbers always compare with the last complete export. After an export of only the changed pages, they thus stay until you export the complete book.

This button is not available for:

- a profile with its own main file, for example the cover
- a profile with a standard that needs the structure of the full document, for example PDF/UA-1 or PDF/A-2a
- a project that uses a different Typst program

## Limits

The locks and the pages of the last export are in the folder `.presswork` of the project. They belong to this computer. Other members of a team do not see them.
