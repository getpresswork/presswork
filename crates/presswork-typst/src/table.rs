use std::ops::Range;

use typst::syntax::{LinkedNode, SyntaxKind, SyntaxNode, parse, parse_code};

const INDENT: &str = "  ";
const MOST_COLUMNS: usize = 64;
const MOST_MERGED_ROWS: usize = 1000;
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
pub struct TableCell {
    pub text: String,
    across: usize,
    down: usize,
    options: Vec<String>,
    covered: bool,
}

impl Default for TableCell {
    fn default() -> Self {
        Self {
            text: String::new(),
            across: 1,
            down: 1,
            options: Vec::new(),
            covered: false,
        }
    }
}

impl TableCell {
    #[must_use]
    pub fn across(&self) -> usize {
        self.across
    }

    #[must_use]
    pub fn down(&self) -> usize {
        self.down
    }

    #[must_use]
    pub fn is_covered(&self) -> bool {
        self.covered
    }

    #[must_use]
    pub fn is_merged(&self) -> bool {
        self.across > 1 || self.down > 1
    }

    fn to_typst(&self) -> String {
        let mut arguments = Vec::new();
        if self.across > 1 {
            arguments.push(format!("colspan: {}", self.across));
        }
        if self.down > 1 {
            arguments.push(format!("rowspan: {}", self.down));
        }
        arguments.extend(self.options.iter().cloned());
        let block = cell(&self.text);
        if arguments.is_empty() {
            return block;
        }
        format!("table.cell({}){block}", arguments.join(", "))
    }
}

/// A horizontal line above the row with this index, or below the last row.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Line {
    row: usize,
    options: String,
}

impl Line {
    fn to_typst(&self) -> String {
        format!("table.hline({})", self.options)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    columns: Vec<TableColumn>,
    rows: Vec<Vec<TableCell>>,
    options: Vec<String>,
    lines: Vec<Line>,
    pub header: bool,
    /// The number of rows of the header, also while the table has none.
    header_rows: usize,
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
            rows: vec![vec![TableCell::default(); columns]; rows.max(1)],
            options: Vec::new(),
            lines: Vec::new(),
            header: true,
            header_rows: 1,
        }
    }

    /// Gives the table a header with this number of rows. Zero removes it.
    pub fn set_header_rows(&mut self, rows: usize) {
        self.header_rows = rows.clamp(1, self.rows.len());
        self.header = rows > 0 && self.can_have_header();
    }

    #[must_use]
    pub fn is_header(&self, row: usize) -> bool {
        self.header && row < self.header_rows
    }

    /// Adds an argument of the table in Typst code, for example `stroke: none`.
    pub fn add_option(&mut self, option: &str) {
        self.options.push(option.to_owned());
    }

    /// Adds an argument of a cell in Typst code, for example `align: center`.
    pub fn add_cell_option(&mut self, row: usize, column: usize, option: &str) {
        self.rows[row][column].options.push(option.to_owned());
    }

    /// Adds a horizontal line above the row, or below the last row. The options are Typst code.
    pub fn add_line(&mut self, row: usize, options: &str) {
        self.lines.push(Line {
            row: row.min(self.rows.len()),
            options: options.to_owned(),
        });
        self.lines.sort_by_key(|line| line.row);
    }

    #[must_use]
    pub fn columns(&self) -> &[TableColumn] {
        &self.columns
    }

    #[must_use]
    pub fn rows(&self) -> &[Vec<TableCell>] {
        &self.rows
    }

    pub fn set_cell(&mut self, row: usize, column: usize, text: String) {
        if let Some(cell) = self.rows.get_mut(row).and_then(|row| row.get_mut(column)) {
            cell.text = text;
        }
    }

    #[must_use]
    pub fn can_have_header(&self) -> bool {
        self.rows[..self.header_rows]
            .iter()
            .enumerate()
            .all(|(row, cells)| cells.iter().all(|cell| row + cell.down <= self.header_rows))
    }

    #[must_use]
    pub fn owner(&self, row: usize, column: usize) -> Option<(usize, usize)> {
        self.owners().find(|&(top, left)| {
            let cell = &self.rows[top][left];
            (top..top + cell.down).contains(&row) && (left..left + cell.across).contains(&column)
        })
    }

    pub fn merge(&mut self, from: (usize, usize), to: (usize, usize)) {
        let (mut top, mut left) = (from.0.min(to.0), from.1.min(to.1));
        let (mut bottom, mut right) = (from.0.max(to.0) + 1, from.1.max(to.1) + 1);
        if bottom > self.rows.len() || right > self.columns.len() {
            return;
        }
        loop {
            let before = (top, left, bottom, right);
            for (row, column) in self.owners() {
                let cell = &self.rows[row][column];
                let (below, after) = (row + cell.down, column + cell.across);
                if row < bottom && top < below && column < right && left < after {
                    (top, left) = (top.min(row), left.min(column));
                    (bottom, right) = (bottom.max(below), right.max(after));
                }
            }
            if before == (top, left, bottom, right) {
                break;
            }
        }
        if self.header && top < self.header_rows && bottom > self.header_rows {
            return;
        }
        let options = std::mem::take(&mut self.rows[top][left].options);
        let mut texts = Vec::new();
        for row in &mut self.rows[top..bottom] {
            for cell in &mut row[left..right] {
                texts.push(std::mem::take(cell).text);
            }
        }
        texts.retain(|text| !text.is_empty());
        self.rows[top][left] = TableCell {
            text: texts.join(" "),
            across: right - left,
            down: bottom - top,
            options,
            covered: false,
        };
        self.cover();
    }

    pub fn split(&mut self, row: usize, column: usize) {
        if let Some(cell) = self.rows.get_mut(row).and_then(|row| row.get_mut(column)) {
            (cell.across, cell.down) = (1, 1);
            self.cover();
        }
    }

    fn owners(&self) -> impl Iterator<Item = (usize, usize)> {
        self.rows.iter().enumerate().flat_map(|(row, cells)| {
            cells
                .iter()
                .enumerate()
                .filter(|(_, cell)| !cell.covered)
                .map(move |(column, _)| (row, column))
        })
    }

    fn cover(&mut self) {
        for cell in self.rows.iter_mut().flatten() {
            cell.covered = false;
        }
        for row in 0..self.rows.len() {
            for column in 0..self.columns.len() {
                let cell = &self.rows[row][column];
                if cell.covered || !cell.is_merged() {
                    continue;
                }
                let (below, after) = (row + cell.down, column + cell.across);
                for covered in &mut self.rows[row..below] {
                    for cell in &mut covered[column..after] {
                        cell.covered = true;
                    }
                }
                self.rows[row][column].covered = false;
            }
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
        let count = self.rows.len();
        let at = at.min(count);
        for line in &mut self.lines {
            if line.row > at || (line.row == at && at == count) {
                line.row += 1;
            }
        }
        if self.header_rows > 1 && at < self.header_rows {
            self.header_rows += 1;
        }
        for (index, row) in self.rows[..at].iter_mut().enumerate() {
            for cell in row.iter_mut().filter(|cell| index + cell.down > at) {
                cell.down += 1;
            }
        }
        self.rows
            .insert(at, vec![TableCell::default(); self.columns.len()]);
        self.cover();
    }

    pub fn remove_row(&mut self, at: usize) {
        if self.rows.len() == 1 || at >= self.rows.len() {
            return;
        }
        for (index, row) in self.rows[..at].iter_mut().enumerate() {
            for cell in row.iter_mut().filter(|cell| index + cell.down > at) {
                cell.down -= 1;
            }
        }
        for (column, mut cell) in self.rows.remove(at).into_iter().enumerate() {
            if cell.down > 1 {
                cell.down -= 1;
                self.rows[at][column] = cell;
            }
        }
        self.cover();
        for line in &mut self.lines {
            if line.row > at {
                line.row -= 1;
            }
        }
        self.lines.dedup();
        if self.header_rows > 1 && at < self.header_rows {
            self.header_rows -= 1;
        }
        self.header_rows = self.header_rows.min(self.rows.len());
        self.header &= self.can_have_header();
    }

    pub fn insert_column(&mut self, at: usize) {
        if self.columns.len() == MOST_COLUMNS {
            return;
        }
        let at = at.min(self.columns.len());
        self.columns.insert(at, TableColumn::default());
        for row in &mut self.rows {
            for (index, cell) in row[..at].iter_mut().enumerate() {
                if index + cell.across > at {
                    cell.across += 1;
                }
            }
            row.insert(at, TableCell::default());
        }
        self.cover();
    }

    pub fn remove_column(&mut self, at: usize) {
        if self.columns.len() == 1 || at >= self.columns.len() {
            return;
        }
        self.columns.remove(at);
        for row in &mut self.rows {
            for (index, cell) in row[..at].iter_mut().enumerate() {
                if index + cell.across > at {
                    cell.across -= 1;
                }
            }
            let mut cell = row.remove(at);
            if cell.across > 1 {
                cell.across -= 1;
                row[at] = cell;
            }
        }
        self.cover();
    }

    #[must_use]
    pub fn to_typst(&self, indent: &str) -> String {
        let mut lines = vec![format!("columns: {}", self.widths())];
        lines.extend(self.alignment().map(|align| format!("align: {align}")));
        lines.extend(self.options.iter().cloned());
        let header_rows = if self.header { self.header_rows } else { 0 };
        let header: Vec<String> = (0..header_rows)
            .flat_map(|row| self.row_to_typst(row))
            .chain(self.lines_above(header_rows).filter(|_| self.header))
            .collect();
        match header.as_slice() {
            [] => {}
            [row] => lines.push(format!("table.header({row})")),
            rows => {
                let rows: String = rows
                    .iter()
                    .flat_map(|row| [indent, INDENT, INDENT, row.as_str(), ",\n"])
                    .collect();
                lines.push(format!("table.header(\n{rows}{indent}{INDENT})"));
            }
        }
        for row in header_rows..self.rows.len() {
            let is_below_header = self.header && row == header_rows;
            lines.extend(self.row_to_typst(row).skip(if is_below_header {
                self.lines_above(row).count()
            } else {
                0
            }));
        }
        if header_rows < self.rows.len() {
            lines.extend(self.lines_above(self.rows.len()));
        }
        let lines: String = lines
            .iter()
            .flat_map(|line| [indent, INDENT, line.as_str(), ",\n"])
            .collect();
        format!("table(\n{lines}{indent})")
    }

    fn lines_above(&self, row: usize) -> impl Iterator<Item = String> {
        self.lines
            .iter()
            .filter(move |line| line.row == row)
            .map(Line::to_typst)
    }

    /// The lines above the row, and its cells.
    fn row_to_typst(&self, row: usize) -> impl Iterator<Item = String> {
        let cells: Vec<String> = self.rows[row]
            .iter()
            .filter(|cell| !cell.covered)
            .map(TableCell::to_typst)
            .collect();
        self.lines_above(row)
            .chain((!cells.is_empty()).then(|| cells.join(", ")))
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
    let mut header: Option<Vec<Item>> = None;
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
            SyntaxKind::FuncCall
                if header.is_none()
                    && cells.is_empty()
                    && callee(&part, text) == Some("table.header") =>
            {
                header = Some(read_items(&part, text)?);
            }
            _ => cells.push(read_item(&part, text)?),
        }
    }
    let count = widths.len();
    let has_header = header.is_some();
    let (mut rows, mut lines) = (Vec::new(), Vec::new());
    if let Some(header) = header {
        let (cells, above) = place(header, count)?;
        if cells.is_empty() || !cells.iter().flatten().all(Option::is_some) {
            return None;
        }
        (rows, lines) = (cells, above);
    }
    let header_rows = rows.len();
    let (below, others) = place(cells, count)?;
    rows.extend(below);
    lines.extend(others.into_iter().map(|line| Line {
        row: line.row + header_rows,
        ..line
    }));
    let mut rows: Vec<Vec<TableCell>> = rows
        .into_iter()
        .map(|row| row.into_iter().map(Option::unwrap_or_default).collect())
        .collect();
    if rows.is_empty() {
        rows.push(vec![TableCell::default(); count]);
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
        lines,
        header: has_header,
        header_rows: header_rows.max(1),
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

enum Item {
    Cell(TableCell),
    /// A horizontal line with its options.
    Line(String),
}

fn read_items(call: &LinkedNode<'_>, text: &str) -> Option<Vec<Item>> {
    arguments(call)?
        .iter()
        .map(|part| read_item(part, text))
        .collect()
}

fn read_item(node: &LinkedNode<'_>, text: &str) -> Option<Item> {
    if callee(node, text) != Some("table.hline") {
        return read_cell(node, text).map(Item::Cell);
    }
    let mut options = Vec::new();
    for part in arguments(node)? {
        let name = part.children().next()?;
        if part.kind() != SyntaxKind::Named || &text[name.range()] == "y" {
            return None;
        }
        options.push(&text[part.range()]);
    }
    Some(Item::Line(options.join(", ")))
}

fn read_cell(node: &LinkedNode<'_>, text: &str) -> Option<TableCell> {
    if node.kind() == SyntaxKind::ContentBlock {
        return Some(TableCell {
            text: content(node, text),
            ..TableCell::default()
        });
    }
    if callee(node, text) != Some("table.cell") {
        return None;
    }
    let mut cell = TableCell::default();
    let mut body = None;
    for part in arguments(node)? {
        match part.kind() {
            SyntaxKind::ContentBlock if body.is_none() => body = Some(content(&part, text)),
            SyntaxKind::Named => {
                let name = part.children().next()?;
                let value = part.children().next_back()?;
                match &text[name.range()] {
                    "colspan" => cell.across = read_span(&value, text, MOST_COLUMNS)?,
                    "rowspan" => cell.down = read_span(&value, text, MOST_MERGED_ROWS)?,
                    "x" | "y" => return None,
                    _ => cell.options.push(text[part.range()].to_owned()),
                }
            }
            _ => return None,
        }
    }
    cell.text = body?;
    Some(cell)
}

fn read_span(value: &LinkedNode<'_>, text: &str, most: usize) -> Option<usize> {
    let count = text[value.range()].parse().ok()?;
    (1..=most).contains(&count).then_some(count)
}

type Grid = Vec<Vec<Option<TableCell>>>;

fn place(items: Vec<Item>, count: usize) -> Option<(Grid, Vec<Line>)> {
    let mut grid: Grid = Vec::new();
    let mut lines = Vec::new();
    let mut index = 0;
    for item in items {
        let cell = match item {
            Item::Cell(cell) => cell,
            Item::Line(options) => {
                // Typst puts the line below the row of the last cell, and below the rows after
                // it that merged cells fill.
                let mut row = if grid.is_empty() {
                    0
                } else {
                    index / count + 1
                };
                if row > 0 && grid[row - 1].iter().any(Option::is_none) {
                    return None;
                }
                while grid
                    .get(row)
                    .is_some_and(|row| row.iter().all(Option::is_some))
                {
                    row += 1;
                }
                lines.push(Line { row, options });
                continue;
            }
        };
        while grid
            .get(index / count)
            .is_some_and(|row| row[index % count].is_some())
        {
            index += 1;
        }
        let (top, left) = (index / count, index % count);
        let (below, after) = (top + cell.down, left + cell.across);
        if after > count {
            return None;
        }
        if grid.len() < below {
            grid.resize(below, vec![None; count]);
        }
        for row in &mut grid[top..below] {
            for place in &mut row[left..after] {
                if place.is_some() {
                    return None;
                }
                *place = Some(TableCell {
                    covered: true,
                    ..TableCell::default()
                });
            }
        }
        grid[top][left] = Some(cell);
    }
    Some((grid, lines))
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
            .map(|row| row.iter().map(|cell| cell.text.as_str()).collect())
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
            "columns: 2, table.cell(colspan: 3)[A]",
            "columns: 2, [A], table.cell(colspan: 2)[B]",
            "columns: 2, table.cell(colspan: 0)[A]",
            "columns: 2, table.cell(rowspan: 9999999999)[A]",
            "columns: 2, table.cell(x: 1)[A]",
            "columns: 2, table.cell(colspan: wide)[A]",
            "columns: 3, [A], table.cell(rowspan: 2)[B], [C], table.cell(colspan: 2)[D]",
            "columns: 2, [A], table.hline(), [B]",
            "columns: 1, [A], table.hline(y: 0)",
            "columns: 1, [A], table.hline(1pt)",
            "columns: 1, [A], table.vline()",
            "columns: 1, table.header(), [A]",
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

    const MERGED: &str = "table(\n  columns: 3,\n  table.header(table.cell(colspan: 2)[Paper], [Feel]),\n  table.cell(rowspan: 2, fill: red)[Text], [90], [Soft],\n  [100], [Firm],\n)";

    #[test]
    fn merged_cells_keep_their_source_after_a_read_and_a_write() {
        let table = table(&format!("#{MERGED}"));

        assert_eq!(
            cells(&table),
            [
                ["Paper", "", "Feel"],
                ["Text", "90", "Soft"],
                ["", "100", "Firm"]
            ]
        );
        assert_eq!(table.owner(0, 1), Some((0, 0)));
        assert_eq!(table.owner(2, 0), Some((1, 0)));
        assert_eq!(table.owner(9, 0), None);
        assert_eq!(table.to_typst(""), MERGED);
    }

    const LINES: &str = "table(\n  columns: 3,\n  stroke: none,\n  table.header(\n    table.hline(),\n    table.cell(rowspan: 2)[Paper], table.cell(colspan: 2)[Weight],\n    table.hline(start: 1, end: 3),\n    [From], [To],\n    table.hline(stroke: 0.4pt),\n  ),\n  [Text], [80], [100],\n  table.hline(stroke: (dash: \"dotted\")),\n  [Cover], [200], [300],\n  table.hline(),\n)";

    #[test]
    fn lines_and_a_header_with_more_rows_keep_their_source_after_a_read_and_a_write() {
        let table = table(&format!("#{LINES}"));

        assert_eq!(
            cells(&table),
            [
                ["Paper", "Weight", ""],
                ["", "From", "To"],
                ["Text", "80", "100"],
                ["Cover", "200", "300"]
            ]
        );
        assert!(table.header && table.can_have_header());
        assert_eq!(table.to_typst(""), LINES);
        let short = "table(\n  columns: 1,\n  table.hline(),\n  [A],\n  table.hline(),\n)";
        assert_eq!(
            super::tests::table(&format!("#{short}")).to_typst(""),
            short
        );
        let header =
            "table(\n  columns: 1,\n  table.header(\n    [A],\n    table.hline(),\n  ),\n)";
        assert_eq!(
            super::tests::table(&format!("#{header}")).to_typst(""),
            header
        );
    }

    #[test]
    fn a_new_table_gets_its_header_its_lines_and_its_options() {
        let mut built = Table::new(3, 4);
        built.set_header_rows(2);
        built.merge((0, 0), (1, 0));
        built.merge((0, 1), (0, 2));
        for (row, texts) in cells(&table(&format!("#{LINES}"))).into_iter().enumerate() {
            for (column, text) in texts.into_iter().enumerate() {
                built.set_cell(row, column, text.to_owned());
            }
        }
        built.add_cell_option(0, 1, "align: center");
        assert!(
            built
                .to_typst("")
                .contains("table.cell(colspan: 2, align: center)[Weight]")
        );
        built.rows[0][1].options.clear();
        built.add_option("stroke: none");
        built.add_line(9, "");
        built.add_line(3, "stroke: (dash: \"dotted\")");
        built.add_line(2, "stroke: 0.4pt");
        built.add_line(1, "start: 1, end: 3");
        built.add_line(0, "");

        assert_eq!(built.to_typst(""), LINES);
        built.set_header_rows(1);
        assert!(!built.header);
        assert!(
            built
                .to_typst("")
                .contains("\n  table.hline(stroke: 0.4pt),\n  [Text]")
        );
    }

    #[test]
    fn a_line_stays_at_its_row_when_other_rows_come_and_go() {
        let rows =
            |table: &Table| -> Vec<usize> { table.lines.iter().map(|line| line.row).collect() };
        let mut table = table(&format!("#{LINES}"));

        table.insert_row(4);
        table.insert_row(2);
        assert_eq!(rows(&table), [0, 1, 2, 4, 6]);
        assert_eq!(table.header_rows, 2);
        table.insert_row(1);
        assert_eq!(rows(&table), [0, 1, 3, 5, 7]);
        assert_eq!(table.header_rows, 3);

        table.remove_row(1);
        table.remove_row(5);
        table.remove_row(2);
        assert_eq!(table.to_typst(""), LINES);
        table.remove_row(0);
        assert_eq!((table.header_rows, table.header), (1, true));
        assert_eq!(rows(&table), [0, 0, 1, 2, 3]);
    }

    #[test]
    fn a_cell_of_the_header_does_not_merge_with_the_rows_below_the_header() {
        let mut table = table(&format!("#{LINES}"));

        table.merge((1, 1), (2, 1));
        assert_eq!(table.to_typst(""), LINES);
        table.merge((0, 0), (1, 2));

        assert_eq!(table.rows()[0][0].text, "Paper Weight From To");
        assert!(table.header && table.can_have_header());
        table.insert_row(2);
        assert_eq!(table.rows()[0][0].down(), 2);
    }

    #[test]
    fn merged_cells_become_one_cell_with_all_the_text() {
        let mut table = table("#table(columns: 3, [A], [B], [C], [D], [], [F])");

        table.merge((1, 1), (0, 0));
        assert_eq!(
            table.to_typst(""),
            "table(\n  columns: 3,\n  table.cell(colspan: 2, rowspan: 2)[A B D], [C],\n  [F],\n)"
        );
        table.merge((1, 2), (1, 1));
        assert_eq!(table.rows()[0][0].across(), 3);
        assert_eq!(table.rows()[0][0].text, "A B D C F");
        assert!(!table.can_have_header());

        let source = table.to_typst("");
        assert_eq!(super::tests::table(&format!("#{source}")), table);
        table.split(0, 0);
        assert_eq!(cells(&table), [["A B D C F", "", ""], ["", "", ""]]);
        assert!(table.rows().iter().flatten().all(|cell| !cell.is_covered()));
    }

    #[test]
    fn a_header_cell_does_not_merge_with_a_cell_below_it() {
        let mut table = Table::new(2, 2);
        let before = table.clone();

        table.merge((0, 0), (1, 0));
        table.merge((0, 0), (5, 5));

        assert_eq!(table, before);
    }

    #[test]
    fn a_row_or_a_column_that_goes_makes_a_merged_cell_smaller() {
        let mut table = table(&format!("#{MERGED}"));

        table.remove_row(1);
        assert_eq!(cells(&table)[1], ["Text", "100", "Firm"]);
        assert!(!table.rows()[1][0].is_merged());
        table.remove_column(0);
        assert_eq!(cells(&table)[0], ["Paper", "Feel"]);
        assert!(!table.rows()[0][0].is_merged());
    }

    #[test]
    fn a_row_or_a_column_in_a_merged_cell_makes_it_larger() {
        let mut table = table(&format!("#{MERGED}"));

        table.insert_row(2);
        table.insert_column(1);

        assert_eq!(table.rows()[1][0].down(), 3);
        assert_eq!(table.rows()[0][0].across(), 3);
        assert_eq!(table.owner(2, 0), Some((1, 0)));
        assert_eq!(table.owner(0, 1), Some((0, 0)));
    }

    #[test]
    fn a_merged_cell_in_a_new_first_row_removes_the_header() {
        let mut table = table(&format!("#{MERGED}"));

        table.remove_row(0);

        assert!(!table.header);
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
