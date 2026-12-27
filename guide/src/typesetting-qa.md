# Typesetting QA

![The Typeset workspace with the QA report and a marked loose line](../images/typeset.png)

The typesetting QA report examines the layout after each compilation. Select the **Typeset** workspace to see it. The report is at the left, and the preview is at the right.

## Problems that the report finds

| Problem | Meaning |
| --- | --- |
| Widow | The last line of a paragraph is alone at the top of a page or a column. |
| Orphan | The first line of a paragraph is alone at the bottom of a page or a column. |
| Stacked hyphens | More than three hyphenated lines are in sequence. |
| Loose line | A word space in the line is wider than 150% of its normal width. |
| Short last line | The last line of a paragraph has fewer than five characters. |
| Text in the margin | A line of text goes out of the text area of the page, for example a long word or a wide table. |
| Off the grid | A line of body text is not on the baseline grid. This check runs only when the project has a grid. |

The report examines only paragraphs. Headings and table cells do not count. But the check for text in the margin examines all text, without headers, footers, and text from `place`.

## Use the report

- Problems of the same kind are in one group with their number. The largest problems come first, for example the line with the widest word spaces. Point at a problem to read the full sentence.
- Click a problem to scroll the preview to it. The preview puts a box around each problem.
- Click the pen button next to a problem to open the Write workspace with the source of the line selected.
- In the Write workspace, the **Problems** button of the preview shows or hides the boxes.

## Change the limits

Add a `[typeset]` table to `presswork.toml`:

```toml
[typeset]
baseline-grid = "13pt"
baseline-start = "30mm"
widows = false
stacked-hyphens = 2
short-last-line = 4
loose-spacing = 180
```

| Key | Value | Default |
| --- | --- | --- |
| `baseline-grid` | The distance between two grid lines, with a unit: `mm`, `cm`, `in`, or `pt`. It starts the grid check. | No grid |
| `baseline-start` | The distance of the first grid line from the top of the page. | The first line of body text |
| `baseline-from` | `"page"` or `"margin"`. With `"margin"`, the grid starts at the top margin of each page, and `baseline-start` is the distance from this margin. | `"page"` |
| `margins` | `true` or `false`. | `true` |
| `widows` | `true` or `false`. | `true` |
| `orphans` | `true` or `false`. | `true` |
| `stacked-hyphens` | The largest number of hyphenated lines in sequence. | `3` |
| `short-last-line` | The smallest number of characters in the last line, without spaces. `0` accepts all last lines. | `5` |
| `loose-spacing` | The widest word space, in percent of its normal width. | `150` |

With a grid, the **Guides** button of the preview also shows the grid lines.

The report needs the built-in Typst engine.
