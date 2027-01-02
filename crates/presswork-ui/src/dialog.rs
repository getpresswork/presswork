//! The one form of all dialogs: a title, the content, and the buttons at the end.

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{Column, column, container, opaque, row, space as gap};
use iced::{Element, Fill, Padding};

use crate::control::WithKeys as _;
use crate::entrance::{Ground, entrance};
use crate::footer::with_footer;
use crate::movable::movable;
use crate::widget::{Look, dialog_button, note, scrollbar, title};
use crate::{focus, form, space, style};

/// The distance between the edge of a dialog and its text.
const EDGE: f32 = space::L;
/// The place of the scroll bar at the right of the content, which is always free.
const BAR: f32 = space::M;
/// The width of a list that selects the content at its right. The content then starts where the
/// fields of a form start.
const LIST: f32 = form::LABEL - space::S;
/// The height that the row of the buttons keeps for the problem of an answer: two lines of it.
const PROBLEM: f32 = 32.0;
/// The height of a form or a list that scrolls, if the window has the room.
pub const SCROLLS: f32 = 480.0;

/// The width of a dialog. In a small window, a dialog is as wide as the window permits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    /// A question, or a form with one to five fields. The labels are above the fields.
    Question,
    /// A form with its labels at the left, or a list.
    Form,
    /// Two parts next to each other, or a tool.
    Wide,
    /// A form or a picture next to a second picture.
    Full,
}

impl Width {
    #[must_use]
    pub const fn pixels(self) -> f32 {
        match self {
            Self::Question => 420.0,
            Self::Form => 560.0,
            Self::Wide => 720.0,
            Self::Full => 960.0,
        }
    }
}

pub struct Dialog<'a, Message> {
    width: Width,
    is_aside: bool,
    body: Column<'a, Message>,
    above_the_buttons: Vec<Element<'a, Message>>,
    beside_the_buttons: Option<Element<'a, Message>>,
    keeps_a_problem: bool,
    problem: Option<Element<'a, Message>>,
    buttons: Vec<Element<'a, Message>>,
}

impl<'a, Message: 'a> Dialog<'a, Message> {
    #[must_use]
    pub fn new(words: String, width: Width) -> Self {
        let body = column![at_the_edge(title(words))].spacing(space::M);
        Self {
            width,
            is_aside: false,
            body,
            above_the_buttons: Vec::new(),
            beside_the_buttons: None,
            keeps_a_problem: false,
            problem: None,
            buttons: Vec::new(),
        }
    }

    /// The dialog stands at the left and leaves the window clear, so that a person sees what
    /// it changes.
    #[must_use]
    pub fn aside(mut self) -> Self {
        self.is_aside = true;
        self
    }

    /// One or two sentences below the title. Use them only if the dialog is not clear without
    /// them.
    #[must_use]
    pub fn about(self, words: String) -> Self {
        self.push(note(words))
    }

    #[must_use]
    pub fn push(mut self, part: impl Into<Element<'a, Message>>) -> Self {
        self.body = self.body.push(at_the_edge(part));
        self
    }

    #[must_use]
    pub fn push_maybe(self, part: Option<impl Into<Element<'a, Message>>>) -> Self {
        match part {
            Some(part) => self.push(part),
            None => self,
        }
    }

    /// Content that scrolls if it is higher than `height` or than the window. Its right edge
    /// stays above the right edge of the buttons, with and without a scroll bar.
    #[must_use]
    pub fn scrolls(mut self, content: impl Into<Element<'a, Message>>, height: f32) -> Self {
        let padding = Padding::ZERO.left(EDGE).right(EDGE - BAR);
        let content = container(content).padding(Padding::ZERO.right(BAR));
        self.body = self.body.push(
            container(floating(content))
                .padding(padding)
                .max_height(height),
        );
        self
    }

    /// Rows with a padding of [`space::S`] at their sides. Their text starts below the title,
    /// and only their highlight is nearer to the edge.
    #[must_use]
    pub fn rows(mut self, rows: impl Into<Element<'a, Message>>, height: f32) -> Self {
        let rows = container(rows).padding(Padding::ZERO.right(space::S));
        let padding = Padding::ZERO.left(EDGE - space::S);
        self.body = self.body.push(
            container(floating(rows))
                .padding(padding)
                .max_height(height),
        );
        self
    }

    /// A list at the left, and the content for its selected row at the right. As in
    /// [`Dialog::rows`], the text of the list starts below the title. The content starts at
    /// the height of the first text in the list.
    #[must_use]
    pub fn list_and_content(
        mut self,
        list: impl Into<Element<'a, Message>>,
        content: impl Into<Element<'a, Message>>,
    ) -> Self {
        let parts = row![
            container(list).width(LIST),
            container(content)
                .padding(Padding::ZERO.top(space::XS))
                .width(Fill)
        ];
        self.body = self.body.push(
            container(parts.spacing(space::L))
                .padding(Padding::ZERO.left(EDGE - space::S).right(EDGE)),
        );
        self
    }

    /// A line above the buttons that is always in view, such as the tools of a table.
    #[must_use]
    pub fn above_the_buttons(mut self, part: Option<impl Into<Element<'a, Message>>>) -> Self {
        self.above_the_buttons.extend(part.map(Into::into));
        self
    }

    #[must_use]
    pub fn beside_the_buttons(mut self, part: impl Into<Element<'a, Message>>) -> Self {
        self.beside_the_buttons = Some(part.into());
        self
    }

    /// The problem of an answer, such as a file that the disk refused. It is at the left of the
    /// buttons. The dialog keeps the place also without a problem, so that nothing moves when
    /// the problem comes and goes.
    #[must_use]
    pub fn problem(mut self, part: Option<impl Into<Element<'a, Message>>>) -> Self {
        self.keeps_a_problem = true;
        self.problem = part.map(Into::into);
        self
    }

    /// A button with its own content, such as one that copies.
    #[must_use]
    pub fn push_button(mut self, button: impl Into<Element<'a, Message>>) -> Self {
        self.buttons.push(button.into());
        self
    }

    /// Fills the window, with the dialog on it. A person can move the dialog, as [`movable`]
    /// describes.
    #[track_caller]
    pub fn view(self) -> Element<'a, Message> {
        let room = self
            .keeps_a_problem
            .then(|| gap::vertical().height(PROBLEM));
        let problem = self.problem.map_or_else(
            || Element::from(gap::horizontal()),
            |problem| container(problem).width(Fill).into(),
        );
        let buttons = row![]
            .push(self.beside_the_buttons)
            .push(room)
            .push(problem)
            .extend(self.buttons)
            .spacing(space::S)
            .align_y(Vertical::Center);
        let footer = Column::with_children(self.above_the_buttons)
            .push(buttons)
            .spacing(space::M)
            .width(Fill);
        let card = container(with_footer(self.body, at_the_edge(footer)))
            .padding([EDGE, 0.0])
            .width(self.width.pixels())
            .style(style::popup);
        let card = movable(entrance(card, Ground::Dialog));
        if self.is_aside {
            let card = card.align_x(Horizontal::Left).padding(space::XL);
            return opaque(container(card).id(focus::DIALOG));
        }
        opaque(
            container(card.padding(space::L))
                .id(focus::DIALOG)
                .style(style::scrim),
        )
    }
}

impl<'a, Message: Clone + 'a> Dialog<'a, Message> {
    /// The button that leaves the dialog without a change. It is the first one.
    #[must_use]
    pub fn leave(self, words: String, message: impl Into<Option<Message>>) -> Self {
        self.button(words, style::secondary, message)
    }

    #[must_use]
    pub fn other(self, words: String, message: impl Into<Option<Message>>) -> Self {
        self.button(words, style::secondary, message)
    }

    /// The button for the purpose of the dialog. A dialog has one or none, and it is the last
    /// button.
    #[must_use]
    pub fn main(self, words: String, message: impl Into<Option<Message>>) -> Self {
        self.button(words, style::primary, message)
    }

    /// The main button, if it deletes something.
    #[must_use]
    pub fn deletes(self, words: String, message: impl Into<Option<Message>>) -> Self {
        self.button(words, style::danger, message)
    }

    fn button(self, words: String, look: Look, message: impl Into<Option<Message>>) -> Self {
        let button = dialog_button(words, look).on_press_maybe(message.into());
        self.push_button(button.with_keys())
    }
}

fn at_the_edge<'a, Message: 'a>(part: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(part).padding([0.0, EDGE]).width(Fill).into()
}

fn floating<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    iced::widget::scrollable(content)
        .direction(iced::widget::scrollable::Direction::Vertical(scrollbar()))
        .style(style::scroll)
        .width(Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use iced::{Rectangle, Size};
    use iced_test::Simulator;
    use iced_test::selector::id;

    use super::*;
    use crate::widget::{field, text};

    #[derive(Debug, Clone, PartialEq)]
    enum Message {
        Leave,
        Save,
    }

    fn named<'a>(name: &'static str, lines: u16) -> Element<'a, Message> {
        container(text("Ink"))
            .id(name)
            .width(Fill)
            .height(20 * u32::from(lines))
            .into()
    }

    fn dialog<'a>(lines: u16) -> Dialog<'a, Message> {
        Dialog::new("Paper".to_owned(), Width::Form)
            .scrolls(named("form", lines), SCROLLS)
            .leave("Cancel".to_owned(), Message::Leave)
            .main("Save".to_owned(), Message::Save)
    }

    fn ui(dialog: Dialog<'_, Message>, size: Size) -> Simulator<'_, Message> {
        Simulator::with_size(iced::Settings::default(), size, dialog.view())
    }

    fn bounds(ui: &mut Simulator<'_, Message>, name: &'static str) -> Rectangle {
        ui.find(id(name)).unwrap().bounds()
    }

    const WINDOW: Size = Size::new(1280.0, 800.0);

    #[test]
    fn a_problem_of_the_answer_moves_nothing() {
        let with = |problem: Option<&'static str>| {
            let mut ui = ui(
                dialog(2).problem(problem.map(crate::widget::problem)),
                WINDOW,
            );
            let form = bounds(&mut ui, "form");
            let save = ui.find("Save").unwrap().bounds();
            (form, save)
        };

        let calm = with(None);

        assert_eq!(with(Some("The disk is full.")), calm);
        let two_lines =
            "The server did not answer in the time that it has for one request. Try it again.";
        assert_eq!(with(Some(two_lines)), calm);
    }

    #[test]
    fn a_problem_of_the_answer_is_at_the_left_of_the_buttons() {
        let mut ui = ui(
            dialog(2).problem(Some(crate::widget::problem("The disk is full."))),
            WINDOW,
        );

        let problem = ui.find("The disk is full.").unwrap().bounds();
        let cancel = ui.find("Cancel").unwrap().bounds();

        assert!(problem.x + problem.width <= cancel.x);
        assert!(problem.y < cancel.y + cancel.height && cancel.y < problem.y + problem.height);
    }

    #[test]
    fn the_buttons_send_their_messages() {
        for (words, message) in [("Cancel", Message::Leave), ("Save", Message::Save)] {
            let mut ui = ui(dialog(2), WINDOW);

            ui.click(words).unwrap();

            assert_eq!(ui.into_messages().collect::<Vec<_>>(), [message]);
        }
    }

    #[test]
    fn a_button_without_a_message_does_nothing() {
        let dialog = Dialog::new("Paper".to_owned(), Width::Question).main("Save".to_owned(), None);
        let mut ui = ui(dialog, WINDOW);

        ui.click("Save").unwrap();

        assert_eq!(ui.into_messages().count(), 0);
    }

    #[test]
    fn a_form_has_the_same_width_with_and_without_a_scroll_bar() {
        let [short, long] = [2, 100].map(|lines| bounds(&mut ui(dialog(lines), WINDOW), "form"));

        assert!(
            (short.width - long.width).abs() < 0.01,
            "{short:?} {long:?}"
        );
        assert!(
            (short.width - (560.0 - 2.0 * EDGE)).abs() < 0.01,
            "{short:?}"
        );
    }

    #[test]
    fn the_rows_are_wider_than_the_title_by_their_padding() {
        let dialog = Dialog::new("Paper".to_owned(), Width::Form).rows(named("rows", 3), SCROLLS);
        let mut ui = ui(dialog, WINDOW);

        let rows = bounds(&mut ui, "rows");
        let title = ui.find("Paper").unwrap().bounds();

        assert!(
            (rows.x + space::S - title.x).abs() < 0.01,
            "{rows:?} {title:?}"
        );
        assert!(
            (rows.width - (560.0 - 2.0 * space::S)).abs() < 0.01,
            "{rows:?}"
        );
    }

    #[test]
    fn a_list_at_the_left_starts_below_the_title_with_its_text() {
        let dialog = Dialog::new("Paper".to_owned(), Width::Wide)
            .list_and_content(named("list", 3), named("content", 3));
        let mut ui = ui(dialog, WINDOW);

        let title = ui.find("Paper").unwrap().bounds();
        let [list, content] = ["list", "content"].map(|name| bounds(&mut ui, name));

        assert!((list.x + space::S - title.x).abs() < 0.01, "{list:?}");
        assert!(
            (content.x - title.x - form::LABEL).abs() < 0.01,
            "{content:?}"
        );
        let right = title.x + 720.0 - 2.0 * EDGE;
        assert!(
            (content.x + content.width - right).abs() < 0.01,
            "{content:?}"
        );
    }

    #[test]
    fn the_buttons_stay_in_a_low_window() {
        let window = Size::new(640.0, 300.0);
        let mut ui = ui(dialog(100), window);

        let save = ui.find("Save").unwrap().bounds();

        assert!(save.y + save.height < window.height - EDGE, "{save:?}");
    }

    #[test]
    fn a_dialog_aside_stands_at_the_left() {
        let mut ui = ui(dialog(2).aside(), WINDOW);

        let title = ui.find("Paper").unwrap().bounds();

        assert!((title.x - (space::XL + EDGE)).abs() < 1.0, "{title:?}");
    }

    #[test]
    fn a_field_takes_the_focus_of_the_dialog() {
        let part = field::<Message>("", "Ink")
            .id("field")
            .on_input(|_| Message::Save);
        let dialog = Dialog::new("Paper".to_owned(), Width::Question).push(part);
        let mut page = crate::testing::Page::new(dialog.view());

        page.operate(focus::step(focus::Step::First));

        assert_eq!(page.focused(&["field"]), "field");
    }
}
