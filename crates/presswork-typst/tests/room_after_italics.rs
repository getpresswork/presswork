//! The room between an italic letter and the upright character after it (D413).

use std::sync::Arc;

use presswork_typst::{Datetime, Fonts, PagedDocument, Refinements, World, compile};
use typst::layout::{Frame, FrameItem, Point};

const SIZE: f64 = 10.0;

fn document(text: &str, room_after_italics: bool) -> Option<PagedDocument> {
    let today = Datetime::from_ymd(2026, 12, 28);
    let mut world = World::new(Arc::new(Fonts::embedded()), today)
        .with_refinements(Refinements { room_after_italics });
    world.set_main_text(&format!("#set text(size: {SIZE}pt)\n{text}"));
    compile(&world).document
}

/// The start of the first text on the page that is equal to `words`.
fn start(frame: &Frame, words: &str, offset: Point) -> Option<f64> {
    frame.items().find_map(|(position, item)| {
        let at = offset + *position;
        match item {
            FrameItem::Group(group) => start(&group.frame, words, at),
            FrameItem::Text(text) if text.text == words => Some(at.x.to_pt()),
            _ => None,
        }
    })
}

/// The distance that the setting adds before `words`, in thousandths of an em.
fn added(text: &str, words: &str) -> Option<f64> {
    let place = |room| {
        let document = document(text, room)?;
        start(&document.pages().first()?.frame, words, Point::zero())
    };
    Some(((place(true)? - place(false)?) / SIZE * 1000.0).round())
}

#[test]
fn an_italic_letter_gets_room_before_a_bracket() {
    let room = added("(_child_)", ")").unwrap();

    assert!((100.0..125.0).contains(&room), "{room}");
}

#[test]
fn an_italic_letter_gets_room_before_the_number_of_a_footnote() {
    let room = added("The _Dunciad_#footnote[Note] of Pope", "1").unwrap();

    assert!((50.0..120.0).contains(&room), "{room}");
}

#[test]
fn a_letter_that_leans_more_gets_more_room() {
    let room = |letter| added(&format!("_{letter}_)"), ")").unwrap();

    assert!(room('f') > room('d') + 50.0);
}

#[test]
fn a_letter_with_sufficient_room_stays_at_its_place() {
    assert_eq!(added("(_children_)", ")"), Some(0.0));
}

#[test]
fn an_upright_letter_stays_at_its_place() {
    assert_eq!(added("half#footnote[Note]", "1"), Some(0.0));
}

#[test]
fn a_space_from_the_author_stays_as_it_is() {
    assert_eq!(added("(_child_#h(0.05em))", ")"), Some(0.0));
    assert_eq!(added("_child_#h(0.05em)#footnote[Note]", "1"), Some(0.0));
}

#[test]
fn a_letter_gets_the_same_room_after_a_line_break_in_its_run() {
    let narrow = "#set page(width: 90pt, margin: 10pt)\n_Many words that go to the next child_)";

    assert_eq!(added(narrow, ")"), added("_child_)", ")"));
}

#[test]
fn the_end_of_a_line_gets_no_room() {
    let text = "#set page(width: 42pt, margin: 10pt)\n#set align(right)\n_half_—so";

    assert_eq!(added(text, "half"), Some(0.0));
}
