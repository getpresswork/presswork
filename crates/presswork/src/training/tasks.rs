//! Tasks and the calendar: a new task, its person and its day, the calendar, and the board.

use std::path::Path;

use iced::keyboard::Modifiers;
use iced::keyboard::key::Named;
use jiff::ToSpan;
use presswork_api::{Task as ProjectTask, TaskState};

use super::Course;
use super::book::{TITLE, lecture, team_book};
use crate::app::{App, Message, send};
use crate::film::{Stage, Target};
use crate::film_colleague::COLLEAGUE;
use crate::film_team::{TODAY, members, task};
use crate::task_list::Message as TaskMessage;

const TASK: &str = "Write the captions";
const TASKS: [(&str, TaskState, i8); 5] = [
    ("Scan the engravings", TaskState::Done, 3),
    ("Check the tables", TaskState::InProgress, 10),
    ("Index the lectures", TaskState::ToDo, 11),
    ("Proof the cover", TaskState::ToDo, 17),
    ("Order the paper", TaskState::ToDo, 24),
];
/// The days between the first day of the new task and its second one.
const LATER: i32 = 3;

pub(super) fn stage() -> Stage {
    let text = lecture("I purpose, in return", "physical phenomena of a candle.");
    let mut stage = team_book(&format!("= {TITLE}\n\n{text}\n"), &[]);
    let tasks = (1..)
        .zip(TASKS)
        .map(|(id, (title, state, day))| task(id, title, state, day));
    for message in [
        TaskMessage::Loaded(Ok(tasks.collect())),
        TaskMessage::MembersLoaded(Ok(members())),
    ] {
        send(&mut stage.app, Message::Tasks(message));
    }
    stage.app.stand_on_day(TODAY);
    stage
}

/// The server gives the new task a number.
fn add(app: &mut App) {
    let added = ProjectTask {
        assignee_id: None,
        due_date: None,
        ..task(6, TASK, TaskState::ToDo, 1)
    };
    send(app, Message::Tasks(TaskMessage::Added(Ok(added))));
}

pub(super) fn course(course: Course, _: &Path) -> Course {
    let new = || Target::Field(course.name("tasks-placeholder"));
    let (new, list) = (new(), [new(), Target::Words(TASKS[0].0.to_owned())]);
    let person = course.control("tasks-assign");
    let details = ["tasks-assign", "tasks-due-remove", "tasks-comments"];
    let details = details.map(|id| course.words(id));
    let title = || Target::Words(TASK.to_owned());
    let week = TODAY.checked_add(1.week()).unwrap();
    let later = week.checked_add(LATER.days()).unwrap();
    let day = Target::Words(later.day().to_string());
    let month = [course.words("weekday-1"), Target::Words("26".to_owned())];
    let started = Target::Near {
        words: course.name("tasks-in-progress"),
        x: 0.0,
        y: 60.0,
    };
    let columns = ["tasks-to-do", "tasks-done"].map(|id| course.words(id));
    course
        .says("Click **{workspace-plan}**. It shows the tasks for your book.")
        .clicks_on("workspace-plan")
        .says("Write a new task, and push [Enter].")
        .near(list)
        .clicks(new)
        .writes(TASK)
        .pushes(Named::Enter.into(), Modifiers::empty())
        .with(|script| script.works(add))
        .says("Click the task to see its details.")
        .clicks(title())
        .says("In **{tasks-assign}**, select a person of your team.")
        .near(details)
        .clicks(person)
        .chooses(Some(COLLEAGUE))
        .says("The task also needs a day. Click **{tasks-due-week}**.")
        .clicks_on("tasks-due-week")
        .says("Close the details, and click **{tasks-calendar}**.")
        .far()
        .clicks(Target::Id("task-hide"))
        .clicks_on("tasks-calendar")
        .says("Each task is on its day. Drag a task to a different day to change its date.")
        .near(month)
        .drags(title(), day)
        .says("Click **{tasks-board}**. It has a column for each state of a task.")
        .far()
        .clicks_on("tasks-board")
        .says("When the work starts, drag the task to **{tasks-in-progress}**.")
        .near(columns.into_iter().chain([title()]))
        .drags(title(), started)
        .waits(1000)
}
