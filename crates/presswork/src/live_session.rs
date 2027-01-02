use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::path::Path;
use std::time::Duration;

use futures::channel::mpsc;
use futures::{SinkExt, StreamExt};
use iced::Subscription;
use iced::futures::Stream;
use presswork_api::live::{ChatMessage, ClientMessage, Peer, Presence, Selection, ServerMessage};
use presswork_api::{Anchor, Channel, Document};
use presswork_client::{ClientError, Live, Outdated};
use presswork_sync::{SyncError, TextDocument};
use presswork_text::{ChangeSet, Position, Suggestion};
use uuid::Uuid;

use crate::server_dialog::Connection;
use crate::unsent_texts::{UnsentText, UnsentTexts};

const RETRY: Duration = Duration::from_secs(3);
/// An update of the server takes some minutes.
const RETRY_AFTER_REFUSAL: Duration = Duration::from_secs(60);
const MAX_QUOTE_CHARACTERS: usize = 2000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Connecting,
    Live,
    Offline,
    Incompatible(Outdated),
    SignedOut,
}

#[derive(Debug, Clone)]
pub(crate) enum Event {
    Ready(mpsc::UnboundedSender<ClientMessage>),
    Connected(u64),
    ServerIsOlder(bool),
    Received(ServerMessage),
    Disconnected,
    Refused(Outdated),
    SignedOut,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Person {
    pub(crate) connection: u64,
    pub(crate) user: Uuid,
    pub(crate) name: String,
    pub(crate) moves: u64,
    pub(crate) selections: Vec<(Position, Position)>,
    pub(crate) top: Option<Position>,
    pub(crate) following: Option<u64>,
}

#[derive(Debug)]
enum Place {
    Project(Document),
    /// The page stays until the person signs out.
    Wiki,
    /// No view has the text. It stays until the server has the changes of this person.
    Hidden,
}

struct LiveDocument {
    id: Uuid,
    place: Place,
    text: TextDocument,
    /// A version that the server has.
    known: Vec<u8>,
    /// The server did not confirm the newest change of this person.
    has_unsent: bool,
    /// The unsent changes of an earlier session. They go into the text after the text of the
    /// server.
    earlier: Vec<Vec<u8>>,
    subscribed: bool,
    arrived: bool,
    next_id: u64,
    peers: BTreeMap<u64, (Peer, Presence)>,
    moves: BTreeMap<u64, u64>,
    shown: Option<Presence>,
}

#[derive(Debug)]
pub(crate) struct Arrived {
    pub(crate) document: Uuid,
    pub(crate) changes: ChangeSet,
    pub(crate) suggestions: Vec<Suggestion>,
}

impl LiveDocument {
    fn new(id: Uuid, place: Place) -> Self {
        let text = TextDocument::new();
        Self {
            id,
            place,
            known: text.version(),
            text,
            has_unsent: false,
            earlier: Vec::new(),
            subscribed: false,
            arrived: false,
            next_id: 1,
            peers: BTreeMap::new(),
            moves: BTreeMap::new(),
            shown: None,
        }
    }

    fn document(&self) -> Option<&Document> {
        match &self.place {
            Place::Project(document) => Some(document),
            Place::Wiki | Place::Hidden => None,
        }
    }

    fn import(&mut self, data: &[u8]) -> Result<Arrived, SyncError> {
        let remote = self.text.import(data)?;
        if !self.has_unsent {
            self.known = self.text.version();
        }
        Ok(Arrived {
            document: self.id,
            changes: remote.changes,
            suggestions: remote.suggestions,
        })
    }

    /// Puts the changes of an earlier session after the text of the server.
    fn import_earlier(&mut self, mut arrived: Arrived) -> Result<Arrived, SyncError> {
        for update in std::mem::take(&mut self.earlier) {
            match self.text.import(&update) {
                Ok(next) => {
                    arrived.changes = arrived.changes.compose(&next.changes)?;
                    arrived.suggestions = next.suggestions;
                }
                Err(error) => tracing::error!(%error, "An unsent change has an error"),
            }
        }
        Ok(arrived)
    }

    fn waits_for_server(&self) -> bool {
        self.has_unsent || !self.earlier.is_empty()
    }

    fn unsent(&self) -> Vec<Vec<u8>> {
        let mut updates = self.earlier.clone();
        if self.has_unsent {
            match self.text.updates_since(&self.known) {
                Ok(update) => updates.push(update),
                Err(error) => tracing::error!(%error, "An unsent change cannot be kept"),
            }
        }
        updates
    }

    /// The server stored an update. Returns `true` if it now has all changes.
    fn stored(&mut self, id: u64) -> bool {
        let is_newest = self.subscribed && id + 1 == self.next_id;
        if is_newest {
            self.has_unsent = false;
            self.known = self.text.version();
        }
        is_newest
    }

    fn end_subscription(&mut self) {
        self.subscribed = false;
        self.peers.clear();
        self.shown = None;
    }

    fn subscription(&mut self) -> ClientMessage {
        self.end_subscription();
        ClientMessage::Subscribe {
            document: self.id,
            version: self.text.version(),
        }
    }

    fn updates(&mut self, data: Vec<u8>) -> Option<ClientMessage> {
        if data.is_empty() {
            return None;
        }
        let id = self.next_id;
        self.next_id += 1;
        Some(ClientMessage::Updates {
            document: self.id,
            id,
            data,
        })
    }

    fn note_presence(&mut self, peer: Peer, presence: Presence) {
        let moved = self
            .peers
            .get(&peer.connection)
            .is_none_or(|(_, before)| before.selections != presence.selections);
        if moved {
            *self.moves.entry(peer.connection).or_default() += 1;
        }
        self.peers.insert(peer.connection, (peer, presence));
    }
}

#[derive(Debug)]
pub(crate) struct Chat {
    organization: Uuid,
    name: String,
    channels: Vec<Channel>,
    general: Option<Uuid>,
    selected: Option<Uuid>,
    joined: HashSet<Uuid>,
    messages: HashMap<Uuid, Vec<ChatMessage>>,
    unread: HashMap<Uuid, usize>,
    thread: Option<Thread>,
    counted: HashSet<Uuid>,
    watching: bool,
    me: Option<Uuid>,
}

#[derive(Debug)]
struct Thread {
    parent: Uuid,
    channel: Uuid,
    replies: Vec<ChatMessage>,
}

impl Chat {
    fn new(organization: Uuid, name: String) -> Self {
        Self {
            organization,
            name,
            channels: Vec::new(),
            general: None,
            selected: None,
            joined: HashSet::new(),
            messages: HashMap::new(),
            unread: HashMap::new(),
            thread: None,
            counted: HashSet::new(),
            watching: false,
            me: None,
        }
    }

    pub(crate) fn me(&self) -> Option<Uuid> {
        self.me
    }

    fn remove_channel(&mut self, channel: Uuid) {
        self.channels.retain(|known| known.id != channel);
        self.messages.remove(&channel);
        self.unread.remove(&channel);
        self.joined.remove(&channel);
        if self.selected == Some(channel) {
            self.selected = self.general;
        }
        if self
            .thread
            .as_ref()
            .is_some_and(|thread| thread.channel == channel)
        {
            self.thread = None;
        }
    }

    pub(crate) fn total_unread(&self) -> usize {
        self.unread.values().sum()
    }

    fn shown(&self, channel: Uuid) -> bool {
        self.watching && self.selected == Some(channel)
    }

    fn shows(&self, channel: Uuid, message: Uuid) -> bool {
        self.messages
            .get(&channel)
            .is_some_and(|messages| messages.iter().any(|known| known.id == message))
    }

    pub(crate) fn thread(&self) -> Option<(&ChatMessage, &[ChatMessage])> {
        let thread = self.thread.as_ref()?;
        let parent = self
            .messages
            .get(&thread.channel)?
            .iter()
            .find(|message| message.id == thread.parent)?;
        Some((parent, &thread.replies))
    }

    fn add_reply(&mut self, channel: Uuid, parent: Uuid, message: ChatMessage, count: bool) {
        if self.counted.insert(message.id) {
            if let Some(found) = self
                .messages
                .get_mut(&channel)
                .and_then(|messages| messages.iter_mut().find(|known| known.id == parent))
            {
                found.replies = found.replies.saturating_add(1);
            }
            if count && !self.shown(channel) {
                *self.unread.entry(channel).or_default() += 1;
            }
        }
        if let Some(thread) = &mut self.thread
            && thread.parent == parent
            && !thread.replies.iter().any(|known| known.id == message.id)
        {
            thread.replies.push(message);
        }
    }

    fn thread_loaded(&mut self, parent: Uuid, replies: Vec<ChatMessage>) {
        self.counted
            .extend(replies.iter().map(|message| message.id));
        if let Some(thread) = &mut self.thread
            && thread.parent == parent
        {
            let earlier = std::mem::replace(&mut thread.replies, replies);
            for message in earlier {
                if !thread.replies.iter().any(|known| known.id == message.id) {
                    thread.replies.push(message);
                }
            }
        }
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn organization(&self) -> Uuid {
        self.organization
    }

    pub(crate) fn channels(&self) -> &[Channel] {
        &self.channels
    }

    pub(crate) fn selected(&self) -> Option<Uuid> {
        self.selected
    }

    pub(crate) fn unread(&self, channel: Uuid) -> usize {
        self.unread.get(&channel).copied().unwrap_or(0)
    }

    pub(crate) fn messages(&self) -> &[ChatMessage] {
        self.selected
            .and_then(|channel| self.messages.get(&channel))
            .map_or(&[], Vec::as_slice)
    }

    fn channel_of(&self, channel: Uuid) -> Uuid {
        if channel.is_nil() {
            self.general.unwrap_or(channel)
        } else {
            channel
        }
    }

    fn joined(&mut self, channel: Uuid, messages: Vec<ChatMessage>, unread: u32) {
        if self.general.is_none() && self.joined.is_empty() {
            self.general = Some(channel);
        }
        self.selected.get_or_insert(channel);
        self.joined.insert(channel);
        if self.shown(channel) || unread == 0 {
            self.unread.remove(&channel);
        } else {
            self.unread
                .insert(channel, usize::try_from(unread).unwrap_or(usize::MAX));
        }
        let earlier = std::mem::replace(self.messages.entry(channel).or_default(), messages);
        for message in earlier {
            self.add(channel, message, false);
        }
    }

    fn add(&mut self, channel: Uuid, message: ChatMessage, count: bool) {
        if let Some(parent) = message.reply_to {
            self.add_reply(channel, parent, message, count);
            return;
        }
        let messages = self.messages.entry(channel).or_default();
        if messages.iter().any(|known| known.id == message.id) {
            return;
        }
        messages.push(message);
        if count && !self.shown(channel) {
            *self.unread.entry(channel).or_default() += 1;
        }
    }
}

pub(crate) struct LiveSession {
    connection: Connection,
    outbox: Option<mpsc::UnboundedSender<ClientMessage>>,
    connection_id: Option<u64>,
    connected: bool,
    offline: bool,
    /// The reason why the server does not accept the connection.
    refusal: Option<State>,
    has_older_server: bool,
    attempt: u32,
    documents: BTreeMap<Uuid, LiveDocument>,
    shown: Option<Uuid>,
    chat: Option<Chat>,
    user: Option<Uuid>,
    unsent: UnsentTexts,
}

/// The session ends when the person signs out, and when Presswork closes.
impl Drop for LiveSession {
    fn drop(&mut self) {
        if self.unsent.has_texts() || self.documents.values().any(LiveDocument::waits_for_server) {
            let texts = self.unsent_texts();
            self.unsent.keep(texts);
        }
    }
}

impl LiveSession {
    /// The folder keeps the changes that the server does not have yet.
    pub(crate) fn with_unsent_texts(connection: Connection, folder: Option<&Path>) -> Self {
        let unsent = folder.map(|folder| UnsentTexts::new(folder, &connection));
        let mut session = Self::new(connection);
        session.unsent = unsent.unwrap_or_default();
        session.take_unsent_texts();
        session
    }

    pub(crate) fn new(connection: Connection) -> Self {
        Self {
            unsent: UnsentTexts::default(),
            connection,
            outbox: None,
            connection_id: None,
            connected: false,
            offline: false,
            refusal: None,
            has_older_server: false,
            attempt: 0,
            documents: BTreeMap::new(),
            shown: None,
            chat: None,
            user: None,
        }
    }

    pub(crate) fn connection(&self) -> &Connection {
        &self.connection
    }

    pub(crate) fn document(&self) -> Option<&Document> {
        self.shown_document()?.document()
    }

    fn shown_document(&self) -> Option<&LiveDocument> {
        self.documents.get(&self.shown?)
    }

    #[cfg(test)]
    pub(crate) fn state(&self) -> Option<State> {
        let live = self.shown_document()?;
        Some(if self.offline {
            State::Offline
        } else if self.connected && live.subscribed {
            State::Live
        } else {
            State::Connecting
        })
    }

    pub(crate) fn link(&self) -> State {
        if let Some(refusal) = self.refusal {
            refusal
        } else if self.offline {
            State::Offline
        } else if self.connected {
            State::Live
        } else {
            State::Connecting
        }
    }

    /// Returns `true` if the server works with this Presswork, but does not know its
    /// newest messages. The answer stays the same during a lost connection.
    pub(crate) fn has_older_server(&self) -> bool {
        self.has_older_server
    }

    /// Connects now. The usual time between two attempts is longer.
    pub(crate) fn connect_again(&mut self) {
        self.attempt = self.attempt.wrapping_add(1);
        self.refusal = None;
        self.offline = false;
    }

    /// Continues with the new session of the same person, so the open texts and the
    /// changes that the server does not have stay.
    pub(crate) fn renew(&mut self, connection: &Connection) -> bool {
        let known = &self.connection;
        let is_same = known.api.server() == connection.api.server()
            && known.user_name == connection.user_name;
        if is_same && self.is_signed_out() {
            self.connection = connection.clone();
            self.connect_again();
            return true;
        }
        false
    }

    pub(crate) fn is_signed_out(&self) -> bool {
        self.refusal == Some(State::SignedOut)
    }

    pub(crate) fn sign_out(&mut self) {
        self.refusal = Some(State::SignedOut);
        self.end_connection();
    }

    pub(crate) fn chat(&self) -> Option<&Chat> {
        self.chat.as_ref()
    }

    pub(crate) fn connection_id(&self) -> Option<u64> {
        self.connection_id
    }

    /// The persons who have a cursor in the document.
    pub(crate) fn people(&self, document: Uuid) -> Vec<Person> {
        let Some(live) = self.documents.get(&document) else {
            return Vec::new();
        };
        live.peers
            .values()
            .filter(|(_, presence)| presence.view.is_some() || !presence.selections.is_empty())
            .map(|(peer, presence)| Person {
                connection: peer.connection,
                user: peer.user,
                name: peer.name.clone(),
                moves: live
                    .moves
                    .get(&peer.connection)
                    .copied()
                    .unwrap_or_default(),
                selections: presence
                    .selections
                    .iter()
                    .filter_map(|selection| {
                        Some((
                            live.text.position(&selection.anchor)?,
                            live.text.position(&selection.head)?,
                        ))
                    })
                    .collect(),
                top: presence
                    .view
                    .as_ref()
                    .and_then(|view| live.text.position(view)),
                following: presence.following,
            })
            .collect()
    }

    pub(crate) fn anchor(&self, range: Range<Position>, quote: &str) -> Option<Anchor> {
        let live = self.shown_document()?;
        Some(Anchor {
            start: live.text.cursor(range.start)?,
            end: live.text.end_cursor(range.end)?,
            quote: quote.chars().take(MAX_QUOTE_CHARACTERS).collect(),
        })
    }

    pub(crate) fn place(&self, anchor: &Anchor) -> Option<Range<Position>> {
        self.place_in(self.shown?, anchor)
    }

    pub(crate) fn place_in(&self, document: Uuid, anchor: &Anchor) -> Option<Range<Position>> {
        let live = self.documents.get(&document)?;
        let start = live.text.position(&anchor.start)?;
        let end = live.text.position(&anchor.end)?;
        Some(start..end.max(start))
    }

    pub(crate) fn show_presence(
        &mut self,
        document: Uuid,
        selections: &[(Position, Position)],
        top: Position,
        following: Option<u64>,
    ) {
        let Some(live) = self.documents.get_mut(&document) else {
            return;
        };
        if !self.connected || !live.subscribed {
            return;
        }
        let presence = Presence {
            selections: selections
                .iter()
                .filter_map(|(anchor, head)| {
                    Some(Selection {
                        anchor: live.text.cursor(*anchor)?,
                        head: live.text.cursor(*head)?,
                    })
                })
                .collect(),
            view: live.text.cursor(top),
            following,
        };
        if live.shown.as_ref() == Some(&presence) {
            return;
        }
        live.shown = Some(presence.clone());
        self.send(ClientMessage::Presence { document, presence });
    }

    /// The other persons do not see this person in the document anymore.
    pub(crate) fn hide_presence(&mut self, document: Uuid) {
        if let Some(live) = self.documents.get_mut(&document)
            && live.shown.take().is_some()
            && self.connected
        {
            let presence = Presence::default();
            self.send(ClientMessage::Presence { document, presence });
        }
    }

    pub(crate) fn add_document(&mut self, document: Document) {
        let id = document.id;
        let known = self.documents.get_mut(&id);
        if let Some(live) = known.filter(|live| live.document().is_some()) {
            live.place = Place::Project(document);
            return;
        }
        // The editor of the document is empty, so the full text arrives again.
        let hidden = self.documents.remove(&id);
        self.start(LiveDocument {
            earlier: hidden.map_or_else(Vec::new, |live| live.unsent()),
            ..LiveDocument::new(id, Place::Project(document))
        });
    }

    /// Opens a page of the wiki.
    pub(crate) fn add_page(&mut self, page: Uuid) {
        if let Some(live) = self.documents.get_mut(&page) {
            live.place = Place::Wiki;
        } else {
            self.start(LiveDocument::new(page, Place::Wiki));
        }
    }

    /// Gets the changes that the earlier sessions of this person did not send.
    pub(crate) fn take_unsent_texts(&mut self) {
        let (texts, files) = self.unsent.of_earlier_sessions();
        if files.is_empty() {
            return;
        }
        for UnsentText { document, updates } in texts {
            if let Some(live) = self.documents.get_mut(&document) {
                live.earlier.extend(updates);
                if self.connected {
                    let subscription = live.subscription();
                    self.send(subscription);
                }
            } else {
                self.start(LiveDocument {
                    earlier: updates,
                    ..LiveDocument::new(document, Place::Hidden)
                });
            }
        }
        let texts = self.unsent_texts();
        if self.unsent.keep(texts) {
            for file in files {
                if let Err(error) = std::fs::remove_file(&file) {
                    tracing::warn!(%error, "A file with unsent texts stays");
                }
            }
        }
    }

    fn unsent_texts(&self) -> Vec<UnsentText> {
        self.documents
            .values()
            .filter(|live| live.waits_for_server())
            .map(|live| UnsentText {
                document: live.id,
                updates: live.unsent(),
            })
            .collect()
    }

    fn keep_unsent_texts(&mut self) {
        if self.unsent.has_file() {
            let texts = self.unsent_texts();
            self.unsent.keep_soon(texts);
        }
    }

    /// Returns `true` if the server does not have all changes of this person.
    pub(crate) fn has_unsent(&self, document: Uuid) -> bool {
        let live = self.documents.get(&document);
        live.is_some_and(LiveDocument::waits_for_server)
    }

    /// The server stored an update.
    fn stored(&mut self, document: Uuid, id: u64) {
        let live = self.documents.get_mut(&document);
        if live.is_some_and(|live| live.stored(id)) {
            self.all_stored(document);
        }
    }

    /// The server has all changes of a document.
    fn all_stored(&mut self, document: Uuid) {
        let live = self.documents.get(&document);
        if live.is_some_and(|live| matches!(live.place, Place::Hidden)) {
            self.documents.remove(&document);
        }
        if self.unsent.has_texts() {
            self.keep_unsent_texts();
        }
    }

    /// A text that no view has does not go to the views.
    fn for_a_view(&self, arrived: Arrived) -> Option<Arrived> {
        let live = self.documents.get(&arrived.document)?;
        (!matches!(live.place, Place::Hidden)).then_some(arrived)
    }

    fn start(&mut self, mut live: LiveDocument) {
        if self.connected {
            self.send(live.subscription());
        }
        self.documents.insert(live.id, live);
    }

    /// The text of a document that came from the server.
    pub(crate) fn text(&self, document: Uuid) -> Option<(String, Vec<Suggestion>)> {
        let live = self.documents.get(&document).filter(|live| live.arrived)?;
        Some((live.text.text(), live.text.suggestions()))
    }

    pub(crate) fn has_document(&self, document: Uuid) -> bool {
        self.documents.contains_key(&document)
    }

    pub(crate) fn has_text(&self, document: Uuid) -> bool {
        self.documents
            .get(&document)
            .is_some_and(|live| live.arrived)
    }

    pub(crate) fn is_complete(&self) -> bool {
        let mut files = self
            .documents
            .values()
            .filter(|live| live.document().is_some());
        files.all(|live| live.arrived)
    }

    pub(crate) fn remove_document(&mut self, document: Uuid) {
        let removed = self.documents.remove(&document);
        if removed.is_some_and(|live| live.waits_for_server()) {
            self.keep_unsent_texts();
        }
        if self.shown == Some(document) {
            self.shown = None;
        }
    }

    pub(crate) fn show_document(&mut self, document: Option<Uuid>) {
        if self.shown == document {
            return;
        }
        if let Some(shown) = self.shown {
            self.hide_presence(shown);
        }
        self.shown = document;
    }

    /// Closes the documents of the project.
    pub(crate) fn close_documents(&mut self) {
        for live in self.documents.values_mut() {
            if live.document().is_some() && live.waits_for_server() {
                live.place = Place::Hidden;
            }
        }
        self.documents.retain(|_, live| live.document().is_none());
        self.shown = None;
    }

    #[cfg(test)]
    pub(crate) fn open_document(&mut self, document: Document) {
        let id = document.id;
        self.close_documents();
        self.add_document(document);
        self.show_document(Some(id));
    }

    pub(crate) fn join_chat(&mut self, organization: Uuid, name: String) {
        if self
            .chat
            .as_ref()
            .is_some_and(|chat| chat.organization == organization)
        {
            return;
        }
        let mut chat = Chat::new(organization, name);
        chat.me = self.user;
        self.chat = Some(chat);
        if self.connected {
            self.send(ClientMessage::Join {
                organization,
                channel: None,
            });
        }
    }

    pub(crate) fn set_channels(&mut self, organization: Uuid, channels: Vec<Channel>) {
        let Some(chat) = self
            .chat
            .as_mut()
            .filter(|chat| chat.organization == organization)
        else {
            return;
        };
        if let Some(general) = channels.iter().find(|channel| channel.general) {
            chat.general = Some(general.id);
        }
        chat.channels = channels;
        self.join_channels();
    }

    pub(crate) fn add_channel(&mut self, channel: Channel, select: bool) {
        let Some(chat) = self
            .chat
            .as_mut()
            .filter(|chat| chat.organization == channel.organization_id)
        else {
            return;
        };
        let id = channel.id;
        if let Some(known) = chat.channels.iter_mut().find(|known| known.id == id) {
            *known = channel;
        } else {
            chat.channels.push(channel);
        }
        if select {
            chat.selected = Some(id);
            chat.unread.remove(&id);
        }
        self.join_channels();
    }

    pub(crate) fn member_removed(&mut self, channel: Uuid, member: Uuid) {
        let Some(chat) = &mut self.chat else {
            return;
        };
        if chat.me == Some(member) {
            chat.remove_channel(channel);
            self.read_shown();
        } else if let Some(known) = chat.channels.iter_mut().find(|known| known.id == channel) {
            known.members.retain(|person| person.id != member);
        }
    }

    pub(crate) fn open_thread(&mut self, message: Uuid) {
        let Some(chat) = &mut self.chat else {
            return;
        };
        let Some(channel) = chat.selected else {
            return;
        };
        chat.thread = Some(Thread {
            parent: message,
            channel,
            replies: Vec::new(),
        });
        let organization = chat.organization;
        self.send(ClientMessage::Thread {
            organization,
            message,
        });
    }

    pub(crate) fn close_thread(&mut self) {
        if let Some(chat) = &mut self.chat {
            chat.thread = None;
        }
    }

    pub(crate) fn watch_chat(&mut self, open: bool) {
        let Some(chat) = &mut self.chat else {
            return;
        };
        let opened = open && !chat.watching;
        chat.watching = open;
        if opened {
            self.read_shown();
        }
    }

    fn read_shown(&mut self) {
        let Some(chat) = &mut self.chat else {
            return;
        };
        let Some(channel) = chat
            .selected
            .filter(|channel| chat.watching && !channel.is_nil())
        else {
            return;
        };
        chat.unread.remove(&channel);
        let organization = chat.organization;
        if self.connected {
            self.send(ClientMessage::Read {
                organization,
                channel,
            });
        }
    }

    pub(crate) fn show_message(&mut self, channel: Uuid, thread: Option<Uuid>) {
        self.select_channel(channel);
        let chat = self.chat.as_ref();
        let known = thread.filter(|first| chat.is_some_and(|chat| chat.shows(channel, *first)));
        if let Some(first) = known {
            self.open_thread(first);
        }
    }

    pub(crate) fn select_channel(&mut self, channel: Uuid) {
        self.select(channel);
        self.read_shown();
    }

    fn select(&mut self, channel: Uuid) {
        if let Some(chat) = &mut self.chat {
            chat.thread = None;
            chat.selected = Some(channel);
            chat.unread.remove(&channel);
        }
    }

    fn join_channels(&mut self) {
        if !self.connected {
            return;
        }
        let Some(chat) = &mut self.chat else {
            return;
        };
        let organization = chat.organization;
        let wanted: Vec<Uuid> = chat
            .channels
            .iter()
            .map(|channel| channel.id)
            .filter(|id| !chat.joined.contains(id))
            .collect();
        chat.joined.extend(wanted.iter().copied());
        for channel in wanted {
            self.send(ClientMessage::Join {
                organization,
                channel: Some(channel),
            });
        }
    }

    pub(crate) fn chat_target(&self) -> Option<(Uuid, Option<Uuid>)> {
        let chat = self.chat.as_ref()?;
        let (channel, reply_to) = match &chat.thread {
            Some(thread) => (thread.channel, Some(thread.parent)),
            None => (chat.selected?, None),
        };
        let channel = chat.channel_of(channel);
        (!channel.is_nil()).then_some((channel, reply_to))
    }

    pub(crate) fn is_connected(&self) -> bool {
        self.connected
    }

    #[cfg(test)]
    pub(crate) fn local(
        &mut self,
        changes: &ChangeSet,
        suggestions: &[Suggestion],
    ) -> Result<(), SyncError> {
        match self.shown {
            Some(document) => self.local_in(document, changes, suggestions),
            None => Ok(()),
        }
    }

    pub(crate) fn local_in(
        &mut self,
        document: Uuid,
        changes: &ChangeSet,
        suggestions: &[Suggestion],
    ) -> Result<(), SyncError> {
        let Some(live) = self.documents.get_mut(&document) else {
            return Ok(());
        };
        let data = live.text.apply(changes, Some(suggestions))?;
        let goes_out = self.connected && live.subscribed;
        let Some(updates) = live.updates(data) else {
            return Ok(());
        };
        // The answer to one change comes soon, so only a longer wait needs the disk.
        let waits_long = !goes_out || live.has_unsent;
        live.has_unsent = true;
        if goes_out {
            self.send(updates);
        }
        if waits_long {
            self.keep_unsent_texts();
        }
        Ok(())
    }

    pub(crate) fn event(&mut self, event: Event) -> Result<Option<Arrived>, SyncError> {
        match event {
            Event::Ready(outbox) => self.outbox = Some(outbox),
            Event::Connected(id) => {
                self.connection_id = Some(id);
                self.connected = true;
                self.offline = false;
                self.refusal = None;
                self.subscribe();
                if let Some(chat) = &mut self.chat {
                    chat.joined.clear();
                    if chat.channels.is_empty() {
                        let organization = chat.organization;
                        self.send(ClientMessage::Join {
                            organization,
                            channel: None,
                        });
                    }
                }
                self.join_channels();
                if let Some(chat) = &self.chat
                    && let Some(thread) = &chat.thread
                {
                    let (organization, message) = (chat.organization, thread.parent);
                    self.send(ClientMessage::Thread {
                        organization,
                        message,
                    });
                }
            }
            Event::ServerIsOlder(is_older) => self.has_older_server = is_older,
            Event::Received(message) => return self.receive(message),
            Event::Disconnected => {
                self.refusal = None;
                self.end_connection();
            }
            Event::Refused(outdated) => {
                self.refusal = Some(State::Incompatible(outdated));
                self.end_connection();
            }
            Event::SignedOut => self.sign_out(),
        }
        Ok(None)
    }

    fn end_connection(&mut self) {
        self.connected = false;
        self.offline = true;
        for live in self.documents.values_mut() {
            live.end_subscription();
        }
        if self.documents.values().any(LiveDocument::waits_for_server) {
            self.keep_unsent_texts();
        }
    }

    pub(crate) fn subscription(&self) -> Subscription<Event> {
        Subscription::run_with(
            Key {
                server: self.connection.api.server().to_owned(),
                token: self.connection.token.clone(),
                attempt: self.attempt,
            },
            connect,
        )
    }

    fn receive(&mut self, message: ServerMessage) -> Result<Option<Arrived>, SyncError> {
        match message {
            ServerMessage::Subscribed {
                document,
                version,
                data,
            } => self.text_arrived(document, &version, &data),
            ServerMessage::Updates { document, data } => self.changes_arrived(document, &data),
            ServerMessage::Ack { document, id } => {
                self.stored(document, id);
                Ok(None)
            }
            ServerMessage::Joined {
                organization,
                channel,
                messages,
                unread,
            } => {
                if let Some(chat) = self.chat_of(organization) {
                    let channel = chat.channel_of(channel);
                    chat.joined(channel, messages, unread);
                    if chat.shown(channel) {
                        self.read_shown();
                    }
                }
                Ok(None)
            }
            ServerMessage::Said { message } => {
                if let Some(chat) = self.chat_of(message.organization) {
                    let channel = chat.channel_of(message.channel);
                    chat.add(channel, *message, true);
                    if chat.shown(channel) {
                        self.read_shown();
                    }
                }
                Ok(None)
            }
            ServerMessage::Thread { message, replies } => {
                if let Some(chat) = &mut self.chat {
                    chat.thread_loaded(message, replies);
                }
                Ok(None)
            }
            ServerMessage::Error { code, message } => {
                tracing::warn!(%code, %message, "The server refused a live request");
                Ok(None)
            }
            ServerMessage::Presence {
                document,
                peer,
                presence,
            } => {
                if let Some(live) = self.documents.get_mut(&document) {
                    live.note_presence(peer, *presence);
                }
                Ok(None)
            }
            ServerMessage::Left {
                document,
                connection,
            } => {
                if let Some(live) = self.documents.get_mut(&document) {
                    live.peers.remove(&connection);
                }
                Ok(None)
            }
            ServerMessage::Welcome { user, .. } => {
                self.user = Some(user);
                if let Some(chat) = &mut self.chat {
                    chat.me = Some(user);
                }
                Ok(None)
            }
            ServerMessage::ChannelRemoved {
                organization,
                channel,
            } => {
                if let Some(chat) = self.chat_of(organization) {
                    chat.remove_channel(channel);
                }
                self.read_shown();
                Ok(None)
            }
            ServerMessage::WorkChanged { .. }
            | ServerMessage::TicketChanged { .. }
            | ServerMessage::Notified { .. }
            | ServerMessage::FilesChanged { .. }
            | ServerMessage::ProofChanged { .. }
            | ServerMessage::AnnotationsChanged { .. }
            | ServerMessage::PackagesChanged { .. }
            | ServerMessage::ProjectsChanged { .. }
            | ServerMessage::AccessChanged { .. }
            | ServerMessage::TextFixesChanged { .. }
            | ServerMessage::WikiChanged { .. } => Ok(None),
            ServerMessage::ChannelAdded { channel } => {
                self.add_channel(*channel, false);
                Ok(None)
            }
        }
    }

    fn changes_arrived(
        &mut self,
        document: Uuid,
        data: &[u8],
    ) -> Result<Option<Arrived>, SyncError> {
        let Some(live) = self.documents.get_mut(&document) else {
            return Ok(None);
        };
        let arrived = live.import(data)?;
        Ok(self.for_a_view(arrived))
    }

    fn text_arrived(
        &mut self,
        document: Uuid,
        version: &[u8],
        data: &[u8],
    ) -> Result<Option<Arrived>, SyncError> {
        let Some(live) = self.documents.get_mut(&document) else {
            return Ok(None);
        };
        let arrived = live.import(data)?;
        let arrived = live.import_earlier(arrived)?;
        let missing = live.text.updates_since(version)?;
        live.subscribed = true;
        live.arrived = true;
        live.known = version.to_vec();
        live.has_unsent = !missing.is_empty();
        let arrived = self.for_a_view(arrived);
        let live = self.documents.get_mut(&document);
        if let Some(updates) = live.and_then(|live| live.updates(missing)) {
            self.send(updates);
        } else {
            self.all_stored(document);
        }
        Ok(arrived)
    }

    fn chat_of(&mut self, organization: Uuid) -> Option<&mut Chat> {
        self.chat
            .as_mut()
            .filter(|chat| chat.organization == organization)
    }

    fn subscribe(&mut self) {
        let messages: Vec<ClientMessage> = self
            .documents
            .values_mut()
            .map(LiveDocument::subscription)
            .collect();
        for message in messages {
            self.send(message);
        }
    }

    fn send(&self, message: ClientMessage) {
        if let Some(outbox) = &self.outbox {
            let _ = outbox.unbounded_send(message);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    server: String,
    token: String,
    attempt: u32,
}

/// Writes a problem to the logs only when it is new. The attempts continue for
/// as long as the problem does.
#[derive(Debug, Default)]
struct LastProblem(Option<String>);

impl LastProblem {
    fn is_new(&mut self, error: &ClientError) -> bool {
        let words = error.to_string();
        let is_new = self.0.as_ref() != Some(&words);
        self.0 = Some(words);
        is_new
    }
}

fn connect(key: &Key) -> impl Stream<Item = Event> + use<> {
    let key = key.clone();
    iced::stream::channel(64, async move |mut output: mpsc::Sender<Event>| {
        let (outbox, mut inbox) = mpsc::unbounded();
        if output.send(Event::Ready(outbox)).await.is_err() {
            return;
        }
        let mut problem = LastProblem::default();
        loop {
            let mut end = Event::Disconnected;
            match Live::connect(&key.server, &key.token).await {
                Ok(mut live) => {
                    problem = LastProblem::default();
                    let is_older = live.has_older_server();
                    tracing::info!(server_is_older = is_older, "The live connection started");
                    while inbox.try_recv().is_ok() {}
                    if output
                        .send(Event::Connected(live.connection()))
                        .await
                        .is_err()
                    {
                        return;
                    }
                    if output.send(Event::ServerIsOlder(is_older)).await.is_err() {
                        return;
                    }
                    loop {
                        tokio::select! {
                            received = live.receive() => match received {
                                Ok(Some(message)) => {
                                    if output.send(Event::Received(message)).await.is_err() {
                                        return;
                                    }
                                }
                                Ok(None) | Err(_) => break,
                            },
                            outgoing = inbox.next() => match outgoing {
                                Some(message) => {
                                    if live.send(&message).await.is_err() {
                                        break;
                                    }
                                }
                                None => return,
                            },
                        }
                    }
                }
                Err(error) => {
                    if problem.is_new(&error) {
                        tracing::warn!(%error, "The live connection did not start");
                    }
                    if let Some(outdated) = error.outdated() {
                        end = Event::Refused(outdated);
                    } else if error.needs_sign_in() {
                        end = Event::SignedOut;
                    }
                }
            }
            let pause = match end {
                Event::Refused(_) | Event::SignedOut => RETRY_AFTER_REFUSAL,
                _ => RETRY,
            };
            if output.send(end).await.is_err() {
                return;
            }
            tokio::time::sleep(pause).await;
        }
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use futures::channel::mpsc;
    use presswork_api::Document;
    use presswork_api::live::{
        ChatMessage, ClientMessage, Peer, Presence, Selection, ServerMessage,
    };
    use presswork_client::Api;
    use presswork_sync::TextDocument;
    use presswork_text::{Buffer, ChangeSet, Edit, Position, SuggestionKind};
    use uuid::Uuid;

    use super::*;
    use crate::server_dialog::Connection;

    fn deletion(range: std::ops::Range<usize>) -> Suggestion {
        Suggestion {
            kind: SuggestionKind::Deletion,
            range: Position::new(range.start)..Position::new(range.end),
            author: "Ann".to_owned(),
            time: 0,
        }
    }

    const MAIN: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0004);
    const PRESS: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0001);
    const GENERAL: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_00a2);
    const PROOFS: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_00a3);
    const CONTRACTS: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_00a4);

    fn channel(id: Uuid, name: &str) -> Channel {
        Channel {
            id,
            organization_id: PRESS,
            name: name.to_owned(),
            general: id == GENERAL,
            created_at: jiff::Timestamp::UNIX_EPOCH,
            direct: false,
            private: false,
            members: Vec::new(),
        }
    }

    pub(crate) fn chat_with_channels() -> Chat {
        let mut chat = Chat::new(PRESS, "Field Press".to_owned());
        chat.channels = vec![channel(GENERAL, "general"), channel(PROOFS, "proofs")];
        chat.general = Some(GENERAL);
        chat.joined(GENERAL, vec![chat_message(1, "Ready?")], 0);
        chat
    }

    pub(crate) fn chat_with_private() -> Chat {
        let mut chat = chat_with_channels();
        chat.channels.push(Channel {
            private: true,
            members: vec![presswork_api::Member {
                id: Uuid::from_u128(1),
                name: "Ann".to_owned(),
            }],
            ..channel(CONTRACTS, "contracts")
        });
        chat.selected = Some(CONTRACTS);
        chat.me = Some(Uuid::from_u128(1));
        chat
    }

    pub(crate) fn chat_with_thread() -> Chat {
        let mut chat = chat_with_channels();
        chat.thread = Some(Thread {
            parent: Uuid::from_u128(1),
            channel: GENERAL,
            replies: Vec::new(),
        });
        chat.add(GENERAL, reply(2, 1, "Page 4 has a widow."), false);
        chat
    }

    fn connection() -> Connection {
        Connection {
            api: Api::new("https://press.example.com").unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn document() -> Document {
        Document {
            id: MAIN,
            project_id: Uuid::nil(),
            path: "main.typ".to_owned(),
        }
    }

    fn session() -> (LiveSession, mpsc::UnboundedReceiver<ClientMessage>) {
        let mut session = LiveSession::new(connection());
        let (sender, receiver) = mpsc::unbounded();
        session.event(Event::Ready(sender)).unwrap();
        (session, receiver)
    }

    fn server_text(text: &str) -> TextDocument {
        let mut server = TextDocument::new();
        server
            .apply(
                &ChangeSet::new(0, [Edit::insert(Position::new(0), text)]).unwrap(),
                None,
            )
            .unwrap();
        server
    }

    fn sent(receiver: &mut mpsc::UnboundedReceiver<ClientMessage>) -> Vec<ClientMessage> {
        let mut messages = Vec::new();
        while let Ok(message) = receiver.try_recv() {
            messages.push(message);
        }
        messages
    }

    fn subscribed(session: &mut LiveSession, server: &TextDocument) -> Option<Arrived> {
        let data = server
            .updates_since(&TextDocument::new().version())
            .unwrap();
        session
            .event(Event::Received(ServerMessage::Subscribed {
                document: MAIN,
                version: server.version(),
                data,
            }))
            .unwrap()
    }

    fn applied(text: &str, changes: &ChangeSet) -> String {
        let mut buffer = Buffer::from(text);
        buffer.apply(changes).unwrap();
        buffer.to_string()
    }

    fn insert(length: usize, at: usize, words: &str) -> ChangeSet {
        ChangeSet::new(length, [Edit::insert(Position::new(at), words)]).unwrap()
    }

    fn updates(messages: &[ClientMessage]) -> Vec<Vec<u8>> {
        messages
            .iter()
            .filter_map(|message| match message {
                ClientMessage::Updates { data, .. } => Some(data.clone()),
                _ => None,
            })
            .collect()
    }

    fn chat_message(id: u128, text: &str) -> ChatMessage {
        ChatMessage {
            id: Uuid::from_u128(id),
            organization: PRESS,
            author: Uuid::nil(),
            author_name: "Bob".to_owned(),
            text: text.to_owned(),
            sent_at: jiff::Timestamp::UNIX_EPOCH,
            channel: GENERAL,
            reply_to: None,
            replies: 0,
            file: None,
        }
    }

    fn reply(id: u128, parent: u128, text: &str) -> ChatMessage {
        ChatMessage {
            reply_to: Some(Uuid::from_u128(parent)),
            ..chat_message(id, text)
        }
    }

    fn said(session: &mut LiveSession, message: ChatMessage) {
        session
            .event(Event::Received(ServerMessage::Said {
                message: Box::new(message),
            }))
            .unwrap();
    }

    fn joined(session: &mut LiveSession, channel: Uuid, unread: u32) {
        session
            .event(Event::Received(ServerMessage::Joined {
                organization: PRESS,
                channel,
                messages: Vec::new(),
                unread,
            }))
            .unwrap();
    }

    fn read(channel: Uuid) -> ClientMessage {
        ClientMessage::Read {
            organization: PRESS,
            channel,
        }
    }

    #[test]
    fn the_unread_count_of_the_server_stays_until_the_panel_shows_the_channel() {
        let (mut session, mut receiver) = session();
        session.join_chat(PRESS, "Field Press".to_owned());
        session.event(Event::Connected(7)).unwrap();
        joined(&mut session, GENERAL, 3);
        joined(&mut session, PROOFS, 2);
        sent(&mut receiver);
        assert_eq!(session.chat().unwrap().unread(GENERAL), 3);
        assert_eq!(session.chat().unwrap().total_unread(), 5);

        session.watch_chat(true);
        session.watch_chat(true);
        assert_eq!(sent(&mut receiver), [read(GENERAL)]);
        said(&mut session, chat_message(4, "Ready?"));
        assert_eq!(sent(&mut receiver), [read(GENERAL)]);
        session.select_channel(PROOFS);
        assert_eq!(sent(&mut receiver), [read(PROOFS)]);
        assert_eq!(session.chat().unwrap().total_unread(), 0);
        session.watch_chat(false);
        said(
            &mut session,
            ChatMessage {
                channel: PROOFS,
                ..chat_message(5, "Page 4.")
            },
        );

        assert_eq!(sent(&mut receiver), []);
        assert_eq!(session.chat().unwrap().unread(PROOFS), 1);
        assert_eq!(session.chat().unwrap().total_unread(), 1);
    }

    #[test]
    fn a_thread_loads_its_replies_and_a_reply_goes_into_it() {
        let (mut session, mut receiver) = session();
        session.join_chat(PRESS, "Field Press".to_owned());
        session.event(Event::Connected(7)).unwrap();
        session
            .event(Event::Received(ServerMessage::Joined {
                unread: 0,
                organization: PRESS,
                channel: GENERAL,
                messages: vec![ChatMessage {
                    replies: 1,
                    ..chat_message(1, "Ready?")
                }],
            }))
            .unwrap();
        sent(&mut receiver);

        session.open_thread(Uuid::from_u128(1));
        assert_eq!(
            sent(&mut receiver),
            [ClientMessage::Thread {
                organization: PRESS,
                message: Uuid::from_u128(1),
            }]
        );
        session
            .event(Event::Received(ServerMessage::Thread {
                message: Uuid::from_u128(1),
                replies: vec![reply(2, 1, "Yes.")],
            }))
            .unwrap();
        said(&mut session, reply(3, 1, "Page 4 has a widow."));
        assert_eq!(
            session.chat_target(),
            Some((GENERAL, Some(Uuid::from_u128(1))))
        );

        let chat = session.chat().unwrap();
        let (parent, replies) = chat.thread().unwrap();
        assert_eq!(parent.text, "Ready?");
        assert_eq!(parent.replies, 2);
        let texts: Vec<&str> = replies
            .iter()
            .map(|message| message.text.as_str())
            .collect();
        assert_eq!(texts, ["Yes.", "Page 4 has a widow."]);
        assert_eq!(chat.messages().len(), 1);
    }

    #[test]
    fn a_notification_opens_only_a_thread_with_a_known_message() {
        let (mut session, _receiver) = session();
        session.join_chat(PRESS, "Field Press".to_owned());
        session.event(Event::Connected(7)).unwrap();
        session
            .event(Event::Received(ServerMessage::Joined {
                unread: 0,
                organization: PRESS,
                channel: GENERAL,
                messages: vec![chat_message(1, "Ready?")],
            }))
            .unwrap();

        session.show_message(GENERAL, Some(Uuid::from_u128(1)));
        assert_eq!(
            session.chat_target(),
            Some((GENERAL, Some(Uuid::from_u128(1))))
        );

        session.show_message(GENERAL, Some(Uuid::from_u128(99)));
        assert_eq!(session.chat_target(), Some((GENERAL, None)));
    }

    #[test]
    fn a_reply_outside_the_open_thread_only_counts() {
        let (mut session, _receiver) = session();
        session.join_chat(PRESS, "Field Press".to_owned());
        session.event(Event::Connected(7)).unwrap();
        session
            .event(Event::Received(ServerMessage::Joined {
                unread: 0,
                organization: PRESS,
                channel: GENERAL,
                messages: vec![chat_message(1, "Ready?")],
            }))
            .unwrap();

        said(&mut session, reply(2, 1, "Yes."));
        said(&mut session, reply(2, 1, "Yes."));
        session.open_thread(Uuid::from_u128(1));
        session.close_thread();
        assert_eq!(session.chat_target(), Some((GENERAL, None)));

        let chat = session.chat().unwrap();
        assert_eq!(chat.messages().len(), 1);
        assert_eq!(chat.messages()[0].replies, 1);
        assert!(chat.thread().is_none());
    }

    #[test]
    fn a_connection_subscribes_the_document_and_joins_the_chat() {
        let (mut session, mut receiver) = session();
        session.open_document(document());
        session.join_chat(PRESS, "Field Press".to_owned());
        assert_eq!(sent(&mut receiver), []);

        session.event(Event::Connected(7)).unwrap();

        let messages = sent(&mut receiver);
        assert!(
            messages
                .iter()
                .any(|message| matches!(message, ClientMessage::Subscribe { document: MAIN, .. }))
        );
        assert!(messages.contains(&ClientMessage::Join {
            organization: PRESS,
            channel: None,
        }));
    }

    #[test]
    fn a_document_opened_while_connected_subscribes_at_once() {
        let (mut session, mut receiver) = session();
        session.event(Event::Connected(7)).unwrap();

        session.open_document(document());

        assert!(matches!(
            sent(&mut receiver).as_slice(),
            [ClientMessage::Subscribe { document: MAIN, .. }]
        ));
        assert_eq!(session.state(), Some(State::Connecting));
    }

    #[test]
    fn a_refused_connection_tells_the_side_that_is_too_old() {
        let (mut session, _receiver) = session();
        session.open_document(document());

        session.event(Event::Refused(Outdated::Server)).unwrap();
        assert_eq!(session.link(), State::Incompatible(Outdated::Server));
        assert_eq!(session.state(), Some(State::Offline));

        session.connect_again();
        assert_eq!(session.link(), State::Connecting);

        session.event(Event::Refused(Outdated::Client)).unwrap();
        session.event(Event::Connected(7)).unwrap();
        assert_eq!(session.link(), State::Live);
    }

    #[test]
    fn a_lost_network_is_not_an_old_server() {
        let (mut session, _receiver) = session();
        session.event(Event::Refused(Outdated::Server)).unwrap();

        session.event(Event::Disconnected).unwrap();

        assert_eq!(session.link(), State::Offline);
    }

    #[test]
    fn the_logs_get_a_problem_only_when_it_is_new() {
        let mut problem = LastProblem::default();

        assert!(problem.is_new(&ClientError::TimedOut));
        assert!(!problem.is_new(&ClientError::TimedOut));
        assert!(problem.is_new(&ClientError::Closed));
        assert!(problem.is_new(&ClientError::TimedOut));
    }

    #[test]
    fn the_subscription_brings_the_text_of_the_server() {
        let (mut session, _receiver) = session();
        session.open_document(document());
        session.event(Event::Connected(7)).unwrap();

        let changes = subscribed(&mut session, &server_text("Proof"))
            .unwrap()
            .changes;

        assert_eq!(applied("", &changes), "Proof");
        assert_eq!(session.state(), Some(State::Live));
    }

    #[test]
    fn local_changes_go_to_the_server_while_live() {
        let (mut session, mut receiver) = session();
        let mut server = server_text("Proof");
        session.open_document(document());
        session.event(Event::Connected(7)).unwrap();
        subscribed(&mut session, &server);
        sent(&mut receiver);

        session.local(&insert(5, 5, "s"), &[]).unwrap();

        let data = updates(&sent(&mut receiver));
        assert_eq!(data.len(), 1);
        server.merge(&data[0]).unwrap();
        assert_eq!(server.text(), "Proofs");
    }

    #[test]
    fn local_suggestions_go_to_the_server_as_marks() {
        let (mut session, mut receiver) = session();
        let mut server = server_text("Proof");
        session.open_document(document());
        session.event(Event::Connected(7)).unwrap();
        subscribed(&mut session, &server);
        sent(&mut receiver);

        session
            .local(&ChangeSet::empty(5), &[deletion(1..3)])
            .unwrap();

        let data = updates(&sent(&mut receiver));
        assert_eq!(data.len(), 1);
        server.merge(&data[0]).unwrap();
        assert_eq!(server.suggestions(), [deletion(1..3)]);
    }

    #[test]
    fn remote_updates_give_the_suggestions_of_the_server() {
        let (mut session, _receiver) = session();
        let mut server = server_text("Proof");
        session.open_document(document());
        session.event(Event::Connected(7)).unwrap();
        subscribed(&mut session, &server);
        let data = server
            .apply(&ChangeSet::empty(5), Some(&[deletion(1..3)]))
            .unwrap();

        let remote = session
            .event(Event::Received(ServerMessage::Updates {
                document: MAIN,
                data,
            }))
            .unwrap()
            .unwrap();

        assert_eq!(remote.suggestions, [deletion(1..3)]);
    }

    fn session_in(folder: &Path) -> (LiveSession, mpsc::UnboundedReceiver<ClientMessage>) {
        let mut session = LiveSession::with_unsent_texts(connection(), Some(folder));
        let (sender, receiver) = mpsc::unbounded();
        session.event(Event::Ready(sender)).unwrap();
        (session, receiver)
    }

    /// A session with a text that the server has.
    fn open_in(
        folder: &Path,
        server: &TextDocument,
    ) -> (LiveSession, mpsc::UnboundedReceiver<ClientMessage>) {
        let (mut session, mut receiver) = session_in(folder);
        session.open_document(document());
        session.event(Event::Connected(7)).unwrap();
        subscribed(&mut session, server);
        sent(&mut receiver);
        (session, receiver)
    }

    fn files_in(folder: &Path) -> usize {
        let of_a_person = std::fs::read_dir(folder).unwrap().flatten();
        of_a_person
            .map(|person| std::fs::read_dir(person.path()).unwrap().count())
            .sum()
    }

    #[test]
    fn a_change_without_a_connection_goes_to_the_server_after_a_sudden_stop() {
        let folder = tempfile::tempdir().unwrap();
        let mut server = server_text("Ink");
        let (mut last, _receiver) = open_in(folder.path(), &server);
        last.event(Event::Disconnected).unwrap();
        last.local(&insert(3, 3, " and paper"), &[]).unwrap();
        last.local(&insert(13, 13, "."), &[]).unwrap();
        last.unsent.settle();
        std::mem::forget(last);

        let (mut next, mut receiver) = session_in(folder.path());
        next.event(Event::Connected(8)).unwrap();
        assert!(matches!(
            sent(&mut receiver)[..],
            [ClientMessage::Subscribe { document: MAIN, .. }]
        ));
        assert!(subscribed(&mut next, &server).is_none());

        for update in updates(&sent(&mut receiver)) {
            server.merge(&update).unwrap();
        }
        assert_eq!(server.text(), "Ink and paper.");
    }

    #[test]
    fn a_change_without_an_answer_stays_when_the_session_ends() {
        let folder = tempfile::tempdir().unwrap();
        let server = server_text("Ink");
        let (mut last, _receiver) = open_in(folder.path(), &server);
        last.local(&insert(3, 3, "!"), &[]).unwrap();
        assert!(last.has_unsent(MAIN));

        drop(last);

        let (next, _receiver) = session_in(folder.path());
        assert!(next.has_unsent(MAIN));
    }

    #[test]
    fn the_answer_to_the_last_change_removes_the_file() {
        let folder = tempfile::tempdir().unwrap();
        let server = server_text("Ink");
        let (mut last, _receiver) = open_in(folder.path(), &server);
        last.event(Event::Disconnected).unwrap();
        last.local(&insert(3, 3, "!"), &[]).unwrap();
        drop(last);
        let (mut session, mut receiver) = session_in(folder.path());
        session.event(Event::Connected(8)).unwrap();
        subscribed(&mut session, &server);
        let id = sent(&mut receiver)
            .iter()
            .find_map(|message| match message {
                ClientMessage::Updates { id, .. } => Some(*id),
                _ => None,
            })
            .unwrap();
        session.unsent.settle();
        assert_eq!(files_in(folder.path()), 1);

        let document = MAIN;
        let answer = Event::Received(ServerMessage::Ack { document, id });
        session.event(answer).unwrap();

        session.unsent.settle();
        assert_eq!(files_in(folder.path()), 0);
        assert!(!session.has_document(MAIN));
    }

    #[test]
    fn an_answer_to_an_earlier_change_is_not_enough() {
        let (mut session, _receiver) = session();
        session.open_document(document());
        session.event(Event::Connected(7)).unwrap();
        subscribed(&mut session, &server_text(""));
        session.local(&insert(0, 0, "a"), &[]).unwrap();
        session.local(&insert(1, 1, "b"), &[]).unwrap();
        let mut answer = |id| {
            let document = MAIN;
            let answer = Event::Received(ServerMessage::Ack { document, id });
            session.event(answer).unwrap();
            session.has_unsent(MAIN)
        };

        assert!(answer(1));
        assert!(!answer(2));
    }

    #[test]
    fn a_book_that_closes_without_a_connection_still_sends_its_changes() {
        let (mut session, mut receiver) = session();
        session.open_document(document());
        session.event(Event::Connected(7)).unwrap();
        let mut server = server_text("Ink");
        subscribed(&mut session, &server);
        session.event(Event::Disconnected).unwrap();
        session.local(&insert(3, 3, " and paper"), &[]).unwrap();
        session.close_documents();
        assert!(session.is_complete());
        sent(&mut receiver);

        session.event(Event::Connected(8)).unwrap();
        assert!(subscribed(&mut session, &server).is_none());

        for update in updates(&sent(&mut receiver)) {
            server.merge(&update).unwrap();
        }
        assert_eq!(server.text(), "Ink and paper");
    }

    #[test]
    fn a_book_that_opens_again_gets_its_full_text_with_the_unsent_change() {
        let (mut session, _receiver) = session();
        session.open_document(document());
        session.event(Event::Connected(7)).unwrap();
        let server = server_text("Ink");
        subscribed(&mut session, &server);
        session.event(Event::Disconnected).unwrap();
        session.local(&insert(3, 3, " and paper"), &[]).unwrap();

        session.open_document(document());
        session.event(Event::Connected(8)).unwrap();
        let arrived = subscribed(&mut session, &server).unwrap();

        assert_eq!(applied("", &arrived.changes), "Ink and paper");
    }

    #[test]
    fn a_window_sends_the_text_of_a_window_that_closed() {
        let folder = tempfile::tempdir().unwrap();
        let server = server_text("Ink");
        let (mut closed, _receiver) = open_in(folder.path(), &server);
        let (mut heir, mut receiver) = open_in(folder.path(), &server);
        closed.event(Event::Disconnected).unwrap();
        closed.local(&insert(3, 3, "!"), &[]).unwrap();
        drop(closed);

        heir.take_unsent_texts();
        let arrived = subscribed(&mut heir, &server).unwrap();

        assert_eq!(applied("Ink", &arrived.changes), "Ink!");
        assert_eq!(updates(&sent(&mut receiver)).len(), 1);
    }

    #[test]
    fn changes_while_offline_go_to_the_server_after_the_next_subscription() {
        let (mut session, mut receiver) = session();
        let mut server = server_text("Proof");
        session.open_document(document());
        session.event(Event::Connected(7)).unwrap();
        subscribed(&mut session, &server);
        session.event(Event::Disconnected).unwrap();
        sent(&mut receiver);

        session.local(&insert(5, 5, "s"), &[]).unwrap();
        assert_eq!(sent(&mut receiver), []);
        assert_eq!(session.state(), Some(State::Offline));
        session.event(Event::Connected(7)).unwrap();
        subscribed(&mut session, &server);

        let data = updates(&sent(&mut receiver));
        assert_eq!(data.len(), 1);
        server.merge(&data[0]).unwrap();
        assert_eq!(server.text(), "Proofs");
    }

    #[test]
    fn remote_updates_give_changes_for_the_editor() {
        let (mut session, _receiver) = session();
        let mut server = server_text("Proof");
        session.open_document(document());
        session.event(Event::Connected(7)).unwrap();
        subscribed(&mut session, &server);
        let data = server.apply(&insert(5, 0, "The "), None).unwrap();

        let changes = session
            .event(Event::Received(ServerMessage::Updates {
                document: MAIN,
                data,
            }))
            .unwrap()
            .unwrap()
            .changes;

        assert_eq!(applied("Proof", &changes), "The Proof");
    }

    fn presences(messages: &[ClientMessage]) -> Vec<Presence> {
        messages
            .iter()
            .filter_map(|message| match message {
                ClientMessage::Presence {
                    document: MAIN,
                    presence,
                } => Some(presence.clone()),
                _ => None,
            })
            .collect()
    }

    fn live(server: &TextDocument) -> (LiveSession, mpsc::UnboundedReceiver<ClientMessage>) {
        let (mut session, mut receiver) = session();
        session.open_document(document());
        session.event(Event::Connected(7)).unwrap();
        subscribed(&mut session, server);
        sent(&mut receiver);
        (session, receiver)
    }

    fn bob_at(server: &TextDocument, head: usize, top: usize) -> ServerMessage {
        let cursor = server.cursor(Position::new(head)).unwrap();
        ServerMessage::Presence {
            document: MAIN,
            peer: Peer {
                connection: 9,
                user: Uuid::from_u128(2),
                name: "Bob".to_owned(),
            },
            presence: Box::new(Presence {
                selections: vec![Selection {
                    anchor: cursor.clone(),
                    head: cursor,
                }],
                view: server.cursor(Position::new(top)),
                following: Some(7),
            }),
        }
    }

    #[test]
    fn a_person_moves_only_when_the_selection_changes() {
        let server = server_text("The press stopped.");
        let (mut session, _receiver) = live(&server);
        let moves = |session: &LiveSession| session.people(MAIN)[0].moves;

        session
            .event(Event::Received(bob_at(&server, 4, 0)))
            .unwrap();
        assert_eq!(moves(&session), 1);
        session
            .event(Event::Received(bob_at(&server, 4, 3)))
            .unwrap();
        assert_eq!(moves(&session), 1);
        session
            .event(Event::Received(bob_at(&server, 5, 3)))
            .unwrap();
        assert_eq!(moves(&session), 2);
    }

    #[test]
    fn the_connection_number_comes_with_the_connection() {
        let (mut session, _receiver) = session();
        assert_eq!(session.connection_id(), None);

        session.event(Event::Connected(7)).unwrap();

        assert_eq!(session.connection_id(), Some(7));
    }

    #[test]
    fn the_presence_of_the_editor_goes_to_the_server_one_time() {
        let server = server_text("The press stopped.");
        let (mut session, mut receiver) = live(&server);
        let at = |offset| Position::new(offset);

        session.show_presence(MAIN, &[(at(4), at(9))], at(0), None);
        session.show_presence(MAIN, &[(at(4), at(9))], at(0), None);

        let shown = presences(&sent(&mut receiver));
        assert_eq!(shown.len(), 1);
        let selection = &shown[0].selections[0];
        assert_eq!(server.position(&selection.anchor), Some(at(4)));
        assert_eq!(server.position(&selection.head), Some(at(9)));
        assert_eq!(
            server.position(shown[0].view.as_ref().unwrap()),
            Some(at(0))
        );
        session.show_presence(MAIN, &[(at(5), at(5))], at(0), Some(9));
        assert_eq!(presences(&sent(&mut receiver))[0].following, Some(9));
    }

    #[test]
    fn the_presence_waits_for_the_subscription_and_goes_again_after_it() {
        let (mut session, mut receiver) = session();
        let server = server_text("Proof");
        let at = |offset| Position::new(offset);
        session.open_document(document());
        session.event(Event::Connected(7)).unwrap();
        sent(&mut receiver);

        session.show_presence(MAIN, &[(at(1), at(1))], at(0), None);
        assert_eq!(presences(&sent(&mut receiver)), []);
        subscribed(&mut session, &server);
        session.show_presence(MAIN, &[(at(1), at(1))], at(0), None);
        assert_eq!(presences(&sent(&mut receiver)).len(), 1);

        session.event(Event::Disconnected).unwrap();
        session.event(Event::Connected(8)).unwrap();
        subscribed(&mut session, &server);
        session.show_presence(MAIN, &[(at(1), at(1))], at(0), None);
        assert_eq!(presences(&sent(&mut receiver)).len(), 1);
    }

    #[test]
    fn the_people_of_the_document_come_from_the_server() {
        let mut server = server_text("The press stopped.");
        let (mut session, _receiver) = live(&server);

        session
            .event(Event::Received(bob_at(&server, 4, 0)))
            .unwrap();
        let data = server.apply(&insert(18, 0, "Late: "), None).unwrap();
        session
            .event(Event::Received(ServerMessage::Updates {
                document: MAIN,
                data,
            }))
            .unwrap();

        let people = session.people(MAIN);
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].name, "Bob");
        assert_eq!(people[0].connection, 9);
        assert_eq!(people[0].following, Some(7));
        assert_eq!(
            people[0].selections,
            [(Position::new(10), Position::new(10))]
        );
        assert_eq!(people[0].top, Some(Position::new(6)));

        session
            .event(Event::Received(ServerMessage::Left {
                document: MAIN,
                connection: 9,
            }))
            .unwrap();
        assert_eq!(session.people(MAIN), []);
    }

    #[test]
    fn the_people_go_away_with_the_connection() {
        let server = server_text("Proof");
        let (mut session, _receiver) = live(&server);
        session
            .event(Event::Received(bob_at(&server, 1, 0)))
            .unwrap();

        session.event(Event::Disconnected).unwrap();

        assert_eq!(session.people(MAIN), []);
    }

    #[test]
    fn an_anchor_follows_its_text_and_shows_when_the_text_is_gone() {
        let mut server = server_text("The press prints four sheets.");
        let (mut session, _receiver) = live(&server);
        let at = |offset| Position::new(offset);

        let anchor = session.anchor(at(17)..at(21), "four").unwrap();
        assert_eq!(anchor.quote, "four");
        assert_eq!(session.place(&anchor), Some(at(17)..at(21)));

        let data = server.apply(&insert(29, 0, "Late: "), None).unwrap();
        session
            .event(Event::Received(ServerMessage::Updates {
                document: MAIN,
                data,
            }))
            .unwrap();
        assert_eq!(session.place(&anchor), Some(at(23)..at(27)));
        let data = server.apply(&insert(35, 27, "teen"), None).unwrap();
        session
            .event(Event::Received(ServerMessage::Updates {
                document: MAIN,
                data,
            }))
            .unwrap();
        assert_eq!(session.place(&anchor), Some(at(23)..at(27)));

        let data = server
            .apply(
                &ChangeSet::new(39, [Edit::delete(at(22)..at(32))]).unwrap(),
                None,
            )
            .unwrap();
        session
            .event(Event::Received(ServerMessage::Updates {
                document: MAIN,
                data,
            }))
            .unwrap();
        let place = session.place(&anchor).unwrap();
        assert!(place.is_empty(), "{place:?}");
    }

    const CHAPTER: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0005);

    fn chapter() -> Document {
        Document {
            id: CHAPTER,
            project_id: Uuid::nil(),
            path: "chapter.typ".to_owned(),
        }
    }

    #[test]
    fn each_document_of_a_project_gets_its_text_and_its_changes() {
        let server = server_text("The press stopped.");
        let (mut session, mut receiver) = live(&server);
        session.add_document(chapter());
        assert!(matches!(
            sent(&mut receiver).as_slice(),
            [ClientMessage::Subscribe {
                document: CHAPTER,
                ..
            }]
        ));
        let mut second = server_text("On paper");

        let arrived = session
            .event(Event::Received(ServerMessage::Subscribed {
                document: CHAPTER,
                version: second.version(),
                data: second
                    .updates_since(&TextDocument::new().version())
                    .unwrap(),
            }))
            .unwrap()
            .unwrap();
        session.local_in(CHAPTER, &insert(8, 8, "s"), &[]).unwrap();

        assert_eq!(arrived.document, CHAPTER);
        assert_eq!(applied("", &arrived.changes), "On paper");
        assert_eq!(session.document().map(|shown| shown.id), Some(MAIN));
        let data = updates(&sent(&mut receiver));
        second.merge(&data[0]).unwrap();
        assert_eq!(second.text(), "On papers");
    }

    #[test]
    fn a_new_connection_subscribes_each_document_again() {
        let server = server_text("Proof");
        let (mut session, mut receiver) = live(&server);
        session.add_document(chapter());
        session.event(Event::Disconnected).unwrap();
        sent(&mut receiver);

        session.event(Event::Connected(8)).unwrap();

        assert_eq!(sent(&mut receiver).len(), 2);
    }

    #[test]
    fn a_page_of_the_wiki_stays_when_the_project_closes() {
        let server = server_text("Proof");
        let (mut session, mut receiver) = live(&server);
        let page = Uuid::from_u128(50);
        session.add_page(page);
        assert!(session.is_complete(), "a page is not a file of the project");
        assert!(session.text(page).is_none());

        session.close_documents();
        session.event(Event::Disconnected).unwrap();
        let change = insert(0, 0, "Use the serial comma.");
        session.local_in(page, &change, &[]).unwrap();
        sent(&mut receiver);
        session.event(Event::Connected(8)).unwrap();
        session
            .event(Event::Received(ServerMessage::Subscribed {
                document: page,
                version: TextDocument::new().version(),
                data: Vec::new(),
            }))
            .unwrap();

        assert_eq!(session.text(page).unwrap().0, "Use the serial comma.");
        let sent = sent(&mut receiver);
        assert_eq!(updates(&sent).len(), 1, "{sent:?}");
    }

    #[test]
    fn a_person_who_goes_to_a_different_document_leaves_the_first_one() {
        let server = server_text("Proof");
        let (mut session, mut receiver) = live(&server);
        session.add_document(chapter());
        session.show_presence(
            MAIN,
            &[(Position::new(1), Position::new(1))],
            Position::new(0),
            None,
        );
        sent(&mut receiver);

        session.show_document(Some(CHAPTER));

        assert_eq!(presences(&sent(&mut receiver)), [Presence::default()]);
        session.show_document(Some(MAIN));
        session
            .event(Event::Received(bob_at(&server, 1, 0)))
            .unwrap();
        assert_eq!(session.people(MAIN).len(), 1);
        session
            .event(Event::Received(ServerMessage::Presence {
                document: MAIN,
                peer: Peer {
                    connection: 9,
                    user: Uuid::from_u128(2),
                    name: "Bob".to_owned(),
                },
                presence: Box::new(Presence::default()),
            }))
            .unwrap();
        assert_eq!(session.people(MAIN), []);
    }

    #[test]
    fn a_removed_document_takes_no_more_text() {
        let server = server_text("Proof");
        let (mut session, _receiver) = live(&server);

        session.remove_document(MAIN);

        assert_eq!(session.document(), None);
        assert!(subscribed(&mut session, &server).is_none());
    }

    #[test]
    fn an_anchor_needs_a_live_document_and_a_long_quote_is_cut() {
        let (session, _receiver) = session();
        assert_eq!(
            session.anchor(Position::new(0)..Position::new(1), "x"),
            None
        );

        let server = server_text(&"word ".repeat(1000));
        let (session, _receiver) = live(&server);
        let quote = "word ".repeat(1000);
        let anchor = session
            .anchor(Position::new(0)..Position::new(5000), &quote)
            .unwrap();
        assert_eq!(anchor.quote.chars().count(), 2000);
    }

    #[test]
    fn the_chat_keeps_each_message_one_time() {
        let (mut session, _receiver) = session();
        session.join_chat(PRESS, "Field Press".to_owned());
        session.event(Event::Connected(7)).unwrap();

        session
            .event(Event::Received(ServerMessage::Joined {
                unread: 0,
                organization: PRESS,
                channel: GENERAL,
                messages: vec![chat_message(1, "Ready?")],
            }))
            .unwrap();
        for message in [chat_message(1, "Ready?"), chat_message(2, "Yes.")] {
            session
                .event(Event::Received(ServerMessage::Said {
                    message: Box::new(message),
                }))
                .unwrap();
        }

        let chat = session.chat().unwrap();
        let texts: Vec<&str> = chat
            .messages()
            .iter()
            .map(|message| message.text.as_str())
            .collect();
        assert_eq!(texts, ["Ready?", "Yes."]);
        assert_eq!(chat.name(), "Field Press");
    }

    #[test]
    fn the_channels_are_joined_and_a_message_elsewhere_counts_as_unread() {
        let (mut session, mut receiver) = session();
        session.join_chat(PRESS, "Field Press".to_owned());
        session.event(Event::Connected(7)).unwrap();
        session
            .event(Event::Received(ServerMessage::Joined {
                unread: 0,
                organization: PRESS,
                channel: GENERAL,
                messages: Vec::new(),
            }))
            .unwrap();
        sent(&mut receiver);

        session.set_channels(
            PRESS,
            vec![channel(GENERAL, "general"), channel(PROOFS, "proofs")],
        );

        assert_eq!(
            sent(&mut receiver),
            [ClientMessage::Join {
                organization: PRESS,
                channel: Some(PROOFS),
            }]
        );
        let message = ChatMessage {
            channel: PROOFS,
            ..chat_message(5, "Proofs are here.")
        };
        session
            .event(Event::Received(ServerMessage::Said {
                message: Box::new(message),
            }))
            .unwrap();
        let chat = session.chat().unwrap();
        assert_eq!(chat.selected(), Some(GENERAL));
        assert_eq!(chat.unread(PROOFS), 1);
        assert_eq!(chat.messages(), []);

        session.select_channel(PROOFS);
        assert_eq!(session.chat_target(), Some((PROOFS, None)));

        let chat = session.chat().unwrap();
        assert_eq!(chat.unread(PROOFS), 0);
        assert_eq!(chat.messages()[0].text, "Proofs are here.");
    }

    #[test]
    fn a_new_channel_is_joined_selected_and_joined_again_after_a_new_connection() {
        let (mut session, mut receiver) = session();
        session.join_chat(PRESS, "Field Press".to_owned());
        session.event(Event::Connected(7)).unwrap();
        sent(&mut receiver);

        session.add_channel(channel(PROOFS, "proofs"), true);
        assert_eq!(session.chat().unwrap().selected(), Some(PROOFS));
        assert_eq!(
            sent(&mut receiver),
            [ClientMessage::Join {
                organization: PRESS,
                channel: Some(PROOFS),
            }]
        );
        session.event(Event::Disconnected).unwrap();
        session.event(Event::Connected(8)).unwrap();

        assert!(sent(&mut receiver).contains(&ClientMessage::Join {
            organization: PRESS,
            channel: Some(PROOFS),
        }));
    }

    #[test]
    fn a_message_of_an_older_server_goes_to_the_general_channel() {
        let (mut session, _receiver) = session();
        session.join_chat(PRESS, "Field Press".to_owned());
        session.event(Event::Connected(7)).unwrap();
        let older = ChatMessage {
            channel: Uuid::nil(),
            ..chat_message(1, "Old.")
        };

        session
            .event(Event::Received(ServerMessage::Joined {
                unread: 0,
                organization: PRESS,
                channel: Uuid::nil(),
                messages: vec![older.clone()],
            }))
            .unwrap();
        session
            .event(Event::Received(ServerMessage::Said {
                message: Box::new(ChatMessage {
                    id: Uuid::from_u128(2),
                    ..older
                }),
            }))
            .unwrap();

        assert_eq!(session.chat().unwrap().messages().len(), 2);
    }

    #[test]
    fn a_conversation_from_another_person_is_joined_but_not_selected() {
        let (mut session, mut receiver) = session();
        session.join_chat(PRESS, "Field Press".to_owned());
        session.event(Event::Connected(7)).unwrap();
        session
            .event(Event::Received(ServerMessage::Joined {
                unread: 0,
                organization: PRESS,
                channel: GENERAL,
                messages: Vec::new(),
            }))
            .unwrap();
        sent(&mut receiver);
        let direct = Channel {
            direct: true,
            ..channel(PROOFS, "Bob")
        };

        session
            .event(Event::Received(ServerMessage::ChannelAdded {
                channel: Box::new(direct),
            }))
            .unwrap();

        let chat = session.chat().unwrap();
        assert_eq!(chat.selected(), Some(GENERAL));
        assert!(
            chat.channels()
                .iter()
                .any(|known| known.direct && known.name == "Bob")
        );
        assert_eq!(
            sent(&mut receiver),
            [ClientMessage::Join {
                organization: PRESS,
                channel: Some(PROOFS),
            }]
        );
    }

    #[test]
    fn a_removed_channel_goes_from_the_list_and_general_shows() {
        let (mut session, _receiver) = session();
        session
            .event(Event::Received(ServerMessage::Welcome {
                user: Uuid::from_u128(1),
                connection: 4,
            }))
            .unwrap();
        session.join_chat(PRESS, "Field Press".to_owned());
        session.set_channels(
            PRESS,
            vec![channel(GENERAL, "general"), channel(CONTRACTS, "contracts")],
        );
        joined(&mut session, CONTRACTS, 3);
        session.select_channel(CONTRACTS);

        session
            .event(Event::Received(ServerMessage::ChannelRemoved {
                organization: PRESS,
                channel: CONTRACTS,
            }))
            .unwrap();

        let chat = session.chat().unwrap();
        assert_eq!(chat.me(), Some(Uuid::from_u128(1)));
        assert_eq!(chat.selected(), Some(GENERAL));
        assert_eq!(chat.channels(), [channel(GENERAL, "general")]);
        assert_eq!(chat.total_unread(), 0);
    }

    #[test]
    fn the_chat_target_is_the_shown_channel_or_the_open_thread() {
        let (mut session, _receiver) = session();
        session.join_chat(PRESS, "Field Press".to_owned());
        assert_eq!(session.chat_target(), None);
        session.set_channels(
            PRESS,
            vec![channel(GENERAL, "general"), channel(PROOFS, "proofs")],
        );
        joined(&mut session, GENERAL, 0);
        assert_eq!(session.chat_target(), Some((GENERAL, None)));

        session.select_channel(PROOFS);
        assert_eq!(session.chat_target(), Some((PROOFS, None)));
        session.select_channel(GENERAL);
        session.open_thread(Uuid::from_u128(1));

        assert_eq!(
            session.chat_target(),
            Some((GENERAL, Some(Uuid::from_u128(1))))
        );
    }

    #[test]
    fn a_removed_member_goes_from_the_members_of_the_channel() {
        let (mut session, _receiver) = session();
        session.join_chat(PRESS, "Field Press".to_owned());
        let member = |id: u128, name: &str| presswork_api::Member {
            id: Uuid::from_u128(id),
            name: name.to_owned(),
        };
        let contracts = Channel {
            private: true,
            members: vec![member(1, "Ann"), member(2, "Bob")],
            ..channel(CONTRACTS, "contracts")
        };
        session.set_channels(PRESS, vec![contracts.clone()]);

        session.member_removed(CONTRACTS, Uuid::from_u128(2));

        assert_eq!(
            session.chat().unwrap().channels(),
            [Channel {
                members: vec![member(1, "Ann")],
                ..contracts
            }]
        );
    }

    #[test]
    fn a_known_channel_that_comes_again_takes_its_new_members() {
        let (mut session, _receiver) = session();
        session.join_chat(PRESS, "Field Press".to_owned());
        session.set_channels(PRESS, vec![channel(CONTRACTS, "contracts")]);
        let grown = Channel {
            private: true,
            members: vec![presswork_api::Member {
                id: Uuid::from_u128(2),
                name: "Bob".to_owned(),
            }],
            ..channel(CONTRACTS, "contracts")
        };

        session.add_channel(grown.clone(), false);

        assert_eq!(session.chat().unwrap().channels(), [grown]);
    }
}
