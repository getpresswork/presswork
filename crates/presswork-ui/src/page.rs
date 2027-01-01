//! The one form of all pages: the title with its controls, and the content over the full width.

use iced::advanced::layout::Node;
use iced::alignment::{Horizontal, Vertical};
use iced::widget::scrollable::Direction;
use iced::widget::{Column, Row, Scrollable, column, container, row, rule};
use iced::{Element, Fill, Padding, Point, Size};

use crate::arranged::arranged;
use crate::avatar::large_book;
use crate::widget::{note, page_title, scrollable, scrollbar, text, title};
use crate::{space, style};

/// On a large screen, the content stops here, so that a person can follow a row with the eye.
pub const WIDTH: f32 = 1240.0;
/// The distance between the edge of a page and its content.
pub const EDGE: f32 = space::XL;
/// A title with one line is as high as the controls at its right.
#[cfg(test)]
const HEAD: f32 = 28.0;
const ROW_EDGE: f32 = space::XS + space::XXS;
const BELOW_THE_HEAD: Padding = Padding {
    top: 0.0,
    right: EDGE,
    bottom: EDGE,
    left: EDGE,
};
/// The width for the name of a fact.
const FACT_NAME: f32 = 104.0;
/// The distance between the edge of a row that opens something and its text.
const IN_A_ROW: f32 = space::S;

pub struct Page<'a, Message> {
    title: Row<'a, Message>,
    controls: Vec<Element<'a, Message>>,
    above: Option<Column<'a, Message>>,
    content: Column<'a, Message>,
    is_still: bool,
    name: Option<&'static str>,
}

impl<'a, Message: 'a> Page<'a, Message> {
    #[must_use]
    pub fn new(words: String) -> Self {
        Self {
            title: row![container(page_title(words)).padding([space::XXS, 0.0])]
                .spacing(space::S)
                .align_y(Vertical::Center),
            controls: Vec::new(),
            above: None,
            content: column![].spacing(space::XL),
            is_still: false,
            name: None,
        }
    }

    /// A fact next to the title, such as the number of the rows.
    #[must_use]
    pub fn beside_the_title(mut self, fact: impl Into<Element<'a, Message>>) -> Self {
        self.title = self.title.push(fact);
        self
    }

    /// A page of one book. The title is the mark of the book and its name.
    #[must_use]
    pub fn of_book(name: &str) -> Self {
        let mut page = Self::new(name.to_owned());
        page.title = row![large_book(name), page.title]
            .spacing(space::M)
            .align_y(Vertical::Top);
        page
    }

    /// A control at the right end of the title. The one that closes the page is the last one.
    #[must_use]
    pub fn control(mut self, control: impl Into<Element<'a, Message>>) -> Self {
        self.controls.push(control.into());
        self
    }

    /// A part that stays below the title while the content scrolls.
    #[must_use]
    pub fn above(mut self, part: impl Into<Element<'a, Message>>) -> Self {
        let above = self.above.unwrap_or_else(|| column![].spacing(space::M));
        self.above = Some(above.push(part));
        self
    }

    #[must_use]
    pub fn above_maybe(self, part: Option<impl Into<Element<'a, Message>>>) -> Self {
        match part {
            Some(part) => self.above(part),
            None => self,
        }
    }

    #[must_use]
    pub fn push(mut self, part: impl Into<Element<'a, Message>>) -> Self {
        self.content = self.content.push(part);
        self
    }

    #[must_use]
    pub fn push_maybe(mut self, part: Option<impl Into<Element<'a, Message>>>) -> Self {
        self.content = self.content.push(part.map(Into::into));
        self
    }

    /// The content does not scroll, because a part of it does.
    #[must_use]
    pub fn still(mut self) -> Self {
        self.is_still = true;
        self
    }

    /// The name for a command that scrolls the content.
    #[must_use]
    pub fn named(mut self, name: &'static str) -> Self {
        self.name = Some(name);
        self
    }

    #[must_use]
    pub fn view(self) -> Element<'a, Message> {
        let title = row![container(self.title).width(Fill)]
            .extend(self.controls)
            .spacing(space::S)
            .align_y(Vertical::Top);
        let head = column![title]
            .push(self.above)
            .spacing(space::M)
            .width(Fill);
        let head = container(head.max_width(WIDTH))
            .padding(Padding::new(EDGE).bottom(space::M))
            .center_x(Fill);
        let content: Element<'a, Message> = if self.is_still {
            container(self.content.width(Fill).max_width(WIDTH).height(Fill))
                .padding(BELOW_THE_HEAD)
                .center_x(Fill)
                .height(Fill)
                .into()
        } else {
            let content = below(self.content, BELOW_THE_HEAD);
            match self.name {
                Some(name) => content.id(name).into(),
                None => content.into(),
            }
        };
        column![head, content].into()
    }
}

/// A page without a title. The scroll bar is in the margin, so the content keeps its width.
#[must_use]
pub fn scrolls<'a, Message: 'a>(content: Column<'a, Message>) -> Element<'a, Message> {
    below(content, Padding::new(EDGE)).into()
}

fn below<'a, Message: 'a>(
    content: Column<'a, Message>,
    around: Padding,
) -> Scrollable<'a, Message> {
    let content = container(content.width(Fill).max_width(WIDTH))
        .padding(around)
        .width(Fill)
        .align_x(Horizontal::Center);
    scrollable(content)
        .direction(Direction::Vertical(scrollbar()))
        .width(Fill)
        .height(Fill)
}

/// A part of a page, with its title and the controls for it.
pub struct Section<'a, Message> {
    title: Row<'a, Message>,
    controls: Vec<Element<'a, Message>>,
    content: Column<'a, Message>,
}

impl<'a, Message: 'a> Section<'a, Message> {
    #[must_use]
    pub fn new(words: String) -> Self {
        Self {
            title: row![title(words)]
                .spacing(space::S)
                .align_y(Vertical::Center),
            controls: Vec::new(),
            content: column![].spacing(space::S),
        }
    }

    /// A fact next to the title, such as the number of the rows.
    #[must_use]
    pub fn beside_the_title(mut self, fact: impl Into<Element<'a, Message>>) -> Self {
        self.title = self.title.push(fact);
        self
    }

    #[must_use]
    pub fn control(mut self, control: impl Into<Element<'a, Message>>) -> Self {
        self.controls.push(control.into());
        self
    }

    #[must_use]
    pub fn push(mut self, part: impl Into<Element<'a, Message>>) -> Self {
        self.content = self.content.push(part);
        self
    }

    #[must_use]
    pub fn push_maybe(mut self, part: Option<impl Into<Element<'a, Message>>>) -> Self {
        self.content = self.content.push(part.map(Into::into));
        self
    }
}

impl<'a, Message: 'a> From<Section<'a, Message>> for Element<'a, Message> {
    fn from(section: Section<'a, Message>) -> Self {
        let head = row![container(section.title).width(Fill)]
            .extend(section.controls)
            .spacing(space::S)
            .align_y(Vertical::Center);
        column![head, section.content].spacing(space::S).into()
    }
}

/// Rows of facts and controls, with a line between two rows. A list whose rows open something
/// has no lines, because the row under the pointer has a background.
pub fn table<'a, Message: 'a>(
    rows: impl IntoIterator<Item = Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut table = column![].width(Fill);
    for (index, row) in rows.into_iter().enumerate() {
        let line = (index > 0).then(|| rule::horizontal(1).style(style::hairline));
        table = table
            .push(line)
            .push(container(row).padding([ROW_EDGE, 0.0]).width(Fill));
    }
    table.into()
}

/// Rows that open something. Their text is in line with the title, and only the background of
/// the row under the pointer is nearer to the edge.
pub fn rows<'a, Message: 'a>(
    rows: impl IntoIterator<Item = Element<'a, Message>>,
) -> Element<'a, Message> {
    let rows = Column::with_children(rows).width(Fill).into();
    arranged(vec![rows], |parts, most| {
        let wider = Size::new(most.width + 2.0 * IN_A_ROW, most.height);
        let rows = parts.layout(0, wider).move_to(Point::new(-IN_A_ROW, 0.0));
        let size = Size::new(most.width, rows.size().height);
        Node::with_children(size, vec![rows])
    })
}

/// A fact about a thing: its name at the left, and its value next to it.
pub fn fact<'a, Message: 'a>(
    name: String,
    value: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![note(name).width(FACT_NAME), container(value).width(Fill)]
        .spacing(space::S)
        .align_y(Vertical::Top)
        .into()
}

/// Facts below each other. Their values start at one place.
#[must_use]
pub fn about<'a, Message: 'a>(
    facts: impl IntoIterator<Item = Element<'a, Message>>,
) -> Column<'a, Message> {
    Column::with_children(facts).spacing(space::XS)
}

/// A table of names and values. The values are at the right.
pub fn facts<'a, Message: 'a>(
    facts: impl IntoIterator<Item = (String, Element<'a, Message>)>,
) -> Element<'a, Message> {
    table(facts.into_iter().map(|(name, value)| {
        row![text(name).style(style::muted).width(Fill), value]
            .spacing(space::M)
            .align_y(Vertical::Center)
            .into()
    }))
}

#[cfg(test)]
mod tests {
    use iced::Size;
    use iced_test::simulator::Simulator;

    use super::*;
    use crate::widget::dialog_button;

    fn drawn(page: Page<'static, ()>, width: f32) -> Simulator<'static, ()> {
        Simulator::with_size(
            iced::Settings::default(),
            Size::new(width, 600.0),
            page.view(),
        )
    }

    fn members() -> Page<'static, ()> {
        Page::new("Members".to_owned())
            .control(dialog_button("Close".to_owned(), style::secondary))
            .push(text("Ann"))
    }

    #[test]
    fn a_page_uses_the_full_width() {
        let mut ui = drawn(members(), 1000.0);
        let title = ui.find("Members").unwrap().bounds();
        let close = ui.find("Close").unwrap().bounds();

        assert!((title.x - EDGE).abs() < 0.01);
        assert!((1000.0 - EDGE - close.x - close.width - space::M).abs() < 0.01);
    }

    #[test]
    fn a_long_title_does_not_cover_the_content() {
        let long = "Some researches on flame, and on the light of a candle".to_owned();
        let page = Page::new(long.clone())
            .control(dialog_button("Close".to_owned(), style::secondary))
            .push(text("Ann"));
        let mut ui = drawn(page, 400.0);

        let title = ui.find(long).unwrap().bounds();
        let close = ui.find("Close").unwrap().bounds();
        let content = ui.find("Ann").unwrap().bounds();

        assert!(title.height > 40.0, "{title:?}");
        assert!(title.y + title.height <= content.y, "{content:?}");
        assert!(title.x + title.width <= close.x, "{close:?}");
        assert!((close.center_y() - EDGE - HEAD / 2.0).abs() < 0.51);
    }

    #[test]
    fn the_name_of_a_fact_is_level_with_the_first_line_of_its_value() {
        let versions = "0.3.4, 0.3.3, 0.3.2, 0.3.1, 0.3.0, 0.2.9, 0.2.8, 0.2.7";
        let fact: Element<'static, ()> = fact("Versions".to_owned(), text(versions));
        let mut ui = Simulator::with_size(iced::Settings::default(), Size::new(240.0, 200.0), fact);

        let name = ui.find("Versions").unwrap().bounds();
        let value = ui.find(versions).unwrap().bounds();

        assert!(value.height > 2.0 * name.height - 0.01, "{value:?}");
        assert!((value.y - name.y).abs() < 0.01);
        assert!((value.x - name.x - FACT_NAME - space::S).abs() < 0.01);
    }

    #[test]
    fn the_title_is_level_with_its_controls() {
        let mut ui = drawn(members(), 1000.0);

        let title = ui.find("Members").unwrap().bounds();
        let close = ui.find("Close").unwrap().bounds();

        assert!((title.center_y() - close.center_y()).abs() < 0.51);
        assert!((title.center_y() - EDGE - HEAD / 2.0).abs() < 0.51);
    }

    #[test]
    fn the_content_of_a_page_stops_at_its_largest_width() {
        let mut ui = drawn(members(), 2000.0);

        let title = ui.find("Members").unwrap().bounds();

        assert!((title.x - (2000.0 - WIDTH) / 2.0).abs() < 0.01);
    }

    #[test]
    fn the_first_row_has_one_place_on_a_page_that_scrolls_and_on_one_that_does_not() {
        let top = |page: Page<'static, ()>| {
            let mut ui = drawn(page, 1000.0);
            ui.find("Ann").unwrap().bounds()
        };

        assert_eq!(top(members()), top(members().still()));
    }

    #[test]
    fn a_page_with_only_a_short_text_shows_it_below_the_title() {
        for page in [members(), members().still()] {
            let mut ui = drawn(page, 1000.0);
            let title = ui.find("Members").unwrap().bounds();
            let words = ui.find("Ann").unwrap().bounds();

            assert!((words.x - title.x).abs() < 0.01);
        }
    }

    #[test]
    fn a_control_does_not_move_the_content() {
        let top = |page: Page<'static, ()>| {
            let mut ui = drawn(page, 1000.0);
            ui.find("Ann").unwrap().bounds().y
        };
        let without = Page::new("Members".to_owned()).push(text("Ann"));

        assert!((top(members()) - top(without)).abs() < 0.01);
    }

    #[test]
    fn a_long_page_keeps_the_width_of_its_content() {
        let left = |rows: usize| {
            let rows = (0..rows).map(|_| text("Ink").into());
            let page = Page::new("Members".to_owned())
                .control(dialog_button("Close".to_owned(), style::secondary))
                .push(table(rows));
            let mut ui = drawn(page, 1000.0);
            ui.find("Close").unwrap().bounds().x
        };

        assert!((left(1) - left(100)).abs() < 0.01);
    }

    #[test]
    fn the_values_of_a_table_end_at_the_right() {
        let values = ["3", "412 MB"].map(|value| ("Files".to_owned(), text(value).into()));
        let table: Element<'_, ()> = facts(values);
        let mut ui =
            Simulator::with_size(iced::Settings::default(), Size::new(400.0, 200.0), table);

        for value in ["3", "412 MB"] {
            let place = ui.find(value).unwrap().bounds();
            assert!((place.x + place.width - 400.0).abs() < 0.01, "{value}");
        }
    }
}
