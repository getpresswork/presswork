# Decisions

This chapter records the main design decisions. Each decision has a number, a status, an origin, a reason, and the other options.

- The origin "project owner" means that the project owner made the decision.
- The origin "default" means that the design team selected the option. The project owner can review it.
- The origin "default, from a requirement of the project owner" means that the project owner asked for the function. The design team selected the details.
- The origin "default, reviewed by the project owner" means that the project owner examined a default decision and kept it.
- An origin with parts, for example "project owner (the crates). Default (the details).", shows the origin of each part.

Do not change what an accepted decision says. You can correct its language. To change a decision, add a new decision that replaces it. Then set the status of the old decision to "replaced by D*n*".

## D1. Embedded Typst engine and managed toolchains

- **Status:** Accepted, 2026-11-14. Partially replaced by D100. **Origin:** Project owner.
- **Decision:** Link the Typst crates for the preview and the integrated development environment (IDE) functions. Install official Typst command-line interface (CLI) versions for the exports of projects that pin a different version.
- **Reason:** Only the embedded engine gives access to the document model. Only the pinned CLI gives the exact output of a different version.
- **Other options:** One worker process for each Typst version, which has a high build cost. The embedded engine only, which has no pins. The CLI only, which gives a weak preview.

## D2. Local-first desktop application

- **Status:** Accepted, 2026-11-14. **Origin:** Project owner.
- **Decision:** The desktop application does all typesetting without a server. A server connection adds the team functions. Offline edits sync when the client connects again.
- **Reason:** A person without a team can use Presswork without a server. Teams can continue to edit during network problems.
- **Other options:** A server for all projects. Separate local and server modes without offline sync.

## D3. Live edits with Loro and revisions on the server

- **Status:** Accepted, 2026-11-14. **Origin:** Project owner.
- **Decision:** Use the Loro conflict-free replicated data type (CRDT) for live edits, with remote cursors and presence. The server records named revisions for review and approval. A bridge exports revisions to Git.
- **Reason:** Publishing teams frequently edit together at the same time. Formal review and approval must use fixed revisions.
- **Other options:** Asynchronous changes with Git only. A lock on each file, as in classic publishing systems.

## D4. PostgreSQL for the server

- **Status:** Accepted, 2026-11-14. **Origin:** Project owner.
- **Decision:** The server keeps all records in PostgreSQL.
- **Reason:** PostgreSQL is good for a large number of concurrent users. It has full-text search, binary JSON (JSONB), and `LISTEN` and `NOTIFY` for live events.
- **Other options:** SQLite, which has limits for concurrent writes. Both databases behind an abstraction, which makes twice the number of tests.

## D5. Four publication kinds on one model

- **Status:** Accepted, 2026-11-14. **Origin:** Project owner.
- **Decision:** Supply templates for books, periodicals, technical documentation, and academic publications. All kinds use the same records: collections, publications, and components.
- **Reason:** One generic model is simpler to keep correct than four special models.
- **Other options:** Start with one kind only.

## D6. Configurable workflows with templates

- **Status:** Accepted, 2026-11-14. **Origin:** Project owner.
- **Decision:** Administrators define stages, transitions, guards, and actions. Presswork supplies templates.
- **Reason:** Each publishing team has its own procedure.
- **Other options:** One fixed workflow. Workflows as scripts, which are difficult for persons who do not write code.

## D7. Routines with schedules and events

- **Status:** Accepted, 2026-11-14. **Origin:** Project owner.
- **Decision:** A routine is a sequence of steps. A schedule or an event starts it.
- **Reason:** Periodicals have tasks that occur again at intervals. All kinds can use automatic checks and exports.
- **Other options:** Schedules only. Events only. Manual procedures only.

## D8. Role workspaces on one pane system

- **Status:** Accepted, 2026-11-14. **Origin:** Project owner.
- **Decision:** One dockable pane system with preset workspaces: Write, Typeset, Review, Plan, and Publish.
- **Reason:** Authors get a calm interface. Typesetters get all tools. All roles use the same application.
- **Other options:** A dense IDE layout for all users. A minimal interface with overlays.

## D9. One-line Conventional Commits

- **Status:** Accepted, 2026-11-14. **Origin:** Project owner.
- **Decision:** Write each commit message on one line, in the form `type(scope): summary`. The `commit-msg` hook examines the format.
- **Reason:** The history stays clear, and git-cliff makes the release notes from it.
- **Other options:** A scope prefix only. A type prefix only.

## D10. Repository in the getpresswork organization

- **Status:** Accepted, 2026-11-14. **Origin:** Project owner.
- **Decision:** The repository is `getpresswork/presswork` on GitHub.
- **Reason:** A different organization has the GitHub name `presswork`.
- **Other options:** A personal account. A different organization name.

## D11. Toolchain scope

- **Status:** Accepted, 2026-11-14. **Origin:** Project owner.
- **Decision:** The toolchain manager controls Typst versions, Typst packages, fonts, Pandoc, veraPDF, and a Java runtime for veraPDF.
- **Reason:** These tools do all steps from the manuscript to the validated PDF.
- **Other options:** Typst versions only.

## D12. A thin slice of all parts in milestone 1

- **Status:** Accepted, 2026-11-14. **Origin:** Project owner.
- **Decision:** Milestone 1 makes a small version of each part: editor, preview, toolchains, server, sync, and tasks.
- **Reason:** An early end-to-end version shows design problems between the parts.
- **Other options:** The local workbench first. The server and the production functions first.

## D13. A custom editor on a pure text model

- **Status:** Accepted, 2026-11-14. **Origin:** Default.
- **Decision:** Write an editor widget on a pure text model with change sets that map positions.
- **Reason:** The iced `text_editor` widget cannot show remote cursors or diagnostics, and it cannot map positions through remote edits.
- **Other options:** Extend the iced `text_editor` widget.

## D14. HTTP with JSON, and a WebSocket with MessagePack

- **Status:** Accepted, 2026-11-14. **Origin:** Default.
- **Decision:** Use a JSON HTTP API for records. Use one WebSocket with MessagePack messages for sync, presence, and events. Publish an OpenAPI description.
- **Reason:** JSON is easy for other programs. MessagePack can contain the binary Loro updates without an extra encoding.
- **Other options:** gRPC, which is difficult for browsers. GraphQL, which adds complexity.

## D15. mdBook for the documentation site

- **Status:** Accepted, 2026-11-14. **Origin:** Default.
- **Decision:** Write the documentation as an mdBook in `docs`. Publish it to GitHub Pages.
- **Reason:** mdBook is the standard tool for Rust projects. It has search, and it operates without other runtimes.
- **Other options:** Zola. Typst HTML export, which is experimental.

## D16. A pinned Rust toolchain and the Rust 2024 edition

- **Status:** Accepted, 2026-11-14. D389 replaces the version. **Origin:** Default.
- **Decision:** `rust-toolchain.toml` pins Rust 1.100.0. All crates use the Rust 2024 edition.
- **Reason:** All contributors and CI get the same compiler and the same lints.
- **Other options:** The current stable version without a pin.

## D17. Git hooks in the repository

- **Status:** Accepted, 2026-11-14. **Origin:** Default.
- **Decision:** The `.githooks` folder contains a `pre-commit` hook for `cargo fmt` and `cargo clippy`, and a `commit-msg` hook for the message format.
- **Reason:** Each commit gets the checks before it leaves the computer. CI does the same checks again.
- **Other options:** CI checks only. An external hook manager.

## D18. Fluent for all interface text

- **Status:** Accepted, 2026-11-14. **Origin:** Default.
- **Decision:** Keep all interface text in Fluent files from the first window.
- **Reason:** It is difficult to move text out of the code at a later time.
- **Other options:** Text in the code until a translation starts.

## D19. Simplified Technical English (STE) for all text

- **Status:** Accepted, 2026-11-14. **Origin:** Project owner, with a default extension.
- **Decision:** Write all documentation in ASD-STE100. Also use STE for interface text, templates, and commit messages.
- **Reason:** Clear text helps readers and translators. Interface text and commit messages are also documentation.
- **Other options:** STE for documentation only.

## D20. No license headers in source files

- **Status:** Accepted, 2026-11-14. **Origin:** Default.
- **Decision:** Source files have no license headers. `LICENSE` and `NOTICE` apply to the full repository.
- **Reason:** The project uses few comments. The Apache License 2.0 does not make headers necessary.
- **Other options:** An Software Package Data Exchange (SPDX) header in each file.

## D21. Strict lints

- **Status:** Accepted, 2026-11-14. **Origin:** Default.
- **Decision:** Turn on the Clippy `pedantic` group. Make all warnings errors. Forbid `unsafe` code. Do not allow `unwrap` and `expect` outside of tests.
- **Reason:** Code health is a main goal of the project.
- **Other options:** The default Clippy lints.

## D22. SQL statements that tests check

- **Status:** Accepted, 2026-11-14. **Origin:** Default.
- **Decision:** Use `sqlx` statements that the database checks at run time. Each statement has database tests.
- **Reason:** A build of the Cargo workspace operates without a database or a cache of SQL metadata.
- **Other options:** The `sqlx` compile-time macros with an offline cache of SQL metadata.

## D23. One blob store interface

- **Status:** Accepted, 2026-11-14. **Origin:** Default.
- **Decision:** Keep blobs through the `object_store` crate. It can use a local folder or an S3-compatible service.
- **Reason:** Small servers use a local folder. Large servers use object storage. The code stays the same.
- **Other options:** A local folder only.

## D24. No telemetry

- **Status:** Accepted, 2026-11-14. **Origin:** Default.
- **Decision:** Presswork does not collect usage data.
- **Reason:** Users can be sure that Presswork does not send their data to other persons.
- **Other options:** Telemetry that users must turn on.

## D25. Archives first, then installers

- **Status:** Accepted, 2026-11-14. Partially replaced by D157. **Origin:** Default.
- **Decision:** The first release builds make archives. `cargo-packager` makes the installers before release 0.1.0. The first releases have no digital signatures.
- **Reason:** The pipeline operates from the first commit. Installers must have icons, and digital signatures must have certificates.
- **Other options:** Installers from the first commit.

## D26. Edition and issue

- **Status:** Replaced by D48. **Origin:** Default.
- **Decision:** The word "edition" means one number of a periodical. The word "issue" always means an item in the issue list.
- **Reason:** Periodicals use "issue" for a number. One word must have one meaning.
- **Other options:** Use "issue" for both meanings.

## D27. A library of works, editions, and files

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The library keeps works, editions, and files, in a simple form of the Functional Requirements for Bibliographic Records (FRBR) model. Citations point to editions.
- **Reason:** One work can have two or more editions and translations, each with its own page numbers. A team must select among them.
- **Other options:** Flat references, as in Zotero. Zotero as the store.

## D28. Standard editions with purposes and scopes

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** For each work, a team sets standard editions, each with a purpose. The scope is the organization, a collection, or a publication. A narrow scope replaces a wide scope. Citations of other editions get a warning.
- **Reason:** All members must quote and cite the same editions.
- **Other options:** Standards for each publication only. Recommendations without checks.

## D29. Optical character recognition (OCR) with Tesseract on the server and ocrs on the desktop

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The server runs OCRmyPDF with Tesseract. The desktop runs ocrs, a pure Rust engine. One `OcrEngine` trait covers both.
- **Reason:** The server gets the best accuracy and more than 100 languages. The desktop gets offline OCR without external tools.
- **Other options:** Tesseract on all computers. ocrs only. OCR only on the server.

## D30. Research functions

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add the quote checker, the concordance, shared annotations, and research notes.
- **Reason:** These functions connect the library to the text of the publications.
- **Other options:** A library without connections to the text.

## D31. Tantivy for full-text search

- **Status:** Accepted, 2026-11-15. **Origin:** Default.
- **Decision:** Use Tantivy for full-text search on the desktop and on the server.
- **Reason:** One engine gives the same results everywhere. It operates offline and inside encrypted projects on the desktop.
- **Other options:** PostgreSQL search on the server and SQLite search on the desktop. Meilisearch as a separate service.

## D32. Five task views

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Tasks and tickets have list, board, timeline, calendar, and table views. The calendar has an iCalendar file (ICS) feed.
- **Reason:** Each role plans in a different way. All views show the same records.
- **Other options:** Fewer views.

## D33. Progress, time, clearances, and budgets

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Track progress from the real sources, time on tasks, clearances for texts and images, and budgets with costs.
- **Reason:** Production managers must see the state, the costs, and the legal risks of each publication.
- **Other options:** Progress only.

## D34. Dependencies, milestones, and schedule templates

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Tasks have dependencies. Schedules have milestones and come from templates. Presswork proposes a new schedule when a task is late.
- **Reason:** Publication schedules depend on fixed dates, for example the print date.
- **Other options:** Due dates only. Full resource plans with the capacity of each person.

## D35. Full team chat

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Presswork has channels, direct messages, replies, and comments on each object, with an inbox and summary emails.
- **Reason:** The team discussion stays next to the tasks, tickets, and chapters that it is about.
- **Other options:** Comments on objects only. An external chat only.

## D36. Project windows with detachable panes

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Each project opens in its own window. Each pane can move into its own window. One process runs all windows.
- **Reason:** Typesetters use a second screen for the preview. One project in each window keeps the context clear.
- **Other options:** Free windows with panes from different projects. One window with project tabs.

## D37. A release train every two weeks, and nightly builds

- **Status:** Accepted, 2026-11-15. Partially replaced by D81. **Origin:** Project owner.
- **Decision:** Every second Monday, CI bumps the version from the commit types and makes a release, if there are `feat`, `fix`, or `perf` commits. A nightly prerelease contains the newest packages.
- **Reason:** Versions change routinely, but not with each commit.
- **Other options:** Release pull requests with release-plz. A monthly train. Manual releases at milestones.

## D38. An updater with digital signatures

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The desktop application checks GitHub for releases at start, checks an Ed25519 digital signature, and installs the update at the next start. Users can turn it off.
- **Reason:** Users get corrections quickly. The digital signature protects them from changed packages.
- **Other options:** A message only. No update check.

## D39. Two-factor sign-in and encryption

- **Status:** Accepted, 2026-11-15. D406 changes the dates. **Origin:** Project owner.
- **Decision:** Before version 1, add two-factor sign-in and encryption at rest. Also add end-to-end encrypted projects. Sign-in through OpenID Connect stays at version 1.
- **Reason:** Publishers keep unpublished texts and sensitive data on the server.
- **Other options:** Sign-in through OpenID Connect earlier.

## D40. Editorial tools

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add suggestion mode, spelling and house style, the termbase, and back-of-book index tools.
- **Reason:** Copyeditors and indexers must edit the same documents as the authors.
- **Other options:** External tools for these jobs.

## D41. Production functions

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add electronic publication (EPUB) export, covers, identifiers and metadata, and print production.
- **Reason:** A publication is not complete without these outputs.
- **Other options:** PDF output only.

## D42. Outside contributors and translation

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add the web portal, the translation workspace, calls for papers, and the read-aloud function.
- **Reason:** Authors, reviewers, and translators take part without the desktop application, or with special tools.
- **Other options:** Desktop users only.

## D43. Platform functions

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add the command-line tool, the asset library, WebAssembly plugins, and opt-in AI assistance.
- **Reason:** Teams automate their jobs and add their own functions. AI assistance stays off until an administrator turns it on.
- **Other options:** No extension points.

## D44. Connections between all parts

- **Status:** Accepted, 2026-11-15. **Origin:** Default, from a requirement of the project owner.
- **Decision:** All objects have stable links, mentions, backlinks, and hover cards. All changes make events. One search finds all objects. Each new function must follow the rules in [Connections](connections.md).
- **Reason:** The project owner asked that the parts of Presswork operate as one system.
- **Other options:** Separate modules with a small number of fixed links.

## D45. Seven workspaces in the sequence of a publication

- **Status:** Accepted, 2026-11-15. **Origin:** Default.
- **Decision:** The workspaces are Plan, Research, Write, Translate, Review, Typeset, and Publish, in this sequence. Each user sees only the workspaces of their roles.
- **Reason:** The library and the translation workspace must have their own layouts. The sequence follows the life of a publication.
- **Other options:** Five workspaces, with the library and translation as panels only.

## D46. Product quality limits

- **Status:** Accepted, 2026-11-15. **Origin:** Default, from a requirement of the project owner.
- **Decision:** Presswork has performance limits, rules for complete views, rules for data safety, local crash reports, and design reviews. Refer to [Quality](quality.md).
- **Reason:** The project owner asked for the quality of a commercial product. Measurable limits make this goal clear.
- **Other options:** Quality goals without numbers.

## D47. One crate for each domain area

- **Status:** Accepted, 2026-11-15. **Origin:** Default.
- **Decision:** Replace the single domain crate with one crate for each area and a shared kernel. Areas refer to each other only through links.
- **Reason:** The scope is now large. Small areas with one way to connect keep the code healthy.
- **Other options:** One large domain crate.

## D48. Words with one meaning

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** "Issue" means one number of a periodical. "Ticket" means an item in the ticket list. "Edition" means a published form of a work in the library. The style guide lists all words with one meaning.
- **Reason:** Periodical teams use "issue" for their numbers. The library must use "edition" for its records. In STE, each word has only one meaning.
- **Other options:** "Number" for periodicals. "Query" for tracker items.

## D49. Markdown for short texts

- **Status:** Accepted, 2026-11-15. **Origin:** Default.
- **Decision:** Research notes, comments, tickets, tasks, and chat messages use Markdown. Publications use Typst.
- **Reason:** Markdown is easy for short texts, and iced can show it. Typst stays the language of publications.
- **Other options:** Typst markup for all texts.

## D50. A web portal with server-rendered HTML

- **Status:** Accepted, 2026-11-15. **Origin:** Default.
- **Decision:** The server renders the HTML of the web portal, with small scripts. The server renders the proof pages as images.
- **Reason:** Plain HTML loads quickly, and screen readers can read it well. The browser does not run Typst.
- **Other options:** The iced application compiled to WebAssembly. A separate web framework.

## D51. Presswork helper packages on Typst Universe

- **Status:** Accepted, 2026-11-15. **Origin:** Default.
- **Decision:** Presswork publishes its Typst helper packages, for example the index package, on Typst Universe.
- **Reason:** Projects that use these packages still compile with the Typst command-line tool.
- **Other options:** Packages inside Presswork only.

## D52. Tools for typesetters

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add version migration, the typesetting QA report, the compile profiler, and the tools for packages and templates. Also add the baseline grid check, the soft proof, hyphenation exceptions, and the copyfitting assistant.
- **Reason:** Typesetters must find layout problems and move projects to new Typst versions safely.
- **Other options:** Diagnostics from Typst only.

## D53. Excellent logs

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Structured logs in all crates, a log panel, build reports for each compilation and export, a support bundle, and OpenTelemetry export on the server.
- **Reason:** Persons must find the cause of a problem quickly, and repeat a build exactly.
- **Other options:** Log files only.

## D54. Design tools that write Typst

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add the style panel, the table, math, and chart builders, and brand kits. Each tool writes normal Typst code that stays visible.
- **Reason:** Designers who do not write code can make page designs. The project stays a normal Typst project.
- **Other options:** Author mode, a rich-text view that hides the markup.

## D55. Lift from PDF

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Rebuild charts as data, tables, and equations from PDF pages as Typst code. Charts in images use AI assistance.
- **Reason:** Publications often reuse charts and tables from other documents. A rebuilt chart is sharp and editable, and it uses the house style.
- **Other options:** Images of the original only.

## D56. Structure and reuse

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add the structure board, shared content blocks, variants, and data merge.
- **Reason:** Teams reuse pages and text in different publications, and make two or more outputs from one source.
- **Other options:** Copies by hand.

## D57. More editorial checks

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add proof collation, the accessibility audit, controlled language checks, and find and replace in the organization.
- **Reason:** These checks make the proof rounds faster and the publications accessible.
- **Other options:** A round trip through Word files with tracked changes.

## D58. Contacts, contracts, and print plans

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add the contacts directory, contracts with deliverables, and print plans with cost estimates.
- **Reason:** Deliverables and print costs control the schedule and the budget of a publication.
- **Other options:** Royalty statements.

## D59. Sales and promotion outputs out of scope

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Presswork does not make catalogs, sell sheets, websites, newsletters, or audiobooks.
- **Reason:** Other tools do these jobs. Presswork stays focused on the publication.
- **Other options:** Sales and promotion outputs from the metadata.

## D60. Teamwork functions

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add the email bridge, watermarked proofs, follow mode, and co-publishing.
- **Reason:** Authors use email, unpublished books must stay protected, and some books have two publishers.
- **Other options:** None of these functions.

## D61. Server operations

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add the admin console, backups and restore, and enterprise deployment.
- **Reason:** A self-hosted server must be safe and easy to operate.
- **Other options:** Importers from other tools.

## D62. Desktop experience

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add the home dashboard, the history slider, operating system integration, and the Typst scratchpad.
- **Reason:** A commercial product starts in a useful place and fits into the operating system.
- **Other options:** A start screen only.

## D63. Editor additions

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add Vim mode, and full support for right-to-left and Chinese, Japanese, and Korean (CJK) text.
- **Reason:** Technical users want Vim keys. Translators and international publishers use all scripts.
- **Other options:** Emacs mode, and support for external editors.

## D64. Research additions

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add the similarity check, Journal Article Tag Suite (JATS) export, and Open Researcher and Contributor ID (ORCID) identifiers. Also add the citation style editor and semantic search.
- **Reason:** Academic publishers use these functions, and all authors must prevent accidental plagiarism.
- **Other options:** None of these functions.

## D65. Phones and calendars

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Members can use the web portal on phones, with web push notifications. The calendar syncs in two directions with CalDAV, Google Calendar, and Microsoft 365.
- **Reason:** Approvals and messages must not wait for a desktop.
- **Other options:** Native mobile applications.

## D66. Account and data controls

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Add sessions and devices, retention rules, audit log export, and IP allow lists.
- **Reason:** Organizations must control who signs in, from where, and how long data stays.
- **Other options:** None of these controls.

## D67. AI as tools and an assistant that proposes

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Presswork has inline AI tools and an assistant panel. The assistant reads the project and uses Presswork commands as tools. Each change from AI is a suggestion or a proposal that a person approves.
- **Reason:** AI is useful, but persons stay responsible for the text and the schedule.
- **Other options:** Inline tools only. An autonomous agent. Minimal AI.

## D68. AI providers and the AI gateway

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Support the Anthropic API and local model servers. The server keeps the provider keys in an AI gateway that applies the policy, the quotas, the audit log, and the removal of personal data. Solo users and local models can connect directly from the desktop.
- **Reason:** Organizations control the keys and the data. Persons without a server can still use AI.
- **Other options:** Cloud platforms and other hosted services. Keys on each desktop. A gateway for all requests.

## D69. Model Context Protocol (MCP) servers

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Presswork has a desktop MCP server and a team MCP endpoint. Changes from MCP clients become suggestions and proposals.
- **Reason:** Persons can use their own AI clients with Presswork projects.
- **Other options:** An assistant that uses other MCP servers.

## D70. AI functions

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The AI functions are in [AI assistance](ai.md): editorial, Typst, library, translation, and management functions.
- **Reason:** Each function gives its result to a person through an object that Presswork already has.
- **Other options:** Developmental feedback and summaries of library chapters.

## D71. AI consent and controls

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** An AI policy, a preview of each request, and the AI audit log. Confirmation only for sensitive data. Quotas, cost reports, removal of personal data, and provenance labels.
- **Reason:** Persons see what goes to a provider, without a dialog for each request.
- **Other options:** A confirmation for each request. A policy without a preview.

## D72. One default AI model

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** All AI functions use Claude Opus 5.5. An administrator can select a different model.
- **Reason:** One strong model gives consistent results and one cache for each book.
- **Other options:** A model for each function. Automatic selection.

## D73. AI for large jobs

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Use Message Batches for overnight jobs, whole-book context with prompt caching, and the inference region where the provider supports it.
- **Reason:** Book-length jobs cost less in batches, and repeated requests on a book cost less with a prompt cache.
- **Other options:** A fallback to a local model.

## D74. A local embedding model

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Semantic search uses a local embedding model on the desktop and on the server.
- **Reason:** No text leaves the organization for search.
- **Other options:** An embedding service of a provider.

## D75. Direct calls to the Messages API

- **Status:** Accepted, 2026-11-15. **Origin:** Default.
- **Decision:** Presswork calls the Anthropic Messages API over secure HTTP (HTTPS). It uses structured outputs, citations, prompt caching, Message Batches, streaming, and the server-side refusal fallback.
- **Reason:** There is no official Rust software development kit (SDK). These API functions give valid results, page citations, and lower costs.
- **Other options:** A community Rust crate. A layer that is compatible with all providers.

## D76. Signature and digital signature

- **Status:** Accepted, 2026-11-15. **Origin:** Default.
- **Decision:** "Signature" means a group of pages that a printer folds and binds. "Digital signature" means cryptographic data.
- **Reason:** Print plans and imposition use signatures. In STE, each word has only one meaning.
- **Other options:** "Section" for the printed group.

## D77. A quiet editorial style

- **Status:** Replaced by D275, 2026-12-21. Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The interface uses warm paper colors, ink colors, thin rules, and much space. One accent color marks the selected item, the focus, and the primary action.
- **Reason:** This style looks like a good book page. It keeps the attention on the document.
- **Other options:** A dense style for developer tools, with cool grays and a bright accent. A soft modern style, with rounded cards, soft shadows, and pastel colors.

## D78. Inter and JetBrains Mono

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The interface text uses Inter in three weights: regular, medium, and semibold. Code, times, and data use JetBrains Mono. Presswork includes the font files.
- **Reason:** Both fonts are easy to read at small sizes. Both have the Open Font License (OFL) of SIL International (SIL). Included fonts make the interface the same on all platforms.
- **Other options:** International Business Machines (IBM) Plex Sans and IBM Plex Mono. Source Sans 3 and Source Code Pro.

## D79. Oxblood as the accent color

- **Status:** Replaced by D275, 2026-12-21. Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The accent color is oxblood: #8C2F39 in the light theme and #E07A84 in the dark theme.
- **Reason:** Oxblood is a red from the tradition of printing. Its contrast is 4.5:1 or more on all surfaces of the two themes.
- **Other options:** Deep indigo. Ink blue. Forest green.

## D80. Lucide icons

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Presswork uses the Lucide icons as an icon font.
- **Reason:** Lucide has about 1,500 icons with one line style. It has the Internet Systems Consortium (ISC) license.
- **Other options:** Phosphor, with six weights. Tabler, with more than 5,000 icons.

## D81. Milestones set the minor version before 1.0

- **Status:** Accepted, 2026-11-15. Replaced by D405 for the versions after 0.4.6. **Origin:** Project owner.
- **Decision:** Before 1.0, each release of the release train bumps only the patch version. When a milestone is complete, a maintainer starts the release train with the next minor version. After 1.0, the commit types set the version change. This decision replaces the version rule of D37 before 1.0.
- **Reason:** The version shows which milestone a release belongs to, as the roadmap shows. The release train continues every two weeks.
- **Other options:** A minor version for each release with a `feat` commit, and no version numbers in the roadmap.

## D82. ropey for the text buffer

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The `Buffer` of `presswork-text` keeps the text in a ropey 1.6 rope. Other crates do not use ropey directly.
- **Reason:** ropey is stable and fast, and the Helix editor uses it. It finds line breaks with the same rules as Typst, and it converts to `UTF-16` units.
- **Other options:** crop 0.4, which finds only LF and carriage return and line feed (CRLF) line breaks. ropey 2.0, which is a beta release. An own rope, which needs much more work.

## D83. Change sets with runs over the full text

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** A change set is a sequence of runs that covers the full text. Each run keeps text or replaces text. Change sets can compose, invert, and map through other change sets, as in CodeMirror 6.
- **Reason:** Collaborative undo, remote cursors, and diagnostics must map through the changes of other persons.
- **Other options:** A sorted list of edits.

## D84. Linear undo with time groups

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Undo and redo use one line of groups. An edit joins the last group if it is less than 500 ms after the last edit and touches the text of the last edit. Remote changes rebase the groups. So undo changes only your own edits.
- **Reason:** Collaborative editors such as Google Docs operate in this way. It is easy to understand.
- **Other options:** An undo tree, as in Vim and Helix.

## D85. An editor that wraps long lines

- **Status:** Accepted, 2026-11-15. **Origin:** Default, reviewed by the project owner.
- **Decision:** The editor wraps long lines at the width of the view. It shapes each line with cosmic-text through iced, and it keeps the shaped lines in a cache.
- **Reason:** Typst source contains much prose. Writers do not add line breaks in paragraphs.
- **Other options:** No wrap, with a horizontal scroll bar. A fixed wrap column.

## D86. Syntax colors from typst-syntax

- **Status:** Accepted, 2026-11-15. **Origin:** Default, reviewed by the project owner.
- **Decision:** The editor gets its syntax colors from the highlighter of `typst-syntax`, and it parses incrementally. The colors have eight roles, and each role is a design token with a contrast test.
- **Reason:** The Typst compiler uses the same parser. So the colors always agree with the compiler.
- **Other options:** A TextMate grammar. Tree-sitter.

## D87. Bold and italic faces of JetBrains Mono

- **Status:** Accepted, 2026-11-15. **Origin:** Default, reviewed by the project owner.
- **Decision:** Presswork includes the bold and the italic faces of JetBrains Mono. The editor shows strong text and headings in bold, and emphasis and comments in italic.
- **Reason:** Writers see the style of the markup while they write.
- **Other options:** Synthetic bold and italic. Colors only.

## D88. Editor keys that follow the platform

- **Status:** Accepted, 2026-11-15. **Origin:** Default, reviewed by the project owner.
- **Decision:** Shortcuts use Ctrl on Windows and Linux, and Cmd on macOS. Word movement uses Ctrl on Windows and Linux, and Alt on macOS. Tab inserts two spaces.
- **Reason:** Users expect the keys of their platform. Typst code usually has an indentation of two spaces.
- **Other options:** The same keys on all platforms. Tab characters.

## D89. Optimized dependencies in development builds

- **Status:** Accepted, 2026-11-15. **Origin:** Default, reviewed by the project owner.
- **Decision:** Development builds compile all dependencies with optimization level 2. Presswork crates stay at level 0.
- **Reason:** Text shaping and Typst are slow without optimization. With this setting, the tests of the desktop application take 1.5 seconds, not 21 seconds, and the debug application responds quickly.
- **Other options:** Level 1, which compiles faster but runs slower. No optimization.

## D90. A preview beside the editor in the Write workspace

- **Status:** Accepted, 2026-11-15. **Origin:** Default, reviewed by the project owner.
- **Decision:** The Write workspace shows the editor and the preview side by side, with the same width. The engine compiles after each change to the text, on its own thread, with one compilation at a time.
- **Reason:** Writers see the effect of each change at once. One compilation at a time keeps the computer responsive.
- **Other options:** A preview that shows only after a pause in typing. A preview in a separate window.

## D91. A small manifest that later releases can extend

- **Status:** Accepted, 2026-11-15. **Origin:** Default, reviewed by the project owner.
- **Decision:** The `presswork.toml` manifest has a `[project]` table with `name`, `main`, and `typst`. Only `name` is necessary. Presswork ignores the keys that it does not know.
- **Reason:** A small manifest is easy to write by hand. Older releases can open projects of newer releases.
- **Other options:** A strict manifest that refuses unknown keys. A manifest with all future tables now.

## D92. A native dialog to open a project folder

- **Status:** Accepted, 2026-11-15. **Origin:** Default, reviewed by the project owner.
- **Decision:** Presswork opens project folders with the native folder dialog of each platform, through `rfd`. On Linux, it uses the Cross-Desktop Group (XDG) desktop portal.
- **Reason:** Users know the dialog of their platform. The portal needs no extra toolkit libraries.
- **Other options:** A Presswork dialog. The dialog of a toolkit library on Linux.

## D93. JetBrains Mono without ligatures

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Presswork uses the NL faces of JetBrains Mono. These faces have no ligatures. So the editor shows each character as you type it.
- **Reason:** In Typst, character sequences such as `==`, `---`, and `->` have a meaning. With ligatures, the editor showed `==` as one long sign, and the level of a heading was not clear. The NL faces are also smaller.
- **Other options:** JetBrains Mono with ligatures. A setting that turns the ligatures on and off.

## D94. reqwest for HTTP in the desktop application

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The desktop application uses reqwest 0.13 for HTTP, with its default Transport Layer Security (TLS). This is rustls with the certificate store of the operating system. iced runs its tasks on tokio.
- **Reason:** The toolchain manager and the server client use the same HTTP client. The certificate store of the operating system also contains the certificates of company proxies.
- **Other options:** ureq 3, a small blocking client on a worker thread.

## D95. Pure Rust crates to unpack toolchains

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The toolchain manager unpacks `.zip` files with zip, and `.tar.xz` files with tar and lzma-rust2.
- **Reason:** lzma-rust2 is pure Rust, and it has active maintenance. The zip crate also uses it.
- **Other options:** liblzma, which binds the C library of xz-utils.

## D96. A reviewed list of digests for older Typst releases

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** For Typst 0.14.0 and later, the toolchain manager compares each download with the SHA-256 digest that GitHub publishes. For Typst 0.11.0 to 0.13.1, Presswork includes a list of digests. A CI job calculates the list one time, and a maintainer examines it before the commit.
- **Reason:** GitHub publishes digests only for the files of Typst 0.14.0 and later. Projects that pin an older version must also get a digest check.
- **Other options:** Only Typst 0.14.0 and later. An installation without a digest after a warning.

## D97. A Toolchains panel that opens from the status bar

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The status bar shows the Typst version of the open project. A click opens the Toolchains panel. The panel shows the installed and the available versions and the progress of an installation. It has commands to install, remove, and use a version.
- **Reason:** The version is always visible, and the panel is one click away.
- **Other options:** A section on a settings page. A modal dialog.

## D98. A pin in the manifest selects the Typst version

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The command "Use for this project" writes the pin into `presswork.toml`. toml_edit keeps the comments and the layout of the file. If more than one installed version agrees with the pin, Presswork uses the highest.
- **Reason:** All members of a team then use the same Typst version.
- **Other options:** A default version in the user settings. A pin and a default version in the user settings.

## D99. Only stable Typst releases in the list

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The list of available versions shows only stable releases. If the pin of the project agrees only with a release candidate, the panel also shows that candidate.
- **Reason:** Release candidates are for tests. Most users need only stable releases.
- **Other options:** A switch that shows the release candidates. All releases, with a label.

## D100. One Typst version for the preview and the exports

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The preview and the exports of a project always use the same Typst version. If the pin of the project does not accept the built-in version, the pinned Typst program makes the preview pages and the exports. For such a project, the editor functions that need the document model are off. Examples are completion, tooltips, and jumps from the pages to the source. A note shows the reason. If no installed version agrees with the pin, Presswork shows no preview and asks you to install a version. This decision replaces the part of D1 about the preview.
- **Reason:** Writers must proof the same output that goes to print.
- **Other options:** Only the built-in version, with a request to update old pins. A worker process for each Typst version, which D1 rejected because of its build cost.

## D101. More than one organization on one server

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** One server can hold more than one organization. Each record belongs to an organization, and a user can be a member of more than one organization.
- **Reason:** One server can serve a publisher and its partners, and a hosting service can serve a large number of publishers. A later change from one organization to more would need a large migration.
- **Other options:** One organization for each server.

## D102. Accounts through invite links

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** A command on the server makes the first administrator. After that, an administrator makes an invite link for each person. A link is valid for 7 days and for one use. The server has no open sign-up.
- **Reason:** Publishers control who can see their unpublished texts.
- **Other options:** Open sign-up. Invite links and a setting for open sign-up.

## D103. No email in milestone 1

- **Status:** Accepted, 2026-11-15. Replaced on 2026-12-02 by D247, which adds email for invites and reset tokens. **Origin:** Project owner.
- **Decision:** In milestone 1, the server sends no email. Administrators send invite links themselves and reset forgotten passwords with a server command. Email starts with the email bridge in milestone 3.
- **Reason:** Email needs mail settings and delivery checks. Milestone 1 can operate without it.
- **Other options:** Invite and password-reset emails through Simple Mail Transfer Protocol (SMTP) from milestone 1.

## D104. Device sessions that last 30 days after their last use

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** A sign-in makes a session for one device, with a random token. The server keeps only the hash of the token. Each use of the session extends it to 30 days after that use. The list of sessions shows each device, and a user can end each session.
- **Reason:** The model is simple, and it agrees with the sessions and devices of D66.
- **Other options:** Access tokens that last 15 minutes, with refresh tokens that rotate.

## D105. Database tests on PostgreSQL in Docker

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The database tests use a PostgreSQL server that a URL in the environment names. In CI, a PostgreSQL service on Linux supplies it. On a developer computer, PostgreSQL in Docker supplies it. Without the URL, the database tests stop at once and write a note.
- **Reason:** The tests use the real database, without a download in the build.
- **Other options:** Embedded PostgreSQL binaries on all platforms. Database tests only in CI.

## D106. A small task model in milestone 1

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** In milestone 1, a task has a title, a Markdown description, and a state (to do, in progress, or done). It also has one assignee, a due date, and a project.
- **Reason:** This is sufficient to complete tasks in the desktop application. Workflows and checklists come in milestone 5.
- **Other options:** The small model with checklists. Tasks with the workflow stages of D6.

## D107. Server commands for administration in milestone 1

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** In milestone 1, administrators use subcommands of `presswork-server` to make the first administrator and organizations, make invite links, and reset passwords. The admin console of D61 comes later.
- **Reason:** Commands are small and easy to test. Milestone 1 needs no admin pages.
- **Other options:** The first pages of the admin console, as server-rendered HTML.

## D108. utoipa for the OpenAPI description

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The server makes its OpenAPI description from the code with utoipa. A test makes sure that the description is valid.
- **Reason:** The description always agrees with the code. utoipa has the most users of the crates for this.
- **Other options:** A file that a person writes, with a test that compares it with the routes. aide, which uses schemars.

## D109. TLS to PostgreSQL with the certificates of the operating system

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The server connects to PostgreSQL through sqlx with rustls, the ring crypto library, and the certificate store of the operating system.
- **Reason:** Managed databases often use a certificate authority that the administrator installs on the system. The desktop application also uses the certificate store of the operating system (D94).
- **Other options:** rustls with aws-lc-rs and the Mozilla root list. The root list needs the Community Data License Agreement (CDLA) Permissive 2.0. No TLS in milestone 1.

## D110. clap for the server commands

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** `presswork-server` reads its subcommands and options with clap 4 and its derive macros.
- **Reason:** clap makes the help text and the error messages from the code. It is the standard parser for Rust programs.
- **Other options:** lexopt, a small parser. A parser of the project.

## D111. Universally unique identifier (UUID) version 7 for record IDs

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Each record has a UUID version 7 as its ID. Presswork makes the IDs with the uuid crate. The database does not make them. PostgreSQL keeps them in `UUID` columns.
- **Reason:** IDs of version 7 sort by time, so indexes stay compact. Offline clients can make IDs for new records (D2).
- **Other options:** Random UUIDs of version 4 from PostgreSQL. Numbers from the database.

## D112. jiff for all times

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The workspace uses jiff 1.0 for all times. The server keeps times in PostgreSQL through jiff-sqlx.
- **Reason:** One time library in the desktop application, the logs, and the server.
- **Other options:** The time crate for the server. The chrono crate for the server.

## D113. Argon2id with the parameters that Open Worldwide Application Security Project (OWASP) recommends

- **Status:** Accepted, 2026-11-15. **Origin:** Default.
- **Decision:** The server hashes passwords with the `argon2` crate of the RustCrypto project. It uses Argon2id with 19 MiB of memory, 2 passes, and 1 lane. A password must have 12 characters or more. Server commands never receive a password. They make one-time links, and each person sets the password through the API.
- **Reason:** These are the parameters that OWASP recommends for Argon2id. Passwords do not go into the history of a shell.
- **Other options:** bcrypt. Commands that read a password from the terminal.

## D114. Permissions of the two roles in milestone 1

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** In milestone 1, an organization has two roles. Administrators can do all operations. Members can see all projects and tasks of the organization. They can make, edit, and assign tasks, and change the state of tasks. A member can delete only the tasks that the member made. Only administrators make and rename projects and make invite links.
- **Reason:** Each member can do the daily work. Administrators control the structure of the organization.
- **Other options:** All members make projects. All members delete all tasks. Only administrators delete tasks.

## D115. Due dates are calendar dates

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The due date of a task is a calendar date, for example 2026-11-23. It has no time and no time zone.
- **Reason:** A due date means the same day for each person. Most task tools operate in this way.
- **Other options:** A date and a time, shown in the time zone of each person.

## D116. Presswork draws its own top bar

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** On Windows and Linux, the windows of Presswork have no system title bar. Presswork draws the top bar, the minimize, maximize, and close buttons, and the resize edges. On Windows 11, the windows keep the shadow and the round corners of the system. The snap layouts of Windows 11 open with Win+Z, but not when the pointer is on the maximize button. On macOS, the traffic lights of the system stay. They float in the top bar of Presswork, because the system title bar is transparent and the content fills the full window.
- **Reason:** One bar instead of two gives more space to the document. The windows look the same on Windows and Linux. macOS users keep the controls that they know. genie uses the same design.
- **Other options:** Presswork also draws its own buttons on macOS. Only Windows gets the Presswork bar. The system title bars stay.

## D117. A top bar of 32 pixels

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The top bar is 32 pixels high. It contains the Presswork menu, the workspace tabs, the Open folder button, and the window buttons.
- **Reason:** 32 pixels is the usual height of a title bar on Windows and macOS. The traffic lights of macOS are almost at the vertical center of the bar. winit cannot move them down for a higher bar.
- **Other options:** 36, 40, or 44 pixels.

## D118. The Presswork menu

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The mark and the name at the left of the top bar open the Presswork menu. The menu shows the commands and their keys: Open folder, Save, Typst versions, Logs, and Quit. Escape or a click outside of the menu closes it.
- **Reason:** Windows and Linux have no menu bar for these commands. The menu shows the keys, so users can learn them. genie uses the same design.
- **Other options:** The mark and the name only show the name of the application.

## D119. A small bar for the detached preview

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** The window of the detached preview has its own top bar of 32 pixels. The bar shows the title of the window and the window buttons.
- **Reason:** The two windows look the same. The preview window has no system title bar on Windows and Linux (D116).
- **Other options:** The preview window keeps the system title bar.

## D120. Ask before changes are lost

- **Status:** Accepted, 2026-11-15. **Origin:** Project owner.
- **Decision:** Before Presswork closes, it examines the open file. If the file has changes that are not saved, a dialog asks: Save, Do not save, or Cancel. Quit in the Presswork menu, Ctrl+Q, the close button, and the close command of the system (for example Alt+F4) show the dialog. If Presswork cannot save the file, it stays open and shows the problem. On macOS, Cmd+Q in the system menu ends Presswork at once in this release. winit makes this menu, and it does not let an application stop the quit.
- **Reason:** One click must not remove the work of the user.
- **Other options:** Presswork closes, and the changes are lost. Presswork saves the file without a question.

## D121. Details of the window frame

- **Status:** Accepted, 2026-11-15. **Origin:** Default.
- **Decision:** A double-click on an empty area of the top bar maximizes or restores the window. A right-click on an empty area opens the window menu of the system, on Windows and on Wayland. Each window button has a tooltip. The close button becomes red (#C42B1C) with a white symbol when the pointer is on it, as on Windows 11. When the window is maximized, the maximize button shows the restore symbol, and the resize edges are not available. The resize edges are 6 pixels wide. On Linux, a rule of 1 pixel surrounds the window when it is not maximized. Linux desktops do not draw a shadow for a window without a system frame.
- **Reason:** These are the conventions of each system.
- **Other options:** The frame of genie, without the red close button, the restore symbol, and the window menu.

## D122. Workspace tabs in narrow windows

- **Status:** Accepted, 2026-11-15. **Origin:** Default.
- **Decision:** When the top bar does not have sufficient space for the labels of the workspace tabs, the tabs show only their icons. A tooltip shows the name of each tab. A window is 720 by 480 pixels or larger.
- **Reason:** The window buttons must always be visible. Each workspace stays one click away.
- **Other options:** Tabs that scroll. A larger minimum width, for example 1100 pixels.

## D123. Loro text documents with byte positions

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** The `presswork-sync` crate uses the `loro` crate, version 1. Each text file is one Loro document with one text container, `text`. Local edits go into the document with `UTF-8` byte positions, the same unit as the text model. Remote changes come out of the document as a change set for the text model, with one edit for each changed area. Each loaded document gets a new random peer ID.
- **Reason:** D3 selected Loro. Byte positions need no conversion. A change set with exact edits keeps the cursors and the undo history of the user correct.
- **Other options:** A comparison of the full text after each import, which is simple but moves the cursor of the user too much. Unicode scalar positions with a conversion.

## D124. MessagePack messages with rmp-serde

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** The `presswork-api` crate defines the live messages as serde types. The rmp-serde crate encodes them as MessagePack maps with field names. Loro updates and version vectors are MessagePack binary values.
- **Reason:** Field names let a newer peer add optional fields without a break. Binary values keep the Loro updates compact (D14).
- **Other options:** MessagePack arrays without field names, which are smaller but break when a field changes. Concise Binary Object Representation (CBOR).

## D125. Append-only storage of document updates

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** The server stores each accepted Loro update as one row of the `document_updates` table, with its author and its time. Milestone 1 does not compact the updates. For each open document, the server keeps a Loro document in memory. It loads the document from the rows when a client first subscribes.
- **Reason:** This is the simplest correct storage. Each change keeps its author for the history slider. Compaction into snapshots comes later (refer to Document storage in [Server](server.md)).
- **Other options:** One snapshot for each document, which loses the record of each change. A new snapshot after each change.

## D126. Documents of a project in milestone 1

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** A project has text documents. Each document has an ID and a path in the project, for example `main.typ`. A path is unique in its project. All members of the organization can make, read, and edit the documents of its projects.
- **Reason:** This is sufficient for one shared file (roadmap step 11). The file tree document of [Collaboration](collaboration.md) comes later, with the permissions for each file.
- **Other options:** The file tree document now. Only administrators make documents.

## D127. One server process for live sync in milestone 1

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** The server sends each update to the other subscribers through channels in its process. Milestone 1 supports one server process. PostgreSQL `LISTEN` and `NOTIFY` for more than one process come later (refer to Events in [Server](server.md)).
- **Reason:** This is simple and fast for the first releases. The database stays the only durable state, so a later release can add more processes without a data migration.
- **Other options:** `LISTEN` and `NOTIFY` now.

## D128. The session token in the Hello message

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** The client opens the WebSocket without credentials. Its first message, `Hello`, contains the session token. The server closes the connection if the first message is not a valid `Hello` in 10 seconds.
- **Reason:** A token in a URL can go into the logs of proxies. Browsers cannot set the `Authorization` header for a WebSocket, and the web portal comes later.
- **Other options:** The `Authorization` header. A token in the query string.

## D129. tokio-tungstenite for the WebSocket client

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** The `presswork-client` crate uses tokio-tungstenite 0.29, the version that axum uses. TLS uses rustls with the aws-lc-rs provider and the certificate verifier of the operating system, as reqwest does in the toolchain manager.
- **Reason:** The dependency tree has one WebSocket implementation. All connections of the desktop application use the same TLS behavior.
- **Other options:** tokio-websockets. fastwebsockets.

## D130. Connect to a server from the Presswork menu

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** The Presswork menu has the item **Connect to a server…**. A dialog asks for the server address, the email address, and the password. After the sign-in, the dialog shows the projects of the organizations of the user, with their documents. Select a document to edit it live in the Write workspace.
- **Reason:** This is the shortest path for the thin slice (roadmap step 14). The home dashboard of milestone 2 gives the main entry point.
- **Other options:** A server panel at the side of the window. The home dashboard now.

## D131. The session token stays in memory until a credential store is selected

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** The desktop application keeps the session token in memory only. After a restart, the user signs in again. The token goes into the credential store of the operating system when the project owner selects a crate for the credential store.
- **Reason:** The crate for the credential store is a supply chain decision for the project owner. A token in a normal file is not safe.
- **Other options:** The `keyring` crate now. A file in the data folder.

## D132. A server document takes the place of the local text in the editor

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** When the user opens a server document, the editor and the preview show it instead of the local project or the scratch text. The preview compiles the document as one file. Each change set of the editor goes to the server at once. The status bar shows the path of the document and the state of the connection: connecting, live, or offline.
- **Reason:** Milestone 1 has one editor. Panes with more than one file, and server projects with more than one file, come in milestone 2.
- **Other options:** A second window for server documents.

## D133. One chat channel for each organization in milestone 1

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** Each organization has one chat channel. All members can read and write its messages. A message has plain text of 1 to 4000 characters, an author, and a time. The server stores the messages in PostgreSQL.
- **Reason:** This is the thin slice of roadmap step 13. Channels, direct messages, replies, and files come in milestone 3.
- **Other options:** One channel for each project. Markdown messages now.

## D134. Chat on the live WebSocket

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** The client sends `Join` with an organization ID on the live WebSocket. The server answers `Joined` with the last 100 messages. The client sends `Say` with the text and an ID. The server stores the message and sends `Said` with the stored message to all clients that joined, also to the author. The desktop application shares one live connection between the open document and the chat.
- **Reason:** One connection carries all live data (D14). `Said` to the author confirms the store, as `Ack` does for document updates.
- **Other options:** A second WebSocket for the chat. HTTP requests for new messages at intervals.

## D135. Tasks of the server project in the Plan workspace

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** When a server document is open, the Plan workspace shows the tasks of its project as a list. Each row has the title, the state, and the due date. A check box sets a task to done, or back to open. A field at the top adds a task with a title. The list loads again each time the user selects the Plan workspace.
- **Reason:** Roadmap step 14 asks to complete tasks in the desktop application. The board, the timeline, and the calendar come in milestone 5.
- **Other options:** A Tasks panel at the bottom of the window. Live task events through the WebSocket now.

## D136. A small library in milestone 1

- **Status:** Accepted, 2026-11-16. Partially replaced by D146 and D147. **Origin:** Default.
- **Decision:** In milestone 1, the library of an organization keeps works. Each work has one edition and one PDF file. To add a work, a member types the title, the creators, the year, and the citation key. Then the member uploads the PDF file. The edition is the standard edition of the work for all purposes. Page maps, more editions, purposes, scopes, annotations, and research notes come in milestone 4.
- **Reason:** This is the thin slice of roadmap step 12. The tables follow D27 from the start. So milestone 4 adds editions and does not change the data.
- **Other options:** A flat list of references in milestone 1. All forms for works and editions now.

## D137. Library files in a local folder in milestone 1

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** The setting `data` gives a folder for the server. The server keeps the library files as blobs in its `blobs` folder, through the `object_store` crate (D23). The name of a blob is `library/<file ID>.pdf`. The database keeps the size and the SHA-256 digest of each file. The limit for one file is 64 MiB.
- **Reason:** A local folder is sufficient for small servers. S3-compatible services come with the operations work of milestone 3.
- **Other options:** S3 now. Blobs in PostgreSQL.

## D138. The text of library files from the text layer

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** After an upload, the server reads the text layer of each page with hayro, the PDF library that Typst uses. The server keeps the text of each page in PostgreSQL and adds it to the search index. A page without a text layer has no text until OCR is available. The OCR engine (D29) comes after the project owner approves the installation of OCRmyPDF and Tesseract.
- **Reason:** Most PDF files already have a text layer. hayro is already in the dependency tree. OCRmyPDF and Tesseract are downloads outside crates.io.
- **Other options:** OCR on all pages. A different PDF crate, for example `lopdf`.

## D139. A search index that the server can make again

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** The server keeps a Tantivy index (D31) of the library pages in the `index` folder of its `data` folder. Each entry has the organization, the work, the page number, and the text. If the index is empty when the server starts, the server makes the index again from PostgreSQL. A search returns the work, the page number, and the text around each match. The Tantivy build has no zstd compression and no stemmer.
- **Reason:** PostgreSQL is the only source of the data. So a lost index is not a loss of data. zstd adds C code to the build.
- **Other options:** The full-text search of PostgreSQL in milestone 1. An index that is the only copy of the text.

## D140. Upload in two requests

- **Status:** Accepted, 2026-11-16. Partially replaced by D143. **Origin:** Default.
- **Decision:** The client sends the data of a new work as JSON: `POST /api/v1/organizations/{id}/works`. Then it sends the PDF file as the body of a second request: `PUT /api/v1/works/{id}/file`. The second request returns when the server has read the text of all pages.
- **Reason:** The API stays JSON for data, and the server needs no multipart parser. The text is ready for search when the upload is complete.
- **Other options:** One multipart request. A background job for the text, with a state that the client gets at intervals.

## D141. Citations from the Research workspace

- **Status:** Accepted, 2026-11-16. **Origin:** Default.
- **Decision:** When a server document is open, the Research workspace shows the library of its organization. It has the works, an **Add PDF…** button, and a search field. Each search result has a **Cite** button. **Cite** opens the Write workspace and puts `@key[p. N]` at the cursor. The letter N is the page in the PDF file, because page maps come in milestone 4. If the document has no `#bibliography`, Presswork adds `#bibliography("library.yml")` at the end. The desktop application makes `library.yml` in the Hayagriva format from the works of the library. It gives the file to the Typst engine as a file next to the document.
- **Reason:** A citation compiles at once after one click. The format follows "Citations in Typst" in [Library](library.md).
- **Other options:** The user types the bibliography call. A `library.yml` document on the server.

## D142. A job queue in PostgreSQL

- **Status:** Accepted, 2026-11-16. **Origin:** Project owner.
- **Decision:** The server keeps background jobs in the `jobs` table. A job has a kind, a subject (the ID of an object), and a state. It also has a count of attempts, and a time from which it can run. Two worker tasks in the server process take jobs with `FOR UPDATE SKIP LOCKED`. A worker holds a job for 10 minutes. If the worker stops, a different worker takes the job after that time. A new job wakes the workers at once. The workers also look for jobs every 5 seconds.
- **Reason:** This follows the routine engine in [Server](server.md). The jobs stay in the database when the server stops. Separate worker processes can come with OCR and exports.
- **Other options:** A separate `presswork-server worker` command. Jobs in memory only.

## D143. Upload with a quick check, then a job for the text

- **Status:** Accepted, 2026-11-16. **Origin:** Project owner.
- **Decision:** `PUT /api/v1/works/{id}/file` opens the PDF file and counts its pages. If the file is not a PDF file or is encrypted, the server refuses it at once. Otherwise the server keeps the file with the state `reading`, adds a job, and answers 202 with the work. The job reads the text of the pages, keeps it, adds it to the search index, and sets the state `ready`. This replaces the part of D140 where the request waits for the text.
- **Reason:** A large file does not hold the request. A wrong file still gets a message at once.
- **Other options:** All checks in the job, so that a wrong file shows the state `failed` some seconds later.

## D144. Three attempts for a job

- **Status:** Accepted, 2026-11-16. **Origin:** Project owner.
- **Decision:** A job has 3 attempts. After a temporary error, for example a stopped database, the job runs again after 10 seconds, and then after 1 minute. A file that Presswork cannot read fails at once. A failed file has the state `failed` and a reason that the list of works shows.
- **Reason:** A short stop of the database does not leave a file without text.
- **Other options:** One attempt.

## D145. WorkChanged on the live WebSocket

- **Status:** Accepted, 2026-11-16. **Origin:** Project owner.
- **Decision:** When the state of a library file changes, the server sends `WorkChanged` with the work to all clients that joined the organization (D134). The desktop application updates its list of works at once. The protocol version becomes 2.
- **Reason:** One connection carries all live data (D14). The desktop does not have to ask again.
- **Other options:** The desktop gets the list every 3 seconds. The list changes only when the user opens the Research workspace again.

## D146. More than one edition with one standard edition

- **Status:** Accepted, 2026-11-16. **Origin:** Project owner.
- **Decision:** A work can have one or more editions. An edition has a year, a publisher, a language, translators, and its own PDF file. One edition of each work is the standard edition of the organization. The bibliography and **Cite** use the standard edition. The first edition of a work is its standard edition until a member selects a different one. Purposes, and the scopes of collections and publications (D28), come later. This replaces the part of D136 with one edition for each work.
- **Reason:** Teams have translations and reprints of one work now. The organization is the only scope that exists in milestone 1.
- **Other options:** Standard editions with purposes and scopes now (D28). Page maps only, with one edition for each work.

## D147. Page maps from the page labels of the PDF file

- **Status:** Accepted, 2026-11-16. **Origin:** Project owner.
- **Decision:** When the server reads a file, it also reads the page labels of the PDF file, for example `xii` or `412`. It keeps them as the page map of the edition. A member can correct the numbers of consecutive pages, for example "PDF page 15 is printed page 1", with Arabic or Roman numbers. Search results and **Cite** use the printed page numbers. A page without a label uses its PDF page number.
- **Reason:** Most PDF files from publishers contain page labels. A correction repairs the files that do not.
- **Other options:** A page map by hand only. Page numbers from OCR of the headers and footers.

## D148. Limits for sign-in attempts

- **Status:** Accepted, 2026-11-16. **Origin:** Project owner.
- **Decision:** After 5 failed sign-ins for one email address in 15 minutes, the server refuses sign-ins for that address for 15 minutes. One client address can make 20 failed sign-ins in 15 minutes. A refused sign-in gets the status 429 and the time to wait. The server keeps the counts in memory, because milestone 1 has one server process (D127). The client address is the address of the connection. Behind a reverse proxy, the setting `trust_forwarded` makes the server use the last address in the `X-Forwarded-For` header.
- **Reason:** This stops password guessing on one account and from one address. A wrong password of the real user does not lock the account for a long time.
- **Other options:** The counts in PostgreSQL for more than one server process. A delay that doubles after each failed sign-in.

## D149. Personal access tokens

- **Status:** Accepted, 2026-11-16. **Origin:** Project owner.
- **Decision:** A user can make personal access tokens for scripts and CI. A token has a name and an optional expiry date, and it has the rights of the user. The server shows the token one time and keeps only its SHA-256 hash, as for sessions. The user can list and revoke the tokens. A token starts with `pwt_`, so that secret scanners can find it. The API comes first, and a screen in the desktop application comes later.
- **Reason:** Scripts must not use a password or a session of the desktop application. A hash in the database is not useful to a thief.
- **Other options:** Tokens with scopes. No tokens in milestone 1.

## D150. Details of the sign-in limits

- **Status:** Accepted, 2026-11-17. **Origin:** Default.
- **Decision:** The sign-in limits of D148 also count the sign-ins that are in progress. All IPv6 addresses of one /64 network count as one client address. The server keeps the count of an email address as a SHA-256 hash of the email address in lowercase. Each table keeps 100,000 counts or fewer. When a table is full of current counts, a new email address or client address has no count until old counts expire. A correct sign-in removes the failed sign-ins of its email address, but not of its client address.
- **Reason:** Without the count of the sign-ins in progress, requests at the same time can go past the limit. Each one uses much memory for Argon2. One IPv6 user frequently has a full /64 network. The hash and the maximum size keep the memory small when a client sends a large number of long or different email addresses. An attacker who knows one password must not be able to remove the count of a client address.
- **Other options:** A lock while a sign-in for the same email address is in progress. A full table that refuses all new sign-ins, so that an attacker can stop all sign-ins.

## D151. Details of personal access tokens

- **Status:** Accepted, 2026-11-17. **Origin:** Default.
- **Decision:** Only a session can make a personal access token (D149). A request with a token can use all other operations of the user, also the list and the revocation of tokens. A new password revokes all tokens of the user, as it ends all sessions. A user can have 100 tokens or fewer. A token name has 1 to 100 characters without control characters. An expiry time must be in the future. The server records the time of the last use of a token, with a precision of one minute.
- **Reason:** A stolen token must not make new tokens that stay after the user revokes the stolen token. A password reset is the response to a stolen account. Milestone 1 does not send an email when a token is made, so the user possibly does not see a token of an attacker. The maximum count stops a script that makes tokens in a loop.
- **Other options:** A new password that keeps the tokens, so that CI continues to operate. Tokens that can make tokens. No maximum count.

## D152. OCR on the server for the pages without a text layer

- **Status:** Accepted, 2026-11-17. **Origin:** Project owner.
- **Decision:** After the job reads the text layer of a file, a second job runs OCRmyPDF with Tesseract (D29). It runs on the pages without a text layer (`--skip-text`). The file has the state `recognizing` until OCR ends. The server keeps the copy with the new text layer next to the original file. The original file does not change. If OCR fails, or if the server has no OCR engine, the file gets the state `ready`. Then the pages without a text layer have no text.
- **Reason:** Library files are often scans. A text layer from the publisher is usually better than OCR, so OCR does not replace it.
- **Other options:** OCR only when a member starts it. OCR of all pages again with `--redo-ocr`.

## D153. The OCR language from the edition

- **Status:** Accepted, 2026-11-17. **Origin:** Project owner.
- **Decision:** The server changes the language of the edition, for example `de` or `de-AT`, into the Tesseract language, for example `deu`. If the server has no Tesseract data for that language, OCR uses the languages of the setting `ocr_languages`. The default is `eng`.
- **Reason:** The language data has a large effect on the accuracy of OCR, and each edition already has its language.
- **Other options:** One server setting for all files. The language of the edition together with English.

## D154. The ocrs engine without a desktop screen in milestone 1

- **Status:** Accepted, 2026-11-17. **Origin:** Project owner.
- **Decision:** The `presswork-ocr` crate contains the ocrs engine (D29) behind the `OcrEngine` trait, in the cargo feature `ocrs`. The server does not compile it. The two model files of ocrs have fixed SHA-256 digests. Local libraries (milestone 4) and the command-line tool (milestone 2) use the engine later. At the first use, after the user approves, the desktop application downloads the models from the ocrs model host. It checks the digests and keeps the models in its data folder, as for Typst toolchains.
- **Reason:** The engine and its tests are ready for local libraries. Milestone 1 gets no new screens before its release.
- **Other options:** OCR on the desktop before the upload. The command-line tool now. The models in the installers. A copy of the models in the releases of Presswork.

## D155. The real OCR engines in tests

- **Status:** Accepted, 2026-11-17. **Origin:** Project owner.
- **Decision:** The OCR tests use the real engines. They run only when the variables `PRESSWORK_TEST_OCRMYPDF` and `PRESSWORK_TEST_OCRS_MODELS` are set, as the database tests do (D105). The CI job "OCR tests" installs OCRmyPDF and the English Tesseract data from the Ubuntu 24.04 archive. It also downloads the ocrs models, checks their digests, and keeps them in the CI cache. On the computer of the project owner, scoop installs Tesseract and Ghostscript, and pip installs OCRmyPDF in a virtual environment.
- **Reason:** A fake engine cannot find the problems of the real tools. Without the tools, all other tests still run.
- **Other options:** The real engines only in CI. A fake engine only.

## D156. Details of OCR on the server

- **Status:** Accepted, 2026-11-17. **Origin:** Default.
- **Decision:** OCRmyPDF runs with `--output-type pdf` and `--optimize 0`, so that the copy keeps the images and the structure of the original file. Each run has a time limit of one hour. A worker extends the lease of its job (D142) while the job runs, so that a long OCR job does not start two times. Each run uses the processors of the server divided by the number of workers. A problem of the file, for example an encrypted or signed file, stops OCR at once. Other problems get three attempts (D144). After OCR fails, the file shows the problem, and its pages keep the text of the text layer. A member can correct the page map while OCR runs. `tesseract` must be on the `PATH` of the server. The setting `ocrmypdf` gives the OCRmyPDF program, and an empty value turns OCR off.
- **Reason:** A library file is a reference copy, so OCR must not change its images. A scan of some hundreds of pages can take more than the lease of ten minutes.
- **Other options:** PDF/A output. Optimized images. A time limit for each page only.

## D157. Installers from the standard tool of each platform

- **Status:** Accepted, 2026-11-17. **Origin:** Project owner.
- **Decision:** Scripts in `.github/scripts` and templates in `packaging` make the installers with the standard tool of each platform. WiX 6 makes the Windows Installer (MSI) files for x64 and Arm64. `hdiutil` makes the disk image (DMG) files. `dpkg-deb` and `rpmbuild` make the Debian package (DEB) and Red Hat package (RPM) files. `appimagetool` makes the AppImage files. This decision replaces the `cargo-packager` part of D25.
- **Reason:** `cargo-packager` 0.11.8 uses version 3.11 of WiX, which cannot make Arm64 MSI files. WiX 3 got its last security correction in 2025-02. `cargo-packager` makes no RPM packages, and it downloads the AppImage tools without a check of their digests.
- **Other options:** `cargo-packager` without changes, with only a compressed archive (ZIP) for Windows on Arm and no RPM packages. `cargo-packager` with pinned tools in its cache folder, and `cargo-generate-rpm` for the RPM packages.

## D158. Downloads of the installer tools in CI

- **Status:** Accepted, 2026-11-17. **Origin:** Project owner.
- **Decision:** Only CI downloads the installer tools. WiX 6.0.2 and its UI extension come from NuGet. The script compares each package with the SHA-512 digest that NuGet publishes. `appimagetool` 1.9.1 and the AppImage runtime 20251108 come from their GitHub releases. The script compares each file with the SHA-256 digest that GitHub shows for the release file. `rpmbuild` comes from the Ubuntu archive. A file with a different digest stops the build.
- **Reason:** The tools run in the release workflow, so a changed tool could change the packages. WiX 6 asks projects that earn money with WiX to pay its Open Source Maintenance Fee. WiX 7 makes this a condition of use.
- **Other options:** No AppImage files. Nullsoft Scriptable Install System (NSIS) installers in place of MSI files, with NSIS 3.10 from the Windows images of the runners.

## D159. An MSI installation for all users

- **Status:** Accepted, 2026-11-17. **Origin:** Project owner.
- **Decision:** The MSI file installs Presswork for all users of the computer, in the `Program Files` folder. The installation asks for administrator rights.
- **Reason:** This is the usual scope of MSI files. Administrators can deploy the MSI file to all computers of an organization.
- **Other options:** An installation for the current user in `AppData\Local\Programs`, without administrator rights.

## D160. The pilcrow icon

- **Status:** Accepted, 2026-11-17. **Origin:** Project owner.
- **Decision:** The application icon is a white pilcrow on a blue tile, #3871E1. Before 2026-12-21, it was a claret pilcrow on a paper tile. The source is `crates/presswork/icons/presswork.svg`. The pilcrow is optically centered. It is 20 units right of the geometric center and 28 units below it. The ignored test `render_icons` writes the PNG, Windows icon (ICO), and Apple icon image (ICNS) files from the SVG file. A test compares these files with new renders.
- **Reason:** The pilcrow is a known sign of typesetting. The blue is the accent color of the Islands color scheme (D275).
- **Other options:** A slab-serif P on a claret tile. A page with a claret drop cap and lines of text.

## D161. Details of the installers

- **Status:** Accepted, 2026-11-17. **Origin:** Default.
- **Decision:**
  - The application ID is `io.github.getpresswork.Presswork`. It is the name of the desktop file on Linux and the bundle identifier on macOS. It is also the Wayland application ID and the X11 class of the windows. It agrees with the data folders of the application.
  - The MSI file shows the Apache License in the WixUI_Minimal dialogs. It has a fixed upgrade code. An installation of the same version replaces the earlier one, because nightly builds have the version of the next release. A Start menu shortcut opens Presswork.
  - The macOS app has an ad hoc signature. The DMG file has a link to the Applications folder. The macOS icon is smaller than the other icons, as the macOS icon grid specifies (824 of 1024 pixels).
  - `dpkg-shlibdeps` finds the dependencies of the DEB package. The RPM package has no debug package. The AppImage file has no AppStream data.
  - The windows show the 64-pixel icon. The Windows program file has no icon resource yet.
  - The build workflow checks each package on the runner that made it. It installs and removes the MSI file and the DEB package, and opens the DMG file. It lists the files of the RPM package and extracts the AppImage file.
- **Reason:** These are the usual settings of the platforms. The checks find a broken package before a release.
- **Other options:** A Developer ID signature, which needs a certificate (D25). AppStream data, which needs a review of its text.

## D162. A container image and an archive for the server

- **Status:** Accepted, 2026-11-17. **Origin:** Project owner.
- **Decision:** The server has a container image and an archive for Linux on x86_64 and aarch64. The image uses Ubuntu 24.04 at a fixed digest, with OCRmyPDF and Tesseract from the Ubuntu archive. The archive contains the program, an example settings file, a systemd unit, and the Docker Compose file. Dependabot opens update requests for the base image and for the PostgreSQL image of the Compose file.
- **Reason:** The CI jobs that build the server and test OCR use Ubuntu 24.04 (D155). So the image has the same glibc and the same versions of OCRmyPDF, Tesseract, and Ghostscript as the tests.
- **Other options:** Debian 13 slim, with a newer OCRmyPDF than the version that CI tests. A distroless image without OCR.

## D163. Server images in GitHub Container Registry (GHCR)

- **Status:** Accepted, 2026-11-17. **Origin:** Project owner.
- **Decision:** The release workflow and the nightly workflow publish the image `ghcr.io/getpresswork/presswork-server`. A release gets the tags of its version, of its minor version, and `latest`, for example `0.1.0`, `0.1`, and `latest`. A prerelease version gets only its version tag. The nightly workflow uses the tag `nightly`. Each Linux runner of the build workflow builds and checks the image of its architecture, and pushes it with the architecture in the tag. Then a job joins the two images into one image for the two platforms.
- **Reason:** GHCR is with the repository and the releases, and the workflow token can push to it. So no new secret is necessary. The native runners need no emulation, and the published images are the images that the checks used.
- **Other options:** GHCR with images only for releases. Docker Hub too, which needs an account and a token as a repository secret.

## D164. Only English OCR data in the server image

- **Status:** Accepted, 2026-11-17. **Origin:** Project owner.
- **Decision:** The server image contains the Tesseract data only for English. For more languages, an administrator makes an image from the Presswork image. The deployment section of the server chapter shows an example for German.
- **Reason:** This keeps the image small. A library uses only some languages.
- **Other options:** Eight common languages, which add about 100 MB. All languages from `tesseract-ocr-all`, which make the image much larger.

## D165. Downloads for the server image in CI

- **Status:** Accepted, 2026-11-17. **Origin:** Project owner.
- **Decision:** Only CI downloads the images and the packages for the server image. The Dockerfile gets Ubuntu 24.04 by its digest. apt gets OCRmyPDF and the English Tesseract data from the Ubuntu archive, and checks the signatures of the archive. The check of the image starts PostgreSQL 17 at the digest of the CI database tests. The computer of the project owner downloads nothing for the image.
- **Reason:** The image goes into the releases. So its sources must be fixed and checked, as the sources of the installer tools are (D158).
- **Other options:** The same downloads also on the computer of the project owner, to test the image with Docker Desktop.

## D166. Details of the server packages

- **Status:** Accepted, 2026-11-17. **Origin:** Default.
- **Decision:**
  - The image starts `presswork-server serve` as the user `presswork`, with the user ID and the group ID 10001. In the container, the server listens on port 8080 on all addresses, and keeps its data in the volume `/var/lib/presswork`.
  - The server stops on `SIGTERM` as it does on Ctrl+C. Without this, the server is the first process of the container and ignores `SIGTERM`, and `docker stop` kills it after 10 seconds.
  - The Compose file gets the database password from the file `.env`. It publishes the port of the server only on `127.0.0.1` of the host, for a reverse proxy. Its default image has the tag `latest`.
  - The systemd unit starts the server as the user `presswork`. The system folders are read-only for the server, and it has a private temporary folder. systemd makes the data folder.
  - The build workflow checks the archive and the image on the runner that made them. The image check starts the image with PostgreSQL through the Compose file.
  - The build workflow builds all Linux packages on Ubuntu 24.04. It does not use `ubuntu-latest`. A program that is built on a newer system needs a newer glibc. For example, the x86_64 server from `ubuntu-latest` needed glibc 2.43 and did not start in the image.
- **Reason:** These are the usual settings of container images and systemd services. The checks find a broken image before a release.
- **Other options:** The port of the server on all addresses of the host. A Compose file with a reverse proxy and TLS.

## D167. A process group for each OCR run

- **Status:** Accepted, 2026-11-18. **Origin:** Default.
- **Decision:** On Linux and macOS, the server starts OCRmyPDF in a new process group. At the time limit (D156), it stops all processes of the group with `SIGKILL`. A `kill` command of `sh` sends the signal, because the workspace forbids `unsafe` code. On Windows, the server stops only the OCRmyPDF process. In a terminal, Ctrl+C stops the server, but an OCR run that has started continues until it ends. A container or a systemd service stops all processes of the server.
- **Reason:** OCRmyPDF starts worker processes, and the workers start Tesseract and Ghostscript. Before this decision, only the OCRmyPDF process stopped at the time limit. The other processes continued with a hostile file and used the processors of the server.
- **Other options:** A list of the child processes from `/proc`, which is only for Linux. The `rustix` crate for the signal, which is a new direct dependency.

## D168. Dependabot updates only the digests of the server images

- **Status:** Accepted, 2026-11-18. **Origin:** Default.
- **Decision:** Dependabot opens update requests for new digests of `ubuntu:24.04` in the Dockerfile and of `postgres:17-alpine` in the Compose file. It ignores new Ubuntu releases and new major versions of PostgreSQL.
- **Reason:** The image uses the Ubuntu release of the CI jobs (D162). A new major version of PostgreSQL cannot open the data folder of the previous version. So a change of the Compose file to a new major version needs a migration procedure first.
- **Other options:** All version updates, with a review of each request.

## D169. typst-ide for the editor functions of the embedded engine

- **Status:** Accepted, 2026-11-18. **Origin:** Project owner.
- **Decision:** The embedded engine uses the `typst-ide` crate of the Typst project for the jumps between source and pages, completion, tooltips, and go to definition. It has the same version as the other Typst crates. Each compilation keeps a copy of the world and of the document. The editor functions use this copy. So they do not wait for a compilation that runs.
- **Reason:** The Typst web app and the Typst language servers use the same code. All dependencies of `typst-ide` are already in the workspace through the other Typst crates, so it adds only one crate.
- **Other options:** Code of the project for each function, on the syntax tree and the document.

## D170. A click on a web link in the preview goes to the source

- **Status:** Accepted, 2026-11-18. **Origin:** Project owner.
- **Decision:** A click on the text of a web link in the preview moves the cursor to that text. A click on other text does the same. A click on a link to a label or to a position scrolls the preview to the target of the link.
- **Reason:** The preview is a proof. A click on its text always goes to the source.
- **Other options:** Open the address in the browser of the system. Show the address in a note.

## D171. Details of the jumps between source and pages

- **Status:** Accepted, 2026-11-19. **Origin:** Default.
- **Decision:**
  - The preview follows the cursor only when the cursor moves and the text does not change.
  - The mark is a ring in the accent color with a see-through fill, so that the marked characters stay readable. It shows for 1.5 seconds.
  - The preview scrolls only when the position is not in the middle two thirds of the visible part. Then the position goes to one third of the height.
  - After a jump to the source, the editor gets the keyboard focus, and the preview marks the new cursor position.
  - A click on text of another file shows a note with the name of the file, because the editor shows only the main file.
  - The jumps use the positions of the last compilation that gave pages, also when the text changed after it. The cursor goes to the nearest valid position.
- **Reason:** The preview does not move while you type, and a short mark does not hide the text. A jump that is some characters wrong is more useful than no jump while the text has an error.
- **Other options:** Follow the cursor also while you type. A mark that stays until the next move. No jumps while the text is different from the compilation.

## D172. Details of tooltips and completion

- **Status:** Accepted, 2026-11-20. **Origin:** Default.
- **Decision:**
  - A tooltip shows after the mouse pointer stays on a glyph for 500 ms. It closes when the pointer moves, at a key, at a click, and at a turn of the mouse wheel.
  - After each typed character, the editor asks for the completions at the cursor. `typst-ide` gives completions only where they apply, for example after `#`. Ctrl+Space asks also in text, on all platforms. A list that Ctrl+Space opened stays open while you type.
  - The list shows the items that start with the typed text, without a difference between capital and small letters. It shows eight rows. A box below the list gives the description of the selected item.
  - The editor anchors the list at the start of the typed text. So the list does not move while you type.
  - Tooltips and completions run on a separate thread. A result that comes after the text or the cursor changed is not used.
  - They use the result of the compilation that gave the shown pages, because its document gives the labels. If there are no pages, they use the last compilation.
- **Reason:** These are the usual settings of code editors. A thread keeps typing fast, because a completion can compile the document again.
- **Other options:** A fuzzy match of the typed text. A delay of one second for tooltips. Completions only on request.

## D173. Details of go to definition

- **Status:** Accepted, 2026-11-20. **Origin:** Default.
- **Decision:**
  - F12 and Ctrl+click ask for the definition of the item. On macOS, Cmd+click replaces Ctrl+click.
  - The engine examines the character after the cursor, and then the character before it. So the cursor at the end of a name also finds its definition.
  - A definition in the main file selects its name. A definition in another file or in the Typst library shows a note.
  - The request runs on the separate thread of the editor functions (D172).
- **Reason:** These are the usual keys of code editors. The editor shows only the main file, so a note is the only possible answer for other files.
- **Other options:** Open the documentation of library items on the Typst website. Alt+click in place of Ctrl+click.

## D174. Labels in the completion of references

- **Status:** Accepted, 2026-11-20. **Origin:** Project owner.
- **Decision:** The engine gives all labels of the document with the kind, the text, and the page of their elements. The completion list uses them. After `@`, the description of each label gives the kind of the element, its page, and its text. An example is "Figure, page 4: A cat". The page is the printed page number if the page has a numbering pattern. Otherwise, it is the position of the page in the document.
- **Reason:** A reference must go to the correct element. The kind and the page help you to select the correct label. F12 on a reference already goes to the element (D173).
- **Other options:** Also list the labeled figures, tables, and equations in the outline, below their headings. A separate list of all labels with a filter, which puts a reference at the cursor.

## D175. Details of the outline

- **Status:** Accepted, 2026-11-20. **Origin:** Default.
- **Decision:**
  - The outline panel is at the left of the editor, as in the layout of the Write workspace. It is open by default and 260 pixels wide. The **Outline** button in the status bar opens or closes it.
  - The outline shows all headings of the last compilation that gave pages. This includes the headings of other files and the headings that are not in the table of contents (`outlined: false`).
  - Each heading shows its number, text, and page (D174). The indent of each level is 12 pixels.
  - The heading that contains the cursor has the accent color.
  - A click on a heading moves the cursor to the start of the heading and gives the keyboard focus to the editor. It also marks the heading in the preview. For a heading in another file, the preview shows the heading, and a note gives the name of the file.
  - With the managed toolchain, the outline shows a note, because it needs the document model.
- **Reason:** The outline shows the structure of the document as the reader sees it, also when code or other files make the headings. The page numbers help typesetters to find the pages.
- **Other options:** Only the headings of the table of contents. The headings of the source text of the main file, without page numbers. A panel that is closed by default.

## D176. The regex crate for find and replace

- **Status:** Accepted, 2026-11-20. **Origin:** Project owner.
- **Decision:** The search of the editor uses the `regex` crate, also for plain text. The search escapes the signs of plain text. The text model (`presswork-text`) contains the search, so that it does not need iced.
- **Reason:** Typst already uses `regex` with the same features, so the build does not change. One engine gives the same rules for case, words, and lines in all modes.
- **Other options:** A search of the project for plain text, and `regex` only for patterns. The `fancy-regex` crate, which also has look-around but can be slow.

## D177. Details of find and replace

- **Status:** Accepted, 2026-11-20. **Origin:** Default.
- **Decision:**
  - Ctrl+F opens the find bar above the editor, and Ctrl+H opens it with the replace row. On macOS, Cmd+F and Cmd+Option+F, because Cmd+H hides the application. Selected text on one line becomes the query.
  - The search ignores the case by default. **Whole word** accepts a result only if the characters before and after it are not letters, digits, or `_`. A regular expression matches `^` and `$` at each line. A pattern that matches no characters gives no results.
  - All results have the find color as background, below the selection. The selected result has the selection color. The bar shows "2 of 8", or "8 results" if the selection is not a result.
  - While you type the query, the editor selects the first result at or after the start of the selection. Enter and F3 go to the next result, and Shift+Enter and Shift+F3 to the previous result. The search goes around at the end.
  - **Replace** changes the selected result and selects the next result. If the selection is not a result, it only goes to the next result. **Replace all** is one undo step. In pattern mode, `$1` and `${name}` give the groups.
  - The search runs again after each change of the text or of the query. Escape closes the bar and focuses the editor.
- **Reason:** These are the usual keys and functions of code editors and word processors.
- **Other options:** Find in all files of the project. A search only in the selected text. A list of all results in a panel.

## D178. Details of more cursors

- **Status:** Accepted, 2026-11-20. **Origin:** Default.
- **Decision:**
  - Alt+click adds a cursor, and Alt+click on a cursor removes it. The last cursor stays. On macOS, Option+click.
  - Ctrl+Alt+Up and Ctrl+Alt+Down add a cursor above the first cursor or below the last cursor. The new cursor is at the same character column of the text line. On macOS, Cmd+Option+Up and Cmd+Option+Down.
  - Ctrl+D (Cmd+D on macOS) from a cursor selects the word, and then adds the next place of the same full word. From another selection, it adds the next place of the same text, also inside longer words. Ctrl+Shift+L selects all places. The search uses the case of the text, goes around at the end, and skips the places that are already selected.
  - The cursor that you added last is the primary cursor. Escape keeps only the primary cursor.
  - With two or more cursors, Up and Down move each cursor by one row, and each cursor keeps its own column.
  - A paste with one line for each cursor gives each cursor one line.
  - Completion, the find bar, and go to definition use the primary cursor.
- **Reason:** These are the keys of Visual Studio Code, which a large number of Typst writers use. Text lines and character columns do not change when the width of the editor changes.
- **Other options:** Alt+drag for a column of cursors. Shift+Alt+Up and Shift+Alt+Down on Linux, where some desktops use Ctrl+Alt+Up and Ctrl+Alt+Down. Find text without a difference between capital and small letters.

## D179. Details of folding

- **Status:** Accepted, 2026-11-20. **Origin:** Default.
- **Decision:**
  - A heading at the top level of the document folds until the next heading with the same depth or a smaller depth. Blank lines at the end of the part stay visible.
  - Code blocks, content blocks, arguments, parameters, arrays, and dictionaries can fold. Expressions in parentheses, raw blocks, equations, and block comments can also fold. Each of them must have three or more lines, and the lines between its first line and its last line fold. So the closing bracket stays visible.
  - If more parts start on one line, the longest part folds.
  - The arrows are between the line numbers and the text. A folded line always shows its arrow. The other arrows show only while the mouse pointer is over the line numbers. A box with three dots after a folded line also unfolds it.
  - Ctrl+Shift+[ folds the smallest part around the cursor that is not folded. Ctrl+Shift+] unfolds the fold of the cursor line. On macOS, Cmd+Option+[ and Cmd+Option+].
  - A fold that hides the cursor moves the cursor to the end of the folded line. The arrow keys go over a fold. Other moves into a fold, for example from the find bar, unfold it.
  - Folds move with all changes of the text. A change that removes the folded text also removes the fold. Presswork does not save the folds.
- **Reason:** These are the parts and the keys of Visual Studio Code. The outline already gives the structure of the document, so folding is for the work on one part.
- **Other options:** Commands that fold or unfold all parts. Folds that the project keeps. The number of hidden lines in the box after a folded line.

## D180. Details of spreads and thumbnails

- **Status:** Accepted, 2026-11-20. **Origin:** Default. D372 replaces the part about the images of the thumbnails.
- **Decision:**
  - Spreads are for books that open from left to right. The first page is alone on the right. Then each spread has an even page on the left and an odd page on the right. The pages touch at the middle, and pages of different widths align at the middle. Fit width fits the width of two pages.
  - The thumbnails are in a strip of 120 pixels at the left of the preview. Each thumbnail is 72 pixels wide, with the position of the page below it. A click scrolls the preview until the top of the page is at the top of the view.
  - The current thumbnail is the page in the middle of the view. In spreads, it is the first page of the spread.
  - Spreads and thumbnails are off when Presswork starts. Presswork does not save these settings.
  - The thumbnails use the same page images as the preview. So they need no more rendering, but small text in them can look rough.
- **Reason:** Typesetters check facing pages, and thumbnails give a fast way through a long document. Images that the preview already has keep compilations fast.
- **Other options:** Spreads for books that open from right to left. Printed page numbers below the thumbnails. Separate small images for the thumbnails. A grid of thumbnails in place of the pages.

## D181. Guides for the bleed and the trim line

- **Status:** Accepted, 2026-11-20. **Origin:** Project owner.
- **Decision:** The **Guides** button of the preview renders the pages with their bleed, from `page(bleed: ..)`. It draws the trim box as a line of 1 pixel in the guide color. The engine renders the bleed only while the guides are on, so a switch compiles the document again. Clicks and marks use the coordinates of the trimmed page. The project owner also chose the text area, but the preview does not show it yet. Typst 0.15 does not give the margins of a page. Also, the body of a page is a separate group in the output only when other content comes before it, for example a header.
- **Reason:** The bleed and the trim line come exactly from the Typst output. A text area that is correct on only some pages can give typesetters wrong information.
- **Other options:** The text area as the box around the content of each page. Margins from the project manifest. The text area only on the pages where the output gives it.
- **Later:** After this finding, the project owner chose to continue without the text area. Look at it again with the baseline grid check, or when Typst gives the margins of a page. D375 adds the text area.

## D182. Details of export and preflight

- **Status:** Accepted, 2026-11-20. **Origin:** Default.
- **Decision:**
  - If the manifest has no `[[export]]` tables, the Publish workspace shows one profile with the name PDF. It writes a PDF file with the name of the main file, next to the main file. A note shows how to add profiles.
  - PNG and SVG profiles write one file for each page. If the output path has no `{p}` or `{0p}` and the document has more than one page, `-{p}` goes before the extension. The workspace shows the output path with its pattern. It does not show the first file.
  - Presswork writes export files only in the project folder. An absolute output path or a path with `..` stops the export before the compilation.
  - Only the built-in Typst engine exports. If the project uses a managed toolchain, the profile shows a note.
  - The export uses the text of the editor, also changes that are not saved. It compiles the document again on its own thread, without page images.
  - Preflight problems do not stop an export. The workspace shows them below the profile after the export. A click on a problem in the main file opens the Write workspace and selects the image call. A problem in a different file shows a notice with the name of the file.
  - A PDF file gets the current time in Coordinated Universal Time (UTC) as its creation date, because PDF/A needs a date. The PNG resolution is 144 ppi if the profile does not give one.
  - The result of an export stays until the next export with the same profile or until you open a different project. A result that comes after you open a different project does not show.
- **Reason:** Most projects need only one PDF file, so a project without profiles can export without a change to the manifest. A profile must not write over files outside the project. Preflight needs the document model of the built-in engine. Problems are information for the typesetter, and a proof with problems is frequently necessary.
- **Other options:** Exports with a managed toolchain through `typst compile`. Exports of the saved files only. A fixed date from the manifest for reproducible files. Preflight problems that stop an export. A dialog that asks for the output path.

## D183. Details of the command-line tool

- **Status:** Accepted, 2026-11-20. The preflight rule is replaced by D184. The rule for the release packages is replaced by D201. **Origin:** Default.
- **Decision:**
  - In milestone 2, `presswork-cli` has two commands: `build` and `check`. Each command takes the project folder (the current folder by default) and `--profile NAME`, which you can give more than one time.
  - The program uses the built-in Typst engine and the fonts of Presswork, as the desktop application does. If the Typst pin of the project does not accept the built-in version, the program stops with a message.
  - Messages go to the standard error stream in the form `file:line:column: severity: message`, which most editors and CI systems can read. The file path starts with the project folder as you gave it. A message without a known place has only the severity and the text. `build` writes the paths of the new files to the standard output.
  - Exit code 0 is success and 1 is a failure. `check` fails on document errors and on preflight problems. `build` fails on document errors and when a profile cannot write its files. After a profile fails, `build` continues with the other profiles. Preflight problems do not stop `build`, as in the Publish workspace (D182).
  - Preflight runs one time, with the highest `image-ppi` of the selected profiles. A resolution problem gives the name of the profile with that limit.
  - The messages of the program are in a Fluent file (D18). The help text comes from clap (D110).
  - The export rules are in `presswork-project` and `presswork-typst`. They give the PDF profile of a project without profiles, the output paths, and the refusal of paths outside the project folder. The desktop application and the command-line tool use the same code.
  - The release packages do not contain the program yet. You can install it with `cargo install --path crates/presswork-cli`. The packages get it after the release of 0.1.0.
- **Reason:** CI systems need a command that fails on problems and messages in a form that their tools can read. One preflight run gives each problem one time. A change to the release workflow just before the first release can stop that release.
- **Other options:** Preflight for each profile, with the same problem one time for each profile. JSON output. Exports with managed toolchains through `typst compile`. The commands in the desktop program. The program in the release packages now.

## D184. Details of the full preflight and of build reports

- **Status:** Accepted, 2026-11-20. **Origin:** Default.
- **Decision:**
  - Export profiles get two keys. `page-size` gives the trim size as width x height with a unit: `mm`, `cm`, `in`, or `pt`. `colors` is `cmyk` or `gray`.
  - A font family is missing when Typst gives the warning "unknown font family". The problem has no page and shows one time for each family.
  - A glyph is missing when the output has glyph 0, the empty box of Typst. Preflight shows one problem for each page, with the first ten characters. Spaces do not count.
  - The page size is the trim size without the bleed. A difference of more than 0.1 mm in the width or the height is a problem. The problem gives the sizes in the unit of the profile.
  - The color check examines the fill and the stroke of text and shapes, and the content of tilings. `cmyk` accepts cyan, magenta, yellow, and black (CMYK), gray, and spot colors. `gray` accepts only gray colors. Each color is one problem, at its first use. A gradient is a problem when its color space is not accepted, because Typst converts its stops into that space. Images are not examined yet.
  - The command-line tool runs preflight for each selected profile. A problem of the document (a missing font, missing glyphs, or missing alternative text) shows one time. A problem of a profile (the resolution, the page size, or a color) shows for each profile, with the name of the profile. This replaces the preflight rule of D183.
  - Each export writes a build report as JSON in the folder of the export files. Its name is the profile name with `.report.json`. In the name, each character other than a letter, a digit, `-`, or `_` becomes `-`. The report contains the versions, the profile, the time, the number of pages, and the times of the steps. It also contains the fonts, the warnings, the problems, and the size and the SHA-256 digest of each file. The next export with the same profile writes over it.
  - The PDF creation date and the time in the report are the same moment.
- **Reason:** Printers reject files with missing glyphs, a wrong trim size, or red, green, and blue (RGB) colors in a CMYK job. The Typst warning is the only record of a missing font family. A report next to the files goes with them into archives and CI artifacts, and the digests show if a file changed.
- **Other options:** Color checks for images. Paper names such as `a5` for `page-size`. A check of the page count. Reports in the data folder of the application. A `--report` option of the command-line tool. Reports only on request. A history of reports.

## D185. Details of the typesetting QA report

- **Status:** Accepted, 2026-11-20. D191 adds marks on the pages of the preview. D192 changes the click on a problem. D195 adds lines off the baseline grid. D196 moves the limits into the manifest. **Origin:** Default.
- **Decision:**
  - The report finds paragraphs from the paragraph tags of the Typst output, and lines from the vertical position of the text. A change of more than half the text size starts a new line.
  - A widow is the last line of a paragraph on a new page or at the top of a new column. An orphan is the first line of a paragraph before such a break.
  - A line is hyphenated when its text ends with a soft hyphen, `-`, or `‐`. More than three hyphenated lines in sequence in one paragraph are one problem, at the first of these lines.
  - A line is loose when a word space is wider than 150 % of the normal width of the space glyph. This is the largest word space that Typst prefers. The last line of a paragraph is never loose.
  - A last line with fewer than five characters, without spaces, is short. A paragraph with one line has no short last line.
  - The limits are constants. The report does not find text outside of the margins.
  - The Typeset workspace shows the report of each compilation with pages. A click on a problem selects the source of the line in the Write workspace, and the preview marks the place.
  - `presswork-cli check` lists the problems as warnings. They do not change its exit code, because a typesetter must decide about each break.
- **Reason:** The tags of the output give paragraphs exactly, and the positions of the text give the lines that the reader sees. Fixed limits from common practice give a useful report now.
- **Other options:** Limits in the manifest, for example a `[qa]` table. Marks for all problems on the pages of the preview. A failure of `check` on layout problems. Paragraphs from the source text.

## D186. spellbook for the spell checker

- **Status:** Accepted, 2026-11-20. **Origin:** Project owner.
- **Decision:** The spell checker uses `spellbook` 0.4.2. It reads Hunspell dictionaries and checks words. `encoding_rs`, which was already in the dependency tree through `reqwest`, changes dictionaries in other encodings, for example `ISO-8859-1`, into `UTF-8`.
- **Reason:** `spellbook` is pure Rust under Mozilla Public License (MPL) 2.0, and the Helix editor team maintains it. It adds only one crate, because its dependencies `hashbrown` and `foldhash` were already in the tree. It can also make suggestions.
- **Other options:** `harper-core` 3.2.0, which checks only English and adds about 30 crates. `zspell`, which had no release after 2024-06 and no license in its metadata.

## D187. LibreOffice dictionaries at a fixed commit

- **Status:** Accepted, 2026-11-20. **Origin:** Project owner.
- **Decision:** The toolchain manager downloads the dictionaries from the LibreOffice dictionaries repository on GitHub, at one fixed commit. A reviewed list in the repository has the size and the SHA-256 digest of each file.
- **Reason:** LibreOffice keeps the dictionaries up to date. A fixed commit and the digests give the same files to all users, and the manager refuses changed files.
- **Other options:** The dictionaries of `wooorm/dictionaries`, which are all in `UTF-8` but did not change after 2024-09. Only English dictionaries at first.

## D188. Details of the spell checker

- **Status:** Accepted, 2026-11-20. D189 adds the suggestions in the editor. D190 adds the command that adds a word to the word list. **Origin:** Default.
- **Decision:**
  - The list has 14 dictionaries from commit `c0865a85` (2026-11-06). They are `en-US`, `en-GB`, `de-DE`, `de-AT`, `de-CH`, `fr-FR`, `es-ES`, `it-IT`, `nl-NL`, `pt-BR`, `pt-PT`, `pl-PL`, `ru-RU`, and `da-DK`. Swedish is not in the list, because its folder has no spelling files.
  - The order of the list selects the dictionary for a language without a region: `en` uses en-US, `de` uses de-DE, and `pt` uses pt-BR.
  - A line of a `.dic` file that `spellbook` cannot read is skipped, as in Hunspell, to a maximum of 50 lines. The Danish dictionary has three such lines, for example `"A/S"`.
  - The checker finds the language of each text node of the source from the glyphs of that node in the layout. Text that the layout does not show is not checked. Words with digits and words with only capital letters are not checked.
  - The word list of a project is the file `presswork-words.txt`. A word in small letters in the list also permits capital letters.
  - The editor shows misspelled words of the main file as dotted lines in the error color, only while the text agrees with the checked text. A new check waits until the running check is complete.
  - The dictionaries are in the folder `dictionaries` next to the folder `toolchains`. The button for a dictionary is **Download**, because a dictionary is a file and not a program.
  - In `presswork-cli check`, misspelled words make the check fail. `--dictionaries` gives a different folder.
- **Reason:** The layout gives the language exactly as Typst uses it. Skipped lines keep a dictionary usable when some lines have errors. A word list in the project folder goes into the version control of the team.
- **Other options:** Suggestions and a command to add a word in the editor now. A personal dictionary now. A `download` command in `presswork-cli`. A language from the source text in place of the layout.

## D189. Details of the house style

- **Status:** Accepted, 2026-11-20. **Origin:** Default.
- **Decision:**
  - The house style of a project is the file `presswork-style.toml` in the project folder. Each `[[rule]]` table is one rule with `text` or `pattern`, and with an optional `replacement` and `message`. A rule without `text` and `pattern`, with both, or with an empty value is an error. Other keys are permitted for later versions, as in `presswork.toml`.
  - `text` finds whole words. A space in the text also finds a line break. If the text has only small letters, the rule also finds the words with capitals. Then the replacement gets the capital of the first letter, so `Organise` becomes `Organize`. A text with a capital finds only the same letters.
  - `pattern` is a regular expression of the `regex` crate, which was already in the dependency tree. `$1` in the replacement gives the first group. `(?i)` in the pattern ignores the difference between capital and small letters.
  - The rules examine the same text parts as the spell checker. A text part includes its spaces, so a rule can find more than one word.
  - The editor shows each problem in the main file with a dotted line in the warning color. A tooltip on a marked word gives the message of the rule or of the spell checker. Ctrl+. (Cmd+. on macOS) shows the replacement of the rule or the suggestions of the dictionary in the completion list. The selected item replaces all of the marked text. Typing closes the list.
  - Before each check, the editor reads `presswork-style.toml` and `presswork-words.txt` again if their text changed. An error in the house style file shows in the notice bar one time. Until the file is correct, the editor uses no rules.
  - In `presswork-cli check`, house style problems make the check fail. A house style file that is not valid is an error.
- **Reason:** A Tom's Obvious Minimal Language (TOML) file in the project folder goes into the version control of the team. The manifest and the word list do the same. Whole words, and small letters for both cases, give the expected result for most rules without regular expressions. A check after each compilation shows a changed rule without a new start of the project.
- **Other options:** Rules in `presswork.toml`. The Vale rule format. Regular expressions with look-ahead through `fancy-regex`. Problems as warnings that do not make `check` fail. Rules for each language. Rules from the termbase. A command that applies all replacements. Corrections as suggestions in suggestion mode.

## D190. Add a word to the word list

- **Status:** Accepted, 2026-11-21. D197 adds the personal dictionary after this item. **Origin:** Default.
- **Decision:**
  - For a misspelled word in a project, the corrections list (D189) has one more item at the end: **Add "word" to the word list**. The suggestions of the dictionary stay first, so Enter still selects the first suggestion. For a word without suggestions, the list has only this item.
  - The item adds the word as it is in the text to `presswork-words.txt` (D188). A word with a capital letter, for example at the start of a sentence, then permits only the same letters. To permit all forms, change the word in the file to small letters.
  - The editor adds the word on a new line at the end of the file, with the line ending that the file uses. It does not change the order of the list or other lines. If there is no file, the editor makes it.
  - The editor removes the dotted lines of the word immediately, before the next check.
  - A document from the server has no project folder, so its list has no such item.
  - If Presswork cannot write the file, the notice bar describes the problem.
- **Reason:** The word list is a file in the project folder (D188). So an added word goes into the version control of the team, and `presswork-cli check` also permits it. A new line at the end keeps the order and the comments of the team.
- **Other options:** A personal dictionary for each user. The word in small letters. A sorted list. A separate shortcut or a context menu. A command that permits the word only until Presswork closes.

## D191. Problem marks in the preview

- **Status:** Accepted, 2026-11-21. **Origin:** Default.
- **Decision:**
  - Each problem on a page has an area. A layout problem has the box of its line, and stacked hyphens have the box of their lines until a break. A preflight problem has the box of the image, of the shape or the text with the color, or of the first missing glyph. Transformations of groups count. A problem in a tiling has the area of the shape that the tiling fills. Problems of the document and of the page size have no area.
  - After each compilation with pages, Presswork runs preflight for each export profile of the project, as `presswork-cli check` does (D184). Without a project, it uses the default PDF profile.
  - The preview puts a box around each area, 2 pixels larger on each side. The box has the warning color for layout problems and the error color for preflight problems. The boxes use the colors of the light theme also in the dark theme, because the pages are white.
  - If the mouse pointer stays on a box for half a second, a tooltip above the box describes the problem. The tooltip of a problem of a profile starts with the name of the profile.
  - The **Problems** button (a warning triangle) in the toolbar of the preview shows or hides the boxes. The boxes are on by default. The thumbnails show no boxes.
- **Reason:** Typesetters examine the pages, so a problem must show where it is. The same preflight as in the command-line tool gives the same problems in both. Preflight problems make `check` fail and layout problems do not, so the error color and the warning color agree with the command-line tool.
- **Other options:** Boxes only for layout problems. Preflight only with the rules of the first profile. Boxes that are off by default. A list of the preflight problems in the Typeset workspace. Boxes in the thumbnails. Preflight on a separate thread.

## D192. The preview in the Typeset workspace

- **Status:** Accepted, 2026-11-21. D193 keeps the place of the preview when the workspace changes. **Origin:** Default.
- **Decision:**
  - The Typeset workspace shows the QA report in a panel of 340 pixels at the left and the preview at the right. The preview is the same as in the Write workspace, with the same pages, zoom, buttons, and marks.
  - Each problem in the panel shows its sentence and the number of its page.
  - A click on a problem scrolls the preview to the problem and marks the middle of its area for 1.5 seconds, as in D171. The workspace does not change. Until the next compilation with pages, the panel shows the problem in the accent color.
  - The pen button at the right of a problem opens the Write workspace and selects the source of the line. Before, a click on a problem did this (D185). A problem without a source has no pen button.
  - When the preview is in its own window, the panel uses the full width of the workspace.
  - A click on a page in the Typeset workspace moves the cursor of the editor, as in the Write workspace. The workspace does not change.
- **Reason:** Typesetters examine the problems and the pages together. A click that keeps the workspace gives them the problems one after the other. The pen button keeps the way to the source.
- **Other options:** A click that opens the Write workspace, as before. A double-click for the source. An editor in the Typeset workspace. The preflight problems in the panel. A preview that keeps its position when the workspace changes.

## D193. The preview keeps its place

- **Status:** Accepted, 2026-11-21. **Origin:** Default.
- **Decision:**
  - After each scroll event, the preview records its place. The place is the page at the top of the view, and the part of that page above the top edge. The place does not use pixels, because the scale changes with the width of the view and with the zoom.
  - The size of the view changes, for example, when the window, the outline, or the notice bar changes. Then the preview scrolls back to the same place.
  - The zoom, the spreads, or the workspace can change, or the preview can move into its own window or back. After such a change, the next scroll event of the view moves the view back to the same place. This event must come in 0.5 seconds. If it comes later, the preview does not move.
  - A scroll to a point, for example to a problem or to a heading, gives the new place.
  - At the top of the document, the preview stays at the top.
- **Reason:** The scroll area of iced starts again at the top when its part of the layout changes. Also, the same position in pixels shows a different place at a different scale. A place on a page gives the same view in all layouts.
- **Other options:** The same position in pixels. The page in the middle of the view. One preview in the same part of the layout for all workspaces.

## D194. The baseline grid in the manifest

- **Status:** Accepted, 2026-11-21. **Origin:** Project owner.
- **Decision:** The baseline grid comes from a `[typeset]` table in `presswork.toml`. `baseline-grid` gives the distance between the grid lines and starts the check. The optional `baseline-start` gives the first grid line from the top of the page. Without `baseline-start`, the first line of body text in the document gives the first grid line.
- **Reason:** A grid in the manifest is clear and goes into the version control of the team. Documents that are not set on a grid get no problems.
- **Other options:** A grid from the document. It uses the most frequent distance between the lines of body text, and the first line of body text. A grid from Typst metadata that the template sets, for example `#metadata((step: 13pt, start: 30mm)) <presswork-grid>`.

## D195. Details of the baseline grid check

- **Status:** Accepted, 2026-11-21. **Origin:** Default.
- **Decision:**
  - A length in the manifest is a number and a unit: `mm`, `cm`, `in`, or `pt`. Presswork keeps the number in thousandths of the unit, so `"12pt"` gives exactly 12 pt. `baseline-grid` must be larger than 0.
  - The grid starts from the top edge of the trim box, without the bleed. Typst does not give the margins, so the grid cannot start at the top margin (D181).
  - Body text is the lines of paragraphs (D185) in the most frequent text size, to 0.05 pt.
  - A line is off the grid when its baseline is more than 0.1 pt from the nearest grid line. A line in the middle between two grid lines is below the upper grid line, because a space of a half line moves text down.
  - Lines off the grid are layout problems: the Typeset workspace lists them, the preview marks them in the warning color, and `presswork-cli check` lists them as warnings.
  - With the guides on, the preview draws each grid line across the trim box. The line is one pixel wide, in the guide color at 45 % opacity. If two grid lines are closer than two pixels, the preview draws no grid lines.
- **Reason:** Exact lengths in points keep a long page on the grid without errors from rounding. A tolerance of 0.1 pt is smaller than the reader can see. A thin line in the guide color agrees with the trim line.
- **Other options:** Lengths in micrometers, as for page sizes. A tolerance in the manifest. Grid lines above the first grid line. A grid for each page or for each column.

## D196. The limits of the QA report in the manifest

- **Status:** Accepted, 2026-11-21. **Origin:** Default.
- **Decision:**
  - The `[typeset]` table of `presswork.toml` has the limits of the typesetting QA report. The names of the keys agree with the names of the problems: `widows`, `orphans`, `stacked-hyphens`, `short-last-line`, and `loose-spacing`.
  - The defaults are the fixed limits of D185. Widows and orphans are on, with three hyphenated lines in sequence, five characters in a last line, and 150 % for word spaces. A table without a key uses the default of that key.
  - `widows = false` and `orphans = false` switch off these problems. `short-last-line = 0` accepts all last lines. `loose-spacing` must be 100 or more, because a smaller value finds lines with normal word spaces.
  - `presswork-cli check` and the Typeset workspace use the same limits.
- **Reason:** Each house and each book has its own rules for breaks. The limits belong to the project, as the baseline grid does (D194).
- **Other options:** A separate `[qa]` table. Limits for each language. Limits in the settings of the user. Percent values as text, for example `"150%"`.

## D197. The personal dictionary

- **Status:** Accepted, 2026-11-21. **Origin:** Default.
- **Decision:**
  - Each user has one personal dictionary. It is the file `personal-words.txt` in the data folder of Presswork. On Windows, this is `%APPDATA%\getpresswork\Presswork\data`. On macOS, it is `~/Library/Application Support/io.github.getpresswork.Presswork`. On Linux, it is `~/.local/share/presswork`. The folder is the roaming data folder, because the words belong to the person. The local data folder of the toolchains belongs to the computer.
  - The file has the format of the word list of a project (D188). A word in the personal dictionary or in the word list of the project is correct.
  - The corrections of a misspelled word end with **Add "word" to the personal dictionary**, after the item of the project word list (D190). The item is also there without a project, for example in a document from the server. Presswork makes the folder and the file if necessary.
  - The editor reads the file again before each check, so a change in a text editor applies at the next check.
  - `presswork-cli check` does not use the personal dictionary, so CI and all computers of the team give the same result.
- **Reason:** A writer often uses names and terms that are correct for that person but that the team does not want in the project. One file in the user folder is simple to keep, to copy, and to edit.
- **Other options:** A personal dictionary for each language. Personal words on the server for each account. A command to open the file (added by D212). The personal dictionary also in `presswork-cli check`, with an option to switch it off.

## D198. Suggestion mode for local projects

- **Status:** Accepted, 2026-11-21. **Origin:** Project owner.
- **Decision:**
  - The open suggestions of a file go into a separate file in the project folder: `.presswork/suggestions/<file>.json`. The Typst file contains the text without the open suggestions.
  - The preview compiles the text with the suggestions: with the insertions and without the deletions. A position map takes errors, marks, and clicks back to the editor text.
  - The author of a suggestion is the name of the account when the user is signed in to a server. Else it is the user name of the computer.
- **Reason:** A Typst file without suggestion marks stays valid for Typst, for `presswork-cli`, and for other tools. The preview shows the result that the reviewer proposes. The account name agrees with the names in the chat.
- **Other options:** Suggestions as Typst comments or functions in the file. Suggestions only in memory until the file closes. A preview without the suggestions, or a switch between the two. An author name in the settings.

## D199. Details of suggestion mode

- **Status:** Accepted, 2026-11-21. Partially replaced by D200. **Origin:** Default.
- **Decision:**
  - A suggestion is an insertion or a deletion, with a range in the editor text, an author, and a time in seconds since 1970. An insertion has a green background and an underline. A deletion has a red background and a line through it.
  - Typing over a selection gives a deletion of the selection and an insertion after it. A deletion of inserted text removes that text, also from the suggestion of a different author. A deletion of text that is already deleted does nothing. Next to each other, suggestions of the same kind and author join into one suggestion.
  - After an insertion, the cursor goes after the new text. After Backspace, the cursor goes to the start of the deleted text. After Delete or a deletion of a selection, the cursor goes to the end of the deleted text.
  - Ctrl+. in a suggestion offers to accept or reject it. A deletion and an insertion next to each other from the same author are one suggestion. "Accept all suggestions" and "Reject all suggestions" are in the list when the document has more suggestions. Each accept or reject is a separate undo step. In a suggestion, the suggestion items come before the spelling corrections.
  - The Suggest button in the status bar and Ctrl+Shift+E (Shift+Cmd+E on macOS) start and stop suggestion mode. The mode stays on for the next project. It is not on for server documents, and the button is not there.
  - The author is the account name from the sign-in answer (`user_name` in `POST /api/v1/sessions`), else the variable `USERNAME`, `USER`, or `LOGNAME`, else no name. A tooltip shows "an unknown author" for a suggestion without a name.
  - The file `.presswork/suggestions/<file>.json` has a version, the full editor text, and the suggestions with byte offsets. Presswork writes it on each save and removes it when there are no suggestions. When the project opens, Presswork uses the file only if its text without the insertions agrees with the Typst file. Else it moves the file to `<file>.json.old` and shows a notice.
  - Exports use the text of the file, so they agree with `presswork-cli build`.
  - The tooltip on a suggestion gives its kind, author, and local time, for example "Insertion from Ann · 21 November 2025, 04:40".
- **Reason:** These rules agree with the suggestion modes of common word processors. A text without the open suggestions on disk keeps the project safe in all other tools.
- **Other options:** A separate key for each accept and reject command. A panel with a list of all suggestions. Suggestions in the Loro document for server documents now. A preview switch with and without the suggestions. Exports with the suggestions.

## D200. Suggestions in server documents

- **Status:** Accepted, 2026-11-24. **Origin:** Default.
- **Decision:**
  - In a server document, each suggestion is a mark on its text in the Loro document. The key of the mark is `suggestion`. The value is a map with `kind` (`insertion` or `deletion`), `author`, and `time` (seconds since 1970).
  - A mark does not expand. Text that a person types at the start or at the end of a suggestion is not part of the suggestion. Text that a person types in a suggestion is part of it. This agrees with the editor (D199).
  - One character has a maximum of one suggestion. If two persons mark the same text at the same time, Loro keeps one of the two marks on that text.
  - The editor gives its suggestions with each change. The client compares them with the marks in the Loro document and writes only the differences, in the same update as the text. So the marks agree with the editor. This is also true when Loro moves a mark in a different way, for example after a replacement at the edge of a suggestion. Two suggestions side by side with the same kind, author, and time are one mark.
  - The server keeps the marks in the updates of the document, but it does not read them.
  - Undo and redo change only the suggestions that their step changed. A suggestion that a different person made after that step stays.
  - The client does not use a suggestion from the server that has a range outside the text.
  - Presswork 0.1.0 does not know the marks. It shows the inserted text and the deleted text of a suggestion as text without suggestions.
- **Reason:** Loro moves the marks with the text in all clients, so the server needs no change. One key for all suggestions gives a maximum of one suggestion for each character, as in the editor. An undo that changes only the suggestions of its step does not remove the work of other persons.
- **Other options:** A Loro list of suggestions with cursors. A mark key for each kind or for each author. Suggestions only in the client that made them. Clients that do not know the marks cannot open a server document.

## D201. The command-line tool is not in the release packages

- **Status:** Accepted, 2026-11-24. **Origin:** Project owner.
- **Decision:** The release packages contain only the desktop application and the server. To use `presswork-cli`, a person builds it from the source code with `cargo install --locked --path crates/presswork-cli`.
- **Reason:** The command-line tool is for CI systems and scripts. Their users do not install the desktop packages, and a person with the desktop application has the same checks in the Publish and Typeset workspaces. So the tool in each package would make the packages larger and add changes to the installers for a small group of users.
- **Other options:** The tool in each desktop package, with a `PATH` entry from the MSI file. A separate archive of the tool for each platform. The `build` and `check` commands in the desktop program (on Windows, a program with a window cannot write to the terminal that starts it).

## D202. Page images on demand

- **Status:** Accepted, 2026-11-24. **Origin:** Default.
- **Decision:**
  - The compilation with the built-in engine makes no page images. The preview knows the size of each page from the layout.
  - The preview draws only the pages from one screen above to one screen below its visible part. It draws them on a separate thread at 2 pixels for each point. Before a page is drawn, it shows as a white page of the correct size.
  - The key of a page image is a hash of the laid-out page and of the bleed setting. After a compilation, the preview uses a kept image if the page has the same key. So only changed pages are drawn again. The preview keeps up to 32 images and removes the images far from the visible part.
  - The guides change only the drawing of the pages. The compilation stays the same.
  - The QA report, the baseline grid, and the preflight checks run on a separate thread after each compilation. The results of an older compilation are not used.
  - The managed toolchain still gives all pages as images.
- **Reason:** A book of 787 pages took 20 s to draw all pages after each compilation and used 3 GB for the images. The QA report stopped the window for 3 to 4 seconds. With images on demand, the first visible pages take 14 ms, and a change of one word draws one page again.
- **Other options:** Images at the scale of the zoom. Tiles of a page at high zoom levels. Smaller images for the thumbnails. The checks only on request.

## D203. Packages from the Typst package folders

- **Status:** Accepted, 2026-11-24. Extended by D206. **Origin:** Default.
- **Decision:** The world reads a package `@namespace/name:version` from `namespace/name/version` in the data folder of Typst, then in its cache folder. The folders are, on Windows, `%APPDATA%\typst\packages` and `%LOCALAPPDATA%\typst\packages`, on macOS `~/Library/Application Support/typst/packages` and `~/Library/Caches/typst/packages`, on Linux `~/.local/share/typst/packages` and `~/.cache/typst/packages`. A package that is in neither folder gives the error "package not found". Presswork does not download packages yet.
- **Reason:** These are the folders of the Typst command-line tool, so local packages and downloaded packages work in Presswork without changes. Books often use packages, for example the house packages of a publisher.
- **Other options:** Downloads from Typst Universe now. A package folder for each project. A package folder in the settings.

## D204. Files of a project in the editor

- **Status:** Accepted, 2026-11-24. **Origin:** Default.
- **Decision:**
  - A files panel above the outline shows the folders and files of the project, without hidden files. The **Files** button in the status bar opens or closes it.
  - A click opens a file in the editor. Each open file keeps its own text, undo history, and suggestions. The status bar shows the open file. A file that is not `UTF-8` text does not open, and a note says so.
  - Each compilation uses the text of all open files, also the changes that are not saved. Exports do the same, with the text of the files (D198).
  - Ctrl+S saves the file in the editor. The dialog before Presswork closes names all files with changes, and **Save** saves all of them.
  - The editor marks the diagnostics of the open file. A jump from the preview, the outline, or Go to definition opens the file of the target. A jump from the first error, the QA report, or the preflight problems does the same.
  - Tooltips, completion, Go to definition, spelling marks, house style marks, corrections, and the preview mark of the cursor operate in each open file. A definition in the main file opens the main file.
- **Reason:** Books keep their chapters in separate files. Before this decision, the editor showed only the main file.
- **Other options:** Tabs for the open files. A separate window for each file. Save all files with Ctrl+S.

## D205. New projects and file actions

- **Status:** Accepted, 2026-11-24. The rule for paths after a rename is replaced by D210. The delete to the disk is replaced by D213. **Origin:** Default.
- **Decision:**
  - **New project…** in the Presswork menu asks for a folder. If the folder has no `presswork.toml`, Presswork writes one with the name of the folder. If the folder has no `main.typ`, Presswork writes one with the name of the folder as its heading. Other files in the folder stay. A folder that is a project opens as it is.
  - Before Presswork opens a different project, a new project, or a server document, it asks about the changes that are not saved. It does the same before it closes.
  - The **New file** button in the header of the files panel opens a name field. The field starts with the folder of the open file. Enter makes an empty file and opens it in the editor. Escape stops.
  - The row of the open file has a **Rename** button and a **Delete** button. Rename moves the file to the new path, also to a different folder. The changes that are not saved and the suggestions of the file stay with it. A change of only the letter case is permitted.
  - Delete asks first. Then Presswork removes the file and its suggestions from the disk, and the editor shows the main file. The changes that are not saved are lost.
  - The main file and `presswork.toml` have no Rename or Delete button.
  - A file name is a path in the project folder. A part of the path cannot be empty, start with a period, or end with a period or a space. It cannot contain `< > : " | ? *` or control characters. A new name cannot replace a file.
  - After a rename or a delete, the compilation does not use the old text of the file. Presswork does not change the `#include` and `#import` paths to the file, so the compilation shows an error for an old path.
- **Reason:** A person who writes a book makes, renames, and deletes chapter files often. Before this decision, the person had to use a different program for each of these tasks. The rules for names keep a project usable on Windows, macOS, and Linux.
- **Other options:** Delete to the trash of the operating system (this needs a new crate). Rename and Delete buttons on each row or in a context menu. A change of the references after a rename. The `.typ` extension for a name without an extension.

## D206. Downloads of Typst Universe packages

- **Status:** Accepted, 2026-11-24. **Origin:** Default.
- **Decision:**
  - When a document imports a `@preview` package that is in no package folder (D203), the world asks the toolchain manager for it. The toolchain manager downloads `https://packages.typst.org/preview/<name>-<version>.tar.gz` and unpacks it into the cache folder of Typst, `<cache>/typst/packages/preview/<name>/<version>`. The desktop application and the command-line tool do this during the compilation and the export.
  - Presswork does not download packages of other namespaces.
  - The names and the version must be safe for a path and a URL. The unpacking refuses entries outside the package folder and links, as for toolchains. A package that is not complete does not get its folder. The `.tar.gz` archives use `flate2`, which was already in the dependency tree through Typst.
  - If the server does not have the version, Presswork reads the package index. It shows the newest version, or says that the package does not exist.
  - Presswork tries a failed package again only after 60 seconds, so a compilation for each change does not try again each time. One download runs at a time.
  - Typst Universe gives no signatures for packages, so Presswork cannot check them. It uses HTTPS.
  - The Packages tab reads the package index once in each session and reads the README of a package from its archive in memory. This does not install the package.
- **Reason:** Documents often import packages from Typst Universe, and the Typst command-line tool and the Typst web application download them in the same way. The shared cache folder gives Presswork and the command-line tool one download.
- **Other options:** Ask before each download. A package folder for each project. A setting that turns downloads off. Downloads of the README from the GitHub repository of Typst Universe.

## D207. Markdown and the reference of the embedded engine

- **Status:** Accepted, 2026-11-24. Extended by D209. **Origin:** Project owner.
- **Decision:**
  - Presswork shows Markdown with the `markdown` feature of iced, which uses the `pulldown-cmark` crate. Package READMEs and the documentation use it. `pulldown-cmark` 0.12.2 (MIT) adds four crates: `pulldown-cmark`, `pulldown-cmark-escape`, `unicase`, and `getopts`. `cargo deny` accepts them.
  - The documentation is the reference of the embedded Typst version, made at run time from its library. It has each function, type, and module with its description, parameters, and definitions. Presswork does not copy the guides and the tutorial of Typst. Links to them open typst.app.
  - The descriptions in Typst 0.15 use Typst markup. Presswork parses them with the Typst parser and makes Markdown: headings, references, links, strong and emphasized text, lists, term lists, inline code, and code blocks. Examples show their code, without the hidden lines.
- **Reason:** The reference agrees with the engine of the application and works without the network. A Markdown widget shows READMEs, which are Markdown.
- **Other options:** Plain text without formatting. The guides and the tutorial as copied files. The documentation in the web browser only.

## D208. Docs and packages next to the editor

- **Status:** Accepted, 2026-11-24. **Origin:** Default.
- **Decision:**
  - Tabs above the right pane of the Write workspace select the preview, the documentation, or the packages. When the preview is in its own window, the right pane shows only for the documentation and the packages.
  - F1 and the menu item **Typst documentation** open the documentation. The menu item **Typst packages** opens the packages. A click on a tab, F1, and the menu items put the cursor in the search field.
  - F12 on an item of the Typst library opens its page, also for a field such as `calc.pow`. F12 on a package import opens the page of the package. The cursor stays in the editor.
  - **Insert import** puts the import line of the newest version on its own line above the line of the cursor.
  - Links to web pages open in the web browser of the system, only for `http` and `https` links.
  - The package list shows up to 100 results.
- **Reason:** A person who writes Typst looks up functions and packages while the document is open. The right pane keeps the editor visible.
- **Other options:** A separate window for the documentation. A panel at the left like the outline. The documentation and the packages in the Research workspace. Renders of the examples.

## D209. Results of the documentation examples

- **Status:** Accepted, 2026-11-25. **Origin:** Default, from a requirement of the project owner.
- **Decision:**
  - The Docs tab shows the result of each example below its code. The embedded engine compiles the examples of the open page on a separate thread, one example at a time. Each result shows when it is ready.
  - The examples use the page setup of the Typst documentation. The page is 240 pt wide, with an automatic height and margins of 15 pt. The engine compiles the hidden lines (`>>>`) and not the lines that only show (`<<<`).
  - The images have the scale of the preview at 100 %. The engine draws 2 pixels for each point, and the Docs tab shows 96 / 72 pixels for each point. An example shows up to 4 pages.
  - An example cannot read files, because its world has no project folder. In Typst 0.15.1, 33 of 552 examples need a file that only the Typst documentation has. Examples are an image, a bibliography, or a data file. These examples show only their code.
  - Presswork keeps the images of up to 48 examples. It removes the oldest images first, but not the images of the open page. When you open another page, the thread stops after its current example.
  - The compilation of an example does not remove old entries from the cache of Typst, so that the cache of the open document stays.
- **Reason:** A person who looks up a function sees what the code makes, as in the Typst documentation, also without the network.
- **Other options:** Images from typst.app (this needs the network). The example files of the Typst repository (they are not in a published crate). A result only after a click.

## D210. Paths after a rename

- **Status:** Accepted, 2026-11-25. The undo step is replaced by D354. **Origin:** Default, from a requirement of the project owner.
- **Decision:**
  - After a rename in the files panel, Presswork changes the paths to the file in each `.typ` file of the project. It changes a path when it is a string in `#include`, in `#import`, or in the first argument of `image`, `read`, `json`, `csv`, `yaml`, `toml`, `xml`, `cbor`, `bibliography`, `plugin`, or `path`. In `bibliography`, it also changes each string in an array.
  - A relative path stays relative, and an absolute path (`/chapters/one.typ`) stays absolute. A path that starts with `./` keeps it.
  - If the renamed file moves to a different folder, Presswork also changes its own relative paths, so that they find the same files.
  - Package imports, for example `@preview/cetz:0.3.4`, do not change. Presswork does not change a path that it cannot find in the text, for example a path in a variable.
  - An open file gets the change as one step that you can undo. If the file had no unsaved changes, Presswork also saves it. A file with unsaved changes stays unsaved.
  - A file that is not open changes on the disk. If the file has suggestions, Presswork also changes its suggestions file, so that the suggestions stay.
  - A note shows how the number of changed files.
- **Reason:** A book has a large number of chapter files. A rename must not break the document.
- **Other options:** A question before the change. A change only in the open files. A change of named path arguments, for example `style` of `bibliography` and `theme` of `raw`.

## D211. Files that are not text in the files panel

- **Status:** Accepted, 2026-11-25. **Origin:** Default, from a requirement of the project owner.
- **Decision:**
  - A click on a file that is not text selects its row in the files panel. Examples are an image, a PDF file, or a font. The editor keeps the open file. Presswork does not show a note.
  - The selected row has the **Rename** and **Delete** buttons, as the row of the open file. A rename changes the paths to the file in the Typst files of the project (D210), and the row stays selected.
  - The selection stops when a file opens, when the selected file is deleted, or when another project or a server document opens.
  - Files with the extensions `avif`, `gif`, `jpeg`, `jpg`, `png`, `svg`, and `webp` have an image icon.
- **Reason:** A book has images, and a person who renames or deletes an image does not want to use a different program for it.
- **Other options:** Rename and Delete buttons on each row. A context menu. A preview of the image in the editor area.

## D212. A command for the personal dictionary

- **Status:** Accepted, 2026-11-27. **Origin:** Default.
- **Decision:**
  - The Presswork menu has the item **Personal dictionary**. It makes the folder and the file `personal-words.txt` if necessary, and opens the file with the program that the system uses for text files. A file that is there does not change.
  - The editor reads the file again before each check, so a change in the file applies to the next check.
  - If Presswork has no data folder, or the system cannot open the file, a note describes the problem and names the file.
- **Reason:** A person who adds a wrong word to the personal dictionary must be able to remove it. Before this decision, the person had to find the file in the data folder.
- **Other options:** A list of the words in a Presswork panel, with a Remove button. The file in the Presswork editor (the editor shows only project files).

## D213. Delete to the trash of the system

- **Status:** Accepted, 2026-11-27. **Origin:** Project owner (the trash of the system and the `trash` crate). Default (the details).
- **Decision:**
  - **Delete** in the files panel moves the file to the trash of the system. This is the Recycle Bin on Windows, the Trash on macOS, and the freedesktop.org trash on Linux. The suggestions file of the file also goes to the trash, so that you can restore both.
  - Presswork uses the `trash` crate 5.4.0 (MIT). It adds two crates, `trash` and `urlencoding`. `cargo deny` accepts them.
  - If the trash does not take the file, for example on a network drive, the file stays in the project. A note describes the problem. Presswork does not delete the file permanently.
  - The tests do not use the trash of the system. The test application deletes from the disk.
- **Reason:** A delete in the files panel removes a chapter. A wrong click must not lose the work of days.
- **Other options:** A permanent delete as before. A permanent delete when the trash does not take the file. A trash folder in the project.

## D214. The first home dashboard

- **Status:** Accepted, 2026-11-28. **Origin:** Default, from a requirement of the project owner.
- **Decision:**
  - The home dashboard (D62) is the first tab of the workspace bar, **Home**. Before, it was a page that showed only without a project. So you can go back to it at all times. Presswork starts with the Home tab.
  - The first version has the start buttons (open a folder, make a new project, connect to a server) and the last 10 local projects. The tasks, the inbox, the deadlines, and the activity of the teams come with milestone 3. The scratchpad and the integration with the operating system come next.
  - The list is in `recent-projects.json` in the local data folder. A project goes to the top of the list when it opens. A project with a missing folder stays in the list until you remove it. The folder can be on a drive that is not connected.
- **Reason:** A person who starts Presswork mostly opens one of a small set of projects. The list makes this one click.
- **Other options:** A start page only without a project. The list in the roaming data folder. Automatic removal of missing folders.

## D215. The scratchpad

- **Status:** Accepted, 2026-11-28. **Origin:** Default, from a requirement of the project owner.
- **Decision:**
  - The scratchpad is the document of Presswork without a project and without a server document. Before this decision, this document was a sample that Presswork did not keep.
  - Presswork writes the text to `scratchpad.typ` in the roaming data folder after each change of the editor. The text belongs to the person, as the personal dictionary does (D197). On start, Presswork reads the file. Without the file, it shows the sample.
  - **Scratchpad** on the Home tab opens the scratchpad. It closes the project or the server document after the question about the changes that are not saved.
  - The tests use a scratchpad without a file, so that they do not change the file of the user.
- **Reason:** A person who tests an idea must find it again after a restart.
- **Other options:** A scratchpad next to the open project. More than one scratchpad. A save only when Presswork closes.

## D216. Line coverage in CI

- **Status:** Accepted, 2026-11-28. **Origin:** Default, from a requirement of the project owner.
- **Decision:**
  - The CI job "Coverage" measures the line coverage of the workspace with `cargo llvm-cov`. It has the PostgreSQL service and the OCR tools, so the database tests and the OCR tests also count.
  - The script `.github/scripts/coverage.sh` sets a floor of 95 %. The job fails when the coverage is less than the floor. The first measurement gave 93.9 %. New tests gave 95.1 %, then the floor went to 95 %.
  - The test modules in the source files also count, because Rust 1.100 has no stable attribute that removes code from the measurement. So tests that the CI does not run, for example tests that need the network, lower the value.
  - These files do not count: `main.rs` files, which only start a program, `screens.rs`, which draws the screenshots of the documentation, and `testing.rs` files, which help the tests.
  - The job writes the table of the coverage for each file into the summary of the run.
- **Reason:** The project owner asked for 95 % line coverage. A floor in CI stops a decrease. A table in the run shows the files with the most lines without tests.
- **Other options:** A coverage service such as Codecov. Coverage only on a developer computer, without the PostgreSQL service.

## D217. hayro follows Typst

- **Status:** Accepted, 2026-11-28. **Origin:** Project owner.
- **Decision:**
  - `presswork-ocr` uses the same hayro version as Typst. Typst 0.15.1 uses hayro 0.7, so `hayro` and `hayro-interpret` stay on 0.7.
  - Dependabot does not open pull requests for a new 0.x version of the two crates. Patch versions still come in the weekly group.
  - When a new Typst version changes to a new hayro version, `presswork-ocr` changes in the same pull request.
- **Reason:** hayro 0.9 adds a second copy of the PDF crates: 13 more crates, which include `vello_cpu`, `skrifa`, and a new crate, `glifo`. D138 selected hayro because it was already in the dependency tree. A second copy makes the build longer and the supply chain larger.
- **Other options:** Upgrade `presswork-ocr` to hayro 0.9 now, with two copies of hayro in the server build.

## D218. Open a folder or a file from the command line

- **Status:** Accepted, 2026-11-28. **Origin:** Default.
- **Decision:**
  - `presswork PATH` opens the path at start. Presswork uses the first argument that does not start with `-`, because macOS can give options such as `-psn_...` to an application. A relative path starts at the current folder.
  - A folder opens as a project, with the same checks as **Open folder…**.
  - A file opens in the nearest folder above it that has a `presswork.toml` file. Then the editor shows the file. A file that is not text, for example an image, is selected in the files panel.
  - A file outside a project, or a path that is not there, gives a note. Presswork then starts with the scratchpad.
- **Reason:** This is the first part of the integration with the operating system (D214). The file associations of the installers, "Open with", and the jump lists need it.
- **Other options:** Open a `.typ` file outside a project as a project of one file. A second window for each path. Send the path to a Presswork that already runs.

## D219. One Presswork for each user

- **Status:** Accepted, 2026-11-28. **Origin:** Default, from a requirement of the project owner.
- **Decision:**
  - The first Presswork of a user listens for other starts. On Windows, it uses a named pipe with the application ID and the user name. Without a user name, each start opens its own window. On Linux and macOS, it uses the socket `instance.sock` in the runtime folder of the user, or in the local data folder.
  - A second start sends one line: `open PATH` with the full path, or `show` without a path. Then it stops before it opens a window or a log file. If it cannot send, it starts as usual.
  - The first Presswork brings its main window to the front. It opens a folder or a project file after the question about the changes that are not saved (D218). A path outside a project, or a path that is not there, gives only a note.
  - Only the first listener can use the pipe or the socket. A socket file without a listener, for example after a crash, is replaced.
  - The code uses the `net`, `io-util`, and `rt` features of tokio, which is already in the dependency tree. No new crate is necessary.
- **Reason:** The file associations, "Open with", and the jump lists start Presswork again for each file. Without this, each file opens a new window, and two windows can change the same project.
- **Other options:** A crate for single instances, such as `single-instance` or `interprocess`. A local Transmission Control Protocol (TCP) port. A window for each project.

## D220. File associations of the installers

- **Status:** Accepted, 2026-11-28. **Origin:** Default.
- **Decision:**
  - The Windows installer adds the program ID `Presswork.Typst` and puts it in `.typ\OpenWithProgIds`. So Presswork is in the **Open with** list, but it does not replace the default program of `.typ` files. The command is `"presswork.exe" "%1"`.
  - The Windows installer adds **Open with Presswork** to the context menu of folders and of the empty area in a folder. The command is `"presswork.exe" "%V"`. Windows associates files only by extension, so `presswork.toml` has no association. An association for all `.toml` files is not correct.
  - The Linux packages install a shared Multipurpose Internet Mail Extensions (MIME) information file. It adds `text/vnd.typst` (the Internet Assigned Numbers Authority (IANA) type) for `*.typ`, with the alias `text/x-typst`, and `application/x-presswork-project` for the file name `presswork.toml`. The desktop entry has `Exec=presswork %f` and the two types.
  - The Linux desktop entry does not include `inode/directory`. With it, some desktops open all folders in Presswork.
  - macOS has no file associations at this time. A macOS application gets the files to open from the Apple Event `application:openURLs:`, and winit 0.30 does not give this event to the application. Presswork must set its own application delegate through `objc2`.
- **Reason:** D218 and D219 make it possible to open a path from the operating system. Writers open a chapter or a project from the file manager.
- **Other options:** Make Presswork the default program of `.typ` files on Windows. Add `inode/directory` on Linux. Add `CFBundleDocumentTypes` on macOS without the Apple Event.

## D221. Presence and follow mode

- **Status:** Accepted, 2026-11-28. **Origin:** Default.
- **Decision:**
  - The live protocol is version 3. `Presence` has the selections and the first line of the view as encoded Loro stable cursors, and the connection that the person follows. The server adds a `Peer` with the connection number, the user, and the name. `Left` reports that a subscriber left. `Welcome` gives the connection number, so a client knows who follows it.
  - The server accepts versions 2 and 3. It sends no presence to a subscriber of version 2, so Presswork 0.2 clients keep their connection.
  - The server keeps the last presence of each subscriber in the room, in memory only. A new subscriber gets it after `Subscribed`. Limits: 64 selections, 256 bytes for each cursor.
  - The client sends a presence after each message of the application, but only when it changed. The editor reports the first visible line, and the client sends the start of that line as a cursor.
  - The color of a person is one of six colors of the theme, from the user ID. No color goes through the protocol.
  - Follow mode scrolls the editor so that the first line of the view of the other person is at the top. Each action of your own in the editor stops it. The status bar shows the persons as name chips.
  - A remote change no longer scrolls the view to your cursor. The editor reveals the cursor only after a local action (`Editor::local_revision`).
- **Reason:** Milestone 3 starts with presence because it uses the live sync of milestone 1 and all collaborators use it. Stable cursors stay at their text through concurrent edits, also when a presence arrives before the change that it refers to.
- **Other options:** The Loro `EphemeralStore`, but then the server cannot add the verified name of the user. A new protocol version that refuses version 2. Plain positions instead of stable cursors. A color in the protocol.

## D222. Tickets with text anchors

- **Status:** Accepted, 2026-11-28. **Origin:** Default.
- **Decision:**
  - The first part of tickets is for text in server documents. A ticket has an anchor, a state (`open` or `resolved`), and comments. Its text is its first comment. Ticket types, severity, assignees, and page anchors come later.
  - The anchor has two encoded Loro stable cursors and the quoted text. The start cursor is on the first character. The end cursor is on the right side of the last character (`TextDocument::end_cursor`), so text typed after the quote stays outside. When all of the quoted text is deleted, the range becomes empty and the panel shows the ticket as detached.
  - The server keeps tickets in the tables `tickets` and `ticket_comments`. The HTTP API lists, makes, comments, and changes tickets. Members can do all of these (`Action::WriteTickets`).
  - After each change, the server sends `TicketChanged` with the full ticket to the subscribers of the document that use protocol 3. Protocol 3 was not released before this, so it has no new version.
  - The desktop shows a tickets panel at the left of the editor, and a tint on the text of each open ticket (`MarkKind::Ticket`, the editor color `ticket`). It also shows a **Tickets** button with the number of open tickets. Ctrl+Alt+M starts a ticket on the selected text.
- **Reason:** Editors and reviewers ask questions about the text of a chapter. The stable cursors of presence (D221) keep the anchor at its text during live edits.
- **Other options:** Comments as Loro marks in the document, but then a comment thread and its state change the document history. Plain offsets that the server maps. Protocol version 4.

## D223. Revisions of server projects

- **Status:** Accepted, 2026-11-28. **Origin:** Default.
- **Decision:**
  - A revision is a row in `revisions` (project, message, author, time) and one row in `revision_documents` for each document, with the encoded Loro frontiers (`TextDocument::frontiers`). The server takes the frontiers from the stored updates. Each update is stored before the server relays it, so the stored updates are the agreed state.
  - The text at a revision comes from `TextDocument::text_at`, which forks the document at the frontiers. The server loads all updates of the document for each request. A cache comes later, if large documents need it.
  - `presswork-text` compares two texts line by line with the Myers algorithm (`compare_lines`). It removes the common start and end first. After 1500 differences it stops. Then it compares texts with the same number of lines line by line, and shows other texts as all removed and all added. Memory use stays below about 20 MB.
  - The **History** tab shows only for a server document. It compares the selected revision with the editor text, and it compares again when the editor revision changes.
- **Reason:** Revisions are the base for approvals, release exports, page compare, proof collation, and the Git bridge. Loro keeps the full history, so a revision needs only the frontiers.
- **Other options:** A snapshot of the text in each revision, which uses more storage. The `diff` crate in the dependency tree, which uses a table of all line pairs (about 100 MB for two texts of 5000 lines). Revisions on the client only.

## D224. History slider

- **Status:** Accepted, 2026-11-29. **Origin:** Default.
- **Decision:**
  - The server makes the steps of the slider from the stored updates of a document. A step is a sequence of updates of one author with 5 minutes or less between two updates. `GET /api/v1/documents/{id}/edits` gives the newest 1000 steps, the oldest first. Each step has the sequence numbers of its first and last update, the author, and the start and end time.
  - `GET /api/v1/documents/{id}/edits/{sequence}` gives the text after the stored updates to that sequence number. The server loads those updates and reads the text. It does not use frontiers, because the sequence of the stored updates is the order in which the server accepted them.
  - The **Edit history** button of the **History** tab opens the slider. It starts at the newest step. It shows the author and the time of the step, and the lines that the step changed. It compares the text before the first update of the step with the text after the last update. The client asks for the two texts when the slider is released or when you click **Earlier** or **Later**. It keeps each text that it got.
  - **Restore this text as suggestions** changes the editor text to the text after the step. `presswork-text` gives the line replacements (`line_replacements`), and the editor applies them in suggestion mode for this one action. So the team accepts or rejects the restore like other suggestions.
  - The slider does not show steps that arrive after it opens. Open it again to see them.
- **Reason:** The stored updates already keep the author and the time of each change. Loro peer IDs do not identify a person, so the server must give the authors. Steps of 5 minutes give a useful number of positions for a long history.
- **Other options:** One slider position for each update, which gives too a large number of positions. Loro history on the client, which has no author names. Restore as a normal edit, which other members cannot review.

## D225. Ticket assignees and the inbox

- **Status:** Accepted, 2026-11-29. **Origin:** Default.
- **Decision:**
  - A ticket has an optional assignee, a member of the organization of the ticket. `PATCH /api/v1/tickets/{id}` changes the state, the assignee, or both. An absent field does not change, and `"assignee_id": null` removes the assignee. The `Ticket` type has `assignee` with the ID and the name, and an older peer without the field reads `None`.
  - `GET /api/v1/organizations/{id}/members` gives the members of an organization, so the desktop can show them in **Assign to**.
  - A mention is `@` and the full name of a member, without case. The longest name that agrees is the mention. The `@` must be at the start or after a character that is not a letter or a digit, so email addresses are not mentions. The server finds mentions. The client does not mark them.
  - The server makes notifications for three events. The events are a new assignee, a mention, and a comment. The person that assigns and a repeated assignee get no notification. A comment goes to the ticket author, the assignee, and the other commenters. A person gets one notification for one change, and none for their own change. A mention wins over a reply.
  - The server stores notifications in `notifications`, with the kind, the ticket, the comment, the actor, and the read time. The inbox gives the newest 200 and shows only the notifications of organizations where the person is still a member. A failed notification does not fail the ticket change. The server records the error.
  - Live protocol 4 adds `Notified`. The hub keeps the connections of each user of protocol 4 and sends the notification to all of them. The server still accepts protocols 2 and 3.
  - The desktop loads the inbox each time that the live connection starts, and adds each `Notified` at the top, one time for each ID. The **Inbox** button shows the unread count. A click on a notification marks it read, opens its document in the Write workspace, and selects the ticket when the tickets load.
- **Reason:** Without assignees and notifications, a person must open each document to find the tickets for them. Tickets are useful to a team only when they get to the person that must act.
- **Other options:** Mentions with a member picker that stores user IDs in the text, which needs a rich text field. A separate `PUT` route for the assignee. Notifications in memory only, which lose the events while a person is offline. Polling the inbox, in place of a live message.

## D226. Mention suggestions in the tickets panel

- **Status:** Accepted, 2026-11-29. **Origin:** Default.
- **Decision:**
  - The tickets panel looks at the end of the text in the new ticket field and in the reply field. The last `@` must be at the start or after a character that is not a letter or a digit. If the text after it has no line break and 40 or fewer characters, that text is the query.
  - The panel shows at most five members of the organization whose name, or a word of their name, starts with the query, without case. When the query is a full member name and a space, the list closes.
  - A click on a member replaces the query with `@`, the full name, and a space. The server finds the mention as before (D225).
- **Reason:** A mention works only with the full name, so persons must not have to remember how a name is written.
- **Other options:** Suggestions at the cursor, which needs the cursor position of the text field (iced gives none to the application). A keyboard selection with Tab and arrows, which can come later. A user ID in the text, which needs a rich text field.

## D227. Page compare of a revision

- **Status:** Accepted, 2026-11-29. **Origin:** Default.
- **Decision:**
  - The comparison of a revision has two views: **Text** and **Pages**. **Pages** typesets the text of the revision with the compiler of the open document, and compares the result with the current typeset pages. It needs the built-in engine, because an external Typst program gives no document to compare.
  - `presswork-typst` gives `compare_pages`. Each page gets a key, which is the hash of a render at 0.75 pixels per point. The page hash of Typst is not usable, because it contains the page number and the source spans. So one new page changes the keys of all pages after it. The common start and end pair first. The pages between them pair by the longest common sequence of keys, if the table has 4 million cells or fewer. Pages without a pair become changed pages (in sequence), new pages, or removed pages.
  - `mark_differences` compares two renders in cells of 6 pixels. It tints each different cell, and each cell outside the smaller page, by 35 percent. It uses the danger color on the revision page and the success color on the current page.
  - The list shows each different page. The selected page renders at 1.5 pixels per point on a separate thread. The first different page shows at once.
  - After each new typeset result, the app compares the pages again with the stored revision pages. It does not typeset the revision again.
- **Reason:** Typesetters and proofreaders must see how a text change moved the lines and pages as well as the text. Pixel keys find the pages that only moved.
- **Other options:** Pairs by page number, which marks all pages after a new page. A frame hash without spans and page numbers, which needs a walk through all frame items. One image with both pages on top of each other, which is hard to read.

## D228. Numbers, references, and backlinks for tickets and tasks

- **Status:** Accepted, 2026-11-29. **Origin:** Default.
- **Decision:**
  - Tickets and tasks share one number sequence in each organization. `organizations.next_number` holds the next number. A new ticket or task takes it in the same transaction as its insert. The migration gives the existing tickets and tasks numbers in the sequence of their creation. `Ticket` and `Task` have `number`, and an older peer reads 0.
  - `presswork_api::numbers_in` is the one rule for a reference. A reference is `#`, then 1 to 15 digits, with a value above 0. It cannot come after a letter, a digit, or `#`, or come before a letter or a digit. The server and the desktop use it.
  - The server stores the references of each ticket comment in `ticket_mentions` when it stores the comment. `GET /api/v1/organizations/{id}/numbers/{number}` gives the ticket (with its project and path) or the task, and at most 100 backlinks, the oldest first. A comment of the ticket itself is not a backlink.
  - In the editor, a reference counts only in a Typst comment. `presswork_typst::comment_ranges` finds the comments with the Typst parser. The app looks again when the editor revision changes. The references show with `MarkKind::Reference`, a solid line in the reference color. The hover card is a tooltip with lines of text, from a cache of looked-up numbers for the organization. A number that does not exist shows a note. F12 and Ctrl+click open the ticket (with `reveal`) or the Plan workspace.
  - The tickets panel shows the number of each ticket. When a ticket is selected, the panel gets its backlinks and shows them under **Mentioned in**.
  - References in chat, `@` and `[[` links to other objects, buttons in hover cards, and the Related panel come later.
- **Reason:** Editors and authors already write "see #12" in their notes. One sequence for tickets and tasks makes each number unique, so a reference needs no type.
- **Other options:** A sequence for each project, which gives the same number to all objects of an organization. References in all Typst text, which clash with Typst code. Backlinks that the client finds from the text of all tickets, which needs all tickets of the organization.

## D229. Related panel for the section at the cursor

- **Status:** Accepted, 2026-11-29. **Origin:** Default.
- **Decision:**
  - The Related panel is a side panel at the left of the editor, for server documents only. It shows the objects of the section at the cursor, because a section is the unit that editors examine. It does not use the selection or the line.
  - A section starts at a line that starts with `=` and a space, and ends before the next such line with the same number or fewer `=`. The text before the first heading is one section. The panel finds the headings in the text and does not wait for a compilation. So it also works with errors and with a Typst version that is not built in.
  - `presswork_typst::citation_keys` finds the `@key` references with the Typst parser, so references in comments, strings, and code do not count. As in Typst, `ann@example.com` is a reference. The panel matches the keys with the works of the library of the organization.
  - The panel uses the tickets of the tickets panel, with their place from the live document. It also uses the references of `NumberLinks` (D228), and the cards that it gets for the references of the section.
  - The panel reads the text again only when the editor revision changes and the panel is open. It finds the section again at each cursor move from the stored headings.
- **Reason:** Editors and authors need the open questions, the linked tasks, and the sources of the part that they edit, in one place.
- **Other options:** The outline headings from the compilation, which need a compiled document and give the main file only. The selection or the paragraph as the scope, which gives too few results. A panel at the right of the editor, which competes with the preview.

## D230. Chat channels

- **Status:** Accepted, 2026-11-29. **Origin:** Default.
- **Decision:**
  - A channel belongs to one organization and is open to all its members. The table `chat_channels` has the name, a `general` flag, the author, and the time. A unique index on the organization and the lowercase name prevents two channels with the same name. A partial unique index permits one general channel for each organization. The server makes the general channel when it needs it, so each organization has one, also a new organization. The migration makes general for each organization and moves the earlier messages into it.
  - Each message has its channel. The live messages `Join` and `Say` have an optional `channel`, and `Joined` and `ChatMessage` have `channel` with a default. A client of 0.2 or earlier sends no channel, so it uses general. No new protocol version is necessary.
  - The hub keeps the members of each channel. A library change for an organization goes to each connection that joined a channel of that organization, one time.
  - `Said` holds a `Box<ChatMessage>`, because the channel made the message large for each `ServerMessage`.
  - The desktop joins all channels of the organization, so it can count the unread messages of each channel. It loads the list when a server document opens and each time that the chat panel opens. A new channel of a different person shows after that.
  - Private channels, direct messages, replies, files, Markdown, and a live message for a new channel come later.
- **Reason:** A team talks about different publications and subjects. One channel for all of them mixes the conversations.
- **Other options:** A new protocol version with new messages. Join only the selected channel, which gives no unread counts. Channels for each project, which do not fit subjects across projects.

## D231. Direct messages

- **Status:** Accepted, 2026-11-29. **Origin:** Default.
- **Decision:**
  - A direct conversation is a row in `chat_channels` with `direct` and a member key, which is the sorted IDs of its members. A partial unique index on the organization and the key gives one conversation for each set of members. The name index of the channels is now only for channels that are not direct. `chat_channel_members` holds the members.
  - A conversation has 2 to 9 members, and each must be a member of the organization. The user who asks is always a member. A request for a set that has a conversation gives that conversation.
  - The server gives a direct conversation only to its members, in the channel list and on `Join` and `Say`. For each member, the name is the names of the other members.
  - Live protocol 5 adds `ChannelAdded`. The hub keeps the protocol of each user connection and sends the message only to connections of version 5 or later. The desktop joins the conversation without selecting it.
  - The desktop lists the members of the organization in **Message a person**. It hides the user by the name of the session, because the session has no user ID. If the user selects a person with the same name, the server answers with the conversation with that person.
- **Reason:** Questions are often for one person. Without direct messages, the team uses a different tool for them.
- **Other options:** A separate table for direct messages, which repeats the channel code. A name for each conversation, which the members must type. A new conversation each time, which spreads one exchange over a large number of lists.

## D232. Offline queue for tickets and tasks

- **Status:** Accepted, 2026-11-29. **Origin:** Default.
- **Decision:**
  - The tickets panel and the task list send their changes through `offline_queue::request`. It sends the change to the server. If the server cannot be reached (`Problem::Unreachable`), the panel gets `Queued` with the change in place of an error. The app puts the change into the queue. Other errors, for example a refused permission, show as before.
  - A change is a serde value. The change is a new ticket, a reply, a ticket edit (state or assignee), a new task, or a task edit. Each entry has a number, the server address, the account name, and an optional refusal reason. The queue is the JSON file `offline-queue.json` in the local data folder. Tests use no file.
  - After each `Connected` event of the live session, the app sends the first waiting entry of the server and the account. After an answer, it sends the next one. An accepted change leaves the queue and updates the tickets panel or the task list. A refused change keeps its reason, and the app continues. An unreachable server stops the sequence until the next connection. One send runs at a time.
  - The status bar shows **To send** with the number of entries of the current server and account. It is in the warning color, or in the danger color if a change was refused. A bottom panel lists the entries with **Send now** and **Discard**.
  - The queue does not show the waiting tickets and tasks in their panels. A local copy of the tickets and the tasks, and a queue for chat messages and checklists, come later.
- **Reason:** Authors and editors work on trains and planes. A question that they write offline must not be lost, and must not stop their work.
- **Other options:** Retry each request in the background without a list, which hides changes that the server refuses. A local database of all tickets and tasks with a sync protocol, which is much more work for the first part. A queue in memory only, which loses the changes at a restart.

## D233. Server backups and restore

- **Status:** Accepted, 2026-11-29. **Origin:** Default.
- **Decision:**
  - `presswork-server backup --output <file>` writes one `.tar.gz` file. It contains `presswork-backup.json`, one file for each table in `tables/`, and the library files of the data folder in `blobs/`. The manifest has the format version 1, the server version, the database version (the number of the last migration), the time, and the files count. For each table, it has the columns, the rows count, and the SHA-256 digest of its data.
  - The tables come from the PostgreSQL catalog, without `_sqlx_migrations`, in the order of their foreign keys. A table comes after the tables that it refers to. `COPY ... TO STDOUT` in text format reads each table. All tables come from one transaction with `REPEATABLE READ, READ ONLY`, so they agree with each other. The library files are copied after the tables. A library file that has no row is not a problem. The server can run during a backup.
  - `presswork-server restore --input <file>` restores into an empty database and an empty `blobs` folder only. The command applies the migrations, then checks the format, the database version, the digests, and the files count. Then it reads each table with `COPY … FROM STDIN` in one transaction. It sets each identity sequence after the largest value, and moves the library files into the data folder. It removes the search index, so the server makes it again at the next start. Stop the server before a restore.
  - The database version of the backup must be the same as the version of the server. To go to a new release, restore with the old release, then start the new release.
  - No new crate. The server uses `tar`, `flate2`, and `serde_json` of the workspace. It does not need `pg_dump`.
  - Scheduled backups, a restore test, and point-in-time recovery stay for later.
- **Reason:** Each team that runs a server must be able to make a backup and restore it with one command. This must work without the PostgreSQL tools of the same version.
- **Other options:** `pg_dump` and `pg_restore`, which must have the version of the database server and do not copy the library files. A copy of the volumes, which needs a stopped database. A JSON export of each object, which must change with each migration.

## D234. Member administration

- **Status:** Accepted, 2026-11-29. **Origin:** Default.
- **Decision:**
  - The new permission `ManageMembers` is for administrators only. With it, the API lists the members with email addresses, roles, and join times (`GET /organizations/{id}/memberships`), changes a role (`PATCH .../memberships/{user}`), and removes a member (`DELETE .../memberships/{user}`). It also lists the invites that are not used and not expired (`GET /organizations/{id}/invites`), and revokes one (`DELETE .../invites/{invite}`). The invite list does not contain the tokens.
  - An organization keeps one administrator or more. A change or a removal that removes the last administrator gets `409 Conflict`. The check locks the membership rows of the administrators in the transaction.
  - When a member is removed, the hub closes all live connections of that person. The client connects again, and the server then refuses the documents and the chat of the organization. So the hub now keeps all connections of each user, and inbox messages go only to connections of protocol 4 or later.
  - In the desktop, **Members…** in the Presswork menu shows for administrators when a server connection is open. The dialog lists the members with a role list and **Remove**, which asks again before it removes. It lists the waiting invites with **Revoke**, and makes an invite with an email address and a role. It shows the token of the new invite with **Copy**. With more organizations, a list selects the organization.
  - The admin console of the web portal, the storage use, the audit log, and the job queues stay for later.
- **Reason:** Administrators add and remove persons and change roles without a terminal on the server.
- **Other options:** Server commands only, which need access to the server. A web page, which needs the web portal first. Remove the last administrator and let the server operator add one, which can leave an organization that nobody can manage.

## D235. Support bundle

- **Status:** Accepted, 2026-11-29. **Origin:** Default.
- **Decision:**
  - **Make a support bundle…** in the Presswork menu makes a ZIP file with `presswork.txt` and the last 3 log files in `logs/`. `presswork.txt` gives the Presswork version, the operating system and the processor, the built-in Typst version, and the installed Typst versions. It also gives the Typst version of the project, the language, the server state with the protocol, and the time.
  - Before it shows the content, Presswork replaces the path of the project folder with `[project]`, the path of the home folder with `~`, and email addresses with `[email]`. It replaces each path in its normal form, with forward slashes, and with the doubled backslashes of JSON. The logs already contain no document text, passwords, or tokens (D53).
  - A dialog shows the summary and the names and sizes of the log files. **Save…** asks for the place of the file. Presswork sends nothing.
  - The bundle contains no settings, because the desktop has no settings file yet. It contains no server address and no project name.
- **Reason:** A person who reports a problem must give the versions and the logs quickly, without private data.
- **Other options:** Copy the log folder by hand, which gives the private paths. An automatic upload, which the design does not permit. All 14 log files, which make a large file with old entries.

## D236. Invites and password resets in the desktop

- **Status:** Accepted, 2026-11-29. **Origin:** Default.
- **Decision:**
  - The server dialog has three forms. **Use an invite** shows the server address, the invite token, the name, and the password, and **Join** accepts the invite. **Use a reset token** shows the server address, the reset token, and the new password, and **Set password** sets it. **Back to sign-in** returns to the sign-in form.
  - After **Join**, the person is signed in at once and the dialog lists the projects, as after a sign-in. The answer of `POST /invites/{token}/accept` now has `user_name` (serde default), because a person with an account keeps the name of that account.
  - After **Set password**, the dialog shows the sign-in form with a note. The email address is not part of the reset form, because the token identifies the user.
  - The client accepts a token only with its prefix (`pwi_` or `pwr_`) and only letters, digits, and `_`. The token goes into the request path. Spaces at the start and the end are removed. A wrong token shows a message at once.
  - The dialog forgets the token and the password when it closes.
- **Reason:** Each new member and each forgotten password used a curl command. Most authors and editors do not use a terminal.
- **Other options:** A `presswork://` link that opens the app, which needs URL handlers on each system. A web page of the server, which needs the web portal.

## D237. Audit log of administration

- **Status:** Accepted, 2026-11-29. **Origin:** Default.
- **Decision:**
  - The table `audit_events` keeps one row for each administration event of an organization. A row has the action, the actor and the name of the actor at that time, the subject, a detail, and the time. The actions are `invite_made`, `invite_revoked`, `invite_accepted`, `role_changed`, and `member_removed`. The subject is the email address of an invite or the name of the member. The detail is the role, or the email address of a removed member.
  - The routes record the event after the change. If the record fails, the change stays and the server writes an error to its log. The server commands `create-organization` and `invite` record their invites with no actor.
  - `GET /organizations/{id}/audit` gives the last 200 events, newest first, to administrators (`ManageMembers`).
  - The Members dialog has the tabs **Members** and **Activity**. Activity shows each event as a sentence with the local time.
  - Sign-ins, document changes, backups, export to syslog or JSON lines, filters, and retention come later.
- **Reason:** Administrators must know who changed a membership and when, for example when a person lost access.
- **Other options:** The event in the same transaction as the change, which needs the actor in each admin function. The server log only, which administrators of an organization cannot read.

## D238. Scheduled backups

- **Status:** Accepted, 2026-11-29. **Origin:** Default.
- **Decision:**
  - The settings `backup_folder`, `backup_time`, and `backup_keep` (and `PRESSWORK_BACKUP_FOLDER`, `PRESSWORK_BACKUP_TIME`, `PRESSWORK_BACKUP_KEEP`) turn on a backup each day. Without a folder, or with an empty folder variable, there are no scheduled backups. The time is `HH:MM` in UTC, 03:00 by default. The server keeps the last 7 files by default.
  - At the time, the server writes `presswork-<UTC time>.tar.gz` with the same code as `backup` (D233). Then it reads the file again and checks the manifest, the digests, and the files count. Then it removes the oldest files with this name pattern over the count. Other files in the folder stay. The log gets one entry for each backup, or an error.
  - `presswork-server check-backup --input <file>` does the same check for one file. It reads the archive as a stream, writes nothing, and needs no database.
  - The check does not restore into a temporary database, because the database user often cannot make databases. A full restore test stays for later.
  - The Docker Compose file passes the three variables. Without `PRESSWORK_BACKUP_FOLDER` in `.env`, scheduled backups are off.
- **Reason:** A backup that a person must remember is often missing when it is necessary.
- **Other options:** A cron job or a systemd timer with `presswork-server backup`, which each operator must make and which does not remove old files. Backups to object storage, which needs credentials and a new crate.

## D239. Administration panel

- **Status:** Accepted, 2026-11-29. **Origin:** Default, from a requirement of the project owner.
- **Decision:**
  - **Administration…** in the Presswork menu replaces **Members…**. It shows a panel in the main area in place of the workspace, with a side bar. The side bar has the organization, as a list when the user administers more than one. It also has the sections **Overview**, **Members**, **Invites**, and **Activity**, and **Close**. A workspace tab or Escape also closes it. While it is open, no workspace tab shows as selected.
  - **Overview** shows the counts of the organization from `GET /organizations/{id}/overview` (`ManageMembers`): members, administrators, waiting invites, projects, documents, open tickets, library works, library files, and library storage. A note shows the number of files that wait for OCR or that failed. One SQL query with subqueries makes the counts.
  - The panel loads the overview, the members, the invites, and the activity together. After each change, it updates its list at once and loads all four again, so the counts and the activity stay correct.
  - The text and the logic of the members, the invites, and the activity are those of D234 and D237.
  - Server-wide pages need a server administrator role, which does not exist yet. These pages show all organizations, all users, the server health, the job queues, and the backups. They come later.
- **Reason:** Administrators need one place for the state and the people of an organization. A small dialog did not have space for more sections.
- **Other options:** A ninth workspace tab, which is not a stage of a publication. A web page of the server, which needs the web portal. Separate dialogs for each part.

## D240. Server administrators

- **Status:** Accepted, 2026-11-30. **Origin:** Default, from a requirement of the project owner.
- **Decision:**
  - The column `users.server_admin` marks server administrators. The command `presswork-server server-admin --email <address>` gives the role, and `--remove` removes it. The command can remove the last server administrator, because the operator can give the role again. In the API, a change that removes the last server administrator gets `409 Conflict`.
  - `GET /api/v1/me` gives the ID, the name, the email address, and the server role of the user of the session. The desktop reads it after the sign-in. An older server without the route gives no server role.
  - These routes are for server administrators only. Other users get `403`.
    - `GET /server/overview` gives the version, the database version, and the start time. It gives the counts of organizations, users, server administrators, sessions used in 30 days, and library files. It also gives the library storage, the jobs that wait, run, or failed, and the state of the backup folder.
    - `GET /server/organizations` gives all organizations with their counts. `POST /server/organizations` makes a new organization with an invite for its first administrator, and the audit log of the new organization records it.
    - `GET /server/users` gives 1000 users or fewer, with the organization count, the server role, and the last use of a session.
    - `PATCH /server/users/{id}` sets the server role.
    - `POST /server/users/{id}/password-reset` makes a reset token, as the `reset-password` command does.
    - `GET /server/jobs` gives the last 200 failed jobs with their errors.
  - The server reads the backup state from the backup folder at each request. The state is the number of backup files, and the name, the size, and the time of the newest one.
  - In the desktop, the Administration panel (D239) shows the group **Server** with **Server**, **Organizations**, **Users**, and **Jobs** for server administrators. **Administration…** shows also for a server administrator who administers no organization. The pages show the new invite token and the new reset token with **Copy**.
  - The panel does not start a failed job again, because the job must also reset the state of its library file. A member uploads the file again in Research. Server actions do not go to an audit log of the server yet.
- **Reason:** The operator of a server must see its state and manage organizations and users without a terminal.
- **Other options:** An administrator role in each organization only, which cannot make organizations. A first user that is a server administrator automatically, which a person who connects first could take. Server-rendered pages, which need the web portal.

## D241. Existing Typst folders and crash reports

- **Status:** Accepted, 2026-12-01. **Origin:** Default.
- **Decision:**
  - When a folder without `presswork.toml` has Typst files, the note offers **Make it a project**. Presswork writes nothing before the click. `Project::adopt` writes `presswork.toml` with the name of the folder and the main file. `Project::main_candidate` picks `main.typ`. If there is no `main.typ`, it picks the one Typst file at the top of the folder, or the one Typst file in the whole folder. If there are more, it picks the first file whose name no other Typst file contains. Else it picks the first file by name. The manifest has `main` only when the main file is not `main.typ`.
  - A panic hook writes `crash-<UTC time>.log` in the log folder at once. The file has the version, the system, the thread, the place, the message, and the backtrace. The hook also writes the error to the log. It also writes the marker file `last-crash`. At the next start, the app removes the marker and shows a note with **Make a support bundle**.
  - The support bundle contains the last 3 daily logs and the last 3 crash reports, with the same removal of paths and email addresses (D235).
  - Presswork sends nothing. Automatic crash reports to a service need a decision about privacy first.
- **Reason:** Most Typst users come with existing folders, and the note asked them to write a file by hand. A crash without a record cannot be fixed.
- **Other options:** Make the manifest automatically, which changes a folder (and its Git state) without a question. Keep the projects without a manifest, which the manifest of D91 does not permit. A crash dialog in the same process, which can fail after a panic.

## D242. The first real-server check

- **Status:** Accepted, 2026-12-01. **Origin:** Default.
- **Decision:**
  - On 2026-12-01 the server ran on Windows against PostgreSQL 17 in Docker, with the image digest of the Compose file. All 243 server tests passed against it. The guide steps worked: `create-organization`, accepting the invite, `server-admin`, `backup`, `check-backup`, and `restore` into a new database, and a sign-in on the restored server. A second restore into the same database was refused.
  - The smoke test (refer to [Delivery](delivery.md)) passed against the running server.
  - The check found that a team could not make a project in the desktop. Administrators now have **Name of a new project** and **Make project** in the server dialog. When they administer more than one organization, they also get a list of organizations. The client has `create_project`. Members see a text that says to ask an administrator.
  - Server commands other than `serve` write an error as one plain line, `presswork-server: <error>`, in place of a JSON log line.
  - The Compose steps with the container image were not run, because the image needs a Linux binary from a release. CI builds the image.
- **Reason:** The team functions had only tests with an in-process server. A real start finds gaps between the parts and in the guide.
- **Other options:** A check in CI with a second job that starts the binary, which costs CI time on each push. A check with the desktop app, which needs screen control.

## D243. Linux builds on Ubuntu 22.04

- **Status:** Accepted, 2026-12-01. **Origin:** Default.
- **Decision:**
  - The build workflow builds the desktop and the server for Linux on the `ubuntu-22.04` and `ubuntu-22.04-arm` runners. It does not use Ubuntu 24.04. This replaces the runner part of D166.
  - `check-glibc.sh` reads the glibc symbol versions of a program. The checks of the Linux packages and of the server archive fail when a program needs a glibc after 2.35.
  - The service check now uses the OCRmyPDF and PostgreSQL of Ubuntu 22.04. The server image stays on Ubuntu 24.04 (D162), and the program from Ubuntu 22.04 starts there.
  - The CI test jobs stay on Ubuntu 24.04.
- **Reason:** With glibc 2.39, the packages did not start on Ubuntu 22.04 and Debian 12. A large number of users and servers have these systems. A build in a container or with a cross linker needs more tools and more CI time.
- **Other options:** A Debian 12 container for the build, which cannot run Docker for the image check. `cargo-zigbuild` with a glibc version, which adds Zig to CI. GitHub can remove the Ubuntu 22.04 runners after April 2027. Then the container is the next option.

## D244. Update check at start

- **Status:** Accepted, 2026-12-01. **Origin:** Default.
- **Decision:**
  - At each start, the desktop reads the releases of `getpresswork/presswork` from the GitHub API with the client of the Toolchains panel. The newest release after the running version becomes a note with **Open the release page**. A release with a pre-release part, for example `0.4.0-rc.1`, counts only when the running version also has one. Tags that are not versions, for example `nightly`, do not count.
  - The note does not replace a different note, for example the crash note. The log always gets an entry.
  - A failed check writes a debug log entry and shows nothing.
  - `PRESSWORK_UPDATE_CHECK=off` (or `0`, `false`) stops the check.
  - The request contains only the user agent with the version, as the other GitHub requests (D24 stays true).
- **Reason:** Without a check, users stay on old releases with known bugs, because the packages do not update themselves.
- **Other options:** A self-update, which needs signed packages first. A check once a day with a state file. A setting in the app, which needs a settings file that Presswork does not have yet.

## D245. The session stays after a restart

- **Status:** Accepted, 2026-12-02. **Origin:** Project owner (the crates). Default (the details).
- **Decision:**
  - The desktop keeps the server address, the session token, and the user name as one JSON entry in the credential store of the system. The service is `io.github.getpresswork.Presswork` and the account is `server-session`. The crates are `keyring-core` with `windows-native-keyring-store` (Windows Credential Manager), `apple-native-keyring-store` with the `keychain` feature (macOS Keychain), and `zbus-secret-service-keyring-store` with `rt-async-io-crypto-rust` (Secret Service on Linux and other Unix systems). Each platform compiles only its store.
  - A sign-in, an accepted invite, and a resumed session save the entry. At start, Presswork reads the entry and connects without a sign-in. The server dialog then shows the projects.
  - The server dialog has **Sign out**. It removes the entry, ends the current session on the server (`GET /api/v1/sessions`, then `DELETE` of the current one), and closes an open server document.
  - An `unauthenticated` answer is the problem "The session ended. Sign in again." When the project list gets it, Presswork removes the entry and the connection.
  - The calls to the credential store run on a blocking thread, because the Secret Service can show a dialog to open the keyring.
  - When the store is not available, Presswork logs a warning and keeps the session only while it runs, as before.
  - Tests use a store in memory. One ignored test writes and removes a test entry in the real store. It passed on Windows on 2026-12-02.
- **Reason:** Users must not sign in after each start. The design always put the token in the credential store (refer to [Server](server.md)).
- **Other options:** `keyring` 4.2, which adds a wrapper layer. A token file in the data folder, which other programs of the user can read.

## D246. Export and completion with a pinned Typst version

- **Status:** Accepted, 2026-12-02. **Origin:** Default. It replaces the export rule of D182.
- **Decision:**
  - When the pin of the project selects an installed Typst program (D98), that program does the export. It runs `typst compile -` with the text of the main file on standard input, and with `--root` and `--format`. It adds `--ppi` for PNG files, and `--pdf-standard` with the standards separated by commas. Like the preview, it uses the unsaved text of the main file only.
  - The program writes into a temporary folder. Presswork then names the files with the profile, writes them into the project folder, and writes the build report. In the report, `engine` is `program`, `typst` is the version of the program, `fonts` is empty, and `pages` is `null` for a PDF file.
  - A failed export shows the first error of the program. The time limit of an export is 10 minutes.
  - Presswork does no preflight with a program, because preflight needs the document model of the built-in engine. The Publish workspace says so.
  - Completion, tooltips, and go to definition use the built-in engine on the source text, without a document. Jumps, the outline, the QA report, the guides, and page compare stay available only with the built-in engine.
  - `presswork-cli` still uses only the built-in engine.
- **Reason:** Users with an older document could see the pages but could not export them. Completion needs only the syntax and the standard library, so the built-in engine gives good results for most text.
- **Other options:** Export of the main file on disk, which ignores the text in the editor. Preflight from the PDF file of the program, which needs a PDF parser. No completion with a program, as before.

## D247. Email for invites and reset tokens

- **Status:** Accepted, 2026-12-02. **Origin:** Project owner (the `lettre` crate). Default (the details).
- **Decision:**
  - The server sends email through SMTP with `lettre` 0.11. It uses rustls, the ring provider, and the certificate roots of the system, the same as the database connection. The settings are `smtp_url`, `mail_from`, and `public_url`, each with a `PRESSWORK_` environment variable. Without `smtp_url`, email is off. With it, `mail_from` must be a valid address, or the server does not start. The debug text of the settings hides the SMTP URL, because it contains the password.
  - The server sends plain text email in English. It sends an invite made through the API, also the first invite of a new organization. It also sends a reset token that a server administrator makes. The answers `CreatedInvite` and `ResetLink` get `emailed`, which is `false` when an older server does not send it. The desktop then shows "The server sent this token to …". It still shows the token with **Copy**.
  - `POST /api/v1/password-resets` with an email address asks for a reset token. The answer is `202` for each address, and the server sends the token only to the address of an account. Each request counts against limits of 5 for each email address and 20 for each network in 15 minutes. These limits are separate from the sign-in limits. Without email, the answer is `503` with the code `mail_off`. The server dialog has **Forgotten password** for this.
  - The server sends each email on a separate task after the answer. A failure writes a warning without the token. The server commands still print the tokens and send no email.
  - Tests use an outbox in memory. One test sends through a fake SMTP server on a local port.
  - `deny.toml` permits the license `0BSD`, because `quoted_printable`, a dependency of `lettre`, uses it. 0BSD is Open Source Initiative (OSI) approved and gives more permissions than MIT.
- **Reason:** New members must get invites, and users must get new passwords, without an administrator who copies tokens. A request for a reset must not show which addresses have accounts.
- **Other options:** `mail-send`. Email from the commands too. A link in the email that opens the desktop application, which needs a URL scheme. HTML email.

## D248. Signatures for the Windows and macOS packages

- **Status:** Accepted, 2026-12-03. **Origin:** Default.
- **Decision:**
  - The release workflow signs the Windows program and the MSI file with Azure Artifact Signing, through `Azure/artifact-signing-action` v2.0.0, pinned by its commit. The action does not support Windows Arm runners. So a separate job signs the Arm packages on an x64 runner, and another job checks them on an Arm runner.
  - The release workflow signs the macOS app and the DMG file with a Developer ID Application certificate, with the hardened runtime and a time stamp. Then it notarizes the DMG file with an App Store Connect API key and staples the ticket. It uses only the tools of the macOS runner.
  - Each signing step runs only when its secrets exist. Without them, the build makes the same packages as before. The nightly build does not get the secrets. The project does not have the accounts yet, so the releases have no signatures until then.
  - When the signing runs, the package checks also make sure that the signatures are valid and have a time stamp. They also make sure that Gatekeeper accepts the DMG file.
  - [Delivery](delivery.md) shows which accounts to get and which secrets and variables to add.
- **Reason:** SmartScreen and Gatekeeper warnings stop a large number of new users. Artifact Signing costs less than an OV or EV certificate, and Microsoft keeps the private key, so the project needs no hardware key. Artifact Signing is available only to organizations and persons in some countries. If the user cannot get it, an OV certificate in a cloud key store is the next option. Apple requires a Developer ID signature and notarization for apps from outside the App Store. An API key does not use the password of a person.
- **Other options:** An OV or EV certificate from a certificate authority, with a hardware key or a cloud key store. SignPath Foundation for open source projects, which needs an application and a review. Notarization with an Apple ID and an app-specific password. Signatures also for the nightly build.

## D249. Sessions and access tokens in the desktop

- **Status:** Accepted, 2026-12-03. **Origin:** Default.
- **Decision:**
  - **Account…** in the Presswork menu shows while a server connection is open, also for members who administer nothing. It opens the panel of D239 at the new group **Account**, with the sections **Sessions** and **Access tokens**. The group is the first group of the panel for each person. Without other groups, the title of the panel is "Account".
  - **Sessions** lists the sessions of the user (`GET /api/v1/sessions`): the device, the sign-in time, and the time of the last use. **This device** marks the current session. Each other session has **Sign out** (`DELETE /api/v1/sessions/{id}`). The current session has no button, because **Sign out** in the server dialog also removes the saved session (D245).
  - **Access tokens** lists the personal access tokens (D149, D151) with the time they were made, the end of their validity, and the last use. **Make token** needs a name. The validity is 30 days, 90 days (the default), 1 year, or no end date. The new token shows one time with **Copy**. **Revoke** removes a token at once, as **Revoke** of an invite does.
  - The client gets `sessions`, `end_session`, `access_tokens`, `create_access_token`, and `revoke_access_token`. `sign_out` now uses the first two. The server does not change.
- **Reason:** The roadmap puts sessions and devices into milestone 3, and D149 left the token screen for later. A person with a lost laptop must end its session without an administrator. Scripts need tokens, and the person must not use curl to make one.
- **Other options:** A separate dialog for the account. Sessions and tokens in the server dialog, which already has three forms. A token without an end date as the default.

## D250. Password change in the account

- **Status:** Accepted, 2026-12-03. **Origin:** Default.
- **Decision:**
  - `POST /api/v1/me/password` with `current_password` and `password` changes the password of the user. Only a session can do it. An access token gets status 403. A wrong current password gets 401 with the code `wrong_credentials`. A new password needs 12 characters or more, as at sign-up.
  - A password change counts against the sign-in limits of D148 for the email address of the user and for the client address.
  - In one transaction, the server stores the new hash and ends all the other sessions of the user. It also deletes all the access tokens of the user. The session that made the change stays. A reset token (D236) also ends all sessions.
  - The panel of D249 gets the section **Password** with the current password, the new password, and the new password again. **Change password** is available only when the two new passwords are the same and have 12 characters or more. After the change, the panel says that the other devices are signed out and the tokens are revoked.
- **Reason:** A person who thinks that someone knows the password must change it without an administrator and without a reset token. A changed password must lock out each device and script that used the old one, because one of them can be the cause. An access token must not change the password, because a script must not take over the account.
- **Other options:** Keep the access tokens after a change. Ask for a choice of the sessions to end. A change without the current password from a session, which a stolen session could use.

## D251. Summary emails of unread notifications

- **Status:** Accepted, 2026-12-03. **Origin:** Default.
- **Decision:**
  - Migration 22 adds `summary_email` (`off`, `daily`, or `weekly`, default `daily`) and `summary_sent_at` to `users`, and `emailed_at` to `notifications`.
  - `Me` gets the optional `summary_email`. An older server does not send it, and the desktop then says that the server cannot send summaries. `PATCH /api/v1/me` with `MeChange` changes it.
  - When email is on (D247), a task checks every 15 minutes. A user gets an email for notifications that are unread for one hour or more and not sent yet. The last summary must be 23 hours old or more (6 days and 23 hours for `weekly`). The email lists 50 notifications or fewer, oldest first. Each has the person, the event, the ticket number, the project, the file, the quoted text, and the start of the comment. Then the server marks all these notifications as sent, also the ones that the email does not list.
  - The email is plain text in English, as in D247. It shows how to change the setting.
  - The Account panel (D249) gets the section **Email** with **Each day**, **Each week**, and **No email**.
- **Reason:** Authors and editors who get a ticket do not always keep Presswork open, so an assignment can wait for days. One email each day keeps them informed without one email for each event. The hour of delay keeps the email away from persons who read the notification in the application. The default is on, because a person who does not open the application also does not find the setting.
- **Other options:** One email for each notification. A summary at a fixed time of day, which needs the time zone of each person. The setting off by default. A link in the email that turns off the summaries, which needs a signed token and a web page.

## D252. Chat replies

- **Status:** Accepted, 2026-12-03. **Origin:** Default.
- **Decision:**
  - Migration 23 adds `reply_to` to `chat_messages`, with a reference to the message and a delete in cascade.
  - Live protocol 6 adds `reply_to` to `Say` and to `ChatMessage`, `replies` to `ChatMessage`, and the client and server messages `Thread`. A reply must answer a message of the same channel that is not a reply. Otherwise the answer is `invalid_request`.
  - `Joined` gives only the messages that are not replies, each with the number of its replies. `Thread` gives the first 500 replies of a message, only to a connection that joined its channel.
  - The hub sends a reply only to connections of protocol 6 or later. Other messages go to all connections as before.
  - In the desktop, a click on **Reply** or on the number of replies opens the thread in the chat panel, in place of the channel. The input then sends replies. A new reply increases the number of its message and counts as unread in a channel that is not selected. A new connection asks for the open thread again.
- **Reason:** Teams talk about different subjects in one channel. A reply keeps the discussion of one message together, and the channel stays short. One level of replies is sufficient for chat and keeps the view simple.
- **Other options:** Replies as quotes in the channel. Nested replies. Threads in a separate column, which does not fit the height of the panel. Notifications for replies, which can come later with the inbox for chat.

## D253. Unread chat counts on the server

- **Status:** Accepted, 2026-12-03. **Origin:** Default.
- **Decision:**
  - Migration 24 adds `chat_reads` with the channel, the user, and the read time. The first `Join` of a channel adds a row with the current time. So the old messages of a channel are not unread for a new member.
  - Live protocol 6 adds `unread` to `Joined`: the number of messages and replies of other persons after the read time. The client message `Read` with the organization and the channel sets the read time to now. The client must join the channel first.
  - The desktop sends `Read` when the chat panel is open and the channel is selected. It sends it when the panel opens, when the person selects a channel, and when a message arrives in the shown channel. The **Chat** button in the status bar shows the sum of the unread counts.
- **Reason:** Before this decision the desktop counted unread messages only while it was open. So a person who restarted Presswork did not see the messages that came while it was closed. A person who uses two computers also read the same messages two times.
- **Other options:** A read position as the ID of the last read message, which needs an order of the IDs. A count in the client only. A `Read` for each message.

## D254. Private channels

- **Status:** Accepted, 2026-12-03. **Origin:** Default.
- **Decision:**
  - Migration 25 adds `private` to `chat_channels`. A direct conversation or general cannot be private. A private channel keeps its members in `chat_channel_members`, as a direct conversation does (D231).
  - `Channel` and `NewChannel` get `private`, with the default `false`. The user who makes a private channel is its first member.
  - `POST /api/v1/channels/{id}/members` with `NewChannelMembers` adds members. Only a member of the channel can add members, and each new member must be a member of the organization. The server sends `ChannelAdded` to each new member.
  - The name of a private channel is in the same name index as the other channels of the organization. So a person who makes a channel can learn that a private channel with that name exists.
  - In the desktop, **Private** below the channel name makes a private channel. The list and the title show a lock. The members show below the title, and **Add a person** adds a member. A member cannot leave or remove members yet.
  - The server gives `ChannelAdded` to connections of protocol 5 or later. Before this decision, the server sent it only to connections of the newest protocol. So clients of release 0.3.0 did not get new direct conversations at once.
- **Reason:** An organization has staff and authors. The staff of a publisher must discuss contracts, costs, and reviews without the authors. Direct conversations have a maximum of 9 members and no name, so they do not fit a team.
- **Other options:** Channels for each role, which needs roles in the chat. A separate name index for private channels. Removal of members in the same change.

## D255. Leave a private channel and remove members

- **Status:** Accepted, 2026-12-03. **Origin:** Default.
- **Decision:**
  - `DELETE /api/v1/channels/{id}/members/{user}` removes a member from a private channel. Each member can remove each member, also the user. The last member cannot leave, so that a private channel always has a member. The answer is then `409`.
  - Live protocol 6 adds `ChannelRemoved` with the organization and the channel. The hub removes the live connections of the person from the channel and sends `ChannelRemoved` to its connections of protocol 6. A connection of protocol 5 only gets no more messages of the channel.
  - The desktop keeps the user ID from `Welcome`. In a private channel, **Remove a person** lists the other members, and **Leave** removes the user. On `ChannelRemoved`, the desktop removes the channel, its messages, and its unread count, and shows general.
- **Reason:** The members of a team change. A freelance editor whose contract ends must not read the next discussions of the staff. D254 did not let a member go.
- **Other options:** Only the person who made the channel can remove members, which stops when that person leaves. Delete a private channel when its last member leaves. Close all live connections of the removed person, as for a removed member of the organization.

## D256. Chat messages over HTTP and in the offline queue

- **Status:** Accepted, 2026-12-03. **Origin:** Default.
- **Decision:**
  - `POST /api/v1/channels/{id}/messages` with `NewChatMessage` (the text and an optional `reply_to`) writes a message to a channel that the user can use. The server sends it with `Said` to the live members of the channel and gives `201` with the `ChatMessage`. `ChatMessage` is now in the OpenAPI document.
  - Without the live connection, **Send** in the chat panel puts the message into the offline queue (D232). The entry is `chat_message`, with the channel and the open thread. Then it empties the field. The queue sends it with the new route when the connection comes back.
  - A waiting message does not show in the channel. It shows in the panel of the offline queue as **Chat message:** and its start.
- **Reason:** A writer on a train writes an answer and clicks **Send**. Before this decision the text stayed in the field and went away when the writer closed Presswork. With the route, scripts can also write to a channel, for example a build.
- **Other options:** Send the queue over the live connection, which needs the queue in the live session. Show the waiting messages in the channel with a mark, which needs local IDs for messages.

## D257. Chat mentions in the inbox

- **Status:** Accepted, 2026-12-03. **Origin:** Default.
- **Decision:**
  - Migration 26 adds `message_id` to `notifications`, with a reference to the chat message and a delete in cascade. `ticket_id` can be empty. Each notification has a ticket or a chat message, but never both. The kind `chat_mentioned` is new.
  - When a chat message or a reply has `@` and the name of a person who can read the channel, that person gets a notification. The author does not get one. The same rule finds the names as in tickets (D225). Messages from the live connection and from `POST /api/v1/channels/{id}/messages` both make notifications.
  - `Notification` gets `chat`, with the organization, the channel, the channel name, and the message. The ticket fields of a chat notification are empty. A notification for a ticket has no `chat` field, as before.
  - `GET /api/v1/notifications` gives chat notifications only with `?chat=true`. The hub sends `Notified` for a chat notification only to connections of protocol 6. So clients of release 0.3.0 do not get a notification that they cannot open.
  - The email summary (D251) also contains chat mentions, with the channel name and the start of the message.
  - In the desktop, the inbox shows **wrote your name in the chat** and the channel name. A click opens the chat panel at the channel.
- **Reason:** A person who is not in the chat at the time does not see a question to them. Before this decision, a name in the chat did not notify the person, but a name in a ticket did. Editors use the chat for short questions to the author, and the author must see them.
- **Other options:** A separate inbox for the chat. A notification for each message in a direct conversation. Show the message in its thread when the notification opens, which needs a jump to a message.

## D258. Files in the chat

- **Status:** Accepted, 2026-12-04. **Origin:** Default.
- **Decision:**
  - A chat message can have one file. Migration 27 adds `file_id`, `file_name`, `file_type`, and `file_size` to `chat_messages`. The four columns are all empty or all set.
  - `POST /api/v1/channels/{id}/files` takes the content in the body, the name and an optional `reply_to` in the query, and the media type in `Content-Type`. The limit is 64 MiB, as for library files. The server keeps only the last part of the name, with 1 to 255 characters. A media type that is not valid becomes `application/octet-stream`.
  - The text of a file message is the file name. So the clients of release 0.3.0 show the name, and the live protocol does not change. `ChatMessage` gets `file`, which older peers do not read.
  - `GET /api/v1/chat-files/{id}` gives the content to the persons who can read the channel, with `Content-Disposition: attachment` and `X-Content-Type-Options: nosniff`. So a browser does not show an HTML file from a member as a page of the server.
  - The server keeps the content in the blob store of the library at `chat/{id}`. The backup and the restore already copy all blobs.
  - In the desktop, **Attach a file** sends the file at once to the selected channel or to the open thread. The desktop gives the media type from the extension. A file message shows the name, the size, and **Save…**, which asks for a place and writes the file there.
- **Reason:** Editors and authors send proofs, images, and contracts to each other each day. Before this decision they had to use email for each file, and the discussion of the file stayed out of Presswork.
- **Other options:** Upload first and attach the file to a message with text later, which needs a cleanup of files without a message. More than one file in a message. Files in the offline queue, which must keep a copy of each file. Previews of images in the chat panel.

## D259. Two-factor sign-in

- **Status:** Accepted, 2026-12-04. **Origin:** Default.
- **Decision:**
  - A user can turn on two-factor sign-in with time-based one-time passwords (TOTP) from Request for Comments (RFC) 6238. The codes use `HMAC-SHA1`, 6 digits, and steps of 30 seconds. Authenticator apps on phones use these values. The server accepts the code of the current step, of the step before, and of the step after. Each step works one time, because the server keeps the last step that it accepted.
  - The server code uses the crates `hmac`, `sha1`, and `data-encoding`, and the tests use the test values of RFC 6238. The desktop draws the QR code with the crate `qrcode` without its image features.
  - Migration 28 adds `totp_secret`, `totp_pending`, and `totp_last_step` to `users`, and the table `recovery_codes`. The server keeps the secret of 20 random bytes in the database. The server keeps each recovery code only as a SHA-256 hash.
  - `POST /api/v1/me/two-factor/setup` makes a new secret and gives it with an `otpauth://` link. Two-factor sign-in starts only when `POST /api/v1/me/two-factor` gets a correct code for the new secret. That answer gives 10 recovery codes of the form `xxxxx-xxxxx`, one time only. `POST /api/v1/me/two-factor/off` needs a code or a recovery code. Only a session can use these three endpoints. An access token cannot.
  - `SignIn` gets an optional `code`. When the user has two-factor sign-in and the request has no code, the server answers 401 with `code_required`. This does not count as a failed sign-in, because the password was correct. A wrong code gets 401 with `wrong_code` and counts as a failed sign-in for the limits of D148. A recovery code works one time in place of a code.
  - `Me` gets `two_factor`. The command `presswork-server two-factor-off --email <address>` turns off two-factor sign-in for a user who lost the phone and the recovery codes.
  - In the desktop, the sign-in dialog shows a code field after `code_required`. **Account… → Two-factor sign-in** sets it up with the QR code, the setup key, and a code. Then it shows the recovery codes with **Copy codes**.
- **Reason:** A team that puts the server on the internet needs more than a password. Some users use the same password for different services. TOTP needs no phone number, no email, and no service of a third party, and each authenticator app supports it.
- **Other options:** WebAuthn and passkeys, which need a browser or a platform API in the desktop. Codes by email, which need email on each server. Encryption of the secret with a key in the settings file, which can come later. Sign out the other sessions when two-factor sign-in starts. An organization rule that makes two-factor sign-in necessary for its members.

## D260. The team server on Fly.io

- **Status:** Accepted, 2026-12-04. **Origin:** Default.
- **Decision:**
  - The team server runs on Fly.io as the app `getpresswork` in Ashburn (`iad`). It has one `shared-cpu-1x` machine with 1 GB of memory and a volume of 3 GB at `/var/lib/presswork`. The database is Managed Postgres on the Developer plan. The address is `https://getpresswork.fly.dev`. The price is about 11 United States dollars (USD) each month.
  - `packaging/fly` contains `fly.toml` and a small image on top of the release image. Fly mounts a volume with the owner `root`. So the start script gives the data folder to the user `presswork`, then starts the server as that user.
  - Only one machine runs, because the live state is in the memory of the server and the volume connects to one machine. The machine does not stop when it is idle, because the scheduled backups and the summary emails run in the server.
  - The job `deploy` of the release workflow deploys each release tag with the secret `FLY_API_TOKEN`, a deploy token for this app only. Nightly builds do not go to Fly.
- **Reason:** The team has 10 persons or fewer at the same time. The Developer plan of Managed Postgres permits 20 connections, and the server uses 16 or fewer. A virtual server with Docker Compose costs about the same. But then the team must keep the operating system, TLS, and the database up to date.
- **Other options:** The Basic plan of Managed Postgres for 38 USD each month, which never pauses and keeps backups for 10 days. A Postgres machine that the project operates. A machine with 512 MB and OCR off for about 8 USD each month.

## D261. The server connection in the status bar

- **Status:** Accepted, 2026-12-04. **Origin:** Default.
- **Decision:**
  - The left end of the status bar always shows the server connection, in each workspace and on the Home tab. Without a session it shows **Not connected**. With a session it shows the server address without `https://` and the user name. The symbol and its color give the state of the live connection: green for live, yellow for connecting, and red for offline. Offline and connecting also show the word.
  - The state comes from the live connection of the session. It does not come from an open document. So the status bar is correct when no server document is open.
  - A click opens the server dialog. A tooltip shows the server, the user, and the state.
  - In a window narrower than 900 pixels, only the symbol shows, and the compile time does not show.
- **Reason:** The first user of the team server could not see if the desktop was connected. Before this decision, the status bar showed the connection only while a server document was open.
- **Other options:** A chip in the top bar. The server and the user on the Home tab only. A notification when the connection stops.

## D262. A ready invite message and a paste that fills in the form

- **Status:** Accepted, 2026-12-04. **Origin:** Default.
- **Decision:**
  - After an administrator makes an invite, **Copy invite message** puts a ready message on the clipboard. The message has the name of the organization and the steps to install Presswork and to join. It also has the server address, the token, and the end date of the invite.
  - A person can paste the full message into the token field of the server dialog. Then Presswork finds the token (`pwi_` or `pwr_`) and the server address (`http://` or `https://`) in the text and fills in the two fields. A paste of only the token works as before.
- **Reason:** The team server on Fly.io cannot send email. The administrator must give each token by hand, and each new member must also get the server address and the steps. One message gives all the data, and the paste removes typing errors.
- **Other options:** Email from the server with an SMTP provider. An invite link that opens Presswork. A QR code of the invite.

## D263. A ready message from the server commands

- **Status:** Accepted, 2026-12-04. **Origin:** Default.
- **Decision:**
  - The server commands `create-organization`, `invite`, and `reset-password` have the flag `--message`. With the flag, the command writes `Send this message to <email>:`, an empty line, and a message that the administrator can send as it is. `create-organization` writes the organization and its ID first.
  - The invite message is the same text as **Copy invite message** in the desktop application (D262). The end date is in UTC. The reset message has the steps to set a new password, the server address, and the reset token. The token and the server address are separate words, so a paste into the server dialog fills in the two fields.
  - The server address comes from `public_url` (`PRESSWORK_PUBLIC_URL`). If it is not set, the command writes the token as before and a line that asks the administrator to set the address.
  - Without the flag, the output does not change.
- **Reason:** The team server on Fly.io cannot send email, and administrators make tokens with `fly ssh console`. A flag keeps the output stable for scripts that read the token from the last line.
- **Other options:** The message in the output of each command. A different command for each message.

## D264. Off-site copies of the scheduled backups

- **Status:** Accepted, 2026-12-04. **Origin:** Project owner (the `object_store` S3 client and the setting names), with a default extension.
- **Decision:**
  - With `backup_s3_bucket` (`PRESSWORK_BACKUP_S3_BUCKET`), the server sends a copy of each scheduled backup to S3-compatible object storage, after it writes and checks the local file. The settings `backup_s3_endpoint`, `backup_s3_region` (`auto` by default), and `backup_s3_prefix` (`presswork` by default) have environment variables with the same pattern. Without a bucket, or with an empty value, there are no off-site copies.
  - The keys come only from `AWS_ACCESS_KEY_ID` and `AWS_SECRET_ACCESS_KEY`. The settings file cannot contain them. If the bucket has a value but a key is missing, the server does not start.
  - The server uses the `aws` feature of `object_store`, which the library already uses for its files. The upload is a multipart upload in parts of 8 MiB, so a large backup does not go into memory.
  - After the upload, the server removes the oldest `presswork-<time>.tar.gz` copies in the prefix folder over `backup_keep`. It does not touch other objects.
  - A failed copy does not fail the backup. The server log has an error, and the file `.presswork-offsite.json` in the backup folder keeps the last good copy and the last error. The **Server** page of the desktop application shows them.
  - The guide describes how to turn the copies on with Tigris on Fly.io (`fly storage create`, then `fly secrets set`) and with other providers.
- **Reason:** All the backups of the team server are on the one Fly volume. If the volume is lost, the backups are lost too. Object storage costs little or nothing for 7 backups of the team. The `aws` feature of `object_store` adds three crates to the lock file, and it works with Tigris, Cloudflare R2, Backblaze B2, Amazon S3, and MinIO. `fly storage create` sets the `AWS_` keys, so Tigris needs no copy of the keys.
- **Other options:** Amazon Web Services (AWS) Signature Version 4 by hand with `reqwest`, `hmac`, and `sha2`. The `rust-s3` crate. Setting names with `PRESSWORK_` for the keys too. A copy with a script outside the server, for example `rclone` on a schedule.

## D265. The presswork:// invite link

- **Status:** Accepted, 2026-12-04. **Origin:** Default.
- **Decision:**
  - An invite link has the form `presswork://join?server=<address>&token=pwi_...`. A link for a password reset has the form `presswork://reset?server=<address>&token=pwr_...`. The server address is percent-encoded. The invite message of D262 has the invite link on its own line.
  - Presswork accepts a link only if the server address starts with `http://` or `https://` and has no spaces or control characters. The token must have the prefix of the link kind (`pwi_` for `join`, `pwr_` for `reset`) and only letters, digits, and `_`. The scheme and the kind are not case-sensitive, a `/` after the kind is permitted, and other query fields are ignored. Two values for one field make the link not valid. A link that is not valid gives a notice and changes nothing.
  - A link only opens the server dialog on **Join with an invite** or **Set a new password**. It fills in the server address and the token. Presswork never signs in, joins, or sets a password from a link alone. The person must type the name and the password and select the button.
  - If a session is open, the dialog stays on the list of projects and shows the person to sign out first. After the sign-out, the form with the link data shows. This also applies when a kept session resumes after a link at the start.
  - A link on the command line goes to the running Presswork with the single-instance channel of D219, as the line `link <link>`. A start without a running Presswork opens the dialog at once.
  - The Windows installer registers the scheme `presswork` in `HKCR` with `"presswork.exe" "%1"`. The Linux desktop entry adds `x-scheme-handler/presswork` and uses `%u`, so Presswork also accepts a `file://` address and changes it to a path. macOS needs Apple Events for links and comes later. The AppImage does not register the scheme.
  - Presswork encodes and decodes the link itself, without a new crate.
- **Reason:** The team server on Fly.io cannot send email, and the administrator sends each invite by hand. A link that a person can click in a chat app is one step, and it removes typing errors. Because a link can come from any web page or message, it must never do more than fill in the form.
- **Other options:** An `https://` link to a page of the server that opens Presswork. A QR code. A link that joins at once with a name in the link.

## D266. Direct download links on the home page

- **Status:** Accepted, 2026-12-04. **Origin:** Default.
- **Decision:**
  - A small script on the home page reads the newest release from the GitHub API. It shows the version and a link to each desktop package. It also shows a button for the system of the reader (Windows, macOS with Apple silicon, or Linux).
  - Without the script, or if the API does not answer, each link goes to the newest release on GitHub. Phones get no button.
  - A test reads the links of the page and finds a file for each one in the list of release files.
  - The Linux text now specifies glibc 2.35, as D243 set.
- **Reason:** The invite message (D262) sends new team members to the home page. Before this decision, they had to select one file from 19 files on the release page.
- **Other options:** File names without the version, which `releases/latest/download/` can use. A page that the release job writes. Only the link to the releases.

## D267. Server dialog buttons without the first person

- **Status:** Accepted, 2026-12-17. **Origin:** Default.
- **Decision:** The buttons of the server dialog are **Use an invite**, **Use a reset token**, and **Forgotten password**. They replace the old names, which used the first person. The invite message, the reset email, and the server message use the new names.
- **Reason:** STE text does not use the first person. The new names describe the action.
- **Other options:** Keep the old names, which are usual on web sites.

## D268. Give tasks to persons in the desktop

- **Status:** Accepted, 2026-12-18. **Origin:** Default.
- **Decision:**
  - The task list of the Plan workspace shows the assignee of each task. **Edit** opens the details of one task below its line, with **Assign to**, **State**, and **Due date**. The server and the API had these fields from the start (D106), but the desktop could not set them.
  - A change shows at once and goes through the offline queue (D232), as the check box does. The due date is text in the form `2026-12-24`.
  - A person who gets a task from a different person gets a notification of the new kind `task_assigned`. This applies to a new task with an assignee and to a change of the assignee. A change that keeps the assignee makes no notification.
  - Migration 29 adds `task_id` to `notifications`, with a delete in cascade. Each notification has exactly one of a ticket, a chat message, or a task. `Notification` gets the optional `task`, with the organization, the project name, the task, its number, and its title.
  - `GET /api/v1/notifications` gives task notifications only with `?tasks=true`. The live protocol is now version 7, and the hub sends `Notified` for a task only to connections of version 7. The releases 0.4.0 and 0.4.1 use version 6 and refuse a notification of an unknown kind.
  - The summary email (D251) shows the number, the project, and the title of each task.
  - A click on the notification opens the Plan workspace with the tasks of that project and the details of the task. It does not open a document.
- **Reason:** A production manager gives the proofs of a cover to a person and must know that the person sees it. Before this decision, the manager could only write the name in the title of the task, and nothing told the person.
- **Other options:** A calendar to select the date, which needs a new widget. A list of the tasks of one person across all projects, which can come later. Task notifications for older clients in the form of a ticket, which they could not open.

## D269. Your tasks from all projects

- **Status:** Accepted, 2026-12-18. **Origin:** The user asked for the list. The details are Default.
- **Decision:**
  - `GET /api/v1/tasks` gives the open tasks that have the user as assignee, from all projects of the organizations of the user. Each entry has the task, the name of its project, and its organization. The earliest due date is first, and tasks without a due date are last. If a person leaves an organization, its tasks go from the list.
  - The Plan workspace shows these tasks as **Your tasks**. It does not need an open document. When a project list is also open, two buttons change between **Your tasks** and **Project tasks**. The project list stays the first view for an open document.
  - A click on a task opens the list of its project with the details of the task, as a notification does (D268). The check box uses the offline queue (D232).
  - A task that the user sets to done stays in the list until the next load. So the user can correct a wrong click.
  - A server of version 0.4.2 or earlier does not have the route. The list then asks for an update of the server. The live protocol does not change.
- **Reason:** Before this decision, a person with tasks in more than one project had to open each project to see them.
- **Other options:** The name **My tasks**, which uses the first person (D267). A filter in the project list, which shows only one project. A new panel next to the inbox. One request for each project from the desktop, which becomes slower with each new project.

## D270. Comments on tasks

- **Status:** Accepted, 2026-12-18. **Origin:** Default.
- **Decision:**
  - Each member of the organization can write comments on a task. A comment has plain text of 1 to 10,000 characters, as a comment on a ticket does. Migration 30 adds the table `task_comments`.
  - `GET /api/v1/tasks/{id}/comments` lists the comments, and `POST` adds one. `Task` gets `comment_count`, so the task list does not load the comments of each task.
  - The details of a task (D268) show the description and the comments, with a field that suggests names (D226). The line of the task shows the number of comments. A comment goes through the offline queue (D232).
  - The person who made the task, the assignee, and the other persons who wrote a comment get a notification. A mentioned member gets a notification of the kind `mentioned`, and the others get the kind `replied`. No person gets a notification for their own comment.
  - The notifications use the kinds of tickets, with `task` in place of the ticket. So the live protocol stays at version 7, and release 0.4.2 can read them. That release shows "in a ticket" for a mention in a task.
  - When a notification for the open task arrives, the desktop loads its comments again. There is no live message for a person who gets no notification.
  - A server of version 0.4.2 or earlier does not have the routes. The details then ask for an update of the server.
- **Reason:** A task had only a title in the desktop. The person who got the task could not ask a question about it or see the details. The answer went into the chat, where the next person does not find it.
- **Other options:** New kinds of notifications, which need a new protocol version and which older clients refuse. A chat thread for each task. A description that each member can edit, which does not show who wrote what. Live messages for each comment to all members. References such as `#12` in these comments with backlinks (D228), which can come later.

## D271. resvg follows Typst

- **Status:** Accepted, 2026-12-20. **Origin:** Default.
- **Decision:**
  - Presswork uses the same resvg version as Typst, as it does for hayro (D217). Typst 0.15.1 uses resvg 0.47.
  - Dependabot does not open pull requests for a new 0.x version of resvg. Patch versions still come in the weekly group.
  - When a new Typst version changes to a new resvg version, Presswork changes in the same pull request.
- **Reason:** Presswork uses resvg only in the test that draws its icons. Version 0.51 adds a second copy of the crate to the build and has a different function to read an SVG file.
- **Other options:** Upgrade to resvg 0.51 now, with two copies in the build.

## D272. Measure the performance limits in CI

- **Status:** Accepted, 2026-12-20. D367 adds a second book. **Origin:** Default.
- **Decision:**
  - The CI job "Performance" measures four of the six limits in [Quality](quality.md#performance-limits). These are the open book, the new preview after an edit, the search, and the memory.
  - The measurements are tests with the name `limits` in `presswork-typst` and `presswork-search`. They do not run with the other tests, because a debug build is much slower.
  - The tests make a book of 300 pages and 10,000 library pages from a fixed sequence of numbers. So each run has the same data.
  - For a repeated operation, the test compares a slow result with the limit. This is the 90th percentile of 50 edits and the 95th percentile of 200 searches. An average hides the slow results.
- **Reason:** The design book had limits from the start, but nothing measured them. The project asks for the speed of a commercial product, so a slower release must be visible before the users see it.
- **Other options:** The crate `criterion`, which adds a dependency and compares with an earlier run on the same computer. The runners of CI are different computers each time. A limit for each crate, which shows less of what a person sees.

## D273. Mutation tests for the core crates each week

- **Status:** Accepted, 2026-12-20. **Origin:** Default.
- **Decision:**
  - The workflow "Mutation tests" runs `cargo-mutants` each Saturday, and at any time by hand. It changes one part of the code at a time and runs the tests of the crate. If no test fails, the change is a missed mutant.
  - It examines the crates without an interface or a server: `presswork-domain`, `presswork-project`, `presswork-search`, `presswork-sync`, and `presswork-text`.
  - The summary of each run lists the missed mutants. A missed mutant does not stop a change or a release.
- **Reason:** The line coverage (D216) shows that a test runs a line. It does not show that a test examines the result. An error in the permission check or in the text model can damage the work of a team.
- **Other options:** Mutation tests for each change, which take too long. Mutation tests for the interface crate, where most missed mutants are small details of a view. A limit that stops a change, which can come when the results are stable.

## D274. Keep the results of three compilations

- **Status:** Accepted, 2026-12-20. D368 replaces the count of compilations with a count of layouts. **Origin:** Default.
- **Decision:**
  - After a compilation that gives a document, the engine keeps the cache entries that the last three compilations used. Before, it kept the last ten.
  - After a compilation with errors, it keeps the last ten. A person who types a function call makes some compilations with errors. The layout of the book must stay in the cache during that time.
- **Reason:** The first run of the performance job (D272) showed the problem. A book of 300 pages used 321 MiB after it opened, and each edit added 118 MiB. After ten edits, the process used 1.5 GiB, and the limit is 1 GiB.
- **Other options:** Keep one compilation, which makes an undo slow. Remove entries when the memory is above a limit, which the `comemo` crate cannot do. A higher limit in the design book, which does not help a person with a small computer.

## D275. The look of JetBrains Islands, with Adwaita as a second color scheme

- **Status:** Accepted, 2026-12-21. **Origin:** Project owner.
- **Decision:**
  - Presswork gets the look and the layout of the Islands theme of the JetBrains development tools. Panels are rounded islands with gaps between them. The tabs are the same. A strip of icons on each side opens the panels.
  - Islands Light and Islands Dark replace the paper colors and the oxblood accent of D79. The old colors go away.
  - The home page, the user guide, and the design book also use the Islands colors.
  - Adwaita Light and Adwaita Dark are a second color scheme, with the colors of the Linux desktop theme of that name. They change only the colors.
  - The Lucide icons of D80 stay.
  - Where a color of a source has a contrast below 4.5:1 for text, Presswork uses a color near it that has sufficient contrast.
- **Reason:** The project owner wants this look. The color values of Islands come from a source with the Apache License 2.0, which is also the license of Presswork.
- **Other options:** The Islands colors without the layout. The JetBrains icons also, which could make Presswork look like a JetBrains product. The old colors as a third scheme.

## D276. The table builder

- **Status:** Default, 2026-12-21.
- **Decision:**
  - The table builder is a dialog with a grid of text fields. **Table…** in the Presswork menu opens it.
  - It reads a table from the syntax tree of the source, and it opens only a table that it can write again without a loss.
  - The builder sets the text, the alignment, and the width of each column. It can also merge cells.
- **Reason:** A person who writes a book types each table by hand now, and one missing comma moves all cells. Most tables in books are a header and rows of text.
- **Other options:** Read the compiled table, which gives merged cells but not the source of each cell. A grid in the preview, which needs much more work. A separate file for each table, which other Typst tools do not know.

## D277. The page design dialog

- **Status:** Default, 2026-12-21.
- **Decision:**
  - The first version of the style panel is a dialog. **Page design…** in the Presswork menu opens it.
  - It changes the `set` rules at the start of the open file. The project gets no separate style file.
  - It writes a change into the source at that time, so the changes of a different person stay.
- **Reason:** Each book starts with the page size, the margins, and the font. A person must know the names of these rules in Typst now. Most Typst documents have these rules at the start of the main file, so a separate style file does not help them.
- **Other options:** A panel next to the editor, which always needs space. A person changes these values mostly at the start of a book. A separate style file, which changes the structure of the project.

## D278. The math builder

- **Status:** Default, 2026-12-21.
- **Decision:**
  - The math builder is a dialog with a field for Typst math, a palette of symbols, and a preview. **Equation…** in the Presswork menu opens it.
  - A click on a symbol writes its Typst name, for example `alpha`. A test compares each symbol with its name.
  - The application loads the math font that is part of the Typst engine, so the palette shows each symbol on all systems.
- **Reason:** The names of the symbols are the difficult part of Typst math for a new user. The field with Typst math shows the names, so a person learns them.
- **Other options:** A visual editor in which each part of an equation is a box, which needs much more work. The symbols themselves in the source, which are difficult to type and to search.

## D279. The Vim keys

- **Status:** Default, 2026-12-21.
- **Decision:**
  - **Vim keys** in the Presswork menu sets the Vim mode on or off. It is off at first. Presswork keeps the selection in the file of the color scheme.
  - The Vim mode is a state machine in `presswork-editor`. A key goes in, and editor actions come out. The Vim mode does not change the text itself.
  - The selection of the editor stays the only selection. The Vim mode calculates its cursor from it.
  - The shortcuts with Ctrl keep their function in Presswork, except Ctrl+R and Ctrl+[.
- **Reason:** Undo, suggestions, and live editing operate on editor actions, so they need no code for the Vim keys. Technical writers know the Vim keys, and the other users do not see them.
- **Other options:** An embedded Neovim, which needs a second program and a second copy of the text. A crate for the Vim keys, which has its own text buffer.

## D280. Import of bibliographies into the library

- **Status:** Default, 2026-12-21.
- **Decision:**
  - The library imports BibTeX and BibLaTeX files (`.bib`) and Hayagriva files (`.yml` and `.yaml`). The `hayagriva` crate reads them, as Typst does.
  - Each entry becomes a work with one edition. The work keeps all fields of the entry, for example the journal, the volume, and the pages.
  - The bibliography of a document starts with these fields. The title, the creators, and the data of the standard edition replace them only if a person changed them.
  - An import changes a citation key to the rules of Presswork. For example, `Knuth:1984` becomes `knuth-1984`.
  - `hayagriva` refuses a BibTeX file with one malformed entry. Then Presswork reads the file again, one entry at a time, with the `@string` definitions before it. It imports the good entries and shows the keys of the others.
- **Reason:** Academic authors have their sources in Zotero or in BibTeX files. A work had only the data of a book, so an article without its journal gave an incorrect citation.
- **Other options:** A table column for each field, which must follow each change of the format. Citation keys without rules, which can be difficult to type in Typst. A connection to the Zotero service, which can come later.

## D281. Links in chat, tasks, and tickets

- **Status:** Default, 2026-12-21.
- **Decision:**
  - The desktop shows each reference such as `#12` as a link in chat messages, task descriptions, task comments, and the comments of the selected ticket. `presswork_api::numbers_in` finds the references (D228).
  - A web address that starts with `https://` or `http://` is also a link. It opens in the browser of the system. The punctuation after the address is not a part of it.
  - A click on the number of a task opens the details of that task. So a reference to a task gives the name of its project.
  - The server makes no backlinks from chat messages and task comments.
- **Reason:** Teams talk about tickets and tasks by number in the chat. Without a link, the reader must find the object in a list.
- **Other options:** Markdown in messages, which changes the text that a person typed. Backlinks from the chat, which can show the text of a private channel to other members.

## D282. Notifications for replies in chat threads

- **Status:** Default, 2026-12-21.
- **Decision:**
  - A reply in a chat thread gives a notification to the author of the first message and to each other person who wrote a reply. The author of the new reply gets none. A person who can no longer read the channel gets none.
  - A person whose name is in the reply gets one notification, of the kind `chat_mentioned`. The others get the kind `replied` with the chat data. So the live protocol stays at version 7, and older clients of protocol 6 or later can open it.
  - The chat data has `thread`, the ID of the first message. A click opens that thread if the desktop has its first message. If not, the channel opens.
  - The summary email (D251) also contains these replies.
- **Reason:** A reply does not show in the channel. The person who asked a question saw the answer only if they looked at the message again.
- **Other options:** A notification for each message in a channel, which hides the notifications that need an answer. A setting for each thread, which can come later if users ask for it.

## D283. Clearer actions and quieter panels

- **Status:** Default, 2026-12-21.
- **Decision:**
  - A workspace without functions has no tab. Translate and Review get their tabs with their first functions.
  - An action in a list has the accent color. Before, it had the color of a caption. A problem in Publish that has a place in the source shows an edit icon.
  - The button of an open panel has the soft accent color. The JetBrains Islands theme uses the solid accent color there.
  - A chat message from another day shows its date.
  - The documentation has its own icon. The open book is only for the two-page view.
- **Reason:** A review of the rendered screens found these problems. A new user selects an empty tab and thinks that the application does not work.
- **Other options:** Empty tabs with a text about later versions, which is how it was.

## D284. A narrow window and a missing Typst version

- **Status:** Default, 2026-12-21.
- **Decision:**
  - If the main window is narrower than 1000 pixels, the right pane or the side panels show next to the editor. Both do not show at the same time. The side panels hide first. An icon on a strip changes the neighbor. Each panel keeps its state, so a wider window shows all of them again.
  - If the project pins a Typst version that is not installed, the preview has an **Install** button. It opens the Toolchains panel and installs the newest version that agrees with the pin.
- **Reason:** At 760 pixels, the outline was wider than the editor, and the preview had a zoom of 23%. The text about the missing version told the user to find a different control.
- **Other options:** Panels that lie on top of the editor and hide its text. An installation without a click, which downloads a program that the user did not ask for.

## D285. Settings and the bar above the editor

- **Status:** Default, 2026-12-21.
- **Decision:**
  - A bar above the editor shows the name of the file and the buttons **Table…**, **Equation…**, and **Page design…**. They are no longer in the Presswork menu.
  - **Settings…** in the Presswork menu opens a dialog with the color scheme, light or dark, the Vim keys, and the personal dictionary. A change applies at once.
  - Light or dark follows the system at first. A person can keep one of them.
- **Reason:** The Presswork menu mixed commands for the text with commands for the application. A writer did not find the builders.
- **Other options:** One **Insert** button with a list, which needs one more click and hides the names.

## D286. Tasks, names, page design, and the library

- **Status:** Default, 2026-12-21.
- **Decision:**
  - The done tasks of a project are below the open tasks. An open task after its due date shows "Late". **Today**, **Tomorrow**, **In a week**, and **Remove** set the due date with one click.
  - The name of a different person shows at the cursor for 3 seconds after each move of that person. The cursor keeps its color, and the status bar shows the same color with the name.
  - The page design dialog is at the left of the window and does not darken the pages. **Apply** changes the file and keeps the dialog open.
  - The Research workspace shows the library while a server connection is open, also without a server document. It then shows the first organization of the user. A citation needs a server document.
  - A recent project on the Home tab shows the day of its last open.
- **Reason:** A review of the screens found that a name covered the text, and that the page design covered the pages that it changes. The library belongs to the organization, so a person can read it before a document is open.
- **Other options:** A calendar for the due date, which can come later. A citation in a local project, which needs a bibliography file in that project.

## D287. The colors of actions and the text of a comparison

- **Status:** Default, 2026-12-21.
- **Decision:**
  - A button that deletes a file or removes a member has the danger color. The first button that opens the question keeps its usual color.
  - An action that is only a word, for example **Discard**, **Back**, or **Edit**, has the accent color.
  - The comparison with a revision leaves out the text of a suggested deletion, as the preview does. The server does the same for the texts of the edit history.
  - A list that is longer than its area makes room for its scrollbar.
- **Reason:** A blue button to delete a file looked the same as a button to save. The gray words looked like labels. The comparison joined the old and the new word of a suggestion into one word.
- **Other options:** A solid red button, which has too little contrast in the dark theme. Marks for the suggestions in the comparison, which show already in the editor.

## D288. The macOS build for Intel computers has its own runner

- **Status:** Default, 2026-12-21.
- **Decision:** The build workflow makes the macOS package for Intel computers on the runner `macos-26-intel`. The package for Apple silicon stays on `macos-latest`.
- **Reason:** The two macOS builds waited for the same Apple silicon runners. GitHub had too few of them on 2026-12-21. It canceled the Intel build of version 0.4.5 three times before the build started. One missing package stops the full release.
- **Other options:** One job for the two macOS packages, which needs one runner but takes twice as long. A release without the missing package, which gives a reader an incomplete list of downloads.

## D289. Unsaved text comes back

- **Status:** Default, 2026-12-21. The time between two copies is replaced by D357. The question is replaced by D434.
- **Decision:**
  - In a local project, Presswork writes the unsaved text of each changed file to `.presswork/recovery.json`. It does this at most one time each 3 seconds, and only after a change. The suggestions are in the file too.
  - The file goes away when all files are saved, and when the user selects **Do not save**.
  - When a project opens and the file is there, the unsaved text is in the editor again. A note names the files. The button **Use the saved files** goes back to the text on the disk, after the usual question.
- **Reason:** A crash or a power failure lost the work since the last save. The text comes back without a question, because a person can then see it before the decision.
- **Other options:** Save each change to the Typst file, which changes files that a person did not save. A dialog before the project opens, which asks about a text that the person cannot see.

## D290. Plain lists in the application, a calm home page

- **Status:** Default, 2026-12-21.
- **Decision:**
  - The counts in **Overview** and **Server** are a list with a label and a value. They do not use cards. The export profiles are rows with a line between them.
  - The log levels, the kinds of a documentation page, and the states of a Typst version are text without a colored box. The contents of the documentation are links.
  - A workspace without content shows what to do and has the button for it. It has no large icon.
  - The home page of the website keeps its layout. A large picture of the application follows the title, then come rows with one function each, and the downloads. It has no badges, no small labels above headings, and no boxes around short texts. Its pictures are close views that a reader can read.
- **Reason:** The user asked to remove the marks of generated design. Examples are grids of cards, small colored labels, and large icons above short slogans. A list of counts is also faster to read than nine boxes.
- **Other options:** A home page with text only, which was too plain. A home page in the form of a printed sheet, which the user did not like. Drawn pictures, which show less than the real application.

## D291. Templates for a new project

- **Status:** Default, 2026-12-21.
- **Decision:**
  - **New project…** shows a dialog with the templates **Empty**, **Book**, **Article**, and **Report**. Then it asks for the folder. The name of the folder is the title.
  - The templates are Typst files in the application, in `crates/presswork-project/templates`. They use only the fonts and the functions of Typst. A test compiles each template without a warning.
  - If the folder has a `main.typ`, Presswork uses no template. It does not replace a file.
- **Reason:** A person who opens Presswork the first time got an empty page. A template also shows the usual parts of Typst: a file for each chapter, a citation, and a reference to a table.
- **Other options:** Templates from Typst Universe, which need the network and change without notice. The search for packages has them. Templates of a team, which come with the brand kits.

## D292. Find and replace in the whole project

- **Status:** Default, 2026-12-21.
- **Decision:**
  - Ctrl+Shift+F opens the panel **Find in the project** at the left edge. It has the same options as the find bar.
  - It searches the files with the extensions `typ`, `bib`, `yml`, `yaml`, `toml`, `json`, `csv`, `txt`, and `md`, without `presswork.toml`. It uses the text of the open files, saved or not.
  - **Replace all** has no question before it. Each file keeps its undo history. A file that had no unsaved changes is saved, because the other files of the project are not on the screen.
  - The list shows the first 300 results. The count and the replacement use all of them.
- **Reason:** A book has one file for each chapter. An author who changes a name or a term must change it in all of them.
- **Other options:** A question before each replacement, which is slow for a long book. No save of the files, which leaves changed files that are easy to miss.

## D293. Comments on the typeset page

- **Status:** Default, 2026-12-21.
- **Decision:**
  - The preview has a **Comment on the page** button for a document on a server. While it is on, a click on a word starts a ticket on that word in the source.
  - The comment is a normal ticket with a text anchor (D222). It stays at its words when the pages change.
  - The open tickets show as icons at the right edge of the pages, only while the button is on.
- **Reason:** Proofreaders read the typeset page. They see a wrong hyphen or a wide space only there.
- **Other options:** A comment at a place of the page. It loses its place after each change of the layout. Boxes around the text of each ticket, which hide the page.

## D294. Add a work by its number

- **Status:** Default, 2026-12-21.
- **Decision:**
  - The desktop asks `doi.org` for the BibTeX data of a digital object identifier (DOI). The registration agency answers, for example Crossref or DataCite. For an International Standard Book Number (ISBN), the desktop asks Open Library.
  - The data goes through the import of D280. The citation key is the name of the first author and the year, for example `shi-2010`. If a different work has that key, the new key gets a number.
  - Presswork examines the check digit of an ISBN before it sends the number.
  - The form shows which service gets the number. There is no other question, because the person types the number and clicks the button for this purpose. The request has no key and no personal data.
- **Reason:** Authors have the DOI of an article or the ISBN of a book at hand. To type all fields takes minutes and causes errors in the bibliography.
- **Other options:** A lookup through the server of the team, which hides the address of the person but needs one more service on the server. Google Books, which needs a key for regular use.

## D295. Board and calendar for tasks

- **Status:** Default, 2026-12-21.
- **Decision:**
  - The tasks of a project have the views **List**, **Board**, and **Calendar**. All three show the same tasks and use the same changes, so they also work offline.
  - The user drags a task to a column to set its state, or to a day to set its due date. A release in the same column or day is a click, and it opens the details. If the pointer leaves the view, the task stays where it was.
  - The week starts on Monday. A day shows three tasks and the number of the others.
- **Reason:** A production manager must see which work is not started, and which week has too much work. A list of titles does not show this.
- **Other options:** A board with columns that the user defines, which comes with workflows. A timeline, which needs start dates.

## D296. Proof links

- **Status:** Default, 2026-12-21.
- **Decision:**
  - A member makes a proof link in the **Publish** workspace of a server project. A reader without an account opens it in a browser, reads the pages, and comments on a page or on a place of a page.
  - The desktop makes the page images with its Typst engine and sends them to the server. This changes D50 for proofs, where the server makes the images. The server also gets the text of each page for screen readers.
  - The address contains a random token. The server keeps only its hash, so the desktop shows the link only one time. The page sends no address to other sites, and search engines must not index it.
  - A link stays open for 1 to 365 days, and 30 days is the default. A closed link loses its page images and keeps its comments.
  - One network can send 60 comments in 15 minutes. A proof has at most 2000 pages and 2000 comments.
  - The page works without scripts. A script adds only the selection of a place and the name of the reader.
  - The person who made the proof gets a notification of the kind `replied` with the `proof` data. While it is unread, more comments of the same reader on this proof make no new notification.
  - `GET /api/v1/notifications` gives these notifications only with `?proofs=true`. The live protocol is now version 8, and the hub sends them only to connections of version 8.
- **Reason:** Authors and clients read a proof one or two times. They do not install an application for this. Without a link, the team sends PDF files by email and copies the comments by hand.
- **Other options:** Typst on the server, which needs the fonts and packages of each project there. A PDF file in the page, which gives no place for comments. An account for each reader, which comes with the full portal. A ticket for each comment, which needs a place in the source.

## D297. PDF reader for the library

- **Status:** Default, 2026-12-21.
- **Decision:**
  - The desktop opens the PDF file of an edition in the **Research** workspace. It gets the file from the server and keeps it in memory only.
  - If the server found the text of a scanned file, it sends the copy with that text. So the user can select and find words on a scanned page.
  - The desktop draws the pages with hayro, which the server already uses for OCR. Each open file has its own thread. If one page fails, the other pages still show.
  - A selection stays on one page. **Cite the quotation** inserts `#quote("...")` and the citation with the printed page number.
  - Only the standard edition has a citation button, because the bibliography contains only standard editions (D146).
- **Reason:** An author who finds a passage must read the text around it before they quote it. Without a reader, the author opens the file in a different program, then types the quotation and the page number by hand.
- **Other options:** The PDF program of the system, which knows no printed page numbers and no citation keys. Page images from the server, which need the network for each page and give no text to select.

## D298. Animations of panels and dialogs

- **Status:** Default, 2026-12-21. The project owner asked for subtle animations with a switch.
- **Decision:**
  - A panel, a workspace, a menu, or a dialog fades in for 140 ms when it opens. A dialog and a menu also move up by 8 pixels.
  - Nothing moves when it closes. The text of the editor and the pages of the preview do not move or change their size during an animation.
  - A click or a key operates at once, also during an animation.
  - **Animate panels and dialogs** in the settings stops all animations. They are on at the first start.
- **Reason:** A short movement shows where a new panel came from. A longer movement, or a movement of the text, makes the work slower.
- **Other options:** Panels that grow to their width, which lays out the text again for each picture. The setting for less motion of the operating system, which iced does not give.

## D299. List and details in the library

- **Status:** Default, 2026-12-21. The project owner asked for a better library, closer to the tool windows of JetBrains.
- **Decision:**
  - The library has a list of works and a panel with the details of the selected work. If the library is narrower than 720 pixels, the details take the place of the list.
  - The filter and the sort operate on the desktop. The filter looks at the title, the creators, the years, and the citation key.
  - The search in the pages is on the server. It has its own tab, so the user does not confuse its results with the filter.
  - A plus button opens a menu with the three ways to add a source. A form opens in the place of the details.
  - Only **Read** has the accent color. The actions of an edition show when the user selects the edition.
  - The arrow keys, Enter, Escape, and letters operate the library after a click in it. So a letter that the user types in the chat does not change the filter.
  - The list builds only the rows that show. Each row has the same height.
  - The reader draws the pages at the scale of the display, from 1.5 to 3 pixels for each logical pixel. The first drawing uses 2 pixels. The reader keeps the pictures of two pages before and after the near pages, because each picture is larger.
- **Reason:** An author with hundreds of sources must find a work, read it, and cite it quickly. The earlier screen was one long column. Its search results, forms, and editions moved the works away.
- **Other options:** A table with columns, which needs more width than the panel has. One field for the filter and the search in the pages, which mixes fast results with slow results. A fixed resolution of 2 pixels as in the preview, which is not sharp on a display with a scale of 3.

## D300. Export and proof links together, and a form for export profiles

- **Status:** Default, 2026-12-21.
- **Decision:**
  - The **Publish** workspace shows the export profiles of the open project. The proof links show below them, if they are available. Without an open project, only the proof links show.
  - The proof links of a server project stay when the project is open. A project that is not on the server clears them. A proof from the inbox can belong to a different project, so the name of its project shows above its links.
  - **Add profile** and **Edit** open a form with each setting that the manifest knows. A problem shows below its field, and Presswork does not write a profile that has a problem.
  - Presswork writes only the values that changed. The comments, the sequence, and the line ends of the manifest stay. A new profile goes to the end of the file.
  - If the manifest has no profiles, the first new profile also writes the built-in PDF profile. An edit of the built-in profile writes one table.
  - **Remove** needs a second click on a button with the name of the profile. A comment directly above the profile goes away with it.
  - Presswork changes nothing while the editor has unsaved changes of the manifest. If the profile in the file is different from the profile on the screen, Presswork shows the profiles of the file and writes nothing.
  - The note about the built-in profile asks the user to click a button. This replaces the note of D182.
- **Reason:** A person who makes books does not know the keys of the manifest. The export and the proofs of a book are two steps of the same work, so one screen must show them.
- **Other options:** A list on the left with the form next to it, which needs more space than the workspace has. An undo message after a removal, which the workspace does not have. A new file from the settings, which loses the comments of the user.

## D301. Automatic saving of local projects

- **Status:** Default, 2026-12-21. The rule for a file that another program changed is replaced by D354.
- **Decision:**
  - Presswork saves each changed file of a local project 1 second after the last change. It also saves before it opens a different file or project, and before it closes. Ctrl+S saves at once. Undo, the cursor, and the suggestions stay as they are.
  - **Save text automatically** in the settings stops it. It is on at the first start.
  - Before each save, Presswork writes the recovery copy of D289. If it cannot write that copy, it does not change the file. So the text has a complete copy when the disk becomes full.
  - If a save fails, one note says so. The file stays marked as not saved, the recovery copy stays, and the question comes before Presswork closes.
  - Presswork remembers a hash of the content that it last read or wrote for each open file. If the file on the disk is different, or is not there, the automatic saving of that file stops. A note says so, and the **Save** command writes the text of the editor.
  - After a stop of Presswork, the automatic saving waits while the note with **Use the saved files** is open. If the user closes the note, the recovered text goes into the files.
  - The marks for "not saved" show only the files that the automatic saving cannot save. So they do not change at each key.
- **Reason:** Server text is always stored, but local text needed a command. Two rules for the same editor cause lost work.
- **Other options:** A save after each key, which writes too much. The modification time of the file, which changes also when the content does not. A comparison of the two texts when another program changed a file, which can come later.

## D302. Citations from the library in local projects

- **Status:** Default, 2026-12-21.
- **Decision:**
  - **Cite** in the library also operates in a local project while the user is signed in. Before, it needed a server document. The scratchpad has no citations.
  - Presswork writes the entry of the cited work into `library.yml` in the project folder. Only cited works go into the file. The other entries, their sequence, and the comments stay. If the file already has the work, its entry changes.
  - If the project has no `#bibliography` call, Presswork adds one at the end of the main file. If the call has other files, Presswork adds `library.yml` to them and keeps the other arguments. The syntax parser of Typst finds the call.
  - Presswork looks for the call in the main file first, then in the other Typst files of the project.
  - If the call gets its files from code, Presswork inserts the citation, and a note asks the user to add the file. If `library.yml` is not readable, Presswork changes nothing.
- **Reason:** An author with a local project uses the same library as the team. With a real file, the project also typesets without Presswork and without the server.
- **Other options:** All works of the library in the file, which puts sources into the project that it does not use. A virtual file as for server text (D146), which other programs cannot read. A second `#bibliography` call, which is an error in Typst.

## D303. Recorder of the film scenes

- **Status:** Default, 2026-12-21. The owner has not chosen the story and the music yet.
- **Decision:**
  - The module `film.rs` records the scenes of the film about Presswork. It is only for tests, as `screens.rs` is.
  - A scene is a stage and a script. The stage makes the application. The script is a list of steps on a fixed clock: messages, keys, focus, pointer moves, button presses, and the steps of an invented colleague.
  - The recorder draws each picture with the headless renderer of the screenshots. The time of each picture comes only from its number.
  - The clock of the scene is 60 seconds behind the clock of the computer. So the caret does not blink, and no hover starts.
  - Before each picture, the recorder moves the pointer out of the window and back. So no tooltip shows.
  - Each scene has a desktop version of 1920 by 1080 at 60 pictures for each second. Each scene also has a phone version of 1080 by 1230 at 30 pictures for each second, with a narrow window and larger text.
  - The pointer is data in `pointer.json`. The film draws it later.
  - Each scene is an ignored test. The workflow `Film` records the scenes when a person starts it, and makes one preview video of each scene.
  - Eight scenes are recorded now: typing, click, table, equation, together, board, typeset, and inbox.
- **Reason:** A change of the story must cost little. A scene is a short list of steps, and the recorder gives the same pictures on each computer. Captions, music and the pointer stay out of the pictures, so the arrangement can change them later.
- **Other options:** A screen recorder of the real window. It loses pictures on a slow computer, and it records the real pointer and the real clock. A recorder that changes the widgets to read a virtual clock. It needs changes in the editor, the page view and iced.

## D304. Server projects open as whole projects

- **Status:** Accepted, 2026-12-21. The project owner said that "open a server document" is not the correct way to use server projects, and approved the eight changes for it.
- **Decision:**
  - A server project opens with all its files. Each text file is a live document. The server keeps the other files, for example images and fonts, and gives them to each person.
  - Presswork keeps a copy of the project in the local data folder, in `server-projects`. The preview, the exports, and an external Typst program read this copy. The server has the project, and the copy follows it.
  - The files panel makes, renames, deletes, and adds files on the server. The other persons see the change at once.
  - The Home tab shows the projects on this computer and the projects of each organization in one list with a search field. A click opens a project.
  - The server dialog only signs in. After the sign-in it closes. **Sign out on this device** is in the account.
  - **New project…** can make the project on this computer or in an organization. **Put on the server…** copies the open local project, with its suggestions, to a new project. The folder stays on this computer. Only administrators can do this, because only they can make a project on the server (D135).
  - If the server refuses some files, the project opens without them, and a note gives their names.
- **Reason:** A book is a project with chapters, images, and settings. A dialog with one list of documents did not show the project, and the preview of one file did not have the other files. A person looks for a project first, and then for the place that keeps it.
- **Not in this version:** Presswork cannot open the kept copy without a connection to the server. A project cannot go back from the server to a local folder with one command.
- **Other options:** A folder that the user selects and that Presswork synchronizes, which gives two originals and conflicts between them. A second window for server documents (D132). A project on the server for each local folder, without a question.

## D305. Chat and library without a project, and a list of organizations

- **Status:** Accepted, 2026-12-21. It is one of the eight changes of D304 that the project owner approved.
- **Decision:**
  - After the sign-in, the chat and the library open for the first organization of the user, also without a project.
  - If the user is a member of more organizations, a list in the status bar selects the organization of the chat and the library. The list is next to the connection.
  - A server project that opens selects its own organization. A new list of the projects keeps the selected organization.
- **Reason:** The chat and the library showed only with an open server document, and the library showed only the first organization. A member of two organizations could not read the chat of the second organization.
- **Other options:** A list in the chat panel and a second list in the library, which can show two different organizations. An organization for each window, which waits for more windows.

## D306. Search everywhere

- **Status:** Default, 2026-12-21. The rule for the Shift key is replaced by D353, and the sequence of the groups by D379. The project owner asked for an interface closer to the JetBrains IDEs.
- **Decision:**
  - A popup below the top bar finds files of the open project, commands of the Presswork menu, workspaces, and recent projects.
  - Shift two times in 400 milliseconds opens it, as in the JetBrains IDEs. A search icon in the top bar also opens it.
  - The results show in groups: files, commands, recent projects. Each group shows 6 results or fewer. A match at the start of the name comes first. Next is a match at the start of a word, then a match in a word. Last are names with the letters in the same order.
  - The arrow keys select a result, Enter runs it, and Escape or a click outside closes the popup.
- **Reason:** Some letters of a name find a file or a command faster than a menu or a tree. Users of the JetBrains IDEs know the key.
  - Ctrl+E shows only the recent files of the project, with the file before the open file selected, as Recent Files in the JetBrains IDEs.
- **Not in this version:** Text in the files, symbols such as headings and labels, and settings are not in the results. Project search (Ctrl+Shift+F) finds text.
- **Other options:** Ctrl+Shift+P, as in editors such as VS Code. A command list without files.

## D307. Editor tabs

- **Status:** Default, 2026-12-21. The project owner asked for an interface closer to the JetBrains IDEs.
- **Decision:**
  - The editor bar shows a tab for each file that opened in the project, in the sequence of opening. The tab of the file in the editor is selected, and a dot shows changes that are not saved.
  - A click on a tab opens its file. The X closes the tab and opens the next tab, or the tab before it. The last tab stays.
  - A closed tab does not remove the text of its file. Automatic saving and the question about changes that are not saved operate as before.
  - A different project starts with one tab for its main file.
- **Reason:** A book has a file for each chapter, often 10 or more. With tabs, a person goes back to a chapter with one click and does not look for it in the files panel.
- **Not in this version:** Tabs cannot move, and a tab cannot go into a different window. The tabs are not kept when Presswork closes.
- **Other options:** A list of recent files in a popup, as Ctrl+E in the JetBrains IDEs. No tabs, with the files panel only.

## D308. Bleed in the preflight

- **Status:** Default, 2026-12-21.
- **Decision:**
  - An export profile can have `bleed`, a length such as `"3mm"`. The export form has a field for it.
  - Preflight finds each page whose smallest bleed side is less than that length, with the same tolerance as the page size (0.1 mm).
  - The application and the command line tool show the problem with the page number.
- **Reason:** Printers refuse files without enough bleed. The other print checks (image resolution, page size, colors, fonts, and characters) were already in the preflight, so the bleed was the missing check.
- **Other options:** A check on the content that goes into the bleed. Typst does not report which content must touch the edge, so this check also marks correct pages.

## D309. Accessibility checks in the preflight

- **Status:** Default, 2026-12-21.
- **Decision:**
  - Preflight finds a heading whose level is more than one level below the heading before it. The first heading of the document can have any level.
  - Preflight finds a table without `table.header()`.
  - Both checks are on for all profiles, as the check for alternative text. So `presswork-cli check` also fails on them.
  - Typst makes tagged PDF files by default, so Presswork changes nothing in the export for this.
- **Reason:** The European Accessibility Act makes accessible e-books necessary in the EU. Screen readers move through a document by its heading levels and read the header cells of a table with each cell.
- **Other options:** Checks only for profiles with the standard `ua-1`. Most presses make one PDF for print and the e-book from the same source, so the problems are better found early.

## D310. A board of the books of an organization

- **Status:** Default, 2026-12-21.
- **Decision:**
  - Each server project has a stage (manuscript, editing, typesetting, proofs, printing, or published) and an optional due date. The table `project_stages` keeps them. A project without a row is at the manuscript stage.
  - `GET /api/v1/organizations/{id}/stages` gives the stages. `PUT /api/v1/projects/{id}/stage` changes the stage and the due date. A member who can write tasks can change the stage.
  - The Plan workspace has a third tab, Books, with one column for each stage. The board is for the organization that the status bar shows.
- **Reason:** A managing editor follows all the books of a press at the same time. Tasks are too small to show where a book is in production.
- **Not in this version:** Local projects on the board, a due date for each stage, and notices when a book changes stage.
- **Other options:** Stages as task labels. A book has exactly one stage, and labels do not make that rule.

## D311. Tool window keys and breadcrumbs

- **Status:** Default, 2026-12-21.
- **Decision:**
  - Alt and a number opens or closes a tool window, with the numbers of the JetBrains IDEs. The numbers are 1 Files, 3 Search, 4 Logs, 6 Tickets, 7 Outline, 8 Related, 9 Chat, and 0 Inbox. On macOS the keys are Cmd and a number.
  - The editor does not type a number when Alt is down on Windows and Linux. Ctrl+Alt (AltGr) types as before.
  - Shift+Escape closes the open tool windows. The panes on the right stay, because the preview is the result of the work and not a tool.
  - The tooltip of each strip button shows its keys.
  - A row of breadcrumbs below the editor shows the headings above the cursor in the open file. A click goes to the heading.
- **Reason:** The tool windows and the outline were already on the strips (D275), but they had no keys. Users of the JetBrains IDEs expect the same numbers. The breadcrumbs show the place in a long chapter without the outline open.
- **Other options:** Breadcrumbs above the editor. The bar above the editor already holds the tabs and the builders.

## D312. Settings with sections and a search

- **Status:** Default, 2026-12-21.
- **Decision:**
  - The settings dialog has three sections: Appearance, Editor, and Spelling. The list of sections is at the left, and the page of the selected section is at the right.
  - A search field at the top has the focus when the dialog opens. It keeps only the sections whose name, labels, or choices have the words. If the selected section goes away, the first section that stays shows.
  - The dialog forgets the search when it closes, but it keeps the section.
- **Reason:** The JetBrains IDEs show the settings in this form, and their users look for it. One page gets long with each new setting.
- **Other options:** A search that marks the found words on the page. Three sections are too few to need it.

## D313. Notices in a card and a notification list

- **Status:** Default, 2026-12-21. D383 adds the notices that close by themselves.
- **Decision:**
  - A notice shows in a card at the bottom right of the window, above the status bar. It does not push the workspace down. The card uses the popup style with a warning icon, because not all notices are errors.
  - A Notifications tool window at the bottom of the right strip lists each notice with its time, the newest first. It keeps 100 notices in memory and does not save them.
  - The same notice two times in a row is one entry.
- **Reason:** The bar at the top moved the editor down each time a notice came and went. The JetBrains IDEs show notices as balloons and keep them in a tool window.
- **Not in this version:** Notices that close by themselves after some seconds. Notices with an action, such as "Use the saved text", must stay until the user acts.

## D314. More than one project window

- **Status:** Default, 2026-12-21.
- **Decision:**
  - A new module keeps one `App` for each project window. It sends each message to the `App` of its window. It sends the keys only to the `App` of the window that has the focus.
  - An `App` asks for a new window, a close, a quit of all windows, or the focus of a different window with a request. The module reads the requests after each update.
  - A project opens in one window only. If it is open in a different window, that window gets the focus.
  - The scratchpad file belongs to one window. If that window shows the scratchpad, it gets the focus when a different window opens the scratchpad. If it shows something else, the different window gets the file.
  - The offline queue file belongs to the oldest window. When a window closes, its waiting changes go to the oldest window that stays open.
  - The list of recent projects reads the file again before it adds a project. The projects that a different window added stay in the list.
  - A change of the settings in one window goes to all windows.
- **Reason:** Authors and editors work on more than one book at the same time. The JetBrains IDEs open one window for each project, and their users expect this.
- **Not in this version:** Remembered positions and sizes of the windows. One server connection for all windows.
- **Other options:** Tabs of projects in one window. This makes the side panels and the tool windows change each time that the project changes.

## D315. The Structure tool window

- **Status:** Default, 2026-12-21.
- **Decision:**
  - The outline panel gets the name Structure, as in the JetBrains IDEs.
  - It also shows the figures, tables, and code listings of the document. Each one shows after the last heading before its position on the pages, one step to the right of that heading.
  - The row of a figure shows an icon for its kind, the caption, and the page. A figure without a caption shows the name of its kind.
  - The breadcrumbs above the editor still show only headings.
- **Reason:** In a book, the figures and tables are the items that an editor looks for most after the chapters. Users of the JetBrains IDEs know the Structure tool window.
- **Not in this version:** Figure numbers. A book can reset the figure counter for each chapter, and only a counter query gives the correct number.

## D316. Tool window headers

- **Status:** Default, 2026-12-21.
- **Decision:**
  - Each tool window has the same slim header. The title is at the left, and small icon buttons are at the right. The last button is Hide (a minus sign). It closes the tool window, as its strip button does.
  - One shared function makes the header. The tool windows are Files, Search, Structure, Tickets, Related, Logs, Typst versions, Chat, Inbox, Changes to send, and Notifications. The pane at the right uses it too.
  - The actions in the headers are icon buttons with a tooltip. Files has Add files and New file. Tickets has Add a ticket (+). A chat thread has Back to the channel.
  - Inbox has Mark all as read, Changes to send has Send now, and Notifications has Clear.
  - Controls that are not actions move to a row below the header. The logs have their levels and their search field there. The Typst versions show the project line there, and a private chat channel shows its members.
  - In the Typeset workspace, Hide on the tickets stops the comment mode of the page.
- **Reason:** Each tool window showed its title and its close button in a different form, and some had no close button. The JetBrains IDEs use one header for all tool windows, and their users look for Hide at the top right.
- **Other options:** Text buttons for the actions. They take more space in the narrow side panels.

## D317. Kept places of project windows

- **Status:** Default, 2026-12-21.
- **Decision:**
  - Presswork keeps the size, the position, and the maximized state of the project window for each project folder. The file `window-places.json` in the data folder keeps them for the last 50 projects.
  - When a project opens, its window gets the kept size and position. If the window was maximized, it becomes maximized again. A project without a kept place does not change the window.
  - A change of the size, the position, or the maximized state changes only the place in memory. Presswork writes the place to the file when the project leaves the window. This occurs when a different project, the scratchpad, or a server project opens in the window, and when the window closes. If the place did not change, Presswork does not write the file.
  - A maximized window keeps the size and the position from before. A minimized window does not change the kept place.
  - Presswork reads the file again before each write, so that two windows do not remove the places of each other.
  - When Presswork starts with a project, the window opens at the kept place of that project.
  - Server projects do not keep a place.
- **Reason:** The JetBrains IDEs open a project in its last window place. Users with a second screen put each book on a known screen.
- **Not in this version:** The layout of the panels for each project. A check that the kept position is on a connected screen.
- **Other options:** One place for all windows. Then all windows open at the same place. Write the file at each event of the window. A drag of the window gives an event for each step of the pointer, and each event then reads and writes the file.

## D318. House style of an organization

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - An organization has one house style on the server. It is a text in the format of `presswork-style.toml` (D189), with 64 KiB or less.
  - `GET /api/v1/organizations/{id}/house-style` gives the text to each member, with the name of the last author and the time. `PUT` changes it. Only administrators can change it.
  - The server reads the rules with the same parser as the editor. It refuses a text that is not valid, so that the members get only correct rules.
  - The editor gets the text when a server project opens. It puts the rules of the project first and the rules of the organization after them. If the two have a rule for the same text, Ctrl+. gives the replacement of the project.
  - The tooltip of a rule from the organization has the line "This is a rule of the organization."
  - The Administration panel has the section **House style** with a text field. The panel shows the problem of a rule while the administrator writes, and **Save** is off until the rules are correct.
  - After **Save**, the open project of the administrator uses the new rules immediately.
- **Reason:** A press uses one house style for all its books. With a file in each project, each change must go into each project by hand, and the copies become different.
- **Not in this version:** A project cannot turn off a rule of the organization. An open project of another member gets a change only when it opens again. `presswork-cli check` and local projects do not use the rules of an organization.
- **Other options:** Copy the rules into each new project. Then a later change does not get to the old projects. A form with a row for each rule. It is easier for new users, but a press can then not paste its existing rules, and it needs more work.

## D319. Quote checker

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - The library in the Research workspace gets the list **Quotations**, next to **Works** and **Find in the pages**. It shows each quotation of the document that has a citation of a work in the library.
  - Presswork finds the quotations in the Typst source of the pages. A quotation is a `#quote` element or a text in quotation marks. Its citation comes after it, or it is the `attribution` of the `#quote` element.
  - `POST /api/v1/organizations/{id}/library/quotations` compares the quotations with the text of the standard editions. The server does this work because it has the text of all pages. The desktop sends only the quotations, the keys, and the page numbers.
  - The five results are Not found, No text, Different page, Different words, and Correct. The quotations with a problem come first.
  - The comparison uses only the letters and the digits of the text, without accents. A quotation can go on to the next page. An ellipsis or square brackets divide a quotation into parts, and the edition must have each part.
  - If the letters are not the same, the server compares the words. It gives the text of the page if 60 percent of the words or more agree. The details then show the different words of the two texts.
  - **Use page** puts the correct page number into the citation and keeps its form, for example `S.` for German pages.
  - The check starts when the list opens, and again when the text changes while the list shows. A button starts it again after a change in the library.
- **Reason:** An editor of nonfiction compares each quotation with its source by hand, page by page. The server already has the text of these pages.
- **Not in this version:** Marks in the editor. The check in `presswork-cli`. A citation before its quotation. Editions that are not the standard edition. The order of the parts of a quotation with omissions.
- **Other options:** Compare on the desktop. Then the desktop must get the text of whole books first. A check after each compilation. It sends the quotations to the server at each change of the text, also when nobody looks at the results.

## D320. Book index

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - The functions of the index are in the file `index.typ` of the project, next to the main file. Presswork makes the file at the first mark and does not change it later. If the project has a different file with this name, Presswork makes no mark and shows the reason.
  - `#index("paper")` marks a term, `#index("paper", "grain")` marks a subentry, and `see:` makes a reference. `#print-index()` shows the index.
  - The command **Mark for the book index** marks the selected words or the word at the cursor. Its keys are Alt+Shift+X, or Cmd+Shift+X on macOS. Microsoft Word uses the same keys for its index entries.
  - Presswork adds the `#import` line to a file that does not have it. In a heading, the mark goes below the heading line, because the table of contents repeats the content of the headings.
  - The tool window **Book index** (Alt+5) shows the terms as a tree with their pages. A click goes to the marks of a term, one after the other. A new name for a term changes its marks in all files, also as the parent of subentries.
  - Terms with the same letters but different capitals are different terms, and they show next to each other.
- **Reason:** Most nonfiction books need an index, and Typst has none. An indexer needs a list of the terms to find two names for one thing.
- **Not in this version:** The package on Typst Universe. Sorting with the rules of a language. A drag of a term to a different parent. One mark for more than one page.
- **Other options:** A package of a different author, for example `in-dexter`. The project then needs a download at the first compilation, and Presswork must follow its changes. Marks in a file outside the text. They do not move with the text.

## D321. Rename a label

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - **Rename the label…** (Shift+F6, as in the JetBrains IDEs) changes the label at the cursor and all references to it. The cursor can be on the label, for example `<paper>`, or on a reference, for example `@paper`.
  - A dialog shows the number of places and files before the change. It refuses a name that Typst cannot read, and a name that a different label of the project has.
  - The change goes into all Typst files of the project, also into files that are not open. An open file gets one step in its history, so that Undo takes back the change in that file.
  - If no file defines the label, it is a citation key, and Presswork shows where to change it.
- **Reason:** Long books and papers have hundreds of references. A search finds `fig-press` also in `fig-press-2`, and a missed reference stops the compilation.
- **Not in this version:** One Undo for all files. The new name for a citation key.
- **Other options:** Change the name in the text while the user types. Then the project does not compile until the name is complete.

## D322. Focus mode

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - **Focus mode** (F11) shows only the editor on the full screen. The text column has a limited width in the center. A line at the bottom shows how to leave.
  - Find, completion, spelling marks, notices, and the search popup work as before.
  - A different workspace shows the whole window again. Presswork does not save the size of the full screen as the place of the window.
  - Escape does not leave focus mode, because Vim keys and the completion list use Escape.
- **Reason:** Authors who write a long text want no other things on the screen. The JetBrains IDEs have the Zen mode for this.
- **Not in this version:** A setting for the width of the text. The mode at the next start of Presswork.
- **Other options:** Only hide the tool windows. Shift+Escape already does this.

## D323. Highlights and notes in the library

- **Status:** Accepted, 2026-12-23. Partially replaced by D351. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - A member can highlight selected text in the reader and write a note of 4000 characters or less. The server keeps the page, the text, and the areas of the highlight.
  - The areas are rectangles in points from the top left corner of the page. They stay correct at each zoom, and also when a later version of Presswork reads the letters of the page differently.
  - An annotation is private until its author shares it with the organization. The next annotations then start as shared too, until the author makes one private. Only the author can change or delete an annotation.
  - A list at the right of the pages shows the annotations in the sequence of the pages, with the printed page numbers. A click on a note goes to its page, and a click on a highlight selects its note.
  - **Cite** puts the text of the annotation and its citation into the document.
- **Reason:** Researchers mark the places that they want to cite. Without this function, they must use a different PDF program, and their notes do not get to the team.
- **Not in this version:** A drag into the editor. Colors. Highlights over more than one page. Replies. The reader gets the new annotations of the other members only when it opens a file.
- **Other options:** Write the annotations into the PDF file. Then each change makes a new file, and private notes cannot be in it.

## D324. EPUB export

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - An export profile can have the format `epub`. It makes one EPUB 3 file. The key `cover` gives an image in the project folder.
  - Presswork compiles the document to HTML with the built-in Typst engine, and makes Extensible Hypertext Markup Language (XHTML) files from the result. The crate `typst-html` has the same version as the other Typst crates, and Typst already needs it.
  - Each heading of level 1 starts a new file. The text before the first heading is a file, and the footnotes are the last file. Links and references go to the correct file.
  - The table of contents has the headings of levels 1 and 2. The metadata comes from the settings of the document. The identifier comes from the title and the authors, so a new export of the same book has the same identifier.
  - Images are files in the EPUB, and an image without alternative text gets an empty text.
  - Typst gives a warning for each element that HTML does not have, for example a shape. The export result shows these as problems with their place in the source.
  - A project with a different Typst version cannot export EPUB files.
- **Reason:** Publishers sell the same book on paper and as an e-book. Without this function, they need a second program and a second source.
- **Not in this version:** EPUBCheck. Fonts in the file. Footnotes at the end of each chapter. The word "Notes" in the language of the book. ISBN and other metadata.
- **Other options:** Pandoc. It reads Typst source, but it does not run the functions and packages of the document.

## D325. Two groups of side tool windows

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - The tool windows at the left have two groups. Files, Search, and Tickets are the upper group. Structure, Book index, and Related are the lower group.
  - One window of each group shows at a time. A window that opens takes the place of the open window of its group.
  - The strip has a line between the buttons of the two groups.
- **Reason:** With four open windows, each window had the height of some lines, and the ticket text did not fit. The JetBrains IDEs have the same two groups at each side.
- **Not in this version:** Moving a tool window to a different group or side. The old window does not come back when the new one closes.
- **Other options:** A border between the windows that the user can move. The windows stay too small on a normal screen.

## D326. Cover of a printed book

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - The Publish workspace has the button **Cover…**. Its dialog asks for the text, the ISBN, the paper, and the colors. A picture shows the back, the spine, and the front.
  - The result is the file `cover.typ` next to the main file, and an export profile. The values are `#let` lines at the start of the file. The dialog reads them again and changes only them, so the design below them stays.
  - If the project has a different file with the name `cover.typ`, Presswork does not change it and shows the reason.
  - An export profile gets the key `main` for a Typst file that is not the main file. At the export, this file gets the number of pages of the book as the input `pages`. So the width of the spine is always correct.
  - The width of the spine is the number of sheets multiplied by the thickness of one sheet, with an optional extra width. The list of papers has the three papers of Amazon Kindle Direct Publishing (KDP) and the paperbacks of Lulu.
  - Typst code in the file draws the barcode of the ISBN, with an optional price code of five digits. The dialog checks the last digit of the ISBN.
  - With Typst 0.15 or later, the page has a bleed and the PDF file has a trim box. In an older version, the page contains the bleed. The two files have the same size.
  - The key `cover` of an EPUB profile can be `cover.typ`. Presswork then makes an image of the front with a height of 2560 pixels.
  - `presswork-cli build` writes the cover too, and `check` examines it.
- **Reason:** Each printed book needs a cover with the correct spine. Now an author calculates the width by hand after each change of the page count, and gets the barcode from a website.
- **Not in this version:** Covers for hardback books. Problems of the cover in the Problems panel before an export. The unsaved text of the cover, if a pinned Typst version does the export.
- **Other options:** A cover as an image from a drawing program. It does not follow the page count. A package on Typst Universe for the barcode. The project then needs a download at the first compilation.

## D327. Preview of a different document

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - If the open file is the `main` file of an export profile, the preview shows that document and not the book. The title of the preview has the name of the file.
  - After each compilation of the book, Presswork compiles the open document too. The document gets the number of pages of the book, and the text of all open files.
  - The preview has the same buttons as for the book. A click on a page goes to the source. An error keeps the last pages and shows its message.
  - Another file in the editor shows the book again. The Typeset workspace and the window of the preview always show the book.
- **Reason:** The cover (D326) is a Typst file that people change by hand. Without its pages next to the text, each change needs an export.
- **Not in this version:** Marks for errors and for preflight problems of the document in the editor. A preview of one chapter.
- **Other options:** A list in the preview to select the document. It adds a control that most projects do not need. A second main file for the whole application. Then the outline, the checks, and the tickets also change, and these belong to the book.

## D328. Checks for ink and for the safety margin

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - An export profile gets the key `max-ink`. Preflight adds the cyan, magenta, yellow, and black (CMYK) parts of each color in the document. A sum above the limit is a problem, one time for each color.
  - The key `safe-margin` gives the smallest distance between a text and the edge of the page. Preflight reports the text of each page that is nearest to an edge, if it is too near.
  - The color checks now include the fill of the page.
  - The profile that the cover dialog makes has `colors = "cmyk"` and the bleed of the cover.
- **Reason:** Printers refuse files with too much ink, because the paper does not dry. A cut that is not exact goes through text near the edge. Now the publisher finds these problems by hand, or in the rejection from the printer.
- **Not in this version:** The ink of images. The folds of a cover. Pictures and lines near the edge.
- **Other options:** A fixed limit of 240 percent. The limits of printers are different, and a document for the screen has no limit.

## D329. Details of a book

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - The manifest gets the table `[publication]` with the keys `publisher`, `isbn`, `ebook-isbn`, `published`, `subjects`, `description`, and `rights`. All keys are optional.
  - The dialog **Book details** in the Publish workspace changes the table and keeps the comments of the file. It refuses an ISBN with a wrong check digit, and the same ISBN for the printed book and the e-book.
  - The electronic publication (EPUB) gets these details. The ISBN of the e-book becomes the identifier of the file. Without it, the identifier comes from the title and the authors, as before (D324).
  - A new cover starts with the ISBN and the description. A Typst file can read the table with `toml()`, for example for the copyright page.
  - Each EPUB file gets the accessibility data of schema.org: how a person can read it, its features, and its hazards. Presswork finds the values in the content. A book with an image without alternative text does not declare that its text is sufficient.
- **Reason:** Shops ask for these details, and the European Accessibility Act asks for the accessibility data of e-books. Without the table, an author types the same ISBN in the text, on the cover, and in the form of each shop.
- **Not in this version:** Contributors with roles, prices, the subject codes of the book trade, and metadata files for distributors. The pool of the ISBNs of a publisher.
- **Other options:** The details only on the server. Then a project without a server has none. The metadata of the Typst document. It has no field for a publisher or an ISBN.

## D330. Notes of an e-book

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - The chapter with the footnotes of an electronic publication (EPUB) has its title in the language of the book. Presswork has the word for 31 languages. For English and each other language, the title is "Notes".
  - Each footnote has the type `footnote`. So a reader program can show the note in a small window and not go to the last chapter.
- **Reason:** A German book with a chapter "Notes" looks like a fault. In a novel or a history book, a jump to the end of the book for each note stops the reader.
- **Not in this version:** Notes at the end of each chapter.
- **Other options:** A key in the profile for the title. Then each author must find this key first.

## D331. Marks for quotations in the editor

- **Status:** Accepted, 2026-12-23. Partially replaced by D350. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - The editor marks each quotation whose words or page do not agree with the library (D319). The mark is the dotted line of the house style, and the tooltip describes the problem. A work without text in the library gives no mark.
  - 1.5 seconds after the last compilation, the desktop sends the new quotations to the server. It keeps the result for each quotation, so the server compares a quotation only one time.
  - A change in the library, or **Check the quotations again**, removes the results. Then the server compares all quotations again.
  - An error of the server gives no message, because the author did not ask for the check. The list in the Research workspace still shows such an error.
- **Reason:** An author sees a wrong page number at the time of writing, with the source still at hand. The list alone needs a visit to a different workspace.
- **Not in this version:** A correction with Ctrl+. in the editor. A switch to turn off the marks.
- **Other options:** A mark in the line number area. It does not show which of two quotations in a paragraph has the problem.

## D332. The film does not count for the coverage

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:** The files `film.rs`, `film_scenes.rs`, and `film_colleague.rs` do not count for the line coverage (D216). They record the film about Presswork (D303), and only a person starts them.
- **Reason:** D216 already leaves out `screens.rs`, which draws the screenshots in the same way. The film added 485 lines that no CI job runs. So the coverage told about the film and not about the application.
- **Other options:** A lower floor. It also permits new code without tests. A run of the film in CI. It draws each picture of the film, which is slow.

## D333. A source next to the text

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - The right pane of the Write workspace can show the open source of the library. It is the same reader as in the Research workspace, with the same page, search, and notes.
  - A button in the reader opens the pane. The strip at the right shows the button **Source** while a source is open.
  - The title of the pane is the title of the work.
- **Reason:** A person who writes about a source, translates it, or transcribes it looks at the page all the time. With the reader in a different workspace, each look hides the text.
- **Not in this version:** More than one open source. Files that are not in the library.
- **Other options:** The reader in its own window. It works with two screens only.

## D334. The text of a page goes into the document

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - **Insert the page** puts the text of the page at the cursor and shows the next page. A comment before the text gives the title and the printed page number.
  - Presswork finds the paragraphs from the places of the lines. An indent, a larger space, or a different letter size starts a paragraph. It joins the lines and the parts of divided words, and it leaves out the page number.
  - If the page starts in the middle of a paragraph, there is no empty line before the comment. So Typst typesets the two parts as one paragraph.
  - The marks of Typst in the text, for example `$` and `#`, get a backslash.
- **Reason:** Presses set books again that exist only as scans. Without this function, a person copies the text line by line and removes each line break.
- **Not in this version:** Italics, headings, and footnotes from the page. A comparison of two readings of the same page. The choice of a hyphen at the end of a line.
- **Other options:** The text of the full book at one time. Then nobody compares the pages, and the text of a scan has mistakes on most pages.

## D335. The correct page with Ctrl+.

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:** If the words of a quotation are on a different page (D331), Ctrl+. in the editor offers the citation with the correct page. The cursor can be in the quotation or in its citation. The form of the citation stays, for example `S.` for German pages.
- **Reason:** The keys already give the corrections for spelling and house style. The author does not need the list in the Research workspace for the most frequent correction.
- **Not in this version:** The correct words of the source. An author can change a quotation with intent, so a person must look at both texts first.
- **Other options:** An automatic correction. The page number of the author can be right for a different edition.

## D336. The open problems before a publication

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - The Publish workspace starts with the section **Before you publish**. It shows one line for each kind of open problem, with the number of the problems. If there are none, it says so.
  - The kinds are errors, preflight, the layout, spelling with house style, and quotations that do not agree with the library. The counts come from the checks that run after each compilation, for all files of the project.
  - A click goes to the first problem, or to the workspace with the list of these problems.
  - If the book has an ISBN and no cover, a line says so. The same is true for a cover without an ISBN. A document with neither gets no such line, because it can be an article.
  - The list does not stop an export.
- **Reason:** Each check shows its problems in a different place. Before this list, a publisher had to visit four workspaces to know if a book is ready.
- **Not in this version:** Open tickets and suggestions. Items that a person marks as done. A list that an organization defines for all its books.
- **Other options:** A question before each export. People then click it away, also when a problem is important.

## D337. PDF files of the project as sources

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - A click on a PDF file in the files panel shows it in the right pane, in the reader of the library (D333). It has the pages, the search, and the buttons to insert text (D334).
  - Notes, highlights, and citations are not available, because they belong to an edition in the library.
  - The pane shows one source at a time. A source from the library takes the place of the file, and the opposite.
- **Reason:** An author without a server keeps the sources in the project folder. Before this decision, a click on such a file did nothing.
- **Not in this version:** Files outside the project folder.
- **Other options:** The PDF program of the system. The author then has two windows, and the text does not go into the document.

## D338. Text recognition on the desktop

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - The desktop reads the text of scanned pages with the ocrs engine, as D29 describes. D154 kept the engine without a screen until now.
  - It works for the PDF files of a project (D337). The files of the library get their text from the server.
  - If the page is a picture, the pane shows the button **Read the text**. The first click downloads the two model files of ocrs, 12 MB, from the address of the ocrs project. Presswork compares their SHA-256 digests with the digests in its source.
  - After that, Presswork reads each scanned page when it shows. It draws the page at 200 dots for each inch. The letters get their places, so the search, the selection, and the paragraphs (D334) work as for a normal page.
  - Presswork does not write the recognized text to the disk. It reads a page again when the file opens the next time.
- **Reason:** Books that a press sets again are scans. Without a server, their text was not available in Presswork.
- **Not in this version:** Letters with accents and other alphabets. A text layer in the PDF file.
- **Other options:** The model files in the installer. All users then download 12 MB for a function that some people use. Tesseract. It is a program that the user must install.

## D339. Export all profiles and open the files

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - If a project has more than one export profile, the button **Export all** starts all exports. Each profile shows its own result.
  - The result of an export has the button **Show in folder**. If the export made one file, it also has the button **Open**, which uses the program of the system for this kind of file.
- **Reason:** A book now has files for the printer, for the cover, and for e-book readers (D324, D326). A publisher makes them together after each change. The result told only the path, so a person had to find the file.
- **Not in this version:** An export of selected profiles. The upload to a printer.
- **Other options:** Open each file after its export without a question. With five profiles, five windows then open.

## D340. The open tickets of the whole project

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - The tickets panel has a second part, **In the other files**. It shows the open tickets of the other files of the project, with the path of each file. A click opens the file and selects the text of the ticket.
  - The list **Before you publish** (D336) shows the number of open tickets in all files of the project.
  - The server gives the open tickets of a project with `GET /api/v1/projects/{id}/tickets`. The live connection sends each change, because the desktop subscribes to all documents of the project.
  - If the inbox or a reference opens a ticket, the editor now also selects its text.
- **Reason:** A book has one file for each chapter. An editor had to open each file to find the open questions. A book could go to the printer with a question that nobody saw.
- **Not in this version:** The resolved tickets of the other files. A filter for a person.
- **Other options:** A view of its own in the Plan workspace. The tickets are about the text, so a person needs the text next to them.

## D341. Earlier versions of a local file

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - In a project without a server, Presswork keeps earlier versions of each text file. The chapter about quality promises this local history.
  - Before a save, Presswork copies the text that is on the disk to `.presswork/history/<file>/<time>.txt`. So the first version is the text before the first change.
  - It makes a copy if the newest version is 5 minutes older than the text or more. It also makes a copy if nobody changed the file for 5 minutes, or if the save removes 200 bytes or more.
  - After 7 days, the last version of each day stays. After one year, Presswork deletes it.
  - The **History** pane shows the versions of the open file. A click compares a version with the text in the editor. A button restores it as suggestions, as for a server document (D224).
  - A new name of a file takes the versions along. The versions of a deleted file stay.
  - Presswork writes `.presswork/.gitignore`, so the local data does not go into the Git repository of a user.
- **Reason:** Presswork saves without a question, and Undo ends with the session. An author who deleted a page the day before had no way back without Git or a server.
- **Not in this version:** A name for a version. The comparison of the typeset pages. A list of the deleted files.
- **Other options:** A Git repository that Presswork makes. It is in the way of a repository of the user. Each save as a version. Presswork saves each second while a person types, so the list is then too long to use.

## D342. Folders without the name of the account

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:** The Home tab, the search, and the messages show a folder of the user with `~` at its start, for example `~/books/field-notes`. The log and the files of Presswork keep the full path.
- **Reason:** The path is shorter. A picture of the window does not show the account name of the person.
- **Other options:** Only the name of the folder. Two projects can have folders with the same name.

## D343. Headings and figures in Search everywhere

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:** Search everywhere (D306) also finds the headings and the figures of the document. A result shows its page. A click or Enter goes to its text. A heading shows only if it contains the typed words, so the list stays short.
- **Reason:** A person who writes a long book remembers the name of a chapter, but often not the name of its file. In JetBrains IDEs, the same window finds the names in the code.
- **Other options:** A search of its own for headings. The person must then know a second shortcut.

## D344. Keys for writing

- **Status:** Accepted, 2026-12-23. Partially replaced by D352. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - `Ctrl+B` and `Ctrl+I` put the marks of Typst for bold and italic around the selection, or remove them. Without a selection, they use the word at the cursor. The editor bar has two buttons for this.
  - Typst does not read a mark inside a word. For a part of a word, Presswork writes `#strong[ ]` or `#emph[ ]`.
  - The marks stay inside each paragraph, each heading, and each list item, because Typst needs this.
  - Ctrl+/ changes the lines into a comment and back. The sign agrees with the type of the file.
  - Alt+Up and Alt+Down move the lines. Ctrl+Shift+D makes a copy of them. Tab and Shift+Tab move the lines of a selection to the right and to the left.
  - Enter in a list starts the next item. Enter in an empty item stops the list.
  - Ctrl+G goes to a line. It uses Search everywhere (D306) with a colon before the number.
- **Reason:** All programs for writing have these keys, and a new user tries them in the first minutes. Before this decision, Ctrl+B did nothing.
- **Not in this version:** Keys for headings. New numbers for the items after a new item. Underlined text.
- **Other options:** Ctrl+D for the copy of a line, as in JetBrains IDEs. This key already selects the next place of the same text.


## D345. Images in the text

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - The button **Image…** and the command in Search everywhere open a file dialog. An image that a person drops on the window opens the same next step.
  - A dialog asks for the caption, the description for screen readers, and the width. All of them can stay empty. With a caption, Presswork writes a `#figure`, and without a caption an `#image`.
  - Presswork copies the image into the folder `images` of the project and writes the path from the open file. The same image goes in only one time. A different image with the same name gets a number.
  - In a server project, the image also goes to the server.
  - If a person drops a folder, it opens as a project. A different file goes into the project folder.
- **Reason:** A book has images, and before this decision a person had to copy the file and type its path. The description is a field in the dialog, because the accessibility check (D309) finds each image without one.
- **Not in this version:** A label for the figure. A preview of the image in the dialog. D349 adds the images of the clipboard.
- **Other options:** Insert the image without a dialog. The description then stays empty in most documents.


## D346. The size of the interface

- **Status:** Accepted, 2026-12-23. **Origin:** Default, reviewed by the project owner.
- **Decision:**
  - A person can change the size of the interface from 75% to 200%, as the chapter about the interface describes. The steps are 75, 80, 90, 100, 110, 125, 150, 175, and 200 percent.
  - Ctrl+Plus and Ctrl+Minus change the size, and Ctrl+0 goes back to 100%. The **Settings** have the same buttons, and Search everywhere finds them.
  - The size is the same in all windows, and Presswork keeps it for the next start.
  - The PDF reader draws its pages for the new size, so that they stay sharp.
- **Reason:** Persons with weak eyes need larger text, and a small display needs a smaller interface.
- **Not in this version:** A size for only the text of the editor.
- **Other options:** Only the size of the text. The buttons and the icons then stay small, and each view needs new measures.


## D347. A high-contrast color scheme

- **Status:** Accepted, 2026-12-23. D362 adds a color for examples in fields. **Origin:** Default, reviewed by the project owner.
- **Decision:** The **Settings** have a third color scheme, **High contrast**, with a light theme and a dark theme. Text has a contrast ratio of 7:1 or more, and the lines around fields and buttons have 3:1 or more. The tests that measure the other schemes measure this one also.
- **Reason:** The chapter about quality promises this theme. Persons with weak eyes need it, and it helps in bright light.
- **Not in this version:** Presswork does not follow the high-contrast setting of the operating system, because iced does not report it.
- **Other options:** Stronger colors for all users. The Islands scheme then does not look like the JetBrains IDEs.


## D348. The number of words

- **Status:** Accepted, 2026-12-22. **Origin:** Project owner.
- **Decision:**
  - The status bar of the Write workspace shows the number of words in the document, and in the selection if there is one.
  - The count has the text that shows on the pages, from all files of the document. It does not have code, equations, raw text, comments, and page numbers. A heading that also shows in the table of contents counts one time.
  - A word is a part between spaces that has a letter or a digit, as in word processors. Each Chinese character and each Japanese character counts as one word.
- **Reason:** Authors and journals agree on the length of a text in words.
- **Not in this version:** Writing goals. A count for each chapter.
- **Other options:** The words of the typeset pages. They include the page numbers, the running heads, and the parts of divided words.

## D349. Images from the clipboard

- **Status:** Accepted, 2026-12-22. **Origin:** Project owner.
- **Decision:**
  - If the clipboard has no text, Ctrl+V in the editor looks for an image or a file. An image opens the dialog of D345, and Presswork writes it as `images/pasted-image.png`. A copied file works as a dropped file. A copied folder does nothing.
  - The crate `arboard` reads the clipboard. Only its image function is on. It adds three crates to the lock file.
- **Reason:** A screenshot is in the clipboard first, and before this decision a person had to save it as a file.
- **Not in this version:** The Wayland protocol of the crate. On Wayland, the crate uses the clipboard of the X11 layer.
- **Other options:** A clipboard in Presswork for each system. That code exists in the crate already.

## D350. Quotations of a local project stay on the computer

- **Status:** Accepted, 2026-12-23. **Origin:** Project owner.
- **Decision:**
  - The marks for quotations (D331) ask the server automatically only in a server project.
  - In a local project, the quotations go to the server only if the person opens the list **Quotations** or clicks **Check the quotations again**. The marks of that check then stay in the editor. A new or changed quotation gets a mark after the next check.
- **Reason:** The server has the text of a server project already. The text of a local project is only on the computer, and before this decision, parts of it went to the server without a question.
- **Other options:** A switch in the settings. The person must then know that the function sends text. No marks in local projects. Then a check cannot show its result in the text.

## D351. Each new note starts private

- **Status:** Accepted, 2026-12-23. **Origin:** Project owner.
- **Decision:** Each new annotation in the library is private until its author shares it. This does not change after the author shares an annotation. It replaces this rule of D323.
- **Reason:** With the rule of D323, a note could go to the team by accident.
- **Other options:** The new annotation follows the last choice, as in D323. It saves one click for each note of a team that reads a source together.

## D352. The JetBrains keys for copies and more cursors

- **Status:** Accepted, 2026-12-23. **Origin:** Project owner.
- **Decision:**
  - Ctrl+D makes a copy. Without a selection, it copies the line. With selected words in one line, it puts a copy of the words after them. With a selection of more than one line, it copies these lines.
  - Alt+J selects the word at the cursor, and then adds the next place of the same text. On macOS, the keys are Ctrl+G, as in the JetBrains IDEs.
  - Ctrl+Shift+D also makes a copy, because 0.4.6 has this key.
  - This replaces the key for copies in D344.
- **Reason:** The interface follows the JetBrains IDEs (D275), and a person who knows them expects the same keys.
- **Other options:** The keys of Visual Studio Code, as before. Ctrl+D then selects the next place.

## D353. Only two clean Shift taps open Search everywhere

- **Status:** Accepted, 2026-12-26. This replaces the rule for the Shift key in D306. **Origin:** Default.
- **Decision:**
  - A tap is a push and a release of the Shift key with no other input between them. Two taps in 400 milliseconds open Search everywhere.
  - A different key, a click, or a scroll starts the count again. This is also true when the editor or a field uses the key.
- **Reason:** Text such as `"Go"` or `USA` needs the Shift key for each character. The earlier rule counted only the keys that no field used. So usual text opened the popup, and the next characters went into its field.
- **Other options:** A shorter time limit, which stops some of the mistakes but not all. A setting to stop the key, which corrects the problem only for persons who find it.

## D354. Text that another program changed

- **Status:** Accepted, 2026-12-26. This replaces the rule in D301 for a file that another program changed. It also replaces the undo step in D210. **Origin:** Default.
- **Decision:**
  - Presswork examines the open files when its window gets the focus, and before it changes more than one file. These changes are **Replace all**, a new file name, and a new label name.
  - If another program changed a file and the editor has no unsaved text of it, the editor shows the new text. The cursor and the suggestions stay at their text.
  - If the editor has unsaved text of the file, Presswork does not save it. A note names the file and has the button **Use the text on the disk**. The next save replaces the text on the disk, and Presswork keeps the text of the other program as an earlier version.
  - A **Save** command before the note does not replace the file. It shows the note.
  - The text from the disk is not a step in the undo history. The same is true for the paths that Presswork changes after a new file name. So an undo cannot bring back a path to a file that is not there.
  - A note with a button comes back after a later note closes. The button does not stay on a note that it does not belong to.
- **Reason:** **Replace all** and a new file name wrote the old text of the editor over the changes of the other program, without a note. A book is frequently in Git, and a command there changes files while Presswork is open.
- **Other options:** A merge of the two texts, which can make a text that no person wrote. A file watcher, which gives the same result with more parts. A question before each change.

## D355. A compilation that does not end

- **Status:** Accepted, 2026-12-26. D366 replaces the limit of 10 seconds. D374 replaces the part about the old compilation, which now stops. **Origin:** Default.
- **Decision:**
  - After 1 second, the status bar says that Typst compiles the text. After 10 seconds, it says that Typst needs a long time.
  - If the text changes after these 10 seconds, Presswork starts a new compilation with a new engine. It does not wait for the old compilation, and it does not use its result.
  - Not more than three old compilations can run at the same time. The time limit becomes two times longer for each of them.
- **Reason:** Typst cannot stop a compilation. A loop without an end in the text stopped the preview until the next start of Presswork, also after the user corrected the text.
- **Not in this version:** An old compilation uses one processor core until it ends or Presswork closes.
- **Other options:** The compilation in a different process, which can stop. But each change then sends the pages between the processes, and the preview becomes slower.

## D356. One window for each project

- **Status:** Accepted, 2026-12-26. **Origin:** Default.
- **Decision:**
  - A path from a second start of Presswork opens in the window that has its project. If no window has the project, it opens in the focused window.
  - If the window already has the project, Presswork only shows the file. The tabs, the undo history, and the unsaved text stay.
  - The title of a window has the file and the name of the project, for example `chapters/one.typ · Field Notes – Presswork`.
  - A project folder and a link to it are one project in the list of recent projects.
- **Reason:** `presswork book/one.typ` did not open the file when a different window had the project. With the same title on all windows, a person could not select a window in the task bar.
- **Other options:** A new window for each path, which can open one project two times.

## D357. The windows come back after a sudden stop

- **Status:** Accepted, 2026-12-26. This replaces the time between two copies in D289. **Origin:** Default, from the data safety rules in [Quality](quality.md).
- **Decision:**
  - The data folder has a list of the open windows, `open-windows.json`. For each window, it has the project, the tabs, the active file, and the cursor of each file. Presswork writes it 1 second after a change.
  - The list goes away when the last window closes. If the list is there at the start, Presswork stopped suddenly. It then opens the same windows, files, and cursors again. The size and the position of each window also come back.
  - A path in the start command opens in its own window, or in the window that has its project.
  - A server project opens again after Presswork gets the list of projects from the server.
  - Presswork removes the list when it reads it. It writes the next list after 10 seconds. So a book that stops Presswork at each start does not open again and again.
  - Presswork writes the recovery copy of D289 after each change to the text. If a copy takes more than 5 milliseconds, the disk is slow. Presswork then waits for the usual 3 seconds.
- **Reason:** After a crash, Presswork showed the home page, and the last 3 seconds of text were not there. The quality rules promise the same windows, files, and cursors, and no lost edit.
- **Not in this version:** Presswork does not wait until the disk has the copy. A power failure can thus lose the text that the operating system did not write yet.
- **Other options:** The same windows also after a usual stop, which hides the home page. A write that waits for the disk after each key, which makes the editor slow.

## D358. The keyboard in dialogs

- **Status:** Accepted, 2026-12-26. **Origin:** Default, from the rule for the keyboard in [Quality](quality.md).
- **Decision:**
  - A dialog opens with the focus in its first text field. If it has no text field, the editor behind it loses the focus.
  - Tab goes to the next text field of the dialog, and Shift+Tab to the previous field. They go around at the ends. The dialog for tables keeps its own rules for the cells.
  - Without a dialog, Tab in a text field goes to the next field of the window.
  - Escape closes each dialog. One list in the code has all dialogs, and the three keys use this list.
  - Enter in a field of the server dialog sends the form when all fields have text.
- **Reason:** Only two dialogs had the Tab key. In the form to sign in, the email address and the password went into the first field. The dialog for equations did not take text until a click.
- **Not in this version:** The focus does not go to buttons, lists, and check boxes, because the toolkit has no focus for them.
- **Other options:** Rules for the keys in each dialog, as before. A new dialog then starts without them.

## D359. The text and the deletion of a task

- **Status:** Accepted, 2026-12-26. **Origin:** Default, from D106 and D114.
- **Decision:**
  - The details of a task have a form for the title and the description. **Save** sends them together. The form stays open until the server has the text, so a text that the server refuses is not lost.
  - The details also have **Delete**, with a question. The deletion includes the comments, as on the server.
  - A member sees **Delete** only for the tasks that the member made. An administrator sees it for all tasks. If the desktop does not know the user, it shows the button, and the server decides.
  - A deletion without a connection waits in the queue of changes. If the task is gone already, the deletion is complete.
  - A long title goes to the next line. The buttons of the task stay at the end of its row.
- **Reason:** A task had a description in the model, but no person could write one. A task with an incorrect title stayed until an administrator used the database.
- **Other options:** Fields that are always open and save after each key. Two persons can then overwrite the words of each other.

## D360. The preflight problems on the Publish page

- **Status:** Accepted, 2026-12-26. This adds to D336. **Origin:** Default.
- **Decision:** Below the line with the number of preflight problems, the Publish page lists the first 10 problems. Each problem has its page, its export profile, and its text, as in the export report. A click goes to the source. A last line shows how many more problems there are.
- **Reason:** The page told that there were two problems. It told which problems only after an export.
- **Other options:** The list only on the pages of the preview, where a person must look at each page.

## D361. The title and the authors of a PDF file

- **Status:** Accepted, 2026-12-26. **Origin:** Default.
- **Decision:**
  - The form for a new work gets its title and its creators from the information dictionary of the PDF file.
  - Presswork ignores a title that is the name of a file or a program, for example `Microsoft Word - Chapter 2` or `book.indd`. It then uses the file name, as before.
  - A name with two or three words changes to the form with the family name first. Presswork ignores a login name, which has one word without a capital letter.
  - The date in the file is the date of the PDF file and not of the edition. So Presswork does not propose a year.
- **Reason:** A scan with the name `scan0042.pdf` got the title "scan0042", although the file had the correct title.
- **Other options:** The words of the title page, which need the text of the pages. The XMP data, which most files repeat in the information dictionary.

## D362. Examples in fields in the high-contrast scheme

- **Status:** Accepted, 2026-12-26. This adds to D347. **Origin:** Default.
- **Decision:** The example text in an empty field has its own color. In the high-contrast scheme, the contrast of this color to the field is a little more than 7:1, which is the minimum of D347. Its contrast to the color of typed text is 2.5:1 or more. Before, it was 1.5:1 in the light theme and 1.3:1 in the dark theme.
- **Reason:** The example had almost the same color as typed text. In the form for a new work, "Tolstoy, Leo" looked like the author that Presswork found.
- **Other options:** Examples below the field and not in it, which makes each form longer. Italic letters, which need one more font file.

## D363. A compilation continues from the earlier pages

- **Status:** Accepted, 2026-12-26. **Origin:** Default. D373 replaces two parts: Presswork now uses changed Typst crates, and an export can be different from the file of the official command line.
- **Decision:** After an edit, the built-in Typst engine starts with the page numbers, headings, and references of the last pages that it made.
  - Typst examines if the new pages agree with these values. If they agree, one layout is sufficient. If not, the engine makes the layout again from the new pages, not more than three times in total.
  - If the pages do not agree after three layouts, or if there is an error, the usual compilation of Typst starts. Its pages and its messages are the result.
  - A document that does not settle always uses the usual compilation.
  - An export always compiles the document from the start. So the exported file is the same as the file from the command line, and it does not depend on earlier edits.
- **Reason:** The usual compilation starts without these values. So a book with page numbers in its contents needed three layouts for each edit. On the test computer, an edit in a book of 244 pages took 220 ms, which was more than the limit of 150 ms in [Quality](quality.md). Now it takes 80 ms.
- **Not in this version:**
  - An edit in a heading changes these values. So it still needs two or three layouts.
  - A document can have two correct results, for example text that shows only because it was there before. Then the preview can show a different result from the export. When you open the project again, the preview starts from the start too.
- **Other options:** A changed copy of the Typst compiler, which makes each new Typst version more work. A longer wait before each compilation, which makes the preview later and not faster.

## D364. Plan and Research without a server

- **Status:** Accepted, 2026-12-26. **Origin:** Default.
- **Decision:** Without a server document, the two workspaces show the data of the open project.
  - Plan shows the chapters of the document, with the number of words and the first page of each chapter. A chapter is a heading of the highest level that the document uses. Its words include its title and its footnotes. Text before the first chapter has its own line. A click opens the chapter in the editor.
  - Research shows the PDF files and the bibliographies of the project folder. A PDF file that an export profile writes is not in the list. A click opens the file.
  - Below the list, one sentence shows what a server adds, with the button to connect.
  - If no project is open, the page has the buttons **Open folder…** and **Connect to a server…**.
- **Reason:** The two pages showed only a title, one sentence, and a button. A person who works alone saw two empty workspaces. [Quality](quality.md) says that an empty state shows what to do first.
- **Other options:** No tabs for the two workspaces without a server. Then the tabs change position after a connection. Tasks in a local file, which need a second task system that does not sync with the server.

## D365. Each compilation reads a file one time

- **Status:** Accepted, 2026-12-26. **Origin:** Default.
- **Decision:** The built-in Typst engine keeps the files of the project in memory, with their parsed text.
  - Each compilation reads a file from the disk one time. If its content is the same as before, the engine uses the parsed text again.
  - The engine compares the content and not the date of the file. Thus a change always shows in the next compilation, also if the date or the length stays the same.
  - The outline, the checks, and the word count use the same files as the pages. A change on the disk after the compilation does not move their positions.
  - A file goes out of the memory after ten compilations that do not use it.
- **Reason:** The engine read and parsed the full chapter again for each heading and for each problem in the text. The outline does this work on the thread of the window. In a book of 1,070 pages, the window stopped for 3 seconds after each compilation, and the checks needed 23 seconds. Now the outline needs 8 ms and the checks need 0.5 seconds.
- **Other options:** The outline on a different thread. The window does not stop then, but the checks stay slow. A watch on the folder, which does not see each change on network drives.

## D366. More time for a large book

- **Status:** Accepted, 2026-12-26. This replaces the limit of 10 seconds in D355. D374 stops the old compilation. **Origin:** Default.
- **Decision:** Presswork starts a new compilation beside a slow one only after four times the longest compilation of the project.
  - The longest compilation is the longest one that ended after you opened the project. The limit is never less than 10 seconds.
  - Before the first compilation ends, the limit is 5 minutes.
  - A compilation that Presswork left behind does not change the limit.
- **Reason:** In a book of 5,000 pages, one changed word needs 34 seconds. With the limit of 10 seconds, each further change started the work again from the first page. The preview stayed old for more than 3 minutes, and then the memory was full. The status bar also told the user to look for a loop that does not end.
- **Not in this version:** If the first compilation needs more than 5 minutes, a change after that time starts a second one.
- **Other options:** Four times the last compilation. But a compilation without a real change is very fast, and the next edit then gets only 10 seconds.

## D367. A complicated book in the performance test

- **Status:** Accepted, 2026-12-26. This adds to D272. **Origin:** Default.
- **Decision:** The CI job "Performance" also measures a book of 300 pages with the parts of a technical book.
  - The book has chapter files, citations, equations, theorems, figures, tables, code, footnotes, references, running heads, and an index.
  - Its limits are in [Quality](quality.md#performance-limits). They are higher than the limits for a book with only text, because Typst has more work for each page.
  - The job also measures the outline and the checks after a compilation. The outline has a low limit, because the window waits for it.
  - The book has its own test program. Thus the two books do not use the processor and the memory at the same time.
- **Reason:** The first book is one file with headings, text, and some footnotes. On the same computer, an edit needs 50 ms in that book and 335 ms in a technical book of the same length. The first book did not show the problem of D365.
- **Other options:** A book of 5,000 pages, which needs some minutes and 12 GB of memory for each run.

## D368. Keep the results of three layouts

- **Status:** Accepted, 2026-12-27. This replaces the count of compilations in D274. **Origin:** Default.
- **Decision:** The built-in Typst engine removes old results from its cache after each layout of the document, and not only after each compilation.
  - After an edit, the engine keeps the results that the last three layouts used. An edit that moves no page number needs one layout. Thus an undo of such an edit still uses the earlier results.
  - When a document opens, and when an export compiles it from the start (D363), the engine keeps only the results of the last layout.
  - After a compilation with errors, it keeps the results of the last ten layouts, as before.
  - Typst cannot remove results during a compilation. So Presswork does the layouts of a new document itself, with the same steps as Typst. Tests compare the pages and the messages with those of Typst.
  - The new pages show before the engine removes the old results. The next compilation waits until this work ends.
- **Reason:** A new title or a longer paragraph can need three layouts, and each layout left its results in the cache for three more edits. In a complicated book of 1,070 pages, the process used 2.8 GB after nine changes. Now it uses 1.8 GB, and an edit takes the same time. In a book of 5,000 pages, a new title filled the memory of a computer with 16 GB. Now it needs 8.8 GB.
- **Not in this version:** An export after an edit needs as much time as the start of the book, because it does not use the results of the preview.
- **Other options:** Keep the results of one compilation, which makes an undo slow and still keeps the results of each layout in it. Keep only the last layout after an edit, which makes an edit with three layouts two times slower.

## D369. The memory allocator mimalloc

- **Status:** Accepted, 2026-12-27. **Origin:** Default.
- **Decision:** The desktop app and the command-line tool use the allocator [mimalloc](https://github.com/microsoft/mimalloc) and not the allocator of the operating system. The performance tests use it too.
  - On Linux, it does not use huge memory pages, which saves 5% of the memory.
- **Reason:** Typst makes and removes many small objects in more than one thread. In a complicated book of 1,070 pages on Linux, an edit takes 1.0 to 1.2 seconds with mimalloc and 1.2 to 1.6 seconds without it. The memory is almost the same.
- **Not in this version:** Measurements on Windows and macOS.
- **Other options:** The allocator jemalloc, which gives almost the same result and does not support Windows with the usual compiler. Link-time optimization of the program, which makes the build two times longer and an edit not faster.

## D370. The Structure panel builds only the rows in view

- **Status:** Accepted, 2026-12-27. **Origin:** Default.
- **Decision:** The Structure panel builds the rows that a person sees and four more on each side. An empty space replaces the other rows, so the scroll bar has the correct size. All rows have the same height. The list of works in the library did this already, and the two lists now use the same calculation.
- **Reason:** The window builds the panel again after each keystroke. In a book of 5,000 pages, the panel has some thousand rows. With all of them, six keystrokes needed 2.2 seconds of work in the window. With the rows in view, they needed 2.0 seconds. D371 removes the larger part.
- **Not in this version:** The Index panel builds all its rows. It is closed at the start, and its rows do not have the same height.
- **Other options:** Build the panel again only after a compilation. The widgets of iced for this keep all rows, and each scroll and each click still examines all of them.

## D371. The preview builds only the pages near the view

- **Status:** Accepted, 2026-12-27. **Origin:** Default.
- **Decision:** The preview builds widgets only for the pages in view and for one screen of pages above and below. The strip with the small pages does the same. An empty space replaces the other pages, so the scroll bar and the position of each page do not change.
- **Reason:** The preview drew only the images of the near pages (D202), but it built the widgets of all pages after each keystroke. In a book of 5,000 pages, six keystrokes needed 2.0 seconds of work in the window. Now they need 0.1 seconds. In a book of 1,070 pages, D370 and this decision together changed the time from 0.45 to 0.13 seconds. So the length of the book has almost no effect.
- **Other options:** Keep the widgets of all pages between two keystrokes. Iced then still examines all of them for each layout and for each event.

## D372. Small images for the thumbnails

- **Status:** Accepted, 2026-12-27. **Origin:** User.
- **Decision:**
  - While the strip is open, the preview draws a small image for each thumbnail in view and for one screen of thumbnails above and below. The image is 144 pixels wide, which is two pixels for each point of the screen.
  - The thumbnails in view come first, in groups of eight, on their own thread. So they do not delay the pages.
  - The preview keeps up to 128 small images. It removes all of them when the strip closes.
- **Reason:** The thumbnails used the images of the pages (D180). Since D202, the preview has these images only near the current page, so almost all thumbnails were empty. In a book of 792 pages with complex figures, one small image takes 7 ms, and 128 of them use approximately 16 MB. An image of a page uses approximately 4.5 MB.
- **Other options:** The full images of the pages for the thumbnails, which use much more memory. Small images of all pages after each compilation, which delay the preview of a long book.

## D373. Patches for Typst

- **Status:** Accepted, 2026-12-27. D376 adds patches for the PDF library of Typst. D386 adds a setting for the official pages. **Origin:** Project owner (the patches, their place, and corrections that change pages). Default (the details).
- **Decision:**
  - Presswork uses the official Typst releases with its own patches. The patches are in `third-party/typst/patches`, one for each subject.
  - The repository also contains the crates that the patches change, now `typst-html`, `typst-layout`, and `typst-library`. So a build needs no other step. A script writes these crates from the files on crates.io and the patches.
  - A patch can correct pages. It adds no functions or settings to the Typst language, so each document also compiles with the official Typst.
  - Presswork follows the releases of Typst, not its daily versions. For a new release, Git moves the patches to the new version. The patches stay in Presswork. The project does not send them to Typst.
  - CI fails if the crates do not agree with the patches, or if the build uses an official crate in place of a changed crate. If a patch changes, CI also runs the tests of Typst with the patches.
  - The first patches make citations faster, decrease the memory of text, keep a footnote with its reference, and keep all text of a split table or block.
- **Reason:** Citations used almost all the time of a compilation in a long book, and only Typst can correct this. In a book of 5,014 pages with 15,195 citations, a changed word took approximately 30 seconds and now takes 2 to 4 seconds. In official Typst, a footnote can come before its reference, and a table can lose text at a page break without a message. A printed book must not have these faults.
- **Not in this version:** A setting for the pages of the official Typst 0.15.1. The managed toolchain runs the official program only for a different version.
- **Other options:** A public or a private fork, which needs a second repository. Only the patches in the repository, which needs a script and a network connection before each build. No corrections that change pages.

## D374. A compilation can stop

- **Status:** Accepted, 2026-12-27. This adds to D355 and D366. **Origin:** Project owner (the patch). Default (the details).
- **Decision:** A patch for Typst makes it possible to stop a compilation that is in progress.
  - Presswork stops a compilation when it starts a new one in its place, when you open a different project, and when you close the window.
  - Typst looks for the request at each call of a function in the document, at each turn of a loop, and at each block of the layout. It also looks in the threads that it starts.
  - A stopped compilation gives no result, and it leaves no incomplete result in the cache of Typst.
  - The limits in D366 do not change. Presswork still does not stop a compilation only because you continue to type.
- **Reason:** A loop without an end used one processor core until Presswork closed, and its memory could continue to increase. An endless loop now stops in approximately 2 ms, and a book of 5,014 pages in less than 0.3 seconds.
- **Not in this version:** A stop in one call of a built-in function. For example, `range(99999999)` ends first, which needs up to 4 seconds. A stop in the code of a package plugin. For this condition, not more than three old compilations can still run at the same time (D355). A limit for the memory of a compilation.
- **Other options:** An error from Typst in place of a stop. But Typst keeps errors in its cache, and the next compilation then gets the same error. The compilation in a different process (D355).

## D375. The margins in the Typst output

- **Status:** Accepted, 2026-12-27. This adds to D181, D185, D194, and D195. **Origin:** Project owner (the patch). Default (the details).
- **Decision:** A patch for Typst gives the margins of each page. Presswork uses them for three functions:
  - The typesetting QA report finds text that goes into the margins. The text can be one line of a paragraph, a heading, or a table cell. All text on one line is one problem. The key `margins = false` in the `[typeset]` table switches the check off.
  - The guides of the preview draw a line around the text area of each page.
  - `baseline-from = "margin"` in the `[typeset]` table starts the baseline grid again at the top margin of each page. Then `baseline-start` is the distance from the top margin. Without this key, the grid starts at the top edge of the page, as before.
- **Details of the check:**
  - The report ignores text in the header, the footer, and the background. It also ignores text from `place`, because authors use it for notes in the margin.
  - At the sides, the text must go more than 0.5 pt into the margin. Typst lets punctuation go a small distance into the margin, so its limit is 30 % of the text size.
  - At the top and the bottom, the limit is the text size. A formula in the first line of a page is frequently higher than its line, and this is not a fault.
  - The check measures the ink of the letters, not the height of their font.
- **Reason:** Typst gives no warning when a long word or a wide table goes into the margin. In print, the binding or the cut can remove this text. Pages with different top margins cannot use one grid from the top edge of the page.
- **Not in this version:** Images and lines that go into the margins. Many books do this with intent.
- **Other options:** The check only when the manifest asks for it. The box around the content of a page in place of the margins.

## D376. PDF/X-4 files for printers

- **Status:** Accepted, 2026-12-27. This adds to D182, D184, and D373. **Origin:** Project owner (the patch). Default (the details).
- **Decision:** An export profile can make a PDF/X-4 file with the standard `x-4`. The key `icc-profile` gives the path of the ICC profile of the printer.
  - Two sets of patches add the standard: one for Typst and one for krilla, the PDF library of Typst. The patches for krilla are in `third-party/krilla`, with the same structure and the same script as the patches for Typst. The commands `open` and `save` of the script now need the name of the project.
  - The file has PDF version 1.6, a trim box on each page, all fonts, and the ICC profile as its output intent.
  - Black and gray colors use only the black ink. CMYK colors stay the same. RGB colors keep their sRGB profile, and the printer converts them.
  - The file has no links and no structure for screen readers.
  - The export gives an error if the ICC profile is missing, or if it is not a CMYK profile of a printer. It also gives an error if the document has no title or contains an attached file or an image that is a PDF file. Preflight finds these images before the export.
  - PDF/X-4 does not go together with PDF/A or PDF/UA in one file.
- **Reason:** Many printers ask for PDF/X. In other PDF files from Typst, black text is a gray color with a profile. A printer can then make it from four inks, and small text is not sharp.
- **Not in this version:** ICC profiles that come with Presswork, because their licenses are different for each profile. A conversion of RGB colors to CMYK in Presswork. A soft proof. PDF/X-1a and PDF/X-3, which do not permit transparency. PDF/X-4p, which only names the ICC profile. PDF/X files from a different Typst version.
- **Limit:** There is no free program that validates PDF/X. The tests examine the parts of the file, but a printer or Adobe Acrobat must confirm it.
- **Other options:** A conversion of the PDF file with Ghostscript, which changes fonts and transparency and is a large program. PDF/X-6, which few printers accept at this time.

## D377. The state of the compilation

- **Status:** Accepted, 2026-12-27. This adds to D180. **Origin:** Project owner (a review of the interface). Default (the details).
- **Decision:**
  - The status bar shows "Not compiled" and the number of errors if the last compilation has errors. A click goes to the first error. The bar shows this text at each width of the window.
  - The status bar shows the duration, the number of words, and the cursor position if there is sufficient space for them. The limits are different when the preview is beside the editor.
  - The error bar of the preview gives the file of the error if the error is not in the open file. It lies on top of the pages, so the pages do not move. It shows only after the error stays for 1 second.
  - Each button in the toolbar of the preview has a tooltip.
- **Reason:** "Compiled in 20 ms" was also the text after an error, so the pages looked correct when they were old. An error of half a word moved the pages down and up again at each pause.
- **Other options:** The error only in the preview. A gray layer on the old pages, which makes them difficult to read.

## D378. The button of find and replace names its result

- **Status:** Accepted, 2026-12-27. This adds to D292. **Origin:** Project owner (a review of the interface). Default (the details).
- **Decision:**
  - The button in **Find in the project** shows the number of the results, for example "Replace 18 results". With an empty replacement, it is red and shows "Delete 18 results". Without results, it is inactive.
  - After the change, the notice names up to 4 files and the number of the other files.
  - The found text has a mark in each row. The marks in the editor have a thin border, so they are not only a color.
- **Reason:** "Replace all" with an empty field deleted a word in all files. Nothing told the person before or after, and one undo does not restore more than one file.
- **Other options:** A dialog that asks each time. People learn to confirm such a dialog without a look at it. One undo for all files, which must also change files that are not open.

## D379. The sequence of the results in Search everywhere

- **Status:** Accepted, 2026-12-27. This replaces the sequence of the groups in D306. **Origin:** Project owner (a review of the interface). Default (the details).
- **Decision:**
  - The group with the best result comes first. If two groups are equal, the old sequence stays: files, headings, figures, commands, and recent projects.
  - No more than 3 figures show, because their captions contain many words.
  - The list scrolls so that the selected result is always in view.
  - Ctrl+K also opens the search. Ctrl+Comma opens the settings. On macOS, use Cmd.
  - Each command shows its keys, and the Presswork menu shows the same keys.
  - In the **New project** dialog, the Up and Down keys select a template, and Enter makes the project.
- **Reason:** The command with the exact name was below 6 figures. The arrow keys moved the selection out of the visible part of the list.

## D380. Signals for the things that do not work

- **Status:** Accepted, 2026-12-27. This adds to D189, D212, and D313. **Origin:** Project owner (a review of the interface). Default (the details).
- **Decision:**
  - The settings list the languages that Presswork checks. Without a dictionary, they say that Presswork does not check the spelling, and a button opens the list of the dictionaries. The panel is now named "Typst versions and dictionaries".
  - The status bar counts only the log entries of Presswork, not those of its libraries. It shows the number of warnings only if there is an error or if the log panel is open.
  - The **Notifications** icon has a mark until the person opens the list or closes the notice.
  - **Suggest** and the list of persons show only where a person can write text.
  - The borders of text fields, lists, and check boxes have more contrast, as WCAG 1.4.11 asks.
- **Reason:** Without a dictionary, no word has a mark, and the text looks correct. People read the number of the log warnings as problems of their document. Empty check boxes looked selected in the dark theme.

## D381. The lists follow the open file

- **Status:** Accepted, 2026-12-27. This adds to D175, D204, D311, and D370. **Origin:** Project owner (a review of the interface). Default (the details).
- **Decision:**
  - Structure marks the heading at the cursor also in a chapter file, and scrolls to it. The breadcrumbs show this heading and the headings above it.
  - The files panel scrolls to the open file. Its names are in the natural sequence, so 2 comes before 10.
  - A click on a folder folds or unfolds it. Presswork keeps this for each project in `window-places.json`. A folder with more than 20 files and no Typst file starts folded, because it usually contains only images.
  - A name that is too long for its row ends with "…". A tooltip then shows the full name.
  - The titles of the tool windows start at the same distance from the edge as their lists.
- **Reason:** In a book, the text is in the chapter files, and there Structure gave no position. With 60 chapters and 200 images, the open file was not in the visible part of the list.

## D382. A second click before an action without undo

- **Status:** Accepted, 2026-12-27. **Origin:** Project owner (a review of the interface). Default (the details).
- **Decision:** The first click on these buttons only shows the question in the same row. The second click, on the red button, does the action. **Cancel** is where the first button was, so a double click does not confirm.
  - Delete a note on a PDF file.
  - Close the link of a proof, which also deletes its pages and stops the comments.
  - Revoke an access token or an invite.
  - Make a person a server administrator.
- **Details:** The tasks, the members, and the files already have this question. Actions in the rows of a list have the accent color, as links have.
- **Reason:** These actions have an immediate result for other persons, and Presswork cannot undo them. One incorrect click was sufficient.
- **Other options:** A dialog, which hides the row. An undo for each action, which the server does not have.

## D383. Notices that close, and problems in groups

- **Status:** Accepted, 2026-12-27. This adds to D185, D311, and D313. **Origin:** Project owner (a review of the interface). Default (the details).
- **Decision:**
  - A notice without a button closes after 8 seconds. It stays in the list, and the icon of the list keeps its mark. A notice with a button stays until the person acts.
  - While the list of the notifications is open, a new notice shows only in the list. The card covered the buttons of the list.
  - A notice about a result, for example an export of a file, has an information icon. The warning icon stays for problems.
  - The typesetting QA report shows one heading for each kind of problem with the number of problems. Each row has the size and the page, for example "215% · page 12", with the largest first. The tooltip has the full sentence.
  - Alt and a number opens a tool window also when a text field has the focus. The text fields do not get these keys.
- **Reason:** A notice stayed for the full session if nobody closed it. In a book, the report had 480 equal sentences, and the worst lines were between the harmless ones.

## D384. Equal problems in one row before the export

- **Status:** Accepted, 2026-12-27. This adds to D283 and D336. The links and the limits of a row are replaced by D432. **Origin:** Project owner (a review of the interface). Default (the details).
- **Decision:**
  - In **Before you publish**, problems with the same sentence are one row with their number and a link for each page.
  - The list shows 10 rows and 20 pages for each row. A button shows all of them.
  - A problem that has a place in the source has the edit icon, as below the export profiles.
  - After an export, the profile shows only the number of its problems if the list above already has them.
- **Reason:** The list showed 10 of 49 lines, and there was no way to see the others before an export. After the export, the same lines showed a second time.

## D385. Small aids for the reader

- **Status:** Accepted, 2026-12-27. This adds to D208, D214, and D223. **Origin:** Project owner (a review of the interface). Default (the details).
- **Decision:**
  - The comparison of two texts marks the words that changed in a line. If fewer than half of the words are the same, the line has no marks.
  - The list of the local versions names its file. Each version shows how many words more or fewer it has than the text now.
  - All dates have one form, for example "23 November, 15:12". The year shows only if it is a different one. Files, forms, and the log keep `2026-11-23`.
  - The sign-in form adds `https://` to an address without it. It never adds `http://`. A problem with the address shows below its field.
  - Before the first project, **New project…** is the main button on the Home tab.
- **Reason:** A paragraph is one line in the source. One new word gave 16 red and 16 green rows. A list of times does not help to find the version with the lost text.

## D386. Official pages or corrected pages

- **Status:** Accepted, 2026-12-27. This adds to D373. **Origin:** Project owner (both are available). Default (the details).
- **Decision:**
  - The built-in Typst has two layouts: the corrected pages, and the pages of the official release. Each project selects one in the Toolchains panel. The corrected pages stay the default.
  - One engine gives both. A switch in its library, `corrections`, turns off the parts of the patches that change pages. The patches for speed, memory, margins, PDF/X-4, and the stop of a compilation stay on.
  - The project file has `typst-corrections = false` for the official pages. The command line reads the same key, and the build report names the layout.
  - The status bar shows **official pages** while a project uses them.
  - After a change between the two layouts, the last pages stay until the new pages are ready. The preview keeps its place, so that a person can compare a page.
  - All tests of Typst must pass with the corrections and without them. A test of Presswork compares the official pages with the pages of the official program.
- **Reason:** A person who shares a book with users of the official Typst, or who must keep the page breaks of a finished book, needs the official pages. The managed toolchain runs the official program, but then the Structure panel, the jumps, and the typesetting QA report are not available.
- **Other options:** The official crates as a second engine in the program, which makes Presswork much larger and needs each function two times. The official program from GitHub for the built-in version, which loses the functions above. The official pages as the default, which can lose text without a message.

## D387. A page never becomes white between two pictures

- **Status:** Accepted, 2026-12-27. This adds to D202, D297, and D337. **Origin:** Project owner (no flash on a reload). Default (the details).
- **Decision:**
  - The preview keeps the last picture of each page that changed. The new picture is on top of it.
  - The last picture goes away half a second after all new pictures are drawn. A page that changes fast keeps its last two pictures.
  - The PDF reader does the same after a change of the zoom or of the width. It moves to the new position of the page at once, so it does not drop the picture of that page.
  - A PDF file that opens again keeps its page, its zoom, and its pictures until the new ones are there.
- **Reason:** After each word, the changed page was white for 100 to 170 milliseconds: first while Presswork drew the picture, then while the graphics library loaded it. That library shows a new picture only one or more frames after the first request. A PDF file that opened again after an export started at its first page.
- **Other options:** The new picture only after the library loaded it. The library can load a picture before its first use only for one window, but the preview can be in two windows.

## D388. Lines of whole pixels and one edge for each panel

- **Status:** Accepted, 2026-12-27. This adds to D275 and D316. **Origin:** Project owner (measure the spacing and correct it). Default (the values).
- **Decision:**
  - Each line of text has a height in whole pixels: 14, 16, 20, or 24. The lint does not accept the text, the field, or the list of iced without this height.
  - The first line of each island is 32 pixels high: a title, the tabs of the editor, the tabs of the Plan workspace, or the header of the library.
  - In a panel, the title, the rows, the fields, and the notes start 12 pixels from the edge.
  - The toolbars of the editor and of the preview have the same icons and the same distances.
  - A field and the button next to it have one height, with 8 pixels between them.
- **Reason:** The measured boxes of 101 screens showed the causes. iced uses 1.3 times the type size as the height of a line, which is 15.6 or 16.9 pixels. As a result, 57 percent of the texts started between two pixels, and the rows of a list did not have equal distances. The line below the tabs of the editor was 3 pixels lower than the line below the title of the preview. In 61 screens, the rows started 4 pixels to the right of the title above them.
- **Other options:** A larger distance between all parts, which shows less text and does not correct the edges. A test that measures all screens, which is slow and fails for each correct exception.

## D389. Rust 1.101

- **Status:** Accepted, 2026-12-27. This replaces the version in D16. **Origin:** Project owner.
- **Decision:** `rust-toolchain.toml` pins Rust 1.101.0. The crates need Rust 1.101 or later.
- **Reason:** The project stays on the current stable compiler and its lints.
- **Other options:** Rust 1.100.0 until a crate needs a later version.

## D390. Repairs for lines of the QA report

- **Status:** Accepted, 2026-12-27. This adds to D185 and D192. **Origin:** Project owner (the function and the limit of 1 percent). Default (the details).
- **Decision:**
  - A wand button is next to each widow, orphan, loose line, short last line, and group of stacked hyphens. It starts a search for a letterspacing that corrects the paragraph.
  - Presswork typesets the full document again for each version: 0.25, 0.5, 0.75, and 1 percent of the type size, tighter and looser. A version is a repair only if the paragraph then has no problem and no other paragraph gets a new problem.
  - The panel shows a maximum of three repairs, with the pages that each one changes. The versions that change the fewest pages come first. The search stops when three versions change only the pages of the paragraph.
  - The preview shows the pages of the selected repair. The user can also show the pages as they are now. Nothing changes in the text before **Use this version**.
  - A repair puts `#text(tracking: …)[…]` around the paragraph, and the words stay as they are. So the tickets on these words also stay. A second repair of the same paragraph changes the number and does not add a second function.
  - The change adds to the letterspacing that the paragraph has. A change of the text, a different workspace, and Escape end the search.
- **Reason:** The report found the problems, but the user had to correct each one by hand and then look for new problems on the pages after it. In a test book with 281 pages, a search found a repair for 17 of 21 problems, and 16 of these repairs changed only one page. A search took 2.2 seconds.
- **Not in this version:** One command that repairs all paragraphs. A proposal for how many characters to add or remove when no letterspacing is sufficient.
- **Other options:** A limit of 1.5 percent, which corrects more paragraphs, but a reader can see the difference. A different `costs` value for the paragraph, which moves the lines but cannot make a line shorter. Small text edits by AI (M8), which need a review of the words.

## D391. The corrected Typst has a name of its own

- **Status:** Accepted, 2026-12-27. This adds to D386. **Origin:** Project owner (the suffix). Default (the details).
- **Decision:**
  - Presswork shows the built-in Typst with the corrections as `0.15.1-pw`. The official pages keep the plain version `0.15.1`.
  - The suffix shows in the Toolchains panel, in the status bar, in the support bundle, and in the `typst` field of the build report.
  - The suffix is only for people. The pin in `presswork.toml` and `sys.version` in a document stay `0.15.1`.
- **Reason:** Both editions have the language of the same release, so a document and a pin must work with both. But a person who compares two PDF files must see which edition made them.
- **Other options:** A pin with the suffix, for example `=0.15.1-pw`. In a version number, a suffix marks a version before the release, so the usual pins would not accept it, and the official program would refuse the project.

## D392. A copy of the task follows the pointer

- **Status:** Accepted, 2026-12-27. This adds to D295. **Origin:** Project owner (show the task that moves). Default (the details).
- **Decision:**
  - While a person drags a task on the board or on the calendar, a copy with its title follows the pointer. The task at its old place becomes gray.
  - The column or the day below the pointer gets the accent color. After a release, the task goes there.
  - The copy shows after a movement of 4 pixels. A smaller movement is a click, and it opens the details.
- **Reason:** Without a copy, a person does not see which task moves, and a small task on a calendar is easy to miss.

## D393. Each text file opens

- **Status:** Accepted, 2026-12-27. This adds to D173 and D211. **Origin:** Project owner (`.yml` files and `presswork.toml` did not open). Default (the details).
- **Decision:**
  - In a project on a server, a text file that is not a shared document also opens. Before, a click on it only selected its row.
  - `presswork.toml` opens for changes. The first change makes the document on the server, and then all members have the same file.
  - The other files of this kind open only to read, for example `library.yml`, which Presswork makes from the library of the organization. An attempt to change such a file causes a notice that shows where to make the change.
  - If a file with the extension of a text file is not UTF-8, a notice says so.
  - The files panel also shows a link to a file in a different folder. It does not show a link to a folder, because such a link can lead back to its own parent.
  - Go to definition also operates on a file name in a call, for example `bibliography("works.yml")`, and on a citation. A citation goes to the entry of the work in the bibliography file.
- **Reason:** A click that does nothing looks like a fault. A person must be able to read each file that has an effect on the book.
- **Not in this version:** Changes to a file on the server that is not a document.
- **Other options:** To make a document of each text file at the start. Then `library.yml` has two owners, and a change by a person is lost at the next change of the library.

## D394. Function hints

- **Status:** Accepted, 2026-12-27. This adds to D169 and D172. **Origin:** Project owner (the function). Default (the details).
- **Decision:**
  - While a person writes the arguments of a call, a box above the line shows the function and its parameters. The current parameter has a mark. Below the parameters, the box shows the values that the parameter accepts and one sentence about it.
  - The hint is for functions of the Typst library, for functions of the document, and for functions from other files and packages. For a function of the document, the text comes from the comment above it, in the form `- name (type): text`.
  - A set rule shows only the parameters that it can set.
  - The box shows a maximum of eight parameters. It always shows the positional parameters and the current one.
  - The hint closes at the end of the call, in a content block, and with Escape. After Escape it stays closed for that call. Ctrl+Shift+Space shows it again.
  - The hint reads only the text and the library. It does not compile.
- **Reason:** A person must know the sequence of the arguments and the default values without a move to the documentation. In a book of 800 pages, one compilation takes seconds, so a hint that needs one comes too late.
- **Not in this version:** Hints for methods of a value, for example `rows.map()`, because the type of the value needs a compilation. Hints for a function that `with` makes.
- **Other options:** The parameters in the completion list, which shows only the named parameters and closes at the next key.

## D395. Typst formatter

- **Status:** Accepted, 2026-12-27. This adds to D183. **Origin:** Project owner (the function). Default (the details).
- **Decision:**
  - Presswork contains the formatter typstyle as a library. Alt+Shift+F formats the open file, and one undo brings the file back.
  - The indentation is two spaces, and the line width of code is 80 characters. There are no settings, so each project has the same format.
  - The text in a paragraph keeps its lines. A change of these lines makes the history and the comparison of versions difficult to read.
  - A file with a syntax error or with suggestions keeps its format. The text of a suggestion to delete is still in the file, so a format can change its position.
  - `presswork-cli format` formats a project. With `--check`, it only finds the files that need a format, for example in CI.
- **Reason:** The source of a book gets an even look without work. typstyle uses the same parser version as our Typst and has a compatible license. In two books with 281 and 792 pages, all pages stayed the same after the format.
- **Not in this version:** A format at each save, and a format of only the selected text.
- **Other options:** Our own formatter. It is much work, and it gives no advantage.

## D396. Checks of the Typst source

- **Status:** Accepted, 2026-12-27. This adds to D183. **Origin:** Project owner (the function). Default (the details).
- **Decision:**
  - Presswork has its own checks of the source: names that nothing uses, imports that nothing uses, figures with a label but without a reference, labels that occur more than one time, rules without an effect, headings without the space, and spaces before a footnote.
  - The marks, the list at the cursor, and the line in the Publish workspace are the same as for the house style.
  - The list at the cursor can correct two of the problems. It can also stop a check for the project, and then `presswork.toml` has the name of the check.
  - In `presswork-cli check`, these problems are warnings, and the command does not fail on them.
  - If the source calculates a path or a name, the checks report nothing for it. A missed problem is better than a false one.
- **Reason:** Typst compiles such a source without a message, so a person sees the mistake late or not at all. The checks use the result of the last compilation, and they need less than 0.3 seconds for a book of 792 pages.
- **Not in this version:** Imports of all names with `*`, and references that a person typed as text, for example "Figure 3". A house style rule can find the second type. Preflight already finds skipped heading levels.
- **Other options:** The checks of a language server. They need a second program that compiles the book again, and they do not know about books.

## D397. Page locks

- **Status:** Accepted, 2026-12-27. This adds to D183. **Origin:** Project owner (the function, and that an edit of a locked page stays). Default (the details).
- **Decision:**
  - A person can lock pages. Presswork keeps a print of each locked page and compares it after each compilation.
  - An edit that changes a locked page stays. A notice gives the numbers of the pages and has a button that undoes the edit. A closed notice shows again only if one more locked page changes.
  - The undo brings each open file back to the text of the last compilation in which all locked pages were correct. It is one step in the undo history. If a different person or a different program changed a file after that time, the button shows the page instead.
  - The thumbnails show the locked pages and the pages that the last edit changed.
  - The Publish workspace compares the pages with the last complete export of each PDF profile. It can export only the changed pages to a second file with `-changed` in its name.
  - The locks are in `.presswork/page-locks.json`, and the prints of the exported pages are in `.presswork/exported-pages.json`.
- **Reason:** In the last weeks of a book, a small edit can move lines on approved pages, and nobody sees it before the printer does. A question before each edit would interrupt the work, so the edit stays and the undo is near. A printer often accepts only the changed pages.
- **Not in this version:** Locks that a team shares. An export of only the changed pages for a standard with document structure, because Typst cannot tag a part of a document. A comparison for a different Typst program, because Presswork does not have its pages.
- **Other options:** A lock on the text of a chapter. It does not find a page that changes because of an edit in a different chapter. A question at each change of a locked page. The project owner did not select it.

## D398. The reason for free space on a page

- **Status:** Accepted, 2026-12-27. This adds to D372. **Origin:** Project owner (the function, and a new patch to Typst for it). Default (the details).
- **Decision:**
  - A click on the free space at the end of a page or a column shows why it is there: the content that did not fit, the height that it needs, and the height that is free.
  - The note names a figure by its number, and a heading that moved with the content by its title. A button selects the content in the source.
  - A patch to Typst keeps the reason at the point where the layout ends a region. It keeps the size of the free space, the height of the next content, and its source. It does not change a page.
  - The free height is rounded down and the necessary height is rounded up. Thus the numbers never look as if the content fits.
- **Reason:** An author sees a half-empty page and cannot find the cause. Only the layout knows it, because the cause can be a rule for widows, a footnote, or a heading that must stay with a figure. A calculation after the layout would have to do the layout again.
- **Not in this version:** Free space in a table cell or in a box. Free space above content that is centered or at the bottom of the page. A proposal that corrects the page.
- **Other options:** A list of all pages with much free space in the typesetting report. It can come later from the same data. An estimate from the sizes on the next page. It is wrong when the content changes its size there.

## D399. Four more corrections of pages

- **Status:** Accepted, 2026-12-27. This adds to D373 and D386. **Origin:** Project owner (the four faults). Default (the method).
- **Decision:**
  - A figure that floats has the page and the position where it is. The list of figures, a link, and `locate` use them. The order of the figures and their numbers stay the same.
  - A caption above a table stays with the first row, and a heading before it moves with them. A block that must stay with the next content does not move if it continues on the next page.
  - The title of an outline stays with the first entry.
  - If the footnote of the last line of a paragraph does not fit, the line before it moves too.
  - The official pages (D386) keep the four faults.
- **Reason:** The official Typst 0.15.1 has these faults, and each one can be in a normal book. An incorrect page number in a list of figures is the worst of them, because nobody sees it on the page itself. Typst has no correction in a release.
- **Not in this version:** A figure in a column that goes below the end of the page after a figure across all columns ([typst/typst#9089](https://github.com/typst/typst/issues/9089)).
- **Other options:** A move of the figure itself to the later position in the document. The figures could then get different numbers. The method of the pull request [typst/typst#8602](https://github.com/typst/typst/pull/8602) for footnotes. Presswork uses it, with a change for its other corrections.

## D400. Long footnotes and footnotes in titles

- **Status:** Accepted, 2026-12-27. This adds to D373, D386, and D399. **Origin:** Project owner (the correction of Typst faults that documents work around). Default (the method and the limits).
- **Decision:**
  - A page with a footnote has three lines of text or more, if there is more text for it. A long footnote gets less space and continues on the next page. Headings do not count as lines of text. The text gets not more than three quarters of the page for this.
  - The rest of a footnote is laid out again for the page where it is.
  - The copy of a title or a caption in an outline does not have its footnotes.
  - The official pages (D386) keep these faults.
- **Reason:** A footnote of more than one page removed the text from two or three pages, so a reader did not find the next line of the text. A footnote in a heading was in the document two times, and all later numbers were incorrect. Authors had to write large workarounds for both.
- **Not in this version:** A setting for the number of lines. The language must stay the same as in the official Typst.
- **Other options:** Two lines, the same as for the first and the last lines of a paragraph. Two lines above a full page of small text look like a mistake.

## D401. The start of an undone edit

- **Status:** Default, 2026-12-27. This adds to D397 and D398.
- **Decision:**
  - The undo of an edit on a locked page goes back to the start of the edit, or to the end of its last complete sentence. All locked pages were correct in that text.
  - An edit continues while each change touches the change before it. A lock, a correction of a locked page, or a change from a different person starts a new edit.
  - The box of a free space starts 6 points below the baseline of the last line.
- **Reason:** The last correct compilation can come in the middle of a word, so the undo left half a sentence in the book. The border of the box touched the parts of letters that go below the baseline.
- **Other options:** The groups of the undo history. A pause of half a second starts a new group, so a group can also end in the middle of a sentence. The height of the letters of the last line for the box. It gives almost the same place, and it needs the font of each line.

## D402. Names and buttons that stay clear

- **Status:** Default, 2026-12-27. This changes the place of the label in D221.
- **Decision:**
  - The label with the name of a person uses the first place without words: after the cursor, above it, or below it.
  - If all three places have words, the label shows the initials of the person in the right margin, on the row of the cursor.
  - A label does not cover your cursor, the mark of a fold, or the label of a different person.
  - A dialog with a long form gives the height to its buttons and its error text first. The form gets the rest, and it scrolls.
- **Reason:** The label covered words in the line above the cursor while two persons wrote in one chapter. In the smallest window, six dialogs lost their buttons, because a column gives the height to its first parts.
- **Other options:** A label that is partly transparent. The words below it are still hard to read. A larger smallest window. It does not help on a small screen.

## D403. One command makes the film

- **Status:** Default, 2026-12-28. This replaces the phone and desktop versions, the preview videos, and the list of scenes in D303, and adds five files to D332. The owner asked for a desktop picture, a smooth movement, classical music, 60 functions in approximately three minutes, and video effects.
- **Decision:**
  - `film/make` records the scenes, draws the pictures, adds the music, and examines the finished film. The film is 1920 by 1080 pixels, with 60 pictures for each second.
  - `film/film.json` contains the length, all times, the look, the moves of the camera, and the words. The recorder reads the size of the window and the length of each scene from it.
  - In the main part, 20 shots with captions tell the story of one book: write, cite, design, examine, compare, and export. A fast part shows 40 other functions, each with its label. A wall of windows leads to the end card.
  - The fast part shows one window, two parts of windows, four parts of windows, or a strip that goes through the picture. A function counts only if the film shows its result.
  - The camera goes near the action. The recorder draws the window with four pixels for each unit, so the near picture is sharp. No edge of the picture cuts a word while the camera stands still.
  - The camera stands still before each click, and the result shows while the camera looks at its place. Two shots change with a cut and not with a fade.
  - An effect must show something: the result, the click, or the page. The film has no glow, no particles, and no sound effects.
  - Each shot starts with a strong note of the music. The picture does not stand still for more than 1.5 seconds.
  - The book in the film is "The Chemical History of a Candle" by Michael Faraday, in `film/book`. The files `film_stages.rs`, `film_sources.rs`, `film_proofs.rs`, `film_team.rs`, and `film_clips.rs` belong only to the recorder, and they do not count for the coverage (D332).
  - Python with Pillow and numpy draws the pictures, and ffmpeg 6.1.1 writes the film. The digests of the packages are in `film/requirements.txt`.
  - The music is the overture to "The Marriage of Figaro" by Mozart, in a recording in the public domain. It is not in the repository. Its address and its digest are in `film.json`, and the command refuses a different file.
  - The workflow `Film` makes the film two times and compares the results. A person starts it.
- **Reason:** The film must stay correct when the application changes. One command and one data file make a new film possible without work by hand. A real book shows real problems. The checks find a jump of the camera, the pointer, or the pages, a click while the camera moves, a cut word, a picture that stands still too long, a shot that does not start with its note, and a difference between two runs.
- **Other options:** A film editor. It keeps places and times in a project file that nobody can compare. A web page that a browser records, or Remotion. Each of them adds a browser, and Remotion has its own license. A window that does not move. It was calm, but small words were hard to read, and the owner found it too plain. Eight long shots with quiet piano music. The owner found them too slow.

## D404. Names of major releases

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner.
- **Decision:**
  - Each major release has the name of a great thinker. All its prereleases and later releases have the same name.
  - Release 1.0 has the name “Diderot”.
  - `crates/presswork/release-names.txt` keeps the names. The title of the GitHub release and the Settings dialog show the name after the version. The release train stops if a major version has no name.
- **Reason:** A name is easier to remember than a number. Denis Diderot edited the *Encyclopédie* for more than 20 years, with more than 100 authors. Its plates show how to cast type, set it, and print. Presswork is a tool for the same work.
- **Other options:** Only numbers.

## D405. Prereleases of a major release

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner (the prereleases and the first version). Default (the details). This replaces D81 for the versions after 0.4.6.
- **Decision:**
  - The release after 0.4.6 is `1.0.0-alpha.1`. The release train then bumps only the last number, every two weeks.
  - An alpha release can get new functions. A beta release gets only corrections. A release candidate becomes the release if testers find no serious fault.
  - A maintainer gives the version of the first beta release, of the first release candidate, and of the release.
  - DEB and RPM packages have a tilde (`1.0.0~alpha.1`). MSI files have only the numbers, and each prerelease replaces the installed one.
- **Reason:** The next goal is release 1.0, not a milestone. The version shows testers how complete it is.
- **Not in this version:** A notice in 0.4.6 about the prereleases. Its update check does not count them, so its users must download the first prerelease themselves.
- **Other options:** Releases 0.5 to 0.9 for the milestones. One long beta period, during which no new functions are possible.

## D406. The content of release 1.0

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner. This changes the milestones of the roadmap and the dates in D39.
- **Decision:**
  - Release 1.0 has the functions of today, and also: checks of the export files, the ISBN pool and ONIX, checklists and templates, submissions and peer review, budgets, contracts, and reports, the termbase, the translation workspace, screen reader support, and the Git bridge.
  - Before the release, the installers get digital signatures, and the guides become complete.
  - All other parts of the milestones come after 1.0. The [Roadmap](roadmap.md) lists them.
  - The external security audit comes before the first release with encrypted projects. Encryption at rest also comes after 1.0.
- **Reason:** A publisher can make and sell books with these functions. The other parts would delay the release, and the needs of the first users can change them.
- **Other options:** Release 1.0 with only the functions of today. Release 1.0 after all nine milestones.

## D407. Facts about lines and spaces from Typst

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner (patches that help with tests of pages, and their documentation). Default (the details).
- **Decision:**
  - A patch for Typst puts the facts about each line of a paragraph into the finished page: its place in the paragraph, its height, its width, the change of its spaces, and its end.
  - A second patch puts the source of each vertical space there: the line spacing, the paragraph spacing, the space above or below a block, or a call of `v`. Each space also has the place in the text that sets it.
  - These facts are not a part of the layout. They do not change a page, and the language does not show them.
  - The typesetting checks use the lines. Before, they had to calculate the lines from the positions of the letters. A formula in a line then made two lines or more.
  - A patch for Typst also changes the documentation. The reference in the Docs pane describes the effect of each correction, and a script makes sure that the table of patches is complete.
- **Reason:** Typst knows the lines and the spaces during the layout, and removes this knowledge from the result. A calculation from the positions is only a guess. Tests of a page need the exact values, and a person who reads a failed test needs the source of a space.
- **Not in this version:** The facts for text in a block that a transformation turns or scales.
- **Other options:** Better rules for the guess. Special elements in the document that report their position, which each author must add.

## D408. Checks of the export files

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner (checks of the export files in release 1.0). Default (the details).
- **Decision:**
  - veraPDF checks PDF/A and PDF/UA files, and EPUBCheck checks EPUB files. Presswork runs these programs and shows their results. It does not have its own rules for these standards.
  - The check starts after an export if the program is on the computer. If not, the export profile offers the download with its size. Nothing downloads without a click.
  - The programs are not in the installers. Presswork downloads them, and a Java runtime from Eclipse Temurin, from addresses with a fixed version, size, and digest. It never uses the Java of the system.
  - A problem does not delete or block the exported file. `presswork-cli build --verify` fails, so a CI job can stop there.
  - The build report keeps the result with the version of the program.
- **Reason:** Shops, archives, and libraries use the same two programs. So the result agrees with what they find, also after a change of a standard. The download is between 106 MB and 119 MB for both programs, and many people do not export these files.
- **Not in this version:** A check of PDF/X files, because no free program checks them. The place of a problem on the page in the preview. A search for newer versions of the programs.
- **Other options:** The rules in Rust, which we must then keep complete and correct. The programs as native binaries from GraalVM, which their projects do not publish. The Java of the system, which many computers do not have.

## D409. Hanging punctuation stays as in Typst 0.15.1

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner (the behavior). Default (the tests).
- **Decision:**
  - Presswork keeps the hanging punctuation of Typst 0.15.1. At the end of a line, a period and a comma hang by 80% of their width, a hyphen by 55%, a colon and a semicolon by 30%, and a dash by 20%.
  - Quotation marks, question marks, exclamation marks, and brackets stay inside the margin. In text from left to right, no mark hangs at the start of a line.
  - A mark that hangs does not change the line breaks.
  - The tests in `crates/presswork-typst/tests/hanging_punctuation.rs` compare each of these marks with 0.15.1. If a new Typst version changes the behavior, a patch gives back the behavior of 0.15.1.
  - The patch uses the switch of [D386](#d386-official-pages-or-corrected-pages). A project that selects the official pages gets the behavior of the new version.
- **Reason:** We compared the two settings in a novel and in a list of illustrations, and the project owner prefers 0.15.1. Typst has a request for quotation marks in the left margin ([typst/typst#7231](https://github.com/typst/typst/issues/7231)) and an open change for a setting ([typst/typst#7782](https://github.com/typst/typst/pull/7782)). That change also uses the marks that hang to select the line breaks. So it can move the text of a finished book.
- **Other options:** A project setting that lets quotation marks hang. No test, and a check by eye at each new version.

## D410. An e-book keeps the text that has a place on a page

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner. This changes what D324 says about alignment and shapes.
- **Decision:**
  - The HTML output of Typst 0.15.1 does not have the text in `align`, `pad`, `place`, `grid`, `stack`, `columns`, `layout`, `move`, `rotate`, `scale`, `skew`, and shapes. A patch keeps this text in the sequence of the source.
  - A style in the file gives the alignment, the margin, and the columns of a grid. The parts of a grid in a line of text become words of this line.
  - A horizontal space of 0.1 em or more divides two words. A smaller space does not.
  - The body of a figure has no alignment of its own, because the style sheet of the e-book puts each figure in the center.
  - Formulas do not change. An element with a place in a formula stays a problem in the export result, the same as vertical spaces, lines, and shapes without text.
  - The patch uses the switch of [D386](#d386-official-pages-or-corrected-pages).
- **Reason:** A letter in an e-book lost its date and its signature, because they were on the right. The export result told this, but the text of the author was not in the book.
- **Other options:** An image for each element with a place on a page. A reader cannot change the size of its text, and a screen reader cannot read it. A template for authors that uses HTML elements. Each author must know about the fault first.

## D411. One skeleton, one dialog, and fewer badges

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner (the rules). Default (the details).
- **Decision:**
  - While data loads, each list and each panel shows the same skeleton: grey bars with the height of the rows that come. The sentences that told what Presswork gets are gone.
  - If the data does not come, the problem shows in place of the skeleton.
  - The window shows one dialog at a time. A question about files, or the search, hides an open form. The form comes back with its text after the answer.
  - While a dialog is open, only the shortcuts for the size of the interface, for the open dialog, and for the end of Presswork operate.
  - A click on a task in the list opens its details, and a second click closes them. This takes the place of the links **Edit** and **Close** in D268.
  - The Library shows its tabs, its search field, and its two panes also while the works load.
  - A badge shows only an unusual state. An edition of a work shows **Standard edition** as plain text, and only if the work has more than one edition.
- **Reason:** A sentence in the place of a list moved the items below it when the list came. Two dialogs on top of each other did not show which one gets the keys.
- **Other options:** A spinner. It does not keep the space of the data. A stack of dialogs with a shade between them.

## D412. More functions for release 1.0, and the next patches for Typst

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner (the functions and the patches). Default (which patches wait until after 1.0). This adds to D406.
- **Decision:**
  - Release 1.0 also gets packages that are not on Typst Universe, and Python tests of a book or a package. The packages come from a folder, from the server of a team, or from a Git repository.
  - uv installs Python and its packages for a project, and pytest runs the tests. Presswork asks one time for each project before it runs its tests. The tests run on a click, and before an export if the project requires them.
  - A patch comes before 1.0 if it corrects a fault, prevents a problem, or belongs to the first group that the project owner selected. The other patches come after 1.0. The [Roadmap](roadmap.md) lists them.
  - A patch that changes the look of a page is a project setting, and it is off at first.
  - After 1.0, proofs with Verus examine the code for undo, for shared edits, and for changes from outside. The patches for Typst get no proofs.
- **Reason:** Publishers have their own packages and must know that a change does not move the pages of a book. An error in the code for edits can lose the words of an author, so a proof is worth its time there. Verus supports floating-point numbers only in part, and Typst measures pages with them.
- **Other options:** Pixi in place of uv. It also pins system libraries, but it is a larger download, and fewer persons know it. Proofs for a simplified copy of the page code of Typst. They do not show that the real code is correct.

## D413. Room after italic letters

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner (the patch, also for footnotes). Default (the details). This adds to D386 and D412.
- **Decision:**
  - A patch for Typst compares the outlines of an italic letter and the upright character after it, at each height. If the distance is less than 0.075 em, the layout adds the difference. It adds 0.17 em at most.
  - The patch also looks at the number of a footnote, which stands higher than a bracket.
  - It adds nothing if the author put a space between the two characters, and nothing at the end of a line.
  - The setting is `room-after-italics` in the table `[pages]` of the project file, and it is off at first. The Typesetting QA panel shows it below the report. The official pages do not have it.
  - Typst keeps such settings in `Library::refinements`, apart from the corrections of faults. The next settings for the look of a page go to the same places.
- **Reason:** In Libertinus Serif, an italic "d" goes 0.04 em into the bracket after it, and an italic "f" goes 0.15 em into it. Authors put small spaces there by hand. One space for all letters is not correct, because the letters lean by different distances.
- **Other options:** The italic correction of the font. Many text fonts do not have it. A constant space after each italic word, which is too wide after most letters. A function of the Typst language, which the official Typst does not know.

## D414. Photos use memory only while Typst draws them

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner (the patch). Default (the details). This adds to D412.
- **Decision:**
  - A patch for Typst reads the size, the color type, the rotation, and the density of an image, and does not keep its pixels. The renderer and the export decode the pixels when they need them.
  - For a JPEG, Typst reads only the header. The other formats are decoded one time when they load, because this finds a damaged file.
  - A JPEG that has a correct header but no correct pixels gives no error. Its place in the preview is empty.
- **Reason:** Eight photos with 24 megapixels used 683 MB, and the export took 1.29 seconds. With the patch, they use 180 MB and 0.19 seconds, and the files are identical. The decoder accepted a JPEG with a missing half before this patch too, so the error found almost no damage.
- **Other options:** A limit for the memory of the images, which a book with many photos reaches. A check of each JPEG in the background, which costs the time that the patch saves.

## D415. One command makes the comparison film

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner (the film and its content). Default (the details).
- **Decision:**
  - `bash film/compare/make` makes the film that compares the official Typst with the Typst of Presswork. It gets the official release, the texts, and the music from their sources, and compares the digest of each file.
  - The pages of the official side come from the program of the official release. The times and the race use Presswork without the patches for speed and memory, and with `typst-corrections = false`.
  - The command counts the faults on the pages again in each run. A different count stops it.
  - The measured times and the memory are in `facts.json`, with the date and the computer. The command does not measure them again, and the film shows the recorded pictures at these times. The option `--measure` writes new numbers.
  - The film also shows the result that is better in the official Typst.
- **Reason:** Users of Typst can repeat each comparison. The times depend on the computer, so a film with new times would be different in each run, and its captions and cuts would be wrong.
- **Not in this version:** A workflow on GitHub. The largest book needs 9 GB of memory, and the two builds need 10 GB of disk space.
- **Other options:** New times in each run. Only the finished film, without its tools. A different application for the official side, which would also compare the applications.

## D416. The preview waits for an event and not for a fixed time

- **Status:** Accepted, 2026-12-28. This adds to D387. **Origin:** Default.
- **Decision:**
  - The last picture of a page goes away only after the graphics library reports that it loaded the new picture. For a preview in its own window, half a second more passes, because the library can report this only for the main window. The PDF reader does the same.
  - After a change of the layout, the preview keeps the place of the reader until its window shows the new layout.
- **Reason:** Both waits were half a second. While Typst used all processors, the graphics library needed 2.4 seconds more for a new picture, and the page was white for that time. In the same way, a change to facing pages lost the page of the reader.
- **Other options:** A longer fixed time. A slower computer has the same faults again, and a fast computer keeps the memory of old pictures for longer.

## D417. The complete row operates in more lists

- **Status:** Accepted, 2026-12-28. This adds to D411. **Origin:** Project owner (the rules). Default (the details).
- **Decision:**
  - In **Typst versions and dictionaries**, a click on the row of an installed version selects it for the project. A check mark shows the version in use. The link **Use for this project** and the words "In use" are gone.
  - In **Proof links**, a click on a proof opens its comments, and a second click closes them.
  - In the typesetting QA report, the row of a problem contains its two buttons, so the color of the open problem goes to the end of the row.
  - A button in a row does only its own action.
  - **Install** and **Download** stay buttons, because a download is not a selection.
  - Publish does not show the sentence about a project without profiles, the sentence that points to the list above, or a format that repeats the name of the profile.
- **Reason:** A person clicks the name of an item and not a small link at its end. The link of the versions also had two lines in a narrow column and touched the next row.

## D418. Corrections from the next Typst version are patches

- **Status:** Accepted, 2026-12-28. This adds to D373. **Origin:** Project owner.
- **Decision:**
  - Five corrections that Typst merged after 0.15.1 are patches now: the place of a hyphen in a link (typst/typst#8714), a link in a link (#8778), a math show rule that has no end (#9060), a file that evaluates itself (#9137), and the description of a figure in HTML (#8953).
  - The message of each patch has the number of the pull request and the name of its author. The patch goes away when Presswork moves to the Typst release that has the correction.
  - The corrections are also in the official pages, because they do not change a page. One detail is different from Typst: a repeated hyphen at the start of a line keeps its style from 0.15.1, except where a link starts or ends.
- **Reason:** The first two faults stopped the export of a correct document. The third closed the window of Presswork, and the fourth used all the memory of the computer. The date of the next Typst release is not known.
- **Not in this version:** The correction for a heading before a paragraph with a footnote (#8592), because the patch for footnotes already does this. New functions of the language, such as columns with a separator, because a document must also compile with the official Typst.

## D419. Each patch for Typst has its own tests

- **Status:** Accepted, 2026-12-28. This adds to D373. **Origin:** Project owner.
- **Decision:**
  - The tests of a patch are in the same commit as its code, and in the test suite of Typst. The tests in `crates/presswork-typst` stay.
  - The test suite has two new attributes. `corrected` runs a test with the corrections that change pages. `refined` also uses all settings for the look of a page.
  - CI runs all tests of the changed Typst, also the tests of single functions.
- **Reason:** A patch and its tests move to a new Typst version together, and they go away together. A test in the clone shows a fault before the patch gets into Presswork.

## D420. Typst uses more of its earlier results

- **Status:** Accepted, 2026-12-28. This adds to D368 and D373. **Origin:** Project owner (more speed). Default (the details).
- **Decision:** Two patches let Typst use the results that it already has. They do not change a page.
  - Typst makes the layout of a book again until the page numbers agree. A patch for Typst keeps the lines of each paragraph that has only text. The second and third layouts use these lines, also if the paragraph moved to a different place.
  - A patch for comemo, the library that keeps the results of Typst, keeps the parts of a result as long as the result. Before, a page that did not change stayed in the cache, but its paragraphs and tables expired after three layouts. An edit that changed this page later had to make all of them again.
  - The patch for comemo is in `third-party/comemo`, with the same structure and the same script as the patches for Typst and krilla.
- **Reason:** A new title in a book of 1,070 pages needed 3.9 seconds, and now it needs 2.0 seconds. In a book of 281 pages, it needed 1.0 second, and now it needs 0.5 seconds. A book of 875 pages opens in 3.6 seconds and not in 4.4 seconds. The process needs from 10 to 160 MB less memory. An edit that moves no page number needs the same time as before.
- **Not in this version:** The lines of a paragraph with a formula, a box, or a footnote. Their layout can depend on their place on the page.
- **Other options:** Keep all results of more layouts, which gives the same speed. But each edit in the book of 1,070 pages then adds approximately 40 MB.

## D421. Typst finds the line breaks of a paragraph with less work

- **Status:** Accepted, 2026-12-28. This adds to D420. **Origin:** Project owner (more speed). Default (the details).
- **Decision:** Six patches make the optimized line breaks faster. They do not change a page.
  - Typst tries many lines for each paragraph. When a line starts or ends in a word, only the letters near the break change. Before, Typst shaped the text of the full line again. Now it shapes only these letters, and it copies the others.
  - Lines that start or end at the same place share these letters. All lines of a paragraph also share the hyphen of each text and the list of the possible breaks.
  - Two more patches remove work that has no effect on the result: sums that the cost of a line does not use, and the search for the script of a Latin letter.
  - Typst shapes the full line as before in text from right to left, in text with tracking, in superscripts, and near CJK characters. There, a letter can depend on one that is far away.
- **Reason:** A book of 875 pages with long paragraphs opens in 2.1 seconds and not in 3.7 seconds. A book of 1,070 pages with many figures opens in 7.1 seconds and not in 7.8 seconds. The PDF files of the test books stay the same, byte for byte.
- **Not in this version:** An edit needs the same time as before, because Typst already keeps the lines of all paragraphs that did not change.
- **Other options:** Use the simple line breaks while the author writes. They are faster, but the preview then shows different lines from the export.

## D422. The editor knows the keys of the data files that Presswork reads

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner (highlighting and helpers for YAML and TOML). Default (the details).
- **Decision:** The editor colors and folds TOML, YAML, and JSON files.
  - For `presswork.toml`, `presswork-style.toml`, and bibliographies in the format of Hayagriva, it also completes the keys and their values, shows what a key does, and marks wrong values and unknown keys.
  - A YAML file is a bibliography if its name is `library.yml`, or if one of its entries has a `type` that Hayagriva knows.
  - For other TOML and YAML files, it marks only the errors in the syntax. For JSON files, it marks nothing.
  - An error is a problem that stops Presswork, for example a wrong ink limit. All other problems are warnings. An unknown key is a warning, because Presswork ignores it.
  - The new crate `presswork-data` reads the text. Each crate that reads a file also has the list of its keys: `presswork-project`, `presswork-language`, and `presswork-library`.
- **Reason:** A wrong key had no effect and gave no message, so an author did not see the error. The parsers of `toml` and `serde_yaml` stop at the first error, and the text has an error during most of the time that a person types. So the colors and the completion need a reader that continues after an error. The marks come from the real parsers, because they decide what Presswork accepts.
- **Not in this version:** The editor does not check the types of keys in files that Presswork does not read. It does not complete `typst.toml`.
- **Other options:** Use language servers for TOML and YAML. They are large programs, and they do not know the keys of Presswork without a schema. Use `tree-sitter`. It needs a C compiler for each platform, and it gives no list of keys.

## D423. The content scrolls as far as in GTK applications

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner (scrolling feels slow). Default (the details).
- **Decision:** The widget `wheel` is around the content of each window. It changes the events of the wheel and the touchpad before the text, the pages, and the lists get them.
  - One step of the wheel moves the content by the height of the window to the power of 2/3. For a window of 1000 pixels, this is 100 pixels. Before, it was 67 pixels in the text and 60 pixels in all other places.
  - On Linux, the content moves 2.5 times as far as the fingers on the touchpad. After a swipe, it moves on and slows down.
  - A step of the wheel takes about 0.1 seconds. If **Animate panels and dialogs** is off, the content moves at once, and it does not move on after a swipe.
- **Reason:** These are the distances, the friction, and the times of GTK, so Presswork feels like the other applications on the desktop. The measurements showed that the program itself is not slow: it needs about 5 milliseconds for each step of the wheel. macOS and Windows already change the distance and move the content on after a swipe.
- **Other options:** Change `iced`, which has a fixed distance of 60 pixels. The text of the editor does not use its `scrollable`, so this does not help there. Add a setting for the speed. The desktop already has one for the touchpad.

## D424. The content of the bars is in the middle of the part that you see

- **Status:** Accepted, 2026-12-28. This adds to D275 and D388. **Origin:** Project owner (the parts of the top bar are not in the middle). Default (the details).
- **Decision:** The top bar and the status bar go to the edge of the islands. The top bar is 38 pixels high, and the status bar is 34 pixels high. Before, they were 32 and 28 pixels high, with a gap of 6 pixels to the islands.
  - The first button of each icon strip is in line with the first line of the islands.
  - The space around an island comes from its neighbors. The island draws only its own corners.
  - On macOS, the content of the top bar stays in line with the window buttons, which the system draws.
- **Reason:** The gap has the same color as the bar, so it looks like a part of the bar. As a result, the content was 3 pixels too high in the top bar, and 3 pixels too low in the status bar. The test measured only the bar without the gap, so it did not find this. Now it measures from the edge of the window to the islands.
- **Other options:** Move the content by 3 pixels in bars of the old height. Then the window buttons do not fill the bar, and the content goes near its edge.

## D425. An RPM repository with Presswork and the patched Typst

- **Status:** Accepted, 2026-12-28. This adds to D157 and D386. **Origin:** Project owner (a repository for all Fedora versions that have maintenance, also with the patched Typst). Default (the details).
- **Decision:** The project has its own RPM repository. The data about the packages are on the website, and the packages are at the release on GitHub.
  - The repository has two packages: `presswork` and `typst-pw`. The second one is the command-line program of Typst with the patches. It has its own command name, and the corrections are on.
  - One package is for all Fedora versions. Each build installs it on each version that the Fedora project maintains. The list of these versions comes from Fedora, not from a file in Presswork.
  - One key signs the packages and the repository. A script makes it on the computer of a maintainer.
- **Reason:** The programs contain almost all their libraries and need only glibc 2.35, so they do not need a package for each Fedora version. With the data on the website, an update does not depend on a second service.
- **Other options:** Fedora Copr. It builds from the source, and Presswork then needs an account whose key for the build ends every 180 days. The name `typst` for the second package, which would replace the official Typst on the computer. The packages on the website, which has a limit of one gigabyte.

## D426. Presswork writes a file in one step

- **Status:** Accepted, 2026-12-28. **Origin:** Default.
- **Decision:** Presswork writes the new content to a draft in the same folder. When the draft is complete, it takes the place of the file. This applies to the files of a project, the recovery copy, and the settings, and to `presswork-cli format`.
  - The file keeps its permissions, and a link stays a link.
  - Presswork writes into the file itself in three cases: the file has more than one name, a different user owns it, or the folder refuses a new file.
  - If Presswork cannot save a file, the message shows the reason.
- **Reason:** The write call first made the file empty. On a full disk, the chapter lost its end, and the recovery copy became empty at the same time.
- **Other options:** Keep a second copy of each file. The versions of a project already keep the earlier text, but they are on the same disk.

## D427. The keyboard and the position in the text stay where the user left them

- **Status:** Accepted, 2026-12-28. This adds to D311 and D381. **Origin:** Default.
- **Decision:** When the menu, a dialog, or the search closes in the Write workspace, the keyboard goes back to the text. A text field that has the keyboard keeps it when other parts of the window come or go.
  - Each open file keeps its position in the editor. After a change of the width, the first line in view is the same line.
  - A key together with Ctrl or Cmd does not type a character into a text field. AltGr does.
- **Reason:** Users typed into nothing after they closed the settings. In one case, the editor took the keyboard from the find bar, and the next letters replaced text in the book.
- **Other options:** Remember which field had the keyboard before a dialog opened. In the Write workspace, this is almost always the text.

## D428. Presswork reads the project again when its window gets the focus

- **Status:** Accepted, 2026-12-28. This adds to D354. **Origin:** Default.
- **Decision:** When the window gets the focus, Presswork examines all files of a local project that it used, and not only the open files.
  - The engine keeps the length and the time of each file that a compilation read. If one of them is different, or if a missing file is there now, a new compilation starts.
  - The file list is read again.
  - The settings in `presswork.toml` apply after each save in the editor, and after a change by another program. If a dialog is open at the focus, they wait until the next focus, because the dialog can show the earlier settings. If the file has an error, the last correct settings stay.
- **Reason:** The pages, the file list, and the settings came from the time when the project opened. A chapter that Git changed was old in the preview, and a new export profile was not there until the next start.
- **Not in this version:** A project with a different Typst program. Presswork does not know which files this program reads, so its pages follow only the next edit. A watch of the folder while Presswork has the focus.
- **Other options:** Compile at each focus. In a long book, this uses the processor for some seconds each time a person changes the window.

## D429. The preview stays with the text

- **Status:** Accepted, 2026-12-28. This adds to D204 and D427. **Origin:** Default.
- **Decision:**
  - A file that comes into the editor from the file list or from a tab shows its pages in the preview. The place is the text at the cursor, or the heading before it.
  - The preview keeps its place when a person hides it and shows it again.
  - The thumbnails move with the pages, but only as far as necessary to show the current page.
- **Reason:** A click on a chapter in the Structure panel moved the preview, and the same click in the file list did not. After the preview came back, it was at page 1.
- **Other options:** Move the preview also while a person types. D204 refuses this, because the pages would move during each correction.

## D430. All controls of a dialog have keys

- **Status:** Accepted, 2026-12-28. This adds to D358. **Origin:** Default.
- **Decision:**
  - In a dialog, Tab goes to the text fields, the lists, the check boxes, and the buttons, in the sequence on the screen. A dialog still opens in its first text field.
  - Space and Enter push a button or change a check box. The arrow keys change the choice in a list. An accent ring shows which control has the focus, and a click shows no ring.
  - In the dialog for tables, Tab still goes from cell to cell. Shift+Tab in the first cell goes to the buttons.
  - The scroll area of a form moves so that the control with the focus is in view.
  - **Save** in the forms for an export profile, the details of the book, the cover, and the page design is always active. If a value is wrong, the form scrolls to the first wrong field, puts the focus there, and shows what to write.
- **Reason:** Tab did not go to the buttons, so a person could not delete a file or change a list without a mouse. **Save** did nothing if the wrong field was out of view, and in two forms it was gray without a reason.
- **Not in this version:** The list does not open with a key, because the toolkit has no keys for an open list. The buttons to remove a row of a table are not in the sequence of Tab, except in the last row. Controls outside of dialogs have no focus.
- **Other options:** A gray **Save** until all values are correct. It does not show which value is wrong.

## D431. One number for each page

- **Status:** Accepted, 2026-12-28. This adds to D371 and D372. **Origin:** Default.
- **Decision:** All parts of Presswork that speak of a page of the document use the number that the page prints: the Structure panel, the thumbnails, Typesetting QA, Publish, the page locks, the history, and `presswork-cli`.
  - A page that has no printed number has its position in the file in brackets, for example `[3]`. Libraries write the numbers of such pages in the same way.
  - If two pages print the same number, each of them also has its position, for example "5 [17]".
  - If no page has a printed number, the names are the positions, without brackets.
  - The field for the page locks reads the same names, for example `[1]-[4], 1-48`.
- **Reason:** The Structure panel and the pages showed 67, and Typesetting QA showed 77 for the same page. A person had to calculate the difference for each problem.
- **Not in this version:** The build report and the names of PNG and SVG files keep the position in the file, because other programs read them. The comments on a proof also keep it.
- **Other options:** The position in all places. It is not on the page, so an author or a printer cannot use it with a printed copy. Both numbers in all places make each row longer.

## D432. Rows that open in the list of problems

- **Status:** Accepted, 2026-12-28. This adds to D384. **Origin:** Default.
- **Decision:**
  - A row with problems on more than one page shows the number of pages, or "All pages". A click opens the row and shows the page numbers. A second click closes it.
  - An open row shows not more than 400 page numbers.
  - The problems in the Typst source are a list with one row for each sentence and its file. A click goes to the place in the source.
  - The buttons that showed all rows and all pages go away.
- **Reason:** A book of 281 pages had one problem on each page. The numbers of the pages filled the window, and the other problems were below them. The line for the source checks showed only a number, so a person had to find each problem again in the editor.
- **Other options:** Ranges such as "1-281". They are short, but a click can go only to the first page. A separate window for the list. It hides the line that the list belongs to.

## D433. Pictures at the right, and only bibliographies in Research

- **Status:** Accepted, 2026-12-28. This adds to D364. **Origin:** Default.
- **Decision:**
  - A click on a PNG, JPEG, GIF, or WebP file in **Files** shows the picture in the right pane. The Typst engine draws it. An SVG file stays text in the editor.
  - Research shows a YAML file only if it has works of a bibliography.
- **Reason:** A click on a picture did nothing that a person could see. Research showed the YAML files of a project as sources, and **Read** then opened a file with settings.
- **Not in this version:** Zoom for the picture.
- **Other options:** The picture viewer of the system. It opens a different window, and it can fail without a message. A decoder for pictures in the interface. It would add a dependency that the engine already has.

## D434. The question before the unsaved text goes

- **Status:** Accepted, 2026-12-28. This changes the question of D289. **Origin:** Default.
- **Decision:** After **Use the saved files**, the note names the files that lose their unsaved text and has the button **Delete the unsaved text**. The tabs, the cursor, and the workspace stay.
- **Reason:** The usual question has the buttons **Save**, **Do not save**, and **Cancel**. After a click on **Use the saved files**, a person could not know which button does that. The project also opened again, so the tabs were lost.
- **Other options:** No question. The text cannot come back after that, so one wrong click costs all of it.

## D435. A form does not move while you type

- **Status:** Accepted
- **Decision:** A problem with a value does not move the other fields of a form. If the field has a hint, the problem takes the place of the hint. If the field has no hint, it is short, and the problem stands at its side. Hints and problems have one line. The number of results next to a find field has a fixed width, so the field and the buttons also stay in place.
- **Reason:** Most values are wrong while you type them. For example, `3` is not a length until the unit follows. Before, the problem was a new line below the field, and each letter could move all the fields and buttons below it.
- **Other options:** An empty line below each field keeps the place for a problem, but it makes long forms longer. A problem that shows only after you leave the field moves the form at that time.

## D436. Checks for text that prints wrong without a message

- **Status:** Accepted, 2026-12-28. This adds to D396. **Origin:** Project owner (the checks, and that most are on at first). Default (the details).
- **Decision:**
  - There are 18 new checks. They find text that the page does not show, such as `#1` or `~50`. They find lines that become a list, straight quotation marks, and spaces from a function. They also find incorrect references and numbers, rules with a side effect, and names that hide a function of Typst.
  - Three checks are off at first: layout by hand, a hyphen as a dash, and a space before a unit. The list `use` in the table `[source]` turns them on.
  - **Stop this check in the project** removes a check from `use`. For the other checks, it adds the name to `ignore`.
  - A typed number such as “Figure 3” is a problem only if the document has this figure and the text does not name a different work.
  - The checks run only after a compilation without errors. Thus, if a hidden name stops the compilation, the error also names the line of the hidden name. If the text between two prices stops it, the error asks you to write `\$`.
- **Reason:** Typst gives no warning for these texts, and the mistake is easy to miss on a page. The checks ran on five books and 105 templates from Typst Universe. In the books, the 15 checks that are on at first marked two places, and both were references that a person typed by hand. The three other checks marked correct text in some templates, for example an ISSN with a hyphen.
- **Other options:** All checks on at first. An older book can then start with many marks on correct text. All checks off at first. Most persons would then not find them.

## D437. Python tests in a panel

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner (uv, pytest, and when the tests run). Default (the details).
- **Decision:**
  - The Write workspace has the panel **Python tests**. The button at the left edge shows only if the project has tests. The menu and the search always have the command.
  - Without tests, the panel has one button. It downloads uv, Python, and pytest, writes the first tests, runs them, and saves their measurements.
  - Presswork asks one time for each project before it runs tests that it did not write. The answer stays on this computer.
  - A click on a test opens its file. If the test failed, the cursor goes to the line that stopped it. The panel shows the reason below the test.
  - With `before-export = true` in the table `[tests]`, an export starts the tests and waits for them. If a test fails, a person can show the tests or export without them.
- **Reason:** A layout can change without a message, for example after an update of a package. A test finds this. Most authors do not have Python, so the setup must be one click. The tests are programs with full access to the computer, so a project from a different person must not start them.
- **Not in this version:** Tests of a project on a server. `presswork-cli build` does not run the tests.
- **Other options:** Pixi, which also gives system libraries to a project. It is a larger download, and the tests do not need these libraries. A test program of our own. Editors and CI tools do not know it. Tests after each save. The tests of a large package typeset many documents, so the processor would always work.

## D438. The splash screen is a second process

- **Status:** Accepted, 2026-12-28. **Origin:** Project owner (the splash screen, its look, and the name of the release on it). Default (the details).
- **Decision:**
  - Presswork starts its own program again with the argument `--splash`. This process opens a window of 800 by 500 points without a frame and draws the picture. It ends when Presswork closes the pipe to it, after the first picture of the first window. It also ends if Presswork stops.
  - The background is a file. The process writes the name, the version, and the name of the release on it.
  - The picture is a plate of the Encyclopédie of Diderot and d’Alembert: a typesetter at work, printed in the blue of Presswork. He is in a large pilcrow, which is the sign of Presswork. Its last stem is red, because the scribes of manuscripts drew the pilcrow in red and blue.
- **Reason:** The graphics and the fonts take most of the start, and Presswork cannot draw before they are ready. A process can have only one event loop. The second process uses no graphics card and no fonts of the system, so it shows its picture almost at once. The app does not wait for it.
- **Other options:** A window of the app with a picture. It shows only when the start is almost complete. A smallest time for the picture. It would hide the app from a person who can already work.

## D439. The RPM repository has its key in a file

- **Status:** Replaced by D440, 2026-12-28. Accepted, 2026-12-28. This adds to D425. **Origin:** Project owner (the packages must agree with Fedora Silverblue). Default (the details).
- **Decision:**
  - The file `presswork.repo` names the key `/etc/pki/rpm-gpg/RPM-GPG-KEY-presswork`. The command in the guide downloads the key and `presswork.repo` together. It is the same command for all editions of Fedora.
  - The check of the packages also installs them with `rpm-ostree` in the newest Silverblue. It fails if they need one more package, have a file out of `/usr`, or have a script.
  - The licenses are in `/usr/share/licenses`, as in the packages of Fedora. An image without documentation then also has them.
- **Reason:** `rpm-ostree` 2026.3 does not accept a key from a web address. It stops with "Signing key not found". `dnf` accepts a key from a file and from a web address.
- **Other options:** No signature on the data of the repository. `rpm-ostree` then also refuses the packages, because it does not have their key. A package only for the key and `presswork.repo`. A person must install this package without a check of its signature.

## D440. One repository file for dnf and rpm-ostree

- **Status:** Accepted, 2026-12-28. This adds to D425 and replaces D439. **Origin:** Project owner (the packages must agree with Fedora Silverblue). Default (the details).
- **Decision:**
  - The file `presswork.repo` gives the address of the key on the website. One command in the guide adds the repository to each edition of Fedora.
  - The check of the packages also installs them with `rpm-ostree` in the newest Silverblue. It fails if they need one more package, have a file out of `/usr`, or have a script. For this check, the key is in a file.
  - The licenses are in `/usr/share/licenses`, as in the packages of Fedora. An image without documentation then also has them.
- **Reason:** The reason of D439 is wrong. `rpm-ostree` 2026.3 accepts a key from an address with TLS, such as the website. It refuses the same key from an address without TLS, and the site of the check has no TLS.
- **Other options:** The key in a file on each computer (D439). Each person must then download two files.

## D441. An APT repository for Linux Mint

- **Status:** Accepted, 2026-12-28. This adds to D157, D386, and D425. **Origin:** Project owner (a repository for all Linux Mint versions that have maintenance, as for Fedora). Default (the details).
- **Decision:**
  - The website has an APT repository with `presswork` and `typst-pw`. The same key as for the RPM packages signs it, so a maintainer makes only one key.
  - The repository is a list of mirrors. The data about the packages are on the website, and the packages are at the release on GitHub.
  - Each build installs the packages on the newest version of each Linux Mint series that the Linux Mint project maintains. The list of these versions comes from the website of the project.
  - The guide has two commands, one for the key and one for a file with the name `presswork.list`.
- **Reason:** APT refuses a package from a different website than the data, but a list of mirrors can have one address for each type of file. All maintained versions can read such a list. The window Software Sources of Linux Mint 21 shows only files with the name `.list`, so a person can turn off or remove the repository there.
- **Other options:** The packages on the website, which has a limit of one gigabyte. A file with the name `.sources`, which can contain the key. It needs only one command, but Software Sources of Linux Mint 21 does not show it. A Personal Package Archive (PPA). It builds from the source on the computers of Ubuntu, and it does not support LMDE.

## D442. Repositories for AlmaLinux and Ubuntu, with programs for glibc 2.28

- **Status:** Accepted, 2026-12-28. This adds to D425, D440, and D441, and replaces the glibc version of D243. **Origin:** Project owner (repositories for all maintained versions of Ubuntu and AlmaLinux, and no faults on only one distribution). Default (the details).
- **Decision:**
  - The build workflow builds the desktop, `typst-pw`, and the server for Linux in a container of AlmaLinux 8. The programs then need glibc 2.28. The other steps stay on the Ubuntu 22.04 runners.
  - The RPM repository is also for AlmaLinux 8, 9, and 10. The APT repository is also for Ubuntu, and it has the packages for x86_64 and aarch64. A distribution does not get its own package.
  - The lists of the packages for `i386` and `armhf` are empty. The file `presswork.list` is the same for all computers.
  - The packages name all libraries that Presswork loads at the start. Each build starts Presswork on each maintained version of the four distributions.
  - The desktop file also names `text/x-typst`. Ubuntu 24.04 and later versions have this type for `.typ` files.
- **Reason:** AlmaLinux 8 has glibc 2.28 and AlmaLinux 9 has glibc 2.34, so the programs from Ubuntu 22.04 do not start there. The check of the packages looked only at the libraries that the linker knows. On X11, Presswork stopped at the start without `libxkbcommon-x11`, and the DEB package did not name it. The desktops GNOME and Cinnamon bring this library, so the fault stayed unknown.
- **Other options:** One package for each distribution, with four builds and four times the storage. `cargo-zigbuild` with a glibc version, which adds Zig to CI. The option `arch` in `presswork.list`, which needs a different file for each processor.

## D443. System dialogs belong to the window

- **Status:** Accepted, 2026-12-28. This adds to D92. **Origin:** Default.
- **Decision:**
  - Each file dialog of the operating system gets the main window as its parent. On macOS, the dialog stays a window of its own.
  - The dialog for a project folder starts at the folder that contains the open project. Without an open project, it starts beside the newest project. On a new computer, it starts at the documents of the person.
- **Reason:** Without a parent, Linux Mint showed the dialog as a second program in the taskbar, and a dialog without a parent can go behind the window. The dialog of Linux Mint started with the recent folders, which is an empty list for many people.
- **Other options:** On macOS, a dialog with a parent slides out of the title bar. Presswork draws its own bar at that position.

## D444. The splash screen stays for two seconds and shows what loads

- **Status:** Accepted, 2026-12-29. This adds to D438 and changes its rule that the app does not wait. **Origin:** Project owner (two seconds or more, and what Presswork loads). Default (the details).
- **Decision:**
  - The splash screen stays for two seconds or more. The time starts when a person can see the picture. The process reports this to Presswork.
  - Presswork loads all its parts in this time. The first window opens after it. If the picture does not show in three seconds, or if its process stops, the window does not wait.
  - A line below the name of the release shows what Presswork loads: the fonts, the settings, the name of each project, the dictionaries, and the pages. Each name stays for 0.3 seconds or more. The splash screen leaves out a name that its font cannot write.
- **Reason:** The start takes approximately 0.4 seconds, so the picture showed only as a flash. Most parts load in some milliseconds, and a person cannot read a line in this time. On Wayland, a program cannot keep a window behind a different window, so Presswork opens the window only after the two seconds.
- **Other options:** A setting for the time. Presswork can get it if a person asks for it. A bar for the progress. The parts are too short for it.

## D445. A comment on a page finds its text, and its words are safe

- **Status:** Accepted, 2026-12-29. This adds to D222, D293, D296, and D304. **Origin:** Project owner (the comments did not work correctly). Default (the details).
- **Decision:**
  - A click on the page finds the nearest text or picture that has one place in the source. A template or a value can make the same text many times, and such text does not have one place. The ticket then belongs to the nearest text that has one, and its quote is the text that the person clicked.
  - Presswork opens the file of the text first, and then it makes the anchor. The pages do not move.
  - The pages show the open tickets of all files of the project.
  - The words of a ticket stay when the person selects a different place, file, or ticket. Only **Send** and **Cancel** remove them. Each ticket has its own reply. The page of a proof keeps the words of each page in the tab of the browser.
  - Enter completes a name after `@`. It sends the ticket only if no name waits.
  - A comment from a proof link shows as a note at its place on the page. The place is a part of the width and the height of the page.
  - The live message `ProofChanged` notifies all members of the organization about a new link, a closed link, and a new comment. It is in version 10 of the protocol.
- **Reason:** A click on a text from a different file made an anchor in the file that was open before, or it lost the ticket. A click on a caption from a template opened the template. A click on a picture or a value did nothing. The page of a proof loads again after each comment, and it lost the words on the other pages.
- **Not in this version:** A change or a delete of a comment after a person sends it. Tickets on a local project.
- **Other options:** An anchor to the coordinates of the page. After each change of the text, the ticket is then at the wrong place.

## D446. A Homebrew tap installs Presswork on macOS and Linux

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (a tap for Homebrew). Default (the details).
- **Decision:**
  - The public repository `getpresswork/homebrew-tap` has the cask `presswork` and the formula `typst-pw`. One command installs each of them, for example `brew install --cask getpresswork/tap/presswork`.
  - The cask installs the DMG file on macOS and the AppImage on Linux. The formula installs the archive of `typst-pw`, which the build workflow now makes for macOS and Linux.
  - The tap finds each new release itself, with a workflow that starts each three hours.
  - The cask does not remove the quarantine mark of macOS. Its message shows how to approve Presswork at the first start.
- **Reason:** Many people on macOS install their programs with Homebrew, and one command then installs all updates. A release cannot write to a different repository without a key that a maintainer must make and replace. The quarantine mark is a protection of the person, so only the person can remove it.
- **Not in this version:** The official repositories of Homebrew. They accept only a cask that has a signature from Apple.
- **Other options:** A formula that compiles Presswork on the computer. It needs Rust and a long time. The tap in the repository of Presswork. Homebrew then clones the complete repository.

## D447. iced has patches, in the same way as Typst

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (patches also for iced and other dependencies). Default (the details).
- **Decision:**
  - Presswork can patch each of its dependencies, not only Typst and its libraries. The rules of D373 and D419 apply to each patch.
  - The patches for iced, the library of the interface, are in `third-party/iced`. They have the same structure and the same script as the patches for Typst, krilla, and comemo.
  - Each crate of iced has its own version, and most releases have no tag. So the list of the changed crates also has the commit of the release.
  - The first patch keeps the light or dark mode of the desktop when a window opens.
- **Reason:** On Linux, Presswork started with its light colors on a dark desktop, although **Light or dark** was **Same as the system**. iced asks the desktop for the mode, and then it also asks each new window. A window on Linux does not always know the mode. iced took the missing answer as the new mode of the system.
- **Other options:** Presswork asks the desktop itself. The mode then has two sources, and the fault in iced stays. A wait for a correction in iced. The newest code of iced still has the fault.

## D448. Presswork works with an older server, and it shows when it cannot

- **Status:** Accepted, 2026-12-29. This adds to D128. **Origin:** Project owner (the window must show an incompatible server, not only the logs). Default (the details).
- **Decision:**
  - The desktop application tries its newest version of the live protocol first, and then each older version down to 9.
  - If the server has an older version, one notice says so. The cloud in the status bar is then yellow.
  - If no version works for the two sides, the status bar shows **Not compatible**. A notice stays until the problem ends, and it shows which side is too old. For an old server, its button connects again. For an old Presswork, its button opens the release page.
  - After such an answer, Presswork connects again each 60 seconds and not each 3 seconds. The logs get a problem of the connection only when it is new.
- **Reason:** A new Presswork refused to work with each server that did not have the same update. The person saw only **Offline**, and the logs got a line each 3 seconds. The person who writes a book usually cannot update the server.
- **Other options:** A server that accepts newer clients. The servers that run now cannot learn it. A dialog in the middle of the window. It stops the work on the text, and the text does not need the server.

## D449. The left strip has the settings and the light or dark mode

- **Status:** Accepted, 2026-12-29. This adds to D275 and D285. **Origin:** Project owner (a wheel for the settings, and light or dark without the settings). Default (the details).
- **Decision:**
  - The left strip ends with two buttons below **Logs**. The wheel opens the settings. The button above it opens a small menu with **Same as the system**, **Light**, and **Dark**.
  - The icon of the button shows the current choice. The menu has a check mark at it.
- **Reason:** The settings were only in the Presswork menu and on a key. A change between light and dark needed four steps.
- **Other options:** A button that goes to the next mode at each click. The person cannot see which mode comes next. The two buttons in the top bar. It has less space in a narrow window.

## D450. A person can move each dialog

- **Status:** Accepted, 2026-12-29. This adds to D275 and D411. **Origin:** Project owner (the dialogs must move). Default (the details).
- **Decision:**
  - A person drags a dialog, the form for the page design, or the search at each part without a control. The pointer shows a closed hand during the move.
  - The card always stays in the window, also after the window becomes smaller. It opens at its usual place the next time.
  - A notice that comes or goes does not move an open dialog, and the field in the dialog keeps the focus.
- **Reason:** A dialog can cover the text that a person wants to see while the person fills in the form.
- **Not in this version:** A move with touch or with the keys.
- **Other options:** Only the title moves the dialog. The dialogs do not have a title bar, so a person cannot see where to hold them. A dialog that keeps its new place. After a change of the window size, that place can be wrong. A separate window for each dialog. On Wayland, a program cannot put a window at a place.

## D451. A button that copies shows a check mark

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (a small sign that a click worked). Default (the details).
- **Decision:** Each button that copies shows a check mark in place of its content for 1.5 seconds. The size of the button does not change.
- **Reason:** A copy does not change something on the screen, so a person cannot know that the click worked.
- **Other options:** A notice. It is far from the button, and it covers a part of the window. The word **Copied**. It changes the size of the button. An animation of the press. It shows the click, but not the result.

## D452. The logs panel has three tabs, a limit, and a copy button

- **Status:** Accepted, 2026-12-29. This adds to D53, D316, and D380. **Origin:** Project owner (a limit, working buttons, and a copy of the logs). Default (the details).
- **Decision:**
  - The tabs are **All**, **Warnings**, and **Errors**. Each tab shows only its entries.
  - Presswork keeps the last 1,000 entries. Equal entries side by side are one row, with the time of the last one and their number.
  - A button copies the rows that the panel shows as plain text.
  - The panel updates four times in a second or less.
  - Presswork does not ask Loro for the place of a cursor if its text did not arrive.
- **Reason:** One missing operation wrote an error for each picture of the window, and each error made a new picture. The panel filled without an end. The five tabs for the levels seemed to do nothing, because each showed its level and all worse levels, and the log usually does not contain the two lowest levels. A person could not send the entries to a different person.
- **Other options:** A filter that hides the errors of Loro. It also hides real problems.

## D453. Presswork finds a package that you install while it is open

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (a package was found only after a restart). Default (the details).
- **Decision:** If the document imports a package that is not on the computer, Presswork remembers the folders where it looked. Between two compilations, it looks again every 2 seconds, and also when its window gets the focus. When one of the folders is there, it compiles again. This is the same for a project on a server.
- **Reason:** A person installs a local package from a terminal while the project is open. The error stayed until the next edit, and in a project on a server it stayed until the restart.
- **Other options:** Watch the package folders for changes. The folders often do not exist before the first package, so the program must then watch the folder above them.

## D454. A scroll moves without a jerk and stays with its pane

- **Status:** Accepted, 2026-12-29. This adds to D423. **Origin:** Project owner (sluggish and uneven scrolls, and a scroll that went to a different pane). Default (the details).
- **Decision:**
  - The content follows the wheel as a weight on a spring does. A step starts slowly, ends slowly, and takes about 0.15 seconds. Steps that come soon after each other become one movement with an equal speed.
  - A step in the other direction starts at once.
  - The content moves in whole pixels of the display.
  - A scroll belongs to the pane where it started. It stays there until it comes to rest, also when the pointer moves to a different pane. The next scroll belongs to the pane below the pointer.
- **Reason:** The measurements showed that the program needs 3.5 milliseconds for each step in a text of 1.5 MB, so it is not slow. The movement was the cause: the first picture moved the content by a third of a step, and the content almost stopped before the next step. Text at a place between two pixels also seemed to shake.
- **Other options:** Longer steps with the movement of D423. They make the start of each step more sudden.

## D455. A person can drag the edges between the panes

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner. Default (the details).
- **Decision:**
  - The space between two panes is the edge. It has the pointer for a change of size, and a blue line shows in it while the pointer is there.
  - A drag changes the width of the side panels, the editor, the preview, and the list of the Typeset workspace. It also changes the heights of two side panels, one above the other.
  - Each pane keeps a least size. A double-click on the edge gives the usual size.
  - The sizes are the same for all projects. Presswork keeps them for the next start.
- **Reason:** A long name of a file or a wide page needs more space than the fixed sizes gave. All large editors have these edges.
- **Not in this version:** A change of the sizes with the keyboard.
- **Other options:** The `pane_grid` of `iced`. It has one tree for all panes, and it knows only parts of the window. The side panels must keep their width when the window becomes larger.

## D456. The editor has a scroll bar

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner. Default (the details).
- **Decision:** If the text is higher than the editor, a scroll bar shows at the right edge, all the time. It looks the same as the scroll bars of the panels. A person can drag it, or click the space above or below it. The handle has a height of 24 pixels or more, so a person can also grab it in a long text. A patch to `iced` gives all other scroll bars the same limit.
- **Reason:** The editor draws its text without the `scrollable` of `iced`, so it did not have the bar that all other panes have. In a book of 785 pages, the handle of the preview had a height of 2 pixels.
- **Other options:** A bar that shows only while the text scrolls. It hides the position in the text, and a person must find it first.

## D457. Presswork shows when other programs keep the computer busy

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (the notice, and the two ways to close it). Default (the details).
- **Decision:**
  - If other programs use 70% or more of all processors for 20 seconds, a notice says that projects and tools can be slower. When they use less than 50% for 10 seconds, the notice goes away.
  - The X closes the notice. It does not come again in the next hour. **Do not show this again** stops it for good. A box in **Settings** starts it again.
  - Presswork does not count its own windows and the programs that it started, for example the tests.
  - All other notices with a button show before this one.
- **Reason:** A book needs two or three times as long while a large program builds on the same computer. A person then thinks that Presswork is slow.
- **Other options:** Show the load in the status bar all the time. This is not necessary for most people. Read the load from the files of each system without the library `sysinfo`. This needs code without the checks of Rust on macOS and Windows.

## D458. The Packages tab shows whether a package works

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (the tests and the indication). Default (the details).
- **Decision:**
  - A workflow tests all packages of Typst Universe with the official Typst and with the Typst of Presswork, and compares the pages. The results are in a file of the repository, and each release of Presswork contains them.
  - The details of a package have one line with the result. The list has a warning sign only at a package that does not work.
  - The result is for the newest version of a package. If that version has no test, the details say so.
- **Reason:** The patches of Presswork change where pages break. A person must be able to see that a package works before they use it. On 2026-12-29, 1,802 of 1,859 packages worked. The other 57 did not work with the official Typst 0.15.1 either.
- **Not in this version:** New results between two releases of Presswork. Results for older versions of a package.
- **Other options:** Read the results from the website. This makes one more connection for a file that changes little. Test a package on the computer of the person at the time of the import. The person then waits, and Typst shows an error in the same moment.

## D459. Python files in the editor, with ty and Ruff

- **Status:** Accepted, 2026-12-28. This adds to D422 and D437. **Origin:** Project owner (Python files get the same help as Typst files, and all of it is part of Presswork). Default (the details).
- **Decision:**
  - The editor gives Python files colors, folds, completion, hints, definitions, problems, and a format. A project needs no other tool for this.
  - The parser and the formatter come from Ruff. The types come from ty. Both are Rust crates, and Presswork uses exactly version 0.0.25 of each.
  - `presswork-python-text` has only the parser. The editor uses it at each key. `presswork-python-ide` has the types, and a separate thread asks it.
  - The engine starts at the first question and stops when no Python file is open. It keeps 32 to 38 MB of memory.
  - The engine reads the text in the editor and not the older file on the disk. It finds the installed packages in the `.venv` folder of the project, and the package `presswork` in the local data folder.
  - The problems show after a pause of 0.4 seconds. So a name that the author still types has no mark.
  - Without an environment, an import that the engine cannot find is not a problem.
  - Tab adds the step of the file. A file without a step gets four spaces.
- **Reason:** The tests of a book are Python programs, and most authors have no editor for Python. ty answers in less than 2 ms after the first question, and the program becomes about 11 MB larger to download. Both tools have the MIT license.
- **Not in this version:** The checks of the Ruff linter. Automatic imports. The new name of a function in all files.
- **Other options:** ty and Ruff as programs that Presswork downloads, with the Language Server Protocol. The help then starts only after a download, and Presswork must control two more processes. Pyright or basedpyright. They need Node.js. Only colors, without the types. An author then finds a wrong name only in the test run.

## D460. The elements of Typst are Python classes for the tests

- **Status:** Accepted, 2026-12-29. This adds to D437. **Origin:** Project owner (Python libraries that write correct Typst, so that a test is correct at the first try). Default (the details).
- **Decision:**
  - `presswork.typst` has a class for each element, a function for each function that gives content, and the units, colors, and alignments. A program writes the module from the reference of Typst.
  - A value has the type that Typst needs. The editor marks a wrong type before the test runs.
  - Plain text stays plain. Python puts a backslash before each sign that has a function in Typst.
  - A wrong name stops the test at its line in Python, and the message has the nearest correct name.
  - `package` gives the functions of the package in the project, with the parameters from their source.
  - `about` compares a measurement with a length, and permits a small difference.
  - A document in the language of Typst stays possible. A test can use the two together.
- **Reason:** A test had to contain Typst as a string. The editor cannot help in a string, and a wrong sign or name gave an error of Typst without the line of the test. Many authors know only one of the two languages.
- **Not in this version:** Loops, functions, and variables of Typst as Python code. Python has its own.
- **Other options:** Classes that people write by hand. They become wrong at the next release of Typst. The package `typst` of the Python Package Index. It compiles documents, but it does not have the elements, and its engine is not the engine of Presswork.

## D461. A right-click opens the commands for the thing at the pointer

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (menus with a right-click). Default (the details).
- **Decision:**
  - A right-click opens a menu on a file, a folder, a tab, the text, a page, and a small page of the page list. The rows of the lists and the text fields get the same menu in the next steps.
  - A menu has only commands that also have a different place or key. It shows the keys.
  - A command that cannot operate now stays in the menu, but it is faint. The commands thus keep their places.
  - The menu opens at the pointer. The Menu key and Shift+F10 open it at the text cursor. The arrow keys, Enter, and Escape operate it.
  - In the text, a right-click first moves the cursor, but a click on the selection keeps the selection. The corrections of a misspelled word come first, and the menu waits until they are known.
  - One widget in `presswork-ui` makes all these menus.
- **Reason:** People expect the commands for a thing on the thing itself. They had to look for them in the bars and the menus.
- **Not in this version:** A menu in a menu.
- **Other options:** The menus of the operating system. They look different on each system, and the toolkit has no access to them.

## D462. The Python tests run in a sandbox

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (a sandbox for the tests). Default (the details). This adds to D437.
- **Decision:**
  - The tests of a project run with only these rights: read the project and its packages, and write in a temporary folder. They have no network, no other files of the person, and no variables of the person.
  - Presswork uses the means of the operating system: Landlock and seccomp on Linux, `sandbox-exec` on macOS, and an app container on Windows. On Linux without Landlock, it uses bubblewrap.
  - Without a sandbox, the tests do not run. There is no setting to turn it off.
  - The installation starts no code of the project. The environment is in the data folder of Presswork, and uv does not build packages.
  - Presswork writes the new measurements into the project, not the tests.
  - Presswork downloads the Typst packages that the project names before the tests start.
  - The question before the first run stays, and shows what a test can read.
- **Reason:** A test is a program with the rights of the person. A project from a different person could read keys and passwords and send them away. A question alone does not prevent this, because most persons click yes. Before this decision, uv also started a program that was in the project, before the first test.
- **Not in this version:** Tests that use the network. Python packages that uv must build on the computer. A limit for the memory of all processes together.
- **Other options:** WebAssembly. pytest runs there, but many Python packages do not. A virtual machine or a container program. Most persons do not have one, and it is a large download. bubblewrap for all Linux systems. Some of them do not have it, and Ubuntu limits it. Only the question.

## D463. The tests of a project on a server run on the computer of the person

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (tests of a project on a server). Default (the details). This adds to D437 and D462.
- **Decision:**
  - The tests run in the copy of the project that Presswork keeps on the computer, in the sandbox of D462. The server runs no tests.
  - The tests start only when all texts came from the server. If there is no connection, they use the kept copy.
  - After a run, Presswork gives the files that the tests can write to the other persons: `pyproject.toml`, `uv.lock`, the first tests, and the saved measurements. No other file goes to the server.
  - A text goes into the shared document as an edit. A different file goes to the server only if the run changed it, and no other person changed it at the same time.
  - Python files are shared texts, as Typst files are.
  - Each person answers the question before the first run for themselves.
- **Reason:** The sandbox made this possible. Before, each member of a team could start a program on the computers of the other members. A server that runs the tests needs more memory, more time, and a sandbox for the programs of all teams.
- **Not in this version:** A new question after a different person changes the tests. The results of the tests of other persons.
- **Other options:** The tests on the server. A second copy of the project for each run. It uses more space and time, and the sandbox already prevents changes to the project.

## D464. The final list of functions for release 1.0

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner. This changes the content of release 1.0 in D406 and D412.
- **Decision:**
  - Before the first beta release, Presswork gets: packages that are not on Typst Universe, tables that Claude lifts from a book, the size of a picture on the page, the other menus for a right-click, the ISBN pool and ONIX, checklists and templates, the Git bridge in the two directions, the termbase and the translation workspace, and roles with switches (D465).
  - From the patches for Typst, these come before the beta: pages also when a file has an error, a warning when text goes out of its box, a mark on characters from a different font, the source line for a fault in an e-book, and word divisions of the project.
  - These parts now come after 1.0: submissions and peer review, budgets, contracts, and reports, screen reader support, and the other patches of D412.
  - The list is closed. A new idea goes to the list for the time after 1.0.
- **Reason:** The list became longer almost each day, and a beta release can come only after its end. Submissions, reviews, and budgets are large parts that a publisher can do with other tools until then.
- **Not in this version:** Release 1.0 has no support for screen readers. The documentation of the release must say this.
- **Other options:** A fixed date for the beta release. An open list.

## D465. Roles with switches, requests for a permission, and typesetting on the server

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (the roles, the requests, and the typesetting on the server). Default (the details). This adds to D114, and it is an exception to the rule that the desktop application does all typesetting.
- **Decision:**
  - An administrator of an organization makes roles and gives each role a name. Each role has switches: edit the text, download the source, download PDF files and other exports, see the source of packages, use the library, download the files of the library, use the chat, and use Claude.
  - A new organization starts with ready roles. The role of the administrator has all permissions, and nobody can change it.
  - The server examines each switch. The application also shows the commands that the role does not permit. A click on such a command says so, and the person can ask an administrator for the permission.
  - A request names the command and the project, and the person can add a reason. The administrators get it in their inbox. An administrator permits it one time, permits it for a week, or refuses it. The person gets the answer in the inbox, and the audit log keeps the request and the answer.
  - The server does not send files that the role does not permit. For such a person, the server typesets the book and sends the pages.
  - The reader gets the complete PDF file of a library work today. For a person who cannot download the files of the library, the server sends a picture of each page and its text. So the person can read, search, and quote the work, but does not get the file.
  - An administrator can select the roles that see a work of the library. Without a selection, all roles see it. For a person with a different role, the server does not send the work, its notes, or its files. The list, the search, and the related passages do not show it. A citation of the work in a book stays the same for all persons, because all persons see the same pages.
  - All other persons typeset on their computer, as before, also without a connection. An administrator can also select the server for a project, for example on a slow computer, and can change back at each time. The text, the edits, and the pages are the same in the two modes.
  - The typesetting has a machine of its own. It runs only while a person needs it, and the administrator of the server sets how many machines can run.
  - Persons with different roles work on one project at the same time. They see the same text and the same pages, and the edits, cursors, comments, and messages that their roles permit. A comment on a page from a person without the source also gets its place in the source.
  - A change of a role applies at once, also while the person edits. If the server refuses an edit, the edit stays on the computer of the person, with the reason.
  - The pages of the server and of each computer are the same. So the server uses the version of Typst and the fonts of the project. If the server does not have a font, Presswork says so before the person sees a wrong page.
  - Tests connect persons with all ready roles to one project. They edit the same paragraph, lose the connection, and get a different role. Then the tests compare the text and the pages of all persons. This part is complete only when these tests pass.
- **Reason:** Presswork typesets on the computer of each person, so each member has the source of the book and the packages. A hidden button does not protect files that are already on the computer. The server of a small team does not have the memory for a long book, and a machine that runs all day costs more than the server.
- **Not in this version:** Protection against pictures of the screen. A person who can edit a text can also copy it.
- **Other options:** Only finished pages, without edits and without live pages. It needs a smaller server, but a person who edits then always gets the packages. Only hidden commands. Then a person does not know that a function exists, and cannot ask for it. Fixed roles.

## D466. Package folders of the person

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (packages from a folder). Default (the details). This adds to D203 and D208.
- **Decision:**
  - A person adds the folder of a package in the Packages tab. A document imports it as `@local/name:version`, with the name and the version of its `typst.toml` file. Presswork reads the files from that folder, and does not make a copy.
  - The folders of the person come before the folders of Typst in the search. So a package that the person works on comes before an older copy with the same version.
  - If a document imports a different version, the error shows the version in the folder.
  - The preview notices each change of a file in the folder, also a new version in `typst.toml`.
  - The list is for the person and not for the project. A project does not name a folder, because the folder is on one computer only.
  - The Packages tab shows the own packages above Typst Universe. This also includes the packages that a person or a tool put into the folders of Typst.
  - The suggestions after an `@` in an import have the own packages.
- **Reason:** A person who works on a package wants to see each change in a book at once. With the folders of Typst, the person must copy the package after each change, or make a link by hand.
- **Not in this version:** Editing a file of the package from an error message in the preview.
- **Other options:** A path in the manifest of the project. A link in the package folder of Typst. Windows needs a special permission for links.

## D467. The splash screen marks a pre-release

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (a clear mark for a pre-release). Default (the look). This adds to D438 and D444.
- **Decision:** For an alpha, a beta, or a release candidate, the splash screen has a red mark with the word "Pre-release" in the top left corner. The line with the name of the release also shows the stage, for example "1.0 “Diderot”, alpha 3". A final release has no mark.
- **Reason:** Before this decision, the splash screen of a pre-release was the same as the one of the final release.
- **Other options:** Only the stage in the line of the release. A person can easily miss it.

## D468. The top bar shows where the open project is

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (a clear difference between a local and a synced project). Default (the place and the words). This changes the status bar of D284.
- **Decision:**
  - The top bar shows the name of the open project and its place: "On this computer", "Synced", "Syncing", "Offline", or "Not synced". Each place has its own icon. Only "Offline" and "Not synced" have a color.
  - An administrator can click "On this computer" to put the project on the server.
  - The status bar shows the open file at the left end, and the connection to the server at the right end. It does not show the name of the project.
- **Reason:** A person can be signed in to a server and work in a project of the computer. The status bar then showed the green cloud of the server directly before the name of the project. So the project looked as if it was on the server.
- **Other options:** A color for a local project. A local project is not a problem, so it does not need a warning.

## D469. The color scheme Cyanotype

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner. Default (the name and the colors). This adds to D275 and D347.
- **Decision:**
  - The **Settings** get one more color scheme, **Cyanotype**, with a light theme and a dark theme. Islands stays the scheme of a new installation.
  - Cyanotype has the colors of a blue photographic print. The dark theme is the print, with a Prussian blue surface and pale text. The light theme is a cool sheet with a small quantity of blue.
  - The blue comes from the prints in "Photographs of British Algae" by Anna Atkins, from 1843 to 1853. The Metropolitan Museum of Art shows pictures of them. The surfaces are darker than the prints, because text needs the contrast.
  - The page, the bars, the fields, and the lines have the same tint, with a clear step from each to the next. The accent shows only what a person can use and what is selected.
  - The tests that measure the other schemes measure this scheme also, with the same limits.
- **Reason:** Islands and Adwaita are neutral gray with a blue accent, so they look almost the same. A person who writes for many hours can prefer a surface with a color.
- **Other options:** A green scheme with the colors of library cloth. The project owner saw both and selected Cyanotype. A cream page with a red or brown accent. D275 removed such colors.

## D470. Analytics for administrators, with the agreement of each person

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (the page, the agreement, the content, and the time). Default (the details). This adds to the closed list of D464.
- **Decision:**
  - An administrator of an organization gets a page with analytics. It shows three subjects, and no others.
  - The first subject is who is active: the last time that a person was there, the days, and the projects.
  - The second subject is downloads and exports: who downloaded the source, a PDF file, or a file of the library, and when.
  - The third subject is versions and errors: which version of Presswork each person uses, and which errors the person got.
  - Before a person joins a server, Presswork shows what the server records and who can see it. A person who does not agree cannot join. A person who is already a member gets the same question at the next connection.
  - The agreement has a version. If the server records something new, each person must agree again.
  - The server keeps the records until an administrator deletes them. An administrator can delete the records of one person or all records before a date.
  - Each person can see the records about that person.
- **Reason:** An administrator must know who works on a book, whether files left the server, and why Presswork does not work for a person. A person can agree only to a short and exact list.
- **Not in this version:** The quantity of work of each person, such as words, comments, and completed tasks. An editor who removes 2,000 words does good work, but such a number shows the opposite.
- **Other options:** To delete the records after 90 days or after one year. The project owner wants to see all of the time of a book. Analytics only as totals. Then an administrator cannot help one person with an error.

## D471. Roles that see only their own projects

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner. This adds to D465.
- **Decision:**
  - A role has one more switch: it sees all projects of the organization, or only the projects to which an administrator or a manager of the project assigned the person.
  - For such a person, the server does not send the other projects. The list, the search, the chat, the tasks, the library, and the notifications do not show their names.
  - If a person must not see a project, the server gives the same answer as for a project that does not exist.
  - An assignment applies at once. If a person loses it while the project is open, the window says so and closes the project. Edits that the server does not have stay on the computer of the person.
- **Reason:** A freelancer or an outside proofreader works on one book. The titles of the other books can be confidential.
- **Other options:** A mark for confidential projects. Then each new project is open to all until a person remembers the mark.

## D472. An administrator can see Presswork as a role or as a person

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (the simulation). Default (the details). This adds to D465 and D471.
- **Decision:**
  - An administrator selects a role or a member and starts a simulation. The window then shows the projects, the sources, and the commands that this role or person has.
  - The server decides with the permissions of that role or person for each request. The application does not only hide things. So the simulation shows what the server really permits.
  - A bar at the top of the window names the role or the person during the full simulation. One button in it ends the simulation.
  - The administrator can try the commands. An edit, a comment, or an upload goes only into a copy for the simulation, and the copy goes away at the end. Other persons do not see it, and it does not have the name of the member.
  - The simulation does not show the private content of a member: direct messages, private channels, and the inbox.
  - The activity log of the organization records each simulation of a member, with the name of the administrator.
- **Reason:** A role with switches is easy to set incorrectly. A list of permissions does not show an administrator that a freelancer can still open a confidential source.
- **Other options:** A second account for tests. It needs a role of its own, and it cannot show what one specified person has. A sign-in as the member. Then the changes have the name of a person who did not make them.

## D473. The output of the Python tests goes into the log panel

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (the output in the log panel). Default (the details).
- **Decision:**
  - The log panel has a tab for all that uv, pytest, and the tests print. It is there after the first run in a project, and it goes away when the project closes.
  - The tests panel shows the name of each test, its result, and one line about each failure. A click on this line opens the log panel at the part about the test.
  - The output is text of the project. Presswork does not write it to its log files, and the support bundle does not contain it.
  - The tab shows the last 5,000 lines of the last run. It follows new lines until a person scrolls up.
- **Reason:** The tests panel is narrow. A long comparison of measurements breaks into many short lines there, and it pushes the names of the other tests out of view. The log panel has the full width of the window.
- **Other options:** The full message below the test, as before. A window of its own for the output. Then there is one more window to move and to close.

## D474. A text gets a new width in parts

- **Status:** Accepted, 2026-12-29. **Origin:** Default.
- **Decision:**
  - When the width of the editor changes, only the lines in view get their new rows in the same frame. The other lines get them in the next frames, about 32,000 bytes in each frame. The first line in view keeps its place.
  - A maximized window has the same tree of widgets as a window with edges. Only the edges and the outline go away. With a different tree, iced forgets the state of each widget.
- **Reason:** A chapter of 1.2 MB needed 90 milliseconds for each step when a person moved the edge of a pane, and 700 milliseconds when a person maximized the window. Now a step needs 3 milliseconds. The computer for these measurements has no graphics card, and they do not contain the time to draw.
- **Other options:** New rows only after the person releases the edge. Then the text does not follow the edge. A thread for the rows. Then the text can show for a moment with rows for a different width.

## D475. Replies, links, and the table of contents in the reader

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (the comment below the pointer, and a click that opens a comment to add to it). Default (the details). This adds to D323.
- **Decision:**
  - Each member can reply to a shared annotation. The author of a private annotation can also add to it. A reply has 4000 characters or less, and only its author can delete it.
  - The author of the annotation and the persons who replied before get a notice in the inbox. A member who can see the annotation also gets one if a reply contains `@` and the name of this member. A click on the notice opens the source at the note.
  - The server notifies the open readers about each change of a shared annotation. A text that a person writes at this time stays.
  - A mark with a comment has a small sign. The comment and its last three replies show while the pointer is on the mark, and a click opens them in the list. The page does not move if the mark is in view.
  - **Highlight** only marks the text. **Comment** marks it and opens the field for the comment. The field has a check box to share it. This changes a part of D323, where each highlight opened the field.
  - The links of the file work. A link to a web page opens in the browser, and its address shows before the click. The reader ignores each link that starts a program or opens a local file.
  - A panel at the left shows the table of contents of the file. A button goes back to the place before a link or a chapter.
  - The keys, the wheel with the Ctrl key, and the right mouse button work as in other PDF programs. A page can fit completely into the window.
  - A file opens at the page that the person read last on this computer.
- **Reason:** Researchers know these functions from each PDF program. Without replies, a question about a source goes into the chat, and later nobody finds it at the page.
- **Not in this version:** Highlights over more than one page. Colors. A drag into the editor.
- **Other options:** Show the comments always next to the page. Then the page gets less width. Keep the last page on the server. Then each server knows what each member reads.

## D476. Limits for very large texts

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (a paste of 16,000 lines stopped the program). Default (the limits).
- **Decision:**
  - A document can have 5,000 set and show rules in effect at one place, and a chain of 5,000 operations in one expression. After that, Typst gives an error with the place, and the program continues. Patches 0035 and 0036 do this.
  - The threads that compile, export, draw pages, and examine the source have a stack of 64 MiB. The stack grows for the threads that Typst starts itself. The system gives this memory to the thread only when the thread uses it.
  - On Windows, the main thread has a stack of 8 MiB, as on Linux and macOS.
  - If a compile thread stops without an answer, the preview shows an error. Before this, the result looked like an empty book without errors.
- **Reason:** Typst nests the content after each set and show rule one level deeper, so many rules used the full stack of 2 MiB. The operating system then stops the full program, and Presswork cannot catch this. A book with more than 5,000 rules at one place is not known. At the limit, the compilation already uses 2 GB of memory.
- **Other options:** Only a larger stack. A longer paste then stops the program again. No nesting in Typst. This changes a large part of Typst, and each new version makes the patch difficult again.

## D477. The end of a session, and invites for known users

- **Status:** Accepted, 2026-12-29. **Origin:** Default, from an examination of the full code. This adds to D148, D151, D234, D249, D250, and D259.
- **Decision:**
  - When a session ends, the server closes the live connections of this session at once. A new password closes the connections of all other sessions and of all access tokens. A reset token closes all connections of the user. When a token is revoked, the connections of all tokens of the user close, and those with a valid token connect again.
  - The server examines the session again after it registers a live connection. A session that ends at this time then also closes.
  - An invite for a person with an account follows the rules of the sign-in. Wrong passwords count for the limits of D148, and two-factor sign-in needs a code. `AcceptInvite` gets an optional `code`.
  - An invite can make a member an administrator, but it does not take the role of an administrator away.
  - An access token of a server administrator cannot make a reset token. Only a session can do it.
  - The desktop shows **Signed out** when the server does not accept the session. The open project stays, with the changes that the server does not have. After the next sign-in of the same person, the desktop sends them.
- **Reason:** A person signs a device out because someone else has it. Before this, a connection that was open continued to get all changes. An invite link let a person guess the password of a known user without a limit and without the second factor. It could also leave an organization without an administrator.
- **Other options:** Examine the session of each connection at a regular interval. The device then gets texts until the next examination. Close the project when the session ends. Then the text that was not sent is lost.

## D478. No lost and no double changes on a bad network

- **Status:** Accepted, 2026-12-29. **Origin:** Default, from an examination of the full code. This adds to D232 and D256.
- **Decision:**
  - A request that makes a new item can have the header `Idempotency-Key` with a UUID. The server runs it one time for each user and key, and keeps the answer in the table `keyed_requests` for 30 days. A repeated request gets that answer. A request that the server refused can run again with the same key.
  - If the first request still runs, the answer is `409` with the code `in_progress`. If it has no answer after one minute, it was interrupted, and the next request runs.
  - The desktop makes one key for each new ticket, reply, task, comment, and chat message. The offline queue keeps the key, so each later attempt uses it.
  - The desktop sends each chat message with a request, not with `Say`. The text stays in the field until the server has it or the queue keeps it.
  - The desktop does not send a chat message with more than 4000 characters. It shows how many characters to remove.
  - The client and the server send a ping on the live connection every 20 seconds. A side closes the connection if the other side sends nothing for 60 seconds. Then the desktop connects again.
  - An upload has no limit for its full time. It stops if no part of the file moves for 60 seconds, or if the server does not answer in 5 minutes after the last part.
- **Reason:** A lost answer and a lost request look the same to the client. Before this, the queue sent such a change again, and the task or the comment was there two times. The live connection gives no answer to `Say`, so the text of a refused message was lost. A connection that breaks without a sign stays open for up to 15 minutes, and the status bar showed it as live. A file that needed more than 30 seconds did not reach the server.
- **Other options:** An ID for each new item from the client. This needs a change in each table, and the server cannot send the notifications only one time. An acknowledgment for each live message, which needs a new version of the protocol and does the same as the request.
- **Not in this version:** A key for files, proofs, and channels.

## D479. Presswork keeps its own file when the file has an error

- **Status:** Accepted, 2026-12-29. **Origin:** Default, from an examination of the full code. This adds to D426.
- **Decision:** If Presswork cannot read one of its own files, for example the recent projects or the changes that wait for the server, it gives the file the end `.bad` and starts with an empty one. If only one entry of a list has an error, Presswork keeps the other entries, and a copy of the full file with the end `.bad`. The Logs panel shows a warning with the path.
- **Reason:** Before this, a file with an error looked like a file that is not there. The next save then wrote over it. For the changes that wait for the server, this was a loss of text without a message.
- **Other options:** Stop with a message. The person then cannot work until they correct a file that they do not know.

## D480. Your tasks also shows the tickets of the user

- **Status:** Accepted, 2026-12-29. **Origin:** The user gave a ticket to themself and did not find it in a list. The details are Default. This adds to D269.
- **Decision:**
  - `GET /api/v1/tickets` gives the open tickets that have the user as assignee, from all projects of the organizations of the user. Each entry has the ticket, its file, the name of its project, and its organization. The sequence is by project, then by file, then by number.
  - **Your tasks** shows these tickets below the tasks. A click opens the file with the ticket. The check box resolves the ticket, and it uses the offline queue (D232).
  - If the server does not have the route, the list shows only the tasks, without a message.
  - The card of a ticket shows its number and its text on one line. At the right it has the initials of the assignee, or the button that resolves it when the card is open. Each comment has the initials of its author, in the color of this person in the editor.
- **Reason:** A ticket for a person was only in the inbox and in the panel of its file. A person who read the notification had no list with the work that was left.
- **Other options:** One list with tasks and tickets in one sequence. A ticket has no due date, so its place in the list has no clear reason. A list of the tickets in the tickets panel, which shows only the open project.

## D481. Pages for a reader who cannot download

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (protection against screenshots and against AI). Default (the means). This adds to D465 and D470.
- **Decision:**
  - A person whose role does not permit downloads gets only pictures of the pages. The server does not send the PDF file, the source, or the text of a page.
  - The server puts the name of the reader across each page in a pale color before it sends the picture. The application cannot remove the name.
  - On Windows, the window with these pages is empty in a screenshot. Windows supplies this function, and Microsoft gives no guarantee for it.
  - During a fast scroll, the server sends small pictures of the pages, and a person cannot read their text. A page gets its sharp picture when the reader stops at it for about one second.
  - The server counts only the sharp pictures that each reader gets. If a person gets many more of them than a person can read in that time, the administrators get a notification. Thus a fast scroll through a book does not count, but a copy of each page does.
  - The notification does not stop the reader, because a person can also stop at many pages for a good reason, for example to examine the page numbers. An administrator can change the limit, for example 200 pages in 10 minutes, or turn it off.
- **Reason:** Nobody can stop a person who sees a page from a copy of it, because a telephone can photograph each screen. But the name on the page shows from whom the copy came.
- **Not in this version:** The same function on macOS and Linux. Apple does not use its function for new screenshot programs. On Linux, an application cannot hide its window.
- **Other options:**
  - A pattern that a person can read and an AI cannot. In a test with two pages, a model read all 18 names and numbers below lines, spots, and a second text. The pages were tiring to read.
  - A notification to an administrator for each screenshot. No system notifies an application of a screenshot before it occurs, and Linux does not report it at all. Presswork would have to monitor the keys, the clipboard, and the folders of a person, and it would still miss a telephone.

## D482. The rules of a server

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner. This adds to D470.
- **Decision:**
  - An administrator can write rules for the server, for example "Do not take screenshots" or "Do not give pages to an AI". Without rules, Presswork does not show this part.
  - A person must accept the rules before the person joins, on the same page as the analytics (D470). One button accepts both.
  - The server stores which version of the rules each person accepted, and when. An administrator can see this list.
  - If an administrator changes the rules, each person gets the question again at the next connection. A person who does not accept can read the rules and leave the server, and cannot open a project.
- **Reason:** Presswork cannot stop each copy. A team can act against a copy only if the person knew the rule.
- **Other options:** One text for all servers from Presswork. Each team has its own agreements with its authors, so Presswork cannot know the correct text.

## D483. A notification about a screenshot on Linux

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (question about the traces of a screenshot). Default (the means). This adds to D481 and D482.
- **Decision:**
  - A server can ask for a notification when a person takes a screenshot while a page of D481 is open. This is one of the rules that each person accepts before the person joins (D482).
  - On GNOME, KDE, and MATE, Presswork looks for a new entry in the list of recent files from the screenshot program. It looks only while such a page is on the screen. Cinnamon needs a test first.
  - Presswork sends the time, the book, and the page number. It does not open the picture, and it does not send the name of the file.
  - The notification says that the person took a screenshot while the page was open. It does not say that the page is in the picture, because Presswork cannot know this.
- **Reason:** The screenshot programs of GNOME and KDE save a file and add it to the list of recent files. They write no message in the system log when a screenshot is successful. Thus the file is the only usable sign.
- **Not in this version:** A sign for a picture that goes only to the clipboard, for a different screenshot program, for a recording, or for a telephone. A person who wants to hide a screenshot can do this easily, so the name on each page (D481) stays the primary means.
- **Other options:**
  - Read the system log. On KDE, it can show that the screenshot program started, but not that somebody took a screenshot.
  - Listen to all messages between the programs of the person. This also shows the private messages of other programs.
  - Read the clipboard. It can contain passwords and private pictures.

## D484. Limits for a server

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (guards against a server that abuses its users). Default (the list).
- **Decision:** A server is not a trusted program. The application applies these limits to each server, and an administrator cannot change them:
  - The application sends only the data that the terms of the server show (D470, D482, D483). The list of possible data is part of the application. A server can select from the list, but it cannot add to it.
  - If a server starts to collect more data, the application asks the person again before it sends the new data. A person who refuses can export their own text and leave the server.
  - A page in the application shows what each server receives and when it received it last.
  - A server cannot start a program, read a file outside its projects, read the clipboard, or open a web page without a click of the person.
  - The names of files and packages from a server stay inside their folders. The application limits the size of each answer and the number of notifications.
  - The simulation of D472 shows only what a role can see. It does not let an administrator act as a different person.
- **Reason:** A person can join the server of a stranger with one link. This must not give the stranger access to the computer of the person.
- **Tests:** A test server sends incorrect paths, very large answers, too many notifications, and unknown requests. The application must refuse each of them and continue to operate.

## D485. Presswork in Spanish

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner. This adds to D18.
- **Decision:**
  - The application and the command-line tool are in English and in Spanish. The Spanish is for all countries: it uses "usted" and words that readers in Spain and in Latin America know.
  - The application follows the language of the system, and a person can select a different language in the settings. A change works at once in all windows. The command-line tool follows the language of the system.
  - If a message has no translation, Presswork shows it in English. If the system has a language that Presswork does not have, Presswork is in English.
  - Dates, numbers, sizes, percentages, and lists have the form of the language, for example "3 de noviembre de 2026", "2,5 MB", and "98 %". A number has a space between its thousands from five digits, as the Real Academia Española describes.
  - The server writes its answers in English. The application has its own text for each answer that is always the same, for example for an incorrect password.
  - A search in a list ignores accents, and the order of a list ignores them too. Thus "pagina" finds "página".
  - A person who knows Spanish and typesetting reads all texts before the first beta.
- **Reason:** The messages were already in Fluent files, so a second language needs no new structure.
- **Not in this version:** Spanish text in the log, in the answers of the server that name a special fault, in the emails of the server, in the page of a proof for a person without Presswork, in the help of the command-line tool, in the user guide, and on the website. The messages of Typst, Python, and the system stay in their own language.
- **Other options:** The ICU data for dates and numbers. It adds some megabytes to the program for two languages with simple rules.

## D486. A key press reads only the lines that it changes

- **Status:** Accepted, 2026-12-29. This changes the last rule of D357. **Origin:** Project owner: "typing feels better but not perfect".
- **Decision:**
  - After an edit, the editor finds the colors and the glyphs again only for the changed lines and one line on each side. The other lines only move. If a change can reach all lines, for example the start of a comment without an end, the editor reads all lines again.
  - All parts of the application read one shared copy of the text of a file. An edit makes this copy one time.
  - A thread of its own writes the recovery copy of D289 after each change to the text. If the disk is slower than the edits, the thread writes only the newest text. A save waits until the disk has the copy.
  - Each copy has a number, and an old copy cannot replace a newer one. It also cannot come back after a save.
- **Reason:** In a chapter of 1.2 MB, one letter read all 1,176 lines, copied the text about 12 times, and wrote the recovery copy in the thread that draws the window.
- **Other options:** A recovery copy only each 3 seconds in a long file, as before. A crash then loses the last sentences.

## D487. A person can type a size

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner: "set size by typing number".
- **Decision:**
  - The size of the interface in the settings, the zoom of the preview, and the zoom of the PDF reader are fields between the two zoom buttons. A click selects the number, and Enter or a click somewhere else sets the new one.
  - A number outside the limits becomes the nearest limit. Escape, or text without a number, gives the number from before.
  - Each whole number between the limits is possible. The buttons and the keys go on from there to the next step.
  - In a row of tools, the field looks like text until the pointer or the focus is on it.
- **Reason:** The steps of the buttons have no 105% or 137%, and four clicks for one size are slow.

## D488. Packages on the server of a team

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (packages from the server of a team). Default (the details). This adds to D203, D208, and D466.
- **Decision:**
  - An organization keeps Typst packages on its server. An administrator publishes a package from the Packages tab, or with `presswork-cli publish-package`. All members can use the packages.
  - A document imports a package of the team as `@local/name:version`. So a person can publish a package that the books already use, and no book changes.
  - Presswork looks for a package in the folders of the person first, then in the folders of Typst, and then in the packages of the team. So a server cannot replace a package that is on the computer.
  - Presswork downloads a package when a document needs it. It compares the digest, the name, and the version with the list of the server, and keeps the package in its data folder. After that, the document needs no server, also after the person signs out.
  - A document on this computer can use the packages of all organizations of the person. A project on a server can use only the packages of its organization. So all members get the same pages.
  - The files of a published version do not change. The same version with different files gives an error, and the person must give it a new number. The number of a deleted version stays used.
  - After an administrator deletes a version, the server does not give it to a computer that does not have it. The copies on other computers stay, because a book of last year must still compile.
  - An archive has 64 MB or less, and its package has 10,000 files or fewer and 256 MB or less. The server and the desktop application both check these limits and each path in the archive.
  - `PRESSWORK_SERVER` and `PRESSWORK_TOKEN` give the command-line tool the server and an access token (D149). There is no option for the token, because other programs on the computer can read the options of a command.
- **Reason:** A team must use the same version of its house package on each computer. Until now, each person copied the package by hand.
- **Not in this version:** Entries in the audit log, because an older desktop application cannot read a new type of entry. A package of the team that is not on this computer does not show in the suggestions of an import.
- **Other options:** A namespace for each organization, for example `@field-press`. Then a package changes its name when it goes from the computer of a person to the server. A folder with packages in each project. Then each project has its own copy, and a correction must go into all of them.

## D489. Packages from a Git repository

- **Status:** Accepted, 2026-12-29. **Origin:** Project owner (packages from a Git repository). Default (the details). This adds to D203, D466, and D488.
- **Decision:**
  - The file of a project can name the Git repository of a package: `letterhead = { git = "https://example.org/press/letterhead" }` in `[packages]`. The import stays `@local/letterhead:1.2.0`. The name and the version come from the import, and the version is the tag `v1.2.0` or `1.2.0` of the repository.
  - Presswork uses the `git` program of the person. So the keys, the sign-ins, and the proxy of the person also apply here, and Presswork keeps no password.
  - An address must start with `https://` or `ssh://`, or have the form `user@host:path`. Presswork refuses a folder, a different protocol, and an address with a password in it.
  - A project can come from a different person. So Presswork asks before the first connection to a repository, and a notice shows its address. After that, the repository is known in all projects. The command-line tool does not ask, because a person starts each build.
  - The download is not a part of the compilation. The window shows the error of the missing package, and the document compiles again when the package is there.
  - Presswork gets one tag without its history. It then packs the files as for the server of a team (D488), with the same limits. It keeps only the package, and refuses a tag with a different name or version.
  - Presswork looks in the folders of the person, in the folders of Typst, in the packages from Git, and then in the packages of the team.
  - The Packages tab adds a package from its address. It gets the newest version, and writes the package into the file of the project.
- **Reason:** Many teams already keep their house package in a Git repository. With the address in the project file, each member and each build server gets the same version, and nobody copies a folder.
- **Not in this version:** A package in a folder of a larger repository. A branch or a commit as the version. A check that a tag did not change after the download.
- **Other options:** A Git library in Presswork, for example gitoxide. It does not know all the ways in which a person can sign in to a Git server. Git submodules in the project. Many authors do not know them, and a project on a server is not a Git repository.

## D490. A person pulls the corner of a picture on the page

- **Status:** Accepted, 2026-12-30. **Origin:** The owner asked for work directly on the page (2026-12-28), and put the size of a picture into release 1.0 (D464).
- **Decision:**
  - A picture below the pointer has a frame with four corners. When a person pulls a corner, the frame follows the pointer, and a label shows the value for the source. The pages are typeset one time, after the person releases the button.
  - Presswork changes the numbers in the call of the picture, in one step for Undo. A number keeps its unit. A width and a height change together, so the picture keeps its proportions.
  - A call without a size gets a width. The width is a part of the text area if the picture fills that area, and a length in centimeters if not.
  - The frame moves to values that a person can write: complete percents, points, and millimeters, and tenths of a centimeter.
  - A picture in the middle of the line changes on its two sides. For all others, the opposite corner stays.
  - A picture has no frame if its size is not a number in the call, if one call makes more than one picture, or if the picture is turned. A click on the picture itself still goes to its source.
  - If the text moved after the last pages, Presswork looks for the same call. If it is not there, or if it is there two times, nothing changes and a notice shows the reason.
- **Reason:** A person sees the correct size on the page, not in a number. In the test books, 265 of 268 pictures have a size in their call, so the change has a clear place.
- **Not in this version:** A change from the keyboard on the page. The keyboard changes the number in the source.
- **Other options:** New pages during the movement. In a long book, the picture then stays behind the pointer. A setting in the project file for each picture. The book then needs Presswork to be correct.

## D491. All text fields and all rows of lists have a menu for a right-click

- **Status:** Accepted, 2026-12-30. **Origin:** Project owner (menus with a right-click, D464). Default (the details). This adds to D461.
- **Decision:**
  - Each text field has the commands Cut, Copy, Paste, and Select all. The menu sends the keys of the command to the field, so the field does the same as for a key.
  - A right-click in a field without a selection first moves the cursor to the pointer. A selection stays. The other fields lose the focus.
  - A field for a password has no Cut and no Copy.
  - A row has the command of a click first, then the other commands of the row, then Copy the text. A command that has a button in the row has the same words as the button.
  - The rows of the Structure panel, the search in the project, the problems of the layout, the Logs panel, the chat, the inbox, the tasks of a person, the projects on the Home page, the history, and the book index now have a menu.
- **Reason:** Persons expect these commands in each application. A menu also makes text available that a person cannot select, such as a problem or a line of the logs.
- **Other options:** The menu of the system. It is different on each platform, and a Linux system has no menu that all applications share. A menu only for the fields with long text. A person then does not know which fields have one.

## D492. A task has a checklist

- **Status:** Accepted, 2026-12-30. **Origin:** Project owner (checklists, D464). Default (the details). This is the first part of the checklists in the domain model.
- **Decision:**
  - A task has one checklist with 100 items or fewer. Each item has a text of 1 to 300 characters. A new item goes to the end of the list.
  - Each member who can write tasks can add, change, complete, and delete an item. A click on the full row completes the item, and a second click opens it again.
  - The server records who completed an item, and when. If two persons complete the same item, the first one stays. The name and the time show when the pointer is on the item.
  - The row of a task shows the number of completed items, for example "2 of 5". If all items are complete, the task does not go to done. The person who does the task makes that decision.
  - The changes of a checklist go into the offline queue (D232), as the other changes of a task.
  - A server without checklists does not send the list, and the task then does not show one.
- **Reason:** Many steps of a publication are too small for a task of their own, for example the barcode on a cover. A person forgets them, and then the printer finds them.
- **Not in this version:** Items that a check completes, necessary items, and a new sequence of the items. A checklist for a publication or a stage.
- **Other options:** Lines with check boxes in the description of a task. Two persons who change the description at the same time then lose a change, and the server does not know who completed a line. Subtasks with a person and a date. For one line of text, that is too much work.

## D493. Templates give a project its usual tasks

- **Status:** Accepted, 2026-12-30. **Origin:** Project owner (a new book starts with the standard steps and due dates, D464). Default (the details). This adds to D492.
- **Decision:**
  - A template is a list of tasks. Each task has a title and can have a description, a checklist, and a number of days before the publication.
  - A person selects a template and types the date of the publication. Presswork calculates the due dates and shows them before it adds the tasks. Without a date, the tasks get no due dates.
  - Presswork has templates for a book, an issue of a periodical, and a report, in the language of the application. An organization can make a copy and change it.
  - An administrator makes, changes, and deletes the templates of an organization. All members can use them. An administrator can also make a template from the tasks of a project. The last due date is then the date of the publication.
  - A person writes a template as text, with one task on each line, for example `90: Copyedit`. A line with a hyphen is an item of the checklist, and a line with `>` is a part of the description.
  - The dialog for a new project on a server can add the tasks of a template at the start.
  - The server adds all tasks of one request, or none. One request has 200 tasks or fewer.
  - A template and the tasks that came from it have no connection. A change of the template does not change a project.
- **Reason:** Each book of a publisher has almost the same steps. The due dates depend on one date, and a person makes errors when they count back by hand.
- **Not in this version:** Persons in a template, because a role is not a person. Due dates that move away from the weekend, and tasks that wait for a different task.
- **Other options:** A form with fields for each task. A template with 15 tasks then needs more than 60 fields, and a person cannot paste a list from a different program. Templates in the project folder. Each project then has its own copy, and the organization cannot correct them in one place.

## D494. A source opens in its own window

- **Status:** Accepted, 2026-12-30. **Origin:** Project owner (the reader for sources can leave the main window). Default (the details).
- **Decision:**
  - The reader has a button that moves the pages into their own window. The button is in the Research workspace and in the pane next to the text.
  - A project window has one window for a source. A different work of the library opens in the same window.
  - While the source is in its window, the Research workspace shows the list of the works. The pane next to the text shows the preview again. The button of the pane brings the window to the front.
  - A PDF file of the project folder can show in the pane while a source of the library is in the window. The opposite is also possible.
  - When the window closes, the pages go back to their earlier place, at the same page. If the source closes, for example with the project, the window closes too.
- **Reason:** A translator or an editor reads a source, writes the text, and looks at the preview at the same time. One window does not have the space for the three.
- **Not in this version:** More than one window for sources. Presswork does not open this window again after a restart.
- **Other options:** Open each source in its own window at all times. On a computer with one screen, the windows then cover each other.

## D495. Help with Python tests for persons who know Typst

- **Status:** Accepted, 2026-12-30. **Origin:** Project owner (plain words for a failure, the measured page, examples, Typst habits, words of the book, measured values in the editor; persons can know some Python). Default (the details). This adds to the decisions on Python tests.
- **Decision:**
  - The pytest plugin of Presswork reads a false assertion again and finds the measurement in it. The panel then writes one sentence with the text of the line, its page, the measured value, and the wanted value. Lengths are in millimeters, and type sizes are in points. If the plugin does not find a measurement, the panel shows the reason of pytest. The full output of pytest stays in the Logs panel.
  - The plugin sends a picture of the measured page with marks. The panel can show it in the pane of the preview, also for a small document that only the test typesets.
  - The plugin watches the lines of a test while it runs. The editor shows the measured values in gray after the lines. The values belong to the text of the run. A line that changes loses its value. A line that runs more than 20,000 times has no value.
  - The panel has a list of examples. The examples are correct Python files in the repository, and the tests of the project run them. Presswork puts words of the open book into an example.
  - The editor marks Typst syntax in a Python file, and offers the correction. It marks a place only if Python cannot read it, or if it has an undefined name such as `none`.
  - The editor completes the first argument of `book.line` with the headings, and the key of `book.labels` with the labels.
  - A measurement can be compared with a length, for example `line.left > cm(6)`.
- **Reason:** An author knows the pages and the words of the book, but not the points in the output of pytest. The failures of the first tests had text such as `assert 81.86614173228347 > (60 * 2.834645669291339)`.
- **Not in this version:** Values for the lines of helper functions. A sentence for a syntax error that comes from Typst syntax, in the tests panel.
- **Other options:** A form that writes the tests. The project owner did not want this. Persons can know some Python. A change in pytest itself. The plugin functions of pytest are sufficient.

## D496. The project tasks show the open tickets

- **Status:** Accepted, 2026-12-30. **Origin:** Default. This adds to the decision on assigned tickets in **Your tasks**.
- **Decision:** In a project on the server, the list **Project tasks** has the open tickets of the project between the open and the done tasks. A row has the columns of a task, and the file is in the place of the date. A click opens the ticket in its file, and the check box resolves it. The board and the calendar show only tasks.
- **Reason:** A ticket is work for a person, and persons look for it in the list of tasks. The project owner did not find an assigned ticket there.
- **Other options:** One object for tasks and tickets. A ticket belongs to a place in a file, and a task does not.

## D497. The server gets a release first, and macOS last

- **Status:** Accepted, 2026-12-30. **Origin:** Project owner (the order). Default (the details).
- **Decision:**
  - The server has its own workflow. The release workflow puts the new version on the Fly server as soon as the server is ready.
  - The GitHub release becomes public after that, with the packages for Windows and Linux.
  - The packages for macOS go into the release when they are ready. If they fail, the release stays.
  - Until then, the download page has links to the packages for macOS of the release before. The update check of the application and the Homebrew tap ignore a release without packages for macOS.
- **Reason:** The server got a new version only after all packages. The build for a Mac with an Intel processor needs 50 minutes, and GitHub frequently has no free Mac. The application of a new release then met a server without the new functions.
- **Other options:** A release without packages for a Mac with an Intel processor. These persons then get no new version. A server that gets each commit of `main`. The server of a team then has functions that no release has.

## D498. The price of one copy, and the first permission to ask for

- **Status:** Accepted, 2026-12-30. **Origin:** Project owner (the price, only for administrators, with a request). Default (the details).
- **Decision:**
  - The Publish workspace shows the print cost of one copy at Amazon KDP, IngramSpark, and Lulu, from the pages of the last typesetting.
  - The rates are a part of the application, in the crate `presswork-price`, with the day of the last check. The interface shows that day. No request goes to a printer, so no printer gets data about a book.
  - The size is the size that most pages have. The manifest keeps the binding, the ink, and the currency.
  - On this computer, each person sees the price of a local project. In a project on a server, only administrators see it.
  - A member can ask for the price of one project, with a reason. All administrators of the organization get the request in the inbox. The first answer counts: for a day, for a week, or no.
  - The list of activities keeps each request and each answer.
  - A server gives these notifications only to an application that knows them (version 13 of the live protocol).
- **Reason:** The cost of a copy changes with each page, so a publisher wants to see it during the work and not after it. A person looks at a number again and again, so a permission for one time has no clear end. A day or a week has one. D465 needs the same requests for all other permissions.
- **Not in this version:** The list price and the earnings from it, other printers, special paper, a cost for the cover finish, and prices for a large print run.
- **Other options:** The calculator of each printer through its web service. Lulu and IngramSpark need an account for that, and each printer then learns about each book. A price that the server calculates and keeps from members. The application of a member has the pages of the book and the public rates, so this member can calculate the price without Presswork.

## D499. More levels of color between the areas and in the text

- **Status:** Accepted, 2026-12-30. This changes D275 and adds to D469. **Origin:** Project owner (the goal: dark Adwaita was too white, and all areas looked the same). Default (the details).
- **Decision:**
  - The panels next to the text have a color of their own. In all schemes except High contrast, this color is between the page and the window, or it is lighter than the two.
  - In dark Adwaita, the window is the darkest level, then come the page, the panels, and the fields and dialogs. Usual text is #DEDEE2 and not white. Labels, times, and notes are clearly darker than it.
  - A heading in the source has a color of its own. In High contrast, it stays white or black, and only the bold type shows it.
  - The icon of a file has a color for the kind of the file: Typst, Python, data, and pictures. The colors come from the source text, because the status colors are only for a status.
  - The tests examine the contrast of all text on the panels too: 4.5:1 or more, and 7:1 in High contrast.
- **Reason:** White text on each line gives nothing more weight than the rest, so a person has to read to find a thing. If the text, the panels, and the window have nearly the same grey, the edges between them disappear. With different levels, the eye finds the text first and the panels second.
- **Not in this version:** The accent color of the GNOME settings, and colors that a person can set.
- **Other options:** The exact colors of the Adwaita theme of GNOME. Its applications have few areas on the screen at the same time, so they need fewer levels. Lines between the areas in place of different levels. D275 does not permit a line between two islands.

## D500. Home shows how each book stands, the work of the person, and the news

- **Status:** Accepted, 2026-12-30. This changes D214 and D304. **Origin:** Project owner (an overview of the status, and the news of Presswork, both on Home and with a good design). Default (the details).
- **Decision:**
  - A wide window has two columns. The projects are on the left. **For you** and **New in Presswork** are on the right. A narrow window has one column with the projects first.
  - The row of a server project shows who changed the book last and when, its stage, the finished tasks, the open tickets, and the next date. The next date is the first date of an open task or the date of the stage. Only a late date has the color of a warning.
  - The server gives all of this for all books of the person in one answer, `GET /api/v1/book-status`. The app sends its date with the request, because a task is late from midnight at the place of the person.
  - **For you** has the unread messages, then the tasks and tickets that belong to the person. It always has the height of five rows. The rows of the projects keep their height too. So nothing moves when the data comes.
  - The news of all versions are in `crates/presswork/news`, one file for each language. The app and the front page of the website show the same file. The release train stops if a new version has no news.
  - With an older server, the row shows the number of documents, as before.
- **Reason:** A person who starts Presswork asks two questions: what must I do, and where does each book stand. Before, the answers were in the Plan workspace, one project at a time. The news show new functions to a person who does not read a list of changes.
- **Not in this version:** The activity of a team as a list, and an overview for local projects, which have no tasks.
- **Other options:** A page of its own for the overview. Then a person has to go there first. Charts of the finished work. With a small number of tasks for each book, a number shows the same in less space. A window with the news after an update. It stops the person at the wrong moment.

## D501. Each action has a time limit

- **Status:** Accepted, 2026-12-30. This adds to D272. **Origin:** Project owner (each action has a performance standard). Default (the limits and the measurement).
- **Decision:**
  - An action that follows the hand ends within 16 ms, one frame at 60 frames in a second. Each other action shows its result within 100 ms. Longer work, such as a compilation or an answer of the server, runs in the background, and the window shows that it runs.
  - `App::update` measures each action. An action without an entry in `pace.rs` has the limit of one frame. An entry needs a reason.
  - The CI job "Performance" fails if an action is over its limit. It uses all tests of the app, and a test with a book of 300 pages.
  - An action over its limit writes one line to the log of the person, without a text of the book. The same action writes again only when it takes two times as long.
- **Reason:** D272 has limits only for the long work. Slow keystrokes and slow pane edges came into a release, and a person found them, not a test. A limit that needs no entry is there for each new action too.
- **Not in this version:** The time that the graphics card needs for a frame, and the start of the window. The computers of the CI have no graphics card.
- **Other options:** A limit only for a list of important actions. The list is never complete, and the slow actions were not on such a list. A test for each action by hand. There are more than 300 actions.

## D502. Many persons in one file

- **Status:** Accepted, 2026-12-30. This adds to D123 and D221. **Origin:** Project owner (20 persons edit a book at the same time without a fault). Default (the details).
- **Decision:**
  - A remote update becomes a change set from the event that Loro sends during the import. Presswork compares two versions of the document only when Loro sends more than one event for one update.
  - A cursor can be at a letter that a person deleted. Presswork keeps the place of such a cursor, and a cursor at a letter near it, until the text changes again.
  - The undo history keeps the remote changes in layers. It moves an old step only when the person goes back to it.
  - With more than three other persons, the status bar has one button with a list of all persons.
  - A short number at the end of a name stays complete in the initials. "Reader 17" becomes "R17".
  - A test connects 20 persons to a server. They write in the same files at the same time, some of them with a bad connection. At the end, all persons have the same text, and each word is there one time.
- **Reason:** With 20 persons, about 100 updates arrive in a second. In a real chapter with 2,600 updates, one import took 16 ms, because the comparison read the history again. The event of Loro has the same content, and the import takes less than 0.1 ms. The names of 19 persons also pushed all other data out of the status bar.
- **Other options:** One comparison for many updates together. This hides the cost, but a long history makes each comparison slower. A smaller picture for each person without a list. The initials of two persons can be equal.

## D503. Home has the work at the top and the books below it

- **Status:** Accepted, 2026-12-30. This changes D500 and D304. **Origin:** Project owner (a better arrangement of Home, and this one of three drafts). Default (the details).
- **Decision:**
  - The first line has the search field on the left and the buttons on the right.
  - Below it, **For you** and the news stand side by side, with the same height of five rows. Each row of **For you** is one line: the work, its book, and its date. Without a server, the news is at the right of the projects.
  - The projects have the full width. The books of the server come before the projects of the computer. The last change of a book has a column of its own.
  - The card of the news shows only the titles. A click opens a dialog with the full text and with the older versions.
  - Presswork keeps the number of books of each organization in `book-rows.json`. So the list has its final height while it loads, and the projects of the computer do not move.
  - The **X** button shows only for a project whose folder is not there. For each other project, the command is in the menu of the row.
  - In a narrow window, the cards are above and below the projects, and the last change is below the name of the book.
- **Reason:** In the arrangement of D500, the right column had all of the text and was longer than the window, and the left column was empty below a short list. The work of the person was in a corner. Now the page starts with the work, and four books, four projects, and the news fit in a window of 1,280 by 800 without a scroll.
- **Other options:** The books on the left and the two cards on the right. With one or two books, the space below them stays empty. One column with the news at the end. The title of a task and its date are then far apart, and a long list of books moves the news out of the window.

## D504. Dates and times have the form of the country

- **Status:** Accepted, 2026-12-30. This changes D485, where the form of a date depended only on the language. **Origin:** Project owner (dates follow the locale, because "30 December" is not the form in the United States). Default (the details).
- **Decision:**
  - The country comes from the formats in the settings of the system, and not from the language. On Linux, this is `LC_ALL`, `LC_TIME`, or `LANG`. On Windows, it is the regional format. On macOS, it is in the tag of the language. If the system names no country, English has the form of the United States, and Spanish has the form of Spain.
  - The country sets the order of the day and the month in English, the clock with 12 or 24 hours, the first day of the week in the calendar, and the form of a date in a field.
  - A field for a date shows the form of the country, for example `MM/DD/YYYY`. A person can also type a year with two digits, a period or a hyphen between the parts, and `2026-12-24`. If the text is not a date in the order of the country, the field does not guess a different order.
  - The rules of each country are from Unicode CLDR 49.1.
  - The page of a proof for a person without Presswork uses the country that the browser sends.
  - Files keep the form `2026-12-24`, for example `presswork.toml` and `library.yml`. The names of files, the Logs panel, and the emails of the server keep it too, because more than one person or program reads them.
  - The website and the news in English have the form of the United States.
- **Reason:** The language of the interface was American English, but its dates had the British form.
- **Not in this version:** A setting for the form of dates in Presswork, and the separate setting for 12 or 24 hours of a desktop, for example of GNOME. Numbers and measures still depend only on the language.
- **Other options:** The ICU data. It has all of the rules, but it adds some megabytes to the program for four small lists. A setting in Presswork. Most systems already have one.

## D505. Claude lifts a table out of a book

- **Status:** Accepted, 2026-12-30. This is the first part of D67 to D71. It changes D55 for tables, and it changes D72. **Origin:** Project owner (the function, access for selected persons, low costs, "Haiku first, Opus on a click"). Default (the details).
- **Decision:**
  - A person draws a frame around a table in the PDF reader. Claude reads the picture, and Presswork shows the original and the typeset table side by side. **Insert** puts the table into the document.
  - Claude Haiku 5.5 reads each table. If the result has faults, a person can correct them or select **Read again with Opus** for Claude Opus 5.6. Presswork never starts the second request itself. The settings of the server can name other models.
  - Claude gives the content of the table in a fixed form, and Presswork writes the Typst code. So each table has correct code, and an answer needs few tokens.
  - Presswork compares each cell with the words of the page on the computer of the person, without costs. It marks a cell if the page does not have its text or has it in a different place, and it lists the words that the table does not have.
  - The key is only on the server, and it comes only from an environment variable. The server has no request to read it.
  - An administrator sets a limit for each month and selects the persons. The first limit is zero, so Claude is off. An administrator of the organization can always use Claude. Other persons can ask for the permission, as for the price (D498).
  - The server reserves the highest possible cost before each request, and records the real cost after it. So requests at the same time cannot go above the limit.
  - The request has the picture and the text of the area, and no names. The desktop shows the picture before it goes out.
- **Reason:** The project owner has a small budget for each month and needs correct tables. A token of the strong model costs 40 times more. A small model can read a wrong number, and a person does not see it easily. The comparison with the page finds such a number.
- **Not in this version:** A table on two or more pages, vertical lines, charts, and equations. The general AI policy, the removal of personal data, and local models of D68 and D71.
- **Other options:** The strong model for each table. An automatic second request if a cell is in doubt. In a scan with weak recognized text, that is most tables, so the costs are not predictable. A table only from the positions of the text. It fails for merged cells and for most scans.

## D506. Scoop installs Presswork from a manifest on the website

- **Status:** Accepted, 2026-12-31. **Origin:** Project owner (a package for Scoop). Default (the details).
- **Decision:**
  - The website has a manifest for Scoop. One command installs Presswork from its address, and `scoop update presswork` installs a new release from the same address.
  - The Pages workflow writes the manifest again after each release. As for the repositories, it has the prereleases only before 1.0.0.
  - Scoop installs the ZIP file for one person, without the permission of an administrator. The manifest adds the same entries as the MSI file: the Start menu, the **Open with** list, the context menu of folders, and the `presswork://` links. The removal takes them away.
- **Reason:** A new release needs no change in a second repository and no key for it. The person needs one command and no Git, because only a bucket needs Git.
- **Not in this version:** `typst-pw`, because there is no build of it for Windows yet. The official buckets of Scoop, and `scoop search`, which finds only programs in a bucket.
- **Other options:** A bucket in a repository of its own, as for Homebrew. It needs two commands and a workflow that copies each release. A bucket in the repository of Presswork. Scoop then clones the complete repository.

## D507. The programs for Windows contain the C library

- **Status:** Accepted, 2026-12-31. **Origin:** Default.
- **Decision:** The programs for Windows contain the C library of Visual C++. The file `.cargo/config.toml` sets this for each build. The check of the MSI file fails if `presswork.exe` needs `VCRUNTIME140.dll`.
- **Reason:** A new Windows does not have this library. The builds before did not contain it, so Presswork could not start on such a computer. The computers of GitHub have Visual C++, so no check found the fault.
- **Other options:** The redistributable package of Microsoft in the MSI file. It needs the permission of an administrator, and the ZIP file and Scoop do not have it.

## D508. Buttons next to each other have one height

- **Status:** Accepted, 2026-12-31. This adds to D388. **Origin:** Project owner (the sizes of **Edit** and **Export** do not match). Default (the details).
- **Decision:**
  - A button with a frame has one of two heights: 28 pixels for the main actions, and 24 pixels in lists and panels. `widget::dialog_button()` and `widget::small_button()` set them.
  - All buttons of one row have the same height. Only the color shows the primary action.
  - A button next to a field has the height of the field.
  - A test measures the buttons of all screens. It fails if two neighbors do not have the same height.
- **Reason:** More than 20 buttons set their own space around the text. As a result, the buttons had four heights from 20 to 28 pixels, and **Export** was 4 pixels higher than **Edit** next to it.
- **Not in this version:** The icons without a frame in the bars and the headers. Nobody can see their height.

## D509. An archive for projects and packages, and one year to restore a deleted item

- **Status:** Accepted, 2026-12-31. This adds to D488. **Origin:** Project owner (archive or delete projects, templates, and packages, and restore a deleted item for one year). Default (the details).
- **Decision:**
  - A project and each version of a package are active, archived, or deleted. Only administrators change this state, and the activity list records each change.
  - An archived item leaves the lists, together with its tasks and tickets. It continues to work for a person who has it open and for a document that imports it.
  - A deleted item does not exist for a request, also not for an administrator. The server keeps it for one year. A job that starts with the server, and then each day, deletes the older items and their files.
  - The number of a deleted version stays used after that year, because a different package with the same number would change old documents.
  - The table of the projects is `all_projects`. The view `projects` does not contain the deleted projects, and all other queries use the view. A new query cannot show a deleted project by mistake.
  - The dialog **Archive** of an organization shows who archived each item and when, and for a deleted item the person and the last day. The question before a deletion does not ask for the name of the item, because a person can undo the deletion.
  - A folder on the computer goes to the trash of the system.
- **Reason:** The lists of a press grow with each book. Before this decision, a project on a server could not leave the list, and the deletion of a version was final.
- **Not in this version:** The dialog does not open an archived project. An administrator restores the project first. The changes that a person made without a connection to a deleted project stay on the computer of that person.
- **Other options:** A deletion that is final after a person types the name. A wrong deletion would then cost a book. A shorter time, such as 30 days. A press can find such an error only at the next edition.

## D510. A team changes a package on its server in a draft

- **Status:** Accepted, 2026-12-31. This adds to D488 and D509. **Origin:** Project owner (edit a template or package of the server in Presswork, as a draft that a person publishes). Default (the details).
- **Decision:**
  - The next version of a package is a draft. A draft is a project of the server with the files of the last version, so all functions of a project work in it: live changes, comments, history, and the archive.
  - A package has one draft. An administrator starts and publishes it. Each member of the organization can change it.
  - The new draft has the next free number in `typst.toml` and in the imports of its own examples. A number that a deleted version had stays used.
  - A project needs a document to show. The draft uses the template of the package, then `example.typ`, then a document in `examples`. If the package has none of them, the draft gets a new `example.typ`, which `exclude` keeps out of the package.
  - **Publish** writes the number into the files, and sends only the files of the project. The server records which version the draft became.
  - A person can see a draft in a book. The engine then takes the files of the draft for each import of the package, whatever version the book imports. The files of the book do not change. Exports and proof links stop until the person goes back to the published version.
  - No book changes to a new version by itself. The book shows one notice for each new version, with a button that changes all its imports.
  - Drafts are not in the lists of the books, on the Home tab and in the calendar. The Packages tab opens them.
- **Reason:** Before this decision, an administrator changed a package in a folder on one computer. No other person saw the work, and no person saw the change in a real book before the publication. A finished book must not change when the template changes.
- **Not in this version:** A new package that starts on the server. The files that `exclude` kept out of the last version are not in the draft, because the server never got them. A person cannot have two drafts of one package, for example for the versions 1 and 2.
- **Other options:** A change that goes at once into each book. One error would then break the pages of all persons, and an old edition could change. A copy of the package on the computer of one person. Two persons then cannot work on it together.

## D511. Patches for winit

- **Status:** Accepted, 2026-12-31. This adds to D447. **Origin:** Project owner (Presswork is not good on a Mac). Default (the details).
- **Decision:**
  - The patches for winit, the library that opens the windows, are in `third-party/winit`. They have the same structure and the same script as the patches for iced.
  - All of them change only the behavior on macOS. The README of the folder lists them.
  - CI runs the tests of winit on macOS when a patch changes.
- **Reason:** winit 0.30 does not send the files and links of the Finder to an application, and its windows do not answer the commands of an Edit menu. An application can correct this only with unsafe code for the system, and the crates of Presswork contain none.
- **Other options:** The prerelease of winit 0.31. iced does not support it.

## D512. The menu bar of macOS

- **Status:** Accepted, 2026-12-31. This adds to D118, and it changes the sentence of D120 about Cmd+Q. **Origin:** Project owner (Presswork is not good on a Mac). Default (the details).
- **Decision:**
  - On macOS, Presswork has the menus Presswork, File, Edit, Format, Book, View, Window, and Help in the menu bar. The library `muda` makes them. `menu_bar.rs` lists the commands, which are the same as in the Presswork menu and in Search everywhere.
  - The menus belong to the window with the focus. A command that cannot operate now is gray. While a dialog is open, only Settings, the size of the interface, and Quit operate.
  - If a person pushes the keys of a command, the window gets the keys as before. So Cmd+F finds words in the text, or in the source that has the focus.
  - Cmd+Q and **Quit Presswork** ask about changes that are not saved, as on the other systems.
  - Cmd+W closes the file if the project has more open files. If not, it closes the window.
  - The Presswork menu in the window stays, because the guide describes one place for all systems.
- **Reason:** A person who uses a Mac looks for each command in the menu bar. Before this decision, it had only the menu that winit makes, with the name of the program in lowercase letters. Copy and paste did not operate in the file dialogs, because they use the keys of the Edit menu.
- **Not in this version:** **Quit** in the menu of the Dock, and a logout, close Presswork at once. The text comes back when the person opens the project again.
- **Other options:** A menu bar in place of the Presswork menu. The window would then not show the connection to the server in the same place on all systems.

## D513. Files, folders, and links that open Presswork on macOS

- **Status:** Accepted, 2026-12-31. This adds to D219 and D220. **Origin:** Project owner (Presswork is not good on a Mac). Default (the details).
- **Decision:**
  - The Finder opens a `.typ` file in Presswork. For a folder and for a `.toml` file, Presswork is in the list **Open With**.
  - A link that starts with `presswork://` opens Presswork, as on Windows and Linux.
  - The file or the link takes the same way as a second start (D219).
  - The app names English and Spanish as its languages. The file dialogs of the system then have the language of the person.
- **Reason:** An invite link did nothing on a Mac, and a person had to copy the address and the token by hand.

## D514. The window of the DMG file

- **Status:** Accepted, 2026-12-31. This adds to D220. **Origin:** Project owner (Presswork is not good on a Mac). Default (the details).
- **Decision:**
  - The window that opens for the DMG file has the app on the left, the **Applications** folder on the right, and an arrow between them. It has no text.
  - The Finder reads this layout from the file `.DS_Store`. `packaging/macos/layout.dsstore` is this file, and `package-macos.sh` copies it. `dmgbuild` made it one time on a Mac.
  - `draw-background.py` draws the arrow, with one picture for usual screens and one for Retina screens. The background is light in the dark mode too, because the Finder then writes the names in black.
- **Reason:** The window was large and empty, with **Applications** to the left of the app. It did not show what to do.
- **Other options:** `dmgbuild` in each build. A build then needs one more program for a result that does not change.

## D515. The Mac touchpad, the Control key, and the dark mode

- **Status:** Accepted, 2026-12-31. This adds to D423, D461, and D511. **Origin:** Project owner (Presswork is not good on a Mac). Default (the details).
- **Decision:**
  - On macOS, a click with the Control key is a right-click. The widget `wheel` changes the event before all other widgets get it.
  - The wheel with Ctrl (Cmd on macOS) changes the size of the pages in the preview and in the PDF reader. One step is about 10%. The limits are 25% and 400%, as for the buttons.
  - A pinch on the touchpad of a Mac does the same. A patch of iced sends it as the wheel with the Cmd key, as browsers do.
  - Presswork follows a change of the system between light and dark while it runs. A patch of winit reports this change on macOS. Windows and Linux already did this.
- **Reason:** Each of them is usual on a Mac, and Presswork ignored them. Without the Control key, a person with a mouse of one button had no right-click menus.
- **Other options:** A new event for the pinch in iced. All widgets then need code for it, and the wheel with Ctrl is still necessary for a mouse.

## D516. What the Mac app declares about folders and graphics

- **Status:** Accepted, 2026-12-31. This adds to D220 and D513. **Origin:** Project owner (Presswork is not good on a Mac). Default (the details).
- **Decision:**
  - macOS asks a person before Presswork can use the desktop, the folders **Documents** and **Downloads**, a network drive, or an external drive. `Info.plist` has a sentence for these questions, and `es.lproj/InfoPlist.strings` has it in Spanish.
  - `Info.plist` sets `WGPU_POWER_PREF` to `low`. On a MacBook with two graphics processors, Presswork then uses the one that needs less power.
- **Reason:** Without the sentence, the question does not say why Presswork needs the folder. iced asks for the faster processor, and Presswork does not need it to draw text and pages.
- **Not in this version:** The same choice for laptops with Windows or Linux. No such computer was available for a test.
- **Other options:** A setting for the graphics processor. Most persons do not know which one to select.

## D517. Windows on macOS after the first tries on a Mac

- **Status:** Accepted, 2026-12-31. This adds to D511 and D512. **Origin:** Project owner (Presswork is not good on a Mac). Default (the details).
- **Decision:**
  - Cmd+W closes the window **About Presswork** when that window is in front. Before, it closed the window of the project behind it.
  - A new window is 24 pixels to the right of the window in front and 24 pixels below it. On a small screen without space below, it is only to the right.
  - After focus mode, the window goes back to its size and its place. macOS remembers only a place that a person made with the pointer, and not one that Presswork set.
  - The last command of the first menu is **Quit Presswork**, as in other apps for the Mac.
- **Reason:** Each fault showed in pictures of Presswork on a Mac at GitHub. The tests of the code did not find them, because the windows of the system are not part of the tests.
- **Not in this version:** Presswork ends when its last window closes. Many Mac apps continue without a window, but then each command of the menu bar needs a new window first.
- **Other options:** No menu command for Cmd+W, so that AppKit closes the window in front. Cmd+W could then not close only the open file.

## D518. The place of a window at the start and of a second window

- **Status:** Accepted, 2026-12-31. This adds to D317 and D517. **Origin:** Project owner (Presswork is not good on a Mac). Default (the details).
- **Decision:**
  - Presswork selects the place of its first window when the splash screen ends.
  - Only the first window opens in the middle of the screen. For each later window without a kept place, the system selects the place. Windows and macOS put it beside the window before it.
- **Reason:** If a person opens a project from the Finder, macOS sends the folder to Presswork while the splash screen shows. The window then ignored the kept place of the project. In the middle of the screen, a second window of the same size covers the first one, and a person sees no change after **New window**.
- **Other options:** Move the window after it opens. The person then sees a jump. Put a second window beside the first one in Presswork itself. On Wayland, an app cannot do this, and each other system already has its own order.

## D519. The top bar on macOS

- **Status:** Accepted, 2026-12-31. This changes D117 (the height and the traffic lights) and D512 (the menu in the window). **Origin:** Project owner.
- **Decision:**
  - On macOS, the top bar does not contain the Presswork menu. The menu bar at the top of the screen has its commands, and the top bar starts with the tabs.
  - All items of the top bar are at its vertical center on each system. The bar is 38 pixels high.
  - The traffic lights go to the same center. A patch for winit moves them, and it moves them again after AppKit puts them back. This occurs after a change between light and dark, and after full screen. Their distance from the left edge is 12 points, as in the windows of Apple with a toolbar.
  - The traffic lights keep their size when the interface scale changes. The bar does not. So Presswork moves them after each change of the scale, and the tabs always start at the same distance from them.
- **Reason:** A Mac shows the menus of an app at one place. A second menu with the same commands takes space and makes a person search in two places. The traffic lights were 2 pixels above the tabs on macOS 15, and the tabs were 3 pixels above the center of the bar.
- **Other options:** An empty toolbar of AppKit, which makes the title bar higher. The title bar is then 40 pixels high on macOS 26 at each interface scale, and the toolbar covers the top of the window in full screen.

## D520. The first part of the roles: switches, hidden projects, and live changes

- **Status:** Accepted, 2027-01-01. This adds to D465 and D471. **Origin:** Project owner (the roles and the hidden projects). Default (the details).
- **Decision:**
  - Each organization starts with three roles. *Editor* edits the text, uses the library and the chat, and sees all projects. *Reviewer* is the same without the edits. *Freelancer* edits the text and uses the chat, but sees only the assigned projects.
  - *Editor* is the standard role. Each person who was a member before this version has it, so nothing changes for a team that does not use roles. An administrator can change the switches of a standard role, but cannot delete it.
  - The switches of this part are: edit the text, use the library, use the chat, see all projects, see the price, and use Claude. The switches for the files, the exports, and the sources of packages come with the part that makes them work.
  - Only administrators assign projects. D471 also names the manager of a project, which Presswork does not have yet.
  - The database keeps the rules in views, and each list and each request reads these views. So a list cannot show a project that a request refuses.
  - For a person with assigned projects, the public channels of the chat do not show, because their names and messages can name other books. Direct conversations and private channels with this person show.
  - After a change, the server examines the rights of each open connection of the person again. The connection leaves the texts and channels that the person lost. Messages that waited for the person are not sent.
  - A client before live protocol 15 does not know this message. The server closes its connection, and the client connects again with the new rights.
  - A role stays while a member or an open invite has it. Otherwise, the person would get the standard role, which can permit more.
  - A change of a role names only the switches that change. An older version of Presswork then does not remove a switch that it does not know.
- **Reason:** More than 100 requests name a project or show a list, and one request without the check shows a confidential title. A test sends each request of the interface description that names a project, as a person who must not see it. A new request is part of this test without more work.
- **Not in this version:** A different standard role. More than one role for a person. Roles for teams in an organization.
- **Other options:** A check in each request without the views. Each new list then needs the same condition again, and a test finds a missing one only for the lists that it knows.

## D521. One design language, with one form for all dialogs

- **Status:** Accepted, 2027-01-01. This adds to D275, D388, D402, D435, and D508. **Origin:** Project owner (the interface is good in many places, but it still looks like parts that do not belong together). Default (the details).
- **Decision:**
  - The new page [Design language](design-language.md) has the principles, the tokens, the parts, and the rules for the look of Presswork. It is the place for each new rule of this kind.
  - All dialogs use `presswork_ui::dialog::Dialog`. It has four widths: 420, 560, 720, and 960 pixels. The distances, the title, and the order of the buttons are the same in all of them.
  - Only the button for the purpose of a dialog has the accent color or the danger color. **Close** and **Cancel** are neutral.
  - All forms in dialogs use `presswork_ui::form`. The label is at the left with one width. In a narrow dialog, it is above the field.
  - The functions `title()`, `group_title()`, `list_title()`, `note()`, and `problem()` are the levels of text. A control is 28 pixels high in a dialog or a page, and 24 pixels high in a panel or a list.
  - A hint keeps its height while a problem shows in its place. In Spanish, some hints have two lines and their problems have one, and the fields below moved.
- **Reason:** The dialogs of 19 files built their own frames, with ten widths, two distances to the edge, and labels of five widths. Each one was correct alone. Together they did not look like one program, and each new dialog copied a different one.
- **Not in this version:** The pages and the panels still set some sizes by hand. They change to the same parts in the next steps.
- **Other options:** Only a written guide, without shared parts. The dialogs then become different again with time.

## D522. Pages use their full width, and persons and books have a color

- **Status:** Accepted, 2027-01-01. This adds to D499 and D521, and it changes the sizes of D316. **Origin:** Project owner (the goal: some places are bland, and space and color can do more. The four changes below are approved). Default (the details).
- **Decision:**
  - Each person and each book has one of eight colors, and the color is the same on all screens. The color comes from the ID of the person or from the name of the book. A mark with the initials has the color.
  - The sidebar and the details of a page are on the gray of the panels, so a page has areas.
  - All pages use `presswork_ui::page::Page` with the full width, up to 1240 pixels, and with columns. Before, the content was a strip of 560 to 720 pixels in the middle.
  - The title of a page has 20 pixels in place of 18, and the title of a section has 16 in place of 15. The size of 24 pixels had no use, and it is gone.
  - The title of a page about one book is its mark and its name. The top bar already shows the workspace.
  - A test compares the words of each screen while its data loads with the same screen later. No words can move.
- **Reason:** A measurement of 46 pages showed the cause. The median page was 74 percent empty, and 0.32 percent of it had a color. The pages of the administration were 76 to 83 percent empty. After the change, the median page is 69 percent empty. The title of a section was only 2 pixels larger than the text, so all parts of a page had the same weight.
- **Not in this version:** A person cannot select a color. With more than eight persons, colors occur two times.
- **Other options:** A tint for the complete window, which the project owner refused before. A color for each workspace, which has no meaning for the reader. Pictures in place of initials, which the server would have to store.

## D523. One look for each message about a state, and one kind of board

- **Status:** Accepted, 2027-01-01. This adds to D521 and D522. It changes the cards of the board for books (D310). **Origin:** Project owner (the interface is not yet one design). Default (the details).
- **Decision:**
  - A message about a state is one line with a small icon and words. Only the icon has the color of the status. All views use `presswork_ui::status`. Before, each view made its own message, and most of them colored the full sentence.
  - The problem of a field, a late date, and a date that is today keep their color.
  - A task has a check box at the start of its row in all lists, also on **Home**. There, a circle that did nothing was in its place. The highlight of a row covers its check box.
  - The board for books operates as the board for tasks. Its cards show only facts. A drag changes the stage, and a click opens the details at the right.
  - The card with open details has the color of a selected row, on both boards.
  - A book has its colored mark in the archive and in the list for a preview too.
- **Reason:** Each view had its own form for the same thing. The export page alone had a green sentence, an orange sentence, a gray sentence, and a link, with four different starts. The board for books had three controls on each card, and the hint for the date did not fit.
- **Not in this version:** The boards do not operate with the keyboard. The commands are also in the details and in the menu of a right-click.
- **Other options:** A colored box around each message, which adds a frame to each page. Colored words with an icon, which keep the unrest.

## D524. One command makes the training videos

- **Status:** Default, 2027-01-01. This adds to D303, D332, and D403. **Origin:** Project owner (videos of 60 seconds that teach different tasks, and that change when Presswork changes, with thirteen topics, without music, and with captions only in English; then a fourteenth video about the text of a scan). Default (the details).
- **Decision:**
  - `bash film/training/make` makes each video from a script in `crates/presswork/src/training`. The recorder, the drawing tools, and the book are the ones of the film.
  - A script finds each control by its widget id or by the message of its words, and a caption takes the name of a control from the same message.
  - Each script is a test in the usual test run, without pictures. A change that breaks a video then shows in the pull request with that change.
  - The workflow `Training videos` runs after each release and adds one archive with all videos to the release. The workflow `Pages` puts the videos of the newest release that has them on the website, and shows each one on its page of the guide.
  - While the page shows a change, the camera and the size of the preview keep the words on it easy to read.
  - The time that the steps do not need goes in equal parts to the rests, so a video keeps its length when a step changes.
- **Reason:** A video that a person records is old after the next change of the interface. The repository does not grow, because the videos are only in the releases and on the website.
- **Not in this version:** The captions are only in English.
- **Other options:** The videos in the repository, which adds the size of all videos with each release. Links to the files of the release, but a browser downloads these files and does not play them.

## D525. Each book has a list for its next edition

- **Status:** Accepted, 2027-01-01. This adds to D464. **Origin:** Project owner (a list for each book, reprint or new edition, an errata sheet, and release 1.0). Default (the details).
- **Decision:**
  - The panel **Next edition** keeps the mistakes that a person finds after the book is printed. An entry has the correction, and it can have the page of the printed book and the words.
  - The list is the file `next-edition.toml` in the project folder. So it also operates for a book on one computer, without a connection, in the history, and in Git. On a server, it is a shared text as all files of the project. An edit changes only the lines of its entry, so two persons can change the list at the same time.
  - An entry keeps 40 characters before and after its words. Presswork finds the words again after an edit, and it finds their place if a person corrected them.
  - Each entry is for a reprint or for a new edition. A reprint keeps its pages, so only small corrections can go into it.
  - A ticket can move to the list, and then it is resolved. A comment of a reader on a proof can go into the list as a copy.
  - The list is not a problem for the checks before an export, because the mistakes are in the book that is already printed.
  - The errata sheet is a PDF file with the size of the book, or a text to copy.
- **Reason:** A mistake in a printed book had no place. Tickets are only for documents on a server, they need a place in the text, and each open ticket is a problem for an export. Before the next edition, a person must also see all mistakes in one list.
- **Not in this version:** Readers cannot send a mistake through a web page. A person who cannot change the text of a project cannot change the list, and that person can write a ticket.
- **Other options:** A mark on a ticket, which needs a server and a place in the text. One list for all books, which hides the book that a person works on. A table on the server, which does not operate for a book on one computer.

## D526. A wiki for each organization

- **Status:** Draft, 2027-01-01. This adds to D60, D224, D228, D281, D509, and D520. **Origin:** Project owner (team wikis, the numbers for links, and the order by title). Default (the other details).
- **Decision:**
  - Each organization on a server has one wiki. Its pages are in a tree. A page has a title and a text in Typst markup.
  - The wiki is the page **Wiki** in the workspace **Plan**, after **Books**. The model is the knowledge base of JetBrains YouTrack: the tree at the left, and the page at the right.
  - A page opens for reading. **Edit** or F4 starts the editor, and Escape or **Done** goes back. Typst draws the text for reading, in the colors of the interface and without the edges of paper.
  - The text of a page is a document of the live text engine. Live changes, cursors, the persons in the status bar, and the history of the edits are the same as for the texts of a book.
  - Words that a person writes without a connection stay after a close of Presswork. The live session writes the changes that have no answer from the server into the folder `unsent-texts`, and the next session sends them. This is also new for the texts of a book.
  - This document has an organization and no project. The table `wiki_pages` adds the title, the page above, and the person who deleted the page.
  - The pages are in the order of their titles, as the files are. A person drags a page to a different page, or uses **Move** in its menu. A page cannot go below itself.
  - The wiki has three actions in the permissions: read, write, and delete. Read and write need the switch **See all projects**, because a page can name each book. For all other persons, the wiki is not there.
  - An administrator, or the person who made a page, deletes it and restores it. All others get no command for it, and the server refuses it.
  - A page gets a number from the same sequence as tasks and tickets (D228), so `#12` links to a page in a page, the chat, a task, and a ticket. The link shows the title of today, for example `#12 House rules`.
  - A person types `#` and letters of the title, and selects the page in a list. Enter selects the first one. A number of a page in code or in a comment is not a link.
  - Below the text, **Mentioned in** shows the pages, tasks, tickets, and chat messages that refer to the page. The server leaves out each place that the reader cannot see. A selected ticket also shows the pages that refer to it.
  - Search everywhere finds a page by its title at once. The server finds it by its text, and these pages come last in the list, so nothing moves.
  - Only the page goes away. The pages below it show below the next page above. The database keeps their place, so after **Restore** the tree is the same as before. Thus the app has no question about them.
  - The deleted pages are in the **Archive** of the organization for one year (D509). The activity list of the administration shows each delete and each restore. After this year, the pages below go to the page above for good.
  - Live protocol 16 sends a message when the list of pages changes. An older server has no wiki, and the page says so. An older client does not get the message, and a number of a page does not exist for it.
- **Reason:**
  - A document without a project cannot show in a list, a number, a price, a board, or a search of projects, because each of these queries starts from a project. No query needs a new condition.
  - **Plan** already has the pages for the complete organization, and a person looks for a house rule while planning. **Research** depends on the switch for the library, and its two columns are full.
  - A number stays correct after a new title, and the chat, the tasks, and the tickets already know it. A page with a link by its title breaks with the first new title.
  - The server copies the words of a page when a search or a list of mentions needs them. A person who writes does not wait for this.
  - A wiki with a fixed order needs a place for each page and one more function to set it. Teams find a page by its title.
- **Not in this version:** Links to books, works of the library, and persons. **Mentioned in** for a task. Pictures in a page. Text that a person selects while reading. Rights for one page. Export of the wiki.
- **Other options:**
  - A hidden project for each organization. It needs no new table, but each list of projects then has to leave it out. One forgotten place shows it.
  - Own tables for the text. This is a second text engine.
  - A seventh workspace. The wiki is one page, and it does not need the full top bar.
  - A question before a delete about the pages below. A page of a different person could then go away with it.

## D527. A field waits before it shows a problem, and wide pages stay in the middle

- **Status:** Accepted, 2027-01-01. This adds to D435, D521, and D522. **Origin:** Project owner (the interface is not yet one design). Default (the details).
- **Decision:**
  - The problem of a field waits while the person types. It shows after one second without a key, after Enter, or when the person leaves the field. Then it stays until the value is correct. A value that is wrong when the form opens shows its problem at once.
  - Pages that are wider than the preview or the reader start with their middle in view. After a change of the size, the part in the middle stays in the middle.
  - The tabs of the editor become soft at the end where more of them continue.
  - A long title of a page has two lines, and the content starts below it. Before, the second line covered the content.
  - The form for a new channel in the chat opens with a **+** next to the title of the list. Before, it was always below the list.
  - The facts about a package are names with values, as for a work in the library.
- **Reason:** The training videos show each step slowly, and they showed these faults. A correct length, such as "2.5cm", was red from its first key to its last one. A larger page moved to the right, out of the view.
- **Other options:** A problem only after the person leaves the field, which is too late for a form with a preview. An arrow at the end of the tabs, which needs space and a click.

## D528. A notice stays above the tool windows, and a package has one list of facts

- **Status:** Accepted, 2027-01-01. This adds to D313, D499, and D527. **Origin:** Project owner (the interface is not yet one design). Default (the details).
- **Decision:**
  - The card of a notice is above the tool windows at the bottom. In a window without space above them, it is on top of them.
  - All tool windows at the bottom have the same height. Before, **Notifications** had the height of its text, and it became higher with each notice.
  - The result of the test with the Typst of Presswork is a fact about a package, next to its license and its versions. Only a package that does not work has a line with a symbol above the facts.
  - The repository of a package is a fact too. Its value is the address, and a click opens the page.
  - The list of Typesetting QA is gray, as all other lists next to a page.
  - The rules of the house style and the lines of a checklist get a red edge after a pause, as all other fields. Enter does not show the problem there, because it starts a new line.
  - The button to attach a file in the chat is a paper clip with a tooltip.
- **Reason:** The card covered **Send** in the chat. In Spanish, the button for the repository did not fit next to the two other buttons.
- **Other options:** The card at the top right, where it covers the buttons of the preview.

## D529. A text from a PDF file gets its paragraphs back

- **Status:** Accepted, 2027-01-01. This adds to D464 and D525. **Origin:** Project owner (the joined lines, a button after the paste, and release 1.0). Default (the details).
- **Decision:**
  - After a paste with the line breaks of a page, the editor shows the button **Join the lines** below the cursor. A click or Ctrl+. joins the lines of each paragraph. The button goes away with the next edit, when the cursor moves, or with Escape.
  - The text has the lines of a page if at least one third of its line breaks are in the middle of a sentence. Code, poems, lists, and addresses do not have such lines. The button does not show for a text that the person cut or copied in the book, and it shows only in Typst files.
  - A paragraph ends at an empty line, or at a line that had space for the next word. The length of a full line comes from the lines that end in the middle of a sentence.
  - A hyphen at the end of a line goes away if the dictionary has the full word. It stays if the two parts are words, if the next part starts with a capital letter or a digit, or if the text has the word with its hyphen in a different place. In all other cases, it goes away.
  - Signs of Typst in the text get a backslash, but not in a text that already has Typst code.
  - The PDF reader uses the same rules for the hyphens. Its paragraphs come from the place of each line on the page.
- **Reason:** A person had to delete each line break and each hyphen with the keyboard. The PDF reader put all selected paragraphs into one, and it changed "well-known" at a line end into "wellknown". In a test with 200 pages of a book, the rules found 299 of 363 paragraphs, and 11 more were wrong.
- **Not in this version:** A last line that is full does not show the end of its paragraph. The editor does not know where the text comes from, so it cannot use the indents of the page.
- **Other options:** A join without a question, which destroys a poem or an address sooner or later. A command in the menu only, which people do not find.

## D530. The recognized text of a scan shows next to the page

- **Status:** Accepted, 2027-01-01. This adds to D464 and D529. **Origin:** Project owner (the text next to the scan, the marks, the correction in place, and release 1.0). Default (the details).
- **Decision:**
  - The PDF reader has the tool **Recognized text**. It shows the text of the page with its lines, next to the page or below it. The page and the text show the same selected words.
  - A word is doubtful if it is not in the dictionaries and looks like a known mistake, for example "rn" for "m" or "1" for "l". Lost spaces, digits in a word, and signs such as `|` are doubtful too. Without a dictionary of the language, only the digits and the signs count, and the panel has a link to the list of dictionaries. Names get a mark only for the usual mistakes.
  - A correction has the page, the place in the recognized text, the recognized letters, and the new words. The scan and the recognized text stay as they are, so each correction can go away again. If the recognized letters at the place are different, for example after a new recognition, Presswork ignores the correction.
  - **Keep** is a correction with the same words. A word of a correction is then correct on all pages of the file.
  - For a library file, the server keeps the corrections and sends them to all members of the organization. They belong to the file, so a new file starts without them. The search uses the corrected text. Each person who can read the library can correct it.
  - For a file in the project folder, the corrections are in `scan-fixes.toml`. So they also operate without a server, in the history, and in Git.
- **Reason:** A wrong word of a scan got into the book without a sign, and the search did not find it. In ten scanned pages of usual quality, six words on each page have a mark. Some of them are mistakes, and the others are rare words. In two bad scans, the marks found 156 of 386 wrong words.
- **Not in this version:** Marks for a wrong word that is also a correct word. Corrections of the line order and the columns. A list of the corrections of a file.
- **Other options:** Marks only in the editor after the text is in the book. Then the library keeps its mistakes, and the next person corrects them again. A change of the PDF file, which changes the source and its checksum.

## D531. A message field grows, and lists have keys

- **Status:** Accepted, 2027-01-02. This changes D430. **Origin:** Default.
- **Decision:**
  - A ticket, a reply, a comment on a task, a chat message, and a reply to a mark in a PDF file have the same field. It has one line at first, and it grows with its text to six lines. Then its text scrolls. Enter sends the message, and Shift+Enter starts a new line. The button next to it stays at the last line.
  - Tab goes from a field to the lists and the buttons of its form in a panel and on a page too. Before, it did so only in a dialog.
  - Space, Enter, and the arrow keys open a list that has the focus. The arrow keys, Home, End, and the first letter of a name move in the open list, and Enter selects. Escape closes the list, and the choice stays as it was. A change of the choice needs Enter.
  - An item that comes into view after a click in a different place has a space of 16 pixels to the edge of its list.
- **Reason:** A comment of three lines showed only its last words, so its author could not read it before it went out. A person could not assign a ticket without a mouse. With the earlier rule of D430, each arrow key in **Assign to** would assign the ticket to the next person, and each of them would get a notification.
- **Not in this version:** Tab to the rows and the icons of a panel.
- **Other options:** Ctrl+Enter to send. The fields send with Enter since the first version, as most chat programs do. A change of the choice with each arrow key, as in the lists of Windows.

## D532. An organization keeps its ISBNs on the server

- **Status:** Accepted, 2027-01-02. This is the first part of the ISBN pool in D464. **Origin:** Default.
- **Decision:**
  - The server has one list with the International Standard Book Numbers (ISBN) of each organization. An administrator pastes the file of the ISBN agency, or types the first 8 to 11 digits for all numbers after them. The server refuses a list with a wrong check digit. An organization can have 10,000 numbers.
  - A number is free, or one book has it in one form: print or e-book. The list keeps the title, the person, and the date. It also keeps them when the project is deleted for good, because a number must never go to a second book.
  - A person who can edit a book takes the next free number for it. The database locks that number, so 20 books at the same time get 20 numbers, and two persons of one book get the same one. A book that took a number and did not use it gets this number again.
  - A request can also name a number, for a person who types it. The server then refuses a number that a different book has.
  - An administrator marks a free number for a book outside Presswork, removes a free number, and makes a number free after a mistake. The activity list shows each of these changes.
  - The page **ISBNs** of the administration shows the used numbers with the newest first, or the free ones. It loads 200 numbers at a time.
  - Only administrators see the list, because it contains the names of all projects. A member sees the numbers of a project that the member sees, and the count of the free numbers.
- **Reason:** A publisher buys ISBNs in groups and often keeps them in a spreadsheet. If two persons use the spreadsheet on the same day, two books can get one number, and shops then mix them up. The correction needs a new number, a new cover, and new data in each shop.
- **Not in this version:** A list without a server. A reservation with an end date. Numbers for audiobooks.
- **Other options:** A file in each project. It does not know the other books. A list on the server without a lock. Two requests in the same second would get one number.

## D533. A Python library for the cover of a book

- **Status:** Accepted, 2027-01-02. This decision adds covers to the list of D464. **Origin:** The project owner.
- **Decision:**
  - The Python package of Presswork has the module `presswork.cover`. A script of the project draws the cover with ReportLab, Pillow, and NumPy. The module supplies the parts that each cover needs.
  - `Sheet` calculates the back, the spine, the front, and the bleed from the trim and the count of pages. A `Printer` has the bleed, the safety distance, and the formula for the spine. The rules of Lulu are in the module.
  - `Face` sets a line with HarfBuzz and measures its ink. `Cover` draws the letters as outlines, so the file contains no font. It centers a line on its ink, sets a line down the spine, and breaks a paragraph into lines.
  - `Cover.barcode` draws the barcode of the International Standard Book Number (ISBN) at its nominal size, as a European Article Number (EAN) of 13 digits, and refuses a number with a wrong last digit.
  - `Cover.save` writes the trim box and the bleed box. Two runs of one script write the same bytes.
  - `check` examines the size of the sheet, the fonts, the resolution of each picture, the total ink, the barcode as a scanner reads it, and the letters inside the safety lines.
  - The command `python -m presswork.cover SCRIPT` runs a script with fixed dates in PyMuPDF, Pillow, and LittleCMS.
  - The group `cover` of the package names one version of each library. A project with a cover uses the same versions.
- **Reason:** A cover with a photograph or with drawn letters needs a program. Each such script contains the same calculation of the spine, the same barcode, and the same checks. An error in a copy of them costs a print run.
- **Not in this version:** The commands in Presswork that make the folder of a cover, build it, and record the result. The formulas for the spine of Amazon KDP and IngramSpark. Justified paragraphs.
- **Other options:** Typst for the letters and Python for the pictures. Effects on letters are then difficult, and a cover script that exists needs a new start. A drawing program. The cover then does not follow the count of pages, and a second build is not equal to the first.

## D534. The cover script in a project

- **Status:** Accepted, 2027-01-02. **Origin:** The project owner.
- **Decision:**
  - The folder `cover` of the project contains the source of a cover. The source is the script `cover.py`, its fonts with their licenses, and its pictures. The command **New cover with Python** writes a script that draws a complete cover from the facts of the book.
  - Before each build, Presswork writes the title, the author, the publisher, the ISBN, the page size, and the count of pages into `cover/book.json`. The script reads this file, so the spine follows the book.
  - A build runs the script in the sandbox of the Python tests (D462). The script can read the project and can write only into `cover/out`. It cannot use the network.
  - Before the first build of a script that Presswork did not write, Presswork asks if the person trusts the project, as for the tests.
  - The **Publish** workspace shows the part **Cover** if the project has a script. The part has the commands **Edit**, **Build**, and **Record**, and it shows each problem that the checks of the library found.
  - **Record** writes the checksum of each file for the printer, the count of pages, and the page size into `cover/record.toml`.
  - If a file, the count of pages, or the page size is different from the record, the part shows a warning, and the list **Before you publish** has a line for the cover.
  - In a project on a server, the other persons get the source and the built files.
- **Reason:** A cover is correct only for one count of pages. A record shows that the file for the printer is the approved one and that the book did not grow after the approval. The sandbox is necessary because a project can come from a different person.
- **Not in this version:** A picture of the cover in the Publish workspace. A build on the server. An export profile that includes the cover.
- **Other options:** A build before each export. A build can take minutes, and an approved cover then changes without a person who looks at it. Scripts outside the project. The cover then does not move with the book to a server or to a different computer.

## D535. The rules of Amazon KDP and IngramSpark for a cover script

- **Status:** Accepted, 2027-01-02. **Origin:** The project owner.
- **Decision:**
  - The module `presswork.cover` has the rules of three printers for a paperback cover. These are Lulu, Amazon Kindle Direct Publishing (KDP), and IngramSpark.
  - `amazon_kdp(paper)` multiplies the count of pages by the thickness of one page. The thickness is 0.002252 inch for white paper and for standard color, 0.0025 inch for cream paper, and 0.002347 inch for premium color. The bleed and the safety are 0.125 inch, and letters on the spine stay 0.0625 inch away from each fold.
  - `ingramspark(paper)` returns the width of the spine calculator of IngramSpark to 0.001 inch. White paper of 70 pounds and standard color of 70 pounds have 368 pages for each inch. Premium color and ultra premium color have 385 pages. For white paper of 50 pounds, standard color of 50 pounds, creme paper, and groundwood paper, the module contains widths from the calculator at steps of 10 pages.
  - For IngramSpark, the bleed is 0.125 inch and the safety is the recommended 0.25 inch. Letters on the spine stay 0.0625 inch away from each fold, and 0.03125 inch on a spine that is thinner than 0.35 inch.
  - Amazon KDP prints letters on the spine from 79 pages, and IngramSpark from 48 pages. For a thinner book, the new cover script leaves the spine empty, and the check reports letters on the spine as a problem.
  - A count of pages that IngramSpark does not print on the paper stops the script with a message.
  - The script of a new cover has the line `PRINTER = LULU`. The person changes this line for a different printer.
- **Reason:** A cover with a wrong spine or with letters on a thin spine comes back from the printer. IngramSpark does not publish a formula, and two of its papers do not grow by the same amount for each page. The widths of its calculator are the only correct source.
- **Not in this version:** Hardcovers. A list of printers in the Publish workspace. The papers of IngramSpark in the cover dialog of a Typst cover (D326).
- **Other options:** A width that the person types from the template of IngramSpark. The cover then does not follow the count of pages. One thickness for each paper of IngramSpark. The spine of a book with 300 pages on white paper of 50 pounds is then wrong by 0.01 inch or more.

## D536. The papers of IngramSpark in the cover dialog

- **Status:** Accepted, 2027-01-02. **Origin:** The project owner.
- **Decision:**
  - The list **Paper** of the cover dialog (D326) has the eight papers of IngramSpark for a paperback, after the papers of Amazon KDP and Lulu.
  - The cover file has a new value `paper`. If it names a paper of IngramSpark, the spine comes from the widths of D535, and Typst ignores the values `sheet` and `extra`. The dialog then hides the fields **Sheet thickness** and **Extra width**.
  - The cover file contains the widths, so each export calculates the spine from the current count of pages without Presswork.
  - A cover file of an older version gets the widths when a person selects a paper of IngramSpark. If a person changed the lines of the spine in that file, the dialog does not show these papers.
  - If IngramSpark does not print the count of pages on the paper, the dialog shows a message in place of the width.
  - A test compares the widths of the cover file with the widths of the module `presswork.cover.ingramspark`.
- **Reason:** One thickness for each sheet is wrong by a maximum of 0.6 mm for white paper of 50 pounds and for creme paper. A spine with that error can move the letters onto the fold.
- **Other options:** A thickness and an extra width for each paper that are near the calculator. The error is too large for two papers.

## D537. The ONIX file of a book

- **Status:** Accepted, 2027-01-02. **Origin:** The closed list of release 1.0 (D464).
- **Decision:**
  - The **Publish** workspace has a part **Data for shops** for each book with an ISBN. Its button **Export** writes a message in the format ONIX for Books 3.0, next to the main file. The name of the file is the ISBN and `.xml`.
  - The dialog **Book details…** has a group **For shops**. It has the subtitle, the persons with their roles, the subject codes of Thema and BISAC, and the prices of the printed book and of the e-book. Presswork writes them to the table `[publication]` of `presswork.toml`.
  - The title, the authors, and the language come from the document. The count of pages and the page size come from the typeset pages. Persons in the project file replace the authors of the document.
  - A book with an ISBN of the e-book gets a second product in the same message, and each product names the other one.
  - Without an ISBN, a title, a publisher, or a date of publication, Presswork writes no file and names each missing detail.
  - The command `presswork-cli build --shop-data` writes the same file after the export profiles.
  - The message is not an export profile. It does not typeset the book again, and it is not in the list of **Export all**.
- **Reason:** Distributors such as IngramSpark accept this format. All the data is in the project file and in the typeset pages, so a second form with the same fields is not necessary.
- **Not in this version:** The direct transmission to a distributor, cover images in the message, and sales rights for specified countries.
- **Other options:** A new format of the export profiles. A profile has a page range, a standard, and a resolution, and none of these applies to the message.

## D538. A free ISBN of the organization in the details of a book

- **Status:** Accepted, 2027-01-02. **Origin:** The closed list of release 1.0 (D464), as a completion of D532.
- **Decision:**
  - In a project of a server, each ISBN field of the dialog **Book details…** has the button **Take a number**. A book on this computer does not show the button.
  - A click asks the server for the next free number of the organization for this form of the book, and Presswork puts the number into the field.
  - The button is always in the dialog of a server project, so the fields do not move. It is available when the field is empty and the server answered.
  - If the organization does not have a free number, the dialog says so after the click.
  - The server keeps the number for the book from the moment of the click. **Save** writes the number to `presswork.toml`. If the person clicks **Cancel**, the subsequent click gets the same number again.
- **Reason:** The list of D532 prevents two books with one number only if each book takes its number from the list. A person who types the number from a different window can make an error.
- **Other options:** A pick list with all free numbers. The order of the numbers is not important to a person, and a list of hundreds of numbers is unnecessary text.

## D539. A large quantity in a message has the marks of the language

- **Status:** Accepted, 2027-01-02. **Origin:** Default, as a completion of D485. The Publish page showed "3965 problems in the layout".
- **Decision:**
  - `presswork-i18n` writes each whole number of 1,000 or more in a message with the mark of the language between the thousands, if the value has the name of a quantity. The names are in the list `QUANTITIES`, for example `count`, `pages`, `words`, and `files`.
  - The rule for the mark is the rule of `numbers::grouped`. English writes `3,965`. Spanish writes `3965` and `13 965`.
  - The number of a page, a line, a ticket, or a year is not a quantity, and it stays without a mark.
  - The code passes the number itself to the message. The message can then select its plural form.
- **Reason:** About 100 messages show a count. A rule in one place corrects all of them, and a new message cannot forget the mark.
- **Other options:** A text with marks from each caller. The message then cannot select "1 page" or "2 pages". A format function for all numbers. It puts a mark into the number of a ticket and into a year.
