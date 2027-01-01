//! The scenes about the work of a team: the plan, the talk, the revisions, and the
//! proofs.

use jiff::Timestamp;
use jiff::civil::{Date, date};
use presswork_api::live::{ChatMessage, ServerMessage as LiveMessage};
use presswork_api::{
    Channel, Comment, EditStep, EditText, Member, Notification, NotificationKind, Project,
    ProjectStage, Proof, Revision, Stage as WorkStage, Task as ProjectTask, TaskState,
};
use uuid::Uuid;

use crate::app::{Message, Pane, PlanList};
use crate::book_details::{Field as DetailsField, Message as DetailsMessage};
use crate::books::Message as BooksMessage;
use crate::chat_panel::Message as ChatMessages;
use crate::film::{Script, Target, scenes};
use crate::film_clips::{ISBN, prepared};
use crate::film_colleague::{COLLEAGUE, COLLEAGUE_NAME, Errand};
use crate::film_scenes::{DRAWING_PAGE, FIRST_LECTURE, go_to, lecture_at, window};
use crate::film_stages::{
    BOOK, BOOK_NAME, TEAM, TEAM_NAME, USER, USER_NAME, book_text, document_of,
};
use crate::history_view::Message as HistoryMessage;
use crate::inbox_panel::Message as InboxMessage;
use crate::live_session::Event as LiveEvent;
use crate::people::Message as PeopleMessage;
use crate::proofs_view::{Link, Message as ProofsMessage};
use crate::publish_view::Message as PublishMessage;
use crate::task_list::{Layout, Message as TaskMessage};
use crate::ticket_panel::Message as TicketMessage;
use crate::workspace::Workspace;

const PLACE: &str = "There are now some other points";
const QUESTION: &str = "Can we show the whole drawing?";
pub(crate) const TODAY: Date = date(2025, 9, 8);
pub(crate) const MORNING: &str = "2025-09-08T08:30:00Z";
const CHANNEL: Uuid = Uuid::from_u128(90);
const COMMENTED: u128 = 9;
const COLLEAGUE_CONNECTION: u64 = 9;

scenes! {
    plan: || lecture_at(PLACE), plan_script;
    board: || lecture_at(PLACE), board_script;
    stages: || lecture_at(PLACE), stages_script;
    remarks: || lecture_at(PLACE), remarks_script;
    inbox: || lecture_at(PLACE), inbox_script;
    chat: || lecture_at(PLACE), chat_script;
    follow: || lecture_at("A Candle"), follow_script;
    replies: || lecture_at("this little chimney"), replies_script;
    revision: || lecture_at(PLACE), revision_script;
    edits: || lecture_at("I am obliged to be quick"), edits_script;
    restore: || lecture_at("I am obliged to be quick"), restore_script;
    link: || lecture_at(PLACE), link_script;
    details: || lecture_at(PLACE), details_script;
}

pub(crate) fn at(time: &str) -> Timestamp {
    time.parse().unwrap()
}

pub(crate) fn task(id: u128, title: &str, state: TaskState, day: i8) -> ProjectTask {
    ProjectTask {
        id: Uuid::from_u128(id),
        project_id: BOOK,
        title: title.to_owned(),
        description: String::new(),
        state,
        assignee_id: Some(if id % 3 == 0 { COLLEAGUE } else { USER }),
        due_date: Some(date(2025, 9, day)),
        created_by: None,
        created_at: jiff::Timestamp::UNIX_EPOCH,
        updated_at: jiff::Timestamp::UNIX_EPOCH,
        number: i64::try_from(id).unwrap(),
        comment_count: 0,
        checklist: Some(Vec::new()),
    }
}

fn tasks() -> Vec<ProjectTask> {
    let tasks = [
        ("Scan the engravings", TaskState::Done, 2),
        ("Choose the paper", TaskState::Done, 3),
        ("Read the first proof", TaskState::Done, 4),
        ("Set the title page", TaskState::Done, 5),
        ("Check the tables", TaskState::InProgress, 9),
        ("Correct the second proof", TaskState::InProgress, 10),
        ("Write the captions", TaskState::InProgress, 12),
        ("Index the lectures", TaskState::ToDo, 11),
        ("Proof the cover", TaskState::ToDo, 16),
        ("Check the quotations", TaskState::ToDo, 17),
        ("Read the last proof", TaskState::ToDo, 22),
        ("Order the paper", TaskState::ToDo, 24),
        ("Send the book to the printer", TaskState::ToDo, 26),
        ("Prepare the e-book", TaskState::ToDo, 30),
    ];
    (1..)
        .zip(tasks)
        .map(|(id, (title, state, day))| task(id, title, state, day))
        .collect()
}

pub(crate) fn members() -> Vec<Member> {
    [(USER, USER_NAME), (COLLEAGUE, COLLEAGUE_NAME)]
        .map(|(id, name)| Member {
            id,
            name: name.to_owned(),
        })
        .into()
}

fn plan_with(layout: Layout) -> Script {
    prepared([
        Message::SelectWorkspace(Workspace::Plan),
        Message::Tasks(TaskMessage::Loaded(Ok(tasks()))),
        Message::Tasks(TaskMessage::MembersLoaded(Ok(members()))),
    ])
    .works(|app| app.stand_on_day(TODAY))
    .tell(Message::Tasks(TaskMessage::Show(layout)))
}

fn changed(id: u128, change: impl FnOnce(&mut ProjectTask)) -> Message {
    let mut tasks = tasks();
    let task = tasks
        .iter_mut()
        .find(|task| task.id == Uuid::from_u128(id))
        .unwrap();
    change(task);
    Message::Tasks(TaskMessage::Changed(Ok(task.clone())))
}

fn near(words: &str, x: f32, y: f32) -> Target {
    Target::Near {
        words: words.to_owned(),
        x,
        y,
    }
}

fn board_script() -> Script {
    plan_with(Layout::Board)
        .moves(near("Index the lectures", 20.0, 4.0), 0)
        .films()
        .wait(100)
        .press()
        .moves(near("Check the tables", 20.0, 40.0), 650)
        .release()
        .tell(changed(8, |task| task.state = TaskState::InProgress))
}

/// The days of the calendar have no names for the recorder, so it uses their places.
fn plan_script() -> Script {
    let day = |x, y| Target::Window { x, y };
    plan_with(Layout::Calendar)
        .moves(day(0.24, 0.62), 0)
        .films()
        .wait(150)
        .moves(day(0.24, 0.556), 500)
        .wait(300)
        .press()
        .wait(150)
        .moves(day(0.51, 0.556), 1200)
        .wait(150)
        .release()
        .tell(changed(9, |task| task.due_date = Some(date(2025, 9, 18))))
        .wait(400)
        .leaves()
}

fn book_with(id: u128, name: &str, stage: WorkStage, due: Date) -> (Project, ProjectStage) {
    let id = Uuid::from_u128(id);
    let project = Project {
        id,
        organization_id: TEAM,
        name: name.to_owned(),
        draft: None,
    };
    let stage = ProjectStage {
        project_id: id,
        stage,
        due_date: Some(due),
        updated_at: at(MORNING),
    };
    (project, stage)
}

/// Other books of the same author, with invented dates.
fn stages_script() -> Script {
    let book = |stage| book_with(2, BOOK_NAME, stage, date(2025, 9, 26));
    let books = [
        book(WorkStage::Typesetting),
        book_with(
            3,
            "Chemical Manipulation",
            WorkStage::Editing,
            date(2025, 11, 14),
        ),
        book_with(
            4,
            "The Forces of Matter",
            WorkStage::Manuscript,
            date(2026, 2, 6),
        ),
        book_with(
            5,
            "Researches in Electricity",
            WorkStage::Published,
            date(2025, 6, 12),
        ),
    ];
    let loaded = BooksMessage::Loaded(TEAM, TODAY, Ok(books.into_iter().unzip()));
    let saved = BooksMessage::Saved(BOOK, Ok(book(WorkStage::Proofs).1));
    prepared([
        Message::SelectWorkspace(Workspace::Plan),
        Message::ShowPlan(PlanList::Books),
        Message::Books(loaded),
    ])
    .films()
    .wait(400)
    .tell(Message::Books(BooksMessage::SetStage(
        BOOK,
        WorkStage::Proofs,
    )))
    .tell(Message::Books(saved))
}

fn comment(id: u128, author: &str, words: &str, time: &str) -> Comment {
    Comment {
        id: Uuid::from_u128(id),
        author_id: None,
        author_name: author.to_owned(),
        text: words.to_owned(),
        created_at: at(time),
    }
}

fn remarks_script() -> Script {
    let task = Uuid::from_u128(COMMENTED);
    let first = comment(
        1,
        COLLEAGUE_NAME,
        "Is the spine wide enough?",
        "2025-09-08T07:12:00Z",
    );
    let answer = comment(2, USER_NAME, "Yes, 10 mm.", MORNING);
    let draft = |words: &str| Message::Tasks(TaskMessage::CommentDraft(words.to_owned()));
    plan_with(Layout::List)
        .tell(Message::Tasks(TaskMessage::Edit(task)))
        .tell(Message::Tasks(TaskMessage::CommentsLoaded(
            task,
            Ok(vec![first]),
        )))
        .moves(window(500.0, 400.0), 0)
        .scrolls(269.0, 100)
        .leaves()
        .films()
        .wait(300)
        .tell(draft("Yes,"))
        .wait(150)
        .tell(draft("Yes, 10 mm."))
        .wait(400)
        .tell(Message::Tasks(TaskMessage::Commented(task, Ok(answer))))
        .tell(draft(""))
}

pub(crate) fn notification(
    id: u128,
    kind: NotificationKind,
    words: &str,
    time: &str,
) -> Notification {
    Notification {
        id: Uuid::from_u128(id),
        kind,
        ticket_id: Uuid::from_u128(50),
        document_id: document_of(FIRST_LECTURE),
        project_id: BOOK,
        path: FIRST_LECTURE.to_owned(),
        quote: "drawing".to_owned(),
        actor_id: Some(COLLEAGUE),
        actor_name: COLLEAGUE_NAME.to_owned(),
        excerpt: words.to_owned(),
        created_at: at(time),
        read: false,
        chat: None,
        task: None,
        proof: None,
        annotation: None,
        permission: None,
    }
}

fn inbox_script() -> Script {
    let list = vec![
        notification(
            82,
            NotificationKind::Replied,
            "The whole drawing is on the next page.",
            MORNING,
        ),
        notification(81, NotificationKind::Assigned, "", "2025-09-08T08:02:00Z"),
        notification(
            80,
            NotificationKind::Mentioned,
            "@Ann can you read the second proof?",
            "2025-09-05T15:24:00Z",
        ),
    ];
    prepared([
        go_to(DRAWING_PAGE),
        Message::Inbox(InboxMessage::Loaded(Ok(list))),
        Message::Inbox(InboxMessage::Toggle),
    ])
    .films()
    .wait(700)
    .tell(Message::Inbox(InboxMessage::ReadAll))
}

fn said(id: u128, author: &str, words: &str, time: &str) -> ChatMessage {
    ChatMessage {
        id: Uuid::from_u128(id),
        organization: TEAM,
        author: if author == USER_NAME { USER } else { COLLEAGUE },
        author_name: author.to_owned(),
        text: words.to_owned(),
        sent_at: at(time),
        channel: CHANNEL,
        reply_to: None,
        replies: 0,
        file: None,
    }
}

fn arrives(message: ChatMessage) -> Message {
    Message::Live(LiveEvent::Received(LiveMessage::Said {
        message: Box::new(message),
    }))
}

fn chat_script() -> Script {
    let channel = Channel {
        id: CHANNEL,
        organization_id: TEAM,
        name: "general".to_owned(),
        general: true,
        created_at: Timestamp::UNIX_EPOCH,
        direct: false,
        private: false,
        members: Vec::new(),
    };
    let joined = LiveMessage::Joined {
        unread: 0,
        organization: TEAM,
        channel: CHANNEL,
        messages: vec![said(
            1,
            COLLEAGUE_NAME,
            "The second proof is ready.",
            "2025-09-08T08:20:00Z",
        )],
    };
    let draft = |words: &str| Message::Chat(ChatMessages::Draft(words.to_owned()));
    prepared([
        go_to(DRAWING_PAGE),
        Message::Live(LiveEvent::Received(joined)),
        Message::ChannelsLoaded(TEAM, Ok(vec![channel])),
        Message::Chat(ChatMessages::Toggle),
        draft("Thank you. I read it"),
    ])
    .films()
    .wait(200)
    .tell(draft("Thank you. I read it today."))
    .wait(300)
    .tell(draft(""))
    .tell(arrives(said(
        2,
        USER_NAME,
        "Thank you. I read it today.",
        "2025-09-08T08:29:00Z",
    )))
    .wait(700)
    .tell(arrives(said(
        3,
        COLLEAGUE_NAME,
        "Good. The cover is next.",
        MORNING,
    )))
}

fn follow_script() -> Script {
    prepared([go_to(DRAWING_PAGE)])
        .colleague_stands_after("A Candle")
        .films()
        .wait(300)
        .tell(Message::People(PeopleMessage::Follow(COLLEAGUE_CONNECTION)))
        .wait(300)
        .colleague_does(Errand::LookAt("I have a drawing here"))
}

fn drawing(texts: &'static [&'static str]) -> Errand {
    Errand::Comment {
        after: "I have a ",
        words: "drawing",
        texts,
    }
}

fn replies_script() -> Script {
    let ticket = Uuid::from_u128(50);
    let draft = |words: &str| Message::Tickets(TicketMessage::ReplyDraft(words.to_owned()));
    prepared([
        go_to(DRAWING_PAGE),
        Message::Tickets(TicketMessage::Loaded(Ok(Vec::new()))),
        Message::Tickets(TicketMessage::Toggle),
    ])
    .colleague_does(drawing(&[QUESTION]))
    .tell(Message::Tickets(TicketMessage::Select(ticket)))
    .films()
    .wait(500)
    .colleague_does(drawing(&[QUESTION, "Yes, on the next page."]))
    .wait(450)
    .tell(draft("Thank"))
    .wait(150)
    .tell(draft("Thank you."))
    .wait(300)
    .tell(draft(""))
    .colleague_does(drawing(&[QUESTION, "Yes, on the next page.", "Thank you."]))
}

pub(crate) fn revisions() -> Vec<Revision> {
    [
        (60, "Second proof", "2025-09-05T15:20:00Z"),
        (61, "First proof", "2025-08-22T10:05:00Z"),
    ]
    .map(|(id, words, time)| revision(id, COLLEAGUE_NAME, words, time))
    .into()
}

pub(crate) fn revision(id: u128, author: &str, words: &str, time: &str) -> Revision {
    Revision {
        id: Uuid::from_u128(id),
        project_id: BOOK,
        message: words.to_owned(),
        created_by: None,
        author_name: author.to_owned(),
        created_at: at(time),
    }
}

fn revision_script() -> Script {
    let draft = |words: &str| Message::History(HistoryMessage::Draft(words.to_owned()));
    let saved = revision(62, USER_NAME, "Third proof", MORNING);
    prepared([
        Message::Pane(Pane::History),
        Message::History(HistoryMessage::Loaded(Ok(revisions()))),
    ])
    .films()
    .wait(250)
    .tell(draft("Third"))
    .wait(200)
    .tell(draft("Third proof"))
    .wait(400)
    .tell(Message::History(HistoryMessage::Saved(Ok(saved))))
}

pub(crate) fn edit_step(first: i64, last: i64, author: &str, time: &str) -> EditStep {
    EditStep {
        first,
        last,
        created_by: None,
        author_name: author.to_owned(),
        started_at: at(time),
        ended_at: at(time),
    }
}

/// The first lecture after an edit with this number.
pub(crate) fn edit_text(sequence: i64, text: &str) -> Message {
    Message::History(HistoryMessage::EditTextLoaded(Ok(EditText {
        document_id: document_of(FIRST_LECTURE),
        sequence,
        text: text.to_owned(),
    })))
}

/// The history of the edits is open. The steps are invented, and their last text is
/// the chapter.
fn edits_so_far() -> Script {
    let steps = vec![
        edit_step(1, 4, COLLEAGUE_NAME, "2025-09-04T09:10:00Z"),
        edit_step(5, 9, USER_NAME, "2025-09-04T14:35:00Z"),
        edit_step(10, 12, COLLEAGUE_NAME, "2025-09-05T11:20:00Z"),
        edit_step(13, 15, USER_NAME, "2025-09-08T08:12:00Z"),
    ];
    let now = book_text(FIRST_LECTURE);
    let third = now.replacen("quick and ready", "quick", 1);
    let second = third.replacen("a liquid or solid", "a solid", 1);
    prepared([
        Message::Pane(Pane::History),
        Message::History(HistoryMessage::Loaded(Ok(revisions()))),
        Message::History(HistoryMessage::OpenEdits),
        Message::History(HistoryMessage::EditsLoaded(Ok(steps))),
        edit_text(15, &now),
        edit_text(12, &third),
        edit_text(9, &second),
        edit_text(4, &second.replacen("I am obliged to", "I must", 1)),
    ])
}

fn edits_script() -> Script {
    let slide = |place| Message::History(HistoryMessage::Slide(place));
    edits_so_far()
        .films()
        .wait(350)
        .tell(slide(2))
        .wait(850)
        .tell(slide(1))
}

/// The text after an older step comes back as suggestions.
fn restore_script() -> Script {
    edits_so_far()
        .tell(Message::History(HistoryMessage::Slide(2)))
        .films()
        .wait(500)
        .tell(Message::History(HistoryMessage::Restore))
}

fn proof(id: u128, title: &str, comments: i64) -> Proof {
    Proof {
        id: Uuid::from_u128(id),
        project_id: BOOK,
        title: title.to_owned(),
        created_by: None,
        created_by_name: USER_NAME.to_owned(),
        created_at: at(MORNING),
        expires_at: at("2025-10-08T08:30:00Z"),
        open: true,
        page_count: 158,
        comment_count: comments,
    }
}

fn proofs_with(list: Vec<Proof>) -> Script {
    prepared([
        Message::SelectWorkspace(Workspace::Publish),
        Message::Proofs(ProofsMessage::Loaded(Ok(list))),
    ])
    .moves(window(600.0, 400.0), 0)
    .scrolls(600.0, 100)
}

/// The address has an invented server and an invented key.
fn link_script() -> Script {
    let made = Link {
        proof: Uuid::from_u128(72),
        address: "https://books.example/proofs/pwp_3kq8v2m7x4c9".to_owned(),
    };
    let title = |words: &str| Message::Proofs(ProofsMessage::Title(words.to_owned()));
    proofs_with(vec![proof(71, "Second proof", 2)])
        .tell(title("Third"))
        .films()
        .wait(200)
        .tell(title("Third proof"))
        .wait(300)
        .tell(Message::Proofs(ProofsMessage::Made(Ok(made))))
        .wait(50)
        .scrolls(150.0, 300)
}

fn details_script() -> Script {
    let set = |field, words: &str| Message::Details(DetailsMessage::Set(field, words.to_owned()));
    prepared([
        Message::SelectWorkspace(Workspace::Publish),
        Message::Publish(PublishMessage::Details),
    ])
    .films()
    .wait(250)
    .tell(set(DetailsField::Publisher, TEAM_NAME))
    .wait(300)
    .tell(set(DetailsField::Isbn, ISBN))
    .wait(300)
    .tell(set(DetailsField::Subjects, "Chemistry, Combustion"))
}
