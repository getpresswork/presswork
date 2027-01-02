//! The book of the videos. A person started it from the template, and its text comes from the
//! book of the film.

use std::sync::Arc;

use presswork_language::{Dictionaries, Dictionary};
use presswork_log::LogStore;
use presswork_preview::Action as PreviewAction;
use presswork_project::{Template, template_files};
use presswork_text::Suggestion;

use super::LARGE;
use crate::app::{App, Message, send};
use crate::editor_tabs::Message as TabMessage;
use crate::film::Stage;
use crate::film_scenes::FIRST_LECTURE;
use crate::film_stages::{BOOK_NAME, book_text, changed_stage};
use crate::{menu, proofreading};

pub(super) const MAIN: &str = "main.typ";
const LECTURES: [&str; 2] = [FIRST_LECTURE, "chapters/6-carbon.typ"];
pub(super) const CHAPTER: &str = "chapters/one.typ";
pub(super) const TITLE: &str = "A Candle: The Flame";

/// The words of a lecture from a phrase to the end of a different phrase.
pub(super) fn lecture(from: &str, to: &str) -> String {
    let (text, start) = LECTURES
        .iter()
        .find_map(|file| {
            let text = book_text(file);
            let start = text.find(from)?;
            Some((text, start))
        })
        .unwrap();
    let end = start + text[start..].find(to).unwrap() + to.len();
    text[start..end].to_owned()
}

/// The book is open with its main file. The first chapter has this text below its title.
pub(super) fn started_book(text: &str) -> Stage {
    started_book_with(text, &[])
}

/// The same with more files.
pub(super) fn started_book_with(text: &str, files: &[(&str, Vec<u8>)]) -> Stage {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join(BOOK_NAME);
    for (path, text) in template_files(Template::Book, BOOK_NAME) {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    std::fs::write(root.join(CHAPTER), format!("= {TITLE}\n\n{text}")).unwrap();
    for (path, bytes) in files {
        std::fs::write(root.join(path), bytes).unwrap();
    }
    let mut app = App::with_toolchains(LogStore::with_capacity(100), None);
    for message in [
        Message::MenuItem(menu::Item::Autosave),
        Message::FolderPicked(Some(root)),
        Message::Preview(PreviewAction::ProblemMarks),
        LARGE,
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

/// The first lecture of the book of the team.
pub(super) fn first_lecture(text: &str) -> String {
    format!("= {TITLE}\n\n{text}\n")
}

/// The book of the team is open with its first lecture. A second person has this file open too.
pub(super) fn team_book(text: &str, suggestions: &[Suggestion]) -> Stage {
    team_book_with(text, &[], suggestions)
}

/// The same with different texts in some other files.
pub(super) fn team_book_with(
    text: &str,
    others: &[(&str, String)],
    suggestions: &[Suggestion],
) -> Stage {
    let later =
        |line: &&str| !line.contains("#include \"chapters/") || line.contains("1-the-flame");
    let main = book_text(MAIN);
    let main: Vec<&str> = main.lines().filter(later).collect();
    let mut files = vec![(FIRST_LECTURE, text.to_owned()), (MAIN, main.join("\n"))];
    files.extend_from_slice(others);
    let mut stage = changed_stage(&files, 0, suggestions);
    send(
        &mut stage.app,
        Message::Tabs(TabMessage::Close(MAIN.into())),
    );
    stage
}

/// Gives the application a dictionary with the words of some texts.
pub(super) fn learn_words(app: &mut App, texts: &[&str]) {
    let letters = |word: &str| word.chars().all(char::is_alphabetic) && !word.is_empty();
    let words: Vec<&str> = texts
        .iter()
        .flat_map(|text| text.split(|letter: char| !letter.is_alphabetic()))
        .filter(|word| letters(word))
        .collect();
    let list = format!("{}\n{}\n", words.len(), words.join("\n"));
    let mut dictionaries = Dictionaries::default();
    let dictionary = Dictionary::new(b"SET UTF-8\nTRY esiarntolcdugmphbyfvkw\n", list.as_bytes());
    dictionaries.insert("en-US", dictionary.unwrap());
    let loaded = proofreading::Message::Loaded(Arc::new(dictionaries));
    send(app, Message::Proofreading(loaded));
}
