//! The one form of all lists that select the content of a page at their right.

use iced::alignment::Vertical;
use iced::widget::{Column, button, column, container, row, space};
use iced::{Element, Fill, Padding};

use crate::icon::{Icon, icon};
use crate::widget::{group_title, list_title, scrollable, text};
use crate::{size, space as gap, style};

/// The text of a panel starts here. The highlight of a row starts nearer to the edge.
const TEXT: f32 = gap::M;
const ROWS: f32 = gap::XS;

pub struct Sidebar<'a, Message> {
    title: String,
    list: Column<'a, Message>,
}

impl<'a, Message: Clone + 'a> Sidebar<'a, Message> {
    #[must_use]
    pub fn new(title: String) -> Self {
        Self {
            title,
            list: column![],
        }
    }

    /// Starts a new group of rows.
    #[must_use]
    pub fn group(mut self, words: String) -> Self {
        let place = Padding::from([gap::M, TEXT - ROWS]).bottom(gap::XS);
        self.list = self.list.push(container(list_title(words)).padding(place));
        self
    }

    #[must_use]
    pub fn item(
        self,
        shape: Option<Icon>,
        words: String,
        is_selected: bool,
        message: Message,
    ) -> Self {
        self.row(item(shape, words, is_selected, message))
    }

    /// A row that is more than an [`item`], such as one with a menu.
    #[must_use]
    pub fn row(mut self, row: impl Into<Element<'a, Message>>) -> Self {
        self.list = self.list.push(row);
        self
    }

    /// A different part, such as a list to choose from.
    #[must_use]
    pub fn push(mut self, part: impl Into<Element<'a, Message>>) -> Self {
        self.list = self
            .list
            .push(container(part).padding([0.0, TEXT - ROWS]).width(Fill));
        self
    }

    #[must_use]
    pub fn view(self) -> Element<'a, Message> {
        let title = container(group_title(self.title))
            .padding([0.0, TEXT])
            .center_y(size::HEADER);
        let list = container(self.list.push(space().height(gap::S))).padding([0.0, ROWS]);
        column![title, scrollable(list).height(Fill)]
            .width(size::PANEL)
            .into()
    }
}

/// A row of a sidebar. A click on each part of it selects it.
pub fn item<'a, Message: Clone + 'a>(
    shape: Option<Icon>,
    words: String,
    is_selected: bool,
    message: Message,
) -> Element<'a, Message> {
    let words = row![]
        .push(shape.map(|shape| icon(shape).size(size::ICON).style(style::muted)))
        .push(text(words))
        .spacing(gap::S)
        .align_y(Vertical::Center);
    button(words)
        .width(Fill)
        .padding([gap::XS + gap::XXS, TEXT - ROWS])
        .style(style::list_item(is_selected))
        .on_press(message)
        .into()
}

#[cfg(test)]
mod tests {
    use iced::Point;
    use iced_test::simulator::{Simulator, click};

    use super::*;

    fn sidebar() -> Simulator<'static, &'static str> {
        iced_test::simulator(
            Sidebar::new("Administration".to_owned())
                .group("Organization".to_owned())
                .item(Some(Icon::Users), "Members".to_owned(), true, "members")
                .item(Some(Icon::Mail), "Invites".to_owned(), false, "invites")
                .view(),
        )
    }

    #[test]
    fn the_empty_end_of_a_row_selects_it() {
        let mut ui = sidebar();
        let row = ui.find("Invites").unwrap().bounds();
        let end = Point::new(size::PANEL - gap::M, row.center_y());

        ui.point_at(end);
        ui.simulate(click());

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), ["invites"]);
    }

    #[test]
    fn the_title_and_the_groups_start_at_one_line() {
        let mut ui = sidebar();

        let title = ui.find("Administration").unwrap().bounds().x;
        let group = ui.find("Organization").unwrap().bounds().x;

        assert!((title - group).abs() < 0.01);
        assert!((title - TEXT).abs() < 0.01);
    }
}
