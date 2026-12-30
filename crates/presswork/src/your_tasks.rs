use std::cmp::Ordering;

use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, space};
use iced::{Element, Fill, Padding, Task};
use jiff::civil::Date;
use presswork_api::{
    AssignedTask, AssignedTicket, Task as ProjectTask, TaskChange, TaskState, Ticket, TicketChange,
    TicketState,
};
use presswork_i18n::dates;
use presswork_ui::context_menu::Entry;
use presswork_ui::icon::Icon;
use presswork_ui::line::line;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::text;
use presswork_ui::widget::{checkbox, scrollable};
use presswork_ui::{font, font_size, line_height, space as gap};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::offline_queue::{self, Change, Sent, Unsent};
use crate::right_click;
use crate::server_dialog::{Connection, Problem, problem, problem_text};
use crate::task_list::LIST_WIDTH;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 10] = [
    "your-tasks-no-tasks",
    "your-tasks-no-ticket-list",
    "your-tasks-tickets",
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
    Loaded(Date, Result<Assigned, Problem>),
    Toggle(Uuid),
    Open(Uuid),
    Changed(Uuid, TaskState, Result<ProjectTask, Problem>),
    ToggleTicket(Uuid),
    OpenTicket(Uuid),
    Copy(String),
    TicketChanged(Uuid, TicketState, Result<Ticket, Problem>),
    Queued(Unsent),
}

/// The open work of a person: tasks of the plan, and tickets in the text.
#[derive(Debug, Clone, Default)]
pub(crate) struct Assigned {
    pub(crate) tasks: Vec<AssignedTask>,
    pub(crate) tickets: Vec<AssignedTicket>,
    /// An older server has no list of the tickets, so there can be tickets that do not show.
    pub(crate) lacks_tickets: bool,
}

pub(crate) enum Opened {
    Task(AssignedTask),
    Ticket(AssignedTicket),
}

#[derive(Debug, Default)]
pub(crate) struct YourTasks {
    assigned: Option<Assigned>,
    today: Date,
    problem: Option<Problem>,
}

impl YourTasks {
    pub(crate) fn load(connection: &Connection) -> Task<Message> {
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move {
                let tasks = api.assigned_tasks(&token).await.map_err(problem)?;
                match api.assigned_tickets(&token).await.map_err(problem) {
                    Err(Problem::Status(404 | 405)) => Ok(Assigned {
                        tasks,
                        lacks_tickets: true,
                        ..Assigned::default()
                    }),
                    tickets => Ok(Assigned {
                        tasks,
                        tickets: tickets?,
                        lacks_tickets: false,
                    }),
                }
            },
            |result| Message::Loaded(jiff::ZonedDateTime::now().date(), result),
        )
    }

    pub(crate) fn update(
        &mut self,
        message: Message,
        connection: &Connection,
    ) -> (Task<Message>, Option<Opened>) {
        match message {
            Message::Loaded(today, Ok(assigned)) => {
                self.today = today;
                self.assigned = Some(assigned);
                self.problem = None;
            }
            Message::Loaded(_, Err(problem)) => self.problem = Some(problem),
            Message::Toggle(id) => return (self.toggle(id, connection), None),
            Message::Open(id) => {
                return (Task::none(), self.find(id).cloned().map(Opened::Task));
            }
            Message::Changed(_, _, Ok(task)) => self.changed(&task),
            Message::Changed(id, previous, Err(problem)) => {
                if let Some(assigned) = self.find_mut(id) {
                    assigned.task.state = previous;
                }
                self.problem = Some(problem);
            }
            Message::ToggleTicket(id) => return (self.toggle_ticket(id, connection), None),
            Message::OpenTicket(id) => {
                let ticket = self.ticket_mut(id).cloned();
                return (Task::none(), ticket.map(Opened::Ticket));
            }
            Message::TicketChanged(_, _, Ok(ticket)) => self.ticket_changed(&ticket),
            Message::TicketChanged(id, previous, Err(problem)) => {
                if let Some(assigned) = self.ticket_mut(id) {
                    assigned.ticket.state = previous;
                }
                self.problem = Some(problem);
            }
            Message::Copy(words) => return (iced::clipboard::write(words), None),
            Message::Queued(_) => {}
        }
        (Task::none(), None)
    }

    fn find(&self, id: Uuid) -> Option<&AssignedTask> {
        self.assigned
            .iter()
            .flat_map(|assigned| &assigned.tasks)
            .find(|assigned| assigned.task.id == id)
    }

    fn find_mut(&mut self, id: Uuid) -> Option<&mut AssignedTask> {
        self.assigned
            .iter_mut()
            .flat_map(|assigned| &mut assigned.tasks)
            .find(|assigned| assigned.task.id == id)
    }

    fn ticket_mut(&mut self, id: Uuid) -> Option<&mut AssignedTicket> {
        self.assigned
            .iter_mut()
            .flat_map(|assigned| &mut assigned.tickets)
            .find(|assigned| assigned.ticket.id == id)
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

    fn toggle_ticket(&mut self, id: Uuid, connection: &Connection) -> Task<Message> {
        let Some(assigned) = self.ticket_mut(id) else {
            return Task::none();
        };
        let previous = assigned.ticket.state;
        let state = match previous {
            TicketState::Open => TicketState::Resolved,
            TicketState::Resolved => TicketState::Open,
        };
        assigned.ticket.state = state;
        self.problem = None;
        let change = TicketChange {
            state: Some(state),
            ..TicketChange::default()
        };
        offline_queue::request(
            connection,
            Change::EditTicket { ticket: id, change },
            move |result| Message::TicketChanged(id, previous, Sent::ticket(result)),
            Message::Queued,
        )
    }

    /// Follows a change of a ticket. A ticket for a different person leaves the list.
    pub(crate) fn ticket_changed(&mut self, ticket: &Ticket) {
        let Some(Assigned { tickets, .. }) = &mut self.assigned else {
            return;
        };
        let person = |ticket: &Ticket| ticket.assignee.as_ref().map(|person| person.id);
        tickets.retain(|known| {
            known.ticket.id != ticket.id || person(&known.ticket) == person(ticket)
        });
        if let Some(known) = tickets
            .iter_mut()
            .find(|known| known.ticket.id == ticket.id)
        {
            known.ticket = ticket.clone();
        }
    }

    pub(crate) fn changed(&mut self, task: &ProjectTask) {
        let Some(Assigned { tasks, .. }) = &mut self.assigned else {
            return;
        };
        tasks
            .retain(|known| known.task.id != task.id || known.task.assignee_id == task.assignee_id);
        if let Some(known) = tasks.iter_mut().find(|known| known.task.id == task.id) {
            known.task = task.clone();
        }
    }

    pub(crate) fn removed(&mut self, task: Uuid) {
        if let Some(Assigned { tasks, .. }) = &mut self.assigned {
            tasks.retain(|known| known.task.id != task);
        }
    }

    /// The open work, or nothing while it loads.
    pub(crate) fn assigned(&self) -> Option<&Assigned> {
        self.assigned.as_ref()
    }

    pub(crate) fn did_not_load(&self) -> bool {
        self.assigned.is_none() && self.problem.is_some()
    }

    fn several_organizations(&self) -> bool {
        let Some(Assigned { tasks, tickets, .. }) = &self.assigned else {
            return false;
        };
        let mut organizations = tasks
            .iter()
            .map(|assigned| assigned.organization_id)
            .chain(tickets.iter().map(|assigned| assigned.organization_id));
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
        let lacks_tickets = self
            .assigned
            .as_ref()
            .is_some_and(|assigned| assigned.lacks_tickets);
        if lacks_tickets {
            content = content.push(
                text(localizer.text("your-tasks-no-ticket-list"))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Warning)),
            );
        }
        match &self.assigned {
            None if self.problem.is_some() => {}
            None => {
                let rows = skeleton(6)
                    .lines(2)
                    .padding([gap::XS, gap::S])
                    .gap(gap::XXS);
                content = content.push(rows.view());
            }
            Some(Assigned { tasks, tickets, .. }) if tasks.is_empty() && tickets.is_empty() => {
                let words = if lacks_tickets {
                    "your-tasks-no-tasks"
                } else {
                    "your-tasks-empty"
                };
                content = content.push(text(localizer.text(words)).style(style::muted));
            }
            Some(Assigned { tasks, tickets, .. }) => {
                let several = self.several_organizations();
                let mut list = column(
                    tasks
                        .iter()
                        .map(|assigned| self.entry(assigned, several, localizer)),
                )
                .spacing(gap::XXS);
                if !tickets.is_empty() {
                    let title = text(localizer.text("your-tasks-tickets")).font(font::UI_SEMIBOLD);
                    let above = if tasks.is_empty() { 0.0 } else { gap::M };
                    list = list
                        .push(
                            container(title).padding(Padding::default().top(above).bottom(gap::XS)),
                        )
                        .extend(
                            tickets
                                .iter()
                                .map(|assigned| ticket_entry(assigned, several, localizer)),
                        );
                }
                content = content.push(scrollable(list).height(Fill));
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
        let row = row![
            checkbox(task.state == TaskState::Done).on_toggle(move |_| Message::Toggle(id)),
            button(line)
                .padding([gap::XS, gap::S])
                .width(Fill)
                .style(style::list_item(false))
                .on_press(Message::Open(id)),
            space::horizontal().width(gap::S),
        ]
        .spacing(gap::XS)
        .align_y(Vertical::Center);
        let is_done = task.state == TaskState::Done;
        right_click::row_menu(row, id, localizer, move |localizer| {
            vec![
                right_click::open(localizer, Message::Open(id)),
                done(localizer, is_done, Message::Toggle(id)),
                right_click::copy(localizer, Message::Copy(task.title.clone())),
            ]
        })
    }
}

/// The command does the same as the box at the start of the row.
fn done(localizer: &Localizer, is_done: bool, toggle: Message) -> Entry<Message> {
    let (icon, words) = if is_done {
        (Icon::Circle, "your-tasks-open-again")
    } else {
        (Icon::CircleCheck, "your-tasks-finish")
    };
    right_click::entry(localizer, icon, words, toggle)
}

fn ticket_entry<'a>(
    assigned: &'a AssignedTicket,
    several: bool,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let ticket = &assigned.ticket;
    let id = ticket.id;
    let mut place = format!("{} · {}", assigned.project_name, assigned.path);
    if several {
        place = format!("{} · {place}", assigned.organization_name);
    }
    if ticket.number > 0 {
        place = format!("{place} · #{}", ticket.number);
    }
    let is_done = ticket.state == TicketState::Resolved;
    let row = row![
        checkbox(is_done).on_toggle(move |_| Message::ToggleTicket(id)),
        button(
            column![
                line(first_words(ticket)).width(Fill),
                line(place)
                    .size(font_size::SMALL)
                    .style(style::muted)
                    .width(Fill),
            ]
            .spacing(gap::XXS),
        )
        .padding([gap::XS, gap::S])
        .width(Fill)
        .style(style::list_item(false))
        .on_press(Message::OpenTicket(id)),
        space::horizontal().width(gap::S),
    ]
    .spacing(gap::XS)
    .align_y(Vertical::Center);
    right_click::row_menu(row, id, localizer, move |localizer| {
        vec![
            right_click::open(localizer, Message::OpenTicket(id)),
            done(localizer, is_done, Message::ToggleTicket(id)),
            right_click::copy(localizer, Message::Copy(all_words(ticket).to_owned())),
        ]
    })
}

/// The first comment of the ticket, or its text in the book if it has no comment.
pub(crate) fn all_words(ticket: &Ticket) -> &str {
    let quote = ticket.anchor.quote.as_str();
    let first = ticket.comments.first();
    first.map_or(quote, |comment| &comment.text)
}

pub(crate) fn first_words(ticket: &Ticket) -> &str {
    all_words(ticket).lines().next().unwrap_or_default()
}

pub(crate) fn due_text(
    task: &ProjectTask,
    today: Date,
    localizer: &Localizer,
) -> Option<(String, Tone)> {
    let date = task.due_date?;
    if task.state != TaskState::Done {
        return Some(due_date_text(date, today, localizer));
    }
    let mut args = FluentArgs::new();
    args.set("date", dates::day(localizer, date, today));
    Some((localizer.format("your-tasks-due", &args), Tone::Neutral))
}

/// The words for the date of open work.
pub(crate) fn due_date_text(date: Date, today: Date, localizer: &Localizer) -> (String, Tone) {
    let mut args = FluentArgs::new();
    args.set("date", dates::day(localizer, date, today));
    match date.cmp(&today) {
        Ordering::Less => (localizer.format("your-tasks-late", &args), Tone::Danger),
        Ordering::Equal => (localizer.text("your-tasks-today"), Tone::Accent),
        Ordering::Greater => (localizer.format("your-tasks-due", &args), Tone::Neutral),
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use jiff::Timestamp;
    use jiff::civil::date;
    use presswork_client::Api;

    use super::*;
    use crate::testing::{Route, from_menu, run_task, serve, waits};

    const COVER: Uuid = Uuid::from_u128(5);
    const SHEETS: Uuid = Uuid::from_u128(6);
    const TITLE: Uuid = Uuid::from_u128(7);
    const QUERY: Uuid = Uuid::from_u128(8);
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
                checklist: Some(Vec::new()),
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

    fn only_tasks(tasks: Vec<AssignedTask>) -> Assigned {
        Assigned {
            tasks,
            tickets: Vec::new(),
            lacks_tickets: false,
        }
    }

    fn loaded(today: Date) -> YourTasks {
        let mut list = YourTasks::default();
        let _ = list.update(
            Message::Loaded(today, Ok(only_tasks(sample()))),
            &connection(),
        );
        list
    }

    fn query() -> AssignedTicket {
        let words = "Which width?\nAsk the printer.";
        AssignedTicket {
            organization_id: Uuid::from_u128(1),
            organization_name: "Field Press".to_owned(),
            project_id: Uuid::from_u128(2),
            project_name: "Field Notes".to_owned(),
            path: "chapters/paper.typ".to_owned(),
            ticket: Ticket {
                id: QUERY,
                document_id: Uuid::from_u128(3),
                anchor: presswork_api::Anchor {
                    start: vec![1],
                    end: vec![2],
                    quote: "148 mm".to_owned(),
                },
                state: TicketState::Open,
                created_by: Some(ANN),
                created_at: Timestamp::UNIX_EPOCH,
                updated_at: Timestamp::UNIX_EPOCH,
                comments: vec![presswork_api::Comment {
                    id: Uuid::nil(),
                    author_id: Some(ANN),
                    author_name: "Ann".to_owned(),
                    text: words.to_owned(),
                    created_at: Timestamp::UNIX_EPOCH,
                }],
                assignee: Some(presswork_api::Member {
                    id: ANN,
                    name: "Ann".to_owned(),
                }),
                number: 5,
            },
        }
    }

    fn with_a_ticket(tasks: Vec<AssignedTask>) -> YourTasks {
        let assigned = Assigned {
            tasks,
            tickets: vec![query()],
            lacks_tickets: false,
        };
        let mut list = YourTasks::default();
        let _ = list.update(
            Message::Loaded(date(2026, 12, 1), Ok(assigned)),
            &connection(),
        );
        list
    }

    #[test]
    fn a_ticket_for_the_person_is_in_the_list_with_its_file() {
        for tasks in [sample(), Vec::new()] {
            let list = with_a_ticket(tasks);

            for words in [
                "Tickets",
                "Which width?",
                "Field Notes · chapters/paper.typ · #5",
            ] {
                assert!(shows(&list, words), "{words} is not in the list");
            }
        }
    }

    #[test]
    fn a_click_on_a_ticket_opens_it() {
        let mut list = with_a_ticket(sample());
        let localizer = Localizer::english();
        let mut ui = simulator(list.view(&localizer));
        ui.click("Which width?").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            matches!(messages.as_slice(), [Message::OpenTicket(QUERY)]),
            "{messages:?}"
        );

        let (_, opened) = list.update(Message::OpenTicket(QUERY), &connection());

        assert!(matches!(opened, Some(Opened::Ticket(ticket)) if ticket == query()));
    }

    #[test]
    fn a_refused_change_opens_the_ticket_again() {
        const REFUSED: &str = "You do not have the permission for this function.";
        let server = serve(vec![
            Route::json(
                &format!("PATCH /api/v1/tickets/{QUERY}"),
                &serde_json::json!({ "code": "forbidden", "message": REFUSED }),
            )
            .status(403),
        ]);
        let mut list = with_a_ticket(sample());

        let (task, _) = list.update(Message::ToggleTicket(QUERY), &connection_to(&server));
        assert_eq!(
            list.ticket_mut(QUERY).unwrap().ticket.state,
            TicketState::Resolved
        );
        for message in run_task(task) {
            let _ = list.update(message, &connection());
        }

        assert_eq!(
            list.ticket_mut(QUERY).unwrap().ticket.state,
            TicketState::Open
        );
        assert!(shows(&list, REFUSED));
    }

    #[test]
    fn a_ticket_for_a_different_person_leaves_the_list() {
        let mut list = with_a_ticket(sample());
        let mut ticket = query().ticket;
        ticket.comments[0].text = "Which height?".to_owned();
        list.ticket_changed(&ticket);
        assert!(shows(&list, "Which height?"));

        ticket.assignee = None;
        list.ticket_changed(&ticket);

        assert!(!shows(&list, "Which height?"));
        assert!(shows(&list, "Sew the sheets"));
    }

    #[test]
    fn the_tickets_come_from_the_server() {
        let server = serve(vec![
            Route::json("GET /api/v1/tasks", &serde_json::json!([])),
            Route::json(
                "GET /api/v1/tickets",
                &serde_json::to_value([query()]).unwrap(),
            ),
        ]);
        let mut list = YourTasks::default();

        for message in run_task(YourTasks::load(&connection_to(&server))) {
            let _ = list.update(message, &connection());
        }

        assert!(shows(&list, "Which width?"));
    }

    #[test]
    fn an_older_server_does_not_hide_that_there_can_be_tickets() {
        let server = serve(vec![Route::json(
            "GET /api/v1/tasks",
            &serde_json::json!([]),
        )]);
        let mut list = YourTasks::default();

        for message in run_task(YourTasks::load(&connection_to(&server))) {
            let _ = list.update(message, &connection());
        }

        assert!(shows(&list, "You have no open tasks."));
        assert!(shows(
            &list,
            "This server cannot list your tickets. Update the server to the newest version."
        ));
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

        assert!(
            matches!(opened, Some(Opened::Task(assigned)) if assigned.project_name == "Spring List")
        );
    }

    #[test]
    fn the_organization_shows_only_when_there_are_several() {
        let mut list = loaded(date(2026, 12, 1));
        assert!(!shows(&list, "Field Press · Field Notes · #7"));
        let mut tasks = sample();
        tasks[1].organization_id = Uuid::from_u128(99);
        tasks[1].organization_name = "Binders Guild".to_owned();

        let _ = list.update(
            Message::Loaded(date(2026, 12, 1), Ok(only_tasks(tasks))),
            &connection(),
        );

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
            Message::Loaded(date(2026, 12, 1), Ok(Assigned::default())),
            &connection(),
        );

        assert!(shows(&list, "You have no open tasks or tickets."));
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

    /// This server has no list of the tickets.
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

    #[test]
    fn the_menu_of_a_ticket_has_the_commands_of_its_row() {
        let list = with_a_ticket(sample());
        let localizer = Localizer::english();
        let chosen = |command| from_menu(simulator(list.view(&localizer)), "Which width?", command);

        assert!(matches!(chosen("Open")[..], [Message::OpenTicket(QUERY)]));
        assert!(matches!(
            chosen("Mark as done")[..],
            [Message::ToggleTicket(QUERY)]
        ));
        assert!(matches!(
            &chosen("Copy the text")[..],
            [Message::Copy(words)] if words == "Which width?\nAsk the printer."
        ));
    }

    #[test]
    fn the_menu_of_a_done_task_opens_the_task_again() {
        let mut tasks = sample();
        tasks[0].task.state = TaskState::Done;
        let (id, title) = (tasks[0].task.id, tasks[0].task.title.clone());
        let mut list = loaded(date(2026, 12, 24));
        list.assigned = Some(only_tasks(tasks));
        let localizer = Localizer::english();

        let chosen = from_menu(simulator(list.view(&localizer)), &title, "Mark as not done");

        assert!(matches!(chosen[..], [Message::Toggle(toggled)] if toggled == id));
    }
}
