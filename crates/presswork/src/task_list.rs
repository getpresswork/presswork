use iced::alignment::Vertical;
use iced::widget::{button, checkbox, column, container, row, scrollable, space, text, text_input};
use iced::{Element, Fill, Task};
use jiff::civil::Date;
use presswork_api::{Member, NewTask, Patch, Task as ProjectTask, TaskChange, TaskState};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::small_button;
use presswork_ui::{font, font_size, space as gap};
use uuid::Uuid;

use crate::admin_panel::{Choice, choose};
use crate::i18n::{FluentArgs, Localizer};
use crate::offline_queue::{self, Change, Sent};
use crate::server_dialog::{Connection, Problem, problem, problem_text};

pub(crate) const LIST_WIDTH: f32 = 640.0;
const DATE_WIDTH: f32 = 120.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 17] = [
    "tasks-title",
    "tasks-loading",
    "tasks-empty",
    "tasks-placeholder",
    "tasks-add",
    "tasks-in-progress",
    "tasks-to-do",
    "tasks-done",
    "tasks-edit",
    "tasks-close",
    "tasks-assign",
    "tasks-nobody",
    "tasks-state",
    "tasks-due",
    "tasks-due-placeholder",
    "tasks-due-set",
    "tasks-due-invalid",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Result<Vec<ProjectTask>, Problem>),
    MembersLoaded(Result<Vec<Member>, Problem>),
    Toggle(Uuid),
    Edit(Uuid),
    Assign(Uuid, Option<Uuid>),
    SetState(Uuid, TaskState),
    DueDraft(String),
    SetDue,
    Changed(Result<ProjectTask, Problem>),
    Draft(String),
    Add,
    Added(Result<ProjectTask, Problem>),
    Queued(Change),
}

#[derive(Debug)]
pub(crate) struct TaskList {
    project: Uuid,
    name: String,
    organization: Option<Uuid>,
    tasks: Option<Vec<ProjectTask>>,
    members: Vec<Member>,
    draft: String,
    editing: Option<Uuid>,
    wanted: Option<Uuid>,
    due_draft: String,
    due_invalid: bool,
    problem: Option<Problem>,
}

fn patch<T>(value: &mut Option<T>, change: Patch<T>) {
    match change {
        Patch::Keep => {}
        Patch::Clear => *value = None,
        Patch::Set(new) => *value = Some(new),
    }
}

impl TaskList {
    pub(crate) fn new(project: Uuid, name: String, organization: Option<Uuid>) -> Self {
        Self {
            project,
            name,
            organization,
            tasks: None,
            members: Vec::new(),
            draft: String::new(),
            editing: None,
            wanted: None,
            due_draft: String::new(),
            due_invalid: false,
            problem: None,
        }
    }

    pub(crate) fn project(&self) -> Uuid {
        self.project
    }

    pub(crate) fn reveal(&mut self, task: Uuid) {
        self.wanted = Some(task);
    }

    fn task(&self, id: Uuid) -> Option<&ProjectTask> {
        self.tasks.iter().flatten().find(|task| task.id == id)
    }

    #[cfg(test)]
    pub(crate) fn state_of(&self, task: Uuid) -> Option<TaskState> {
        self.task(task).map(|task| task.state)
    }

    pub(crate) fn load(&self, connection: &Connection) -> Task<Message> {
        let Connection { api, token, .. } = connection.clone();
        let project = self.project;
        let tasks = Task::perform(
            async move { api.tasks(&token, project).await.map_err(problem) },
            Message::Loaded,
        );
        let Some(organization) = self.organization else {
            return tasks;
        };
        let Connection { api, token, .. } = connection.clone();
        let members = Task::perform(
            async move { api.members(&token, organization).await.map_err(problem) },
            Message::MembersLoaded,
        );
        Task::batch([tasks, members])
    }

    pub(crate) fn update(&mut self, message: Message, connection: &Connection) -> Task<Message> {
        match message {
            Message::Loaded(Ok(tasks)) => {
                self.tasks = Some(tasks);
                if let Some(task) = self.wanted.take() {
                    self.open(task);
                }
            }
            Message::MembersLoaded(Ok(members)) => self.members = members,
            Message::Loaded(Err(problem))
            | Message::MembersLoaded(Err(problem))
            | Message::Added(Err(problem)) => self.problem = Some(problem),
            Message::Toggle(id) => return self.toggle(id, connection),
            Message::Edit(id) => {
                if self.editing == Some(id) {
                    self.editing = None;
                } else {
                    self.open(id);
                }
            }
            Message::Assign(id, assignee) => {
                let change = TaskChange {
                    assignee_id: assignee.map_or(Patch::Clear, Patch::Set),
                    ..TaskChange::default()
                };
                return self.change(id, change, connection);
            }
            Message::SetState(id, state) => return self.set_state(id, state, connection),
            Message::DueDraft(draft) => {
                self.due_draft = draft;
                self.due_invalid = false;
            }
            Message::SetDue => return self.set_due(connection),
            Message::Changed(Ok(task)) => self.replace(task),
            Message::Changed(Err(problem)) => {
                self.problem = Some(problem);
                return self.load(connection);
            }
            Message::Draft(draft) => self.draft = draft,
            Message::Add => return self.add(connection),
            Message::Added(Ok(task)) => {
                self.changed(task);
                self.draft.clear();
            }
            Message::Queued(Change::NewTask { .. }) => self.draft.clear(),
            Message::Queued(_) => {}
        }
        Task::none()
    }

    fn open(&mut self, id: Uuid) {
        self.due_draft = self
            .task(id)
            .and_then(|task| task.due_date)
            .map_or_default(|date| date.to_string());
        self.due_invalid = false;
        self.editing = Some(id);
    }

    fn toggle(&mut self, id: Uuid, connection: &Connection) -> Task<Message> {
        let state = match self.task(id).map(|task| task.state) {
            Some(TaskState::Done) => TaskState::ToDo,
            Some(_) => TaskState::Done,
            None => return Task::none(),
        };
        self.set_state(id, state, connection)
    }

    fn set_state(&mut self, id: Uuid, state: TaskState, connection: &Connection) -> Task<Message> {
        let change = TaskChange {
            state: Some(state),
            ..TaskChange::default()
        };
        self.change(id, change, connection)
    }

    fn set_due(&mut self, connection: &Connection) -> Task<Message> {
        let Some(id) = self.editing else {
            return Task::none();
        };
        let typed = self.due_draft.trim();
        let due_date = if typed.is_empty() {
            Patch::Clear
        } else if let Ok(date) = typed.parse::<Date>() {
            Patch::Set(date)
        } else {
            self.due_invalid = true;
            return Task::none();
        };
        let change = TaskChange {
            due_date,
            ..TaskChange::default()
        };
        self.change(id, change, connection)
    }

    fn change(&mut self, id: Uuid, change: TaskChange, connection: &Connection) -> Task<Message> {
        let Some(task) = self.tasks.iter_mut().flatten().find(|task| task.id == id) else {
            return Task::none();
        };
        if let Some(state) = change.state {
            task.state = state;
        }
        patch(&mut task.assignee_id, change.assignee_id);
        patch(&mut task.due_date, change.due_date);
        self.problem = None;
        offline_queue::request(
            connection,
            Change::EditTask { task: id, change },
            |result| Message::Changed(Sent::task(result)),
            Message::Queued,
        )
    }

    pub(crate) fn changed(&mut self, task: ProjectTask) {
        if task.project_id != self.project {
            return;
        }
        let Some(tasks) = &mut self.tasks else {
            return;
        };
        match tasks.iter_mut().find(|known| known.id == task.id) {
            Some(known) => *known = task,
            None => tasks.push(task),
        }
    }

    fn replace(&mut self, task: ProjectTask) {
        if let Some(known) = self
            .tasks
            .as_mut()
            .and_then(|tasks| tasks.iter_mut().find(|known| known.id == task.id))
        {
            *known = task;
        }
    }

    fn add(&mut self, connection: &Connection) -> Task<Message> {
        let title = self.draft.trim().to_owned();
        if title.is_empty() {
            return Task::none();
        }
        self.problem = None;
        let change = Change::NewTask {
            project: self.project,
            task: NewTask {
                title,
                ..NewTask::default()
            },
        };
        offline_queue::request(
            connection,
            change,
            |result| Message::Added(Sent::task(result)),
            Message::Queued,
        )
    }

    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        args.set("project", self.name.clone());
        let ready = !self.draft.trim().is_empty();
        let add = row![
            text_input(&localizer.text("tasks-placeholder"), &self.draft)
                .on_input(Message::Draft)
                .on_submit(Message::Add)
                .padding([gap::XS + gap::XXS, gap::S])
                .style(style::field),
            button(text(localizer.text("tasks-add")))
                .padding([gap::XS + gap::XXS, gap::M])
                .style(style::primary)
                .on_press_maybe(ready.then_some(Message::Add)),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let mut content = column![
            text(localizer.format("tasks-title", &args))
                .font(font::UI_SEMIBOLD)
                .size(font_size::TITLE),
            add,
        ]
        .spacing(gap::M);
        if let Some(problem) = &self.problem {
            content = content.push(
                text(problem_text(problem, localizer))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        let list: Element<'a, Message> = match &self.tasks {
            None => text(localizer.text("tasks-loading"))
                .style(style::muted)
                .into(),
            Some(tasks) if tasks.is_empty() => text(localizer.text("tasks-empty"))
                .style(style::muted)
                .into(),
            Some(tasks) => scrollable(
                column(tasks.iter().map(|task| self.entry(task, localizer))).spacing(gap::XXS),
            )
            .height(Fill)
            .into(),
        };
        container(content.push(list).width(LIST_WIDTH))
            .center_x(Fill)
            .padding(gap::XL)
            .height(Fill)
            .style(style::page)
            .into()
    }

    fn entry<'a>(&'a self, task: &'a ProjectTask, localizer: &Localizer) -> Element<'a, Message> {
        let line = self.line(task, localizer);
        if self.editing != Some(task.id) {
            return container(line).padding([gap::XS, gap::S]).into();
        }
        container(column![line, self.details(task, localizer)].spacing(gap::S))
            .padding([gap::XS, gap::S])
            .style(style::popup)
            .into()
    }

    fn line<'a>(&'a self, task: &'a ProjectTask, localizer: &Localizer) -> Element<'a, Message> {
        let id = task.id;
        let mut line = row![
            checkbox(task.state == TaskState::Done)
                .label(task.title.as_str())
                .spacing(gap::S)
                .on_toggle(move |_| Message::Toggle(id)),
        ]
        .spacing(gap::M)
        .align_y(Vertical::Center);
        if task.number > 0 {
            line = line.push(text(format!("#{}", task.number)).style(style::muted));
        }
        line = line.push(space::horizontal());
        if task.state == TaskState::InProgress {
            line = line.push(
                text(localizer.text("tasks-in-progress"))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Info)),
            );
        }
        let assignee = self
            .members
            .iter()
            .find(|member| Some(member.id) == task.assignee_id);
        if let Some(member) = assignee {
            line = line.push(
                text(member.name.as_str())
                    .size(font_size::SMALL)
                    .font(font::UI_MEDIUM),
            );
        }
        if let Some(due) = task.due_date {
            line = line.push(
                text(due.to_string())
                    .size(font_size::SMALL)
                    .style(style::muted),
            );
        }
        let label = if self.editing == Some(id) {
            "tasks-close"
        } else {
            "tasks-edit"
        };
        line.push(
            button(text(localizer.text(label)).size(font_size::SMALL))
                .padding([gap::XXS, gap::S])
                .style(style::ghost)
                .on_press(Message::Edit(id)),
        )
        .into()
    }

    fn people(&self, localizer: &Localizer) -> Vec<Choice<Option<Uuid>>> {
        std::iter::once(Choice {
            value: None,
            name: localizer.text("tasks-nobody"),
        })
        .chain(self.members.iter().map(|member| Choice {
            value: Some(member.id),
            name: member.name.clone(),
        }))
        .collect()
    }

    fn details<'a>(&'a self, task: &'a ProjectTask, localizer: &Localizer) -> Element<'a, Message> {
        let id = task.id;
        let people = self.people(localizer);
        let person = people
            .iter()
            .find(|choice| choice.value == task.assignee_id)
            .cloned();
        let states: Vec<Choice<TaskState>> = [
            (TaskState::ToDo, "tasks-to-do"),
            (TaskState::InProgress, "tasks-in-progress"),
            (TaskState::Done, "tasks-done"),
        ]
        .into_iter()
        .map(|(value, name)| Choice {
            value,
            name: localizer.text(name),
        })
        .collect();
        let state = states
            .iter()
            .find(|choice| choice.value == task.state)
            .cloned();
        let due = row![
            text_input(&localizer.text("tasks-due-placeholder"), &self.due_draft)
                .on_input(Message::DueDraft)
                .on_submit(Message::SetDue)
                .size(font_size::SMALL)
                .width(DATE_WIDTH)
                .padding([gap::XS, gap::S])
                .style(style::field),
            small_button(localizer.text("tasks-due-set"), style::secondary)
                .on_press(Message::SetDue),
        ]
        .spacing(gap::XS)
        .align_y(Vertical::Center);
        let fields = row![
            field(
                localizer.text("tasks-assign"),
                choose(people, person, move |choice| {
                    Message::Assign(id, choice.value)
                }),
            ),
            field(
                localizer.text("tasks-state"),
                choose(states, state, move |choice| {
                    Message::SetState(id, choice.value)
                }),
            ),
            field(localizer.text("tasks-due"), due.into()),
        ]
        .spacing(gap::L);
        let mut details = column![fields].spacing(gap::XS);
        if self.due_invalid {
            details = details.push(
                text(localizer.text("tasks-due-invalid"))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        details.into()
    }
}

fn field(label: String, control: Element<'_, Message>) -> Element<'_, Message> {
    column![
        text(label).size(font_size::SMALL).style(style::muted),
        control
    ]
    .spacing(gap::XXS)
    .into()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use jiff::Timestamp;
    use jiff::civil::date;
    use presswork_api::{Task as ProjectTask, TaskState};
    use presswork_client::Api;
    use uuid::Uuid;

    use super::*;
    use crate::i18n::Localizer;
    use crate::server_dialog::{Connection, Problem};

    const NOTES: Uuid = Uuid::from_u128(2);
    const COVER: Uuid = Uuid::from_u128(5);
    const PAPER: Uuid = Uuid::from_u128(6);

    fn connection() -> Connection {
        Connection {
            api: Api::new("https://press.example.com").unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn task(id: Uuid, title: &str, state: TaskState) -> ProjectTask {
        ProjectTask {
            id,
            project_id: NOTES,
            title: title.to_owned(),
            description: String::new(),
            state,
            assignee_id: None,
            due_date: Some(date(2026, 11, 23)),
            created_by: None,
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
            number: 3,
        }
    }

    fn loaded() -> TaskList {
        let mut list = TaskList::new(NOTES, "Field Notes".to_owned(), None);
        let _ = list.update(
            Message::Loaded(Ok(vec![
                task(COVER, "Proof the cover", TaskState::ToDo),
                task(PAPER, "Order the paper", TaskState::Done),
            ])),
            &connection(),
        );
        list
    }

    fn shows(list: &TaskList, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(list.view(&localizer)).find(words).is_ok()
    }

    fn clicks(list: &TaskList, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(list.view(&localizer));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    #[test]
    fn each_text_of_the_list_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_list_shows_the_tasks_of_the_project() {
        let list = loaded();

        for words in [
            "Tasks · Field Notes",
            "Proof the cover",
            "Order the paper",
            "2026-11-23",
        ] {
            assert!(shows(&list, words), "{words} is not in the list");
        }
    }

    #[test]
    fn a_task_in_progress_shows_its_state() {
        let mut list = loaded();
        assert!(!shows(&list, "In progress"));

        let _ = list.update(
            Message::Loaded(Ok(vec![task(
                COVER,
                "Proof the cover",
                TaskState::InProgress,
            )])),
            &connection(),
        );

        assert!(shows(&list, "In progress"));
    }

    #[test]
    fn a_click_on_a_task_completes_it_at_once() {
        let mut list = loaded();

        let messages = clicks(&list, "Proof the cover");
        assert!(
            matches!(messages.as_slice(), [Message::Toggle(COVER)]),
            "{messages:?}"
        );
        let _ = list.update(Message::Toggle(COVER), &connection());

        assert_eq!(list.state_of(COVER), Some(TaskState::Done));
        let _ = list.update(Message::Toggle(PAPER), &connection());
        assert_eq!(list.state_of(PAPER), Some(TaskState::ToDo));
    }

    #[test]
    fn a_refused_change_shows_the_problem() {
        let mut list = loaded();
        let _ = list.update(Message::Toggle(COVER), &connection());

        let _ = list.update(
            Message::Changed(Err(Problem::Refused(
                "You do not have the permission for this function.".to_owned(),
            ))),
            &connection(),
        );

        assert!(shows(
            &list,
            "You do not have the permission for this function."
        ));
    }

    #[test]
    fn a_queued_task_clears_the_field_and_a_sent_task_comes_in_once() {
        let mut list = loaded();
        let _ = list.update(Message::Draft("Print".to_owned()), &connection());

        let _ = list.update(
            Message::Queued(Change::NewTask {
                project: NOTES,
                task: NewTask {
                    title: "Print".to_owned(),
                    ..NewTask::default()
                },
            }),
            &connection(),
        );
        assert!(clicks(&list, "Add").is_empty());
        let later = task(Uuid::from_u128(8), "Print", TaskState::ToDo);
        list.changed(later.clone());
        list.changed(later);
        list.changed(ProjectTask {
            project_id: Uuid::from_u128(99),
            ..task(Uuid::from_u128(9), "Elsewhere", TaskState::ToDo)
        });

        assert!(shows(&list, "Print"));
        assert!(!shows(&list, "Elsewhere"));
        assert_eq!(list.tasks.as_ref().unwrap().len(), 3);
    }

    #[test]
    fn add_waits_for_a_title_and_shows_the_new_task() {
        let mut list = loaded();
        assert!(clicks(&list, "Add").is_empty());

        let _ = list.update(
            Message::Draft(" Print the proofs ".to_owned()),
            &connection(),
        );
        assert!(matches!(clicks(&list, "Add").as_slice(), [Message::Add]));
        let _ = list.update(Message::Add, &connection());
        let _ = list.update(
            Message::Added(Ok(task(
                Uuid::from_u128(7),
                "Print the proofs",
                TaskState::ToDo,
            ))),
            &connection(),
        );

        assert!(shows(&list, "Print the proofs"));
        assert!(clicks(&list, "Add").is_empty());
    }

    #[test]
    fn an_empty_project_asks_for_the_first_task() {
        let mut list = TaskList::new(NOTES, "Field Notes".to_owned(), None);
        assert!(shows(&list, "Presswork gets the tasks."));

        let _ = list.update(Message::Loaded(Ok(Vec::new())), &connection());

        assert!(shows(
            &list,
            "This project has no tasks. Add the first task."
        ));
    }

    const ANN: Uuid = Uuid::from_u128(11);
    const BOB: Uuid = Uuid::from_u128(12);

    fn with_members() -> TaskList {
        let mut list = loaded();
        let member = |id: Uuid, name: &str| Member {
            id,
            name: name.to_owned(),
        };
        let _ = list.update(
            Message::MembersLoaded(Ok(vec![member(ANN, "Ann"), member(BOB, "Bob")])),
            &connection(),
        );
        list
    }

    #[test]
    fn a_task_shows_the_person_that_it_is_assigned_to() {
        let mut list = with_members();
        assert!(!shows(&list, "Bob"));

        let _ = list.update(Message::Assign(COVER, Some(BOB)), &connection());

        assert!(shows(&list, "Bob"));
        assert_eq!(list.task(COVER).unwrap().assignee_id, Some(BOB));
        let _ = list.update(Message::Assign(COVER, None), &connection());
        assert!(!shows(&list, "Bob"));
    }

    #[test]
    fn edit_opens_the_details_of_one_task() {
        let mut list = with_members();
        assert!(!shows(&list, "Assign to"));

        let messages = clicks(&list, "Edit");
        assert!(
            matches!(messages.as_slice(), [Message::Edit(COVER)]),
            "{messages:?}"
        );
        let _ = list.update(Message::Edit(COVER), &connection());

        for words in ["Assign to", "State", "Due date", "Set"] {
            assert!(shows(&list, words), "{words} is not in the details");
        }
        let people: Vec<String> = list
            .people(&Localizer::english())
            .into_iter()
            .map(|choice| choice.name)
            .collect();
        assert_eq!(people, ["Nobody", "Ann", "Bob"]);
        assert!(matches!(
            clicks(&list, "Close").as_slice(),
            [Message::Edit(COVER)]
        ));
        let _ = list.update(Message::Edit(COVER), &connection());
        assert!(!shows(&list, "Assign to"));
    }

    #[test]
    fn a_revealed_task_opens_when_the_tasks_arrive() {
        let mut list = TaskList::new(NOTES, "Field Notes".to_owned(), None);
        list.reveal(COVER);

        let _ = list.update(
            Message::Loaded(Ok(vec![task(COVER, "Proof the cover", TaskState::ToDo)])),
            &connection(),
        );

        assert!(shows(&list, "Assign to"));
        assert_eq!(list.due_draft, "2026-11-23");
    }

    #[test]
    fn a_task_can_go_into_progress() {
        let mut list = loaded();

        let _ = list.update(
            Message::SetState(COVER, TaskState::InProgress),
            &connection(),
        );

        assert!(shows(&list, "In progress"));
        let _ = list.update(Message::Toggle(COVER), &connection());
        assert_eq!(list.state_of(COVER), Some(TaskState::Done));
    }

    #[test]
    fn a_due_date_can_change_and_go_away() {
        let mut list = loaded();
        let _ = list.update(Message::Edit(COVER), &connection());
        assert_eq!(list.due_draft, "2026-11-23");

        let _ = list.update(Message::DueDraft(" 2026-12-24 ".to_owned()), &connection());
        assert!(matches!(clicks(&list, "Set").as_slice(), [Message::SetDue]));
        let _ = list.update(Message::SetDue, &connection());
        assert_eq!(list.task(COVER).unwrap().due_date, Some(date(2026, 12, 24)));

        let _ = list.update(Message::DueDraft(String::new()), &connection());
        let _ = list.update(Message::SetDue, &connection());
        assert_eq!(list.task(COVER).unwrap().due_date, None);
    }

    #[test]
    fn a_date_that_is_not_valid_changes_nothing_and_tells_the_form() {
        const INVALID: &str = "Write the date as year-month-day, for example 2026-12-24. \
                               Leave the field empty to remove the date.";
        let mut list = loaded();
        let _ = list.update(Message::Edit(COVER), &connection());

        let _ = list.update(Message::DueDraft("24 December".to_owned()), &connection());
        let _ = list.update(Message::SetDue, &connection());

        assert!(shows(&list, INVALID));
        assert_eq!(list.task(COVER).unwrap().due_date, Some(date(2026, 11, 23)));
        let _ = list.update(Message::DueDraft("2026-12-2".to_owned()), &connection());
        assert!(!shows(&list, INVALID));
    }
}
