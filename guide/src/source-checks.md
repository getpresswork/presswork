# Format and check the source

## Format a file

Push Alt+Shift+F to write the open Typst file in the standard format. On macOS, the keys are Option+Shift+F. The command **Format the Typst source** in [Search everywhere](shortcuts.md) does the same.

The format gives the code even spaces, line breaks, and indentation. The text of a paragraph keeps its lines, and the pages stay the same. One undo brings the full file back.

Presswork does not format a file with a syntax error or a file with [suggestions](suggestions.md). A notice tells you the reason.

`presswork-cli format` formats all Typst files of a project. Refer to [The command-line tool](export.md#the-command-line-tool).

## Checks of the source

Presswork finds places in the Typst source that are not errors, but that are possibly a mistake. Such a place has a dotted line in the warning color. Put the pointer on it to read the reason.

| Name | The check finds |
| --- | --- |
| `unused-variable` | A variable or a function that nothing uses. |
| `unused-import` | A name that the file imports and does not use. |
| `unused-figure` | A figure with a label, but without a reference to it in the text. |
| `repeated-label` | A label that more than one place has. A reference to it is an error. |
| `rule-without-effect` | A set rule or a show rule at the end of its block or its file. No content comes after it, so it changes nothing. |
| `heading-without-space` | A line such as `==Methods`. Typst shows it as text, because the space after the signs is missing. |
| `space-before-footnote` | A space before a footnote. It puts a gap between the text and the number of the footnote. |

The checks read the main file and each file that it includes or imports. A name that starts with an underscore, for example `_draft`, is never a problem.

The **Publish** workspace shows the number of these problems before an export. The [command-line tool](export.md#the-command-line-tool) lists them too.

## Correct a problem or stop a check

1. Put the cursor on the marked text.
2. Push Ctrl+. to show the list.
3. Select the correction, or select **Stop this check in the project**.

The second item adds the name of the check to `presswork.toml`:

```toml
[source]
ignore = ["unused-figure"]
```

To start the check again, remove its name from the list.
