use std::ffi::OsStr;
use std::path::Path;
use std::time::Duration;

use iced::futures::{SinkExt as _, Stream};
use iced::widget::{button, container, tooltip};
use iced::{Element, Task};
use presswork_data::without_long_list;
use presswork_i18n::numbers;
use presswork_preview::{Action, PROBLEM_WAIT, Words};
use presswork_project::WORD_LIST;
use presswork_text::Position;
use presswork_typst::{Analysis, Diagnostic, Output, Severity, SourceRange};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::text;
use presswork_ui::{font_size, space as gap};

use super::{App, FileSnapshot, Message, compiled, status_text};
use crate::chrome;
use crate::compiler::Progress;
use crate::files::display_path;
use crate::i18n::{FluentArgs, Localizer};

const SHOWN: Duration = Duration::from_secs(1);

impl App {
    pub(crate) fn request_compile(&mut self) -> Task<Message> {
        if self.compiler.request() {
            self.start_compile()
        } else {
            Task::none()
        }
    }

    /// Compiles again after a change of the file if the pages, or the marks in the text,
    /// can be different.
    pub(super) fn compile_after_change(&mut self, file: Option<&Path>) -> Task<Message> {
        if self.pages_depend_on(file) {
            self.request_compile()
        } else {
            Task::none()
        }
    }

    fn pages_depend_on(&self, file: Option<&Path>) -> bool {
        let Some(file) = file else {
            return true;
        };
        let is_checked = |extension: &OsStr| extension == "typ" || extension == "toml";
        file.extension().is_some_and(is_checked)
            || file == Path::new(WORD_LIST)
            || self
                .compiled_analysis()
                .is_none_or(|analysis| analysis.uses(file))
    }

    /// The last compilation read the text of an opened file from the disk. Thus the pages
    /// are correct, and only the marks in the text need the state of the editor.
    pub(super) fn compile_opened(&mut self) -> Task<Message> {
        if self.is_late() {
            return self.request_compile();
        }
        let Some(analysis) = self.compiled_analysis() else {
            return Task::none();
        };
        let opened: Vec<FileSnapshot> = self
            .open_files()
            .filter(|(path, _)| self.compiled_state(path).is_none() && analysis.uses(path))
            .map(|(path, editor)| FileSnapshot::of(path, editor))
            .collect();
        if opened.is_empty() {
            return Task::none();
        }
        self.compiled_files.extend(opened);
        if self
            .compiled
            .as_ref()
            .is_some_and(|output| output.has_pages())
        {
            Task::batch([self.proofread(), self.follow_quotes()])
        } else {
            Task::none()
        }
    }

    /// Whether the last compilation read another text than an open file has now.
    pub(super) fn is_late(&self) -> bool {
        let Some(analysis) = self.compiled_analysis() else {
            return true;
        };
        self.open_files().any(|(path, editor)| {
            self.pages_depend_on(Some(path))
                && match self.compiled_state(path) {
                    Some(snapshot) => snapshot.revision != editor.revision(),
                    None => !analysis.has_read(path, &Self::pages_text(editor)),
                }
        })
    }

    pub(super) fn compiled_analysis(&self) -> Option<&Analysis> {
        self.compiled.as_ref()?.analysis.as_ref()
    }

    pub(super) fn start_compile(&mut self) -> Task<Message> {
        self.use_teams();
        self.follow_repositories();
        self.use_tried_package();
        self.end_repair();
        let run = self.compiler.start();
        let (sources, map, revision, files) = self.compile_sources();
        self.keep_compile_texts();
        let generation = self.compiler.generation();
        let job = self.compiler.job(sources);
        let done = async move { compiled(generation, revision, job.await, map, files) };
        let patience = self.compiler.patience();
        Task::stream(watched(done, run, [SHOWN, patience]))
    }

    pub(super) fn compile_runs(&mut self, run: u64) -> Task<Message> {
        if self.compiler.wait_longer(run) {
            return self.start_compile();
        }
        Task::none()
    }

    pub(super) fn show_compile_problem(&mut self, output: &Output) -> Task<Message> {
        let error = first_error(output);
        if error.is_none() {
            self.compiler.compiled_in = Some(output.duration);
        }
        let problem = error.map(|error| {
            let line = match error.main_range() {
                Some(range) if self.main_active() => {
                    let start = self.compiled_map.to_editor(range.start, true);
                    let text = self.editor.document().buffer();
                    Some(text.line_of(Position::new(start)))
                }
                _ => error.line,
            };
            let main = self
                .project
                .as_ref()
                .map(|project| project.manifest().main.as_path());
            problem_text(&self.localizer, error, main, line)
        });
        lasting_problem(self.preview.set_problem(problem)).map(Message::Preview)
    }

    pub(super) fn failed_status(&self) -> Option<Element<'_, Message>> {
        self.preview.shown_problem()?;
        let errors = self.compiled.as_ref().map_or(0, |output| {
            output
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.severity == Severity::Error)
                .count()
        });
        let mut args = FluentArgs::new();
        args.set("count", errors);
        let words = text(self.localizer.format("status-not-compiled", &args))
            .size(font_size::SMALL)
            .style(style::tone(Tone::Danger));
        let button = button(words)
            .padding([gap::XXS, gap::S])
            .style(style::ghost)
            .on_press(Message::Preview(Action::ShowProblem));
        Some(button.into())
    }

    pub(super) fn compile_status(&self) -> Option<Element<'_, Message>> {
        match self.compiler.progress() {
            Progress::Runs => Some(status_text(self.localizer.text("status-compile-runs"))),
            Progress::Slow => Some(chrome::tip(
                container(
                    text(self.localizer.text("status-compile-slow"))
                        .size(font_size::SMALL)
                        .style(style::tone(Tone::Warning)),
                )
                .padding([0.0, gap::S]),
                self.localizer.text("status-compile-slow-note"),
                tooltip::Position::Top,
            )),
            Progress::Quick => self.compiler.compiled_in.map(|duration| {
                let mut args = FluentArgs::new();
                let milliseconds = u64::try_from(duration.as_millis())
                    .unwrap_or(u64::MAX)
                    .max(1);
                args.set("milliseconds", milliseconds);
                status_text(self.localizer.format("status-compiled", &args))
            }),
        }
    }
}

pub(super) fn first_error(output: &Output) -> Option<&Diagnostic> {
    output
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.severity == Severity::Error)
}

pub(super) fn problem_text(
    localizer: &Localizer,
    error: &Diagnostic,
    main: Option<&Path>,
    line: Option<usize>,
) -> String {
    let mut args = FluentArgs::new();
    args.set("message", without_long_list(&error.message));
    let Some(line) = line else {
        return localizer.format("preview-error-without-line", &args);
    };
    args.set("line", line + 1);
    let file = match &error.source {
        Some(SourceRange::File(file, _)) => Some(file.as_path()),
        Some(SourceRange::Main(_)) | None => main,
    };
    let Some(file) = file else {
        return localizer.format("preview-error", &args);
    };
    args.set("file", display_path(file));
    localizer.format("preview-error-in-file", &args)
}

pub(super) fn lasting_problem(waits: Option<Action>) -> Task<Action> {
    waits.map_or_else(Task::none, |action| {
        Task::perform(
            async { tokio::time::sleep(PROBLEM_WAIT).await },
            move |()| action,
        )
    })
}

pub(super) fn preview_words(localizer: &Localizer, empty: String) -> Words {
    let text = |id| localizer.text(id);
    Words {
        empty,
        old_pages: text("preview-old-pages"),
        page_list: text("preview-page-list"),
        spreads: text("preview-spreads"),
        guides: text("preview-guides"),
        problem_marks: text("preview-problem-marks"),
        locks: text("menu-lock-pages"),
        smaller: text("preview-smaller"),
        larger: text("preview-larger"),
        fit_width: text("preview-fit-width"),
        percent: numbers::percent(localizer, ""),
        detach: text("preview-detach"),
        attach: text("preview-attach"),
        go_to_source: text("preview-menu-source"),
        comment_here: text("preview-menu-comment"),
        lock_page: text("preview-menu-lock"),
        unlock_page: text("preview-menu-unlock"),
    }
}

fn watched(
    job: impl Future<Output = Message> + Send + 'static,
    run: u64,
    waits: [Duration; 2],
) -> impl Stream<Item = Message> + Send + 'static {
    iced::stream::channel(1, async move |mut messages| {
        let mut job = Box::pin(job);
        for wait in waits {
            if let Ok(message) = tokio::time::timeout(wait, &mut job).await {
                let _ = messages.send(message).await;
                return;
            }
            let _ = messages.send(Message::CompileRuns(run)).await;
        }
        let _ = messages.send(job.await).await;
    })
}

#[cfg(test)]
mod tests {
    use iced::futures::StreamExt as _;
    use iced_test::simulator;

    use super::super::send;
    use super::*;
    use crate::workspace::Workspace;

    const RUNS: &str = "Typst compiles the text…";
    const SLOW: &str = "Typst needs a long time for the text";

    fn app() -> App {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(&mut app, Message::SelectWorkspace(Workspace::Write));
        app.compile_now();
        app
    }

    fn shows(app: &App, words: &str) -> bool {
        simulator(app.view()).find(words).is_ok()
    }

    /// A project with a chapter, a table, and a program that the pages do not use.
    fn book() -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        for (path, text) in [
            ("presswork.toml", "[project]\nname = \"The Book\"\n"),
            ("main.typ", "#include \"one.typ\"\n#read(\"prices.csv\")\n"),
            ("one.typ", "#text(font: \"No Such Font\")[One.]\n"),
            ("prices.csv", "Ink, 3\n"),
            ("cover.py", "print(1)\n"),
        ] {
            std::fs::write(folder.path().join(path), text).unwrap();
        }
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        let root = folder.path().to_path_buf();
        send(&mut app, Message::FolderPicked(Some(root)));
        app.compile_now();
        (app, folder)
    }

    fn open(app: &mut App, file: &str) {
        let open = crate::file_panel::Message::Open(file.into());
        send(app, Message::Files(open));
    }

    fn type_text(app: &mut App) {
        let action = presswork_editor::Action::Insert("4".to_owned());
        send(app, Message::Editor(action));
    }

    #[test]
    fn a_change_in_a_file_that_the_pages_do_not_use_starts_no_compilation() {
        let (mut app, _folder) = book();
        open(&mut app, "cover.py");
        assert!(!app.compiler.is_running());

        type_text(&mut app);

        assert!(!app.compiler.is_running());
    }

    #[test]
    fn a_change_in_a_file_that_the_pages_use_starts_a_compilation() {
        for file in ["main.typ", "one.typ", "prices.csv"] {
            let (mut app, _folder) = book();
            open(&mut app, file);

            type_text(&mut app);

            assert!(app.compiler.is_running(), "{file}");
        }
    }

    #[test]
    fn an_opened_chapter_shows_its_marks_without_a_compilation() {
        let (mut app, _folder) = book();

        open(&mut app, "one.typ");

        assert!(!app.compiler.is_running());
        let marks = app.diagnostic_marks();
        assert!(
            matches!(marks.as_slice(), [mark] if mark.kind == presswork_editor::MarkKind::Warning)
        );
    }

    #[test]
    fn an_opened_file_with_another_text_than_the_pages_starts_a_compilation() {
        let (mut app, folder) = book();
        std::fs::write(folder.path().join("prices.csv"), "Ink, 4\n").unwrap();

        open(&mut app, "prices.csv");

        assert!(app.compiler.is_running());
    }

    #[test]
    fn a_failed_program_waits_for_the_next_change() {
        let (mut app, _folder) = book();
        let failed = Message::CompileFailed {
            generation: app.compiler.generation(),
            revision: 0,
            error: "no such program".to_owned(),
        };

        send(&mut app, failed);
        assert!(!app.compiler.is_running());

        type_text(&mut app);
        assert!(app.compiler.is_running());
    }

    #[test]
    fn the_pages_follow_a_change_in_a_file_that_they_start_to_use() {
        let (mut app, _folder) = book();
        let read = presswork_editor::Action::Insert("#read(\"cover.py\")\n".to_owned());
        send(&mut app, Message::Editor(read));
        let (sources, map, revision, files) = app.compile_sources();
        let output = app.compiler.run_now(sources);
        open(&mut app, "cover.py");
        type_text(&mut app);

        let generation = app.compiler.generation();
        send(&mut app, compiled(generation, revision, output, map, files));

        assert!(app.compiler.is_running());
    }

    #[test]
    fn the_status_bar_tells_that_a_compilation_runs_and_that_it_is_slow() {
        let mut app = app();
        let _ = app.request_compile();
        let run = app.compiler.run();
        assert!(!shows(&app, RUNS));

        send(&mut app, Message::CompileRuns(run));
        assert!(shows(&app, RUNS));
        send(&mut app, Message::CompileRuns(run));

        assert!(shows(&app, SLOW));
        app.compile_now();
        assert!(!shows(&app, SLOW));
        send(&mut app, Message::CompileRuns(run));
        assert!(!shows(&app, RUNS));
    }

    #[test]
    fn a_change_during_a_slow_compilation_starts_a_new_one() {
        let mut app = app();
        let _ = app.request_compile();
        let (run, generation) = (app.compiler.run(), app.compiler.generation());
        send(&mut app, Message::CompileRuns(run));
        send(&mut app, Message::CompileRuns(run));

        let insert = presswork_editor::Action::Insert("Late. ".to_owned());
        send(&mut app, Message::Editor(insert));

        assert_ne!(app.compiler.run(), run);
        assert_ne!(app.compiler.generation(), generation);
        assert!(!shows(&app, SLOW));
    }

    #[tokio::test]
    async fn a_compilation_reports_two_times_that_it_runs_before_its_end() {
        let (finish, finished) = iced::futures::channel::oneshot::channel();
        let job = async {
            let _ = finished.await;
            Message::DismissNotice
        };
        let mut messages = Box::pin(watched(job, 3, [Duration::from_millis(1); 2]));

        for _ in 0..2 {
            let message = messages.next().await;
            assert!(matches!(message, Some(Message::CompileRuns(3))));
        }
        finish.send(()).unwrap();

        assert!(matches!(
            messages.next().await,
            Some(Message::DismissNotice)
        ));
        assert!(messages.next().await.is_none());
    }

    #[tokio::test]
    async fn a_quick_compilation_only_gives_its_result() {
        let job = async { Message::DismissNotice };

        let messages: Vec<Message> = watched(job, 1, [SHOWN, SHOWN]).collect().await;

        assert!(matches!(messages[..], [Message::DismissNotice]));
    }
}
