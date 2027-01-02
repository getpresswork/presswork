//! The cover that a Python script of the project draws: its build in the sandbox, what the
//! checks found, and the record of the files for the printer (D534).

use std::path::PathBuf;

use futures::channel::mpsc::{self, UnboundedSender};
use futures::{StreamExt as _, stream};
use iced::Element;
use iced::alignment::Vertical;
use iced::futures::Stream;
use iced::task::Handle;
use iced::widget::{column, container, row};
use presswork_python::{Book, Change, Report, Runner, State, TestError};
use presswork_toolchain::Client;
use presswork_ui::icon::Icon;
use presswork_ui::page::Section;
use presswork_ui::status::{status, with_symbol};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{note, small_button, text};
use presswork_ui::{font, font_size, space as gap};

use crate::export_check::with_buttons;
use crate::i18n::{FluentArgs, Localizer};
use crate::publish_view::problem_line;
use crate::test_panel::Job;
use crate::toolchain_panel::percent;

/// The script of the cover, as the page shows it.
pub(crate) const SCRIPT: &str = "cover/cover.py";
/// The folder with the files for the printer.
pub(crate) const OUT: &str = "cover/out";
/// The file that the Open button opens.
pub(crate) const SHEET: &str = "cover/out/cover.pdf";
pub(crate) const BUILD: &str = "python-cover-build-button";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 20] = [
    "menu-python-cover",
    "python-cover-title",
    "python-cover-build",
    "python-cover-stop",
    "python-cover-building",
    "python-cover-trust",
    "python-cover-run",
    "python-cover-built",
    "python-cover-failed",
    "python-cover-not-built",
    "python-cover-not-recorded",
    "python-cover-recorded",
    "python-cover-record",
    "python-cover-pages",
    "python-cover-trim",
    "python-cover-file",
    "python-cover-needs-pages",
    "python-cover-there",
    "readiness-python-cover",
    "python-cover-record-failed",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    /// Writes the folder of a new cover and builds it.
    New,
    Edit,
    Build,
    Stop,
    /// The answer to the question whether the person trusts the project.
    Trust(bool),
    Record,
    Open,
    ShowInFolder,
    ShowOutput,
    Step(u64, Step),
    /// The state of the cover of the project in this folder.
    Stood(PathBuf, Result<State, String>),
    /// The record is written, and this is the state after it.
    Recorded(PathBuf, Result<State, String>),
}

#[derive(Debug, Clone)]
pub(crate) enum Step {
    Downloaded(u8),
    Note(String),
    /// A line that uv or the script printed.
    Output(String),
    Ended(Result<Report, String>),
}

/// What a build needs.
#[derive(Debug, Clone)]
pub(crate) struct CoverJob {
    pub(crate) tools: Job,
    pub(crate) book: Book,
    /// The project has no folder for the cover yet.
    pub(crate) is_new: bool,
}

/// Installs what is missing, and builds the cover. If the stream ends early, the build
/// stops.
pub(crate) fn run(job: CoverJob, client: Result<Client, String>) -> impl Stream<Item = Step> {
    let (sender, steps) = mpsc::unbounded();
    let work = stream::once(async move {
        let result = work(job, client, &sender).await;
        if let Err(error) = &result {
            tracing::warn!(%error, "The cover was not built");
        }
        let _ = sender.unbounded_send(Step::Ended(result));
    });
    stream::select(steps, work.filter_map(async |()| None))
}

async fn work(
    job: CoverJob,
    client: Result<Client, String>,
    sender: &UnboundedSender<Step>,
) -> Result<Report, String> {
    let tell = |step: Step| {
        let _ = sender.unbounded_send(step);
    };
    let CoverJob {
        tools,
        book,
        is_new,
    } = job;
    let uv = if let Some(program) = tools.uv.program() {
        program
    } else {
        let client = client?;
        let mut last = None;
        let installation = tools.uv.install(&client, |progress| {
            let percent = percent(progress);
            if last != Some(percent) {
                last = Some(percent);
                tell(Step::Downloaded(percent));
            }
        });
        installation.await.map_err(|error| error.to_string())?
    };
    let runner = Runner {
        uv,
        folder: tools.package,
        engine: tools.engine,
        launcher: tools.launcher,
        packages: tools.packages,
        downloader: None,
    };
    let print = |line: &str| tell(Step::Output(format!("{line}\n")));
    let note = |note: &str| {
        print(note);
        tell(Step::Note(note.to_owned()));
    };
    let fault = |error: TestError| match error {
        // The window shows the last line, and the logs have all lines.
        TestError::Stopped(words) => words.lines().last().unwrap_or_default().to_owned(),
        error => error.to_string(),
    };
    if is_new {
        runner
            .set_up_cover(&tools.root, note)
            .await
            .map_err(fault)?;
    }
    runner
        .cover(&tools.root, &book, note, print)
        .await
        .map_err(fault)
}

#[derive(Debug, Default)]
enum Look {
    #[default]
    Idle,
    Running(Option<String>),
    Failed(String),
    Built(Report),
}

/// The part of the Publish page about the cover.
#[derive(Debug)]
pub(crate) struct CoverPanel {
    runs: u64,
    work: Option<Handle>,
    look: Look,
    /// The build that waits for the answer about the trust. `true` is a new cover.
    asks: Option<bool>,
    state: State,
}

impl Default for CoverPanel {
    fn default() -> Self {
        Self {
            runs: 0,
            work: None,
            look: Look::Idle,
            asks: None,
            state: State::Missing,
        }
    }
}

impl CoverPanel {
    pub(crate) fn has_cover(&self) -> bool {
        self.state != State::Missing
    }

    pub(crate) fn is_running(&self) -> bool {
        matches!(self.look, Look::Running(_))
    }

    /// The project closes. Its build stops, and its result does not stay for the next project.
    pub(crate) fn close_project(&mut self) {
        *self = Self {
            runs: self.runs + 1,
            ..Self::default()
        };
    }

    /// Takes the state that a look at the files found. A look during a build is too early: a
    /// new cover has no script before its first build writes it.
    pub(crate) fn set_state(&mut self, state: State) {
        if self.is_running() {
            return;
        }
        if state == State::Missing {
            *self = Self {
                runs: self.runs,
                ..Self::default()
            };
        }
        self.state = state;
    }

    pub(crate) fn ask(&mut self, is_new: bool) {
        self.asks = Some(is_new);
    }

    pub(crate) fn take_ask(&mut self) -> Option<bool> {
        self.asks.take()
    }

    pub(crate) fn start(&mut self) -> u64 {
        self.runs += 1;
        self.asks = None;
        self.look = Look::Running(None);
        if self.state == State::Missing {
            self.state = State::NotBuilt;
        }
        self.runs
    }

    pub(crate) fn follow(&mut self, work: Handle) {
        self.work = Some(work.abort_on_drop());
    }

    pub(crate) fn stop(&mut self) {
        if let Some(work) = self.work.take() {
            work.abort();
        }
        self.asks = None;
        if self.is_running() {
            self.look = Look::Idle;
        }
    }

    /// Whether this run is the newest one, and not at its end.
    pub(crate) fn runs(&self, run: u64) -> bool {
        run == self.runs && self.is_running()
    }

    /// Takes a step of the build. Returns `true` at its end.
    pub(crate) fn step(&mut self, run: u64, step: Step, localizer: &Localizer) -> bool {
        if !self.runs(run) {
            return false;
        }
        match step {
            Step::Downloaded(percent) => {
                let mut args = FluentArgs::new();
                args.set("percent", percent);
                self.look = Look::Running(Some(localizer.format("tests-loading", &args)));
            }
            Step::Note(words) => self.look = Look::Running(Some(words)),
            Step::Output(_) => {}
            Step::Ended(result) => {
                self.work = None;
                self.look = match result {
                    Ok(report) => Look::Built(report),
                    Err(words) => Look::Failed(words),
                };
                return true;
            }
        }
        false
    }

    /// Why the last build stopped.
    #[cfg(all(test, unix))]
    pub(crate) fn failure(&self) -> Option<&str> {
        match &self.look {
            Look::Failed(words) => Some(words),
            Look::Idle | Look::Running(_) | Look::Built(_) => None,
        }
    }

    /// The count of the things that a person must look at before the cover goes out.
    pub(crate) fn open_count(&self) -> usize {
        let found = match &self.look {
            Look::Built(report) => report.problems.len(),
            Look::Failed(_) => 1,
            Look::Idle | Look::Running(_) => 0,
        };
        let of_record = match &self.state {
            State::Missing | State::Recorded => 0,
            State::NotBuilt | State::NotRecorded => 1,
            State::Changed(_) if self.is_fresh() => 1,
            State::Changed(changes) => changes.len(),
        };
        found + of_record
    }

    /// Whether the files are new: a build of this session wrote them after the last record.
    /// A build for a different count of pages changes the files.
    fn is_fresh(&self) -> bool {
        let State::Changed(changes) = &self.state else {
            return false;
        };
        let has_new_files = changes
            .iter()
            .any(|change| matches!(change, Change::File(_)));
        matches!(self.look, Look::Built(_)) && has_new_files
    }

    /// A cover for a different count of pages or a different page size needs a build first.
    pub(crate) fn can_record(&self) -> bool {
        match &self.state {
            State::NotRecorded => true,
            State::Changed(changes) => {
                self.is_fresh()
                    || changes
                        .iter()
                        .all(|change| matches!(change, Change::File(_)))
            }
            State::Missing | State::NotBuilt | State::Recorded => false,
        }
    }

    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        if !self.has_cover() {
            return None;
        }
        let edit = small_button(localizer.text("publish-edit"), style::secondary);
        let build = if self.is_running() {
            small_button(localizer.text("python-cover-stop"), style::secondary)
                .on_press(Message::Stop)
        } else {
            small_button(localizer.text("python-cover-build"), style::primary)
                .on_press_maybe(self.asks.is_none().then_some(Message::Build))
        };
        let script = text(SCRIPT)
            .font(font::MONO)
            .size(font_size::SMALL)
            .style(style::muted);
        let section = Section::new(localizer.text("python-cover-title"))
            .control(edit.on_press(Message::Edit))
            .control(container(build).id(BUILD))
            .push(script)
            .push_maybe(self.question(localizer))
            .push_maybe(self.result(localizer))
            .push_maybe(self.record(localizer));
        Some(section.into())
    }

    fn question<'a>(&self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        self.asks?;
        let run = small_button(localizer.text("python-cover-run"), style::primary);
        let cancel = small_button(localizer.text("cover-cancel"), style::secondary);
        let buttons = row![
            cancel.on_press(Message::Trust(false)),
            run.on_press(Message::Trust(true)),
        ];
        let words = status(Tone::Warning, localizer.text("python-cover-trust"));
        Some(with_buttons(words, buttons.spacing(gap::S).into()))
    }

    fn result<'a>(&'a self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        match &self.look {
            Look::Idle => None,
            Look::Running(words) => {
                let words = words
                    .clone()
                    .unwrap_or_else(|| localizer.text("python-cover-building"));
                Some(with_symbol(Icon::LoaderCircle, Tone::Neutral, words))
            }
            Look::Failed(words) => {
                let mut args = FluentArgs::new();
                args.set("words", words.clone());
                let failed = status(Tone::Danger, localizer.format("python-cover-failed", &args));
                let output = small_button(localizer.text("tests-output"), style::secondary);
                Some(with_buttons(
                    failed,
                    output.on_press(Message::ShowOutput).into(),
                ))
            }
            Look::Built(report) => {
                let mut args = FluentArgs::new();
                args.set("folder", OUT);
                let done = status(Tone::Success, localizer.format("python-cover-built", &args));
                let problems = report
                    .problems
                    .iter()
                    .map(|problem| problem_line(problem.clone(), false));
                let lines = column![with_buttons(done, file_buttons(localizer))]
                    .extend(problems)
                    .spacing(gap::XS);
                Some(lines.into())
            }
        }
    }

    fn record<'a>(&self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        if self.is_running() {
            return None;
        }
        let lines: Vec<Element<'a, Message>> = match &self.state {
            State::NotBuilt if matches!(self.look, Look::Idle) => {
                vec![note(localizer.text("python-cover-not-built")).into()]
            }
            State::Missing | State::NotBuilt => return None,
            State::NotRecorded => vec![note(localizer.text("python-cover-not-recorded")).into()],
            State::Changed(_) if self.is_fresh() => {
                vec![note(localizer.text("python-cover-not-recorded")).into()]
            }
            State::Recorded => vec![note(localizer.text("python-cover-recorded")).into()],
            State::Changed(changes) => changes
                .iter()
                .map(|change| status(Tone::Warning, change_text(change, localizer)))
                .collect(),
        };
        let lines = column(lines).spacing(gap::XS);
        if !self.can_record() {
            return Some(lines.into());
        }
        let record = small_button(localizer.text("python-cover-record"), style::secondary);
        Some(with_buttons(
            lines.into(),
            record.on_press(Message::Record).into(),
        ))
    }
}

fn file_buttons<'a>(localizer: &Localizer) -> Element<'a, Message> {
    let open = small_button(localizer.text("publish-open"), style::secondary);
    let show = small_button(localizer.text("publish-show"), style::secondary);
    row![
        open.on_press(Message::Open),
        show.on_press(Message::ShowInFolder)
    ]
    .spacing(gap::S)
    .align_y(Vertical::Center)
    .into()
}

fn change_text(change: &Change, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    match change {
        Change::Pages { recorded, now } => {
            args.set("recorded", *recorded);
            args.set("now", *now);
            localizer.format("python-cover-pages", &args)
        }
        Change::Trim => localizer.text("python-cover-trim"),
        Change::File(file) => {
            args.set("file", file.clone());
            localizer.format("python-cover-file", &args)
        }
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    fn shows(panel: &CoverPanel, words: &str) -> bool {
        let localizer = Localizer::english();
        let view = panel.view(&localizer);
        view.is_some_and(|view| simulator(view).find(words).is_ok())
    }

    #[test]
    fn every_text_of_the_cover_exists_in_both_languages() {
        for localizer in [Localizer::english(), Localizer::spanish()] {
            for id in TEXT_IDS {
                assert_ne!(localizer.text(id), id, "{id} has no text");
            }
        }
    }

    fn built(problems: &[&str]) -> CoverPanel {
        let mut panel = CoverPanel::default();
        let run = panel.start();
        let report = Report {
            problems: problems.iter().map(|words| (*words).to_owned()).collect(),
            ..Report::default()
        };
        assert!(panel.step(run, Step::Ended(Ok(report)), &Localizer::english()));
        panel
    }

    #[test]
    fn a_project_without_a_cover_script_has_no_part_on_the_page() {
        let panel = CoverPanel::default();

        assert!(panel.view(&Localizer::english()).is_none());
        assert_eq!(panel.open_count(), 0);
    }

    #[test]
    fn a_built_cover_shows_its_problems_and_waits_for_a_record() {
        let mut panel = built(&["Most ink is 320 %, more than 300 %."]);
        panel.set_state(State::NotRecorded);

        assert!(shows(&panel, "Most ink is 320 %, more than 300 %."));
        assert!(shows(&panel, "Record"));
        assert_eq!(panel.open_count(), 2);
    }

    #[test]
    fn more_pages_in_the_book_are_a_warning_until_the_next_record() {
        let mut panel = CoverPanel::default();
        let pages = Change::Pages {
            recorded: 212,
            now: 240,
        };
        panel.set_state(State::Changed(vec![pages]));

        let expected = "Pages in the record: 212. Pages of the book: 240. Build the cover again.";
        assert!(shows(&panel, expected));
        assert!(!shows(&panel, "Record"));
        panel.set_state(State::Recorded);
        assert_eq!(panel.open_count(), 0);
        assert!(!shows(&panel, "Record"));
    }

    #[test]
    fn a_new_build_for_more_pages_can_be_recorded() {
        let mut panel = built(&[]);
        let pages = Change::Pages {
            recorded: 212,
            now: 240,
        };
        panel.set_state(State::Changed(vec![
            pages,
            Change::File("cover.pdf".to_owned()),
        ]));

        assert!(shows(&panel, "Record"));
        assert!(!shows(&panel, "cover.pdf is not the recorded file."));
        assert_eq!(panel.open_count(), 1);
    }

    #[test]
    fn a_cover_that_was_built_before_the_book_grew_cannot_be_recorded() {
        let mut panel = built(&[]);
        let pages = Change::Pages {
            recorded: 144,
            now: 172,
        };
        panel.set_state(State::Changed(vec![pages]));

        let expected = "Pages in the record: 144. Pages of the book: 172. Build the cover again.";
        assert!(shows(&panel, expected));
        assert!(!shows(&panel, "Record"));
    }

    #[test]
    fn a_file_that_changed_after_the_record_can_be_recorded() {
        let mut panel = CoverPanel::default();
        panel.set_state(State::Changed(vec![Change::File("cover.pdf".to_owned())]));

        assert!(shows(&panel, "cover.pdf is not the recorded file."));
        assert!(shows(&panel, "Record"));
    }

    #[test]
    fn a_look_at_the_files_during_a_build_does_not_stop_it() {
        let localizer = Localizer::english();
        let mut panel = CoverPanel::default();
        let run = panel.start();

        panel.set_state(State::Missing);

        assert!(panel.is_running());
        assert!(panel.step(run, Step::Ended(Ok(Report::default())), &localizer));
        assert!(shows(&panel, "Presswork wrote the cover in cover/out."));
    }

    #[test]
    fn a_step_of_an_old_build_changes_nothing() {
        let localizer = Localizer::english();
        let mut panel = CoverPanel::default();
        let old = panel.start();
        panel.stop();
        let new = panel.start();

        assert!(!panel.step(old, Step::Ended(Err("old".to_owned())), &localizer));
        assert!(panel.is_running());
        assert!(panel.step(new, Step::Ended(Err("new".to_owned())), &localizer));
        assert!(shows(&panel, "The script stopped: new"));
    }

    #[test]
    fn the_script_runs_only_after_the_answer_about_the_trust() {
        let mut panel = CoverPanel::default();
        panel.set_state(State::NotBuilt);
        panel.ask(false);

        assert!(shows(&panel, "Run the script"));
        assert_eq!(panel.take_ask(), Some(false));
        assert!(!shows(&panel, "Run the script"));
    }

    #[test]
    fn a_closed_project_takes_the_result_of_its_cover_with_it() {
        let mut panel = built(&["The title is outside the safe area."]);
        panel.set_state(State::NotBuilt);
        assert!(shows(&panel, "The title is outside the safe area."));

        panel.close_project();

        assert!(!panel.has_cover());
        assert!(!shows(&panel, "The title is outside the safe area."));
    }

    #[test]
    fn a_closed_project_stops_the_build_of_its_cover() {
        let mut panel = CoverPanel::default();
        let run = panel.start();

        panel.close_project();

        assert!(!panel.is_running());
        let ended = Step::Ended(Ok(Report::default()));
        assert!(!panel.step(run, ended, &Localizer::english()));
        assert!(!panel.has_cover());
    }
}
