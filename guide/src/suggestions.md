# Suggestions

![Suggested insertions in green and deletions in red](../images/suggestions.png)

In suggestion mode, your edits do not change the text directly. Each edit becomes a suggestion that the author can accept or reject.

## Start and stop

Click **Suggest** in the status bar, or push Ctrl+Shift+E (Shift+Cmd+E on macOS). While suggestion mode is on, the button stays pressed.

## The look of suggestions

- Inserted text has a green background and a green line below it.
- Deleted text stays in the editor with a red background and a red line through it.
- If you type over a selection, the selection becomes a deletion and the new text becomes an insertion.
- Keep the mouse pointer on a suggestion to see its author and its time. When you are signed in to a server, the author is the name of your account. Otherwise, it is the user name of your computer.

## Accept or reject

Push Ctrl+. in a suggestion. The list shows **Accept the suggestion** and **Reject the suggestion**. If the document has more suggestions, it also shows **Accept all suggestions** and **Reject all suggestions**.

- To accept an insertion keeps the text. To accept a deletion removes the text.
- Undo brings back the suggestion.

## The files on disk

The file on disk contains the text without the open suggestions. So the exports and other tools use the text as it was before the suggestions. Presswork keeps the open suggestions in the `.presswork/suggestions` folder of the project. If a file changes outside Presswork, its suggestions do not agree with the file. Then Presswork keeps them in a file that ends with `.json.old` and tells you.

The preview shows the text as it is after you accept all suggestions.

In a document from a server, each person sees each suggestion at once, and each person can accept or reject it.
