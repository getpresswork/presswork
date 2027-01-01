//! Design the pages: the paper, a margin, and the running head.

use std::path::Path;

use super::Course;
use super::book::{lecture, started_book};
use crate::editor_tabs::ACTIVE;
use crate::film::{PREVIEW_PAGES, Script, Stage, Target};
use crate::film_scenes::go_to;

const MAIN: &str = "main.typ";
const MARGIN: &str = "2.4cm";
/// The second page of the first chapter.
const PAGE: usize = 6;

pub(super) fn stage() -> Stage {
    let text = lecture(
        "And before proceeding",
        "other safety-lamps of various kinds.",
    );
    started_book(&format!("{text}\n"))
}

pub(super) fn course(course: Course, _: &Path) -> Course {
    let form = ["design-paper", "design-section-text"].map(|id| course.words(id));
    let [paper, head] = ["design-paper", "design-running-head"].map(|id| course.control(id));
    let corner = Target::In {
        id: PREVIEW_PAGES,
        x: 1.0,
        y: 0.15,
    };
    let result = [course.words("design-apply"), corner];
    course
        .starts_with(go_to(PAGE))
        .says(&format!(
            "**{MAIN}** sets the design of all pages of this book."
        ))
        .near_text_and_pages()
        .points_at(Target::Id(ACTIVE))
        .says("Click **{menu-design}** above the text.")
        .clicks_tool("menu-design")
        .near(form.into_iter().chain([paper.clone()]))
        .says("Select the paper of your book.")
        .clicks(paper)
        .clicks(Target::Choice("uk-book-b"))
        .says("Click the outside margin, and write a new length.")
        .clicks(Target::Id("design-field-MarginOutside"))
        .waits(300)
        .with(Script::selects_all)
        .writes(MARGIN)
        .says("For the running head, select **{design-head-chapter}**.")
        .clicks(head)
        .clicks(Target::Choice("chapter"))
        .says("Click **{design-apply}**. The pages change, and the form stays open.")
        .near(result)
        .clicks_on("design-apply")
        .says("Click **{design-save}** to close the form.")
        .clicks_on("design-save")
        .near_pages()
        .sees(Target::InText("uk-book-b".to_owned()))
        .says("Scroll to the top of the page. It shows the title of the chapter.")
        .points_at(Target::Id(PREVIEW_PAGES))
        .with(|script| script.scrolls_to_page(PAGE, 1200))
        .waits(1000)
}
