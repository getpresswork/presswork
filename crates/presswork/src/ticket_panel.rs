use std::collections::HashMap;
use std::fmt;

use iced::alignment::Vertical;
use iced::widget::{
    button, checkbox, column, container, pick_list, row, scrollable, text, text_input,
};
use iced::{Element, Fill, Task};
use presswork_api::{
    Anchor, Backlink, Member, NewTicket, Patch, Ticket, TicketChange, TicketState,
};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::style::{self, Tone};
use presswork_ui::{font, font_size, size, space as gap};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::offline_queue::{self, Change, Sent};
use crate::server_dialog::{Connection, Problem, problem, problem_text};

const QUOTE_CHARACTERS: usize = 80;
const MAX_MENTION_QUERY: usize = 40;
const MAX_SUGGESTIONS: usize = 5;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 18] = [
    "tickets-mentioned-in",
    "tickets-assignee",
    "tickets-assign",
    "tickets-nobody",
    "tickets-toggle",
    "tickets-title",
    "tickets-add",
    "tickets-loading",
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
    Assign(Uuid, Option<Uuid>),
    Changed(Result<Ticket, Problem>),
    ShowResolved(bool),
    MembersLoaded(Result<Vec<Member>, Problem>),
    Mention(Field, Uuid),
    BacklinksLoaded(Uuid, Result<Vec<Backlink>, Problem>),
    OpenBacklink(Backlink),
    Queued(Change),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    Draft,
    Reply,
}

fn mention_query(text: &str) -> Option<(usize, &str)> {
    let at = text.rfind('@')?;
    if text[..at]
        .chars()
        .next_back()
        .is_some_and(char::is_alphanumeric)
    {
        return None;
    }
    let fragment = &text[at + 1..];
    (!fragment.contains('\n') && fragment.chars().count() <= MAX_MENTION_QUERY)
        .then_some((at, fragment))
}

fn suggestions<'a>(fragment: &str, members: &'a [Member]) -> Vec<&'a Member> {
    let wanted = fragment.to_lowercase();
    let done = wanted.ends_with(' ')
        && members
            .iter()
            .any(|member| member.name.to_lowercase() == wanted.trim_end());
    if done {
        return Vec::new();
    }
    members
        .iter()
        .filter(|member| {
            let name = member.name.to_lowercase();
            name.starts_with(&wanted)
                || name
                    .split_whitespace()
                    .any(|word| word.starts_with(&wanted))
        })
        .take(MAX_SUGGESTIONS)
        .collect()
}

fn complete(text: &mut String, member: &Member) {
    if let Some((at, _)) = mention_query(text) {
        text.truncate(at);
        text.push('@');
        text.push_str(&member.name);
        text.push(' ');
    }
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

#[derive(Debug, Default)]
pub(crate) struct TicketPanel {
    document: Option<Uuid>,
    open: bool,
    tickets: Option<Vec<Ticket>>,
    members: Vec<Member>,
    pending: Option<Anchor>,
    draft: String,
    selected: Option<Uuid>,
    wanted: Option<(Uuid, Uuid)>,
    reply: String,
    show_resolved: bool,
    problem: Option<Problem>,
    organization: Option<Uuid>,
    backlinks: HashMap<Uuid, Vec<Backlink>>,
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
            wanted,
            ..Self::default()
        };
    }

    pub(crate) fn set_organization(&mut self, organization: Option<Uuid>) {
        self.organization = organization;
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
            self.reply.clear();
        }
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
    }

    pub(crate) fn document(&self) -> Option<Uuid> {
        self.document
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open && self.document.is_some()
    }

    pub(crate) fn begin(&mut self, anchor: Anchor) {
        self.open = true;
        self.pending = Some(anchor);
        self.draft.clear();
        self.problem = None;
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

    pub(crate) fn load(&self, connection: &Connection) -> Task<Message> {
        let Some(document) = self.document else {
            return Task::none();
        };
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move { api.tickets(&token, document).await.map_err(problem) },
            Message::Loaded,
        )
    }

    pub(crate) fn update(&mut self, message: Message, connection: &Connection) -> Task<Message> {
        match message {
            Message::Toggle => self.open = !self.open,
            Message::Loaded(Ok(tickets)) => {
                self.tickets = Some(tickets);
                self.select_wanted();
            }
            Message::MembersLoaded(Ok(members)) => self.members = members,
            Message::Mention(field, id) => {
                if let Some(member) = self.members.iter().find(|member| member.id == id) {
                    let text = match field {
                        Field::Draft => &mut self.draft,
                        Field::Reply => &mut self.reply,
                    };
                    complete(text, member);
                }
            }
            Message::Loaded(Err(problem))
            | Message::Created(Err(problem))
            | Message::Replied(Err(problem))
            | Message::Changed(Err(problem))
            | Message::MembersLoaded(Err(problem))
            | Message::BacklinksLoaded(_, Err(problem)) => self.problem = Some(problem),
            Message::Queued(Change::Comment { .. }) => self.reply.clear(),
            Message::Draft(draft) => self.draft = draft,
            Message::Submit => return self.submit(connection),
            Message::Cancel | Message::Queued(Change::NewTicket { .. }) => {
                self.pending = None;
                self.draft.clear();
            }
            Message::Created(Ok(ticket)) => {
                self.pending = None;
                self.draft.clear();
                self.selected = Some(ticket.id);
                self.changed(ticket);
            }
            Message::Select(id) => {
                if self.selected != Some(id) {
                    self.reply.clear();
                }
                self.selected = Some(id);
                return self.load_backlinks(id, connection);
            }
            Message::BacklinksLoaded(id, Ok(backlinks)) => {
                self.backlinks.insert(id, backlinks);
            }
            Message::ReplyDraft(reply) => self.reply = reply,
            Message::Reply => return self.send_reply(connection),
            Message::Replied(Ok(ticket)) => {
                self.reply.clear();
                self.changed(ticket);
            }
            Message::SetState(id, state) => {
                let change = TicketChange {
                    state: Some(state),
                    ..TicketChange::default()
                };
                return self.change(id, change, connection);
            }
            Message::Assign(id, assignee) => {
                let change = TicketChange {
                    assignee_id: assignee.map_or(Patch::Clear, Patch::Set),
                    ..TicketChange::default()
                };
                return self.change(id, change, connection);
            }
            Message::Changed(Ok(ticket)) => self.changed(ticket),
            Message::ShowResolved(show) => self.show_resolved = show,
            Message::Start | Message::OpenBacklink(_) | Message::Queued(_) => {}
        }
        Task::none()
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
                    .map(|reference| reference.backlinks)
                    .map_err(problem)
            },
            move |result| Message::BacklinksLoaded(id, result),
        )
    }

    fn submit(&mut self, connection: &Connection) -> Task<Message> {
        let (Some(document), Some(anchor)) = (self.document, self.pending.clone()) else {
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
        let text = self.reply.trim().to_owned();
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

    pub(crate) fn toggle_button(&self, localizer: &Localizer) -> Element<'_, Message> {
        let count = self.open_tickets().count();
        let mut label = localizer.text("tickets-toggle");
        if count > 0 {
            label = format!("{label} {count}");
        }
        button(
            row![
                icon(Icon::MessageSquareText).size(size::ICON_SMALL),
                text(label).size(font_size::SMALL)
            ]
            .spacing(gap::XS)
            .align_y(Vertical::Center),
        )
        .padding([gap::XXS, gap::S])
        .style(style::tab(self.open))
        .on_press(Message::Toggle)
        .into()
    }

    pub(crate) fn view<'a>(
        &'a self,
        localizer: &Localizer,
        detached: &[Uuid],
    ) -> Element<'a, Message> {
        let header = row![
            text(localizer.text("tickets-title"))
                .font(font::UI_SEMIBOLD)
                .width(Fill),
            button(text(localizer.text("tickets-add")).size(font_size::SMALL))
                .padding([gap::XXS, gap::S])
                .style(style::ghost)
                .on_press(Message::Start),
        ]
        .align_y(Vertical::Center);
        let mut content = column![header].spacing(gap::S);
        if let Some(anchor) = &self.pending {
            content = content.push(self.new_ticket(anchor, localizer));
        }
        if let Some(problem) = &self.problem {
            content = content.push(
                text(problem_text(problem, localizer))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        let shown: Vec<&Ticket> = self
            .tickets()
            .iter()
            .filter(|ticket| self.show_resolved || ticket.state == TicketState::Open)
            .collect();
        let body: Element<'a, Message> = match &self.tickets {
            None => text(localizer.text("tickets-loading"))
                .size(font_size::SMALL)
                .style(style::muted)
                .into(),
            Some(_) if shown.is_empty() => text(localizer.text("tickets-empty"))
                .size(font_size::SMALL)
                .style(style::muted)
                .into(),
            Some(_) => scrollable(
                column(
                    shown
                        .into_iter()
                        .map(|ticket| self.card(ticket, detached.contains(&ticket.id), localizer)),
                )
                .spacing(gap::S),
            )
            .height(Fill)
            .into(),
        };
        content = content.push(body).push(
            checkbox(self.show_resolved)
                .label(localizer.text("tickets-show-resolved"))
                .text_size(font_size::SMALL)
                .on_toggle(Message::ShowResolved),
        );
        container(content)
            .padding([gap::S, gap::S])
            .width(size::PANEL)
            .height(Fill)
            .style(style::chrome)
            .into()
    }

    fn new_ticket<'a>(&'a self, anchor: &'a Anchor, localizer: &Localizer) -> Element<'a, Message> {
        let ready = !self.draft.trim().is_empty();
        column![
            quote(&anchor.quote, false, localizer),
            text_input(&localizer.text("tickets-placeholder"), &self.draft)
                .on_input(Message::Draft)
                .on_submit(Message::Submit)
                .size(font_size::SMALL)
                .padding([gap::XS, gap::S])
                .style(style::field),
            self.suggestion_list(&self.draft, Field::Draft),
            row![
                button(text(localizer.text("tickets-send")).size(font_size::SMALL))
                    .padding([gap::XXS, gap::S])
                    .style(style::primary)
                    .on_press_maybe(ready.then_some(Message::Submit)),
                button(text(localizer.text("tickets-cancel")).size(font_size::SMALL))
                    .padding([gap::XXS, gap::S])
                    .style(style::ghost)
                    .on_press(Message::Cancel),
            ]
            .spacing(gap::XS),
        ]
        .spacing(gap::XS)
        .into()
    }

    fn suggestion_list<'a>(&'a self, typed: &str, field: Field) -> Element<'a, Message> {
        let found: Vec<&Member> = mention_query(typed)
            .into_iter()
            .flat_map(|(_, fragment)| suggestions(fragment, &self.members))
            .collect();
        column(found.into_iter().map(|member| {
            button(
                row![
                    icon(Icon::AtSign).size(size::ICON_SMALL),
                    text(member.name.as_str()).size(font_size::SMALL)
                ]
                .spacing(gap::XS)
                .align_y(Vertical::Center),
            )
            .padding([gap::XXS, gap::S])
            .width(Fill)
            .style(style::ghost)
            .on_press(Message::Mention(field, member.id))
            .into()
        }))
        .into()
    }

    fn card<'a>(
        &'a self,
        ticket: &'a Ticket,
        detached: bool,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let selected = self.selected == Some(ticket.id);
        let mut thread = column![heading(ticket, detached, localizer)].spacing(gap::XS);
        if let Some(assignee) = &ticket.assignee {
            let mut args = FluentArgs::new();
            args.set("name", assignee.name.clone());
            thread = thread.push(
                text(localizer.format("tickets-assignee", &args))
                    .size(font_size::SMALL)
                    .font(font::UI_MEDIUM),
            );
        }
        for comment in &ticket.comments {
            thread = thread.push(
                column![
                    text(comment.author_name.as_str())
                        .font(font::UI_SEMIBOLD)
                        .size(font_size::SMALL),
                    text(comment.text.as_str()).size(font_size::SMALL),
                ]
                .spacing(gap::XXS),
            );
        }
        if !selected {
            return button(thread)
                .padding([gap::XS, gap::S])
                .width(Fill)
                .style(style::list_item(false))
                .on_press(Message::Select(ticket.id))
                .into();
        }
        let ready = !self.reply.trim().is_empty();
        let (label, state) = match ticket.state {
            TicketState::Open => ("tickets-resolve", TicketState::Resolved),
            TicketState::Resolved => ("tickets-reopen", TicketState::Open),
        };
        thread = thread
            .push(
                text_input(&localizer.text("tickets-reply-placeholder"), &self.reply)
                    .on_input(Message::ReplyDraft)
                    .on_submit(Message::Reply)
                    .size(font_size::SMALL)
                    .padding([gap::XS, gap::S])
                    .style(style::field),
            )
            .push(self.suggestion_list(&self.reply, Field::Reply))
            .push(
                row![
                    button(text(localizer.text("tickets-reply")).size(font_size::SMALL))
                        .padding([gap::XXS, gap::S])
                        .style(style::primary)
                        .on_press_maybe(ready.then_some(Message::Reply)),
                    button(text(localizer.text(label)).size(font_size::SMALL))
                        .padding([gap::XXS, gap::S])
                        .style(style::ghost)
                        .on_press(Message::SetState(ticket.id, state)),
                ]
                .spacing(gap::XS),
            );
        if !self.members.is_empty() {
            let choices = self.choices(localizer);
            let current = ticket.assignee.as_ref().and_then(|person| {
                choices
                    .iter()
                    .find(|choice| choice.id == Some(person.id))
                    .cloned()
            });
            let id = ticket.id;
            thread = thread.push(
                row![
                    text(localizer.text("tickets-assign"))
                        .size(font_size::SMALL)
                        .style(style::muted),
                    pick_list(choices, current, move |choice: Choice| {
                        Message::Assign(id, choice.id)
                    })
                    .placeholder(localizer.text("tickets-nobody"))
                    .text_size(font_size::SMALL)
                    .padding([gap::XXS, gap::S])
                    .width(Fill)
                    .style(style::choice)
                    .menu_style(style::choices),
                ]
                .spacing(gap::S)
                .align_y(Vertical::Center),
            );
        }
        thread = thread.push(self.backlink_list(ticket.id, localizer));
        container(thread)
            .padding([gap::XS, gap::S])
            .width(Fill)
            .style(style::popup)
            .into()
    }
}

impl TicketPanel {
    fn backlink_list(&self, ticket: Uuid, localizer: &Localizer) -> Element<'_, Message> {
        let Some(backlinks) = self
            .backlinks
            .get(&ticket)
            .filter(|links| !links.is_empty())
        else {
            return column![].into();
        };
        let mut list = column![
            text(localizer.text("tickets-mentioned-in"))
                .size(font_size::SMALL)
                .font(font::UI_SEMIBOLD)
        ]
        .spacing(gap::XXS);
        for link in backlinks {
            list = list.push(
                button(
                    text(format!(
                        "#{} · {}: {}",
                        link.ticket_number, link.author_name, link.excerpt
                    ))
                    .size(font_size::SMALL),
                )
                .padding([gap::XXS, gap::S])
                .width(Fill)
                .style(style::ghost)
                .on_press(Message::OpenBacklink(link.clone())),
            );
        }
        list.into()
    }
}

fn heading<'a>(ticket: &Ticket, detached: bool, localizer: &Localizer) -> Element<'a, Message> {
    let mut heading = row![].spacing(gap::XS).align_y(Vertical::Center);
    if ticket.number > 0 {
        heading = heading.push(
            text(format!("#{}", ticket.number))
                .size(font_size::SMALL)
                .font(font::UI_SEMIBOLD)
                .style(style::muted),
        );
    }
    heading
        .push(quote(&ticket.anchor.quote, detached, localizer))
        .into()
}

fn quote<'a>(quote: &str, detached: bool, localizer: &Localizer) -> Element<'a, Message> {
    let mut short: String = quote.chars().take(QUOTE_CHARACTERS).collect();
    if quote.chars().count() > QUOTE_CHARACTERS {
        short.push('…');
    }
    let words = if detached {
        let mut args = FluentArgs::new();
        args.set("quote", short);
        localizer.format("tickets-detached", &args)
    } else {
        format!("“{short}”")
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
    use presswork_api::TicketComment;
    use presswork_client::Api;

    use super::*;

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
                .map(|(name, words)| TicketComment {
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
        simulator(panel.view(&localizer, detached))
            .find(words)
            .is_ok()
    }

    fn clicks(panel: &TicketPanel, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(&localizer, &[]));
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
        assert!(matches!(clicks(&panel, "Add").as_slice(), [Message::Start]));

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
    fn a_selected_ticket_takes_a_reply_and_can_be_resolved() {
        let mut panel = loaded();
        assert!(matches!(
            clicks(&panel, "Which number?").as_slice(),
            [Message::Select(QUERY)]
        ));

        let _ = panel.update(Message::Select(QUERY), &connection());
        assert!(clicks(&panel, "Reply").is_empty());
        assert!(matches!(
            clicks(&panel, "Resolve").as_slice(),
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
        assert_eq!(panel.reply, "");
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

        assert!(shows(&panel, "Assigned to Bob", &[]));
        let _ = panel.update(Message::Select(FIXED), &connection());
        assert!(shows(&panel, "Assigned to Bob", &[]));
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
    fn a_mention_query_is_the_text_after_the_last_free_at_sign() {
        assert_eq!(mention_query("Ask @Bo"), Some((4, "Bo")));
        assert_eq!(mention_query("@"), Some((0, "")));
        assert_eq!(mention_query("(@Zo"), Some((1, "Zo")));
        assert_eq!(mention_query("ann@bob"), None);
        assert_eq!(mention_query("No sign"), None);
        assert_eq!(mention_query("@Bob\nnext"), None);
        assert_eq!(mention_query(&format!("@{}", "x".repeat(41))), None);
    }

    #[test]
    fn suggestions_match_the_start_of_a_name_or_of_one_of_its_words() {
        let members = people();
        let names = |fragment: &str| -> Vec<String> {
            suggestions(fragment, &members)
                .into_iter()
                .map(|member| member.name.clone())
                .collect()
        };

        assert_eq!(names("bo"), ["Bob", "Bob Lee"]);
        assert_eq!(names("LEE"), ["Bob Lee", "Ann Lee"]);
        assert_eq!(names("zo"), ["Zoë"]);
        assert_eq!(names("Bob L"), ["Bob Lee"]);
        assert_eq!(names("Bob "), Vec::<String>::new());
        assert_eq!(names("x"), Vec::<String>::new());
        assert_eq!(names("").len(), 4);
    }

    #[test]
    fn a_suggestion_completes_the_mention_in_the_draft_and_in_the_reply() {
        let mut panel = loaded();
        let _ = panel.update(Message::MembersLoaded(Ok(people())), &connection());
        panel.begin(anchor("sheets"));
        let _ = panel.update(Message::Draft("Ask @le".to_owned()), &connection());
        let ann = Uuid::from_u128(4);

        assert!(shows(&panel, "Bob Lee", &[]));
        assert!(matches!(
            clicks(&panel, "Ann Lee").as_slice(),
            [Message::Mention(Field::Draft, id)] if *id == ann
        ));
        let _ = panel.update(Message::Mention(Field::Draft, ann), &connection());
        assert_eq!(panel.draft, "Ask @Ann Lee ");
        assert!(!shows(&panel, "Bob Lee", &[]));

        let _ = panel.update(Message::Select(QUERY), &connection());
        let _ = panel.update(Message::ReplyDraft("@b".to_owned()), &connection());
        let _ = panel.update(
            Message::Mention(Field::Reply, Uuid::from_u128(2)),
            &connection(),
        );
        assert_eq!(panel.reply, "@Bob ");
        let _ = panel.update(
            Message::Mention(Field::Reply, Uuid::from_u128(99)),
            &connection(),
        );
        assert_eq!(panel.reply, "@Bob ");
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
            Message::BacklinksLoaded(QUERY, Ok(vec![link.clone()])),
            &connection(),
        );

        assert!(shows(&panel, "Mentioned in", &[]));
        assert!(matches!(
            clicks(&panel, "#14 · Cleo: Same as #8.").as_slice(),
            [Message::OpenBacklink(found)] if *found == link
        ));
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

        let _ = panel.update(Message::Queued(new), &connection());
        assert_eq!(panel.draft, "");
        assert!(!shows(&panel, "Send", &[]));

        let _ = panel.update(Message::Select(QUERY), &connection());
        let _ = panel.update(Message::ReplyDraft("Twelve.".to_owned()), &connection());
        let _ = panel.update(
            Message::Queued(Change::Comment {
                ticket: QUERY,
                text: "Twelve.".to_owned(),
            }),
            &connection(),
        );
        assert_eq!(panel.reply, "");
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
