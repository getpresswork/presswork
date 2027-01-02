# Tickets and the inbox

## Tickets

![The tickets panel with a ticket, its replies, and its assignee](../images/tickets.png)

A ticket is a question or a problem about a part of the text, for example a query to the author. Tickets are available in server documents.

The **Tickets** icon at the left edge of the window opens the tickets panel. Point at the icon to see the number of open tickets.

### Add a ticket

1. Select the text of the ticket.
2. Click **Add a ticket** (the plus icon) in the header of the panel, or push Ctrl+Alt+M (Cmd+Option+M on macOS).
3. Write the problem or the question, and click **Send**.

You can also add a ticket on the typeset page:

1. Click the **Comment on the page** button above the preview.
2. Click a word or a picture on the page, and write the ticket.
3. Click the button again when you are done.

You can also click words that Presswork adds, such as "Figure 3" or a title from the settings of the book. The ticket shows these words, and it belongs to the text in the source that is nearest to them.

If you click a different place before you send the ticket, your words stay and the ticket moves to that place. Your words also stay when you open a different file.

While the button is on, each open ticket of the project has an icon at the edge of its page. Click the icon to open the ticket.

The text of each open ticket has a tint in the editor. The ticket stays on its text when persons edit the document. If a person deletes all of the text, the panel shows the deleted text.

### Answer and resolve

- Click a ticket to select its text in the editor.
- Write a reply and push Enter or click **Reply**. Shift+Enter starts a new line.
- Click **Resolve** (the check mark at the right of the ticket) when the ticket is done. In a resolved ticket, the same place has the button **Open again**.
- To keep a mistake for the next edition of the book, click **Move to the next edition** (the book with a check mark). Refer to [The next edition](next-edition.md).
- **Show the resolved tickets** shows the resolved tickets too. They have a check mark.

The tickets of the other persons appear at once.

Below the tickets of the open file, **In the other files** shows the open tickets of the other files of the project. Click one to open its file and to select its text.

### Give a ticket to a member

Click a ticket, and select a member in **Assign to**. Select **Nobody** to remove the assignee. The ticket shows the initials of this member at the right. Point at the initials to see the full name.

The tickets that are for you, from all your projects, are also in the list [Your tasks](tasks-chat-library.md#your-tasks). The list [Project tasks](tasks-chat-library.md) shows the open tickets of the project.

### Notify a member

Write `@` and the name of a member in a ticket or a reply, for example `@Ann Lee`. After `@`, the panel shows the members whose name, or a word of their name, starts with the letters that you typed. Push Enter to complete the first name, or click a member.

## Numbers and references

Each ticket and each task has a number in its organization, for example `#12`. The tickets panel and the task list show it. Tickets, tasks, and the pages of the [wiki](wiki.md#link-to-a-page) share the numbers, so `#12` is always one object.

- Write `#12` in a ticket, a reply, a task comment, or a chat message to refer to ticket or task 12. Click the number to open the ticket or the task. To refer to a page of the wiki, write `#` and the first letters of its title. Then select the page in the list.
- In a Typst file, write the number in a comment, for example `// #12 check this figure`. In Typst text, `#` starts code, so a number outside of a comment is not a reference.
- The editor underlines each reference in a comment. Keep the mouse pointer on it to see a card. The card shows the type, state, text or title, and the tickets that refer to it.
- Push F12, or Ctrl+click the reference, to open it. A ticket opens in the tickets panel. A task opens with its details in the Plan workspace.
- When you click a ticket, the panel shows **Mentioned in** with each reply and each page of the wiki that refers to it. Click a line to open that ticket or page.

## The Related panel

The **Related** icon at the left edge of the window opens the Related panel below the tickets panel. It shows what relates to the section of the cursor. The section starts at the heading above the cursor. It stops at the next heading of the same level or a higher level.

- **Tickets on this text** shows the open tickets in the section. Click a ticket to select it and its text.
- **Tasks and tickets in comments**: each reference such as `// #12` in the section, with its state. Click it to open it.
- **Citations**: each `@key` in the section, with the title and the creators of the work in the library. Click it to open the library in the Research workspace.

When you move the cursor to a different section, the panel changes.

## The inbox

![The inbox with unread notifications](../images/inbox.png)

When you are signed in to a server, the **Inbox** icon shows at the right edge of the window. It has a mark when there are unread notifications. Click it to open the inbox at the bottom of the window.

You get a notification when:

- A person gives a ticket or a task to you.
- A person writes `@` and your name in a ticket, a reply, or a comment on a task.
- A person replies to a ticket that you opened, that you have, or that you replied to.
- A person writes a comment on a task that you made, that you have, or that you wrote a comment on.
- A person writes `@` and your name in a chat message or a chat reply.
- A person answers your chat message, or a thread in which you wrote a reply.
- A member asks for the [price of one copy](export.md#the-price-of-one-copy), and you are an administrator.
- An administrator answers your request for the price.

You do not get notifications for your own changes.

- Each notification shows who did what, the file, the text of the ticket, the time, and the start of the reply. Unread notifications have a tint.
- Click a notification to open its document. The tickets panel opens and selects the ticket.
- A notification from the chat shows the channel name, for example **#proofs**. Click it to open the chat at that channel. For a reply, its thread opens.
- A notification for a task shows the project, the number, and the title of the task, and the start of the comment. Click it to open the task in the **Plan** workspace.
- A request for the price has three buttons: **Allow for a day**, **Allow for a week**, and **Refuse**. After the first answer, the buttons go away for all administrators.
- Click **Mark all as read** (the icon with two check marks) in the header to make all notifications read.

Presswork gets the inbox each time that it connects to the server. So you also get the notifications that came while you were offline.

If the server can send email, it also sends you a summary of the notifications that you did not read in one hour. The summary comes each day by default. To get it each week or never, select **Account…** in the Presswork menu, and then **Email**.
