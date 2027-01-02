//! The page of an administrator for the ISBNs of the organization (D532).

use iced::alignment::Vertical;
use iced::widget::text_editor::{self, Content};
use iced::widget::{button, column, container, row, space};
use iced::{Element, Fill, Padding, Task};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use presswork_api::{
    AddedIsbns, IsbnBook, IsbnForm, IsbnList, IsbnMark, ListedIsbn, MAX_ISBN_TITLE,
};
use presswork_i18n::{dates, numbers};
use presswork_trade::{MAX_NUMBERS, NumbersError, read_numbers};
use presswork_ui::avatar::{avatar, book};
use presswork_ui::cells::Cells;
use presswork_ui::confirm::confirms;
use presswork_ui::context_menu::Entry;
use presswork_ui::control::WithKeys as _;
use presswork_ui::icon::Icon;
use presswork_ui::page::rows;
use presswork_ui::skeleton::{Mark, skeleton};
use presswork_ui::status::{status, trouble};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{
    dialog_button, field, field_tab, note, small_button, small_choice, small_field, text,
};
use presswork_ui::{form, space as gap};
use uuid::Uuid;

use crate::admin_panel::Choice;
use crate::confirm;
use crate::i18n::{FluentArgs, Localizer};
use crate::right_click;
use crate::server_dialog::{Connection, Problem, problem, problem_text};

const NUMBER_WIDTH: f32 = 132.0;
const FORM_WIDTH: f32 = 56.0;
const PERSON_WIDTH: f32 = 132.0;
/// The server sends a list in parts of this length.
const FIRST_PART: usize = 200;
const DATE_WIDTH: f32 = 84.0;
const CHOICE_WIDTH: f32 = 96.0;
const LIST_HEIGHT: f32 = 132.0;
/// The rows that show while the numbers load.
const WAITING: usize = 8;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 28] = [
    "admin-section-isbns",
    "isbn-search",
    "isbn-taken-count",
    "isbn-free-count",
    "isbn-add",
    "isbn-add-list",
    "isbn-add-note",
    "isbn-found",
    "isbn-added",
    "isbn-known",
    "isbn-added-and-known",
    "isbn-wrong",
    "isbn-nothing",
    "isbn-too-many",
    "isbn-none-taken",
    "isbn-none-free",
    "search-nothing",
    "isbn-more",
    "isbn-form-print",
    "isbn-form-ebook",
    "text-menu-copy",
    "isbn-mark",
    "isbn-mark-title",
    "isbn-make-free",
    "isbn-make-free-note",
    "isbn-remove",
    "isbn-old-server",
    "confirm-cancel",
];

/// The part of the list that a request is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Part {
    pub(crate) organization: Uuid,
    pub(crate) taken: bool,
    pub(crate) words: String,
    pub(crate) skip: usize,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Part, Result<IsbnList, Problem>),
    ShowTaken(bool),
    Words(String),
    More,
    Open(String),
    Adding(bool),
    Edit(text_editor::Action),
    Add,
    Added(Uuid, Result<AddedIsbns, Problem>),
    Title(String),
    Form(Choice<IsbnForm>),
    Mark,
    MakeFree(String),
    Remove(String),
    Keep,
    Changed(Uuid, Result<(), Problem>),
    Copy(String),
}

/// The numbers of one of the two lists, and the words that they are for.
#[derive(Debug, Default)]
struct Shown {
    words: String,
    isbns: Option<Vec<ListedIsbn>>,
    more: bool,
}

impl Shown {
    /// A list with thousands of rows would make the next change to it slow.
    fn keep_first_part(&mut self) {
        if let Some(isbns) = &mut self.isbns
            && isbns.len() > FIRST_PART
        {
            isbns.truncate(FIRST_PART);
            self.more = true;
        }
    }
}

/// The row that is open below its number.
#[derive(Debug)]
struct Opened {
    digits: String,
    title: String,
    form: IsbnForm,
    /// The person pressed the button that frees or removes the number once.
    is_asked: bool,
}

#[derive(Debug)]
pub(crate) struct IsbnPanel {
    connection: Connection,
    organization: Uuid,
    /// The counts of the free and of the taken numbers that agree with the search.
    counts: Option<(u32, u32)>,
    taken: Shown,
    free: Shown,
    /// The person, or the first answer, selects one of the lists.
    shows_taken: Option<bool>,
    words: String,
    opened: Option<Opened>,
    adding: bool,
    content: Content,
    found: Result<usize, NumbersError>,
    added: Option<AddedIsbns>,
    busy: bool,
    problem: Option<Problem>,
    zone: TimeZone,
}

impl IsbnPanel {
    pub(crate) fn open(connection: Connection, organization: Uuid) -> (Self, Task<Message>) {
        let panel = Self {
            connection,
            organization,
            counts: None,
            taken: Shown::default(),
            free: Shown::default(),
            shows_taken: None,
            words: String::new(),
            opened: None,
            adding: false,
            content: Content::new(),
            found: Err(NumbersError::Nothing),
            added: None,
            busy: false,
            problem: None,
            zone: TimeZone::system(),
        };
        let task = panel.load();
        (panel, task)
    }

    /// Loads both lists, so that a change between them needs no time.
    pub(crate) fn load(&self) -> Task<Message> {
        Task::batch([self.load_part(true, 0), self.load_part(false, 0)])
    }

    fn load_part(&self, taken: bool, skip: usize) -> Task<Message> {
        let Connection { api, token, .. } = self.connection.clone();
        let part = Part {
            organization: self.organization,
            taken,
            words: self.words.trim().to_owned(),
            skip,
        };
        let asked = part.clone();
        Task::perform(
            async move {
                let words = (part.taken, part.words.as_str());
                let list = api.isbns(&token, part.organization, words, part.skip).await;
                list.map_err(problem)
            },
            move |list| Message::Loaded(asked.clone(), list),
        )
    }

    fn is_empty(&self) -> bool {
        self.counts == Some((0, 0)) && self.current().words.is_empty()
    }

    fn current(&self) -> &Shown {
        if self.shows_taken() {
            &self.taken
        } else {
            &self.free
        }
    }

    fn shows_taken(&self) -> bool {
        self.shows_taken.unwrap_or(true)
    }

    fn shown(&mut self, taken: bool) -> &mut Shown {
        if taken {
            &mut self.taken
        } else {
            &mut self.free
        }
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(part, list) => self.take(part, list),
            Message::ShowTaken(taken) => {
                self.shows_taken = Some(taken);
                self.opened = None;
                self.shown(!taken).keep_first_part();
                if self.current().words != self.words.trim() {
                    return self.load_part(taken, 0);
                }
            }
            Message::Words(words) => {
                self.words = words;
                self.opened = None;
                return self.load_part(self.shows_taken(), 0);
            }
            Message::More => {
                let taken = self.shows_taken();
                let have = self.shown(taken).isbns.as_ref().map_or(0, Vec::len);
                return self.load_part(taken, have);
            }
            Message::Open(digits) => self.open_row(digits),
            Message::Adding(adding) => {
                self.adding = adding;
                self.added = None;
                self.problem = None;
            }
            Message::Edit(action) => {
                let changes = action.is_edit();
                self.content.perform(action);
                if changes {
                    self.found = read_numbers(&self.content.text()).map(|found| found.len());
                    self.problem = None;
                }
            }
            Message::Title(title) => {
                if let Some(opened) = &mut self.opened {
                    opened.title = title;
                }
            }
            Message::Form(choice) => {
                if let Some(opened) = &mut self.opened {
                    opened.form = choice.value;
                }
            }
            Message::Keep => {
                if let Some(opened) = &mut self.opened {
                    opened.is_asked = false;
                }
            }
            Message::Add => return self.add(),
            Message::Mark => return self.mark(),
            Message::MakeFree(digits) => return self.confirm(digits, false),
            Message::Remove(digits) => return self.confirm(digits, true),
            Message::Added(organization, _) | Message::Changed(organization, _)
                if organization != self.organization => {}
            Message::Added(_, added) => {
                self.busy = false;
                match added {
                    Ok(added) => {
                        self.adding = false;
                        self.added = Some(added);
                        self.content = Content::new();
                        self.found = Err(NumbersError::Nothing);
                        self.shows_taken = Some(false);
                        return self.load();
                    }
                    Err(problem) => self.problem = Some(problem),
                }
            }
            Message::Changed(_, changed) => {
                self.busy = false;
                match changed {
                    Ok(()) => self.opened = None,
                    Err(problem) => self.problem = Some(problem),
                }
                return self.load();
            }
            Message::Copy(number) => return iced::clipboard::write(number),
        }
        Task::none()
    }

    fn take(&mut self, part: Part, list: Result<IsbnList, Problem>) {
        if part.organization != self.organization || part.words != self.words.trim() {
            return;
        }
        let list = match list {
            Ok(list) => list,
            Err(problem) => {
                self.problem = Some(problem);
                return;
            }
        };
        self.counts = Some((list.free, list.taken));
        let has_taken = list.taken > 0;
        self.shows_taken.get_or_insert(has_taken);
        let shown = self.shown(part.taken);
        shown.words = part.words;
        shown.more = list.more;
        let isbns = shown.isbns.get_or_insert_default();
        isbns.truncate(part.skip);
        isbns.extend(list.isbns);
    }

    /// A click on the open row closes it.
    fn open_row(&mut self, digits: String) {
        let is_open = (self.opened.as_ref()).is_some_and(|opened| opened.digits == digits);
        self.opened = (!is_open).then(|| Opened::new(digits));
        self.problem = None;
    }

    fn add(&mut self) -> Task<Message> {
        if self.busy || self.found.is_err() {
            return Task::none();
        }
        self.busy = true;
        self.problem = None;
        let Connection { api, token, .. } = self.connection.clone();
        let (organization, text) = (self.organization, self.content.text());
        Task::perform(
            async move {
                let added = api.add_isbns(&token, organization, &text).await;
                added.map_err(problem)
            },
            move |added| Message::Added(organization, added),
        )
    }

    fn mark(&mut self) -> Task<Message> {
        let Some(opened) = self.opened.as_ref().filter(|opened| opened.can_mark()) else {
            return Task::none();
        };
        let digits = opened.digits.clone();
        let mark = IsbnMark {
            title: opened.title.trim().to_owned(),
            form: opened.form,
        };
        self.change(async move |api, token, organization| {
            let marked = api.mark_isbn(&token, organization, &digits, &mark).await;
            marked.map(drop)
        })
    }

    /// The first click opens the row and asks. The second one confirms.
    fn confirm(&mut self, digits: String, removes: bool) -> Task<Message> {
        let is_confirmed =
            (self.opened.as_ref()).is_some_and(|opened| opened.digits == digits && opened.is_asked);
        if !is_confirmed {
            self.opened = Some(Opened {
                is_asked: true,
                ..Opened::new(digits)
            });
            return Task::none();
        }
        self.change(async move |api, token, organization| {
            if removes {
                api.remove_isbn(&token, organization, &digits).await
            } else {
                api.free_isbn(&token, organization, &digits).await
            }
        })
    }

    fn change<F>(
        &mut self,
        work: impl FnOnce(presswork_client::Api, String, Uuid) -> F,
    ) -> Task<Message>
    where
        F: Future<Output = Result<(), presswork_client::ClientError>> + Send + 'static,
    {
        if self.busy {
            return Task::none();
        }
        self.busy = true;
        self.problem = None;
        self.added = None;
        let Connection { api, token, .. } = self.connection.clone();
        let organization = self.organization;
        let work = work(api, token, organization);
        Task::perform(async move { work.await.map_err(problem) }, move |changed| {
            Message::Changed(organization, changed)
        })
    }

    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let wrong = self.problem.as_ref().map(|problem| {
            trouble(match problem {
                Problem::Status(404) if self.counts.is_none() => localizer.text("isbn-old-server"),
                problem => problem_text(problem, localizer),
            })
        });
        if self.counts.is_none() && wrong.is_some() {
            return column![].push(wrong).into();
        }
        if self.is_empty() {
            return column![self.add_form(localizer)]
                .push(wrong)
                .spacing(gap::M)
                .into();
        }
        let news = self
            .added
            .map(|added| status(Tone::Success, added_text(added, localizer)));
        column![self.controls(localizer)]
            .push(self.adding.then(|| self.add_form(localizer)))
            .push(wrong)
            .push(news)
            .push(self.list(localizer))
            .spacing(gap::M)
            .into()
    }

    fn controls<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let (free, taken) = self.counts.unwrap_or_default();
        let choice = |id: &str, count: u32, shows: bool| {
            let mut args = FluentArgs::new();
            let count = usize::try_from(count).unwrap_or_default();
            args.set("count", numbers::grouped(localizer, count));
            field_tab(localizer.format(id, &args), self.shows_taken() == shows)
                .on_press(Message::ShowTaken(shows))
                .with_keys()
        };
        let search = field(&localizer.text("isbn-search"), &self.words).on_input(Message::Words);
        let add = dialog_button(localizer.text("isbn-add"), style::secondary)
            .on_press_maybe((!self.adding).then_some(Message::Adding(true)))
            .with_keys();
        row![
            search,
            choice("isbn-taken-count", taken, true),
            choice("isbn-free-count", free, false),
            add
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center)
        .into()
    }

    fn add_form<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let text = iced::widget::text_editor(&self.content)
            .placeholder("978-3-16-148410-0")
            .on_action(Message::Edit)
            .height(LIST_HEIGHT)
            .padding(gap::S)
            .style(style::large_field);
        let is_typed = !self.content.text().trim().is_empty();
        let (count, wrong) = match &self.found {
            Ok(count) => {
                let mut args = FluentArgs::new();
                args.set("count", *count);
                args.set("number", numbers::grouped(localizer, *count));
                (localizer.format("isbn-found", &args), None)
            }
            Err(error) if is_typed => (String::new(), Some(error_text(error, localizer))),
            Err(_) => (localizer.text("isbn-add-note"), None),
        };
        let text = right_click::text_area(text, &self.content);
        let can_add = self.found.is_ok() && !self.busy;
        let cancel = (!self.is_empty()).then(|| {
            dialog_button(localizer.text("confirm-cancel"), style::secondary)
                .on_press(Message::Adding(false))
                .with_keys()
        });
        let add = dialog_button(localizer.text("isbn-add-list"), style::primary)
            .on_press_maybe(can_add.then_some(Message::Add))
            .with_keys();
        let end = row![space().width(Fill)]
            .push(cancel)
            .push(add)
            .spacing(gap::S);
        column![form::with_note_for_lines(text, count, wrong), end]
            .spacing(gap::S)
            .into()
    }

    fn list<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let shown = self.current();
        let Some(isbns) = &shown.isbns else {
            return skeleton(WAITING).mark(Mark::Book).view();
        };
        if isbns.is_empty() {
            let id = match (shown.words.is_empty(), self.shows_taken()) {
                (false, _) => "search-nothing",
                (true, true) => "isbn-none-taken",
                (true, false) => "isbn-none-free",
            };
            return text(localizer.text(id)).style(style::muted).into();
        }
        let now = Timestamp::now();
        let more = shown.more.then(|| {
            small_button(localizer.text("isbn-more"), style::secondary)
                .on_press(Message::More)
                .with_keys()
        });
        column![rows(
            isbns.iter().map(|isbn| self.row(isbn, now, localizer))
        )]
        .push(more)
        .spacing(gap::M)
        .into()
    }

    fn row<'a>(
        &'a self,
        isbn: &'a ListedIsbn,
        now: Timestamp,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let opened = (self.opened.as_ref()).filter(|opened| opened.digits == isbn.digits);
        let words: Element<'a, Message> = match &isbn.book {
            Some(of) => self.taken_row(isbn, of, now, localizer),
            None => text(isbn.number.as_str()).into(),
        };
        let head = button(words)
            .width(Fill)
            .padding([gap::XS + gap::XXS, gap::S])
            .style(style::list_item(opened.is_some()))
            .on_press(Message::Open(isbn.digits.clone()));
        let head = right_click::row_menu(head, isbn.digits.as_str(), localizer, |localizer| {
            menu(isbn, localizer)
        });
        let below = opened.map(|opened| {
            let around = Padding::from([gap::S, gap::S]).bottom(gap::M);
            let parts = match &isbn.book {
                Some(_) => taken_controls(isbn, opened, localizer),
                None => self.free_controls(isbn, opened, localizer),
            };
            container(parts).padding(around).width(Fill)
        });
        column![head].push(below).into()
    }

    fn taken_row<'a>(
        &self,
        isbn: &'a ListedIsbn,
        of: &'a IsbnBook,
        now: Timestamp,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let person = of.person_id.map(|id| {
            row![
                avatar(&of.person_name, Some(id.as_u128())),
                note(of.person_name.as_str())
            ]
            .spacing(gap::S)
            .align_y(Vertical::Center)
        });
        let title = row![book(&of.title), text(of.title.as_str())]
            .spacing(gap::S)
            .align_y(Vertical::Center);
        let date = |at: Timestamp| at.to_zoned_datetime(self.zone.clone()).date();
        let day = dates::short_day(localizer, date(of.taken_at), date(now));
        Cells::new(title)
            .cell(NUMBER_WIDTH, 3, text(isbn.number.as_str()))
            .cell(FORM_WIDTH, 2, note(form_name(of.form, localizer)))
            .cell(PERSON_WIDTH, 0, column![].push(person))
            .cell(DATE_WIDTH, 1, note(day))
            .into()
    }

    fn free_controls<'a>(
        &self,
        isbn: &ListedIsbn,
        opened: &Opened,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let digits = || isbn.digits.clone();
        if opened.is_asked {
            return confirm::question(
                localizer,
                localizer.text("isbn-remove"),
                Message::Remove(digits()),
                Message::Keep,
            );
        }
        let choices = forms(localizer);
        let selected = choices
            .iter()
            .find(|choice| choice.value == opened.form)
            .cloned();
        let can_mark = opened.can_mark() && !self.busy;
        let mark = row![
            small_field(&localizer.text("isbn-mark-title"), &opened.title)
                .on_input(Message::Title)
                .on_submit(Message::Mark),
            small_choice(choices, selected, Message::Form)
                .width(CHOICE_WIDTH)
                .with_keys(),
            small_button(localizer.text("isbn-mark"), style::secondary)
                .on_press_maybe(can_mark.then_some(Message::Mark))
                .with_keys(),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let others = row![
            copy_button(isbn, localizer),
            small_button(localizer.text("isbn-remove"), style::secondary)
                .on_press(Message::Remove(digits()))
                .with_keys(),
        ]
        .spacing(gap::S);
        column![mark, others].spacing(gap::S).into()
    }
}

impl Opened {
    fn new(digits: String) -> Self {
        Self {
            digits,
            title: String::new(),
            form: IsbnForm::Print,
            is_asked: false,
        }
    }

    fn can_mark(&self) -> bool {
        let title = self.title.trim();
        !title.is_empty() && title.chars().count() <= MAX_ISBN_TITLE
    }
}

fn taken_controls<'a>(
    isbn: &ListedIsbn,
    opened: &Opened,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let digits = || isbn.digits.clone();
    if opened.is_asked {
        let question = confirm::question(
            localizer,
            localizer.text("isbn-make-free"),
            Message::MakeFree(digits()),
            Message::Keep,
        );
        return column![note(localizer.text("isbn-make-free-note")), question]
            .spacing(gap::S)
            .into();
    }
    row![
        copy_button(isbn, localizer),
        small_button(localizer.text("isbn-make-free"), style::secondary)
            .on_press(Message::MakeFree(digits()))
            .with_keys(),
    ]
    .spacing(gap::S)
    .into()
}

fn copy_button<'a>(isbn: &ListedIsbn, localizer: &Localizer) -> Element<'a, Message> {
    let copy = small_button(localizer.text("text-menu-copy"), style::secondary)
        .on_press(Message::Copy(isbn.number.clone()));
    confirms(copy).with_keys()
}

fn menu(isbn: &ListedIsbn, localizer: &Localizer) -> Vec<Entry<Message>> {
    let entry = |icon, id, message| right_click::entry(localizer, icon, id, message);
    let digits = || isbn.digits.clone();
    let copy = entry(
        Icon::Copy,
        "text-menu-copy",
        Message::Copy(isbn.number.clone()),
    );
    if isbn.book.is_some() {
        let free = Message::MakeFree(digits());
        return vec![copy, entry(Icon::Undo2, "isbn-make-free", free)];
    }
    vec![
        copy,
        entry(Icon::BookCheck, "isbn-mark", Message::Open(digits())),
        entry(Icon::Trash2, "isbn-remove", Message::Remove(digits())),
    ]
}

fn form_name(form: IsbnForm, localizer: &Localizer) -> String {
    localizer.text(match form {
        IsbnForm::Print => "isbn-form-print",
        IsbnForm::Ebook => "isbn-form-ebook",
    })
}

fn forms(localizer: &Localizer) -> Vec<Choice<IsbnForm>> {
    IsbnForm::ALL
        .into_iter()
        .map(|form| Choice {
            value: form,
            name: form_name(form, localizer),
        })
        .collect()
}

fn error_text(error: &NumbersError, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    match error {
        NumbersError::Nothing => localizer.text("isbn-nothing"),
        NumbersError::Wrong(number) => {
            args.set("number", number.clone());
            localizer.format("isbn-wrong", &args)
        }
        NumbersError::TooMany => {
            args.set("most", numbers::grouped(localizer, MAX_NUMBERS));
            localizer.format("isbn-too-many", &args)
        }
    }
}

fn added_text(added: AddedIsbns, localizer: &Localizer) -> String {
    let words = |id, count: u32| {
        let mut args = FluentArgs::new();
        args.set("count", count);
        let count = usize::try_from(count).unwrap_or_default();
        args.set("number", numbers::grouped(localizer, count));
        localizer.format(id, &args)
    };
    match added {
        AddedIsbns { added, known: 0 } => words("isbn-added", added),
        AddedIsbns { added: 0, known } => words("isbn-known", known),
        AddedIsbns { added, known } => {
            let mut args = FluentArgs::new();
            args.set("added", words("isbn-added", added));
            args.set("known", words("isbn-known", known));
            localizer.format("isbn-added-and-known", &args)
        }
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_client::Api;

    use super::*;
    use crate::testing::{Route, run_task, serve};

    const PRESS: Uuid = Uuid::from_u128(9);
    const FIRST: &str = "978-3-16-148410-0";
    const SECOND: &str = "978-3-16-148411-7";

    fn free(number: &str) -> ListedIsbn {
        ListedIsbn {
            digits: number.replace('-', ""),
            number: number.to_owned(),
            book: None,
        }
    }

    fn taken(number: &str, title: &str) -> ListedIsbn {
        ListedIsbn {
            book: Some(IsbnBook {
                title: title.to_owned(),
                form: IsbnForm::Print,
                project_id: None,
                person_id: Some(Uuid::from_u128(1)),
                person_name: "Ann Lee".to_owned(),
                taken_at: Timestamp::UNIX_EPOCH,
            }),
            ..free(number)
        }
    }

    fn list(isbns: Vec<ListedIsbn>, counts: (u32, u32)) -> IsbnList {
        IsbnList {
            free: counts.0,
            taken: counts.1,
            isbns,
            more: false,
        }
    }

    fn part(taken: bool, words: &str, skip: usize) -> Part {
        Part {
            organization: PRESS,
            taken,
            words: words.to_owned(),
            skip,
        }
    }

    fn opened(server: &str) -> IsbnPanel {
        let connection = Connection {
            api: Api::new(server).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        };
        IsbnPanel::open(connection, PRESS).0
    }

    /// One book has a number, and one number is free.
    fn panel(server: &str) -> IsbnPanel {
        let mut panel = opened(server);
        let _ = panel.update(Message::Loaded(
            part(true, "", 0),
            Ok(list(vec![taken(FIRST, "Candle Making")], (1, 1))),
        ));
        let _ = panel.update(Message::Loaded(
            part(false, "", 0),
            Ok(list(vec![free(SECOND)], (1, 1))),
        ));
        panel
    }

    const NOWHERE: &str = "http://127.0.0.1:1";

    fn shows(panel: &IsbnPanel, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(panel.view(&localizer)).find(words).is_ok()
    }

    fn click(panel: &mut IsbnPanel, words: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(&localizer));
        ui.click(words).unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        let tasks = messages.iter().map(|message| panel.update(message.clone()));
        tasks.flat_map(run_task).collect()
    }

    fn types(panel: &mut IsbnPanel, words: &str) {
        let paste = text_editor::Edit::Paste(std::sync::Arc::new(words.to_owned()));
        let _ = panel.update(Message::Edit(text_editor::Action::Edit(paste)));
    }

    #[test]
    fn each_text_of_the_page_is_in_both_languages() {
        for localizer in [Localizer::english(), Localizer::spanish()] {
            for id in TEXT_IDS {
                assert_ne!(localizer.text(id), id, "{id} has no text");
            }
        }
    }

    #[test]
    fn the_used_numbers_have_their_book_and_the_free_ones_are_one_click_away() {
        let mut panel = panel(NOWHERE);

        assert!(shows(&panel, "1 used") && shows(&panel, "1 free"));
        assert!(shows(&panel, "Candle Making") && shows(&panel, FIRST));
        assert!(!shows(&panel, SECOND));

        assert!(click(&mut panel, "1 free").is_empty());
        assert!(shows(&panel, SECOND) && !shows(&panel, FIRST));
    }

    #[test]
    fn a_list_without_a_used_number_starts_with_the_free_ones() {
        let mut panel = opened(NOWHERE);

        let _ = panel.update(Message::Loaded(
            part(false, "", 0),
            Ok(list(vec![free(SECOND)], (1, 0))),
        ));

        assert!(shows(&panel, SECOND));
    }

    #[test]
    fn a_new_organization_sees_only_the_field_for_its_list() {
        let mut panel = opened(NOWHERE);
        let _ = panel.update(Message::Loaded(part(true, "", 0), Ok(IsbnList::default())));

        assert!(shows(&panel, "Add"));
        assert!(!shows(&panel, "Cancel") && !shows(&panel, "0 free"));
    }

    #[test]
    fn the_field_counts_the_numbers_and_names_a_wrong_one() {
        let mut panel = panel(NOWHERE);
        let _ = panel.update(Message::Adding(true));

        types(&mut panel, "978-3-16-148");
        assert!(shows(&panel, "1,000 numbers"));

        types(&mut panel, "\n978-3-16-148410-1");
        assert!(shows(&panel, "“978-3-16-148410-1” is not an ISBN."));
        assert!(!panel.busy && run_task(panel.update(Message::Add)).is_empty());
    }

    #[test]
    fn new_numbers_go_to_the_server_and_the_page_shows_how_many_are_new() {
        let base = serve(vec![
            Route::json(
                &format!("POST /api/v1/organizations/{PRESS}/isbns"),
                &serde_json::json!({ "added": 9, "known": 1 }),
            ),
            Route::json(
                &format!("GET /api/v1/organizations/{PRESS}/isbns"),
                &serde_json::to_value(list(vec![free(SECOND)], (9, 1))).unwrap(),
            ),
        ]);
        let mut panel = panel(&base);
        let _ = panel.update(Message::Adding(true));
        types(&mut panel, "978-3-16-14841");

        for message in click(&mut panel, "Add") {
            for loaded in run_task(panel.update(message)) {
                let _ = panel.update(loaded);
            }
        }

        assert!(shows(
            &panel,
            "9 numbers are new. 1 number was in the list before."
        ));
        assert!(shows(&panel, "9 free") && shows(&panel, SECOND));
        assert!(!panel.adding && !panel.busy);
    }

    #[test]
    fn a_free_number_goes_to_a_book_outside_presswork() {
        let base = serve(vec![Route::json(
            &format!("PUT /api/v1/organizations/{PRESS}/isbns/9783161484117"),
            &serde_json::to_value(taken(SECOND, "Old Atlas")).unwrap(),
        )]);
        let mut panel = panel(&base);
        let _ = panel.update(Message::ShowTaken(false));
        click(&mut panel, SECOND);
        assert!(run_task(panel.update(Message::Mark)).is_empty());

        let _ = panel.update(Message::Title("Old Atlas".to_owned()));
        let changed = click(&mut panel, "Mark as used");

        assert!(matches!(changed[..], [Message::Changed(PRESS, Ok(()))]));
        let _ = panel.update(changed[0].clone());
        assert!(panel.opened.is_none());
    }

    #[test]
    fn only_a_second_click_makes_a_number_free() {
        let path = format!("POST /api/v1/organizations/{PRESS}/isbns/9783161484100/free");
        let base = serve(vec![Route::new(&path, "").status(204)]);
        let mut panel = panel(&base);

        click(&mut panel, "Candle Making");
        assert!(click(&mut panel, "Make free").is_empty());
        assert!(shows(&panel, "Cancel"));
        let _ = panel.update(Message::Keep);
        assert!(!shows(&panel, "Cancel"));
        click(&mut panel, "Make free");
        let changed = click(&mut panel, "Make free");

        assert!(matches!(changed[..], [Message::Changed(PRESS, Ok(()))]));
    }

    #[test]
    fn a_search_shows_how_many_numbers_each_list_has() {
        let mut panel = panel(NOWHERE);

        let _ = panel.update(Message::Words("484117".to_owned()));
        let _ = panel.update(Message::Loaded(
            part(true, "484117", 0),
            Ok(list(Vec::new(), (1, 0))),
        ));
        assert!(shows(&panel, "0 used"));
        assert!(shows(&panel, "1 free"));
        assert!(shows(&panel, "Nothing found"));

        let _ = panel.update(Message::Words("Atlas".to_owned()));
        let _ = panel.update(Message::Loaded(
            part(true, "Atlas", 0),
            Ok(list(Vec::new(), (0, 0))),
        ));
        assert!(shows(&panel, "Nothing found"));
        assert!(shows(&panel, "Add numbers…"));
    }

    #[test]
    fn a_long_list_has_its_first_part_after_a_look_at_the_other_list() {
        let mut panel = panel(NOWHERE);
        let many = vec![free(SECOND); FIRST_PART + 50];
        let _ = panel.update(Message::Loaded(
            part(false, "", 0),
            Ok(list(many, (250, 1))),
        ));

        let _ = panel.update(Message::ShowTaken(true));
        let _ = panel.update(Message::ShowTaken(false));

        assert_eq!(panel.free.isbns.as_ref().map(Vec::len), Some(FIRST_PART));
        assert!(shows(&panel, "Show more"));
    }

    #[test]
    fn a_second_click_on_a_row_closes_it() {
        let mut panel = panel(NOWHERE);

        click(&mut panel, "Candle Making");
        assert!(shows(&panel, "Copy"));
        click(&mut panel, "Candle Making");

        assert!(!shows(&panel, "Copy"));
    }

    #[test]
    fn the_menu_of_a_row_has_the_commands_for_its_state() {
        let localizer = Localizer::english();

        assert_eq!(menu(&taken(FIRST, "Candle Making"), &localizer).len(), 2);
        assert_eq!(menu(&free(SECOND), &localizer).len(), 3);
    }

    #[test]
    fn a_later_part_goes_below_the_numbers_and_an_old_answer_has_no_effect() {
        let mut panel = panel(NOWHERE);
        let more = list(vec![taken(SECOND, "Field Notes")], (0, 2));

        let _ = panel.update(Message::Loaded(part(true, "", 1), Ok(more)));
        assert!(shows(&panel, "Candle Making") && shows(&panel, "Field Notes"));

        let _ = panel.update(Message::Words("field".to_owned()));
        let _ = panel.update(Message::Loaded(part(true, "", 0), Ok(IsbnList::default())));
        assert!(shows(&panel, "Candle Making"));
        let _ = panel.update(Message::Loaded(
            part(true, "field", 0),
            Ok(list(Vec::new(), (0, 2))),
        ));
        assert!(shows(&panel, "Nothing found"));
    }

    #[test]
    fn an_old_server_has_its_own_text() {
        let mut panel = opened(NOWHERE);

        let _ = panel.update(Message::Loaded(
            part(true, "", 0),
            Err(Problem::Status(404)),
        ));

        assert!(shows(&panel, "This server is too old for a list of ISBNs."));
    }
}
