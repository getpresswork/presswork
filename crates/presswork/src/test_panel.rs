use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::channel::mpsc::{self, UnboundedSender};
use futures::{StreamExt as _, stream};
use iced::alignment::Vertical;
use iced::futures::Stream;
use iced::task::Handle;
use iced::widget::{Button, button, column, container, row, rule};
use iced::{Element, Fill, Task, padding};
use presswork_python::{Event, Example, MeasuredPage, Outcome, Runner, Test, TestError};
use presswork_toolchain::{Client, Uv};
use presswork_typst::Downloader;
use presswork_ui::context_menu::context_menu;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{checkbox, scrollable, small_button, text};
use presswork_ui::{font_size, size, space as gap};

use crate::files::display_path;
use crate::finding;
use crate::i18n::{FluentArgs, Localizer};
use crate::line_values::LineValues;
use crate::measured_page::MeasuredView;
use crate::right_click;
use crate::tool_header;
use crate::toolchain_panel::percent;

/// The argument that makes Presswork typeset the documents of the tests.
pub(crate) const ENGINE_ARGUMENT: &str = "--python-engine";
/// The argument that makes Presswork start a program in the sandbox.
pub(crate) const SANDBOX_ARGUMENT: &str = "--python-sandbox";
pub(crate) const RUN: &str = "tests-run-button";
const LIST: &str = "tests-list";
const OUTPUT: &str = "tests-output-button";
const ADD: &str = "tests-add-button";
const WAITING_ROWS: usize = 4;
/// The pictures of the pages stay in memory until the next run.
const MOST_PAGES: usize = 100;
/// How many steps can wait for the window before they come together.
const MOST_STEPS: usize = 1_000;
const MEGABYTE: u64 = 1_000_000;
/// The usual size of the downloads of Python and pytest.
const PYTHON_BYTES: u64 = 35 * MEGABYTE;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 37] = [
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
    "tests-running-one",
    "tests-line",
    "tests-other-line",
    "tests-moved",
    "tests-stopped",
    "tests-output",
    "tests-open",
    "text-menu-copy",
    "tests-loading",
    "tests-passed",
    "tests-failed",
    "tests-none",
    "tests-save",
    "tests-error",
    "tests-before-export",
    "tests-setting-error",
    "tests-no-program",
    "tests-export-waits",
    "tests-export-stopped",
    "tests-export-error",
    "tests-show",
    "tests-export-anyway",
    "tests-page",
    "tests-show-page",
    "tests-add",
    "tests-add-words",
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
    /// Shows what the tests printed, at the part about this test.
    ShowOutput(Option<usize>),
    /// Shows the page that a test measured.
    ShowPage(usize),
    ClosePage,
    /// Opens or closes the list of examples.
    Examples,
    Add(usize),
    Copy(usize),
    BeforeExport(bool),
    ExportAnyway,
    Step(u64, Step),
}

#[derive(Debug, Clone)]
pub(crate) enum Step {
    Downloaded(u8),
    Note(String),
    /// Complete lines that uv, pytest, or a test printed.
    Output(String),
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
    let steps = steps
        .ready_chunks(MOST_STEPS)
        .flat_map(|steps| stream::iter(joined(steps)));
    stream::select(steps, work.filter_map(async |()| None))
}

/// Tests can print thousands of lines each second. Thus the lines that wait for the
/// window come together.
fn joined(steps: Vec<Step>) -> Vec<Step> {
    let mut joined: Vec<Step> = Vec::new();
    for step in steps {
        match (joined.last_mut(), step) {
            (Some(Step::Output(last)), Step::Output(next)) => last.push_str(&next),
            (_, step) => joined.push(step),
        }
    }
    joined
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
    let print = |line: &str| tell(Step::Output(format!("{line}\n")));
    let note = |note: &str| {
        print(note);
        tell(Step::Note(note.to_owned()));
    };
    let fault = |error: TestError| {
        // The last words of a program are already in the output.
        if !matches!(error, TestError::Stopped(_)) {
            print(&error.to_string());
        }
        error.to_string()
    };
    let mut saves = matches!(job.wish, Wish::Save(_));
    if job.wish == Wish::SetUp {
        let written = runner.set_up(&job.root, note).await.map_err(fault)?;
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
        .run(&job.root, &tests, saves, note, print, event)
        .await
        .map_err(fault)
}

#[derive(Debug)]
enum Look {
    Waiting,
    Running,
    Passed,
    Skipped,
    Failed(Failure),
}

#[derive(Debug)]
struct Failure {
    message: String,
    /// The message in one line, or the words about the measurement.
    reason: String,
    /// What the author of the test wrote about the assertion.
    note: Option<String>,
    is_explained: bool,
    page: Option<Box<MeasuredPage>>,
    line: Option<usize>,
    differs: bool,
}

#[derive(Debug)]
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

/// Why the tests did not run to their end.
#[derive(Debug)]
struct Problem {
    /// The message in one line.
    reason: String,
    /// Whether some tests ran.
    is_late: bool,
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
    /// The number of runs before this project opened.
    earlier_runs: u64,
    rows: Vec<Row>,
    page: Option<MeasuredView>,
    /// What the lines of the test files measured.
    pub(crate) values: LineValues,
    /// The examples in the list, while it is open.
    examples: Vec<Example>,
    has_result: bool,
    problem: Option<Problem>,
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
            earlier_runs: self.runs,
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

    /// Shows the page that this test measured. Gives the task that scrolls to the mark.
    pub(crate) fn show_page<M: Send + 'static>(&mut self, index: usize) -> Option<Task<M>> {
        let Look::Failed(failure) = &self.rows.get(index)?.look else {
            return None;
        };
        let page = MeasuredView::new(failure.page.as_deref()?, failure.reason.clone());
        let task = page.go_to_mark();
        self.page = Some(page);
        Some(task)
    }

    pub(crate) fn toggle_examples(&mut self, examples: Vec<Example>) {
        self.examples = if self.examples.is_empty() {
            examples
        } else {
            Vec::new()
        };
    }

    /// Closes the list and gives the example that the author selected.
    pub(crate) fn take_example(&mut self, index: usize) -> Option<Example> {
        std::mem::take(&mut self.examples).into_iter().nth(index)
    }

    pub(crate) fn close_page(&mut self) {
        self.page = None;
    }

    pub(crate) fn page(&self) -> Option<&MeasuredView> {
        self.page.as_ref()
    }

    pub(crate) fn is_running(&self) -> bool {
        self.running.is_some()
    }

    /// The number of the run. Steps of an earlier run do not count.
    pub(crate) fn start(&mut self, wish: &Wish) -> u64 {
        self.runs += 1;
        self.problem = None;
        self.page = None;
        self.examples.clear();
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
        self.rows.retain(Row::has_result);
        self.asks = None;
    }

    /// Whether this run is not at its end.
    pub(crate) fn runs(&self, run: u64) -> bool {
        self.running
            .as_ref()
            .is_some_and(|running| running.run == run)
    }

    /// Gives the end of the run, if this step is the last one.
    pub(crate) fn step(&mut self, run: u64, step: Step, localizer: &Localizer) -> Option<End> {
        let running = self.running.as_mut().filter(|running| running.run == run)?;
        match step {
            Step::Downloaded(percent) => running.words = Words::Downloaded(percent),
            Step::Note(note) => running.words = Words::Note(note),
            Step::Output(_) => {}
            Step::Written => self.ready = true,
            Step::Event(event) => self.event(event, localizer),
            Step::Ended(result) => return Some(self.end(result, localizer)),
        }
        None
    }

    fn event(&mut self, event: Event, localizer: &Localizer) {
        let Some(running) = &mut self.running else {
            return;
        };
        running.words = Words::Tests;
        match event {
            Event::Collected { tests } if !running.is_part => {
                let broken = std::mem::take(&mut self.rows)
                    .into_iter()
                    .filter(|row| matches!(row.look, Look::Failed(_)));
                self.rows = broken.chain(tests.into_iter().map(Row::new)).collect();
            }
            Event::Collected { .. } | Event::End { .. } => {}
            Event::Started { id } => {
                if let Some(row) = self.rows.iter_mut().find(|row| row.id == id) {
                    row.look = Look::Running;
                }
            }
            Event::Problem {
                id,
                message,
                file,
                line,
            } => {
                let message = with_place(&message, &id, file.as_deref(), line, localizer);
                let file = file.unwrap_or_else(|| PathBuf::from(&id));
                let look = Look::failed(message, line, false, localizer);
                self.rows.retain(Row::has_result);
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
                finding,
                page,
                values,
                ..
            } => {
                let pages = self.rows.iter().filter(|row| row.has_page()).count();
                let Some(row) = self.rows.iter_mut().find(|row| row.id == id) else {
                    return;
                };
                self.values.add(&row.file, values);
                row.look = match outcome {
                    Outcome::Passed => Look::Passed,
                    Outcome::Skipped => Look::Skipped,
                    Outcome::Failed => Look::failed(message, line, differs, localizer),
                };
                if let (Look::Failed(failure), Some(finding)) = (&mut row.look, finding) {
                    failure.explain(finding::in_words(&finding, localizer));
                    failure.page = page.filter(|_| pages < MOST_PAGES);
                }
            }
        }
    }

    fn end(&mut self, result: Result<(), String>, localizer: &Localizer) -> End {
        self.running = None;
        if let Err(problem) = result {
            // The test that ran at that time is the most probable cause.
            let running = self
                .rows
                .iter_mut()
                .find(|row| matches!(row.look, Look::Running));
            if let Some(row) = running {
                row.look = Look::failed(String::new(), None, false, localizer);
            }
            self.rows.retain(Row::has_result);
            self.problem = Some(Problem {
                reason: cause(&problem),
                is_late: !self.rows.is_empty(),
            });
            return End::Broken;
        }
        self.rows.retain(Row::has_result);
        self.has_result = true;
        if self.failed() == 0 {
            End::Passed
        } else {
            End::Failed
        }
    }

    pub(crate) fn failed(&self) -> usize {
        let is_failed = |row: &&Row| matches!(row.look, Look::Failed(_));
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
            Look::Failed(failure) => failure.line,
            _ => None,
        };
        Some((&row.file, failed.unwrap_or(row.line)))
    }

    pub(crate) fn message(&self, index: usize) -> Option<String> {
        match &self.rows.get(index)?.look {
            Look::Failed(failure) => Some(failure.message.clone()),
            _ => None,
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
        let has_output = self.runs > self.earlier_runs;
        let output = has_output.then(|| {
            let words = localizer.text("tests-output");
            tool_header::action(Icon::ScrollText, words, Message::ShowOutput(None), OUTPUT)
        });
        let action = action.map(|(symbol, words, message)| {
            tool_header::action(symbol, localizer.text(words), message, RUN)
        });
        let add = (has_tests && !self.is_running() && !self.is_asking()).then(|| {
            let words = localizer.text("tests-add");
            tool_header::action(Icon::Plus, words, Message::Examples, ADD)
        });
        let header = tool_header::inset(tool_header::view(
            localizer,
            "tests",
            localizer.text("tests-title"),
            output.into_iter().chain(add).chain(action).collect(),
            Message::Toggle,
        ));
        let body = if let Some(question) = self.question(localizer) {
            tool_header::inset(question)
        } else if !self.examples.is_empty() {
            self.example_list(localizer)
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
        .style(style::panel)
        .into()
    }

    fn example_list<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let words = text(localizer.text("tests-add-words"))
            .size(font_size::SMALL)
            .style(style::muted);
        let rows = self.examples.iter().enumerate().map(|(index, example)| {
            button(text(localizer.text(&example_id(example))))
                .width(Fill)
                .padding([gap::XS, gap::S])
                .style(style::list_item(false))
                .on_press(Message::Add(index))
                .into()
        });
        let rows = scrollable(column(rows).spacing(gap::XXS)).height(Fill);
        column![tool_header::inset(words), rows]
            .spacing(gap::S)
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
    fn error<'a>(&'a self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        let problem = self.problem.as_ref()?;
        let id = if problem.is_late {
            "tests-stopped"
        } else {
            "tests-error"
        };
        let words = text(localizer.text(id))
            .size(font_size::SMALL)
            .style(style::tone(Tone::Danger))
            .width(Fill);
        let reason = reason(&problem.reason, None).width(Fill);
        Some(column![words, reason].spacing(gap::XXS).into())
    }

    /// The name of the test that runs now, and its number.
    fn running_test(&self, localizer: &Localizer) -> Option<String> {
        let is_running = |row: &Row| matches!(row.look, Look::Running);
        let index = self.rows.iter().position(is_running)?;
        let mut args = FluentArgs::new();
        args.set("number", index + 1);
        args.set("count", self.count());
        args.set("name", name(&self.rows[index].id));
        Some(localizer.format("tests-running-one", &args))
    }

    fn summary<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        args.set("count", self.count());
        args.set("failed", self.failed());
        let words = match &self.running {
            Some(Running {
                words: Words::Tests,
                ..
            }) => self
                .running_test(localizer)
                .unwrap_or_else(|| localizer.text("tests-running")),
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
            Look::Running => (Icon::LoaderCircle, Tone::Accent),
            Look::Passed => (Icon::Check, Tone::Success),
            Look::Skipped => (Icon::Minus, Tone::Neutral),
            Look::Failed(_) => (Icon::X, Tone::Danger),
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
            .style(style::list_item(matches!(row.look, Look::Running)))
            .on_press(Message::Open(index));
        let open = right_click::entry(
            localizer,
            Icon::FileText,
            "tests-open",
            Message::Open(index),
        );
        let Look::Failed(failure) = &row.look else {
            return context_menu(entry, &row.id, move || vec![open.clone()]).into();
        };
        let copy = right_click::entry(
            localizer,
            Icon::Copy,
            "text-menu-copy",
            Message::Copy(index),
        );
        let output = right_click::entry(
            localizer,
            Icon::ScrollText,
            "tests-output",
            Message::ShowOutput(Some(index)),
        );
        let page = failure.page.is_some().then(|| {
            let show = Message::ShowPage(index);
            right_click::entry(localizer, Icon::ScanSearch, "tests-show-page", show)
        });
        let entries = move || {
            let first = std::iter::once(open.clone()).chain(page.clone());
            first.chain([output.clone(), copy.clone()]).collect()
        };
        let reason = (!failure.reason.is_empty()).then(|| {
            let start = gap::S + size::ICON_SMALL + gap::S;
            let padding = padding::vertical(gap::XXS).left(start).right(gap::S);
            failure.view(index).padding(padding)
        });
        let can_save = failure.differs && !self.is_running();
        let save = failure.differs.then(|| {
            let button = small_button(localizer.text("tests-save"), style::secondary)
                .on_press_maybe(can_save.then_some(Message::Save(index)));
            container(button).padding(padding::left(gap::S + size::ICON_SMALL + gap::S))
        });
        context_menu(column![entry].push(reason).push(save), &row.id, entries)
            .without_mark()
            .into()
    }
}

/// The text of an example in the list.
pub(crate) fn example_id(example: &Example) -> String {
    let name = example.name.trim_start_matches("test_");
    format!("test-example-{}", name.replace('_', "-"))
}

impl Failure {
    fn explain(&mut self, words: String) {
        // Pytest starts its own words with the assertion.
        let first = self.message.lines().next().unwrap_or_default();
        self.note = (!first.starts_with("assert ")).then(|| first.to_owned());
        self.reason = words;
        self.is_explained = true;
    }

    /// The words about a measurement are complete. A click shows the measured page, or the
    /// output of the tests if there is no page.
    fn view(&self, index: usize) -> Button<'_, Message> {
        if !self.is_explained {
            return reason(&self.reason, Some(index));
        }
        let note = self
            .note
            .as_deref()
            .map(|note| line(note).size(font_size::SMALL));
        let words = text(&self.reason)
            .size(font_size::SMALL)
            .style(style::muted);
        let click = if self.page.is_some() {
            Message::ShowPage(index)
        } else {
            Message::ShowOutput(Some(index))
        };
        button(column![].push(note).push(words).spacing(gap::XXS))
            .width(Fill)
            .style(style::list_item(false))
            .on_press(click)
    }
}

/// One line about a failure. A click shows the output of the tests, which has all of it.
fn reason(words: &str, index: Option<usize>) -> Button<'_, Message> {
    let words = line(words).size(font_size::SMALL).style(style::muted);
    button(words)
        .width(Fill)
        .style(style::list_item(false))
        .on_press(Message::ShowOutput(index))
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

    fn has_page(&self) -> bool {
        matches!(&self.look, Look::Failed(failure) if failure.page.is_some())
    }

    fn has_result(&self) -> bool {
        !matches!(self.look, Look::Waiting | Look::Running)
    }
}

impl Look {
    fn failed(message: String, line: Option<usize>, differs: bool, localizer: &Localizer) -> Self {
        Self::Failed(Failure {
            reason: in_one_line(&message, differs, localizer),
            note: None,
            is_explained: false,
            page: None,
            message,
            line,
            differs,
        })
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

/// The reason why Python cannot read a file, with the line. The error can be in a file
/// that the test file uses.
fn with_place(
    message: &str,
    id: &str,
    file: Option<&Path>,
    line: Option<usize>,
    localizer: &Localizer,
) -> String {
    let Some(line) = line else {
        return message.to_owned();
    };
    let mut args = FluentArgs::new();
    args.set("line", line);
    args.set("message", message.to_owned());
    match file.filter(|file| *file != Path::new(id)) {
        Some(file) => {
            args.set("file", display_path(file));
            localizer.format("tests-other-line", &args)
        }
        None => localizer.format("tests-line", &args),
    }
}

/// Changed measurements have a sentence in the first line, and then one line for each.
fn in_one_line(message: &str, differs: bool, localizer: &Localizer) -> String {
    let mut lines = message.lines().filter(|line| !line.trim().is_empty());
    let first = lines.next().unwrap_or_default();
    let changes: Vec<&str> = lines.collect();
    match changes[..] {
        [change] if differs => change.to_owned(),
        [_, ..] if differs => {
            let mut args = FluentArgs::new();
            args.set("count", changes.len());
            localizer.format("tests-moved", &args)
        }
        _ => first.to_owned(),
    }
}

/// The line that shows most about the end of a program: the error of uv, or the last
/// line of Python.
fn cause(problem: &str) -> String {
    let mut lines = problem.lines().filter(|line| !line.trim().is_empty());
    let error = lines.clone().find(|line| line.starts_with("error"));
    error.or(lines.next_back()).unwrap_or_default().to_owned()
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
    use iced_test::selector::id;
    use iced_test::simulator;
    use presswork_python::{Finding, Mark, Relation, Unit, Value};

    use super::*;
    use crate::testing::{right_click, waits};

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
            finding: None,
            page: None,
            values: Vec::new(),
        })
    }

    const PAGES: &str = "tests/test_book.py::test_the_pages_stay";
    const SIZES: &str = "tests/test_book.py::test_sizes[a4-wide]";
    const CHANGED: &str = "These measurements changed:\nheadings, Ink: 7 -> 8";

    /// A panel after a run with one test that passed and one that failed.
    fn panel(message: &str, differs: bool) -> TestPanel {
        let mut panel = TestPanel::default();
        panel.set_ready(true);
        let run = panel.start(&Wish::All);
        let tests = vec![test(PAGES, 4), test(SIZES, 9)];
        step(&mut panel, run, Step::Event(Event::Collected { tests }));
        step(&mut panel, run, finished(PAGES, "", false));
        step(&mut panel, run, finished(SIZES, message, differs));
        assert_eq!(
            step(&mut panel, run, Step::Ended(Ok(()))),
            Some(End::Failed)
        );
        panel
    }

    fn finding() -> Finding {
        Finding {
            measure: "left".to_owned(),
            value: Value::Number(28.9),
            source: "line.left".to_owned(),
            unit: Some(Unit::Mm),
            digits: 1,
            words: Some("Black ink".to_owned()),
            page: Some("12".to_owned()),
            other: None,
            relation: Some(Relation::More),
            wanted: Some(Value::Number(60.0)),
        }
    }

    fn measured_page() -> MeasuredPage {
        MeasuredPage {
            width: 420.0,
            height: 595.0,
            marks: vec![Mark {
                left: 82.0,
                top: 70.0,
                right: 200.0,
                bottom: 80.0,
            }],
            picture: Vec::new(),
        }
    }

    /// A panel after a run with one test that measured a line at the wrong place.
    fn explained(message: &str, page: Option<MeasuredPage>) -> TestPanel {
        let mut panel = TestPanel::default();
        panel.set_ready(true);
        let run = panel.start(&Wish::All);
        let tests = vec![test(PAGES, 4)];
        step(&mut panel, run, Step::Event(Event::Collected { tests }));
        let Step::Event(Event::Finished {
            id,
            outcome,
            seconds,
            line,
            differs,
            ..
        }) = finished(PAGES, message, false)
        else {
            unreachable!()
        };
        let event = Event::Finished {
            id,
            outcome,
            seconds,
            message: message.to_owned(),
            line,
            differs,
            finding: Some(Box::new(finding())),
            page: page.map(Box::new),
            values: Vec::new(),
        };
        step(&mut panel, run, Step::Event(event));
        panel
    }

    const MEASURED: &str = "“Black ink” on page 12 starts 28.9\u{a0}mm from the left edge of \
                            the page. The test wants more than 60.0\u{a0}mm.";

    fn step(panel: &mut TestPanel, run: u64, step: Step) -> Option<End> {
        panel.step(run, step, &Localizer::english())
    }

    fn started(id: &str) -> Step {
        Step::Event(Event::Started { id: id.to_owned() })
    }

    /// The line below a failed test.
    fn reason_of(panel: &TestPanel, index: usize) -> &str {
        match &panel.rows[index].look {
            Look::Failed(failure) => &failure.reason,
            look => panic!("{look:?}"),
        }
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
    fn the_examples_are_in_a_list_in_place_of_the_results() {
        let folder = tempfile::tempdir().unwrap();
        let mut panel = panel("assert 3 == 2", false);
        panel.toggle_examples(presswork_python::examples(folder.path()));

        assert!(!shows(&panel, "1 of 2 tests failed."));
        let messages = click(&panel, "A chapter starts on a right-hand page");
        assert!(matches!(messages[..], [Message::Add(0)]));

        let example = panel.take_example(0).unwrap();
        assert_eq!(example.name, "test_the_chapter_starts_on_a_right_hand_page");
        assert!(shows(&panel, "1 of 2 tests failed."));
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
    fn a_failed_measurement_has_plain_words_and_opens_its_page() {
        let mut panel = explained("assert 81.9 > 170.1", Some(measured_page()));

        assert!(!shows(&panel, "assert 81.9 > 170.1"));
        let messages = click(&panel, MEASURED);
        assert!(matches!(messages[..], [Message::ShowPage(0)]));

        assert!(panel.show_page::<()>(0).is_some());
        assert!(panel.page().is_some());
        panel.start(&Wish::All);
        assert!(panel.page().is_none());
    }

    #[test]
    fn a_failed_measurement_without_a_page_opens_the_output() {
        let mut panel = explained("assert 81.9 > 170.1", None);

        let messages = click(&panel, MEASURED);

        assert!(matches!(messages[..], [Message::ShowOutput(Some(0))]));
        assert!(panel.show_page::<()>(0).is_none());
    }

    #[test]
    fn the_words_of_the_author_stay_above_the_measurement() {
        let panel = explained("Quotations need an indent\nassert 81.9 > 170.1", None);

        assert!(shows(&panel, "Quotations need an indent"));
        assert!(shows(&panel, MEASURED));
    }

    #[test]
    fn the_menu_of_a_failed_test_has_the_page_only_if_there_is_one() {
        let label = "Show the measured page";
        let has_entry = |page| {
            let panel = explained("assert 81.9 > 170.1", page);
            let view = panel.view(&Localizer::english(), None, false);
            let mut ui = simulator(view);
            right_click(&mut ui, "The pages stay");
            ui.find(label).is_ok()
        };

        assert!(has_entry(Some(measured_page())));
        assert!(!has_entry(None));
    }

    #[test]
    fn only_a_changed_measurement_can_become_the_correct_one() {
        let panel = panel(CHANGED, true);

        let messages = click(&panel, "Save the new measurements");

        assert!(matches!(messages[..], [Message::Save(1)]));
    }

    #[test]
    fn one_test_that_runs_again_keeps_the_other_results() {
        let mut panel = panel(CHANGED, true);

        let run = panel.start(&Wish::Save(SIZES.to_owned()));
        let tests = vec![test(SIZES, 9)];
        step(&mut panel, run, Step::Event(Event::Collected { tests }));
        assert_eq!(panel.count(), 2);
        step(&mut panel, run, finished(SIZES, "", false));

        assert_eq!(
            step(&mut panel, run, Step::Ended(Ok(()))),
            Some(End::Passed)
        );
        assert!(shows(&panel, "2 tests passed."));
    }

    #[test]
    fn a_long_message_is_one_line_that_opens_the_output() {
        let panel = panel("assert 3 == 2\nwhere 3 = pages", false);

        assert_eq!(reason_of(&panel, 1), "assert 3 == 2");
        assert!(matches!(
            click(&panel, "assert 3 == 2")[..],
            [Message::ShowOutput(Some(1))]
        ));
        assert_eq!(
            panel.message(1).as_deref(),
            Some("assert 3 == 2\nwhere 3 = pages")
        );
        assert_eq!(panel.message(0), None);
    }

    #[test]
    fn a_changed_measurement_shows_its_values_and_more_show_their_number() {
        assert_eq!(reason_of(&panel(CHANGED, true), 1), "headings, Ink: 7 -> 8");

        let two = format!("{CHANGED}\nheadings, Paper: 9 -> 8");
        assert_eq!(reason_of(&panel(&two, true), 1), "2 measurements changed");

        let new = "headings has no saved measurement.";
        assert_eq!(reason_of(&panel(new, true), 1), new);
    }

    #[test]
    fn the_output_opens_after_the_first_run() {
        let output = |panel: &TestPanel| {
            let mut ui = simulator(panel.view(&Localizer::english(), None, false));
            ui.click(id(OUTPUT))
                .map_or_else(|_| Vec::new(), |_| ui.into_messages().collect())
        };
        let mut new = TestPanel::default();
        new.set_ready(true);
        assert!(output(&new).is_empty());

        let messages = output(&panel(CHANGED, true));

        assert!(matches!(messages[..], [Message::ShowOutput(None)]));
    }

    #[test]
    fn lines_that_wait_for_the_window_come_together() {
        let line = |words: &str| Step::Output(words.to_owned());

        let steps = joined(vec![line("a\n"), line("b\n"), Step::Written, line("c\n")]);

        assert!(matches!(
            &steps[..],
            [Step::Output(first), Step::Written, Step::Output(last)]
                if first == "a\nb\n" && last == "c\n"
        ));
    }

    #[test]
    fn the_steps_of_an_earlier_run_change_nothing() {
        let mut panel = TestPanel::default();
        let old = panel.start(&Wish::All);
        panel.stop();
        panel.start(&Wish::All);

        assert_eq!(step(&mut panel, old, Step::Ended(Ok(()))), None);

        assert!(panel.is_running());
        assert!(waits(panel.view(&Localizer::english(), None, false)));
    }

    #[test]
    fn the_test_that_runs_shows_its_name_and_its_number() {
        let mut panel = TestPanel::default();
        let run = panel.start(&Wish::All);
        let tests = vec![test(PAGES, 4), test(SIZES, 9)];
        step(&mut panel, run, Step::Event(Event::Collected { tests }));
        step(&mut panel, run, started(PAGES));
        assert!(shows(&panel, "1 of 2: The pages stay"));

        step(&mut panel, run, finished(PAGES, "", false));
        step(&mut panel, run, started(SIZES));

        assert!(shows(&panel, "2 of 2: Sizes (a4-wide)"));
    }

    fn after_problem(file: Option<&str>, line: Option<usize>) -> TestPanel {
        let mut panel = TestPanel::default();
        let run = panel.start(&Wish::All);
        let problem = Event::Problem {
            id: "tests/test_book.py".to_owned(),
            message: "invalid syntax".to_owned(),
            file: file.map(PathBuf::from),
            line,
        };
        step(&mut panel, run, Step::Event(problem));
        let tests = vec![test(PAGES, 4)];
        step(&mut panel, run, Step::Event(Event::Collected { tests }));
        let end = step(&mut panel, run, Step::Ended(Ok(())));
        assert_eq!((end, panel.count()), (Some(End::Failed), 1));
        panel
    }

    #[test]
    fn a_test_file_with_an_error_shows_the_line_and_opens_there() {
        let panel = after_problem(Some("tests/test_book.py"), Some(9));

        assert_eq!(reason_of(&panel, 0), "Line 9: invalid syntax");
        let file = Path::new("tests/test_book.py");
        assert_eq!(panel.place(0), Some((file, 9)));
    }

    #[test]
    fn an_error_in_a_file_that_the_tests_use_names_that_file() {
        let panel = after_problem(Some("tests/measures.py"), Some(3));

        assert_eq!(
            reason_of(&panel, 0),
            "tests/measures.py, line 3: invalid syntax"
        );
        let file = Path::new("tests/measures.py");
        assert_eq!(panel.place(0), Some((file, 3)));
    }

    #[test]
    fn an_error_without_a_line_shows_only_its_message() {
        let panel = after_problem(None, None);

        assert_eq!(reason_of(&panel, 0), "invalid syntax");
    }

    #[test]
    fn a_right_click_on_a_failed_test_offers_a_copy() {
        let panel = panel("assert 3 == 2", false);
        let view = panel.view(&Localizer::english(), None, false);
        let mut ui = simulator(view);

        right_click(&mut ui, "Sizes (a4-wide)");
        ui.click("Copy").unwrap();

        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(matches!(messages[..], [Message::Copy(1)]));
    }

    #[test]
    fn the_test_that_ran_at_a_sudden_end_is_a_failed_test() {
        let mut panel = TestPanel::default();
        let run = panel.start(&Wish::All);
        let tests = vec![test(PAGES, 4), test(SIZES, 9)];
        step(&mut panel, run, Step::Event(Event::Collected { tests }));
        step(&mut panel, run, started(PAGES));

        let end = step(&mut panel, run, Step::Ended(Err("Killed".to_owned())));

        assert_eq!((end, panel.count()), (Some(End::Broken), 1));
        assert!(shows(&panel, "The tests stopped before their end."));
        assert_eq!(reason_of(&panel, 0), "");
        assert!(shows(&panel, "Killed"));
    }

    #[test]
    fn a_run_that_stops_early_tells_why() {
        let mut panel = TestPanel::default();
        let run = panel.start(&Wish::SetUp);
        assert_eq!(step(&mut panel, run, Step::Downloaded(40)), None);
        assert!(shows(&panel, "Download of uv: 40%"));
        step(
            &mut panel,
            run,
            Step::Note("Installed 5 packages".to_owned()),
        );
        assert!(shows(&panel, "Installed 5 packages"));

        let words = "Resolved 5 packages\nerror: no network\n  Caused by: a timeout";
        let end = step(&mut panel, run, Step::Ended(Err(words.to_owned())));

        assert_eq!(end, Some(End::Broken));
        assert!(shows(&panel, "The tests did not run."));
        assert!(matches!(
            click(&panel, "error: no network")[..],
            [Message::ShowOutput(None)]
        ));
    }
}
