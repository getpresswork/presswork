# Communication

This chapter describes how team members and outside contributors communicate in Presswork.

## Chat

- **Channels** are named conversations for a team, a publication, or a subject. A channel is open to the organization or private.
- **Direct messages** are conversations between two or more persons.
- **Replies** keep a discussion about one message together, in a separate list.
- **Comments** are on each object, for example a task, a ticket, a chapter, an edition, or a revision.
- Messages use Markdown. They can contain links to objects, with hover cards. Refer to [Connections](connections.md).
- Messages can contain files. The server keeps them as blobs.
- The chat and the inbox can open in their own window.
- In an encrypted project, the channels of the project are encrypted. Refer to [Security](security.md).

### Chat in milestone 1

Milestone 1 has one channel for each organization (D133). All members of the organization can read and write it. A message has plain text of 1 to 4000 characters. The server stores the messages in the `chat_messages` table, with the author and the time.

The chat uses the live WebSocket (D134):

1. The client sends `Join` with the ID of the organization. The server answers `Joined` with the last 100 messages, oldest first.
2. The client sends `Say` with the text. The server stores the message, and then sends `Said` with the stored message to each client that joined, also to the author.
3. If a client is not a member of the organization, the server answers `Error` with the code `not_found`. If a client sends `Say` before `Join`, or the text is empty or too long, the code is `invalid_request`.

A message can arrive in `Joined` and in `Said`. The client keeps each message one time, by its ID.

In the desktop application, the **Chat** icon at the right edge of the window opens the chat of the organization of the open server document. The chat panel opens at the bottom of the window. Only one of the log panel, the Toolchains panel, and the chat panel is open at a time.

### Channels in milestone 3

An organization can have one or more channels (D230):

- Each organization has the channel **general**. The migration moves all earlier messages into it.
- Each member can make a channel with a name of 1 to 80 characters on one line. A `#` at the start of the name is removed. Two channels of one organization cannot have the same name, without a difference between capital and small letters.
- All members of the organization can read and write each channel, except private channels.
- A private channel is only for its members (D254). `NewChannel` with `private` makes one, and the user is its first member. Each member can add members of the organization with `POST /api/v1/channels/{id}/members`. The server sends `ChannelAdded` to each new member. The server gives a private channel only to its members, in the channel list and on `Join`, `Say`, and `Thread`.
- Each member can remove a member, also the user, with `DELETE /api/v1/channels/{id}/members/{user}` (D255). The last member cannot leave. The server then sends `ChannelRemoved` to that person, and the live connections of that person get no more messages of the channel.
- `GET /api/v1/organizations/{id}/channels` lists the channels, general first and then the others by name. `POST` makes a channel.
- `Join` and `Say` have an optional `channel`. Without it, the server uses general, so the clients of 0.2 and earlier still use the chat. `Joined` and each message have the channel.
- A direct conversation is a channel for 2 to 9 members of the organization (D231). Only its members can see it, join it, and write in it. The same members always get the same conversation: `POST /api/v1/organizations/{id}/direct-channels` with the other members gives the conversation that exists (200) or a new one (201). The name of a direct conversation is, for each member, the names of the other members.
- When a direct conversation is new, the server sends `ChannelAdded` with the conversation to each live connection of each member. This message is in version 5 of the live protocol. The desktop application joins the conversation at once, so its messages arrive live and count as unread.
- `POST /api/v1/channels/{id}/messages` also writes a message (D256). The server sends it with `Said` as a message from the live connection. The desktop application uses this request for all messages, because it shows if the server has the message (D478). `Say` stays for older clients.
- In the chat panel, **Channels** and **Direct messages** are two groups. **Message a person** lists the members of the organization. Select a person to open the conversation with them.
- The desktop application joins all channels of the organization. So it gets the messages of all channels live. The chat panel lists the channels at the left with the number of unread messages, and shows the messages of the selected channel. Type a name below the list and click **Add channel** to make a channel. The list loads again each time that the chat panel opens.
- The server keeps the time when each person last read each channel (D253). `Joined` gives the number of messages and replies of other persons after that time. The client sends `Read` when the person sees the channel. So the unread counts stay after a restart and are the same on all computers of the person. The **Chat** button in the status bar shows the sum.

### Replies in milestone 3

A message can have replies (D252):

- `Say` has an optional `reply_to` with the ID of a message of the same channel. A reply cannot answer a reply. So each thread has one level.
- `Joined` gives only the messages that are not replies. Each message has `replies`, the number of its replies.
- `Thread` with the ID of a message gives the first 500 replies, oldest first. The client must join the channel first.
- The server sends each reply with `Said` to the clients that joined the channel and use protocol 6 or later. A client of protocol 5 or earlier does not get replies, because it would show them as messages of the channel.
- In the chat panel, each message has **Reply**, or the number of its replies. A click opens the thread in place of the messages of the channel. While the thread is open, **Send** sends a reply. **Back to the channel** (an arrow icon in the header, D316) closes the thread.

### Files in milestone 3

A message can have one file (D258):

- `POST /api/v1/channels/{id}/files?name=…` sends the content of a file of 64 MiB or less. `reply_to` in the query makes the file a reply. The `Content-Type` header gives the media type. The server keeps only the last part of the name, and the text of the message is the name. So clients of 0.3 and earlier show the name.
- `ChatMessage` has `file`, with the ID, the name, the media type, and the size. The server sends the message with `Said`, as other messages.
- `GET /api/v1/chat-files/{id}` gives the content, with the media type and the name in `Content-Disposition`. Only persons who can read the channel get the file. Others get `404`.
- The server keeps the files in the blob folder at `chat/{id}`, next to the library files. So the backup has them.
- In the chat panel, **Attach a file** sends a file to the selected channel or to the open thread. A file message shows the name, the size, and **Save…**.

## Inbox and notifications

- The inbox of each person contains mentions, assignments, replies, approvals, and the events of watched objects.
- Each person selects which events make a notification: in the application, through the operating system, or by email.
- A person can get a summary email each day or each week, in place of single emails.

### Inbox in milestone 3

The first part of the inbox is for tickets (D225). The server makes a notification for these events:

| Event | Who gets a notification |
| --- | --- |
| A person gives a ticket to a different member. | The new assignee. |
| A person gives a task to a different member (D268). | The new assignee. |
| A person adds a comment to a task (D270). | The person who made the task, the assignee, and the other persons that wrote a comment. |
| A comment on a task contains `@` and the name of a member (D270). | That member. |
| A ticket or a comment contains `@` and the name of a member. | That member. |
| A person adds a comment to a ticket. | The author of the ticket, the assignee, and the other persons that wrote a comment. |
| A chat message or a reply contains `@` and the name of a person who can read the channel (D257). | That person. |
| A person writes a reply in a chat thread (D282). | The author of the first message and the other persons that wrote a reply, if they can read the channel. |
| A reader comments on a proof link (D296). | The person who made the link. |

- A person does not get a notification for their own change. Each person gets one notification for one change.
- A mention is `@` and the full name of a member, for example `@Ann Lee`. Upper case and lower case are the same. If two names agree, the longer name is the mention. The `@` must be at the start of the text or after a character that is not a letter or a digit. So an email address is not a mention.
- The server stores each notification in the `notifications` table until the person or the ticket is deleted.
- A notification shows only while the person is a member of the organization of the ticket.
- The server sends `Notified` with the notification to each live connection of the person. This message is in version 4 of the live protocol.
- The desktop application loads the inbox each time that its live connection starts. So it also gets the notifications that came while it was offline.

In the desktop application, the **Inbox** icon at the right edge of the window has a mark when there are unread notifications. It opens the inbox panel at the bottom of the window:

- Each notification shows who did what, the file, the quoted text, the time, and the start of the comment. An unread notification has a bold title and a mark.
- Click a notification to open its document in the Write workspace. The Tickets panel opens and selects the ticket. The notification becomes read.
- A chat notification shows the channel name in place of the file. Click it to open the chat panel at the channel. If the message is a reply, its thread opens.
- A task notification shows the project, the number, and the title of the task, and the start of the comment. Click it to open the details of the task in the Plan workspace.
- A proof notification shows the project, the name of the proof, the page, and the start of the comment. Click it to open the comments in the Publish workspace. A reader makes no second notification for a proof while the first is unread.
- `GET /api/v1/notifications` gives chat notifications only with `?chat=true`, and only connections of protocol 6 or later get them with `Notified`. For task notifications, these are `?tasks=true` and protocol 7. For proof notifications, these are `?proofs=true` and protocol 8. So older clients get only notifications that they can open.
- Click **Mark all as read** (an icon in the header, D316) to make all notifications read.
- Only one of the log panel, the Toolchains panel, the chat panel, and the inbox panel is open at a time.

The server sends a summary email of the unread notifications (D251):

- Each user has the setting `daily` (the default), `weekly`, or `off`. **Account…** in the desktop application changes it.
- Every 15 minutes, the server looks for users with unread notifications that are one hour old or more. It uses only the notifications that were not in an email. If the last summary of the user is 23 hours old or more (6 days and 23 hours for `weekly`), the server sends one email. The email has these notifications, 50 or fewer, and the number of the others. Then the server marks them as sent.
- A notification goes into one summary only. A notification that the person reads in the first hour goes into no summary.
- The server sends summaries only with email on (D247). A failure writes a warning, and the next check tries again.

Notifications for approvals and watched objects, notifications through the operating system, single emails, and web push come later.

## Email bridge

- Each publication can have an email address on the server.
- Presswork can send queries to an author by email. The reply of the author becomes a comment on the query.
- Files that persons send to the address of a publication become uploads, or tickets with attachments.
- The email bridge accepts mail only from known contacts. Other mail goes to a review list.

## Webhooks

An administrator can send events to other systems through webhooks, for example to Matrix, Slack, or Discord. Each webhook has a filter for the event types.

## Web portal

The web portal is a web site on the Presswork server. It is for persons who do not use the desktop application, for example authors, outside reviewers, and freelancers.

- An invitation link gives a person access to some objects only, for a limited time.
- In the portal, a person can answer queries, examine proofs, add comments to pages, approve a revision, and upload files.
- The desktop makes the images of the proof pages, and the server shows them. So the browser and the server do not run Typst.
- The portal uses HTML that the server renders, with small scripts. It follows Web Content Accessibility Guidelines (WCAG) 2.2 at level AA.
- The portal is not available for encrypted projects.
- Members can also use the portal on a phone for the inbox, approvals, tasks, and chat. Typesetting stays on the desktop.
- Web push notifications go to phones and browsers without an app store.

## Watermarked proofs

- Each proof PDF that a person downloads or gets has a watermark with their name and the date.
- A share link for proofs has an expiry date. You can close a link at any time. The first version of these links is in decision D296. It has no watermark.
- The audit log records each download.

## Submissions

A journal or an anthology can open a call for papers:

1. The team publishes a submission form on the portal.
2. A person sends a manuscript through the form.
3. Presswork makes a submission record with the files and the metadata.
4. An editor assigns reviewers. The review is single-blind or double-blind.
5. The editor records the decision: accept, revise, or reject.
6. For an accepted submission, Presswork makes a component in a publication and starts its workflow.
