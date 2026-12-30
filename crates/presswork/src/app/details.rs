use std::path::Path;

use iced::Task;
use iced::widget::operation;
use presswork_project::Publication;

use super::forms::show_problem;
use super::{App, Message};
use crate::book_details::{self, BookDetails, PUBLISHER_INPUT};
use crate::i18n::FluentArgs;
use crate::toolchain_panel::sentence;

impl App {
    pub(super) fn open_details(&mut self) -> Task<Message> {
        let Some(project) = &self.project else {
            return self.tell("book-details-needs-project");
        };
        self.dialogs.details = Some(BookDetails::open(
            &project.manifest().publication,
            self.localizer.region(),
        ));
        operation::focus(PUBLISHER_INPUT)
    }

    pub(super) fn details_message(&mut self, message: book_details::Message) -> Task<Message> {
        match message {
            book_details::Message::Save => self.save_details(),
            book_details::Message::Cancel => {
                self.dialogs.details = None;
                Task::none()
            }
            message => {
                if let Some(details) = &mut self.dialogs.details {
                    details.update(message);
                }
                Task::none()
            }
        }
    }

    fn save_details(&mut self) -> Task<Message> {
        let Some(details) = &self.dialogs.details else {
            return Task::none();
        };
        let Some(publication) = details.finished() else {
            return show_problem();
        };
        match self.write_publication(&publication) {
            Ok(written) => {
                self.dialogs.details = None;
                written
            }
            Err(words) => {
                if let Some(details) = &mut self.dialogs.details {
                    details.refuse(words);
                }
                Task::none()
            }
        }
    }

    /// Gives the reason in words if the manifest does not change.
    pub(super) fn write_publication(
        &mut self,
        publication: &Publication,
    ) -> Result<Task<Message>, String> {
        if self.server_project.is_some() {
            self.keep_server_files();
        }
        let manifest = Path::new(presswork_project::MANIFEST);
        if self.changed_files().iter().any(|file| file == manifest) {
            return Err(self.localizer.text("publish-profiles-unsaved"));
        }
        let Some(project) = &mut self.project else {
            return Ok(Task::none());
        };
        if let Err(error) = project.change_publication(publication) {
            tracing::warn!(%error, "The details of the book did not change");
            let mut args = FluentArgs::new();
            args.set("error", sentence(&error.to_string()));
            return Err(self.localizer.format("book-details-failed", &args));
        }
        tracing::info!("Details of the book changed");
        Ok(self.manifest_written())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::send;
    use super::*;
    use crate::book_details::Field;
    use crate::publish_view;

    const BOOK: &str = "[project]\nname = \"The Book\"\n";

    fn opened() -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("presswork.toml"), BOOK).unwrap();
        fs::write(folder.path().join("main.typ"), "Text.").unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        (app, folder)
    }

    fn details(app: &mut App, message: book_details::Message) {
        send(app, Message::Details(message));
    }

    fn set(app: &mut App, field: Field, text: &str) {
        details(app, book_details::Message::Set(field, text.to_owned()));
    }

    fn saved(folder: &tempfile::TempDir) -> Publication {
        Publication::of_folder(folder.path())
    }

    #[test]
    fn the_details_go_into_the_manifest_and_the_cover() {
        let (mut app, folder) = opened();

        send(&mut app, Message::Publish(publish_view::Message::Details));
        set(&mut app, Field::Publisher, "Field Press");
        set(&mut app, Field::Isbn, "978-0-306-40615-7");
        details(&mut app, book_details::Message::Save);

        assert!(app.dialogs.details.is_none());
        assert_eq!(saved(&folder).publisher, "Field Press");
        send(&mut app, Message::Publish(publish_view::Message::Cover));
        send(&mut app, Message::Cover(crate::cover_dialog::Message::Save));
        let cover = fs::read_to_string(folder.path().join("cover.typ")).unwrap();
        assert!(
            cover.contains("#let isbn = \"978-0-306-40615-7\""),
            "{cover}"
        );
    }

    #[test]
    fn a_wrong_number_or_an_unsaved_manifest_keeps_the_dialog() {
        let (mut app, folder) = opened();
        send(&mut app, Message::MenuItem(crate::menu::Item::Details));
        set(&mut app, Field::Isbn, "123");
        details(&mut app, book_details::Message::Save);
        assert!(app.dialogs.details.is_some());

        set(&mut app, Field::Isbn, "");
        assert!(app.open_file(Path::new("presswork.toml")));
        let insert = presswork_editor::Action::Insert("# A note\n".to_owned());
        send(&mut app, Message::Editor(insert));
        details(&mut app, book_details::Message::Save);

        assert!(app.dialogs.details.is_some());
        assert_eq!(saved(&folder), Publication::default());
        send(&mut app, Message::Escape);
        assert!(app.dialogs.details.is_none());
    }

    #[test]
    fn a_manifest_that_is_gone_tells_the_problem() {
        let (mut app, folder) = opened();
        send(&mut app, Message::Publish(publish_view::Message::Details));
        fs::remove_file(folder.path().join("presswork.toml")).unwrap();

        details(&mut app, book_details::Message::Save);

        assert!(app.dialogs.details.is_some());
    }

    #[test]
    fn the_details_need_a_project() {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);

        send(&mut app, Message::Publish(publish_view::Message::Details));

        assert!(app.dialogs.details.is_none());
        assert_eq!(
            app.notice,
            Some(app.localizer.text("book-details-needs-project"))
        );
    }
}
