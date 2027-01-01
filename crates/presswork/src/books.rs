use std::fmt;

use iced::alignment::Vertical;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{button, column, container, responsive, row};
use iced::{Element, Fill, Task};
use jiff::civil::Date;
use presswork_api::{Project, ProjectStage, Stage, StageChange};
use presswork_i18n::{dates, numbers};
use presswork_ui::page::Page;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{self, group_title, note, scrollable, small_choice, small_field, text};
use presswork_ui::{avatar, font, space as gap};
use uuid::Uuid;

use crate::date_field::{DateText, with_example};
use crate::i18n::{FluentArgs, Localizer};
use crate::server_dialog::{Connection, Problem, problem, problem_text};

const LEAST_COLUMN: f32 = 180.0;
const STAGES: u8 = 6;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 15] = [
    "books-title",
    "books-tab",
    "books-empty",
    "books-old-server",
    "books-due",
    "books-late",
    "books-date-hint",
    "books-date-problem",
    "books-open",
    "stage-manuscript",
    "stage-editing",
    "stage-typesetting",
    "stage-proofs",
    "stage-printing",
    "stage-published",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(
        Uuid,
        Date,
        Result<(Vec<Project>, Vec<ProjectStage>), Problem>,
    ),
    SetStage(Uuid, Stage),
    Due(Uuid, DateText),
    SaveDue(Uuid),
    Saved(Uuid, Result<ProjectStage, Problem>),
    Open(Uuid),
}

#[derive(Debug, Clone, PartialEq)]
struct Book {
    project: Project,
    stage: Stage,
    due: Option<Date>,
    due_text: DateText,
}

#[derive(Debug, Default)]
pub(crate) struct Books {
    organization: Option<Uuid>,
    list: Option<Vec<Book>>,
    today: Date,
    problem: Option<Problem>,
    wrong_date: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct Choice {
    stage: Stage,
    label: String,
}

impl fmt::Display for Choice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label)
    }
}

pub(crate) fn stage_id(stage: Stage) -> &'static str {
    match stage {
        Stage::Manuscript => "stage-manuscript",
        Stage::Editing => "stage-editing",
        Stage::Typesetting => "stage-typesetting",
        Stage::Proofs => "stage-proofs",
        Stage::Printing => "stage-printing",
        Stage::Published => "stage-published",
    }
}

impl Books {
    #[cfg(test)]
    fn organization(&self) -> Option<Uuid> {
        self.organization
    }

    pub(crate) fn load(connection: &Connection, organization: Uuid) -> Task<Message> {
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move {
                let mut projects = api.projects(&token, organization).await?;
                projects.retain(|project| project.draft.is_none());
                let stages = api.stages(&token, organization).await?;
                Ok((projects, stages))
            },
            move |result| {
                Message::Loaded(
                    organization,
                    jiff::ZonedDateTime::now().date(),
                    result.map_err(problem),
                )
            },
        )
    }

    pub(crate) fn update(
        &mut self,
        message: Message,
        connection: &Connection,
    ) -> (Task<Message>, Option<Uuid>) {
        match message {
            Message::Loaded(organization, today, Ok((projects, stages))) => {
                self.organization = Some(organization);
                self.today = today;
                self.problem = None;
                self.list = Some(books(projects, &stages));
            }
            Message::Loaded(organization, _, Err(problem)) => {
                self.organization = Some(organization);
                self.problem = Some(problem);
            }
            Message::SetStage(id, stage) => {
                let Some(book) = self.find_mut(id) else {
                    return (Task::none(), None);
                };
                book.stage = stage;
                let change = StageChange {
                    stage,
                    due_date: book.due,
                };
                return (save(connection, id, change), None);
            }
            Message::Due(id, text) => {
                self.wrong_date = false;
                if let Some(book) = self.find_mut(id) {
                    book.due_text = text;
                }
            }
            Message::SaveDue(id) => return (self.save_due(id, connection), None),
            Message::Saved(id, Ok(saved)) => {
                self.problem = None;
                if let Some(book) = self.find_mut(id) {
                    book.stage = saved.stage;
                    book.due = saved.due_date;
                    book.due_text = DateText::Date(saved.due_date);
                }
            }
            Message::Saved(_, Err(problem)) => self.problem = Some(problem),
            Message::Open(id) => return (Task::none(), Some(id)),
        }
        (Task::none(), None)
    }

    fn find_mut(&mut self, id: Uuid) -> Option<&mut Book> {
        self.list
            .iter_mut()
            .flatten()
            .find(|book| book.project.id == id)
    }

    fn save_due(&mut self, id: Uuid, connection: &Connection) -> Task<Message> {
        let Some(book) = self.find_mut(id) else {
            return Task::none();
        };
        let Ok(due) = book.due_text.date() else {
            self.wrong_date = true;
            return Task::none();
        };
        book.due = due;
        let change = StageChange {
            stage: book.stage,
            due_date: due,
        };
        save(connection, id, change)
    }

    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let wrong_date = self
            .wrong_date
            .then(|| widget::problem(with_example(localizer, "books-date-problem")));
        let trouble = self.problem.as_ref().map(|problem| {
            widget::problem(match problem {
                Problem::Status(404 | 405) => localizer.text("books-old-server"),
                other => problem_text(other, localizer),
            })
        });
        let page = Page::new(localizer.text("books-title"))
            .above_maybe(wrong_date)
            .above_maybe(trouble);
        match &self.list {
            None => {
                let waits = self.problem.is_none();
                page.push_maybe(waits.then(|| skeleton(4).lines(2).view()))
            }
            Some(books) if books.is_empty() => {
                page.push(text(localizer.text("books-empty")).style(style::muted))
            }
            Some(books) => page.push(self.stages(books, localizer)).still(),
        }
        .view()
    }

    /// One column for each stage. In a narrow window, the columns scroll to the side.
    fn stages<'a>(&'a self, books: &'a [Book], localizer: &Localizer) -> Element<'a, Message> {
        let localizer = localizer.clone();
        responsive(move |size| {
            let count = f32::from(STAGES);
            let share = (size.width - (count - 1.0) * gap::S) / count;
            let columns = Stage::ALL.into_iter().map(|stage| {
                let column = self.stage_column(stage, books, &localizer);
                container(column).width(share.max(LEAST_COLUMN)).into()
            });
            scrollable(row(columns).spacing(gap::S).height(Fill))
                .direction(Direction::Horizontal(Scrollbar::new()))
                .height(Fill)
                .into()
        })
        .into()
    }

    fn stage_column<'a>(
        &'a self,
        stage: Stage,
        books: &'a [Book],
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let shown: Vec<&Book> = books.iter().filter(|book| book.stage == stage).collect();
        let count = text(numbers::grouped(localizer, shown.len())).style(style::muted);
        let title = row![group_title(localizer.text(stage_id(stage))), count].spacing(gap::S);
        let cards = shown.into_iter().map(|book| self.card(book, localizer));
        let content = column![
            title,
            scrollable(column(cards).spacing(gap::S)).height(Fill)
        ]
        .spacing(gap::M);
        container(content)
            .padding(gap::S)
            .width(Fill)
            .height(Fill)
            .style(style::area)
            .into()
    }

    fn card<'a>(&self, book: &'a Book, localizer: &Localizer) -> Element<'a, Message> {
        let id = book.project.id;
        let region = localizer.region();
        let choices: Vec<Choice> = Stage::ALL
            .into_iter()
            .map(|stage| Choice {
                stage,
                label: localizer.text(stage_id(stage)),
            })
            .collect();
        let selected = choices
            .iter()
            .find(|choice| choice.stage == book.stage)
            .cloned();
        let name = book.project.name.as_str();
        let name = row![
            avatar::book(name),
            text(name).font(font::UI_SEMIBOLD).width(Fill)
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let due = book.due.map(|due| {
            let late = due < self.today && book.stage != Stage::Published;
            let mut args = FluentArgs::new();
            args.set("date", dates::day(localizer, due, self.today));
            if late {
                note(localizer.format("books-late", &args)).style(style::tone(Tone::Danger))
            } else {
                note(localizer.format("books-due", &args))
            }
        });
        let card = column![
            button(name)
                .padding(0)
                .width(Fill)
                .style(style::link)
                .on_press(Message::Open(id)),
            small_choice(choices, selected, move |choice| Message::SetStage(
                id,
                choice.stage
            )),
            small_field(
                &with_example(localizer, "books-date-hint"),
                &book.due_text.text(region)
            )
            .on_input(move |text| Message::Due(id, DateText::typed(region, text)))
            .on_submit(Message::SaveDue(id)),
        ]
        .push(due)
        .spacing(gap::S);
        container(card)
            .padding(gap::S)
            .width(Fill)
            .style(style::card)
            .into()
    }
}

fn save(connection: &Connection, id: Uuid, change: StageChange) -> Task<Message> {
    let Connection { api, token, .. } = connection.clone();
    Task::perform(
        async move { api.set_stage(&token, id, &change).await.map_err(problem) },
        move |result| Message::Saved(id, result),
    )
}

fn books(projects: Vec<Project>, stages: &[ProjectStage]) -> Vec<Book> {
    projects
        .into_iter()
        .map(|project| {
            let stage = stages.iter().find(|stage| stage.project_id == project.id);
            let due = stage.and_then(|stage| stage.due_date);
            Book {
                stage: stage.map_or_default(|stage| stage.stage),
                due,
                due_text: DateText::Date(due),
                project,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use jiff::civil::date;
    use presswork_client::Api;

    use super::*;

    const PRESS: Uuid = Uuid::from_u128(1);
    const ATLAS: Uuid = Uuid::from_u128(5);
    const NOTES: Uuid = Uuid::from_u128(6);

    fn connection() -> Connection {
        Connection {
            api: Api::new("http://127.0.0.1:9").unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn project(id: Uuid, name: &str) -> Project {
        Project {
            id,
            organization_id: PRESS,
            name: name.to_owned(),
            draft: None,
        }
    }

    fn loaded() -> Books {
        let mut books = Books::default();
        let stages = vec![ProjectStage {
            project_id: ATLAS,
            stage: Stage::Proofs,
            due_date: Some(date(2026, 11, 30)),
            updated_at: jiff::Timestamp::UNIX_EPOCH,
        }];
        let _ = books.update(
            Message::Loaded(
                PRESS,
                date(2026, 12, 21),
                Ok((
                    vec![project(ATLAS, "Atlas"), project(NOTES, "Field Notes")],
                    stages,
                )),
            ),
            &connection(),
        );
        books
    }

    fn localizer() -> Localizer {
        Localizer::english()
    }

    fn typed(text: &str) -> DateText {
        DateText::typed(localizer().region(), text.to_owned())
    }

    #[test]
    fn each_text_of_the_books_is_in_the_english_messages() {
        let localizer = localizer();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_book_without_a_stage_is_a_manuscript() {
        let books = loaded();
        let all = books.list.as_ref().unwrap();

        assert_eq!(all[0].stage, Stage::Proofs);
        assert_eq!(all[1].stage, Stage::Manuscript);
        assert_eq!(all[0].due_text, DateText::Date(Some(date(2026, 11, 30))));
        assert_eq!(books.organization(), Some(PRESS));
    }

    #[test]
    fn the_board_shows_each_stage_and_the_late_books() {
        let books = loaded();
        let localizer = localizer();
        let mut ui = simulator(books.view(&localizer));

        for words in ["Proofs", "Manuscript", "Published"] {
            assert!(ui.find(words).is_ok(), "{words} is not on the board");
        }
        assert!(ui.find("Late: November 30").is_ok());
        ui.click("Atlas").unwrap();
        assert!(matches!(
            ui.into_messages().next(),
            Some(Message::Open(ATLAS))
        ));
    }

    #[test]
    fn a_new_stage_and_a_due_date_change_the_book() {
        let mut books = loaded();
        let connection = connection();

        let _ = books.update(Message::SetStage(NOTES, Stage::Editing), &connection);
        let _ = books.update(Message::Due(NOTES, typed("2/1/2027")), &connection);
        let _ = books.update(Message::SaveDue(NOTES), &connection);

        let notes = &books.list.as_ref().unwrap()[1];
        assert_eq!(notes.stage, Stage::Editing);
        assert_eq!(notes.due, Some(date(2027, 2, 1)));
        assert!(books.problem.is_none());
        assert!(!books.wrong_date);
    }

    #[test]
    fn a_wrong_date_shows_a_problem_and_keeps_the_old_date() {
        let mut books = loaded();
        let connection = connection();

        let _ = books.update(Message::Due(ATLAS, typed("soon")), &connection);
        let _ = books.update(Message::SaveDue(ATLAS), &connection);

        assert_eq!(
            books.list.as_ref().unwrap()[0].due,
            Some(date(2026, 11, 30))
        );
        let localizer = localizer();
        assert!(
            simulator(books.view(&localizer))
                .find("Write the date as MM/DD/YYYY, for example 12/24/2026.")
                .is_ok()
        );
    }

    #[test]
    fn an_old_server_without_stages_shows_why() {
        let mut books = Books::default();
        let _ = books.update(
            Message::Loaded(PRESS, date(2026, 12, 21), Err(Problem::Status(404))),
            &connection(),
        );
        let localizer = localizer();

        assert!(
            simulator(books.view(&localizer))
                .find("This server does not keep the stages of books. Update the server.")
                .is_ok()
        );
    }
}
