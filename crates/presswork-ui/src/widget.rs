use iced::Theme;
use iced::widget::{Button, button, text};

use crate::{font_size, space};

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

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;
    use crate::style;

    #[derive(Debug, Clone, PartialEq)]
    enum Message {
        Pressed,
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
