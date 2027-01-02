# Project files

A Presswork project is a folder with these files. All of them are optional, except `presswork.toml` and the main file.

| File | Use |
| --- | --- |
| `presswork.toml` | The manifest. It has the name, the main file, the Typst version, the export profiles, and the typesetting settings. |
| `main.typ` | The main Typst file. The manifest can give a different name. |
| `presswork-words.txt` | The word list of the team for the spell checker. Refer to [Spelling and house style](spelling.md). |
| `index.typ` | The functions of the [book index](book-index.md). Presswork makes it at the first mark. |
| `next-edition.toml` | The list for the [next edition](next-edition.md). Presswork makes it at the first correction. |
| `scan-fixes.toml` | The corrections of the [recognized text of a scan](tasks-chat-library.md#correct-the-text-of-a-scan). Presswork makes it at the first correction. |
| `presswork-style.toml` | The house style rules. Refer to [Spelling and house style](spelling.md#house-style). |
| `library.yml` | The works of the library that you cited in the project. Refer to [Citations](#citations). |
| `.presswork/` | Local data, for example the open suggestions and the [earlier versions](history.md#earlier-versions-of-a-local-file) of the files. Do not add it to version control. |

## presswork.toml

Presswork uses a change in this file when you save it, or when you go back to the window after another program changed it.

```toml
[project]
name = "Field Notes"
main = "book.typ"
typst = "0.15"

[typeset]
baseline-grid = "13pt"

[[export]]
name = "print"
standards = ["a-2b"]
output = "out/field-notes.pdf"
```

| Table | Key | Use |
| --- | --- | --- |
| `[project]` | `name` | The name of the project. Necessary. |
| `[project]` | `main` | The path of the main Typst file. The default is `main.typ`. |
| `[project]` | `typst` | The Typst version that the project needs. Refer to [Typst versions](typst-versions.md). |
| `[project]` | `typst-corrections` | `false` selects the pages of the official Typst. Refer to [Typst versions](typst-versions.md#official-pages-or-corrected-pages). |
| `[source]` | `ignore` | The checks of the Typst source that the project does not use. Refer to [Format and check the source](source-checks.md#correct-a-problem-or-stop-a-check). |
| `[source]` | `use` | The checks of the Typst source that are off without this list. Refer to [Format and check the source](source-checks.md#checks-that-a-project-turns-on). |
| `[pages]` | `room-after-italics` | `true` adds room between an italic letter and an upright character that is too close. Refer to [Typesetting QA](typesetting-qa.md#room-after-italic-letters). |
| `[typeset]` | | The limits of the typesetting QA report. Refer to [Typesetting QA](typesetting-qa.md#change-the-limits). |
| `[tests]` | `before-export` | `true` runs the tests before each export. Refer to [Python tests](tests.md#run-the-tests). |
| `[packages]` | The name of a package | The Git repository of the package, for example `letterhead = { git = "https://example.org/press/letterhead" }`. Refer to [Packages from a Git repository](docs-and-packages.md#packages-from-a-git-repository). |
| `[publication]` | | The details of the book, for example `publisher` and `isbn`. Refer to [Details of the book](export.md#details-of-the-book). |
| `[[export]]` | | One export profile. Refer to [Export and preflight](export.md#export-profiles). |

Presswork ignores the keys that it does not know. So an older release can open a project from a newer release.

When you change the file in the editor, Presswork shows the possible keys and values, and it marks errors. Refer to [Data files](editor.md#data-files).

## Citations

When you cite a work of the library in a project on your computer, Presswork adds the work to `library.yml` in the project folder. The other entries of the file stay. If the file already has the work, Presswork changes that entry. So the project also typesets without Presswork and without the server.

Presswork also adds the file to the `#bibliography` call of the project:

- If the project has no such call, Presswork adds `#bibliography("library.yml")` at the end of the main file.
- If the call has other files, Presswork adds `library.yml` to them. For example, `#bibliography("refs.bib")` becomes `#bibliography(("refs.bib", "library.yml"))`.
- If the call gets its files from a variable or a function, a note asks you to add the file yourself.

If Presswork cannot read `library.yml`, it changes nothing and shows a note.

Keep `library.yml` in version control, because the citations need it.

## Version control

A project works well with Git. Presswork writes the file `.presswork/.gitignore`, so Git ignores the local data. If your project has no such file, add this line to the `.gitignore` file of the project:

```text
.presswork/
```

The export folder, for example `out/`, can also go into `.gitignore`.
