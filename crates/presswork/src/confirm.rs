use iced::Element;
use iced::alignment::Vertical;
use iced::widget::row;
use presswork_ui::widget::small_button;
use presswork_ui::{space as gap, style};
use uuid::Uuid;

use crate::i18n::Localizer;

/// Holds the one thing that waits for a second click, because its action
/// cannot be undone.
#[derive(Debug, Default)]
pub(crate) struct Asked(Option<Uuid>);

impl Asked {
    pub(crate) fn is(&self, id: Uuid) -> bool {
        self.0 == Some(id)
    }

    /// The first click asks. The second click on the same thing confirms.
    pub(crate) fn confirms(&mut self, id: Uuid) -> bool {
        let confirmed = self.is(id);
        self.0 = (!confirmed).then_some(id);
        confirmed
    }

    pub(crate) fn cancel(&mut self) {
        self.0 = None;
    }
}

/// Cancel is at the right, where the first button was. A double click then
/// does not confirm.
pub(crate) fn question<'a, M: Clone + 'a>(
    localizer: &Localizer,
    words: String,
    confirm: M,
    cancel: M,
) -> Element<'a, M> {
    row![
        small_button(words, style::danger).on_press(confirm),
        small_button(localizer.text("confirm-cancel"), style::secondary).on_press(cancel),
    ]
    .spacing(gap::S)
    .align_y(Vertical::Center)
    .into()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    const ONE: Uuid = Uuid::from_u128(1);
    const TWO: Uuid = Uuid::from_u128(2);

    #[test]
    fn only_a_second_click_on_the_same_thing_confirms() {
        let mut asked = Asked::default();

        assert!(!asked.confirms(ONE));
        assert!(!asked.confirms(TWO));
        assert!(asked.is(TWO) && !asked.is(ONE));
        assert!(asked.confirms(TWO));
        assert!(!asked.is(TWO));

        assert!(!asked.confirms(ONE));
        asked.cancel();
        assert!(!asked.confirms(ONE));
    }

    #[test]
    fn the_question_has_one_button_for_each_answer() {
        for (words, answer) in [("Revoke the token", true), ("Cancel", false)] {
            let question = question(
                &Localizer::english(),
                "Revoke the token".to_owned(),
                true,
                false,
            );
            let mut ui = simulator(question);

            ui.click(words).unwrap();

            assert_eq!(ui.into_messages().collect::<Vec<_>>(), [answer]);
        }
    }
}
