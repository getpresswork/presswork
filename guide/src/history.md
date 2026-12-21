# Revisions and history

A revision is a named point in the history of a server project. The **History** icon at the right edge of the window shows the revisions of the project, the newest first. The icon shows only for a server document.

## Save a revision

Type a message, for example "First proofs", and click **Save revision**. The revision records the current state of each document of the project.

## Compare the text

![The changes of the document since a revision, line by line](../images/text-compare.png)

Click a revision to see the changes of the open document since that revision. Removed lines are red, and added lines are green. Two lines of context show around each change. The comparison changes at once when you or a different person edit the document.

## Compare the pages

![The page compare with the revision page with red marks and the current page with green marks](../images/page-compare.png)

Click **Pages** to compare the typeset pages of the revision with the current pages.

- The list shows each page that is different. A page can be changed, new, or removed.
- Click a page to see the revision page and the current page side by side. A red tint marks the changed areas on the revision page, and a green tint marks them on the current page.
- A page that only moved, for example after a new page before it, is not a change.
- After each compilation, Presswork compares the pages again.

Click **Text** to go back to the text comparison. Page compare needs the built-in Typst engine.

## Edit history

Click **Edit history** to move through each step of the edits of the document.

- A step is a sequence of edits of one person, with 5 minutes or less between two edits.
- Move the slider, or click **Earlier** and **Later**. Presswork shows the author, the time, and the lines that the step changed.
- Click **Restore this text as suggestions** to change the document back to the text after that step. The changes become suggestions, so your team can accept or reject them.

Steps that come after you open the slider do not show. Click **Back** and open it again to see them.
