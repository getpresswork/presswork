# Collaboration

This chapter describes how team members edit the same project.

## Goals

- Two or more persons can edit the same document at the same time. Each person sees the cursors of the others.
- Edits that you make offline merge without conflicts when the client connects again.
- A team can record named revisions, compare them, and approve them.
- The files on disk stay normal Typst files. So other tools can use them.

## Documents

Presswork keeps shared project content in [Loro](https://loro.dev) documents. Loro is a conflict-free replicated data type (CRDT) library. A CRDT merges concurrent edits automatically and gives the same result on all computers.

A server project has these parts:

| Part | Storage |
| --- | --- |
| The file tree: paths, file kinds, and metadata | One Loro document with a movable tree |
| Text files, for example `.typ`, `.bib`, `.yml`, `.toml`, and `.csv` files | One Loro document for each file, with a text container |
| Binary files, for example images, fonts, and PDF files | Blobs. The file tree keeps the digest of each blob. |

With one document for each text file, the server can give permissions for each file. Also, a client can load only the files that it uses.

## Working copy

A local folder can link to a server project. Then the folder is a working copy:

- The `.presswork` folder in the project root keeps the Loro documents and the sync state. It also keeps the unsaved text of a local project (D289).
- Presswork writes each text file to disk after each change. So other tools always see the current text.
- A file watcher finds the changes that other tools make. Presswork calculates the difference and applies it to the Loro document as a normal edit.

The `.presswork` folder contains local data. Do not add it to version control.

## Sync protocol

The client and the server send messages through one WebSocket at `/api/v1/live`. Each message is a MessagePack map with field names (D124). The `presswork-api` crate defines the messages.

1. The client sends `Hello` with the protocol version and its session token (D128). The server answers `Welcome` with the ID of the user. If the first message is not a valid `Hello` in 10 seconds, the server sends `Error` and closes the connection.
2. For each document, the client sends `Subscribe` with its version vector.
3. The server answers `Subscribed`. It contains all changes that the client does not have, and the version vector of the server. The client then sends `Updates` with the changes that the server does not have, for example the changes that it made offline.
4. After this, each side sends `Updates` for its new changes. The server sends each update to the other subscribers of the document.
5. The server sends `Ack` with the ID of an update when it has stored the update. The client keeps each change until it gets the `Ack` for it.
6. If the server cannot do a request, it sends `Error` with a code and a message. The codes are the codes of the HTTP API, and also `unsupported_protocol` and `outdated_client`.

The protocol version is 10. Each version added messages:

| Version | Added |
| --- | --- |
| 2 | `WorkChanged`. After a client sends `Join` for an organization, the server sends it each change of the state of a library file in that organization (D145). |
| 3 | Presence (D221) with `Presence`, `Left`, and the connection number in `Welcome`. Also `TicketChanged`, which sends the full ticket to the subscribers of its document after a new ticket, comment, or state change (D222). |
| 4 | `Notified`. The server sends each new notification to each live connection of its person (D225). |
| 5 | `ChannelAdded`. The server sends each new direct conversation to its members (D231). |
| 6 | Chat replies with `reply_to` in `Say`, and `Thread` for the replies of a message (D252). The read state of the chat with `Read`, and `unread` in `Joined` (D253). Also `ChannelRemoved` (D255). |
| 7 | Task notifications in `Notified` (D268). The message is the same as before, but the kind `task_assigned` is new. |
| 8 | Proof notifications in `Notified` (D296). The kind for a new comment on a proof link is new. |
| 9 | `FilesChanged`. The server notifies each connection of an organization when a file or a document of a project is new, changed, renamed, or deleted (D304). |
| 10 | `ProofChanged`. The server notifies each connection of an organization when a proof link is new or closed, and when a reader sends a comment (D445). |

The server also accepts versions 2 to 9. A client of version 2 gets no presence. A client of version 3 or earlier gets no notifications. A client of version 4 or earlier gets no `ChannelAdded`, and a client of version 5 or earlier gets no replies. A client of version 6 or earlier gets no task notifications. A client of version 7 or earlier gets no proof notifications. A client of version 8 or earlier gets no `FilesChanged`, and a client of version 9 gets no `ProofChanged`.

A server refuses a version that is newer than its own with the code `unsupported_protocol`. The desktop application tries its newest version first, and then each older version down to 9 (D448). So it works with an older server, but without the messages that this server does not know. A server refuses a client that is too old with the code `outdated_client`.

A version vector lists the changes that a peer has. So the protocol sends each change only one time. This is also true after a long time offline.

The `presswork-sync` crate keeps the text model and the Loro document of a file together (D123). It turns each local change set into a Loro update. It turns each remote update into a change set with one edit for each changed area. So the cursors and the undo history of the user stay correct. The time for a remote update does not grow with the history of the file (D502).

## Presence

Presence data is temporary, and the server keeps it in memory only, and it does not store it in the database. It contains:

- The user and a color.
- The open file, the cursor, and the selection ranges.
- The first line of the view.
- The connection that the person follows, if there is one.
- Later: the current workspace, for example Write or Review.

Cursor ranges use Loro stable cursors. So a remote cursor stays at the correct text when other persons edit the document. A cursor in text that did not arrive yet has no position. It shows when its change arrives.

The presence goes through the live connection (D221):

1. A client sends `Presence` for a document after it subscribes. It sends it again only when its cursors, its view, or the person that it follows change.
2. The server adds the user, the name of the user, and the connection number. Then it sends `Presence` to the other subscribers. A new subscriber gets the last presence of each other subscriber.
3. When a subscriber leaves, the server sends `Left` to the others.
4. The server refuses a presence for a document without a subscription. It also refuses a presence with more than 64 selections, and a cursor of more than 256 bytes.

The color of a person comes from the user ID. So each person has the same color on all computers. Each theme has six colors for persons. Each color has a contrast of 4.5:1 or more on the page and on the status bar.

In follow mode, your view follows the view of a different member, for example when the team examines a chapter together. Click the name of a member in the status bar to follow them. Click it again, or type or click in the editor, to stop. The member sees who follows them.

## History slider

The history slider shows the edit history of a server document (D224):

- The server groups the stored updates of a document into steps. A step is a sequence of updates of one author with 5 minutes or less between them. The slider has the newest 1000 steps.
- Click **Edit history** in **History**. The slider starts at the newest step. Move it, or click **Earlier** or **Later**, to see a different step.
- For each step, Presswork shows the author, the time, and the lines that the step changed.
- Click **Restore this text as suggestions** to change the document to the text after the step. The changes become suggestions, so the team can accept or reject them.
- Steps that arrive after you open the slider do not show. Open it again to see them.

## Revisions

A revision is a named point in the history of a project. It records:

- The Loro version of each document.
- The digest of each binary file.
- The author, the time, a message, and the current workflow stage.

Presswork can show the differences between two revisions, file by file and page by page. An approval is always for one revision. A release export always uses a revision.

The first part of revisions is for server projects (D223):

- A revision keeps a message, the author, the time, and the Loro frontiers of each document of the project. The frontiers come from the stored updates of each document. The digests of binary files and the workflow stage come later.
- The server gives the text of a document at a revision. It loads the stored updates and forks the document at the frontiers.
- **History** in the right pane lists the revisions of the project, the newest first. Write a message and click **Save revision** to save the current state.
- Click a revision to see the changes of the open document since that revision. Presswork compares the lines of the two texts. Changed lines show with two lines of context, and a gap mark replaces the other lines.
- The comparison follows the editor. When you or another person edit the document, it changes at once.
- Click **Pages** to compare the typeset pages (D227). Presswork typesets the text of the revision with the built-in engine and compares it with the current pages. The list shows each different page. A page can be changed, new, or removed. Click a page to see the revision page and the current page side by side. A red tint marks the changed areas on the revision page, and a green tint marks them on the current page.
- A page that only moved, for example after a new page before it, is not a change. Presswork compares how each page looks. It ignores the page number.
- The page compare also follows the editor. After each new typeset result, Presswork compares the pages again.
- A compare of two earlier revisions comes later.

## Anchors

Tickets and comments can attach to a text range or to an area of a page.

- A text anchor uses two Loro stable cursors. The anchor moves with its text when other persons edit the document. The start cursor is on the first character. The end cursor is on the right side of the last character. So text that a person types after the quoted text is not part of the anchor (D222).
- If a person deletes all of the text of an anchor, the anchor becomes detached. Presswork keeps the original text and shows the ticket as detached.
- The anchor also keeps the quoted text, at most 2000 characters.
- A page anchor records the revision, the page number, and a rectangle. It also records a text anchor for the source at that point, if the engine can find one.

## Offline operation

- All edits go into the local Loro documents first. The network status does not change the edit procedure.
- Tickets, tasks, and checklists also have a local copy. Changes to them go into a local queue.
- When the client connects again, it sends the queue in sequence. If the server does not accept a change, Presswork shows the change and the reason. For example, a permission can change while you are offline.

### Unsent texts

- A change of a text is unsent until the server answers with `Ack`. An offline change has no answer, and a change that was on its way when the connection stopped can have none.
- Presswork writes the unsent changes into the folder `unsent-texts` in the local data folder, in the background. Each live session has one file there, in a folder for its person and its server. Without unsent changes, there is no file.
- A change that gets its answer before the next change does not go to the disk. When the session ends, Presswork writes all changes without an answer.
- The next session of the same person on the same server gets the changes of the earlier sessions. It asks the server for each text, puts the changes after the text of the server, and sends them. The person does not open the book or the page for this.
- A book that closes while it has unsent changes stays in the session until the server has them. If a window closes, a different open window of the same person sends its changes.
- If the server refuses the text, for example because the document is deleted, the file stays. Presswork tries again at the next start.

### Offline queue in milestone 3

The first part of the queue is for tickets and tasks of server projects (D232):

- A new ticket, a reply, and a change of the state or the assignee of a ticket can wait. A new task and a change of a task can also wait.
- If the server cannot be reached, Presswork puts the change into the queue. The field of the change becomes empty, as after a send. A task that you set to done stays done in the list.
- Presswork keeps the queue in the file `offline-queue.json` in the local data folder. So the queue stays after a restart. Each change records the server address and the account name, and goes only to that server for that account.
- Each time that the live connection starts, Presswork sends the waiting changes one at a time, in sequence. A change that the server accepts leaves the queue, and the panels show its result.
- If the server refuses a change, the change stays in the queue with the reason, and Presswork continues with the next change. If the server cannot be reached again, Presswork stops and tries again at the next connection.
- Each change has a key, which goes with each attempt in the header `Idempotency-Key` (D478). So a change that lost only its answer does not come two times.
- While the live connection is open, Presswork also tries again each 30 seconds. A request can end without an answer although the live connection stays.
- The status bar shows **To send** with the number of changes. Click it to see the changes. **Send now** (an icon in the header, D316) sends again, also the refused changes. **Discard** removes a change.
- Chat messages and replies also wait in the queue (D256). All chat messages go with `POST /api/v1/channels/{id}/messages`, also while the live connection is open (D478).
- The changes of a checklist also wait in the queue (D492).
- A local copy of the tickets and the tasks comes later. A ticket that waits in the queue does not show in the tickets panel until the server accepts it.

## Co-publishing

- An organization can share one publication with a partner organization on the same server.
- Each organization gives its own roles for the shared publication.
- Each organization sees only the shared publication. The other records of the partner stay private.

## Git

Git is not the sync method of Presswork. But technical users often use Git, so Presswork has a bridge:

- Export a revision as a Git commit to a repository.
- Import a Git repository as a new project.
- Mirror each new revision to a Git remote automatically, with a routine.
- Bring the new commits of a Git repository back into the project (D464). If a commit and an edit in Presswork change the same lines, a person selects the correct text.
