# Tasks, chat, and the library

## Tasks

![The task list of a project in the Plan workspace](../images/tasks.png)

When a server document is open, the **Plan** workspace shows the tasks of its project.

Without a server, the **Plan** workspace shows the chapters of your document. Each line has the number of words and the first page of the chapter. Click a line to go to the chapter in the editor.

- To add a task, type its title in the field at the top, and push Enter or select **Add**.
- Click the check box of a task to set it to done. Click it again to set it back.
- To give a task to a person, click the task and select the person in **Assign to**. The person gets a notification in the inbox. To take the task back, select **Nobody**.
- To change the title or the description of a task, click the task, then **Change the text**. Change the text and click **Save**.
- To delete a task, click the task, then **Delete**, and **Delete the task and its comments**. A member can delete only the tasks that the member made. An administrator can delete all tasks.
- To show that work on a task started, click the task and select **In progress** in **State**.
- To set a due date, click the task, then **Today**, **Tomorrow**, or **In a week**. For a different date, type it in **Due date** in the form that the field shows, and click **Set**. To remove the date, click **Remove**.
- Each task shows its number, person, and due date. A task in progress shows **In progress**, and an open task after its due date shows **Late**. The done tasks are at the end of the list. Refer to a task with its number, for example `#7`. Refer to [Tickets and the inbox](tickets.md#numbers-and-references).
- In a project on the server, the open tickets of the project are below the open tasks. Click a ticket to open it in its file. Click its check box to resolve it.

### Board and calendar

Select **Board** or **Calendar** at the top of the project tasks to see the same tasks in a different form. **List** goes back to the list.

- The board has the columns **To do**, **In progress**, and **Done**. Drag a task to a different column when its state changes.
- The calendar shows the due dates of one month. **Previous** and **Next** show a different month, and **This month** goes back.
- While you drag a task, a copy of it follows the pointer. The day or the column that gets the task has the accent color.
- Drag a task to a different day to change its due date. The tasks without a due date are below the calendar. Drag a task there to remove its date.
- Click a task to open its details.

### Checklist of a task

A checklist keeps the small steps of a task, for example the barcode and the width of the spine for a cover.

1. Click the task. Type a step in **New item** and push Enter.
2. Click a step when it is done. Click it again to set it back.

- To change the text of a step or to delete it, right-click the step.
- The row of the task shows how many steps are done, for example **2 of 5**.
- Put the pointer on a done step to see who completed it, and when.

### Start with a template

![The page with the task templates](../images/task-templates.png)

A template adds the usual tasks of a book, an issue of a periodical, or a report to a project.

1. Click **Templates** at the top of the project tasks.
2. Select a template on the left.
3. Type the **Publication date** in the form that the field shows. Presswork calculates the due dates back from this date, and shows them in the list.
4. Click the blue button next to the date. It shows how many tasks the template adds.

When you make a new project on a server, you can also select the template there, in **Tasks**.

An administrator can make the templates of an organization:

- To start from a template of Presswork, select it and click **Make a copy**. To use the tasks of the open project, click **Template from these tasks**. The last due date of the project is then the publication date.
- Write each task on its own line. Before the title, write the number of days before the publication and a colon:

  ```text
  90: Copyedit
  > Use the house style.
  - Names, dates, and numbers
  - Notes and bibliography
  0: Publication
  ```

- A line with a hyphen is a step of the checklist. A line with `>` is a part of the description. A task without a number gets no due date.
- To change or delete a template, select it and use the buttons at the bottom. The tasks that came from the template stay as they are.

### Comments on a task

Use comments to ask a question about a task or to report how the work goes.

1. Click the task. The comments show below the due date, the oldest first.
2. Type in **Write a comment** and push Enter or click **Comment**. Shift+Enter starts a new line.

- To refer to a page of the [wiki](wiki.md), write `#` and the first letters of its title. Then select the page in the list. The description of a task has the same list.
- To notify a member, write `@` and the name, for example `@Ann Lee`. After `@`, the members show below the field. Click a member to complete the name.
- The person who made the task, the assignee, and the other persons who wrote a comment get a notification in the inbox.
- A task with comments shows their number, for example **2 comments**. Click it to open the task.
- The server must have a Presswork version after 0.4.2.

### Your tasks

![The list of your tasks from all projects](../images/your-tasks.png)

**Your tasks** shows the open tasks and the open tickets that are for you, from all your projects. Connect to a server and open the **Plan** workspace. You do not have to open a document. When a server document is open, click **Your tasks** or **Project tasks** at the top to change between the two lists.

- The task with the earliest due date is first. Tasks without a due date are last.
- A task with a due date before today shows **Late**. A task for today shows **Due today**.
- Click a task to open it in the list of its project. There you can change its person, state, and due date.
- Click the check box of a task to set it to done. The task stays in the list until the list loads again, so you can click again to set it back.
- The tickets are below the tasks. Each ticket shows its first words, its project, its file, and its number. Click a ticket to open its file with the ticket. Click the check box to resolve it.
- The server must have a Presswork version after 0.4.2. With an older server, a message asks for an update. The tickets show only if the server has a version after 1.0.0-alpha.3.

### Books

**Books** shows all the projects of your organization on a board. The board has one column for each stage of a book: Manuscript, Editing, Typesetting, Proofs, At the printer, and Published. Open the **Plan** workspace and click **Books** at the top.

- To move a book to a different stage, drag it to the column of that stage.
- Click a book to open its details at the right. There you can select the stage, set the due date of the stage, and open the project.
- Right-click a book to open its project, to select its stage, or to copy its name.
- A due date before today shows in red, until the book is at the Published stage.

The stage and the due date are on the server, so all the members of the organization see the same board. A new project starts at the Manuscript stage.

## Chat

![The chat panel with the channels at the left and the messages of general](../images/chat.png)

When you are signed in to a server, the **Chat** icon at the right edge of the window opens the chat of your organization. The chat shows at the bottom. If you are a member of more organizations, select the organization in the list in the status bar, next to the connection. The chat and the library then show that organization. When you open a server project, they show the organization of the project.

- The list at the left shows the channels of the organization. Each organization has **general**. A channel with new messages shows the number of unread messages. The **Chat** icon has a mark when there are unread messages. Point at it to see the number for all channels. The server keeps these numbers, so they stay when you close Presswork and are the same on each of your computers.
- Click a channel to read and write its messages. A message has 4000 characters or fewer. If it has more, the chat shows how many characters to remove. If the server does not accept a message, the text stays in the field, and the reason shows above it.
- To make a channel, click **+** next to **Channels**, type a name, and click **Add**. All members of the organization can read and write each channel.
- To make a channel for some persons only, select **Private** before you click **Add**. A private channel has a lock. At first, you are its only member. The members show below the name of the channel. To add a member, select a person in **Add a person**. The channel then shows in the list of that person at once. Other persons do not see the channel.
- To remove a member, select the person in **Remove a person**. To go out of a private channel, click **Leave**. The channel then goes from the list of that person at once. The last member cannot leave.
- **Direct messages** lists your conversations with one or more persons. Only the persons in a conversation can read it. To start one, select a person in **Message a person**. If you have a conversation with that person, it opens again.
- When a person starts a conversation with you, it shows in the list at once.
- Channels that other persons make show the next time that you open the chat.
- To answer one message, click **Reply** below it. The thread of the message opens in place of the channel. It shows the message and all its replies. Type your reply and click **Send**. Click **Back to the channel** (the arrow icon) in the header to go back. A message with replies shows the number of replies, for example **2 replies**. Click it to open the thread. Replies do not show in the channel.
- To send a file, click **Attach a file** (the paper clip next to the text field) and select the file. The file goes to the channel at once, or to the thread when a thread is open. A file can have 64 MB or less. The message shows the name and the size of the file. To keep a copy, click **Save…** and select a folder.

A number such as `#12` in a message is a link to that ticket, task, or page of the [wiki](wiki.md). To refer to a page, write `#` and the first letters of its title. Then select the page in the list, or push Enter. A web address that starts with `https://` or `http://` is also a link, and it opens in your browser.

## Library

![The library of an organization with works and editions](../images/library.png)

Without a server, the **Research** workspace lists the PDF files and the bibliographies in the project folder. Click a file to open it.

When you are signed in to a server, the **Research** workspace shows the library of the organization in the status bar. To cite a work, open a project first. Presswork writes the entry of the work into the file `library.yml` of the project. In a server project without its own `library.yml`, the library of the organization is the bibliography. The library keeps the PDF files of your sources. The server reads the text of each page, also of scanned pages.

The works are in a list at the left. Click a work to see its details at the right. They show the creators, the citation key, and the editions. In a narrow window, the details take the place of the list. Click **All works** to go back.

### Find a work

- Type words in the field above the list. The list shows only the works that have all the words in the title, the creators, the years, or the citation key.
- Click the sort button at the top of the list to sort the works by title, by creator, or by year.
- Click one time in the library to use the keyboard. Then push the arrow keys to select a work, and push Enter to read it. If you type a letter, it goes into the filter. Push Escape to go one step back.

A small sign in the list shows that a work has a PDF file, or that the server reads the file.

### Add a source

1. Click the plus button at the top of the list. Select **Add PDF…**, then select a PDF file of 64 MiB or less.
2. Presswork proposes a title, the creators, and a citation key. The title and the creators come from the PDF file. If the file has no title, the title comes from the file name. Examine the values and change them if necessary. Then type the data of the edition.
3. Select **Add**. The server reads the text of the pages. When it is ready, the edition shows the number of pages with text.

To add a different edition of the same work, for example a translation, select the work, then **Add edition…**. To make an edition the standard edition for citations, click the edition, then select **Make standard**.

### Add a source by its number

Most articles have a digital object identifier (DOI), and most books have an International Standard Book Number (ISBN).

1. In the **Research** workspace, click the plus button and select **Add by DOI or ISBN…**.
2. Type the DOI of an article or the ISBN of a book. The ISBN is above the bar code on the cover.
3. Click **Find and add**. Presswork gets the title, the authors, and the edition, and makes a citation key such as `bringhurst-2004`.

Presswork sends only this number, to `doi.org` for a DOI or to `openlibrary.org` for an ISBN.

### Import a bibliography

If you have your sources in Zotero or in a BibTeX file, you can add all of them at once.

1. In Zotero, export the collection in the BibLaTeX or BibTeX format.
2. In the **Research** workspace, click the plus button. Select **Import…**, then select the file. Presswork also reads Hayagriva files (`.yml`).

Each entry becomes a work. It keeps all its fields, for example the journal and the volume. Presswork changes the citation keys to small letters, digits, and hyphens, so `Knuth:1984` becomes `knuth-1984`. It skips a work if the library already has its citation key.

If an entry of a BibTeX file has an error, Presswork imports the others and shows the key of that entry. Correct it, then import the file again.

To search in the text of an imported work, select the work, then **Add its PDF…**.

### Correct the page numbers

If the printed page numbers do not agree with the PDF pages, click the edition and select **Page numbers…**. Add a correction, for example "PDF page 15 is printed page 1", with the number style. Select **Save**.

### Find and cite

1. Click **Find in the pages**, type words, and push Enter. The results show each page with all the words, with its printed page number.
2. Click a result to read its page.
3. To cite the page, select the quotation mark at the right of the result. Presswork opens the Write workspace and puts `@key[p. N]` at the cursor.

Right-click a result to see its work in the library.

To cite a work without a page, select the work, then **Cite work**.

### Read a source

Select a work, then **Read**, to open its PDF file. If the work has more than one edition, **Read** opens the standard edition. To read a different edition, click it, then select **Read** below it. A search result opens its page.

- To go to a page, type its printed page number in the field at the top and push Enter.
- To find words in the file, type them in **Find in the file** and push Enter. Push Enter again for the next place.
- To select text, drag across it, or double-click a word. Select **Copy** to use the text in a different program. Each paragraph is then one line, without the hyphens of the line ends.
- To quote the selected text, select **Cite the quotation**. Presswork puts the text and its citation at the cursor of your document, with the printed page number.
- Without a selection, **Cite this page** puts only the citation there.

Select **Library** or push Escape to go back.

In a scanned file, you can select and find text after the server reads its pages. To correct this text, refer to [Correct the text of a scan](#correct-the-text-of-a-scan). You can cite only from the standard edition of a work.

If the document has no bibliography, Presswork adds `#bibliography("library.yml")` at the end. The file `library.yml` has the standard editions of the works, so the citations compile in the preview.

### Write next to a source

![A source with its notes at the right, next to the text of the document](../images/source.png)

To see a source next to your text, click the button with the panel sign at the top right of the reader. The **Write** workspace opens, and the right pane shows the pages. The button **Source** at the right edge shows and hides them. If the list of the notes is open, it is below the pages. The source stays open until you go back to the library.

A PDF file in the folder of your project opens in the same pane. Click it in the **Files** tool window. This also works without a server, but such a file has no notes and no citation.

If a page of such a file is a picture, for example in a scan, click **Read the text**. The first time, Presswork downloads two files with 12 MB for the text recognition. After that, it reads each page that you look at, and it works without the network. Nothing of your file leaves your computer. The text recognition knows only the letters A to Z without accents, so it is best for English.

In this pane, **Cite the page** and **Cite the quotation** work as in the reader. Two more buttons help you to transcribe or translate a source:

- **Insert the page** puts the text of the page at the cursor, and the pane shows the next page. A comment shows the page, for example `// Field Notes, p. 12`. Presswork joins the lines of each paragraph and the parts of divided words. If a paragraph goes on from the page before, it stays one paragraph.
- **Insert the text** shows if you select text. It puts only the selected text at the cursor, with its paragraphs and without quotation marks.

The text of a scanned page can have mistakes. Correct it before you insert the page.

### Correct the text of a scan

![A scanned page with its recognized text at the right, and a color on the doubtful words](../images/recognized-text.png)

Click **Recognized text** (the lines in a frame) at the top of the reader. The text of the page shows next to the page, with the same lines. A word has a color if the text recognition possibly read it wrong. Examples are a word that is not in the dictionaries, a digit in a word, a lost space, and a sign that can be dirt on the paper.

1. Compare the selected word with the page. The page shows the same place.
2. Push Enter to use the word in the field. Presswork proposes the correct word if it knows one. You can also type the word.
3. If the page has the word as it is, for example a name, click **Keep**. Then the word is correct on all pages of the file.

After each step, the next doubtful word is selected. The arrows at the top go to the next and the previous one, also on other pages. To correct a word without a color, click it, or select words on the page. To remove a word, make the field empty. To get the recognized word back, click the corrected word, then **Undo**.

The scan does not change, only its text. Search, **Copy**, **Insert the page**, and the quotations use the corrected text. In the library, all members get it. For a file in the folder of your project, the corrections are in the file `scan-fixes.toml` of the project.

Presswork cannot find a wrong word that is also a correct word, for example "modem" for "modern". For a text that must be correct, read the complete page. Without a dictionary of the language, Presswork finds only wrong digits and signs. To download the dictionary, click **Add a dictionary…** above the text.

### Read a source in its own window

Click **Open in its own window** at the top right of the reader, for example to put a source on a second screen. This button is also in the pane next to the text.

![A source with its notes in its own window](../images/source-window.png)

The other window stays free for your work. The pane next to the text can show the preview again, and the **Research** workspace shows the list of the works. If you read a different work, it opens in the same window.

All commands of the reader work in this window. **Cite** and **Insert** put the text at the cursor of your document.

Close the window to move the source back to its place, or click **Show next to the text**.

### Lift a table

Claude can read a table on a page and write it as Typst code. This works in a PDF file of the library or of the project, also for a scan. You must be signed in to a server, and an administrator must permit it to you.

1. Click **Lift a table** in the tools of the reader, or right-click the page.
2. Draw a frame around the table, with its title and its notes.
3. Look at the picture, then select **Read the table**. One table usually costs less than a cent.
4. Compare the yellow cells with the original. Correct a cell in the list if it is wrong, then press **Enter** or click the check mark.
5. Select **Insert**. The table goes to the cursor in your document.

![A table from a book and its copy, with two yellow cells](../images/lift.png)

Presswork compares each word and each number of the table with the text of the page. A cell becomes yellow if the page does not have its text, or has it in a different place. The list also shows the words of the page that are not in the table. For a scan, Presswork compares the table with the recognized text, so a yellow cell can also be correct. If a scan has no recognized text, there is no check, and you must compare each cell.

- **Lines as in the original** draws the same horizontal lines as the book. Without it, the table has the lines of your other tables.
- **Cite the source** adds the work and the page to the title of the table.
- **Read again with Opus** uses a stronger model. The tooltip shows the estimated cost. Use it if many cells are yellow.
- **Copy the code** copies the Typst code of the table.

If you cannot use Claude, you can ask for it in the same dialog while a project of the server is open. The administrators get your request in their inbox.

### Go through a file

- If the file has a table of contents, the button **Contents of the file** shows it at the left. Click a chapter to go to it.
- Click a link in the text to go to its page. A link to a web page opens in your browser. Point to the link to see its address first.
- The button with the arrow goes back to the place before the link or the chapter.
- Turn the mouse wheel and hold **Ctrl** to change the size of the pages. Two buttons fit the width or the full page into the window.
- The arrow keys, **Page Up**, **Page Down**, **Home**, and **End** move the pages. **Ctrl+F** goes to the search field.
- Click the right mouse button on a page to see all commands for the text, the comment, or the link below the pointer.

A file opens at the page that you read last on this computer.

### Highlights and notes

You can mark text on the pages of a source and write a note about it.

![A source with highlights, and the list of the notes at the right](../images/notes.png)

1. Select text on a page.
2. Click **Highlight** to mark the text, or **Comment** to mark it and write a comment.
3. Write the comment, then click **Save**. Select **Share with the team** first if all members can read it.

A mark with a comment has a small sign. Point to the mark to read the comment and its last replies. Click the mark to open the comment in the list at the right.

To reply, click the comment, write your text in the field **Write a reply**, then click **Reply**. The author of the comment and all persons who replied before get a notice in the inbox. If you write `@` and the name of a member, this member gets a notice too. A click on the notice opens the source at the comment.

The button with the note sign shows or hides the list of the notes. Click a note to go to its place on the page.

A new note is private, and only you see it. Click **Share with the team** to show it to all members of the organization. To take it back, click **Make private**. Only the author of a note can change or delete it. You can delete your own replies.

**Cite** puts the marked text and its citation at the cursor of your document.

### Check the quotations

Presswork can compare the quotations in your document with the pages of the library.

![The list of the quotations, and a quotation with different words](../images/quotations.png)

1. Open the project, then the **Research** workspace.
2. Click **Quotations** above the list. Presswork finds each quotation that has a citation, for example `"Good paper" @field-notes[p. 12]` or `#quote[Good paper] @field-notes[p. 12]`.
3. The server compares each quotation with the standard edition of its work. The quotations with a problem come first.

| Result | Meaning |
| --- | --- |
| Correct | The words agree with the cited page. |
| Different words | The page has almost the same text. The details show the different words of the document and of the page. |
| Different page | The words are correct, but they are on a different page. |
| Not found | The standard edition does not have these words. |
| No text | The library has no text for this work. |

Click a quotation to see its details:

- **Go to the text** shows the quotation in the editor.
- **Read page** opens the page in the reader.
- **Use page** puts the correct page number into the citation.

These differences do not count: capital letters, accents, punctuation, spaces, hyphens, and line breaks. You can omit words with `…` or `[…]`, and you can put your own words in square brackets. In a scanned file, a different word can also be a mistake of the text recognition. Read the page before you change your text.

In the **Write** workspace, a quotation with a problem has a dotted line in the warning color. Put the pointer on it to read the problem. If the words are on a different page, push Ctrl+. (Cmd+. on macOS) to put the correct page into the citation.

In a server project, the mark comes a short time after you stop typing. In a local project, open the list **Quotations** or click **Check the quotations again** to get the marks.

Presswork sends only the quotations and their citations to the server, and each quotation only one time. It sends nothing from a local project before you ask for the check.
