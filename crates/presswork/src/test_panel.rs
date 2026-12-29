use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::channel::mpsc::{self, UnboundedSender};
use futures::{StreamExt as _, stream};
use iced::alignment::Vertical;
use iced::futures::Stream;
use iced::task::Handle;
use iced::widget::{button, column, container, row, rule};
use iced::{Element, Fill, padding};
use presswork_python::{Event, Outcome, Runner, Test};
use presswork_toolchain::{Client, Uv};
use presswork_typst::Downloader;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{checkbox, scrollable, small_button, text};
use presswork_ui::{font, font_size, size, space as gap};

use crate::files::display_path;
use crate::i18n::{FluentArgs, Localizer};
use crate::tool_header;
use crate::toolchain_panel::percent;

/// The argument that makes Presswork typeset the documents of the tests.
pub(crate) const ENGINE_ARGUMENT: &str = "--python-engine";
/// The argument that makes Presswork start a program in the sandbox.
pub(crate) const SANDBOX_ARGUMENT: &str = "--python-sandbox";
pub(crate) const RUN: &str = "tests-run-button";
const LIST: &str = "tests-list";
const WAITING_ROWS: usize = 4;
const MESSAGE_LINES: usize = 12;
const MEGABYTE: u64 = 1_000_000;
/// The usual size of the downloads of Python and pytest.
const PYTHON_BYTES: u64 = 35 * MEGABYTE;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 26] = [
    "tests-needs-project",
    "tests-wait",
    "tests-title",
    "menu-tests",
    "tests-empty",
    "tests-set-up",
    "tests-size",
    "tests-trust",
    "tests-run",
    "tests-stop",
    "tests-running",
    "tests-loading",
    "tests-passed",
    "tests-failed",
    "tests-none",
    "tests-save",
    "tests-more",
    "tests-error",
    "tests-before-export",
    "tests-setting-error",
    "tests-no-program",
    "tests-export-waits",
    "tests-export-stopped",
    "tests-export-error",
    "tests-show",
    "tests-export-anyway",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Toggle,
    Show,
    SetUp,
    Run,
    Stop,
    /// The answer to the question whether the person trusts the project.
    Trust(bool),
    Open(usize),
    /// Saves the new measurements of a test as the correct ones.
    Save(usize),
    Unfold(usize),
    BeforeExport(bool),
    ExportAnyway,
    Step(u64, Step),
}

#[derive(Debug, Clone)]
pub(crate) enum Step {
    Downloaded(u8),
    Note(String),
    /// The files of the tests are there.
    Written,
    Event(Event),
    Ended(Result<(), String>),
}

/// What the person wants from the tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Wish {
    SetUp,
    All,
    /// Run one test again, and save its measurements.
    Save(String),
}

#[derive(Debug, Clone)]
pub(crate) struct Job {
    pub(crate) uv: Uv,
    pub(crate) package: PathBuf,
    pub(crate) engine: Vec<String>,
    pub(crate) launcher: Vec<String>,
    pub(crate) packages: Vec<PathBuf>,
    pub(crate) downloader: Option<Arc<dyn Downloader>>,
    pub(crate) root: PathBuf,
    pub(crate) wish: Wish,
}

/// Installs what is missing, and runs the tests. If the stream ends early, the tests
/// stop.
pub(crate) fn run(job: Job, client: Result<Client, String>) -> impl Stream<Item = Step> {
    let (sender, steps) = mpsc::unbounded();
    let work = stream::once(async move {
        let result = work(job, client, &sender).await;
        if let Err(error) = &result {
            tracing::warn!(%error, "The Python tests did not run");
        }
        let _ = sender.unbounded_send(Step::Ended(result));
    });
    stream::select(steps, work.filter_map(async |()| None))
}

async fn work(
    job: Job,
    client: Result<Client, String>,
    sender: &UnboundedSender<Step>,
) -> Result<(), String> {
    let tell = |step: Step| {
        let _ = sender.unbounded_send(step);
    };
    let uv = if let Some(program) = job.uv.program() {
        program
    } else {
        let client = client?;
        let mut last = None;
        let installation = job.uv.install(&client, |progress| {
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
        folder: job.package,
        engine: job.engine,
        launcher: job.launcher,
        packages: job.packages,
        downloader: job.downloader,
    };
    let note = |note: &str| tell(Step::Note(note.to_owned()));
    let mut saves = matches!(job.wish, Wish::Save(_));
    if job.wish == Wish::SetUp {
        let written = runner
            .set_up(&job.root, note)
            .await
            .map_err(|error| error.to_string())?;
        // The first run saves the measurements that later runs compare with. The
        // measurements of tests that were there stay.
        saves = written.iter().any(|path| path.starts_with("tests"));
        tell(Step::Written);
    }
    let tests = match job.wish {
        Wish::Save(id) => vec![id],
        Wish::SetUp | Wish::All => Vec::new(),
    };
    let event = |event| tell(Step::Event(event));
    runner
        .run(&job.root, &tests, saves, note, event)
        .await
        .map_err(|error| error.to_string())
}

#[derive(Debug, Clone, PartialEq)]
enum Look {
    Waiting,
    Passed,
    Skipped,
    Failed {
        message: String,
        line: Option<usize>,
        differs: bool,
        is_unfolded: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct Row {
    id: String,
    file: PathBuf,
    line: usize,
    look: Look,
}

#[derive(Debug)]
struct Running {
    run: u64,
    /// Whether only one test runs again.
    is_part: bool,
    words: Words,
    work: Option<Handle>,
}

#[derive(Debug, Clone, PartialEq)]
enum Words {
    Tests,
    Downloaded(u8),
    Note(String),
}

/// The end of a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    Passed,
    Failed,
    /// The tests did not run to their end.
    Broken,
}

#[derive(Debug, Default)]
pub(crate) struct TestPanel {
    open: bool,
    /// Whether the project has tests.
    ready: bool,
    asks: Option<Wish>,
    running: Option<Running>,
    runs: u64,
    rows: Vec<Row>,
    has_result: bool,
    problem: Option<String>,
    /// The program for the sandbox and for the pages. Without a value, it is Presswork.
    pub(crate) program: Option<PathBuf>,
}

impl TestPanel {
    pub(crate) fn program(&self) -> Option<PathBuf> {
        self.program
            .clone()
            .or_else(|| std::env::current_exe().ok())
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub(crate) fn show(&mut self) {
        self.open = true;
    }

    pub(crate) fn is_ready(&self) -> bool {
        self.ready
    }

    pub(crate) fn set_ready(&mut self, ready: bool) {
        self.ready = ready;
    }

    /// Forgets the tests of the project, and stops them.
    pub(crate) fn close_project(&mut self) {
        *self = Self {
            open: self.open,
            runs: self.runs,
            program: self.program.take(),
            ..Self::default()
        };
    }

    pub(crate) fn ask(&mut self, wish: Wish) {
        self.asks = Some(wish);
    }

    pub(crate) fn is_asking(&self) -> bool {
        self.asks.is_some()
    }

    pub(crate) fn take_wish(&mut self) -> Option<Wish> {
        self.asks.take()
    }

    pub(crate) fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// The number of the run. Steps of an earlier run do not count.
    pub(crate) fn start(&mut self, wish: &Wish) -> u64 {
        self.runs += 1;
        self.problem = None;
        self.asks = None;
        let one = match wish {
            Wish::Save(id) => Some(id),
            Wish::SetUp | Wish::All => None,
        };
        for row in &mut self.rows {
            if one.is_none_or(|id| *id == row.id) {
                row.look = Look::Waiting;
            }
        }
        self.running = Some(Running {
            run: self.runs,
            is_part: one.is_some(),
            words: Words::Tests,
            work: None,
        });
        self.runs
    }

    pub(crate) fn follow(&mut self, work: Handle) {
        if let Some(running) = &mut self.running {
            running.work = Some(work.abort_on_drop());
        }
    }

    pub(crate) fn stop(&mut self) {
        if let Some(work) = self.running.take().and_then(|running| running.work) {
            work.abort();
        }
        self.rows.retain(|row| row.look != Look::Waiting);
        self.asks = None;
    }

    /// Gives the end of the run, if this step is the last one.
    pub(crate) fn step(&mut self, run: u64, step: Step) -> Option<End> {
        let running = self.running.as_mut().filter(|running| running.run == run)?;
        match step {
            Step::Downloaded(percent) => running.words = Words::Downloaded(percent),
            Step::Note(note) => running.words = Words::Note(note),
            Step::Written => self.ready = true,
            Step::Event(event) => self.event(event),
            Step::Ended(result) => return Some(self.end(result)),
        }
        None
    }

    fn event(&mut self, event: Event) {
        let Some(running) = &mut self.running else {
            return;
        };
        running.words = Words::Tests;
        match event {
            Event::Collected { tests } if !running.is_part => {
                let broken = std::mem::take(&mut self.rows)
                    .into_iter()
                    .filter(|row| matches!(row.look, Look::Failed { .. }));
                self.rows = broken.chain(tests.into_iter().map(Row::new)).collect();
            }
            Event::Collected { .. } | Event::End { .. } => {}
            Event::Problem { id, message } => {
                let file = PathBuf::from(&id);
                let look = Look::failed(message, None, false);
                self.rows.retain(|row| row.look != Look::Waiting);
                self.rows.push(Row {
                    id,
                    file,
                    line: 1,
                    look,
                });
            }
            Event::Finished {
                id,
                outcome,
                message,
                line,
                differs,
                ..
            } => {
                let Some(row) = self.rows.iter_mut().find(|row| row.id == id) else {
                    return;
                };
                row.look = match outcome {
                    Outcome::Passed => Look::Passed,
                    Outcome::Skipped => Look::Skipped,
                    Outcome::Failed => Look::failed(message, line, differs),
                };
            }
        }
    }

    fn end(&mut self, result: Result<(), String>) -> End {
        self.running = None;
        self.rows.retain(|row| row.look != Look::Waiting);
        if let Err(problem) = result {
            self.problem = Some(problem);
            return End::Broken;
        }
        self.has_result = true;
        if self.failed() == 0 {
            End::Passed
        } else {
            End::Failed
        }
    }

    pub(crate) fn failed(&self) -> usize {
        let is_failed = |row: &&Row| matches!(row.look, Look::Failed { .. });
        self.rows.iter().filter(is_failed).count()
    }

    pub(crate) fn count(&self) -> usize {
        self.rows.len()
    }

    pub(crate) fn id(&self, index: usize) -> Option<&str> {
        self.rows.get(index).map(|row| row.id.as_str())
    }

    /// The file of a test, and the line that failed or its first line.
    pub(crate) fn place(&self, index: usize) -> Option<(&Path, usize)> {
        let row = self.rows.get(index)?;
        let failed = match &row.look {
            Look::Failed { line, .. } => *line,
            _ => None,
        };
        Some((&row.file, failed.unwrap_or(row.line)))
    }

    pub(crate) fn unfold(&mut self, index: usize) {
        if let Some(Row {
            look: Look::Failed { is_unfolded, .. },
            ..
        }) = self.rows.get_mut(index)
        {
            *is_unfolded = true;
        }
    }

    pub(crate) fn question<'a>(&self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        self.asks.as_ref()?;
        let buttons = row![
            small_button(localizer.text("tests-run"), style::primary)
                .on_press(Message::Trust(true)),
            small_button(localizer.text("confirm-cancel"), style::secondary)
                .on_press(Message::Trust(false)),
        ]
        .spacing(gap::S);
        let words = text(localizer.text("tests-trust")).size(font_size::SMALL);
        Some(column![words, buttons].spacing(gap::S).into())
    }

    /// `missing` is the size of uv if it is not on this computer.
    pub(crate) fn view<'a>(
        &'a self,
        localizer: &Localizer,
        missing: Option<u64>,
        before_export: bool,
    ) -> Element<'a, Message> {
        let has_tests = self.ready || self.is_running() || !self.rows.is_empty();
        let action = if self.is_running() {
            Some((Icon::CircleStop, "tests-stop", Message::Stop))
        } else if has_tests && !self.is_asking() {
            Some((Icon::Play, "tests-run", Message::Run))
        } else {
            None
        };
        let actions = action.map(|(symbol, words, message)| {
            tool_header::action(symbol, localizer.text(words), message, RUN)
        });
        let header = tool_header::inset(tool_header::view(
            localizer,
            "tests",
            localizer.text("tests-title"),
            actions.into_iter().collect(),
            Message::Toggle,
        ));
        let body = if let Some(question) = self.question(localizer) {
            tool_header::inset(question)
        } else if has_tests {
            self.results(localizer)
        } else {
            tool_header::inset(
                column![]
                    .push(self.error(localizer))
                    .push(set_up(localizer, missing))
                    .spacing(gap::M),
            )
        };
        let setting = has_tests.then(|| {
            let choice = checkbox(before_export)
                .label(localizer.text("tests-before-export"))
                .text_size(font_size::SMALL)
                .width(Fill)
                .on_toggle(Message::BeforeExport);
            column![
                rule::horizontal(1).style(style::hairline),
                tool_header::inset(choice)
            ]
            .spacing(gap::S)
        });
        container(
            column![header, container(body).height(Fill)]
                .push(setting)
                .spacing(gap::S),
        )
        .padding(tool_header::AROUND_LISTS)
        .width(Fill)
        .height(Fill)
        .style(style::page)
        .into()
    }

    fn results<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        if !self.is_running() && !self.has_result && self.problem.is_none() {
            let start = small_button(localizer.text("tests-run"), style::primary);
            return tool_header::inset(start.on_press(Message::Run));
        }
        let summary = self
            .error(localizer)
            .unwrap_or_else(|| self.summary(localizer));
        let content = column![tool_header::inset(summary)].spacing(gap::S);
        if self.rows.is_empty() && self.is_running() {
            let waiting = skeleton(WAITING_ROWS).padding([gap::XS, gap::S]).view();
            return content.push(waiting).into();
        }
        let has_files = self
            .rows
            .windows(2)
            .any(|pair| pair[0].file != pair[1].file);
        let mut rows = column![].spacing(gap::XXS);
        let mut file = None;
        for (index, row) in self.rows.iter().enumerate() {
            if has_files && file != Some(&row.file) {
                file = Some(&row.file);
                let name = text(display_path(&row.file))
                    .size(font_size::SMALL)
                    .style(style::muted);
                rows = rows.push(container(name).padding([gap::XS, gap::S]));
            }
            rows = rows.push(self.row(index, row, localizer));
        }
        content.push(scrollable(rows).id(LIST).height(Fill)).into()
    }

    /// Why the tests did not run.
    fn error<'a>(&self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        let problem = self.problem.as_ref()?;
        let words = text(localizer.text("tests-error"))
            .size(font_size::SMALL)
            .style(style::tone(Tone::Danger));
        Some(
            column![words, message_text(problem)]
                .spacing(gap::XS)
                .into(),
        )
    }

    fn summary<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        args.set("count", self.count());
        args.set("failed", self.failed());
        let words = match &self.running {
            Some(running) => running.words.in_words(localizer),
            None if self.rows.is_empty() => localizer.text("tests-none"),
            None if self.failed() > 0 => localizer.format("tests-failed", &args),
            None => localizer.format("tests-passed", &args),
        };
        // One line, so the rows stay in their place.
        line(words)
            .size(font_size::SMALL)
            .style(style::muted)
            .into()
    }

    fn row<'a>(
        &'a self,
        index: usize,
        row: &'a Row,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let (symbol, look) = match row.look {
            Look::Waiting => (Icon::Circle, Tone::Neutral),
            Look::Passed => (Icon::Check, Tone::Success),
            Look::Skipped => (Icon::Minus, Tone::Neutral),
            Look::Failed { .. } => (Icon::X, Tone::Danger),
        };
        let name = row![
            icon(symbol).size(size::ICON_SMALL).style(style::tone(look)),
            text(name(&row.id)).width(Fill),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let entry = button(name)
            .width(Fill)
            .padding([gap::XS, gap::S])
            .style(style::list_item(false))
            .on_press(Message::Open(index));
        let Look::Failed {
            message,
            differs,
            is_unfolded,
            ..
        } = &row.look
        else {
            return entry.into();
        };
        let count = message.lines().count();
        let is_long = count > MESSAGE_LINES && !is_unfolded;
        let shown = if is_long {
            let lines: Vec<&str> = message.lines().take(MESSAGE_LINES).collect();
            message_text(&lines.join("\n"))
        } else {
            message_text(message)
        };
        let mut args = FluentArgs::new();
        args.set("count", count.saturating_sub(MESSAGE_LINES));
        let more = is_long.then(|| {
            small_button(localizer.format("tests-more", &args), style::link)
                .on_press(Message::Unfold(index))
        });
        let can_save = *differs && !self.is_running();
        let save = differs.then(|| {
            small_button(localizer.text("tests-save"), style::secondary)
                .on_press_maybe(can_save.then_some(Message::Save(index)))
        });
        let below = column![shown].push(more).push(save).spacing(gap::XS);
        let inset = padding::left(gap::S + size::ICON_SMALL + gap::S)
            .right(gap::S)
            .bottom(gap::S);
        column![entry, container(below).padding(inset)].into()
    }
}

impl Row {
    fn new(test: Test) -> Self {
        Self {
            id: test.id,
            file: test.file,
            line: test.line,
            look: Look::Waiting,
        }
    }
}

impl Look {
    fn failed(message: String, line: Option<usize>, differs: bool) -> Self {
        Self::Failed {
            message,
            line,
            differs,
            is_unfolded: false,
        }
    }
}

impl Words {
    fn in_words(&self, localizer: &Localizer) -> String {
        match self {
            Self::Tests => localizer.text("tests-running"),
            Self::Downloaded(percent) => {
                let mut args = FluentArgs::new();
                args.set("percent", *percent);
                localizer.format("tests-loading", &args)
            }
            Self::Note(note) => note.clone(),
        }
    }
}

fn set_up<'a>(localizer: &Localizer, missing: Option<u64>) -> Element<'a, Message> {
    let small = |words: String| text(words).size(font_size::SMALL).style(style::muted);
    let start = small_button(localizer.text("tests-set-up"), style::primary);
    let size = missing.filter(|bytes| *bytes > 0).map(|bytes| {
        let mut args = FluentArgs::new();
        args.set("size", (bytes + PYTHON_BYTES).div_ceil(MEGABYTE));
        small(localizer.format("tests-size", &args))
    });
    column![
        small(localizer.text("tests-empty")),
        start.on_press(Message::SetUp)
    ]
    .push(size)
    .spacing(gap::S)
    .into()
}

fn message_text<'a>(message: &str) -> Element<'a, Message> {
    text(message.to_owned())
        .font(font::MONO)
        .size(font_size::SMALL)
        .wrapping(iced::widget::text::Wrapping::WordOrGlyph)
        .into()
}

/// The name of a test in words, for example "The headings stay on their pages" for
/// `tests/test_book.py::test_the_headings_stay_on_their_pages`.
fn name(id: &str) -> String {
    let (id, values) = id
        .split_once('[')
        .map_or((id, None), |(id, values)| (id, values.strip_suffix(']')));
    let Some((_, function)) = id.rsplit_once("::") else {
        return id.to_owned();
    };
    let words = function
        .strip_prefix("test_")
        .unwrap_or(function)
        .replace('_', " ");
    let mut letters = words.chars();
    let words: String = letters
        .next()
        .into_iter()
        .flat_map(char::to_uppercase)
        .chain(letters)
        .collect();
    match values {
        Some(values) => format!("{words} ({values})"),
        None => words,
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;
    use crate::testing::waits;

    fn test(id: &str, line: usize) -> Test {
        Test {
            id: id.to_owned(),
            file: PathBuf::from(id.split("::").next().unwrap_or_default()),
            line,
        }
    }

    fn finished(id: &str, message: &str, differs: bool) -> Step {
        Step::Event(Event::Finished {
            id: id.to_owned(),
            outcome: if message.is_empty() {
                Outcome::Passed
            } else {
                Outcome::Failed
            },
            seconds: 0.1,
            message: message.to_owned(),
            line: (!message.is_empty()).then_some(12),
            differs,
        })
    }

    const PAGES: &str = "tests/test_book.py::test_the_pages_stay";
    const SIZES: &str = "tests/test_book.py::test_sizes[a4-wide]";

    /// A panel after a run with one test that passed and one that failed.
    fn panel(message: &str, differs: bool) -> TestPanel {
        let mut panel = TestPanel::default();
        panel.set_ready(true);
        let run = panel.start(&Wish::All);
        let tests = vec![test(PAGES, 4), test(SIZES, 9)];
        panel.step(run, Step::Event(Event::Collected { tests }));
        panel.step(run, finished(PAGES, "", false));
        panel.step(run, finished(SIZES, message, differs));
        assert_eq!(panel.step(run, Step::Ended(Ok(()))), Some(End::Failed));
        panel
    }

    fn shows(panel: &TestPanel, words: &str) -> bool {
        let view = panel.view(&Localizer::english(), Some(24_000_000), false);
        simulator(view).find(words).is_ok()
    }

    fn click(panel: &TestPanel, words: &str) -> Vec<Message> {
        let mut ui = simulator(panel.view(&Localizer::english(), None, false));
        ui.click(words).unwrap();
        ui.into_messages().collect()
    }

    #[test]
    fn each_text_of_the_tests_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_project_without_tests_offers_the_setup_with_its_size() {
        let panel = TestPanel::default();

        assert!(shows(
            &panel,
            "The setup downloads uv, Python, and pytest: 59 MB."
        ));
        let messages = click(&panel, "Set up the tests");
        assert!(matches!(messages[..], [Message::SetUp]));
    }

    #[test]
    fn a_failed_test_shows_its_message_and_opens_at_the_line_that_failed() {
        let panel = panel("assert 3 == 2", false);

        assert!(shows(&panel, "1 of 2 tests failed."));
        assert!(shows(&panel, "assert 3 == 2"));
        assert!(!shows(&panel, "Save the new measurements"));
        assert!(matches!(
            click(&panel, "Sizes (a4-wide)")[..],
            [Message::Open(1)]
        ));
        let file = Path::new("tests/test_book.py");
        assert_eq!(panel.place(0), Some((file, 4)));
        assert_eq!(panel.place(1), Some((file, 12)));
    }

    #[test]
    fn only_a_changed_measurement_can_become_the_correct_one() {
        let panel = panel("MOVED\nheadings, Ink: 7 -> 8", true);

        let messages = click(&panel, "Save the new measurements");

        assert!(matches!(messages[..], [Message::Save(1)]));
    }

    #[test]
    fn one_test_that_runs_again_keeps_the_other_results() {
        let mut panel = panel("MOVED", true);

        let run = panel.start(&Wish::Save(SIZES.to_owned()));
        let tests = vec![test(SIZES, 9)];
        panel.step(run, Step::Event(Event::Collected { tests }));
        assert_eq!(panel.count(), 2);
        panel.step(run, finished(SIZES, "", false));

        assert_eq!(panel.step(run, Step::Ended(Ok(()))), Some(End::Passed));
        assert!(shows(&panel, "2 tests passed."));
    }

    #[test]
    fn a_long_message_shows_its_first_lines_until_a_click() {
        let lines: Vec<String> = (1..=20).map(|line| format!("line {line}")).collect();
        let mut panel = panel(&lines.join("\n"), false);
        assert!(!shows(&panel, &lines.join("\n")));

        assert!(matches!(
            click(&panel, "8 more lines")[..],
            [Message::Unfold(1)]
        ));
        panel.unfold(1);

        assert!(shows(&panel, &lines.join("\n")));
    }

    #[test]
    fn the_steps_of_an_earlier_run_change_nothing() {
        let mut panel = TestPanel::default();
        let old = panel.start(&Wish::All);
        panel.stop();
        panel.start(&Wish::All);

        assert_eq!(panel.step(old, Step::Ended(Ok(()))), None);

        assert!(panel.is_running());
        assert!(waits(panel.view(&Localizer::english(), None, false)));
    }

    #[test]
    fn a_test_file_with_an_error_shows_its_message() {
        let mut panel = TestPanel::default();
        let run = panel.start(&Wish::All);
        let problem = Event::Problem {
            id: "tests/test_book.py".to_owned(),
            message: "SyntaxError: invalid syntax".to_owned(),
        };
        panel.step(run, Step::Event(problem));
        let tests = vec![test(PAGES, 4)];
        panel.step(run, Step::Event(Event::Collected { tests }));

        assert_eq!(panel.step(run, Step::Ended(Ok(()))), Some(End::Failed));
        assert_eq!(panel.count(), 1);
        assert!(shows(&panel, "SyntaxError: invalid syntax"));
    }

    #[test]
    fn a_run_that_stops_early_tells_why() {
        let mut panel = TestPanel::default();
        let run = panel.start(&Wish::SetUp);
        assert_eq!(panel.step(run, Step::Downloaded(40)), None);
        assert!(shows(&panel, "Download of uv: 40%"));
        panel.step(run, Step::Note("Installed 5 packages".to_owned()));
        assert!(shows(&panel, "Installed 5 packages"));

        let end = panel.step(run, Step::Ended(Err("no network".to_owned())));

        assert_eq!(end, Some(End::Broken));
        assert!(shows(&panel, "The tests did not run."));
        assert!(shows(&panel, "no network"));
    }
}
