use iced::alignment::Vertical;
use iced::widget::{Button, button, column, container, row, space};
use iced::{Element, Fill, Point, Task, Theme, padding};
use jiff::ToSpan;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use presswork_api::{
    Comment, Member, NewTask, Patch, Task as ProjectTask, TaskChange, TaskState, Ticket,
};
use presswork_i18n::dates;
use presswork_ui::avatar::avatar;
use presswork_ui::context_menu::context_menu;
use presswork_ui::icon::Icon;
use presswork_ui::page::{Page, Section, rows};
use presswork_ui::skeleton::{Mark, skeleton};
use presswork_ui::style;
use presswork_ui::widget::{self, dialog_button, scrollable, small_button, text, text_input};
use presswork_ui::{font, font_size, size, space as gap};
use uuid::Uuid;

use crate::admin_panel::{Choice, choose};
use crate::author::author;
use crate::date_field::{DateText, with_example};
use crate::i18n::{FluentArgs, Localizer};
use crate::linked_text::{TextLink, linked_text};
use crate::mentions;
use crate::newest::Newest;
use crate::offline_queue::{self, Change, Sent, Unsent};
use crate::right_click;
use crate::server_dialog::{Account, Connection, Problem, problem, problem_text};
use crate::task_row::{self, Owner, TaskRow};
use crate::tool_header;
use crate::your_tasks::due_text;

mod board;
mod checklist;
mod templates;
mod text_form;
mod tickets;

pub(crate) use board::{Layout, Place};
use checklist::Checklist;
use templates::Templates;
#[cfg(test)]
pub(crate) use templates::{Message as TemplatesMessage, Selected};
use text_form::TextForm;

const DATE_WIDTH: f32 = 120.0;
const DETAILS_WIDTH: f32 = 340.0;
const LABEL_WIDTH: f32 = 88.0;
/// The name of the panel with the open task.
const DETAILS: &str = "task";

/// The details of a task have place for this number of comments while they load.
const WAITING_COMMENTS: usize = 6;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 40] = [
    "tasks-templates",
    "tasks-start-template",
    "tasks-change-text",
    "tasks-text-title",
    "tasks-text-description",
    "tasks-text-save",
    "tasks-text-cancel",
    "tasks-delete",
    "tasks-keep",
    "tasks-confirm-delete",
    "tasks-list",
    "tasks-board",
    "tasks-calendar",
    "tasks-month-before",
    "tasks-month-now",
    "tasks-month-after",
    "tasks-no-date",
    "tasks-more",
    "tasks-due-today",
    "tasks-due-tomorrow",
    "tasks-due-week",
    "tasks-due-remove",
    "tasks-comments",
    "tasks-comments-old-server",
    "tasks-comment-count",
    "tasks-comment-placeholder",
    "tasks-comment",
    "tasks-empty",
    "tasks-placeholder",
    "tasks-add",
    "tasks-in-progress",
    "tasks-to-do",
    "tasks-done",
    "tasks-number",
    "tasks-assign",
    "tasks-nobody",
    "tasks-state",
    "tasks-due",
    "tasks-due-set",
    "tasks-due-invalid",
];

/// A page, and the panels at its sides.
pub(crate) struct Parts<'a, Message> {
    pub(crate) before: Option<Element<'a, Message>>,
    pub(crate) page: Element<'a, Message>,
    pub(crate) beside: Option<Element<'a, Message>>,
}

impl<'a, A: 'a> Parts<'a, A> {
    pub(crate) fn map<B: 'a>(self, message: impl Fn(A) -> B + Copy + 'a) -> Parts<'a, B> {
        Parts {
            before: self.before.map(|panel| panel.map(message)),
            page: self.page.map(message),
            beside: self.beside.map(|panel| panel.map(message)),
        }
    }
}

#[cfg(test)]
impl<'a, M: 'a> From<Parts<'a, M>> for Element<'a, M> {
    fn from(parts: Parts<'a, M>) -> Self {
        row![]
            .push(parts.before)
            .push(container(parts.page).width(Fill))
            .push(parts.beside)
            .into()
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Result<Vec<ProjectTask>, Problem>),
    MembersLoaded(Result<Vec<Member>, Problem>),
    Toggle(Uuid),
    Edit(Uuid),
    Assign(Uuid, Option<Uuid>),
    SetState(Uuid, TaskState),
    DueDraft(DateText),
    SetDue,
    SetDueTo(Option<Date>),
    Changed(Result<ProjectTask, Problem>),
    Draft(String),
    Add,
    Added(Result<ProjectTask, Problem>),
    Queued(Unsent),
    CommentsLoaded(Uuid, Result<Vec<Comment>, Problem>),
    CommentDraft(String),
    Mention(Uuid),
    SendComment,
    EnterComment,
    Commented(Uuid, Result<Comment, Problem>),
    Link(TextLink),
    Show(Layout),
    Month(Option<i8>),
    Grab(Uuid),
    Move(Point),
    Over(Place),
    Drop(Place),
    Release,
    LetGo,
    ChangeText(Uuid),
    /// Opens the task with its form for the text.
    OpenText(Uuid),
    /// Opens the task with the question before the delete.
    OpenDelete(Uuid),
    Text(text_form::Message),
    Checklist(checklist::Message),
    OpenTemplates,
    OpenTicket {
        document: Uuid,
        ticket: Uuid,
    },
    ResolveTicket(Uuid),
    Copy(String),
    Templates(templates::Message),
    Delete,
    Keep,
    ConfirmDelete(Uuid),
    Deleted(Uuid, Result<(), Problem>),
}

#[derive(Debug, Default)]
enum Comments {
    #[default]
    Loading,
    Loaded(Vec<Comment>),
    OldServer,
}

#[derive(Debug)]
pub(crate) struct TaskList {
    project: Uuid,
    name: String,
    organization: Option<Uuid>,
    tasks: Option<Vec<ProjectTask>>,
    loads: Newest,
    members: Vec<Member>,
    draft: String,
    editing: Option<Uuid>,
    wanted: Option<Uuid>,
    due_draft: DateText,
    due_invalid: bool,
    problem: Option<Problem>,
    comments: Comments,
    comment_draft: String,
    zone: TimeZone,
    today: Date,
    board: board::Board,
    account: Account,
    text_form: Option<TextForm>,
    checklist: Checklist,
    templates: Option<Templates>,
    deleting: bool,
}

fn patch<T>(value: &mut Option<T>, change: Patch<T>) {
    match change {
        Patch::Keep => {}
        Patch::Clear => *value = None,
        Patch::Set(new) => *value = Some(new),
    }
}

impl TaskList {
    pub(crate) fn new(project: Uuid, name: String, organization: Option<Uuid>) -> Self {
        Self {
            project,
            name,
            organization,
            tasks: None,
            loads: Newest::default(),
            members: Vec::new(),
            draft: String::new(),
            editing: None,
            wanted: None,
            due_draft: DateText::default(),
            due_invalid: false,
            problem: None,
            comments: Comments::default(),
            comment_draft: String::new(),
            zone: TimeZone::system(),
            today: jiff::ZonedDateTime::now().date(),
            board: board::Board::default(),
            account: Account::default(),
            text_form: None,
            checklist: Checklist::default(),
            templates: None,
            deleting: false,
        }
    }

    pub(crate) fn organization(&self) -> Option<Uuid> {
        self.organization
    }

    pub(crate) fn set_account(&mut self, account: Account) {
        self.account = account;
    }

    #[cfg(test)]
    pub(crate) fn stand_on_day(&mut self, today: Date) {
        self.today = today;
    }

    fn may_delete(&self, task: &ProjectTask) -> bool {
        self.account.administers || self.account.id.is_none() || self.account.id == task.created_by
    }

    pub(crate) fn project(&self) -> Uuid {
        self.project
    }

    pub(crate) fn reveal(&mut self, task: Uuid) {
        self.wanted = Some(task);
    }

    fn task(&self, id: Uuid) -> Option<&ProjectTask> {
        self.tasks.iter().flatten().find(|task| task.id == id)
    }

    #[cfg(test)]
    pub(crate) fn state_of(&self, task: Uuid) -> Option<TaskState> {
        self.task(task).map(|task| task.state)
    }

    pub(crate) fn load(&mut self, connection: &Connection) -> Task<Message> {
        let Connection { api, token, .. } = connection.clone();
        let project = self.project;
        let tasks = Task::perform(
            async move { api.tasks(&token, project).await.map_err(problem) },
            Message::Loaded,
        );
        let Some(organization) = self.organization else {
            return self.loads.only(tasks);
        };
        let Connection { api, token, .. } = connection.clone();
        let members = Task::perform(
            async move { api.members(&token, organization).await.map_err(problem) },
            Message::MembersLoaded,
        );
        self.loads.only(Task::batch([tasks, members]))
    }

    pub(crate) fn update(&mut self, message: Message, connection: &Connection) -> Task<Message> {
        match message {
            Message::Loaded(Ok(tasks)) => {
                self.today = jiff::ZonedDateTime::now().date();
                self.tasks = Some(tasks);
                if let Some(task) = self.wanted.take() {
                    return self.open(task, connection);
                }
                return self.load_comments(connection);
            }
            Message::MembersLoaded(Ok(members)) => self.members = members,
            Message::Loaded(Err(problem))
            | Message::MembersLoaded(Err(problem))
            | Message::Added(Err(problem))
            | Message::Commented(_, Err(problem)) => self.problem = Some(problem),
            Message::Toggle(id) => return self.toggle(id, connection),
            Message::Edit(id) => {
                if self.editing == Some(id) {
                    self.close();
                } else {
                    return self.open(id, connection);
                }
            }
            Message::Assign(id, assignee) => {
                let change = TaskChange {
                    assignee_id: assignee.map_or(Patch::Clear, Patch::Set),
                    ..TaskChange::default()
                };
                return self.change(id, change, connection);
            }
            Message::SetState(id, state) => return self.set_state(id, state, connection),
            Message::DueDraft(draft) => {
                self.due_draft = draft;
                self.due_invalid = false;
            }
            Message::SetDue => return self.set_due(connection),
            Message::SetDueTo(date) => {
                self.due_draft = DateText::Date(date);
                return self.set_due(connection);
            }
            Message::Changed(Ok(task)) => {
                self.text_form.take_if(|form| form.is_saved_in(&task));
                self.replace(task);
            }
            Message::Changed(Err(problem)) => {
                self.problem = Some(problem);
                return self.load(connection);
            }
            Message::Draft(draft) => self.draft = draft,
            Message::Add => return self.add(connection),
            Message::Added(Ok(task)) => {
                self.changed(task);
                self.draft.clear();
            }
            Message::Queued(unsent) => self.queued(&unsent.change),
            Message::Deleted(task, Ok(())) => self.removed(task),
            Message::Deleted(_, Err(problem)) => {
                self.deleting = false;
                self.problem = Some(problem);
            }
            Message::Copy(words) => return iced::clipboard::write(words),
            Message::Link(_)
            | Message::OpenTemplates
            | Message::OpenTicket { .. }
            | Message::ResolveTicket(_) => {}
            Message::Checklist(message) => return self.checklist_message(message, connection),
            Message::Templates(message) => return self.templates_message(message, connection),
            Message::ChangeText(id) => {
                self.text_form = self.task(id).map(TextForm::of);
                return TextForm::focus();
            }
            Message::Text(message) => return self.text_message(message, connection),
            Message::OpenText(id) => return self.open_text(id, connection),
            Message::OpenDelete(id) => return self.open_delete(id, connection),
            Message::Delete => self.deleting = true,
            Message::Keep => self.deleting = false,
            Message::ConfirmDelete(id) => return self.delete(id, connection),
            Message::CommentsLoaded(id, result) => self.comments_loaded(id, result),
            Message::CommentDraft(draft) => self.comment_draft = draft,
            Message::Mention(person) => self.mention(person),
            Message::SendComment => return self.send_comment(connection),
            Message::EnterComment => return self.enter_comment(connection),
            Message::Show(_)
            | Message::Month(_)
            | Message::Grab(_)
            | Message::Move(_)
            | Message::Over(_)
            | Message::Drop(_)
            | Message::Release
            | Message::LetGo => return self.board_message(&message, connection),
            Message::Commented(id, Ok(comment)) => self.comment_sent(id, comment),
        }
        Task::none()
    }

    pub(crate) fn is_open(&self, task: Uuid) -> bool {
        self.editing == Some(task)
    }

    fn close(&mut self) {
        self.editing = None;
        self.text_form = None;
        self.checklist.close();
        self.deleting = false;
    }

    /// The templates of Presswork are messages, so the page needs the language.
    pub(crate) fn open_templates(
        &mut self,
        connection: &Connection,
        localizer: &Localizer,
    ) -> Task<Message> {
        let Some(organization) = self.organization else {
            return Task::none();
        };
        let administers = self.account.administers;
        let (page, load) = Templates::open(
            connection,
            self.project,
            organization,
            administers,
            localizer,
        );
        self.templates = Some(page);
        load.map(Message::Templates)
    }

    fn templates_message(
        &mut self,
        message: templates::Message,
        connection: &Connection,
    ) -> Task<Message> {
        match message {
            templates::Message::Close => self.templates = None,
            templates::Message::Used(Ok(tasks)) => {
                self.templates = None;
                for task in tasks {
                    self.changed(task);
                }
            }
            message => {
                let tasks = self.tasks.as_deref().unwrap_or_default();
                if let Some(page) = &mut self.templates {
                    let next = page.update(message, tasks, connection);
                    return next.map(Message::Templates);
                }
            }
        }
        Task::none()
    }

    fn text_message(
        &mut self,
        message: text_form::Message,
        connection: &Connection,
    ) -> Task<Message> {
        match message {
            text_form::Message::Cancel => self.text_form = None,
            text_form::Message::Save => return self.save_text(connection),
            message => {
                if let Some(form) = &mut self.text_form {
                    form.update(message);
                }
            }
        }
        Task::none()
    }

    fn save_text(&mut self, connection: &Connection) -> Task<Message> {
        let Some(form) = &self.text_form else {
            return Task::none();
        };
        let id = form.task;
        match self.task(id).and_then(|task| form.change(task)) {
            Some(change) if change == TaskChange::default() => self.text_form = None,
            Some(change) => return self.change(id, change, connection),
            None => {}
        }
        Task::none()
    }

    fn delete(&mut self, id: Uuid, connection: &Connection) -> Task<Message> {
        self.problem = None;
        offline_queue::request(
            connection,
            Change::DeleteTask { task: id },
            move |result| Message::Deleted(id, Sent::deleted(result)),
            Message::Queued,
        )
    }

    fn queued(&mut self, change: &Change) {
        match change {
            Change::NewTask { .. } => self.draft.clear(),
            Change::TaskComment { .. } => self.comment_draft.clear(),
            Change::EditTask { task, change } => {
                if change.title.is_some() || change.description.is_some() {
                    self.text_form.take_if(|form| form.task == *task);
                }
            }
            Change::DeleteTask { task } => self.removed(*task),
            Change::AddItem { .. } | Change::EditItem { .. } | Change::DeleteItem { .. } => {
                self.checklist.answered();
            }
            _ => {}
        }
    }

    pub(crate) fn removed(&mut self, id: Uuid) {
        if let Some(tasks) = &mut self.tasks {
            tasks.retain(|task| task.id != id);
        }
        if self.is_open(id) {
            self.close();
        }
    }

    fn open(&mut self, id: Uuid, connection: &Connection) -> Task<Message> {
        if !self.is_open(id) {
            self.close();
            self.comments = Comments::Loading;
            self.comment_draft.clear();
        }
        self.due_draft = DateText::Date(self.task(id).and_then(|task| task.due_date));
        self.due_invalid = false;
        self.editing = Some(id);
        self.load_comments(connection)
    }

    fn open_text(&mut self, id: Uuid, connection: &Connection) -> Task<Message> {
        let opened = self.open(id, connection);
        self.text_form = self.task(id).map(TextForm::of);
        Task::batch([opened, TextForm::focus()])
    }

    fn open_delete(&mut self, id: Uuid, connection: &Connection) -> Task<Message> {
        let opened = self.open(id, connection);
        self.deleting = true;
        opened
    }

    pub(crate) fn load_comments(&self, connection: &Connection) -> Task<Message> {
        let Some(id) = self.editing else {
            return Task::none();
        };
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move { api.task_comments(&token, id).await.map_err(problem) },
            move |result| Message::CommentsLoaded(id, result),
        )
    }

    fn comments_loaded(&mut self, id: Uuid, result: Result<Vec<Comment>, Problem>) {
        if !self.is_open(id) {
            return;
        }
        match result {
            Ok(comments) => {
                self.set_comment_count(id, comments.len());
                self.comments = Comments::Loaded(comments);
            }
            Err(Problem::Status(404 | 405)) => self.comments = Comments::OldServer,
            Err(problem) => self.problem = Some(problem),
        }
    }

    fn set_comment_count(&mut self, id: Uuid, count: usize) {
        if let Some(task) = self.tasks.iter_mut().flatten().find(|task| task.id == id) {
            task.comment_count = i64::try_from(count).unwrap_or(i64::MAX);
        }
    }

    pub(crate) fn commented(&mut self, id: Uuid, comment: Comment) {
        if self.is_open(id)
            && let Comments::Loaded(comments) = &mut self.comments
        {
            if !comments.iter().any(|known| known.id == comment.id) {
                comments.push(comment);
            }
            let count = comments.len();
            self.set_comment_count(id, count);
        } else if let Some(task) = self.tasks.iter_mut().flatten().find(|task| task.id == id) {
            task.comment_count += 1;
        }
    }

    fn comment_sent(&mut self, id: Uuid, comment: Comment) {
        if self.is_open(id) {
            self.comment_draft.clear();
        }
        self.commented(id, comment);
    }

    fn mention(&mut self, person: Uuid) {
        if let Some(member) = self.members.iter().find(|member| member.id == person) {
            mentions::complete(&mut self.comment_draft, member);
        }
    }

    fn enter_comment(&mut self, connection: &Connection) -> Task<Message> {
        if mentions::complete_first(&mut self.comment_draft, &self.members) {
            return Task::none();
        }
        self.send_comment(connection)
    }

    fn send_comment(&mut self, connection: &Connection) -> Task<Message> {
        let Some(task) = self.editing else {
            return Task::none();
        };
        let text = self.comment_draft.trim().to_owned();
        if text.is_empty() {
            return Task::none();
        }
        self.problem = None;
        offline_queue::request(
            connection,
            Change::TaskComment { task, text },
            move |result| Message::Commented(task, Sent::comment(result)),
            Message::Queued,
        )
    }

    fn toggle(&mut self, id: Uuid, connection: &Connection) -> Task<Message> {
        let state = match self.task(id).map(|task| task.state) {
            Some(TaskState::Done) => TaskState::ToDo,
            Some(_) => TaskState::Done,
            None => return Task::none(),
        };
        self.set_state(id, state, connection)
    }

    fn set_state(&mut self, id: Uuid, state: TaskState, connection: &Connection) -> Task<Message> {
        let change = TaskChange {
            state: Some(state),
            ..TaskChange::default()
        };
        self.change(id, change, connection)
    }

    fn set_due(&mut self, connection: &Connection) -> Task<Message> {
        let Some(id) = self.editing else {
            return Task::none();
        };
        let Ok(due) = self.due_draft.date() else {
            self.due_invalid = true;
            return Task::none();
        };
        let due_date = due.map_or(Patch::Clear, Patch::Set);
        let change = TaskChange {
            due_date,
            ..TaskChange::default()
        };
        self.change(id, change, connection)
    }

    fn change(&mut self, id: Uuid, change: TaskChange, connection: &Connection) -> Task<Message> {
        let Some(task) = self.tasks.iter_mut().flatten().find(|task| task.id == id) else {
            return Task::none();
        };
        if let Some(state) = change.state {
            task.state = state;
        }
        if let Some(title) = &change.title {
            task.title.clone_from(title);
        }
        if let Some(description) = &change.description {
            task.description.clone_from(description);
        }
        patch(&mut task.assignee_id, change.assignee_id);
        patch(&mut task.due_date, change.due_date);
        self.problem = None;
        offline_queue::request(
            connection,
            Change::EditTask { task: id, change },
            |result| Message::Changed(Sent::task(result)),
            Message::Queued,
        )
    }

    pub(crate) fn changed(&mut self, task: ProjectTask) {
        if task.project_id != self.project {
            return;
        }
        let Some(tasks) = &mut self.tasks else {
            return;
        };
        match tasks.iter_mut().find(|known| known.id == task.id) {
            Some(known) => *known = task,
            None => tasks.push(task),
        }
    }

    fn replace(&mut self, task: ProjectTask) {
        if let Some(known) = self
            .tasks
            .as_mut()
            .and_then(|tasks| tasks.iter_mut().find(|known| known.id == task.id))
        {
            *known = task;
        }
    }

    fn add(&mut self, connection: &Connection) -> Task<Message> {
        let title = self.draft.trim().to_owned();
        if title.is_empty() {
            return Task::none();
        }
        self.problem = None;
        let change = Change::NewTask {
            project: self.project,
            task: NewTask {
                title,
                ..NewTask::default()
            },
        };
        offline_queue::request(
            connection,
            change,
            |result| Message::Added(Sent::task(result)),
            Message::Queued,
        )
    }

    /// The list also has the open tickets of the project, each with the path of its file.
    pub(crate) fn view<'a>(
        &'a self,
        localizer: &Localizer,
        tickets: Vec<(String, &'a Ticket)>,
    ) -> Parts<'a, Message> {
        if let Some(templates) = &self.templates {
            return templates.view(localizer).map(Message::Templates);
        }
        Parts {
            before: None,
            page: self.page(localizer, tickets),
            beside: self.details_panel(localizer),
        }
    }

    fn page<'a>(
        &'a self,
        localizer: &Localizer,
        tickets: Vec<(String, &'a Ticket)>,
    ) -> Element<'a, Message> {
        let ready = !self.draft.trim().is_empty();
        let add = row![
            widget::field(&localizer.text("tasks-placeholder"), &self.draft)
                .on_input(Message::Draft)
                .on_submit(Message::Add),
            dialog_button(localizer.text("tasks-add"), style::primary)
                .on_press_maybe(ready.then_some(Message::Add)),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let trouble = self
            .problem
            .as_ref()
            .map(|problem| widget::problem(problem_text(problem, localizer)));
        let mut page = Page::of_book(&self.name);
        if let Some(templates) = self.templates_button("tasks-templates", style::link, localizer) {
            page = page.control(templates);
        }
        let page = page
            .control(self.layouts(localizer))
            .above(add)
            .above_maybe(trouble);
        let Some(tasks) = &self.tasks else {
            let waits = self.problem.is_none();
            return page.push_maybe(waits.then(waiting)).view();
        };
        if tasks.is_empty() {
            let start = self.templates_button("tasks-start-template", style::secondary, localizer);
            let empty = column![text(localizer.text("tasks-empty")).style(style::muted)]
                .push(start)
                .spacing(gap::M);
            let last = task_row::last_width([]);
            return page
                .push(empty)
                .push_maybe(tickets::group(tickets, last, localizer))
                .view();
        }
        match self.board.layout {
            Layout::List => self.entries(page, tasks, tickets, localizer).view(),
            Layout::Board => page.push(self.board_view(tasks, localizer)).still().view(),
            Layout::Calendar => page
                .push(self.calendar_view(tasks, localizer))
                .still()
                .view(),
        }
    }

    fn templates_button<'a>(
        &self,
        id: &str,
        look: fn(&Theme, button::Status) -> button::Style,
        localizer: &Localizer,
    ) -> Option<Button<'a, Message>> {
        self.organization?;
        Some(small_button(localizer.text(id), look).on_press(Message::OpenTemplates))
    }

    fn entries<'a>(
        &'a self,
        page: Page<'a, Message>,
        tasks: &'a [ProjectTask],
        tickets: Vec<(String, &'a Ticket)>,
        localizer: &Localizer,
    ) -> Page<'a, Message> {
        let (done, open): (Vec<&ProjectTask>, Vec<&ProjectTask>) =
            tasks.iter().partition(|task| task.state == TaskState::Done);
        let dates = tasks
            .iter()
            .filter_map(|task| due_text(task, self.today, localizer));
        let last = task_row::last_width(dates.map(|(words, _)| words));
        let entry = |task| self.entry(task, last, localizer);
        let done = (!done.is_empty()).then(|| {
            Section::new(localizer.text("tasks-done")).push(rows(done.into_iter().map(entry)))
        });
        page.push_maybe((!open.is_empty()).then(|| rows(open.into_iter().map(entry))))
            .push_maybe(tickets::group(tickets, last, localizer))
            .push_maybe(done)
    }

    fn entry<'a>(
        &'a self,
        task: &'a ProjectTask,
        last: f32,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let mut facts = Vec::new();
        if task.comment_count > 0 {
            let mut args = FluentArgs::new();
            args.set("count", task.comment_count);
            facts.push(localizer.format("tasks-comment-count", &args));
        }
        facts.extend(checklist::progress(task, localizer));
        let id = task.id;
        let row = TaskRow {
            id,
            title: &task.title,
            facts,
            state: (task.state == TaskState::InProgress)
                .then(|| localizer.text("tasks-in-progress")),
            number: task.number,
            owner: self
                .assignee(task)
                .map(|person| Owner::Person(person.id, &person.name)),
            last: due_text(task, self.today, localizer),
            is_done: task.state == TaskState::Done,
            is_selected: self.is_open(id),
        };
        let row = row.view(last, Message::Toggle(id), Message::Edit(id));
        self.with_menu(row, task, localizer)
    }

    fn assignee(&self, task: &ProjectTask) -> Option<&Member> {
        self.members
            .iter()
            .find(|member| Some(member.id) == task.assignee_id)
    }

    fn with_menu<'a>(
        &self,
        row: Element<'a, Message>,
        task: &ProjectTask,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let localizer = localizer.clone();
        let (id, state) = (task.id, task.state);
        let is_open = self.editing == Some(id);
        let may_delete = self.may_delete(task);
        context_menu(row, id, move || {
            let command = |icon, text, message| right_click::entry(&localizer, icon, text, message);
            let change = |icon, text, to| {
                command(icon, text, Message::SetState(id, to)).enabled(state != to)
            };
            vec![
                command(Icon::ListChecks, "tasks-open", Message::Edit(id)).enabled(!is_open),
                change(Icon::Circle, "tasks-to-do", TaskState::ToDo).group(),
                change(Icon::CircleDot, "tasks-in-progress", TaskState::InProgress),
                change(Icon::CircleCheck, "tasks-done", TaskState::Done),
                command(Icon::Pencil, "tasks-change-text", Message::OpenText(id)).group(),
                command(Icon::Trash2, "tasks-delete", Message::OpenDelete(id)).enabled(may_delete),
            ]
        })
        .into()
    }

    fn people(&self, localizer: &Localizer) -> Vec<Choice<Option<Uuid>>> {
        std::iter::once(Choice {
            value: None,
            name: localizer.text("tasks-nobody"),
        })
        .chain(self.members.iter().map(|member| Choice {
            value: Some(member.id),
            name: member.name.clone(),
        }))
        .collect()
    }

    /// The open task, in the panel beside the page.
    fn details_panel<'a>(&'a self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        let task = self.editing.and_then(|id| self.task(id))?;
        let mut args = FluentArgs::new();
        args.set("number", task.number);
        let title = if task.number > 0 {
            localizer.format("tasks-number", &args)
        } else {
            String::new()
        };
        let header = tool_header::view(
            localizer,
            DETAILS,
            title,
            Vec::new(),
            Message::Edit(task.id),
        );
        let header = container(header)
            .padding(padding::horizontal(gap::M))
            .center_y(size::HEADER)
            .width(Fill);
        let details = container(self.details(task, localizer))
            .padding(padding::all(gap::M).top(gap::XS))
            .width(Fill);
        let panel = column![header, scrollable(details).height(Fill)].width(DETAILS_WIDTH);
        Some(panel.into())
    }

    fn details<'a>(&'a self, task: &'a ProjectTask, localizer: &Localizer) -> Element<'a, Message> {
        let id = task.id;
        let people = self.people(localizer);
        let person = people
            .iter()
            .find(|choice| choice.value == task.assignee_id)
            .cloned();
        let states: Vec<Choice<TaskState>> = [
            (TaskState::ToDo, "tasks-to-do"),
            (TaskState::InProgress, "tasks-in-progress"),
            (TaskState::Done, "tasks-done"),
        ]
        .into_iter()
        .map(|(value, name)| Choice {
            value,
            name: localizer.text(name),
        })
        .collect();
        let state = states
            .iter()
            .find(|choice| choice.value == task.state)
            .cloned();
        let mark = self
            .assignee(task)
            .map(|person| avatar(&person.name, Some(person.id.as_u128())));
        let assignee = choose(people, person, move |choice| {
            Message::Assign(id, choice.value)
        });
        let assignee = row![]
            .push(mark)
            .push(assignee)
            .spacing(gap::S)
            .align_y(Vertical::Center);
        let state = choose(states, state, move |choice| {
            Message::SetState(id, choice.value)
        });
        let invalid = self
            .due_invalid
            .then(|| widget::problem(with_example(localizer, "tasks-due-invalid")));
        let due = column![self.due_field(localizer)]
            .push(invalid)
            .spacing(gap::XS);
        let fields = column![
            field(localizer.text("tasks-assign"), assignee.into()),
            field(localizer.text("tasks-state"), state),
            field(localizer.text("tasks-due"), due.into()),
        ]
        .spacing(gap::S);
        column![
            widget::title(task.title.as_str()),
            fields,
            self.words(task, localizer)
        ]
        .push(self.checklist_view(task, localizer))
        .push(self.discussion(task, localizer))
        .spacing(gap::L)
        .into()
    }

    fn words<'a>(&'a self, task: &'a ProjectTask, localizer: &Localizer) -> Element<'a, Message> {
        if let Some(form) = &self.text_form {
            return form.view(localizer).map(Message::Text);
        }
        let mut words = column![].spacing(gap::XS);
        if !task.description.is_empty() {
            words = words.push(linked_text(
                &task.description,
                font_size::SMALL,
                Message::Link,
            ));
        }
        let button = |name: &str, look: fn(&Theme, button::Status) -> button::Style| {
            small_button(localizer.text(name), look)
        };
        let buttons = if self.deleting {
            row![
                button("tasks-confirm-delete", style::danger)
                    .on_press(Message::ConfirmDelete(task.id)),
                space().width(Fill),
                button("tasks-keep", style::secondary).on_press(Message::Keep),
            ]
        } else {
            row![
                button("tasks-change-text", style::secondary)
                    .on_press(Message::ChangeText(task.id)),
                space().width(Fill),
            ]
            .push(
                self.may_delete(task)
                    .then(|| button("tasks-delete", style::secondary).on_press(Message::Delete)),
            )
        };
        words.push(buttons.spacing(gap::S)).into()
    }

    fn due_field<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let region = localizer.region();
        let typed = row![
            text_input(&dates::form(localizer), &self.due_draft.text(region))
                .on_input(move |text| Message::DueDraft(DateText::typed(region, text)))
                .on_submit(Message::SetDue)
                .size(font_size::SMALL)
                .width(DATE_WIDTH)
                .padding([gap::XS, gap::S])
                .style(style::field),
            small_button(localizer.text("tasks-due-set"), style::secondary)
                .on_press(Message::SetDue),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let after = |days: i64| self.today.checked_add(days.days()).ok();
        let shortcuts = [
            ("tasks-due-today", Some(self.today)),
            ("tasks-due-tomorrow", after(1)),
            ("tasks-due-week", after(7)),
            ("tasks-due-remove", None),
        ]
        .map(|(label, date)| {
            button(text(localizer.text(label)).size(font_size::SMALL))
                .padding([gap::XXS, gap::XS])
                .style(style::link)
                .on_press(Message::SetDueTo(date))
                .into()
        });
        // The first word is below the text of the field.
        let shortcuts = container(row(shortcuts)).padding(padding::left(gap::XS));
        column![typed, shortcuts].spacing(gap::XXS).into()
    }

    fn discussion<'a>(&'a self, task: &ProjectTask, localizer: &Localizer) -> Element<'a, Message> {
        let mut section = column![
            text(localizer.text("tasks-comments"))
                .size(font_size::SMALL)
                .font(font::UI_SEMIBOLD)
        ]
        .spacing(gap::S);
        match &self.comments {
            Comments::OldServer => {
                return section
                    .push(muted(localizer.text("tasks-comments-old-server")))
                    .into();
            }
            Comments::Loading => {
                let count = usize::try_from(task.comment_count).unwrap_or(0);
                for _ in 0..count.min(WAITING_COMMENTS) {
                    section = section.push(waiting_comment());
                }
            }
            Comments::Loaded(comments) => {
                for comment in comments {
                    section = section.push(self.comment(comment, localizer));
                }
            }
        }
        let ready = !self.comment_draft.trim().is_empty();
        section
            .push(
                row![
                    text_input(
                        &localizer.text("tasks-comment-placeholder"),
                        &self.comment_draft
                    )
                    .on_input(Message::CommentDraft)
                    .on_submit(Message::EnterComment)
                    .size(font_size::SMALL)
                    .padding([gap::XS, gap::S])
                    .style(style::field),
                    small_button(localizer.text("tasks-comment"), style::secondary)
                        .on_press_maybe(ready.then_some(Message::SendComment)),
                ]
                .spacing(gap::S)
                .align_y(Vertical::Center),
            )
            .push(mentions::list(
                &self.comment_draft,
                &self.members,
                Message::Mention,
            ))
            .into()
    }

    fn comment<'a>(&self, comment: &'a Comment, localizer: &Localizer) -> Element<'a, Message> {
        let author = author(
            comment.author_id,
            &comment.author_name,
            comment.created_at,
            localizer,
            jiff::Timestamp::now(),
            &self.zone,
        );
        column![
            author,
            linked_text(&comment.text, font_size::SMALL, Message::Link),
        ]
        .spacing(gap::XS)
        .into()
    }
}

/// The number of comments is known before their words, so the field below them keeps its place.
fn waiting_comment<'a>() -> Element<'a, Message> {
    column![
        container(skeleton(1).view()).center_y(size::AVATAR),
        skeleton(1).view(),
    ]
    .spacing(gap::XS)
    .into()
}

/// The place of the rows while they load.
fn waiting<'a>() -> Element<'a, Message> {
    skeleton(6)
        .mark(Mark::CheckBox)
        .padding([gap::XS + gap::XXS, 0.0])
        .gap(0.0)
        .view()
}

fn muted<'a>(words: String) -> Element<'a, Message> {
    text(words)
        .size(font_size::SMALL)
        .style(style::muted)
        .into()
}

/// A narrow panel has less room for the labels than a dialog.
fn field(label: String, control: Element<'_, Message>) -> Element<'_, Message> {
    let label = container(text(label).style(style::muted)).padding(padding::top(gap::XS));
    row![label.width(LABEL_WIDTH), container(control).width(Fill)]
        .align_y(Vertical::Top)
        .into()
}

#[cfg(test)]
mod tests {
    use iced::Size;
    use iced::widget::text_editor;
    use iced_test::selector::id;
    use iced_test::simulator;
    use jiff::Timestamp;
    use jiff::civil::{Weekday, date};
    use presswork_api::{Task as ProjectTask, TaskState};
    use presswork_client::Api;
    use uuid::Uuid;

    use presswork_ui::line::width_of;

    use super::*;
    use crate::i18n::Localizer;
    use crate::server_dialog::{Connection, Problem};
    use crate::testing::{Route, right_click, run_task, serve, waits};

    const NOTES: Uuid = Uuid::from_u128(2);
    const COVER: Uuid = Uuid::from_u128(5);
    const PAPER: Uuid = Uuid::from_u128(6);

    fn connection() -> Connection {
        connection_to("https://press.example.com")
    }

    fn connection_to(server: &str) -> Connection {
        Connection {
            api: Api::new(server).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn task(id: Uuid, title: &str, state: TaskState) -> ProjectTask {
        ProjectTask {
            id,
            project_id: NOTES,
            title: title.to_owned(),
            description: String::new(),
            state,
            assignee_id: None,
            due_date: Some(date(2026, 11, 23)),
            created_by: None,
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
            number: 3,
            comment_count: 0,
            checklist: Some(Vec::new()),
        }
    }

    fn loaded() -> TaskList {
        let mut list = TaskList::new(NOTES, "Field Notes".to_owned(), None);
        list.zone = TimeZone::UTC;
        let _ = list.update(
            Message::Loaded(Ok(vec![
                task(COVER, "Proof the cover", TaskState::ToDo),
                task(PAPER, "Order the paper", TaskState::Done),
            ])),
            &connection(),
        );
        list.today = date(2026, 11, 20);
        list
    }

    /// The window is wide, so the rows show all their columns.
    fn shows(list: &TaskList, words: &str) -> bool {
        let localizer = Localizer::english();
        let wide = Size::new(1600.0, 900.0);
        iced_test::Simulator::with_size(
            iced::Settings::default(),
            wide,
            list.view(&localizer, Vec::new()),
        )
        .find(words)
        .is_ok()
    }

    fn clicks(list: &TaskList, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(list.view(&localizer, Vec::new()));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    fn clicks_on(list: &TaskList, name: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(list.view(&localizer, Vec::new()));
        ui.click(id(name.to_owned())).unwrap();
        ui.into_messages().collect()
    }

    #[test]
    fn each_text_of_the_list_is_in_the_english_messages() {
        let localizer = Localizer::english();

        let ids = TEXT_IDS
            .iter()
            .chain(&checklist::TEXT_IDS)
            .chain(&templates::TEXT_IDS)
            .chain(&crate::task_plan::TEXT_IDS);
        for id in ids {
            assert_ne!(localizer.text(id), *id, "{id} has no English text");
        }
    }

    #[test]
    fn the_list_shows_the_tasks_of_the_project() {
        let list = loaded();

        for words in [
            "Field Notes",
            "Proof the cover",
            "Order the paper",
            "Due November 23",
            "Done",
        ] {
            assert!(shows(&list, words), "{words} is not in the list");
        }
    }

    #[test]
    fn a_right_click_on_a_task_opens_its_commands_in_each_layout() {
        let mut list = loaded();
        let localizer = Localizer::english();
        for layout in [Layout::List, Layout::Board, Layout::Calendar] {
            let _ = list.update(Message::Show(layout), &connection());
            let mut ui = simulator(list.view(&localizer, Vec::new()));

            assert!(right_click(&mut ui, "Proof the cover"), "{layout:?}");

            ui.click("Delete").unwrap();
            let messages: Vec<Message> = ui.into_messages().collect();
            assert!(
                matches!(messages.as_slice(), [Message::OpenDelete(COVER)]),
                "{layout:?}: {messages:?}"
            );
        }
    }

    #[test]
    fn delete_in_the_menu_opens_the_task_and_asks_first() {
        let mut list = loaded();

        let _ = list.update(Message::OpenDelete(COVER), &connection());

        assert!(list.is_open(COVER));
        assert!(shows(&list, "Delete the task and its comments"));
    }

    #[test]
    fn a_late_task_shows_it_and_a_done_task_does_not() {
        let mut list = loaded();
        list.today = date(2026, 11, 24);
        assert!(shows(&list, "Late · November 23"));

        let _ = list.update(Message::Toggle(COVER), &connection());

        assert!(!shows(&list, "Late · November 23"));
    }

    #[test]
    fn the_done_tasks_are_below_the_open_tasks() {
        let mut list = loaded();
        let _ = list.update(Message::Toggle(COVER), &connection());
        let _ = list.update(Message::Toggle(PAPER), &connection());
        let localizer = Localizer::english();
        let mut ui = simulator(list.view(&localizer, Vec::new()));

        let open = ui.find("Order the paper").unwrap().bounds();
        let done = ui.find("Proof the cover").unwrap().bounds();

        assert!(open.y < done.y);
    }

    #[test]
    fn a_shortcut_sets_the_due_date() {
        let mut list = loaded();
        let _ = list.update(Message::Edit(COVER), &connection());

        for (label, due) in [
            ("Today", Some(date(2026, 11, 20))),
            ("Tomorrow", Some(date(2026, 11, 21))),
            ("In a week", Some(date(2026, 11, 27))),
            ("Remove", None),
        ] {
            for message in clicks(&list, label) {
                let _ = list.update(message, &connection());
            }
            assert_eq!(list.task(COVER).unwrap().due_date, due, "{label}");
        }
    }

    #[test]
    fn a_task_in_progress_shows_its_state() {
        let mut list = loaded();
        assert!(!shows(&list, "In progress"));

        let _ = list.update(
            Message::Loaded(Ok(vec![task(
                COVER,
                "Proof the cover",
                TaskState::InProgress,
            )])),
            &connection(),
        );

        assert!(shows(&list, "In progress"));
    }

    #[test]
    fn a_click_on_the_check_box_completes_the_task_at_once() {
        let mut list = loaded();

        let localizer = Localizer::english();
        let mut ui = simulator(list.view(&localizer, Vec::new()));
        ui.click(iced_test::selector::id(task_row::done_id(COVER)))
            .unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            matches!(messages.as_slice(), [Message::Toggle(COVER)]),
            "{messages:?}"
        );
        let _ = list.update(Message::Toggle(COVER), &connection());

        assert_eq!(list.state_of(COVER), Some(TaskState::Done));
        let _ = list.update(Message::Toggle(PAPER), &connection());
        assert_eq!(list.state_of(PAPER), Some(TaskState::ToDo));
    }

    #[test]
    fn a_refused_change_shows_the_problem() {
        let mut list = loaded();
        let _ = list.update(Message::Toggle(COVER), &connection());

        let _ = list.update(
            Message::Changed(Err(Problem::Refused(
                "You do not have the permission for this function.".to_owned(),
            ))),
            &connection(),
        );

        assert!(shows(
            &list,
            "You do not have the permission for this function."
        ));
    }

    #[test]
    fn a_queued_task_clears_the_field_and_a_sent_task_comes_in_once() {
        let mut list = loaded();
        let _ = list.update(Message::Draft("Print".to_owned()), &connection());

        let _ = list.update(
            Message::Queued(Unsent::from(Change::NewTask {
                project: NOTES,
                task: NewTask {
                    title: "Print".to_owned(),
                    ..NewTask::default()
                },
            })),
            &connection(),
        );
        assert!(clicks(&list, "Add").is_empty());
        let later = task(Uuid::from_u128(8), "Print", TaskState::ToDo);
        list.changed(later.clone());
        list.changed(later);
        list.changed(ProjectTask {
            project_id: Uuid::from_u128(99),
            ..task(Uuid::from_u128(9), "Elsewhere", TaskState::ToDo)
        });

        assert!(shows(&list, "Print"));
        assert!(!shows(&list, "Elsewhere"));
        assert_eq!(list.tasks.as_ref().unwrap().len(), 3);
    }

    #[test]
    fn add_waits_for_a_title_and_shows_the_new_task() {
        let mut list = loaded();
        assert!(clicks(&list, "Add").is_empty());

        let _ = list.update(
            Message::Draft(" Print the proofs ".to_owned()),
            &connection(),
        );
        assert!(matches!(clicks(&list, "Add").as_slice(), [Message::Add]));
        let _ = list.update(Message::Add, &connection());
        let _ = list.update(
            Message::Added(Ok(task(
                Uuid::from_u128(7),
                "Print the proofs",
                TaskState::ToDo,
            ))),
            &connection(),
        );

        assert!(shows(&list, "Print the proofs"));
        assert!(clicks(&list, "Add").is_empty());
    }

    #[test]
    fn an_empty_project_asks_for_the_first_task() {
        let mut list = TaskList::new(NOTES, "Field Notes".to_owned(), None);
        assert!(waits(list.view(&Localizer::english(), Vec::new())));

        let _ = list.update(Message::Loaded(Ok(Vec::new())), &connection());

        assert!(shows(
            &list,
            "This project has no tasks. Add the first task."
        ));
    }

    const ANN: Uuid = Uuid::from_u128(11);
    const BOB: Uuid = Uuid::from_u128(12);

    fn open_ticket(id: u128, words: &str) -> Ticket {
        Ticket {
            id: Uuid::from_u128(id),
            document_id: Uuid::from_u128(40),
            anchor: presswork_api::Anchor {
                start: vec![1],
                end: vec![2],
                quote: words.to_owned(),
            },
            state: presswork_api::TicketState::Open,
            created_by: None,
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
            comments: Vec::new(),
            assignee: Some(Member {
                id: Uuid::from_u128(11),
                name: "Ann".to_owned(),
            }),
            number: 6,
        }
    }

    #[test]
    fn the_open_tickets_are_between_the_open_and_the_done_tasks() {
        let list = loaded();
        let ticket = open_ticket(41, "fourtwelve");
        let tickets = vec![("chapters/one.typ".to_owned(), &ticket)];
        let localizer = Localizer::english();

        let mut ui = simulator(list.view(&localizer, tickets.clone()));
        let mut top = |words: &str| ui.find(words).unwrap().bounds().y;
        let title = top("Tickets");
        assert!(top("fourtwelve") > title);
        assert!(top("Done") > top("fourtwelve"));
        assert!((top("#6") - top("fourtwelve")).abs() < 4.0);
        assert!((top("Ann") - top("fourtwelve")).abs() < 4.0);

        let mut ui = simulator(list.view(&localizer, tickets));
        ui.click("fourtwelve").unwrap();
        assert!(matches!(
            ui.into_messages().next(),
            Some(Message::OpenTicket { document, ticket })
                if document == Uuid::from_u128(40) && ticket == Uuid::from_u128(41)
        ));
        assert!(
            simulator(list.view(&localizer, Vec::new()))
                .find("Tickets")
                .is_err()
        );
    }

    fn with_members() -> TaskList {
        let mut list = loaded();
        let member = |id: Uuid, name: &str| Member {
            id,
            name: name.to_owned(),
        };
        let _ = list.update(
            Message::MembersLoaded(Ok(vec![member(ANN, "Ann"), member(BOB, "Bob")])),
            &connection(),
        );
        list
    }

    #[test]
    fn a_long_due_date_shows_in_full_and_stays_in_line() {
        crate::testing::load_fonts();
        let mut list = with_members();
        let mut late = task(COVER, "Proof the cover", TaskState::ToDo);
        late.due_date = Some(date(2025, 9, 23));
        let mut soon = task(PAPER, "Order the paper", TaskState::ToDo);
        soon.due_date = Some(date(2026, 11, 20));
        let _ = list.update(Message::Loaded(Ok(vec![late, soon])), &connection());

        for language in presswork_i18n::Language::ALL {
            let localizer = Localizer::new(language);
            let words = |place: usize| {
                let task = &list.tasks.as_ref().unwrap()[place];
                due_text(task, list.today, &localizer).unwrap().0
            };
            let mut ui = simulator(list.view(&localizer, Vec::new()));
            let [late, soon] = [words(0), words(1)].map(|words| {
                let bounds = ui.find(words.as_str()).unwrap().bounds();
                let whole = width_of(&words, font_size::SMALL, font::UI);
                assert!(bounds.width >= whole - 1.0, "{language:?}: {words} is cut");
                bounds.x + bounds.width
            });

            assert!((late - soon).abs() < 1.0, "{language:?}");
        }
    }

    #[test]
    fn the_details_of_the_tasks_are_in_columns() {
        let mut list = with_members();
        let mut proof = task(COVER, "Proof the cover", TaskState::InProgress);
        proof.assignee_id = Some(BOB);
        let mut order = task(PAPER, "Order the paper", TaskState::ToDo);
        (order.assignee_id, order.number) = (Some(ANN), 4);
        order.due_date = None;
        let mut send = task(Uuid::from_u128(7), "Send the proofs", TaskState::ToDo);
        (send.number, send.due_date) = (5, Some(date(2026, 11, 20)));
        let _ = list.update(Message::Loaded(Ok(vec![proof, order, send])), &connection());

        let localizer = Localizer::english();
        let mut ui = simulator(list.view(&localizer, Vec::new()));
        let mut start = |words: &str| ui.find(words).unwrap().bounds().x;

        assert_eq!(start("Ann"), start("Bob"));
        assert_eq!(start("#3"), start("#4"));
        assert_eq!(start("#3"), start("#5"));
    }

    #[test]
    fn a_task_shows_the_person_that_it_is_assigned_to() {
        let mut list = with_members();
        assert!(!shows(&list, "Bob"));

        let _ = list.update(Message::Assign(COVER, Some(BOB)), &connection());

        assert!(shows(&list, "Bob"));
        assert_eq!(list.task(COVER).unwrap().assignee_id, Some(BOB));
        let _ = list.update(Message::Assign(COVER, None), &connection());
        assert!(!shows(&list, "Bob"));
    }

    #[test]
    fn a_click_on_a_task_opens_and_closes_its_details() {
        let mut list = with_members();
        assert!(!shows(&list, "Assign to"));

        let messages = clicks(&list, "Proof the cover");
        assert!(
            matches!(messages.as_slice(), [Message::Edit(COVER)]),
            "{messages:?}"
        );
        let _ = list.update(Message::Edit(COVER), &connection());

        for words in ["Assign to", "State", "Due date", "Set"] {
            assert!(shows(&list, words), "{words} is not in the details");
        }
        let people: Vec<String> = list
            .people(&Localizer::english())
            .into_iter()
            .map(|choice| choice.name)
            .collect();
        assert_eq!(people, ["Nobody", "Ann", "Bob"]);
        assert!(matches!(
            clicks(&list, "Proof the cover").as_slice(),
            [Message::Edit(COVER)]
        ));
        let _ = list.update(Message::Edit(COVER), &connection());
        assert!(!shows(&list, "Assign to"));
    }

    #[test]
    fn a_revealed_task_opens_when_the_tasks_arrive() {
        let mut list = TaskList::new(NOTES, "Field Notes".to_owned(), None);
        list.reveal(COVER);

        let _ = list.update(
            Message::Loaded(Ok(vec![task(COVER, "Proof the cover", TaskState::ToDo)])),
            &connection(),
        );

        assert!(shows(&list, "Assign to"));
        assert_eq!(list.due_draft, DateText::Date(Some(date(2026, 11, 23))));
    }

    fn comment(id: u128, author: &str, words: &str) -> Comment {
        Comment {
            id: Uuid::from_u128(id),
            author_id: None,
            author_name: author.to_owned(),
            text: words.to_owned(),
            created_at: "2026-12-18T09:30:00Z".parse().unwrap(),
        }
    }

    fn deliver(list: &mut TaskList, message: Message, server: &str) {
        let task = list.update(message, &connection_to(server));
        for answer in run_task(task) {
            let _ = list.update(answer, &connection());
        }
    }

    #[test]
    fn an_open_task_shows_its_description_and_its_comments() {
        let server = serve(vec![Route::json(
            &format!("GET /api/v1/tasks/{COVER}/comments"),
            &serde_json::json!([
                comment(1, "Bob", "Which width?"),
                comment(2, "Ann", "Nine millimeters.")
            ]),
        )]);
        let mut list = loaded();
        let mut cover = task(COVER, "Proof the cover", TaskState::ToDo);
        cover.description = "Check the spine.".to_owned();
        list.changed(cover);
        assert!(!shows(&list, "2 comments"));

        deliver(&mut list, Message::Edit(COVER), &server);

        let sent = comment(1, "Bob", "").created_at;
        let sent = dates::day_and_time(
            &Localizer::english(),
            sent,
            Timestamp::now(),
            &TimeZone::UTC,
        );
        for words in [
            "Check the spine.",
            "Comments",
            "Bob",
            &sent,
            "Which width?",
            "Nine millimeters.",
            "2 comments",
        ] {
            assert!(shows(&list, words), "{words} is not in the task");
        }
        let _ = list.update(Message::Edit(COVER), &connection());
        assert!(!shows(&list, "Which width?"));
        assert!(matches!(
            clicks(&list, "2 comments").as_slice(),
            [Message::Edit(COVER)]
        ));
    }

    #[test]
    fn the_field_for_a_comment_keeps_its_place_when_the_comments_load() {
        for count in 0..3_u128 {
            let mut list = loaded();
            let mut cover = task(COVER, "Proof the cover", TaskState::ToDo);
            cover.comment_count = i64::try_from(count).unwrap();
            list.changed(cover);
            let _ = list.update(Message::Edit(COVER), &connection());
            let before = bounds(&list, "Comment");
            assert_eq!(
                waits(list.view(&Localizer::english(), Vec::new())),
                count > 0
            );

            let comments = (0..count).map(|id| comment(id, "Bob", "Nine.")).collect();
            let _ = list.update(Message::CommentsLoaded(COVER, Ok(comments)), &connection());

            assert_eq!(bounds(&list, "Comment"), before);
        }
    }

    #[test]
    fn a_new_comment_goes_to_the_server_and_shows_one_time() {
        let sent = comment(3, "Ann", "Nine.");
        let server = serve(vec![
            Route::json(
                &format!("POST /api/v1/tasks/{COVER}/comments"),
                &serde_json::to_value(&sent).unwrap(),
            )
            .status(201),
        ]);
        let mut list = loaded();
        let _ = list.update(Message::Edit(COVER), &connection());
        let _ = list.update(
            Message::CommentsLoaded(COVER, Ok(Vec::new())),
            &connection(),
        );
        assert!(clicks(&list, "Comment").is_empty());

        let _ = list.update(Message::CommentDraft(" Nine. ".to_owned()), &connection());
        assert!(matches!(
            clicks(&list, "Comment").as_slice(),
            [Message::SendComment]
        ));
        deliver(&mut list, Message::SendComment, &server);
        list.commented(COVER, sent);

        assert!(shows(&list, "Nine."));
        assert!(shows(&list, "1 comment"));
        assert_eq!(list.comment_draft, "");
    }

    #[test]
    fn a_refused_comment_stays_in_the_field() {
        const REFUSED: &str = "You do not have the permission for this function.";
        let mut list = loaded();
        let _ = list.update(Message::Edit(COVER), &connection());
        let _ = list.update(Message::CommentDraft("Nine.".to_owned()), &connection());

        let refused = Err(Problem::Refused(REFUSED.to_owned()));
        let _ = list.update(Message::Commented(COVER, refused), &connection());

        assert!(shows(&list, REFUSED));
        assert_eq!(list.comment_draft, "Nine.");
    }

    #[test]
    fn an_older_server_shows_that_it_keeps_no_comments() {
        let server = serve(Vec::new());
        let mut list = loaded();

        deliver(&mut list, Message::Edit(COVER), &server);

        assert!(shows(
            &list,
            "This server cannot keep comments on tasks. Update the server to the newest version."
        ));
        assert!(
            simulator(list.view(&Localizer::english(), Vec::new()))
                .find("Comment")
                .is_err()
        );
    }

    #[test]
    fn a_queued_comment_clears_the_field_and_a_different_task_starts_empty() {
        let mut list = loaded();
        let _ = list.update(Message::Edit(COVER), &connection());
        let _ = list.update(Message::CommentDraft("Nine.".to_owned()), &connection());
        let queued = Change::TaskComment {
            task: COVER,
            text: "Nine.".to_owned(),
        };
        let _ = list.update(Message::Queued(queued.into()), &connection());
        assert_eq!(list.comment_draft, "");
        let _ = list.update(Message::CommentDraft("Half a".to_owned()), &connection());

        let _ = list.update(Message::Edit(PAPER), &connection());
        assert_eq!(list.comment_draft, "");
        let late = vec![comment(1, "Bob", "Which width?")];
        let _ = list.update(Message::CommentsLoaded(COVER, Ok(late)), &connection());
        assert!(!shows(&list, "Which width?"));

        list.commented(COVER, comment(4, "Ann", "Nine."));
        assert!(!shows(&list, "Nine."));
        assert!(shows(&list, "1 comment"));
    }

    #[test]
    fn a_comment_completes_the_name_of_a_member() {
        let mut list = with_members();
        let _ = list.update(Message::Edit(COVER), &connection());
        let _ = list.update(Message::CommentDraft("Ask @bo".to_owned()), &connection());

        assert!(matches!(
            clicks(&list, "Bob").as_slice(),
            [Message::Mention(BOB)]
        ));
        let _ = list.update(Message::Mention(BOB), &connection());

        assert_eq!(list.comment_draft, "Ask @Bob ");
    }

    fn send_all(list: &mut TaskList, messages: Vec<Message>) {
        for message in messages {
            let _ = list.update(message, &connection());
        }
    }

    const NAMES: Uuid = Uuid::from_u128(71);
    const DATES: Uuid = Uuid::from_u128(72);

    fn item(id: Uuid, words: &str, done: bool) -> presswork_api::ChecklistItem {
        presswork_api::ChecklistItem {
            id,
            text: words.to_owned(),
            done_by: done.then_some(BOB),
            done_at: done.then_some(jiff::Timestamp::UNIX_EPOCH),
        }
    }

    fn with_checklist() -> TaskList {
        let mut list = with_members();
        let cover = ProjectTask {
            checklist: Some(vec![
                item(NAMES, "Names on the spine", false),
                item(DATES, "Dates", true),
            ]),
            ..task(COVER, "Proof the cover", TaskState::ToDo)
        };
        send_all(&mut list, vec![Message::Loaded(Ok(vec![cover]))]);
        list
    }

    fn checks(list: &TaskList) -> Vec<bool> {
        let items = list.task(COVER).unwrap().checklist.as_ref().unwrap();
        items.iter().map(|item| item.done_at.is_some()).collect()
    }

    #[test]
    fn the_row_of_a_task_shows_how_much_of_its_checklist_is_done() {
        let mut list = with_checklist();
        assert!(shows(&list, "1 of 2"));
        assert!(!shows(&list, "Names on the spine"));

        send_all(&mut list, vec![Message::Edit(COVER)]);

        assert!(shows(&list, "Names on the spine"));
    }

    #[test]
    fn a_click_on_the_words_of_an_item_completes_it_and_opens_it_again() {
        let mut list = with_checklist();
        send_all(&mut list, vec![Message::Edit(COVER)]);

        let click = clicks(&list, "Names on the spine");
        send_all(&mut list, click);
        assert_eq!(checks(&list), [true, true]);

        let click = clicks(&list, "Names on the spine");
        send_all(&mut list, click);
        assert_eq!(checks(&list), [false, true]);
    }

    #[test]
    fn a_late_answer_does_not_undo_a_newer_check() {
        let mut list = with_checklist();
        send_all(
            &mut list,
            vec![
                Message::Edit(COVER),
                Message::Checklist(checklist::Message::Check(DATES, false)),
                Message::Checklist(checklist::Message::Check(NAMES, true)),
            ],
        );
        let answer = |items| {
            Message::Checklist(checklist::Message::Changed(Ok(ProjectTask {
                checklist: Some(items),
                ..task(COVER, "Proof the cover", TaskState::ToDo)
            })))
        };

        let first = vec![
            item(NAMES, "Names on the spine", false),
            item(DATES, "Dates", false),
        ];
        send_all(&mut list, vec![answer(first)]);
        assert_eq!(checks(&list), [true, false]);

        let newest = vec![item(NAMES, "Names on the spine", true)];
        send_all(&mut list, vec![answer(newest)]);
        assert_eq!(checks(&list), [true]);
    }

    #[test]
    fn a_new_item_leaves_the_field_free_and_comes_back_if_the_server_refuses_it() {
        let mut list = with_checklist();
        send_all(
            &mut list,
            vec![
                Message::Edit(COVER),
                Message::Checklist(checklist::Message::Draft("Barcode".to_owned())),
            ],
        );
        assert!(shows(&list, "Barcode"));

        send_all(&mut list, vec![Message::Checklist(checklist::Message::Add)]);
        assert!(!shows(&list, "Barcode"));

        let refused = checklist::Message::Added("Barcode".to_owned(), Err(Problem::Status(400)));
        send_all(&mut list, vec![Message::Checklist(refused)]);
        assert!(shows(&list, "Barcode"));
    }

    #[test]
    fn an_item_gets_a_new_text_and_can_go() {
        let mut list = with_checklist();
        send_all(
            &mut list,
            vec![
                Message::Edit(COVER),
                Message::Checklist(checklist::Message::Edit(NAMES)),
                Message::Checklist(checklist::Message::EditDraft("All names".to_owned())),
            ],
        );
        let save = clicks(&list, "Save");
        send_all(&mut list, save);
        assert!(shows(&list, "All names"));

        send_all(
            &mut list,
            vec![Message::Checklist(checklist::Message::Delete(NAMES))],
        );
        assert!(!shows(&list, "All names"));
        assert_eq!(checks(&list), [true]);
    }

    #[test]
    fn a_task_of_an_older_server_has_no_checklist() {
        let mut list = with_members();
        let cover = ProjectTask {
            checklist: None,
            ..task(COVER, "Proof the cover", TaskState::ToDo)
        };
        send_all(
            &mut list,
            vec![Message::Loaded(Ok(vec![cover])), Message::Edit(COVER)],
        );

        assert!(!shows(&list, "Checklist"));
    }

    #[test]
    fn the_tasks_of_a_template_go_into_the_list() {
        let mut list = loaded();
        list.organization = Some(Uuid::from_u128(1));
        assert!(matches!(
            clicks(&list, "Templates").as_slice(),
            [Message::OpenTemplates]
        ));

        let _ = list.open_templates(&connection(), &Localizer::english());
        assert!(shows(&list, "Task templates"));
        assert!(!shows(&list, "Order the paper"));

        let made = vec![task(Uuid::from_u128(80), "Copyedit", TaskState::ToDo)];
        send_all(
            &mut list,
            vec![Message::Templates(templates::Message::Used(Ok(made)))],
        );
        assert!(shows(&list, "Copyedit"));
        assert!(shows(&list, "Order the paper"));
    }

    #[test]
    fn the_board_shows_each_state_with_its_tasks() {
        let mut list = with_members();
        let _ = list.update(Message::Assign(COVER, Some(BOB)), &connection());
        let messages = clicks(&list, "Board");
        send_all(&mut list, messages);

        for words in [
            "To do",
            "In progress",
            "Done",
            "Proof the cover",
            "Order the paper",
            "#3",
            "B",
        ] {
            assert!(shows(&list, words), "{words} is not on the board");
        }
        let localizer = Localizer::english();
        let mut ui = simulator(list.view(&localizer, Vec::new()));
        let open = ui.find("Proof the cover").unwrap().bounds();
        let done = ui.find("Order the paper").unwrap().bounds();
        assert!(open.x < done.x);
    }

    #[test]
    fn a_task_goes_to_the_column_where_the_user_releases_it() {
        let mut list = loaded();
        let place = Place::State(TaskState::InProgress);
        send_all(
            &mut list,
            vec![
                Message::Show(Layout::Board),
                Message::Grab(COVER),
                Message::Over(place),
                Message::Drop(place),
            ],
        );
        assert_eq!(list.state_of(COVER), Some(TaskState::InProgress));
        assert!(!list.is_open(COVER));

        let done = Place::State(TaskState::Done);
        send_all(
            &mut list,
            vec![Message::Grab(COVER), Message::LetGo, Message::Drop(done)],
        );
        assert_eq!(list.state_of(COVER), Some(TaskState::InProgress));
    }

    #[test]
    fn a_release_between_two_days_uses_the_marked_day() {
        let mut list = loaded();
        let day = date(2026, 11, 26);
        send_all(
            &mut list,
            vec![
                Message::Show(Layout::Calendar),
                Message::Month(Some(1)),
                Message::Grab(COVER),
                Message::Move(Point::new(100.0, 100.0)),
                Message::Move(Point::new(200.0, 100.0)),
                Message::Over(Place::Day(Some(day))),
            ],
        );
        let localizer = Localizer::english();
        let mut ui = simulator(list.view(&localizer, Vec::new()));
        let number = ui.find("26").unwrap().bounds();
        ui.point_at(Point::new(number.x - gap::S - 0.5, number.y));
        let _ = ui.simulate([iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
            iced::mouse::Button::Left,
        ))]);
        let messages: Vec<Message> = ui.into_messages().collect();

        send_all(&mut list, messages);

        assert_eq!(list.task(COVER).unwrap().due_date, Some(day));
        assert!(!shows(&list, "Proof the cover"));
    }

    #[test]
    fn a_release_without_a_marked_day_changes_nothing() {
        let mut list = loaded();
        let due = list.task(COVER).unwrap().due_date;
        send_all(
            &mut list,
            vec![
                Message::Show(Layout::Calendar),
                Message::Grab(COVER),
                Message::Release,
                Message::Drop(Place::Day(None)),
            ],
        );

        assert_eq!(list.task(COVER).unwrap().due_date, due);
    }

    #[test]
    fn the_days_do_not_move_at_the_start_of_a_drag() {
        let mut list = loaded();
        let _ = list.update(Message::Show(Layout::Calendar), &connection());
        let place = |list: &TaskList| {
            let localizer = Localizer::english();
            let mut ui = simulator(list.view(&localizer, Vec::new()));
            ui.find("15").unwrap().bounds().y
        };
        let before = place(&list);

        let _ = list.update(Message::Grab(COVER), &connection());

        assert!((place(&list) - before).abs() < f32::EPSILON);
    }

    #[test]
    fn a_copy_of_the_task_follows_the_pointer() {
        let mut list = loaded();
        send_all(
            &mut list,
            vec![
                Message::Show(Layout::Calendar),
                Message::Month(Some(1)),
                Message::Grab(COVER),
                Message::Move(Point::new(100.0, 100.0)),
            ],
        );
        assert!(!shows(&list, "Proof the cover"));

        let mut places = Vec::new();
        for x in [150.0, 250.0] {
            let _ = list.update(Message::Move(Point::new(x, 100.0)), &connection());
            let localizer = Localizer::english();
            let mut ui = simulator(list.view(&localizer, Vec::new()));
            places.push(ui.find("Proof the cover").unwrap().bounds().x);
        }

        assert!((places[1] - places[0] - 100.0).abs() < 1.0, "{places:?}");
    }

    #[test]
    fn a_small_movement_of_the_pointer_is_a_click() {
        let mut list = loaded();
        send_all(
            &mut list,
            vec![
                Message::Show(Layout::Calendar),
                Message::Month(Some(1)),
                Message::Grab(COVER),
                Message::Move(Point::new(100.0, 100.0)),
                Message::Move(Point::new(102.0, 101.0)),
            ],
        );

        assert!(!shows(&list, "Proof the cover"));
    }

    #[test]
    fn the_copy_goes_away_after_the_release() {
        let mut list = loaded();
        let day = Place::Day(Some(date(2026, 11, 26)));
        send_all(
            &mut list,
            vec![
                Message::Show(Layout::Calendar),
                Message::Month(Some(1)),
                Message::Grab(COVER),
                Message::Move(Point::new(100.0, 100.0)),
                Message::Move(Point::new(200.0, 100.0)),
                Message::Drop(day),
            ],
        );

        assert!(!shows(&list, "Proof the cover"));
        assert_eq!(list.task(COVER).unwrap().due_date, Some(date(2026, 11, 26)));
    }

    #[test]
    fn a_click_on_the_board_opens_the_details_of_the_task() {
        let mut list = loaded();
        let _ = list.update(Message::Show(Layout::Board), &connection());

        let messages = clicks(&list, "Proof the cover");
        send_all(&mut list, messages);

        assert!(list.is_open(COVER));
        assert_eq!(list.state_of(COVER), Some(TaskState::ToDo));
        assert!(shows(&list, "Assign to"));
        let messages = clicks_on(&list, &tool_header::hide_id(DETAILS));
        send_all(&mut list, messages);
        assert!(!shows(&list, "Assign to"));
    }

    #[test]
    fn the_close_button_of_the_details_is_in_line_with_the_title() {
        let mut list = loaded();
        let localizer = Localizer::english();
        for message in [Message::Show(Layout::Calendar), Message::Edit(COVER)] {
            let _ = list.update(message, &connection());
        }
        let mut ui = simulator(list.view(&localizer, Vec::new()));

        let title = ui.find("Task 3").unwrap().bounds();
        let close = id(tool_header::hide_id(DETAILS));
        let close = ui.find(close).unwrap().bounds();

        assert!((close.center_y() - title.center_y()).abs() < 1.0);
    }

    #[test]
    fn the_calendar_shows_the_tasks_of_a_month() {
        let mut list = loaded();
        let _ = list.update(Message::Show(Layout::Calendar), &connection());
        for words in ["November 2026", "Mon", "Sun", "Proof the cover"] {
            assert!(shows(&list, words), "{words} is not in the calendar");
        }

        let messages = clicks(&list, "Next");
        send_all(&mut list, messages);
        assert!(shows(&list, "December 2026"));
        assert!(!shows(&list, "Proof the cover"));

        let messages = clicks(&list, "This month");
        send_all(&mut list, messages);
        assert!(shows(&list, "November 2026"));
        let messages = clicks(&list, "Previous");
        send_all(&mut list, messages);
        assert!(shows(&list, "October 2026"));
    }

    #[test]
    fn a_task_gets_the_date_of_the_day_where_the_user_releases_it() {
        let mut list = loaded();
        let _ = list.update(Message::Show(Layout::Calendar), &connection());

        for due in [Some(date(2026, 11, 26)), None] {
            send_all(
                &mut list,
                vec![Message::Grab(COVER), Message::Drop(Place::Day(due))],
            );
            assert_eq!(list.task(COVER).unwrap().due_date, due);
        }

        assert!(shows(&list, "No due date"));
        assert!(shows(&list, "Proof the cover"));
    }

    #[test]
    fn a_day_with_more_tasks_tells_how_many_it_does_not_show() {
        let mut list = loaded();
        for id in 20..24 {
            list.changed(task(Uuid::from_u128(id), "Fold", TaskState::ToDo));
        }
        let _ = list.update(Message::Show(Layout::Calendar), &connection());

        let localizer = Localizer::english();
        let find = |height: f32, words: &str| {
            let size = iced::Size::new(1200.0, height);
            iced_test::Simulator::with_size(
                iced::Settings::default(),
                size,
                list.view(&localizer, Vec::new()),
            )
            .find(words)
            .is_ok()
        };
        assert!(find(400.0, "5 more"));
        assert!(find(3000.0, "Fold"));
        for hidden in 1..6 {
            assert!(!find(3000.0, &format!("{hidden} more")));
        }
    }

    #[test]
    fn a_month_starts_on_the_first_day_of_a_week_and_has_all_its_days() {
        for (month, first_weekday, count, first) in [
            (date(2026, 11, 1), Weekday::Monday, 6, date(2026, 10, 26)),
            (date(2026, 12, 1), Weekday::Monday, 5, date(2026, 11, 30)),
            (date(2027, 2, 1), Weekday::Monday, 4, date(2027, 2, 1)),
            (date(2026, 11, 1), Weekday::Sunday, 5, date(2026, 11, 1)),
            (date(2026, 12, 1), Weekday::Sunday, 5, date(2026, 11, 29)),
        ] {
            let weeks = board::weeks(month, first_weekday);

            assert_eq!(weeks.len(), count);
            assert_eq!(weeks[0][0], first);
            assert!(weeks[count - 1].contains(&month.last_of_month()));
        }
    }

    #[test]
    fn a_task_can_go_into_progress() {
        let mut list = loaded();

        let _ = list.update(
            Message::SetState(COVER, TaskState::InProgress),
            &connection(),
        );

        assert!(shows(&list, "In progress"));
        let _ = list.update(Message::Toggle(COVER), &connection());
        assert_eq!(list.state_of(COVER), Some(TaskState::Done));
    }

    fn due(text: &str) -> DateText {
        DateText::typed(Localizer::english().region(), text.to_owned())
    }

    #[test]
    fn a_due_date_can_change_and_go_away() {
        let mut list = loaded();
        let _ = list.update(Message::Edit(COVER), &connection());
        assert_eq!(list.due_draft, DateText::Date(Some(date(2026, 11, 23))));

        let _ = list.update(Message::DueDraft(due(" 12/24/2026 ")), &connection());
        assert!(matches!(clicks(&list, "Set").as_slice(), [Message::SetDue]));
        let _ = list.update(Message::SetDue, &connection());
        assert_eq!(list.task(COVER).unwrap().due_date, Some(date(2026, 12, 24)));

        let _ = list.update(Message::DueDraft(due("")), &connection());
        let _ = list.update(Message::SetDue, &connection());
        assert_eq!(list.task(COVER).unwrap().due_date, None);
    }

    #[test]
    fn a_date_that_is_not_valid_changes_nothing_and_shows_the_form() {
        const INVALID: &str = "Write the date as MM/DD/YYYY, for example 12/24/2026. \
                               Leave the field empty to remove the date.";
        let mut list = loaded();
        let _ = list.update(Message::Edit(COVER), &connection());

        let _ = list.update(Message::DueDraft(due("24 December")), &connection());
        let _ = list.update(Message::SetDue, &connection());

        assert!(shows(&list, INVALID));
        assert_eq!(list.task(COVER).unwrap().due_date, Some(date(2026, 11, 23)));
        let _ = list.update(Message::DueDraft(due("12/2")), &connection());
        assert!(!shows(&list, INVALID));
    }

    fn bounds(list: &TaskList, words: &str) -> iced::Rectangle {
        let localizer = Localizer::english();
        let mut ui = simulator(list.view(&localizer, Vec::new()));
        ui.find(words).unwrap().bounds()
    }

    #[test]
    fn each_part_of_a_row_opens_the_task() {
        let mut list = loaded();
        let mut commented = task(COVER, "Proof the cover", TaskState::InProgress);
        commented.comment_count = 2;
        list.changed(commented);

        for words in ["#3", "2 comments", "In progress", "Due November 23"] {
            let messages = clicks(&list, words);
            assert!(
                matches!(messages.as_slice(), [Message::Edit(COVER)]),
                "{words}: {messages:?}"
            );
        }
    }

    #[test]
    fn a_long_title_leaves_the_date_on_its_line() {
        const DATE: &str = "Due November 23";
        let mut list = loaded();
        let before = bounds(&list, DATE);
        let long = "Proof the cover and the spine again ".repeat(12);

        list.changed(task(COVER, long.trim(), TaskState::ToDo));

        let after = bounds(&list, DATE);
        assert_eq!((after.x, after.width), (before.x, before.width));
    }

    fn typed(words: &str) -> Message {
        let paste = text_editor::Edit::Paste(std::sync::Arc::new(words.to_owned()));
        Message::Text(text_form::Message::Description(text_editor::Action::Edit(
            paste,
        )))
    }

    fn title(words: &str) -> Message {
        Message::Text(text_form::Message::Title(words.to_owned()))
    }

    #[test]
    fn a_task_gets_a_new_title_and_a_description() {
        let mut saved = task(COVER, "Proof the jacket", TaskState::ToDo);
        saved.description = "Check the spine.".to_owned();
        let server = serve(vec![Route::json(
            &format!("PATCH /api/v1/tasks/{COVER}"),
            &serde_json::to_value(&saved).unwrap(),
        )]);
        let mut list = loaded();
        let _ = list.update(Message::Edit(COVER), &connection());
        let messages = clicks(&list, "Change the text");
        send_all(&mut list, messages);
        send_all(&mut list, vec![title(" "), typed("Check the spine.\n")]);
        assert!(clicks(&list, "Save").is_empty());

        send_all(&mut list, vec![title(" Proof the jacket ")]);
        let save = clicks(&list, "Save").pop().unwrap();
        deliver(&mut list, save, &server);

        assert!(shows(&list, "Proof the jacket"));
        assert!(shows(&list, "Check the spine."));
        assert!(!shows(&list, "Save"));
        assert!(!shows(&list, "Proof the cover"));
    }

    #[test]
    fn the_text_of_a_task_stays_in_the_form_until_the_server_has_it() {
        let mut list = loaded();
        let form = vec![
            Message::Edit(COVER),
            Message::ChangeText(COVER),
            title("Proof the jacket"),
            Message::Text(text_form::Message::Save),
        ];
        send_all(&mut list, form.clone());
        let refused = Problem::Refused("The title is too long.".to_owned());
        let _ = list.update(Message::Changed(Err(refused)), &connection());
        assert!(shows(&list, "The title is too long."));
        assert!(shows(&list, "Save"));

        let change = TaskChange {
            title: Some("Proof the jacket".to_owned()),
            ..TaskChange::default()
        };
        let queued = Change::EditTask {
            task: COVER,
            change,
        };
        let _ = list.update(Message::Queued(queued.into()), &connection());
        assert!(!shows(&list, "Save"));
    }

    #[test]
    fn a_text_without_a_change_and_a_canceled_text_send_nothing() {
        let mut list = loaded();
        send_all(
            &mut list,
            vec![Message::Edit(COVER), Message::ChangeText(COVER)],
        );
        let save = clicks(&list, "Save").pop().unwrap();
        let sent = run_task(list.update(save, &connection()));
        assert!(sent.is_empty(), "{sent:?}");
        assert!(!shows(&list, "Save"));

        send_all(
            &mut list,
            vec![Message::ChangeText(COVER), title("Something else")],
        );
        let messages = clicks(&list, "Cancel");
        send_all(&mut list, messages);
        assert!(shows(&list, "Proof the cover"));
        assert!(!shows(&list, "Save"));
    }

    #[test]
    fn a_task_goes_away_after_a_question() {
        let server = serve(vec![
            Route::json(
                &format!("DELETE /api/v1/tasks/{COVER}"),
                &serde_json::Value::Null,
            )
            .status(204),
        ]);
        let mut list = loaded();
        let _ = list.update(Message::Edit(COVER), &connection());
        let messages = clicks(&list, "Delete");
        send_all(&mut list, messages);
        let messages = clicks(&list, "Keep the task");
        send_all(&mut list, messages);
        assert!(shows(&list, "Proof the cover"));

        let _ = list.update(Message::Delete, &connection());
        let confirm = clicks(&list, "Delete the task and its comments")
            .pop()
            .unwrap();
        deliver(&mut list, confirm, &server);

        assert!(!shows(&list, "Proof the cover"));
        assert!(!list.is_open(COVER));
        assert!(shows(&list, "Order the paper"));
    }

    #[test]
    fn a_double_click_on_delete_does_not_delete_a_task() {
        let mut list = loaded();
        let _ = list.update(Message::Edit(COVER), &connection());
        let first = bounds(&list, "Delete");
        let _ = list.update(Message::Delete, &connection());

        let confirm = bounds(&list, "Delete the task and its comments");
        let keep = bounds(&list, "Keep the task");

        assert!(confirm.x + confirm.width + 2.0 * gap::S < first.x);
        assert!(keep.x <= first.x);
        assert!(keep.x + keep.width >= first.x + first.width - 0.5);
    }

    #[test]
    fn a_task_without_a_connection_goes_away_when_its_removal_waits() {
        let mut list = loaded();
        let _ = list.update(Message::Edit(COVER), &connection());

        let refused = Problem::Refused("You do not have the permission.".to_owned());
        let _ = list.update(Message::Deleted(COVER, Err(refused)), &connection());
        assert!(shows(&list, "You do not have the permission."));
        assert!(shows(&list, "Proof the cover"));

        let queued = Change::DeleteTask { task: COVER };
        let _ = list.update(Message::Queued(queued.into()), &connection());
        assert!(!shows(&list, "Proof the cover"));
    }

    #[test]
    fn a_member_deletes_only_the_tasks_that_the_member_made() {
        let mut list = loaded();
        let mut cover = task(COVER, "Proof the cover", TaskState::ToDo);
        cover.created_by = Some(BOB);
        list.changed(cover);
        let _ = list.update(Message::Edit(COVER), &connection());

        for (id, administers, may) in [
            (Some(ANN), false, false),
            (Some(ANN), true, true),
            (Some(BOB), false, true),
            (None, false, true),
        ] {
            list.set_account(Account { id, administers });
            assert_eq!(shows(&list, "Delete"), may, "{id:?} {administers}");
        }
    }
}
