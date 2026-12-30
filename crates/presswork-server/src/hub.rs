use std::collections::{HashMap, HashSet};
use std::fmt;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use presswork_api::live::{self, ChatMessage, Peer, Presence, ServerMessage};
use presswork_sync::{SyncError, TextDocument};
use tokio::sync::{Mutex, OnceCell, mpsc};
use uuid::Uuid;

use crate::chat::ChatError;
use crate::documents::DocumentError;
use crate::sessions::Identity;

#[derive(Debug)]
pub(crate) enum Outgoing {
    Message(ServerMessage),
    Close,
}

pub(crate) type Outbox = mpsc::UnboundedSender<Outgoing>;
type UserConnections = HashMap<u64, UserConnection>;

struct UserConnection {
    protocol: u32,
    /// Without a session, the connection uses a personal access token.
    session: Option<Uuid>,
    outbox: Outbox,
}

impl UserConnection {
    fn send(&self, message: &ServerMessage) {
        let _ = self.outbox.send(Outgoing::Message(message.clone()));
    }
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum HubError {
    #[error(transparent)]
    Sync(#[from] SyncError),
    #[error(transparent)]
    Store(#[from] DocumentError),
    #[error("the document did not load: {0}")]
    Load(#[from] tokio::task::JoinError),
}

/// A room that the first person loads. The others wait for it, but not the other rooms.
type Loading = Arc<OnceCell<Arc<Room>>>;

#[derive(Default)]
pub(crate) struct Hub {
    rooms: Mutex<HashMap<Uuid, Loading>>,
    chats: Mutex<HashMap<Uuid, ChatRoom>>,
    users: Mutex<HashMap<Uuid, UserConnections>>,
}

struct ChatRoom {
    organization: Uuid,
    members: HashMap<u64, Member>,
}

struct Member {
    outbox: Outbox,
    /// The messages that come while the server reads the older ones for this member.
    waiting: Option<Vec<ChatMessage>>,
}

impl Member {
    fn say(&mut self, message: &ChatMessage) {
        if let Some(waiting) = &mut self.waiting {
            waiting.push(message.clone());
        } else {
            let said = ServerMessage::Said {
                message: Box::new(message.clone()),
            };
            let _ = self.outbox.send(Outgoing::Message(said));
        }
    }

    fn joined(&mut self, joined: ServerMessage) {
        let _ = self.outbox.send(Outgoing::Message(joined));
        for message in self.waiting.take().unwrap_or_default() {
            self.say(&message);
        }
    }
}

impl Hub {
    pub(crate) async fn greet(
        &self,
        identity: Identity,
        connection: u64,
        protocol: u32,
        outbox: Outbox,
    ) {
        self.users
            .lock()
            .await
            .entry(identity.user_id)
            .or_default()
            .insert(
                connection,
                UserConnection {
                    protocol,
                    session: identity.session_id,
                    outbox,
                },
            );
    }

    #[cfg(test)]
    pub(crate) async fn is_connected(&self, user: Uuid) -> bool {
        self.users.lock().await.contains_key(&user)
    }

    pub(crate) async fn forget(&self, user: Uuid, connection: u64) {
        let mut users = self.users.lock().await;
        if let Some(connections) = users.get_mut(&user) {
            connections.remove(&connection);
            if connections.is_empty() {
                users.remove(&user);
            }
        }
    }

    pub(crate) async fn close_user(&self, user: Uuid) {
        self.close_connections(user, |_| true).await;
    }

    /// Closes the live connections of the user whose session agrees with `ended`.
    pub(crate) async fn close_connections(&self, user: Uuid, ended: impl Fn(Option<Uuid>) -> bool) {
        if let Some(connections) = self.users.lock().await.get(&user) {
            for connection in connections.values() {
                if ended(connection.session) {
                    let _ = connection.outbox.send(Outgoing::Close);
                }
            }
        }
    }

    pub(crate) async fn tell_user_since(&self, user: Uuid, protocol: u32, message: &ServerMessage) {
        let users = self.users.lock().await;
        if let Some(connections) = users.get(&user) {
            for connection in connections.values() {
                if connection.protocol >= protocol {
                    connection.send(message);
                }
            }
        }
    }

    pub(crate) async fn notify_chat(&self, user: Uuid, notification: presswork_api::Notification) {
        let message = ServerMessage::Notified {
            notification: Box::new(notification),
        };
        let users = self.users.lock().await;
        if let Some(connections) = users.get(&user) {
            for connection in connections.values() {
                if live::reply_protocol(connection.protocol) {
                    connection.send(&message);
                }
            }
        }
    }

    pub(crate) async fn add_channel(&self, user: Uuid, channel: presswork_api::Channel) {
        let message = ServerMessage::ChannelAdded {
            channel: Box::new(channel),
        };
        let users = self.users.lock().await;
        if let Some(connections) = users.get(&user) {
            for connection in connections.values() {
                if live::channel_protocol(connection.protocol) {
                    connection.send(&message);
                }
            }
        }
    }

    pub(crate) async fn join<F, Fut>(
        &self,
        organization: Uuid,
        channel: Uuid,
        connection: u64,
        outbox: Outbox,
        recent: F,
    ) -> Result<(), ChatError>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<(Vec<ChatMessage>, u32), ChatError>>,
    {
        self.chats
            .lock()
            .await
            .entry(channel)
            .or_insert_with(|| ChatRoom {
                organization,
                members: HashMap::new(),
            })
            .members
            .insert(
                connection,
                Member {
                    outbox,
                    waiting: Some(Vec::new()),
                },
            );
        let (messages, unread) = match recent().await {
            Ok(recent) => recent,
            Err(problem) => {
                self.leave_chat(channel, connection).await;
                return Err(problem);
            }
        };
        let mut chats = self.chats.lock().await;
        if let Some(member) = chats
            .get_mut(&channel)
            .and_then(|room| room.members.get_mut(&connection))
        {
            member.joined(ServerMessage::Joined {
                organization,
                channel,
                messages,
                unread,
            });
        }
        Ok(())
    }

    pub(crate) async fn announce(&self, message: ChatMessage) {
        let older: HashSet<u64> = if message.reply_to.is_some() {
            self.users
                .lock()
                .await
                .values()
                .flat_map(|connections| connections.iter())
                .filter(|(_, known)| !live::reply_protocol(known.protocol))
                .map(|(connection, _)| *connection)
                .collect()
        } else {
            HashSet::new()
        };
        let mut chats = self.chats.lock().await;
        if let Some(room) = chats.get_mut(&message.channel) {
            for (connection, member) in &mut room.members {
                if !older.contains(connection) {
                    member.say(&message);
                }
            }
        }
    }

    pub(crate) async fn tell(&self, organization: Uuid, message: &ServerMessage) {
        let chats = self.chats.lock().await;
        let mut told = HashSet::new();
        for room in chats
            .values()
            .filter(|room| room.organization == organization)
        {
            for (connection, member) in &room.members {
                if told.insert(*connection) {
                    let _ = member.outbox.send(Outgoing::Message(message.clone()));
                }
            }
        }
    }

    pub(crate) async fn tell_since(
        &self,
        organization: Uuid,
        protocol: u32,
        message: &ServerMessage,
    ) {
        let newer: HashSet<u64> = self
            .users
            .lock()
            .await
            .values()
            .flat_map(|connections| connections.iter())
            .filter(|(_, known)| known.protocol >= protocol)
            .map(|(connection, _)| *connection)
            .collect();
        let chats = self.chats.lock().await;
        let mut told = HashSet::new();
        for room in chats
            .values()
            .filter(|room| room.organization == organization)
        {
            for (connection, member) in &room.members {
                if newer.contains(connection) && told.insert(*connection) {
                    let _ = member.outbox.send(Outgoing::Message(message.clone()));
                }
            }
        }
    }

    pub(crate) async fn remove_from_channel(&self, user: Uuid, organization: Uuid, channel: Uuid) {
        let connections: Vec<(u64, u32, Outbox)> = self
            .users
            .lock()
            .await
            .get(&user)
            .map_or_default(|connections| {
                connections
                    .iter()
                    .map(|(id, known)| (*id, known.protocol, known.outbox.clone()))
                    .collect()
            });
        let mut chats = self.chats.lock().await;
        if let Some(room) = chats.get_mut(&channel) {
            for (connection, _, _) in &connections {
                room.members.remove(connection);
            }
            if room.members.is_empty() {
                chats.remove(&channel);
            }
        }
        let removed = ServerMessage::ChannelRemoved {
            organization,
            channel,
        };
        for (_, protocol, outbox) in connections {
            if live::reply_protocol(protocol) {
                let _ = outbox.send(Outgoing::Message(removed.clone()));
            }
        }
    }

    pub(crate) async fn leave_chat(&self, channel: Uuid, connection: u64) {
        let mut chats = self.chats.lock().await;
        if let Some(room) = chats.get_mut(&channel) {
            room.members.remove(&connection);
            if room.members.is_empty() {
                chats.remove(&channel);
            }
        }
    }

    /// Adds a subscriber to the room of a document. The first subscriber loads the document.
    pub(crate) async fn subscribe<F, Fut>(
        &self,
        document: Uuid,
        subscriber: Subscriber,
        version: &[u8],
        load: F,
    ) -> Result<Arc<Room>, HubError>
    where
        F: Fn() -> Fut,
        Fut: Future<Output = Result<Vec<Vec<u8>>, DocumentError>>,
    {
        loop {
            let room = self.room(document, &load).await?;
            if room.subscribe(&subscriber, version).await? {
                return Ok(room);
            }
        }
    }

    async fn room<F, Fut>(&self, document: Uuid, load: F) -> Result<Arc<Room>, HubError>
    where
        F: Fn() -> Fut,
        Fut: Future<Output = Result<Vec<Vec<u8>>, DocumentError>>,
    {
        loop {
            let loading = Arc::clone(self.rooms.lock().await.entry(document).or_default());
            let room = loading
                .get_or_try_init(|| async {
                    let updates = load().await?;
                    let text =
                        tokio::task::spawn_blocking(move || TextDocument::load_all(&updates))
                            .await??;
                    Ok::<_, HubError>(Arc::new(Room::new(document, text)))
                })
                .await?;
            if !room.is_closed() {
                return Ok(Arc::clone(room));
            }
            self.remove(room).await;
        }
    }

    async fn remove(&self, closed: &Arc<Room>) {
        let mut rooms = self.rooms.lock().await;
        if rooms
            .get(&closed.document)
            .and_then(|loading| loading.get())
            .is_some_and(|room| Arc::ptr_eq(room, closed))
        {
            rooms.remove(&closed.document);
        }
    }

    pub(crate) async fn tell_document(&self, document: Uuid, message: &ServerMessage) {
        let room = self
            .rooms
            .lock()
            .await
            .get(&document)
            .and_then(|loading| loading.get().map(Arc::clone));
        if let Some(room) = room {
            room.state.lock().await.tell_others(0, message);
        }
    }

    pub(crate) async fn leave(&self, room: &Arc<Room>, connection: u64) {
        room.leave(connection).await;
        if room.is_closed() {
            self.remove(room).await;
        }
    }
}

impl fmt::Debug for Hub {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Hub").finish_non_exhaustive()
    }
}

pub(crate) struct Room {
    document: Uuid,
    state: Mutex<State>,
    /// A closed room gets no more subscribers. The next one loads the document again.
    closed: AtomicBool,
}

struct State {
    text: TextDocument,
    subscribers: HashMap<u64, Subscriber>,
    presences: HashMap<u64, (Peer, Presence)>,
}

#[derive(Clone)]
pub(crate) struct Subscriber {
    pub(crate) connection: u64,
    pub(crate) outbox: Outbox,
    /// Returns `true` if this client knows the messages about the presence of the others.
    pub(crate) presence: bool,
}

impl State {
    fn tell_others(&self, connection: u64, message: &ServerMessage) {
        for (subscriber, member) in &self.subscribers {
            if *subscriber != connection && member.presence {
                let _ = member.outbox.send(Outgoing::Message(message.clone()));
            }
        }
    }
}

impl Room {
    fn new(document: Uuid, text: TextDocument) -> Self {
        Self {
            document,
            state: Mutex::new(State {
                text,
                subscribers: HashMap::new(),
                presences: HashMap::new(),
            }),
            closed: AtomicBool::new(false),
        }
    }

    fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    fn close(&self, _locked: &State) {
        self.closed.store(true, Ordering::Release);
    }

    /// Gives `false` if the room is closed.
    async fn subscribe(&self, subscriber: &Subscriber, version: &[u8]) -> Result<bool, HubError> {
        let Subscriber {
            connection,
            outbox,
            presence,
        } = subscriber;
        let mut state = self.state.lock().await;
        if self.is_closed() {
            return Ok(false);
        }
        let message = ServerMessage::Subscribed {
            document: self.document,
            data: state.text.updates_since(version)?,
            version: state.text.version(),
        };
        let _ = outbox.send(Outgoing::Message(message));
        if *presence {
            for (peer, known) in state
                .presences
                .iter()
                .filter(|(other, _)| *other != connection)
                .map(|(_, known)| known)
            {
                let _ = outbox.send(Outgoing::Message(ServerMessage::Presence {
                    document: self.document,
                    peer: peer.clone(),
                    presence: Box::new(known.clone()),
                }));
            }
        }
        state.subscribers.insert(*connection, subscriber.clone());
        Ok(true)
    }

    pub(crate) async fn presence(&self, peer: Peer, presence: Presence) {
        let mut state = self.state.lock().await;
        let connection = peer.connection;
        state.tell_others(
            connection,
            &ServerMessage::Presence {
                document: self.document,
                peer: peer.clone(),
                presence: Box::new(presence.clone()),
            },
        );
        state.presences.insert(connection, (peer, presence));
    }

    pub(crate) async fn publish<F, Fut>(
        &self,
        connection: u64,
        id: u64,
        data: Vec<u8>,
        store: F,
    ) -> Result<(), HubError>
    where
        F: FnOnce(Vec<u8>) -> Fut,
        Fut: Future<Output = Result<(), DocumentError>>,
    {
        let mut state = self.state.lock().await;
        // The connection gets no acknowledgment, so the client keeps the change.
        if self.is_closed() {
            return Ok(());
        }
        if !data.is_empty() {
            state.text.merge(&data)?;
            if let Err(error) = store(data.clone()).await {
                for member in state.subscribers.values() {
                    let _ = member.outbox.send(Outgoing::Close);
                }
                state.subscribers.clear();
                self.close(&state);
                return Err(error.into());
            }
        }
        for (subscriber, member) in &state.subscribers {
            let message = if *subscriber == connection {
                ServerMessage::Ack {
                    document: self.document,
                    id,
                }
            } else if data.is_empty() {
                continue;
            } else {
                ServerMessage::Updates {
                    document: self.document,
                    data: data.clone(),
                }
            };
            let _ = member.outbox.send(Outgoing::Message(message));
        }
        Ok(())
    }

    async fn leave(&self, connection: u64) {
        let mut state = self.state.lock().await;
        state.subscribers.remove(&connection);
        if state.presences.remove(&connection).is_some() {
            state.tell_others(
                connection,
                &ServerMessage::Left {
                    document: self.document,
                    connection,
                },
            );
        }
        if state.subscribers.is_empty() {
            self.close(&state);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use presswork_api::live::{ChatMessage, Peer, Presence, Selection, ServerMessage};
    use presswork_sync::TextDocument;
    use presswork_text::{ChangeSet, Edit, Position};
    use tokio::sync::mpsc;
    use uuid::Uuid;

    use super::*;
    use crate::documents::DocumentError;

    const DOCUMENT: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_00d1);

    fn stored(text: &str) -> Vec<Vec<u8>> {
        let mut document = TextDocument::new();
        vec![
            document
                .apply(
                    &ChangeSet::new(0, [Edit::insert(Position::new(0), text)]).unwrap(),
                    None,
                )
                .unwrap(),
        ]
    }

    fn outbox() -> (Outbox, mpsc::UnboundedReceiver<Outgoing>) {
        mpsc::unbounded_channel()
    }

    fn next(inbox: &mut mpsc::UnboundedReceiver<Outgoing>) -> Outgoing {
        inbox.try_recv().expect("a message waits in the outbox")
    }

    #[tokio::test]
    async fn closing_a_user_closes_each_connection_of_the_user_only() {
        let hub = Hub::default();
        let (ann, bob) = (Uuid::now_v7(), Uuid::now_v7());
        let (laptop, mut laptop_inbox) = outbox();
        let (phone, mut phone_inbox) = outbox();
        let (other, mut other_inbox) = outbox();
        hub.greet(Identity::of_token(ann), 1, 3, laptop).await;
        hub.greet(Identity::of_token(ann), 2, 5, phone).await;
        hub.greet(Identity::of_token(bob), 3, 5, other).await;

        hub.close_user(ann).await;

        assert!(matches!(next(&mut laptop_inbox), Outgoing::Close));
        assert!(matches!(next(&mut phone_inbox), Outgoing::Close));
        assert!(other_inbox.try_recv().is_err());
    }

    #[tokio::test]
    async fn the_end_of_a_session_closes_only_the_connections_of_this_session() {
        let hub = Hub::default();
        let (ann, ended) = (Uuid::now_v7(), Uuid::now_v7());
        let of = |session: Uuid| Identity {
            user_id: ann,
            session_id: Some(session),
        };
        let (laptop, mut laptop_inbox) = outbox();
        let (phone, mut phone_inbox) = outbox();
        let (script, mut script_inbox) = outbox();
        hub.greet(of(ended), 1, 5, laptop).await;
        hub.greet(of(Uuid::now_v7()), 2, 5, phone).await;
        hub.greet(Identity::of_token(ann), 3, 5, script).await;

        hub.close_connections(ann, |session| session == Some(ended))
            .await;

        assert!(matches!(next(&mut laptop_inbox), Outgoing::Close));
        assert!(phone_inbox.try_recv().is_err());
        assert!(script_inbox.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_message_for_a_user_goes_only_to_connections_that_know_it() {
        let hub = Hub::default();
        let ann = Uuid::now_v7();
        let (old, mut old_inbox) = outbox();
        let (new, mut new_inbox) = outbox();
        hub.greet(Identity::of_token(ann), 1, 3, old).await;
        hub.greet(Identity::of_token(ann), 2, 4, new).await;
        let message = ServerMessage::Error {
            code: "test".to_owned(),
            message: "test".to_owned(),
        };

        hub.tell_user_since(ann, 4, &message).await;

        assert!(old_inbox.try_recv().is_err());
        assert!(matches!(next(&mut new_inbox), Outgoing::Message(_)));
    }

    #[tokio::test]
    async fn a_change_of_the_files_goes_to_the_connections_that_know_it() {
        let hub = Hub::default();
        let (ann, press, general) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        let (old, mut old_inbox) = outbox();
        let (new, mut new_inbox) = outbox();
        for (connection, protocol, sender) in [(1, 8, old), (2, 9, new)] {
            hub.greet(
                Identity::of_token(ann),
                connection,
                protocol,
                sender.clone(),
            )
            .await;
            hub.join(press, general, connection, sender, || async {
                Ok::<_, ChatError>((Vec::new(), 0))
            })
            .await
            .unwrap();
        }
        while old_inbox.try_recv().is_ok() {}
        while new_inbox.try_recv().is_ok() {}

        let message = ServerMessage::FilesChanged {
            project: Uuid::now_v7(),
        };
        hub.tell_since(press, 9, &message).await;

        assert!(old_inbox.try_recv().is_err());
        assert!(matches!(next(&mut new_inbox), Outgoing::Message(sent) if sent == message));
    }

    #[tokio::test]
    async fn a_new_channel_goes_to_the_connections_of_protocol_5_and_later() {
        let hub = Hub::default();
        let ann = Uuid::now_v7();
        let (old, mut old_inbox) = outbox();
        let (five, mut five_inbox) = outbox();
        let (six, mut six_inbox) = outbox();
        hub.greet(Identity::of_token(ann), 1, 4, old).await;
        hub.greet(Identity::of_token(ann), 2, 5, five).await;
        hub.greet(Identity::of_token(ann), 3, 6, six).await;
        let channel = presswork_api::Channel {
            id: Uuid::now_v7(),
            organization_id: Uuid::now_v7(),
            name: "Bob".to_owned(),
            general: false,
            created_at: jiff::Timestamp::UNIX_EPOCH,
            direct: true,
            private: false,
            members: Vec::new(),
        };

        hub.add_channel(ann, channel).await;

        assert!(old_inbox.try_recv().is_err());
        assert!(matches!(next(&mut five_inbox), Outgoing::Message(_)));
        assert!(matches!(next(&mut six_inbox), Outgoing::Message(_)));
    }

    async fn room(hub: &Hub, text: &str) -> Arc<Room> {
        hub.room(DOCUMENT, || async { Ok(stored(text)) })
            .await
            .unwrap()
    }

    fn subscriber(connection: u64, outbox: Outbox, presence: bool) -> Subscriber {
        Subscriber {
            connection,
            outbox,
            presence,
        }
    }

    fn edit_of(data: &[u8], text: &str) -> Vec<u8> {
        let mut document = TextDocument::load(data).unwrap();
        let end = document.text().len();
        document
            .apply(
                &ChangeSet::new(end, [Edit::insert(Position::new(end), text)]).unwrap(),
                None,
            )
            .unwrap()
    }

    async fn subscribed(
        room: &Room,
        connection: u64,
    ) -> (Vec<u8>, mpsc::UnboundedReceiver<Outgoing>) {
        let (sender, mut inbox) = outbox();
        assert!(
            room.subscribe(
                &subscriber(connection, sender, true),
                &TextDocument::new().version()
            )
            .await
            .unwrap()
        );
        let Outgoing::Message(ServerMessage::Subscribed { data, .. }) = next(&mut inbox) else {
            panic!("the subscriber did not get the document");
        };
        (data, inbox)
    }

    #[tokio::test]
    async fn a_subscriber_gets_the_missing_changes_and_the_version() {
        let hub = Hub::default();
        let room = room(&hub, "Proof").await;
        let (sender, mut inbox) = outbox();

        room.subscribe(&subscriber(1, sender, true), &TextDocument::new().version())
            .await
            .unwrap();

        let Outgoing::Message(ServerMessage::Subscribed {
            document,
            version,
            data,
        }) = next(&mut inbox)
        else {
            panic!("the subscriber did not get the document");
        };
        assert_eq!(document, DOCUMENT);
        let loaded = TextDocument::load(&data).unwrap();
        assert_eq!(loaded.text(), "Proof");
        assert_eq!(loaded.version(), version);
    }

    #[tokio::test]
    async fn an_update_reaches_the_others_and_the_author_gets_an_ack() {
        let hub = Hub::default();
        let room = room(&hub, "Proof").await;
        let (data, mut ann) = subscribed(&room, 1).await;
        let (_, mut bob) = subscribed(&room, 2).await;
        let update = edit_of(&data, "s");
        let saved = Arc::new(Mutex::new(Vec::new()));

        let store = Arc::clone(&saved);
        room.publish(1, 7, update.clone(), |data| async move {
            store.lock().unwrap().push(data);
            Ok(())
        })
        .await
        .unwrap();

        assert!(matches!(
            next(&mut ann),
            Outgoing::Message(ServerMessage::Ack {
                document: DOCUMENT,
                id: 7
            })
        ));
        assert!(matches!(
            next(&mut bob),
            Outgoing::Message(ServerMessage::Updates { document: DOCUMENT, data }) if data == update
        ));
        assert_eq!(*saved.lock().unwrap(), [update]);
    }

    #[tokio::test]
    async fn an_update_that_is_not_valid_is_refused_and_not_stored() {
        let hub = Hub::default();
        let room = room(&hub, "Proof").await;
        let (_, mut ann) = subscribed(&room, 1).await;
        let (_, mut bob) = subscribed(&room, 2).await;

        let saved = Arc::new(Mutex::new(Vec::new()));

        let store = Arc::clone(&saved);
        let refused = room
            .publish(1, 7, b"garbage".to_vec(), |data| async move {
                store.lock().unwrap().push(data);
                Ok(())
            })
            .await;

        assert!(matches!(refused, Err(HubError::Sync(_))));
        assert!(saved.lock().unwrap().is_empty());
        assert!(ann.try_recv().is_err());
        assert!(bob.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_storage_failure_ends_all_subscriptions_and_the_room_loads_again() {
        let hub = Hub::default();
        let room = room(&hub, "Proof").await;
        let (data, mut ann) = subscribed(&room, 1).await;
        let (_, mut bob) = subscribed(&room, 2).await;

        let failed = room
            .publish(1, 7, edit_of(&data, "s"), |_| async {
                Err(DocumentError::Database(sqlx::Error::PoolTimedOut))
            })
            .await;

        assert!(matches!(failed, Err(HubError::Store(_))));
        assert!(matches!(next(&mut ann), Outgoing::Close));
        assert!(matches!(next(&mut bob), Outgoing::Close));
        let again = hub
            .room(DOCUMENT, || async { Ok(stored("Proof")) })
            .await
            .unwrap();
        assert!(!Arc::ptr_eq(&room, &again));
        let (data, _) = subscribed(&again, 1).await;
        assert_eq!(TextDocument::load(&data).unwrap().text(), "Proof");
    }

    fn peer(connection: u64, name: &str) -> Peer {
        Peer {
            connection,
            user: Uuid::from_u128(u128::from(connection)),
            name: name.to_owned(),
        }
    }

    fn at_line(line: u8) -> Presence {
        Presence {
            selections: vec![Selection {
                anchor: vec![line],
                head: vec![line],
            }],
            view: None,
            following: None,
        }
    }

    fn presence_of(outgoing: Outgoing) -> (u64, Presence) {
        match outgoing {
            Outgoing::Message(ServerMessage::Presence {
                document: DOCUMENT,
                peer,
                presence,
            }) => (peer.connection, *presence),
            other => panic!("a presence was expected, not {other:?}"),
        }
    }

    #[tokio::test]
    async fn presence_reaches_the_others_but_not_the_author() {
        let hub = Hub::default();
        let room = room(&hub, "Proof").await;
        let (_, mut ann) = subscribed(&room, 1).await;
        let (_, mut bob) = subscribed(&room, 2).await;

        room.presence(peer(1, "Ann"), at_line(3)).await;

        assert_eq!(presence_of(next(&mut bob)), (1, at_line(3)));
        assert!(ann.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_new_subscriber_gets_the_presence_of_the_others() {
        let hub = Hub::default();
        let room = room(&hub, "Proof").await;
        subscribed(&room, 1).await;
        room.presence(peer(1, "Ann"), at_line(1)).await;
        room.presence(peer(1, "Ann"), at_line(2)).await;

        let (_, mut bob) = subscribed(&room, 2).await;

        assert_eq!(presence_of(next(&mut bob)), (1, at_line(2)));
        assert!(bob.try_recv().is_err());
    }

    #[tokio::test]
    async fn the_others_learn_when_a_person_leaves() {
        let hub = Hub::default();
        let room = room(&hub, "Proof").await;
        subscribed(&room, 1).await;
        let (_, mut bob) = subscribed(&room, 2).await;
        room.presence(peer(1, "Ann"), at_line(1)).await;
        next(&mut bob);

        hub.leave(&room, 1).await;

        assert!(matches!(
            next(&mut bob),
            Outgoing::Message(ServerMessage::Left {
                document: DOCUMENT,
                connection: 1
            })
        ));
        let (_, mut late) = subscribed(&room, 3).await;
        assert!(late.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_subscriber_of_protocol_2_gets_no_presence() {
        let hub = Hub::default();
        let room = room(&hub, "Proof").await;
        let (sender, mut old) = outbox();
        room.subscribe(
            &subscriber(2, sender, false),
            &TextDocument::new().version(),
        )
        .await
        .unwrap();
        next(&mut old);
        subscribed(&room, 1).await;

        room.presence(peer(1, "Ann"), at_line(1)).await;
        hub.leave(&room, 1).await;

        assert!(old.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_document_message_reaches_its_subscribers_of_protocol_3() {
        let hub = Hub::default();
        let room = room(&hub, "Proof").await;
        let (_, mut ann) = subscribed(&room, 1).await;
        let (sender, mut old) = outbox();
        room.subscribe(
            &subscriber(2, sender, false),
            &TextDocument::new().version(),
        )
        .await
        .unwrap();
        next(&mut old);
        let message = ServerMessage::Left {
            document: DOCUMENT,
            connection: 9,
        };

        hub.tell_document(DOCUMENT, &message).await;
        hub.tell_document(Uuid::from_u128(77), &message).await;

        assert!(matches!(next(&mut ann), Outgoing::Message(told) if told == message));
        assert!(ann.try_recv().is_err());
        assert!(old.try_recv().is_err());
    }

    const PRESS: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_00a1);
    const GENERAL: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_00a2);
    const PROOFS: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_00a3);

    fn chat_message(text: &str) -> ChatMessage {
        ChatMessage {
            id: Uuid::now_v7(),
            organization: PRESS,
            author: Uuid::nil(),
            author_name: "Ann".to_owned(),
            text: text.to_owned(),
            sent_at: jiff::Timestamp::UNIX_EPOCH,
            channel: GENERAL,
            reply_to: None,
            replies: 0,
            file: None,
        }
    }

    #[tokio::test]
    async fn a_reply_reaches_only_the_members_of_protocol_6() {
        let hub = Hub::default();
        let (ann, mut ann_inbox) = outbox();
        let (old, mut old_inbox) = outbox();
        hub.greet(Identity::of_token(Uuid::from_u128(1)), 1, 6, ann.clone())
            .await;
        hub.greet(Identity::of_token(Uuid::from_u128(2)), 2, 5, old.clone())
            .await;
        hub.join(PRESS, GENERAL, 1, ann, || async { Ok((Vec::new(), 0)) })
            .await
            .unwrap();
        hub.join(PRESS, GENERAL, 2, old, || async { Ok((Vec::new(), 0)) })
            .await
            .unwrap();
        next(&mut ann_inbox);
        next(&mut old_inbox);
        let reply = ChatMessage {
            reply_to: Some(Uuid::from_u128(5)),
            ..chat_message("Page 4.")
        };

        hub.announce(reply.clone()).await;
        hub.announce(chat_message("Ready.")).await;

        assert!(matches!(
            next(&mut ann_inbox),
            Outgoing::Message(ServerMessage::Said { message }) if *message == reply
        ));
        assert!(matches!(
            next(&mut old_inbox),
            Outgoing::Message(ServerMessage::Said { message }) if message.text == "Ready."
        ));
        assert!(old_inbox.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_removed_member_gets_no_more_messages_of_the_channel() {
        let hub = Hub::default();
        let ann = Uuid::from_u128(1);
        let (laptop, mut laptop_inbox) = outbox();
        let (old, mut old_inbox) = outbox();
        let (bob, mut bob_inbox) = outbox();
        hub.greet(Identity::of_token(ann), 1, 6, laptop.clone())
            .await;
        hub.greet(Identity::of_token(ann), 2, 5, old.clone()).await;
        hub.greet(Identity::of_token(Uuid::from_u128(2)), 3, 6, bob.clone())
            .await;
        for (connection, sender) in [(1, laptop), (2, old), (3, bob)] {
            hub.join(PRESS, GENERAL, connection, sender, || async {
                Ok((Vec::new(), 0))
            })
            .await
            .unwrap();
        }
        next(&mut laptop_inbox);
        next(&mut old_inbox);
        next(&mut bob_inbox);

        hub.remove_from_channel(ann, PRESS, GENERAL).await;
        hub.announce(chat_message("Only for Bob.")).await;

        assert!(matches!(
            next(&mut laptop_inbox),
            Outgoing::Message(ServerMessage::ChannelRemoved { organization, channel })
                if organization == PRESS && channel == GENERAL
        ));
        assert!(laptop_inbox.try_recv().is_err());
        assert!(old_inbox.try_recv().is_err());
        assert!(matches!(
            next(&mut bob_inbox),
            Outgoing::Message(ServerMessage::Said { message }) if message.text == "Only for Bob."
        ));
    }

    #[tokio::test]
    async fn joining_the_chat_gives_the_recent_messages() {
        let hub = Hub::default();
        let (sender, mut inbox) = outbox();
        let recent = vec![chat_message("Ready.")];
        let copy = recent.clone();

        hub.join(PRESS, GENERAL, 1, sender, || async move { Ok((copy, 2)) })
            .await
            .unwrap();

        assert!(matches!(
            next(&mut inbox),
            Outgoing::Message(ServerMessage::Joined { organization: PRESS, channel: GENERAL, messages, unread: 2 }) if messages == recent
        ));
    }

    #[tokio::test]
    async fn a_chat_message_reaches_each_member_and_the_author() {
        let hub = Hub::default();
        let (ann, mut ann_inbox) = outbox();
        let (bob, mut bob_inbox) = outbox();
        hub.join(PRESS, GENERAL, 1, ann, || async { Ok((Vec::new(), 0)) })
            .await
            .unwrap();
        hub.join(PRESS, GENERAL, 2, bob, || async { Ok((Vec::new(), 0)) })
            .await
            .unwrap();
        next(&mut ann_inbox);
        next(&mut bob_inbox);
        let message = chat_message("Ready.");

        hub.announce(message.clone()).await;

        for inbox in [&mut ann_inbox, &mut bob_inbox] {
            assert!(matches!(
                next(inbox),
                Outgoing::Message(ServerMessage::Said { message: said }) if *said == message
            ));
        }
    }

    #[tokio::test]
    async fn a_message_for_an_organization_reaches_only_its_members() {
        let hub = Hub::default();
        let (ann, mut ann_inbox) = outbox();
        let (eve, mut eve_inbox) = outbox();
        let other = Uuid::from_u128(99);
        hub.join(PRESS, GENERAL, 1, ann, || async { Ok((Vec::new(), 0)) })
            .await
            .unwrap();
        hub.join(other, Uuid::from_u128(98), 2, eve, || async {
            Ok((Vec::new(), 0))
        })
        .await
        .unwrap();
        next(&mut ann_inbox);
        next(&mut eve_inbox);
        let message = ServerMessage::Error {
            code: "test".to_owned(),
            message: "Only for Field Press.".to_owned(),
        };

        hub.tell(PRESS, &message).await;

        assert!(matches!(next(&mut ann_inbox), Outgoing::Message(told) if told == message));
        assert!(eve_inbox.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_chat_message_stays_in_its_channel_and_an_organization_message_comes_one_time() {
        let hub = Hub::default();
        let (ann, mut ann_inbox) = outbox();
        let (bob, mut bob_inbox) = outbox();
        hub.join(PRESS, GENERAL, 1, ann.clone(), || async {
            Ok((Vec::new(), 0))
        })
        .await
        .unwrap();
        hub.join(PRESS, PROOFS, 1, ann, || async { Ok((Vec::new(), 0)) })
            .await
            .unwrap();
        hub.join(PRESS, PROOFS, 2, bob, || async { Ok((Vec::new(), 0)) })
            .await
            .unwrap();
        next(&mut ann_inbox);
        next(&mut ann_inbox);
        next(&mut bob_inbox);

        hub.announce(chat_message("Only in general.")).await;
        let told = ServerMessage::Error {
            code: "test".to_owned(),
            message: "For Field Press.".to_owned(),
        };
        hub.tell(PRESS, &told).await;

        assert!(matches!(
            next(&mut ann_inbox),
            Outgoing::Message(ServerMessage::Said { .. })
        ));
        assert!(matches!(next(&mut ann_inbox), Outgoing::Message(message) if message == told));
        assert!(ann_inbox.try_recv().is_err());
        assert!(matches!(next(&mut bob_inbox), Outgoing::Message(message) if message == told));
        assert!(bob_inbox.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_member_who_left_the_chat_gets_no_messages() {
        let hub = Hub::default();
        let (ann, mut inbox) = outbox();
        hub.join(PRESS, GENERAL, 1, ann, || async { Ok((Vec::new(), 0)) })
            .await
            .unwrap();
        next(&mut inbox);

        hub.leave_chat(GENERAL, 1).await;
        hub.announce(chat_message("Ready.")).await;

        assert!(inbox.try_recv().is_err());
    }

    #[tokio::test]
    async fn the_room_stays_while_it_has_subscribers() {
        let hub = Hub::default();
        let room = room(&hub, "Proof").await;
        subscribed(&room, 1).await;
        subscribed(&room, 2).await;

        let loads = Arc::new(Mutex::new(0));
        let load = || {
            let counter = Arc::clone(&loads);
            move || {
                *counter.lock().unwrap() += 1;
                async { Ok(stored("Proof")) }
            }
        };

        hub.leave(&room, 1).await;
        let same = hub.room(DOCUMENT, load()).await.unwrap();
        assert_eq!(*loads.lock().unwrap(), 0);
        hub.leave(&room, 2).await;
        hub.room(DOCUMENT, load()).await.unwrap();

        assert!(Arc::ptr_eq(&room, &same));
        assert_eq!(*loads.lock().unwrap(), 1);
    }

    #[tokio::test]
    async fn a_document_that_loads_holds_up_no_other_document() {
        let hub = Hub::default();
        let loaded = tokio::sync::Notify::new();
        let slow = hub.room(DOCUMENT, || async {
            loaded.notified().await;
            Ok(stored("Proof"))
        });
        let other = async {
            let room = hub
                .room(Uuid::from_u128(7), || async { Ok(stored("Plate")) })
                .await;
            loaded.notify_one();
            room
        };

        let (slow, other) = tokio::join!(slow, other);

        let (data, _) = subscribed(&slow.unwrap(), 1).await;
        assert_eq!(TextDocument::load(&data).unwrap().text(), "Proof");
        assert!(!other.unwrap().is_closed());
    }

    #[tokio::test]
    async fn two_persons_who_open_a_document_at_once_get_the_same_room() {
        let hub = Hub::default();

        let (ann, bob) = tokio::join!(room(&hub, "Proof"), room(&hub, "Proof"));

        assert!(Arc::ptr_eq(&ann, &bob));
    }

    #[tokio::test]
    async fn a_person_who_comes_as_the_last_one_leaves_gets_a_new_room() {
        let hub = Hub::default();
        let old = room(&hub, "Proof").await;
        subscribed(&old, 1).await;
        hub.leave(&old, 1).await;
        let (sender, mut inbox) = outbox();
        let version = TextDocument::new().version();

        assert!(
            !old.subscribe(&subscriber(2, sender.clone(), true), &version)
                .await
                .unwrap()
        );
        let new = hub
            .subscribe(DOCUMENT, subscriber(2, sender, true), &version, || async {
                Ok(stored("Proof"))
            })
            .await
            .unwrap();

        assert!(!Arc::ptr_eq(&old, &new));
        assert!(matches!(
            next(&mut inbox),
            Outgoing::Message(ServerMessage::Subscribed { .. })
        ));
        new.publish(2, 5, Vec::new(), |_| async { Ok(()) })
            .await
            .unwrap();
        assert!(matches!(
            next(&mut inbox),
            Outgoing::Message(ServerMessage::Ack { id: 5, .. })
        ));
    }

    #[tokio::test]
    async fn a_change_for_a_closed_room_gets_no_acknowledgment() {
        let hub = Hub::default();
        let room = room(&hub, "Proof").await;
        let (data, mut ann) = subscribed(&room, 1).await;
        hub.leave(&room, 1).await;

        room.publish(1, 7, edit_of(&data, "s"), |_| async {
            Err(DocumentError::Database(sqlx::Error::PoolTimedOut))
        })
        .await
        .unwrap();

        assert!(ann.try_recv().is_err());
    }

    #[tokio::test]
    async fn a_message_that_comes_during_the_join_follows_the_older_messages() {
        let hub = Hub::default();
        let (ann, mut inbox) = outbox();
        let read = tokio::sync::Notify::new();
        let join = hub.join(PRESS, GENERAL, 1, ann, || async {
            read.notified().await;
            Ok((vec![chat_message("Ready?")], 1))
        });
        let say = async {
            hub.announce(chat_message("Yes.")).await;
            read.notify_one();
        };

        let (joined, ()) = tokio::join!(join, say);

        joined.unwrap();
        assert!(matches!(
            next(&mut inbox),
            Outgoing::Message(ServerMessage::Joined { messages, .. })
                if messages.len() == 1 && messages[0].text == "Ready?"
        ));
        assert!(matches!(
            next(&mut inbox),
            Outgoing::Message(ServerMessage::Said { message }) if message.text == "Yes."
        ));
    }

    #[tokio::test]
    async fn a_join_without_the_older_messages_makes_no_member() {
        let hub = Hub::default();
        let (ann, mut inbox) = outbox();

        let refused = hub
            .join(PRESS, GENERAL, 1, ann, || async {
                Err(ChatError::Database(sqlx::Error::PoolTimedOut))
            })
            .await;
        hub.announce(chat_message("Ready.")).await;

        assert!(refused.is_err());
        assert!(inbox.try_recv().is_err());
    }
}
