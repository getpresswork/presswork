use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use axum::body::Bytes;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use presswork_api::live::{self, ACCESS_PROTOCOL, ClientMessage, Peer, Presence, ServerMessage};
use presswork_domain::{Action, allowed};
use presswork_sync::SyncError;
use tokio::sync::mpsc;
use tokio::time::{Instant, MissedTickBehavior, interval_at, timeout};
use uuid::Uuid;

use crate::chat::{self, ChatError};
use crate::hub::{HubError, Outbox, Outgoing, Room, Subscriber};
use crate::routes::AppState;
use crate::{access, accounts, documents, sessions, wiki};

const HELLO_TIME: Duration = Duration::from_secs(10);
const MAX_MESSAGE_BYTES: usize = 16 * 1024 * 1024;
const MAX_SELECTIONS: usize = 64;
const MAX_CURSOR_BYTES: usize = 256;

static CONNECTIONS: AtomicU64 = AtomicU64::new(1);

pub(crate) async fn upgrade(State(state): State<AppState>, upgrade: WebSocketUpgrade) -> Response {
    upgrade
        .max_message_size(MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| session(socket, state))
}

/// The times that show a lost connection.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rhythm {
    pub(crate) ping: Duration,
    pub(crate) silence: Duration,
}

impl Default for Rhythm {
    fn default() -> Self {
        Self {
            ping: live::PING_INTERVAL,
            silence: live::SILENCE_LIMIT,
        }
    }
}

struct Connection {
    id: u64,
    user: Uuid,
    name: String,
    protocol: u32,
    outbox: Outbox,
    subscriptions: HashMap<Uuid, Subscription>,
    chats: HashSet<Uuid>,
}

struct Subscription {
    room: Arc<Room>,
    can_edit: bool,
}

struct Greeted {
    identity: sessions::Identity,
    token: String,
    name: String,
    protocol: u32,
}

async fn session(mut socket: WebSocket, state: AppState) {
    let id = CONNECTIONS.fetch_add(1, Ordering::Relaxed);
    let Some(greeted) = hello(&mut socket, &state, id).await else {
        return;
    };
    let (outbox, mut inbox) = mpsc::unbounded_channel();
    let mut connection = Connection {
        id,
        user: greeted.identity.user_id,
        name: greeted.name,
        protocol: greeted.protocol,
        outbox,
        subscriptions: HashMap::new(),
        chats: HashSet::new(),
    };
    state
        .hub
        .greet(
            greeted.identity,
            id,
            connection.protocol,
            connection.outbox.clone(),
        )
        .await;
    // The session can end between the greeting and this line. Then nobody closes the
    // connection.
    if !is_signed_in(&state, &greeted.token).await {
        state.hub.forget(connection.user, id).await;
        return;
    }
    let Rhythm { ping, silence } = state.rhythm;
    let mut pings = interval_at(Instant::now() + ping, ping);
    pings.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut heard = Instant::now();
    loop {
        let message = tokio::select! {
            incoming = socket.recv() => {
                heard = Instant::now();
                match incoming {
                    Some(Ok(Message::Binary(bytes))) => {
                        match connection.handle(&state, &bytes).await {
                            Ok(()) => continue,
                            Err(answer) => encoded(&answer),
                        }
                    }
                    Some(Ok(Message::Close(_)) | Err(_)) | None => break,
                    Some(Ok(_)) => continue,
                }
            }
            outgoing = inbox.recv() => match outgoing {
                Some(Outgoing::Message(message)) if !connection.gets(&message) => continue,
                Some(Outgoing::Message(message)) => encoded(&message),
                Some(Outgoing::Recheck { organization }) => {
                    if !connection.recheck(&state).await {
                        break;
                    }
                    encoded(&ServerMessage::AccessChanged { organization })
                }
                Some(Outgoing::Close) | None => break,
            },
            _ = pings.tick() => {
                if heard.elapsed() >= silence {
                    break;
                }
                Ok(Message::Ping(Bytes::new()))
            }
        };
        // A client that does not read cannot keep the messages of the others in the memory.
        let Ok(message) = message else {
            break;
        };
        if !matches!(timeout(silence, socket.send(message)).await, Ok(Ok(()))) {
            break;
        }
    }
    for subscription in connection.subscriptions.values() {
        state.hub.leave(&subscription.room, connection.id).await;
    }
    for channel in &connection.chats {
        state.hub.leave_chat(*channel, connection.id).await;
    }
    state.hub.forget(connection.user, connection.id).await;
}

async fn is_signed_in(state: &AppState, token: &str) -> bool {
    match sessions::identify(&state.database, token).await {
        Ok(identity) => identity.is_some(),
        Err(problem) => {
            tracing::warn!(error = %problem, "The session of a live connection is not known");
            false
        }
    }
}

async fn hello(socket: &mut WebSocket, state: &AppState, connection: u64) -> Option<Greeted> {
    let hello = match timeout(HELLO_TIME, socket.recv()).await {
        Ok(Some(Ok(Message::Binary(bytes)))) => live::decode::<ClientMessage>(&bytes).ok(),
        _ => None,
    };
    let Some(ClientMessage::Hello { protocol, token }) = hello else {
        refuse(socket, invalid("The first message must be Hello.")).await;
        return None;
    };
    if !live::supported(protocol) {
        refuse(
            socket,
            error(
                live::refusal(protocol),
                "The server uses a different version of the live protocol.",
            ),
        )
        .await;
        return None;
    }
    let identity = match sessions::identify(&state.database, &token).await {
        Ok(Some(signed)) => accounts::user_name(&state.database, signed.user_id)
            .await
            .map(|name| name.map(|name| (signed, name)))
            .map_err(|problem| failed(&problem)),
        Ok(None) => Ok(None),
        Err(problem) => Err(failed(&problem)),
    };
    match identity {
        Ok(Some((identity, name))) => {
            let user = identity.user_id;
            send(socket, &ServerMessage::Welcome { user, connection })
                .await
                .ok()?;
            Some(Greeted {
                identity,
                token,
                name,
                protocol,
            })
        }
        Ok(None) => {
            refuse(
                socket,
                error("unauthenticated", "Sign in to use this function."),
            )
            .await;
            None
        }
        Err(answer) => {
            refuse(socket, answer).await;
            None
        }
    }
}

impl Connection {
    async fn handle(&mut self, state: &AppState, bytes: &[u8]) -> Result<(), ServerMessage> {
        match live::decode::<ClientMessage>(bytes) {
            Ok(ClientMessage::Subscribe { document, version }) => {
                self.subscribe(state, document, &version).await
            }
            Ok(ClientMessage::Updates { document, id, data }) => {
                self.publish(state, document, id, data).await
            }
            Ok(ClientMessage::Join {
                organization,
                channel,
            }) => self.join(state, organization, channel).await,
            Ok(ClientMessage::Say {
                organization,
                channel,
                text,
                reply_to,
            }) => {
                self.say(state, organization, channel, &text, reply_to)
                    .await
            }
            Ok(ClientMessage::Thread {
                organization,
                message,
            }) => self.thread(state, organization, message).await,
            Ok(ClientMessage::Read {
                organization,
                channel,
            }) => self.read(state, organization, channel).await,
            Ok(ClientMessage::Presence { document, presence }) => {
                self.presence(document, presence).await
            }
            Ok(ClientMessage::Hello { .. }) => {
                Err(invalid("The connection has a session already."))
            }
            Err(_) => Err(invalid("The message is not valid.")),
        }
    }

    async fn subscribe(
        &mut self,
        state: &AppState,
        document: Uuid,
        version: &[u8],
    ) -> Result<(), ServerMessage> {
        let can_edit = can_edit_document(state, self.user, document).await?;
        let subscriber = Subscriber {
            connection: self.id,
            outbox: self.outbox.clone(),
            presence: live::presence_protocol(self.protocol),
        };
        let room = state
            .hub
            .subscribe(document, subscriber, version, || {
                documents::updates(&state.database, document)
            })
            .await
            .map_err(hub_error)?;
        self.subscriptions
            .insert(document, Subscription { room, can_edit });
        Ok(())
    }

    async fn publish(
        &self,
        state: &AppState,
        document: Uuid,
        id: u64,
        data: Vec<u8>,
    ) -> Result<(), ServerMessage> {
        let Some(Subscription { room, can_edit }) = self.subscriptions.get(&document) else {
            return Err(invalid(
                "Subscribe to the document before you send changes.",
            ));
        };
        if !can_edit {
            return Err(forbidden());
        }
        let pool = state.database.clone();
        let author = self.user;
        room.publish(self.id, id, data, |data| async move {
            documents::append_update(&pool, document, author, &data).await
        })
        .await
        .map_err(hub_error)
    }

    async fn presence(&self, document: Uuid, presence: Presence) -> Result<(), ServerMessage> {
        let Some(subscription) = self.subscriptions.get(&document) else {
            return Err(invalid(
                "Subscribe to the document before you send your presence.",
            ));
        };
        let too_large = presence.selections.len() > MAX_SELECTIONS
            || presence
                .selections
                .iter()
                .flat_map(|selection| [&selection.anchor, &selection.head])
                .chain(&presence.view)
                .any(|cursor| cursor.len() > MAX_CURSOR_BYTES);
        if too_large {
            return Err(invalid("The presence is too large."));
        }
        let peer = Peer {
            connection: self.id,
            user: self.user,
            name: self.name.clone(),
        };
        subscription.room.presence(peer, presence).await;
        Ok(())
    }
}

impl Connection {
    /// Reads the permissions again for all that is open. With false, the connection must end:
    /// the client is too old to hear about the change, or the server cannot read the permissions.
    async fn recheck(&mut self, state: &AppState) -> bool {
        if self.protocol < ACCESS_PROTOCOL {
            return false;
        }
        let documents: Vec<Uuid> = self.subscriptions.keys().copied().collect();
        for document in documents {
            let can_edit = match can_edit_document(state, self.user, document).await {
                Ok(can_edit) => Some(can_edit),
                Err(answer) if answer == not_found() => None,
                Err(_) => return false,
            };
            if let Some(can_edit) = can_edit {
                if let Some(subscription) = self.subscriptions.get_mut(&document) {
                    subscription.can_edit = can_edit;
                }
            } else if let Some(lost) = self.subscriptions.remove(&document) {
                state.hub.leave(&lost.room, self.id).await;
            }
        }
        let channels: Vec<Uuid> = self.chats.iter().copied().collect();
        for channel in channels {
            match chat::may_use(&state.database, channel, self.user).await {
                Ok(true) => {}
                Ok(false) => {
                    self.chats.remove(&channel);
                    state.hub.leave_chat(channel, self.id).await;
                }
                Err(_) => return false,
            }
        }
        true
    }

    /// A message can wait in the outbox while the person loses the document or the channel.
    fn gets(&self, message: &ServerMessage) -> bool {
        match message {
            ServerMessage::Subscribed { document, .. }
            | ServerMessage::Updates { document, .. }
            | ServerMessage::Presence { document, .. }
            | ServerMessage::Left { document, .. } => self.subscriptions.contains_key(document),
            ServerMessage::Joined { channel, .. } => self.chats.contains(channel),
            ServerMessage::Said { message } => self.chats.contains(&message.channel),
            _ => true,
        }
    }

    async fn join(
        &mut self,
        state: &AppState,
        organization: Uuid,
        channel: Option<Uuid>,
    ) -> Result<(), ServerMessage> {
        let rights = access::rights(&state.database, organization, self.user)
            .await
            .map_err(|problem| failed(&problem))?
            .ok_or_else(not_found)?;
        if !allowed(&rights, Action::UseChat) {
            return Err(forbidden());
        }
        let channel = channel_of(state, organization, channel, self.user).await?;
        let pool = state.database.clone();
        let user = self.user;
        state
            .hub
            .join(
                organization,
                channel,
                self.id,
                self.outbox.clone(),
                || async move {
                    let messages = chat::recent(&pool, channel, chat::RECENT).await?;
                    Ok((messages, chat::unread(&pool, channel, user).await?))
                },
            )
            .await
            .map_err(chat_error)?;
        self.chats.insert(channel);
        Ok(())
    }

    async fn say(
        &self,
        state: &AppState,
        organization: Uuid,
        channel: Option<Uuid>,
        text: &str,
        reply_to: Option<Uuid>,
    ) -> Result<(), ServerMessage> {
        let channel = channel_of(state, organization, channel, self.user).await?;
        if !self.chats.contains(&channel) {
            return Err(invalid("Join the chat before you send messages."));
        }
        let message = chat::post(&state.database, channel, self.user, text, reply_to)
            .await
            .map_err(chat_error)?;
        state.hub.announce(message.clone()).await;
        crate::routes::tell_chat(state, &message).await;
        Ok(())
    }

    async fn read(
        &self,
        state: &AppState,
        organization: Uuid,
        channel: Uuid,
    ) -> Result<(), ServerMessage> {
        let channel = channel_of(state, organization, Some(channel), self.user).await?;
        if !self.chats.contains(&channel) {
            return Err(invalid("Join the chat before you mark it as read."));
        }
        chat::mark_read(&state.database, channel, self.user)
            .await
            .map_err(chat_error)
    }

    async fn thread(
        &self,
        state: &AppState,
        organization: Uuid,
        message: Uuid,
    ) -> Result<(), ServerMessage> {
        let (channel, replies) = chat::replies(&state.database, message)
            .await
            .map_err(chat_error)?
            .ok_or_else(not_found)?;
        if !self.chats.contains(&channel)
            || chat::channel_organization(&state.database, channel)
                .await
                .map_err(chat_error)?
                != Some(organization)
        {
            return Err(not_found());
        }
        let _ = self.outbox.send(Outgoing::Message(ServerMessage::Thread {
            message,
            replies,
        }));
        Ok(())
    }
}

async fn channel_of(
    state: &AppState,
    organization: Uuid,
    channel: Option<Uuid>,
    user: Uuid,
) -> Result<Uuid, ServerMessage> {
    let channel = match channel {
        Some(channel) => channel,
        None => chat::general_channel(&state.database, organization)
            .await
            .map_err(chat_error)?,
    };
    match chat::channel_organization(&state.database, channel).await {
        Ok(Some(owner)) if owner == organization => {
            match chat::may_use(&state.database, channel, user).await {
                Ok(true) => Ok(channel),
                Ok(false) => Err(not_found()),
                Err(problem) => Err(chat_error(problem)),
            }
        }
        Ok(_) => Err(not_found()),
        Err(problem) => Err(chat_error(problem)),
    }
}

fn chat_error(problem: ChatError) -> ServerMessage {
    match problem {
        ChatError::InvalidText => invalid("A message must have 1 to 4000 characters."),
        ChatError::InvalidName => {
            invalid("A channel name must have 1 to 80 characters and no line breaks.")
        }
        ChatError::NameTaken => error("conflict", "The organization has a channel with this name."),
        ChatError::InvalidMembers => invalid("A direct conversation needs 1 to 8 other members."),
        ChatError::InvalidReply => {
            invalid("A reply must answer a message of its channel that is not a reply.")
        }
        ChatError::NotMembers => invalid("Each person must be a member of the organization."),
        ChatError::NotPrivate => invalid("Only a private channel can get members."),
        ChatError::LastMember => error(
            "conflict",
            "The last member cannot leave a private channel.",
        ),
        ChatError::NotFound => not_found(),
        ChatError::Database(problem) => failed(&problem),
    }
}

/// The rights of a person who sees the project of the document.
/// If the person can change the text. An error if the person does not see the document.
async fn can_edit_document(
    state: &AppState,
    user: Uuid,
    document: Uuid,
) -> Result<bool, ServerMessage> {
    let project = documents::document_project(&state.database, document)
        .await
        .map_err(|problem| failed(&problem))?;
    let Some(project) = project else {
        let page = wiki::place(&state.database, document, user).await;
        let page = page.map_err(|problem| failed(&problem))?;
        return Ok(page.ok_or_else(not_found)?.allows(Action::WriteWiki));
    };
    let (_, rights) = access::project_rights(&state.database, project, user)
        .await
        .map_err(|problem| failed(&problem))?
        .ok_or_else(not_found)?;
    Ok(allowed(&rights, Action::EditDocuments))
}

fn hub_error(problem: HubError) -> ServerMessage {
    match problem {
        HubError::Sync(SyncError::Version) => invalid("The version is not valid."),
        HubError::Sync(SyncError::Update(_)) => invalid("The change is not valid."),
        HubError::Sync(problem) => failed(&problem),
        HubError::Store(problem) => failed(&problem),
        HubError::Load(problem) => failed(&problem),
    }
}

fn failed(problem: &dyn fmt::Display) -> ServerMessage {
    tracing::error!(error = %problem, "A live request failed");
    error("internal", "The server cannot complete the request.")
}

fn invalid(message: &str) -> ServerMessage {
    error("invalid_request", message)
}

fn not_found() -> ServerMessage {
    error("not_found", "The item does not exist.")
}

fn forbidden() -> ServerMessage {
    error(
        "forbidden",
        "You do not have the permission for this function.",
    )
}

fn error(code: &str, message: &str) -> ServerMessage {
    ServerMessage::Error {
        code: code.to_owned(),
        message: message.to_owned(),
    }
}

async fn send(socket: &mut WebSocket, message: &ServerMessage) -> Result<(), axum::Error> {
    socket.send(encoded(message)?).await
}

fn encoded(message: &ServerMessage) -> Result<Message, axum::Error> {
    let bytes = live::encode(message).map_err(axum::Error::new)?;
    Ok(Message::Binary(bytes.into()))
}

async fn refuse(socket: &mut WebSocket, message: ServerMessage) {
    let _ = send(socket, &message).await;
    let _ = socket.send(Message::Close(None)).await;
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use presswork_api::Role;
    use presswork_api::live::{ChatMessage, ClientMessage, Presence, Selection, ServerMessage};
    use presswork_client::{Api, ClientError, Live};
    use presswork_sync::TextDocument;
    use presswork_text::{ChangeSet, Edit, Position};
    use sqlx::PgPool;
    use tokio::time::timeout;
    use uuid::Uuid;

    use super::Rhythm;
    use crate::accounts::create_user;
    use crate::chat;
    use crate::documents::{self, create_document};
    use crate::links::create_organization;
    use crate::routes::{AppState, router};
    use crate::sessions;
    use crate::testing::{serve, test_database};
    use crate::work::create_project;

    const ANSWER_TIME: Duration = Duration::from_secs(10);

    struct Press {
        server: String,
        organization: Uuid,
        ann: String,
        bob: String,
        eve: String,
        document: Uuid,
    }

    async fn press(pool: &PgPool) -> Press {
        let organization = create_organization(pool, "Field Press").await.unwrap().id;
        let mut tokens = Vec::new();
        let mut users = Vec::new();
        for (email, member) in [
            ("ann@example.com", true),
            ("bob@example.com", true),
            ("eve@example.com", false),
        ] {
            let user = create_user(pool, email, "Someone", "correct horse battery")
                .await
                .unwrap();
            if member {
                sqlx::query(
                    "INSERT INTO memberships (organization_id, user_id, role) VALUES ($1, $2, $3)",
                )
                .bind(organization)
                .bind(user.id)
                .bind(Role::Member.as_str())
                .execute(pool)
                .await
                .unwrap();
            }
            let (token, _) = sessions::start(pool, user.id, "Laptop").await.unwrap();
            tokens.push(token);
            users.push(user.id);
        }
        let project = create_project(pool, organization, "Field Notes")
            .await
            .unwrap();
        let document = create_document(pool, project.id, users[0], "main.typ")
            .await
            .unwrap();
        let state = AppState::new(pool.clone(), crate::library::Library::in_memory().unwrap());
        let [ann, bob, eve] = <[String; 3]>::try_from(tokens).unwrap();
        Press {
            server: serve(router(state)).await,
            organization,
            ann,
            bob,
            eve,
            document: document.id,
        }
    }

    struct Person {
        live: Live,
        text: TextDocument,
        document: Uuid,
    }

    impl Person {
        async fn connect(press: &Press, token: &str) -> Live {
            Live::connect(&press.server, token).await.unwrap()
        }

        async fn join(press: &Press, token: &str) -> Self {
            let mut live = Self::connect(press, token).await;
            let mut text = TextDocument::new();
            live.send(&ClientMessage::Subscribe {
                document: press.document,
                version: text.version(),
            })
            .await
            .unwrap();
            let ServerMessage::Subscribed { data, .. } = next(&mut live).await else {
                panic!("the server did not send the document");
            };
            text.import(&data).unwrap();
            Self {
                live,
                text,
                document: press.document,
            }
        }

        async fn write(&mut self, at: usize, words: &str, id: u64) {
            let length = self.text.text().len();
            let data = self
                .text
                .apply(
                    &ChangeSet::new(length, [Edit::insert(Position::new(at), words)]).unwrap(),
                    None,
                )
                .unwrap();
            self.live
                .send(&ClientMessage::Updates {
                    document: self.document,
                    id,
                    data,
                })
                .await
                .unwrap();
        }

        async fn settle(&mut self, acks: usize, updates: usize) {
            let (mut acks, mut updates) = (acks, updates);
            while acks > 0 || updates > 0 {
                match next(&mut self.live).await {
                    ServerMessage::Ack { .. } => {
                        acks = acks.checked_sub(1).expect("an extra acknowledgement");
                    }
                    ServerMessage::Updates { data, .. } => {
                        self.text.import(&data).unwrap();
                        updates = updates.checked_sub(1).expect("an extra update");
                    }
                    other => panic!("an unexpected message: {other:?}"),
                }
            }
        }
    }

    async fn next(live: &mut Live) -> ServerMessage {
        tokio::time::timeout(ANSWER_TIME, live.receive())
            .await
            .expect("the server answered in time")
            .unwrap()
            .expect("the connection is open")
    }

    async fn next_answer(live: &mut Live) -> ServerMessage {
        loop {
            let message = next(live).await;
            if !matches!(message, ServerMessage::Notified { .. }) {
                return message;
            }
        }
    }

    fn code(message: &ServerMessage) -> &str {
        match message {
            ServerMessage::Error { code, .. } => code,
            other => panic!("an error was expected, not {other:?}"),
        }
    }

    async fn join(live: &mut Live, organization: Uuid) -> Vec<ChatMessage> {
        live.send(&ClientMessage::Join {
            organization,
            channel: None,
        })
        .await
        .unwrap();
        let ServerMessage::Joined { messages, .. } = next_answer(live).await else {
            panic!("the server did not answer the join");
        };
        messages
    }

    fn say(organization: Uuid, text: &str) -> ClientMessage {
        ClientMessage::Say {
            organization,
            channel: None,
            text: text.to_owned(),
            reply_to: None,
        }
    }

    async fn joined_unread(live: &mut Live, organization: Uuid) -> u32 {
        live.send(&ClientMessage::Join {
            organization,
            channel: None,
        })
        .await
        .unwrap();
        let ServerMessage::Joined { unread, .. } = next(live).await else {
            panic!("the server did not answer the join");
        };
        unread
    }

    #[tokio::test]
    async fn the_unread_count_stays_until_the_person_reads_the_channel() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let mut ann = Person::connect(&press, &press.ann).await;
        join(&mut ann, press.organization).await;
        let mut bob = Person::connect(&press, &press.bob).await;
        let first = joined_unread(&mut bob, press.organization).await;
        drop(bob);

        for text in ["The proofs are ready.", "Page 4 has a widow."] {
            ann.send(&say(press.organization, text)).await.unwrap();
            next(&mut ann).await;
        }
        let mut bob = Person::connect(&press, &press.bob).await;
        let waiting = joined_unread(&mut bob, press.organization).await;
        let general = chat::general_channel(&database.pool, press.organization)
            .await
            .unwrap();
        bob.send(&ClientMessage::Read {
            organization: press.organization,
            channel: general,
        })
        .await
        .unwrap();
        bob.send(&ClientMessage::Thread {
            organization: press.organization,
            message: Uuid::nil(),
        })
        .await
        .unwrap();
        assert_eq!(code(&next(&mut bob).await), "not_found");
        drop(bob);
        let mut bob = Person::connect(&press, &press.bob).await;
        let read = joined_unread(&mut bob, press.organization).await;

        assert_eq!((first, waiting, read), (0, 2, 0));
    }

    #[tokio::test]
    async fn a_reply_reaches_the_channel_and_the_thread_gives_all_replies() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let mut ann = Person::connect(&press, &press.ann).await;
        let mut bob = Person::connect(&press, &press.bob).await;
        join(&mut ann, press.organization).await;
        join(&mut bob, press.organization).await;
        ann.send(&say(press.organization, "The proofs are ready."))
            .await
            .unwrap();
        let ServerMessage::Said { message: first } = next(&mut bob).await else {
            panic!("the first message did not arrive");
        };
        next(&mut ann).await;

        bob.send(&ClientMessage::Say {
            organization: press.organization,
            channel: None,
            text: "Page 4 has a widow.".to_owned(),
            reply_to: Some(first.id),
        })
        .await
        .unwrap();
        let ServerMessage::Said { message: reply } = next_answer(&mut ann).await else {
            panic!("the reply did not arrive");
        };
        next(&mut bob).await;
        ann.send(&ClientMessage::Thread {
            organization: press.organization,
            message: first.id,
        })
        .await
        .unwrap();
        let thread = next_answer(&mut ann).await;
        bob.send(&ClientMessage::Say {
            organization: press.organization,
            channel: None,
            text: "Deeper".to_owned(),
            reply_to: Some(reply.id),
        })
        .await
        .unwrap();
        let refused = next(&mut bob).await;
        let rejoined = join(&mut ann, press.organization).await;

        assert_eq!(reply.reply_to, Some(first.id));
        let ServerMessage::Thread { message, replies } = thread else {
            panic!("the thread did not arrive: {thread:?}");
        };
        assert_eq!(message, first.id);
        assert_eq!(replies, [*reply]);
        assert_eq!(code(&refused), "invalid_request");
        assert_eq!(rejoined.len(), 1);
        assert_eq!(rejoined[0].replies, 1);
    }

    #[tokio::test]
    async fn an_assignee_gets_a_notification_on_each_open_connection() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let mut laptop = Person::connect(&press, &press.ann).await;
        let mut desktop = Person::connect(&press, &press.ann).await;
        let api = presswork_client::Api::new(&press.server).unwrap();
        let ticket = api
            .create_ticket(
                &press.bob,
                press.document,
                &presswork_api::NewTicket {
                    anchor: presswork_api::Anchor {
                        start: vec![1],
                        end: vec![2],
                        quote: "four".to_owned(),
                    },
                    text: "Which?".to_owned(),
                },
            )
            .await
            .unwrap();

        api.change_ticket(
            &press.bob,
            ticket.id,
            &presswork_api::TicketChange {
                assignee_id: presswork_api::Patch::Set(laptop.user()),
                ..presswork_api::TicketChange::default()
            },
        )
        .await
        .unwrap();

        for live in [&mut laptop, &mut desktop] {
            let ServerMessage::Notified { notification } = next(live).await else {
                panic!("the notification did not arrive");
            };
            assert_eq!(notification.ticket_id, ticket.id);
            assert_eq!(notification.kind, presswork_api::NotificationKind::Assigned);
        }
    }

    #[tokio::test]
    async fn a_person_that_gets_a_task_hears_of_it_at_once() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let mut ann = Person::connect(&press, &press.ann).await;
        let api = presswork_client::Api::new(&press.server).unwrap();
        let project = api
            .projects(&press.bob, press.organization)
            .await
            .unwrap()
            .remove(0);

        let task = api
            .create_task(
                &press.bob,
                project.id,
                &presswork_api::NewTask {
                    title: "Proof the cover".to_owned(),
                    assignee_id: Some(ann.user()),
                    ..presswork_api::NewTask::default()
                },
            )
            .await
            .unwrap();

        let ServerMessage::Notified { notification } = next(&mut ann).await else {
            panic!("the notification did not arrive");
        };
        assert_eq!(
            notification.kind,
            presswork_api::NotificationKind::TaskAssigned
        );
        assert_eq!(
            notification.task.as_ref().map(|notice| notice.task),
            Some(task.id)
        );
        let inbox = api.notifications(&press.ann).await.unwrap();
        assert_eq!(inbox, [*notification]);
    }

    #[tokio::test]
    async fn a_message_in_a_channel_reaches_only_the_members_of_that_channel() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let ann_id = crate::accounts::find_user(&database.pool, "ann@example.com")
            .await
            .unwrap()
            .unwrap()
            .id;
        let proofs =
            chat::create_channel(&database.pool, press.organization, ann_id, "proofs", false)
                .await
                .unwrap();
        let other = create_organization(&database.pool, "Other Press")
            .await
            .unwrap();
        let elsewhere = chat::general_channel(&database.pool, other.id)
            .await
            .unwrap();
        let mut ann = Person::connect(&press, &press.ann).await;
        let mut bob = Person::connect(&press, &press.bob).await;
        join(&mut ann, press.organization).await;
        ann.send(&ClientMessage::Join {
            organization: press.organization,
            channel: Some(proofs.id),
        })
        .await
        .unwrap();
        let ServerMessage::Joined { channel, .. } = next(&mut ann).await else {
            panic!("the server did not answer the join of the channel");
        };
        assert_eq!(channel, proofs.id);
        join(&mut bob, press.organization).await;

        ann.send(&ClientMessage::Say {
            organization: press.organization,
            channel: Some(proofs.id),
            text: "Only for the proofs.".to_owned(),
            reply_to: None,
        })
        .await
        .unwrap();
        bob.send(&say(press.organization, "In general."))
            .await
            .unwrap();

        let mut heard = Vec::new();
        for _ in 0..2 {
            let ServerMessage::Said { message } = next(&mut ann).await else {
                panic!("a chat message did not arrive");
            };
            heard.push((message.channel, message.text.clone()));
        }
        assert!(
            heard.contains(&(proofs.id, "Only for the proofs.".to_owned())),
            "{heard:?}"
        );
        let ServerMessage::Said { message } = next(&mut bob).await else {
            panic!("the general message did not arrive");
        };
        assert_eq!(message.text, "In general.");
        ann.send(&ClientMessage::Join {
            organization: press.organization,
            channel: Some(elsewhere),
        })
        .await
        .unwrap();
        let answer = next(&mut ann).await;
        assert!(
            matches!(&answer, ServerMessage::Error { code, .. } if code == "not_found"),
            "{answer:?}"
        );
    }

    #[tokio::test]
    async fn a_new_direct_conversation_reaches_its_members_and_only_they_join_it() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let mut ann = Person::connect(&press, &press.ann).await;
        let mut bob = Person::connect(&press, &press.bob).await;
        let ann_id = ann.user();
        let api = presswork_client::Api::new(&press.server).unwrap();

        let made = api
            .direct_channel(&press.bob, press.organization, &[ann_id])
            .await
            .unwrap();

        for live in [&mut ann, &mut bob] {
            let ServerMessage::ChannelAdded { channel } = next(live).await else {
                panic!("the new conversation did not arrive");
            };
            assert_eq!(channel.id, made.id);
            assert!(channel.direct);
        }
        let again = api
            .direct_channel(&press.ann, press.organization, &[bob.user()])
            .await
            .unwrap();
        assert_eq!(again.id, made.id);
        ann.send(&ClientMessage::Join {
            organization: press.organization,
            channel: Some(made.id),
        })
        .await
        .unwrap();
        assert!(matches!(next(&mut ann).await, ServerMessage::Joined { .. }));
        let mut eve = Person::connect(&press, &press.eve).await;
        eve.send(&ClientMessage::Join {
            organization: press.organization,
            channel: Some(made.id),
        })
        .await
        .unwrap();
        assert_eq!(code(&next(&mut eve).await), "not_found");
    }

    #[tokio::test]
    async fn a_message_over_http_reaches_the_live_members_of_its_channel() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let mut ann = Person::connect(&press, &press.ann).await;
        let mut bob = Person::connect(&press, &press.bob).await;
        let bob_id = bob.user();
        join(&mut ann, press.organization).await;
        let api = presswork_client::Api::new(&press.server).unwrap();
        let general = api
            .channels(&press.ann, press.organization)
            .await
            .unwrap()
            .into_iter()
            .find(|channel| channel.general)
            .unwrap();

        let posted = api
            .post_chat_message(&press.bob, general.id, "Sent later.", None)
            .await
            .unwrap();

        let ServerMessage::Said { message } = next(&mut ann).await else {
            panic!("the message did not arrive");
        };
        assert_eq!(*message, posted);
        let contracts = api
            .create_channel(&press.ann, press.organization, "contracts", true)
            .await
            .unwrap();
        assert!(matches!(
            next(&mut ann).await,
            ServerMessage::ChannelAdded { channel } if channel.id == contracts.id
        ));
        assert!(
            api.post_chat_message(&press.bob, contracts.id, "Hello?", None)
                .await
                .is_err()
        );
        api.add_channel_members(&press.ann, contracts.id, &[bob_id])
            .await
            .unwrap();
        assert!(matches!(
            next(&mut bob).await,
            ServerMessage::ChannelAdded { channel } if channel.id == contracts.id
        ));
        api.remove_channel_member(&press.ann, contracts.id, bob_id)
            .await
            .unwrap();
        assert!(matches!(
            next(&mut bob).await,
            ServerMessage::ChannelRemoved { channel, .. } if channel == contracts.id
        ));
    }

    #[tokio::test]
    async fn a_name_in_a_chat_message_reaches_the_inbox() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        sqlx::query("UPDATE users SET name = 'Bob' WHERE email = 'bob@example.com'")
            .execute(&database.pool)
            .await
            .unwrap();
        let mut bob = Person::connect(&press, &press.bob).await;
        let api = presswork_client::Api::new(&press.server).unwrap();
        let general = api
            .channels(&press.ann, press.organization)
            .await
            .unwrap()
            .into_iter()
            .find(|channel| channel.general)
            .unwrap();

        let posted = api
            .post_chat_message(&press.ann, general.id, "@Bob the proofs are ready.", None)
            .await
            .unwrap();

        let ServerMessage::Notified { notification } = next(&mut bob).await else {
            panic!("the notification did not arrive");
        };
        assert_eq!(
            notification.kind,
            presswork_api::NotificationKind::ChatMentioned
        );
        assert_eq!(
            notification.chat,
            Some(presswork_api::ChatNotice {
                organization: press.organization,
                channel: general.id,
                channel_name: general.name.clone(),
                message: posted.id,
                thread: None,
            })
        );
        assert_eq!(notification.excerpt, "@Bob the proofs are ready.");
        let inbox = api.notifications(&press.bob).await.unwrap();
        assert_eq!(
            inbox.iter().map(|found| found.id).collect::<Vec<_>>(),
            [notification.id]
        );
        assert_eq!(api.notifications(&press.ann).await.unwrap(), []);
    }

    #[tokio::test]
    async fn two_persons_chat_live() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let mut ann = Person::connect(&press, &press.ann).await;
        let mut bob = Person::connect(&press, &press.bob).await;
        assert_eq!(join(&mut ann, press.organization).await, []);
        join(&mut bob, press.organization).await;

        ann.send(&say(press.organization, "The proofs are ready."))
            .await
            .unwrap();

        for live in [&mut ann, &mut bob] {
            let ServerMessage::Said { message } = next(live).await else {
                panic!("the message did not arrive");
            };
            assert_eq!(message.text, "The proofs are ready.");
            assert_eq!(message.author_name, "Someone");
        }
        let mut late = Person::connect(&press, &press.bob).await;
        let history = join(&mut late, press.organization).await;
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].text, "The proofs are ready.");
    }

    #[tokio::test]
    async fn an_access_token_opens_a_live_connection() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let ann = crate::accounts::find_user(&database.pool, "ann@example.com")
            .await
            .unwrap()
            .unwrap();
        let (token, _) = crate::access_tokens::create(&database.pool, ann.id, "CI", None)
            .await
            .unwrap();

        let mut live = Person::connect(&press, &token).await;

        assert_eq!(join(&mut live, press.organization).await, []);
    }

    #[tokio::test]
    async fn an_outsider_cannot_join_the_chat() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let mut eve = Person::connect(&press, &press.eve).await;

        eve.send(&ClientMessage::Join {
            organization: press.organization,
            channel: None,
        })
        .await
        .unwrap();

        assert_eq!(code(&next(&mut eve).await), "not_found");
    }

    #[tokio::test]
    async fn a_message_needs_the_chat_and_some_text() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let mut ann = Person::connect(&press, &press.ann).await;

        ann.send(&say(press.organization, "Hello")).await.unwrap();
        assert_eq!(code(&next(&mut ann).await), "invalid_request");

        join(&mut ann, press.organization).await;
        ann.send(&say(press.organization, "   ")).await.unwrap();
        assert_eq!(code(&next(&mut ann).await), "invalid_request");
    }

    #[tokio::test]
    async fn a_live_connection_needs_a_valid_session() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;

        let refused = Live::connect(&press.server, "pws_not_a_session").await;

        assert!(
            matches!(&refused, Err(ClientError::Refused { code, .. }) if code == "unauthenticated"),
            "{refused:?}"
        );
    }

    #[tokio::test]
    async fn two_persons_edit_one_document_live() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let mut ann = Person::join(&press, &press.ann).await;
        let mut bob = Person::join(&press, &press.bob).await;

        ann.write(0, "The press stopped.", 1).await;
        ann.settle(1, 0).await;
        bob.settle(0, 1).await;
        assert_eq!(bob.text.text(), "The press stopped.");

        ann.write(0, "Late: ", 2).await;
        bob.write(17, " at noon", 1).await;
        ann.settle(1, 1).await;
        bob.settle(1, 1).await;

        assert_eq!(ann.text.text(), "Late: The press stopped at noon.");
        assert_eq!(bob.text.text(), ann.text.text());
        let stored = documents::updates(&database.pool, press.document)
            .await
            .unwrap();
        assert_eq!(stored.len(), 3);
        assert_eq!(
            TextDocument::load_all(&stored).unwrap().text(),
            ann.text.text()
        );
        let late = Person::join(&press, &press.bob).await;
        assert_eq!(late.text.text(), ann.text.text());
    }

    fn presence(cursor: Vec<u8>) -> Presence {
        Presence {
            selections: vec![Selection {
                anchor: cursor.clone(),
                head: cursor,
            }],
            view: None,
            following: None,
        }
    }

    #[tokio::test]
    async fn two_persons_see_the_cursor_of_the_other() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let mut ann = Person::join(&press, &press.ann).await;
        ann.write(0, "The press stopped.", 1).await;
        ann.settle(1, 0).await;
        let mut bob = Person::join(&press, &press.bob).await;
        let cursor = ann.text.cursor(Position::new(4)).unwrap();

        ann.live
            .send(&ClientMessage::Presence {
                document: press.document,
                presence: presence(cursor.clone()),
            })
            .await
            .unwrap();

        let ServerMessage::Presence { peer, presence, .. } = next(&mut bob.live).await else {
            panic!("the presence did not arrive");
        };
        assert_eq!(peer.name, "Someone");
        assert_eq!(peer.connection, ann.live.connection());
        assert_eq!(
            bob.text.position(&presence.selections[0].head),
            Some(Position::new(4))
        );
        drop(ann);
        let ServerMessage::Left { connection, .. } = next(&mut bob.live).await else {
            panic!("the server did not report that Ann left");
        };
        assert_ne!(connection, 0);
    }

    #[tokio::test]
    async fn presence_needs_a_subscription_and_a_small_size() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let mut ann = Person::connect(&press, &press.ann).await;

        ann.send(&ClientMessage::Presence {
            document: press.document,
            presence: presence(vec![1]),
        })
        .await
        .unwrap();
        assert_eq!(code(&next(&mut ann).await), "invalid_request");

        let mut ann = Person::join(&press, &press.ann).await;
        ann.live
            .send(&ClientMessage::Presence {
                document: press.document,
                presence: presence(vec![0; 1000]),
            })
            .await
            .unwrap();
        assert_eq!(code(&next(&mut ann.live).await), "invalid_request");
    }

    async fn is_open(live: &mut Live) -> bool {
        live.send(&ClientMessage::Subscribe {
            document: Uuid::nil(),
            version: TextDocument::new().version(),
        })
        .await
        .is_ok()
            && matches!(
                tokio::time::timeout(ANSWER_TIME, live.receive()).await,
                Ok(Ok(Some(_)))
            )
    }

    #[tokio::test]
    async fn a_session_that_ends_closes_its_live_connection_only() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let api = Api::new(&press.server).unwrap();
        let phone = api
            .sign_in("ann@example.com", "correct horse battery", "Phone", None)
            .await
            .unwrap();
        let mut laptop_live = Person::connect(&press, &press.ann).await;
        let mut phone_live = Person::connect(&press, &phone.token).await;
        assert!(is_open(&mut laptop_live).await);

        api.end_session(&press.ann, phone.session.id).await.unwrap();

        assert!(!is_open(&mut phone_live).await);
        assert!(is_open(&mut laptop_live).await);
    }

    #[tokio::test]
    async fn a_new_password_closes_the_live_connections_of_the_other_sessions() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let api = Api::new(&press.server).unwrap();
        let phone = api
            .sign_in("ann@example.com", "correct horse battery", "Phone", None)
            .await
            .unwrap();
        let mut laptop_live = Person::connect(&press, &press.ann).await;
        let mut phone_live = Person::connect(&press, &phone.token).await;

        api.change_password(&press.ann, "correct horse battery", "a new battery horse")
            .await
            .unwrap();

        assert!(!is_open(&mut phone_live).await);
        assert!(is_open(&mut laptop_live).await);
    }

    #[tokio::test]
    async fn an_outsider_cannot_open_a_document() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let mut eve = Person::connect(&press, &press.eve).await;

        eve.send(&ClientMessage::Subscribe {
            document: press.document,
            version: TextDocument::new().version(),
        })
        .await
        .unwrap();

        assert_eq!(code(&next(&mut eve).await), "not_found");
    }

    #[tokio::test]
    async fn changes_need_a_subscription_and_a_valid_update() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let mut ann = Person::connect(&press, &press.ann).await;

        ann.send(&ClientMessage::Updates {
            document: press.document,
            id: 1,
            data: b"garbage".to_vec(),
        })
        .await
        .unwrap();
        assert_eq!(code(&next(&mut ann).await), "invalid_request");

        let mut ann = Person::join(&press, &press.ann).await;
        ann.live
            .send(&ClientMessage::Updates {
                document: press.document,
                id: 2,
                data: b"garbage".to_vec(),
            })
            .await
            .unwrap();
        assert_eq!(code(&next(&mut ann.live).await), "invalid_request");
        assert_eq!(
            documents::updates(&database.pool, press.document)
                .await
                .unwrap(),
            Vec::<Vec<u8>>::new()
        );
    }

    #[tokio::test]
    async fn a_client_without_an_answer_to_a_ping_is_lost() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let ann = sessions::identify(&database.pool, &press.ann)
            .await
            .unwrap()
            .unwrap()
            .user_id;
        let mut state = AppState::new(
            database.pool.clone(),
            crate::library::Library::in_memory().unwrap(),
        );
        state.rhythm = Rhythm {
            ping: Duration::from_millis(20),
            silence: Duration::from_millis(200),
        };
        let server = serve(router(state.clone())).await;

        // The client answers pings only while it reads.
        let _silent = Live::connect(&server, &press.ann).await.unwrap();

        let forgotten = async {
            while state.hub.is_connected(ann).await {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        };
        assert!(timeout(ANSWER_TIME, forgotten).await.is_ok());
    }

    #[tokio::test]
    async fn a_quiet_client_that_reads_stays_connected() {
        let Some(database) = test_database().await else {
            return;
        };
        let press = press(&database.pool).await;
        let ann = sessions::identify(&database.pool, &press.ann)
            .await
            .unwrap()
            .unwrap()
            .user_id;
        let mut state = AppState::new(
            database.pool.clone(),
            crate::library::Library::in_memory().unwrap(),
        );
        let quiet = Duration::from_millis(1500);
        state.rhythm = Rhythm {
            ping: Duration::from_millis(20),
            silence: quiet / 2,
        };
        let server = serve(router(state.clone())).await;
        let mut live = Live::connect(&server, &press.ann).await.unwrap();

        assert!(timeout(quiet, live.receive()).await.is_err());

        assert!(state.hub.is_connected(ann).await);
    }
}
