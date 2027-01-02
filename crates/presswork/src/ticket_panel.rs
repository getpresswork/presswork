use std::collections::HashMap;
use std::fmt;

use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, tooltip};
use iced::{Element, Fill, Task, padding};
use jiff::tz::TimeZone;
use presswork_api::{
    Anchor, Backlink, Comment, Member, MentionPlace, NewTicket, Patch, Reference, Ticket,
    TicketChange, TicketState,
};
use presswork_ui::avatar::avatar;
use presswork_ui::context_menu::context_menu;
use presswork_ui::control::WithKeys as _;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::message_field::message_field;
use presswork_ui::skeleton::skeleton;
use presswork_ui::status::status;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{checkbox, scrollable, small_button};
use presswork_ui::widget::{pick_list, text};
use presswork_ui::{font, font_size, size, space as gap};
use uuid::Uuid;

use crate::author::author;
use crate::chrome;
use crate::i18n::{FluentArgs, Localizer};
use crate::linked_text::{TextLink, linked_text};
use crate::mentions::{self, Names};
use crate::newest::Newest;
use crate::offline_queue::{self, Change, Sent, Unsent};
use crate::page_titles::PageTitles;
use crate::right_click;
use crate::server_dialog::{Connection, Problem, problem, problem_text};
use crate::tool_header;

pub(crate) const DRAFT_INPUT: &str = "ticket-draft";
pub(crate) const REPLY_INPUT: &str = "ticket-reply";
const ADD: &str = "tickets-add-button";

const QUOTE_CHARACTERS: usize = 80;
/// The first line of a ticket has the same height with and without a sign at its end.
const HEADING: f32 = size::AVATAR;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 20] = [
    "tickets-next-edition",
    "tickets-resolved",
    "tickets-elsewhere",
    "tickets-mentioned-in",
    "tickets-assignee",
    "tickets-assign",
    "tickets-nobody",
    "tickets-toggle",
    "tickets-title",
    "tickets-add",
    "tickets-empty",
    "tickets-placeholder",
    "tickets-send",
    "tickets-cancel",
    "tickets-reply-placeholder",
    "tickets-reply",
    "tickets-resolve",
    "tickets-reopen",
    "tickets-show-resolved",
    "tickets-detached",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Toggle,
    Loaded(Result<Vec<Ticket>, Problem>),
    Start,
    Draft(String),
    Submit,
    Cancel,
    Created(Result<Ticket, Problem>),
    Select(Uuid),
    ReplyDraft(String),
    Reply,
    Replied(Result<Ticket, Problem>),
    SetState(Uuid, TicketState),
    /// Moves the ticket to the list for the next edition.
    CorrectLater(Uuid),
    Assign(Uuid, Option<Uuid>),
    Changed(Result<Ticket, Problem>),
    ShowResolved(bool),
    MembersLoaded(Result<Vec<Member>, Problem>),
    /// A name or a number from the list below the field.
    Mention(Field, String),
    Enter(Field),
    BacklinksLoaded(Uuid, Result<MentionedIn, Problem>),
    OpenBacklink(Backlink),
    /// A page of the wiki that mentions the ticket.
    OpenPage(Uuid),
    Link(TextLink),
    Queued(Unsent),
    ProjectLoaded(Uuid, Result<Vec<Ticket>, Problem>),
    OpenElsewhere(Uuid, Uuid),
}

/// The places that name a ticket.
#[derive(Debug, Clone, Default)]
pub(crate) struct MentionedIn {
    pub(crate) comments: Vec<Backlink>,
    /// The pages of the wiki, each with its title and the line that names the ticket.
    pub(crate) pages: Vec<(Uuid, String)>,
}

impl MentionedIn {
    fn of(reference: Reference) -> Self {
        let pages = reference.mentions.into_iter().filter_map(|mention| {
            let MentionPlace::Page { page, title } = mention.place else {
                return None;
            };
            Some((page, format!("{title}: {}", mention.excerpt)))
        });
        Self {
            comments: reference.backlinks,
            pages: pages.collect(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    Draft,
    Reply,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Choice {
    id: Option<Uuid>,
    label: String,
}

impl fmt::Display for Choice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label)
    }
}

/// A ticket that waits for its text.
#[derive(Debug, Clone)]
struct NewComment {
    document: Uuid,
    anchor: Anchor,
}

#[derive(Debug, Default)]
pub(crate) struct TicketPanel {
    document: Option<Uuid>,
    open: bool,
    tickets: Option<Vec<Ticket>>,
    loads: Newest,
    members: Vec<Member>,
    pending: Option<NewComment>,
    draft: String,
    selected: Option<Uuid>,
    wanted: Option<(Uuid, Uuid)>,
    replies: HashMap<Uuid, String>,
    show_resolved: bool,
    problem: Option<Problem>,
    organization: Option<Uuid>,
    backlinks: HashMap<Uuid, MentionedIn>,
    /// The pages of the wiki.
    pages: PageTitles,
    project: Option<(Uuid, Vec<Ticket>)>,
    revealed: Option<Uuid>,
}

impl TicketPanel {
    pub(crate) fn open_document(&mut self, document: Uuid) {
        let wanted = self.wanted.filter(|(wanted, _)| *wanted == document);
        *self = Self {
            document: Some(document),
            open: self.open || wanted.is_some(),
            show_resolved: self.show_resolved,
            members: std::mem::take(&mut self.members),
            organization: self.organization,
            project: self.project.take(),
            wanted,
            pending: self.pending.take(),
            draft: std::mem::take(&mut self.draft),
            replies: std::mem::take(&mut self.replies),
            ..Self::default()
        };
    }

    pub(crate) fn organization(&self) -> Option<Uuid> {
        self.organization
    }

    pub(crate) fn set_organization(&mut self, organization: Option<Uuid>) {
        self.organization = organization;
    }

    pub(crate) fn set_pages(&mut self, pages: PageTitles) {
        self.pages = pages;
    }

    pub(crate) fn reveal(&mut self, document: Uuid, ticket: Uuid) {
        self.wanted = Some((document, ticket));
        if self.document == Some(document) {
            self.open = true;
            self.select_wanted();
        }
    }

    fn select_wanted(&mut self) {
        let Some((document, ticket)) = self.wanted else {
            return;
        };
        if self.document != Some(document) || self.tickets.is_none() {
            return;
        }
        self.wanted = None;
        if let Some(found) = self.ticket(ticket) {
            if found.state == TicketState::Resolved {
                self.show_resolved = true;
            }
            self.selected = Some(ticket);
            self.revealed = Some(ticket);
        }
    }

    pub(crate) fn take_revealed(&mut self) -> Option<Uuid> {
        self.revealed.take()
    }

    pub(crate) fn of_project(&self, project: Uuid) -> &[Ticket] {
        match &self.project {
            Some((id, tickets)) if *id == project => tickets,
            _ => &[],
        }
    }

    pub(crate) fn load_project(&mut self, project: Uuid, connection: &Connection) -> Task<Message> {
        if self.project.as_ref().is_none_or(|(id, _)| *id != project) {
            self.project = Some((project, Vec::new()));
        }
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move { api.project_tickets(&token, project).await.map_err(problem) },
            move |result| Message::ProjectLoaded(project, result),
        )
    }

    fn keep_open(&mut self, document: Option<Uuid>) {
        let Some((_, open)) = &mut self.project else {
            return;
        };
        open.retain(|ticket| Some(ticket.document_id) != document);
        let of_document = self.tickets.iter().flatten();
        open.extend(
            of_document
                .filter(|ticket| ticket.state == TicketState::Open)
                .cloned(),
        );
    }

    pub(crate) fn load_members(connection: &Connection, organization: Uuid) -> Task<Message> {
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move { api.members(&token, organization).await.map_err(problem) },
            Message::MembersLoaded,
        )
    }

    pub(crate) fn close_document(&mut self) {
        self.open_document(Uuid::nil());
        self.document = None;
        self.pending = None;
        self.draft.clear();
        self.replies.clear();
    }

    pub(crate) fn document(&self) -> Option<Uuid> {
        self.document
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open && self.document.is_some()
    }

    pub(crate) fn hide(&mut self) {
        self.open = false;
    }

    pub(crate) fn show(&mut self) {
        self.open = true;
    }

    /// Starts a ticket, or moves the ticket that waits for its text to a different place.
    pub(crate) fn begin(&mut self, anchor: Anchor) {
        let Some(document) = self.document else {
            return;
        };
        self.open = true;
        self.pending = Some(NewComment { document, anchor });
        self.problem = None;
    }

    #[cfg(test)]
    pub(crate) fn waiting(&self) -> Option<(Uuid, &Anchor)> {
        self.pending.as_ref().map(|new| (new.document, &new.anchor))
    }

    fn reply(&self) -> &str {
        self.selected
            .and_then(|ticket| self.replies.get(&ticket))
            .map_or("", String::as_str)
    }

    fn reply_mut(&mut self) -> Option<&mut String> {
        Some(self.replies.entry(self.selected?).or_default())
    }

    pub(crate) fn tickets(&self) -> &[Ticket] {
        self.tickets.as_deref().unwrap_or_default()
    }

    pub(crate) fn open_tickets(&self) -> impl Iterator<Item = &Ticket> {
        self.tickets()
            .iter()
            .filter(|ticket| ticket.state == TicketState::Open)
    }

    pub(crate) fn ticket(&self, id: Uuid) -> Option<&Ticket> {
        self.tickets().iter().find(|ticket| ticket.id == id)
    }

    pub(crate) fn changed(&mut self, ticket: Ticket) {
        if let Some((_, open)) = &mut self.project {
            open.retain(|known| known.id != ticket.id);
            if ticket.state == TicketState::Open {
                open.push(ticket.clone());
            }
        }
        if Some(ticket.document_id) != self.document {
            return;
        }
        let Some(tickets) = &mut self.tickets else {
            return;
        };
        match tickets.iter_mut().find(|known| known.id == ticket.id) {
            Some(known) => *known = ticket,
            None => tickets.push(ticket),
        }
    }

    pub(crate) fn load(&mut self, connection: &Connection) -> Task<Message> {
        let Some(document) = self.document else {
            return Task::none();
        };
        let Connection { api, token, .. } = connection.clone();
        self.loads.only(Task::perform(
            async move { api.tickets(&token, document).await.map_err(problem) },
            Message::Loaded,
        ))
    }

    pub(crate) fn update(&mut self, message: Message, connection: &Connection) -> Task<Message> {
        match message {
            Message::Toggle => self.open = !self.open,
            Message::Loaded(Ok(tickets)) => {
                self.tickets = Some(tickets);
                self.keep_open(self.document);
                self.select_wanted();
            }
            Message::ProjectLoaded(project, Ok(tickets)) => {
                if let Some((id, open)) = &mut self.project
                    && *id == project
                {
                    *open = tickets;
                }
            }
            Message::ProjectLoaded(_, Err(problem)) => {
                tracing::warn!(?problem, "The tickets of the project did not load");
            }
            Message::MembersLoaded(Ok(members)) => self.members = members,
            Message::Mention(field, words) => {
                if let Some(text) = self.field(field) {
                    mentions::complete(text, &words);
                }
            }
            Message::Enter(field) => {
                let members = std::mem::take(&mut self.members);
                let pages = self.pages.clone();
                let names = Names {
                    members: &members,
                    pages: &pages,
                };
                let completed = self
                    .field(field)
                    .is_some_and(|text| mentions::complete_first(text, names));
                self.members = members;
                return match field {
                    _ if completed => Task::none(),
                    Field::Draft => self.submit(connection),
                    Field::Reply => self.send_reply(connection),
                };
            }
            Message::Loaded(Err(problem))
            | Message::Created(Err(problem))
            | Message::Replied(Err(problem))
            | Message::Changed(Err(problem))
            | Message::MembersLoaded(Err(problem))
            | Message::BacklinksLoaded(_, Err(problem)) => self.problem = Some(problem),
            Message::Draft(draft) => self.draft = draft,
            Message::Submit => return self.submit(connection),
            Message::Cancel => self.cancel(),
            Message::Queued(unsent) => match unsent.change {
                Change::Comment { ticket, .. } => {
                    self.replies.remove(&ticket);
                }
                Change::NewTicket { .. } => self.cancel(),
                _ => {}
            },
            Message::Created(Ok(ticket)) => {
                self.pending = None;
                self.draft.clear();
                if Some(ticket.document_id) == self.document {
                    self.selected = Some(ticket.id);
                }
                self.changed(ticket);
            }
            Message::Select(id) => {
                self.selected = Some(id);
                return self.load_backlinks(id, connection);
            }
            Message::BacklinksLoaded(id, Ok(backlinks)) => {
                self.backlinks.insert(id, backlinks);
            }
            Message::ReplyDraft(reply) => {
                if let Some(text) = self.reply_mut() {
                    *text = reply;
                }
            }
            Message::Reply => return self.send_reply(connection),
            Message::Replied(Ok(ticket)) => {
                self.replies.remove(&ticket.id);
                self.changed(ticket);
            }
            Message::SetState(id, state) => return self.set_state(id, state, connection),
            Message::Assign(id, assignee) => {
                let change = TicketChange {
                    assignee_id: assignee.map_or(Patch::Clear, Patch::Set),
                    ..TicketChange::default()
                };
                return self.change(id, change, connection);
            }
            Message::Changed(Ok(ticket)) => self.changed(ticket),
            Message::ShowResolved(show) => self.show_resolved = show,
            Message::Start
            | Message::CorrectLater(_)
            | Message::OpenBacklink(_)
            | Message::OpenPage(_)
            | Message::OpenElsewhere(..)
            | Message::Link(_) => {}
        }
        Task::none()
    }

    fn set_state(
        &mut self,
        id: Uuid,
        state: TicketState,
        connection: &Connection,
    ) -> Task<Message> {
        let change = TicketChange {
            state: Some(state),
            ..TicketChange::default()
        };
        self.change(id, change, connection)
    }

    fn field(&mut self, field: Field) -> Option<&mut String> {
        match field {
            Field::Draft => Some(&mut self.draft),
            Field::Reply => self.reply_mut(),
        }
    }

    fn load_backlinks(&self, id: Uuid, connection: &Connection) -> Task<Message> {
        let (Some(organization), Some(number)) = (
            self.organization,
            self.ticket(id)
                .map(|ticket| ticket.number)
                .filter(|number| *number > 0),
        ) else {
            return Task::none();
        };
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move {
                api.reference(&token, organization, number)
                    .await
                    .map(MentionedIn::of)
                    .map_err(problem)
            },
            move |result| Message::BacklinksLoaded(id, result),
        )
    }

    fn cancel(&mut self) {
        self.pending = None;
        self.draft.clear();
    }

    fn submit(&mut self, connection: &Connection) -> Task<Message> {
        let Some(NewComment { document, anchor }) = self.pending.clone() else {
            return Task::none();
        };
        let text = self.draft.trim().to_owned();
        if text.is_empty() {
            return Task::none();
        }
        self.problem = None;
        let change = Change::NewTicket {
            document,
            ticket: NewTicket { anchor, text },
        };
        offline_queue::request(
            connection,
            change,
            |result| Message::Created(Sent::ticket(result)),
            Message::Queued,
        )
    }

    fn send_reply(&mut self, connection: &Connection) -> Task<Message> {
        let Some(ticket) = self.selected else {
            return Task::none();
        };
        let text = self.reply().trim().to_owned();
        if text.is_empty() {
            return Task::none();
        }
        self.problem = None;
        offline_queue::request(
            connection,
            Change::Comment { ticket, text },
            |result| Message::Replied(Sent::ticket(result)),
            Message::Queued,
        )
    }

    fn change(&mut self, id: Uuid, change: TicketChange, connection: &Connection) -> Task<Message> {
        self.problem = None;
        offline_queue::request(
            connection,
            Change::EditTicket { ticket: id, change },
            |result| Message::Changed(Sent::ticket(result)),
            Message::Queued,
        )
    }

    fn choices(&self, localizer: &Localizer) -> Vec<Choice> {
        std::iter::once(Choice {
            id: None,
            label: localizer.text("tickets-nobody"),
        })
        .chain(self.members.iter().map(|member| Choice {
            id: Some(member.id),
            label: member.name.clone(),
        }))
        .collect()
    }

    pub(crate) fn view<'a>(
        &'a self,
        localizer: &Localizer,
        detached: &[Uuid],
        elsewhere: Vec<(String, &'a Ticket)>,
    ) -> Element<'a, Message> {
        let header = tool_header::view(
            localizer,
            "tickets",
            localizer.text("tickets-title"),
            vec![tool_header::action(
                Icon::Plus,
                localizer.text("tickets-add"),
                Message::Start,
                ADD,
            )],
            Message::Toggle,
        );
        let mut content = column![tool_header::inset(header)].spacing(gap::S);
        if let Some(new) = &self.pending {
            content = content.push(tool_header::inset(self.new_ticket(&new.anchor, localizer)));
        }
        if let Some(problem) = &self.problem {
            content = content.push(tool_header::inset(status(
                Tone::Danger,
                problem_text(problem, localizer),
            )));
        }
        let shown: Vec<&Ticket> = self
            .tickets()
            .iter()
            .filter(|ticket| self.show_resolved || ticket.state == TicketState::Open)
            .collect();
        let note = |words: String| text(words).size(font_size::SMALL).style(style::muted);
        let list = match &self.tickets {
            None if self.problem.is_some() => column![],
            None => column![skeleton(3).lines(2).view()],
            Some(_) if shown.is_empty() => {
                let empty = self.pending.is_none() && elsewhere.is_empty();
                column![empty.then(|| note(localizer.text("tickets-empty")))]
            }
            Some(_) => column(
                shown
                    .into_iter()
                    .map(|ticket| self.card(ticket, detached.contains(&ticket.id), localizer)),
            ),
        };
        let list = column![tool_header::inset(list.spacing(gap::S))]
            .push(elsewhere_list(elsewhere, localizer))
            .spacing(gap::M);
        content = content
            .push(scrollable(list).height(Fill))
            .push(tool_header::inset(
                checkbox(self.show_resolved)
                    .label(localizer.text("tickets-show-resolved"))
                    .text_size(font_size::SMALL)
                    .on_toggle(Message::ShowResolved),
            ));
        container(content)
            .padding(tool_header::AROUND_LISTS)
            .width(Fill)
            .height(Fill)
            .style(style::panel)
            .into()
    }

    fn new_ticket<'a>(&'a self, anchor: &'a Anchor, localizer: &Localizer) -> Element<'a, Message> {
        let ready = !self.draft.trim().is_empty();
        let new = column![
            quote(&anchor.quote, false, localizer),
            column![
                message_field(
                    localizer.text("tickets-placeholder"),
                    &self.draft,
                    Message::Draft
                )
                .id(DRAFT_INPUT)
                .lines(2)
                .on_send(Message::Enter(Field::Draft)),
                self.suggestion_list(&self.draft, Field::Draft),
            ],
            row![
                small_button(localizer.text("tickets-send"), style::primary)
                    .on_press_maybe(ready.then_some(Message::Submit))
                    .with_keys(),
                small_button(localizer.text("tickets-cancel"), style::ghost)
                    .on_press(Message::Cancel)
                    .with_keys(),
            ]
            .spacing(gap::XS),
        ]
        .spacing(gap::S);
        container(new)
            .padding(gap::S)
            .width(Fill)
            .style(style::card)
            .into()
    }

    fn suggestion_list<'a>(&'a self, typed: &str, field: Field) -> Element<'a, Message> {
        let names = Names {
            members: &self.members,
            pages: &self.pages,
        };
        mentions::list(typed, names, move |words| Message::Mention(field, words))
    }

    fn card<'a>(
        &'a self,
        ticket: &'a Ticket,
        detached: bool,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let selected = self.selected == Some(ticket.id);
        let next = next_state(ticket.state);
        let end = if selected {
            row![
                tool_header::action(
                    Icon::BookCheck,
                    localizer.text("tickets-next-edition"),
                    Message::CorrectLater(ticket.id),
                    "ticket-next-edition",
                ),
                tool_header::action(
                    next.icon,
                    localizer.text(next.words),
                    Message::SetState(ticket.id, next.state),
                    state_button(ticket.id),
                ),
            ]
            .spacing(gap::XS)
            .into()
        } else {
            signs(ticket, localizer)
        };
        let mut thread = column![heading(ticket, detached, end, localizer)].spacing(gap::S);
        let (now, zone) = (jiff::Timestamp::now(), TimeZone::system());
        let links = selected.then_some(&self.pages);
        let comments = ticket
            .comments
            .iter()
            .map(|comment| written(comment, localizer, now, &zone, links));
        thread = thread.push(column(comments).spacing(gap::M));
        if !selected {
            let row = button(thread)
                .padding(gap::S)
                .width(Fill)
                .style(style::list_item(false))
                .on_press(Message::Select(ticket.id));
            let (localizer, id) = (localizer.clone(), ticket.id);
            return context_menu(row, id, move || {
                let command =
                    |icon, text, message| right_click::entry(&localizer, icon, text, message);
                vec![
                    command(
                        Icon::MessageSquareReply,
                        "tickets-reply",
                        Message::Select(id),
                    ),
                    command(next.icon, next.words, Message::SetState(id, next.state)),
                    command(
                        Icon::BookCheck,
                        "tickets-next-edition",
                        Message::CorrectLater(id),
                    ),
                ]
            })
            .into();
        }
        thread = thread
            .push(self.reply_field(localizer))
            .push(self.assignee_field(ticket, localizer))
            .push(self.backlink_list(ticket.id, localizer));
        container(thread)
            .padding(gap::S)
            .width(Fill)
            .style(style::card)
            .into()
    }

    fn reply_field<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let ready = !self.reply().trim().is_empty();
        let field = row![
            message_field(
                localizer.text("tickets-reply-placeholder"),
                self.reply(),
                Message::ReplyDraft
            )
            .id(REPLY_INPUT)
            .on_send(Message::Enter(Field::Reply)),
            small_button(localizer.text("tickets-reply"), style::primary)
                .on_press_maybe(ready.then_some(Message::Reply))
                .with_keys(),
        ]
        .spacing(gap::XS)
        .align_y(Vertical::Bottom);
        column![field, self.suggestion_list(self.reply(), Field::Reply)].into()
    }

    fn assignee_field<'a>(
        &'a self,
        ticket: &'a Ticket,
        localizer: &Localizer,
    ) -> Option<Element<'a, Message>> {
        if self.members.is_empty() {
            return None;
        }
        let choices = self.choices(localizer);
        let person = ticket.assignee.as_ref().map(|person| person.id);
        let current = choices.iter().find(|choice| choice.id == person).cloned();
        let mark = ticket.assignee.as_ref();
        let mark = mark.map(|person| avatar(&person.name, Some(person.id.as_u128())));
        let id = ticket.id;
        let choice = pick_list(choices, current, move |choice: Choice| {
            Message::Assign(id, choice.id)
        })
        .text_size(font_size::SMALL)
        .padding([gap::XXS, gap::S])
        .width(Fill)
        .style(style::choice)
        .menu_style(style::choices)
        .with_keys();
        Some(
            row![
                text(localizer.text("tickets-assign"))
                    .size(font_size::SMALL)
                    .style(style::muted),
            ]
            .push(mark)
            .push(choice)
            .spacing(gap::S)
            .align_y(Vertical::Center)
            .into(),
        )
    }
}

/// The state that a ticket gets from its button, with the look of the button.
#[derive(Clone, Copy)]
struct Next {
    icon: Icon,
    words: &'static str,
    state: TicketState,
}

fn next_state(state: TicketState) -> Next {
    match state {
        TicketState::Open => Next {
            icon: Icon::Check,
            words: "tickets-resolve",
            state: TicketState::Resolved,
        },
        TicketState::Resolved => Next {
            icon: Icon::Undo2,
            words: "tickets-reopen",
            state: TicketState::Open,
        },
    }
}

fn state_button(ticket: Uuid) -> String {
    format!("ticket-state-{ticket}")
}

/// Who must answer the ticket, and a sign on a resolved ticket.
fn signs<'a>(ticket: &Ticket, localizer: &Localizer) -> Element<'a, Message> {
    let resolved = (ticket.state == TicketState::Resolved).then(|| {
        chrome::tip(
            icon(Icon::Check)
                .size(size::ICON_SMALL)
                .style(style::tone(Tone::Success)),
            localizer.text("tickets-resolved"),
            tooltip::Position::Bottom,
        )
    });
    let assignee = ticket.assignee.as_ref().map(|person| {
        let mut args = FluentArgs::new();
        args.set("name", person.name.clone());
        chrome::tip(
            avatar(&person.name, Some(person.id.as_u128())),
            localizer.format("tickets-assignee", &args),
            tooltip::Position::Bottom,
        )
    });
    row![]
        .push(resolved)
        .push(assignee)
        .spacing(gap::XS)
        .align_y(Vertical::Center)
        .into()
}

impl TicketPanel {
    fn backlink_list(&self, ticket: Uuid, localizer: &Localizer) -> Option<Element<'_, Message>> {
        let MentionedIn { comments, pages } = self
            .backlinks
            .get(&ticket)
            .filter(|found| !found.comments.is_empty() || !found.pages.is_empty())?;
        let mut list = column![
            text(localizer.text("tickets-mentioned-in"))
                .size(font_size::SMALL)
                .style(style::muted)
        ]
        .spacing(gap::XXS);
        let place = |words: String, message| {
            button(text(words).size(font_size::SMALL))
                .padding([gap::XXS, gap::S])
                .width(Fill)
                .style(style::ghost)
                .on_press(message)
        };
        for (page, words) in pages {
            list = list.push(place(words.clone(), Message::OpenPage(*page)));
        }
        for link in comments {
            let words = format!(
                "#{} · {}: {}",
                link.ticket_number, link.author_name, link.excerpt
            );
            list = list.push(place(words, Message::OpenBacklink(link.clone())));
        }
        Some(list.into())
    }
}

fn elsewhere_list<'a>(
    tickets: Vec<(String, &'a Ticket)>,
    localizer: &Localizer,
) -> Option<Element<'a, Message>> {
    if tickets.is_empty() {
        return None;
    }
    let mut list = column![tool_header::inset(
        text(localizer.text("tickets-elsewhere"))
            .size(font_size::SMALL)
            .font(font::UI_SEMIBOLD)
    )]
    .spacing(gap::XS);
    let mut file = String::new();
    for (path, ticket) in tickets {
        if path != file {
            file.clone_from(&path);
            list = list.push(tool_header::inset(
                text(path).size(font_size::SMALL).style(style::muted),
            ));
        }
        let words = ticket.comments.first().map(|comment| {
            let author = comment.author_id.map(|id| id.as_u128());
            let words = text(short(&comment.text)).size(font_size::SMALL);
            // The first line is in the middle of the mark.
            let words = container(words).padding(padding::top(gap::XXS)).width(Fill);
            row![avatar(&comment.author_name, author), words].spacing(gap::S)
        });
        list = list.push(
            button(
                column![heading(ticket, false, signs(ticket, localizer), localizer)]
                    .push(words)
                    .spacing(gap::XS),
            )
            .padding(gap::S)
            .width(Fill)
            .style(style::list_item(false))
            .on_press(Message::OpenElsewhere(ticket.document_id, ticket.id)),
        );
    }
    Some(list.into())
}

fn short(words: &str) -> String {
    let mut short: String = words.chars().take(QUOTE_CHARACTERS).collect();
    if words.chars().count() > QUOTE_CHARACTERS {
        short.push('…');
    }
    short
}

fn written<'a>(
    comment: &'a Comment,
    localizer: &Localizer,
    now: jiff::Timestamp,
    zone: &TimeZone,
    links: Option<&PageTitles>,
) -> Element<'a, Message> {
    let words = match links {
        Some(pages) => linked_text(&comment.text, font_size::SMALL, pages, Message::Link),
        None => text(comment.text.as_str()).size(font_size::SMALL).into(),
    };
    let about = author(
        comment.author_id,
        &comment.author_name,
        comment.created_at,
        localizer,
        now,
        zone,
    );
    column![about, words].spacing(gap::XS).into()
}

/// The number and the words of the ticket on one line, with `end` at the right edge.
fn heading<'a>(
    ticket: &Ticket,
    detached: bool,
    end: Element<'a, Message>,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let number = (ticket.number > 0).then(|| {
        text(format!("#{}", ticket.number))
            .size(font_size::SMALL)
            .font(font::UI_SEMIBOLD)
            .style(style::muted)
    });
    let words: Element<'a, Message> = if detached {
        container(quote(&ticket.anchor.quote, detached, localizer))
            .width(Fill)
            .into()
    } else {
        line(quoted(&ticket.anchor.quote))
            .size(font_size::SMALL)
            .style(style::muted)
            .width(Fill)
            .into()
    };
    row![]
        .push(number)
        .push(words)
        .push(end)
        .spacing(gap::XS)
        .align_y(Vertical::Center)
        .height(if detached {
            iced::Shrink
        } else {
            HEADING.into()
        })
        .into()
}

fn quoted(quote: &str) -> String {
    format!("“{}”", short(quote))
}

fn quote<'a>(quote: &str, detached: bool, localizer: &Localizer) -> Element<'a, Message> {
    let short = short(quote);
    let words = if detached {
        let mut args = FluentArgs::new();
        args.set("quote", short);
        localizer.format("tickets-detached", &args)
    } else {
        quoted(quote)
    };
    text(words)
        .size(font_size::SMALL)
        .style(style::muted)
        .into()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use jiff::Timestamp;
    use presswork_api::Comment;
    use presswork_client::Api;

    use super::*;
    use crate::testing::right_click;

    const MAIN: Uuid = Uuid::from_u128(3);
    const QUERY: Uuid = Uuid::from_u128(8);
    const FIXED: Uuid = Uuid::from_u128(9);

    fn connection() -> Connection {
        Connection {
            api: Api::new("https://press.example.com").unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn anchor(quote: &str) -> Anchor {
        Anchor {
            start: vec![1],
            end: vec![2],
            quote: quote.to_owned(),
        }
    }

    fn ticket(id: Uuid, quote: &str, texts: &[(&str, &str)], state: TicketState) -> Ticket {
        Ticket {
            id,
            document_id: MAIN,
            anchor: anchor(quote),
            state,
            created_by: None,
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
            comments: texts
                .iter()
                .map(|(name, words)| Comment {
                    id: Uuid::nil(),
                    author_id: None,
                    author_name: (*name).to_owned(),
                    text: (*words).to_owned(),
                    created_at: Timestamp::UNIX_EPOCH,
                })
                .collect(),
            assignee: None,
            number: i64::try_from(id.as_u128()).unwrap_or(0),
        }
    }

    fn bob() -> Member {
        Member {
            id: Uuid::from_u128(2),
            name: "Bob".to_owned(),
        }
    }

    fn loaded() -> TicketPanel {
        let mut panel = TicketPanel::default();
        panel.open_document(MAIN);
        let _ = panel.update(Message::Toggle, &connection());
        let _ = panel.update(
            Message::Loaded(Ok(vec![
                ticket(
                    QUERY,
                    "fourtwelve",
                    &[("Ann", "Which number?")],
                    TicketState::Open,
                ),
                ticket(FIXED, "Maß", &[("Bob", "Fixed.")], TicketState::Resolved),
            ])),
            &connection(),
        );
        panel
    }

    fn shows(panel: &TicketPanel, words: &str, detached: &[Uuid]) -> bool {
        let localizer = Localizer::english();
        simulator(panel.view(&localizer, detached, Vec::new()))
            .find(words)
            .is_ok()
    }

    fn clicks(panel: &TicketPanel, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(&localizer, &[], Vec::new()));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    #[test]
    fn each_text_of_the_panel_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_hide_button_closes_the_panel() {
        let panel = loaded();
        let mut ui = simulator(panel.view(&Localizer::english(), &[], Vec::new()));

        ui.click(iced_test::selector::id(tool_header::hide_id("tickets")))
            .unwrap();

        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [Message::Toggle]
        ));
    }

    #[test]
    fn the_panel_shows_the_open_tickets_with_their_quote_and_comments() {
        let mut panel = loaded();

        assert!(shows(&panel, "“fourtwelve”", &[]));
        assert!(shows(&panel, "Which number?", &[]));
        assert!(!shows(&panel, "Fixed.", &[]));
        let _ = panel.update(Message::ShowResolved(true), &connection());
        assert!(shows(&panel, "Fixed.", &[]));
        assert_eq!(panel.open_tickets().count(), 1);
    }

    #[test]
    fn a_ticket_with_deleted_text_shows_it() {
        let panel = loaded();

        assert!(shows(
            &panel,
            "The text of this ticket was deleted: “fourtwelve”",
            &[QUERY]
        ));
    }

    #[test]
    fn a_new_ticket_waits_for_its_text_and_then_shows() {
        let mut panel = loaded();
        let mut ui = simulator(panel.view(&Localizer::english(), &[], Vec::new()));
        ui.click(iced_test::selector::id(ADD)).unwrap();
        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [Message::Start]
        ));

        panel.begin(anchor("sheets"));
        assert!(shows(&panel, "“sheets”", &[]));
        assert!(clicks(&panel, "Send").is_empty());
        let _ = panel.update(Message::Draft("Plural?".to_owned()), &connection());
        assert!(matches!(
            clicks(&panel, "Send").as_slice(),
            [Message::Submit]
        ));
        let _ = panel.update(
            Message::Created(Ok(ticket(
                Uuid::from_u128(10),
                "sheets",
                &[("Ann", "Plural?")],
                TicketState::Open,
            ))),
            &connection(),
        );

        assert!(shows(&panel, "Plural?", &[]));
        assert!(!shows(&panel, "Send", &[]));
        assert_eq!(panel.open_tickets().count(), 2);
    }

    #[test]
    fn a_right_click_on_a_ticket_can_resolve_it() {
        let panel = loaded();
        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(&localizer, &[], Vec::new()));

        assert!(right_click(&mut ui, "Which number?"));
        ui.click("Resolve").unwrap();

        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [Message::SetState(QUERY, TicketState::Resolved)]
        ));
    }

    #[test]
    fn a_selected_ticket_takes_a_reply_and_can_be_resolved() {
        let mut panel = loaded();
        assert!(matches!(
            clicks(&panel, "Which number?").as_slice(),
            [Message::Select(QUERY)]
        ));

        let _ = panel.update(Message::Select(QUERY), &connection());
        assert!(clicks(&panel, "Reply").is_empty());
        let mut ui = simulator(panel.view(&Localizer::english(), &[], Vec::new()));
        ui.click(iced_test::selector::id(state_button(QUERY)))
            .unwrap();
        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [Message::SetState(QUERY, TicketState::Resolved)]
        ));
        let _ = panel.update(Message::ReplyDraft("Twelve.".to_owned()), &connection());
        assert!(matches!(
            clicks(&panel, "Reply").as_slice(),
            [Message::Reply]
        ));
        let _ = panel.update(
            Message::Replied(Ok(ticket(
                QUERY,
                "fourtwelve",
                &[("Ann", "Which number?"), ("Bob", "Twelve.")],
                TicketState::Open,
            ))),
            &connection(),
        );

        assert!(shows(&panel, "Twelve.", &[]));
        assert_eq!(panel.reply(), "");
    }

    #[test]
    fn a_change_from_another_person_replaces_or_adds_a_ticket_of_this_document() {
        let mut panel = loaded();

        panel.changed(ticket(QUERY, "fourtwelve", &[], TicketState::Resolved));
        panel.changed(ticket(
            Uuid::from_u128(11),
            "noon",
            &[("Cleo", "Time?")],
            TicketState::Open,
        ));
        panel.changed(Ticket {
            document_id: Uuid::from_u128(99),
            ..ticket(Uuid::from_u128(12), "other", &[], TicketState::Open)
        });

        let open: Vec<&str> = panel
            .open_tickets()
            .map(|ticket| ticket.anchor.quote.as_str())
            .collect();
        assert_eq!(open, ["noon"]);
        assert_eq!(panel.tickets().len(), 3);
    }

    #[test]
    fn a_ticket_shows_its_assignee_and_offers_the_members() {
        let mut panel = loaded();
        let _ = panel.update(Message::Select(QUERY), &connection());
        assert!(!shows(&panel, "Assign to", &[]));

        let _ = panel.update(Message::MembersLoaded(Ok(vec![bob()])), &connection());
        assert!(shows(&panel, "Assign to", &[]));
        assert_eq!(
            panel.choices(&Localizer::english()),
            [
                Choice {
                    id: None,
                    label: "Nobody".to_owned()
                },
                Choice {
                    id: Some(bob().id),
                    label: "Bob".to_owned()
                },
            ]
        );
        panel.changed(Ticket {
            assignee: Some(bob()),
            ..ticket(
                QUERY,
                "fourtwelve",
                &[("Ann", "Which number?")],
                TicketState::Open,
            )
        });

        assert!(!shows(&panel, "Nobody", &[]));
        let _ = panel.update(Message::Select(FIXED), &connection());
        assert!(shows(&panel, "B", &[]));
    }

    #[test]
    fn a_late_answer_for_the_file_before_does_not_come() {
        let mut panel = TicketPanel::default();
        panel.open_document(MAIN);
        let late = panel.load(&connection());

        panel.open_document(Uuid::from_u128(99));

        assert!(crate::testing::run_task(late).is_empty());
    }

    #[test]
    fn only_a_resolved_ticket_has_a_sign() {
        let mut panel = loaded();
        let sign = Icon::Check.unicode().to_string();
        assert!(!shows(&panel, &sign, &[]));

        let _ = panel.update(Message::ShowResolved(true), &connection());

        assert!(shows(&panel, &sign, &[]));
    }

    #[test]
    fn a_ticket_from_the_inbox_opens_the_panel_and_is_selected_when_it_loads() {
        let mut panel = TicketPanel::default();
        panel.reveal(MAIN, FIXED);
        assert!(!panel.is_open());

        panel.open_document(MAIN);
        assert!(panel.is_open());
        let _ = panel.update(
            Message::Loaded(Ok(vec![ticket(
                FIXED,
                "Maß",
                &[("Bob", "Fixed.")],
                TicketState::Resolved,
            )])),
            &connection(),
        );

        assert_eq!(panel.selected, Some(FIXED));
        assert!(panel.show_resolved);
        assert!(shows(&panel, "Fixed.", &[]));
        panel.reveal(MAIN, QUERY);
        assert_eq!(panel.selected, Some(FIXED));
        assert_eq!(panel.wanted, None);
    }

    fn people() -> Vec<Member> {
        ["Bob", "Bob Lee", "Ann Lee", "Zoë"]
            .into_iter()
            .zip(2..)
            .map(|(name, id)| Member {
                id: Uuid::from_u128(id),
                name: name.to_owned(),
            })
            .collect()
    }

    #[test]
    fn a_suggestion_completes_the_mention_in_the_draft_and_in_the_reply() {
        let mut panel = loaded();
        let _ = panel.update(Message::MembersLoaded(Ok(people())), &connection());
        panel.begin(anchor("sheets"));
        let _ = panel.update(Message::Draft("Ask @le".to_owned()), &connection());

        assert!(shows(&panel, "Bob Lee", &[]));
        assert!(matches!(
            clicks(&panel, "Ann Lee").as_slice(),
            [Message::Mention(Field::Draft, words)] if words == "@Ann Lee "
        ));
        let _ = panel.update(
            Message::Mention(Field::Draft, "@Ann Lee ".to_owned()),
            &connection(),
        );
        assert_eq!(panel.draft, "Ask @Ann Lee ");
        assert!(!shows(&panel, "Bob Lee", &[]));

        let _ = panel.update(Message::Select(QUERY), &connection());
        let _ = panel.update(Message::ReplyDraft("@b".to_owned()), &connection());
        let _ = panel.update(
            Message::Mention(Field::Reply, "@Bob ".to_owned()),
            &connection(),
        );
        assert_eq!(panel.reply(), "@Bob ");
    }

    #[test]
    fn a_selected_ticket_shows_its_number_and_the_tickets_that_mention_it() {
        let mut panel = loaded();
        assert!(shows(&panel, "#8", &[]));
        let link = Backlink {
            ticket_id: Uuid::from_u128(14),
            ticket_number: 14,
            document_id: Uuid::from_u128(30),
            project_id: Uuid::from_u128(31),
            path: "chapters/two.typ".to_owned(),
            author_name: "Cleo".to_owned(),
            excerpt: "Same as #8.".to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
        };

        let _ = panel.update(Message::Select(QUERY), &connection());
        assert!(!shows(&panel, "Mentioned in", &[]));
        let _ = panel.update(
            Message::BacklinksLoaded(
                QUERY,
                Ok(MentionedIn {
                    comments: vec![link.clone()],
                    pages: vec![(Uuid::from_u128(7), "Paper: See #12.".to_owned())],
                }),
            ),
            &connection(),
        );

        assert!(shows(&panel, "Mentioned in", &[]));
        assert!(matches!(
            clicks(&panel, "#14 · Cleo: Same as #8.").as_slice(),
            [Message::OpenBacklink(found)] if *found == link
        ));
        assert!(matches!(
            clicks(&panel, "Paper: See #12.").as_slice(),
            [Message::OpenPage(page)] if *page == Uuid::from_u128(7)
        ));
    }

    #[test]
    fn words_that_are_not_sent_stay_when_a_different_place_or_file_opens() {
        let mut panel = loaded();
        panel.begin(anchor("sheets"));
        let _ = panel.update(Message::Draft("Plural?".to_owned()), &connection());

        panel.begin(anchor("paper"));
        assert!(shows(&panel, "“paper”", &[]));
        assert_eq!(panel.draft, "Plural?");
        panel.open_document(Uuid::from_u128(4));

        assert_eq!(panel.waiting(), Some((MAIN, &anchor("paper"))));
        assert_eq!(panel.draft, "Plural?");
        let _ = panel.update(Message::Cancel, &connection());
        assert_eq!((panel.waiting(), panel.draft.as_str()), (None, ""));
    }

    #[test]
    fn each_ticket_keeps_its_own_reply_until_it_is_sent() {
        let mut panel = loaded();
        for (ticket, words) in [(QUERY, "Twelve."), (FIXED, "Thanks.")] {
            let _ = panel.update(Message::Select(ticket), &connection());
            let _ = panel.update(Message::ReplyDraft(words.to_owned()), &connection());
        }

        let _ = panel.update(Message::Select(QUERY), &connection());
        assert_eq!(panel.reply(), "Twelve.");
        let sent = ticket(QUERY, "fourtwelve", &[], TicketState::Open);
        let _ = panel.update(Message::Replied(Ok(sent)), &connection());

        assert_eq!(panel.reply(), "");
        let _ = panel.update(Message::Select(FIXED), &connection());
        assert_eq!(panel.reply(), "Thanks.");
    }

    #[test]
    fn enter_completes_a_name_and_does_not_send_half_of_it() {
        let mut panel = loaded();
        let _ = panel.update(Message::MembersLoaded(Ok(people())), &connection());
        panel.begin(anchor("sheets"));
        let _ = panel.update(Message::Draft("Ask @an".to_owned()), &connection());

        let task = panel.update(Message::Enter(Field::Draft), &connection());

        assert_eq!((task.units(), panel.draft.as_str()), (0, "Ask @Ann Lee "));
        let task = panel.update(Message::Enter(Field::Draft), &connection());
        assert_ne!(task.units(), 0);
    }

    #[test]
    fn the_panel_does_not_say_that_it_is_empty_while_a_person_writes_a_ticket() {
        let mut panel = loaded();
        let _ = panel.update(Message::Loaded(Ok(Vec::new())), &connection());
        assert!(shows(&panel, "This file has no open tickets.", &[]));

        panel.begin(anchor("sheets"));

        assert!(!shows(&panel, "This file has no open tickets.", &[]));
    }

    #[test]
    fn a_queued_ticket_or_reply_clears_its_field() {
        let mut panel = loaded();
        panel.begin(anchor("sheets"));
        let _ = panel.update(Message::Draft("Plural?".to_owned()), &connection());
        let new = Change::NewTicket {
            document: MAIN,
            ticket: NewTicket {
                anchor: anchor("sheets"),
                text: "Plural?".to_owned(),
            },
        };

        let _ = panel.update(Message::Queued(new.into()), &connection());
        assert_eq!(panel.draft, "");
        assert!(!shows(&panel, "Send", &[]));

        let _ = panel.update(Message::Select(QUERY), &connection());
        let _ = panel.update(Message::ReplyDraft("Twelve.".to_owned()), &connection());
        let _ = panel.update(
            Message::Queued(Unsent::from(Change::Comment {
                ticket: QUERY,
                text: "Twelve.".to_owned(),
            })),
            &connection(),
        );
        assert_eq!(panel.reply(), "");
    }

    #[test]
    fn a_refused_ticket_shows_the_problem_and_keeps_the_draft() {
        let mut panel = loaded();
        panel.begin(anchor("sheets"));
        let _ = panel.update(Message::Draft("Plural?".to_owned()), &connection());

        let _ = panel.update(
            Message::Created(Err(Problem::Refused(
                "You do not have the permission for this function.".to_owned(),
            ))),
            &connection(),
        );

        assert!(shows(
            &panel,
            "You do not have the permission for this function.",
            &[]
        ));
        assert_eq!(panel.draft, "Plural?");
    }
}
