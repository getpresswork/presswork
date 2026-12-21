use std::ops::Range;

use iced::advanced::widget::operate;
use iced::advanced::widget::operation::focusable::find_focused;
use iced::alignment::Vertical;
use iced::widget::scrollable::Direction;
use iced::widget::{
    Id, button, column, container, opaque, operation, row, space, text, text_input, tooltip,
};
use iced::{Element, Fill, Task};
use presswork_typst::{CellAlign, Table, TableColumn, is_code, table_at};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{checkbox, dialog_button, scrollable, scrollbar, small_button};
use presswork_ui::{font, font_size, size, space as gap};

use crate::chrome;
use crate::i18n::Localizer;

const COLUMNS: usize = 3;
const ROWS: usize = 3;
const CELL_WIDTH: f32 = 160.0;
const BUILDER_WIDTH: f32 = 720.0;
const GRID_HEIGHT: f32 = 360.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 17] = [
    "table-title-new",
    "table-title-edit",
    "table-hint",
    "table-row-add",
    "table-column-add",
    "table-row-remove",
    "table-column-remove",
    "table-header",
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
    Step { from: Id, back: bool },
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
}

impl TableBuilder {
    pub(crate) fn open(text: &str, cursor: usize) -> Option<Self> {
        let Some(found) = table_at(text, cursor) else {
            return Some(Self {
                table: Table::new(COLUMNS, ROWS),
                original: None,
                indent: indent_at(text, cursor),
                changed: false,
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
        })
    }

    pub(crate) fn focus_first() -> Task<Message> {
        focus(0, 0)
    }

    pub(crate) fn step(back: bool) -> Task<Message> {
        operate(find_focused()).map(move |from| Message::Step { from, back })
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
            Message::RemoveRow(row) => self.table.remove_row(row),
            Message::AddColumn => {
                let end = self.table.columns().len();
                self.table.insert_column(end);
                return focus(0, end);
            }
            Message::RemoveColumn(column) => self.table.remove_column(column),
            Message::Below(row, column) => {
                self.grow_to(row + 1);
                return focus(row + 1, column);
            }
            Message::Step { from, back } => {
                let Some((line, column)) = self.next_field(&from, back) else {
                    return Task::none();
                };
                let Some(row) = line.checked_sub(1) else {
                    return operation::focus(field_id(line, column));
                };
                self.grow_to(row);
                return focus(row, column);
            }
            Message::Save | Message::Cancel => {}
        }
        Task::none()
    }

    fn grow_to(&mut self, row: usize) {
        let end = self.table.rows().len();
        if row == end {
            self.table.insert_row(end);
        }
    }

    fn next_field(&self, from: &Id, back: bool) -> Option<(usize, usize)> {
        let columns = self.table.columns().len();
        let fields = columns * (self.table.rows().len() + 1);
        let current =
            (0..fields).find(|field| field_id(field / columns, field % columns) == *from)?;
        let next = if back {
            current.saturating_sub(1)
        } else {
            current + 1
        };
        Some((next / columns, next % columns))
    }

    pub(crate) fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let (title, save) = if self.original.is_some() {
            ("table-title-edit", "table-save")
        } else {
            ("table-title-new", "table-insert")
        };
        let mut content = column![
            text(localizer.text(title))
                .font(font::UI_SEMIBOLD)
                .size(font_size::LARGE),
            text(localizer.text("table-hint"))
                .size(font_size::SMALL)
                .style(style::muted),
            container(self.grid(localizer)).max_height(GRID_HEIGHT),
            self.tools(localizer),
        ]
        .spacing(gap::M);
        if self.changed {
            content = content.push(
                text(localizer.text("table-changed"))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        let buttons = row![
            space::horizontal(),
            dialog_button(localizer.text("table-cancel"), style::secondary)
                .on_press(Message::Cancel),
            dialog_button(localizer.text(save), style::primary)
                .on_press_maybe(self.has_correct_widths().then_some(Message::Save)),
        ]
        .spacing(gap::S);
        let card = container(content.push(buttons))
            .padding(gap::L)
            .max_width(BUILDER_WIDTH)
            .style(style::popup);
        opaque(container(card).center(Fill).style(style::scrim))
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
                    .on_press(Message::Align(column, align)),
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
        cells: &'a [String],
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let is_header = self.table.header && index == 0;
        let removable = self.table.rows().len() > 1;
        row(cells.iter().enumerate().map(|(column, words)| {
            text_input("", words)
                .id(cell_id(index, column))
                .on_input(move |words| Message::Cell(index, column, words))
                .on_submit(Message::Below(index, column))
                .font(if is_header {
                    font::UI_SEMIBOLD
                } else {
                    font::UI
                })
                .width(CELL_WIDTH)
                .padding([gap::XS, gap::S])
                .style(style::field)
                .into()
        }))
        .push(remove_button(
            localizer.text("table-row-remove"),
            removable.then_some(Message::RemoveRow(index)),
        ))
        .spacing(gap::XS)
        .align_y(Vertical::Center)
        .into()
    }

    fn tools(&self, localizer: &Localizer) -> Element<'_, Message> {
        row![
            small_button(localizer.text("table-row-add"), style::secondary)
                .on_press(Message::AddRow),
            small_button(localizer.text("table-column-add"), style::secondary)
                .on_press(Message::AddColumn),
            checkbox(self.table.header)
                .label(localizer.text("table-header"))
                .text_size(font_size::SMALL)
                .on_toggle(Message::Header),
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
            .on_press_maybe(message),
        words,
        tooltip::Position::Top,
    )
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
    fn a_table_with_merged_cells_does_not_open() {
        let text = "#table(columns: 2, table.cell(colspan: 2)[A])";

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
        assert_eq!(builder.table.rows()[0], ["D", ""]);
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

        assert_eq!(builder.next_field(&cell_id(0, 1), false), Some((2, 0)));
        assert_eq!(builder.next_field(&cell_id(1, 0), true), Some((1, 1)));
        assert_eq!(builder.next_field(&cell_id(0, 0), true), Some((0, 1)));
        assert_eq!(builder.next_field(&field_id(0, 0), true), Some((0, 0)));
        assert_eq!(builder.next_field(&Id::new("editor"), false), None);
        let _ = builder.update(Message::Step {
            from: cell_id(1, 1),
            back: false,
        });
        assert_eq!(builder.table.rows().len(), 3);
        let _ = builder.update(Message::Below(0, 0));
        assert_eq!(builder.table.rows().len(), 3);
        let _ = builder.update(Message::Below(2, 0));
        assert_eq!(builder.table.rows().len(), 4);
    }
}
