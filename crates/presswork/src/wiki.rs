//! The wiki of an organization (D526): the tree of its pages, and one open page.

mod mentioned;
mod reading;
mod tree;
mod view;

use std::collections::HashSet;
use std::time::Instant;

use iced::widget::operation;
use iced::{Size, Task};
use jiff::tz::TimeZone;
use presswork_api::{Mention, MentionPlace, NewWikiPage, Patch, WikiPage, WikiPageChange};
use presswork_editor::{Action, CompletionEvent, CompletionList, Editor};
use presswork_sync::SyncError;
use presswork_text::{ChangeSet, Position, line_replacements};
use presswork_ui::color::Colors;
use uuid::Uuid;

use self::reading::{Drawn, Reading};
use crate::admin_panel::Choice;
use crate::board::{Drag, Hold};
use crate::history_view::{self, HistoryView, text_now};
use crate::library_keys::Key;
use crate::linked_text::TextLink;
use crate::live_session::{Arrived, LiveSession};
use crate::mentions;
use crate::newest::Newest;
use crate::page_titles::PageTitles;
use crate::people::{self, People};
use crate::server_dialog::{Connection, Problem, problem};

pub(crate) const EDITOR: &str = "wiki-editor";
const NAME_INPUT: &str = "wiki-name";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 26] = [
    "wiki-tab",
    "wiki-pages",
    "wiki-empty",
    "wiki-old-server",
    "wiki-new",
    "wiki-new-below",
    "wiki-name",
    "wiki-rename",
    "wiki-move",
    "wiki-move-title",
    "wiki-move-below",
    "wiki-move-top",
    "wiki-move-confirm",
    "wiki-move-cancel",
    "wiki-edit",
    "wiki-done",
    "wiki-back",
    "wiki-history",
    "wiki-restore",
    "wiki-changed",
    "wiki-problem",
    "wiki-copy-name",
    "wiki-copy-text",
    "wiki-delete-title",
    "wiki-delete-body",
    "wiki-mentioned-in",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Uuid, Result<Vec<WikiPage>, Problem>),
    Open(Uuid),
    /// Shows the pages below a page, or hides them.
    Fold(Uuid),
    Hold(Hold<Option<Uuid>>),
    Key(Key),
    New(Option<Uuid>),
    Rename(Uuid),
    Name(String),
    SaveName,
    CancelName,
    Made(Result<WikiPage, Problem>),
    Changed(Result<WikiPage, Problem>),
    AskMove(Uuid),
    MoveBelow(Choice<Option<Uuid>>),
    Move,
    CancelMove,
    Edit(Uuid),
    Done,
    /// In a narrow window: from the page to the tree.
    Back,
    Editor(Action),
    /// The list of the pages after `#` in the editor.
    Complete(CompletionEvent),
    /// The app opens the link.
    Follow(TextLink),
    /// The places that mention a page.
    Mentions(Uuid, Result<Vec<Mention>, Problem>),
    /// The app opens the place.
    Mentioned(MentionPlace),
    People(people::Message),
    Resized(Size),
    Drawn(Uuid, Drawn),
    ShowHistory,
    History(history_view::Message),
    Copy(String),
    /// The app asks the question before the page goes away.
    Delete(Uuid),
    /// The app opens the archive of the organization.
    Archive,
}

/// The field for the title of a new page, or for the new title of a page.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Naming {
    of: Named,
    title: String,
    waits: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Named {
    New(Option<Uuid>),
    Old(Uuid),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Moving {
    page: Uuid,
    below: Option<Uuid>,
}

#[derive(Debug)]
struct OpenPage {
    id: Uuid,
    /// Nothing before the text comes.
    editor: Option<Editor>,
    writes: bool,
    people: People,
    reading: Reading,
    history: Option<HistoryView>,
    /// Another person changed the text after the list of the pages came.
    has_news: bool,
    suggested: Option<CompletionList>,
    /// The places that mention this page.
    mentions: Vec<Mention>,
    wants_mentions: bool,
}

#[derive(Debug, Default)]
pub(crate) struct Wiki {
    organization: Option<Uuid>,
    pages: Option<Vec<WikiPage>>,
    titles: PageTitles,
    /// A link opened this page before the list had it.
    wanted: Option<Uuid>,
    /// The pages that this person changed. The list of the server can have an earlier time for
    /// them.
    changed: HashSet<Uuid>,
    loads: Newest,
    problem: Option<Problem>,
    /// The answer to the last change that the server did not take.
    refusal: Option<Problem>,
    unfolded: HashSet<Uuid>,
    drag: Drag<Option<Uuid>>,
    naming: Option<Naming>,
    moving: Option<Moving>,
    page: Option<OpenPage>,
    /// A narrow window shows the tree or the page.
    shows_page: bool,
    /// The room for the text of a page.
    width: Option<f32>,
}

impl OpenPage {
    fn new(id: Uuid, live: &LiveSession) -> Self {
        let text = live.text(id);
        Self {
            id,
            editor: text.map(|(text, suggestions)| Editor::with_suggestions(&text, suggestions)),
            writes: false,
            has_news: false,
            people: People::default(),
            reading: Reading::default(),
            history: None,
            suggested: None,
            mentions: Vec::new(),
            wants_mentions: true,
        }
    }

    /// Returns `true` if the text changed.
    fn act(&mut self, action: Action, live: &mut LiveSession) -> bool {
        let Some(editor) = &mut self.editor else {
            return false;
        };
        self.people.stop_following();
        match editor.perform(action, Instant::now()) {
            Ok(Some(changes)) => {
                if let Err(error) = share(live, self.id, &changes, editor) {
                    tracing::warn!(%error, "A change did not go into the live page");
                }
                return true;
            }
            Ok(None) => {}
            Err(error) => tracing::warn!(%error, "Editor action failed"),
        }
        false
    }

    fn cursor(&self) -> Option<Position> {
        let document = self.editor.as_ref()?.document();
        Some(document.selection().primary().head)
    }

    /// The pages that the words before the cursor can name.
    fn suggest(&self, titles: &PageTitles) -> Option<CompletionList> {
        let buffer = self.editor.as_ref()?.document().buffer();
        let cursor = self.cursor()?;
        let before = buffer.slice(buffer.line_start(buffer.line_of(cursor))..cursor);
        mentions::page_list(&before, cursor, titles)
    }

    /// Returns `true` if the text changed.
    fn complete(
        &mut self,
        event: CompletionEvent,
        titles: &PageTitles,
        live: &mut LiveSession,
    ) -> bool {
        let chosen = match (&mut self.suggested, event) {
            (_, CompletionEvent::Request) => {
                self.suggested = self.suggest(titles);
                return false;
            }
            (Some(list), CompletionEvent::Next) => {
                list.next();
                return false;
            }
            (Some(list), CompletionEvent::Previous) => {
                list.previous();
                return false;
            }
            (Some(list), CompletionEvent::Accept) => list.selected,
            (Some(_), CompletionEvent::Choose(index)) => index,
            (_, CompletionEvent::Close) => {
                self.suggested = None;
                return false;
            }
            _ => return false,
        };
        let action = self
            .suggested
            .take()
            .zip(self.cursor())
            .and_then(|(list, cursor)| list.apply(chosen, cursor));
        action.is_some_and(|action| self.act(action, live))
    }

    fn arrived(&mut self, arrived: Arrived, live: &LiveSession) {
        match &mut self.editor {
            Some(editor) => {
                self.has_news = true;
                self.suggested = None;
                if let Err(error) = editor.apply_remote(&arrived.changes, Some(arrived.suggestions))
                {
                    tracing::error!(%error, "A remote change does not agree with the page");
                }
            }
            None => self.editor = Self::new(self.id, live).editor,
        }
    }

    /// Puts an earlier text back. The text from before stays in the history.
    fn restore(&mut self, live: &mut LiveSession) -> bool {
        let (Some(editor), Some(text)) = (
            &self.editor,
            self.history.as_ref().and_then(HistoryView::restored_text),
        ) else {
            return false;
        };
        let replacements = line_replacements(&text_now(editor), text)
            .into_iter()
            .map(|(range, words)| {
                let range = Position::new(range.start)..Position::new(range.end);
                (range, words)
            })
            .collect();
        self.act(Action::ReplaceAll(replacements), live)
    }
}

fn share(
    live: &mut LiveSession,
    page: Uuid,
    changes: &ChangeSet,
    editor: &Editor,
) -> Result<(), SyncError> {
    live.local_in(page, changes, editor.document().suggestions())
}

impl Wiki {
    pub(crate) fn load(&mut self, organization: Uuid, live: &mut LiveSession) -> Task<Message> {
        if self.organization != Some(organization) {
            if let Some(open) = &self.page {
                live.hide_presence(open.id);
            }
            *self = Self {
                organization: Some(organization),
                width: self.width,
                ..Self::default()
            };
        }
        // The server has these changes, so the new list has their times.
        self.changed.retain(|page| live.has_unsent(*page));
        let Connection { api, token, .. } = live.connection().clone();
        self.loads.only(Task::perform(
            async move {
                let pages = api.wiki_pages(&token, organization).await;
                pages.map_err(problem)
            },
            move |result| Message::Loaded(organization, result),
        ))
    }

    /// Returns `true` if the server has the changes of a page, and this person writes there no
    /// more.
    fn has_finished_page(&self, live: &LiveSession) -> bool {
        let written = self.page.as_ref().filter(|open| open.writes);
        let written = written.map(|open| open.id);
        let mut changed = self.changed.iter();
        changed.any(|page| Some(*page) != written && !live.has_unsent(*page))
    }

    fn reload(&mut self, live: &mut LiveSession) -> Task<Message> {
        self.organization
            .map_or_else(Task::none, |id| self.load(id, live))
    }

    pub(crate) fn update(&mut self, message: Message, live: &mut LiveSession) -> Task<Message> {
        let can_change_titles = matches!(
            message,
            Message::Loaded(..) | Message::Made(_) | Message::SaveName | Message::Changed(_)
        );
        let task = self.take(message, live);
        if can_change_titles {
            let titles = PageTitles::of(self.known());
            if !titles.is_same(&self.titles) {
                self.titles = titles;
            }
        }
        task
    }

    fn take(&mut self, message: Message, live: &mut LiveSession) -> Task<Message> {
        match message {
            Message::Loaded(organization, result) => {
                return self.loaded(organization, result, live);
            }
            Message::Open(page) => return self.open(page, live),
            Message::Fold(page) => {
                if !self.unfolded.remove(&page) {
                    self.unfolded.insert(page);
                }
            }
            Message::Hold(hold) => return self.hold(hold, live),
            Message::Key(key) => return self.key(&key, live),
            Message::Resized(size) => self.width = Some(size.width),
            Message::Drawn(page, drawn) => {
                if let Some(open) = self.page_mut(page) {
                    open.reading.set(drawn);
                }
            }
            Message::Mentions(page, result) => match (self.page_mut(page), result) {
                (Some(open), Ok(mentions)) => open.mentions = mentions,
                (_, Err(problem)) => tracing::warn!(?problem, "The mentions did not load"),
                (None, Ok(_)) => {}
            },
            Message::Copy(words) => return iced::clipboard::write(words),
            message @ (Message::New(_)
            | Message::Rename(_)
            | Message::Name(_)
            | Message::SaveName
            | Message::CancelName
            | Message::Made(_)) => return self.name(message, live),
            message @ (Message::AskMove(_)
            | Message::MoveBelow(_)
            | Message::Move
            | Message::CancelMove
            | Message::Changed(_)) => return self.place(message, live),
            message => return self.page_message(message, live),
        }
        Task::none()
    }

    fn loaded(
        &mut self,
        organization: Uuid,
        result: Result<Vec<WikiPage>, Problem>,
        live: &mut LiveSession,
    ) -> Task<Message> {
        if self.organization != Some(organization) {
            return Task::none();
        }
        let mut pages = match result {
            Ok(pages) => pages,
            Err(problem) => {
                self.problem = Some(problem);
                return Task::none();
            }
        };
        self.problem = None;
        for page in &mut pages {
            if self.changed.contains(&page.id)
                && let Some(known) = self.find(page.id)
            {
                page.changed_at = known.changed_at;
                page.changed_by_name.clone_from(&known.changed_by_name);
            }
        }
        let known: HashSet<Uuid> = pages.iter().map(|page| page.id).collect();
        let is_gone = |page: Uuid| !known.contains(&page);
        self.pages = Some(pages);
        if self.page.as_ref().is_some_and(|open| is_gone(open.id)) {
            self.page = None;
            self.shows_page = false;
        }
        // A page that changed can mention this one now.
        if let Some(open) = &mut self.page {
            open.wants_mentions = true;
        }
        let lost_name = self.naming.as_ref().is_some_and(|naming| match naming.of {
            Named::New(below) => below.is_some_and(is_gone),
            Named::Old(page) => is_gone(page),
        });
        if lost_name {
            self.naming = None;
        }
        if self.moving.is_some_and(|moving| is_gone(moving.page)) {
            self.moving = None;
        }
        let wanted = self.wanted.take();
        match wanted.filter(|page| self.find(*page).is_some()) {
            Some(page) => self.open(page, live),
            None => Task::none(),
        }
    }

    fn rows(&self) -> Vec<tree::Row<'_>> {
        tree::rows(self.known(), |page| self.unfolded.contains(&page))
    }

    /// The pages for the links in other texts.
    pub(crate) fn titles(&self) -> &PageTitles {
        &self.titles
    }

    pub(crate) fn organization(&self) -> Option<Uuid> {
        self.organization
    }

    fn known(&self) -> &[WikiPage] {
        self.pages.as_deref().unwrap_or_default()
    }

    pub(crate) fn find(&self, page: Uuid) -> Option<&WikiPage> {
        self.known().iter().find(|known| known.id == page)
    }

    /// Returns `true` if the page has pages below it.
    pub(crate) fn has_below(&self, page: Uuid) -> bool {
        self.known().iter().any(|known| known.parent == Some(page))
    }

    fn page_mut(&mut self, page: Uuid) -> Option<&mut OpenPage> {
        self.page.as_mut().filter(|open| open.id == page)
    }

    /// A person opens the page.
    fn open(&mut self, page: Uuid, live: &mut LiveSession) -> Task<Message> {
        if self.find(page).is_none() {
            self.wanted = Some(page);
            return Task::none();
        }
        self.shows_page = true;
        self.unfolded.insert(page);
        self.turn_to(page, live)
    }

    /// The last change of the page can be later than the list, so the list loads again.
    fn turn_to(&mut self, page: Uuid, live: &mut LiveSession) -> Task<Message> {
        if self.page.as_ref().is_some_and(|open| open.id == page) {
            return Task::none();
        }
        self.show(page, live);
        self.reload(live)
    }

    fn show(&mut self, page: Uuid, live: &mut LiveSession) {
        if let Some(before) = &self.page {
            live.hide_presence(before.id);
        }
        let above: Vec<Uuid> = tree::above(self.known(), page)
            .iter()
            .map(|above| above.id)
            .collect();
        self.unfolded.extend(above);
        live.add_page(page);
        self.page = Some(OpenPage::new(page, live));
    }

    /// A release at the same place is a click.
    fn hold(&mut self, hold: Hold<Option<Uuid>>, live: &mut LiveSession) -> Task<Message> {
        let was_moved = self.drag.dragged().is_some();
        let Some((page, place)) = self.drag.update(hold) else {
            return Task::none();
        };
        if was_moved && place != Some(page) {
            return self.move_below(page, place, live);
        }
        self.open(page, live)
    }

    fn key(&mut self, key: &Key, live: &mut LiveSession) -> Task<Message> {
        let Some(open) = self.page.as_ref().map(|open| open.id) else {
            return Task::none();
        };
        match key {
            Key::Move(step) => {
                let rows = self.rows();
                let next = rows
                    .iter()
                    .position(|row| row.page.id == open)
                    .and_then(|at| {
                        let last = rows.len().saturating_sub(1);
                        rows.get(at.saturating_add_signed(*step).min(last))
                    });
                if let Some(next) = next.map(|row| row.page.id) {
                    return self.turn_to(next, live);
                }
            }
            Key::Side(true) => {
                self.unfolded.insert(open);
            }
            Key::Side(false) => {
                let above = self.find(open).and_then(|page| page.parent);
                if !(self.has_below(open) && self.unfolded.remove(&open))
                    && let Some(above) = above
                {
                    return self.turn_to(above, live);
                }
            }
            Key::Open => return self.edit(open, live),
            Key::Escape | Key::Words(_) => {}
        }
        Task::none()
    }

    fn name(&mut self, message: Message, live: &mut LiveSession) -> Task<Message> {
        match message {
            Message::New(below) => {
                self.unfolded.extend(below);
                return self.ask_name(Named::New(below), String::new());
            }
            Message::Rename(page) => {
                if let Some(title) = self.find(page).map(|page| page.title.clone()) {
                    return self.ask_name(Named::Old(page), title);
                }
            }
            Message::Name(title) => {
                if let Some(naming) = self.naming.as_mut().filter(|naming| !naming.waits) {
                    naming.title = title;
                }
            }
            Message::SaveName => return self.save_name(live.connection()),
            Message::CancelName => self.naming = None,
            Message::Made(Ok(page)) => {
                self.naming = None;
                self.refusal = None;
                let id = page.id;
                let pages = self.pages.get_or_insert_with(Vec::new);
                if pages.iter().all(|known| known.id != id) {
                    pages.push(page);
                }
                // The new page is empty, so the person writes its text next.
                return self.edit(id, live);
            }
            Message::Made(Err(problem)) => {
                self.refusal = Some(problem);
                if let Some(naming) = &mut self.naming {
                    naming.waits = false;
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn ask_name(&mut self, of: Named, title: String) -> Task<Message> {
        self.refusal = None;
        self.shows_page = false;
        self.naming = Some(Naming {
            of,
            title,
            waits: false,
        });
        operation::focus(NAME_INPUT).chain(operation::select_all(NAME_INPUT))
    }

    fn save_name(&mut self, connection: &Connection) -> Task<Message> {
        let Some(naming) = self.naming.as_mut().filter(|naming| !naming.waits) else {
            return Task::none();
        };
        let title = naming.title.trim().to_owned();
        if title.is_empty() {
            self.naming = None;
            return Task::none();
        }
        match naming.of {
            Named::New(parent) => {
                naming.waits = true;
                let Some(organization) = self.organization else {
                    return Task::none();
                };
                let Connection { api, token, .. } = connection.clone();
                let page = NewWikiPage { title, parent };
                Task::perform(
                    async move { api.create_wiki_page(&token, organization, &page).await },
                    |result| Message::Made(result.map_err(problem)),
                )
            }
            Named::Old(page) => {
                self.naming = None;
                let Some(known) = self.find_mut(page).filter(|known| known.title != title) else {
                    return Task::none();
                };
                known.title.clone_from(&title);
                let change = WikiPageChange {
                    title: Some(title),
                    ..WikiPageChange::default()
                };
                send_change(page, change, connection)
            }
        }
    }

    fn find_mut(&mut self, page: Uuid) -> Option<&mut WikiPage> {
        let mut pages = self.pages.iter_mut().flatten();
        pages.find(|known| known.id == page)
    }

    fn place(&mut self, message: Message, live: &mut LiveSession) -> Task<Message> {
        match message {
            Message::AskMove(page) => {
                let below = self.find(page).and_then(|page| page.parent);
                self.moving = Some(Moving { page, below });
            }
            Message::MoveBelow(choice) => {
                if let Some(moving) = &mut self.moving {
                    moving.below = choice.value;
                }
            }
            Message::Move => {
                if let Some(Moving { page, below }) = self.moving.take() {
                    return self.move_below(page, below, live);
                }
            }
            Message::CancelMove => self.moving = None,
            Message::Changed(Ok(page)) => {
                self.refusal = None;
                if let Some(known) = self.find_mut(page.id) {
                    *known = page;
                }
            }
            // The tree already shows the change, so it loads again.
            Message::Changed(Err(problem)) => {
                self.refusal = Some(problem);
                return self.reload(live);
            }
            _ => {}
        }
        Task::none()
    }

    fn move_below(&mut self, page: Uuid, below: Option<Uuid>, live: &LiveSession) -> Task<Message> {
        if !tree::can_be_below(self.known(), page, below) {
            return Task::none();
        }
        let Some(known) = self.find_mut(page).filter(|known| known.parent != below) else {
            return Task::none();
        };
        known.parent = below;
        self.unfolded.extend(below);
        let change = WikiPageChange {
            parent: below.map_or(Patch::Clear, Patch::Set),
            ..WikiPageChange::default()
        };
        send_change(page, change, live.connection())
    }

    /// Opens the editor of a page.
    fn edit(&mut self, page: Uuid, live: &mut LiveSession) -> Task<Message> {
        let opened = self.open(page, live);
        let Some(open) = self.page_mut(page) else {
            return Task::none();
        };
        open.writes = true;
        Task::batch([opened, operation::focus(EDITOR)])
    }

    fn page_message(&mut self, message: Message, live: &mut LiveSession) -> Task<Message> {
        if let Message::Edit(page) = message {
            return self.edit(page, live);
        }
        if let Message::Back = message {
            self.shows_page = false;
            return Task::none();
        }
        let Some(open) = &mut self.page else {
            return Task::none();
        };
        match message {
            Message::Done => {
                open.writes = false;
                open.suggested = None;
                live.hide_presence(open.id);
                // After a change, the list loads when the server has the change.
                if !self.changed.contains(&open.id) {
                    return self.reload(live);
                }
            }
            Message::Editor(action) => {
                let has_changed = open.act(action, live);
                open.suggested = has_changed.then(|| open.suggest(&self.titles)).flatten();
                if has_changed {
                    self.changed_here(live.connection());
                }
            }
            Message::Complete(event) => {
                if open.complete(event, &self.titles, live) {
                    self.changed_here(live.connection());
                }
            }
            Message::People(message) => {
                open.writes |= matches!(message, people::Message::Follow(_));
                open.people.update(message);
            }
            Message::ShowHistory if open.history.is_some() => open.history = None,
            Message::ShowHistory => {
                let history = HistoryView::of_page(open.id, TimeZone::system());
                let history = open.history.insert(history);
                let load = history.update(history_view::Message::OpenEdits, live.connection());
                return load.map(Message::History);
            }
            Message::History(history_view::Message::Back) => open.history = None,
            Message::History(history_view::Message::Restore) => {
                if open.restore(live) {
                    self.changed_here(live.connection());
                }
            }
            Message::History(message) => {
                if let Some(history) = &mut open.history {
                    return history
                        .update(message, live.connection())
                        .map(Message::History);
                }
            }
            _ => {}
        }
        Task::none()
    }

    /// The page names the person of the last change before the list comes again.
    fn changed_here(&mut self, connection: &Connection) {
        let Some(open) = self.page.as_ref().map(|open| open.id) else {
            return;
        };
        self.changed.insert(open);
        if let Some(page) = self.find_mut(open) {
            page.changed_at = jiff::Timestamp::now();
            page.changed_by_name = Some(connection.user_name.clone());
        }
    }

    /// A text from the server. Only the open page has an editor.
    pub(crate) fn arrived(&mut self, arrived: Arrived, live: &LiveSession) -> Option<Arrived> {
        match self.page_mut(arrived.document) {
            Some(open) => {
                open.arrived(arrived, live);
                None
            }
            None => Some(arrived),
        }
    }

    /// The places that mention the open page.
    fn load_mentions(&mut self, connection: &Connection) -> Task<Message> {
        let (Some(organization), Some(open)) = (self.organization, &mut self.page) else {
            return Task::none();
        };
        let mut pages = self.pages.iter().flatten();
        let Some(known) = pages.find(|known| known.id == open.id) else {
            return Task::none();
        };
        if !std::mem::take(&mut open.wants_mentions) {
            return Task::none();
        }
        let (page, number) = (known.id, known.number);
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move { api.reference(&token, organization, number).await },
            move |result| {
                let mentions = result.map(|reference| reference.mentions);
                Message::Mentions(page, mentions.map_err(problem))
            },
        )
    }

    /// Shows the other persons, and draws the text again after a change.
    pub(crate) fn refresh(
        &mut self,
        live: &mut LiveSession,
        is_shown: bool,
        colors: &Colors,
    ) -> Task<Message> {
        if is_shown
            && self.page.is_none()
            && let Some(first) = self.rows().first().map(|row| row.page.id)
        {
            self.show(first, live);
        }
        if !is_shown {
            if let Some(open) = &self.page {
                live.hide_presence(open.id);
            }
            return Task::none();
        }
        let mentions = self.load_mentions(live.connection());
        Task::batch([mentions, self.refresh_page(live, colors)])
    }

    fn refresh_page(&mut self, live: &mut LiveSession, colors: &Colors) -> Task<Message> {
        let Some(open) = &mut self.page else {
            return Task::none();
        };
        let Some(editor) = &open.editor else {
            live.hide_presence(open.id);
            return Task::none();
        };
        let before = open.people.count();
        if open.writes {
            open.people.refresh(Some((live, open.id)), editor, colors);
        } else {
            live.hide_presence(open.id);
            open.people.look(live, open.id, editor, colors);
        }
        let is_alone = open.people.count() == 0;
        let has_old_time = open.people.count() < before || (is_alone && open.has_news);
        open.has_news &= !is_alone;
        let drawing = self.width.map_or_else(Task::none, |width| {
            open.reading
                .draw(open.id, editor, width, colors, &self.titles)
        });
        if has_old_time || self.has_finished_page(live) {
            return Task::batch([drawing, self.reload(live)]);
        }
        drawing
    }

    pub(crate) fn is_naming(&self) -> bool {
        self.naming.is_some()
    }

    /// Returns the message for Escape, if Escape closes something here.
    pub(crate) fn escape(&self) -> Option<Message> {
        if self.naming.is_some() {
            return Some(Message::CancelName);
        }
        let open = self.page.as_ref()?;
        if open.writes {
            return Some(Message::Done);
        }
        open.history.is_some().then_some(Message::ShowHistory)
    }

    /// The other persons in the open page.
    pub(crate) fn people(&self) -> Option<&People> {
        self.page.as_ref().map(|open| &open.people)
    }

    pub(crate) fn rename_open(&self) -> Option<Message> {
        self.page.as_ref().map(|open| Message::Rename(open.id))
    }

    /// The key that starts the editor also closes it.
    pub(crate) fn edit_or_read(&self) -> Option<Message> {
        self.page.as_ref().map(|open| {
            if open.writes {
                Message::Done
            } else {
                Message::Edit(open.id)
            }
        })
    }

    pub(crate) fn asks_place(&self) -> bool {
        self.moving.is_some()
    }

    #[cfg(test)]
    pub(crate) fn text(&self) -> String {
        let editor = self.page.as_ref().and_then(|open| open.editor.as_ref());
        editor.unwrap().document().buffer().to_string()
    }

    /// Draws the page now, for the pictures and the tests.
    #[cfg(test)]
    pub(crate) fn draw_now(&mut self, colors: &Colors) {
        let width = self.width.unwrap_or(reading::WIDTH);
        if let Some(open) = &mut self.page
            && let Some(editor) = &open.editor
        {
            open.reading.draw_now(editor, width, colors, &self.titles);
        }
    }
}

fn send_change(page: Uuid, change: WikiPageChange, connection: &Connection) -> Task<Message> {
    let Connection { api, token, .. } = connection.clone();
    Task::perform(
        async move { api.change_wiki_page(&token, page, &change).await },
        |result| Message::Changed(result.map_err(problem)),
    )
}

#[cfg(test)]
mod tests {
    use iced_test::selector::id;
    use iced_test::simulator;
    use presswork_api::live::ServerMessage;
    use presswork_api::{EditStep, EditText};
    use presswork_sync::TextDocument;
    use presswork_text::Edit;
    use presswork_ui::color::LIGHT;

    use super::*;
    use crate::i18n::Localizer;
    use crate::live_session::Event;
    use crate::server_dialog::Account;
    use crate::testing::{Route, from_menu, right_click, run_task, serve, waits};

    const PRESS: Uuid = Uuid::from_u128(1);
    const RULES: Uuid = Uuid::from_u128(11);
    const PRINTERS: Uuid = Uuid::from_u128(12);
    const PAPER: Uuid = Uuid::from_u128(13);
    const ANN: Uuid = Uuid::from_u128(0xa1);

    pub(super) fn page(id: u128, parent: Option<u128>, title: &str) -> WikiPage {
        WikiPage {
            id: Uuid::from_u128(id),
            parent: parent.map(Uuid::from_u128),
            title: title.to_owned(),
            number: i64::try_from(id).unwrap(),
            created_by: Some(ANN),
            changed_at: jiff::Timestamp::UNIX_EPOCH,
            changed_by_name: Some("Ann Lee".to_owned()),
        }
    }

    fn pages() -> Vec<WikiPage> {
        vec![
            page(11, None, "House rules"),
            page(12, None, "Printers"),
            page(13, Some(12), "Paper"),
        ]
    }

    fn live_at(address: &str) -> LiveSession {
        LiveSession::new(Connection {
            api: presswork_client::Api::new(address).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann Lee".to_owned(),
        })
    }

    fn wiki() -> (Wiki, LiveSession) {
        let mut live = live_at("https://press.example.com");
        let mut wiki = Wiki::default();
        let _ = wiki.load(PRESS, &mut live);
        let _ = wiki.update(Message::Loaded(PRESS, Ok(pages())), &mut live);
        show(&mut wiki, &mut live);
        (wiki, live)
    }

    /// The person is at the wiki.
    fn show(wiki: &mut Wiki, live: &mut LiveSession) {
        let _ = wiki.refresh(live, true, &LIGHT);
    }

    fn text_comes(wiki: &mut Wiki, live: &mut LiveSession, page: Uuid, text: &str) {
        let mut server = TextDocument::new();
        let change = ChangeSet::new(0, [Edit::insert(Position::new(0), text)]).unwrap();
        server.apply(&change, None).unwrap();
        let data = server.updates_since(&TextDocument::new().version());
        let arrived = live
            .event(Event::Received(ServerMessage::Subscribed {
                document: page,
                version: server.version(),
                data: data.unwrap(),
            }))
            .unwrap()
            .unwrap();
        assert!(wiki.arrived(arrived, live).is_none());
    }

    fn ann() -> Account {
        Account {
            id: Some(ANN),
            administers: false,
        }
    }

    fn view(wiki: &Wiki) -> iced::Element<'_, Message> {
        wiki.view(&Localizer::english(), &LIGHT, ann())
    }

    fn open(wiki: &Wiki) -> Option<Uuid> {
        wiki.page.as_ref().map(|open| open.id)
    }

    /// Gives the messages of the clicks to the wiki.
    fn clicks(wiki: &mut Wiki, live: &mut LiveSession, words: &str) {
        let mut ui = simulator(view(wiki));
        ui.click(words).unwrap();
        let messages: Vec<_> = ui.into_messages().collect();
        for message in messages {
            let _ = wiki.update(message, live);
        }
    }

    #[test]
    fn each_text_of_the_wiki_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_wiki_waits_and_then_shows_its_first_page() {
        let mut live = live_at("https://press.example.com");
        let mut wiki = Wiki::default();
        let _ = wiki.load(PRESS, &mut live);
        assert!(waits(view(&wiki)));

        let _ = wiki.update(Message::Loaded(PRESS, Ok(pages())), &mut live);
        let _ = wiki.refresh(&mut live, false, &LIGHT);
        assert_eq!(open(&wiki), None);
        show(&mut wiki, &mut live);

        assert_eq!(open(&wiki), Some(RULES));
        assert!(simulator(view(&wiki)).find("Printers").is_ok());
        assert!(simulator(view(&wiki)).find("Paper").is_err());
    }

    #[test]
    fn a_click_opens_a_page_and_shows_the_pages_below_it() {
        let (mut wiki, mut live) = wiki();

        clicks(&mut wiki, &mut live, "Printers");

        assert_eq!(open(&wiki), Some(PRINTERS));
        assert!(simulator(view(&wiki)).find("Paper").is_ok());
    }

    #[test]
    fn a_page_that_opens_has_the_time_of_its_last_change() {
        let (mut wiki, mut live) = wiki();

        let opened = wiki.update(Message::Open(PRINTERS), &mut live);

        assert!(opened.units() > 0);
        let again = wiki.update(Message::Open(PRINTERS), &mut live);
        assert_eq!(again.units(), 0);
    }

    #[test]
    fn the_empty_end_of_a_row_opens_the_page() {
        let (wiki, _live) = wiki();
        let mut ui = simulator(view(&wiki));
        let row = ui.find("Printers").unwrap().bounds();

        ui.point_at(iced::Point::new(250.0, row.center_y()));
        let _ = ui.simulate(iced_test::simulator::click());

        let messages: Vec<_> = ui.into_messages().collect();
        assert!(
            matches!(
                messages[..],
                [
                    Message::Hold(Hold::Grab(PRINTERS)),
                    ..,
                    Message::Hold(Hold::Drop(Some(PRINTERS)))
                ]
            ),
            "{messages:?}"
        );
    }

    #[test]
    fn a_page_opens_for_reading_and_one_click_starts_the_editor() {
        let (mut wiki, mut live) = wiki();
        text_comes(&mut wiki, &mut live, RULES, "Use the serial comma.");
        assert!(simulator(view(&wiki)).find(id(EDITOR)).is_err());

        clicks(&mut wiki, &mut live, "Edit");
        assert!(simulator(view(&wiki)).find(id(EDITOR)).is_ok());
        let _ = wiki.update(
            Message::Editor(Action::Insert("Always. ".to_owned())),
            &mut live,
        );

        assert_eq!(wiki.text(), "Always. Use the serial comma.");
        assert_eq!(live.text(RULES).unwrap().0, wiki.text());
        clicks(&mut wiki, &mut live, "Done");
        assert!(simulator(view(&wiki)).find(id(EDITOR)).is_err());
    }

    #[test]
    fn a_page_keeps_its_text_when_a_person_comes_back() {
        let (mut wiki, mut live) = wiki();
        text_comes(&mut wiki, &mut live, RULES, "Use the serial comma.");

        let _ = wiki.update(Message::Open(PRINTERS), &mut live);
        assert!(waits(view(&wiki)));
        let _ = wiki.update(Message::Open(RULES), &mut live);

        assert_eq!(wiki.text(), "Use the serial comma.");
    }

    #[test]
    fn a_new_page_has_a_title_and_opens_in_the_editor() {
        let (mut wiki, mut live) = wiki();

        let _ = wiki.update(Message::New(Some(PRINTERS)), &mut live);
        assert!(simulator(view(&wiki)).find(id(NAME_INPUT)).is_ok());
        let _ = wiki.update(Message::Name(" Colors ".to_owned()), &mut live);
        let _ = wiki.update(Message::SaveName, &mut live);
        assert!(wiki.naming.as_ref().unwrap().waits);
        let _ = wiki.update(Message::Made(Ok(page(14, Some(12), "Colors"))), &mut live);

        assert_eq!(wiki.naming, None);
        assert_eq!(open(&wiki), Some(Uuid::from_u128(14)));
        assert!(wiki.page.as_ref().unwrap().writes);
    }

    #[test]
    fn a_page_without_a_title_does_not_start() {
        let (mut wiki, mut live) = wiki();

        let _ = wiki.update(Message::New(None), &mut live);
        let _ = wiki.update(Message::Name("  ".to_owned()), &mut live);
        let _ = wiki.update(Message::SaveName, &mut live);

        assert_eq!(wiki.naming, None);
        assert_eq!(wiki.known().len(), 3);
    }

    #[test]
    fn a_title_that_the_server_refuses_stays_in_the_field() {
        let (mut wiki, mut live) = wiki();
        let _ = wiki.update(Message::New(None), &mut live);
        let _ = wiki.update(Message::Name("Colors".to_owned()), &mut live);
        let _ = wiki.update(Message::SaveName, &mut live);

        let refused = Problem::Refused("The title is too long.".to_owned());
        let _ = wiki.update(Message::Made(Err(refused)), &mut live);

        assert_eq!(wiki.naming.as_ref().unwrap().title, "Colors");
        assert!(
            simulator(view(&wiki))
                .find("The title is too long.")
                .is_ok()
        );
    }

    #[test]
    fn a_new_title_shows_before_the_server_answers() {
        let address = serve(vec![Route::new("PATCH /", "").status(500)]);
        let (mut wiki, _) = wiki();
        let mut live = live_at(&address);

        let _ = wiki.update(Message::Rename(PAPER), &mut live);
        assert_eq!(wiki.naming.as_ref().unwrap().title, "Paper");
        let _ = wiki.update(Message::Name("Paper weights".to_owned()), &mut live);
        let saved = wiki.update(Message::SaveName, &mut live);

        assert_eq!(wiki.find(PAPER).unwrap().title, "Paper weights");
        let answer = run_task(saved).pop().unwrap();
        assert!(matches!(answer, Message::Changed(Err(_))));
        let _ = wiki.update(answer, &mut live);
        assert!(wiki.refusal.is_some());
    }

    #[test]
    fn a_page_goes_below_the_page_where_a_person_drops_it() {
        let (mut wiki, mut live) = wiki();
        let drag = |page| {
            [
                Hold::Grab(page),
                Hold::Move(iced::Point::new(10.0, 10.0)),
                Hold::Move(iced::Point::new(10.0, 60.0)),
            ]
        };

        for hold in drag(RULES).into_iter().chain([Hold::Drop(Some(PAPER))]) {
            let _ = wiki.update(Message::Hold(hold), &mut live);
        }
        assert_eq!(wiki.find(RULES).unwrap().parent, Some(PAPER));

        for hold in drag(PRINTERS).into_iter().chain([Hold::Drop(Some(RULES))]) {
            let _ = wiki.update(Message::Hold(hold), &mut live);
        }
        assert_eq!(wiki.find(PRINTERS).unwrap().parent, None);
    }

    #[test]
    fn the_keyboard_can_move_a_page_too() {
        let (mut wiki, mut live) = wiki();

        let _ = wiki.update(Message::AskMove(PAPER), &mut live);
        assert_eq!(wiki.moving.unwrap().below, Some(PRINTERS));
        let top = Choice {
            value: None,
            name: String::new(),
        };
        let _ = wiki.update(Message::MoveBelow(top), &mut live);
        let _ = wiki.update(Message::Move, &mut live);

        assert_eq!(wiki.find(PAPER).unwrap().parent, None);
        assert!(!wiki.asks_place());
    }

    #[test]
    fn the_arrows_go_through_the_tree() {
        let (mut wiki, mut live) = wiki();
        let mut press = |key| {
            let _ = wiki.update(Message::Key(key), &mut live);
            open(&wiki)
        };

        assert_eq!(press(Key::Move(1)), Some(PRINTERS));
        assert_eq!(press(Key::Move(1)), Some(PRINTERS));
        assert_eq!(press(Key::Side(true)), Some(PRINTERS));
        assert_eq!(press(Key::Move(1)), Some(PAPER));
        assert_eq!(press(Key::Side(false)), Some(PRINTERS));
        assert_eq!(press(Key::Side(false)), Some(PRINTERS));
        assert_eq!(press(Key::Move(1)), Some(PRINTERS));
    }

    #[test]
    fn the_editor_completes_a_page_after_its_sign() {
        let (mut wiki, mut live) = wiki();
        text_comes(&mut wiki, &mut live, RULES, "Ask. ");
        let _ = wiki.update(Message::Edit(RULES), &mut live);
        let end = Action::Select(presswork_text::Selection::cursor(Position::new(5)).primary());
        let _ = wiki.update(Message::Editor(end), &mut live);
        for letter in ["#", "P"] {
            let letter = Message::Editor(Action::Insert(letter.to_owned()));
            let _ = wiki.update(letter, &mut live);
        }
        let suggested = wiki.page.as_ref().unwrap().suggested.clone().unwrap();
        let labels: Vec<_> = suggested.items.iter().map(|item| &item.label).collect();
        assert_eq!(labels, ["Paper", "Printers"]);

        let _ = wiki.update(Message::Complete(CompletionEvent::Next), &mut live);
        let _ = wiki.update(Message::Complete(CompletionEvent::Accept), &mut live);

        assert_eq!(wiki.text(), "Ask. #12 ");
        assert!(wiki.page.as_ref().unwrap().suggested.is_none());
    }

    #[test]
    fn a_page_shows_the_places_that_mention_it() {
        let (mut wiki, mut live) = wiki();
        let place = MentionPlace::Task {
            number: 14,
            title: "Order the paper".to_owned(),
            project_name: "Field Notes".to_owned(),
        };
        let mention = Mention {
            place: place.clone(),
            excerpt: "See #11.".to_owned(),
            author_name: Some("Ben Cole".to_owned()),
            at: jiff::Timestamp::UNIX_EPOCH,
        };
        assert!(simulator(view(&wiki)).find("Mentioned in").is_err());

        let _ = wiki.update(Message::Mentions(PAPER, Ok(Vec::new())), &mut live);
        let _ = wiki.update(Message::Mentions(RULES, Ok(vec![mention])), &mut live);

        let mut ui = simulator(view(&wiki));
        assert!(ui.find("Mentioned in").is_ok());
        ui.click("#14 Order the paper").unwrap();
        let messages: Vec<_> = ui.into_messages().collect();
        assert!(matches!(&messages[..], [Message::Mentioned(found)] if *found == place));
    }

    #[test]
    fn a_link_to_a_page_that_the_list_does_not_have_waits_for_it() {
        let mut live = live_at("https://press.example.com");
        let mut wiki = Wiki::default();
        let _ = wiki.load(PRESS, &mut live);

        let _ = wiki.update(Message::Open(PAPER), &mut live);
        let _ = wiki.update(Message::Loaded(PRESS, Ok(pages())), &mut live);

        assert_eq!(open(&wiki), Some(PAPER));
    }

    #[test]
    fn only_the_maker_and_an_administrator_can_delete_a_page() {
        let (wiki, _live) = wiki();
        let offers = |id, administers| {
            let account = Account { id, administers };
            let mut ui = simulator(wiki.view(&Localizer::english(), &LIGHT, account));
            assert!(right_click(&mut ui, "Printers"));
            ui.find("Delete…").is_ok()
        };

        assert!(offers(Some(ANN), false));
        assert!(offers(None, true));
        assert!(!offers(Some(Uuid::from_u128(0xb0)), false));
    }

    #[test]
    fn the_menu_of_a_row_has_the_commands_of_the_page() {
        let (wiki, _live) = wiki();
        let sent = |words| from_menu(simulator(view(&wiki)), "Printers", words);

        assert!(matches!(sent("Edit")[..], [.., Message::Edit(PRINTERS)]));
        assert!(matches!(
            sent("Rename")[..],
            [.., Message::Rename(PRINTERS)]
        ));
        assert!(matches!(
            sent("Move…")[..],
            [.., Message::AskMove(PRINTERS)]
        ));
        assert!(matches!(
            sent("Delete…")[..],
            [.., Message::Delete(PRINTERS)]
        ));
    }

    #[test]
    fn a_page_that_is_not_in_the_wiki_anymore_closes() {
        let (mut wiki, mut live) = wiki();
        let _ = wiki.update(Message::Edit(PRINTERS), &mut live);

        let left = vec![page(11, None, "House rules"), page(13, None, "Paper")];
        let _ = wiki.update(Message::Loaded(PRESS, Ok(left)), &mut live);
        show(&mut wiki, &mut live);

        assert_eq!(open(&wiki), Some(RULES));
    }

    #[test]
    fn a_wiki_without_a_page_offers_the_first_one() {
        let (mut wiki, mut live) = wiki();
        let _ = wiki.update(Message::Loaded(PRESS, Ok(Vec::new())), &mut live);

        clicks(&mut wiki, &mut live, "New page");

        assert!(simulator(view(&wiki)).find(id(NAME_INPUT)).is_ok());
    }

    #[test]
    fn an_older_server_has_no_wiki() {
        for status in [404, 405] {
            let mut live = live_at("https://press.example.com");
            let mut wiki = Wiki::default();
            let _ = wiki.load(PRESS, &mut live);

            let old = Message::Loaded(PRESS, Err(Problem::Status(status)));
            let _ = wiki.update(old, &mut live);

            let words = Localizer::english().text("wiki-old-server");
            assert!(simulator(view(&wiki)).find(words.as_str()).is_ok());
        }
    }

    #[test]
    fn an_earlier_text_comes_back_from_the_history() {
        let (mut wiki, mut live) = wiki();
        text_comes(&mut wiki, &mut live, RULES, "No comma.\nInk.\n");
        let _ = wiki.update(Message::ShowHistory, &mut live);
        let at = jiff::Timestamp::UNIX_EPOCH;
        let steps = vec![EditStep {
            first: 1,
            last: 3,
            created_by: None,
            author_name: "Ben Cole".to_owned(),
            started_at: at,
            ended_at: at,
        }];
        let loaded = history_view::Message::EditsLoaded(Ok(steps));
        let _ = wiki.update(Message::History(loaded), &mut live);
        for (sequence, text) in [(0, "Ink.\n"), (3, "Use the serial comma.\nInk.\n")] {
            let text = EditText {
                document_id: RULES,
                sequence,
                text: text.to_owned(),
            };
            let loaded = history_view::Message::EditTextLoaded(Ok(text));
            let _ = wiki.update(Message::History(loaded), &mut live);
        }

        let restore = Message::History(history_view::Message::Restore);
        let _ = wiki.update(restore, &mut live);

        assert_eq!(wiki.text(), "Use the serial comma.\nInk.\n");
        assert_eq!(live.text(RULES).unwrap().0, wiki.text());
    }

    #[test]
    fn a_page_names_the_person_who_changed_it_last() {
        let (mut wiki, mut live) = wiki();
        text_comes(&mut wiki, &mut live, RULES, "Ink.\n");
        for page in wiki.pages.iter_mut().flatten() {
            page.changed_by_name = Some("Ben Cole".to_owned());
        }
        let _ = wiki.update(Message::Edit(RULES), &mut live);
        let name = |wiki: &Wiki| wiki.find(RULES).unwrap().changed_by_name.clone();

        let _ = wiki.update(Message::Editor(Action::SelectAll), &mut live);
        assert_eq!(name(&wiki).as_deref(), Some("Ben Cole"));
        let _ = wiki.update(Message::Editor(Action::Insert("A".to_owned())), &mut live);
        assert_eq!(name(&wiki).as_deref(), Some("Ann Lee"));
    }

    #[test]
    fn an_early_list_does_not_take_the_time_of_the_last_change_away() {
        let (mut wiki, mut live) = wiki();
        live.event(Event::Connected(7)).unwrap();
        text_comes(&mut wiki, &mut live, RULES, "Ink.\n");
        let _ = wiki.update(Message::Edit(RULES), &mut live);
        let _ = wiki.update(Message::Editor(Action::Insert("A".to_owned())), &mut live);
        let list = |person: &str| {
            let mut pages = pages();
            pages[0].changed_by_name = Some(person.to_owned());
            Message::Loaded(PRESS, Ok(pages))
        };
        let name = |wiki: &Wiki| wiki.find(RULES).unwrap().changed_by_name.clone();

        let _ = wiki.update(Message::Done, &mut live);
        let _ = wiki.update(list("Ben Cole"), &mut live);
        assert_eq!(name(&wiki).as_deref(), Some("Ann Lee"));
        show(&mut wiki, &mut live);
        assert_eq!(wiki.refresh(&mut live, true, &LIGHT).units(), 0);

        // The server has the text now.
        let (document, id) = (RULES, 1);
        let stored = ServerMessage::Ack { document, id };
        live.event(Event::Received(stored)).unwrap();
        assert!(wiki.refresh(&mut live, true, &LIGHT).units() > 0);
        assert_eq!(wiki.refresh(&mut live, true, &LIGHT).units(), 0);
        let _ = wiki.update(list("Cleo Park"), &mut live);
        assert_eq!(name(&wiki).as_deref(), Some("Cleo Park"));
    }

    #[test]
    fn the_list_loads_again_after_a_change_of_another_person() {
        let (mut wiki, mut live) = wiki();
        text_comes(&mut wiki, &mut live, RULES, "Ink.\n");
        assert_eq!(wiki.refresh(&mut live, true, &LIGHT).units(), 0);

        let changes = ChangeSet::new(5, [Edit::insert(Position::new(0), "A")]).unwrap();
        let arrived = Arrived {
            document: RULES,
            changes,
            suggestions: Vec::new(),
        };
        assert!(wiki.arrived(arrived, &live).is_none());

        assert!(wiki.refresh(&mut live, true, &LIGHT).units() > 0);
        assert_eq!(wiki.refresh(&mut live, true, &LIGHT).units(), 0);
    }

    #[test]
    fn escape_closes_the_name_field_and_then_the_editor() {
        let (mut wiki, mut live) = wiki();
        assert!(wiki.escape().is_none());
        let _ = wiki.update(Message::Edit(RULES), &mut live);
        let _ = wiki.update(Message::Rename(RULES), &mut live);

        for _ in 0..2 {
            let message = wiki.escape().unwrap();
            let _ = wiki.update(message, &mut live);
        }

        assert!(wiki.naming.is_none());
        assert!(!wiki.page.as_ref().unwrap().writes);
    }
}
