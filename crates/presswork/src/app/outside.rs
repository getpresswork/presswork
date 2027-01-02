use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Duration;

use iced::{Subscription, Task};
use presswork_editor::Editor;
use presswork_project::MANIFEST;
use presswork_text::{ChangeSet, Edit, Position, SuggestionKind, line_replacements};
use presswork_typst::Analysis;

use super::notices::NoticeAction;
use super::{App, Message, SaveError, removed, write_file};
use crate::autosave::{Autosave, Disk};
use crate::i18n::FluentArgs;
use crate::{files, sidecar, versions};

const LOOK_AGAIN: Duration = Duration::from_secs(2);

impl App {
    fn local_root(&self) -> Option<PathBuf> {
        self.project
            .as_ref()
            .filter(|_| self.server_project.is_none())
            .map(|project| project.root().to_path_buf())
    }

    fn open_editors(&mut self) -> impl Iterator<Item = (&Path, &mut Editor, &mut u64)> {
        let active = self
            .file
            .as_deref()
            .map(|file| (file, &mut self.editor, &mut self.saved));
        self.others
            .iter_mut()
            .map(|(path, open)| (path.as_path(), &mut open.editor, &mut open.saved))
            .chain(active)
    }

    pub(super) fn follow_disk(&mut self) -> bool {
        self.read_changed_files(|autosave, editor, saved, path| {
            editor.revision() == saved && autosave.compare(editor, path) == Disk::Changed
        })
    }

    pub(super) fn focused(&mut self) -> Task<Message> {
        if self.local_root().is_none() {
            return self.compile_if_old();
        }
        let has_new_text = self.follow_disk();
        if has_new_text {
            self.help.completions = None;
        }
        self.follow_file_list();
        self.beside.data.expire();
        self.beside.corrections.expire();
        self.beside.scan_fixes = None;
        let manifest = self.follow_manifest();
        if !has_new_text && !self.has_old_pages() {
            return manifest;
        }
        Task::batch([manifest, self.request_compile()])
    }

    /// Compiles again if another program changed a file that the last compilation read,
    /// or if a package that it did not find is there now.
    pub(super) fn compile_if_old(&mut self) -> Task<Message> {
        if self.has_new_teams() || self.has_old_pages() {
            self.request_compile()
        } else {
            Task::none()
        }
    }

    /// Looks for a missing package from time to time, because its installation does not
    /// change the text or the focus of the window.
    pub(super) fn missing_packages(&self) -> Subscription<Message> {
        if self.waits_for_package() {
            iced::time::every(LOOK_AGAIN).map(|_| Message::LookForPackages)
        } else {
            Subscription::none()
        }
    }

    pub(super) fn waits_for_package(&self) -> bool {
        let misses = self
            .compiled
            .as_ref()
            .and_then(|output| output.analysis.as_ref())
            .is_some_and(Analysis::misses_packages);
        misses && !self.compiler.is_running()
    }

    /// Whether another program changed a file that the last compilation read.
    fn has_old_pages(&self) -> bool {
        self.compiled
            .as_ref()
            .and_then(|output| output.analysis.as_ref())
            .is_some_and(Analysis::has_old_files)
    }

    fn follow_file_list(&mut self) {
        let Some(project) = &mut self.project else {
            return;
        };
        let before = project.files().to_vec();
        if let Err(error) = project.refresh_files() {
            tracing::warn!(%error, "The file list was not read again");
        }
        if project.files() != before {
            self.project_search.search_again();
        }
    }

    /// The revision of the saved text of the manifest, if the manifest is open.
    pub(super) fn saved_manifest(&self) -> Option<u64> {
        let manifest = Path::new(MANIFEST);
        if self.file.as_deref() == Some(manifest) {
            return Some(self.saved);
        }
        self.others.get(manifest).map(|open| open.saved)
    }

    /// Uses the settings of a manifest that a person or another program changed. A
    /// dialog can show the earlier settings, thus the manifest waits until it closes.
    pub(super) fn follow_manifest(&mut self) -> Task<Message> {
        if self.local_root().is_none() || self.has_dialog() {
            return Task::none();
        }
        let Some(project) = &mut self.project else {
            return Task::none();
        };
        let before = project.manifest().clone();
        match project.read_manifest_again() {
            Ok(true) => {}
            Ok(false) => return Task::none(),
            Err(error) => {
                tracing::warn!(%error, "The manifest was not read again");
                return Task::none();
            }
        }
        tracing::info!("The manifest was read again");
        let root = project.root().to_path_buf();
        let manifest = project.manifest();
        let main = manifest.main.clone();
        if manifest.exports != before.exports {
            self.publish.forget_results();
        }
        self.read_project_files();
        if main == before.main {
            return Task::batch([self.sync_backend(), self.request_compile()]);
        }
        let backend = self.backend();
        self.compiler.open(&root, &main, backend);
        self.request_compile()
    }

    pub(super) fn use_disk(&mut self) -> Task<Message> {
        self.read_changed_files(|autosave, editor, _, _| autosave.waits(editor));
        self.settle_offers();
        self.keep_unsaved();
        self.help.completions = None;
        self.request_compile()
    }

    /// Deletes the text that came back after a stop of the program.
    pub(super) fn use_saved_files(&mut self) -> Task<Message> {
        self.read_changed_files(|_, _, saved, _| saved == u64::MAX);
        self.settle_offers();
        self.keep_unsaved();
        self.help.completions = None;
        self.request_compile()
    }

    fn read_changed_files(
        &mut self,
        wanted: impl Fn(&Autosave, &Editor, u64, &Path) -> bool,
    ) -> bool {
        let Some(root) = self.local_root() else {
            return false;
        };
        let mut autosave = std::mem::take(&mut self.autosave);
        let mut found = false;
        for (file, editor, saved) in self.open_editors() {
            if !wanted(&autosave, editor, *saved, &root.join(file)) {
                continue;
            }
            let Ok(text) = files::read_text(&root.join(file)) else {
                continue;
            };
            if !take_text(&root, file, editor, &text) {
                continue;
            }
            tracing::info!(file = %file.display(), "The text on the disk was read again");
            *saved = editor.revision();
            autosave.took(editor, &text);
            found = true;
        }
        self.autosave = autosave;
        found
    }

    pub(super) fn outside_notice(&self) -> Option<String> {
        let root = self.local_root()?;
        let mut names: Vec<String> = self
            .others
            .iter()
            .map(|(path, open)| (path.as_path(), &open.editor))
            .chain(self.file.as_deref().map(|file| (file, &self.editor)))
            .filter(|(path, editor)| self.autosave.waits(editor) && root.join(path).exists())
            .map(|(path, _)| files::display_path(path))
            .collect();
        if names.is_empty() {
            return None;
        }
        names.sort_unstable();
        let mut args = FluentArgs::new();
        args.set("files", names.join(", "));
        Some(self.localizer.format("outside-files-changed", &args))
    }

    pub(super) fn gone_notice(&self, file: &Path) -> String {
        let mut args = FluentArgs::new();
        args.set("file", files::display_path(file));
        self.localizer.format("outside-file-gone", &args)
    }

    pub(super) fn offer_disk(&mut self) {
        if let Some(text) = self.outside_notice() {
            self.offer(text, NoticeAction::UseDisk);
        }
    }
}

pub(super) enum Written {
    Saved,
    Waits,
}

pub(super) fn save_over(
    root: &Path,
    file: &Path,
    editor: &Editor,
    autosave: &mut Autosave,
) -> Result<Written, SaveError> {
    let path = root.join(file);
    if path.exists() && autosave.compare(editor, &path) == Disk::Changed {
        if autosave.stop(editor) {
            tracing::warn!(file = %file.display(), "Another program changed the file");
            return Ok(Written::Waits);
        }
        if let Err(error) = versions::keep_outside(root, file) {
            tracing::warn!(%error, "The text of the other program was not kept");
        }
    }
    // A save can fail after the text is on the disk. That text is not from another program.
    write_file(root, file, editor).inspect_err(|_| autosave.look(editor, &path))?;
    autosave.wrote(editor);
    Ok(Written::Saved)
}

fn take_text(root: &Path, file: &Path, editor: &mut Editor, text: &str) -> bool {
    let suggestions = editor.document().suggestions();
    let current = sidecar::file_text(&editor.document().buffer().text(), suggestions);
    let map = removed(editor, SuggestionKind::Insertion);
    let edits = line_replacements(&current, text)
        .into_iter()
        .map(|(range, words)| (map.range_to_editor(range), words))
        .collect();
    if apply_outside(editor, edits).is_none() {
        return false;
    }
    let document = editor.document();
    let whole = document.buffer().text();
    if let Err(error) = sidecar::save(root, file, &whole, document.suggestions()) {
        tracing::warn!(%error, "The suggestions were not saved");
    }
    true
}

pub(super) fn apply_outside(
    editor: &mut Editor,
    edits: Vec<(Range<usize>, String)>,
) -> Option<ChangeSet> {
    let edits = edits
        .into_iter()
        .map(|(range, words)| {
            Edit::replace(Position::new(range.start)..Position::new(range.end), words)
        })
        .collect::<Vec<Edit>>();
    let applied = ChangeSet::new(editor.document().buffer().len(), edits)
        .and_then(|changes| editor.apply_remote(&changes, None).map(|()| changes));
    applied
        .inspect_err(|error| tracing::error!(%error, "The text of the disk was not used"))
        .ok()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::Instant;

    use iced_test::simulator;
    use presswork_editor::Action;

    use super::super::{send, server_projects};
    use super::*;
    use crate::menu;
    use crate::{autosave, file_panel, project_search};

    const MAIN: &str = "= Book\n#include \"one.typ\"\n";
    const ONE: &str = "Ink on paper.\n\nMore ink.\n";
    const USE_DISK: &str = "Use the text on the disk";

    fn book() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (path, text) in [
            ("presswork.toml", "[project]\nname = \"Book\"\n"),
            ("main.typ", MAIN),
            ("one.typ", ONE),
        ] {
            fs::write(folder.path().join(path), text).unwrap();
        }
        folder
    }

    fn opened(folder: &tempfile::TempDir) -> App {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        let root = folder.path().to_path_buf();
        send(&mut app, Message::FolderPicked(Some(root)));
        app
    }

    fn insert(app: &mut App, words: &str) {
        send(app, Message::Editor(Action::Insert(words.to_owned())));
    }

    fn undo(app: &mut App) {
        send(app, Message::Editor(Action::Undo));
    }

    fn open(app: &mut App, path: &str) {
        let open = file_panel::Message::Open(PathBuf::from(path));
        send(app, Message::Files(open));
    }

    fn editor_text(app: &App) -> String {
        app.editor.document().buffer().to_string()
    }

    fn write(folder: &tempfile::TempDir, path: &str, text: &str) {
        fs::write(folder.path().join(path), text).unwrap();
    }

    fn read(folder: &tempfile::TempDir, path: &str) -> String {
        fs::read_to_string(folder.path().join(path)).unwrap()
    }

    fn replace_all(app: &mut App, words: &str, replacement: &str) {
        let _ = app.open_project_search();
        for message in [
            project_search::Message::Query(words.to_owned()),
            project_search::Message::Replacement(replacement.to_owned()),
        ] {
            send(app, Message::ProjectSearch(message));
        }
        app.search_project();
        let replace = project_search::Message::ReplaceAll;
        send(app, Message::ProjectSearch(replace));
    }

    fn rename(app: &mut App, old: &str, new: &str) {
        for message in [
            file_panel::Message::Rename(PathBuf::from(old)),
            file_panel::Message::Name(new.to_owned()),
            file_panel::Message::Submit,
        ] {
            send(app, Message::Files(message));
        }
    }

    #[test]
    fn replace_all_keeps_the_changes_of_another_program_in_an_open_file() {
        let folder = book();
        let mut app = opened(&folder);
        open(&mut app, "one.typ");
        write(&folder, "one.typ", &format!("{ONE}\nFrom outside.\n"));

        replace_all(&mut app, "ink", "toner");

        let expected = "toner on paper.\n\nMore toner.\n\nFrom outside.\n";
        assert_eq!(read(&folder, "one.typ"), expected);
        assert_eq!(editor_text(&app), expected);
    }

    #[test]
    fn a_rename_keeps_the_changes_of_another_program_in_an_open_file() {
        let folder = book();
        let mut app = opened(&folder);
        write(&folder, "main.typ", &format!("{MAIN}\nFrom outside.\n"));

        rename(&mut app, "one.typ", "river.typ");

        assert_eq!(
            read(&folder, "main.typ"),
            "= Book\n#include \"river.typ\"\n\nFrom outside.\n"
        );
    }

    #[test]
    fn undo_after_a_rename_keeps_the_new_path() {
        let folder = book();
        let mut app = opened(&folder);
        insert(&mut app, "Early. ");
        rename(&mut app, "one.typ", "river.typ");
        assert!(editor_text(&app).contains("river.typ"));

        for _ in 0..3 {
            undo(&mut app);
        }

        assert_eq!(editor_text(&app), "= Book\n#include \"river.typ\"\n");
    }

    #[test]
    fn an_open_file_without_unsaved_text_follows_the_disk_when_the_window_gets_the_focus() {
        let folder = book();
        let mut app = opened(&folder);
        insert(&mut app, "Early. ");
        app.save_all();
        let cursor = app.cursor();
        write(&folder, "main.typ", &format!("Early. {MAIN}\nLast.\n"));

        send(&mut app, Message::Focused);

        assert_eq!(editor_text(&app), format!("Early. {MAIN}\nLast.\n"));
        assert!(app.is_saved());
        assert_eq!(app.cursor(), cursor);
        assert_eq!(app.shown_notice(), None);
        undo(&mut app);
        assert_eq!(editor_text(&app), format!("{MAIN}\nLast.\n"));
    }

    fn compiled_book(folder: &tempfile::TempDir) -> App {
        let mut app = opened(folder);
        app.compile_now();
        assert!(!app.compiler.is_running());
        app
    }

    #[test]
    fn a_change_of_a_chapter_that_is_not_open_starts_a_compilation_at_the_focus() {
        let folder = book();
        let mut app = compiled_book(&folder);
        send(&mut app, Message::Focused);
        assert!(!app.compiler.is_running());

        write(&folder, "one.typ", "Another chapter with more ink.\n");
        send(&mut app, Message::Focused);

        assert!(app.compiler.is_running());
    }

    #[test]
    fn a_project_of_a_server_follows_the_files_of_other_programs_at_the_focus() {
        let (mut app, _receiver) = server_projects::tests::opened();
        server_projects::tests::all_arrive(&mut app);
        let words = app.project.as_ref().unwrap().root().join("words.txt");
        fs::write(&words, "Ink.").unwrap();
        insert(&mut app, "#read(\"words.txt\") ");
        while app.compiler.is_running() {
            app.compile_now();
        }
        send(&mut app, Message::Focused);
        assert!(!app.compiler.is_running());

        fs::write(&words, "Black ink.").unwrap();
        send(&mut app, Message::Focused);

        assert!(app.compiler.is_running());
    }

    #[test]
    fn the_app_looks_for_a_missing_package_only_between_compilations() {
        let folder = book();
        let mut app = compiled_book(&folder);
        assert!(!app.waits_for_package());

        insert(&mut app, "#import \"@local/not-installed:1.0.0\"\n");
        app.compile_now();
        assert!(app.waits_for_package());
        send(&mut app, Message::LookForPackages);
        assert!(app.waits_for_package());

        insert(&mut app, "Text. ");
        assert!(!app.waits_for_package());
    }

    #[test]
    fn a_new_file_of_another_program_comes_into_the_list_at_the_focus() {
        let folder = book();
        let mut app = opened(&folder);
        write(&folder, "two.typ", "Text.\n");

        send(&mut app, Message::Focused);

        let files = app.project.as_ref().unwrap().files();
        assert!(files.contains(&PathBuf::from("two.typ")));
    }

    const LETTER: &str = "[project]\nname = \"Letter\"\nmain = \"one.typ\"\n\n\
        [[export]]\nname = \"Web\"\nformat = \"pdf\"\n";

    fn profile_names(app: &App) -> Vec<String> {
        let manifest = app.project.as_ref().unwrap().manifest();
        let profiles = manifest.export_profiles().into_iter();
        profiles.map(|profile| profile.name).collect()
    }

    #[test]
    fn a_change_in_the_text_of_the_manifest_applies_when_it_is_saved() {
        let folder = book();
        let mut app = compiled_book(&folder);
        open(&mut app, MANIFEST);
        send(&mut app, Message::Editor(Action::SelectAll));
        insert(&mut app, LETTER);
        assert_ne!(profile_names(&app), ["Web"]);

        send(&mut app, Message::Save);

        assert_eq!(profile_names(&app), ["Web"]);
        assert!(app.compiler.is_running());
        app.compile_now();
        let output = app.compiled.as_ref().unwrap();
        assert!(!output.analysis.as_ref().unwrap().has_old_files());
        assert_eq!(app.project.as_ref().unwrap().manifest().name, "Letter");
    }

    #[test]
    fn a_manifest_that_another_program_changed_applies_at_the_focus() {
        let folder = book();
        let mut app = opened(&folder);
        write(&folder, MANIFEST, LETTER);

        send(&mut app, Message::Focused);

        assert_eq!(profile_names(&app), ["Web"]);
    }

    #[test]
    fn a_manifest_waits_while_a_dialog_is_open() {
        let folder = book();
        let mut app = opened(&folder);
        send(&mut app, Message::MenuItem(menu::Item::Settings));
        write(&folder, MANIFEST, LETTER);

        send(&mut app, Message::Focused);
        assert_ne!(profile_names(&app), ["Web"]);

        send(&mut app, Message::Escape);
        send(&mut app, Message::Focused);
        assert_eq!(profile_names(&app), ["Web"]);
    }

    #[test]
    fn suggestions_stay_when_the_text_on_the_disk_changes() {
        let folder = book();
        let mut app = opened(&folder);
        send(&mut app, Message::ToggleSuggesting);
        insert(&mut app, "Early. ");
        app.save_all();
        write(&folder, "main.typ", &format!("{MAIN}\nLast.\n"));

        send(&mut app, Message::Focused);

        assert_eq!(editor_text(&app), format!("Early. {MAIN}\nLast.\n"));
        assert_eq!(app.editor.document().suggestions().len(), 1);
        let again = opened(&folder);
        assert_eq!(again.editor.document().suggestions().len(), 1);
        assert_eq!(again.shown_notice(), None);
    }

    fn conflict() -> (App, tempfile::TempDir) {
        let folder = book();
        let mut app = opened(&folder);
        app.appearance.set_autosave(true);
        write(&folder, "main.typ", "= Other\n");
        insert(&mut app, "Mine. ");
        let now = Instant::now();
        app.unsaved_tick(now);
        app.unsaved_tick(now + autosave::PAUSE);
        (app, folder)
    }

    #[test]
    fn the_text_on_the_disk_can_replace_the_unsaved_text() {
        let (mut app, folder) = conflict();
        assert!(simulator(app.view()).find(USE_DISK).is_ok());

        send(&mut app, Message::NoticeAction);

        assert_eq!(editor_text(&app), "= Other\n");
        assert_eq!(read(&folder, "main.typ"), "= Other\n");
        assert!(app.is_saved());
        assert_eq!(app.shown_notice(), None);
    }

    #[test]
    fn the_unsaved_text_can_replace_the_disk_and_the_other_text_is_an_earlier_version() {
        let (mut app, folder) = conflict();
        send(&mut app, Message::Focused);
        assert_eq!(editor_text(&app), format!("Mine. {MAIN}"));

        send(&mut app, Message::Save);

        assert_eq!(read(&folder, "main.typ"), format!("Mine. {MAIN}"));
        assert_eq!(app.shown_notice(), None);
        let file = Path::new("main.typ");
        let versions = versions::list(folder.path(), file);
        assert!(
            versions.iter().any(
                |version| versions::read(folder.path(), file, *version).unwrap() == "= Other\n"
            )
        );
    }

    #[test]
    fn a_file_that_another_program_removed_comes_back_with_the_save_command() {
        let folder = book();
        let mut app = opened(&folder);
        app.appearance.set_autosave(true);
        fs::remove_file(folder.path().join("main.typ")).unwrap();
        insert(&mut app, "Mine. ");
        let now = Instant::now();
        app.unsaved_tick(now);

        app.unsaved_tick(now + autosave::PAUSE);
        assert!(!folder.path().join("main.typ").exists());
        assert_eq!(
            app.shown_notice(),
            Some(
                "Another program removed main.typ or gave it a different name. Your text is not saved now. To write the file again, save it."
            )
        );
        assert!(simulator(app.view()).find(USE_DISK).is_err());
        send(&mut app, Message::Save);

        assert_eq!(read(&folder, "main.typ"), format!("Mine. {MAIN}"));
        assert!(app.is_saved());
    }

    #[test]
    fn the_save_command_asks_before_it_replaces_the_text_of_another_program() {
        let folder = book();
        let mut app = opened(&folder);
        write(&folder, "main.typ", "= Other\n");
        insert(&mut app, "Mine. ");

        send(&mut app, Message::Save);
        assert_eq!(read(&folder, "main.typ"), "= Other\n");
        assert!(simulator(app.view()).find(USE_DISK).is_ok());
        send(&mut app, Message::Save);

        assert_eq!(read(&folder, "main.typ"), format!("Mine. {MAIN}"));
        assert!(app.is_saved());
    }
}
