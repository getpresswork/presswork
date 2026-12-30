//! The page with the templates: a person selects one and adds its tasks to the project.

use iced::alignment::Vertical;
use iced::widget::text_editor::{self, Content};
use iced::widget::{button, column, container, row, space};
use iced::{Element, Fill, FillPortion, Task};
use jiff::civil::Date;
use presswork_api::{NewTask, NewTaskTemplate, Task as ProjectTask, TaskTemplate, TemplateStep};
use presswork_client::ClientError;
use presswork_i18n::dates;
use presswork_ui::icon::Icon;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{dialog_button, scrollable, small_button, text, text_input};
use presswork_ui::{font, font_size, space as gap};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::right_click;
use crate::server_dialog::{Connection, Problem, problem, problem_text};
use crate::task_plan::{self, PlanError, Ready};

pub(super) const WIDTH: f32 = 860.0;
const FORM_HEIGHT: f32 = 320.0;
const DATE_WIDTH: f32 = 140.0;
const TAKEN: &str = "templates-taken";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 23] = [
    "templates-title",
    "templates-back",
    "templates-ready",
    "templates-publication",
    "templates-publication-note",
    "templates-use",
    "templates-days",
    "templates-items",
    "templates-new",
    "templates-from-project",
    "templates-change",
    "templates-copy",
    "templates-delete",
    "templates-keep",
    "templates-confirm-delete",
    "templates-name",
    "templates-tasks",
    "templates-tasks-note",
    "templates-count",
    "templates-save",
    "templates-cancel",
    "templates-old-server",
    TAKEN,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Selected {
    Ready(Ready),
    Own(Uuid),
}

#[derive(Debug)]
struct ReadyTemplate {
    ready: Ready,
    name: String,
    steps: Vec<TemplateStep>,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Result<Vec<TaskTemplate>, Problem>),
    Select(Selected),
    Publication(String),
    Use,
    Used(Result<Vec<ProjectTask>, Problem>),
    New,
    FromProject,
    Change(Uuid),
    Copy(Selected),
    Name(String),
    Text(text_editor::Action),
    Save,
    Saved(Result<TaskTemplate, Problem>),
    Cancel,
    Delete(Uuid),
    Keep,
    ConfirmDelete(Uuid),
    Deleted(Uuid, Result<(), Problem>),
    Close,
}

#[derive(Debug)]
struct Form {
    /// The template that gets the new text. A form without one makes a new template.
    template: Option<Uuid>,
    name: String,
    content: Content,
    steps: Result<Vec<TemplateStep>, PlanError>,
}

impl Form {
    fn new(template: Option<Uuid>, name: String, steps: &[TemplateStep]) -> Self {
        let text = task_plan::write(steps);
        Self {
            template,
            name,
            content: Content::with_text(&text),
            steps: task_plan::read(&text),
        }
    }

    fn change(&self) -> Option<NewTaskTemplate> {
        let steps = self.steps.as_ref().ok().filter(|steps| !steps.is_empty())?;
        let name = Some(self.name.trim()).filter(|name| !name.is_empty())?;
        Some(NewTaskTemplate {
            name: name.to_owned(),
            steps: steps.clone(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Ready,
    /// The answer to a request is not there yet.
    Busy,
    /// The server is older than the templates.
    OldServer,
}

#[derive(Debug)]
pub(crate) struct Templates {
    project: Uuid,
    organization: Uuid,
    administers: bool,
    today: Date,
    ready: Vec<ReadyTemplate>,
    own: Option<Vec<TaskTemplate>>,
    state: State,
    selected: Selected,
    publication: String,
    invalid: bool,
    form: Option<Form>,
    deleting: bool,
    problem: Option<Problem>,
    /// The tasks of the last request and its key. If a person sends the same tasks again after
    /// a lost answer, the server does not make them a second time.
    sent: Option<(Uuid, Vec<NewTask>)>,
}

impl Templates {
    pub(crate) fn open(
        connection: &Connection,
        project: Uuid,
        organization: Uuid,
        administers: bool,
        localizer: &Localizer,
    ) -> (Self, Task<Message>) {
        let page = Self {
            project,
            organization,
            administers,
            today: jiff::ZonedDateTime::now().date(),
            ready: Ready::ALL
                .map(|ready| ReadyTemplate {
                    ready,
                    name: ready.name(localizer),
                    steps: ready.steps(localizer),
                })
                .into(),
            own: None,
            state: State::Ready,
            selected: Selected::Ready(Ready::Book),
            publication: String::new(),
            invalid: false,
            form: None,
            deleting: false,
            problem: None,
            sent: None,
        };
        let Connection { api, token, .. } = connection.clone();
        let load = Task::perform(
            async move {
                api.task_templates(&token, organization)
                    .await
                    .map_err(problem)
            },
            Message::Loaded,
        );
        (page, load)
    }

    /// The tasks come from the project, so the caller gives them for `Message::FromProject`.
    pub(crate) fn update(
        &mut self,
        message: Message,
        tasks: &[ProjectTask],
        connection: &Connection,
    ) -> Task<Message> {
        match message {
            Message::Loaded(Ok(own)) => {
                if let Some(first) = own.first() {
                    self.selected = Selected::Own(first.id);
                }
                self.own = Some(own);
            }
            Message::Loaded(Err(Problem::Status(404 | 405))) => self.state = State::OldServer,
            Message::Select(selected) => {
                self.selected = selected;
                self.leave_form();
            }
            Message::Publication(text) => {
                self.publication = text;
                self.invalid = false;
            }
            Message::Use => return self.add_tasks(connection),
            Message::New => self.form = Some(Form::new(None, String::new(), &[])),
            Message::FromProject => {
                let steps = task_plan::steps_of(tasks);
                self.form = Some(Form::new(None, String::new(), &steps));
            }
            Message::Change(id) => {
                self.selected = Selected::Own(id);
                self.leave_form();
                self.form = self
                    .own_template(id)
                    .map(|own| Form::new(Some(id), own.name.clone(), &own.steps));
            }
            Message::Copy(selected) => {
                self.leave_form();
                self.form = self
                    .template(selected)
                    .map(|(name, steps)| Form::new(None, name.to_owned(), steps));
            }
            Message::Name(name) => {
                if let Some(form) = &mut self.form {
                    form.name = name;
                }
            }
            Message::Text(action) => {
                if let Some(form) = &mut self.form {
                    form.content.perform(action);
                    form.steps = task_plan::read(&form.content.text());
                }
            }
            Message::Save => return self.save(connection),
            Message::Saved(Ok(template)) => self.saved(template),
            Message::Cancel => self.leave_form(),
            Message::Delete(id) => {
                self.selected = Selected::Own(id);
                self.leave_form();
                self.deleting = true;
            }
            Message::Keep => self.deleting = false,
            Message::ConfirmDelete(id) => return self.delete(id, connection),
            Message::Deleted(id, Ok(())) => {
                self.state = State::Ready;
                self.deleting = false;
                self.selected = Selected::Ready(Ready::Book);
                if let Some(own) = &mut self.own {
                    own.retain(|own| own.id != id);
                }
            }
            Message::Loaded(Err(problem))
            | Message::Used(Err(problem))
            | Message::Saved(Err(problem))
            | Message::Deleted(_, Err(problem)) => {
                self.state = State::Ready;
                self.problem = Some(problem);
            }
            Message::Used(Ok(_)) | Message::Close => {}
        }
        Task::none()
    }

    fn leave_form(&mut self) {
        self.form = None;
        self.deleting = false;
        self.problem = None;
    }

    fn own_template(&self, id: Uuid) -> Option<&TaskTemplate> {
        self.own.iter().flatten().find(|own| own.id == id)
    }

    fn template(&self, selected: Selected) -> Option<(&str, &[TemplateStep])> {
        match selected {
            Selected::Ready(ready) => {
                let found = self.ready.iter().find(|known| known.ready == ready)?;
                Some((&found.name, &found.steps))
            }
            Selected::Own(id) => {
                let own = self.own_template(id)?;
                Some((&own.name, &own.steps))
            }
        }
    }

    fn steps(&self) -> &[TemplateStep] {
        self.template(self.selected)
            .map_or_default(|(_, steps)| steps)
    }

    /// Nothing if the field is empty, and an error if its text is not a date.
    fn publication(&self) -> Result<Option<Date>, ()> {
        match self.publication.trim() {
            "" => Ok(None),
            typed => typed.parse().map(Some).map_err(drop),
        }
    }

    fn add_tasks(&mut self, connection: &Connection) -> Task<Message> {
        let Ok(publication) = self.publication() else {
            self.invalid = true;
            return Task::none();
        };
        let tasks = task_plan::new_tasks(self.steps(), publication);
        if tasks.is_empty() || self.state == State::Busy {
            return Task::none();
        }
        self.start();
        let key = match &self.sent {
            Some((key, sent)) if *sent == tasks => *key,
            _ => Uuid::now_v7(),
        };
        self.sent = Some((key, tasks.clone()));
        let project = self.project;
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move {
                api.once(key)
                    .create_tasks(&token, project, tasks)
                    .await
                    .map_err(problem)
            },
            Message::Used,
        )
    }

    fn start(&mut self) {
        self.state = State::Busy;
        self.problem = None;
    }

    fn save(&mut self, connection: &Connection) -> Task<Message> {
        let Some(form) = self.form.as_ref().filter(|_| self.state != State::Busy) else {
            return Task::none();
        };
        let (Some(new), template) = (form.change(), form.template) else {
            return Task::none();
        };
        self.start();
        let organization = self.organization;
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move {
                match template {
                    Some(id) => api.replace_task_template(&token, id, &new).await,
                    None => api.create_task_template(&token, organization, &new).await,
                }
                .map_err(|error| match error {
                    ClientError::Refused { code, .. } if code == "conflict" => {
                        Problem::Answer(TAKEN)
                    }
                    error => problem(error),
                })
            },
            Message::Saved,
        )
    }

    fn saved(&mut self, template: TaskTemplate) {
        self.state = State::Ready;
        self.selected = Selected::Own(template.id);
        self.leave_form();
        let own = self.own.get_or_insert_default();
        own.retain(|known| known.id != template.id);
        own.push(template);
        own.sort_by_key(|own| own.name.to_lowercase());
    }

    fn delete(&mut self, id: Uuid, connection: &Connection) -> Task<Message> {
        self.start();
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move { api.delete_task_template(&token, id).await.map_err(problem) },
            move |result| Message::Deleted(id, result),
        )
    }

    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let header = row![
            text(localizer.text("templates-title"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::TITLE)
                .line_height(presswork_ui::line_height::TITLE),
            space::horizontal(),
            small_button(localizer.text("templates-back"), style::secondary)
                .on_press(Message::Close),
        ]
        .align_y(Vertical::Center);
        if self.state == State::OldServer {
            return column![header, note(localizer.text("templates-old-server"))]
                .spacing(gap::M)
                .into();
        }
        let right = match &self.form {
            Some(form) => self.form_view(form, localizer),
            None => self.template_view(localizer),
        };
        column![
            header,
            row![
                container(self.names(localizer)).width(FillPortion(2)),
                container(right).width(FillPortion(5)),
            ]
            .spacing(gap::XL)
        ]
        .spacing(gap::M)
        .into()
    }

    fn names<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let mut names = column![].spacing(gap::XXS);
        match &self.own {
            Some(own) => {
                for own in own {
                    names = names.push(self.own_name(own, localizer));
                }
            }
            None if self.problem.is_none() => names = names.push(skeleton(2).view()),
            None => {}
        }
        names = names.push(
            container(
                text(localizer.text("templates-ready"))
                    .font(font::UI_SEMIBOLD)
                    .size(font_size::SMALL)
                    .style(style::muted),
            )
            .padding([gap::S, gap::S]),
        );
        for known in &self.ready {
            names = names.push(self.name(Selected::Ready(known.ready), &known.name));
        }
        if self.administers {
            names = names
                .push(space().height(gap::S))
                .push(link(localizer, "templates-new", Message::New))
                .push(link(
                    localizer,
                    "templates-from-project",
                    Message::FromProject,
                ));
        }
        scrollable(names).height(Fill).into()
    }

    fn name<'a>(&self, selected: Selected, name: &'a str) -> Element<'a, Message> {
        let is_selected = self.selected == selected
            && self
                .form
                .as_ref()
                .is_none_or(|form| form.template.is_some());
        button(text(name))
            .width(Fill)
            .padding([gap::XS, gap::S])
            .style(style::list_item(is_selected))
            .on_press(Message::Select(selected))
            .into()
    }

    fn own_name<'a>(&self, own: &'a TaskTemplate, localizer: &Localizer) -> Element<'a, Message> {
        let id = own.id;
        let name = self.name(Selected::Own(id), &own.name);
        if !self.administers {
            return name;
        }
        right_click::row_menu(name, id, localizer, move |localizer| {
            let entry = |icon, text, message| right_click::entry(localizer, icon, text, message);
            vec![
                entry(Icon::Pencil, "templates-change", Message::Change(id)),
                entry(
                    Icon::Copy,
                    "templates-copy",
                    Message::Copy(Selected::Own(id)),
                ),
                entry(Icon::Trash2, "templates-delete", Message::Delete(id)).group(),
            ]
        })
    }

    fn template_view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let steps = self.steps();
        let publication = self.publication().unwrap_or_default();
        let field = column![
            label(localizer, "templates-publication"),
            text_input(&localizer.text("tasks-due-placeholder"), &self.publication)
                .on_input(Message::Publication)
                .on_submit(Message::Use)
                .width(DATE_WIDTH)
                .padding([gap::XS, gap::S])
                .style(style::field),
            if self.invalid {
                danger(localizer.text("tasks-due-invalid"))
            } else {
                note(localizer.text("templates-publication-note"))
            },
        ]
        .spacing(gap::XS);
        let rows = steps
            .iter()
            .map(|step| self.step(step, publication, localizer));
        let mut args = FluentArgs::new();
        args.set("count", steps.len());
        let add = dialog_button(localizer.format("templates-use", &args), style::primary)
            .on_press_maybe(
                (!steps.is_empty() && self.state != State::Busy).then_some(Message::Use),
            );
        column![
            field,
            scrollable(column(rows).spacing(gap::XS)).height(Fill),
        ]
        .push(self.trouble(localizer))
        .push(
            row![add, space::horizontal()]
                .extend(self.commands(localizer))
                .spacing(gap::S)
                .align_y(Vertical::Center),
        )
        .spacing(gap::M)
        .into()
    }

    fn step<'a>(
        &self,
        step: &'a TemplateStep,
        publication: Option<Date>,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let mut line = row![text(step.title.as_str()).width(Fill)]
            .spacing(gap::M)
            .align_y(Vertical::Center);
        if !step.checklist.is_empty() {
            let mut args = FluentArgs::new();
            args.set("count", step.checklist.len());
            line = line.push(note(localizer.format("templates-items", &args)));
        }
        let when = match (task_plan::due_date(step, publication), step.days_before) {
            (Some(date), _) => {
                let words = dates::day(localizer, date, self.today);
                if date < self.today {
                    danger(words)
                } else {
                    note(words)
                }
            }
            (None, Some(days)) => {
                let mut args = FluentArgs::new();
                args.set("days", days);
                note(localizer.format("templates-days", &args))
            }
            (None, None) => note(localizer.text("tasks-no-date")),
        };
        line.push(when).into()
    }

    fn commands<'a>(&self, localizer: &Localizer) -> Vec<Element<'a, Message>> {
        if !self.administers {
            return Vec::new();
        }
        let quiet = |name: &str, message| {
            dialog_button(localizer.text(name), style::secondary)
                .on_press(message)
                .into()
        };
        match self.selected {
            Selected::Own(id) if self.deleting => vec![
                quiet("templates-keep", Message::Keep),
                dialog_button(localizer.text("templates-confirm-delete"), style::danger)
                    .on_press_maybe(
                        (self.state != State::Busy).then_some(Message::ConfirmDelete(id)),
                    )
                    .into(),
            ],
            Selected::Own(id) => vec![
                quiet("templates-delete", Message::Delete(id)),
                quiet("templates-change", Message::Change(id)),
            ],
            selected @ Selected::Ready(_) => {
                vec![quiet("templates-copy", Message::Copy(selected))]
            }
        }
    }

    fn form_view<'a>(&'a self, form: &'a Form, localizer: &Localizer) -> Element<'a, Message> {
        let state = match &form.steps {
            Ok(steps) => {
                let mut args = FluentArgs::new();
                args.set("count", steps.len());
                note(localizer.format("templates-count", &args))
            }
            Err(error) => danger(error.text(localizer)),
        };
        let ready = self.state != State::Busy && form.change().is_some();
        column![
            label(localizer, "templates-name"),
            text_input("", &form.name)
                .on_input(Message::Name)
                .padding([gap::XS, gap::S])
                .style(style::field),
            space().height(gap::XS),
            label(localizer, "templates-tasks"),
            right_click::text_area(
                iced::widget::text_editor(&form.content)
                    .on_action(Message::Text)
                    .height(FORM_HEIGHT)
                    .padding(gap::S)
                    .style(style::area_or_error(form.steps.is_ok())),
                &form.content,
            ),
            note(localizer.text("templates-tasks-note")),
        ]
        .push(self.trouble(localizer))
        .push(
            row![
                container(state).width(Fill),
                dialog_button(localizer.text("templates-cancel"), style::secondary)
                    .on_press_maybe((self.state != State::Busy).then_some(Message::Cancel)),
                dialog_button(localizer.text("templates-save"), style::primary)
                    .on_press_maybe(ready.then_some(Message::Save)),
            ]
            .spacing(gap::S)
            .align_y(Vertical::Center),
        )
        .spacing(gap::XS)
        .into()
    }

    fn trouble<'a>(&self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        let problem = self.problem.as_ref()?;
        Some(danger(problem_text(problem, localizer)))
    }
}

fn note<'a>(words: String) -> Element<'a, Message> {
    text(words)
        .size(font_size::SMALL)
        .style(style::muted)
        .into()
}

fn danger<'a>(words: String) -> Element<'a, Message> {
    text(words)
        .size(font_size::SMALL)
        .style(style::tone(Tone::Danger))
        .into()
}

fn label<'a>(localizer: &Localizer, id: &str) -> Element<'a, Message> {
    text(localizer.text(id)).size(font_size::SMALL).into()
}

fn link<'a>(localizer: &Localizer, id: &str, message: Message) -> Element<'a, Message> {
    small_button(localizer.text(id), style::link)
        .on_press(message)
        .into()
}
