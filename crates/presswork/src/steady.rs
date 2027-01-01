//! Finds the text that moves on a screen when its data comes.

use std::collections::HashMap;

use iced::Rectangle;
use iced_test::Simulator;
use iced_test::selector::Candidate;

/// The words on a screen and their places. Words that are there two times have no place.
pub(crate) type Places = HashMap<String, Option<Rectangle>>;

pub(crate) fn places<M: Clone>(ui: &mut Simulator<'_, M>) -> Places {
    let (sender, receiver) = std::sync::mpsc::channel();
    let _ = ui.find(move |candidate: Candidate<'_>| -> Option<()> {
        if let Candidate::Text {
            bounds,
            content,
            visible_bounds: Some(_),
            ..
        } = candidate
        {
            sender.send((content.to_owned(), bounds)).unwrap();
        }
        None
    });
    let mut places = Places::new();
    for (words, bounds) in receiver {
        places
            .entry(words)
            .and_modify(|place| *place = None)
            .or_insert(Some(bounds));
    }
    places
}

/// Each result has words that are on both screens and their two places.
pub(crate) fn moved(before: &Places, after: &Places) -> Vec<String> {
    let mut moved: Vec<String> = before
        .iter()
        .filter_map(|(words, place)| {
            let (one, other) = ((*place)?, (*after.get(words)?)?);
            let is_steady = (one.x - other.x).abs() < 0.5 && (one.y - other.y).abs() < 0.5;
            (!is_steady).then(|| {
                let places = [one.x, one.y, other.x, other.y];
                format!("{words:?} moves: {places:?}")
            })
        })
        .collect();
    moved.sort();
    moved
}

mod tests {
    use iced::widget::{Column, column, space};
    use presswork_ui::widget::text;

    use super::*;

    fn moved_between(before: Column<'_, ()>, after: Column<'_, ()>) -> Vec<String> {
        let [before, after] = [before, after].map(|view| places(&mut Simulator::new(view)));
        moved(&before, &after)
    }

    #[test]
    fn words_that_the_data_pushes_down_move() {
        let moved = moved_between(
            column![text("Members"), text("Close")],
            column![text("Members"), text("Ann"), text("Close")],
        );

        assert_eq!(moved.len(), 1);
        assert!(moved[0].contains("Close"), "{moved:?}");
    }

    #[test]
    fn words_below_a_place_that_stays_free_do_not_move() {
        let moved = moved_between(
            column![text("Members"), space().height(16), text("Close")],
            column![text("Members"), text("Ann"), text("Close")],
        );

        assert!(moved.is_empty(), "{moved:?}");
    }

    #[test]
    fn words_that_are_there_two_times_are_not_compared() {
        let moved = moved_between(
            column![text("Ink"), text("Ink")],
            column![text("Paper"), text("Ink"), text("Ink")],
        );

        assert!(moved.is_empty(), "{moved:?}");
    }
}
