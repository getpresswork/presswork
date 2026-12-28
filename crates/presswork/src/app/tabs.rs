use std::path::Path;

use iced::advanced::widget::{Id, operate};
use iced::{Element, Fill, Task};
use presswork_ui::font;
use presswork_ui::reveal::reveal;
use presswork_ui::widget::text;

use super::{App, Message};
use presswork_project::Project;

use crate::editor_tabs::{self, TabPlace};
use crate::file_panel;

impl App {
    pub(super) fn show_active_tab(&mut self) -> Task<Message> {
        let place = TabPlace {
            file: self.file.clone(),
            workspace: self.workspace,
            room: self.room,
            pane: self.pane,
            tools: self.open_side_tools().len(),
            alone: self.shows_only_text(),
        };
        if !self.tabs.go_to(place) {
            return Task::none();
        }
        operate(reveal(
            Id::new(editor_tabs::LIST),
            Id::new(editor_tabs::ACTIVE),
        ))
    }

    pub(super) fn show_open_file(&mut self) -> Task<Message> {
        let files = self.project.as_ref().map_or_default(Project::files);
        let shown = self.file_panel.is_open() && self.shows_write();
        let open = self.file.as_deref().filter(|_| shown && !files.is_empty());
        if !self.file_panel.follow(open, files) {
            return Task::none();
        }
        operate(reveal(
            Id::new(file_panel::LIST),
            Id::new(file_panel::ACTIVE),
        ))
    }

    pub(super) fn fold(&mut self, folder: &Path) {
        let files = self.project.as_ref().map_or_default(Project::files);
        self.file_panel.fold(folder, files);
        if let Some(root) = self.place_folder() {
            self.places.keep_folds(&root, self.file_panel.folds());
        }
    }

    pub(super) fn tab_message(&mut self, message: editor_tabs::Message) -> Task<Message> {
        let (next, closed) = match message {
            editor_tabs::Message::Select(path) => (Some(path), None),
            editor_tabs::Message::Close(path) => {
                let files = self.project.as_ref().map_or_default(Project::files);
                (
                    self.tabs.close(&path, self.file.as_deref(), files),
                    Some(path),
                )
            }
        };
        let opened = next.map_or_else(Task::none, |path| {
            self.file_message(file_panel::Message::Open(path))
        });
        if let Some(closed) = closed {
            self.tabs.remove(&closed);
        }
        opened
    }

    /// Opens the tab after the active tab, or before it. After the last tab
    /// comes the first one.
    pub(super) fn next_tab(&mut self, back: bool) -> Task<Message> {
        let files = self.project.as_ref().map_or_default(Project::files);
        let shown = self.tabs.shown(self.file.as_deref(), files);
        let active = shown
            .iter()
            .position(|path| Some(path.as_path()) == self.file.as_deref())
            .filter(|_| self.shows_write() && shown.len() > 1);
        let Some(active) = active else {
            return Task::none();
        };
        let step = if back { shown.len() - 1 } else { 1 };
        let next = shown[(active + step) % shown.len()].clone();
        self.tab_message(editor_tabs::Message::Select(next))
    }

    pub(super) fn close_tab(&mut self) -> Task<Message> {
        match self.file.clone().filter(|_| self.shows_write()) {
            Some(file) => self.tab_message(editor_tabs::Message::Close(file)),
            None => Task::none(),
        }
    }

    pub(super) fn tab_strip(&self) -> Element<'_, Message> {
        let Some(project) = &self.project else {
            return text(self.editor_title())
                .font(font::UI_SEMIBOLD)
                .width(Fill)
                .into();
        };
        let shown = self.tabs.shown(self.file.as_deref(), project.files());
        editor_tabs::view(
            shown,
            self.file.as_deref(),
            &self.marked_files(),
            &self.localizer,
        )
        .map(Message::Tabs)
    }
}

#[cfg(test)]
mod tests {
    use iced::keyboard::{Modifiers, key::Named};
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::super::send;
    use super::*;
    use crate::testing::Hands;
    use crate::workspace::Workspace;

    fn opened() -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"The Book\"\n",
        )
        .unwrap();
        fs::write(folder.path().join("main.typ"), "= Book\n").unwrap();
        fs::write(folder.path().join("notes.typ"), "Notes.\n").unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        (app, folder)
    }

    #[test]
    fn the_keys_change_and_close_the_tabs() {
        let (mut app, folder) = opened();
        fs::write(folder.path().join("part.typ"), "Part.\n").unwrap();
        app.refresh_files();
        let mut hands = Hands::on(app);
        for file in ["notes.typ", "part.typ"] {
            let open = file_panel::Message::Open(PathBuf::from(file));
            hands.tell(Message::Files(open));
        }
        let back = Modifiers::CTRL | Modifiers::SHIFT;
        for (modifiers, file) in [
            (Modifiers::CTRL, "main.typ"),
            (Modifiers::CTRL, "notes.typ"),
            (back, "main.typ"),
            (back, "part.typ"),
        ] {
            hands.press(Named::Tab, modifiers);
            assert_eq!(hands.app.file.as_deref(), Some(Path::new(file)));
        }

        hands.press_letter("w", Modifiers::COMMAND);
        assert_eq!(hands.app.file.as_deref(), Some(Path::new("notes.typ")));
        hands.press_letter("w", Modifiers::COMMAND);
        hands.press_letter("w", Modifiers::COMMAND);
        assert_eq!(hands.app.file.as_deref(), Some(Path::new("main.typ")));
        assert_eq!(hands.app.editor.document().buffer().to_string(), "= Book\n");
    }

    #[test]
    fn the_strip_moves_to_the_active_tab() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"The Book\"\n",
        )
        .unwrap();
        fs::write(folder.path().join("main.typ"), "= Book\n").unwrap();
        let names: Vec<String> = (10..20)
            .map(|number| format!("chapter-number-{number}.typ"))
            .collect();
        for name in &names {
            fs::write(folder.path().join(name), "Text.\n").unwrap();
        }
        let app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        let mut hands = Hands::on(app);
        let root = folder.path().to_path_buf();
        hands.tell(Message::FolderPicked(Some(root)));
        let whole = |hands: &mut Hands| hands.visible_part(editor_tabs::ACTIVE) > 0.99;

        for name in &names {
            let open = file_panel::Message::Open(PathBuf::from(name));
            hands.tell(Message::Files(open));
            assert!(whole(&mut hands), "{name}");
        }
        let first = editor_tabs::Message::Select(PathBuf::from("main.typ"));
        hands.tell(Message::Tabs(first));
        assert!(whole(&mut hands));

        let last = PathBuf::from(&names[9]);
        hands.tell(Message::Tabs(editor_tabs::Message::Select(last)));
        hands.tell(Message::SelectWorkspace(Workspace::Home));
        hands.tell(Message::SelectWorkspace(Workspace::Write));
        assert!(whole(&mut hands));

        hands.press(Named::F11, Modifiers::empty());
        assert!(hands.app.shows_only_text());
        hands.press(Named::F11, Modifiers::empty());
        assert!(whole(&mut hands));
    }

    #[test]
    fn the_files_panel_moves_to_the_open_file_and_opens_its_folder() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"The Book\"\n",
        )
        .unwrap();
        fs::write(folder.path().join("main.typ"), "= Book\n").unwrap();
        fs::create_dir(folder.path().join("chapters")).unwrap();
        for number in 1..60 {
            let name = format!("chapters/chapter{number}.typ");
            fs::write(folder.path().join(name), "Text.\n").unwrap();
        }
        let app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        let mut hands = Hands::on(app);
        hands.tell(Message::FolderPicked(Some(folder.path().to_path_buf())));
        let chapters = PathBuf::from("chapters");
        hands.tell(Message::Files(file_panel::Message::Fold(chapters)));
        assert!(hands.visible_part(file_panel::ACTIVE) > 0.99);

        for name in [
            "chapters/chapter48.typ",
            "main.typ",
            "chapters/chapter3.typ",
        ] {
            let open = editor_tabs::Message::Select(PathBuf::from(name));
            hands.tell(Message::Tabs(open));
            assert!(hands.visible_part(file_panel::ACTIVE) > 0.99, "{name}");
        }
    }

    fn shown(app: &App) -> Vec<PathBuf> {
        app.tabs
            .shown(app.file.as_deref(), app.project.as_ref().unwrap().files())
    }

    #[test]
    fn an_opened_file_gets_a_tab_and_a_click_on_a_tab_opens_its_file() {
        let (mut app, _folder) = opened();

        send(
            &mut app,
            Message::Files(file_panel::Message::Open(PathBuf::from("notes.typ"))),
        );
        assert_eq!(
            shown(&app),
            [PathBuf::from("main.typ"), PathBuf::from("notes.typ")]
        );

        send(
            &mut app,
            Message::Tabs(editor_tabs::Message::Select(PathBuf::from("main.typ"))),
        );

        assert_eq!(app.file.as_deref(), Some(Path::new("main.typ")));
    }

    #[test]
    fn closing_the_active_tab_opens_the_other_file() {
        let (mut app, _folder) = opened();
        send(
            &mut app,
            Message::Files(file_panel::Message::Open(PathBuf::from("notes.typ"))),
        );

        send(
            &mut app,
            Message::Tabs(editor_tabs::Message::Close(PathBuf::from("notes.typ"))),
        );

        assert_eq!(app.file.as_deref(), Some(Path::new("main.typ")));
        assert_eq!(shown(&app), [PathBuf::from("main.typ")]);
    }

    #[test]
    fn another_project_starts_with_its_own_tabs() {
        let (mut app, _folder) = opened();
        send(
            &mut app,
            Message::Files(file_panel::Message::Open(PathBuf::from("notes.typ"))),
        );
        let (_, other) = opened();

        send(
            &mut app,
            Message::FolderPicked(Some(other.path().to_path_buf())),
        );

        assert_eq!(shown(&app), [PathBuf::from("main.typ")]);
    }
}
