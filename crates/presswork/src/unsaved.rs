use iced::keyboard::{self, key};
use iced::widget::{column, container, row, space};
use iced::{Element, Event, event, window};
use presswork_ui::control::WithKeys as _;
use presswork_ui::widget::text;
use presswork_ui::{font, font_size, line_height, size, space as gap, style};

use crate::app::Message;
use crate::i18n::{FluentArgs, Localizer};
use presswork_ui::widget::{Look, dialog_button};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Answer {
    Save,
    Discard,
    Cancel,
}

pub(crate) fn view<'a>(localizer: &Localizer, file: &str) -> Element<'a, Message> {
    let mut args = FluentArgs::new();
    args.set("file", file.to_owned());
    let buttons = row![
        space::horizontal(),
        answer(
            localizer.text("unsaved-cancel"),
            Answer::Cancel,
            style::secondary
        ),
        answer(
            localizer.text("unsaved-discard"),
            Answer::Discard,
            style::secondary
        ),
        answer(localizer.text("unsaved-save"), Answer::Save, style::primary),
    ]
    .spacing(gap::S);
    let card = container(
        column![
            text(localizer.format("unsaved-title", &args))
                .font(font::UI_SEMIBOLD)
                .size(font_size::LARGE)
                .line_height(line_height::LARGE),
            text(localizer.text("unsaved-body")).style(style::muted),
            space().height(gap::XS),
            buttons,
        ]
        .spacing(gap::S),
    )
    .padding(gap::L)
    .width(size::DIALOG)
    .style(style::popup);
    presswork_ui::widget::dialog(card)
}

pub(crate) fn dialog_key(
    event: Event,
    status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    let Event::Keyboard(keyboard::Event::KeyPressed { key: pressed, .. }) = event else {
        return None;
    };
    match pressed {
        keyboard::Key::Named(key::Named::Escape) => Some(Message::Unsaved(Answer::Cancel)),
        keyboard::Key::Named(key::Named::Enter) if status == event::Status::Ignored => {
            Some(Message::Unsaved(Answer::Save))
        }
        _ => None,
    }
}

fn answer<'a>(words: String, answer: Answer, look: Look) -> Element<'a, Message> {
    dialog_button(words, look)
        .on_press(Message::Unsaved(answer))
        .with_keys()
}

#[cfg(test)]
mod tests {
    use iced::keyboard::key;
    use iced::{Element, Point, Settings, event, window};
    use iced_test::Simulator;
    use iced_test::simulator::{self, simulator};

    use super::*;
    use crate::app::Message;
    use crate::i18n::Localizer;
    use crate::testing::key_press;

    fn dialog() -> Element<'static, Message> {
        view(&Localizer::english(), "main.typ")
    }

    #[test]
    fn the_dialog_names_the_file_and_the_answers() {
        let mut ui = simulator(dialog());

        for words in [
            "Save the changes to main.typ?",
            "If you do not save, the changes are lost.",
            "Save",
            "Do not save",
            "Cancel",
        ] {
            assert!(ui.find(words).is_ok(), "{words} is not in the dialog");
        }
    }

    #[test]
    fn each_button_sends_its_answer() {
        for (label, answer) in [
            ("Save", Answer::Save),
            ("Do not save", Answer::Discard),
            ("Cancel", Answer::Cancel),
        ] {
            let mut ui = simulator(dialog());

            ui.click(label).unwrap();

            let messages: Vec<Message> = ui.into_messages().collect();
            assert!(
                matches!(messages.as_slice(), [Message::Unsaved(sent)] if *sent == answer),
                "{label}: {messages:?}"
            );
        }
    }

    #[test]
    fn a_click_beside_the_dialog_does_nothing() {
        let mut ui = Simulator::with_size(Settings::default(), (800.0, 600.0), dialog());

        ui.point_at(Point::new(20.0, 20.0));
        let _ = ui.simulate(simulator::click());

        assert_eq!(ui.into_messages().count(), 0);
    }

    #[test]
    fn escape_cancels_and_enter_saves() {
        let id = window::Id::unique();

        assert!(matches!(
            dialog_key(key_press(key::Named::Escape), event::Status::Captured, id),
            Some(Message::Unsaved(Answer::Cancel))
        ));
        assert!(matches!(
            dialog_key(key_press(key::Named::Enter), event::Status::Ignored, id),
            Some(Message::Unsaved(Answer::Save))
        ));
        // Enter on a button with the focus presses only that button.
        assert!(dialog_key(key_press(key::Named::Enter), event::Status::Captured, id).is_none());
        assert!(dialog_key(key_press(key::Named::Tab), event::Status::Ignored, id).is_none());
    }
}
