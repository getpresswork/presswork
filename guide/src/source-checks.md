# Format and check the source

## Format a file

Push Alt+Shift+F to write the open file in the standard format. On macOS, the keys are Option+Shift+F. The command **Format the file** in [Search everywhere](shortcuts.md) does the same. Presswork can format Typst files and [Python files](editor.md#python-files).

The format gives the code even spaces, line breaks, and indentation. The text of a paragraph keeps its lines, and the pages stay the same. One undo brings the full file back.

Presswork does not format a file with a syntax error or a file with [suggestions](suggestions.md). A notice tells you the reason.

`presswork-cli format` formats all Typst files of a project. Refer to [The command-line tool](export.md#the-command-line-tool).

## Checks of the source

![Marks below signs that Typst does not print, and the list with the correction](../images/source-checks.png)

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

### Text that the page does not show

Some signs have a function in Typst, so the page does not show them. Typst gives no warning for them. These checks find such places in the text of a paragraph.

| Name | The check finds | The correction |
| --- | --- | --- |
| `lost-character` | `We are #1`, `~50 years`, `$5 or $10`, or `5 * 3 * 2` | Puts a backslash before each sign. |
| `lost-label` | `Write to <author> and wait`. Typst reads the word as a label. | Puts a backslash before the label. |
| `comment-in-text` | `books//ink` or `types/*.pdf`. The page does not show the text after the signs. | Puts a backslash between the signs. |
| `accidental-list` | A line in a paragraph that starts with `1984.`, `-`, or `+`. Typst makes an item of a list from it. | Puts a backslash before the sign. |
| `quotes-in-string` | A string as the text of a caption or a heading. Its quotation marks stay straight, and `--` stays two hyphens. | Uses square brackets. |
| `apostrophe-at-start` | `'90s` or `'tis`. Typst shows an opening quotation mark. | Uses an apostrophe. |
| `space-from-function` | A function with its content on separate lines. Each line break at the edge shows as a space before the next word or sign. | Removes the line break. |

### Numbers and references

| Name | The check finds |
| --- | --- |
| `repeated-supplement` | `Figure @plate`. The page shows “Figure Figure 1”. |
| `typed-reference` | `Figure 3`, if the document has a figure, a table, or a section with this word and this number. |
| `figure-without-caption` | A figure that counts, but that has no caption. The numbers of the captions skip its number. |
| `typed-heading-number` | `= 1. Ink`, if Typst also gives the heading a number. |
| `rule-without-number` | A show rule for headings that shows only `it.body`, so the numbers go away. |

### Rules and names

| Name | The check finds |
| --- | --- |
| `page-rule-in-text` | A `#set page` rule after content. It starts a new page. |
| `paragraph-rule-in-text` | A `#set par` rule in a part of a paragraph. It divides the paragraph. |
| `hidden-name` | A name such as `#let text = …`, if the file also uses the function `text`. |

### Checks that a project turns on

These checks find many places that are correct in some books, so they are off at first.

| Name | The check finds |
| --- | --- |
| `manual-layout` | More than one `#v` or line break together, a negative space, and a page break in the middle of a chapter. |
| `hyphen-as-dash` | `1990-1995` and `ink - it was old - dried`, with hyphens instead of dashes. |
| `space-before-unit` | `10 cm`, if the line can end between the number and the unit. |

Write the names of the checks in `presswork.toml`:

```toml
[source]
use = ["manual-layout", "hyphen-as-dash"]
```

## Where the checks look

The checks read the main file and each file that it includes or imports. A name that starts with an underscore, for example `_draft`, is never a problem.

The **Publish** workspace shows the number of these problems before an export. The [command-line tool](export.md#the-command-line-tool) lists them too.

## Correct a problem or stop a check

1. Put the cursor on the marked text.
2. Push Ctrl+. to show the list.
3. Select the correction, or select **Stop this check in the project**.

The second item adds the name of the check to `presswork.toml`, or removes it from the list `use`:

```toml
[source]
ignore = ["unused-figure"]
```

To start the check again, remove its name from the list.
