use iced::{Event, keyboard};

/// A key with the command key gives no text.
///
/// A text field of iced takes the character of Ctrl+Comma as typed text, and the shortcut does
/// not run. `AltGr` is Ctrl+Alt on Windows, so these two keys together give text.
pub(crate) fn without_shortcut_text(event: &Event) -> Option<Event> {
    let Event::Keyboard(keyboard::Event::KeyPressed {
        modifiers,
        text: Some(_),
        ..
    }) = event
    else {
        return None;
    };
    if !modifiers.command() || modifiers.alt() {
        return None;
    }
    let mut event = event.clone();
    if let Event::Keyboard(keyboard::Event::KeyPressed { text, .. }) = &mut event {
        *text = None;
    }
    Some(event)
}

#[cfg(test)]
mod tests {
    use iced::keyboard::Modifiers;
    use iced_test::simulator;

    use super::*;
    use crate::wheel::wheel;
    use crate::widget::text_input;

    fn typed(character: &str, modifiers: Modifiers) -> Vec<String> {
        let field = text_input("", "").id("field").on_input(|text| text);
        let mut ui = simulator(wheel(field));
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
}
