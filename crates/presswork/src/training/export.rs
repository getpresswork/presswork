//! Export the book: a PDF file, and then also a file for the printer.

use std::path::Path;

use super::Course;
use super::book::{lecture, started_book};
use crate::export_form::NAME_INPUT;
use crate::film::{Stage, Target};

const NAME: &str = "Print";
const FILE: &str = "print.pdf";
const STANDARD: &str = "a-2b";
const FIRST: &str = "export-0";
const SECOND: &str = "export-1";

pub(super) fn stage() -> Stage {
    let text = lecture("I purpose, in return", "physical phenomena of a candle.");
    started_book(&format!("{text}\n"))
}

pub(super) fn course(course: Course, _: &Path) -> Course {
    let file = Target::Field("main.pdf".to_owned());
    let standard = course.control("export-form-archive");
    let [title, open, show] =
        ["publish-title", "publish-open", "publish-show"].map(|id| course.words(id));
    let [name, file_name, archive, save] = [
        "export-form-add-title",
        "export-form-output",
        "export-form-archive",
        "export-form-save",
    ]
    .map(|id| course.words(id));
    // The open list is high, so the camera needs some more room.
    let beside = Target::Near {
        words: course.name("export-form-archive"),
        x: -100.0,
        y: 0.0,
    };
    course
        .says("Click **{workspace-publish}**.")
        .clicks_on("workspace-publish")
        .says("Click **{publish-export}**. Presswork makes a PDF file.")
        .near([title.clone(), Target::Id(FIRST)])
        .clicks(Target::Id(FIRST))
        .waits(900)
        .with(|script| script.works(|app| app.finish_export(0, 1, false)))
        .says("Click **{publish-open}** to read the file.")
        .points_at(open)
        .says("**{publish-show}** shows you the folder with the file.")
        .points_at(show)
        .says("A printer often needs a different file. Click **{publish-add}**.")
        .clicks_on("publish-add")
        .says("Write a name for the profile, and a name for its file.")
        .near([name, file_name.clone(), Target::Id(NAME_INPUT)])
        .clicks(Target::Id(NAME_INPUT))
        .writes(NAME)
        .clicks(file)
        .writes(FILE)
        .sees(Target::Field(FILE.to_owned()))
        .says("If your printer asks for PDF/A, select the standard.")
        .near([file_name, archive.clone(), standard.clone(), beside])
        .clicks(standard.clone())
        .chooses(STANDARD)
        .says("Click **{export-form-save}**.")
        .near([archive, save, standard])
        .clicks_on("export-form-save")
        .near([title, Target::Id(SECOND)])
        .sees(Target::Words(FILE.to_owned()))
        .sees(Target::Words("PDF/A-2b".to_owned()))
        .says("Click **{publish-export-all}** to make the two files.")
        .clicks_on("publish-export-all")
        .waits(900)
        .with(|script| script.works(|app| app.finish_export(0, 2, false)))
        .waits(700)
        .with(|script| script.works(|app| app.finish_export(1, 3, false)))
        .points_at(Target::Words(FILE.to_owned()))
}
