//! The marks of a person and of a book: their initials, on a color of their own.

use iced::widget::text::LineHeight;
use iced::widget::{Text, container};
use iced::{Border, Color, Element, Theme};

use crate::color::{Colors, mix};
use crate::icon::{Icon, icon};
use crate::theme::colors;
use crate::{font, font_size, radius, size};

const LETTERS: f32 = 9.0;
const LONGEST_NUMBER: usize = 2;
const TINT: f32 = 0.14;

/// Shows who a comment or a task belongs to. The same person has the same color in all places.
/// A person without an ID is gray.
#[must_use]
pub fn avatar<'a, M: 'a>(name: &str, person: Option<u128>) -> Element<'a, M> {
    circle(name, person, size::AVATAR, LETTERS)
}

/// The mark of a person in a row with two lines.
#[must_use]
pub fn large_avatar<'a, M: 'a>(name: &str, person: Option<u128>) -> Element<'a, M> {
    circle(name, person, size::AVATAR_LARGE, font_size::CAPTION)
}

fn circle<'a, M: 'a>(name: &str, person: Option<u128>, width: f32, letters: f32) -> Element<'a, M> {
    mark(initials(name), width, letters)
        .style(move |theme| {
            let colors = colors(theme);
            let color = person.map_or(colors.ink_muted, |id| color_of(id, colors));
            style(colors.page, color, width / 2.0)
        })
        .into()
}

/// The mark of a change that no person made, such as a command on the server.
#[must_use]
pub fn server<'a, M: 'a>() -> Element<'a, M> {
    container(icon(Icon::Server).size(size::ICON_SMALL))
        .center(size::AVATAR)
        .style(|theme| {
            let colors = colors(theme);
            style(colors.page, colors.ink_muted, size::AVATAR / 2.0)
        })
        .into()
}

/// Shows which book a task or a row belongs to. The same book has the same color in all places.
#[must_use]
pub fn book<'a, M: 'a>(name: &str) -> Element<'a, M> {
    square(name, size::AVATAR, LETTERS)
}

/// The mark of a book in a row with two lines.
#[must_use]
pub fn large_book<'a, M: 'a>(name: &str) -> Element<'a, M> {
    square(name, size::AVATAR_LARGE, font_size::SMALL)
}

fn square<'a, M: 'a>(name: &str, width: f32, letters: f32) -> Element<'a, M> {
    let book = number_of(name);
    mark(letters_of(name), width, letters)
        .style(move |theme| {
            let colors = colors(theme);
            let color = color_of(book, colors);
            style(color, mix(colors.page, color, TINT), radius::SMALL)
        })
        .into()
}

fn mark<'a, M: 'a>(words: String, width: f32, letters: f32) -> iced::widget::Container<'a, M> {
    let words = Text::new(words)
        .size(letters)
        .font(font::UI_SEMIBOLD)
        .line_height(LineHeight::Relative(1.0));
    container(words).center(width)
}

fn style(letters: Color, ground: Color, corner: f32) -> container::Style {
    container::Style {
        text_color: Some(letters),
        background: Some(ground.into()),
        border: Border {
            radius: corner.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// The ground of an item that belongs to a person, such as a task in a calendar.
pub fn tint(person: Option<u128>) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let colors = colors(theme);
        let ground = person.map_or(colors.hover, |id| {
            mix(colors.page, color_of(id, colors), TINT)
        });
        style(colors.ink, ground, radius::SMALL)
    }
}

/// The part of a bar that a book has reached.
pub fn fill_of_book(name: &str) -> impl Fn(&Theme) -> container::Style + use<> {
    let book = number_of(name);
    move |theme| {
        let colors = colors(theme);
        style(colors.ink, color_of(book, colors), radius::SMALL)
    }
}

/// A book of this computer has no ID, so its name gives the color. This is the FNV-1a hash with
/// the last step of `MurmurHash3`, so similar names have different numbers. The number must stay
/// the same in each version.
fn number_of(name: &str) -> u128 {
    let start: u64 = 0xcbf2_9ce4_8422_2325;
    let hash = name.bytes().fold(start, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    let mixed = (hash ^ (hash >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd);
    u128::from(mixed ^ (mixed >> 33))
}

/// The first letters of the first two words that start with a capital letter, so "Atlas of
/// Presses" is "AP". A name without two such words gives its first and last word.
fn letters_of(name: &str) -> String {
    let letters = || {
        name.split_whitespace()
            .filter_map(|word| word.chars().find(|letter| letter.is_alphanumeric()))
    };
    let mut capitals = letters().filter(|letter| !letter.is_lowercase());
    let (first, second) = match (capitals.next(), capitals.next()) {
        (Some(first), Some(second)) => (Some(first), Some(second)),
        _ => (letters().next(), letters().skip(1).last()),
    };
    first
        .into_iter()
        .chain(second)
        .flat_map(char::to_uppercase)
        .collect()
}

#[must_use]
pub fn color_of(person: u128, colors: &Colors) -> Color {
    let index = usize::try_from(person % colors.people.len() as u128).unwrap_or_default();
    colors.people[index]
}

/// The first letters of the first and the last word. A short number at the end stays complete, so
/// "Reader 12" and "Reader 17" are different.
#[must_use]
pub fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let first = words
        .next()
        .into_iter()
        .flat_map(|word| word.chars().take(1));
    let last = words.next_back().unwrap_or_default();
    let is_number = last.len() <= LONGEST_NUMBER && last.chars().all(|sign| sign.is_ascii_digit());
    let kept = if is_number { LONGEST_NUMBER } else { 1 };
    first
        .chain(last.chars().take(kept))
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
        assert_eq!(initials("Reader 7"), "R7");
        assert_eq!(initials("Reader 17"), "R17");
        assert_eq!(initials("Reader 1751"), "R1");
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
    fn the_marks_of_a_row_with_two_lines_are_larger() {
        let width = |mark: Element<'static, ()>| {
            let mut ui = simulator(container(mark).id("mark"));
            ui.find(iced_test::selector::id("mark"))
                .unwrap()
                .bounds()
                .width
        };

        assert_eq!(width(avatar("Ann", Some(3))), width(book("Field Notes")));
        assert_eq!(
            width(large_avatar("Ann", Some(3))),
            width(large_book("Field Notes"))
        );
        assert!(width(large_book("Field Notes")) > width(book("Field Notes")));
    }

    #[test]
    fn a_book_shows_the_letters_of_its_important_words() {
        assert_eq!(letters_of("Field Notes"), "FN");
        assert_eq!(letters_of("Atlas of Presses"), "AP");
        assert_eq!(letters_of("Historia de la imprenta"), "HI");
        assert_eq!(letters_of("field-notes"), "F");
        assert_eq!(letters_of("“Ink”"), "I");
        assert_eq!(letters_of(""), "");
    }

    #[test]
    fn a_book_keeps_its_color_and_two_books_can_differ() {
        assert_eq!(number_of("Field Notes"), number_of("Field Notes"));
        assert_ne!(
            color_of(number_of("Field Notes"), &LIGHT),
            color_of(number_of("Atlas of Presses"), &LIGHT)
        );
    }

    #[test]
    fn the_names_of_books_use_all_colors_equally() {
        let mut used = [0; 8];
        for number in 0..800 {
            let book = number_of(&format!("Volume {number}"));
            used[usize::try_from(book % 8).unwrap()] += 1;
        }

        assert!(
            used.iter().all(|count| (60..=140).contains(count)),
            "{used:?}"
        );
    }

    #[test]
    fn eight_persons_in_sequence_have_eight_colors() {
        for colors in [&LIGHT, &DARK] {
            let used: Vec<Color> = (0..8).map(|person| color_of(person, colors)).collect();
            assert!(
                used.iter()
                    .enumerate()
                    .all(|(index, color)| !used[..index].contains(color))
            );
        }
    }
}
