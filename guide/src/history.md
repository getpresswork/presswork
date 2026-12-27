# Revisions and history

The **History** icon at the right edge of the window shows the history of the open file. In a server project, it shows revisions. In a project on your computer, it shows the [earlier versions](#earlier-versions-of-a-local-file) that Presswork keeps.

A revision is a named point in the history of a server project. The list shows the newest revision first.

## Save a revision

Type a message, for example "First proofs", and click **Save revision**. The revision records the current state of each document of the project.

## Compare the text

![The changes of the document since a revision, line by line](../images/text-compare.png)

Click a revision to see the changes of the open document since that revision. Removed lines are red, and added lines are green. The words that changed in a line have a stronger color. Two lines of context show around each change. The comparison changes at once when you or a different person edit the document.

## Compare the pages

![The page compare with the revision page with red marks and the current page with green marks](../images/page-compare.png)

Click **Pages** to compare the typeset pages of the revision with the current pages.

- The list shows each page that is different. A page can be changed, new, or removed.
- Click a page to see the revision page and the current page side by side. A red tint marks the changed areas on the revision page, and a green tint marks them on the current page.
- A page that only moved, for example after a new page before it, is not a change.
- After each compilation, Presswork compares the pages again.
- If the open document is one chapter of a book, the revision page shows the old chapter in the book as it is now.

Click **Text** to go back to the text comparison. Page compare needs the built-in Typst engine.

## Edit history

Click **Edit history** to move through each step of the edits of the document.

- A step is a sequence of edits of one person, with 5 minutes or less between two edits.
- Move the slider, or click **Earlier** and **Later**. Presswork shows the author, the time, and the lines that the step changed.
- Click **Restore this text as suggestions** to change the document back to the text after that step. The changes become suggestions, so your team can accept or reject them.

Steps that come after you open the slider do not show. Click **Back** and open it again to see them.

## Earlier versions of a local file

Presswork saves a project on your computer without a question. So that no text is lost, it keeps the earlier versions of each text file.

- Before a save, Presswork keeps the text that is in the file. It does this one time in 5 minutes or less often.
- It always keeps the text of your last session, and the text before you remove a large part.
- After 7 days, the last version of each day stays. After one year, Presswork deletes it.

![The changes of a local file since an earlier version](../images/versions.png)

Each version shows its time and how many words more or fewer it has than the text now. Click a version to see the changes of the open file since that version. Click **Restore this text as suggestions** to get the earlier text back. Then accept the parts that you want, and reject the others. Refer to [Suggestions](suggestions.md).

The versions are in the folder `.presswork/history` of the project. They move with a file that you rename in Presswork. If you delete a file and make a new file with the same name, its versions show again.
