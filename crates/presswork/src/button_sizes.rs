//! Finds buttons that stand next to each other and do not have the same height.

use iced::Rectangle;
use iced_test::Simulator;
use iced_test::selector::Candidate;

/// Buttons with a larger distance are not a group.
const GROUP_GAP: f32 = 24.0;

struct Part {
    bounds: Rectangle,
    words: Option<String>,
    is_field: bool,
}

struct Control {
    bounds: Rectangle,
    words: String,
}

impl Control {
    /// Most icons have no frame, so nobody sees the height of their buttons.
    fn is_icon(&self) -> bool {
        !self.words.chars().any(char::is_alphanumeric)
    }
}

/// Each result has the words of two neighbors and their heights.
pub(crate) fn uneven_neighbors<M: Clone>(ui: &mut Simulator<'_, M>) -> Vec<String> {
    let mut controls = controls(&parts(ui));
    controls.retain(|control| !control.is_icon());
    let mut uneven = Vec::new();
    for (index, first) in controls.iter().enumerate() {
        for second in &controls[index + 1..] {
            let (one, other) = (first.bounds, second.bounds);
            let gap = (other.x - one.x - one.width).max(one.x - other.x - other.width);
            let is_level = (one.center_y() - other.center_y()).abs() < 4.0;
            if is_level
                && (0.0..=GROUP_GAP).contains(&gap)
                && (one.height - other.height).abs() > 0.5
            {
                uneven.push(format!(
                    "{:?} has {} pixels and {:?} has {}",
                    first.words, one.height, second.words, other.height
                ));
            }
        }
    }
    uneven
}

fn parts<M: Clone>(ui: &mut Simulator<'_, M>) -> Vec<Part> {
    let (sender, receiver) = std::sync::mpsc::channel();
    let _ = ui.find(move |candidate: Candidate<'_>| -> Option<()> {
        let (bounds, words, is_field) = match candidate {
            Candidate::Container { bounds, .. } => (bounds, None, false),
            Candidate::Text {
                bounds, content, ..
            } => (bounds, Some(content.to_owned()), false),
            Candidate::TextInput { bounds, .. } => (bounds, Some("a field".to_owned()), true),
            _ => return None,
        };
        let part = Part {
            bounds,
            words,
            is_field,
        };
        sender.send(part).unwrap();
        None
    });
    receiver.try_iter().collect()
}

fn controls(parts: &[Part]) -> Vec<Control> {
    (0..parts.len())
        .filter_map(|index| {
            let part = &parts[index];
            if part.is_field {
                return Some(Control {
                    bounds: part.bounds,
                    words: part.words.clone()?,
                });
            }
            button(part, &parts[index + 1..])
        })
        .collect()
}

/// A button has the same free space at the left and the right of its content.
fn button(outer: &Part, after: &[Part]) -> Option<Control> {
    let (bounds, inner) = (outer.bounds, after.first()?.bounds);
    let left = inner.x - bounds.x;
    let right = bounds.x + bounds.width - inner.x - inner.width;
    if outer.words.is_some()
        || !(16.0..=48.0).contains(&bounds.height)
        || left < 6.0
        || inner.y - bounds.y < 1.0
        || (left - right).abs() > 1.5
    {
        return None;
    }
    let words = after
        .iter()
        .take_while(|part| bounds.contains(part.bounds.center()))
        .filter_map(|part| part.words.as_deref())
        .collect::<Vec<_>>()
        .join(" ");
    Some(Control { bounds, words })
}

mod tests {
    use iced::widget::{Row, button, row};
    use presswork_ui::icon::{Icon, icon};
    use presswork_ui::style;
    use presswork_ui::widget::{dialog_button, small_button, text_input};

    use super::*;

    fn uneven(row: Row<'_, ()>) -> Vec<String> {
        uneven_neighbors(&mut Simulator::new(row.align_y(iced::Center)))
    }

    #[test]
    fn a_small_button_beside_a_large_one_is_uneven() {
        let found = uneven(row![
            small_button("Edit".to_owned(), style::secondary),
            dialog_button("Export".to_owned(), style::primary),
        ]);
        assert_eq!(found.len(), 1);
        assert!(found[0].contains("Edit") && found[0].contains("Export"));
    }

    #[test]
    fn a_large_button_fits_beside_a_field() {
        let field = || text_input("Name", "").padding([6, 8]).on_input(|_| ());
        let large = dialog_button("Add".to_owned(), style::primary);
        assert_eq!(uneven(row![field(), large].spacing(8)), [""; 0]);
        let small = small_button("Add".to_owned(), style::primary);
        assert_eq!(uneven(row![field(), small].spacing(8)).len(), 1);
    }

    #[test]
    fn buttons_far_from_each_other_are_not_a_group() {
        let small = small_button("Edit".to_owned(), style::secondary);
        let large = dialog_button("Export".to_owned(), style::primary);
        assert_eq!(uneven(row![small, large].spacing(40)), [""; 0]);
    }

    #[test]
    fn an_icon_without_a_frame_has_its_own_height() {
        let search = button(icon(Icon::Search)).padding(6).style(style::ghost);
        let open = dialog_button("Open".to_owned(), style::secondary);
        assert_eq!(uneven(row![search, open]), [""; 0]);
    }
}
