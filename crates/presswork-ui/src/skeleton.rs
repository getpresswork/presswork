use std::iter;

use iced::widget::{Column, Container, column, container, row, space};
use iced::{Element, Length};

use crate::{font_size, line_height, radius, size, space as gap, style};

/// The name of each skeleton in the interface.
pub const ID: &str = "skeleton";

const LINES: [[u16; 2]; 3] = [[11, 9], [8, 12], [13, 7]];
const WHOLE: u16 = 20;

/// The place of a list while its data loads. Each row has the height of a row of
/// the list, so nothing moves when the data is there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Skeleton {
    rows: usize,
    lines: usize,
    padding: [f32; 2],
    gap: f32,
    mark: Option<Mark>,
}

/// What is before the text of each row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Person,
    Book,
    CheckBox,
}

/// A list of rows with one line of text.
#[must_use]
pub fn skeleton(rows: usize) -> Skeleton {
    Skeleton {
        rows,
        lines: 1,
        padding: [0.0, 0.0],
        gap: gap::S,
        mark: None,
    }
}

/// One line of small text.
#[must_use]
pub fn line<'a, Message: 'a>() -> Element<'a, Message> {
    container(bar(font_size::SMALL, LINES[0][1])).id(ID).into()
}

/// One line of small text that ends at the right edge.
#[must_use]
pub fn line_at_the_end<'a, Message: 'a>() -> Element<'a, Message> {
    let width = LINES[0][1];
    container(row![
        space().width(Length::FillPortion(WHOLE - width)),
        letters(font_size::SMALL).width(Length::FillPortion(width))
    ])
    .center_y(line_height::BODY_PIXELS)
    .id(ID)
    .into()
}

impl Skeleton {
    /// The lines of each row. The first line has the size of body text, and each
    /// other line has the size of small text.
    #[must_use]
    pub fn lines(mut self, lines: usize) -> Self {
        self.lines = lines;
        self
    }

    /// The space around the text of a row: above and below it, and at its sides.
    #[must_use]
    pub fn padding(mut self, padding: [f32; 2]) -> Self {
        self.padding = padding;
        self
    }

    /// The space between two rows.
    #[must_use]
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Keeps the place of the mark before the text, so the text does not move to the right later.
    #[must_use]
    pub fn mark(mut self, mark: Mark) -> Self {
        self.mark = Some(mark);
        self
    }

    #[must_use]
    pub fn view<'a, Message: 'a>(self) -> Element<'a, Message> {
        let rows = Column::with_children((0..self.rows).map(|number| self.row(number)));
        container(rows.spacing(self.gap)).id(ID).into()
    }

    fn row<'a, Message: 'a>(self, number: usize) -> Element<'a, Message> {
        let widths = LINES[number % LINES.len()];
        let lines = iter::once(font_size::BODY)
            .chain(iter::repeat(font_size::SMALL))
            .take(self.lines)
            .enumerate()
            .map(|(line, size)| bar(size, widths[line % widths.len()]));
        let mark = self.mark.map(Mark::view);
        let content = row![]
            .push(mark)
            .push(column(lines).spacing(gap::XXS))
            .spacing(gap::M)
            .align_y(iced::Center);
        container(content).padding(self.padding).into()
    }
}

impl Mark {
    fn view<'a, Message: 'a>(self) -> Element<'a, Message> {
        let (width, corner) = match self {
            Self::Person => (size::AVATAR_LARGE, size::AVATAR_LARGE / 2.0),
            Self::Book => (size::AVATAR_LARGE, radius::SMALL),
            Self::CheckBox => (size::CHECK_BOX, radius::SMALL),
        };
        container(space())
            .width(width)
            .height(width)
            .style(move |theme| {
                let style = style::skeleton(theme);
                container::Style {
                    border: style.border.rounded(corner),
                    ..style
                }
            })
            .into()
    }
}

/// A bar in the place of one line of text. The bar has the height of the
/// letters, and the space around it has the height of the line.
fn bar<'a, Message: 'a>(size: f32, width: u16) -> Element<'a, Message> {
    row![
        letters(size).width(Length::FillPortion(width)),
        space().width(Length::FillPortion(WHOLE - width))
    ]
    .height(line_height::BODY_PIXELS)
    .align_y(iced::Center)
    .into()
}

fn letters<'a, Message: 'a>(size: f32) -> Container<'a, Message> {
    container(space()).height(size * 0.7).style(style::skeleton)
}

#[cfg(test)]
mod tests {
    use iced::widget::{button, column};
    use iced_test::selector::id;
    use iced_test::simulator;

    use super::*;
    use crate::widget::text;

    fn heights(list: Element<'_, ()>, waiting: Skeleton) -> (f32, f32) {
        let both = row![
            container(list).id("list"),
            container(waiting.view()).id("waiting").width(200),
        ];
        let mut ui = simulator(both);
        let [list, waiting] =
            ["list", "waiting"].map(|name| ui.find(id(name)).unwrap().bounds().height);
        (list, waiting)
    }

    #[test]
    fn a_row_has_the_height_of_a_line_of_text() {
        let list = column![text("Ink"), text("Paper"), text("Type")].spacing(gap::S);

        let (list, waiting) = heights(list.into(), skeleton(3));

        assert!((list - waiting).abs() < 0.01, "{list} {waiting}");
    }

    #[test]
    fn a_row_with_two_lines_and_padding_has_the_height_of_its_button() {
        let entry = || {
            let words = column![text("Ink"), text("Today").size(font_size::SMALL)];
            button(words.spacing(gap::XXS)).padding([gap::XS, gap::S])
        };
        let list = column![entry(), entry()].spacing(gap::XS);

        let waiting = skeleton(2).lines(2).padding([gap::XS, gap::S]).gap(gap::XS);
        let (list, waiting) = heights(list.into(), waiting);

        assert!((list - waiting).abs() < 0.01, "{list} {waiting}");
    }

    #[test]
    fn a_mark_keeps_the_height_of_a_row_with_two_lines() {
        let plain = skeleton(3).lines(2);

        for mark in [Mark::Person, Mark::Book, Mark::CheckBox] {
            let (with_mark, without) = heights(plain.mark(mark).view(), plain);

            assert!((with_mark - without).abs() < 0.01, "{mark:?}");
        }
    }
}
