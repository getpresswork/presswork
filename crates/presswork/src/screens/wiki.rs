//! The pictures of the wiki.

use jiff::Timestamp;
use presswork_api::live::{Peer, Presence, Selection, ServerMessage as LiveMessage};
use presswork_api::{EditStep, EditText, Mention, MentionPlace, WikiMatch, WikiPage};
use presswork_editor::{Action, CompletionEvent};
use presswork_sync::TextDocument;
use presswork_text::{ChangeSet, Edit, Position};
use uuid::Uuid;

use super::{NARROW, person_id, render, render_prepared, render_window};
use crate::app::{App, Message, PlanList, send};
use crate::history_view::Message as HistoryMessage;
use crate::live_session::Event as LiveEvent;
use crate::search_everywhere::Message as Search;
use crate::wiki::Message as WikiMessage;
use crate::workspace::Workspace;

const PRESS: Uuid = Uuid::from_u128(1);
const SEND: Uuid = Uuid::from_u128(705);

const TEXT: &str = r#"The printer takes one PDF file for the text and one for the cover. Send both files on the same day. The prices are in #16.

== Before you send the files

+ Open *Publish* and export the book with the profile _Print_.
+ Look at each page that has a picture. The printer does not check them.
+ Ask a second person to read the cover.

== Where the files go

#table(
  columns: 3,
  [*Book*], [*Paper*], [*Folder*],
  [Candle making], [90 g, cream], [candles],
  [Field Notes], [80 g, white], [notes],
)

The name of a file has the year, the title, and the part:

```
2026-candle-making-text.pdf
2026-candle-making-cover.pdf
```

== Who to ask

Ask Ben Cole first. The printer answers the telephone from 8 to 16, and has a page for
#link("https://printer.example.com/files")[the rules for files].
"#;

fn pages() -> Vec<WikiPage> {
    [
        (701, None, "House rules"),
        (702, Some(701), "Commas and quotation marks"),
        (703, Some(701), "Numbers and dates"),
        (704, None, "Printers"),
        (705, Some(704), "How to send a file to the printer"),
        (706, Some(704), "Paper and prices"),
        (707, None, "Authors and series"),
        (708, Some(707), "Field Notes"),
        (709, Some(707), "Lectures about candles"),
        (710, None, "Meetings"),
        (711, Some(710), "9 November 2026"),
        (712, Some(710), "23 November 2026"),
        (713, None, "Your first week"),
    ]
    .into_iter()
    .map(|(id, parent, title)| WikiPage {
        id: Uuid::from_u128(id),
        parent: parent.map(Uuid::from_u128),
        title: title.to_owned(),
        number: i64::try_from(id).unwrap() - 690,
        created_by: Some(person_id("Ann")),
        changed_at: "2026-11-20T15:12:00Z".parse().unwrap(),
        changed_by_name: Some("Ben Cole".to_owned()),
    })
    .collect()
}

fn tell(app: &mut App, message: WikiMessage) {
    send(app, Message::Wiki(message));
}

pub(super) fn render_wiki(app: &mut App) {
    send(app, Message::SelectWorkspace(Workspace::Plan));
    send(app, Message::ShowPlan(PlanList::Wiki));
    render(app, "wiki-waiting");
    tell(app, WikiMessage::Loaded(PRESS, Ok(Vec::new())));
    render(app, "wiki-empty");
    tell(app, WikiMessage::Loaded(PRESS, Ok(pages())));
    for page in [701, 707] {
        tell(app, WikiMessage::Fold(Uuid::from_u128(page)));
    }
    tell(app, WikiMessage::Open(SEND));
    render(app, "wiki-text-waits");
    let mut server = TextDocument::new();
    let change = ChangeSet::new(0, [Edit::insert(Position::new(0), TEXT)]).unwrap();
    server.apply(&change, None).unwrap();
    let data = server.updates_since(&TextDocument::new().version());
    received(
        app,
        LiveMessage::Subscribed {
            document: SEND,
            version: server.version(),
            data: data.unwrap(),
        },
    );
    tell(app, WikiMessage::Mentions(SEND, Ok(mentions())));
    render(app, "wiki-page");
    render_prepared(app, "wiki-menu", None, (1280.0, 800.0), |ui| {
        assert!(crate::testing::right_click(ui, "Meetings"));
    });
    render_narrow(app);

    send(app, Message::Wiki(WikiMessage::Edit(SEND)));
    ben_writes(app, &server);
    render(app, "wiki-edit");
    tell(app, WikiMessage::Done);
    render_tree(app);
    render_history(app);
    render_link(app);
    render_search(app);
    tell(app, WikiMessage::Loaded(PRESS, Ok(Vec::new())));
    send(app, Message::ShowPlan(PlanList::Project));
}

fn mentions() -> Vec<Mention> {
    let mention = |place, excerpt: &str| Mention {
        place,
        excerpt: excerpt.to_owned(),
        author_name: Some("Ben Cole".to_owned()),
        at: "2026-11-20T15:12:00Z".parse().unwrap(),
    };
    let week = MentionPlace::Page {
        page: Uuid::from_u128(713),
        title: "Your first week".to_owned(),
    };
    let task = MentionPlace::Task {
        number: 31,
        title: "Send the files to the printer".to_owned(),
        project_name: "Candle making".to_owned(),
    };
    let message = MentionPlace::Message {
        channel: Uuid::from_u128(4),
        channel_name: "general".to_owned(),
        message: Uuid::from_u128(5),
        thread: None,
    };
    vec![
        mention(week, "On your third day, read #15 with Ann."),
        mention(task, "All steps are in #15."),
        mention(message, "The printer has a new folder, see #15."),
    ]
}

/// The list of the pages after the number sign in the editor.
fn render_link(app: &mut App) {
    let end = TEXT.find("\n+ Look at").unwrap();
    let cursor = presswork_text::Selection::cursor(Position::new(end)).primary();
    tell(app, WikiMessage::Edit(SEND));
    tell(app, WikiMessage::Editor(Action::Select(cursor)));
    for letter in [" ", "S", "e", "e", " ", "#", "n"] {
        tell(app, WikiMessage::Editor(Action::Insert(letter.to_owned())));
    }
    render(app, "wiki-link");
    tell(app, WikiMessage::Complete(CompletionEvent::Accept));
    tell(app, WikiMessage::Done);
}

fn render_search(app: &mut App) {
    let hit = |page, excerpt: &str| WikiMatch {
        page: Uuid::from_u128(page),
        excerpt: excerpt.to_owned(),
    };
    let found = vec![
        hit(
            708,
            "… in the series have cream paper, also the small ones.",
        ),
        hit(
            705,
            "Candle making has cream paper with 90 g, and the folder is candles.",
        ),
    ];
    send(app, Message::DoubleShift);
    let words = "paper".to_owned();
    send(app, Message::Search(Search::Query(words.clone())));
    send(app, Message::Search(Search::Found(words, found)));
    render(app, "wiki-search");
    send(app, Message::Search(Search::Close));
}

fn received(app: &mut App, message: LiveMessage) {
    send(app, Message::Live(LiveEvent::Received(message)));
}

fn ben_writes(app: &mut App, server: &TextDocument) {
    let place = TEXT.find("check them").unwrap();
    let cursor = server.cursor(Position::new(place)).unwrap();
    let presence = Presence {
        selections: vec![Selection {
            anchor: cursor.clone(),
            head: cursor.clone(),
        }],
        view: Some(cursor),
        following: None,
    };
    received(
        app,
        LiveMessage::Presence {
            document: SEND,
            peer: Peer {
                connection: 9,
                user: person_id("Ben Cole"),
                name: "Ben Cole".to_owned(),
            },
            presence: Box::new(presence),
        },
    );
}

/// The pictures do not get the size of the page from the window.
fn resize(app: &mut App, width: f32) {
    let size = iced::Size::new(width, 600.0);
    tell(app, WikiMessage::Resized(size));
}

fn render_narrow(app: &mut App) {
    resize(app, NARROW.0 - 130.0);
    render_window(app, "wiki-narrow", None, NARROW);
    tell(app, WikiMessage::Back);
    render_window(app, "wiki-narrow-tree", None, NARROW);
    tell(app, WikiMessage::Open(SEND));
    resize(app, 720.0);
}

/// The commands that change the tree.
fn render_tree(app: &mut App) {
    tell(app, WikiMessage::New(Some(Uuid::from_u128(704))));
    tell(app, WikiMessage::Name("Colors".to_owned()));
    render(app, "wiki-new-page");
    tell(app, WikiMessage::CancelName);
    tell(app, WikiMessage::AskMove(SEND));
    render(app, "wiki-move");
    send(app, Message::Escape);
    tell(app, WikiMessage::Delete(Uuid::from_u128(704)));
    render(app, "wiki-delete");
    send(app, Message::Escape);
}

fn render_history(app: &mut App) {
    tell(app, WikiMessage::ShowHistory);
    let at: Timestamp = "2026-11-20T15:12:00Z".parse().unwrap();
    let steps = vec![EditStep {
        first: 1,
        last: 2,
        created_by: Some(person_id("Ben Cole")),
        author_name: "Ben Cole".to_owned(),
        started_at: at,
        ended_at: at,
    }];
    let history = |message| WikiMessage::History(message);
    tell(app, history(HistoryMessage::EditsLoaded(Ok(steps))));
    let before = TEXT.replace("+ Ask a second person to read the cover.\n", "");
    for (sequence, text) in [(0, before), (2, TEXT.to_owned())] {
        let text = EditText {
            document_id: SEND,
            sequence,
            text,
        };
        tell(app, history(HistoryMessage::EditTextLoaded(Ok(text))));
    }
    resize(app, 542.0);
    render(app, "wiki-history");
    resize(app, 720.0);
    tell(app, WikiMessage::ShowHistory);
}
