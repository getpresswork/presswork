//! Start a book: a new project, the first words, and the page.

use std::path::Path;

use iced::keyboard::{Key, Modifiers};
use presswork_log::LogStore;

use super::book::TITLE;
use super::{BELOW_THE_TEXT, Course, LARGE};
use crate::app::{App, Message, send};
use crate::chrome::shortcut;
use crate::film::{Stage, Target};
use crate::film_scenes::EDITOR;
use crate::film_stages::BOOK_NAME;
use crate::i18n::Localizer;
use crate::menu;
use crate::workspace::Workspace;

const CHAPTER: &str = "one.typ";
const NEXT_CHAPTER: &str = "two.typ";
const FIRST_WORDS: &str = "There is no better, there is no more open door by which you can enter \
                           into the study of natural philosophy, than by considering the physical \
                           phenomena of a candle.";

pub(super) fn stage() -> Stage {
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir(folder.path().join(BOOK_NAME)).unwrap();
    let mut app = App::with_toolchains(LogStore::with_capacity(100), None);
    for message in [
        Message::MenuItem(menu::Item::Autosave),
        Message::SelectWorkspace(Workspace::Home),
    ] {
        send(&mut app, message);
    }
    Stage {
        app,
        colleague: None,
        folder: Some(folder),
        cover_pages: 0,
        pages: 0..0,
    }
}

pub(super) fn course(course: Course, folder: &Path) -> Course {
    let select_all = shortcut(&Localizer::english(), 'A');
    let dialog = ["new-project-heading", "new-project-folder"].map(|id| course.words(id));
    let buttons = ["home-new-project", "home-scratchpad"].map(|id| course.words(id));
    course
        .says("Click **{home-new-project}**.")
        .near(buttons)
        .clicks_on("home-new-project")
        .near(dialog)
        .says("Select **{template-book}**. This template has chapters.")
        .clicks_on("template-book")
        .says("Click **{new-project-folder}**, and make a folder with the title of your book.")
        .clicks_on("new-project-folder")
        .waits(2500)
        .gets_from_outside(Message::NewProjectPicked(Some(folder.join(BOOK_NAME))))
        .gets_from_outside(LARGE)
        .far()
        .sees(Target::Words(CHAPTER.to_owned()))
        .says("The text is in the middle, and its pages are on the right.")
        .points_at(Target::Id(EDITOR))
        .points_at(BELOW_THE_TEXT)
        .says(&format!("Click **{CHAPTER}**. It is the first chapter."))
        .near_files_and_text()
        .clicks(Target::Words(CHAPTER.to_owned()))
        .says(&format!(
            "Click the text, and push [{select_all}] to select all of it."
        ))
        .clicks(Target::Id(EDITOR))
        .pushes(Key::Character("a".into()), Modifiers::COMMAND)
        .says("Write the title of the chapter and your first words.")
        .near_text_and_pages()
        .writes(&format!("= {TITLE}\n\n{FIRST_WORDS}"))
        .sees_on_the_pages(TITLE)
        .sees_on_the_pages("There is no better")
        .says("The page shows your words, and Presswork saves them.")
        .near_pages()
        .points_at(Target::OnPages("There is no better".to_owned()))
        .says(&format!(
            "Click **{NEXT_CHAPTER}** to write the next chapter."
        ))
        .far()
        .clicks(Target::Words(NEXT_CHAPTER.to_owned()))
        .sees_on_the_pages("The second chapter")
}
