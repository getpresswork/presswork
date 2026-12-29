use std::path::Path;

use iced::Task;
use iced::widget::operation;
use presswork_editor::Editor;
use presswork_text::line_replacements;
use presswork_typst::{PageNames, changed_pages, needs_structure};

use super::notices::NoticeAction;
use super::{App, EDITOR, Message, export_profiles};
use crate::design_dialog::difference;
use crate::lock_dialog::{self, LockDialog, pages_text};
use crate::page_lock::{ExportedPages, OpenText, PageLocks};

/// What the app knows about the pages that a person approved or exported.
#[derive(Default)]
pub(super) struct ApprovedPages {
    pub(super) locks: PageLocks,
    pub(super) exported: ExportedPages,
    /// The texts of the compilation that runs, and of the last one.
    compiling: Vec<OpenText>,
    compiled: Option<Vec<OpenText>>,
}

impl ApprovedPages {
    pub(super) fn opened(&mut self, text: OpenText) {
        self.locks.opened(&text);
        if let Some(texts) = &mut self.compiled {
            text.clone().join(texts);
        }
        text.join(&mut self.compiling);
    }
}

impl App {
    pub(super) fn load_approved_pages(&mut self, root: &Path) {
        self.approved = ApprovedPages {
            locks: PageLocks::load(root),
            exported: ExportedPages::load(root),
            ..ApprovedPages::default()
        };
    }

    pub(super) fn keep_compile_texts(&mut self) {
        self.approved.compiling = self.open_texts();
    }

    pub(super) fn compile_texts_are_used(&mut self) {
        self.approved.compiled = Some(std::mem::take(&mut self.approved.compiling));
    }

    fn open_texts(&self) -> Vec<OpenText> {
        self.others
            .iter()
            .map(|(path, open)| (path, &open.editor))
            .chain(self.file.as_ref().map(|file| (file, &self.editor)))
            .map(|(file, editor)| OpenText::of(file, editor))
            .collect()
    }

    pub(super) fn follow_pages(&mut self, pages: Vec<u128>) {
        if pages.is_empty() {
            return;
        }
        let texts = self.approved.compiled.clone();
        let names = self
            .pages_analysis
            .as_ref()
            .map_or_else(PageNames::default, |analysis| analysis.page_names().clone());
        self.approved.locks.set_names(names);
        let tells = self.approved.locks.follow(pages, texts);
        self.show_page_marks();
        self.show_changed_exports();
        self.settle_page_offer(tells);
    }

    fn show_page_marks(&mut self) {
        let locks = &self.approved.locks;
        self.preview
            .set_page_marks(locks.locked(), locks.changed(), locks.edited().to_vec());
    }

    /// Gives each profile the pages that changed after its last complete export.
    pub(super) fn show_changed_exports(&mut self) {
        let Some(project) = &self.project else {
            return;
        };
        let pages = self.approved.locks.pages();
        let changed = export_profiles(project)
            .0
            .into_iter()
            .filter(|profile| {
                profile.main.is_none()
                    && profile.format == presswork_project::ExportFormat::Pdf
                    && !profile.standards.iter().any(|name| needs_structure(name))
            })
            .filter_map(|profile| {
                let before = self.approved.exported.of(&profile.name)?;
                Some((profile.name, changed_pages(before, pages)))
            })
            .filter(|(_, pages)| !pages.is_empty())
            .collect();
        self.publish
            .set_changed(changed, self.approved.locks.names().clone());
    }

    pub(super) fn keep_exported_pages(&mut self, profile: &str, pages: Vec<u128>) {
        let Some(project) = self.project.as_ref().filter(|_| !pages.is_empty()) else {
            return;
        };
        let kept = self.approved.exported.keep(project.root(), profile, pages);
        if let Err(error) = kept {
            tracing::warn!(%error, "The pages of the export were not kept");
        }
        self.show_changed_exports();
    }

    fn settle_page_offer(&mut self, tells: bool) {
        let was_open = self.close_page_offer();
        let changed = self.approved.locks.changed();
        let Some(first) = changed.first().filter(|_| tells || was_open) else {
            return;
        };
        let action = if self.can_undo_to_locked_pages() {
            NoticeAction::UndoPages
        } else {
            NoticeAction::ShowPage(*first)
        };
        let text = pages_text(
            "lock-notice",
            &changed,
            self.approved.locks.names(),
            &self.localizer,
        );
        self.offer(text, action);
    }

    fn close_page_offer(&mut self) -> bool {
        let count = self.offers.len();
        self.offers.retain(|offer| !offer.is_about_locked_pages());
        self.offers.len() != count
    }

    /// `true` if only the edits of this window are between the text and the text
    /// in which the locked pages were correct.
    fn can_undo_to_locked_pages(&self) -> bool {
        let now = self.open_texts();
        let Some(texts) = self.approved.locks.before(&now) else {
            return false;
        };
        let mut changed = false;
        for old in texts {
            let Some(editor) = self.editor_of(&old.file) else {
                return false;
            };
            if editor.id() != old.editor || editor.arrived() != old.arrived {
                return false;
            }
            changed |= editor.document().buffer() != &old.text;
        }
        changed
    }

    fn editor_of(&self, file: &Path) -> Option<&Editor> {
        if self.file.as_deref() == Some(file) {
            return Some(&self.editor);
        }
        self.others.get(file).map(|open| &open.editor)
    }

    /// One undo in the editor brings the edits back.
    pub(super) fn undo_to_locked_pages(&mut self) -> Task<Message> {
        let root = self
            .project
            .as_ref()
            .map(|project| project.root().to_path_buf());
        let now = self.open_texts();
        let texts = self.approved.locks.before(&now).map(<[OpenText]>::to_vec);
        let (Some(root), Some(texts)) = (root, texts) else {
            return Task::none();
        };
        if !self.can_undo_to_locked_pages() {
            return Task::none();
        }
        for old in texts {
            let Some(editor) = self.editor_of(&old.file) else {
                continue;
            };
            let (now, before) = (editor.document().buffer().to_string(), old.text.to_string());
            let edits: Vec<_> = line_replacements(&now, &before)
                .into_iter()
                .filter_map(|(lines, new)| {
                    let (range, new) = difference(&now[lines.clone()], &new)?;
                    Some((lines.start + range.start..lines.start + range.end, new))
                })
                .collect();
            if edits.is_empty() {
                continue;
            }
            if let Some(problem) = self.edit_project_ranges(&root, &old.file, edits) {
                self.notice = Some(problem);
                break;
            }
        }
        self.request_compile()
    }

    pub(super) fn open_page_locks(&mut self) -> Task<Message> {
        if self.project.is_none() || self.approved.locks.page_count() == 0 {
            self.notice = Some(self.localizer.text("lock-needs-project"));
            return Task::none();
        }
        let current = self.preview.current_page().unwrap_or(0);
        self.dialogs.lock = Some(LockDialog::new(&self.approved.locks, current));
        Task::none()
    }

    pub(super) fn lock_message(&mut self, message: lock_dialog::Message) -> Task<Message> {
        let Some(dialog) = &mut self.dialogs.lock else {
            return Task::none();
        };
        match message {
            lock_dialog::Message::Pages(pages) => dialog.set_pages(pages),
            lock_dialog::Message::Lock => {
                if let Some(pages) = dialog.pages(&self.approved.locks) {
                    let texts = self.approved.compiled.clone();
                    self.approved.locks.lock(&pages, texts);
                    self.locks_changed();
                }
            }
            lock_dialog::Message::Unlock => {
                if let Some(pages) = dialog.pages(&self.approved.locks) {
                    let texts = self.approved.compiled.clone();
                    self.approved.locks.unlock(&pages, texts);
                    self.locks_changed();
                }
            }
            lock_dialog::Message::Renew => {
                let changed = self.approved.locks.changed();
                let texts = self.approved.compiled.clone();
                self.approved.locks.lock(&changed, texts);
                self.locks_changed();
            }
            lock_dialog::Message::Undo => {
                self.dialogs.lock = None;
                self.close_page_offer();
                return self.undo_to_locked_pages();
            }
            lock_dialog::Message::Show(page) => {
                self.dialogs.lock = None;
                return self.show_page(page);
            }
            lock_dialog::Message::Close => {
                self.dialogs.lock = None;
                return operation::focus(EDITOR);
            }
        }
        Task::none()
    }

    pub(super) fn lock_or_unlock(&mut self, page: usize) {
        if self.project.is_none() {
            self.notice = Some(self.localizer.text("lock-needs-project"));
            return;
        }
        let texts = self.approved.compiled.clone();
        if self.approved.locks.locked().contains(&page) {
            self.approved.locks.unlock(&[page], texts);
        } else {
            self.approved.locks.lock(&[page], texts);
        }
        self.locks_changed();
    }

    fn locks_changed(&mut self) {
        if let Some(project) = &self.project
            && let Err(error) = self.approved.locks.save(project.root())
        {
            tracing::warn!(%error, "The page locks were not written");
        }
        self.show_page_marks();
        self.settle_page_offer(false);
    }

    pub(super) fn show_page(&mut self, page: usize) -> Task<Message> {
        self.preview_action(presswork_preview::Action::GoToPage(page))
    }

    pub(super) fn lock_view(&self) -> Option<iced::Element<'_, Message>> {
        let dialog = self.dialogs.lock.as_ref()?;
        let can_undo = self.can_undo_to_locked_pages();
        let view = dialog.view(&self.approved.locks, can_undo, &self.localizer);
        Some(view.map(Message::Lock))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use iced_test::simulator;
    use presswork_editor::Action;
    use presswork_text::Position;

    use super::super::send;
    use super::*;
    use crate::menu::Item;
    use crate::publish_view;
    use crate::testing::run_task;
    use crate::workspace::Workspace;

    const MAIN: &str =
        "First page.\n#pagebreak()\n#include \"two.typ\"\n#pagebreak()\nThird page.\n";
    const NOTICE: &str = "The locked page 2 changed.";

    fn opened() -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        let manifest = "[project]\nname = \"The Book\"\n";
        fs::write(folder.path().join("presswork.toml"), manifest).unwrap();
        fs::write(folder.path().join("main.typ"), MAIN).unwrap();
        fs::write(folder.path().join("two.typ"), "Second page.\n").unwrap();
        (open(folder.path()), folder)
    }

    fn open(folder: &Path) -> App {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(&mut app, Message::FolderPicked(Some(folder.to_path_buf())));
        app.compile_now();
        app
    }

    fn lock(app: &mut App, pages: &str) {
        send(app, Message::MenuItem(Item::LockPages));
        for message in [
            lock_dialog::Message::Pages(pages.to_owned()),
            lock_dialog::Message::Lock,
            lock_dialog::Message::Close,
        ] {
            send(app, Message::Lock(message));
        }
    }

    fn open_file(app: &mut App, path: &str) {
        let message = crate::file_panel::Message::Open(PathBuf::from(path));
        send(app, Message::Files(message));
    }

    fn type_at_start(app: &mut App, words: &str) {
        for action in [
            Action::MoveTo {
                position: Position::new(0),
                extend: false,
                goal: None,
            },
            Action::Insert(words.to_owned()),
        ] {
            send(app, Message::Editor(action));
        }
        app.compile_now();
    }

    fn text_of(app: &App) -> String {
        app.editor.document().buffer().to_string()
    }

    #[test]
    fn a_page_has_its_printed_number_in_all_places() {
        let (mut app, _folder) = opened();
        let front = "Title\n#pagebreak()\n#set page(numbering: \"1\")\n#counter(page).update(1)\n";
        type_at_start(&mut app, front);

        lock(&mut app, "2");
        assert_eq!(app.approved.locks.locked(), [2]);
        send(&mut app, Message::MenuItem(Item::LockPages));
        assert!(simulator(app.view()).find("Locked: 2").is_ok());
        send(&mut app, Message::Lock(lock_dialog::Message::Close));
        send(
            &mut app,
            Message::Preview(presswork_preview::Action::Thumbnails),
        );

        for number in ["[1]", "1", "2", "3"] {
            assert!(simulator(app.view()).find(number).is_ok(), "{number}");
        }
        open_file(&mut app, "two.typ");
        type_at_start(&mut app, "The ");
        assert_eq!(app.shown_notice(), Some(NOTICE));
    }

    #[test]
    fn the_menu_of_a_page_locks_it_and_unlocks_it() {
        let (mut app, folder) = opened();
        let lock_page = || Message::Preview(presswork_preview::Action::LockPage(1));

        send(&mut app, lock_page());
        assert_eq!(open(folder.path()).approved.locks.locked(), [1]);

        send(&mut app, lock_page());
        assert_eq!(
            open(folder.path()).approved.locks.locked(),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn an_edit_of_a_locked_page_stays_and_can_be_undone() {
        let (mut app, _folder) = opened();
        lock(&mut app, "1-3");
        open_file(&mut app, "two.typ");
        type_at_start(&mut app, "The ");
        type_at_start(&mut app, "Now ");

        assert_eq!(text_of(&app), "Now The Second page.\n");
        assert_eq!(app.shown_notice(), Some(NOTICE));
        assert_eq!(app.approved.locks.edited(), [1]);
        assert!(simulator(app.view()).find("Undo the edit").is_ok());

        send(&mut app, Message::NoticeAction);
        app.compile_now();

        assert_eq!(text_of(&app), "Second page.\n");
        assert_eq!(app.shown_notice(), None);
        send(&mut app, Message::Editor(Action::Undo));
        assert_eq!(text_of(&app), "Now The Second page.\n");
    }

    #[test]
    fn the_undo_also_removes_the_start_of_the_word_that_changed_the_page() {
        let (mut app, _folder) = opened();
        lock(&mut app, "2");
        type_at_start(&mut app, "New");
        for words in ["ly\n", "#pagebreak()\n"] {
            send(&mut app, Message::Editor(Action::Insert(words.to_owned())));
            app.compile_now();
        }
        assert_eq!(app.shown_notice(), Some(NOTICE));

        send(&mut app, Message::NoticeAction);

        assert_eq!(text_of(&app), MAIN);
    }

    #[test]
    fn the_undo_also_reaches_a_file_that_is_not_in_the_editor() {
        let (mut app, _folder) = opened();
        lock(&mut app, "2");
        open_file(&mut app, "two.typ");
        type_at_start(&mut app, "The ");
        open_file(&mut app, "main.typ");

        send(&mut app, Message::NoticeAction);

        assert_eq!(text_of(&app), MAIN);
        open_file(&mut app, "two.typ");
        assert_eq!(text_of(&app), "Second page.\n");
    }

    #[test]
    fn an_edit_of_other_pages_has_no_notice() {
        let (mut app, _folder) = opened();
        lock(&mut app, "2");

        type_at_start(&mut app, "The ");

        assert_eq!(app.shown_notice(), None);
        assert_eq!(app.approved.locks.edited(), [0]);
    }

    #[test]
    fn a_dismissed_notice_stays_closed_until_one_more_page_changes() {
        let (mut app, _folder) = opened();
        lock(&mut app, "1-3");
        open_file(&mut app, "two.typ");
        type_at_start(&mut app, "The ");
        send(&mut app, Message::DismissNotice);

        type_at_start(&mut app, "Now ");
        assert_eq!(app.shown_notice(), None);
        open_file(&mut app, "main.typ");
        type_at_start(&mut app, "My ");

        assert_eq!(app.shown_notice(), Some("The locked pages 1, 2 changed."));
    }

    #[test]
    fn the_locks_are_there_after_the_project_opens_again() {
        let (mut app, folder) = opened();
        lock(&mut app, "2");
        fs::write(folder.path().join("two.typ"), "A new page.\n").unwrap();

        let app = open(folder.path());

        assert_eq!(app.shown_notice(), Some(NOTICE));
        assert!(simulator(app.view()).find("Show the page").is_ok());
        assert!(!app.can_undo_to_locked_pages());
    }

    #[test]
    fn a_change_from_a_different_program_has_no_undo() {
        let (mut app, folder) = opened();
        lock(&mut app, "2");
        open_file(&mut app, "two.typ");
        app.compile_now();
        fs::write(folder.path().join("two.typ"), "A new page.\n").unwrap();

        app.follow_disk();
        app.compile_now();

        assert_eq!(app.shown_notice(), Some(NOTICE));
        assert!(!app.can_undo_to_locked_pages());
    }

    #[test]
    fn a_new_lock_accepts_the_changed_page() {
        let (mut app, _folder) = opened();
        lock(&mut app, "1");
        type_at_start(&mut app, "The ");
        send(&mut app, Message::MenuItem(Item::LockPages));

        send(&mut app, Message::Lock(lock_dialog::Message::Renew));

        assert_eq!(app.shown_notice(), None);
        assert_eq!(app.approved.locks.changed(), [0_usize; 0]);
    }

    #[test]
    fn a_document_without_a_project_cannot_have_locks() {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);

        send(&mut app, Message::MenuItem(Item::LockPages));

        assert!(app.dialogs.lock.is_none());
        assert_eq!(app.notice, Some(app.localizer.text("lock-needs-project")));
    }

    #[test]
    fn publish_exports_only_the_pages_that_changed() {
        let (mut app, folder) = opened();
        app.export_now(0);
        send(&mut app, Message::SelectWorkspace(Workspace::Publish));
        let button = "Export only these pages";
        assert!(simulator(app.view()).find(button).is_err());
        send(&mut app, Message::SelectWorkspace(Workspace::Write));
        type_at_start(&mut app, "The ");
        send(&mut app, Message::SelectWorkspace(Workspace::Publish));

        let words = "Page 1 changed after the last complete export.";
        assert!(simulator(app.view()).find(words).is_ok());
        let task = app.update(Message::Publish(publish_view::Message::ExportChanged(0)));
        for message in run_task(task) {
            send(&mut app, message);
        }

        assert!(folder.path().join("main-changed.pdf").is_file());
        assert!(simulator(app.view()).find(button).is_ok());
        app.export_now(0);
        assert!(simulator(app.view()).find(button).is_err());
    }
}
