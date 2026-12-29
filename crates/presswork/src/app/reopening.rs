use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use iced::Task;
use presswork_editor::{Action, Editor};
use presswork_text::{LineColumn, Unit};

use super::{App, Message};
use crate::open_windows::{OpenFile, OpenWindow, Place, Shown};
use crate::server_project::ServerProject;
use crate::workspace::Workspace;

#[derive(Debug, Default)]
pub(super) struct Reopening {
    window: Option<OpenWindow>,
    places: BTreeMap<PathBuf, Place>,
}

impl App {
    pub(crate) fn open_window(&self) -> OpenWindow {
        let Some(project) = &self.project else {
            if let Some(waits) = &self.reopening.window {
                return waits.clone();
            }
            let written = self.workspace != Workspace::Home && self.scratchpad.is_kept();
            return OpenWindow::of(if written {
                Shown::Scratchpad(place_of(&self.editor))
            } else {
                Shown::Home
            });
        };
        let shown = self.server_project.as_ref().map_or_else(
            || Shown::Folder(project.root().to_path_buf()),
            |server| Shown::Server(server.id()),
        );
        let files = self
            .tabs
            .shown(self.file.as_deref(), project.files())
            .into_iter()
            .map(|path| OpenFile {
                cursor: self.place_in(&path),
                path,
            })
            .collect();
        OpenWindow {
            shown,
            files,
            active: self.file.clone(),
        }
    }

    fn place_in(&self, path: &Path) -> Place {
        if let Some(place) = self.reopening.places.get(path) {
            return *place;
        }
        if self.file.as_deref() == Some(path) {
            return place_of(&self.editor);
        }
        self.others
            .get(path)
            .map_or_else(Place::default, |open| place_of(&open.editor))
    }

    pub(crate) fn reopen(&mut self, window: OpenWindow) -> Task<Message> {
        match &window.shown {
            Shown::Home => self.request_compile(),
            Shown::Scratchpad(place) => {
                let place = *place;
                let task = self.update(Message::OpenScratchpad);
                let _ = self.go_to_place(place);
                task
            }
            Shown::Folder(root) => {
                let root = root.clone();
                let task = self.open_project(&root);
                if self.shows_project(&root) {
                    self.reopen_files(&window);
                }
                task
            }
            Shown::Server(_) => {
                self.reopening.window = Some(window);
                self.request_compile()
            }
        }
    }

    pub(super) fn reopen_server_project(&mut self) -> Task<Message> {
        let Some(window) = self.reopening.window.take() else {
            return Task::none();
        };
        let Shown::Server(id) = window.shown else {
            return Task::none();
        };
        if self.project.is_some() {
            return Task::none();
        }
        let Some(document) = self.server_dialog.main_document(id) else {
            tracing::warn!("The server does not have the project that was open");
            return Task::none();
        };
        let task = self.open_server_document(document);
        if self.server_project.as_ref().map(ServerProject::id) == Some(id) {
            self.reopen_files(&window);
        }
        task
    }

    fn reopen_files(&mut self, window: &OpenWindow) {
        let mut open = Vec::new();
        for OpenFile { path, cursor } in &window.files {
            if self.has_file(path) && self.open_file(path) {
                self.put_cursor(path, *cursor);
                open.push(path.clone());
            }
        }
        if let Some(active) = &window.active
            && self.has_file(active)
        {
            self.open_file(active);
        }
        self.tabs.set(open);
    }

    fn has_file(&self, path: &Path) -> bool {
        self.project
            .as_ref()
            .is_some_and(|project| project.files().iter().any(|file| file == path))
    }

    fn put_cursor(&mut self, path: &Path, place: Place) {
        if self.server_project.is_some() && self.editor.document().buffer().is_empty() {
            self.reopening.places.insert(path.to_path_buf(), place);
        } else {
            let _ = self.go_to_place(place);
        }
    }

    fn go_to_place(&mut self, place: Place) -> Task<Message> {
        self.edit(move_to(&self.editor, place))
    }

    pub(super) fn text_arrived(&mut self, path: &Path) {
        let Some(place) = self.reopening.places.remove(path) else {
            return;
        };
        let editor = if self.file.as_deref() == Some(path) {
            &mut self.editor
        } else if let Some(open) = self.others.get_mut(path) {
            &mut open.editor
        } else {
            return;
        };
        let action = move_to(editor, place);
        if let Err(error) = editor.perform(action, std::time::Instant::now()) {
            tracing::warn!(%error, "The cursor did not go to its place");
        }
    }
}

fn place_of(editor: &Editor) -> Place {
    let document = editor.document();
    let head = document.selection().primary().head;
    let LineColumn { line, column } = document.buffer().line_column(head, Unit::Char);
    Place { line, column }
}

fn move_to(editor: &Editor, place: Place) -> Action {
    let place = LineColumn {
        line: place.line,
        column: place.column,
    };
    Action::MoveTo {
        position: editor.document().buffer().position(place, Unit::Char),
        extend: false,
        goal: None,
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::super::send;
    use super::*;
    use crate::editor_tabs;
    use crate::file_panel;

    fn app() -> App {
        App::with_toolchains(presswork_log::LogStore::with_capacity(10), None)
    }

    fn book() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (name, text) in [
            ("presswork.toml", "[project]\nname = \"Book\"\n"),
            ("main.typ", "= Book\n\nÄpfel und mehr."),
            ("one.typ", "One.\nLine two."),
            ("two.typ", "Two."),
        ] {
            fs::write(folder.path().join(name), text).unwrap();
        }
        folder
    }

    fn open(app: &mut App, name: &str) {
        send(
            app,
            Message::Files(file_panel::Message::Open(PathBuf::from(name))),
        );
    }

    fn put(app: &mut App, line: usize, column: usize) {
        let _ = app.go_to_place(Place { line, column });
    }

    fn used(folder: &Path) -> App {
        let mut app = app();
        send(&mut app, Message::FolderPicked(Some(folder.to_path_buf())));
        put(&mut app, 2, 3);
        open(&mut app, "two.typ");
        open(&mut app, "one.typ");
        put(&mut app, 1, 4);
        app
    }

    #[test]
    fn the_files_and_the_cursors_of_a_window_come_back() {
        let folder = book();
        let before = used(folder.path()).open_window();

        let mut app = app();
        let _ = app.reopen(before.clone());

        assert_eq!(app.open_window(), before);
        assert_eq!(app.text(), "One.\nLine two.");
        assert_eq!(app.cursor().offset(), 9);
        open(&mut app, "main.typ");
        assert_eq!(app.cursor().offset(), "= Book\n\nÄpf".len());
    }

    #[test]
    fn a_file_that_was_closed_or_is_not_there_does_not_come_back() {
        let folder = book();
        let mut last = used(folder.path());
        let main = PathBuf::from("main.typ");
        send(&mut last, Message::Tabs(editor_tabs::Message::Close(main)));
        let before = last.open_window();
        fs::remove_file(folder.path().join("two.typ")).unwrap();

        let mut app = app();
        let _ = app.reopen(before);

        let window = app.open_window();
        let open: Vec<_> = window.files.iter().map(|file| file.path.clone()).collect();
        assert_eq!(open, [PathBuf::from("one.typ")]);
    }

    #[test]
    fn unsaved_text_comes_back_with_its_cursor() {
        let folder = book();
        let mut last = used(folder.path());
        let typed = Action::Insert("new ".to_owned());
        send(&mut last, Message::Editor(typed));
        last.recovery.settle();

        let mut app = app();
        let _ = app.reopen(last.open_window());

        assert_eq!(app.text(), "One.\nLinenew  two.");
        assert_eq!(app.cursor().offset(), 13);
        assert!(app.shown_notice().is_some());
    }

    #[test]
    fn a_window_with_a_missing_folder_shows_the_problem() {
        let folder = book();
        let before = used(folder.path()).open_window();
        drop(folder);

        let mut app = app();
        let _ = app.reopen(before);

        assert!(app.notice.is_some());
        assert_eq!(app.open_window(), OpenWindow::of(Shown::Home));
    }
}
