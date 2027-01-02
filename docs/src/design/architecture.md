# Architecture

This chapter shows the parts of Presswork and how they connect.

## System context

```text
+-----------------------+   HTTP and WebSocket   +----------------------+
| Presswork desktop     | <--------------------> | Presswork server     |
| Windows, Linux, macOS |                        | Linux or container   |
+-----------+-----------+                        +-----+----------+-----+
            |                                          |          |
            v                                          v          v
  Local project folders                          PostgreSQL   Blob storage
  Local library and search index                 Search index, OCR jobs
  Typst toolchains and package cache             Web portal

External services:
  Typst Universe ........ Typst packages
  GitHub releases ....... Typst and Pandoc toolchains, Presswork updates
  veraPDF releases ...... PDF validation
  Eclipse Temurin ....... Java runtime for veraPDF and EPUBCheck
  Open Library, Crossref  Lookups by ISBN and DOI, after approval
  Anthropic API ......... AI functions, only if an administrator turns them on
  Local model servers ... AI functions inside the organization
  Email servers ......... Summary emails and the email bridge
  Calendar services ..... Two-way calendar sync
  OpenTelemetry ......... The trace and metrics system of the operator
```

The desktop application, the command-line tool, and the server are three programs. They use the same crates for the Typst engine, the domain model, the sync protocol, the search, and the API types.

## Layers

The code has four layers. A layer can use the layers below it. A layer cannot use the layers above it.

| Layer | Contents | Rules |
| --- | --- | --- |
| Applications | Desktop application, command-line tool, server | Connect the parts. Contain no business rules. |
| Adapters | File system, network, database, Typst engine, optical character recognition (OCR), search, widgets | Do the input and output. Implement the ports of the services. |
| Services | Toolchain manager, sync engine, workflow engine, routine engine, updater | Use ports (traits) for all input and output. |
| Domain | Text model, project model, the domain areas, API types | Pure code. No input and output. No async code. |

This structure gives fast tests. Most tests use the domain and service layers with fake adapters.

## Domain areas

The domain has one crate for each area. An area does not use the types of a different area. It refers to objects of other areas only through the links of the shared kernel. So each area stays small, and the areas connect in one consistent way. Refer to [Connections](connections.md).

| Area | Crate | Contents |
| --- | --- | --- |
| Kernel | `presswork-kernel` | Identifiers, links to objects, times, amounts of money, languages |
| Organizations | `presswork-org` | Users, organizations, teams, roles, permissions, devices |
| Content | `presswork-content` | Collections, publications, components, revisions, suggestions, content blocks, variants |
| Contacts | `presswork-contacts` | Contacts, contracts, deliverables |
| Tasks | `presswork-tasks` | Tasks, tickets, milestones, dependencies, checklists, workflows, routines, time entries |
| Library | `presswork-library` | Works, editions, files, page maps, standard editions, annotations, research notes, concordances |
| Language | `presswork-language` | Dictionaries, house style rules, the termbase, translation memory |
| Production | `presswork-production` | Export profiles, covers, identifiers, metadata, assets, clearances, print plans |
| Finance | `presswork-finance` | Budgets, cost items, rates |
| Chat | `presswork-chat` | Channels, direct messages, replies, comments, inbox, notifications |
| Intake | `presswork-intake` | Calls for papers, submissions, reviews |

## Crates

All crates are in the `crates` folder. Each crate has one purpose. This table shows the planned crates outside the domain areas. A crate comes into the repository with its first code.

| Crate | Layer | Purpose |
| --- | --- | --- |
| `presswork` | Application | The desktop application, with iced. |
| `presswork-cli` | Application | The command-line tool. |
| `presswork-server` | Application | The collaboration server and the web portal, with axum and PostgreSQL. |
| `presswork-ui` | Adapter | The design system: theme, design tokens, and shared widgets. |
| `presswork-i18n` | Adapter | The languages of the programs: loads the Fluent files, and writes dates, numbers, sizes, and lists in the form of each language. Dates and times also have the form of the country. |
| `presswork-log` | Adapter | Structured logs, the log store for the log panel, and the log files. |
| `presswork-editor` | Adapter | The text editor widget. |
| `presswork-preview` | Adapter | The page preview widget. |
| `presswork-typst` | Adapter | The embedded Typst engine: compilation, page images, export, and integrated development environment (IDE) functions. |
| `presswork-client` | Adapter | The HTTP and WebSocket client for the server API. |
| `presswork-ocr` | Adapter | The text of PDF pages. It has the text layer, and the `OcrEngine` trait with the ocrs and Tesseract engines. |
| `presswork-search` | Adapter | Full-text search with Tantivy. |
| `presswork-plugin` | Adapter | The WebAssembly plugin host, with wasmtime. |
| `presswork-ai` | Adapter | The requests to Claude, with the prompts, the models, and their prices. |
| `presswork-mcp` | Adapter | The desktop Model Context Protocol (MCP) server and the team MCP endpoint. |
| `presswork-lift` | Adapter | The lift from PDF. It cuts out the picture of a table, compares the table with the words of the page, and writes it as Typst code. |
| `presswork-toolchain` | Service | Installs and selects Typst, Pandoc, veraPDF, EPUBCheck, Java, and dictionaries. Controls packages, also the ones from Git repositories and from the server of a team, and fonts. |
| `presswork-sync` | Service | Connects the text model to Loro documents and sends updates. |
| `presswork-crypto` | Service | The keys and the encryption of encrypted projects. |
| `presswork-update` | Service | The updater of the desktop application. It checks digital signatures. |
| `presswork-git` | Adapter | Reads Git repositories with the `git` program of the person. It checks each address and starts no program of a repository. |
| `presswork-package` | Domain | Packs a Typst package into one archive, and unpacks it safely. It checks the manifest and the limits. It also makes the files of a draft with the next version number (D510). |
| `presswork-price` | Domain | Calculates the print cost of one copy from the public rates of Amazon KDP, IngramSpark, and Lulu. |
| `presswork-trade` | Domain | Checks an ISBN, makes the numbers of a publisher prefix, and writes the ONIX record of a book for shops. |
| `presswork-text` | Domain | Text buffer, positions, edits, selections, marks, and history. |
| `presswork-data` | Domain | Reads TOML and YAML with errors in them, for the colors, the checks, and the completion in the editor. |
| `presswork-project` | Domain | The project manifest and the project file tree. |
| `presswork-sandbox` | Adapter | Starts a program with access to only its own files, and without the network. |
| `presswork-python-text` | Domain | Reads Python with errors in it, for the colors, the folds, and the indentation in the editor. |
| `presswork-python-ide` | Service | Completion, hints, definitions, problems, and the format for Python files, with ty and Ruff. |
| `presswork-python` | Adapter | Runs the Python tests of a project with uv and pytest. It has the Python package that the tests and the cover scripts use, and the program that typesets their documents. |
| `presswork-api` | Domain | The request, response, and event types of the server API. |

## Data flow

### From a keystroke to the preview

1. The editor widget changes the text buffer with a transaction.
2. The application sends the edits to the Typst engine.
3. The engine updates its overlay for the file and starts a compilation on its worker thread. It reads each other file one time, and parses only the files that changed (D365).
4. The engine renders the changed pages to images.
5. The preview shows the new images. The diagnostics panel shows the new errors and warnings.

If you make more edits during a compilation, the engine does one more compilation after the current one. After an edit, a compilation continues from the page numbers and the headings of the earlier pages (D363).

### From a keystroke to the team

1. The sync engine applies the same transaction to the Loro document of the file.
2. The client sends the Loro update to the server through the WebSocket.
3. The server makes sure that the user has write permission. Then it stores the update.
4. The server sends the update to all other clients that have the document open.
5. Each client applies the update to its Loro document and to its text buffer.

## Threads and tasks

- The iced runtime runs the `update` and `view` functions on the main thread. These functions must return quickly.
- Long operations run in iced tasks on the Tokio runtime.
- The Typst engine compiles on one dedicated thread, because the Typst compiler is synchronous.
- The engine renders pages on a thread pool.
- The server runs Typst compilations in separate worker processes. So a slow document cannot stop the server.

## Errors

- Library crates make their error types with `thiserror`.
- The applications show errors to the user in Simplified Technical English (STE). Each message shows what occurred and what to do.
- Code outside of tests does not use `unwrap` or `expect`. Clippy finds these calls.

## Logs

- All crates write logs with `tracing`.
- The desktop application writes its logs to a file in its data folder.
- The server writes structured logs to the standard output.

## Interface text

- All interface text is in Fluent files (`.ftl`). The code contains no interface text.
- English is the source language. Spanish is the second language (D485). A test compares the messages and their variables in each language.
- Code does not put sentences, dates, numbers, or lists together. It uses a message or a function of `presswork-i18n`. A field for a date uses `DateText` of the application.
- Interface text follows STE.

## Settings and data

Presswork uses the standard folders of each platform for settings, data, and cache:

- On Windows, the folders are in `%APPDATA%` and `%LOCALAPPDATA%`.
- On Linux, the folders follow the Cross-Desktop Group (XDG) Base Directory specification.
- On macOS, the folders are in `~/Library`.
