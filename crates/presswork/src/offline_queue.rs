use std::path::PathBuf;
use std::time::Duration;

use iced::alignment::Vertical;
use iced::widget::{button, column, container, row};
use iced::{Element, Fill, Task};
use presswork_api::{
    ChecklistItemChange, Comment, NewTask, NewTicket, Task as ProjectTask, TaskChange, Ticket,
    TicketChange,
};
use presswork_client::{Api, ClientError};
use presswork_project::{read_kept_list, write_kept};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::scrollable;
use presswork_ui::widget::text;
use presswork_ui::{font_size, size, space as gap};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::server_dialog::{Connection, Problem, problem};
use crate::tool_header;

const FILE: &str = "offline-queue.json";
const SEND_NOW: &str = "offline-send-now-button";
const SHORT: usize = 60;
const NOT_FOUND: &str = "not_found";
/// The time between two attempts while the live connection is open.
pub(crate) const PAUSE: Duration = Duration::from_secs(30);

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 17] = [
    "offline-add-item",
    "offline-change-item",
    "offline-delete-item",
    "offline-delete-task",
    "offline-task-comment",
    "offline-chat-message",
    "offline-toggle",
    "offline-title",
    "offline-send-now",
    "offline-discard",
    "offline-waiting",
    "offline-refused",
    "offline-new-ticket",
    "offline-comment",
    "offline-change-ticket",
    "offline-new-task",
    "offline-change-task",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Change {
    NewTicket {
        document: Uuid,
        ticket: NewTicket,
    },
    Comment {
        ticket: Uuid,
        text: String,
    },
    EditTicket {
        ticket: Uuid,
        change: TicketChange,
    },
    NewTask {
        project: Uuid,
        task: NewTask,
    },
    EditTask {
        task: Uuid,
        change: TaskChange,
    },
    DeleteTask {
        task: Uuid,
    },
    TaskComment {
        task: Uuid,
        text: String,
    },
    AddItem {
        task: Uuid,
        text: String,
    },
    EditItem {
        task: Uuid,
        item: Uuid,
        change: ChecklistItemChange,
    },
    DeleteItem {
        task: Uuid,
        item: Uuid,
    },
    ChatMessage {
        channel: Uuid,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reply_to: Option<Uuid>,
    },
}

/// A change that has no answer from the server. The server can have the change already, so
/// each attempt to send it uses the same key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unsent {
    key: Uuid,
    pub(crate) change: Change,
}

impl From<Change> for Unsent {
    fn from(change: Change) -> Self {
        Self {
            key: Uuid::now_v7(),
            change,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Sent {
    Ticket(Box<Ticket>),
    Task(Box<ProjectTask>),
    Deleted(Uuid),
    Comment(Uuid, Box<Comment>),
    Said,
}

impl Sent {
    pub(crate) fn ticket(result: Result<Self, Problem>) -> Result<Ticket, Problem> {
        match result? {
            Self::Ticket(ticket) => Ok(*ticket),
            _ => Err(Problem::Status(500)),
        }
    }

    pub(crate) fn task(result: Result<Self, Problem>) -> Result<ProjectTask, Problem> {
        match result? {
            Self::Task(task) => Ok(*task),
            _ => Err(Problem::Status(500)),
        }
    }

    pub(crate) fn deleted(result: Result<Self, Problem>) -> Result<(), Problem> {
        match result? {
            Self::Deleted(_) => Ok(()),
            _ => Err(Problem::Status(500)),
        }
    }

    pub(crate) fn comment(result: Result<Self, Problem>) -> Result<Comment, Problem> {
        match result? {
            Self::Comment(_, comment) => Ok(*comment),
            _ => Err(Problem::Status(500)),
        }
    }
}

pub(crate) async fn send(api: &Api, token: &str, change: &Change) -> Result<Sent, ClientError> {
    Ok(match change {
        Change::NewTicket { document, ticket } => {
            Sent::Ticket(Box::new(api.create_ticket(token, *document, ticket).await?))
        }
        Change::Comment { ticket, text } => {
            Sent::Ticket(Box::new(api.comment_ticket(token, *ticket, text).await?))
        }
        Change::EditTicket { ticket, change } => {
            Sent::Ticket(Box::new(api.change_ticket(token, *ticket, change).await?))
        }
        Change::NewTask { project, task } => {
            Sent::Task(Box::new(api.create_task(token, *project, task).await?))
        }
        Change::EditTask { task, change } => {
            Sent::Task(Box::new(api.update_task(token, *task, change).await?))
        }
        Change::DeleteTask { task } => match api.delete_task(token, *task).await {
            Err(ClientError::Refused { code, .. }) if code == NOT_FOUND => Sent::Deleted(*task),
            Err(error) => return Err(error),
            Ok(()) => Sent::Deleted(*task),
        },
        Change::TaskComment { task, text } => {
            Sent::Comment(*task, Box::new(api.comment_task(token, *task, text).await?))
        }
        Change::AddItem { task, text } => {
            Sent::Task(Box::new(api.add_checklist_item(token, *task, text).await?))
        }
        Change::EditItem { task, item, change } => {
            let changed = api.change_checklist_item(token, *task, *item, change);
            Sent::Task(Box::new(changed.await?))
        }
        Change::DeleteItem { task, item } => {
            let changed = api.delete_checklist_item(token, *task, *item);
            Sent::Task(Box::new(changed.await?))
        }
        Change::ChatMessage {
            channel,
            text,
            reply_to,
        } => {
            api.post_chat_message(token, *channel, text, *reply_to)
                .await?;
            Sent::Said
        }
    })
}

pub(crate) fn request<M: Send + 'static>(
    connection: &Connection,
    change: Change,
    done: impl FnOnce(Result<Sent, Problem>) -> M + Send + 'static,
    queued: impl FnOnce(Unsent) -> M + Send + 'static,
) -> Task<M> {
    let Connection { api, token, .. } = connection.clone();
    let unsent = Unsent::from(change);
    Task::perform(
        async move {
            match send(&api.once(unsent.key), &token, &unsent.change).await {
                Ok(sent) => Ok(sent),
                Err(error) => match problem(error) {
                    Problem::Unreachable => Err(None),
                    other => Err(Some(other)),
                },
            }
            .map_err(|failure| (failure, unsent))
        },
        move |result| match result {
            Ok(sent) => done(Ok(sent)),
            Err((Some(problem), _)) => done(Err(problem)),
            Err((None, unsent)) => queued(unsent),
        },
    )
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Entry {
    pub(crate) id: u64,
    #[serde(default = "Uuid::now_v7")]
    pub(crate) key: Uuid,
    pub(crate) server: String,
    pub(crate) account: String,
    pub(crate) change: Change,
    #[serde(default)]
    pub(crate) refused: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Toggle,
    Close,
    SendNow,
    Discard(u64),
}

#[derive(Debug, Default)]
pub(crate) struct OfflineQueue {
    file: Option<PathBuf>,
    entries: Vec<Entry>,
    open: bool,
}

impl OfflineQueue {
    pub(crate) fn load(file: Option<PathBuf>) -> Self {
        let entries = file.as_deref().map_or_else(Vec::new, read_kept_list);
        Self {
            file,
            entries,
            open: false,
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn close(&mut self) {
        self.open = false;
    }

    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub(crate) fn push(&mut self, connection: &Connection, unsent: impl Into<Unsent>) {
        let Unsent { key, change } = unsent.into();
        let id = self.entries.iter().map(|entry| entry.id).max().unwrap_or(0) + 1;
        self.entries.push(Entry {
            id,
            key,
            server: connection.api.server().to_owned(),
            account: connection.user_name.clone(),
            change,
            refused: None,
        });
        self.save();
    }

    pub(crate) fn hand_over(&mut self) -> (Option<PathBuf>, Vec<Entry>) {
        (self.file.take(), std::mem::take(&mut self.entries))
    }

    pub(crate) fn take_over(&mut self, file: Option<PathBuf>, entries: Vec<Entry>) {
        if self.file.is_none() {
            self.file = file;
        }
        for mut entry in entries {
            entry.id = self.entries.iter().map(|kept| kept.id).max().unwrap_or(0) + 1;
            self.entries.push(entry);
        }
        self.save();
    }

    pub(crate) fn entries_for<'a>(
        &'a self,
        connection: &'a Connection,
    ) -> impl Iterator<Item = &'a Entry> + 'a {
        self.entries.iter().filter(move |entry| {
            entry.server == connection.api.server() && entry.account == connection.user_name
        })
    }

    pub(crate) fn next_waiting<'a>(&'a self, connection: &'a Connection) -> Option<&'a Entry> {
        self.entries_for(connection)
            .find(|entry| entry.refused.is_none())
    }

    pub(crate) fn sent(&mut self, id: u64) {
        self.entries.retain(|entry| entry.id != id);
        self.save();
    }

    pub(crate) fn refused(&mut self, id: u64, reason: String) {
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) {
            entry.refused = Some(reason);
        }
        self.save();
    }

    pub(crate) fn discard(&mut self, id: u64) {
        self.sent(id);
    }

    pub(crate) fn retry_refused(&mut self, connection: &Connection) {
        let server = connection.api.server().to_owned();
        for entry in &mut self.entries {
            if entry.server == server && entry.account == connection.user_name {
                entry.refused = None;
            }
        }
        self.save();
    }

    fn save(&self) {
        let Some(file) = &self.file else {
            return;
        };
        if let Err(error) = write_kept(file, &self.entries) {
            tracing::warn!(%error, path = %file.display(), "The offline queue was not saved");
        }
    }

    pub(crate) fn toggle_button<'a>(
        &self,
        connection: &Connection,
        localizer: &Localizer,
    ) -> Option<Element<'a, Message>> {
        let count = self.entries_for(connection).count();
        if count == 0 {
            return None;
        }
        let mut args = FluentArgs::new();
        args.set("count", count);
        let tone = if self
            .entries_for(connection)
            .any(|entry| entry.refused.is_some())
        {
            Tone::Danger
        } else {
            Tone::Warning
        };
        Some(
            button(
                row![
                    icon(Icon::CloudOff)
                        .size(size::ICON_SMALL)
                        .style(style::tone(tone)),
                    text(localizer.format("offline-toggle", &args)).size(font_size::SMALL)
                ]
                .spacing(gap::XS)
                .align_y(Vertical::Center),
            )
            .padding([gap::XXS, gap::S])
            .style(style::tab(self.open))
            .on_press(Message::Toggle)
            .into(),
        )
    }

    pub(crate) fn view<'a>(
        &'a self,
        connection: &'a Connection,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let header = tool_header::view(
            localizer,
            "offline",
            localizer.text("offline-title"),
            vec![tool_header::action(
                Icon::RotateCw,
                localizer.text("offline-send-now"),
                Message::SendNow,
                SEND_NOW,
            )],
            Message::Close,
        );
        let rows = self.entries_for(connection).map(|entry| {
            let state: Element<'a, Message> = match &entry.refused {
                None => text(localizer.text("offline-waiting"))
                    .size(font_size::SMALL)
                    .style(style::muted)
                    .into(),
                Some(reason) => {
                    let mut args = FluentArgs::new();
                    args.set("reason", reason.clone());
                    text(localizer.format("offline-refused", &args))
                        .size(font_size::SMALL)
                        .style(style::tone(Tone::Danger))
                        .into()
                }
            };
            row![
                column![
                    text(describe(&entry.change, localizer)).size(font_size::SMALL),
                    state
                ]
                .spacing(gap::XXS)
                .width(Fill),
                button(text(localizer.text("offline-discard")).size(font_size::SMALL))
                    .padding([gap::XXS, gap::S])
                    .style(style::link)
                    .on_press(Message::Discard(entry.id)),
            ]
            .spacing(gap::S)
            .align_y(Vertical::Center)
            .into()
        });
        container(
            column![
                header,
                scrollable(column(rows).spacing(gap::S)).height(Fill)
            ]
            .spacing(gap::S),
        )
        .padding([gap::S, gap::M])
        .width(Fill)
        .height(size::PANEL)
        .style(style::panel)
        .into()
    }
}

pub(crate) fn describe(change: &Change, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    let id = match change {
        Change::NewTicket { ticket, .. } => {
            args.set("quote", short(&ticket.anchor.quote));
            "offline-new-ticket"
        }
        Change::Comment { text, .. } => {
            args.set("text", short(text));
            "offline-comment"
        }
        Change::EditTicket { .. } => "offline-change-ticket",
        Change::NewTask { task, .. } => {
            args.set("title", short(&task.title));
            "offline-new-task"
        }
        Change::EditTask { .. } => "offline-change-task",
        Change::DeleteTask { .. } => "offline-delete-task",
        Change::TaskComment { text, .. } => {
            args.set("text", short(text));
            "offline-task-comment"
        }
        Change::AddItem { text, .. } => {
            args.set("text", short(text));
            "offline-add-item"
        }
        Change::EditItem { .. } => "offline-change-item",
        Change::DeleteItem { .. } => "offline-delete-item",
        Change::ChatMessage { text, .. } => {
            args.set("text", short(text));
            "offline-chat-message"
        }
    };
    localizer.format(id, &args)
}

fn short(text: &str) -> String {
    let mut short: String = text.chars().take(SHORT).collect();
    if text.chars().count() > SHORT {
        short.push('…');
    }
    short
}

pub(crate) fn offline_queue_file() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|folders| folders.data_local_dir().join(FILE))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use iced_test::simulator;
    use presswork_api::{Anchor, Patch, TaskState, TicketState};

    use super::*;

    fn connection(server: &str, account: &str) -> Connection {
        Connection {
            api: Api::new(server).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: account.to_owned(),
        }
    }

    fn comment(text: &str) -> Change {
        Change::Comment {
            ticket: Uuid::from_u128(1),
            text: text.to_owned(),
        }
    }

    #[test]
    fn a_closed_window_hands_its_queue_to_a_window_that_stays() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("queue.json");
        let ann = connection("https://press.example.com", "Ann");
        let mut closing = OfflineQueue::load(Some(file.clone()));
        closing.push(&ann, comment("First"));
        let mut staying = OfflineQueue::default();
        staying.push(&ann, comment("Second"));

        let (kept, entries) = closing.hand_over();
        staying.take_over(kept, entries);

        let saved = OfflineQueue::load(Some(file));
        let texts: Vec<(u64, &Change)> = saved
            .entries_for(&ann)
            .map(|entry| (entry.id, &entry.change))
            .collect();
        assert_eq!(texts, [(1, &comment("Second")), (2, &comment("First"))]);
        assert!(closing.entries_for(&ann).next().is_none());
    }

    #[test]
    fn each_text_of_the_queue_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_change_survives_json() {
        let changes = [
            Change::NewTicket {
                document: Uuid::from_u128(1),
                ticket: NewTicket {
                    anchor: Anchor {
                        start: vec![1],
                        end: vec![2],
                        quote: "four".to_owned(),
                    },
                    text: "Which?".to_owned(),
                },
            },
            comment("Twelve."),
            Change::EditTicket {
                ticket: Uuid::from_u128(1),
                change: TicketChange {
                    state: Some(TicketState::Resolved),
                    assignee_id: Patch::Clear,
                },
            },
            Change::NewTask {
                project: Uuid::from_u128(2),
                task: NewTask {
                    title: "Proof the cover".to_owned(),
                    ..NewTask::default()
                },
            },
            Change::EditTask {
                task: Uuid::from_u128(3),
                change: TaskChange {
                    state: Some(TaskState::Done),
                    ..TaskChange::default()
                },
            },
            Change::DeleteTask {
                task: Uuid::from_u128(3),
            },
            Change::TaskComment {
                task: Uuid::from_u128(3),
                text: "Which width?".to_owned(),
            },
            Change::ChatMessage {
                channel: Uuid::from_u128(4),
                text: "Back soon.".to_owned(),
                reply_to: Some(Uuid::from_u128(5)),
            },
        ];

        for change in changes {
            let json = serde_json::to_string(&change).unwrap();
            assert_eq!(
                serde_json::from_str::<Change>(&json).unwrap(),
                change,
                "{json}"
            );
        }
    }

    #[derive(Debug)]
    enum Outcome {
        Done,
        Queued(Unsent),
    }

    #[test]
    fn a_waiting_chat_message_goes_to_its_channel() {
        let channel = Uuid::from_u128(4);
        let said = serde_json::json!({
            "id": Uuid::from_u128(6),
            "organization": Uuid::from_u128(7),
            "author": Uuid::from_u128(8),
            "author_name": "Ann",
            "text": "Back soon.",
            "sent_at": "2026-12-03T08:00:00Z",
            "channel": channel,
        });
        let base = crate::testing::serve(vec![
            crate::testing::Route::json(
                &format!("POST /api/v1/channels/{channel}/messages"),
                &said,
            )
            .status(201),
        ]);
        let change = Change::ChatMessage {
            channel,
            text: "Back soon.".to_owned(),
            reply_to: None,
        };

        let outcomes = crate::testing::run_task(request(
            &connection(&base, "Ann"),
            change,
            |result| result.map(|_| ()),
            |_| Err(Problem::Unreachable),
        ));

        assert!(matches!(outcomes.as_slice(), [Ok(())]), "{outcomes:?}");
    }

    #[test]
    fn a_change_for_a_server_that_does_not_answer_goes_into_the_queue() {
        let offline = connection("http://127.0.0.1:1", "Ann");

        let outcomes = crate::testing::run_task(request(
            &offline,
            comment("Twelve."),
            |_| Outcome::Done,
            Outcome::Queued,
        ));

        assert!(
            matches!(outcomes.as_slice(), [Outcome::Queued(unsent)] if unsent.change == comment("Twelve.")),
            "{outcomes:?}"
        );
    }

    #[test]
    fn a_change_keeps_its_key_in_the_queue_and_on_disk() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let ann = connection("https://press.example.com", "Ann");
        let mut queue = OfflineQueue::load(Some(file.clone()));
        let unsent = Unsent::from(comment("Twelve."));

        queue.push(&ann, unsent.clone());

        let loaded = OfflineQueue::load(Some(file));
        assert_eq!(loaded.next_waiting(&ann).unwrap().key, unsent.key);
    }

    #[test]
    fn a_queue_of_an_older_version_without_keys_loads() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let ann = connection("https://press.example.com", "Ann");
        let mut queue = OfflineQueue::load(Some(file.clone()));
        queue.push(&ann, comment("Twelve."));
        let text = fs::read_to_string(&file).unwrap();
        let mut entries: serde_json::Value = serde_json::from_str(&text).unwrap();
        entries[0].as_object_mut().unwrap().remove("key").unwrap();
        fs::write(&file, entries.to_string()).unwrap();

        let loaded = OfflineQueue::load(Some(file));

        assert_eq!(
            loaded.next_waiting(&ann).unwrap().change,
            comment("Twelve.")
        );
    }

    #[test]
    fn a_task_that_is_already_deleted_counts_as_deleted() {
        let task = Uuid::from_u128(3);
        let gone = serde_json::json!({
            "code": "not_found",
            "message": "The item does not exist.",
        });
        let base = crate::testing::serve(vec![
            crate::testing::Route::json(&format!("DELETE /api/v1/tasks/{task}"), &gone).status(404),
        ]);

        let outcomes = crate::testing::run_task(request(
            &connection(&base, "Ann"),
            Change::DeleteTask { task },
            Sent::deleted,
            |_| Err(Problem::Unreachable),
        ));

        assert!(matches!(outcomes.as_slice(), [Ok(())]), "{outcomes:?}");
    }

    #[test]
    fn the_queue_keeps_its_order_on_disk_and_only_for_its_account() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("data").join(FILE);
        let ann = connection("https://press.example.com", "Ann");
        let bob = connection("https://press.example.com", "Bob");
        let elsewhere = connection("https://other.example.com", "Ann");
        let mut queue = OfflineQueue::load(Some(file.clone()));

        queue.push(&ann, comment("First."));
        queue.push(&ann, comment("Second."));
        queue.push(&bob, comment("Of Bob."));

        let loaded = OfflineQueue::load(Some(file));
        let texts: Vec<&Change> = loaded
            .entries_for(&ann)
            .map(|entry| &entry.change)
            .collect();
        assert_eq!(texts, [&comment("First."), &comment("Second.")]);
        assert_eq!(loaded.entries_for(&elsewhere).count(), 0);
        assert_eq!(
            loaded.next_waiting(&bob).unwrap().change,
            comment("Of Bob.")
        );
    }

    #[test]
    fn a_refused_change_waits_for_the_person_and_a_sent_change_goes() {
        let ann = connection("https://press.example.com", "Ann");
        let mut queue = OfflineQueue::default();
        queue.push(&ann, comment("First."));
        queue.push(&ann, comment("Second."));
        let first = queue.next_waiting(&ann).unwrap().id;

        queue.refused(
            first,
            "You do not have the permission for this function.".to_owned(),
        );
        let second = queue.next_waiting(&ann).unwrap().id;
        queue.sent(second);

        assert_eq!(queue.next_waiting(&ann), None);
        assert_eq!(queue.entries_for(&ann).count(), 1);
        queue.retry_refused(&ann);
        assert_eq!(queue.next_waiting(&ann).unwrap().id, first);
        queue.discard(first);
        assert_eq!(queue.entries_for(&ann).count(), 0);
    }

    #[test]
    fn the_panel_shows_each_change_and_its_state() {
        let localizer = Localizer::english();
        let ann = connection("https://press.example.com", "Ann");
        let mut queue = OfflineQueue::default();
        queue.push(&ann, comment("Twelve."));
        queue.push(
            &ann,
            Change::NewTask {
                project: Uuid::from_u128(2),
                task: NewTask {
                    title: "Proof the cover".to_owned(),
                    ..NewTask::default()
                },
            },
        );
        queue.refused(2, "The project does not exist.".to_owned());
        queue.push(
            &ann,
            Change::TaskComment {
                task: Uuid::from_u128(3),
                text: "Which width?".to_owned(),
            },
        );

        let mut ui = simulator(queue.view(&ann, &localizer));
        for words in [
            "Changes to send",
            "Reply: Twelve.",
            "Waits for the connection.",
            "New task: Proof the cover",
            "Comment: Which width?",
            "The server refused the change: The project does not exist.",
        ] {
            assert!(ui.find(words).is_ok(), "{words} is not shown");
        }
        assert!(
            simulator(queue.toggle_button(&ann, &localizer).unwrap())
                .find("To send: 3")
                .is_ok()
        );
        assert!(
            queue
                .toggle_button(&connection("https://other.example.com", "Ann"), &localizer)
                .is_none()
        );
    }

    #[test]
    fn the_header_sends_now_and_hides_the_panel() {
        let localizer = Localizer::english();
        let ann = connection("https://press.example.com", "Ann");
        let queue = OfflineQueue::default();

        let click = |id: String| {
            let mut ui = simulator(queue.view(&ann, &localizer));
            ui.click(iced_test::selector::id(id)).unwrap();
            ui.into_messages().collect::<Vec<Message>>()
        };

        assert!(matches!(
            click(SEND_NOW.to_owned()).as_slice(),
            [Message::SendNow]
        ));
        assert!(matches!(
            click(tool_header::hide_id("offline")).as_slice(),
            [Message::Close]
        ));
    }
}
