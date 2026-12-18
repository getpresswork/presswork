# Project files

A Presswork project is a folder with these files. All of them are optional, except `presswork.toml` and the main file.

| File | Use |
| --- | --- |
| `presswork.toml` | The manifest. It has the name, the main file, the Typst version, the export profiles, and the typesetting settings. |
| `main.typ` | The main Typst file. The manifest can give a different name. |
| `presswork-words.txt` | The word list of the team for the spell checker. Refer to [Spelling and house style](spelling.md). |
| `presswork-style.toml` | The house style rules. Refer to [Spelling and house style](spelling.md#house-style). |
| `.presswork/` | Local data, for example the open suggestions. Do not add it to version control. |

## presswork.toml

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
| `[typeset]` | | The limits of the typesetting QA report. Refer to [Typesetting QA](typesetting-qa.md#change-the-limits). |
| `[[export]]` | | One export profile. Refer to [Export and preflight](export.md#export-profiles). |

Presswork ignores the keys that it does not know. So an older release can open a project from a newer release.

## Version control

A project works well with Git. Add this line to the `.gitignore` file of the project:

```text
.presswork/
```

The export folder, for example `out/`, can also go into `.gitignore`.
