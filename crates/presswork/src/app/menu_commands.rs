//! The commands that the menu bar of macOS adds, and the commands that operate now.

use iced::Task;

use super::reader_window::Reader;
use super::{App, Message};
use crate::library_view::{self, LibraryView};
use crate::menu::Item;
use crate::pdf_keys::ReaderKey;
use crate::pdf_view;
use crate::workspace::Workspace;

impl App {
    /// Returns `true` if the menu bar can offer the command now.
    #[cfg(any(target_os = "macos", test))]
    pub(crate) fn offers(&self, item: Item) -> bool {
        match item {
            Item::Larger | Item::Smaller | Item::UsualSize | Item::Quit => true,
            Item::Settings if self.settings.is_open() => true,
            _ if self.has_dialog() => false,
            Item::Find => self.shows_write() || self.reads_in_research(),
            Item::Save
            | Item::Bold
            | Item::Italic
            | Item::Comment
            | Item::Image
            | Item::Table
            | Item::Math
            | Item::Index
            | Item::RenameLabel
            | Item::Format
            | Item::Details
            | Item::Design
            | Item::Cover
            | Item::PythonCover
            | Item::Correction
            | Item::LockPages
            | Item::Tests => self.project.is_some(),
            _ => true,
        }
    }

    fn reads_in_research(&self) -> bool {
        self.workspace == Workspace::Research
            && self.library.as_ref().is_some_and(LibraryView::has_reader)
    }

    /// Finds words in the text, or in the source that is open in the library.
    pub(super) fn find_here(&mut self) -> Task<Message> {
        if self.reads_in_research() {
            return self.tell_reader(Reader::Library, pdf_view::Message::Key(ReaderKey::Find));
        }
        self.open_find(false)
    }

    pub(super) fn tell_reader(
        &mut self,
        reader: Reader,
        message: pdf_view::Message,
    ) -> Task<Message> {
        match reader {
            Reader::Project => match &mut self.beside.source {
                Some(source) => source.update(message).map(Message::Source),
                None => Task::none(),
            },
            Reader::Library => {
                let edition = self.library.as_ref().and_then(LibraryView::reading_place);
                edition.map_or_else(Task::none, |(edition, _)| {
                    self.update_library(library_view::Message::Reader(edition, message))
                })
            }
        }
    }

    /// On macOS, the same keys close a file and a window.
    pub(super) fn close_key(&mut self) -> Task<Message> {
        if cfg!(target_os = "macos") {
            self.choose(Item::Close)
        } else {
            self.close_tab()
        }
    }

    /// Closes the open file if it has a neighbor. Without other files, closes the window.
    pub(super) fn close_file_or_window(&mut self) -> Task<Message> {
        let has_neighbor = self.shows_write()
            && self.project.as_ref().is_some_and(|project| {
                let shown = self.tabs.shown(self.file.as_deref(), project.files());
                shown.len() > 1
            });
        if has_neighbor {
            self.close_tab()
        } else {
            self.quit_window()
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use presswork_log::LogStore;
    use tempfile::TempDir;

    use super::super::send;
    use super::*;
    use crate::file_panel;
    use crate::windows::Request;

    fn app() -> App {
        App::with_toolchains(LogStore::with_capacity(10), None)
    }

    fn opened() -> (App, TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"The Book\"\n",
        )
        .unwrap();
        fs::write(folder.path().join("main.typ"), "= Book\n").unwrap();
        fs::write(folder.path().join("notes.typ"), "Notes.\n").unwrap();
        let mut app = app();
        let root = folder.path().to_path_buf();
        send(&mut app, Message::FolderPicked(Some(root)));
        (app, folder)
    }

    #[test]
    fn commands_for_a_book_need_an_open_project() {
        let (with_book, _folder) = opened();

        for item in [Item::Save, Item::Bold, Item::Design, Item::Tests] {
            assert!(!app().offers(item), "{item:?}");
            assert!(with_book.offers(item), "{item:?}");
        }
        assert!(app().offers(Item::NewProject));
    }

    #[test]
    fn a_dialog_stops_the_commands_behind_it() {
        let (mut app, _folder) = opened();
        send(&mut app, Message::MenuItem(Item::Settings));

        assert!(!app.offers(Item::NewProject));
        assert!(!app.offers(Item::Close));
        for item in [Item::Settings, Item::Larger, Item::Quit] {
            assert!(app.offers(item), "{item:?}");
        }
    }

    #[test]
    fn close_first_closes_the_files_and_then_the_window() {
        let (mut app, _folder) = opened();
        let open = file_panel::Message::Open(PathBuf::from("notes.typ"));
        send(&mut app, Message::Files(open));

        send(&mut app, Message::MenuItem(Item::Close));
        assert_eq!(app.file.as_deref(), Some(Path::new("main.typ")));
        assert_eq!(app.take_requests(), []);

        send(&mut app, Message::MenuItem(Item::Close));
        assert_eq!(app.take_requests(), [Request::Close]);
    }

    #[test]
    fn close_outside_of_the_text_closes_the_window() {
        let (mut app, _folder) = opened();
        let open = file_panel::Message::Open(PathBuf::from("notes.typ"));
        send(&mut app, Message::Files(open));
        send(&mut app, Message::SelectWorkspace(Workspace::Home));

        send(&mut app, Message::MenuItem(Item::Close));

        assert_eq!(app.take_requests(), [Request::Close]);
    }

    #[test]
    fn find_opens_the_search_in_the_text() {
        let (mut app, _folder) = opened();
        assert!(app.offers(Item::Find));

        send(&mut app, Message::MenuItem(Item::Find));

        assert!(app.find.is_open());
    }

    #[test]
    fn find_needs_a_text_or_a_source() {
        let (mut app, _folder) = opened();
        send(&mut app, Message::SelectWorkspace(Workspace::Research));

        assert!(!app.offers(Item::Find));
    }
}
