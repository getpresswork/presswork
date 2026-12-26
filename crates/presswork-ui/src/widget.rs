use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{Button, Checkbox, Scrollable, button, container, opaque, text};
use iced::{Element, Fill, Theme};

use crate::entrance::{Ground, entrance};
use crate::{focus, font_size, size, space, style};

pub type Look = fn(&Theme, button::Status) -> button::Style;

#[must_use]
pub fn dialog_button<'a, Message>(words: String, look: Look) -> Button<'a, Message> {
    button(text(words))
        .padding([space::XS + space::XXS, space::M])
        .style(look)
}

#[must_use]
pub fn small_button<'a, Message>(words: String, look: Look) -> Button<'a, Message> {
    button(text(words).size(font_size::SMALL))
        .padding([space::XS, space::S])
        .style(look)
}

#[must_use]
pub fn checkbox<'a, Message>(checked: bool) -> Checkbox<'a, Message> {
    iced::widget::checkbox(checked).style(style::check)
}

pub fn dialog<'a, Message: 'a>(card: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    opaque(
        container(entrance(card, Ground::Dialog))
            .id(focus::DIALOG)
            .center(Fill)
            .style(style::scrim),
    )
}

pub fn scrollable<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
) -> Scrollable<'a, Message> {
    iced::widget::scrollable(content)
        .direction(Direction::Vertical(scrollbar().spacing(space::XS)))
        .style(style::scroll)
}

#[must_use]
pub fn scrollbar() -> Scrollbar {
    Scrollbar::new()
        .width(size::SCROLLBAR)
        .scroller_width(size::SCROLLBAR)
        .margin(space::XXS)
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    enum Message {
        Pressed,
    }

    #[test]
    fn a_scrollbar_does_not_cover_the_content() {
        let edge = |rows: usize| {
            let row = || iced::widget::row![iced::widget::space::horizontal(), text("Cite")];
            let list = iced::widget::column((0..rows).map(|_| Element::<Message>::from(row())));
            let mut ui = simulator(iced::widget::container(scrollable(list)).height(60));
            ui.find("Cite").unwrap().bounds().x
        };

        assert!(edge(40) + size::SCROLLBAR <= edge(1));
    }

    #[test]
    fn a_dialog_button_and_a_small_button_show_their_words_and_send_their_message() {
        for button in [
            dialog_button("Save".to_owned(), style::primary),
            small_button("Save".to_owned(), style::secondary),
        ] {
            let mut ui = simulator(button.on_press(Message::Pressed));

            ui.click("Save").unwrap();

            assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Message::Pressed]);
        }
    }
}
