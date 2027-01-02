# Quality

This chapter describes how Presswork keeps its code correct and healthy, and how it gets the quality of a commercial product.

## Test-driven development

All changes are test-driven:

1. Write a test that fails.
2. Write the simplest code that makes the test pass.
3. Improve the code. Make sure that all tests pass.

A change in behavior must come with tests for that behavior.

## Test kinds

| Kind | Location | Tools |
| --- | --- | --- |
| Unit tests | Next to the code, in `#[cfg(test)]` modules | Rust test runner |
| Integration tests | The `tests` folder of each crate | Rust test runner |
| Property tests | Text model, position maps, conflict-free replicated data type (CRDT) merges | `proptest` |
| Snapshot tests | Diagnostics, API data, rendered widgets | `insta` |
| Interface tests | Application flows without a window | `iced_test` |
| Database tests | Server repositories and API handlers | PostgreSQL, with one database for each test |
| optical character recognition (OCR) tests | The OCR engines in `presswork-ocr` | OCRmyPDF with Tesseract, and ocrs with its models |
| Package checks | The installers and the server packages, in the build workflow | `msiexec`, `hdiutil`, `dpkg`, `rpm`, the AppImage runtime, `systemd-analyze`, and Docker Compose |
| End-to-end tests | Two clients and one server in one process | All of the above |

## Mutation tests

Each Saturday, the workflow "Mutation tests" runs `cargo-mutants` on the core crates (D273). It changes one part of the code at a time and runs the tests. The summary of the run lists the changes that no test found. Add a test for each of them that can harm the work of a user.

## OCR tests

The OCR tests run the real engines on an image of a page (D155). They run only when these variables are set. Without a variable, its tests stop at once and write a note.

| Variable | Value |
| --- | --- |
| `PRESSWORK_TEST_OCRMYPDF` | The OCRmyPDF program, for example `ocrmypdf`. `tesseract` must be on the `PATH`, with the English data. |
| `PRESSWORK_TEST_OCRS_MODELS` | A folder with the ocrs models `text-detection.onnx` and `text-recognition.onnx`. The test checks their SHA-256 digests. |

In CI, the "OCR tests" job installs the tools, downloads the models, and sets both variables.

## Package checks

The build workflow checks each installer on the runner that made it (D161). The check installs the Windows Installer (MSI) file and the Debian package (DEB). It examines the installed files and the version, and removes the package again.

It opens the disk image (DMG) file and examines the bundle identifier, the version, the architecture, and the signature of the app. It lists the files of the Red Hat package (RPM) and extracts the AppImage file. It examines the files of the server archive and the systemd unit, and installs the archive with systemd on the x86_64 runner. It starts the server image with PostgreSQL. It examines the answers of the server, OCR of a scanned page, and the stop with `SIGTERM` (D166). The nightly builds run these checks each night.

## Interface tests

The desktop application uses the Elm architecture of iced. It has a state, messages, an `update` function, and a `view` function.

- Tests call `update` with messages and examine the new state. These tests are fast and do not open a window.
- Tests use the `iced_test` simulator to click, type, and find text in a view.
- Widget tests compare rendered images with approved snapshots.

In CI, the interface tests draw with the processor renderer tiny-skia (`ICED_TEST_BACKEND=tiny-skia`). The CI runners have no graphics processor. On Windows, the software graphics driver stopped the test process with an access violation when a large number of tests drew at the same time.

## Deterministic tests

- Typst tests use only the fonts of `typst-assets`. They do not use system fonts. So the output is the same on all platforms.
- Tests inject the clock, the random source, and the network. No test uses the real network.

## Code health

- `cargo fmt` and `cargo clippy` run before each commit, through the Git hooks, and in CI. Clippy warnings are errors.
- The Cargo workspace turns on the Clippy `pedantic` group.
- The lints of the Cargo workspace forbid `unsafe` code.
- Comments occur only where they are necessary. Names and types show what the code does.
- Each crate and each module has one purpose. Functions stay short.
- All crates get their dependencies from the dependency table of the Cargo workspace. So all crates use the same versions.
- `cargo deny` examines licenses and security advisories.

## Product quality

Presswork must have the completeness and the design quality of a commercial product. These rules make this goal measurable.

### Performance limits

The reference computer has four processor cores and 16 GB of memory.

| Operation | Limit |
| --- | --- |
| Start to an open window | 1 second |
| Start to an open 300-page book | 2 seconds |
| Each action that follows the hand: a keystroke, the cursor, a scroll, a drag, the pointer | 16 ms |
| Each other action: a click, a menu, a panel, a tab, a different file | 100 ms |
| Edit to the new preview of a 300-page book | 150 ms |
| Search in 10,000 library pages | 100 ms |
| Memory for a 300-page book with its preview | 768 MB |
| Start to an open complicated 300-page book | 5 seconds |
| Edit to the new preview of a complicated 300-page book | 500 ms |
| New title to the new preview of a complicated 300-page book | 2 seconds |
| Outline of a complicated 300-page book after a compilation | 50 ms |
| Checks of a complicated 300-page book after a compilation | 1 second |

A complicated book has chapter files, citations, equations, figures, tables, footnotes, references, and an index (D367).

The CI job "Performance" measures a part of these limits in a release build (D272). Its runner has the same number of cores and the same memory as the reference computer. If a result is above its limit, the job fails.

| Limit | What the job measures |
| --- | --- |
| Start to an open 300-page book | The fonts, the compilation, and the first two pages. It does not measure the window. |
| Edit to the new preview | The compilation after a new word in the middle of the book, and the two pages at that place. |
| Search in 10,000 library pages | The search index of the server in a folder, without the network. |
| New title to the new preview | The compilation after a new word in a section title, and two pages in the middle. The page numbers and the contents change too. |
| Memory for a 300-page book | The highest memory of the test process on Linux, for each of the two books. |
| Outline | The headings and the figures with their positions in the text. The window waits for this work. |
| Checks | The typesetting problems, the baseline grid, the number of words, and the problems for a PDF export. |
| Each action | See the next section. |

CI does not measure the start to an open window. To run the measurements on your computer, use these commands:

```sh
cargo test --release --package presswork-search --package presswork-typst --test limits --test complicated_book -- --ignored --nocapture
cargo test --release --package presswork --lib pace_tests -- --ignored --nocapture --test-threads 1
PRESSWORK_ACTION_TIMES=/tmp/times.txt cargo test --release --package presswork --lib
python3 .github/scripts/check-action-times.py /tmp/times.txt
```

#### The time of each action

All actions of the app go through one function, `App::update`. It measures each of them (D501). The window cannot draw during that time, so an action without an entry of its own has the limit of one frame, 16 ms. An action that needs more has an entry with its limit and a reason in `pace.rs`. A new action needs no entry and thus always has a limit.

Two measurements use this clock:

- A test opens a book with 300 pages and does each common action 40 times: a letter, undo, a scroll, a drag of a pane edge, a new window size, a different file, a menu. It also opens and closes the menus, the panels, the dialogs, and the workspaces. A second test has a file with 19 other persons who type. Both tests measure the action, and the layout and the drawing list of the window after it. Nine of ten runs must stay within the limit.
- All tests of the app write the time of each of their actions to a file. For each action, the middle time must stay within its limit.

On the computer of a person, an action over its limit writes one line to **Logs**. The line has the name of the action and its time, and no text of the book.

### Complete views

Each view must have:

- An empty state that shows what to do first.
- A load state that does not stop other actions in the window.
- An error state with an action that corrects the problem.
- An offline state.
- A state for persons without the necessary permission.
- A path for the keyboard only.
- Correct layouts in the light, dark, and high-contrast themes, with snapshot tests.
- Interface text in Simplified Technical English (STE), in Fluent files.
- Undo for each change.

### Data safety

- Presswork keeps each change locally at once. A crash or a power failure does not lose an edit.
- Each file has a local history, also without a server.
- After a crash, Presswork opens the same windows, files, and cursor positions again.

### Crash reports

Presswork does not collect usage data. After a crash, it writes a crash report to its data folder. At the next start, it offers to open a GitHub issue with the report. The user examines the report before Presswork sends it.

### Design reviews

- Each new view gets a design review before its release. The review uses the [Design language](design-language.md) page and the [Interface](interface.md) chapter.
- Each release has a release checklist: snapshots, performance, accessibility, and STE text.

The `render_screens` test makes images of the main screens in the light theme and in the dark theme. Use these images for design reviews. The test does not run with the other tests. To make the images, run this command:

```sh
cargo test --package presswork render_screens -- --ignored
```

The test writes the images to `target/screens`. To use a different folder, set the `PRESSWORK_SCREENS` environment variable. `PRESSWORK_SCREENS_ONLY=project,inbox` makes only the images with a name that starts with one of these words. `PRESSWORK_SCREENS_SCHEME=adwaita` makes them in a different color scheme.

The Screens workflow on GitHub makes the same images. Start it by hand, then get the images from its `screens` artifact.
