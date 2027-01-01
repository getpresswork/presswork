# The wiki of a team

![A page of the wiki with the tree of the pages at the left](../images/wiki.png)

The wiki keeps what a team must remember between books: the house rules, how to send a file to the printer, notes about authors and series, and the decisions of meetings. Each organization on a server has one wiki.

Open the **Plan** workspace and click **Wiki** at the top. If you do not see it, your role does not show you all projects. A page can have the name of each book, so the wiki is only for persons who see all projects.

## Read and write

- Click a page in the list at the left to read it. Click the arrow before a title to see the pages below it.
- To change the text, click **Edit** or push F4. The text is Typst markup, as in a book. Click **Done** or push Escape to read the page again.
- Two or more persons can write in one page at the same time, as in a book. Refer to [Edit together](edit-together.md).
- You do not have to save. Words that you write without a connection go to the server later.
- **History** shows each change, and **Restore this text** gets an earlier text back.

## Make and sort pages

- To make a page, click **New page** (the plus icon), type the title, and push Enter.
- To make a page below a different page, right-click that page and select **New page below**.
- Drag a page to a different page to move it. You can also right-click it and select **Move…**.
- To change a title, right-click the page and select **Rename**, or push F2.

The pages stand in the order of their titles. The server must have a Presswork version after 1.0.0-alpha.7.

## Link to a page

![The list of the pages after the number sign in the editor](../images/wiki-link.png)

Each page has a number, for example `#12`. Pages, tasks, and tickets share the numbers.

1. Type `#` and the first letters of the title in a page, a chat message, a task, or a ticket. A list shows the pages.
2. Click a page, or push Enter to select the first one. In the description of a task, click the page. The number goes into the text.

The link shows the number and the title, for example **#12 House rules**. If the title changes, the link shows the new title. Click the link to open the page. A number of a task or a ticket is also a link.

In a page, a number in code or in a comment is not a link. In the files of a book, `#` starts code. Write the number in a comment there. Refer to [Numbers and references](tickets.md#numbers-and-references).

Below the text, **Mentioned in** shows the pages, tasks, tickets, and chat messages that refer to the page. Click a line to go there. The list has only places that you can see.

## Find a page

Push Ctrl+K and type some words. The list shows the pages with these words in the title. After a moment, it also shows the pages with these words in the text.

## Delete and restore a page

The person who made a page and the administrators can delete it. Right-click the page and select **Delete…**. The pages below it stay, and they show below the next page above.

The server keeps a deleted page for one year. To get it back, click **Archive** (the box icon) at the top of the list, and then **Restore**. The links to the page then operate again. The **Activity** list of the administration shows each delete and each restore.
