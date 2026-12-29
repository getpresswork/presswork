use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, space};
use iced::{Element, Fill, Task};
use jiff::civil::Date;
use presswork_api::{AssignedTask, Task as ProjectTask, TaskChange, TaskState};
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::text;
use presswork_ui::widget::{checkbox, scrollable};
use presswork_ui::{font, font_size, line_height, space as gap};
use uuid::Uuid;

use crate::dates;
use crate::i18n::{FluentArgs, Localizer};
use crate::offline_queue::{self, Change, Sent, Unsent};
use crate::server_dialog::{Connection, Problem, problem, problem_text};
use crate::task_list::LIST_WIDTH;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 7] = [
    "your-tasks-title",
    "your-tasks-project",
    "your-tasks-empty",
    "your-tasks-late",
    "your-tasks-today",
    "your-tasks-due",
    "your-tasks-old-server",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Date, Result<Vec<AssignedTask>, Problem>),
    Toggle(Uuid),
    Open(Uuid),
    Changed(Uuid, TaskState, Result<ProjectTask, Problem>),
    Queued(Unsent),
}

#[derive(Debug, Default)]
pub(crate) struct YourTasks {
    tasks: Option<Vec<AssignedTask>>,
    today: Date,
    problem: Option<Problem>,
}

impl YourTasks {
    pub(crate) fn load(connection: &Connection) -> Task<Message> {
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move { api.assigned_tasks(&token).await.map_err(problem) },
            |result| Message::Loaded(jiff::ZonedDateTime::now().date(), result),
        )
    }

    pub(crate) fn update(
        &mut self,
        message: Message,
        connection: &Connection,
    ) -> (Task<Message>, Option<AssignedTask>) {
        match message {
            Message::Loaded(today, Ok(tasks)) => {
                self.today = today;
                self.tasks = Some(tasks);
                self.problem = None;
            }
            Message::Loaded(_, Err(problem)) => self.problem = Some(problem),
            Message::Toggle(id) => return (self.toggle(id, connection), None),
            Message::Open(id) => return (Task::none(), self.find(id).cloned()),
            Message::Changed(_, _, Ok(task)) => self.changed(&task),
            Message::Changed(id, previous, Err(problem)) => {
                if let Some(assigned) = self.find_mut(id) {
                    assigned.task.state = previous;
                }
                self.problem = Some(problem);
            }
            Message::Queued(_) => {}
        }
        (Task::none(), None)
    }

    fn find(&self, id: Uuid) -> Option<&AssignedTask> {
        self.tasks
            .iter()
            .flatten()
            .find(|assigned| assigned.task.id == id)
    }

    fn find_mut(&mut self, id: Uuid) -> Option<&mut AssignedTask> {
        self.tasks
            .iter_mut()
            .flatten()
            .find(|assigned| assigned.task.id == id)
    }

    fn toggle(&mut self, id: Uuid, connection: &Connection) -> Task<Message> {
        let Some(assigned) = self.find_mut(id) else {
            return Task::none();
        };
        let previous = assigned.task.state;
        let state = if previous == TaskState::Done {
            TaskState::ToDo
        } else {
            TaskState::Done
        };
        assigned.task.state = state;
        self.problem = None;
        let change = TaskChange {
            state: Some(state),
            ..TaskChange::default()
        };
        offline_queue::request(
            connection,
            Change::EditTask { task: id, change },
            move |result| Message::Changed(id, previous, Sent::task(result)),
            Message::Queued,
        )
    }

    pub(crate) fn changed(&mut self, task: &ProjectTask) {
        let Some(tasks) = &mut self.tasks else {
            return;
        };
        tasks
            .retain(|known| known.task.id != task.id || known.task.assignee_id == task.assignee_id);
        if let Some(known) = tasks.iter_mut().find(|known| known.task.id == task.id) {
            known.task = task.clone();
        }
    }

    pub(crate) fn removed(&mut self, task: Uuid) {
        if let Some(tasks) = &mut self.tasks {
            tasks.retain(|known| known.task.id != task);
        }
    }

    fn several_organizations(&self) -> bool {
        let mut organizations = self
            .tasks
            .iter()
            .flatten()
            .map(|assigned| assigned.organization_id);
        organizations
            .next()
            .is_some_and(|first| organizations.any(|other| other != first))
    }

    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let mut content = column![
            text(localizer.text("your-tasks-title"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::TITLE)
                .line_height(line_height::TITLE),
        ]
        .spacing(gap::M);
        if let Some(problem) = &self.problem {
            let words = match problem {
                Problem::Status(404 | 405) => localizer.text("your-tasks-old-server"),
                other => problem_text(other, localizer),
            };
            content = content.push(
                text(words)
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        match &self.tasks {
            None if self.problem.is_some() => {}
            None => {
                let rows = skeleton(6)
                    .lines(2)
                    .padding([gap::XS, gap::S])
                    .gap(gap::XXS);
                content = content.push(rows.view());
            }
            Some(tasks) if tasks.is_empty() => {
                content =
                    content.push(text(localizer.text("your-tasks-empty")).style(style::muted));
            }
            Some(tasks) => {
                let several = self.several_organizations();
                let entries = tasks
                    .iter()
                    .map(|assigned| self.entry(assigned, several, localizer));
                content = content.push(scrollable(column(entries).spacing(gap::XXS)).height(Fill));
            }
        }
        container(content.width(LIST_WIDTH))
            .center_x(Fill)
            .padding(gap::XL)
            .height(Fill)
            .style(style::page)
            .into()
    }

    fn entry<'a>(
        &self,
        assigned: &'a AssignedTask,
        several: bool,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let task = &assigned.task;
        let id = task.id;
        let mut place = assigned.project_name.clone();
        if several {
            place = format!("{} · {place}", assigned.organization_name);
        }
        if task.number > 0 {
            place = format!("{place} · #{}", task.number);
        }
        let mut line = row![
            column![
                text(task.title.as_str()),
                text(place).size(font_size::SMALL).style(style::muted),
            ]
            .spacing(gap::XXS)
            .width(Fill),
        ]
        .spacing(gap::M)
        .align_y(Vertical::Center);
        if task.state == TaskState::InProgress {
            line = line.push(
                text(localizer.text("tasks-in-progress"))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Info)),
            );
        }
        if let Some((words, tone)) = due_text(task, self.today, localizer) {
            line = line.push(text(words).size(font_size::SMALL).style(style::tone(tone)));
        }
        row![
            checkbox(task.state == TaskState::Done).on_toggle(move |_| Message::Toggle(id)),
            button(line)
                .padding([gap::XS, gap::S])
                .width(Fill)
                .style(style::list_item(false))
                .on_press(Message::Open(id)),
            space::horizontal().width(gap::S),
        ]
        .spacing(gap::XS)
        .align_y(Vertical::Center)
        .into()
    }
}

pub(crate) fn due_text(
    task: &ProjectTask,
    today: Date,
    localizer: &Localizer,
) -> Option<(String, Tone)> {
    let date = task.due_date?;
    let mut args = FluentArgs::new();
    args.set("date", dates::day(date, today));
    let open = task.state != TaskState::Done;
    Some(if open && date < today {
        (localizer.format("your-tasks-late", &args), Tone::Danger)
    } else if open && date == today {
        (localizer.text("your-tasks-today"), Tone::Accent)
    } else {
        (localizer.format("your-tasks-due", &args), Tone::Neutral)
    })
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use jiff::Timestamp;
    use jiff::civil::date;
    use presswork_client::Api;

    use super::*;
    use crate::testing::{Route, run_task, serve, waits};

    const COVER: Uuid = Uuid::from_u128(5);
    const SHEETS: Uuid = Uuid::from_u128(6);
    const TITLE: Uuid = Uuid::from_u128(7);
    const ANN: Uuid = Uuid::from_u128(11);

    fn connection_to(server: &str) -> Connection {
        Connection {
            api: Api::new(server).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn connection() -> Connection {
        connection_to("https://press.example.com")
    }

    fn assigned(id: Uuid, project: &str, title: &str, due: Option<Date>) -> AssignedTask {
        AssignedTask {
            organization_id: Uuid::from_u128(1),
            organization_name: "Field Press".to_owned(),
            project_name: project.to_owned(),
            task: ProjectTask {
                id,
                project_id: Uuid::from_u128(2),
                title: title.to_owned(),
                description: String::new(),
                state: TaskState::ToDo,
                assignee_id: Some(ANN),
                due_date: due,
                created_by: None,
                created_at: Timestamp::UNIX_EPOCH,
                updated_at: Timestamp::UNIX_EPOCH,
                number: 7,
                comment_count: 0,
            },
        }
    }

    fn sample() -> Vec<AssignedTask> {
        vec![
            assigned(
                COVER,
                "Field Notes",
                "Proof the cover",
                Some(date(2026, 12, 18)),
            ),
            assigned(
                SHEETS,
                "Spring List",
                "Sew the sheets",
                Some(date(2026, 12, 20)),
            ),
            assigned(TITLE, "Spring List", "Find a title", None),
        ]
    }

    fn loaded(today: Date) -> YourTasks {
        let mut list = YourTasks::default();
        let _ = list.update(Message::Loaded(today, Ok(sample())), &connection());
        list
    }

    fn shows(list: &YourTasks, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(list.view(&localizer)).find(words).is_ok()
    }

    #[test]
    fn each_text_of_your_tasks_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_list_shows_each_task_with_its_project() {
        let list = loaded(date(2026, 12, 1));

        for words in [
            "Your tasks",
            "Proof the cover",
            "Field Notes · #7",
            "Sew the sheets",
            "Spring List · #7",
            "Due 20 December",
        ] {
            assert!(shows(&list, words), "{words} is not in the list");
        }
    }

    #[test]
    fn a_late_task_and_a_task_for_today_show_it() {
        let list = loaded(date(2026, 12, 20));

        assert!(shows(&list, "Late · 18 December"));
        assert!(shows(&list, "Due today"));
    }

    #[test]
    fn a_done_task_is_not_late() {
        let mut list = loaded(date(2026, 12, 20));

        let _ = list.update(Message::Toggle(COVER), &connection());

        assert!(shows(&list, "Due 18 December"));
        assert!(!shows(&list, "Late · 18 December"));
        assert_eq!(list.find(COVER).unwrap().task.state, TaskState::Done);
        let _ = list.update(Message::Toggle(COVER), &connection());
        assert_eq!(list.find(COVER).unwrap().task.state, TaskState::ToDo);
    }

    #[test]
    fn a_click_on_a_task_opens_it() {
        let mut list = loaded(date(2026, 12, 1));
        let localizer = Localizer::english();
        let mut ui = simulator(list.view(&localizer));
        ui.click("Sew the sheets").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            matches!(messages.as_slice(), [Message::Open(SHEETS)]),
            "{messages:?}"
        );

        let (_, opened) = list.update(Message::Open(SHEETS), &connection());

        assert_eq!(opened.unwrap().project_name, "Spring List");
    }

    #[test]
    fn the_organization_shows_only_when_there_are_several() {
        let mut list = loaded(date(2026, 12, 1));
        assert!(!shows(&list, "Field Press · Field Notes · #7"));
        let mut tasks = sample();
        tasks[1].organization_id = Uuid::from_u128(99);
        tasks[1].organization_name = "Binders Guild".to_owned();

        let _ = list.update(Message::Loaded(date(2026, 12, 1), Ok(tasks)), &connection());

        assert!(shows(&list, "Field Press · Field Notes · #7"));
        assert!(shows(&list, "Binders Guild · Spring List · #7"));
    }

    #[test]
    fn a_task_that_goes_to_a_different_person_leaves_the_list() {
        let mut list = loaded(date(2026, 12, 1));
        let mut cover = sample()[0].task.clone();
        cover.state = TaskState::InProgress;
        list.changed(&cover);
        assert!(shows(&list, "In progress"));

        cover.assignee_id = Some(Uuid::from_u128(12));
        list.changed(&cover);

        assert!(!shows(&list, "Proof the cover"));
        assert!(shows(&list, "Sew the sheets"));
    }

    #[test]
    fn a_person_without_tasks_sees_it() {
        let mut list = YourTasks::default();
        assert!(waits(list.view(&Localizer::english())));

        let _ = list.update(
            Message::Loaded(date(2026, 12, 1), Ok(Vec::new())),
            &connection(),
        );

        assert!(shows(&list, "You have no open tasks."));
    }

    #[test]
    fn a_refused_change_opens_only_that_task_again_and_shows_the_problem() {
        const REFUSED: &str = "You do not have the permission for this function.";
        let server = serve(vec![
            Route::json(
                &format!("PATCH /api/v1/tasks/{COVER}"),
                &serde_json::json!({ "code": "forbidden", "message": REFUSED }),
            )
            .status(403),
        ]);
        let mut list = loaded(date(2026, 12, 1));

        let _ = list.update(Message::Toggle(SHEETS), &connection());
        let (task, _) = list.update(Message::Toggle(COVER), &connection_to(&server));
        for message in run_task(task) {
            let _ = list.update(message, &connection());
        }

        assert!(shows(&list, REFUSED));
        assert_eq!(list.find(COVER).unwrap().task.state, TaskState::ToDo);
        assert_eq!(list.find(SHEETS).unwrap().task.state, TaskState::Done);
    }

    #[test]
    fn an_older_server_asks_for_an_update() {
        let server = serve(Vec::new());
        let mut list = YourTasks::default();

        for message in run_task(YourTasks::load(&connection_to(&server))) {
            let _ = list.update(message, &connection());
        }

        assert!(shows(
            &list,
            "This server cannot list your tasks. Update the server to the newest version."
        ));
        assert!(!waits(list.view(&Localizer::english())));
    }

    #[test]
    fn the_tasks_come_from_the_server() {
        let server = serve(vec![Route::json(
            "GET /api/v1/tasks",
            &serde_json::to_value(sample()).unwrap(),
        )]);
        let mut list = YourTasks::default();

        for message in run_task(YourTasks::load(&connection_to(&server))) {
            let _ = list.update(message, &connection());
        }

        assert!(shows(&list, "Find a title"));
    }
}
