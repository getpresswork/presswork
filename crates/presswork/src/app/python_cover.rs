//! The cover that a Python script of the project draws.

use std::path::{Path, PathBuf};

use iced::Task;
use presswork_python::{Book, State, has_cover, record, state};
use presswork_typst::page_sizes;

use super::{App, Message};
use crate::cover_panel::{self, CoverJob, Message as CoverMessage, OUT, SCRIPT, SHEET, Step};
use crate::files;
use crate::i18n::FluentArgs;
use crate::log_panel;
use crate::test_panel::Wish;
use crate::workspace::Workspace;

const FOLDER: &str = "cover";
const FACTS: &str = "book.json";
/// The count of the parts of the deepest path that Presswork gives to a server.
const DEEPEST: usize = 3;

/// The files of the cover in a project: the script, its fonts, the record, and the files
/// for the printer. The facts of the book are not in the list, because each build writes them.
pub(super) fn cover_files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![PathBuf::from(FOLDER)];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(root.join(&folder)) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = folder.join(entry.file_name());
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && path.components().count() < DEEPEST {
                folders.push(path);
            } else if kind.is_file() && entry.file_name() != FACTS {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

impl App {
    pub(super) fn python_cover_message(&mut self, message: CoverMessage) -> Task<Message> {
        match message {
            CoverMessage::New => return self.ask_or_build_cover(true),
            CoverMessage::Build => return self.ask_or_build_cover(false),
            CoverMessage::Stop => self.beside.cover.stop(),
            CoverMessage::Trust(true) => {
                let is_new = self.beside.cover.take_ask();
                if let Some((project, is_new)) = self.project.as_ref().zip(is_new) {
                    self.beside.trusted.add(project.root());
                    return self.build_cover(is_new);
                }
            }
            CoverMessage::Trust(false) => {
                self.beside.cover.take_ask();
            }
            CoverMessage::Edit => return self.edit_cover(),
            CoverMessage::Record => return self.record_cover(),
            CoverMessage::Open => return self.open_cover_file(SHEET, self.opener.file),
            CoverMessage::ShowInFolder => return self.open_cover_file(OUT, self.opener.folder),
            CoverMessage::ShowOutput => {
                return self.logs_message(log_panel::Message::ShowTests(None));
            }
            CoverMessage::Step(run, step) => return self.cover_step(run, step),
            CoverMessage::Recorded(root, result) => return self.cover_recorded(root, result),
            CoverMessage::Stood(root, result) => {
                let is_open = (self.project.as_ref()).is_some_and(|project| project.root() == root);
                match result {
                    Ok(state) if is_open => self.beside.cover.set_state(state),
                    Ok(_) => {}
                    Err(error) => tracing::warn!(%error, "The cover was not compared"),
                }
            }
        }
        Task::none()
    }

    /// The facts of the book for the script. Without pages, there is no spine.
    fn cover_facts(&self) -> Option<Book> {
        let project = self.project.as_ref()?;
        let document = self.typeset_document()?;
        let size = page_sizes(&document, false).first().copied()?;
        let book = self.book_for_cover();
        Some(Book {
            title: book.title,
            author: book.author,
            publisher: project.manifest().publication.publisher.clone(),
            isbn: book.isbn,
            trim: (f64::from(size.width), f64::from(size.height)),
            pages: self.page_count()?,
        })
    }

    /// Looks for the script of a cover in the project.
    pub(super) fn find_cover(&mut self) {
        // A new cover has no script before its first build writes it.
        if self.beside.cover.is_running() {
            return;
        }
        let has = (self.project.as_ref()).is_some_and(|project| has_cover(project.root()));
        if !has {
            self.beside.cover.set_state(State::Missing);
        } else if !self.beside.cover.has_cover() {
            self.beside.cover.set_state(State::NotBuilt);
        }
    }

    /// Compares the files of the cover with their record, and with the book as it is now.
    pub(super) fn check_cover(&mut self) -> Task<Message> {
        self.find_cover();
        let Some((project, book)) = self.project.as_ref().zip(self.cover_facts()) else {
            return Task::none();
        };
        if !self.beside.cover.has_cover() {
            return Task::none();
        }
        let root = project.root().to_path_buf();
        let place = root.clone();
        let work = async move {
            let compared = tokio::task::spawn_blocking(move || state(&place, &book)).await;
            match compared {
                Ok(compared) => compared.map_err(|error| error.to_string()),
                Err(error) => Err(error.to_string()),
            }
        };
        Task::perform(work, move |result| {
            Message::PythonCover(CoverMessage::Stood(root.clone(), result))
        })
    }

    /// The person must trust a project before Presswork runs its programs. A new cover has
    /// only the script that Presswork writes.
    fn ask_or_build_cover(&mut self, is_new: bool) -> Task<Message> {
        let Some(project) = &self.project else {
            return self.tell("cover-needs-project");
        };
        if is_new && has_cover(project.root()) {
            let shown = self.select_workspace(Workspace::Publish);
            return Task::batch([shown, self.tell("python-cover-there")]);
        }
        // The script of a new cover is the one that Presswork writes.
        if !is_new && !self.beside.trusted.has(project.root()) {
            self.beside.cover.ask(is_new);
            return self.select_workspace(Workspace::Publish);
        }
        self.build_cover(is_new)
    }

    fn build_cover(&mut self, is_new: bool) -> Task<Message> {
        if self.texts_arrive() {
            return self.tell("tests-wait");
        }
        let Some(book) = self.cover_facts() else {
            return self.tell("python-cover-needs-pages");
        };
        // The script reads the files on the disk.
        self.save_all();
        let Some(tools) = self.test_job(Wish::All) else {
            return self.tell("tests-no-program");
        };
        let job = CoverJob {
            tools,
            book,
            is_new,
        };
        let client = self.toolchains.client();
        let run = self.beside.cover.start();
        self.logs.start_tests();
        let (work, handle) = Task::run(cover_panel::run(job, client), move |step| {
            Message::PythonCover(CoverMessage::Step(run, step))
        })
        .abortable();
        self.beside.cover.follow(handle);
        let shown = self.select_workspace(Workspace::Publish);
        Task::batch([shown, work])
    }

    fn cover_step(&mut self, run: u64, step: Step) -> Task<Message> {
        if let Step::Output(lines) = &step {
            if self.beside.cover.runs(run) {
                self.logs.add_test_output(lines);
            }
            return Task::none();
        }
        if !self.beside.cover.step(run, step, &self.localizer) {
            return Task::none();
        }
        self.refresh_files();
        let shared = self.share_cover_files();
        Task::batch([shared, self.check_cover()])
    }

    /// Shows the result of a build, without the build.
    #[cfg(test)]
    pub(crate) fn show_built_cover(&mut self, problems: &[&str]) {
        let report = presswork_python::Report {
            problems: problems.iter().map(|words| (*words).to_owned()).collect(),
            ..presswork_python::Report::default()
        };
        let run = self.beside.cover.start();
        let ended = Step::Ended(Ok(report));
        let _ = self.beside.cover.step(run, ended, &self.localizer);
    }

    fn edit_cover(&mut self) -> Task<Message> {
        let Some(project) = &self.project else {
            return Task::none();
        };
        let file = project.root().join(SCRIPT);
        if !self.open_file(&file) {
            return Task::none();
        }
        self.select_workspace(Workspace::Write)
    }

    fn record_cover(&mut self) -> Task<Message> {
        if !self.beside.cover.can_record() {
            return Task::none();
        }
        let Some((project, book)) = self.project.as_ref().zip(self.cover_facts()) else {
            return self.tell("python-cover-needs-pages");
        };
        let root = project.root().to_path_buf();
        let place = root.clone();
        let work = async move {
            let recorded = tokio::task::spawn_blocking(move || {
                record(&place, &book)?;
                state(&place, &book)
            });
            match recorded.await {
                Ok(recorded) => recorded.map_err(|error| error.to_string()),
                Err(error) => Err(error.to_string()),
            }
        };
        Task::perform(work, move |result| {
            Message::PythonCover(CoverMessage::Recorded(root.clone(), result))
        })
    }

    fn cover_recorded(&mut self, root: PathBuf, result: Result<State, String>) -> Task<Message> {
        if let Err(error) = &result {
            let mut args = FluentArgs::new();
            args.set("error", error.clone());
            self.notice = Some(self.localizer.format("python-cover-record-failed", &args));
            return Task::none();
        }
        self.refresh_files();
        let shared = self.share_cover_files();
        let stood = self.python_cover_message(CoverMessage::Stood(root, result));
        Task::batch([shared, stood])
    }

    fn open_cover_file(&mut self, file: &str, open: fn(&Path) -> bool) -> Task<Message> {
        let Some(project) = &self.project else {
            return Task::none();
        };
        let place: PathBuf = project.root().join(file).components().collect();
        if !open(&place) {
            let mut args = FluentArgs::new();
            args.set("file", files::display_path(Path::new(file)));
            self.notice = Some(self.localizer.format("publish-open-failed", &args));
        }
        Task::none()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use presswork_python::write_cover;

    use super::super::page_tests::tests::{UV, finish, install_tools};
    use super::super::send;
    use super::*;
    use crate::app::readiness::Check;

    const PAGES: &str = "#set page(width: 100mm, height: 150mm)\nOne.\n#pagebreak()\nTwo.";

    /// A book of two pages in the folder `book`, with a Python that prints the file `events`.
    fn opened(folder: &tempfile::TempDir) -> App {
        let project = folder.path().join("book");
        fs::create_dir_all(&project).unwrap();
        fs::write(
            project.join("presswork.toml"),
            "[project]\nname = \"Candle Making\"\n",
        )
        .unwrap();
        fs::write(project.join("main.typ"), PAGES).unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        install_tools(&mut app, folder, UV);
        send(&mut app, Message::FolderPicked(Some(project)));
        app.compile_now();
        app
    }

    fn cover(message: CoverMessage) -> Message {
        Message::PythonCover(message)
    }

    fn calls(folder: &tempfile::TempDir) -> String {
        fs::read_to_string(folder.path().join("book/calls")).unwrap_or_default()
    }

    /// What the fake Python prints: the report of the library, and the files that it wrote.
    fn script_writes(folder: &tempfile::TempDir, problems: &str) {
        let project = folder.path().join("book");
        let report = format!("{{\"cover\": {{\"facts\": {{}}, \"problems\": [{problems}]}}}}\n");
        fs::write(project.join("events"), report).unwrap();
        fs::create_dir_all(project.join(OUT)).unwrap();
        fs::write(project.join(SHEET), "a sheet").unwrap();
    }

    #[test]
    fn a_new_cover_is_written_and_built_without_a_question() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder);
        script_writes(&folder, "");
        assert!(!app.beside.cover.has_cover());

        finish(&mut app, Message::MenuItem(crate::menu::Item::PythonCover));

        let project = folder.path().join("book");
        assert_eq!(app.notice, None);
        assert_eq!(app.beside.cover.failure(), None);
        assert!(project.join(SCRIPT).is_file());
        assert!(calls(&folder).contains("-m presswork.cover cover/cover.py"));
        let facts = fs::read_to_string(project.join("cover/book.json")).unwrap();
        assert!(facts.replace(' ', "").contains("\"pages\":2"), "{facts}");
        assert!(facts.contains("Candle Making"), "{facts}");
        assert_eq!(app.workspace, Workspace::Publish);
        assert_eq!(app.beside.cover.open_count(), 1);
    }

    #[test]
    fn the_script_of_a_project_runs_only_after_an_answer() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder);
        write_cover(&folder.path().join("book")).unwrap();
        script_writes(&folder, "");
        send(&mut app, Message::SelectWorkspace(Workspace::Publish));
        assert!(app.beside.cover.has_cover());

        finish(&mut app, cover(CoverMessage::Build));
        finish(&mut app, cover(CoverMessage::Trust(false)));
        assert_eq!(calls(&folder), "");

        finish(&mut app, cover(CoverMessage::Build));
        finish(&mut app, cover(CoverMessage::Trust(true)));
        finish(&mut app, cover(CoverMessage::Build));

        assert_eq!(calls(&folder).lines().count(), 2);
    }

    #[test]
    fn a_recorded_cover_is_a_warning_again_after_a_file_changes() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder);
        script_writes(&folder, "");
        finish(&mut app, Message::MenuItem(crate::menu::Item::PythonCover));
        let warns = |app: &App| {
            let checks = app.open_checks();
            checks.iter().any(|(check, _)| *check == Check::PythonCover)
        };
        assert!(warns(&app));

        finish(&mut app, cover(CoverMessage::Record));
        assert_eq!(app.notice, None);
        assert!(!warns(&app));
        fs::write(folder.path().join("book").join(SHEET), "another sheet").unwrap();
        finish(&mut app, Message::SelectWorkspace(Workspace::Publish));

        assert!(warns(&app));
        assert_eq!(app.beside.cover.open_count(), 1);
    }

    #[test]
    fn a_problem_that_the_checks_found_stays_on_the_page() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder);
        script_writes(&folder, "\"The barcode is outside the safety line.\"");

        finish(&mut app, Message::MenuItem(crate::menu::Item::PythonCover));
        finish(&mut app, cover(CoverMessage::Record));

        assert_eq!(app.beside.cover.open_count(), 1);
    }

    #[test]
    fn the_files_for_a_server_are_the_source_and_the_result() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        write_cover(root).unwrap();
        fs::create_dir_all(root.join(OUT)).unwrap();
        fs::write(root.join(SHEET), "a sheet").unwrap();
        fs::write(root.join("cover/book.json"), "{}").unwrap();

        let files = cover_files(root);

        assert!(files.contains(&PathBuf::from(SCRIPT)));
        assert!(files.contains(&PathBuf::from(SHEET)));
        assert!(files.contains(&PathBuf::from("cover/fonts/LICENSES.txt")));
        assert!(!files.contains(&PathBuf::from("cover/book.json")));
    }
}
