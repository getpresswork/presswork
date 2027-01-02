use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::{Channel, Notification, Ticket, Work};

pub const PROTOCOL: u32 = 17;
const OLDEST_PROTOCOL: u32 = 2;
/// The desktop application uses all messages of the client up to this version.
const OLDEST_SERVER_PROTOCOL: u32 = 9;
const PRESENCE_PROTOCOL: u32 = 3;
pub const INBOX_PROTOCOL: u32 = 4;
const CHANNEL_PROTOCOL: u32 = 5;
const REPLY_PROTOCOL: u32 = 6;
pub const TASK_PROTOCOL: u32 = 7;
pub const PROOF_PROTOCOL: u32 = 8;
pub const FILES_PROTOCOL: u32 = 9;
pub const PROOF_LIST_PROTOCOL: u32 = 10;
pub const ANNOTATION_PROTOCOL: u32 = 11;
pub const PACKAGE_PROTOCOL: u32 = 12;
pub const PERMISSION_PROTOCOL: u32 = 13;
pub const PROJECT_PROTOCOL: u32 = 14;
pub const ACCESS_PROTOCOL: u32 = 15;
pub const WIKI_PROTOCOL: u32 = 16;
pub const TEXT_FIX_PROTOCOL: u32 = 17;

/// Each side sends a ping after this time, because a lost network gives no sign of its own.
pub const PING_INTERVAL: Duration = Duration::from_secs(20);
/// A connection is lost if the other side sends nothing for this time.
pub const SILENCE_LIMIT: Duration = Duration::from_secs(60);

pub const UNSUPPORTED_PROTOCOL: &str = "unsupported_protocol";
pub const OUTDATED_CLIENT: &str = "outdated_client";

#[must_use]
pub fn supported(protocol: u32) -> bool {
    (OLDEST_PROTOCOL..=PROTOCOL).contains(&protocol)
}

/// The code of the refusal of a protocol that the server does not support.
#[must_use]
pub fn refusal(protocol: u32) -> &'static str {
    if protocol < OLDEST_PROTOCOL {
        OUTDATED_CLIENT
    } else {
        UNSUPPORTED_PROTOCOL
    }
}

/// The versions that a client can use with a server, with the newest version first.
pub fn client_protocols() -> impl Iterator<Item = u32> {
    (OLDEST_SERVER_PROTOCOL..=PROTOCOL).rev()
}

#[must_use]
pub fn presence_protocol(protocol: u32) -> bool {
    protocol >= PRESENCE_PROTOCOL
}

#[must_use]
pub fn inbox_protocol(protocol: u32) -> bool {
    protocol >= INBOX_PROTOCOL
}

#[must_use]
pub fn channel_protocol(protocol: u32) -> bool {
    protocol >= CHANNEL_PROTOCOL
}

#[must_use]
pub fn reply_protocol(protocol: u32) -> bool {
    protocol >= REPLY_PROTOCOL
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Selection {
    #[serde(with = "serde_bytes")]
    pub anchor: Vec<u8>,
    #[serde(with = "serde_bytes")]
    pub head: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Presence {
    pub selections: Vec<Selection>,
    #[serde(default, with = "serde_bytes")]
    pub view: Option<Vec<u8>>,
    #[serde(default)]
    pub following: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Peer {
    pub connection: u64,
    pub user: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ChatMessage {
    pub id: Uuid,
    pub organization: Uuid,
    pub author: Uuid,
    pub author_name: String,
    pub text: String,
    #[schema(value_type = String, format = DateTime)]
    pub sent_at: Timestamp,
    #[serde(default)]
    pub channel: Uuid,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<Uuid>,
    #[serde(default)]
    pub replies: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<ChatFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, utoipa::ToSchema)]
pub struct ChatFile {
    pub id: Uuid,
    pub name: String,
    pub media_type: String,
    pub size: u64,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientMessage {
    Hello {
        protocol: u32,
        token: String,
    },
    Subscribe {
        document: Uuid,
        #[serde(with = "serde_bytes")]
        version: Vec<u8>,
    },
    Updates {
        document: Uuid,
        id: u64,
        #[serde(with = "serde_bytes")]
        data: Vec<u8>,
    },
    Join {
        organization: Uuid,
        #[serde(default)]
        channel: Option<Uuid>,
    },
    Say {
        organization: Uuid,
        #[serde(default)]
        channel: Option<Uuid>,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reply_to: Option<Uuid>,
    },
    Presence {
        document: Uuid,
        presence: Presence,
    },
    Thread {
        organization: Uuid,
        message: Uuid,
    },
    Read {
        organization: Uuid,
        channel: Uuid,
    },
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerMessage {
    Welcome {
        user: Uuid,
        #[serde(default)]
        connection: u64,
    },
    Subscribed {
        document: Uuid,
        #[serde(with = "serde_bytes")]
        version: Vec<u8>,
        #[serde(with = "serde_bytes")]
        data: Vec<u8>,
    },
    Updates {
        document: Uuid,
        #[serde(with = "serde_bytes")]
        data: Vec<u8>,
    },
    Ack {
        document: Uuid,
        id: u64,
    },
    Error {
        code: String,
        message: String,
    },
    Joined {
        organization: Uuid,
        #[serde(default)]
        channel: Uuid,
        messages: Vec<ChatMessage>,
        #[serde(default)]
        unread: u32,
    },
    Said {
        message: Box<ChatMessage>,
    },
    Thread {
        message: Uuid,
        replies: Vec<ChatMessage>,
    },
    WorkChanged {
        work: Box<Work>,
    },
    Presence {
        document: Uuid,
        peer: Peer,
        presence: Box<Presence>,
    },
    Left {
        document: Uuid,
        connection: u64,
    },
    TicketChanged {
        ticket: Box<Ticket>,
    },
    Notified {
        notification: Box<Notification>,
    },
    ChannelAdded {
        channel: Box<Channel>,
    },
    ChannelRemoved {
        organization: Uuid,
        channel: Uuid,
    },
    FilesChanged {
        project: Uuid,
    },
    ProofChanged {
        project: Uuid,
        proof: Uuid,
    },
    AnnotationsChanged {
        edition: Uuid,
    },
    PackagesChanged {
        organization: Uuid,
    },
    /// The list of the projects of an organization is different.
    ProjectsChanged {
        organization: Uuid,
    },
    /// The role of the person, or the projects that the person sees, changed.
    AccessChanged {
        organization: Uuid,
    },
    /// The wiki of an organization has different pages, titles, or places.
    WikiChanged {
        organization: Uuid,
    },
    /// The recognized text of an edition has different corrections.
    TextFixesChanged {
        edition: Uuid,
    },
}

pub type EncodeError = rmp_serde::encode::Error;
pub type DecodeError = rmp_serde::decode::Error;

pub fn encode<T: Serialize>(message: &T) -> Result<Vec<u8>, EncodeError> {
    rmp_serde::to_vec_named(message)
}

pub fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, DecodeError> {
    rmp_serde::from_slice(bytes)
}

struct Bytes(usize);

impl fmt::Debug for Bytes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} bytes", self.0)
    }
}

impl fmt::Debug for ClientMessage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Hello { protocol, .. } => formatter
                .debug_struct("Hello")
                .field("protocol", protocol)
                .field("token", &"[removed]")
                .finish(),
            Self::Subscribe { document, version } => formatter
                .debug_struct("Subscribe")
                .field("document", document)
                .field("version", &Bytes(version.len()))
                .finish(),
            Self::Updates { document, id, data } => formatter
                .debug_struct("Updates")
                .field("document", document)
                .field("id", id)
                .field("data", &Bytes(data.len()))
                .finish(),
            Self::Join { organization, .. } => formatter
                .debug_struct("Join")
                .field("organization", organization)
                .finish(),
            Self::Say {
                organization,
                text,
                reply_to,
                ..
            } => {
                let mut say = formatter.debug_struct("Say");
                say.field("organization", organization)
                    .field("text", &Characters(text.chars().count()));
                if let Some(reply_to) = reply_to {
                    say.field("reply_to", reply_to);
                }
                say.finish()
            }
            Self::Thread {
                organization,
                message,
            } => formatter
                .debug_struct("Thread")
                .field("organization", organization)
                .field("message", message)
                .finish(),
            Self::Read {
                organization,
                channel,
            } => formatter
                .debug_struct("Read")
                .field("organization", organization)
                .field("channel", channel)
                .finish(),
            Self::Presence { document, presence } => formatter
                .debug_struct("Presence")
                .field("document", document)
                .field("selections", &presence.selections.len())
                .finish(),
        }
    }
}

struct Characters(usize);

impl fmt::Debug for Characters {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} characters", self.0)
    }
}

fn one_id(formatter: &mut fmt::Formatter<'_>, message: &str, name: &str, id: &Uuid) -> fmt::Result {
    formatter.debug_struct(message).field(name, id).finish()
}

fn edited(formatter: &mut fmt::Formatter<'_>, name: &str, edition: &Uuid) -> fmt::Result {
    one_id(formatter, name, "edition", edition)
}

fn changed(formatter: &mut fmt::Formatter<'_>, message: &str, organization: &Uuid) -> fmt::Result {
    one_id(formatter, message, "organization", organization)
}

impl fmt::Debug for ServerMessage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Welcome { user, connection } => formatter
                .debug_struct("Welcome")
                .field("user", user)
                .field("connection", connection)
                .finish(),
            Self::Subscribed {
                document,
                version,
                data,
            } => formatter
                .debug_struct("Subscribed")
                .field("document", document)
                .field("version", &Bytes(version.len()))
                .field("data", &Bytes(data.len()))
                .finish(),
            Self::Updates { document, data } => formatter
                .debug_struct("Updates")
                .field("document", document)
                .field("data", &Bytes(data.len()))
                .finish(),
            Self::Ack { document, id } => formatter
                .debug_struct("Ack")
                .field("document", document)
                .field("id", id)
                .finish(),
            Self::Error { code, message } => formatter
                .debug_struct("Error")
                .field("code", code)
                .field("message", message)
                .finish(),
            Self::Joined {
                organization,
                messages,
                unread,
                ..
            } => formatter
                .debug_struct("Joined")
                .field("organization", organization)
                .field("messages", &messages.len())
                .field("unread", unread)
                .finish(),
            Self::Said { message } => one_id(formatter, "Said", "message", &message.id),
            Self::Thread { message, replies } => formatter
                .debug_struct("Thread")
                .field("message", message)
                .field("replies", &replies.len())
                .finish(),
            Self::WorkChanged { work } => one_id(formatter, "WorkChanged", "work", &work.id),
            Self::Presence {
                document,
                peer,
                presence,
            } => formatter
                .debug_struct("Presence")
                .field("document", document)
                .field("connection", &peer.connection)
                .field("selections", &presence.selections.len())
                .finish(),
            Self::Left {
                document,
                connection,
            } => formatter
                .debug_struct("Left")
                .field("document", document)
                .field("connection", connection)
                .finish(),
            Self::TicketChanged { ticket } => {
                one_id(formatter, "TicketChanged", "ticket", &ticket.id)
            }
            Self::Notified { notification } => {
                one_id(formatter, "Notified", "notification", &notification.id)
            }
            Self::ChannelAdded { channel } => {
                one_id(formatter, "ChannelAdded", "channel", &channel.id)
            }
            Self::ChannelRemoved {
                organization,
                channel,
            } => formatter
                .debug_struct("ChannelRemoved")
                .field("organization", organization)
                .field("channel", channel)
                .finish(),
            Self::ProofChanged { project, proof } => formatter
                .debug_struct("ProofChanged")
                .field("project", project)
                .field("proof", proof)
                .finish(),
            Self::FilesChanged { project } => one_id(formatter, "FilesChanged", "project", project),
            Self::AnnotationsChanged { edition: id } => edited(formatter, "AnnotationsChanged", id),
            Self::PackagesChanged { organization: id } => changed(formatter, "PackagesChanged", id),
            Self::ProjectsChanged { organization: id } => changed(formatter, "ProjectsChanged", id),
            Self::AccessChanged { organization: id } => changed(formatter, "AccessChanged", id),
            Self::WikiChanged { organization: id } => changed(formatter, "WikiChanged", id),
            Self::TextFixesChanged { edition: id } => edited(formatter, "TextFixesChanged", id),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde::Serialize;
    use uuid::Uuid;

    use super::*;

    fn document() -> Uuid {
        Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0001)
    }

    fn chat_message() -> ChatMessage {
        ChatMessage {
            id: Uuid::from_u128(9),
            organization: document(),
            author: Uuid::from_u128(1),
            author_name: "Ann".to_owned(),
            text: "The proofs are ready.".to_owned(),
            sent_at: "2026-11-16T09:30:00Z".parse().unwrap(),
            channel: Uuid::from_u128(12),
            reply_to: None,
            replies: 1,
            file: None,
        }
    }

    fn file_message() -> ChatMessage {
        ChatMessage {
            id: Uuid::from_u128(11),
            text: "proofs.pdf".to_owned(),
            replies: 0,
            file: Some(ChatFile {
                id: Uuid::from_u128(13),
                name: "proofs.pdf".to_owned(),
                media_type: "application/pdf".to_owned(),
                size: 12_470,
            }),
            ..chat_message()
        }
    }

    fn reply() -> ChatMessage {
        ChatMessage {
            id: Uuid::from_u128(10),
            text: "Page 4 has a widow.".to_owned(),
            reply_to: Some(Uuid::from_u128(9)),
            replies: 0,
            ..chat_message()
        }
    }

    #[test]
    fn a_chat_message_of_an_older_server_has_no_replies() {
        #[derive(Serialize)]
        struct Older {
            id: Uuid,
            organization: Uuid,
            author: Uuid,
            author_name: String,
            text: String,
            sent_at: jiff::Timestamp,
            channel: Uuid,
        }
        let message = chat_message();
        let bytes = rmp_serde::to_vec_named(&Older {
            id: message.id,
            organization: message.organization,
            author: message.author,
            author_name: message.author_name.clone(),
            text: message.text.clone(),
            sent_at: message.sent_at,
            channel: message.channel,
        })
        .unwrap();

        let decoded: ChatMessage = decode(&bytes).unwrap();

        assert_eq!(decoded.reply_to, None);
        assert_eq!(decoded.replies, 0);
        assert_eq!(decoded.file, None);
    }

    fn presence() -> Presence {
        Presence {
            selections: vec![Selection {
                anchor: vec![1, 2],
                head: vec![3, 4, 5],
            }],
            view: Some(vec![6]),
            following: Some(4),
        }
    }

    fn peer() -> Peer {
        Peer {
            connection: 4,
            user: Uuid::from_u128(1),
            name: "Ann".to_owned(),
        }
    }

    #[test]
    fn presence_messages_survive_a_round_trip() {
        let client = ClientMessage::Presence {
            document: document(),
            presence: presence(),
        };
        let server = [
            ServerMessage::Presence {
                document: document(),
                peer: peer(),
                presence: Box::new(presence()),
            },
            ServerMessage::Left {
                document: document(),
                connection: 4,
            },
            ServerMessage::Welcome {
                user: document(),
                connection: 4,
            },
            ServerMessage::TicketChanged {
                ticket: Box::new(crate::Ticket {
                    id: Uuid::from_u128(5),
                    document_id: document(),
                    anchor: crate::Anchor {
                        start: vec![1],
                        end: vec![2],
                        quote: "four".to_owned(),
                    },
                    state: crate::TicketState::Open,
                    created_by: None,
                    created_at: jiff::Timestamp::UNIX_EPOCH,
                    updated_at: jiff::Timestamp::UNIX_EPOCH,
                    comments: Vec::new(),
                    assignee: None,
                    number: 5,
                }),
            },
            ServerMessage::Notified {
                notification: Box::new(crate::Notification {
                    id: Uuid::from_u128(6),
                    kind: crate::NotificationKind::Assigned,
                    ticket_id: Uuid::from_u128(5),
                    document_id: document(),
                    project_id: Uuid::from_u128(7),
                    path: "main.typ".to_owned(),
                    quote: "four".to_owned(),
                    actor_id: None,
                    actor_name: String::new(),
                    excerpt: String::new(),
                    created_at: jiff::Timestamp::UNIX_EPOCH,
                    read: false,
                    chat: None,
                    task: None,
                    proof: None,
                    annotation: None,
                    permission: None,
                }),
            },
        ];

        assert_eq!(
            decode::<ClientMessage>(&encode(&client).unwrap()).unwrap(),
            client
        );
        for message in server {
            assert_eq!(
                decode::<ServerMessage>(&encode(&message).unwrap()).unwrap(),
                message
            );
        }
    }

    #[test]
    fn the_debug_text_of_presence_gives_counts() {
        let client = ClientMessage::Presence {
            document: document(),
            presence: presence(),
        };
        let server = ServerMessage::Presence {
            document: document(),
            peer: peer(),
            presence: Box::new(presence()),
        };

        assert_eq!(
            format!("{client:?}"),
            format!("Presence {{ document: {}, selections: 1 }}", document())
        );
        assert_eq!(
            format!("{server:?}"),
            format!(
                "Presence {{ document: {}, connection: 4, selections: 1 }}",
                document()
            )
        );
    }

    #[test]
    fn a_welcome_of_protocol_2_has_no_connection() {
        #[derive(Serialize)]
        #[serde(rename_all = "snake_case")]
        enum Older {
            Welcome { user: Uuid },
        }
        let bytes = rmp_serde::to_vec_named(&Older::Welcome { user: document() }).unwrap();

        assert_eq!(
            decode::<ServerMessage>(&bytes).unwrap(),
            ServerMessage::Welcome {
                user: document(),
                connection: 0
            }
        );
    }

    #[test]
    fn the_server_accepts_the_protocols_from_2() {
        assert_eq!(PROTOCOL, 17);
        assert!(supported(2));
        assert!(supported(3));
        assert!(supported(4));
        assert!(supported(5));
        assert!(supported(6));
        assert!(!supported(1));
        assert!(supported(7));
        assert!(supported(8));
        assert!(supported(9));
        assert!(supported(10));
        assert!(supported(11));
        assert!(supported(12));
        assert!(supported(13));
        assert!(supported(14));
        assert!(supported(15));
        assert!(supported(16));
        assert!(supported(17));
        assert!(!supported(18));
        assert!(!reply_protocol(5));
        assert!(reply_protocol(6));
        assert!(!presence_protocol(2));
        assert!(presence_protocol(3));
        assert!(!inbox_protocol(3));
        assert!(inbox_protocol(4));
        assert!(!channel_protocol(4));
        assert!(channel_protocol(5));
    }

    #[test]
    fn a_refusal_tells_which_side_is_too_old() {
        assert_eq!(refusal(1), OUTDATED_CLIENT);
        assert_eq!(refusal(PROTOCOL + 1), UNSUPPORTED_PROTOCOL);
    }

    #[test]
    fn a_client_starts_with_its_newest_version() {
        assert_eq!(
            client_protocols().collect::<Vec<_>>(),
            [17, 16, 15, 14, 13, 12, 11, 10, 9]
        );
    }

    fn client_messages() -> [ClientMessage; 8] {
        [
            ClientMessage::Hello {
                protocol: PROTOCOL,
                token: "pws_secret".to_owned(),
            },
            ClientMessage::Subscribe {
                document: document(),
                version: vec![1, 2, 3],
            },
            ClientMessage::Updates {
                document: document(),
                id: 7,
                data: vec![200; 40],
            },
            ClientMessage::Join {
                organization: document(),
                channel: None,
            },
            ClientMessage::Say {
                organization: document(),
                channel: Some(Uuid::from_u128(12)),
                text: "The proofs are ready.".to_owned(),
                reply_to: None,
            },
            ClientMessage::Say {
                organization: document(),
                channel: Some(Uuid::from_u128(12)),
                text: "Page 4 has a widow.".to_owned(),
                reply_to: Some(Uuid::from_u128(9)),
            },
            ClientMessage::Thread {
                organization: document(),
                message: Uuid::from_u128(9),
            },
            ClientMessage::Read {
                organization: document(),
                channel: Uuid::from_u128(12),
            },
        ]
    }

    fn server_messages() -> [ServerMessage; 15] {
        [
            ServerMessage::Welcome {
                user: document(),
                connection: 4,
            },
            ServerMessage::Subscribed {
                document: document(),
                version: vec![9],
                data: vec![1, 2],
            },
            ServerMessage::Updates {
                document: document(),
                data: vec![3, 4],
            },
            ServerMessage::Ack {
                document: document(),
                id: 7,
            },
            ServerMessage::Error {
                code: "forbidden".to_owned(),
                message: "You do not have the permission for this function.".to_owned(),
            },
            ServerMessage::Joined {
                organization: document(),
                channel: Uuid::from_u128(12),
                messages: vec![chat_message()],
                unread: 3,
            },
            ServerMessage::Said {
                message: Box::new(file_message()),
            },
            ServerMessage::Thread {
                message: Uuid::from_u128(9),
                replies: vec![reply()],
            },
            ServerMessage::ChannelRemoved {
                organization: document(),
                channel: Uuid::from_u128(12),
            },
            ServerMessage::FilesChanged {
                project: Uuid::from_u128(13),
            },
            ServerMessage::ProofChanged {
                project: Uuid::from_u128(13),
                proof: Uuid::from_u128(14),
            },
            ServerMessage::AnnotationsChanged {
                edition: Uuid::from_u128(15),
            },
            ServerMessage::PackagesChanged {
                organization: Uuid::from_u128(16),
            },
            ServerMessage::ProjectsChanged {
                organization: Uuid::from_u128(17),
            },
            ServerMessage::WorkChanged {
                work: Box::new(crate::Work {
                    id: Uuid::from_u128(10),
                    organization_id: document(),
                    key: "field-notes".to_owned(),
                    title: "Field Notes".to_owned(),
                    creators: vec!["Gutenberg, Johannes".to_owned()],
                    entry: String::new(),
                    editions: vec![crate::Edition {
                        id: Uuid::from_u128(11),
                        year: Some(1455),
                        publisher: String::new(),
                        language: String::new(),
                        translators: Vec::new(),
                        standard: true,
                        corrections: Vec::new(),
                        file: Some(crate::LibraryFile {
                            size: 12_470,
                            pages: 2,
                            pages_with_text: 0,
                            state: crate::FileState::Failed,
                            problem: Some("Presswork cannot read the text of the file.".to_owned()),
                        }),
                    }],
                }),
            },
        ]
    }

    #[test]
    fn client_messages_survive_a_round_trip() {
        for message in client_messages() {
            let bytes = encode(&message).unwrap();

            assert_eq!(decode::<ClientMessage>(&bytes).unwrap(), message);
        }
    }

    #[test]
    fn server_messages_survive_a_round_trip() {
        for message in server_messages() {
            let bytes = encode(&message).unwrap();

            assert_eq!(decode::<ServerMessage>(&bytes).unwrap(), message);
        }
    }

    #[test]
    fn the_debug_text_gives_sizes_instead_of_the_content() {
        let texts: Vec<String> = client_messages()
            .iter()
            .map(|message| format!("{message:?}"))
            .chain(
                server_messages()
                    .iter()
                    .map(|message| format!("{message:?}")),
            )
            .collect();

        assert_eq!(
            texts[1..],
            [
                format!("Subscribe {{ document: {}, version: 3 bytes }}", document()),
                format!("Updates {{ document: {}, id: 7, data: 40 bytes }}", document()),
                format!("Join {{ organization: {} }}", document()),
                format!("Say {{ organization: {}, text: 21 characters }}", document()),
                format!(
                    "Say {{ organization: {}, text: 19 characters, reply_to: {} }}",
                    document(),
                    Uuid::from_u128(9)
                ),
                format!(
                    "Thread {{ organization: {}, message: {} }}",
                    document(),
                    Uuid::from_u128(9)
                ),
                format!(
                    "Read {{ organization: {}, channel: {} }}",
                    document(),
                    Uuid::from_u128(12)
                ),
                format!("Welcome {{ user: {}, connection: 4 }}", document()),
                format!(
                    "Subscribed {{ document: {}, version: 1 bytes, data: 2 bytes }}",
                    document()
                ),
                format!("Updates {{ document: {}, data: 2 bytes }}", document()),
                format!("Ack {{ document: {}, id: 7 }}", document()),
                "Error { code: \"forbidden\", message: \"You do not have the permission for this function.\" }".to_owned(),
                format!(
                    "Joined {{ organization: {}, messages: 1, unread: 3 }}",
                    document()
                ),
                format!("Said {{ message: {} }}", Uuid::from_u128(11)),
                format!(
                    "Thread {{ message: {}, replies: 1 }}",
                    Uuid::from_u128(9)
                ),
                format!(
                    "ChannelRemoved {{ organization: {}, channel: {} }}",
                    document(),
                    Uuid::from_u128(12)
                ),
                format!("FilesChanged {{ project: {} }}", Uuid::from_u128(13)),
                format!(
                    "ProofChanged {{ project: {}, proof: {} }}",
                    Uuid::from_u128(13),
                    Uuid::from_u128(14)
                ),
                format!("AnnotationsChanged {{ edition: {} }}", Uuid::from_u128(15)),
                format!(
                    "PackagesChanged {{ organization: {} }}",
                    Uuid::from_u128(16)
                ),
                format!(
                    "ProjectsChanged {{ organization: {} }}",
                    Uuid::from_u128(17)
                ),
                format!("WorkChanged {{ work: {} }}", Uuid::from_u128(10)),
            ]
        );
    }

    #[test]
    fn a_change_of_the_wiki_names_the_organization() {
        let message = ServerMessage::WikiChanged {
            organization: document(),
        };

        let bytes = encode(&message).unwrap();

        assert_eq!(decode::<ServerMessage>(&bytes).unwrap(), message);
        assert_eq!(
            format!("{message:?}"),
            format!("WikiChanged {{ organization: {} }}", document())
        );
    }

    #[test]
    fn a_change_of_recognized_text_names_the_edition() {
        let message = ServerMessage::TextFixesChanged {
            edition: document(),
        };

        let bytes = encode(&message).unwrap();

        assert_eq!(decode::<ServerMessage>(&bytes).unwrap(), message);
        assert_eq!(
            format!("{message:?}"),
            format!("TextFixesChanged {{ edition: {} }}", document())
        );
    }

    #[test]
    fn updates_are_binary_values() {
        let message = ServerMessage::Updates {
            document: document(),
            data: vec![200; 100],
        };

        let bytes = encode(&message).unwrap();

        assert!(bytes.len() < 150, "{} bytes", bytes.len());
    }

    #[test]
    fn fields_have_their_names() {
        let bytes = encode(&ClientMessage::Hello {
            protocol: PROTOCOL,
            token: "pws_secret".to_owned(),
        })
        .unwrap();

        assert!(bytes.windows(5).any(|window| window == b"token"));
    }

    #[test]
    fn a_newer_peer_can_add_fields() {
        #[derive(Serialize)]
        #[serde(rename_all = "snake_case")]
        enum Newer {
            Hello {
                protocol: u32,
                token: String,
                client: String,
            },
        }
        let bytes = rmp_serde::to_vec_named(&Newer::Hello {
            protocol: PROTOCOL,
            token: "pws_secret".to_owned(),
            client: "Presswork 0.2".to_owned(),
        })
        .unwrap();

        assert_eq!(
            decode::<ClientMessage>(&bytes).unwrap(),
            ClientMessage::Hello {
                protocol: PROTOCOL,
                token: "pws_secret".to_owned(),
            }
        );
    }

    #[test]
    fn a_chat_message_of_an_older_peer_has_no_channel() {
        #[derive(Serialize)]
        #[serde(rename_all = "snake_case")]
        enum Older {
            Join { organization: Uuid },
        }
        let bytes = rmp_serde::to_vec_named(&Older::Join {
            organization: document(),
        })
        .unwrap();

        assert_eq!(
            decode::<ClientMessage>(&bytes).unwrap(),
            ClientMessage::Join {
                organization: document(),
                channel: None
            }
        );
    }

    #[test]
    fn the_debug_text_hides_the_token() {
        let hello = ClientMessage::Hello {
            protocol: PROTOCOL,
            token: "pws_secret".to_owned(),
        };

        let text = format!("{hello:?}");

        assert!(!text.contains("pws_secret"), "{text}");
        assert!(text.contains("[removed]"), "{text}");
    }

    #[test]
    fn bytes_that_are_not_a_message_give_an_error() {
        assert!(decode::<ClientMessage>(b"\x01\x02\x03").is_err());
    }
}
