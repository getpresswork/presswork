use std::path::{Path, PathBuf};

use iced::{Point, Task, window};

use presswork_typst::Words;

use super::{App, MAIN_WINDOW, Message};
use crate::chrome::{self, Controls};
use crate::recent::BookSize;

impl App {
    pub(super) fn main_window_settings(&self, position: window::Position) -> window::Settings {
        self.places.current.place().settings(window::Settings {
            position,
            ..chrome::settings(MAIN_WINDOW, Controls::CURRENT)
        })
    }

    pub(super) fn restore_place(&mut self, root: &Path) -> Task<Message> {
        let Some(place) = self.places.place(root) else {
            return Task::none();
        };
        self.places.current.restore(place);
        place.restore(self.main_window)
    }

    pub(super) fn window_moved(&mut self, id: window::Id, position: Point) -> Task<Message> {
        if id != self.main_window {
            return Task::none();
        }
        if !self.shows_only_text() {
            self.places.current.moved(position);
        }
        window::is_maximized(id).map(move |maximized| Message::Maximized(id, maximized))
    }

    pub(super) fn settle_place(&mut self, id: window::Id, maximized: bool) {
        if id == self.main_window {
            self.places.current.settle(maximized);
        }
    }

    pub(crate) fn keep_place(&mut self) {
        self.beside.reading.save();
        if let Some(root) = self.place_folder() {
            self.recent.keep_size(&root);
        }
        let place = self.places.current.place();
        if place.size.is_none() {
            return;
        }
        if let Some(root) = self.place_folder() {
            self.places.keep(&root, place);
        }
    }

    /// Home shows the size of each book of this computer.
    pub(super) fn note_size(&mut self) {
        let words = self.beside.words.document().map(Words::total);
        if let (Some(root), Some(pages), Some(words)) =
            (self.place_folder(), self.page_count(), words)
        {
            self.recent.set_size(&root, BookSize { pages, words });
        }
    }

    pub(super) fn place_folder(&self) -> Option<PathBuf> {
        if self.server_project.is_some() {
            return None;
        }
        self.project
            .as_ref()
            .map(|project| project.root().to_path_buf())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use iced::Size;
    use presswork_log::LogStore;

    use super::super::send;
    use super::*;
    use crate::menu::Item;
    use crate::recent::RecentProjects;
    use crate::window_places::{Place, WindowPlaces};

    const KEPT: Place = Place {
        size: Some([900.0, 700.0]),
        position: Some([40.0, 30.0]),
        maximized: false,
    };

    fn app(file: &Path) -> App {
        let mut app = App::with_toolchains(LogStore::with_capacity(10), None);
        app.places = WindowPlaces::load(Some(file.to_path_buf()));
        app
    }

    fn book() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"Book\"\n",
        )
        .unwrap();
        fs::write(folder.path().join("main.typ"), "= Book").unwrap();
        folder
    }

    fn open(app: &mut App, folder: &tempfile::TempDir) -> PathBuf {
        send(
            app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        app.project.as_ref().unwrap().root().to_path_buf()
    }

    fn change_place(app: &mut App, size: Size, position: Point, maximized: bool) {
        let main = app.main_window;
        send(app, Message::WindowResized(main, size));
        send(app, Message::WindowMoved(main, position));
        send(app, Message::Maximized(main, maximized));
    }

    #[test]
    fn home_shows_the_size_of_a_book_and_keeps_it_for_the_next_session() {
        let data = tempfile::tempdir().unwrap();
        let file = data.path().join("recent.json");
        let folder = book();
        let mut app = app(&data.path().join("places.json"));
        app.recent = RecentProjects::load(Some(file.clone()));
        let size = |recent: &RecentProjects| recent.projects()[0].size;
        open(&mut app, &folder);
        assert_eq!(size(&app.recent), None);

        app.compile_now();
        app.keep_place();

        let book = Some(BookSize { pages: 1, words: 1 });
        assert_eq!(size(&app.recent), book);
        assert_eq!(size(&RecentProjects::load(Some(file))), book);
    }

    #[test]
    fn a_project_with_a_kept_place_gives_it_back_to_the_window() {
        let data = tempfile::tempdir().unwrap();
        let file = data.path().join("places.json");
        let folder = book();
        let root = open(&mut app(&file), &folder);
        WindowPlaces::load(Some(file.clone())).keep(&root, KEPT);
        let mut app = app(&file);

        open(&mut app, &folder);

        assert_eq!(app.places.current.place(), KEPT);
        assert_eq!(app.restore_place(&root).units(), 3);
        let settings = app.main_window_settings(window::Position::Centered);
        assert_eq!(settings.size, Size::new(900.0, 700.0));
        assert!(matches!(
            settings.position,
            window::Position::Specific(point) if point == Point::new(40.0, 30.0)
        ));
    }

    #[test]
    fn a_project_without_a_kept_place_leaves_the_window() {
        let data = tempfile::tempdir().unwrap();
        let mut app = app(&data.path().join("places.json"));

        assert_eq!(app.restore_place(Path::new("/books/none")).units(), 0);
        assert_eq!(app.places.current.place(), Place::default());
        assert!(matches!(
            app.main_window_settings(window::Position::Centered)
                .position,
            window::Position::Centered
        ));
    }

    fn kept_change(app: &mut App) {
        change_place(app, Size::new(900.0, 700.0), Point::new(40.0, 30.0), false);
    }

    #[test]
    fn a_change_of_the_window_stays_in_memory_until_the_project_leaves() {
        let data = tempfile::tempdir().unwrap();
        let file = data.path().join("places.json");
        let folder = book();
        let mut app = app(&file);
        open(&mut app, &folder);

        kept_change(&mut app);

        assert_eq!(app.places.current.place(), KEPT);
        assert!(!file.exists());
    }

    #[test]
    fn a_different_project_writes_the_place_of_the_project_before_it() {
        let data = tempfile::tempdir().unwrap();
        let file = data.path().join("places.json");
        let (first, second) = (book(), book());
        let mut app = app(&file);
        let root = open(&mut app, &first);
        kept_change(&mut app);

        let next = open(&mut app, &second);

        let places = WindowPlaces::load(Some(file));
        assert_eq!(places.place(&root), Some(KEPT));
        assert_eq!(places.place(&next), None);
    }

    #[test]
    fn the_scratchpad_writes_the_place_of_the_project() {
        let data = tempfile::tempdir().unwrap();
        let file = data.path().join("places.json");
        let folder = book();
        let mut app = app(&file);
        let root = open(&mut app, &folder);
        kept_change(&mut app);

        send(&mut app, Message::OpenScratchpad);

        assert_eq!(WindowPlaces::load(Some(file)).place(&root), Some(KEPT));
    }

    #[test]
    fn a_closed_window_writes_the_place_of_its_project() {
        let data = tempfile::tempdir().unwrap();
        let file = data.path().join("places.json");
        let folder = book();
        let mut app = app(&file);
        let root = open(&mut app, &folder);
        kept_change(&mut app);
        let main = app.main_window;

        send(&mut app, Message::WindowClosed(main));

        assert_eq!(WindowPlaces::load(Some(file)).place(&root), Some(KEPT));
    }

    #[test]
    fn quit_writes_the_maximized_state_with_the_normal_size() {
        let data = tempfile::tempdir().unwrap();
        let file = data.path().join("places.json");
        let folder = book();
        let mut app = app(&file);
        let root = open(&mut app, &folder);
        kept_change(&mut app);
        change_place(
            &mut app,
            Size::new(1920.0, 1080.0),
            Point::new(-8.0, -8.0),
            true,
        );

        send(&mut app, Message::MenuItem(Item::Quit));

        let maximized = Place {
            maximized: true,
            ..KEPT
        };
        assert_eq!(WindowPlaces::load(Some(file)).place(&root), Some(maximized));
    }

    #[test]
    fn without_a_project_the_place_is_not_written() {
        let data = tempfile::tempdir().unwrap();
        let file = data.path().join("places.json");
        let mut app = app(&file);
        kept_change(&mut app);
        let main = app.main_window;

        send(&mut app, Message::WindowClosed(main));

        assert!(!file.exists());
    }

    #[test]
    fn the_preview_window_does_not_change_the_place_of_the_project() {
        let data = tempfile::tempdir().unwrap();
        let file = data.path().join("places.json");
        let folder = book();
        let mut app = app(&file);
        let root = open(&mut app, &folder);
        kept_change(&mut app);
        let preview = window::Id::unique();

        send(
            &mut app,
            Message::WindowResized(preview, Size::new(500.0, 500.0)),
        );
        send(
            &mut app,
            Message::WindowMoved(preview, Point::new(5.0, 5.0)),
        );
        send(&mut app, Message::Maximized(preview, false));
        let main = app.main_window;
        send(&mut app, Message::WindowClosed(main));

        assert_eq!(WindowPlaces::load(Some(file)).place(&root), Some(KEPT));
    }
}
