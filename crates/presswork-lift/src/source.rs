use presswork_api::{ColumnSide, MergedCell, TableContent};
use presswork_typst::{CellAlign, Table};

use crate::Check;
use crate::marks::markup;

const INDENT: &str = "  ";
const OUTER_LINE: &str = "stroke: 0.8pt";
const INNER_LINE: &str = "stroke: 0.4pt";
const NOTES_SIZE: &str = "0.85em";
const DOUBT: &str = "rgb(\"#ffe28a\")";

/// How the table looks in the book.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Form {
    /// Draws the horizontal lines of the original in place of the lines of the book's tables.
    pub lines: bool,
    /// A reference to the source in Typst code, for example `@notes[p. 12]`.
    pub citation: Option<String>,
    /// Shows the texts that a person must compare with the original. Only a preview has this.
    pub doubts: Option<Check>,
}

/// Writes the content as Typst markup.
#[must_use]
pub fn code(content: &TableContent, form: &Form) -> String {
    let table = table(content, form);
    let doubts = form.doubts.as_ref();
    let caption = [
        Some(marked(
            markup(&content.caption),
            doubts.is_some_and(|check| !check.caption),
        )),
        form.citation.clone(),
    ];
    let caption: Vec<String> = caption
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect();
    let caption = caption.join(" ");
    let doubtful_notes = doubts.is_some_and(|check| !check.notes);
    let notes: Vec<String> = content
        .notes
        .iter()
        .map(|note| marked(markup(note), doubtful_notes))
        .collect();
    if caption.is_empty() && notes.is_empty() {
        return format!("#{}\n", table.to_typst(""));
    }
    let body = if notes.is_empty() {
        table.to_typst(INDENT)
    } else {
        let inner = INDENT.repeat(2);
        let notes = notes.join(&format!(" \\\n{inner}{INDENT}"));
        format!(
            "[\n{inner}#{}\n{inner}#align(left, text(size: {NOTES_SIZE})[\n{inner}{INDENT}{notes}\n{inner}])\n{INDENT}]",
            table.to_typst(&inner)
        )
    };
    let caption = if caption.is_empty() {
        String::new()
    } else {
        format!("{INDENT}caption: [{caption}],\n")
    };
    format!("#figure(\n{INDENT}{body},\n{caption})\n")
}

fn marked(text: String, is_doubtful: bool) -> String {
    if is_doubtful && !text.is_empty() {
        format!("#highlight(fill: {DOUBT})[{text}]")
    } else {
        text
    }
}

fn table(content: &TableContent, form: &Form) -> Table {
    let mut table = Table::new(content.columns.len(), content.rows.len());
    for (column, side) in content.columns.iter().enumerate() {
        let align = match side {
            ColumnSide::Left => CellAlign::Left,
            ColumnSide::Center => CellAlign::Center,
            ColumnSide::Right => CellAlign::Right,
        };
        table.set_align(column, Some(align));
    }
    for (row, cells) in content.rows.iter().enumerate() {
        for (column, text) in cells.iter().enumerate() {
            table.set_cell(row, column, markup(text));
        }
    }
    table.set_header_rows(index(content.header_rows));
    for &MergedCell {
        row,
        column,
        down,
        across,
    } in &content.merged
    {
        let (row, column) = (index(row), index(column));
        let last = (
            row + index(down).max(1) - 1,
            column + index(across).max(1) - 1,
        );
        table.merge((row, column), last);
        let Some(cell) = table.rows().get(row).and_then(|cells| cells.get(column)) else {
            continue;
        };
        // In the header of a book table, a head above more than one column is in their middle,
        // and all other heads are directly above the first row.
        if table.is_header(row) && cell.is_merged() {
            let align = match (cell.across() > 1, cell.down() > 1) {
                (true, false) => "align: center",
                (false, _) => "align: bottom",
                (true, true) => "align: center + bottom",
            };
            table.add_cell_option(row, column, align);
        }
    }
    if let Some(check) = form.doubts.as_ref().filter(|check| !check.cells.is_empty()) {
        let cells = check.cells.iter();
        let cells: Vec<String> = cells
            .map(|(row, column)| format!("({column}, {row}),"))
            .collect();
        table.add_option(&format!(
            "fill: (x, y) => if (x, y) in ({}) {{ {DOUBT} }}",
            cells.join(" ")
        ));
    }
    if form.lines {
        table.add_option("stroke: none");
        for &line in &content.lines {
            let line = index(line);
            let is_outer = line == 0 || line >= content.rows.len();
            table.add_line(line, if is_outer { OUTER_LINE } else { INNER_LINE });
        }
    }
    table
}

fn index(number: u32) -> usize {
    usize::try_from(number).unwrap_or(usize::MAX)
}

#[cfg(test)]
mod tests {
    use presswork_typst::table_at;

    use super::*;

    fn weights() -> TableContent {
        let row = |cells: [&str; 3]| cells.map(str::to_owned).to_vec();
        TableContent {
            caption: "Paper weights".to_owned(),
            columns: vec![ColumnSide::Left, ColumnSide::Right, ColumnSide::Right],
            header_rows: 2,
            rows: vec![
                row(["Use", "Weight in g/m<sup>2</sup>", ""]),
                row(["", "from", "to"]),
                row(["Text", "80", "100"]),
                row(["Cover<sup>a</sup>", "200", "300"]),
            ],
            merged: vec![
                MergedCell {
                    row: 0,
                    column: 0,
                    down: 2,
                    across: 1,
                },
                MergedCell {
                    row: 0,
                    column: 1,
                    down: 1,
                    across: 2,
                },
            ],
            lines: vec![0, 2, 4],
            notes: vec![
                "<sup>a</sup> At 20 °C".to_owned(),
                "Source: *own*".to_owned(),
            ],
        }
    }

    #[test]
    fn a_preview_shows_the_texts_that_are_in_doubt() {
        let check = Check {
            cells: vec![(2, 0), (3, 1)],
            caption: false,
            notes: true,
            missing: Vec::new(),
        };
        let form = Form {
            doubts: Some(check),
            ..Form::default()
        };

        let code = code(&weights(), &form);

        assert!(code.contains("if (x, y) in ((0, 2), (1, 3),)"), "{code}");
        assert!(code.contains("caption: [#highlight(fill: "), "{code}");
    }

    #[test]
    fn a_table_with_all_parts_becomes_a_figure() {
        let form = Form {
            lines: true,
            citation: Some("@notes[p. 12]".to_owned()),
            doubts: None,
        };

        let code = code(&weights(), &form);

        assert_eq!(
            code,
            "#figure(
  [
    #table(
      columns: 3,
      align: (left, right, right),
      stroke: none,
      table.header(
        table.hline(stroke: 0.8pt),
        table.cell(rowspan: 2, align: bottom)[Use], table.cell(colspan: 2, align: center)[Weight in g/m#super[2]],
        [from], [to],
        table.hline(stroke: 0.4pt),
      ),
      [Text], [80], [100],
      [Cover#super[a]], [200], [300],
      table.hline(stroke: 0.8pt),
    )
    #align(left, text(size: 0.85em)[
      #super[a] At 20 °C \\
      Source: \\*own\\*
    ])
  ],
  caption: [Paper weights @notes[p. 12]],
)
"
        );
        let found = table_at(&code, code.find("Text").unwrap()).unwrap();
        assert!(found.table.is_some());
    }

    #[test]
    fn a_table_can_have_the_lines_of_the_book() {
        let content = TableContent {
            notes: Vec::new(),
            merged: Vec::new(),
            ..weights()
        };

        let code = code(&content, &Form::default());

        assert!(
            code.starts_with("#figure(\n  table(\n    columns: 3,"),
            "{code}"
        );
        assert!(!code.contains("line") && !code.contains("stroke"), "{code}");
        assert!(
            code.ends_with("  ),\n  caption: [Paper weights],\n)\n"),
            "{code}"
        );
    }

    #[test]
    fn a_table_without_a_caption_and_notes_has_no_figure() {
        let content = TableContent {
            columns: vec![ColumnSide::Center],
            rows: vec![vec!["1. Text".to_owned()]],
            ..TableContent::default()
        };

        assert_eq!(
            code(&content, &Form::default()),
            "#table(\n  columns: 1,\n  align: center,\n  [1\\. Text],\n)\n"
        );
    }
}
