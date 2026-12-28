use std::ops::Range;

use iced::advanced::widget::operate;
use iced::alignment::Vertical;
use iced::widget::scrollable::Direction;
use iced::widget::text::Wrapping;
use iced::widget::{Id, button, column, container, operation, row, space, tooltip};
use iced::{Element, Task};
use presswork_typst::{CellAlign, Table, TableCell, TableColumn, is_code, table_at};
use presswork_ui::control::WithKeys as _;
use presswork_ui::focus::{Step, focused, step};
use presswork_ui::footer::with_footer;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{checkbox, dialog_button, scrollable, scrollbar, small_button};
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font, font_size, line_height, size, space as gap};

use crate::chrome;
use crate::i18n::Localizer;

const COLUMNS: usize = 3;
const ROWS: usize = 3;
const CELL_WIDTH: f32 = 160.0;
const BUILDER_WIDTH: f32 = 720.0;
const GRID_HEIGHT: f32 = 360.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 19] = [
    "table-title-new",
    "table-title-edit",
    "table-hint",
    "table-row-add",
    "table-column-add",
    "table-row-remove",
    "table-column-remove",
    "table-header",
    "table-merge",
    "table-merge-hint",
    "table-align-left",
    "table-align-center",
    "table-align-right",
    "table-width",
    "table-cancel",
    "table-insert",
    "table-save",
    "table-changed",
    "table-not-editable",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Cell(usize, usize, String),
    Align(usize, CellAlign),
    Width(usize, String),
    Header(bool),
    AddRow,
    RemoveRow(usize),
    AddColumn,
    RemoveColumn(usize),
    Below(usize, usize),
    ToggleMerge,
    Pick(usize, usize),
    Step { from: Option<Id>, back: bool },
    Save,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    Same,
    Replace(Range<usize>, String),
    Changed,
}

#[derive(Debug)]
struct Original {
    source: String,
    table: Table,
}

#[derive(Debug)]
pub(crate) struct TableBuilder {
    table: Table,
    original: Option<Original>,
    indent: String,
    changed: bool,
    merging: bool,
    picked: Option<(usize, usize)>,
}

impl TableBuilder {
    pub(crate) fn open(text: &str, cursor: usize) -> Option<Self> {
        let Some(found) = table_at(text, cursor) else {
            return Some(Self {
                table: Table::new(COLUMNS, ROWS),
                original: None,
                indent: indent_at(text, cursor),
                changed: false,
                merging: false,
                picked: None,
            });
        };
        let table = found.table?;
        Some(Self {
            original: Some(Original {
                source: text[found.range.clone()].to_owned(),
                table: table.clone(),
            }),
            table,
            indent: indent_at(text, found.range.start),
            changed: false,
            merging: false,
            picked: None,
        })
    }

    pub(crate) fn focus_first() -> Task<Message> {
        focus(0, 0)
    }

    pub(crate) fn step(back: bool) -> Task<Message> {
        operate(focused()).map(move |from| Message::Step { from, back })
    }

    pub(crate) fn outcome(&mut self, text: &str, cursor: usize) -> Outcome {
        let written = self.table.to_typst(&self.indent);
        let Some(original) = &self.original else {
            let hash = if is_code(text, cursor) { "" } else { "#" };
            return Outcome::Replace(cursor..cursor, format!("{hash}{written}"));
        };
        if original.table == self.table {
            return Outcome::Same;
        }
        match table_at(text, cursor) {
            Some(found) if text[found.range.clone()] == original.source => {
                Outcome::Replace(found.range, written)
            }
            _ => {
                self.changed = true;
                Outcome::Changed
            }
        }
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Cell(row, column, text) => self.table.set_cell(row, column, text),
            Message::Align(column, align) => {
                let current = self
                    .table
                    .columns()
                    .get(column)
                    .and_then(|column| column.align);
                self.table
                    .set_align(column, (current != Some(align)).then_some(align));
            }
            Message::Width(column, width) => self.table.set_width(column, &width),
            Message::Header(header) => self.table.header = header,
            Message::AddRow => {
                let end = self.table.rows().len();
                self.table.insert_row(end);
                return focus(end, 0);
            }
            Message::RemoveRow(row) => {
                self.picked = None;
                self.table.remove_row(row);
            }
            Message::AddColumn => {
                let end = self.table.columns().len();
                self.table.insert_column(end);
                return focus(0, end);
            }
            Message::RemoveColumn(column) => {
                self.picked = None;
                self.table.remove_column(column);
            }
            Message::ToggleMerge => {
                self.picked = None;
                self.merging = !self.merging;
            }
            Message::Pick(row, column) => self.pick(row, column),
            Message::Below(row, column) => {
                let below = row + self.table.rows()[row][column].down();
                self.grow_to(below);
                let (row, column) = self.table.owner(below, column).unwrap_or((below, column));
                return focus(row, column);
            }
            Message::Step { from, back } => {
                let cell = from.and_then(|from| self.next_cell(&from, back));
                let Some((row, column)) = cell else {
                    return operate(step(if back { Step::Previous } else { Step::Next }));
                };
                self.grow_to(row);
                return focus(row, column);
            }
            Message::Save | Message::Cancel => {}
        }
        Task::none()
    }

    fn pick(&mut self, row: usize, column: usize) {
        match self.picked.take() {
            None if self.table.rows()[row][column].is_merged() => self.table.split(row, column),
            None => self.picked = Some((row, column)),
            Some(first) if first == (row, column) => {}
            Some(first) => self.table.merge(first, (row, column)),
        }
    }

    fn grow_to(&mut self, row: usize) {
        let end = self.table.rows().len();
        if row == end {
            self.table.insert_row(end);
        }
    }

    /// Tab goes from cell to cell, and makes a row after the last cell. From other
    /// places, and before the first cell, Tab has the order of each dialog.
    fn next_cell(&self, from: &Id, back: bool) -> Option<(usize, usize)> {
        let columns = self.table.columns().len();
        let cells = columns * self.table.rows().len();
        let current = (0..cells).find(|cell| cell_id(cell / columns, cell % columns) == *from)?;
        let is_open =
            |cell: &usize| !self.table.rows()[cell / columns][cell % columns].is_covered();
        let next = if back {
            (0..current).rev().find(is_open)?
        } else {
            (current + 1..cells).find(is_open).unwrap_or(cells)
        };
        Some((next / columns, next % columns))
    }

    pub(crate) fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let (title, save) = if self.original.is_some() {
            ("table-title-edit", "table-save")
        } else {
            ("table-title-new", "table-insert")
        };
        let hint = if self.merging {
            "table-merge-hint"
        } else {
            "table-hint"
        };
        let body = column![
            text(localizer.text(title))
                .font(font::UI_SEMIBOLD)
                .size(font_size::LARGE)
                .line_height(line_height::LARGE),
            text(localizer.text(hint))
                .size(font_size::SMALL)
                .style(style::muted),
            container(self.grid(localizer)).max_height(GRID_HEIGHT),
        ]
        .spacing(gap::M);
        let mut footer = column![self.tools(localizer)].spacing(gap::M);
        if self.changed {
            footer = footer.push(
                text(localizer.text("table-changed"))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        let buttons = row![
            space::horizontal(),
            dialog_button(localizer.text("table-cancel"), style::secondary)
                .on_press(Message::Cancel)
                .with_keys(),
            dialog_button(localizer.text(save), style::primary)
                .on_press_maybe(self.has_correct_widths().then_some(Message::Save))
                .with_keys(),
        ]
        .spacing(gap::S);
        let card = container(with_footer(body, footer.push(buttons)))
            .padding(gap::L)
            .max_width(BUILDER_WIDTH)
            .style(style::popup);
        presswork_ui::widget::dialog(card)
    }

    fn has_correct_widths(&self) -> bool {
        self.table
            .columns()
            .iter()
            .all(TableColumn::has_correct_width)
    }

    fn grid(&self, localizer: &Localizer) -> Element<'_, Message> {
        let columns = self.table.columns().len();
        let heads = row((0..columns).map(|column| self.column_tools(column, localizer)))
            .spacing(gap::XS)
            .align_y(Vertical::Center);
        let rows = self
            .table
            .rows()
            .iter()
            .enumerate()
            .map(|(index, cells)| self.row(index, cells, localizer));
        scrollable(
            container(column![heads].extend(rows).spacing(gap::XS)).padding(iced::Padding {
                right: gap::M,
                bottom: gap::M,
                ..iced::Padding::ZERO
            }),
        )
        .direction(Direction::Both {
            vertical: scrollbar(),
            horizontal: scrollbar(),
        })
        .into()
    }

    fn column_tools(&self, column: usize, localizer: &Localizer) -> Element<'_, Message> {
        let settings = &self.table.columns()[column];
        let mut tools = row![].width(CELL_WIDTH).align_y(Vertical::Center);
        for align in CellAlign::ALL {
            let (symbol, words) = match align {
                CellAlign::Left => (Icon::TextAlignStart, "table-align-left"),
                CellAlign::Center => (Icon::TextAlignCenter, "table-align-center"),
                CellAlign::Right => (Icon::TextAlignEnd, "table-align-right"),
            };
            tools = tools.push(chrome::tip(
                button(icon(symbol).size(size::ICON_SMALL))
                    .padding(gap::XS)
                    .style(style::tab(settings.align == Some(align)))
                    .on_press(Message::Align(column, align))
                    .with_keys(),
                localizer.text(words),
                tooltip::Position::Top,
            ));
        }
        let removable = self.table.columns().len() > 1;
        tools
            .push(chrome::tip(
                text_input("auto", settings.width.as_deref().unwrap_or_default())
                    .id(field_id(0, column))
                    .on_input(move |width| Message::Width(column, width))
                    .size(font_size::SMALL)
                    .padding([gap::XXS, gap::XS])
                    .style(style::field_or_error(settings.has_correct_width())),
                localizer.text("table-width"),
                tooltip::Position::Top,
            ))
            .push(remove_button(
                localizer.text("table-column-remove"),
                removable.then_some(Message::RemoveColumn(column)),
            ))
            .into()
    }

    fn row<'a>(
        &'a self,
        index: usize,
        cells: &'a [TableCell],
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let removable = self.table.rows().len() > 1;
        row(cells
            .iter()
            .enumerate()
            .filter_map(|(column, cell)| self.cell(index, column, cell)))
        .push(remove_button(
            localizer.text("table-row-remove"),
            removable.then_some(Message::RemoveRow(index)),
        ))
        .spacing(gap::XS)
        .align_y(Vertical::Center)
        .into()
    }

    fn cell<'a>(
        &'a self,
        row: usize,
        column: usize,
        cell: &'a TableCell,
    ) -> Option<Element<'a, Message>> {
        if cell.is_covered() {
            let (top, left) = self.table.owner(row, column)?;
            let owner = &self.table.rows()[top][left];
            return (top < row && left == column).then(|| {
                text_input(&owner.text, "")
                    .width(cell_width(owner))
                    .padding([gap::XS, gap::S])
                    .style(style::field)
                    .into()
            });
        }
        if self.merging {
            let look = if self.picked == Some((row, column)) {
                style::primary
            } else {
                style::secondary
            };
            return Some(
                button(text(&cell.text).wrapping(Wrapping::None))
                    .width(cell_width(cell))
                    .padding([gap::XS, gap::S])
                    .clip(true)
                    .style(look)
                    .on_press(Message::Pick(row, column))
                    .with_keys(),
            );
        }
        let is_header = self.table.header && row == 0;
        Some(
            text_input("", &cell.text)
                .id(cell_id(row, column))
                .on_input(move |words| Message::Cell(row, column, words))
                .on_submit(Message::Below(row, column))
                .font(if is_header {
                    font::UI_SEMIBOLD
                } else {
                    font::UI
                })
                .width(cell_width(cell))
                .padding([gap::XS, gap::S])
                .style(style::field)
                .into(),
        )
    }

    fn tools(&self, localizer: &Localizer) -> Element<'_, Message> {
        row![
            small_button(localizer.text("table-row-add"), style::secondary)
                .on_press(Message::AddRow)
                .with_keys(),
            small_button(localizer.text("table-column-add"), style::secondary)
                .on_press(Message::AddColumn)
                .with_keys(),
            small_button(
                localizer.text("table-merge"),
                if self.merging {
                    style::primary
                } else {
                    style::secondary
                }
            )
            .on_press(Message::ToggleMerge)
            .with_keys(),
            checkbox(self.table.header)
                .label(localizer.text("table-header"))
                .text_size(font_size::SMALL)
                .on_toggle_maybe(self.table.can_have_header().then_some(Message::Header))
                .with_keys(),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center)
        .into()
    }
}

fn remove_button<'a>(words: String, message: Option<Message>) -> Element<'a, Message> {
    chrome::tip(
        button(icon(Icon::X).size(size::ICON_SMALL))
            .padding(gap::XS)
            .style(style::ghost)
            .on_press_maybe(message)
            .with_keys(),
        words,
        tooltip::Position::Top,
    )
}

fn cell_width(cell: &TableCell) -> f32 {
    (0..cell.across())
        .map(|_| CELL_WIDTH + gap::XS)
        .sum::<f32>()
        - gap::XS
}

fn field_id(line: usize, column: usize) -> Id {
    Id::from(format!("table-field-{line}-{column}"))
}

fn cell_id(row: usize, column: usize) -> Id {
    field_id(row + 1, column)
}

fn focus(row: usize, column: usize) -> Task<Message> {
    operation::focus(cell_id(row, column))
}

fn indent_at(text: &str, offset: usize) -> String {
    let start = text[..offset].rfind('\n').map_or(0, |end| end + 1);
    text[start..offset]
        .chars()
        .take_while(|character| matches!(character, ' ' | '\t'))
        .collect()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;
    use crate::chrome::fits_smallest_window;

    const TEXT: &str = "One.\n  #table(\n    columns: 2,\n    [A], [B],\n    [C], [D],\n  )\nTwo.";

    fn builder(text: &str, at: &str) -> TableBuilder {
        TableBuilder::open(text, text.find(at).unwrap()).unwrap()
    }

    fn clicked(builder: &TableBuilder, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(builder.view(&localizer));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    fn shows(builder: &TableBuilder, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(builder.view(&localizer)).find(words).is_ok()
    }

    #[test]
    fn each_text_of_the_table_builder_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_new_table_goes_to_the_cursor() {
        let mut builder = builder(TEXT, "Two.");
        assert!(shows(&builder, "Insert a table"));

        let _ = builder.update(Message::Cell(0, 0, "Use".to_owned()));
        let at = TEXT.find("Two.").unwrap();
        let Outcome::Replace(range, written) = builder.outcome(TEXT, at) else {
            panic!("the table is not written");
        };

        assert_eq!(range, at..at);
        assert!(written.starts_with("#table(\n  columns: 3,\n  table.header([Use], [], []),"));
    }

    #[test]
    fn a_new_table_in_code_has_no_hash() {
        let text = "#figure(\n  \n)";
        let mut builder = TableBuilder::open(text, 11).unwrap();

        let Outcome::Replace(_, written) = builder.outcome(text, 11) else {
            panic!("the table is not written");
        };

        assert!(written.starts_with("table(\n    columns: 3,"));
        assert!(written.ends_with("\n  )"));
    }

    #[test]
    fn a_changed_cell_changes_only_the_table_at_the_cursor() {
        let mut builder = builder(TEXT, "C]");
        assert!(shows(&builder, "Edit the table"));

        let _ = builder.update(Message::Cell(1, 0, "New".to_owned()));
        let Outcome::Replace(range, written) = builder.outcome(TEXT, TEXT.find("C]").unwrap())
        else {
            panic!("the table is not written");
        };

        let mut after = TEXT.to_owned();
        after.replace_range(range, &written);
        assert_eq!(after, TEXT.replace("[C]", "[New]"));
    }

    #[test]
    fn a_table_without_a_change_stays_as_it_is() {
        let text = "#table( columns:2,[A],[B] )";
        let mut builder = builder(text, "A]");

        assert_eq!(
            builder.outcome(text, text.find("A]").unwrap()),
            Outcome::Same
        );
    }

    #[test]
    fn a_table_that_a_different_person_changed_is_not_replaced() {
        let mut builder = builder(TEXT, "C]");
        let _ = builder.update(Message::Cell(1, 0, "New".to_owned()));
        let now = TEXT.replace("[D]", "[E]");

        let outcome = builder.outcome(&now, now.find("C]").unwrap());

        assert_eq!(outcome, Outcome::Changed);
        assert!(shows(
            &builder,
            "A different person changed this table. Close this window, and open the table again."
        ));
    }

    #[test]
    fn a_table_with_lines_of_its_own_does_not_open() {
        let text = "#table(columns: 2, table.hline(), [A])";

        assert!(TableBuilder::open(text, 3).is_none());
    }

    #[test]
    fn the_buttons_add_rows_and_columns_and_change_the_header() {
        let mut builder = builder(TEXT, "A]");

        for label in ["Add a row", "Add a column", "The first row is the header"] {
            for message in clicked(&builder, label) {
                let _ = builder.update(message);
            }
        }

        assert_eq!(builder.table.rows().len(), 3);
        assert_eq!(builder.table.columns().len(), 3);
        assert!(builder.table.header);
        let _ = builder.update(Message::RemoveRow(0));
        let _ = builder.update(Message::RemoveColumn(0));
        let texts: Vec<_> = builder.table.rows()[0]
            .iter()
            .map(|cell| cell.text.as_str())
            .collect();
        assert_eq!(texts, ["D", ""]);
    }

    #[test]
    fn a_table_with_an_incorrect_width_cannot_be_saved() {
        let mut builder = builder(TEXT, "A]");

        let _ = builder.update(Message::Width(0, "wide".to_owned()));
        assert!(clicked(&builder, "Save").is_empty());
        let _ = builder.update(Message::Width(0, "4cm".to_owned()));

        assert!(matches!(clicked(&builder, "Save")[..], [Message::Save]));
    }

    #[test]
    fn two_clicks_merge_cells_and_one_click_divides_them_again() {
        let mut builder = builder(TEXT, "A]");
        for message in clicked(&builder, "Merge cells") {
            let _ = builder.update(message);
        }

        for label in ["A", "C"] {
            for message in clicked(&builder, label) {
                let _ = builder.update(message);
            }
        }
        assert_eq!(builder.table.rows()[0][0].text, "A C");
        assert_eq!(builder.table.rows()[0][0].down(), 2);
        assert_eq!(builder.table.owner(1, 0), Some((0, 0)));
        for message in clicked(&builder, "A C") {
            let _ = builder.update(message);
        }

        assert!(!builder.table.rows()[0][0].is_merged());
        assert_eq!(builder.picked, None);
    }

    #[test]
    fn a_second_click_on_the_same_cell_picks_nothing() {
        let mut builder = builder(TEXT, "A]");

        let _ = builder.update(Message::Pick(0, 0));
        assert_eq!(builder.picked, Some((0, 0)));
        let _ = builder.update(Message::Pick(0, 0));

        assert_eq!(builder.picked, None);
        assert!(!builder.table.rows()[0][0].is_merged());
    }

    #[test]
    fn tab_does_not_stop_at_a_covered_cell() {
        let mut builder = builder(TEXT, "A]");
        builder.table.merge((0, 1), (1, 1));

        assert_eq!(builder.next_cell(&cell_id(1, 0), false), Some((2, 0)));
        builder.table.merge((0, 0), (0, 1));
        assert_eq!(builder.next_cell(&cell_id(0, 0), true), None);
    }

    #[test]
    fn a_second_click_on_an_alignment_removes_it() {
        let mut builder = builder(TEXT, "A]");

        let _ = builder.update(Message::Align(1, CellAlign::Right));
        assert_eq!(builder.table.columns()[1].align, Some(CellAlign::Right));
        let _ = builder.update(Message::Align(1, CellAlign::Right));

        assert_eq!(builder.table.columns()[1].align, None);
    }

    #[test]
    fn tab_goes_through_the_cells_and_adds_a_row_after_the_last_cell() {
        let mut builder = builder(TEXT, "A]");

        assert_eq!(builder.next_cell(&cell_id(0, 1), false), Some((1, 0)));
        assert_eq!(builder.next_cell(&cell_id(1, 0), true), Some((0, 1)));
        assert_eq!(builder.next_cell(&cell_id(0, 0), true), None);
        assert_eq!(builder.next_cell(&field_id(0, 0), true), None);
        let _ = builder.update(Message::Step {
            from: Some(cell_id(1, 1)),
            back: false,
        });
        assert_eq!(builder.table.rows().len(), 3);
        let _ = builder.update(Message::Below(0, 0));
        assert_eq!(builder.table.rows().len(), 3);
        let _ = builder.update(Message::Below(2, 0));
        assert_eq!(builder.table.rows().len(), 4);
    }

    #[test]
    fn the_smallest_window_shows_the_buttons() {
        let localizer = Localizer::english();
        let rows = "    [A], [B],\n".repeat(30);
        let builder = builder(&format!("#table(\n    columns: 2,\n{rows})"), "[A]");

        for words in ["Add a row", "Cancel", "Save"] {
            assert!(
                fits_smallest_window(builder.view(&localizer), words),
                "{words}"
            );
        }
    }
}
