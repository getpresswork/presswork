# AI assistance

This chapter describes how Presswork uses AI models. AI assistance is off by default. An administrator must turn it on for the organization.

Release 1.0 has one AI function: Claude lifts a table out of a book. Refer to [Lift a table](#lift-a-table). All other functions in this chapter come after release 1.0.

## Principles

- AI proposes, and persons decide. Each AI result goes into a Presswork object that a person examines. The object is a suggestion, a comment, a ticket, a draft record, or a draft data table.
- AI never changes a document directly. Each AI suggestion shows the provider and the model.
- AI uses the same links, search, and permissions as a person. Refer to [Connections](connections.md).
- AI acts only through Presswork commands. So an AI action gets the same checks as the same action by a person.
- AI requests go only to the provider that the administrator selects. Presswork does not collect usage data.

## Lift a table

A person draws a frame around a table on a page of a PDF file. Claude reads the picture, and Presswork writes the table as Typst code (D505).

1. The desktop cuts the area out of the page, with 4 pixels for each point or less. It also reads the words of the area from the text layer.
2. The desktop sends the picture to the server. If the PDF file has an exact text layer, the text of the area goes with it.
3. The server examines the permission of the person and the limit of the organization. It reserves the highest possible cost, sends the request, and records the tokens and the cost.
4. Claude answers with the content in a fixed form: the cells, the columns, the merged cells, the lines, the title, and the notes. It writes no Typst code.
5. The desktop compares each text with the words of the page. A cell is in doubt if the page does not have its text, or has it in a different place.
6. A person compares the cells in doubt with the original, and inserts the table.

| Crate | Part |
| --- | --- |
| `presswork-lift` | The picture, the check, and the Typst code. It needs no server and no AI. |
| `presswork-ai` | The request to Claude, the prompt in `table.txt`, the models, and their prices. |
| `presswork-server` | The key, the permissions, the limits, and the record of the costs. |

A quick model reads each table first. A person can ask a careful model to read the same picture again. The person who runs the server can change both models.

## Inline tools and the assistant

| Part | Description |
| --- | --- |
| Inline tools | Actions on a selection, for example "Copyedit with house style" or "Write alternative text". The result shows next to the selection. |
| Assistant | A panel for questions and requests about the project. It reads the project through tools, and it proposes changes through Presswork commands. |

The assistant can do these things:

- Read files, the outline, diagnostics, tickets, tasks, schedules, and the library, within the permissions of the person.
- Compile the project and examine page images.
- Propose changes. Each change becomes a suggestion, a draft ticket, or a draft task. The person accepts or rejects each one.

The assistant cannot apply a change, run a routine, or send a message without the approval of the person.

## Functions

| Area | Function | Result |
| --- | --- | --- |
| Editorial | Copyedit with the house style, the termbase, and the standard editions | Suggestions |
| Editorial | Rewrite the sentences that the controlled language checks flag | Suggestions |
| Editorial | Check claims and quotations against the library | Fact-check tickets with the passages and pages |
| Typst | Explain diagnostics, correct errors, and write show rules, functions, and templates | Suggestions in the code |
| Typst | Correct widows, orphans, and loose lines from the typesetting QA report with small text edits | Suggestions |
| Typst | Make a template from a sample page in a PDF file or an image | A draft template project |
| Typst | Write alternative text and captions | Suggestions |
| Typst | Propose index terms | Suggestions |
| Library | Answer questions with quoted passages and printed page numbers | Answers with links to the pages |
| Library | Propose edition records from scanned title pages | Draft edition records |
| Library | Read the data of a chart that is only an image | A draft data table, refer to [Typesetting tools](typesetting-tools.md) |
| Library | Find passages by meaning | Search results |
| Translation | Draft translations of segments, with the termbase and the translation memory | Draft segments |
| Management | Summarize the changes since your last visit | A summary with links |
| Management | Propose the type, the priority, the assignee, and duplicates for new tickets | Proposals on the ticket |
| Management | Explain the risks to a milestone and propose schedule changes | A proposal in the timeline |
| Management | Draft weekly status reports | A draft report |

## Providers

| Provider | Use |
| --- | --- |
| Anthropic API | Claude models. Claude Haiku 5.5 reads tables, and Claude Opus 5.6 reads a table again on request. The default model for all other functions is Claude Opus 5.6. An administrator can select different Claude models. |
| Local models | A local model server with an OpenAI-compatible API, for example Ollama, llama.cpp, or vLLM. The content stays on the computers of the organization. |

Presswork calls the Anthropic Messages API with the official Rust software development kit (SDK), the crate `anthropic`. The adapter uses these API functions:

- Structured outputs, so that each result is a valid list of suggestions.
- Citations on PDF documents, so that each answer from the library has page locations.
- Prompt caching, so that repeated requests on the same book cost less.
- Message Batches, for overnight jobs at a lower price.
- Streaming, so that results show while the model writes them.
- The refusal stop reason. If the model refuses a request, Presswork shows the reason to the person. The adapter turns on the server-side refusal fallback of the API, which can answer with a different Claude model. Presswork never sends the request to a different provider.

## AI gateway

The Presswork server has an AI gateway. Desktops send AI requests through it.

- The gateway keeps the provider keys. Desktops never get the keys.
- The gateway applies the AI policy of the organization.
- The gateway removes personal data from requests, for example the email addresses and telephone numbers of contacts.
- The gateway applies the quotas and records each request in the AI audit log.
- The gateway sends whole-book jobs through Message Batches. The results arrive as suggestions.

A person without a server, or with a local model, can connect the desktop directly to a provider. Then the desktop applies the same policy, removal of personal data, and audit log locally.

## Policy and consent

An administrator sets the AI policy of the organization:

- Which functions are on.
- Which provider can get the content of which collections, publications, and parts of the library.
- Which data is sensitive. A person must confirm each request with sensitive data.
- The inference region, where the provider supports it.

Before each request, the AI panel shows the content that Presswork sends and the provider that gets it. The person can stop the request. The AI audit log records each request.

If the provider has a setting that stops the use of content to train models, Presswork turns on this setting.

AI assistance is off in encrypted projects. A member can approve one request at a time.

## Controls

- **AI audit log.** For each request, it records the person, function, provider, model, objects, tokens, and cost.
- **Quotas and cost reports.** Each organization and each person can have a monthly limit. The cost report shows the use by function and by person.
- **Removal of personal data.** The gateway removes personal data before a request leaves the server.
- **Provenance labels.** Each AI suggestion shows the provider and the model. Accepted text keeps an AI mark in its history. So a team can show readers and partners where AI helped.

## Model Context Protocol (MCP)

Presswork has two MCP servers. Other AI clients, for example Claude Desktop or Claude Code, can use them.

| Server | Location | Access |
| --- | --- | --- |
| Desktop MCP server | On the computer of the user, for the open projects | Only local clients that the user approves |
| Team MCP endpoint | On the Presswork server | OAuth sign-in, with the permissions of the person |

Both servers give tools to read projects, the library, tickets, and tasks. Changes from MCP clients become suggestions and proposals, the same as changes from the assistant.

## Large documents

- A whole book can go into one request, up to the context limit of the model. Presswork caches the book text, so that later requests on the same book cost less.
- Overnight jobs run as routine steps through Message Batches, for example a copyedit of a full book or alternative text for all images.

## Semantic search

Semantic search finds library passages by meaning. A local embedding model makes the search vectors on the desktop and on the server. So no text leaves the organization for this function. Semantic search is available only when AI assistance is on.

## Tests and quality

- Unit tests use recorded responses. No test calls a real provider.
- Each function has an evaluation set that measures the quality of its results. The team runs it before a change to a prompt or to a model. For tables, this is `cargo run --release --package presswork-lift --example measure_tables quick`. It reads 8 tables with known content, each in a clean PDF file and in a scan, and it prints the highest possible cost before the first request.
- Prompts are files in the repository, with versions.
