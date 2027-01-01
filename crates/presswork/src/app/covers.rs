use std::path::{Path, PathBuf};

use iced::Task;
use iced::widget::operation;
use presswork_project::write_whole;
use presswork_project::{Colors, ExportFormat, ExportProfile, Length};
use presswork_typst::{COVER_FILE, Cover, CoverField};

use super::forms::show_problem;
use super::{App, Message};
use crate::cover_dialog::{self, CoverDialog, TITLE_INPUT};
use crate::design_dialog::difference;
use crate::files;
use crate::publish_view;

impl App {
    pub(super) fn open_cover(&mut self) -> Task<Message> {
        let Some((root, file)) = self.cover_place() else {
            return self.tell("cover-needs-project");
        };
        let original = self.project_text(&root, &file);
        let book = self.book_for_cover();
        let Some(mut dialog) = CoverDialog::open(root, file, original.as_deref(), book) else {
            return self.tell("cover-file-taken");
        };
        let drawn = dialog.draw().map(Message::Cover);
        self.dialogs.cover = Some(dialog);
        Task::batch([drawn, operation::focus(TITLE_INPUT)])
    }

    fn cover_place(&self) -> Option<(PathBuf, PathBuf)> {
        let project = self.project.as_ref()?;
        let folder = project.manifest().main.parent().unwrap_or(Path::new(""));
        Some((project.root().to_path_buf(), folder.join(COVER_FILE)))
    }

    pub(super) fn book_for_cover(&self) -> Cover {
        let mut book = self
            .compiled
            .as_ref()
            .and_then(|output| output.analysis.as_ref())
            .map_or_else(Cover::default, presswork_typst::Analysis::cover);
        if let Some(pages) = self.page_count() {
            book.pages = pages;
        }
        if let Some(project) = &self.project {
            let manifest = project.manifest();
            if book.title.is_empty() {
                book.title.clone_from(&manifest.name);
            }
            book.isbn.clone_from(&manifest.publication.isbn);
            book.blurb.clone_from(&manifest.publication.description);
            if book.problems().contains(&CoverField::Blurb) {
                book.blurb.clear();
            }
        }
        book
    }

    pub(super) fn page_count(&self) -> Option<usize> {
        let output = self.compiled.as_ref()?;
        let shown = output.pages.as_ref().map(Vec::len);
        shown.or_else(|| {
            let document = output.analysis.as_ref()?.shared_document()?;
            Some(document.pages().len())
        })
    }

    pub(super) fn cover_message(&mut self, message: cover_dialog::Message) -> Task<Message> {
        let Some(dialog) = &mut self.dialogs.cover else {
            return Task::none();
        };
        match message {
            cover_dialog::Message::Save => {
                let Some(text) = dialog.finished() else {
                    return show_problem();
                };
                let (root, file) = (dialog.root().to_path_buf(), dialog.file().to_path_buf());
                let bleed = dialog.bleed();
                self.dialogs.cover = None;
                self.save_cover(&root, &file, &text, bleed)
            }
            cover_dialog::Message::Cancel => {
                self.dialogs.cover = None;
                Task::none()
            }
            message => dialog.update(message).map(Message::Cover),
        }
    }

    #[cfg(test)]
    pub(crate) fn draw_cover(&mut self, pages: usize) {
        if let Some(cover) = &mut self.dialogs.cover {
            cover.draw_now(pages);
        }
    }

    fn save_cover(
        &mut self,
        root: &Path,
        file: &Path,
        text: &str,
        bleed: Option<Length>,
    ) -> Task<Message> {
        let written = match self.project_text(root, file) {
            Some(old) => {
                let edits = difference(&old, text).into_iter().collect();
                self.edit_project_ranges(root, file, edits)
                    .map_or_else(|| Ok(Task::none()), Err)
            }
            None => self.make_text_file(root, file, text),
        };
        let written = match written {
            Ok(written) => written,
            Err(problem) => {
                self.notice = Some(problem);
                return Task::none();
            }
        };
        let is_known = self.project.as_ref().is_some_and(|project| {
            project
                .manifest()
                .export_profiles()
                .iter()
                .any(|profile| profile.main.as_deref() == Some(file))
        });
        if is_known {
            return written;
        }
        let profile = ExportProfile {
            main: Some(file.to_path_buf()),
            colors: Some(Colors::Cmyk),
            bleed,
            ..ExportProfile::named(
                &self.localizer.text("cover-profile-name"),
                ExportFormat::Pdf,
            )
        };
        let added = self.change_profiles(publish_view::Message::AddProfile(Box::new(profile)));
        Task::batch([written, added])
    }

    pub(super) fn make_text_file(
        &mut self,
        root: &Path,
        file: &Path,
        text: &str,
    ) -> Result<Task<Message>, String> {
        let name = files::display_path(file);
        files::make_file(root, file)
            .map_err(|error| files::file_error_text(&self.localizer, error, &name))?;
        write_whole(&root.join(file), text).map_err(|error| {
            tracing::error!(%error, "The file was not written");
            files::file_error_text(&self.localizer, files::FileError::MakeFailed, &name)
        })?;
        self.refresh_files();
        Ok(self.share_new_file(file, text))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::send;
    use super::*;

    fn opened(manifest: &str) -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("presswork.toml"), manifest).unwrap();
        fs::write(
            folder.path().join("main.typ"),
            "#set document(author: \"Ann Field\")\n#set page(width: 100mm, height: 150mm)\nOne.\n#pagebreak()\nTwo.\n#pagebreak()\nThree.",
        )
        .unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        app.compile_now();
        (app, folder)
    }

    fn publish(app: &mut App, message: publish_view::Message) {
        send(app, Message::Publish(message));
    }

    fn cover(app: &mut App, message: cover_dialog::Message) {
        send(app, Message::Cover(message));
    }

    fn profiles(app: &App) -> Vec<ExportProfile> {
        app.project.as_ref().unwrap().manifest().export_profiles()
    }

    const BOOK: &str = "[project]\nname = \"The Book\"\n";

    #[test]
    fn a_new_cover_becomes_a_file_and_an_export_profile() {
        let (mut app, folder) = opened(BOOK);

        publish(&mut app, publish_view::Message::Cover);
        assert!(app.dialogs.cover.is_some());
        cover(&mut app, cover_dialog::Message::Save);

        assert!(app.dialogs.cover.is_none());
        assert_eq!(app.notice, None);
        let text = fs::read_to_string(folder.path().join("cover.typ")).unwrap();
        let made = Cover::read(&text).unwrap();
        assert_eq!(
            (made.title.as_str(), made.author.as_str()),
            ("The Book", "Ann Field")
        );
        assert_eq!(
            (made.width.as_str(), made.height.as_str()),
            ("100mm", "150mm")
        );
        assert_eq!(made.pages, 3);
        let index = profiles(&app)
            .iter()
            .position(|profile| profile.main.as_deref() == Some(Path::new("cover.typ")))
            .unwrap();
        app.export_now(index);
        let bytes = fs::read(folder.path().join("cover.pdf")).unwrap();
        assert!(bytes.starts_with(b"%PDF-"));
    }

    #[test]
    fn all_profiles_export_at_one_time_and_their_files_open() {
        let (mut app, folder) = opened(BOOK);
        publish(&mut app, publish_view::Message::Cover);
        cover(&mut app, cover_dialog::Message::Save);

        let exports = app.update(Message::Publish(publish_view::Message::ExportAll));
        for message in crate::testing::run_task(exports) {
            let _ = app.update(message);
        }

        assert!(folder.path().join("main.pdf").is_file());
        assert!(folder.path().join("cover.pdf").is_file());
        app.opener.file = |file| file.ends_with("main.pdf") && file.is_file();
        publish(&mut app, publish_view::Message::Open(0));
        assert_eq!(app.notice, None);
        publish(&mut app, publish_view::Message::ShowInFolder(1));
        assert_eq!(
            app.notice.as_deref(),
            Some("The system did not open cover.pdf.")
        );
        publish(&mut app, publish_view::Message::Open(9));
    }

    #[test]
    fn a_change_of_the_cover_keeps_one_profile() {
        let (mut app, folder) = opened(BOOK);
        publish(&mut app, publish_view::Message::Cover);
        cover(&mut app, cover_dialog::Message::Save);
        let before = profiles(&app);

        publish(&mut app, publish_view::Message::Cover);
        let title = cover_dialog::Message::Set(CoverField::Title, "Ink".to_owned());
        cover(&mut app, title);
        cover(&mut app, cover_dialog::Message::Save);

        assert_eq!(profiles(&app), before);
        let text = fs::read_to_string(folder.path().join("cover.typ")).unwrap();
        assert_eq!(Cover::read(&text).unwrap().title, "Ink");
    }

    #[test]
    fn a_different_file_with_the_name_stays() {
        let (mut app, folder) = opened(BOOK);
        fs::write(folder.path().join("cover.typ"), "= A chapter").unwrap();

        publish(&mut app, publish_view::Message::Cover);

        assert!(app.dialogs.cover.is_none() && app.notice.is_some());
        let text = fs::read_to_string(folder.path().join("cover.typ")).unwrap();
        assert_eq!(text, "= A chapter");
    }

    #[test]
    fn escape_closes_the_cover_and_writes_nothing() {
        let (mut app, folder) = opened(BOOK);
        publish(&mut app, publish_view::Message::Cover);

        send(&mut app, Message::Escape);

        assert!(app.dialogs.cover.is_none());
        assert!(!folder.path().join("cover.typ").exists());
        cover(&mut app, cover_dialog::Message::Save);
        assert!(!folder.path().join("cover.typ").exists());
    }

    #[test]
    fn a_cover_needs_a_project() {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);

        publish(&mut app, publish_view::Message::Cover);

        assert!(app.dialogs.cover.is_none());
        assert_eq!(app.notice, Some(app.localizer.text("cover-needs-project")));
    }
}
