use std::borrow::Borrow;

use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::text::IntoFragment;
use iced::widget::{
    Button, Checkbox, PickList, Scrollable, Text, TextInput, button, container, opaque,
};
use iced::{Element, Theme};

use crate::entrance::{Ground, entrance};
use crate::movable::movable;
use crate::{focus, font_size, line_height, size, space, style};

pub type Look = fn(&Theme, button::Status) -> button::Style;

pub fn text<'a>(words: impl IntoFragment<'a>) -> Text<'a> {
    Text::new(words).line_height(line_height::BODY)
}

#[must_use]
pub fn text_input<'a, Message: Clone>(placeholder: &str, value: &str) -> TextInput<'a, Message> {
    TextInput::new(placeholder, value).line_height(line_height::BODY)
}

pub fn pick_list<'a, T, L, V, Message>(
    options: L,
    selected: Option<V>,
    on_selected: impl Fn(T) -> Message + 'a,
) -> PickList<'a, T, L, V, Message>
where
    T: ToString + PartialEq + Clone + 'a,
    L: Borrow<[T]> + 'a,
    V: Borrow<T> + 'a,
    Message: Clone,
{
    PickList::new(options, selected, on_selected).text_line_height(line_height::BODY)
}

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
    iced::widget::checkbox(checked)
        .text_line_height(line_height::BODY)
        .style(style::check)
}

/// A card on the scrim. A person can move it, as [`movable`] tells.
#[track_caller]
pub fn dialog<'a, Message: 'a>(card: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    opaque(
        container(movable(entrance(card, Ground::Dialog)).padding(space::L))
            .id(focus::DIALOG)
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
    use iced::Event;
    use iced::keyboard::{self, Modifiers};
    use iced_test::selector::id;
    use iced_test::simulator;

    use super::*;
    use crate::testing::Page;

    #[derive(Debug, Clone, PartialEq)]
    enum Message {
        Pressed,
    }

    #[test]
    fn a_line_has_the_same_height_in_body_text_and_in_small_text() {
        for size in [font_size::SMALL, font_size::BODY] {
            let mut ui = simulator::<Message, _, _>(text("Ink").size(size));

            let height = ui.find("Ink").unwrap().bounds().height;

            assert!((height - 16.0).abs() < 0.01, "{size}: {height}");
        }
    }

    #[test]
    fn a_field_and_a_small_button_with_the_same_padding_have_one_height() {
        let field = container(
            text_input::<Message>("", "Ink")
                .size(font_size::SMALL)
                .padding([space::XS, space::S]),
        )
        .id("field");
        let button = container(small_button("Add".to_owned(), style::secondary)).id("button");
        let mut ui = simulator(iced::widget::row![field, button]);

        let [field, button] =
            ["field", "button"].map(|name| ui.find(id(name)).unwrap().bounds().height);

        assert!((field - button).abs() < 0.01, "{field} {button}");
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
    fn the_focus_goes_to_the_field_of_a_dialog() {
        let field = text_input::<Message>("", "Ink")
            .id("field")
            .on_input(|_| Message::Pressed);
        let mut page = Page::new(dialog(field));

        page.operate(focus::step(focus::Step::First));

        assert_eq!(page.focused(&["field"]), "field");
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

    fn typed(character: &str, modifiers: Modifiers) -> Vec<String> {
        let field = text_input("", "").id("field").on_input(|text| text);
        let mut ui = iced_test::simulator(field);
        ui.click(iced_test::selector::id("field")).unwrap();
        let key = keyboard::Key::Character(character.into());
        ui.simulate([Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Comma),
            location: keyboard::Location::Standard,
            modifiers,
            text: Some(character.into()),
            repeat: false,
        })]);
        ui.into_messages().collect()
    }

    #[test]
    fn a_shortcut_does_not_type_its_character() {
        assert_eq!(typed(",", Modifiers::COMMAND), Vec::<String>::new());
        assert_eq!(typed(",", Modifiers::empty()), [","]);
        assert_eq!(typed("@", Modifiers::CTRL | Modifiers::ALT), ["@"]);
    }

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn a_shortcut_with_alt_does_not_type_its_character() {
        assert_eq!(typed("5", Modifiers::ALT), Vec::<String>::new());
    }
}
