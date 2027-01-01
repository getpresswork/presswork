//! Correct layout problems: a line with wide word spaces, and a short last line.

use std::path::Path;

use iced::keyboard::Modifiers;
use iced::keyboard::key::Named;
use presswork_preview::Action as PreviewAction;

use super::Course;
use super::book::{CHAPTER, lecture, started_book};
use crate::app::{Message, send};
use crate::film::{PREVIEW_PAGES, Stage, Target};
use crate::film_scenes::EDITOR;

/// With the page of the template, the first paragraph has a line with wide word spaces, and the
/// last line of the second one has only one word.
pub(super) fn stage() -> Stage {
    let wide = lecture("That, however, is not", "the wax or tallow of a candle.");
    let short = lecture("If I stop the aperture", "this burning candle out.");
    let mut stage = started_book(&format!("{wide}\n\n{short}\n"));
    for action in [PreviewAction::ProblemMarks, PreviewAction::FitWidth] {
        send(&mut stage.app, Message::Preview(action));
    }
    stage
}

pub(super) fn course(course: Course, _: &Path) -> Course {
    let [title, none] = ["typeset-title", "typeset-empty"].map(|id| course.words(id));
    let place = |id, x, y| Target::In { id, x, y };
    let pages = place(PREVIEW_PAGES, 0.9, 1.0);
    let last_lines = [
        place(EDITOR, 0.0, 1.0),
        place(EDITOR, 0.0, 0.35),
        place(PREVIEW_PAGES, 1.0, 0.35),
    ];
    course
        .starts_in(CHAPTER)
        .says("Click **{workspace-typeset}**. The list shows the problems on your pages.")
        .clicks_on("workspace-typeset")
        .near([title, pages])
        .says("Point at a problem to read about it. Click it to see its place.")
        .clicks_tool("qa-problem-0")
        .waits(1100)
        .says("Click the wand. Presswork tries small changes of the letterspacing.")
        .clicks_tool("qa-repair-0")
        .waits(1100)
        .says("The page shows a correction. Click **{repair-before}** to compare.")
        .clicks_on("repair-before")
        .waits(1000)
        .says("Select the best version, and click **{repair-use}**.")
        .clicks(Target::Id("repair--50"))
        .waits(500)
        .clicks_on("repair-use")
        .waits(500)
        .says("The other problem needs a change in the text. Click the pen.")
        .clicks_tool("qa-source-0")
        .near(last_lines)
        .says("Put the sign ~ between the last two words. They then stay on one line.")
        .clicks(Target::AfterText("this burning candle".to_owned()))
        .pushes(Named::Delete.into(), Modifiers::empty())
        .writes("~")
        .sees_on_the_pages("candle\u{a0}out.")
        .says("Click **{workspace-typeset}** again. The list is empty.")
        .far()
        .clicks_on("workspace-typeset")
        .sees(none)
        .waits(1500)
}
