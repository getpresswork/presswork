use std::ops::Range;

use typst::syntax::{LinkedNode, SyntaxKind, SyntaxNode, parse, parse_code};

const INDENT: &str = "  ";
const MOST_COLUMNS: usize = 64;
const MARKUP: &str = "\\[]$#*_`<>@/";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellAlign {
    Left,
    Center,
    Right,
}

impl CellAlign {
    pub const ALL: [Self; 3] = [Self::Left, Self::Center, Self::Right];

    fn name(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Center => "center",
            Self::Right => "right",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableColumn {
    pub width: Option<String>,
    pub align: Option<CellAlign>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    columns: Vec<TableColumn>,
    rows: Vec<Vec<String>>,
    options: Vec<String>,
    pub header: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableSource {
    pub range: Range<usize>,
    pub table: Option<Table>,
}

impl Table {
    #[must_use]
    pub fn new(columns: usize, rows: usize) -> Self {
        let columns = columns.clamp(1, MOST_COLUMNS);
        Self {
            columns: vec![TableColumn::default(); columns],
            rows: vec![vec![String::new(); columns]; rows.max(1)],
            options: Vec::new(),
            header: true,
        }
    }

    #[must_use]
    pub fn columns(&self) -> &[TableColumn] {
        &self.columns
    }

    #[must_use]
    pub fn rows(&self) -> &[Vec<String>] {
        &self.rows
    }

    pub fn set_cell(&mut self, row: usize, column: usize, text: String) {
        if let Some(cell) = self.rows.get_mut(row).and_then(|row| row.get_mut(column)) {
            *cell = text;
        }
    }

    pub fn set_align(&mut self, column: usize, align: Option<CellAlign>) {
        if let Some(column) = self.columns.get_mut(column) {
            column.align = align;
        }
    }

    pub fn set_width(&mut self, column: usize, width: &str) {
        if let Some(column) = self.columns.get_mut(column) {
            let width = width.trim();
            column.width = (!width.is_empty() && width != "auto").then(|| width.to_owned());
        }
    }

    pub fn insert_row(&mut self, at: usize) {
        let row = vec![String::new(); self.columns.len()];
        self.rows.insert(at.min(self.rows.len()), row);
    }

    pub fn remove_row(&mut self, at: usize) {
        if self.rows.len() > 1 && at < self.rows.len() {
            self.rows.remove(at);
        }
    }

    pub fn insert_column(&mut self, at: usize) {
        if self.columns.len() == MOST_COLUMNS {
            return;
        }
        let at = at.min(self.columns.len());
        self.columns.insert(at, TableColumn::default());
        for row in &mut self.rows {
            row.insert(at, String::new());
        }
    }

    pub fn remove_column(&mut self, at: usize) {
        if self.columns.len() == 1 || at >= self.columns.len() {
            return;
        }
        self.columns.remove(at);
        for row in &mut self.rows {
            row.remove(at);
        }
    }

    #[must_use]
    pub fn to_typst(&self, indent: &str) -> String {
        let mut lines = vec![format!("columns: {}", self.widths())];
        lines.extend(self.alignment().map(|align| format!("align: {align}")));
        lines.extend(self.options.iter().cloned());
        for (index, row) in self.rows.iter().enumerate() {
            let cells: Vec<String> = row.iter().map(|text| cell(text)).collect();
            let cells = cells.join(", ");
            lines.push(if self.header && index == 0 {
                format!("table.header({cells})")
            } else {
                cells
            });
        }
        let lines: String = lines
            .iter()
            .flat_map(|line| [indent, INDENT, line.as_str(), ",\n"])
            .collect();
        format!("table(\n{lines}{indent})")
    }

    fn widths(&self) -> String {
        if self.columns.iter().all(|column| column.width.is_none()) {
            return self.columns.len().to_string();
        }
        array(
            self.columns
                .iter()
                .map(|column| column.width.as_deref().unwrap_or("auto")),
        )
    }

    fn alignment(&self) -> Option<String> {
        let first = self.columns.first()?.align;
        if self.columns.iter().all(|column| column.align == first) {
            return first.map(|align| align.name().to_owned());
        }
        Some(array(
            self.columns
                .iter()
                .map(|column| column.align.map_or("auto", CellAlign::name)),
        ))
    }
}

impl TableColumn {
    #[must_use]
    pub fn has_correct_width(&self) -> bool {
        self.width.as_deref().is_none_or(|width| {
            let root = parse_code(width);
            let mut children = root.children();
            let first = children.next().map(SyntaxNode::kind);
            first == Some(SyntaxKind::Numeric) && children.next().is_none() && has_no_errors(&root)
        })
    }
}

fn array<'a>(items: impl Iterator<Item = &'a str>) -> String {
    let items: Vec<&str> = items.collect();
    let comma = if items.len() == 1 { "," } else { "" };
    format!("({}{comma})", items.join(", "))
}

fn cell(text: &str) -> String {
    let block = format!("[{text}]");
    if is_content_block(&block) {
        return block;
    }
    let mut escaped = String::from("[");
    for character in text.chars() {
        if MARKUP.contains(character) {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped.push(']');
    escaped
}

fn is_content_block(code: &str) -> bool {
    let root = parse_code(code);
    let mut children = root.children();
    let first = children.next().map(SyntaxNode::kind);
    first == Some(SyntaxKind::ContentBlock) && children.next().is_none() && has_no_errors(&root)
}

fn has_no_errors(node: &SyntaxNode) -> bool {
    node.errors_and_warnings().0.is_empty()
}

#[must_use]
pub fn table_at(text: &str, offset: usize) -> Option<TableSource> {
    let root = parse(text);
    let node = innermost(&LinkedNode::new(&root), text, offset)?;
    Some(TableSource {
        range: node.range(),
        table: read(&node, text),
    })
}

#[must_use]
pub fn is_code(text: &str, offset: usize) -> bool {
    let root = parse(text);
    let mut node = LinkedNode::new(&root);
    let mut code = false;
    loop {
        match node.kind() {
            SyntaxKind::Markup
            | SyntaxKind::Math
            | SyntaxKind::ContentBlock
            | SyntaxKind::Equation => code = false,
            SyntaxKind::Code
            | SyntaxKind::CodeBlock
            | SyntaxKind::Args
            | SyntaxKind::Array
            | SyntaxKind::Dict
            | SyntaxKind::Parenthesized => code = true,
            _ => {}
        }
        let inside = node.children().find(|child| {
            let range = child.range();
            range.start < offset && offset < range.end
        });
        match inside {
            Some(child) => node = child,
            None => return code,
        }
    }
}

fn innermost<'a>(node: &LinkedNode<'a>, text: &str, offset: usize) -> Option<LinkedNode<'a>> {
    node.children()
        .filter(|child| {
            let range = child.range();
            range.start <= offset && offset <= range.end
        })
        .find_map(|child| innermost(&child, text, offset))
        .or_else(|| (callee(node, text) == Some("table")).then(|| node.clone()))
}

fn callee<'a>(node: &LinkedNode<'_>, text: &'a str) -> Option<&'a str> {
    if node.kind() != SyntaxKind::FuncCall {
        return None;
    }
    node.children().next().map(|name| &text[name.range()])
}

fn read(node: &LinkedNode<'_>, text: &str) -> Option<Table> {
    if !has_no_errors(node.get()) {
        return None;
    }
    let mut widths = vec![None];
    let mut aligns = vec![None];
    let mut options = Vec::new();
    let mut header = None;
    let mut cells = Vec::new();
    for part in arguments(node)? {
        match part.kind() {
            SyntaxKind::Named => {
                let name = part.children().next()?;
                let value = part.children().next_back()?;
                match &text[name.range()] {
                    "columns" => widths = read_widths(&value, text)?,
                    "align" => aligns = read_aligns(&value, text)?,
                    _ => options.push(text[part.range()].to_owned()),
                }
            }
            SyntaxKind::ContentBlock => cells.push(content(&part, text)),
            SyntaxKind::FuncCall
                if header.is_none()
                    && cells.is_empty()
                    && callee(&part, text) == Some("table.header") =>
            {
                header = Some(read_header(&part, text)?);
            }
            _ => return None,
        }
    }
    let count = widths.len();
    let mut rows = Vec::new();
    if let Some(header) = &header {
        if header.len() != count {
            return None;
        }
        rows.push(header.clone());
    }
    rows.extend(cells.chunks(count).map(|row| {
        let mut row = row.to_vec();
        row.resize(count, String::new());
        row
    }));
    if rows.is_empty() {
        rows.push(vec![String::new(); count]);
    }
    let columns = widths
        .into_iter()
        .zip(aligns.into_iter().cycle())
        .map(|(width, align)| TableColumn { width, align })
        .collect();
    Some(Table {
        columns,
        rows,
        options,
        header: header.is_some(),
    })
}

fn arguments<'a>(call: &LinkedNode<'a>) -> Option<Vec<LinkedNode<'a>>> {
    let list = call
        .children()
        .find(|child| child.kind() == SyntaxKind::Args)?;
    Some(items(&list))
}

fn items<'a>(list: &LinkedNode<'a>) -> Vec<LinkedNode<'a>> {
    list.children()
        .filter(|child| {
            !matches!(
                child.kind(),
                SyntaxKind::LeftParen
                    | SyntaxKind::RightParen
                    | SyntaxKind::Comma
                    | SyntaxKind::Space
            )
        })
        .collect()
}

fn content(block: &LinkedNode<'_>, text: &str) -> String {
    let range = block.range();
    text[range.start + 1..range.end - 1].to_owned()
}

fn read_header(call: &LinkedNode<'_>, text: &str) -> Option<Vec<String>> {
    arguments(call)?
        .iter()
        .map(|part| (part.kind() == SyntaxKind::ContentBlock).then(|| content(part, text)))
        .collect()
}

fn read_widths(value: &LinkedNode<'_>, text: &str) -> Option<Vec<Option<String>>> {
    let width = |node: &LinkedNode<'_>| match node.kind() {
        SyntaxKind::Auto => Some(None),
        SyntaxKind::Numeric => Some(Some(text[node.range()].to_owned())),
        _ => None,
    };
    let widths = match value.kind() {
        SyntaxKind::Int => {
            let count: usize = text[value.range()].parse().ok()?;
            vec![None; count.min(MOST_COLUMNS + 1)]
        }
        SyntaxKind::Array => items(value).iter().map(width).collect::<Option<_>>()?,
        _ => vec![width(value)?],
    };
    (1..=MOST_COLUMNS).contains(&widths.len()).then_some(widths)
}

fn read_aligns(value: &LinkedNode<'_>, text: &str) -> Option<Vec<Option<CellAlign>>> {
    let align = |node: &LinkedNode<'_>| {
        let name = &text[node.range()];
        if name == "auto" {
            return Some(None);
        }
        CellAlign::ALL
            .into_iter()
            .find(|align| align.name() == name)
            .map(Some)
    };
    let aligns: Vec<Option<CellAlign>> = match value.kind() {
        SyntaxKind::Array => items(value).iter().map(align).collect::<Option<_>>()?,
        _ => vec![align(value)?],
    };
    (!aligns.is_empty()).then_some(aligns)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WEIGHTS: &str = "table(\n  columns: (auto, 1fr),\n  align: (left, right),\n  stroke: 0.5pt,\n  table.header([*Use*], [Weight]),\n  [Text], [90 g/m²],\n  [Cover], [250 g/m²],\n)";

    fn found(text: &str) -> TableSource {
        table_at(text, text.find("table").unwrap()).unwrap()
    }

    fn table(text: &str) -> Table {
        found(text).table.unwrap()
    }

    fn cells(table: &Table) -> Vec<Vec<&str>> {
        table
            .rows()
            .iter()
            .map(|row| row.iter().map(String::as_str).collect())
            .collect()
    }

    #[test]
    fn a_table_keeps_its_source_after_a_read_and_a_write() {
        let text = format!("Before.\n#{WEIGHTS}\nAfter.");

        let source = found(&text);
        let table = source.table.unwrap();

        assert_eq!(&text[source.range], WEIGHTS);
        assert!(table.header);
        assert_eq!(
            cells(&table),
            [
                ["*Use*", "Weight"],
                ["Text", "90 g/m²"],
                ["Cover", "250 g/m²"]
            ]
        );
        assert_eq!(table.columns()[1].width.as_deref(), Some("1fr"));
        assert_eq!(table.columns()[1].align, Some(CellAlign::Right));
        assert_eq!(table.to_typst(""), WEIGHTS);
    }

    #[test]
    fn the_cursor_finds_the_innermost_table_around_it() {
        let text = "#figure(\n  table(columns: 2, [A], [#table(columns: 1, [in])]),\n)\nEnd.";

        let inner = table_at(text, text.find("in]").unwrap()).unwrap();
        let outer = table_at(text, text.find("A]").unwrap()).unwrap();

        assert_eq!(cells(&inner.table.unwrap()), [["in"]]);
        assert_eq!(outer.table.unwrap().columns().len(), 2);
        assert_eq!(table_at(text, text.len()), None);
        assert_eq!(table_at("#grid(columns: 1, [A])", 3), None);
    }

    #[test]
    fn arguments_are_code_and_their_content_is_markup() {
        let text = "Text #figure(\n  [A caption],\n) and $x + y$ #{ 1 }.";
        let at = |words: &str| is_code(text, text.find(words).unwrap() + 1);

        assert!(!at("Text"));
        assert!(at("(\n"));
        assert!(!at("[A"));
        assert!(!at(") and"));
        assert!(!at("x +"));
        assert!(at(" 1 "));
        assert!(!is_code("", 0));
    }

    #[test]
    fn a_width_is_a_length_a_ratio_or_a_fraction() {
        let mut table = Table::new(2, 1);

        for width in ["4cm", "1fr", "25%", " 2em ", "auto", ""] {
            table.set_width(0, width);
            assert!(table.columns()[0].has_correct_width(), "{width}");
        }
        for width in ["4", "wide", "4cm, 1fr", "4cm)", "1fr 2"] {
            table.set_width(0, width);
            assert!(!table.columns()[0].has_correct_width(), "{width}");
        }
        table.set_width(0, "1fr");
        assert!(table.to_typst("").contains("columns: (1fr, auto),"));
    }

    #[test]
    fn short_forms_of_the_arguments_give_the_same_table() {
        assert_eq!(cells(&table("#table[A][B]")), [["A"], ["B"]]);
        assert_eq!(cells(&table("#table(columns: 1fr, [A])")), [["A"]]);
        assert_eq!(
            cells(&table("#table(columns: 2, [A], [B], [C])")),
            [["A", "B"], ["C", ""]]
        );
        assert_eq!(cells(&table("#table(columns: 2)")), [["", ""]]);
        let centered = table("#table(columns: 3, align: center, [A])");
        assert!(
            centered
                .columns()
                .iter()
                .all(|column| column.align == Some(CellAlign::Center))
        );
        assert!(centered.to_typst("").contains("align: center,"));
    }

    #[test]
    fn a_table_with_parts_that_the_builder_cannot_edit_is_not_read() {
        for arguments in [
            "columns: 2, table.cell(colspan: 2)[A]",
            "columns: 2, [A], table.hline(), [B]",
            "columns: 2, ..rows",
            "columns: (1fr,) * 2, [A]",
            "columns: 0, [A]",
            "columns: 200, [A]",
            "columns: 9999999999999, [A]",
            "columns: 1, align: center + horizon, [A]",
            "columns: 1, align: (x, y) => left, [A]",
            "columns: 1, [A], // A note\n [B]",
            "columns: 2, table.header([A]), [B]",
            "columns: 1, table.header(repeat: false, [A])",
            "columns: 1, table.footer([A])",
            "columns: 1, \"A\"",
        ] {
            let source = found(&format!("#table({arguments})"));

            assert_eq!(source.table, None, "{arguments}");
        }
    }

    #[test]
    fn a_new_table_has_empty_cells_and_a_header() {
        let table = Table::new(2, 2);

        assert_eq!(
            table.to_typst("  "),
            "table(\n    columns: 2,\n    table.header([], []),\n    [], [],\n  )"
        );
        assert_eq!(cells(&Table::new(0, 0)), [[""]]);
    }

    #[test]
    fn text_that_is_not_correct_markup_shows_as_it_is() {
        for (typed, written) in [
            ("*bold* and $x^2$", "[*bold* and $x^2$]"),
            ("a [b] c", "[a [b] c]"),
            ("https://typst.app", "[https://typst.app]"),
            ("a ] b", "[a \\] b]"),
            ("5 * 3", "[5 \\* 3]"),
            ("$5", "[\\$5]"),
            ("either // or", "[either \\/\\/ or]"),
            ("end \\", "[end \\\\]"),
        ] {
            assert_eq!(cell(typed), written, "{typed}");
            assert!(is_content_block(&cell(typed)), "{typed}");
        }
    }

    #[test]
    fn rows_and_columns_go_in_and_out_at_their_place() {
        let mut table = table(&format!("#{WEIGHTS}"));

        table.insert_row(1);
        table.insert_column(1);
        table.set_cell(1, 1, "New".to_owned());
        table.set_cell(9, 9, "Lost".to_owned());
        assert_eq!(cells(&table)[0], ["*Use*", "", "Weight"]);
        assert_eq!(cells(&table)[1], ["", "New", ""]);
        assert!(table.to_typst("").contains("columns: (auto, auto, 1fr)"));

        table.set_align(1, Some(CellAlign::Center));
        assert!(table.to_typst("").contains("align: (left, center, right)"));

        table.remove_column(0);
        table.remove_row(0);
        assert_eq!(
            cells(&table),
            [["New", ""], ["", "90 g/m²"], ["", "250 g/m²"]]
        );
        assert_eq!(table.columns().len(), 2);
    }

    #[test]
    fn the_last_row_and_the_last_column_stay() {
        let mut table = Table::new(1, 1);

        table.remove_row(0);
        table.remove_column(0);

        assert_eq!(cells(&table), [[""]]);
    }
}
