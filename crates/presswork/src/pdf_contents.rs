//! The table of contents of a PDF file in the reader.

use iced::advanced::widget::operate;
use iced::widget::scrollable::Viewport;
use iced::widget::text::Wrapping;
use iced::widget::{Id, button, column, container, responsive, space, tooltip};
use iced::{Element, Fill, Padding, Task};
use presswork_ocr::{Destination, Entry};
use presswork_ui::reveal::reveal_row;
use presswork_ui::rows::Rows;
use presswork_ui::widget::{scrollable, text};
use presswork_ui::{font_size, size, space as gap, style};

use crate::chrome;

pub(crate) const PANEL_WIDTH: f32 = 260.0;
const LIST: &str = "reader-contents-list";
const INDENT: f32 = 14.0;
const DEEPEST_INDENT: usize = 6;
/// A longer title does not fit into its row.
const FITS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Message {
    Toggle,
    Scrolled(f32),
    Go(Destination),
}

impl From<Viewport> for Message {
    fn from(viewport: Viewport) -> Self {
        Self::Scrolled(viewport.absolute_offset().y)
    }
}

#[derive(Debug, Default)]
pub(crate) struct Contents {
    open: bool,
    top: f32,
    current: Option<usize>,
}

impl Contents {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn toggle(&mut self) -> Task<Message> {
        self.open = !self.open;
        self.show_current()
    }

    pub(crate) fn scrolled(&mut self, top: f32) {
        self.top = top;
    }

    /// Marks the entry of the text that the person reads, and keeps it in view.
    pub(crate) fn follow(&mut self, entries: &[Entry], read: Destination) -> Task<Message> {
        let current = entries.iter().rposition(|entry| {
            let place = entry.place;
            place.page < read.page || (place.page == read.page && place.top <= read.top)
        });
        if current == self.current {
            return Task::none();
        }
        self.current = current;
        self.show_current()
    }

    fn show_current(&self) -> Task<Message> {
        match self.current.filter(|_| self.open) {
            Some(current) => {
                let top = rows(current).offset(current);
                operate(reveal_row(Id::new(LIST), top, size::ROW))
            }
            None => Task::none(),
        }
    }

    pub(crate) fn view<'a>(&'a self, entries: &'a [Entry]) -> Element<'a, Message> {
        responsive(move |area| {
            let rows = rows(entries.len());
            let visible = rows.visible(self.top, area.height);
            let shown = visible
                .clone()
                .map(|row| entry_view(&entries[row], self.current == Some(row)));
            let list = column![space().height(rows.offset(visible.start))]
                .extend(shown)
                .push(space().height(rows.below(&visible)));
            scrollable(list.width(Fill))
                .id(LIST)
                .on_scroll(Message::from)
                .width(Fill)
                .height(Fill)
                .into()
        })
        .into()
    }
}

fn rows(count: usize) -> Rows {
    Rows {
        count,
        height: size::ROW,
    }
}

fn entry_view(entry: &Entry, is_current: bool) -> Element<'_, Message> {
    let depth = u8::try_from(entry.depth.min(DEEPEST_INDENT)).unwrap_or(0);
    let title = container(
        text(entry.title.as_str())
            .size(font_size::SMALL)
            .wrapping(Wrapping::None),
    )
    .width(Fill)
    .center_y(Fill)
    .clip(true);
    let row = button(title)
        .width(Fill)
        .height(size::ROW)
        .padding(Padding {
            left: gap::M + f32::from(depth) * INDENT,
            right: gap::S,
            ..Padding::ZERO
        })
        .style(style::list_item(is_current))
        .on_press(Message::Go(entry.place));
    if entry.title.chars().count() <= FITS {
        return row.into();
    }
    chrome::tip(row, entry.title.clone(), tooltip::Position::Right)
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    fn entries() -> Vec<Entry> {
        let entry = |title: &str, depth, page, top| Entry {
            title: title.to_owned(),
            depth,
            place: Destination { page, top },
        };
        vec![
            entry("Paper", 0, 0, 0.0),
            entry("Grain", 1, 2, 300.0),
            entry("Ink", 0, 5, 80.0),
        ]
    }

    #[test]
    fn the_entry_of_the_text_in_view_is_the_current_one() {
        let entries = entries();
        let mut contents = Contents::default();

        for (page, top, current) in [
            (0, 0.0, Some(0)),
            (2, 200.0, Some(0)),
            (2, 300.0, Some(1)),
            (4, 0.0, Some(1)),
            (9, 0.0, Some(2)),
        ] {
            let _ = contents.follow(&entries, Destination { page, top });

            assert_eq!(contents.current, current, "page {page} at {top}");
        }
        let _ = contents.follow(&entries[1..], Destination { page: 0, top: 0.0 });
        assert_eq!(contents.current, None);
    }

    #[test]
    fn a_click_on_an_entry_goes_to_its_place() {
        let entries = entries();
        let contents = Contents::default();
        let mut ui = simulator(contents.view(&entries));

        let _ = ui.click("Ink").unwrap();

        assert_eq!(
            ui.into_messages().collect::<Vec<_>>(),
            [Message::Go(Destination { page: 5, top: 80.0 })]
        );
    }

    #[test]
    fn a_long_table_of_contents_draws_only_the_rows_in_view() {
        let many: Vec<Entry> = (0..2_000)
            .map(|page| Entry {
                title: format!("Chapter {page}"),
                depth: 0,
                place: Destination { page, top: 0.0 },
            })
            .collect();
        let mut contents = Contents::default();
        assert!(simulator(contents.view(&many)).find("Chapter 0").is_ok());

        contents.scrolled(1_000.0 * size::ROW);

        let mut ui = simulator(contents.view(&many));
        assert!(ui.find("Chapter 1000").is_ok());
        assert!(ui.find("Chapter 0").is_err());
    }
}
