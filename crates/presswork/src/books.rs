use iced::alignment::Vertical;
use iced::widget::scrollable::Direction;
use iced::widget::{column, container, responsive, row};
use iced::{Element, Fill, Task, padding};
use jiff::civil::Date;
use presswork_api::{Project, ProjectStage, Stage, StageChange};
use presswork_i18n::dates;
use presswork_ui::icon::Icon;
use presswork_ui::page::Page;
use presswork_ui::status::trouble;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{note, scrollable, scrollbar, small_button, text, title};
use presswork_ui::{avatar, space as gap};
use uuid::Uuid;

use crate::admin_panel::{Choice, choose};
use crate::board::{self, Drag, Hold};
use crate::date_field::{DateText, DueField};
use crate::i18n::{FluentArgs, Localizer};
use crate::right_click;
use crate::server_dialog::{Connection, Problem, problem, problem_text};
use crate::your_tasks::due_date_text;

const LEAST_COLUMN: f32 = 160.0;
const STAGES: u8 = 6;
/// The name of the panel with the open book.
const DETAILS: &str = "book";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 14] = [
    "books-title",
    "books-tab",
    "books-empty",
    "books-old-server",
    "books-details",
    "books-stage",
    "books-open",
    "books-copy-name",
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
    Hold(Hold<Stage>),
    /// Opens the details of a book, or closes them.
    Edit(Uuid),
    SetStage(Uuid, Stage),
    DueDraft(DateText),
    SetDue,
    SetDueTo(Option<Date>),
    Saved(Uuid, Result<ProjectStage, Problem>),
    Open(Uuid),
    Copy(String),
}

#[derive(Debug, Clone, PartialEq)]
struct Book {
    project: Project,
    stage: Stage,
    due: Option<Date>,
}

#[derive(Debug, Default)]
pub(crate) struct Books {
    organization: Option<Uuid>,
    list: Option<Vec<Book>>,
    today: Date,
    problem: Option<Problem>,
    drag: Drag<Stage>,
    editing: Option<Uuid>,
    due_draft: DateText,
    wrong_date: bool,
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
            Message::Hold(hold) => {
                if let Some((id, stage)) = self.drag.update(hold) {
                    return (self.drop_on(id, stage, connection), None);
                }
            }
            Message::Edit(id) => self.edit(id),
            Message::SetStage(id, stage) => return (self.set_stage(id, stage, connection), None),
            Message::DueDraft(text) => {
                self.wrong_date = false;
                self.due_draft = text;
            }
            Message::SetDue => return (self.set_due(connection), None),
            Message::SetDueTo(date) => {
                self.due_draft = DateText::Date(date);
                return (self.set_due(connection), None);
            }
            Message::Saved(id, Ok(saved)) => {
                self.problem = None;
                if let Some(book) = self.find_mut(id) {
                    book.stage = saved.stage;
                    book.due = saved.due_date;
                }
            }
            Message::Saved(_, Err(problem)) => self.problem = Some(problem),
            Message::Open(id) => return (Task::none(), Some(id)),
            Message::Copy(name) => return (iced::clipboard::write(name), None),
        }
        (Task::none(), None)
    }

    fn find_mut(&mut self, id: Uuid) -> Option<&mut Book> {
        self.list
            .iter_mut()
            .flatten()
            .find(|book| book.project.id == id)
    }

    fn find(&self, id: Uuid) -> Option<&Book> {
        self.list
            .iter()
            .flatten()
            .find(|book| book.project.id == id)
    }

    fn edit(&mut self, id: Uuid) {
        self.editing = (self.editing != Some(id)).then_some(id);
        self.due_draft = DateText::Date(self.find(id).and_then(|book| book.due));
        self.wrong_date = false;
    }

    /// A release at the same place is a click.
    fn drop_on(&mut self, id: Uuid, stage: Stage, connection: &Connection) -> Task<Message> {
        if self.find(id).is_some_and(|book| book.stage == stage) {
            self.edit(id);
            return Task::none();
        }
        self.set_stage(id, stage, connection)
    }

    fn set_stage(&mut self, id: Uuid, stage: Stage, connection: &Connection) -> Task<Message> {
        let Some(book) = self.find_mut(id) else {
            return Task::none();
        };
        book.stage = stage;
        let change = StageChange {
            stage,
            due_date: book.due,
        };
        save(connection, id, change)
    }

    fn set_due(&mut self, connection: &Connection) -> Task<Message> {
        let Ok(due) = self.due_draft.date() else {
            self.wrong_date = true;
            return Task::none();
        };
        let Some(book) = self.editing.and_then(|id| self.find_mut(id)) else {
            return Task::none();
        };
        book.due = due;
        let (id, stage) = (book.project.id, book.stage);
        self.due_draft = DateText::Date(due);
        let change = StageChange {
            stage,
            due_date: due,
        };
        save(connection, id, change)
    }

    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let wrong = self.problem.as_ref().map(|problem| {
            trouble(match problem {
                Problem::Status(404 | 405) => localizer.text("books-old-server"),
                other => problem_text(other, localizer),
            })
        });
        let page = Page::new(localizer.text("books-title")).above_maybe(wrong);
        match &self.list {
            None if self.problem.is_some() => page,
            None => page.push(self.stages(None, localizer)).still(),
            Some(books) if books.is_empty() => {
                page.push(text(localizer.text("books-empty")).style(style::muted))
            }
            Some(books) => page.push(self.stages(Some(books), localizer)).still(),
        }
        .view()
    }

    /// The stage and the date of the open book.
    pub(crate) fn details<'a>(&'a self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        let book = self.find(self.editing?)?;
        let id = book.project.id;
        let name = book.project.name.as_str();
        let choices: Vec<Choice<Stage>> = Stage::ALL
            .into_iter()
            .map(|value| Choice {
                value,
                name: localizer.text(stage_id(value)),
            })
            .collect();
        let selected = choices.iter().find(|choice| choice.value == book.stage);
        let selected = selected.cloned();
        let stage = choose(choices, selected, move |choice| {
            Message::SetStage(id, choice.value)
        });
        let due = DueField {
            text: &self.due_draft,
            is_wrong: self.wrong_date,
            today: self.today,
        };
        let due = due.view(
            localizer,
            Message::DueDraft,
            Message::SetDue,
            Message::SetDueTo,
        );
        let heading = row![avatar::large_book(name), title(name).width(Fill)]
            .spacing(gap::S)
            .align_y(Vertical::Center);
        let content = column![
            heading,
            column![
                board::field(localizer.text("books-stage"), stage),
                board::field(localizer.text("tasks-due"), due),
            ]
            .spacing(gap::S),
            small_button(localizer.text("books-open"), style::secondary)
                .on_press(Message::Open(id)),
        ]
        .spacing(gap::L);
        let header = localizer.text("books-details");
        let close = Message::Edit(id);
        Some(board::details(localizer, DETAILS, header, content, close))
    }

    /// One column for each stage. In a narrow window, the columns scroll to the side.
    fn stages<'a>(
        &'a self,
        books: Option<&'a [Book]>,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let localizer = localizer.clone();
        responsive(move |size| {
            let count = f32::from(STAGES);
            let share = (size.width - (count - 1.0) * gap::S) / count;
            let columns = Stage::ALL.into_iter().map(|stage| {
                let column = self.stage_column(stage, books, &localizer);
                container(column).width(share.max(LEAST_COLUMN)).into()
            });
            let columns = row(columns).spacing(gap::S).height(Fill);
            let name = |id| Some(self.find(id)?.project.name.as_str());
            let board = self.drag.with_copy(columns.into(), name, Message::Hold);
            // The scroll bar is below the columns.
            let margin = if share < LEAST_COLUMN { gap::M } else { 0.0 };
            let board = container(board).padding(padding::bottom(margin));
            scrollable(board)
                .direction(Direction::Horizontal(scrollbar()))
                .height(Fill)
                .into()
        })
        .into()
    }

    fn stage_column<'a>(
        &'a self,
        stage: Stage,
        books: Option<&'a [Book]>,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let title = localizer.text(stage_id(stage));
        let Some(books) = books else {
            return container(board::waits(title))
                .height(Fill)
                .style(style::area)
                .into();
        };
        let shown = books.iter().filter(|book| book.stage == stage);
        let shown = shown.map(|book| self.card(book, localizer)).collect();
        let content = board::cards(title, shown, localizer);
        let drag = &self.drag;
        drag.target(stage, content, Fill, style::area, Message::Hold)
    }

    fn card<'a>(&self, book: &'a Book, localizer: &Localizer) -> Element<'a, Message> {
        let (id, stage) = (book.project.id, book.stage);
        let name = book.project.name.as_str();
        let words = text(name).width(Fill);
        let words = if self.drag.drags(id) {
            words.style(style::muted)
        } else {
            words
        };
        let due = book.due.map(|due| {
            let (words, tone) = if stage == Stage::Published {
                let mut args = FluentArgs::new();
                args.set("date", dates::day(localizer, due, self.today));
                (localizer.format("your-tasks-due", &args), Tone::Neutral)
            } else {
                due_date_text(due, self.today, localizer)
            };
            note(words).style(style::tone(tone))
        });
        let heading = row![avatar::book(name), words].spacing(gap::S);
        let card = container(column![heading].push(due).spacing(gap::XS))
            .padding(gap::S)
            .width(Fill)
            .style(board::card(self.editing == Some(id)));
        let card = self.drag.item(id, card, Message::Hold);
        right_click::row_menu(card, id, localizer, move |localizer| {
            let command = |icon, text, message| right_click::entry(localizer, icon, text, message);
            let edit = command(Icon::PanelRight, "books-details", Message::Edit(id));
            let stages = Stage::ALL.into_iter().enumerate().map(|(index, other)| {
                let icon = if other == stage {
                    Icon::CircleDot
                } else {
                    Icon::Circle
                };
                let entry = command(icon, stage_id(other), Message::SetStage(id, other));
                let entry = entry.enabled(other != stage);
                if index == 0 { entry.group() } else { entry }
            });
            let copy = Message::Copy(name.to_owned());
            [
                command(Icon::SquareArrowOutUpRight, "books-open", Message::Open(id)),
                edit,
            ]
            .into_iter()
            .chain(stages)
            .chain([command(Icon::Copy, "books-copy-name", copy).group()])
            .collect()
        })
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
    use crate::testing::from_menu;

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

    fn send_all(books: &mut Books, messages: impl IntoIterator<Item = Message>) {
        for message in messages {
            let _ = books.update(message, &connection());
        }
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
        assert_eq!(all[0].due, Some(date(2026, 11, 30)));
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
        assert!(ui.find("Late · November 30").is_ok());
    }

    #[test]
    fn a_book_goes_to_the_stage_where_the_person_releases_it() {
        let mut books = loaded();

        send_all(
            &mut books,
            [
                Hold::Grab(NOTES),
                Hold::Over(Stage::Editing),
                Hold::Drop(Stage::Editing),
            ]
            .map(Message::Hold),
        );

        assert_eq!(books.find(NOTES).unwrap().stage, Stage::Editing);
        assert!(books.details(&localizer()).is_none());
    }

    #[test]
    fn a_click_on_a_book_opens_its_details() {
        let mut books = loaded();
        let localizer = localizer();
        let mut ui = simulator(books.view(&localizer));
        ui.click("Atlas").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();

        send_all(&mut books, messages);

        let mut ui = simulator(books.details(&localizer).unwrap());
        ui.click("Open the project").unwrap();
        assert!(matches!(
            ui.into_messages().next(),
            Some(Message::Open(ATLAS))
        ));
    }

    #[test]
    fn the_details_change_the_stage_and_the_date() {
        let mut books = loaded();

        send_all(
            &mut books,
            [
                Message::Edit(NOTES),
                Message::SetStage(NOTES, Stage::Editing),
                Message::DueDraft(typed("2/1/2027")),
                Message::SetDue,
            ],
        );

        let notes = books.find(NOTES).unwrap();
        assert_eq!(notes.stage, Stage::Editing);
        assert_eq!(notes.due, Some(date(2027, 2, 1)));
        assert!(!books.wrong_date);

        send_all(&mut books, [Message::SetDueTo(None)]);
        assert_eq!(books.find(NOTES).unwrap().due, None);
    }

    #[test]
    fn a_wrong_date_shows_a_problem_and_keeps_the_old_date() {
        let mut books = loaded();

        send_all(
            &mut books,
            [
                Message::Edit(ATLAS),
                Message::DueDraft(typed("soon")),
                Message::SetDue,
            ],
        );

        assert_eq!(books.find(ATLAS).unwrap().due, Some(date(2026, 11, 30)));
        assert!(books.wrong_date);
    }

    #[test]
    fn a_right_click_changes_the_stage() {
        let books = loaded();
        let localizer = localizer();

        let messages = from_menu(simulator(books.view(&localizer)), "Atlas", "Published");

        assert!(matches!(
            messages.as_slice(),
            [Message::SetStage(ATLAS, Stage::Published)]
        ));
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
