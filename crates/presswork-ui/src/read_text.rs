use iced::keyboard::Key;
use iced::widget::text::Wrapping;
use iced::widget::text_editor::{Binding, Content, KeyPress, TextEditor};
use iced::{Element, Font};

pub use iced::widget::text_editor::Action;

use crate::{line_height, style};

/// A text that a person can select and copy, but not change.
#[derive(Debug, Clone, Default)]
pub struct ReadText(Content);

impl ReadText {
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self(Content::with_text(text))
    }

    pub fn update(&mut self, action: Action) {
        if !action.is_edit() {
            self.0.perform(action);
        }
    }

    #[must_use]
    pub fn text(&self) -> String {
        self.0.text()
    }

    #[must_use]
    pub fn selected(&self) -> Option<String> {
        self.0.selection().filter(|words| !words.is_empty())
    }

    /// The selection for the clipboard. Without a selection, it is all of the text.
    #[must_use]
    pub fn copied(&self) -> String {
        self.selected().unwrap_or_else(|| self.text())
    }

    pub fn view<'a, Message: Clone + 'a>(
        &'a self,
        size: f32,
        font: Font,
        on_action: impl Fn(Action) -> Message + 'a,
    ) -> Element<'a, Message> {
        TextEditor::new(&self.0)
            .on_action(on_action)
            .key_binding(reading_key)
            .size(size)
            .font(font)
            .line_height(line_height::BODY)
            .wrapping(Wrapping::WordOrGlyph)
            .padding(0)
            .style(style::read_text)
            .into()
    }
}

/// The other keys go to the application, because the text does not change.
fn reading_key<Message>(press: KeyPress) -> Option<Binding<Message>> {
    if matches!(press.key, Key::Named(_)) && press.modifiers.is_empty() {
        return None;
    }
    Binding::from_key_press(press).filter(|binding| {
        matches!(
            binding,
            Binding::Copy | Binding::Select(_) | Binding::SelectAll
        )
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use iced::widget::text_editor::Edit;
    use iced_test::simulator;

    use super::*;
    use crate::{font, font_size};

    #[test]
    fn the_whole_text_is_for_the_clipboard_until_a_part_is_selected() {
        let mut text = ReadText::new("assert 3 == 2\nwhere 3 = pages");
        assert_eq!(text.copied(), "assert 3 == 2\nwhere 3 = pages");

        text.update(Action::SelectLine);

        assert_eq!(text.copied().trim_end(), "assert 3 == 2");
    }

    #[test]
    fn an_edit_changes_nothing() {
        let mut text = ReadText::new("Ink");

        text.update(Action::Edit(Edit::Paste(Arc::new("Red ".to_owned()))));

        assert_eq!(text.copied(), "Ink");
    }

    #[test]
    fn a_double_click_selects_a_word() {
        let mut text = ReadText::new("assert");
        let actions: Vec<Action> = {
            let mut ui = simulator(text.view(font_size::SMALL, font::MONO, |action| action));
            ui.point_at(iced::Point::new(10.0, 8.0));
            let click = iced_test::simulator::click();
            ui.simulate(click);
            let click = iced_test::simulator::click();
            ui.simulate(click);
            ui.into_messages().collect()
        };

        for action in actions {
            text.update(action);
        }

        assert_eq!(text.0.selection().as_deref(), Some("assert"));
    }

    #[test]
    fn a_letter_goes_to_the_application() {
        let text = ReadText::new("Ink");
        let mut ui = simulator(text.view(font_size::SMALL, font::MONO, |action| action));
        ui.point_at(iced::Point::new(10.0, 8.0));
        let click = iced_test::simulator::click();
        ui.simulate(click);

        ui.typewrite("x");

        assert!(!ui.into_messages().any(|action| action.is_edit()));
    }
}
