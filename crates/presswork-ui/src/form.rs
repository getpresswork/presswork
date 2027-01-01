//! The lines of a form: a label, its control, and a hint or a problem below the control.

use iced::alignment::Vertical;
use iced::widget::{Column, column, container, row};
use iced::{Element, Fill, Padding};

use crate::late_problem::{Enter, Place, late_problem};
use crate::space;
use crate::widget::{group_title, note, problem, text};

/// The width of the labels at the left.
pub const LABEL: f32 = 176.0;
/// The width of a field for a number or a length. Its problem stands at its side.
pub const SHORT: u16 = 128;
/// A control has a height of 28 pixels, and a line of text has 16.
const ABOVE_THE_LABEL: f32 = space::XS + space::XXS;

/// The label stands at the left. This is the usual form.
pub fn line<'a, Message: 'a>(
    label: String,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    row![
        container(text(label))
            .padding(Padding::ZERO.top(ABOVE_THE_LABEL).right(space::S))
            .width(LABEL),
        container(control).width(Fill)
    ]
    .align_y(Vertical::Top)
    .into()
}

/// The label stands above the control, for a place with less than 440 pixels.
pub fn stacked<'a, Message: 'a>(
    label: String,
    control: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    column![note(label), control.into()]
        .spacing(space::XS)
        .width(Fill)
        .into()
}

/// The problem takes the place of the hint, so the lines below stay where they are. The hint
/// keeps its height, because it can have more lines than the problem. The problem waits until
/// the person stops to type.
pub fn with_note<'a, Message: 'a>(
    control: impl Into<Element<'a, Message>>,
    hint: Option<String>,
    wrong: Option<String>,
) -> Element<'a, Message> {
    let hint = hint.map(|hint| note(hint).into());
    let is_wrong = wrong.is_some();
    let problem = wrong.map(problem);
    late_problem(control, hint, problem, is_wrong, Place::Below, Enter::Ends)
}

/// A field for a text with more than one line. Enter starts a new line, so the problem does not
/// show after this key.
pub fn with_note_for_lines<'a, Message: 'a>(
    control: impl Into<Element<'a, Message>>,
    hint: String,
    wrong: Option<String>,
) -> Element<'a, Message> {
    let is_wrong = wrong.is_some();
    let (hint, problem) = (Some(note(hint).into()), wrong.map(problem));
    late_problem(
        control,
        hint,
        problem,
        is_wrong,
        Place::Below,
        Enter::NewLine,
    )
}

/// A field that gets a red edge for a wrong value, without words about the problem.
pub fn checked<'a, Message: 'a>(
    control: impl Into<Element<'a, Message>>,
    is_right: bool,
) -> Element<'a, Message> {
    late_problem(control, None, None, !is_right, Place::Below, Enter::Ends)
}

/// A short field. Its problem stands at its side, so the lines below stay where they are.
pub fn short<'a, Message: 'a>(
    control: impl Into<Element<'a, Message>>,
    wrong: Option<String>,
) -> Element<'a, Message> {
    let is_wrong = wrong.is_some();
    let place = Place::AtTheSide(SHORT);
    let problem = wrong.map(problem);
    late_problem(control, None, problem, is_wrong, place, Enter::Ends)
}

/// A control without a frame, such as a check box, with the height of a field.
pub fn check<'a, Message: 'a>(control: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(control)
        .padding(Padding::ZERO.top(ABOVE_THE_LABEL).bottom(ABOVE_THE_LABEL))
        .into()
}

/// Choices next to each other, with the height of a field. Their text starts below the text of
/// the fields.
pub fn tabs<'a, Message: 'a>(tabs: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(tabs).padding([space::XXS, 0.0]).into()
}

/// The title of a group of lines. The space above it separates the groups.
#[must_use]
pub fn group<'a, Message: 'a>(words: String) -> Element<'a, Message> {
    container(group_title(words))
        .padding(Padding::ZERO.top(space::S))
        .into()
}

#[must_use]
pub fn lines<'a, Message: 'a>(
    lines: impl IntoIterator<Item = Element<'a, Message>>,
) -> Column<'a, Message> {
    Column::with_children(lines).spacing(space::S)
}

#[cfg(test)]
mod tests {
    use iced_test::selector::id;
    use iced_test::simulator;

    use super::*;
    use crate::widget::{checkbox, choice, field};

    fn control(name: &'static str) -> Element<'static, String> {
        let control: Element<'static, String> = match name {
            "field" => field("", "Ink").into(),
            "choice" => choice(["Ink".to_owned()], Some("Ink".to_owned()), |ink| ink).into(),
            _ => check(checkbox(true).label("Ink")),
        };
        container(control).id(name).into()
    }

    #[test]
    fn a_short_problem_keeps_the_height_of_a_long_hint() {
        let height = |wrong: Option<&str>| {
            let hint = "The barcode on the cover uses this number. ".repeat(4);
            let part = with_note::<String>(field("", "Ink"), Some(hint), wrong.map(str::to_owned));
            let mut ui = simulator(container(part).id("part").width(300));
            ui.find(id("part")).unwrap().bounds().height
        };

        assert!((height(None) - height(Some("Use 13 digits."))).abs() < 0.01);
    }

    #[test]
    fn each_control_of_a_form_has_one_height() {
        for name in ["field", "choice", "check"] {
            let mut ui = simulator(control(name));

            let height = ui.find(id(name)).unwrap().bounds().height;

            assert!((height - 28.0).abs() < 0.01, "{name}: {height}");
        }
    }

    #[test]
    fn the_label_is_level_with_the_text_of_the_control() {
        let mut ui = simulator(line("Paper".to_owned(), control("check")));

        let label = ui.find("Paper").unwrap().bounds();
        let words = ui.find("Ink").unwrap().bounds();

        assert!(
            (label.center_y() - words.center_y()).abs() < 0.51,
            "{label:?} {words:?}"
        );
        assert!(words.x >= LABEL, "{words:?}");
    }

    #[test]
    fn a_problem_takes_the_place_of_the_hint() {
        let height = |wrong: Option<&str>| {
            let line = with_note(
                control("field"),
                Some("Hint".to_owned()),
                wrong.map(str::to_owned),
            );
            let mut ui = simulator::<String, _, _>(container(line).id("line"));
            assert_eq!(ui.find("Hint").is_ok(), wrong.is_none());
            ui.find(id("line")).unwrap().bounds().height
        };

        assert!((height(None) - height(Some("Problem"))).abs() < 0.01);
    }

    #[test]
    fn the_problem_of_a_short_field_does_not_change_the_height() {
        let height = |wrong: Option<String>| {
            let mut ui =
                simulator::<String, _, _>(container(short(control("field"), wrong)).id("line"));
            ui.find(id("line")).unwrap().bounds().height
        };

        assert!((height(None) - height(Some("Problem".to_owned()))).abs() < 0.01);
    }
}
