# Roadmap

This chapter describes which parts of Presswork are complete, what release 1.0 adds, and what comes later. The release train makes a release every two weeks. Refer to [Delivery](delivery.md).

## Release 1.0 “Diderot”

Release 1.0 has the functions of today and the functions below. Until then, the release train makes prereleases of 1.0 (D405). Decision D464 gives the content of the release.

The list below is closed (D464). A new idea goes to the list for the time after 1.0. The first beta release comes when all of these functions are complete.

New functions:

- Claude lifts a table from a book into Typst. An administrator selects who can use it, and sets a limit for the costs of a month.
- The pool of the International Standard Book Numbers (ISBN) of a publisher.
- ONline Information eXchange (ONIX) export for shops and distributors (D537).
- The price of one printed copy at Amazon KDP, IngramSpark, and Lulu, for administrators and for persons with a permission (D498).
- The Git bridge, in the two directions.
- The termbase.
- The translation workspace, translation memory, and XML Localization Interchange File Format (XLIFF).
- Roles that an administrator makes, with a switch for each permission. A person can ask an administrator for a permission that the role does not give. An administrator can also select the roles that see a work of the library. The server typesets the book for a person who cannot have the source or the packages. An administrator can select the own computer or the server (D465). A role can see all projects or only the assigned projects (D471).
- A simulation for administrators: Presswork as a role or as a member sees it, with a copy for all changes (D472).
- Analytics for administrators: who is active, downloads and exports, and versions and errors. Each person must agree before the person joins a server (D470).
- Rules of a server, which each person must accept before the person joins (D482).
- Pages for readers who cannot download: only pictures, with the name of the reader on each page. On Windows, the window is empty in a screenshot. Administrators get a notification if a person gets too many pages (D481).
- A notification about a screenshot on Linux while such a page is open (D483).
- A list for the next edition of each book, with an errata sheet (D525). The project owner added it after the list was closed.
- Text from a PDF file gets its paragraphs back (D529), and the recognized text of a scan shows next to the page for a check. The project owner added both after the list was closed.
- A wiki for each organization, with links to and from the tasks, the tickets, and the chat (D526). The project owner added it after the list was closed.
- Presswork in Spanish (D485). A person who knows Spanish and typesetting must read the texts before the beta.
- Limits for each server: a fixed list of the data that the application sends, a new question before a server gets more, and a page that shows what each server receives (D484).

New patches for Typst:

- Pages also when a file has an error.
- A warning when text goes out of its cell or box.
- A mark on each character that comes from a different font.
- The line in the source for each fault that EPUBCheck finds.
- Your own word divisions, as a project setting that is off at first.

Before the release:

- Digital signatures for the installers and for the updates.
- Complete guides for users and administrators.

## Complete parts

The first releases had milestones. The releases of milestone *n* have the versions 0.*n*.x. The other chapters use the numbers of the milestones to show when a part came.

### Milestone 1: thin slice (0.1)

Milestone 1 made a small version of each part, from end to end. The goal was to find design problems between the parts early.

1. Cargo workspace, CI, release builds, the release train, and this book.
2. Desktop application. A main window with the workspace bar, and the design system with tokens, themes, fonts, and icons.
3. Logs: structured logs, log files, and a first log panel.
4. Text model: buffer, positions, edits, selections, and history.
5. Editor widget. One cursor, text input, deletion, cursor movement, selection, scroll, and Typst syntax colors.
6. Typst engine. A world with overlays, compilation, diagnostics, and page images.
7. Preview widget. A vertical list of pages, with zoom, also in a detached window.
8. Project model: open a local folder with a `presswork.toml` manifest.
9. Toolchain manager: list, install, and select Typst versions.
10. Server: accounts, sign-in, organizations, projects, and tasks.
11. Sync: live edits of one text file by two persons, through Loro.
12. Library: upload a PDF file, run optical character recognition (OCR) on the server, find its text, and cite it in Typst.
13. Chat: one channel with live messages.
14. Desktop application: sign in, open a server project, edit with another person, complete tasks, and chat.
15. Installers for all platforms.

### Milestone 2: editor and preview (0.2)

- Editor: more cursors, find and replace, completion, tooltips, go to definition, folding, and Vim keys.
- Preview: spreads, guides, jumps between source and pages, and thumbnails.
- The page design dialog, the table builder, and the math builder.
- The typesetting QA report and the baseline grid check.
- Spelling and house style.
- Suggestion mode.
- Export profiles, native preflight, and build reports.
- The home dashboard, the Typst scratchpad, and operating system integration.
- The command-line tool.

### Milestone 3: collaboration (0.3)

- Presence with remote cursors, and follow mode.
- Revisions, the history slider, text compare, and page compare.
- Tickets and comments with text anchors and page anchors.
- Links, backlinks, and the Related panel.
- Chat with channels, direct messages, replies, and files.
- The inbox, notifications, and summary emails.
- The offline queue and conflict messages.
- Two-factor sign-in, sessions, and devices.
- Proof links for readers without an account.
- The admin console, backups and restore, and the support bundle.

### Milestone 4 and later parts (0.4)

- Library: works, editions, files, page numbers, highlights, and notes.
- Import of BibTeX, BibLaTeX, and Hayagriva files, and lookups by ISBN and digital object identifier (DOI).
- OCR on the server with Tesseract, and on the desktop with ocrs.
- The quote checker.
- The book index.
- The calendar and the board for tasks, and the board of the books of an organization.
- Electronic publications (EPUB), covers with spine widths and barcodes, and PDF/X-4.
- The official and the corrected Typst, page locks, and repairs for lines.

### Release 1.0, complete functions

- Checks of the export files with veraPDF for PDF/A and PDF/UA, and with EPUBCheck for EPUB files.
- Python files in the editor with colors, completion, hints, problems, and a format, as for Typst files.
- Python tests of a book or a package, with help for their setup. They run in a sandbox on the computer of the person, also for a project on a server.
- The elements of Typst and the functions of a package as Python names, for the tests.
- Covers that a Python script of the project draws, with a library for the sheet, the letters, the barcode, and the checks (D533).
- The cover script in the project, with a sandboxed build, a record of the approved files, and a warning if the book changes after the record (D534).
- The spine and the margins of Amazon KDP and IngramSpark for a cover script, next to those of Lulu (D535).
- The papers of IngramSpark in the cover dialog of a Typst cover (D536).
- Typst packages from a folder, and packages on the server of a team.
- The splash screen.

## After 1.0

These parts have no version yet. The needs of the users set their sequence.

**Editor and language**

- Right-to-left text, and Chinese, Japanese, and Korean (CJK) text.
- More languages for the interface.
- Pages that each person can arrange, such as the parts of the Home page and their sequence.
- Screen reader support. The toolkit of the interface has no functions for it yet.
- Controlled language checks, and find and replace in the organization.
- The read-aloud function.

**Collaboration**

- Hover cards, web push notifications, and the email bridge.
- The web portal for queries, also on phones, with watermarked proofs. Proof collation.
- Teams and co-publishing.
- Links from the pages of the wiki to the publications, the works of the library, and the persons (D526).

**Library and research**

- Standard editions with purposes and scopes, and import from Zotero.
- The similarity check, the concordance, and the citation style editor.
- Lift from vector PDF files: charts, tables, and equations.

**Production management**

- Calls for papers, submissions, and peer review.
- Contacts, contracts, budgets, and costs.
- Reports, with CSV export and Typst PDF export.
- Configurable workflows and routines.
- The timeline, dependencies, milestones, progress, and time. Two-way calendar sync.

**Production and output**

- Crossref deposits, Journal Article Tag Suite (JATS) export, and Open Researcher and Contributor ID (ORCID) identifiers.
- The soft proof, marks, and imposition.
- Print plans, cost estimates, and the copyfitting assistant.
- The asset library and clearances.
- Brand kits, the template gallery, the chart builder, and the tools for packages and templates.
- Shared content blocks, variants, the structure board, and data merge.
- Version migration and the compile profiler, which shows what makes a book slow.
- Proofs with the comments as notes in the PDF file, and smaller PDF files.
- Facing pages that end at one height, lines on a shared grid, and stricter hyphens, as project settings that are off at first.
- Columns that end at one height, lines that do not start or end with the same words, and “continued” above the next part of a long table.

**Work on the page**

- Text that you type on the page, with the change in the source.
- A figure that you move between two paragraphs, a picture that you drop at its place, and a space that you change with the pointer.
- The edges of table columns that you move with the pointer.
- The line that used a function, and not only the line of the function, after a click on the page.
- The rule that set the font, the size, or the space of a text on the page.
- A list of the paragraphs that can be one line shorter or longer and still look good.

**Long books**

- The pages of the last session as soon as a book opens, the pages of the first pass while Typst corrects the page numbers, and the progress of Typst.
- Finished paragraphs that Typst uses again in the next pass, and fewer passes after an edit.
- A limit for the memory of Typst.

**Quality**

- Proofs with Verus for undo, for shared edits, and for changes from outside.

**AI assistance**

- The AI gateway, the AI policy, the AI audit log, quotas, and provenance labels.
- Inline AI tools and the assistant.
- The editorial, Typst, library, translation, and management AI functions.
- Lift from images with AI.
- Semantic search with a local embedding model.
- The desktop Model Context Protocol (MCP) server and the team MCP endpoint.
- Overnight batch jobs and whole-book context.

**Platform and operations**

- Plugins with WebAssembly, and webhooks.
- Encryption at rest and encrypted projects. An external security audit examines them before their release.
- Team font libraries.
- Flatpak and winget packages.
- Sign-in through OpenID Connect.
- Enterprise deployment, retention rules, audit log export, and IP allow lists.
- OpenTelemetry export.
