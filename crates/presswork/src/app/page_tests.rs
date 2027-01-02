//! The Python tests of the project.

use std::path::{Path, PathBuf};

use iced::widget::{column, operation, row};
use iced::{Element, Task};
use presswork_editor::{Action, LineNote};
use presswork_python::{Event, Test, examples, has_own_programs, has_tests};
use presswork_text::{Position, line_replacements};
use presswork_ui::space as gap;
use presswork_ui::status::status;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{small_button, text};

use super::python_files::is_python;
use super::{App, EDITOR, Message, Pane};
use crate::files;
use crate::i18n::FluentArgs;
use crate::log_panel;
use crate::publish_view;
use crate::test_examples::{self, BookWords};
use crate::test_panel::{
    self, ENGINE_ARGUMENT, End, Job, Message as TestMessage, SANDBOX_ARGUMENT, Step, Wish,
};
use crate::toolchain_panel::sentence;
use crate::workspace::Workspace;

const PACKAGE_FOLDER: &str = "python";

/// The exports that wait for the tests.
#[derive(Debug, Default)]
pub(super) struct WaitingExports {
    exports: Vec<publish_view::Message>,
    end: Option<End>,
}

impl App {
    #[cfg(test)]
    pub(crate) fn test_panel(&mut self) -> &mut test_panel::TestPanel {
        &mut self.beside.tests
    }

    #[cfg(test)]
    pub(crate) fn project_root(&self) -> &Path {
        self.project.as_ref().unwrap().root()
    }

    pub(super) fn tests_message(&mut self, message: TestMessage) -> Task<Message> {
        match message {
            TestMessage::Toggle => {
                if self.side_toggles(self.beside.tests.is_open()) {
                    self.beside.tests.toggle();
                }
                self.find_tests();
            }
            TestMessage::Show => return self.show_tests(),
            TestMessage::SetUp => return self.ask_or_test(Wish::SetUp),
            TestMessage::Run => return self.ask_or_test(Wish::All),
            TestMessage::Save(index) => {
                if let Some(id) = self.beside.tests.id(index).map(str::to_owned) {
                    return self.ask_or_test(Wish::Save(id));
                }
            }
            TestMessage::Stop => {
                self.beside.tests.stop();
                self.beside.waiting = WaitingExports::default();
            }
            TestMessage::Trust(true) => {
                let wish = self.beside.tests.take_wish();
                if let Some((project, wish)) = self.project.as_ref().zip(wish) {
                    self.beside.trusted.add(project.root());
                    return self.test(&wish);
                }
            }
            TestMessage::Trust(false) => {
                self.beside.tests.take_wish();
                self.beside.waiting = WaitingExports::default();
            }
            TestMessage::Open(index) => return self.open_test(index),
            TestMessage::ShowOutput(index) => {
                let id = index.and_then(|index| self.beside.tests.id(index));
                let show = log_panel::Message::ShowTests(id.map(str::to_owned));
                return self.logs_message(show);
            }
            TestMessage::ShowPage(index) => {
                if let Some(scroll) = self.beside.tests.show_page(index) {
                    let pane = self.show_pane(Pane::Preview);
                    return pane.chain(scroll);
                }
            }
            TestMessage::ClosePage => self.beside.tests.close_page(),
            TestMessage::Examples => {
                if let Some(project) = &self.project {
                    self.beside.tests.toggle_examples(examples(project.root()));
                }
            }
            TestMessage::Add(index) => return self.add_test(index),
            TestMessage::Copy(index) => {
                let message = self.beside.tests.message(index);
                return message.map_or_else(Task::none, iced::clipboard::write);
            }
            TestMessage::BeforeExport(on) => return self.test_before_export(on),
            TestMessage::ExportAnyway => return self.export_waiting(),
            TestMessage::Step(run, step) => return self.test_step(run, step),
        }
        Task::none()
    }

    pub(super) fn find_tests(&mut self) {
        let ready = self
            .project
            .as_ref()
            .is_some_and(|project| has_tests(project.root()));
        self.beside.tests.set_ready(ready);
    }

    pub(super) fn show_tests(&mut self) -> Task<Message> {
        if self.project.is_none() {
            return self.tell("tests-needs-project");
        }
        self.side_toggles(false);
        self.beside.tests.show();
        self.find_tests();
        self.select_workspace(Workspace::Write)
    }

    /// The person must trust a project before Presswork runs its programs.
    fn ask_or_test(&mut self, wish: Wish) -> Task<Message> {
        let Some(project) = &self.project else {
            return Task::none();
        };
        let runs_only_ours = wish == Wish::SetUp && !has_own_programs(project.root());
        if runs_only_ours {
            self.beside.trusted.add(project.root());
        } else if !self.beside.trusted.has(project.root()) {
            self.beside.tests.ask(wish);
            return Task::none();
        }
        self.test(&wish)
    }

    fn test(&mut self, wish: &Wish) -> Task<Message> {
        if self.texts_arrive() {
            self.beside.waiting = WaitingExports::default();
            return self.tell("tests-wait");
        }
        // The tests read the files on the disk.
        self.save_all();
        self.tests_start();
        let Some(job) = self.test_job(wish.clone()) else {
            return self.tell("tests-no-program");
        };
        let client = self.toolchains.client();
        let run = self.beside.tests.start(wish);
        self.logs.start_tests();
        let (work, handle) = Task::run(test_panel::run(job, client), move |step| {
            Message::Tests(TestMessage::Step(run, step))
        })
        .abortable();
        self.beside.tests.follow(handle);
        work
    }

    /// The folder for the Python package of Presswork.
    pub(super) fn python_package_folder(&self) -> Option<PathBuf> {
        Some(self.toolchains.data_folder()?.join(PACKAGE_FOLDER))
    }

    pub(super) fn test_job(&self, wish: Wish) -> Option<Job> {
        let program = self.beside.tests.program()?;
        let own =
            |argument: &str| vec![program.to_string_lossy().into_owned(), argument.to_owned()];
        Some(Job {
            uv: self.toolchains.uv()?.clone(),
            package: self.python_package_folder()?,
            engine: own(ENGINE_ARGUMENT),
            launcher: own(SANDBOX_ARGUMENT),
            packages: self.compiler.packages().to_vec(),
            downloader: Some(self.package_sources()),
            root: self.project.as_ref()?.root().to_path_buf(),
            wish,
        })
    }

    fn test_step(&mut self, run: u64, step: Step) -> Task<Message> {
        if let Step::Output(lines) = &step {
            if self.beside.tests.runs(run) {
                self.logs.add_test_output(lines);
            }
            return Task::none();
        }
        if let Step::Event(Event::Collected { tests }) = &step
            && self.beside.tests.runs(run)
        {
            self.start_values(tests);
        }
        let wrote = matches!(step, Step::Written);
        let end = self.beside.tests.step(run, step, &self.localizer);
        let shared = if wrote || end.is_some() {
            self.refresh_files();
            self.share_test_files()
        } else {
            Task::none()
        };
        let Some(end) = end else {
            return shared;
        };
        tracing::info!(
            count = self.beside.tests.count(),
            failed = self.beside.tests.failed(),
            "Python tests ended"
        );
        if self.beside.waiting.exports.is_empty() {
            return shared;
        }
        if end == End::Passed {
            return Task::batch([shared, self.export_waiting()]);
        }
        self.beside.waiting.end = Some(end);
        shared
    }

    /// Keeps the text of each test file, because an author can change it during the run.
    fn start_values(&mut self, tests: &[Test]) {
        let Some(project) = &self.project else {
            return;
        };
        let mut files: Vec<_> = tests.iter().map(|test| &test.file).collect();
        files.sort();
        files.dedup();
        for file in files {
            if let Ok(text) = files::read_text(&project.root().join(file)) {
                self.beside.tests.values.start(file, text);
            }
        }
    }

    /// The measured values at the end of the lines of the open test file.
    pub(super) fn line_notes(&self) -> Vec<LineNote> {
        let Some(file) = self.active_file() else {
            return Vec::new();
        };
        let text = || self.editor.document().buffer().text().to_string();
        let values = &self.beside.tests.values;
        values.notes(file, self.editor.revision(), text, &self.localizer)
    }

    fn open_test(&mut self, index: usize) -> Task<Message> {
        let Some((file, line)) = self.beside.tests.place(index) else {
            return Task::none();
        };
        let file: PathBuf = file.to_path_buf();
        if !self.open_file(&file) {
            return Task::none();
        }
        self.go_to_line(line)
    }

    /// Adds an example to the open test file, or to the first one of the project.
    fn add_test(&mut self, index: usize) -> Task<Message> {
        let example = self.beside.tests.take_example(index);
        let Some((example, file)) = example.zip(self.test_file()) else {
            return Task::none();
        };
        if !self.open_file(&file) {
            return Task::none();
        }
        let words = self.pages_analysis.as_ref().map(BookWords::of);
        let text = self.editor.document().buffer().text();
        let added = test_examples::add(&text, &example, &words.unwrap_or_default());
        let changes = line_replacements(&text, &added.text).into_iter();
        let changes = changes.map(|(range, words)| {
            let place = Position::new(range.start)..Position::new(range.end);
            (place, words)
        });
        let shown = self.select_workspace(Workspace::Write);
        let edited = self.edit(Action::ReplaceAll(changes.collect()));
        let selected = self.select_range(added.value.start, added.value.end);
        Task::batch([shown, edited, selected, operation::focus(EDITOR)])
    }

    fn test_file(&self) -> Option<PathBuf> {
        let is_test = |path: &Path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            is_python(path) && name.starts_with("test_")
        };
        let open = self.active_file().filter(|path| is_test(path));
        let open = open.map(Path::to_path_buf);
        open.or_else(|| {
            let files = self.project.as_ref()?.files();
            files.iter().find(|path| is_test(path)).cloned()
        })
    }

    fn test_before_export(&mut self, on: bool) -> Task<Message> {
        let Some(project) = &mut self.project else {
            return Task::none();
        };
        if let Err(error) = project.set_tests_before_export(on) {
            tracing::warn!(%error, "The test setting was not written");
            let mut args = FluentArgs::new();
            args.set("error", sentence(&error.to_string()));
            self.notice = Some(self.localizer.format("tests-setting-error", &args));
        }
        self.send_manifest()
    }

    pub(super) fn tests_before_export(&self) -> bool {
        self.project
            .as_ref()
            .is_some_and(|project| project.manifest().tests.before_export)
    }

    /// If the project runs its tests before an export, the export waits for them.
    pub(super) fn export_after_tests(&mut self, export: publish_view::Message) -> Task<Message> {
        self.find_tests();
        if !self.tests_before_export() || !self.beside.tests.is_ready() {
            return self.export_message(&export);
        }
        let is_waiting = !self.beside.waiting.exports.is_empty();
        let waiting = &mut self.beside.waiting;
        waiting.end = None;
        waiting.exports.push(export);
        if is_waiting && (self.beside.tests.is_running() || self.beside.tests.is_asking()) {
            return Task::none();
        }
        self.ask_or_test(Wish::All)
    }

    fn export_waiting(&mut self) -> Task<Message> {
        let waiting = std::mem::take(&mut self.beside.waiting);
        let exports = waiting.exports.into_iter();
        Task::batch(exports.map(|export| self.export_message(&export)))
    }

    /// What the waiting exports wait for, above the export profiles.
    pub(super) fn waiting_exports(&self) -> Option<Element<'_, Message>> {
        let waiting = &self.beside.waiting;
        if waiting.exports.is_empty() {
            return None;
        }
        let tests = &self.beside.tests;
        if let Some(question) = tests.question(&self.localizer) {
            return Some(question.map(Message::Tests));
        }
        let Some(end) = waiting.end else {
            let words = text(self.localizer.text("tests-export-waits")).style(style::muted);
            return Some(words.into());
        };
        let words = if end == End::Broken {
            self.localizer.text("tests-export-error")
        } else {
            let mut args = FluentArgs::new();
            args.set("failed", tests.failed());
            args.set("count", tests.count());
            self.localizer.format("tests-export-stopped", &args)
        };
        let press = |id: &str, look, message| {
            small_button(self.localizer.text(id), look).on_press(Message::Tests(message))
        };
        let buttons = row![
            press("tests-show", style::primary, TestMessage::Show),
            press(
                "tests-export-anyway",
                style::secondary,
                TestMessage::ExportAnyway
            ),
        ]
        .spacing(gap::S);
        Some(
            column![status(Tone::Warning, words), buttons]
                .spacing(gap::S)
                .into(),
        )
    }
}

#[cfg(unix)]
#[cfg(test)]
pub(super) mod tests {
    use std::fs;
    use std::os::unix::fs::PermissionsExt as _;
    use std::path::Path;

    use futures::channel::mpsc;
    use presswork_api::live::ClientMessage;
    use presswork_toolchain::install_fake_uv;
    use uuid::Uuid;

    use super::super::{send, server_projects::tests as server};
    use super::*;
    use crate::server_project;
    use crate::testing::{Route, run_task, serve};
    use crate::toolchain_panel::ToolchainPanel;

    /// Installs a Python that writes the events in the file `events` of the project.
    pub(in crate::app) const UV: &str = r#"#!/bin/sh
mkdir -p "$UV_PROJECT_ENVIRONMENT/bin"
python="$UV_PROJECT_ENVIRONMENT/bin/python"
printf '#!/bin/sh\necho "$@" >> calls\ncat events >&2\n' > "$python"
chmod +x "$python"
"#;
    /// Starts the program without limits. `presswork-sandbox` has the tests of these.
    const LAUNCHER: &str = r#"#!/bin/sh
while [ "$1" != start ]; do shift; done
shift
exec "$@"
"#;
    const ID: &str = "tests/test_book.py::test_pages";

    fn events(outcome: &str) -> String {
        let message = if outcome == "failed" { "a: 1 -> 2" } else { "" };
        [
            format!(
                r#"{{"event":"collected","tests":[{{"id":"{ID}","file":"tests/test_book.py","line":3}}]}}"#
            ),
            format!(
                r#"{{"event":"finished","id":"{ID}","outcome":"{outcome}","seconds":0.1,"message":"{message}","line":5,"differs":true,"values":[{{"line":5,"kind":"number","least":3,"most":28.9,"digits":1,"unit":"mm"}}]}}"#
            ),
            r#"{"event":"end","status":0,"seconds":0.2}"#.to_owned(),
        ]
        .join("\n")
    }

    fn opened(folder: &tempfile::TempDir, tests: &[(&str, &str)], settings: &str) -> App {
        let project = folder.path().join("book");
        let manifest = format!("[project]\nname = \"Book\"\n{settings}");
        let files = [("presswork.toml", manifest.as_str()), ("main.typ", "Text.")];
        for (name, text) in files.iter().chain(tests) {
            let file = project.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        let store = presswork_log::LogStore::with_capacity(10);
        let mut app = App::with_toolchains(store, None);
        install_tools(&mut app, folder, UV);
        send(&mut app, Message::FolderPicked(Some(project)));
        app
    }

    pub(in crate::app) fn install_tools(app: &mut App, folder: &tempfile::TempDir, uv: &str) {
        install_fake_uv(&folder.path().join("uv"), uv).unwrap();
        let toolchains = folder.path().join("toolchains");
        app.toolchains = ToolchainPanel::new(Some(toolchains), crate::app::embedded_version());
        let launcher = folder.path().join("launcher");
        fs::write(&launcher, LAUNCHER).unwrap();
        fs::set_permissions(&launcher, fs::Permissions::from_mode(0o755)).unwrap();
        app.beside.tests.program = Some(launcher);
    }

    const TESTS: [(&str, &str); 2] = [
        (
            "pyproject.toml",
            "[dependency-groups]\ndev = [\"pytest\"]\n",
        ),
        (
            "tests/test_book.py",
            "import a\n\ndef test_pages():\n    b()\n    c()\n",
        ),
    ];

    /// Sends a message and all messages that come from its work.
    pub(in crate::app) fn finish(app: &mut App, message: Message) {
        let task = app.update(message);
        for message in run_task(task) {
            finish(app, message);
        }
    }

    fn tests(message: TestMessage) -> Message {
        Message::Tests(message)
    }

    fn calls(folder: &tempfile::TempDir) -> String {
        fs::read_to_string(folder.path().join("book/calls")).unwrap_or_default()
    }

    fn write_events(folder: &tempfile::TempDir, outcome: &str) {
        fs::write(folder.path().join("book/events"), events(outcome)).unwrap();
    }

    #[test]
    fn the_programs_of_a_project_run_only_after_an_answer() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder, &TESTS, "");
        write_events(&folder, "passed");
        assert!(app.beside.tests.is_ready());

        finish(&mut app, tests(TestMessage::Run));
        assert!(app.beside.tests.is_asking());
        finish(&mut app, tests(TestMessage::Trust(false)));
        assert_eq!(calls(&folder), "");

        finish(&mut app, tests(TestMessage::Run));
        finish(&mut app, tests(TestMessage::Trust(true)));
        assert_eq!(
            (app.beside.tests.count(), app.beside.tests.failed()),
            (1, 0)
        );
        finish(&mut app, tests(TestMessage::Run));

        assert!(!app.beside.tests.is_asking());
        assert_eq!(calls(&folder).lines().count(), 2);
    }

    #[test]
    fn the_output_goes_to_the_logs_and_a_failed_test_opens_it() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder, &TESTS, "");
        let words = format!(
            "____ test_pages ____\nE assert 3 == 2\n{}",
            events("failed")
        );
        fs::write(folder.path().join("book/events"), words).unwrap();
        app.beside.trusted.add(&folder.path().join("book"));

        finish(&mut app, tests(TestMessage::Run));
        assert_eq!(app.beside.tests.failed(), 1);
        assert!(!app.logs.is_open());
        send(&mut app, tests(TestMessage::ShowOutput(Some(0))));

        assert!(app.logs.shows_tests());
        let output = app.logs.update(log_panel::Message::Copy).unwrap();
        assert_eq!(output, "____ test_pages ____\nE assert 3 == 2\n");
    }

    /// A failure with the page that the test measured. The picture has one pixel.
    fn measured_events() -> String {
        let picture = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9\
                       awAAAABJRU5ErkJggg==";
        let finished = serde_json::json!({
            "event": "finished", "id": ID, "outcome": "failed", "seconds": 0.1,
            "message": "assert 81.9 > 170.1", "line": 5, "differs": false,
            "finding": {
                "measure": "left", "value": 28.9, "source": "line.left", "unit": "mm",
                "digits": 1, "words": "Black ink", "page": "12",
                "relation": "more", "wanted": 60.0,
            },
            "page": {
                "width": 420.0, "height": 595.0, "picture": picture,
                "marks": [{"left": 82.0, "top": 70.0, "right": 200.0, "bottom": 80.0}],
            },
        });
        let passed = events("passed");
        let (collected, rest) = passed.split_once('\n').unwrap();
        let (_, end) = rest.split_once('\n').unwrap();
        format!("{collected}\n{finished}\n{end}")
    }

    #[test]
    fn a_failed_measurement_shows_its_page_in_the_place_of_the_preview() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder, &TESTS, "");
        fs::write(folder.path().join("book/events"), measured_events()).unwrap();
        app.beside.trusted.add(&folder.path().join("book"));
        finish(&mut app, tests(TestMessage::Run));
        let shows_page = |app: &App| {
            let size = iced::Size::new(1600.0, 1000.0);
            let settings = iced::Settings::default();
            let view = app.view();
            let mut ui = iced_test::Simulator::with_size(settings, size, view);
            ui.find("The page that the test measured").is_ok()
        };
        assert!(!shows_page(&app));

        finish(&mut app, tests(TestMessage::ShowPage(0)));
        assert!(shows_page(&app));

        finish(&mut app, tests(TestMessage::ClosePage));
        assert!(!shows_page(&app));
    }

    #[test]
    fn a_line_of_the_test_shows_what_it_measured() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder, &TESTS, "");
        write_events(&folder, "passed");
        finish(&mut app, tests(TestMessage::Run));
        finish(&mut app, tests(TestMessage::Trust(true)));
        assert_eq!(app.line_notes(), []);

        assert!(app.open_file(Path::new("tests/test_book.py")));

        let [note] = &app.line_notes()[..] else {
            panic!("{:?}", app.line_notes());
        };
        assert_eq!(note.line, 4);
        assert_eq!(note.words, "3.0\u{2013}28.9\u{a0}mm");
        send(&mut app, Message::Editor(Action::Insert("\n".to_owned())));
        assert_eq!(app.line_notes()[0].line, 5);
    }

    #[test]
    fn an_example_goes_to_the_test_file_with_a_heading_of_the_book() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder, &TESTS, "");
        send(
            &mut app,
            Message::Editor(Action::Insert("= Ink\n#pagebreak()\n= Paper\n".to_owned())),
        );
        app.compile_now();

        send(&mut app, tests(TestMessage::Examples));
        send(&mut app, tests(TestMessage::Add(1)));

        assert_eq!(app.active_file(), Some(Path::new("tests/test_book.py")));
        let text = app.editor.document().buffer().to_string();
        assert!(text.starts_with("import a\nfrom presswork import Layout\n"));
        assert!(text.ends_with(
            "    heading = book.line(\"Ink\", part=\"heading\")\n    \
             assert heading.page.label == \"1\"\n"
        ));
        let selection = app.editor.document().selection().primary();
        let selected = selection.start().offset()..selection.end().offset();
        assert_eq!(&text[selected], "Ink");
    }

    #[test]
    fn the_setup_of_a_new_project_writes_the_tests_and_saves_their_measurements() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder, &[], "");
        write_events(&folder, "passed");
        assert!(!app.beside.tests.is_ready());

        finish(&mut app, Message::MenuItem(crate::menu::Item::Tests));
        finish(&mut app, tests(TestMessage::SetUp));

        assert!(app.beside.tests.is_open());
        assert!(app.beside.tests.is_ready());
        assert!(calls(&folder).contains("--record"));
        let files = app.project.as_ref().unwrap().files();
        assert!(files.contains(&PathBuf::from("tests/test_book.py")));
    }

    #[test]
    fn a_failed_test_opens_at_its_line_and_can_save_its_measurements() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder, &TESTS, "");
        write_events(&folder, "failed");
        app.beside.trusted.add(&folder.path().join("book"));
        finish(&mut app, tests(TestMessage::Run));
        assert_eq!(app.beside.tests.failed(), 1);

        finish(&mut app, tests(TestMessage::Open(0)));
        assert_eq!(app.file, Some(PathBuf::from("tests/test_book.py")));
        let buffer = app.editor.document().buffer();
        assert_eq!(app.cursor().offset(), buffer.line_start(4).offset());

        finish(&mut app, tests(TestMessage::Save(0)));
        let last = calls(&folder).lines().last().unwrap().to_owned();
        assert!(last.ends_with(&format!("--record {ID}")), "{last}");
    }

    #[test]
    fn an_export_waits_for_the_tests_of_the_project() {
        let settings = "\n[tests]\nbefore-export = true\n";
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder, &TESTS, settings);
        app.beside.trusted.add(&folder.path().join("book"));
        app.compile_now();
        let export = || Message::Publish(publish_view::Message::Export(0));
        let exported = folder.path().join("book/main.pdf");

        write_events(&folder, "failed");
        finish(&mut app, export());
        assert!(!exported.exists());
        assert_eq!(app.beside.waiting.end, Some(End::Failed));
        assert_eq!(app.open_checks().len(), 1);

        write_events(&folder, "passed");
        finish(&mut app, export());
        assert!(exported.exists());
        assert!(app.waiting_exports().is_none());
    }

    #[test]
    fn a_person_can_export_without_the_tests() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder, &TESTS, "");
        app.beside.trusted.add(&folder.path().join("book"));
        app.compile_now();
        finish(&mut app, tests(TestMessage::BeforeExport(true)));
        assert!(app.tests_before_export());
        write_events(&folder, "failed");
        finish(&mut app, Message::Publish(publish_view::Message::ExportAll));
        let exported = folder.path().join("book/main.pdf");
        assert!(!exported.exists());

        finish(&mut app, tests(TestMessage::ExportAnyway));

        assert!(exported.exists());
        assert!(app.waiting_exports().is_none());
    }

    const SETTINGS: Uuid = Uuid::from_u128(7);
    const BOOK_TEST: Uuid = Uuid::from_u128(8);

    /// Runs the work of a message, and gives the work that comes from its answers.
    fn steps(app: &mut App, message: TestMessage) -> Vec<Task<Message>> {
        let task = app.update(tests(message));
        let answers = run_task(task);
        answers.into_iter().map(|step| app.update(step)).collect()
    }

    fn server_root(app: &App) -> PathBuf {
        app.project.as_ref().unwrap().root().to_path_buf()
    }

    fn opened_with_tests(
        folder: &tempfile::TempDir,
    ) -> (App, mpsc::UnboundedReceiver<ClientMessage>) {
        let (mut app, receiver) = server::opened();
        let uv = format!("{UV}printf '# uv\\n' >> pyproject.toml\n");
        install_tools(&mut app, folder, &uv);
        server::all_arrive(&mut app);
        let mut documents = server::documents();
        documents.push(server::document(SETTINGS, TESTS[0].0));
        documents.push(server::document(BOOK_TEST, TESTS[1].0));
        server::listed(&mut app, documents, Vec::new());
        fs::write(server_root(&app).join("events"), events("passed")).unwrap();
        (app, receiver)
    }

    #[test]
    fn the_setup_of_a_server_project_gives_the_tests_to_the_other_persons() {
        let folder = tempfile::tempdir().unwrap();
        let file = serde_json::json!({
            "id": BOOK_TEST, "project_id": server::PROJECT, "path": "uv.lock", "size": 4,
            "sha256": "",
        });
        let files = format!("PUT /api/v1/projects/{}/files", server::PROJECT);
        let base = serve(vec![Route::json(&files, &file)]);
        let (mut app, _receiver) = server::opened_at(&base);
        install_tools(&mut app, &folder, &format!("{UV}printf lock > uv.lock\n"));
        server::all_arrive(&mut app);
        fs::write(server_root(&app).join("events"), events("passed")).unwrap();

        let work = steps(&mut app, TestMessage::SetUp);

        let project = app.server_project.as_ref().unwrap();
        assert!(project.makes(Path::new("pyproject.toml")));
        assert!(project.makes(Path::new("tests/test_book.py")));
        assert!(app.others.contains_key(Path::new("tests/test_book.py")));
        let sent = work.into_iter().flat_map(run_task).any(|message| {
            matches!(
                message,
                Message::ServerProject(server_project::Message::Changed(_, Ok(())))
            )
        });
        assert!(sent, "the server did not get uv.lock");
    }

    #[test]
    fn a_change_that_uv_makes_goes_to_the_other_persons() {
        let folder = tempfile::tempdir().unwrap();
        let (mut app, mut receiver) = opened_with_tests(&folder);
        server::arrives(&mut app, SETTINGS, &server::server_text(TESTS[0].1));
        server::arrives(&mut app, BOOK_TEST, &server::server_text(TESTS[1].1));
        app.beside.trusted.add(&server_root(&app));
        server::sent(&mut receiver);

        steps(&mut app, TestMessage::Run);

        assert_eq!(app.beside.tests.count(), 1);
        let settings = &app.others[Path::new("pyproject.toml")].editor;
        let text = settings.document().buffer().to_string();
        assert!(text.ends_with("# uv\n"), "{text}");
        let changed: Vec<Uuid> = server::sent(&mut receiver)
            .into_iter()
            .filter_map(|message| match message {
                ClientMessage::Updates { document, .. } => Some(document),
                _ => None,
            })
            .collect();
        assert_eq!(changed, [SETTINGS]);
    }

    #[test]
    fn the_tests_of_a_server_project_run_only_after_an_answer() {
        let folder = tempfile::tempdir().unwrap();
        let (mut app, _receiver) = opened_with_tests(&folder);
        server::arrives(&mut app, SETTINGS, &server::server_text(TESTS[0].1));
        server::arrives(&mut app, BOOK_TEST, &server::server_text(TESTS[1].1));

        steps(&mut app, TestMessage::Run);

        assert!(app.beside.tests.is_asking());
        assert!(!server_root(&app).join("calls").exists());
    }

    #[test]
    fn the_tests_wait_for_the_texts_of_the_server() {
        let folder = tempfile::tempdir().unwrap();
        let (mut app, _receiver) = opened_with_tests(&folder);
        app.beside.trusted.add(&server_root(&app));
        server::arrives(&mut app, SETTINGS, &server::server_text(TESTS[0].1));

        steps(&mut app, TestMessage::Run);

        assert!(!app.beside.tests.is_running());
        assert_eq!(app.notice, Some(app.localizer.text("tests-wait")));
        assert!(!server_root(&app).join("calls").exists());
    }

    #[test]
    fn stop_ends_the_tests_and_the_waiting_exports() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder, &TESTS, "\n[tests]\nbefore-export = true\n");
        app.beside.trusted.add(&folder.path().join("book"));
        send(&mut app, Message::Publish(publish_view::Message::ExportAll));
        assert!(app.beside.tests.is_running());

        send(&mut app, tests(TestMessage::Stop));

        assert!(!app.beside.tests.is_running());
        assert!(app.waiting_exports().is_none());
    }
}
