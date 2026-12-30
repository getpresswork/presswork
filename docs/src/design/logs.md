# Logs and diagnostics

This chapter describes how Presswork records events, so that persons can find the cause of a problem quickly.

## Structured logs

- All crates write structured logs with `tracing`. Each entry has a time, a level, an area, a message, and fields, for example the project, the file, or the job.
- Many libraries write to the log with the crate `log`. The log layer gives each of these entries the area of its library, and it removes the place in the code of the library.
- Each operation has a span. So the log shows which entries belong to one operation, for example one export.
- Logs never contain document text, passwords, tokens, or keys. The log layer replaces the value of each field with a secret name with "[removed]". Secret names end in, for example, `password`, `token`, `key`, `secret`, `text`, or `content`.
- The desktop application writes its logs as JSON lines to files in its data folder. It starts a new file each day and keeps the files of the last 14 days.
- The server writes JSON lines to the standard output.
- The `PRESSWORK_LOG` environment variable sets the log filter at start, for example `info,presswork_typst=debug`.
- An administrator can change the log level of each area while the program runs.

## Log panel

- The log panel shows the log entries live, in columns: time, level, area, and message with its fields.
- Presswork keeps the last 1,000 entries in memory. An entry that repeats the entry before it replaces that entry and adds to its number. So an error that comes many times does not push the other entries out.
- Equal entries side by side are one row, with the time of the last entry and their number. Equal entries have the same level, target, message, and fields. The number has its own place at the end of the row, so the row keeps its height.
- The panel has three tabs. **All** shows all recorded entries, **Warnings** shows only warnings, and **Errors** shows only errors. The panel opens at **All**.
- After the first run of the Python tests, the panel also has the tab **Python tests** (D473). It shows what uv, pytest, and the tests printed. This text does not go into the log files.
- The status bar shows the number of errors and the number of warnings. Click a number to open the log panel at the tab for that level.
- The copy button puts the rows that the panel shows on the clipboard, with the oldest row first. Each row is one line of plain text: date and time, level, area, message, fields, and number.
- The panel updates four times in a second or less. An update draws the window, and code that draws can write to the log. Without this limit, such code draws the window again and again.
- Filters select entries by level, area, project, and time.
- A search finds text in the entries.
- Each entry links to its object, for example a file, a task, a job, or a build report.

## Build reports

Presswork keeps a build report for each compilation and each export. A build report contains:

- The Typst version and the engine: embedded or managed toolchain.
- The inputs and the variant.
- The fonts, with their files.
- The packages, with their versions.
- The warnings.
- The time of each step.
- The digest of each output file.

You can compare two build reports. Presswork shows the differences in fonts, packages, inputs, and pages. Each release export keeps its build report with its revision.

In milestone 2, each export writes its build report as a JSON file, `<profile name>.report.json`, in the folder of the export files (D184). The next export with the same profile writes over it. The report contains:

- `presswork`, `typst`, and `engine`: the versions and the engine. The engine is `built-in`, `built-in-official-pages`, or `program`.
- `profile`: the export profile, with the keys of the manifest.
- `created`: the time of the export in Coordinated Universal Time (UTC). The PDF file has the same creation time.
- `pages`: the number of pages.
- `times`: the compile time and the export time, in milliseconds.
- `fonts`: the family, the style, and the weight of each font that the document uses, and its source. All fonts are built in now.
- `warnings`: the Typst warnings, with the file and the byte range of each.
- `problems`: the preflight problems, with the page, the kind, and the source of each.
- `files`: the path, the size in bytes, and the SHA-256 digest of each export file.

The report does not list the packages yet (D203). It has no inputs, because Presswork has no inputs at this time.

## Support bundle

- The command "Make support bundle" collects the logs, the versions, the settings, and the system data.
- Presswork removes personal data from the bundle.
- Presswork shows the content of the bundle before you send it. It sends nothing automatically.

In milestone 3, **Make a support bundle…** in the Presswork menu writes a compressed archive (ZIP) file (D235). It has a summary of the versions and the system, and the last 3 log files. It replaces the paths of the open and the recent projects, the path of the home folder, and email addresses. The bundle has no settings yet.

## OpenTelemetry

- The server can send traces, metrics, and logs to an OpenTelemetry collector of the operator, for example for Grafana or Jaeger.
- The AI gateway adds a span for each AI request, with the tokens and the time.
- Nothing goes to the Presswork project.
