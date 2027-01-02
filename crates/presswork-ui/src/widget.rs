use std::borrow::Borrow;

use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::text::IntoFragment;
use iced::widget::{Button, Checkbox, PickList, Scrollable, Text, button};
use iced::{Element, Theme};

pub use crate::field::{TextInput, text_input};
use crate::style::Tone;
use crate::{focus, font, font_size, line_height, size, space, style};

/// With a line of text, a control has a height of 28 pixels in a dialog or a page, and 24
/// pixels in a panel, a list, or a row of tools.
const LARGE_CONTROL: [f32; 2] = [space::XS + space::XXS, space::S];
const SMALL_CONTROL: [f32; 2] = [space::XS, space::S];

pub type Look = fn(&Theme, button::Status) -> button::Style;

pub fn text<'a>(words: impl IntoFragment<'a>) -> Text<'a> {
    Text::new(words).line_height(line_height::BODY)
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

/// The title of a page, or the name of the thing that it shows.
#[must_use]
pub fn page_title<'a>(words: impl IntoFragment<'a>) -> Text<'a> {
    text(words)
        .font(font::UI_SEMIBOLD)
        .size(font_size::TITLE)
        .line_height(line_height::TITLE)
}

/// The title of a section of a page, or of a dialog.
#[must_use]
pub fn title<'a>(words: impl IntoFragment<'a>) -> Text<'a> {
    text(words)
        .font(font::UI_SEMIBOLD)
        .size(font_size::LARGE)
        .line_height(line_height::LARGE)
}

/// The title of a part of a dialog, a form, or a panel.
#[must_use]
pub fn group_title<'a>(words: String) -> Text<'a> {
    text(words).font(font::UI_SEMIBOLD)
}

/// The title above rows of the same kind.
#[must_use]
pub fn list_title<'a>(words: String) -> Text<'a> {
    text(words)
        .font(font::UI_SEMIBOLD)
        .size(font_size::SMALL)
        .style(style::muted)
}

/// A hint, a time, or another text of less importance.
pub fn note<'a>(words: impl IntoFragment<'a>) -> Text<'a> {
    text(words).size(font_size::SMALL).style(style::muted)
}

/// A text about something that is wrong. [`focus::Step::Problem`] finds it.
pub fn problem<'a, Message: 'a>(words: impl IntoFragment<'a>) -> Element<'a, Message> {
    let words = text(words)
        .size(font_size::SMALL)
        .style(style::tone(Tone::Danger));
    focus::problem(words)
}

/// A field in a dialog or a page, as high as a [`dialog_button`].
pub fn field<'a, Message: Clone>(placeholder: &str, value: &str) -> TextInput<'a, Message> {
    text_input(placeholder, value)
        .padding(LARGE_CONTROL)
        .style(style::field)
}

/// A field in a panel, a list, or a row of tools, as high as a [`small_button`].
pub fn small_field<'a, Message: Clone>(placeholder: &str, value: &str) -> TextInput<'a, Message> {
    text_input(placeholder, value)
        .size(font_size::SMALL)
        .padding(SMALL_CONTROL)
        .style(style::field)
}

/// A list to choose from in a dialog or a page, as high as a [`field`].
pub fn choice<'a, T, L, V, Message>(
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
    pick_list(options, selected, on_selected)
        .padding(LARGE_CONTROL)
        .style(style::choice)
        .menu_style(style::choices)
}

/// A list to choose from in a panel, a list, or a row of tools, as high as a [`small_field`].
pub fn small_choice<'a, T, L, V, Message>(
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
    choice(options, selected, on_selected)
        .text_size(font_size::SMALL)
        .padding(SMALL_CONTROL)
}

/// One of a few choices next to each other, such as the views of a list.
#[must_use]
pub fn tab<'a, Message>(words: String, is_selected: bool) -> Button<'a, Message> {
    button(text(words).size(font_size::SMALL))
        .padding(SMALL_CONTROL)
        .style(style::tab(is_selected))
}

/// A tab in a row with a field. It has the height of the field (D508).
#[must_use]
pub fn field_tab<'a, Message>(words: String, is_selected: bool) -> Button<'a, Message> {
    button(text(words).size(font_size::SMALL))
        .padding(LARGE_CONTROL)
        .style(style::tab(is_selected))
}

#[must_use]
pub fn dialog_button<'a, Message>(words: String, look: Look) -> Button<'a, Message> {
    button(text(words))
        .padding([LARGE_CONTROL[0], space::M])
        .style(look)
}

#[must_use]
pub fn small_button<'a, Message>(words: String, look: Look) -> Button<'a, Message> {
    button(text(words).size(font_size::SMALL))
        .padding(SMALL_CONTROL)
        .style(look)
}

#[must_use]
pub fn checkbox<'a, Message>(checked: bool) -> Checkbox<'a, Message> {
    iced::widget::checkbox(checked)
        .size(size::CHECK_BOX)
        .text_line_height(line_height::BODY)
        .style(style::check)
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

    fn heights(controls: [Element<'static, Message>; 4]) -> Vec<f32> {
        let names = ["0", "1", "2", "3"];
        let controls = controls.into_iter().zip(names);
        let controls =
            controls.map(|(control, name)| iced::widget::container(control).id(name).into());
        let mut ui = simulator(iced::widget::row(controls));
        names
            .map(|name| ui.find(id(name)).unwrap().bounds().height)
            .to_vec()
    }

    #[test]
    fn the_controls_of_a_dialog_have_one_height() {
        let heights = heights([
            field("", "Ink").into(),
            choice(["Ink"], Some("Ink"), |_| Message::Pressed).into(),
            dialog_button("Save".to_owned(), style::primary).into(),
            crate::form::tabs(tab("Ink".to_owned(), true)),
        ]);

        assert_eq!(heights, [28.0; 4]);
    }

    #[test]
    fn the_controls_of_a_panel_have_one_height() {
        let heights = heights([
            small_field("", "Ink").into(),
            small_choice(["Ink"], Some("Ink"), |_| Message::Pressed).into(),
            small_button("Save".to_owned(), style::secondary).into(),
            tab("Ink".to_owned(), false).into(),
        ]);

        assert_eq!(heights, [24.0; 4]);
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
