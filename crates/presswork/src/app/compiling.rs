use std::time::Duration;

use iced::futures::{SinkExt as _, Stream};
use iced::widget::{container, text, tooltip};
use iced::{Element, Task};
use presswork_ui::style::{self, Tone};
use presswork_ui::{font_size, space as gap};

use super::{App, Message, compiled, status_text};
use crate::chrome;
use crate::compiler::Progress;
use crate::i18n::FluentArgs;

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
        let run = self.compiler.start();
        let (sources, map, revision, files) = self.compile_sources();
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
            Progress::Quick => self.compiled.as_ref().map(|output| {
                let mut args = FluentArgs::new();
                let milliseconds = u64::try_from(output.duration.as_millis())
                    .unwrap_or(u64::MAX)
                    .max(1);
                args.set("milliseconds", milliseconds);
                status_text(self.localizer.format("status-compiled", &args))
            }),
        }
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
