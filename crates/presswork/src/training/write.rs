//! Write and correct: a new sentence, a spelling problem, an italic word, and a list.

use std::path::Path;

use super::Course;
use super::book::{CHAPTER, TITLE, learn_words, lecture, started_book};
use crate::film::{Stage, Target};
use crate::film_scenes::EDITOR;

const WRITTEN: &str = "They are very small, and very curius.";
const WRONG: &str = "curius";
const CORRECT: &str = "curious";
const NAME: &str = "dips";
const LIST: &str = "\n\nCandles are made of:\n\n- tallow";
/// The editor puts the hyphen of each next item.
const ITEMS: &str = "\nstearin\nwax";

fn text() -> String {
    let dips = lecture(
        "But we must speak of candles",
        "a couple of candles commonly called dips.",
    );
    format!("{dips}\n\n")
}

pub(super) fn stage() -> Stage {
    let (text, written) = (text(), WRITTEN.replace(WRONG, CORRECT));
    let mut stage = started_book(&text);
    learn_words(&mut stage.app, &[TITLE, &text, &written, LIST, ITEMS]);
    stage
}

pub(super) fn course(course: Course, _: &Path) -> Course {
    course
        .starts_in(CHAPTER)
        .says("Click the empty line below the text, and write.")
        .near_text_and_pages()
        .clicks(Target::EmptyLine)
        .writes(WRITTEN)
        .sees_on_the_pages("They are very small")
        .says("After you download a dictionary, a red line marks a word with an error.")
        .near([Target::Id(EDITOR)])
        .points_at(Target::InText(WRONG.to_owned()))
        .says("Right-click the word, and select the correct one.")
        .right_clicks()
        .clicks(Target::Words(CORRECT.to_owned()))
        .sees_on_the_pages(CORRECT)
        .says("Click a word two times to select it, and click **{menu-italic}**.")
        .near_text_and_pages()
        .double_clicks(Target::InText(NAME.to_owned()))
        .clicks_tool("menu-italic")
        .sees(Target::InText(format!("_{NAME}_")))
        .says("Click the end of the text. To make a list, start a line with a hyphen.")
        .clicks(Target::AfterText(format!("{CORRECT}.")))
        .writes(LIST)
        .says("[Enter] starts the next item.")
        .writes(ITEMS)
        .sees(Target::InText("- wax".to_owned()))
        .says("The page shows the italic word and the list.")
        .near([
            Target::OnPages(NAME.to_owned()),
            Target::OnPages("wax".to_owned()),
        ])
        .points_at(Target::OnPages(NAME.to_owned()))
        .points_at(Target::OnPages("wax".to_owned()))
}
