# Connections

This chapter describes how the parts of Presswork connect. All parts use the same links, the same events, and the same search. So a change in one part shows in all related parts.

## Links

Each object has a stable link. Objects are, for example, publications, chapters, files, revisions, tasks, tickets, works, editions, annotations, research notes, assets, persons, channels, and chat messages.

You can mention an object in each text field: in comments, in tickets, in tasks, in research notes, and in chat messages.

| Type | Objects | Examples |
| --- | --- | --- |
| `@` | Persons and teams | `@ana`, `@copyedit-desk` |
| `#` | Tasks and tickets | `#118`, `#204` |
| `[[` | All other objects | `[[Chapter 3]]`, `[[War and Peace]]`, `[[Revision 12]]` |

Tasks and tickets use one number sequence in each organization. So `#118` always identifies one object.

When you type the character, a list of objects opens. Type more letters to make the list shorter.

Typst files stay normal Typst files. In Typst files, these objects connect to the text:

- A citation, for example `@war-and-peace[p. 412]`, links to the cited edition in the library.
- A Typst comment can mention a task or a ticket, for example `// #118`. The editor shows the mention as a link.
- An anchor connects a ticket or a comment to a text range. Refer to [Collaboration](collaboration.md).

## Backlinks

Each object shows the objects that link to it. For example, an edition shows the chapters that cite it, the tickets about it, and the chat messages that mention it.

## Numbers in milestone 3

The first part of links is for tasks and tickets (D228):

- Each ticket and each task gets the next number of its organization: `#1`, `#2`, and so on. Tickets and tasks share one sequence, so one number identifies one object. The tickets panel and the task list show the number.
- A reference is `#` and a number, at the start of a text or after a character that is not a letter, a digit, or `#`. A letter or a digit must not follow the number.
- In a ticket and in a reply, the server records each reference. These records are the backlinks of the referenced ticket or task.
- In a Typst file, a reference counts only in a comment, for example `// #12` or `/* see #7 */`. In Typst markup and code, `#` starts code.
- The editor underlines each reference in a comment in the reference color. Keep the mouse pointer on it to see a hover card. The card shows the type, state, text or title, and first comment. It also shows the assignee or the due date, and the tickets that mention it. F12 or Ctrl+click opens the ticket in the tickets panel, or the task list in the Plan workspace.
- The selected ticket in the tickets panel shows **Mentioned in** with each ticket comment that refers to it. Click a line to open that ticket.
- In a chat message, a task, a task comment, and the comments of the selected ticket, each reference has an underline. Click it to open the ticket, or the task with its details (D281). Chat messages and task comments do not make backlinks.
- The pages of the wiki take their numbers from the same sequence, so `#12` can also be a page (D526). A link to a page shows its number and its title. After `#`, a list shows the pages with these letters in their titles, in a page, a chat message, a task, and a ticket.
- Below the text of a page, **Mentioned in** shows the pages, tasks, tickets, and chat messages that refer to it. The server gives only the places that the person can see. The selected ticket also shows the pages that refer to it.
- `[[` links and hover cards for other objects come later.

## Related panel

The Related panel shows the objects that relate to the current selection:

| Selection | Related objects |
| --- | --- |
| Text in the editor | The tickets and comments on the text, the task for the chapter, the cited editions, the history of the text |
| A task | Its chapter, its checklist, its time entries, its dependencies, its comments |
| A work or an edition | The chapters that cite it, the quotations from it, its annotations, its clearances |
| An asset | The pages that use it, its clearance, its renditions |
| A person | Their tasks, their open tickets, their time entries of this week |

### Related panel in milestone 3

The first part of the Related panel is for text in a server document (D229):

- The **Related** icon at the left edge of the window opens the panel at the left of the editor, below the tickets panel. The icon shows in the Write workspace when a server document is open.
- The panel shows the section of the cursor. The section starts at the heading above the cursor. It stops at the next heading of the same level or a higher level. A heading is a line that starts with `=` and a space. The text before the first heading is one section.
- **Tickets on this text** lists the open tickets whose text is in the section, with the number, the quoted text, and the first comment. Click a ticket to select it and its text.
- **Tasks and tickets in comments** lists each reference in a comment of the section, for example `// #12`, with the first two lines of its hover card. Click it to open it, as with F12.
- **Citations** lists each `@key` of the section, with the title, the creators, and the number of editions of the work in the library. A key that is not in the library shows "Not in the library". Click it to open the Research workspace.
- The panel reads the text again only when the text changes, and only while it is open.
- The edit history of the section, the task of the chapter, and quotations come later. The panels for a task, a work, an asset, or a person also come later.

## Hover cards

Put the mouse pointer on a link to see a hover card. The card shows the main data of the object and its main actions. For example, a task card shows the status, the assignee, and the due date. It also has buttons to complete the task and to open it.

## Events

Each change makes an event. Refer to [Server](server.md). The events go to these functions:

- The activity list of each object.
- The inbox of each person.
- The chat, when a person shares an event in a channel.
- The routines that start on an event.
- The reports.

## Search

One search finds all objects. It finds the text in projects, the pages in the library, tasks, tickets, research notes, chat messages, and assets. Refer to [Library](library.md) for the search engine.

## Drag and drop

| Drag | Drop on | Result |
| --- | --- | --- |
| A highlight in a library file | The editor | The quotation, with its citation and page |
| A chapter | A person | A new task for that person on that chapter |
| A task | A day in the calendar | A new due date |
| An asset | The editor | An `#image` call, with the caption and the credit |
| A ticket | A revision | A link from the ticket to that revision |

## Status in context

Each view shows the state of the related objects at the location of your cursor or selection:

- The outline shows the workflow stage of each chapter.
- The editor gutter shows tickets, suggestions, spelling problems, and the results of the quote checker.
- The preview shows comments and preflight problems on the page.
- The status bar shows the open tasks and tickets of the current chapter.

## Rules for new functions

Each new function must:

1. Give a stable link to each of its objects.
2. Make an event for each change.
3. Add its objects to the search index.
4. Show its objects in the Related panel and in hover cards.
5. Add its actions to the command palette.
