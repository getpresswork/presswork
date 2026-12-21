use futures::channel::mpsc::UnboundedReceiver;
use presswork_api::live::{ClientMessage, Peer, Presence, Selection, ServerMessage};
use presswork_sync::TextDocument;
use presswork_text::{ChangeSet, Edit, Position, Suggestion};
use uuid::Uuid;

use crate::app::Message;
use crate::live_session::Event;

const CONNECTION: u64 = 9;
pub(crate) const COLLEAGUE: Uuid = Uuid::from_u128(12);
pub(crate) const COLLEAGUE_NAME: &str = "Bob";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Errand {
    StandAfter(&'static str),
    Type(char),
}

pub(crate) struct Colleague {
    document: Uuid,
    server: TextDocument,
    at: usize,
    outbox: UnboundedReceiver<ClientMessage>,
}

impl Colleague {
    pub(crate) fn new(
        document: Uuid,
        text: &str,
        suggestions: &[Suggestion],
        outbox: UnboundedReceiver<ClientMessage>,
    ) -> Self {
        let mut server = TextDocument::new();
        let start = ChangeSet::new(0, [Edit::insert(Position::new(0), text)]).unwrap();
        server.apply(&start, Some(suggestions)).unwrap();
        Self {
            document,
            server,
            at: 0,
            outbox,
        }
    }

    pub(crate) fn first_message(&self) -> Message {
        received(ServerMessage::Subscribed {
            document: self.document,
            version: self.server.version(),
            data: self
                .server
                .updates_since(&TextDocument::new().version())
                .unwrap(),
        })
    }

    pub(crate) fn run(&mut self, errand: &Errand) -> Vec<Message> {
        self.hear();
        match errand {
            Errand::StandAfter(words) => {
                self.at = self.server.text().find(words).unwrap() + words.len();
                vec![self.presence()]
            }
            Errand::Type(character) => vec![self.insert(*character), self.presence()],
        }
    }

    fn hear(&mut self) {
        while let Ok(message) = self.outbox.try_recv() {
            if let ClientMessage::Updates { data, .. } = message {
                let place = self.server.cursor(Position::new(self.at)).unwrap();
                self.server.import(&data).unwrap();
                self.at = self.server.position(&place).unwrap().offset();
            }
        }
    }

    fn insert(&mut self, character: char) -> Message {
        let length = self.server.text().len();
        let edit = Edit::insert(Position::new(self.at), character.to_string());
        let changes = ChangeSet::new(length, [edit]).unwrap();
        let data = self.server.apply(&changes, None).unwrap();
        self.at += character.len_utf8();
        received(ServerMessage::Updates {
            document: self.document,
            data,
        })
    }

    fn presence(&self) -> Message {
        let cursor = self.server.cursor(Position::new(self.at)).unwrap();
        received(ServerMessage::Presence {
            document: self.document,
            peer: Peer {
                connection: CONNECTION,
                user: COLLEAGUE,
                name: COLLEAGUE_NAME.to_owned(),
            },
            presence: Box::new(Presence {
                selections: vec![Selection {
                    anchor: cursor.clone(),
                    head: cursor,
                }],
                view: None,
                following: None,
            }),
        })
    }
}

fn received(message: ServerMessage) -> Message {
    Message::Live(Event::Received(message))
}

#[cfg(test)]
mod tests {
    use futures::channel::mpsc::unbounded;

    use super::*;

    const TEXT: &str = "One sheet.\nTwo sheets.\n";

    #[test]
    fn a_colleague_types_after_the_words_where_they_stand() {
        let (_sender, outbox) = unbounded();
        let mut colleague = Colleague::new(Uuid::from_u128(4), TEXT, &[], outbox);

        colleague.run(&Errand::StandAfter("Two"));
        for character in " or".chars() {
            colleague.run(&Errand::Type(character));
        }

        assert_eq!(colleague.server.text(), "One sheet.\nTwo or sheets.\n");
    }

    #[test]
    fn a_colleague_keeps_their_place_when_the_user_types_before_it() {
        let (sender, outbox) = unbounded();
        let mut colleague = Colleague::new(Uuid::from_u128(4), TEXT, &[], outbox);
        colleague.run(&Errand::StandAfter("Two"));
        let mut user = TextDocument::new();
        let start = colleague.server.updates_since(&user.version()).unwrap();
        user.import(&start).unwrap();
        let change = ChangeSet::new(TEXT.len(), [Edit::insert(Position::new(0), "No. ")]).unwrap();
        let data = user.apply(&change, None).unwrap();

        sender
            .unbounded_send(ClientMessage::Updates {
                document: Uuid::from_u128(4),
                id: 1,
                data,
            })
            .unwrap();
        colleague.run(&Errand::Type('!'));

        assert_eq!(colleague.server.text(), "No. One sheet.\nTwo! sheets.\n");
    }
}
