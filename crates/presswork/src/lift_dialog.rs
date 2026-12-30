//! The dialog that reads a table from the picture of a page and shows it as Typst sets it.

use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::sync::Arc;

use iced::alignment::Vertical;
use iced::widget::{Id, column, container, image, operation, row, space, tooltip};
use iced::{Element, Fill, FillPortion, Task};
use presswork_api::{
    ClaudeAccess, LiftState, LiftedTable, PermissionState, TableContent, TableReader,
};
use presswork_i18n::numbers;
use presswork_lift::{Check, Form};
use presswork_typst::DocExample;
use presswork_ui::confirm::confirms;
use presswork_ui::control::WithKeys as _;
use presswork_ui::footer::with_footer;
use presswork_ui::icon::Icon;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{checkbox, dialog_button, scrollable, text, text_input};
use presswork_ui::{font, font_size, line_height, space as gap};
use uuid::Uuid;

use crate::chrome;
use crate::examples::{Examples, Rendered};
use crate::i18n::{FluentArgs, Localizer};
use crate::pdf_frame::Cutout;
use crate::server_dialog::{Problem, problem_text};

const WIDTH: f32 = 1040.0;
const LOCKED_WIDTH: f32 = 460.0;
const PANE_HEIGHT: f32 = 440.0;
const PLACE_WIDTH: f32 = 128.0;
/// The parts of the pane that the table and the list of the doubtful cells get.
const HINT_HEIGHT: f32 = 22.0;
const CELL_HEIGHT: f32 = 32.0;
const LARGEST_LIST: f32 = 184.0;
const MARGIN: f32 = 8.0;
const MOST_MISSING: usize = 12;
const BILLIONTHS_PER_CENT: i64 = 10_000_000;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 38] = [
    "lift-title",
    "lift-original",
    "lift-result",
    "lift-before",
    "lift-before-text",
    "lift-read",
    "lift-reads",
    "lift-again",
    "lift-again-cost",
    "lift-retry",
    "lift-insert",
    "lift-copy",
    "lift-close",
    "lift-lines",
    "lift-cite",
    "lift-cost",
    "lift-correct",
    "lift-no-words",
    "lift-doubts",
    "lift-place",
    "lift-caption",
    "lift-missing",
    "lift-cell-correct",
    "lift-no-preview",
    "lift-no-table",
    "lift-too-long",
    "lift-refused",
    "lift-over-limit",
    "lift-busy",
    "lift-account",
    "lift-failed",
    "lift-not-permitted",
    "lift-not-permitted-ask",
    "lift-asked",
    "lift-no-key",
    "lift-off",
    "lift-old-server",
    "lift-needs-server",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Access(Result<ClaudeAccess, Problem>),
    Reason(String),
    Ask,
    Asked(Result<PermissionState, Problem>),
    Read(TableReader),
    /// The answer to the request with this number.
    Answered(u64, Result<LiftedTable, Problem>),
    Cell(usize, usize, String),
    /// The person compared the cell with the original.
    Correct(usize, usize),
    Lines(bool),
    Cite(bool),
    Rendered(Rendered),
    Copy,
    Insert,
    Cancel,
}

/// The people and the project for which Claude reads the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) organization: Uuid,
    /// A person can have a permission for some days in one project.
    pub(crate) project: Option<Uuid>,
}

#[derive(Debug)]
struct Table {
    content: TableContent,
    /// Nothing if the page has no words for a check.
    check: Option<Check>,
    lifted: LiftedTable,
    preview: Option<u128>,
    no_preview: bool,
    /// The height of the list below the table. It stays, so that the table does not move while
    /// the person goes through the list.
    list_height: f32,
}

#[derive(Debug)]
enum Step {
    Before,
    Reads,
    Failed(Box<Failure>),
    Done(Box<Table>),
}

#[derive(Debug, Clone, PartialEq)]
enum Failure {
    Server(Problem),
    State(LiftedTable),
}

#[derive(Debug)]
pub(crate) struct LiftDialog {
    place: Place,
    cutout: Option<Arc<Cutout>>,
    /// Nothing until the server answers.
    access: Option<Result<ClaudeAccess, Problem>>,
    reason: String,
    asked: bool,
    ask_problem: Option<Problem>,
    step: Step,
    request: u64,
    lines: bool,
    cites: bool,
    examples: Examples,
    insert_problem: Option<&'static str>,
}

impl LiftDialog {
    pub(crate) fn new(
        place: Place,
        cutout: Option<Arc<Cutout>>,
        access: Option<Result<ClaudeAccess, Problem>>,
    ) -> Self {
        Self {
            place,
            cutout,
            access,
            reason: String::new(),
            asked: false,
            ask_problem: None,
            step: Step::Before,
            request: 0,
            lines: true,
            cites: true,
            examples: Examples::default(),
            insert_problem: None,
        }
    }

    pub(crate) fn place(&self) -> Place {
        self.place
    }

    pub(crate) fn reason(&self) -> &str {
        self.reason.trim()
    }

    pub(crate) fn picture(&self) -> Option<&Arc<Cutout>> {
        self.cutout.as_ref()
    }

    /// Starts a request, and gives its number.
    pub(crate) fn start(&mut self) -> u64 {
        self.request += 1;
        self.step = Step::Reads;
        self.insert_problem = None;
        self.request
    }

    pub(crate) fn set_insert_problem(&mut self, id: &'static str) {
        self.insert_problem = Some(id);
    }

    /// The table as Typst code for the book.
    pub(crate) fn code(&self) -> Option<String> {
        let Step::Done(table) = &self.step else {
            return None;
        };
        let citation = self.cutout.as_ref()?.citation.clone();
        let form = Form {
            lines: self.lines,
            citation: citation.filter(|_| self.cites),
            doubts: None,
        };
        Some(presswork_lift::code(&table.content, &form))
    }

    pub(crate) fn cites(&self) -> bool {
        self.cites && self.citation().is_some()
    }

    fn citation(&self) -> Option<&str> {
        self.cutout.as_ref()?.citation.as_deref()
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Access(access) => self.access = Some(access),
            Message::Reason(reason) => self.reason = reason,
            Message::Asked(Ok(state)) => {
                self.asked = state.requested;
                self.ask_problem = None;
            }
            Message::Asked(Err(problem)) => self.ask_problem = Some(problem),
            Message::Answered(request, answer) => {
                if request == self.request {
                    return self.answered(answer);
                }
            }
            Message::Cell(row, column, words) => {
                if let Step::Done(table) = &mut self.step
                    && let Some(cell) = table
                        .content
                        .rows
                        .get_mut(row)
                        .and_then(|cells| cells.get_mut(column))
                {
                    *cell = words;
                    return self.render();
                }
            }
            Message::Correct(row, column) => return self.correct(row, column),
            Message::Lines(lines) => {
                self.lines = lines;
                return self.render();
            }
            Message::Cite(cites) => self.cites = cites,
            Message::Rendered(rendered) => self.rendered(rendered),
            Message::Copy => {
                if let Some(code) = self.code() {
                    return iced::clipboard::write(code);
                }
            }
            Message::Ask | Message::Read(_) | Message::Insert | Message::Cancel => {}
        }
        Task::none()
    }

    fn answered(&mut self, answer: Result<LiftedTable, Problem>) -> Task<Message> {
        self.step = match answer {
            Err(problem) => Step::Failed(Box::new(Failure::Server(problem))),
            Ok(mut lifted) => match lifted.table.take() {
                Some(content) if lifted.state == LiftState::Done => {
                    let lines = self.cutout.as_ref().map(|cutout| cutout.lines.as_slice());
                    let lines = lines.filter(|lines| !lines.is_empty());
                    self.lines = !content.lines.is_empty();
                    let check = lines.map(|lines| presswork_lift::check(&content, lines));
                    Step::Done(Box::new(Table {
                        list_height: list_height(check.as_ref()),
                        check,
                        content,
                        lifted,
                        preview: None,
                        no_preview: false,
                    }))
                }
                _ => Step::Failed(Box::new(Failure::State(lifted))),
            },
        };
        self.render()
    }

    /// The next doubtful cell gets the cursor, so the keyboard is enough for all of them.
    fn correct(&mut self, row: usize, column: usize) -> Task<Message> {
        let Step::Done(table) = &mut self.step else {
            return Task::none();
        };
        let Some(check) = &mut table.check else {
            return Task::none();
        };
        check.cells.retain(|cell| *cell != (row, column));
        // The corrected text can be one of the missing words.
        if let Some(cutout) = &self.cutout {
            check.missing = presswork_lift::check(&table.content, &cutout.lines).missing;
        }
        let next = check
            .cells
            .iter()
            .find(|cell| **cell > (row, column))
            .or(check.cells.first())
            .copied();
        let focus = next.map_or_else(Task::none, |(row, column)| {
            operation::focus(cell_id(row, column))
        });
        Task::batch([self.render(), focus])
    }

    /// The table on paper as wide as the original, so that both have the same scale.
    fn example(&self) -> Option<DocExample> {
        let (Step::Done(table), Some(cutout)) = (&self.step, &self.cutout) else {
            return None;
        };
        let form = Form {
            lines: self.lines,
            citation: None,
            doubts: table.check.clone(),
        };
        let width = cutout.width + 2.0 * MARGIN;
        let source = format!(
            "#set page(width: {width}pt, height: auto, margin: {MARGIN}pt)\n\
             #set text(size: 9pt)\n{}",
            presswork_lift::code(&table.content, &form)
        );
        let mut hasher = DefaultHasher::new();
        source.hash(&mut hasher);
        Some(DocExample {
            id: hasher.finish().into(),
            source,
        })
    }

    fn render(&mut self) -> Task<Message> {
        let Some(example) = self.example() else {
            return Task::none();
        };
        if self.examples.pages(example.id).is_some()
            && let Step::Done(table) = &mut self.step
        {
            table.preview = Some(example.id);
            table.no_preview = false;
        }
        self.examples.render(&[example]).map(Message::Rendered)
    }

    fn rendered(&mut self, rendered: Rendered) {
        let id = rendered.id;
        let current = self.example();
        self.examples.rendered(rendered, current.as_slice());
        if current.is_none_or(|example| example.id != id) {
            return;
        }
        let has_pages = self.examples.pages(id).is_some();
        if let Step::Done(table) = &mut self.step {
            table.no_preview = !has_pages;
            if has_pages {
                table.preview = Some(id);
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn draw_now(&mut self) {
        if let Some(example) = self.example() {
            self.examples.render_now(std::slice::from_ref(&example));
            if let Step::Done(table) = &mut self.step {
                table.preview = Some(example.id);
            }
        }
    }

    fn is_locked(&self) -> bool {
        !matches!(
            self.access,
            None | Some(Ok(ClaudeAccess::Ready | ClaudeAccess::Unknown))
        )
    }

    pub(crate) fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let title = text(localizer.text("lift-title"))
            .font(font::UI_SEMIBOLD)
            .size(font_size::LARGE)
            .line_height(line_height::LARGE);
        let card = match &self.cutout {
            Some(cutout) if !self.is_locked() => {
                let panes = row![
                    pane(
                        localizer.text("lift-original"),
                        scrollable(image(cutout.picture.clone()).width(Fill)).into(),
                    ),
                    self.result(localizer),
                ]
                .spacing(gap::M)
                .height(PANE_HEIGHT);
                container(with_footer(
                    column![title, panes].spacing(gap::M),
                    self.footer(localizer),
                ))
                .max_width(WIDTH)
            }
            _ => container(with_footer(
                column![title, self.locked(localizer)].spacing(gap::M),
                row![
                    space::horizontal(),
                    dialog_button(localizer.text("lift-close"), style::secondary)
                        .on_press(Message::Cancel)
                        .with_keys(),
                ],
            ))
            .max_width(LOCKED_WIDTH),
        };
        presswork_ui::widget::dialog(card.padding(gap::L).style(style::popup))
    }

    fn locked<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let id = match &self.access {
            Some(Ok(ClaudeAccess::NoKey)) => "lift-no-key",
            Some(Ok(ClaudeAccess::Off)) => "lift-off",
            Some(Ok(ClaudeAccess::LimitReached)) => "lift-over-limit",
            Some(Err(Problem::Status(404))) => "lift-old-server",
            Some(Err(problem)) => {
                return small(problem_text(problem, localizer), Tone::Danger);
            }
            Some(Ok(ClaudeAccess::NotPermitted)) if self.asked => "lift-asked",
            Some(Ok(ClaudeAccess::NotPermitted)) if self.place.project.is_some() => {
                return self.ask(localizer);
            }
            Some(Ok(ClaudeAccess::NotPermitted)) => "lift-not-permitted",
            None | Some(Ok(ClaudeAccess::Ready | ClaudeAccess::Unknown)) => {
                return skeleton(2).view();
            }
        };
        text(localizer.text(id)).into()
    }

    fn ask<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let field = row![
            text_input(&localizer.text("price-reason"), &self.reason)
                .on_input(Message::Reason)
                .on_submit(Message::Ask)
                .padding([gap::XS, gap::S])
                .style(style::field),
            dialog_button(localizer.text("price-ask"), style::primary)
                .on_press(Message::Ask)
                .with_keys(),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        column![text(localizer.text("lift-not-permitted-ask")), field]
            .push(
                self.ask_problem
                    .as_ref()
                    .map(|problem| small(problem_text(problem, localizer), Tone::Danger)),
            )
            .spacing(gap::M)
            .into()
    }

    fn result(&self, localizer: &Localizer) -> Element<'_, Message> {
        let title = localizer.text("lift-result");
        let message = |words: String, tone: Tone| -> Element<'_, Message> {
            container(text(words).style(style::tone(tone)))
                .padding(gap::L)
                .center(Fill)
                .into()
        };
        match &self.step {
            Step::Before => {
                let id = match &self.cutout {
                    Some(cutout) if !cutout.text.is_empty() => "lift-before-text",
                    _ => "lift-before",
                };
                pane(title, message(localizer.text(id), Tone::Neutral))
            }
            Step::Reads => pane(
                localizer.text("lift-reads"),
                container(skeleton(9).view()).padding(gap::L).into(),
            ),
            Step::Failed(failure) => pane(
                title,
                message(failure_text(failure, localizer), Tone::Danger),
            ),
            Step::Done(table) => column![
                pane(title, self.preview(table, localizer)),
                container(doubts(table, localizer)).height(table.list_height),
            ]
            .spacing(gap::S)
            .width(FillPortion(1))
            .into(),
        }
    }

    fn preview<'a>(&'a self, table: &Table, localizer: &Localizer) -> Element<'a, Message> {
        if table.no_preview {
            return container(small(localizer.text("lift-no-preview"), Tone::Neutral))
                .center(Fill)
                .into();
        }
        let pages = table.preview.and_then(|id| self.examples.pages(id));
        match pages {
            Some(pages) => scrollable(column(
                pages
                    .iter()
                    .map(|page| image(page.handle.clone()).width(Fill).into()),
            ))
            .into(),
            None => container(skeleton(9).view()).padding(gap::L).into(),
        }
    }

    fn footer(&self, localizer: &Localizer) -> Element<'_, Message> {
        let button = |id: &str| dialog_button(localizer.text(id), style::secondary);
        let mut buttons = row![
            space::horizontal(),
            button("lift-close").on_press(Message::Cancel).with_keys()
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let quick = Message::Read(TableReader::Quick);
        match &self.step {
            Step::Before | Step::Reads => {
                let is_ready = matches!(self.step, Step::Before) && self.access.is_some();
                buttons = buttons.push(
                    dialog_button(localizer.text("lift-read"), style::primary)
                        .on_press_maybe(is_ready.then_some(quick))
                        .with_keys(),
                );
            }
            Step::Failed(failure) => {
                let again = match failure.as_ref() {
                    Failure::State(lifted) => again(lifted, localizer),
                    Failure::Server(_) => None,
                };
                buttons = buttons
                    .push(again)
                    .push(button("lift-retry").on_press(quick).with_keys());
            }
            Step::Done(table) => {
                buttons = buttons
                    .push(again(&table.lifted, localizer))
                    .push(confirms(button("lift-copy").on_press(Message::Copy)))
                    .push(
                        dialog_button(localizer.text("lift-insert"), style::primary)
                            .on_press(Message::Insert)
                            .with_keys(),
                    );
            }
        }
        column![]
            .push(self.choices(localizer))
            .push(
                self.insert_problem
                    .map(|id| small(localizer.text(id), Tone::Danger)),
            )
            .push(buttons)
            .spacing(gap::M)
            .into()
    }

    /// The row is there from the start, so that the buttons stay at their place.
    fn choices(&self, localizer: &Localizer) -> Element<'_, Message> {
        let mut choices = row![].spacing(gap::L).align_y(Vertical::Center);
        if let Step::Done(table) = &self.step {
            let mut args = FluentArgs::new();
            args.set("cents", cents(localizer, table.lifted.cost.unwrap_or(0)));
            let choice = |on: bool, id: &str| {
                checkbox(on)
                    .label(localizer.text(id))
                    .text_size(font_size::SMALL)
            };
            let has_lines = !table.content.lines.is_empty();
            choices = choices
                .push(has_lines.then(|| {
                    choice(self.lines, "lift-lines")
                        .on_toggle(Message::Lines)
                        .with_keys()
                }))
                .push(self.citation().map(|_| {
                    choice(self.cites, "lift-cite")
                        .on_toggle(Message::Cite)
                        .with_keys()
                }))
                .push(space::horizontal())
                .push(small(localizer.format("lift-cost", &args), Tone::Neutral));
        }
        container(choices)
            .height(font_size::LARGE + gap::XS)
            .align_y(Vertical::Center)
            .width(Fill)
            .into()
    }
}

/// What a person must compare with the original.
fn doubts<'a>(table: &'a Table, localizer: &Localizer) -> Element<'a, Message> {
    let Some(check) = &table.check else {
        return small(localizer.text("lift-no-words"), Tone::Warning);
    };
    if check.is_correct() {
        return small(localizer.text("lift-correct"), Tone::Success);
    }
    let mut list = column![].spacing(gap::XS);
    if !check.caption || !check.notes {
        list = list.push(small(localizer.text("lift-caption"), Tone::Warning));
    }
    if !check.missing.is_empty() {
        let shown = &check.missing[..check.missing.len().min(MOST_MISSING)];
        let mut args = FluentArgs::new();
        args.set("words", localizer.list(shown));
        args.set("more", check.missing.len() - shown.len());
        list = list.push(small(
            localizer.format("lift-missing", &args),
            Tone::Warning,
        ));
    }
    if !check.cells.is_empty() {
        list = list.push(small(localizer.text("lift-doubts"), Tone::Neutral));
    }
    for &(row, column) in &check.cells {
        let Some(words) = table.content.rows.get(row).and_then(|row| row.get(column)) else {
            continue;
        };
        list = list.push(doubtful(row, column, words, localizer));
    }
    scrollable(container(list).padding(iced::Padding::ZERO.right(gap::M)))
        .height(Fill)
        .into()
}

fn list_height(check: Option<&Check>) -> f32 {
    let Some(check) = check.filter(|check| !check.is_correct()) else {
        return HINT_HEIGHT;
    };
    let hints = [
        !check.caption || !check.notes,
        !check.missing.is_empty(),
        !check.cells.is_empty(),
    ];
    // The list of the missing words can need a second line.
    let hints = hints.map(|shows| if shows { HINT_HEIGHT } else { 0.0 });
    let hints = hints.iter().sum::<f32>()
        + if check.missing.len() > 4 {
            HINT_HEIGHT
        } else {
            0.0
        };
    let cells = u16::try_from(check.cells.len()).map_or(f32::from(u16::MAX), f32::from);
    (hints + cells * CELL_HEIGHT).min(LARGEST_LIST)
}

fn pane(title: String, content: Element<'_, Message>) -> Element<'_, Message> {
    column![
        text(title).size(font_size::SMALL).style(style::muted),
        container(content)
            .width(Fill)
            .height(Fill)
            .padding(gap::S)
            .clip(true)
            .style(style::card),
    ]
    .spacing(gap::XS)
    .width(FillPortion(1))
    .into()
}

fn small<'a>(words: String, tone: Tone) -> Element<'a, Message> {
    text(words)
        .size(font_size::SMALL)
        .style(style::tone(tone))
        .into()
}

fn doubtful<'a>(
    row: usize,
    column: usize,
    words: &'a str,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let mut args = FluentArgs::new();
    args.set("row", row + 1);
    args.set("column", column + 1);
    row![
        text(localizer.format("lift-place", &args))
            .size(font_size::SMALL)
            .style(style::muted)
            .width(PLACE_WIDTH),
        text_input("", words)
            .id(cell_id(row, column))
            .on_input(move |words| Message::Cell(row, column, words))
            .on_submit(Message::Correct(row, column))
            .size(font_size::SMALL)
            .padding([gap::XS, gap::S])
            .style(style::field),
        chrome::tip(
            iced::widget::button(presswork_ui::icon::icon(Icon::Check))
                .padding(gap::XS)
                .style(style::ghost)
                .on_press(Message::Correct(row, column))
                .with_keys(),
            localizer.text("lift-cell-correct"),
            tooltip::Position::Left,
        ),
    ]
    .spacing(gap::S)
    .align_y(Vertical::Center)
    .into()
}

/// The button for the stronger reader, with its estimated cost.
fn again<'a>(lifted: &LiftedTable, localizer: &Localizer) -> Option<Element<'a, Message>> {
    let second = lifted.second.as_ref()?;
    let mut args = FluentArgs::new();
    args.set("reader", second.name.clone());
    args.set("cents", cents(localizer, second.cost));
    Some(chrome::tip(
        dialog_button(localizer.format("lift-again", &args), style::secondary)
            .on_press(Message::Read(TableReader::Careful))
            .with_keys(),
        localizer.format("lift-again-cost", &args),
        tooltip::Position::Top,
    ))
}

fn failure_text(failure: &Failure, localizer: &Localizer) -> String {
    let lifted = match failure {
        Failure::Server(problem) => return problem_text(problem, localizer),
        Failure::State(lifted) => lifted,
    };
    localizer.text(match lifted.state {
        LiftState::NoTable => "lift-no-table",
        LiftState::TooLong => "lift-too-long",
        LiftState::Refused => "lift-refused",
        LiftState::OverLimit => "lift-over-limit",
        LiftState::Busy => "lift-busy",
        LiftState::Account => "lift-account",
        LiftState::Runs | LiftState::Done | LiftState::Failed => "lift-failed",
    })
}

/// An amount in billionths of a US dollar, in cents with two decimals.
pub(crate) fn cents(localizer: &Localizer, billionths: i64) -> String {
    let hundredths = (billionths.max(0) + BILLIONTHS_PER_CENT / 200) / (BILLIONTHS_PER_CENT / 100);
    numbers::decimal(
        localizer,
        &format!("{}.{:02}", hundredths / 100, hundredths % 100),
    )
}

fn cell_id(row: usize, column: usize) -> Id {
    Id::from(format!("lift-cell-{row}-{column}"))
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_api::{ColumnSide, Permission, SecondReader};
    use presswork_ocr::{Area, Word};

    use super::*;
    use crate::chrome::fits_smallest_window;

    const PLACE: Place = Place {
        organization: Uuid::from_u128(1),
        project: Some(Uuid::from_u128(2)),
    };

    fn line(y: f32, words: &[(f32, &str)]) -> Vec<Word> {
        let word = |&(x, text): &(f32, &str)| Word {
            text: text.to_owned(),
            area: Area {
                x,
                y,
                width: 40.0,
                height: 10.0,
            },
        };
        words.iter().map(word).collect()
    }

    fn cutout() -> Arc<Cutout> {
        Arc::new(Cutout {
            picture: image::Handle::from_rgba(2, 2, vec![255; 16]),
            png: String::new(),
            width: 240.0,
            lines: vec![
                line(10.0, &[(10.0, "Text"), (100.0, "80")]),
                line(30.0, &[(10.0, "Cover"), (100.0, "200")]),
            ],
            text: "Text\t80".to_owned(),
            citation: Some("@notes[p. 12]".to_owned()),
        })
    }

    fn lifted(state: LiftState, cells: Option<[[&str; 2]; 2]>) -> LiftedTable {
        LiftedTable {
            id: Uuid::nil(),
            state,
            reader: TableReader::Quick,
            cost: Some(1_200_000),
            table: cells.map(|rows| TableContent {
                caption: String::new(),
                columns: vec![ColumnSide::Left, ColumnSide::Right],
                header_rows: 0,
                rows: rows.map(|cells| cells.map(str::to_owned).to_vec()).to_vec(),
                merged: Vec::new(),
                lines: vec![0, 2],
                notes: Vec::new(),
            }),
            second: Some(SecondReader {
                name: "Opus".to_owned(),
                cost: 41_000_000,
            }),
        }
    }

    fn ready() -> LiftDialog {
        LiftDialog::new(PLACE, Some(cutout()), Some(Ok(ClaudeAccess::Ready)))
    }

    fn done(cells: [[&str; 2]; 2]) -> LiftDialog {
        let mut dialog = ready();
        let request = dialog.start();
        let answer = Ok(lifted(LiftState::Done, Some(cells)));
        let _ = dialog.update(Message::Answered(request, answer));
        dialog
    }

    fn shows(dialog: &LiftDialog, id: &str) -> bool {
        let localizer = Localizer::english();
        simulator(dialog.view(&localizer))
            .find(localizer.text(id).as_str())
            .is_ok()
    }

    fn clicked(dialog: &LiftDialog, words: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(dialog.view(&localizer));
        ui.click(words).unwrap();
        ui.into_messages().collect()
    }

    #[test]
    fn each_text_of_the_dialog_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_person_sees_what_goes_to_claude_before_it_goes() {
        let dialog = ready();

        assert!(shows(&dialog, "lift-before-text"));
        let read = clicked(&dialog, "Read the table");
        assert!(matches!(read[..], [Message::Read(TableReader::Quick)]));
    }

    #[test]
    fn a_scan_has_no_exact_text_that_goes_with_the_picture() {
        let mut scan = Cutout::clone(&cutout());
        scan.text.clear();
        let dialog = LiftDialog::new(PLACE, Some(Arc::new(scan)), None);

        assert!(shows(&dialog, "lift-before"));
    }

    #[test]
    fn the_table_cannot_be_read_two_times_at_once() {
        let mut dialog = ready();
        dialog.start();

        assert!(shows(&dialog, "lift-reads"));
        assert_eq!(clicked(&dialog, "Read the table").len(), 0);
    }

    #[test]
    fn a_table_like_the_page_needs_no_look() {
        let dialog = done([["Text", "80"], ["Cover", "200"]]);

        assert!(shows(&dialog, "lift-correct"));
        assert!(!shows(&dialog, "lift-doubts"));
        let insert = clicked(&dialog, "Insert");
        assert!(matches!(insert[..], [Message::Insert]));
    }

    #[test]
    fn a_page_without_words_cannot_check_the_table() {
        let mut picture = Cutout::clone(&cutout());
        picture.lines.clear();
        let mut dialog = LiftDialog::new(PLACE, Some(Arc::new(picture)), None);
        let request = dialog.start();
        let cells = [["Text", "80"], ["Cover", "200"]];
        let answer = Ok(lifted(LiftState::Done, Some(cells)));
        let _ = dialog.update(Message::Answered(request, answer));

        assert!(shows(&dialog, "lift-no-words"));
        assert!(!shows(&dialog, "lift-correct"));
    }

    #[test]
    fn a_doubtful_cell_goes_away_after_the_person_compared_it() {
        let mut dialog = done([["Text", "80"], ["Cover", "300"]]);
        let localizer = Localizer::english();
        assert!(
            simulator(dialog.view(&localizer))
                .find("Row 2, column 2")
                .is_ok()
        );

        let _ = dialog.update(Message::Cell(1, 1, "200".to_owned()));
        let _ = dialog.update(Message::Correct(1, 1));

        assert!(
            simulator(dialog.view(&localizer))
                .find("Row 2, column 2")
                .is_err()
        );
        assert!(shows(&dialog, "lift-correct"), "200 is not missing now");
        assert!(dialog.code().unwrap().contains("[Cover], [200],"));
    }

    #[test]
    fn an_answer_to_an_earlier_request_does_not_count() {
        let mut dialog = ready();
        let first = dialog.start();
        dialog.start();

        let answer = Ok(lifted(LiftState::NoTable, None));
        let _ = dialog.update(Message::Answered(first, answer));

        assert!(matches!(dialog.step, Step::Reads));
    }

    #[test]
    fn the_code_has_the_lines_and_the_source_only_if_the_person_wants_them() {
        let mut dialog = done([["Text", "80"], ["Cover", "200"]]);
        let code = dialog.code().unwrap();
        assert!(code.contains("table.hline"), "{code}");
        assert!(code.contains("caption: [@notes[p. 12]]"), "{code}");
        assert!(dialog.cites());

        let _ = dialog.update(Message::Lines(false));
        let _ = dialog.update(Message::Cite(false));

        let code = dialog.code().unwrap();
        assert!(!code.contains("table.hline"), "{code}");
        assert!(!code.contains("@notes"), "{code}");
        assert!(!dialog.cites());
    }

    #[test]
    fn the_stronger_reader_reads_the_same_picture_on_a_click() {
        let dialog = done([["Text", "80"], ["Cover", "300"]]);

        let again = clicked(&dialog, "Read again with Opus");

        assert!(matches!(again[..], [Message::Read(TableReader::Careful)]));
    }

    #[test]
    fn each_failure_has_its_own_text() {
        for (state, id) in [
            (LiftState::NoTable, "lift-no-table"),
            (LiftState::TooLong, "lift-too-long"),
            (LiftState::Refused, "lift-refused"),
            (LiftState::OverLimit, "lift-over-limit"),
            (LiftState::Busy, "lift-busy"),
            (LiftState::Account, "lift-account"),
            (LiftState::Failed, "lift-failed"),
        ] {
            let mut dialog = ready();
            let request = dialog.start();
            let _ = dialog.update(Message::Answered(request, Ok(lifted(state, None))));

            assert!(shows(&dialog, id), "{id}");
            assert!(shows(&dialog, "lift-retry"), "{id}");
        }
    }

    #[test]
    fn a_person_who_cannot_use_claude_gets_the_reason() {
        for (access, id) in [
            (Ok(ClaudeAccess::NoKey), "lift-no-key"),
            (Ok(ClaudeAccess::Off), "lift-off"),
            (Ok(ClaudeAccess::LimitReached), "lift-over-limit"),
            (Ok(ClaudeAccess::NotPermitted), "lift-not-permitted-ask"),
            (Err(Problem::Status(404)), "lift-old-server"),
            (Err(Problem::Unreachable), "server-problem-unreachable"),
        ] {
            let dialog = LiftDialog::new(PLACE, None, Some(access));

            assert!(shows(&dialog, id), "{id}");
        }
    }

    #[test]
    fn a_request_to_an_administrator_shows_that_it_waits() {
        let mut dialog = LiftDialog::new(PLACE, None, Some(Ok(ClaudeAccess::NotPermitted)));
        let ask = clicked(&dialog, "Ask an administrator");
        assert!(matches!(ask[..], [Message::Ask]));

        let state = PermissionState {
            permission: Permission::UseClaude,
            allowed: false,
            until: None,
            requested: true,
        };
        let _ = dialog.update(Message::Asked(Ok(state)));

        assert!(shows(&dialog, "lift-asked"));
    }

    #[test]
    fn the_buttons_are_in_the_smallest_window() {
        let localizer = Localizer::english();
        let dialog = done([["Text", "80"], ["Cover", "300"]]);

        assert!(fits_smallest_window(dialog.view(&localizer), "Insert"));
    }

    #[test]
    fn a_cost_is_in_cents() {
        let localizer = Localizer::english();

        assert_eq!(cents(&localizer, 1_200_000), "0.12");
        assert_eq!(cents(&localizer, 41_000_000), "4.10");
        assert_eq!(cents(&localizer, 0), "0.00");
    }
}
