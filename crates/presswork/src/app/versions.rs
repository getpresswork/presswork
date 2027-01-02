use iced::{Element, Task};
use presswork_ui::theme as ui_theme;

use super::{App, Message, Pane};
use crate::versions;

impl App {
    pub(super) fn has_versions(&self) -> bool {
        self.project.is_some() && self.server_project.is_none() && self.file.is_some()
    }

    pub(super) fn follow_versions(&mut self) {
        if !self.has_versions() || !self.shows_pane(Pane::History) {
            return;
        }
        let (Some(project), Some(file)) = (&self.project, &self.file) else {
            return;
        };
        let shown = &mut self.beside.versions;
        shown.follow(project.root(), file, self.saved);
        shown.refresh(&self.editor);
    }

    pub(super) fn versions_area(&self) -> Element<'_, Message> {
        self.beside
            .versions
            .view(&self.localizer, ui_theme::colors(&self.theme()))
            .map(Message::Versions)
    }

    pub(super) fn versions_message(&mut self, message: &versions::Message) -> Task<Message> {
        match message {
            versions::Message::Back => self.beside.versions.back(),
            versions::Message::Restore => {
                let old = self.beside.versions.old_text().map(str::to_owned);
                return old.map_or_else(Task::none, |old| self.restore_as_suggestions(&old));
            }
            versions::Message::Select(version) => {
                let (Some(project), Some(file)) = (&self.project, &self.file) else {
                    return Task::none();
                };
                match versions::read(project.root(), file, *version) {
                    Ok(old) => self.beside.versions.compare(*version, old),
                    Err(error) => {
                        tracing::warn!(%error, "The earlier version was not read");
                        self.notice = Some(self.localizer.text("versions-unreadable"));
                    }
                }
            }
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use presswork_text::SuggestionKind;

    use super::super::send;
    use super::*;

    const MAIN: &str = "main.typ";
    const EMPTY: &str = "This file has no earlier versions. Presswork keeps the first one when you change \
                         the text.";

    fn opened(text: &str) -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"The Book\"\n",
        )
        .unwrap();
        fs::write(folder.path().join(MAIN), text).unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        (app, folder)
    }

    fn insert(app: &mut App, words: &str) {
        let action = presswork_editor::Action::Insert(words.to_owned());
        send(app, Message::Editor(action));
    }

    fn shows(app: &App, words: &str) -> bool {
        iced_test::simulator(app.versions_area())
            .find(words)
            .is_ok()
    }

    #[test]
    fn an_earlier_version_of_a_local_file_comes_back() {
        let (mut app, folder) = opened("Good paper.");
        send(&mut app, Message::Pane(Pane::History));
        assert!(app.shows_pane(Pane::History));
        assert!(shows(&app, EMPTY));

        insert(&mut app, "Bad ink. ");
        app.save_all();
        send(&mut app, Message::Pane(Pane::Preview));
        send(&mut app, Message::Pane(Pane::History));

        let versions = versions::list(folder.path(), Path::new(MAIN));
        assert_eq!(versions.len(), 1);
        assert!(!shows(&app, EMPTY));
        send(
            &mut app,
            Message::Versions(versions::Message::Select(versions[0])),
        );
        assert!(shows(&app, "Good paper."));
        assert!(shows(&app, "1 line added, 1 line removed"));

        send(&mut app, Message::Versions(versions::Message::Restore));
        let restored = app.editor.document().suggestions().len();
        assert_ne!(restored, 0);
        assert!(shows(&app, "The text has no changes since this version."));
        send(&mut app, Message::Versions(versions::Message::Back));
        send(&mut app, Message::Versions(versions::Message::Restore));
        assert_eq!(app.editor.document().suggestions().len(), restored);
    }

    #[test]
    fn a_restored_line_changes_only_in_its_words() {
        let (mut app, folder) = opened("Good ink dries slowly on this paper.");
        send(
            &mut app,
            Message::Editor(presswork_editor::Action::SelectAll),
        );
        insert(&mut app, "Good ink dries fast on this paper.");
        app.save_all();
        send(&mut app, Message::Pane(Pane::History));
        let version = versions::list(folder.path(), Path::new(MAIN))[0];
        send(
            &mut app,
            Message::Versions(versions::Message::Select(version)),
        );

        send(&mut app, Message::Versions(versions::Message::Restore));

        let document = app.editor.document();
        let text = document.buffer().text();
        let words: Vec<(SuggestionKind, &str)> = document
            .suggestions()
            .iter()
            .map(|suggestion| {
                let range = suggestion.range.start.offset()..suggestion.range.end.offset();
                (suggestion.kind, &text[range])
            })
            .collect();
        assert_eq!(
            words,
            [
                (SuggestionKind::Deletion, "fast"),
                (SuggestionKind::Insertion, "slowly")
            ]
        );
    }

    #[test]
    fn a_new_project_does_not_show_a_version_of_the_old_one() {
        let (mut app, folder) = opened("Good paper.");
        insert(&mut app, "Bad ink. ");
        app.save_all();
        send(&mut app, Message::Pane(Pane::History));
        let versions = versions::list(folder.path(), Path::new(MAIN));
        assert!(shows(&app, "Versions of main.typ on this computer"));
        let select = versions::Message::Select(versions[0]);
        send(&mut app, Message::Versions(select));
        assert!(shows(&app, "Good paper."));

        let (_, other) = opened("Another book.");
        let other = other.path().to_path_buf();
        send(&mut app, Message::FolderPicked(Some(other)));

        send(&mut app, Message::Pane(Pane::History));
        assert!(app.shows_pane(Pane::History));
        assert!(!shows(&app, "Good paper."));
        send(&mut app, Message::Versions(versions::Message::Restore));
        assert_eq!(app.editor.document().suggestions().len(), 0);
    }

    #[test]
    fn an_old_chapter_is_typeset_with_the_rest_of_the_book() {
        let (mut app, folder) = opened("#set page(width: 60mm)\n#include \"one.typ\"");
        fs::write(folder.path().join("one.typ"), "New.").unwrap();

        assert_eq!(&*app.sources_with("Old.").main, "Old.");
        app.open_file(Path::new("one.typ"));
        insert(&mut app, "Very ");
        let sources = app.sources_with("Old.");

        assert!(sources.main.starts_with("#set page(width: 60mm)"));
        assert_eq!(sources.files, [("one.typ".into(), "Old.".into())]);
    }

    #[test]
    fn a_version_that_is_gone_shows_a_notice() {
        let (mut app, _folder) = opened("Good paper.");
        let gone = versions::Message::Select(jiff::Timestamp::UNIX_EPOCH);

        send(&mut app, Message::Versions(gone));

        assert_eq!(
            app.notice.as_deref(),
            Some("Presswork cannot read this version.")
        );
    }

    #[test]
    fn a_text_without_a_project_has_no_versions() {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        let gone = versions::Message::Select(jiff::Timestamp::UNIX_EPOCH);

        send(&mut app, Message::Versions(gone));

        assert!(!app.has_versions());
        assert_eq!(app.notice, None);
    }
}
