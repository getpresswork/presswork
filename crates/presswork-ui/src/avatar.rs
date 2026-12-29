//! A circle with the initials of a person.

use iced::widget::text::LineHeight;
use iced::widget::{Text, container};
use iced::{Border, Color, Element};

use crate::color::Colors;
use crate::theme::colors;
use crate::{font, size};

const LETTERS: f32 = 9.0;

/// Shows who a comment or a task belongs to. The same person has the same color in all places.
/// A person without an ID is gray.
#[must_use]
pub fn avatar<'a, M: 'a>(name: &str, person: Option<u128>) -> Element<'a, M> {
    container(
        Text::new(initials(name))
            .size(LETTERS)
            .font(font::UI_SEMIBOLD)
            .line_height(LineHeight::Relative(1.0)),
    )
    .center(size::AVATAR)
    .style(move |theme| {
        let colors = colors(theme);
        container::Style {
            text_color: Some(colors.page),
            background: Some(
                person
                    .map_or(colors.ink_muted, |id| color_of(id, colors))
                    .into(),
            ),
            border: Border {
                radius: (size::AVATAR / 2.0).into(),
                ..Border::default()
            },
            ..container::Style::default()
        }
    })
    .into()
}

#[must_use]
pub fn color_of(person: u128, colors: &Colors) -> Color {
    let index = usize::try_from(person % colors.people.len() as u128).unwrap_or_default();
    colors.people[index]
}

fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let first = words.next();
    first
        .into_iter()
        .chain(words.next_back())
        .filter_map(|word| word.chars().next())
        .flat_map(char::to_uppercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;
    use crate::color::{DARK, LIGHT};

    #[test]
    fn a_name_gives_the_first_letters_of_its_first_and_last_word() {
        assert_eq!(initials("Ann"), "A");
        assert_eq!(initials("Ann Lee"), "AL");
        assert_eq!(initials("ángel van der Berg"), "ÁB");
        assert_eq!(initials("  "), "");
    }

    #[test]
    fn a_circle_has_the_same_size_for_each_name() {
        let width = |name: &str| {
            let mut ui = simulator::<(), _, _>(container(avatar(name, Some(3))).id("person"));
            ui.find(iced_test::selector::id("person"))
                .unwrap()
                .bounds()
                .size()
        };

        assert_eq!(width("Ann"), width("William Morris"));
    }

    #[test]
    fn six_persons_in_sequence_have_six_colors() {
        for colors in [&LIGHT, &DARK] {
            let used: Vec<Color> = (0..6).map(|person| color_of(person, colors)).collect();
            assert!(
                used.iter()
                    .enumerate()
                    .all(|(index, color)| !used[..index].contains(color))
            );
        }
    }
}
