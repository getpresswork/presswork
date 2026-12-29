use std::path::Path;
use std::time::Duration;

use iced::futures::{SinkExt as _, Stream};
use iced::widget::{button, container, tooltip};
use iced::{Element, Task};
use presswork_data::without_long_list;
use presswork_preview::{Action, PROBLEM_WAIT, Words};
use presswork_text::Position;
use presswork_typst::{Diagnostic, Output, Severity, SourceRange};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::text;
use presswork_ui::{font_size, space as gap};

use super::{App, Message, compiled, status_text};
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

    pub(super) fn start_compile(&mut self) -> Task<Message> {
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
