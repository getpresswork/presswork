use std::time::Duration;

use presswork_api::live::ServerMessage as LiveMessage;
use presswork_api::{
    Document, Me, Member, Membership, Notification, NotificationKind, Project, ProofNotice, Role,
    Task, TaskState,
};
use presswork_client::Api;
use presswork_editor::{Action as EditorAction, CompletionEvent};
use presswork_log::LogStore;
use presswork_text::{Position, Suggestion, SuggestionKind};
use presswork_ui::icon::Icon;
use uuid::Uuid;

use crate::app::{App, Message, send};
use crate::compiler::Compiler;
use crate::film::{PHONE, PHONE_EDITOR, Scene, Script, Stage, Target, record};
use crate::film_colleague::{COLLEAGUE, COLLEAGUE_NAME, Colleague};
use crate::i18n::Localizer;
use crate::live_session::Event as LiveEvent;
use crate::screens::{folder, open_folder, select};
use crate::server_dialog::{Connection, Listed, Message as ServerMessage, Shelf};
use crate::task_list::{Layout as TaskLayout, Message as TaskListMessage};
use crate::workspace::Workspace;
use crate::{menu, strip, unsaved};

const EDITOR: &str = "editor";
const PROJECT: &str = "Field Notes";
const TEAM: Uuid = Uuid::from_u128(1);
const HANDBOOK: Uuid = Uuid::from_u128(2);
const CHAPTER: Uuid = Uuid::from_u128(4);
const USER: Uuid = Uuid::from_u128(11);
const USER_NAME: &str = "Ann";
const SUGGESTED_AT: i64 = 1_795_340_000;
const A5: (f64, f64) = (419.53, 595.28);

const TYPING_PAGE: &str = r#"#set page(paper: "a5", margin: (x: 1.8cm, y: 2cm))
#set text(font: "Libertinus Serif", size: 10.5pt, lang: "en")
#set par(justify: true)

= Paper and ink

"#;

const HANDBOOK_PAGE: &str = r#"#set page(paper: "a5", margin: (x: 1.8cm, y: 2cm))
#set text(font: "Libertinus Serif", size: 10.5pt, lang: "en")
#set par(justify: true)

= Paper and ink

Good books start with good paper. The weight, the grain, and the color change how the type looks on the page.

== Weights



== Ink

The ink must dry before you fold the sheets. Most inks dry in 24 hours.
"#;

const SHARED_PAGE: &str = r#"#set page(paper: "a5", margin: (x: 1.8cm, y: 2cm))
#set text(font: "Libertinus Serif", size: 10.5pt, lang: "en")
#set par(justify: true)

= The press

The press prints fourtwelve sheets in an hour. Each proof goes to the author.

The ink must dry before you fold the sheets.
"#;

const LOOSE_PAGE: &str = r#"#set page(width: 105mm, height: 125mm, margin: 14mm)
#set text(font: "Libertinus Serif", size: 11pt, lang: "en", hyphenate: false)
#set par(justify: true)

= The first proof

Read the first proof in good light. Put a straight edge below each line, so that your eye stays on it.

A loose line makes a white gap in the page. Every compositor straightforwardly finds a shorter word for the line.

Then sign the proof and give it to the press.
"#;
const LONG_WORD: &str = "straightforwardly";

const TYPING: Scene = Scene {
    name: "typing",
    length: Duration::from_secs(6),
    phone: PHONE,
    stage: || local_stage(TYPING_PAGE, TYPING_PAGE.len()),
    script: typing_script,
};
const CLICK: Scene = Scene {
    name: "click",
    length: Duration::from_secs(3),
    phone: PHONE,
    stage: || local_stage(HANDBOOK_PAGE, 0),
    script: click_script,
};
const TABLE: Scene = Scene {
    name: "table",
    length: Duration::from_secs(4),
    phone: PHONE,
    stage: form_stage,
    script: table_script,
};
const EQUATION: Scene = Scene {
    name: "equation",
    length: Duration::from_secs(4),
    phone: PHONE,
    stage: form_stage,
    script: equation_script,
};
const TOGETHER: Scene = Scene {
    name: "together",
    length: Duration::from_secs(6),
    phone: PHONE_EDITOR,
    stage: together_stage,
    script: together_script,
};
const BOARD: Scene = Scene {
    name: "board",
    length: Duration::from_secs(4),
    phone: PHONE,
    stage: board_stage,
    script: board_script,
};
const TYPESET: Scene = Scene {
    name: "typeset",
    length: Duration::from_secs(6),
    phone: PHONE,
    stage: typeset_stage,
    script: typeset_script,
};
const INBOX: Scene = Scene {
    name: "inbox",
    length: Duration::from_secs(4),
    phone: PHONE_EDITOR,
    stage: together_stage,
    script: inbox_script,
};

#[test]
#[ignore = "writes the pictures of a film scene"]
fn record_typing() {
    record(&TYPING);
}

#[test]
#[ignore = "writes the pictures of a film scene"]
fn record_click() {
    record(&CLICK);
}

#[test]
#[ignore = "writes the pictures of a film scene"]
fn record_table() {
    record(&TABLE);
}

#[test]
#[ignore = "writes the pictures of a film scene"]
fn record_equation() {
    record(&EQUATION);
}

#[test]
#[ignore = "writes the pictures of a film scene"]
fn record_together() {
    record(&TOGETHER);
}

#[test]
#[ignore = "writes the pictures of a film scene"]
fn record_board() {
    record(&BOARD);
}

#[test]
#[ignore = "writes the pictures of a film scene"]
fn record_typeset() {
    record(&TYPESET);
}

#[test]
#[ignore = "writes the pictures of a film scene"]
fn record_inbox() {
    record(&INBOX);
}

fn typing_script() -> Script {
    Script::default().focus(EDITOR).types(
        "Good books start with good paper. The weight, the grain, and the color \
         change how the type looks on the page.",
        38,
    )
}

fn click_script() -> Script {
    Script::starts_at(Target::Window { x: 0.6, y: 0.75 })
        .moves(on_page(HANDBOOK_PAGE, "grain"), 800)
        .click()
        .focus(EDITOR)
        .wait(600)
        .moves(on_page(HANDBOOK_PAGE, "sheets"), 600)
        .click()
        .focus(EDITOR)
}

fn table_script() -> Script {
    let cells = [
        ["Use", "Weight", "Feel"],
        ["Text", "90 g", "Soft"],
        ["Cover", "250 g", "Firm"],
    ];
    let mut script = Script::starts_at(Target::Window { x: 0.5, y: 0.5 })
        .moves(tool(menu::Item::Table.text_id(), Icon::Table), 400)
        .click()
        .wait(200);
    for (line, row) in (1..).zip(cells) {
        for (column, cell) in row.into_iter().enumerate() {
            script = script
                .focus(format!("table-field-{line}-{column}"))
                .types(cell, 24)
                .wait(30);
        }
    }
    script.moves(words("table-insert"), 400).click()
}

fn equation_script() -> Script {
    Script::starts_at(Target::Window { x: 0.5, y: 0.5 })
        .moves(tool(menu::Item::Math.text_id(), Icon::Sigma), 350)
        .click()
        .unfocus()
        .wait(150)
        .moves(Target::Field, 250)
        .click()
        .types(r#""coverage" = "ink area" / "page area""#, 26)
        .moves(words("math-block"), 300)
        .click()
        .wait(100)
        .moves(words("math-insert"), 300)
        .click()
}

fn together_script() -> Script {
    let suggestion = SHARED_PAGE.find("fourtwelve").unwrap() + 1;
    Script::default()
        .focus(EDITOR)
        .colleague_stands_after("fold the sheets.")
        .types(" and then to the editor", 60)
        .at(250)
        .colleague_types(" Most inks dry in 24 hours.", 55)
        .at(2400)
        .tell(cursor_at(suggestion, false))
        .wait(400)
        .tell(Message::Complete(CompletionEvent::Correct))
        .wait(800)
        .tell(Message::Complete(CompletionEvent::Accept))
        .wait(400)
        .colleague_types(" Test each ink first.", 55)
}

fn board_script() -> Script {
    let card = |title: &str| Target::Words(title.to_owned());
    Script::starts_at(Target::Window { x: 0.5, y: 0.85 })
        .moves(card("Proof the cover"), 600)
        .press()
        .wait(100)
        .moves(card("Add the plates"), 800)
        .wait(100)
        .release()
        .wait(300)
        .moves(card("Add the plates"), 300)
        .press()
        .wait(100)
        .moves(card("Check the table of weights"), 800)
        .wait(100)
        .release()
}

fn typeset_script() -> Script {
    let start = LOOSE_PAGE.find(LONG_WORD).unwrap();
    Script::starts_at(Target::Window { x: 0.5, y: 0.6 })
        .moves(Target::Beginning("The word spaces in this line are"), 700)
        .click()
        .wait(700)
        .moves(Target::Id("qa-source-0"), 400)
        .click()
        .focus(EDITOR)
        .wait(500)
        .tell(cursor_at(start, false))
        .tell(cursor_at(start + LONG_WORD.len(), true))
        .wait(400)
        .types("then", 80)
        .wait(500)
        .moves(
            tool(Workspace::Typeset.text_id(), Workspace::Typeset.icon()),
            700,
        )
        .click()
}

fn inbox_script() -> Script {
    Script::starts_at(Target::Window { x: 0.7, y: 0.6 })
        .focus(EDITOR)
        .types(" and then to the editor", 55)
        .at(1000)
        .tell(Message::Live(LiveEvent::Received(LiveMessage::Notified {
            notification: Box::new(comment_of_a_reader()),
        })))
        .wait(700)
        .moves(Target::Id(strip::INBOX), 700)
        .click()
}

fn words(id: &str) -> Target {
    Target::Words(Localizer::english().text(id))
}

fn tool(id: &str, symbol: Icon) -> Target {
    Target::Tool {
        words: Localizer::english().text(id),
        symbol: symbol.unicode().to_string(),
    }
}

fn cursor_at(offset: usize, extend: bool) -> Message {
    Message::Editor(EditorAction::MoveTo {
        position: Position::new(offset),
        extend,
        goal: None,
    })
}

fn on_page(text: &str, word: &str) -> Target {
    let analysis = Compiler::new().run_now(text).unwrap().analysis.unwrap();
    let middle = text.find(word).unwrap() + word.len() / 2;
    let point = analysis.jump_from_cursor(None, middle)[0];
    assert_eq!(point.page, 0);
    Target::Page {
        x: share(point.x + 0.5, A5.0),
        y: share(point.y, A5.1),
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a share of the page is a small number"
)]
fn share(part: f64, all: f64) -> f32 {
    (part / all) as f32
}

fn app() -> App {
    App::with_toolchains(LogStore::with_capacity(100), None)
}

fn local_stage(text: &str, cursor: usize) -> Stage {
    let manifest = format!("[project]\nname = \"{PROJECT}\"\n");
    let book = folder(&[("presswork.toml", manifest.as_str()), ("main.typ", text)]);
    let mut app = app();
    open_folder(&mut app, book.path());
    select(&mut app, cursor, cursor);
    Stage {
        app,
        colleague: None,
        folder: Some(book),
    }
}

fn form_stage() -> Stage {
    let heading = "== Weights\n\n";
    let place = HANDBOOK_PAGE.find(heading).unwrap() + heading.len();
    local_stage(HANDBOOK_PAGE, place)
}

fn typeset_stage() -> Stage {
    let mut stage = local_stage(LOOSE_PAGE, 0);
    send(&mut stage.app, Message::SelectWorkspace(Workspace::Typeset));
    stage
}

fn chapter() -> Document {
    Document {
        id: CHAPTER,
        project_id: HANDBOOK,
        path: "chapters/press.typ".to_owned(),
    }
}

fn sign_in(app: &mut App) {
    send(app, Message::MenuItem(menu::Item::Connect));
    let connection = Connection {
        api: Api::new("https://press.example.com").unwrap(),
        token: "pws_ann".to_owned(),
        user_name: USER_NAME.to_owned(),
    };
    let listed = Listed {
        memberships: vec![Membership {
            organization_id: TEAM,
            name: "Field Press".to_owned(),
            role: Role::Administrator,
        }],
        shelves: vec![Shelf {
            organization: "Field Press".to_owned(),
            project: Project {
                id: HANDBOOK,
                organization_id: TEAM,
                name: PROJECT.to_owned(),
            },
            documents: vec![chapter()],
        }],
        me: Some(Me {
            id: USER,
            name: USER_NAME.to_owned(),
            email: "ann@fieldpress.example".to_owned(),
            server_admin: false,
            summary_email: None,
            two_factor: false,
        }),
    };
    for message in [
        ServerMessage::SignedIn(Ok(connection)),
        ServerMessage::Loaded(Ok(listed)),
        ServerMessage::OpenProject(HANDBOOK),
    ] {
        send(app, Message::Server(message));
    }
    send(app, Message::Unsaved(unsaved::Answer::Discard));
}

fn together_stage() -> Stage {
    let mut app = app();
    sign_in(&mut app);
    let (sender, outbox) = futures::channel::mpsc::unbounded();
    send(&mut app, Message::Live(LiveEvent::Ready(sender)));
    send(&mut app, Message::Live(LiveEvent::Connected(1)));
    let suggested = SHARED_PAGE.find("fourtwelve").unwrap();
    let suggestion = |kind, start: usize, words: &str| Suggestion {
        kind,
        range: Position::new(start)..Position::new(start + words.len()),
        author: COLLEAGUE_NAME.to_owned(),
        time: SUGGESTED_AT,
    };
    let suggestions = [
        suggestion(SuggestionKind::Deletion, suggested, "four"),
        suggestion(
            SuggestionKind::Insertion,
            suggested + "four".len(),
            "twelve",
        ),
    ];
    let colleague = Colleague::new(CHAPTER, SHARED_PAGE, &suggestions, outbox);
    send(&mut app, colleague.first_message());
    let place = "goes to the author";
    let place = SHARED_PAGE.find(place).unwrap() + place.len();
    select(&mut app, place, place);
    Stage {
        app,
        colleague: Some(colleague),
        folder: None,
    }
}

fn board_stage() -> Stage {
    let mut stage = together_stage();
    let app = &mut stage.app;
    send(app, Message::SelectWorkspace(Workspace::Plan));
    let member = |id: Uuid, name: &str| Member {
        id,
        name: name.to_owned(),
    };
    let tasks = vec![
        task(1, "Order the paper", TaskState::Done, None),
        task(2, "Check the table of weights", TaskState::Done, Some(USER)),
        task(3, "Add the plates", TaskState::InProgress, Some(USER)),
        task(4, "Proof the cover", TaskState::ToDo, Some(COLLEAGUE)),
        task(5, "Send the proofs to the printer", TaskState::ToDo, None),
    ];
    for message in [
        TaskListMessage::Loaded(Ok(tasks)),
        TaskListMessage::MembersLoaded(Ok(vec![
            member(USER, USER_NAME),
            member(COLLEAGUE, COLLEAGUE_NAME),
        ])),
        TaskListMessage::Show(TaskLayout::Board),
    ] {
        send(app, Message::Tasks(message));
    }
    stage
}

fn task(number: u8, title: &str, state: TaskState, assignee_id: Option<Uuid>) -> Task {
    Task {
        id: Uuid::from_u128(u128::from(number)),
        project_id: HANDBOOK,
        title: title.to_owned(),
        description: String::new(),
        state,
        assignee_id,
        due_date: None,
        created_by: None,
        created_at: jiff::Timestamp::UNIX_EPOCH,
        updated_at: jiff::Timestamp::UNIX_EPOCH,
        number: i64::from(number),
        comment_count: 0,
    }
}

fn comment_of_a_reader() -> Notification {
    Notification {
        id: Uuid::from_u128(83),
        kind: NotificationKind::Replied,
        ticket_id: Uuid::nil(),
        document_id: CHAPTER,
        project_id: HANDBOOK,
        path: String::new(),
        quote: String::new(),
        actor_id: None,
        actor_name: "Dev Rao".to_owned(),
        excerpt: "The caption is too near the table.".to_owned(),
        created_at: "2026-11-24T10:42:00Z".parse().unwrap(),
        read: false,
        chat: None,
        task: None,
        proof: Some(ProofNotice {
            project_name: PROJECT.to_owned(),
            proof: Uuid::from_u128(70),
            title: "Second proof".to_owned(),
            page: 3,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::DESKTOP;

    const SCENES: [&Scene; 8] = [
        &TYPING, &CLICK, &TABLE, &EQUATION, &TOGETHER, &BOARD, &TYPESET, &INBOX,
    ];

    #[test]
    fn each_script_ends_before_its_scene() {
        for scene in SCENES {
            let length = (scene.script)().length();

            assert!(length < scene.length, "{}: {length:?}", scene.name);
        }
    }

    #[test]
    fn each_picture_has_a_size_that_a_video_can_use() {
        for scene in SCENES {
            for shot in [DESKTOP, scene.phone] {
                assert_eq!((shot.width % 2, shot.height % 2), (0, 0), "{}", scene.name);
            }
            assert_eq!(scene.phone.width, 1080, "{}", scene.name);
        }
    }

    #[test]
    fn the_report_finds_the_loose_line_and_the_edit_corrects_it() {
        let problems = |text: &str| {
            let output = Compiler::new().run_now(text).unwrap();
            output
                .analysis
                .unwrap()
                .quality(&presswork_project::TypesetSettings::default())
        };

        assert_eq!(problems(LOOSE_PAGE).len(), 1);
        assert_eq!(problems(&LOOSE_PAGE.replace(LONG_WORD, "then")).len(), 0);
    }
}
