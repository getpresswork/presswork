# Server

This chapter describes how the Presswork server operates.

## Parts

The server is one Rust program, `presswork-server`. It uses:

- axum and Tokio for HTTP and WebSocket.
- PostgreSQL for all records.
- A blob store for binary files. The blob store is a local folder or an S3-compatible service.

You can deploy the server as a container image, or as one executable with systemd.

## API

- The HTTP API uses JSON. All paths start with `/api/v1`.
- The live API uses one WebSocket at `/api/v1/live`. The client and the server use it for document sync, presence, and events.
- The `presswork-api` crate contains all request, response, and message types. The client and the server use the same types.
- The server publishes an OpenAPI description at `/api/v1/openapi.json`. Other programs can use the API with it.

## Accounts and sign-in

- A user signs in with an email address and a password. The server keeps an Argon2id hash of the password.
- After sign-in, the server gives an access token. The desktop application keeps the token in the credential store of the operating system.
- Users can make personal access tokens for scripts and CI.
- A later release adds sign-in through OpenID Connect providers.
- The server keeps only the hashes of tokens.

### Accounts in milestone 1

- Each account comes from an invite link (D102). A command on the server makes an organization and the invite link of its first administrator. After that, administrators make invite links through the API or with a command.
- An invite link is for one email address and one role: `administrator` or `member`. It is valid for 7 days and for one use. If the email address has an account, the person must give the password of that account.
- A password must have 12 characters or more (D113). A reset link is valid for 24 hours and for one use. A new password ends all sessions of the user and revokes all personal access tokens of the user (D151).
- A session lasts 30 days after its last use (D104).
- Each token has a prefix that shows its type: `pws_` for a session, `pwt_` for a personal access token, `pwi_` for an invite, and `pwr_` for a password reset. So secret scanners can find tokens in text.
- The server did not send email in milestone 1 (D103). With the email settings, the server sends invites and reset tokens, and users can ask for a reset token (D247). Without them, the administrator sends each link.

These commands make links, and print the link and write nothing else to the standard output:

| Command | Result |
| --- | --- |
| `presswork-server create-organization --name "Field Press" --administrator ann@example.com` | A new organization, and an invite link for its first administrator. |
| `presswork-server invite --organization <ID> --email bob@example.com --role member` | An invite link. The default role is `member`. |
| `presswork-server reset-password --email ann@example.com` | A password reset link. |
| `presswork-server server-admin --email ann@example.com` | Give the user the server administrator role (D240). With `--remove`, remove it. |

The API has these operations for accounts:

| Operation | Use | Authentication |
| --- | --- | --- |
| `POST /api/v1/sessions` | Sign in, and get a session for this device and the name of the user. | None |
| `GET /api/v1/sessions` | List the sessions of the user. | Session or access token |
| `DELETE /api/v1/sessions/{id}` | End a session. | Session or access token |
| `POST /api/v1/access-tokens` | Make a personal access token. | Session |
| `GET /api/v1/access-tokens` | List the personal access tokens of the user, without the tokens. | Session or access token |
| `DELETE /api/v1/access-tokens/{id}` | Revoke a personal access token. | Session or access token |
| `POST /api/v1/invites/{token}/accept` | Accept an invite, and get a session. | None |
| `POST /api/v1/password-resets/{token}` | Set a new password. | None |
| `POST /api/v1/organizations/{id}/invites` | Make an invite link. | Session of an administrator |
| `GET /api/v1/organizations/{id}/invites` | List the invites that are not used and not expired, without the tokens. | Administrator |
| `DELETE /api/v1/organizations/{id}/invites/{invite}` | Revoke an invite. | Administrator |
| `GET /api/v1/organizations/{id}/house-style` | The house style rules of the organization (D318). | Member |
| `PUT /api/v1/organizations/{id}/house-style` | Change the house style rules. | Administrator |
| `GET /api/v1/organizations/{id}/packages` | The Typst packages of the organization, in the sequence of their names, with the newest version first (D488). | Member |
| `POST /api/v1/organizations/{id}/packages` | Publish a package. The body is a `.tar.gz` archive. | Administrator |
| `GET /api/v1/packages/{id}` | The archive of a package. | Member |
| `DELETE /api/v1/packages/{id}` | Delete a version of a package. Its number stays used, and the server keeps its files for one year (D509). | Administrator |
| `POST /api/v1/packages/{id}/draft` | Open the draft of the next version of this package. If the package has no draft, make one (D510). | Member. Administrator for a new draft |
| `PUT /api/v1/organizations/{id}/packages/{name}/state` | Archive, delete, or restore a package, or some of its versions (D509). | Administrator |
| `PUT /api/v1/projects/{id}/state` | Archive, delete, or restore a project (D509). | Administrator |
| `GET /api/v1/organizations/{id}/removed` | The archived projects and packages. An administrator also gets the deleted ones. Each person gets the deleted pages of the wiki that the person can restore. | Member |
| `GET /api/v1/organizations/{id}/wiki` | The pages of the wiki, in the order of their titles (D526). | Member who sees all projects |
| `POST /api/v1/organizations/{id}/wiki` | Make a page of the wiki, at the top or below a different page. | Member who sees all projects |
| `GET /api/v1/organizations/{id}/wiki/search?q=…` | The pages whose text has all the words, at most 20, each with the line around the words. | Member who sees all projects |
| `PATCH /api/v1/wiki-pages/{id}` | Change the title of a page, or move the page. | Member who sees all projects |
| `PUT /api/v1/wiki-pages/{id}/state` | Delete or restore a page. | Administrator, or the person who made the page |
| `GET /api/v1/organizations/{id}/memberships` | List the members with their email addresses, roles, and join times. | Administrator |
| `PATCH /api/v1/organizations/{id}/memberships/{user}` | Change the role of a member. | Administrator |
| `DELETE /api/v1/organizations/{id}/memberships/{user}` | Remove a member, and close the live connections of that person. | Administrator |
| `GET /api/v1/me` | The ID, the name, the email address, the server role, the summary email setting, and the two-factor state of the user. | Session or access token |
| `PATCH /api/v1/me` | Change the summary email setting: `off`, `daily`, or `weekly` (D251). | Session or access token |
| `POST /api/v1/me/password` | Change the password with the current password. Ends the other sessions and revokes the access tokens of the user (D250). | Session |
| `POST /api/v1/me/two-factor/setup` | Make a new time-based one-time password (TOTP) secret and its `otpauth://` link (D259). | Session |
| `POST /api/v1/me/two-factor` | Turn on two-factor sign-in with a code for the new secret. Gives 10 recovery codes one time (D259). | Session |
| `POST /api/v1/me/two-factor/off` | Turn off two-factor sign-in with a code or a recovery code (D259). | Session || `GET /api/v1/server/overview` | The version, the start time, the counts, the jobs, and the backup state of the server. | Server administrator |
| `GET /api/v1/server/organizations` | All organizations with their counts. | Server administrator |
| `POST /api/v1/server/organizations` | Make an organization and an invite for its first administrator. | Server administrator |
| `GET /api/v1/server/users` | The users, 1000 or fewer, with their organization count, server role, and last use. | Server administrator |
| `PATCH /api/v1/server/users/{id}` | Give or remove the server administrator role. The server keeps one or more. | Server administrator |
| `POST /api/v1/server/users/{id}/password-reset` | Make a password reset token for the user. | Server administrator |
| `GET /api/v1/server/jobs` | The last 200 failed jobs with their errors. | Server administrator |
| `GET /api/v1/organizations/{id}/overview` | The counts of the members, the administrators, the waiting invites, the projects, the documents, and the open tickets. Also the library works and files, the library storage in bytes, and the files in optical character recognition (OCR) or failed. | Administrator |
| `GET /api/v1/organizations/{id}/audit` | List the last 200 administration events, newest first (D237). | Administrator |

An organization keeps one administrator or more. A role change or a removal that removes the last administrator gets the status 409 (D234). The desktop application shows these operations in **Administration…** in the Presswork menu (D239). The server records each invite, revoke, accepted invite, role change, and removal in the audit log (D237). With `?wiki=true`, the list of the events also has each delete and each restore of a page of the wiki (D526). The desktop application also accepts invites and sets new passwords with reset tokens (D236).

A request gives its session token in the `Authorization: Bearer` header. An error answer is JSON with a `code` and a `message`. The codes are `unauthenticated`, `wrong_credentials`, `code_required`, `wrong_code`, `too_many_attempts`, `invalid_request`, `conflict`, `forbidden`, `not_found`, `link_not_valid`, and `internal`. The desktop application shows a translated text for each code.

The server limits the sign-in attempts (D148, D150):

- After 5 failed sign-ins for one email address in 15 minutes, the server refuses sign-ins for that email address for 15 minutes. This is also true with the correct password. A correct sign-in before the limit removes the count of the failed sign-ins.
- After 20 failed sign-ins from one client address in 15 minutes, the server refuses sign-ins from that address for 15 minutes. All IPv6 addresses of one /64 network count as one address.
- A sign-in that is in progress also counts. So sign-ins at the same time cannot go past the limit.
- A password change with `POST /api/v1/me/password` counts as a sign-in for these limits (D250).
- A wrong two-factor code counts as a failed sign-in. A sign-in with the correct password and no code gets `code_required` and does not count (D259).
- A refused sign-in gets the status 429, the code `too_many_attempts`, and the `Retry-After` header with the number of seconds to wait.
- The server keeps the counts in memory. A restart removes them. The server keeps the count of an email address as a SHA-256 hash, and it keeps 100,000 counts or fewer of each type.
- The client address is the address of the connection. Behind a reverse proxy, set `trust_forwarded`. Then the server uses the last address in the `X-Forwarded-For` header. Set it only if the reverse proxy adds this header to each request, because a client can send a false header.

A personal access token is for scripts and CI (D149, D151):

- A token has a name with 1 to 100 characters and an optional expiry time in the future. It has the rights of its user in all operations and on the live WebSocket.
- The server shows the token only in the answer of `POST /api/v1/access-tokens`. It keeps only the SHA-256 hash of the token. The list shows the name, the time of creation, the expiry time, and the time of the last use.
- Only a session can make a token. So a stolen token cannot make more tokens.
- A user can have 100 tokens or fewer.

A request with a personal access token uses the same `Authorization: Bearer` header as a session. A sign-in with a password always makes a session.

### Projects and tasks in milestone 1

A project belongs to one organization. A task belongs to one project. A task has a title, a Markdown description, a state (`to_do`, `in_progress`, or `done`), one assignee, and a due date (D106). The due date is a calendar date, for example `2026-11-23` (D115). The assignee must be a member of the organization.

The `presswork-domain` crate contains the permission check (D114). Administrators can do all operations. Members can see all projects and tasks, make and change tasks, and delete the tasks that they made. If a user is not a member of the organization, the server answers 404, so that it does not show which items exist.

| Operation | Use | Permission |
| --- | --- | --- |
| `GET /api/v1/organizations` | List the organizations of the user, with the role in each. | Session |
| `GET /api/v1/organizations/{id}/projects` | List the projects. | Member |
| `POST /api/v1/organizations/{id}/projects` | Make a project. | Administrator |
| `PATCH /api/v1/projects/{id}` | Rename a project. | Administrator |
| `GET /api/v1/projects/{id}/tasks` | List the tasks of a project. | Member |
| `POST /api/v1/projects/{id}/tasks` | Make a task. A new assignee gets a notification (D268). | Member |
| `GET /api/v1/tasks` | List the open tasks of the user in all projects, the earliest due date first (D269). | Session |
| `PATCH /api/v1/tasks/{id}` | Change a task. Absent fields stay the same. `null` removes the assignee or the due date. A new assignee gets a notification (D268). | Member |
| `DELETE /api/v1/tasks/{id}` | Delete a task. | Administrator, or the member who made the task |
| `GET /api/v1/tasks/{id}/comments` | List the comments on a task, the oldest first (D270). | Member |
| `POST /api/v1/tasks/{id}/comments` | Add a comment of 1 to 10,000 characters. The persons of the task and the mentioned members get a notification (D270). | Member |
| `GET /api/v1/projects/{id}/proofs` | List the proof links of a project, the newest first (D296). | Member |
| `POST /api/v1/projects/{id}/proofs` | Make a proof link with a title, the days that it stays open, and the text of each page. The answer has the token of the link. | Member |
| `PUT /api/v1/proofs/{id}/pages/{page}` | Upload the PNG image of a page, 16 MiB or less. | Member |
| `GET /api/v1/proofs/{id}/comments` | List the comments of the readers, in the order of the pages. | Member |
| `DELETE /api/v1/proofs/{id}` | Close the link and delete the page images. The comments stay. | Member |
| `GET /proofs/{token}` | The web page of a proof. | Each person with the link |
| `POST /proofs/{token}/comments` | Send a comment with the form of the web page. | Each person with the link |

### Revisions in milestone 3

A revision records the stored version of each document of a project (D223).

| Route | Function | Permission |
| --- | --- | --- |
| `GET /api/v1/projects/{id}/revisions` | List the revisions of a project, the newest first. | Member |
| `POST /api/v1/projects/{id}/revisions` | Save a revision with a message of 1 to 200 characters. | Member |
| `GET /api/v1/revisions/{id}/documents/{document}` | Give the text of a document at a revision. A document that did not exist at the revision gives 404. | Member |
| `GET /api/v1/documents/{id}/edits` | List the newest 1000 edit steps of a document, with the oldest first (D224). | Member |
| `GET /api/v1/documents/{id}/edits/{sequence}` | Give the text of a document after the stored updates to a sequence number. | Member |

### Tickets in milestone 3

A ticket attaches to a text range of a document (D222). Its text is its first comment.

| Route | Function | Permission |
| --- | --- | --- |
| `GET /api/v1/tickets` | List the open tickets of all projects that are assigned to the user, with their comments and their files (D480). | Session |
| `GET /api/v1/documents/{id}/tickets` | List the tickets of a document, with their comments. | Member |
| `POST /api/v1/documents/{id}/tickets` | Make a ticket with an anchor and a text. Its state is `open`. | Member |
| `POST /api/v1/tickets/{id}/comments` | Add a comment to a ticket. | Member |
| `PATCH /api/v1/tickets/{id}` | Set the state (`open` or `resolved`), the assignee, or both. An assignee must be a member of the organization. `"assignee_id": null` removes the assignee (D225). | Member |
| `GET /api/v1/organizations/{id}/members` | List the members of an organization, in name order. | Member |
| `GET /api/v1/organizations/{id}/channels` | List the chat channels of an organization, general first (D230). | Member |
| `POST /api/v1/organizations/{id}/channels` | Make a chat channel. With `private`, only its members can see it (D254). A name that the organization has gives 409. | Member |
| `POST /api/v1/channels/{id}/members` | Add members to a private channel (D254). | Channel member |
| `DELETE /api/v1/channels/{id}/members/{user}` | Remove a member from a private channel, or leave it. The last member gives 409 (D255). | Channel member |
| `POST /api/v1/channels/{id}/messages` | Write a chat message or a reply. The live members of the channel get it with `Said` (D256). | Channel member |
| `POST /api/v1/channels/{id}/files` | Send a file of 64 MiB or less as a chat message (D258). | Channel member |
| `GET /api/v1/chat-files/{id}` | Get the content of a chat file. | Channel member |
| `POST /api/v1/organizations/{id}/direct-channels` | Give the direct conversation of the user with 1 to 8 other members, and make it if necessary (D231). | Member |
| `GET /api/v1/organizations/{id}/numbers/{number}` | Give the ticket or the task with this number, and the ticket comments that refer to it, at most 100 (D228). With `?pages=true`, also a page of the wiki, and the places that mention the number (D526). | Member |
| `GET /api/v1/notifications` | List the newest 200 notifications of the user, the newest first. Add `?chat=true` to also get chat mentions (D257), and `?tasks=true` to also get the notifications about tasks (D268, D270). | Session |
| `POST /api/v1/notifications/read` | Mark 200 or fewer notifications of the user as read. | Session |

After each change, the server sends `TicketChanged` with the full ticket to the live subscribers of the document. Assignments, mentions, and comments also make notifications. Refer to [Communication](communication.md#inbox-in-milestone-3).

### Documents and live sync in milestone 1

A project has text documents (D126). Each document has a path in the project, for example `main.typ`. A path is unique in its project. It has 1 to 500 characters and uses `/` between its parts.

It cannot start with `/`. It cannot contain an empty part, `.`, `..`, a control character, or the characters `\ : * ? " < > |`. So each path is also a valid file path on Windows, Linux, and macOS.

| Operation | Use | Permission |
| --- | --- | --- |
| `GET /api/v1/projects/{id}/documents` | List the documents of a project, in the sequence of their paths. | Member |
| `POST /api/v1/projects/{id}/documents` | Make an empty document. | Member |
| `GET /api/v1/live` | Open the WebSocket for live sync. Refer to [Collaboration](collaboration.md). | Session, in the `Hello` message |

- The server stores each accepted Loro update as one row of the `document_updates` table, with its author and its time (D125).
- For each document that has subscribers, the server keeps a Loro document in memory. When the last subscriber leaves, the server removes the document from memory.
- If the server cannot store an update, it ends all subscriptions of the document and loads the document from the database again. The clients subscribe again, and the version vectors bring back each change that the server did not store.
- A WebSocket message can have 16 MiB or less.
- A `POST` with the header `Idempotency-Key` runs one time for each key and user. The server keeps the key and the answer for 30 days (D478).
- The server sends a ping on each live connection every 20 seconds. It closes a connection that sends nothing for 60 seconds.
- In milestone 1, live sync operates in one server process (D127).

### Library in milestone 1

The library of an organization keeps works (D136). A work has a citation key, a title, a list of creators, and editions. A citation key is unique in its organization. It has 1 to 64 lowercase letters, digits, and single hyphens, and starts with a letter, for example `war-and-peace`. The `presswork-library` crate contains this rule, so that the desktop application can propose a valid key.

An imported work also keeps the fields of its entry in the Hayagriva format, 50 000 characters or fewer (D280). The server refuses fields that are not exactly one entry.

An edition has a year, a publisher, a language, translators, and one PDF file (D146). One edition of each work is its standard edition. A new work gets its first edition, which is the standard edition.

| Operation | Use | Permission |
| --- | --- | --- |
| `GET /api/v1/organizations/{id}/works` | List the works with their editions, in the sequence of their titles. | Member |
| `POST /api/v1/organizations/{id}/works` | Add a work and its first edition, without a file. | Member |
| `POST /api/v1/works/{id}/editions` | Add an edition to a work. | Member |
| `POST /api/v1/editions/{id}/standard` | Make an edition the standard edition of its work. | Member |
| `GET /api/v1/editions/{id}/file` | Get the PDF file of an edition (D297). If the server found text with OCR, the answer is the copy with that text. | Member |
| `PUT /api/v1/editions/{id}/file` | Upload the PDF file of an edition, 64 MiB or less (D140, D143). A new file takes the place of the old file. The answer is 202 with the file in the state `reading`. | Member |
| `PUT /api/v1/editions/{id}/page-map` | Replace the corrections of the page map of an edition (D147). The edition must have a file in the state `ready` or `recognizing`. | Member |
| `GET /api/v1/editions/{id}/annotations` | The shared annotations of the edition and the private annotations of the user (D323). | Member |
| `POST /api/v1/editions/{id}/annotations` | Add an annotation. | Member |
| `PATCH /api/v1/annotations/{id}` | Change the note, or share the annotation. | Author |
| `DELETE /api/v1/annotations/{id}` | Delete an annotation. | Author |
| `POST /api/v1/organizations/{id}/library/quotations` | Compare quotations with the text of the standard editions (D319). | Member |
| `GET /api/v1/organizations/{id}/library/search?q=…` | Find the pages that have all the words, in all editions. Each result has the printed page number and shows if its edition is the standard edition. | Member |

- The upload request opens the PDF file and counts its pages (D143). It refuses a file that is not a PDF file or that is encrypted.
- A job then reads the text layer of each page with the `presswork-ocr` crate (D138) and sets the state `ready`. If the job cannot read the file, the state is `failed`, with a reason. Refer to "Jobs in milestone 1".
- If some pages have no text layer and the server has an OCR engine, the state is `recognizing` and a second job runs OCR (D152). Refer to "OCR in milestone 1".
- The job also reads the page labels of the PDF file and keeps them in the `page_ranges` table. The corrections of the members are in the same table. The `presswork-library` crate calculates the printed page number of each page from the two lists, and the server keeps it with the text of the page.
- A page map has 100 corrections or fewer. A correction has a PDF page of the file, a style, and a start number from 1 to 100,000. It also has a prefix of 20 characters or fewer, without control characters. A new file of the edition has no corrections.
- When the state of a file changes, the server sends `WorkChanged` on the live WebSocket to each client that joined the organization (D145).
- The server keeps each file in the `blobs` folder of its `data` folder (D137), and the text of each page in the `library_pages` table.
- The `presswork-search` crate keeps a Tantivy index of the pages in the `index` folder (D139). If the index is empty when the server starts, the server makes it again from the database.
- A search gives 20 pages or fewer, with the text around the words.

## Permissions

- To do an API operation, a user must have its permission, for example `ticket.create` or `document.write`.
- A role is a named set of permissions. Each organization can make its own roles from templates.
- A role assignment gives a role to a user or to a team, in a scope. The scope is the organization, a collection, a publication, or a component.
- The `presswork-domain` crate contains the permission check. It is a pure function, so tests can examine all rules.
- Each request handler checks the permission before it does the operation. The default is no access.

## Events

- Each change to a record makes a domain event, for example `TaskAssigned` or `StageChanged`.
- The server writes the event in the same database transaction as the change. This is an outbox table.
- PostgreSQL `LISTEN` and `NOTIFY` notify all server processes of new events.
- The server sends events to the clients that subscribe to them.
- The routine engine reads events to start triggered routines.
- The audit log keeps all events.

## Routine engine

- A scheduler starts routines at their scheduled times. A cron expression gives each schedule.
- An event trigger starts a routine when an event of the correct type occurs.
- The engine puts each routine run into a job queue in PostgreSQL. Workers take jobs with `FOR UPDATE SKIP LOCKED`.
- Each step of a routine is idempotent. If a worker stops during a run, a different worker can do the run again without problems.
- Compile and export steps run in separate worker processes, with limits for time and memory.

### Jobs in milestone 1

Milestone 1 has the job queue without routines (D142 to D144). There are two kinds of jobs: `read_text` reads the pages of a library file, and `ocr` runs OCR on the pages without a text layer.

- The `jobs` table keeps each job with its kind, subject (the ID of an object), and state (`queued`, `running`, `done`, or `failed`). It also keeps its attempts, and the time from which it can run.
- The server adds a job in the same transaction as the record that needs it.
- Two worker tasks in the server process take jobs with `FOR UPDATE SKIP LOCKED`. A worker holds a job for 10 minutes, and extends this time while the job runs. If the server stops during a job, a worker takes the job again after that time.
- A new job wakes the workers at once. The workers also look for jobs every 5 seconds.
- A job has 3 attempts. After a temporary error, it runs again after 10 seconds, and then after 1 minute. A file that Presswork cannot read fails at once.
- Each job is idempotent. A job for an object that does not exist any more ends without an error.

### OCR in milestone 1

The server runs OCRmyPDF with Tesseract on the pages without a text layer (D152 to D156).

- At the start, the server runs `ocrmypdf --version` and `tesseract --list-langs`. If one of them fails, the server writes a warning in the log and operates without OCR.
- The `ocr` job runs `ocrmypdf --skip-text --output-type pdf --optimize 0` on the file, in a temporary folder. Each run has a time limit of one hour. At the time limit, the server stops OCRmyPDF and its child processes, for example Tesseract (D167).
- The language of the edition gives the Tesseract language, for example `de` gives `deu` (D153). If the server has no data for that language, OCR uses the setting `ocr_languages`.
- The server keeps the copy with the text layer as `library/{file}.ocr.pdf` in the `blobs` folder. The original file does not change.
- The job reads the text of each page from the copy, keeps it in `library_pages`, adds it to the search index, and sets the state `ready`.
- A problem of the file, for example an encrypted or signed file, stops OCR at once. After the last attempt, the file gets the state `ready` with a problem. Its pages keep the text of the text layer.
- OCRmyPDF, Tesseract, and Ghostscript read files that members upload. Run the server in a container or with a user that has few rights. Refer to [Security](security.md).

To install the tools on Debian or Ubuntu:

```sh
sudo apt-get install ocrmypdf tesseract-ocr-eng
```

Install one `tesseract-ocr-*` package for each language of the library, for example `tesseract-ocr-deu` for German.

## Document storage

- The server keeps the Loro updates of each document in PostgreSQL.
- At intervals, the server compacts the updates of a document into a snapshot. This keeps loads fast.
- Revisions refer to Loro versions. So compaction keeps all versions that revisions use.

## Deployment

Operate the server in one of two ways (D162):

- The container image with Docker Compose. The image contains the server, OCRmyPDF, and the English data of Tesseract.
- The server archive with systemd. You install PostgreSQL and the OCR tools.

The server has no Transport Layer Security (TLS). Put a reverse proxy, for example Caddy or nginx, in front of the server for secure HTTP (HTTPS). If the proxy adds the `X-Forwarded-For` header, set `trust_forwarded` to `true`. CI tests the server with PostgreSQL 17.

### Container image

The release workflow and the nightly workflow publish the image `ghcr.io/getpresswork/presswork-server` for `linux/amd64` and `linux/arm64` (D163).

| Tag | Image |
| --- | --- |
| `0.1.0` | The release 0.1.0. |
| `0.1` | The last release of version 0.1. |
| `latest` | The last release. |
| `nightly` | The last nightly build. Use it only for tests. |

A prerelease version, for example `1.0.0-rc.1`, gets only its version tag. The tags that end with `-amd64` or `-arm64` contain the image of one architecture. The workflows use them to make the image for the two platforms.

The image:

- Starts `presswork-server serve` as the user `presswork`, with the user ID and the group ID 10001.
- Listens on `0.0.0.0:8080` in the container.
- Keeps the library files and the search index in the volume `/var/lib/presswork`.
- Stops correctly when it gets `SIGTERM`, for example from `docker stop`.

### Docker Compose

The file `packaging/server/compose.yaml` starts PostgreSQL 17 and the server. The server archive also contains this file.

1. Put `compose.yaml` in an empty folder.
2. In the same folder, make the file `.env` with a password for the database:

   ```sh
   PRESSWORK_DATABASE_PASSWORD=<password>
   ```

   Use only letters and digits, because the password is part of the database URL. The command `openssl rand -hex 24` gives a good password.

3. Start the database and the server:

   ```sh
   docker compose up --detach
   ```

4. Make the first organization. The command writes an invite link for the administrator.

   ```sh
   docker compose exec server presswork-server create-organization --name "Example Press" --administrator ann@example.com
   ```

The file `.env` can also set these variables:

| Variable | Default | Use |
| --- | --- | --- |
| `PRESSWORK_IMAGE` | `ghcr.io/getpresswork/presswork-server:latest` | The server image, for example `ghcr.io/getpresswork/presswork-server:0.1`. |
| `PRESSWORK_PORT` | `127.0.0.1:8080` | The address and the port of the server on the host. |
| `PRESSWORK_TRUST_FORWARDED` | `false` | The setting `trust_forwarded`. |

To install a new release, get the new image and start the server again. At the start, the server applies the new database migrations.

```sh
docker compose pull
docker compose up --detach
```

The volume `database` contains the PostgreSQL data. The volume `data` contains the library files in `blobs` and the search index in `index`. If the search index is empty, the server makes it again at the start.

### Backups

The command `backup` writes the database and the library files to one file (D233). The server can run during a backup:

```sh
docker compose exec server presswork-server backup --output /var/lib/presswork/presswork-2026-11-29.tar.gz
docker compose cp server:/var/lib/presswork/presswork-2026-11-29.tar.gz .
```

The command `restore` reads a backup into an empty database and an empty data folder. Use the same server release that made the backup. Stop the server first, and start it again after the restore. At the start, the server makes the search index again.

```sh
docker compose stop server
docker compose cp presswork-2026-11-29.tar.gz server:/var/lib/presswork/
docker compose run --rm server restore --input /var/lib/presswork/presswork-2026-11-29.tar.gz
docker compose start server
```

The command `check-backup --input <file>` reads a backup file and checks the manifest, the digests, and the files count. It needs no database.

With `backup_folder`, the server makes a backup each day at `backup_time` (UTC), checks it, and keeps the last `backup_keep` files (D238). With Docker Compose, set `PRESSWORK_BACKUP_FOLDER=/var/lib/presswork/backups` in `.env`. The files are then in the volume `data`. Copy them to a different computer.

With `backup_s3_bucket` and the keys in `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`, the server also sends each scheduled backup to S3-compatible object storage and keeps the last `backup_keep` copies there (D264). A failed copy does not fail the backup. The server log and the **Server** page show the error.

A restore refuses a database that contains data, and a data folder that contains library files. It also refuses a backup from a different database version, and a file with changed data. With the server archive and systemd, use the same commands with `PRESSWORK_CONFIG`, for example `sudo -u presswork PRESSWORK_CONFIG=/etc/presswork/server.toml presswork-server backup --output /var/backups/presswork.tar.gz`.

### More OCR languages

The image contains only the English data of Tesseract (D164). For more languages, make an image from the Presswork image. This example adds German:

```dockerfile
FROM ghcr.io/getpresswork/presswork-server:0.1
USER root
RUN apt-get update && apt-get install --yes --no-install-recommends tesseract-ocr-deu && rm -rf /var/lib/apt/lists/*
USER presswork
```

Build the image, for example with `docker build --tag presswork-server-deu .`. Then set `PRESSWORK_IMAGE=presswork-server-deu` in the file `.env`.

### Server archive

The release workflow and the nightly workflow also publish the server archive `presswork-server-<label>-<target>.tar.gz` for Linux on x86_64 and aarch64. The archive contains:

- `presswork-server`, the program.
- `server.toml`, an example settings file.
- `presswork-server.service`, a systemd unit.
- `compose.yaml`, the Docker Compose file.
- `LICENSE` and `NOTICE`.

CI builds the program in AlmaLinux 8 and tests the service on Ubuntu 22.04. The program needs glibc 2.28 or later. To install the server with systemd on Debian or Ubuntu:

1. Install PostgreSQL and the OCR tools:

   ```sh
   sudo apt-get install postgresql ocrmypdf tesseract-ocr-eng
   ```

2. Make a database user and a database. The first command asks for a password.

   ```sh
   sudo -u postgres createuser --pwprompt presswork
   sudo -u postgres createdb --owner presswork presswork
   ```

3. Make a system user for the server:

   ```sh
   sudo useradd --system --user-group --home-dir /var/lib/presswork --no-create-home --shell /usr/sbin/nologin presswork
   ```

4. Install the program, the settings file, and the unit:

   ```sh
   sudo install --mode 755 presswork-server /usr/local/bin/
   sudo install -D --mode 640 --group presswork server.toml /etc/presswork/server.toml
   sudo install --mode 644 presswork-server.service /etc/systemd/system/
   ```

5. In `/etc/presswork/server.toml`, replace `change-this-password` with the password from step 2.
6. Start the server:

   ```sh
   sudo systemctl daemon-reload
   sudo systemctl enable --now presswork-server
   ```

7. Make the first organization:

   ```sh
   sudo -u presswork PRESSWORK_CONFIG=/etc/presswork/server.toml presswork-server create-organization --name "Example Press" --administrator ann@example.com
   ```

The unit starts the server as the user `presswork`, with the settings file `/etc/presswork/server.toml`. systemd makes the data folder `/var/lib/presswork`. The unit gives the server write access only to this folder and to a private temporary folder. To read the logs, use `journalctl --unit presswork-server`.

## Settings

The environment variable `PRESSWORK_CONFIG` gives the path of the settings file. Without the variable, the server uses the default values and the environment variables.

| Setting | Environment variable | Default | Use |
| --- | --- | --- | --- |
| `listen` | `PRESSWORK_LISTEN` | `127.0.0.1:8080` | The address and the port of the API. |
| `database_url` | `PRESSWORK_DATABASE_URL` | None. The setting is necessary. | The PostgreSQL connection URL. |
| `data` | `PRESSWORK_DATA` | `data` in the working folder | The folder for the library files (`blobs`) and the search index (`index`). |
| `trust_forwarded` | `PRESSWORK_TRUST_FORWARDED` | `false` | If `true`, the client address for the sign-in limits is the last address in the `X-Forwarded-For` header. Use `true` only behind a reverse proxy that adds this header. |
| `ocrmypdf` | `PRESSWORK_OCRMYPDF` | `ocrmypdf` | The OCRmyPDF program, as a name on the `PATH` or as a full path. An empty value turns OCR off. |
| `ocr_languages` | `PRESSWORK_OCR_LANGUAGES` | `eng` | The Tesseract languages for the files whose edition language has no Tesseract data, for example `eng+deu`. |
| `smtp_url` | `PRESSWORK_SMTP_URL` | None. Email is off. | The Simple Mail Transfer Protocol (SMTP) server (D247). `smtps://` uses TLS from the start, `smtp://…?tls=required` uses STARTTLS. |
| `mail_from` | `PRESSWORK_MAIL_FROM` | None | The sender of the email. Necessary with `smtp_url`. |
| `public_url` | `PRESSWORK_PUBLIC_URL` | None | The server address that the email gives to users. |

The server refuses a settings file with an unknown key. So a key with a spelling error gives an error and is not ignored.

At the start, the server connects to PostgreSQL and applies the migrations that the database does not have. The server writes its logs as JSON lines to the standard output. The `RUST_LOG` variable sets the log level, for example `RUST_LOG=debug`.

## Health checks

| Path | Answer |
| --- | --- |
| `GET /api/v1/health/live` | 200 when the server process runs. |
| `GET /api/v1/health/ready` | 200 when the server can use its database. 503 when it cannot. |

Both answers contain the status and the version of the server.

## Database tests

The database tests use the PostgreSQL server that the `PRESSWORK_TEST_DATABASE_URL` variable gives. Each test makes its own database and applies the migrations. The database goes away at the end of the test, also when the test fails. A stopped run leaves its databases, and the first test of a later run removes them after one hour. Without the variable, the database tests stop at once and write a note. Refer to D105 in [Decisions](decisions.md).

To run the database tests on your computer, start PostgreSQL in Docker:

```sh
docker run --name presswork-postgres -e POSTGRES_PASSWORD=presswork -p 5432:5432 -d postgres:17-alpine
```

Then set `PRESSWORK_TEST_DATABASE_URL=postgres://postgres:presswork@localhost:5432/postgres` and run `cargo test --package presswork-server`.

In CI, the "Database tests" job does the same with a PostgreSQL service. The job pins the image by its digest. Update the digest by hand when PostgreSQL publishes a new image.
