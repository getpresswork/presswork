//! Pictures and tables: a picture with a caption, and a table from the table builder.

use std::path::Path;

use super::book::{CHAPTER, lecture, started_book};
use super::{Course, RESULT};
use crate::app::Message;
use crate::film::{Stage, Target, film_folder};
use crate::image_dialog::Message as ImageMessage;

const PICTURE: &str = "book/figures/fig-06.png";
const CAPTION: &str = "The shapes of a large flame";
const DESCRIPTION: &str = "Four flames, one after the other";
/// Tab goes to the next cell.
const CELLS: &str = "Candle\tMaterial\tComes from\tDip\ttallow\tthe ox\tSperm\toil\tthe whale";

pub(super) fn stage() -> Stage {
    let text = lecture(
        "I have here a large ball of cotton",
        "which will serve as a wick.",
    );
    started_book(&format!("{text}\n\n"))
}

pub(super) fn course(course: Course, _: &Path) -> Course {
    let picture = film_folder().join(PICTURE);
    let dialog = ["image-title", "image-insert"].map(|id| course.words(id));
    let table = ["table-title-new", "table-insert"].map(|id| course.words(id));
    course
        .starts_in(CHAPTER)
        .says("Click the empty line where the picture goes.")
        .near_text_and_pages()
        .clicks(Target::EmptyLine)
        .says("Click **{menu-image}** above the text, and select a picture.")
        .clicks_tool("menu-image")
        .waits(1500)
        .gets_from_outside(Message::Image(ImageMessage::Picked(Some(picture))))
        .near(dialog)
        .says("Write a caption. With a caption, the picture gets a number.")
        .writes(CAPTION)
        .says("Push [Tab], and describe the picture for readers who cannot see it.")
        .writes(&format!("\t{DESCRIPTION}"))
        .says("Click **{image-insert}**.")
        .clicks_on("image-insert")
        .near_text_and_pages()
        .sees_on_the_pages(CAPTION)
        .says("Click the line below the picture, and click **{menu-table}**.")
        .clicks(Target::EmptyLine)
        .clicks_tool("menu-table")
        .near(table)
        .says("Write the cells. [Tab] goes to the next cell.")
        .writes(CELLS)
        .says("Click **{table-insert}**.")
        .clicks_on("table-insert")
        .waits(RESULT)
        .near([CAPTION, "the whale"].map(|words| Target::OnPages(words.to_owned())))
        .says("The page shows the table below the picture.")
        .points_at(Target::OnPages("tallow".to_owned()))
}
