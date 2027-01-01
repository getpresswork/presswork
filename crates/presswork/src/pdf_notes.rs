use std::collections::HashMap;

use iced::advanced::widget::operate;
use iced::alignment::Vertical;
use iced::widget::text_editor::{self, Content};
use iced::widget::{Id, button, column, container, operation, row, rule, space, tooltip};
use iced::{Element, Fill, Point, Shrink, Task};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use presswork_api::{Annotation, AnnotationChange, AnnotationReply, NewAnnotation, PageArea};
use presswork_i18n::dates;
use presswork_ui::context_menu::Entry;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::reveal::reveal;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{checkbox, scrollable, small_button, text, text_input};
use presswork_ui::{font_size, size, space as gap};
use uuid::Uuid;

use crate::author::byline;
use crate::chrome;
use crate::confirm::{self, Asked};
use crate::i18n::{FluentArgs, Localizer};
use crate::right_click::{self, entry};
use crate::server_dialog::{Connection, Problem, problem, problem_text};

pub(crate) const PANEL_WIDTH: f32 = 320.0;
const FIELD_HEIGHT: f32 = 96.0;
const SHOWN_QUOTE: usize = 160;
const CARD_WIDTH: f32 = 320.0;
const CARD_CHARACTERS: usize = 600;
const CARD_REPLIES: usize = 3;
pub(crate) const NOTE_FIELD: &str = "reader-note-field";
const REPLY_FIELD: &str = "reader-reply-field";
const LIST: &str = "reader-notes-list";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 23] = [
    "reader-highlight",
    "reader-comment",
    "reader-notes",
    "notes-empty",
    "notes-page",
    "notes-private",
    "notes-write",
    "notes-edit",
    "notes-open",
    "notes-share",
    "notes-unshare",
    "notes-share-new",
    "notes-delete",
    "notes-delete-confirm",
    "notes-cite",
    "notes-save",
    "notes-cancel",
    "notes-placeholder",
    "notes-reply",
    "notes-reply-placeholder",
    "notes-reply-delete",
    "notes-replies",
    "notes-more-replies",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Result<Vec<Annotation>, Problem>),
    /// A new mark. A comment also opens the field for its text.
    Added(Result<Annotation, Problem>, bool),
    Changed(Result<Annotation, Problem>),
    /// The server did not get this text, so the person can send it again.
    NotSaved(Uuid, String, Problem),
    Deleted(Uuid, Result<(), Problem>),
    Toggle,
    Select(Uuid),
    Edit(Uuid),
    Text(text_editor::Action),
    ShareText(bool),
    Save,
    Cancel,
    Share(Uuid, bool),
    Delete(Uuid),
    DeleteReply(Uuid, Uuid),
    Keep,
    Cite(Uuid),
    ReplyText(Uuid, String),
    Reply(Uuid),
    Replied(Uuid, Result<Annotation, Problem>),
}

#[derive(Debug)]
struct Editing {
    id: Uuid,
    content: Content,
    shared: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Notes {
    connection: Option<Connection>,
    edition: Uuid,
    list: Vec<Annotation>,
    loaded: bool,
    open: bool,
    selected: Option<Uuid>,
    /// The note that a notice of the inbox opens as soon as the list is here.
    wanted: Option<Uuid>,
    editing: Option<Editing>,
    replies: HashMap<Uuid, String>,
    sending: Option<Uuid>,
    problem: Option<Problem>,
    asked: Asked,
}

impl Notes {
    pub(crate) fn load(&mut self, edition: Uuid, connection: &Connection) -> Task<Message> {
        self.connection = Some(connection.clone());
        self.edition = edition;
        self.reload()
    }

    /// Gets the notes again after a change by another person. A text in work stays.
    pub(crate) fn reload(&self) -> Task<Message> {
        let Some(Connection { api, token, .. }) = self.connection.clone() else {
            return Task::none();
        };
        let edition = self.edition;
        Task::perform(
            async move { api.annotations(&token, edition).await.map_err(problem) },
            Message::Loaded,
        )
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn find(&self, id: Uuid) -> Option<&Annotation> {
        self.list.iter().find(|note| note.id == id)
    }

    pub(crate) fn count(&self) -> usize {
        self.list.len()
    }

    pub(crate) fn selected(&self) -> Option<&Annotation> {
        self.find(self.selected?)
    }

    pub(crate) fn is_selected(&self, note: &Annotation) -> bool {
        self.selected == Some(note.id)
    }

    pub(crate) fn on_page(&self, page: usize) -> impl Iterator<Item = &Annotation> {
        self.list.iter().filter(move |note| place_of(note) == page)
    }

    pub(crate) fn note_at(&self, page: usize, place: Point) -> Option<Uuid> {
        self.on_page(page)
            .find(|note| note.areas.iter().any(|area| contains(area, place)))
            .map(|note| note.id)
    }

    pub(crate) fn deselect(&mut self) {
        self.selected = None;
        self.asked.cancel();
    }

    /// Opens the note now, or as soon as the list of the notes is here.
    pub(crate) fn want(&mut self, id: Uuid) -> Option<Message> {
        if self.find(id).is_some() {
            return Some(Message::Select(id));
        }
        self.open = true;
        self.wanted = Some(id);
        None
    }

    pub(crate) fn take_wanted(&mut self) -> Option<Message> {
        let id = self.wanted.filter(|_| self.loaded)?;
        self.wanted = None;
        self.find(id).map(|note| Message::Select(note.id))
    }

    pub(crate) fn is_loaded(&self) -> bool {
        self.loaded
    }

    pub(crate) fn is_editing(&self) -> bool {
        self.editing.is_some()
    }

    pub(crate) fn add(
        &mut self,
        page: usize,
        areas: Vec<PageArea>,
        quote: String,
        is_comment: bool,
    ) -> Task<Message> {
        let Some(Connection { api, token, .. }) = self.connection.clone() else {
            return Task::none();
        };
        if areas.is_empty() {
            return Task::none();
        }
        self.problem = None;
        let new = private_note(page, areas, quote);
        let edition = self.edition;
        Task::perform(
            async move {
                api.add_annotation(&token, edition, &new)
                    .await
                    .map_err(problem)
            },
            move |added| Message::Added(added, is_comment),
        )
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(Ok(list)) => {
                self.list = list;
                self.loaded = true;
                self.arrange();
            }
            Message::Added(Ok(note), is_comment) => {
                let id = note.id;
                self.list.retain(|known| known.id != id);
                self.list.push(note);
                self.arrange();
                self.selected = Some(id);
                if is_comment {
                    return Task::batch([self.edit(id), self.show_selected()]);
                }
            }
            Message::Changed(Ok(note)) => self.replace(note),
            Message::Deleted(id, Ok(())) => self.list.retain(|note| note.id != id),
            Message::Replied(id, answer) => {
                self.sending = None;
                match answer {
                    Ok(note) => {
                        self.replies.remove(&id);
                        self.replace(note);
                        return self.show_selected();
                    }
                    Err(problem) => self.problem = Some(problem),
                }
            }
            Message::NotSaved(id, words, problem) => {
                self.problem = Some(problem);
                return self.give_back(id, &words);
            }
            Message::Loaded(Err(problem))
            | Message::Added(Err(problem), _)
            | Message::Changed(Err(problem))
            | Message::Deleted(_, Err(problem)) => {
                self.loaded = true;
                self.problem = Some(problem);
            }
            Message::Toggle => {
                self.open = !self.open;
                return self.show_selected();
            }
            Message::Select(id) => {
                self.open = true;
                self.selected = Some(id);
                self.asked.cancel();
                self.forget_unchanged_text();
                return self.show_selected();
            }
            Message::Edit(id) => {
                let saved = self.save();
                return Task::batch([saved, self.edit(id), self.show_selected()]);
            }
            Message::Text(action) => {
                if let Some(editing) = &mut self.editing {
                    editing.content.perform(action);
                }
            }
            Message::ShareText(shared) => {
                if let Some(editing) = &mut self.editing {
                    editing.shared = shared;
                }
            }
            Message::Save => return self.save(),
            Message::Cancel => self.editing = None,
            Message::Cite(_) => {}
            Message::Share(id, shared) => {
                let change = AnnotationChange {
                    note: None,
                    shared: Some(shared),
                };
                return self.change(id, change);
            }
            Message::Delete(id) => {
                self.open = true;
                self.selected = Some(id);
                if self.asked.confirms(id) {
                    return self.delete(id);
                }
                return self.show_selected();
            }
            Message::DeleteReply(id, reply) => {
                if self.asked.confirms(reply) {
                    return self.delete_reply(id, reply);
                }
            }
            Message::Keep => self.asked.cancel(),
            Message::ReplyText(id, words) => {
                self.replies.insert(id, words);
            }
            Message::Reply(id) => return self.reply(id),
        }
        Task::none()
    }

    fn give_back(&mut self, id: Uuid, words: &str) -> Task<Message> {
        if self.is_editing() {
            return Task::none();
        }
        let edit = self.edit(id);
        if let Some(editing) = &mut self.editing {
            editing.content = Content::with_text(words);
        }
        edit
    }

    fn arrange(&mut self) {
        self.list.sort_by(|one, other| {
            let top = |note: &Annotation| note.areas.first().map_or(0.0, |area| area.y);
            one.page
                .cmp(&other.page)
                .then(top(one).total_cmp(&top(other)))
        });
    }

    fn replace(&mut self, note: Annotation) {
        if let Some(known) = self.list.iter_mut().find(|known| known.id == note.id) {
            *known = note;
        }
    }

    fn show_selected(&self) -> Task<Message> {
        match self.selected.filter(|_| self.open) {
            Some(id) => operate(reveal(Id::new(LIST), row_id(id))),
            None => Task::none(),
        }
    }

    /// A click on a different note keeps the text in the field, except if it did not change.
    fn forget_unchanged_text(&mut self) {
        let is_same = self.editing.as_ref().is_some_and(|editing| {
            self.find(editing.id)
                .is_none_or(|note| note.note == editing.content.text().trim())
        });
        if is_same {
            self.editing = None;
        }
    }

    fn edit(&mut self, id: Uuid) -> Task<Message> {
        let Some(note) = self.find(id).filter(|note| note.own) else {
            return Task::none();
        };
        self.editing = Some(Editing {
            id,
            content: Content::with_text(&note.note),
            shared: note.shared,
        });
        self.open = true;
        self.selected = Some(id);
        operation::focus(NOTE_FIELD)
    }

    fn save(&mut self) -> Task<Message> {
        let Some(editing) = self.editing.take() else {
            return Task::none();
        };
        let Some(known) = self.find(editing.id) else {
            return Task::none();
        };
        let note = editing.content.text().trim().to_owned();
        let change = AnnotationChange {
            note: (known.note != note).then_some(note),
            shared: (known.shared != editing.shared).then_some(editing.shared),
        };
        if change.note.is_none() && change.shared.is_none() {
            return Task::none();
        }
        let (id, words) = (editing.id, editing.content.text());
        self.change(id, change).map(move |changed| match changed {
            Message::Changed(Err(problem)) => Message::NotSaved(id, words.clone(), problem),
            changed => changed,
        })
    }

    fn change(&mut self, id: Uuid, change: AnnotationChange) -> Task<Message> {
        let Some(Connection { api, token, .. }) = self.connection.clone() else {
            return Task::none();
        };
        self.problem = None;
        Task::perform(
            async move {
                api.change_annotation(&token, id, &change)
                    .await
                    .map_err(problem)
            },
            Message::Changed,
        )
    }

    fn delete(&mut self, id: Uuid) -> Task<Message> {
        let Some(Connection { api, token, .. }) = self.connection.clone() else {
            return Task::none();
        };
        self.problem = None;
        self.editing = None;
        Task::perform(
            async move { api.delete_annotation(&token, id).await.map_err(problem) },
            move |result| Message::Deleted(id, result),
        )
    }

    fn reply_words(&self, id: Uuid) -> &str {
        self.replies.get(&id).map_or("", String::as_str)
    }

    fn reply(&mut self, id: Uuid) -> Task<Message> {
        let words = self.reply_words(id).trim().to_owned();
        let Some(Connection { api, token, .. }) = self.connection.clone() else {
            return Task::none();
        };
        if words.is_empty() || self.sending.is_some() {
            return Task::none();
        }
        self.problem = None;
        self.sending = Some(id);
        Task::perform(
            async move {
                api.reply_to_annotation(&token, id, words)
                    .await
                    .map_err(problem)
            },
            move |answer| Message::Replied(id, answer),
        )
    }

    fn delete_reply(&mut self, id: Uuid, reply: Uuid) -> Task<Message> {
        let Some(Connection { api, token, .. }) = self.connection.clone() else {
            return Task::none();
        };
        self.problem = None;
        Task::perform(
            async move {
                api.delete_annotation_reply(&token, id, reply)
                    .await
                    .map_err(problem)
            },
            Message::Changed,
        )
    }

    pub(crate) fn view<'a>(
        &'a self,
        label: impl Fn(usize) -> String,
        can_cite: bool,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        if !self.loaded {
            return container(skeleton(4).view())
                .padding(gap::S)
                .height(Fill)
                .into();
        }
        let mut content = column![].spacing(gap::XS);
        if let Some(problem) = &self.problem {
            content = content.push(
                text(problem_text(problem, localizer))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        if self.list.is_empty() {
            content = content.push(muted(localizer.text("notes-empty")));
        }
        for note in &self.list {
            content = content
                .push(self.note_view(note, &label(place_of(note)), can_cite, localizer))
                .push(rule::horizontal(1).style(style::hairline));
        }
        container(scrollable(content.padding(gap::S).width(Fill)).id(LIST))
            .width(Fill)
            .height(Fill)
            .into()
    }

    fn note_view<'a>(
        &'a self,
        note: &'a Annotation,
        page: &str,
        can_cite: bool,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let selected = self.is_selected(note);
        let editing = self
            .editing
            .as_ref()
            .filter(|editing| editing.id == note.id);
        let mut args = FluentArgs::new();
        args.set("page", page.to_owned());
        let about = row![
            author(
                note.author_id,
                &note.author_name,
                note.created_at,
                localizer
            ),
            space::horizontal(),
        ]
        .push((!note.shared).then(|| {
            chrome::tip(
                icon(Icon::Lock).size(size::ICON_SMALL).style(style::muted),
                localizer.text("notes-private"),
                tooltip::Position::Left,
            )
        }))
        .push(muted(localizer.format("notes-page", &args)))
        .spacing(gap::XS)
        .align_y(Vertical::Center);
        let mut words =
            column![about, muted(shortened(&note.quote, SHOWN_QUOTE))].spacing(gap::XXS);
        if editing.is_none() && !note.note.is_empty() {
            words = words.push(text(note.note.as_str()));
        }
        if !selected && !note.replies.is_empty() {
            words = words.push(muted(replies_text(note.replies.len(), localizer)));
        }
        let entry = button(words)
            .width(Fill)
            .padding([gap::XS, gap::S])
            .style(style::list_item(selected))
            .on_press(Message::Select(note.id));
        let mut view = column![entry].spacing(gap::S);
        if let Some(editing) = editing {
            view = view.push(inset(field(editing, localizer)));
        }
        if selected {
            for reply in &note.replies {
                view = view.push(inset(self.reply_view(note.id, reply, localizer)));
            }
            if editing.is_none() {
                view = view
                    .push(self.reply_field(note, localizer))
                    .push(self.actions(note, can_cite, localizer));
            }
        }
        container(view).id(row_id(note.id)).into()
    }

    fn reply_view<'a>(
        &self,
        note: Uuid,
        reply: &'a AnnotationReply,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let delete = Message::DeleteReply(note, reply.id);
        let about = row![
            author(
                reply.author_id,
                &reply.author_name,
                reply.created_at,
                localizer
            ),
            space::horizontal(),
        ]
        .push(reply.own.then(|| {
            chrome::tip(
                button(icon(Icon::Trash2).size(size::ICON_SMALL))
                    .padding(gap::XXS)
                    .style(style::ghost)
                    .on_press(delete.clone()),
                localizer.text("notes-reply-delete"),
                tooltip::Position::Left,
            )
        }))
        .align_y(Vertical::Center);
        let question = self.asked.is(reply.id).then(|| {
            confirm::question(
                localizer,
                localizer.text("notes-reply-delete"),
                delete,
                Message::Keep,
            )
        });
        column![about, text(reply.text.as_str())]
            .push(question)
            .spacing(gap::XXS)
            .into()
    }

    /// A mark without a comment gets a comment first, and only its author can write it.
    fn reply_field<'a>(
        &'a self,
        note: &Annotation,
        localizer: &Localizer,
    ) -> Option<Element<'a, Message>> {
        if note.note.is_empty() && note.replies.is_empty() && note.own {
            return None;
        }
        let id = note.id;
        let words = self.reply_words(id);
        let is_ready = !words.trim().is_empty() && self.sending.is_none();
        let input = text_input(&localizer.text("notes-reply-placeholder"), words)
            .id(REPLY_FIELD)
            .on_input(move |words| Message::ReplyText(id, words))
            .on_submit(Message::Reply(id))
            .size(font_size::SMALL)
            .padding([gap::XS, gap::S])
            .style(style::field);
        let send = small_button(localizer.text("notes-reply"), style::primary)
            .on_press_maybe(is_ready.then_some(Message::Reply(id)));
        Some(inset(
            row![input, send]
                .spacing(gap::XS)
                .align_y(Vertical::Center)
                .into(),
        ))
    }

    fn actions<'a>(
        &self,
        note: &Annotation,
        can_cite: bool,
        localizer: &Localizer,
    ) -> Option<Element<'a, Message>> {
        if self.asked.is(note.id) {
            return Some(inset(confirm::question(
                localizer,
                localizer.text("notes-delete-confirm"),
                Message::Delete(note.id),
                Message::Keep,
            )));
        }
        let commands = commands(note, can_cite);
        if commands.is_empty() {
            return None;
        }
        let buttons = commands.into_iter().map(|(_, id, message)| {
            small_button(localizer.text(id), style::link)
                .on_press(message)
                .into()
        });
        Some(row(buttons).spacing(gap::XXS).wrap().into())
    }

    /// The commands for a right-click on the mark of a note.
    pub(crate) fn entries(
        &self,
        id: Uuid,
        can_cite: bool,
        localizer: &Localizer,
    ) -> Vec<Entry<Message>> {
        let Some(note) = self.find(id) else {
            return Vec::new();
        };
        let mut entries = Vec::new();
        if !note.note.is_empty() || !note.replies.is_empty() {
            let open = Message::Select(id);
            entries.push(entry(
                localizer,
                Icon::MessageSquareText,
                "notes-open",
                open,
            ));
        }
        for (icon, words, message) in commands(note, can_cite) {
            entries.push(entry(localizer, icon, words, message));
        }
        entries
    }
}

/// The comment and its last answers, for the pointer on a mark.
pub(crate) fn card<'a, M: 'a>(
    note: &'a Annotation,
    localizer: &Localizer,
) -> Option<Element<'a, M>> {
    if note.note.is_empty() && note.replies.is_empty() {
        return None;
    }
    let part = |person: Option<Uuid>, name: &'a str, at: Timestamp, words: &str| {
        column![
            author(person, name, at, localizer),
            text(shortened(words, CARD_CHARACTERS))
        ]
        .spacing(gap::XXS)
    };
    let mut card = column![part(
        note.author_id,
        &note.author_name,
        note.created_at,
        &note.note
    )];
    let hidden = note.replies.len().saturating_sub(CARD_REPLIES);
    if hidden > 0 {
        let mut args = FluentArgs::new();
        args.set("count", hidden);
        card = card.push(muted(localizer.format("notes-more-replies", &args)));
    }
    for reply in &note.replies[hidden..] {
        card = card.push(part(
            reply.author_id,
            &reply.author_name,
            reply.created_at,
            &reply.text,
        ));
    }
    Some(
        container(card.spacing(gap::S))
            .max_width(CARD_WIDTH)
            .width(Shrink)
            .padding(gap::M)
            .style(style::popup)
            .into(),
    )
}

type Command = (Icon, &'static str, Message);

fn commands(note: &Annotation, can_cite: bool) -> Vec<Command> {
    let mut commands = Vec::new();
    if can_cite {
        commands.push((Icon::Quote, "notes-cite", Message::Cite(note.id)));
    }
    if note.own {
        let words = if note.note.is_empty() {
            "notes-write"
        } else {
            "notes-edit"
        };
        let share = if note.shared {
            (Icon::Lock, "notes-unshare")
        } else {
            (Icon::Users, "notes-share")
        };
        commands.push((Icon::Pencil, words, Message::Edit(note.id)));
        commands.push((share.0, share.1, Message::Share(note.id, !note.shared)));
        commands.push((Icon::Trash2, "notes-delete", Message::Delete(note.id)));
    }
    commands
}

fn row_id(note: Uuid) -> Id {
    Id::from(format!("reader-note-{note}"))
}

fn muted<'a, M: 'a>(words: String) -> Element<'a, M> {
    text(words)
        .size(font_size::SMALL)
        .style(style::muted)
        .into()
}

fn author<'a, M: 'a>(
    person: Option<Uuid>,
    name: &'a str,
    at: Timestamp,
    localizer: &Localizer,
) -> Element<'a, M> {
    let time = dates::day_and_time(localizer, at, Timestamp::now(), &TimeZone::system());
    byline(person, name, time).into()
}

/// Puts the parts below a note in line with its text.
fn inset(content: Element<'_, Message>) -> Element<'_, Message> {
    container(content).padding([0.0, gap::S]).width(Fill).into()
}

fn replies_text(count: usize, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    args.set("count", count);
    localizer.format("notes-replies", &args)
}

fn field<'a>(editing: &'a Editing, localizer: &Localizer) -> Element<'a, Message> {
    let share = checkbox(editing.shared)
        .label(localizer.text("notes-share-new"))
        .text_size(font_size::SMALL)
        .on_toggle(Message::ShareText);
    let buttons = row![
        share,
        space::horizontal(),
        small_button(localizer.text("notes-cancel"), style::ghost).on_press(Message::Cancel),
        small_button(localizer.text("notes-save"), style::primary).on_press(Message::Save),
    ]
    .spacing(gap::XS)
    .align_y(Vertical::Center);
    column![
        right_click::text_area(
            iced::widget::text_editor(&editing.content)
                .id(Id::new(NOTE_FIELD))
                .placeholder(localizer.text("notes-placeholder"))
                .on_action(Message::Text)
                .height(FIELD_HEIGHT)
                .padding(gap::S)
                .style(style::area_or_error(true)),
            &editing.content
        ),
        buttons,
    ]
    .spacing(gap::XS)
    .into()
}

pub(crate) fn place_of(note: &Annotation) -> usize {
    usize::try_from(note.page).map_or(0, |page| page.saturating_sub(1))
}

fn contains(area: &PageArea, place: Point) -> bool {
    (area.x..=area.x + area.width).contains(&place.x)
        && (area.y..=area.y + area.height).contains(&place.y)
}

fn shortened(words: &str, most: usize) -> String {
    let mut short: String = words.chars().take(most).collect();
    if words.chars().count() > most {
        short.push('…');
    }
    short
}

fn private_note(page: usize, areas: Vec<PageArea>, quote: String) -> NewAnnotation {
    NewAnnotation {
        page: u32::try_from(page + 1).unwrap_or(u32::MAX),
        areas,
        quote,
        note: String::new(),
        shared: false,
    }
}

#[cfg(test)]
mod tests {
    use iced_test::{Simulator, simulator};
    use presswork_client::Api;

    use super::*;
    use crate::testing::{Route, run_task, serve};

    const EDITION: Uuid = Uuid::from_u128(9);
    const MINE: Uuid = Uuid::from_u128(1);
    const THEIRS: Uuid = Uuid::from_u128(2);

    fn note(id: Uuid, page: u32, own: bool) -> Annotation {
        Annotation {
            id,
            edition_id: EDITION,
            page,
            areas: vec![PageArea {
                x: 10.0,
                y: 20.0,
                width: 80.0,
                height: 12.0,
            }],
            quote: "Good paper".to_owned(),
            note: "Check this.".to_owned(),
            shared: !own,
            own,
            author_id: None,
            author_name: if own { "Ann" } else { "Bob" }.to_owned(),
            created_at: "2026-12-21T14:03:00Z".parse().unwrap(),
            replies: Vec::new(),
        }
    }

    fn connection(server: &str) -> Connection {
        Connection {
            api: Api::new(server).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn loaded(server: &str) -> Notes {
        let mut notes = Notes::default();
        let _ = notes.load(EDITION, &connection(server));
        let _ = notes.update(Message::Loaded(Ok(vec![
            note(THEIRS, 3, false),
            note(MINE, 1, true),
        ])));
        notes
    }

    fn view<'a>(notes: &'a Notes, localizer: &Localizer) -> Element<'a, Message> {
        notes.view(|page| (page + 1).to_string(), true, localizer)
    }

    fn shows(notes: &Notes, words: &str) -> bool {
        simulator(view(notes, &Localizer::english()))
            .find(words)
            .is_ok()
    }

    #[test]
    fn each_text_of_the_notes_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_notes_show_in_the_sequence_of_the_pages() {
        let notes = loaded("http://127.0.0.1:1");

        let pages: Vec<u32> = notes.list.iter().map(|note| note.page).collect();
        assert_eq!(pages, [1, 3]);
        for words in ["Page 1", "Page 3", "Bob", "Good paper", "Check this."] {
            assert!(shows(&notes, words), "{words}");
        }
        assert_eq!(notes.on_page(0).count(), 1);
        assert_eq!(notes.on_page(1).count(), 0);
        let mut empty = Notes::default();
        let words = "Select text on a page, then click Highlight or Comment. The notes that your team shares show here too.";
        assert!(!shows(&empty, words), "the list is not here yet");
        let _ = empty.update(Message::Loaded(Ok(Vec::new())));
        assert!(shows(&empty, words));
    }

    #[test]
    fn a_click_on_a_highlight_selects_its_note() {
        let mut notes = loaded("http://127.0.0.1:1");
        let select = |notes: &mut Notes, page| {
            let note = notes.note_at(page, Point::new(50.0, 25.0)).unwrap();
            let _ = notes.update(Message::Select(note));
        };

        select(&mut notes, 0);
        assert_eq!(notes.selected, Some(MINE));
        assert!(shows(&notes, "Delete"));

        select(&mut notes, 2);
        assert_eq!(notes.selected, Some(THEIRS));
        assert!(!shows(&notes, "Delete"));
        assert!(shows(&notes, "Cite"));

        assert_eq!(notes.note_at(2, Point::new(5.0, 5.0)), None);
        notes.deselect();
        assert_eq!(notes.selected, None);
    }

    fn after_add(is_comment: bool) -> (Notes, Uuid) {
        let mut added = note(Uuid::from_u128(7), 2, true);
        added.note.clear();
        let base = serve(vec![Route::json(
            &format!("POST /api/v1/editions/{EDITION}/annotations"),
            &serde_json::to_value(&added).unwrap(),
        )]);
        let mut notes = loaded(&base);
        let task = notes.add(1, added.areas.clone(), added.quote.clone(), is_comment);
        for message in run_task(task) {
            let _ = notes.update(message);
        }
        assert_eq!(notes.count(), 3);
        (notes, added.id)
    }

    #[test]
    fn a_new_comment_goes_to_the_server_and_opens_its_field() {
        let (mut notes, id) = after_add(true);

        assert!(notes.is_open());
        assert_eq!(notes.selected, Some(id));
        assert!(notes.is_editing());
        assert!(shows(&notes, "Save"));
        let _ = notes.update(Message::Cancel);
        assert!(!notes.is_editing());
    }

    #[test]
    fn a_new_highlight_does_not_open_the_notes() {
        let (notes, id) = after_add(false);

        assert!(!notes.is_open());
        assert!(!notes.is_editing());
        let localizer = Localizer::english();
        let mark = notes.find(id).unwrap();
        assert!(card::<Message>(mark, &localizer).is_none());
        let words = localizer.text("notes-write");
        let mut ui: Simulator<'_, Message> = simulator(column(
            notes
                .entries(id, true, &localizer)
                .into_iter()
                .map(|entry| text(entry.words().to_owned()).into()),
        ));
        assert!(ui.find(words).is_ok());
        assert!(ui.find(localizer.text("notes-open")).is_err());
    }

    fn reply(id: u128, words: &str, own: bool) -> AnnotationReply {
        AnnotationReply {
            author_id: None,
            id: Uuid::from_u128(id),
            author_name: if own { "Ann" } else { "Bob" }.to_owned(),
            text: words.to_owned(),
            own,
            created_at: "2026-12-22T09:00:00Z".parse().unwrap(),
        }
    }

    #[test]
    fn a_reply_goes_to_the_server_and_leaves_the_field() {
        let mut answered = note(THEIRS, 3, false);
        answered.replies = vec![reply(4, "The paper is dry.", true)];
        let base = serve(vec![Route::json(
            &format!("POST /api/v1/annotations/{THEIRS}/replies"),
            &serde_json::to_value(&answered).unwrap(),
        )]);
        let mut notes = loaded(&base);
        let _ = notes.update(Message::Select(THEIRS));
        assert_eq!(run_task(notes.update(Message::Reply(THEIRS))).len(), 0);
        let words = "The paper is dry.".to_owned();
        let _ = notes.update(Message::ReplyText(THEIRS, words));

        let send = notes.update(Message::Reply(THEIRS));
        assert_eq!(notes.reply_words(THEIRS), "The paper is dry.");
        assert_eq!(run_task(notes.update(Message::Reply(THEIRS))).len(), 0);
        for message in run_task(send) {
            let _ = notes.update(message);
        }

        assert_eq!(notes.reply_words(THEIRS), "");
        assert!(shows(&notes, "The paper is dry."));
        notes.deselect();
        assert!(!shows(&notes, "The paper is dry."));
        assert!(shows(&notes, "1 reply"));
    }

    #[test]
    fn a_reply_that_does_not_arrive_stays_in_the_field() {
        let mut notes = loaded("http://127.0.0.1:1");
        let _ = notes.update(Message::Select(THEIRS));
        let _ = notes.update(Message::ReplyText(THEIRS, "Dry.".to_owned()));

        let send = notes.update(Message::Reply(THEIRS));
        for message in run_task(send) {
            let _ = notes.update(message);
        }

        assert_eq!(notes.reply_words(THEIRS), "Dry.");
        assert!(notes.sending.is_none());
        assert!(notes.problem.is_some());
    }

    #[test]
    fn only_the_author_deletes_a_reply_and_only_after_a_question() {
        let mut answered = note(THEIRS, 3, false);
        answered.replies = vec![reply(4, "Dry.", true)];
        let route = format!(
            "DELETE /api/v1/annotations/{THEIRS}/replies/{}",
            Uuid::from_u128(4)
        );
        let without = serde_json::to_value(note(THEIRS, 3, false)).unwrap();
        let base = serve(vec![Route::json(&route, &without)]);
        let mut notes = loaded(&base);
        let _ = notes.update(Message::Loaded(Ok(vec![answered])));
        let _ = notes.update(Message::Select(THEIRS));
        let delete = Message::DeleteReply(THEIRS, Uuid::from_u128(4));

        assert_eq!(run_task(notes.update(delete.clone())).len(), 0);
        let task = notes.update(delete);
        for message in run_task(task) {
            let _ = notes.update(message);
        }

        assert_eq!(notes.find(THEIRS).unwrap().replies, []);
    }

    #[test]
    fn a_change_by_another_person_keeps_the_text_in_work() {
        let mut notes = loaded("http://127.0.0.1:1");
        let _ = notes.update(Message::Edit(MINE));
        let _ = notes.update(Message::Text(text_editor::Action::Edit(
            text_editor::Edit::Insert('A'),
        )));
        let _ = notes.update(Message::ReplyText(THEIRS, "Dry.".to_owned()));

        let list = vec![note(THEIRS, 3, false), note(MINE, 1, true)];
        let _ = notes.update(Message::Loaded(Ok(list)));

        let editing = notes.editing.as_ref().unwrap();
        assert!(editing.content.text().starts_with("ACheck this."));
        assert_eq!(notes.reply_words(THEIRS), "Dry.");
    }

    #[test]
    fn a_text_that_the_server_does_not_get_comes_back_into_the_field() {
        let mut notes = loaded("http://127.0.0.1:1");
        let _ = notes.update(Message::Edit(MINE));
        let _ = notes.update(Message::Text(text_editor::Action::Edit(
            text_editor::Edit::Insert('A'),
        )));

        let save = notes.update(Message::Save);
        assert!(!notes.is_editing());
        for message in run_task(save) {
            let _ = notes.update(message);
        }

        let editing = notes.editing.as_ref().unwrap();
        assert!(editing.content.text().starts_with("ACheck this."));
        assert!(notes.problem.is_some());
    }

    #[test]
    fn the_card_of_a_mark_has_the_comment_and_the_last_replies() {
        let localizer = Localizer::english();
        let mut answered = note(THEIRS, 3, false);
        answered.replies = (0..5)
            .map(|number| reply(number, &format!("Answer {number}"), false))
            .collect();

        let card = card::<Message>(&answered, &localizer).unwrap();

        let mut ui = simulator(card);
        for words in [
            "Bob",
            "Check this.",
            "2 earlier replies",
            "Answer 2",
            "Answer 4",
        ] {
            assert!(ui.find(words).is_ok(), "{words}");
        }
        assert!(ui.find("Answer 1").is_err());
    }

    #[test]
    fn a_notice_opens_its_note_after_the_list_is_here() {
        let mut notes = Notes::default();
        assert!(notes.want(THEIRS).is_none());
        assert!(notes.take_wanted().is_none());

        let _ = notes.update(Message::Loaded(Ok(vec![note(THEIRS, 3, false)])));

        let wanted = notes.take_wanted();
        assert!(
            matches!(wanted, Some(Message::Select(THEIRS))),
            "{wanted:?}"
        );
        assert!(notes.take_wanted().is_none());
        assert!(matches!(notes.want(THEIRS), Some(Message::Select(THEIRS))));
    }

    #[test]
    fn a_comment_and_its_share_mark_go_to_the_server_together() {
        let mut changed = note(MINE, 1, true);
        changed.shared = true;
        let base = serve(vec![Route::json(
            &format!("PATCH /api/v1/annotations/{MINE}"),
            &serde_json::to_value(&changed).unwrap(),
        )]);
        let mut notes = loaded(&base);
        let _ = notes.update(Message::Edit(MINE));
        let _ = notes.update(Message::ShareText(true));

        let sent = run_task(notes.update(Message::Save));

        assert_eq!(sent.len(), 1);
        for message in sent {
            let _ = notes.update(message);
        }
        assert!(notes.find(MINE).unwrap().shared);
    }

    #[test]
    fn a_changed_note_goes_to_the_server() {
        let mut changed = note(MINE, 1, true);
        changed.shared = true;
        let route = format!("/api/v1/annotations/{MINE}");
        let base = serve(vec![
            Route::json(
                &format!("PATCH {route}"),
                &serde_json::to_value(&changed).unwrap(),
            ),
            Route::new(&format!("DELETE {route}"), "").status(204),
        ]);
        let mut notes = loaded(&base);

        let _ = notes.update(Message::Edit(MINE));
        assert_eq!(run_task(notes.update(Message::Save)).len(), 0);

        let share = notes.update(Message::Share(MINE, true));
        for message in run_task(share) {
            let _ = notes.update(message);
        }
        assert!(notes.find(MINE).is_some_and(|note| note.shared));
        let next = private_note(1, Vec::new(), "Good".to_owned());
        assert_eq!((next.page, next.shared), (2, false));

        assert_eq!(run_task(notes.update(Message::Delete(MINE))).len(), 0);
        let delete = notes.update(Message::Delete(MINE));
        for message in run_task(delete) {
            let _ = notes.update(message);
        }
        assert!(notes.find(MINE).is_none());
        assert!(notes.problem.is_none());
    }

    #[test]
    fn a_note_of_a_different_person_cannot_change() {
        let mut notes = loaded("http://127.0.0.1:1");

        let _ = notes.update(Message::Edit(THEIRS));

        assert!(notes.editing.is_none());
    }

    #[test]
    fn a_long_quotation_is_cut_in_the_list() {
        let long = "a".repeat(200);

        assert_eq!(shortened("Good paper", 160), "Good paper");
        assert_eq!(shortened(&long, 160).chars().count(), 161);
    }
}
