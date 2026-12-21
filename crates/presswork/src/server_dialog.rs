use std::fmt;

use iced::widget::{button, column, container, pick_list, row, space, text, text_input};
use iced::{Element, Fill, Task};
use presswork_api::{Document, Me, Membership, Project, Role};
use presswork_client::{Api, ClientError};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::style::{self, Tone};
use presswork_ui::{font, font_size, size, space as gap};
use uuid::Uuid;

use presswork_ui::widget::dialog_button;
use presswork_ui::widget::scrollable;

use crate::i18n::{FluentArgs, Localizer};
use crate::invite_link::{InviteLink, Kind};

const MAIN_FILE: &str = "main.typ";
const LIST_HEIGHT: f32 = 360.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 46] = [
    "menu-connect",
    "server-title",
    "server-address",
    "server-address-placeholder",
    "server-email",
    "server-password",
    "server-sign-in",
    "server-signing-in",
    "server-cancel",
    "server-close",
    "server-problem-address",
    "server-problem-unreachable",
    "server-problem-status",
    "server-browse-title",
    "server-loading",
    "server-no-projects",
    "server-project",
    "server-make-main",
    "server-invite-title",
    "server-reset-title",
    "server-invite-token",
    "server-reset-token",
    "server-name",
    "server-new-password",
    "server-invite-hint",
    "server-password-hint",
    "server-code",
    "server-code-hint",
    "server-join",
    "server-set-password",
    "server-busy",
    "server-have-invite",
    "server-have-reset",
    "server-back",
    "server-password-changed",
    "server-problem-token",
    "server-no-projects-admin",
    "server-new-project",
    "server-make-project",
    "server-sign-out",
    "server-problem-expired",
    "server-forgot",
    "server-forgot-title",
    "server-send-reset",
    "server-reset-sent",
    "server-problem-signed-in",
];

#[derive(Clone)]
pub(crate) struct Connection {
    pub(crate) api: Api,
    pub(crate) token: String,
    pub(crate) user_name: String,
}

impl fmt::Debug for Connection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Connection")
            .field("server", &self.api.server())
            .field("token", &"[removed]")
            .field("user_name", &self.user_name)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Problem {
    Address,
    Token,
    Expired,
    Unreachable,
    CodeRequired,
    SignedIn,
    Refused(String),
    Status(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shelf {
    pub(crate) organization: String,
    pub(crate) project: Project,
    pub(crate) documents: Vec<Document>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Listed {
    pub(crate) memberships: Vec<Membership>,
    pub(crate) shelves: Vec<Shelf>,
    pub(crate) me: Option<Me>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OrganizationChoice {
    id: Uuid,
    name: String,
}

impl fmt::Display for OrganizationChoice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Mode {
    #[default]
    SignIn,
    Invite,
    Reset,
    Forgot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Note {
    PasswordChanged,
    ResetSent,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Address(String),
    Email(String),
    Password(String),
    Code(String),
    SignIn,
    Mode(Mode),
    Token(String),
    Name(String),
    ResetDone(Result<(), Problem>),
    ResetAsked(Result<(), Problem>),
    SignedIn(Result<Connection, Problem>),
    Loaded(Result<Listed, Problem>),
    Make(Uuid),
    ProjectName(String),
    ProjectOrganization(OrganizationChoice),
    MakeProject,
    ProjectMade(Result<Shelf, Problem>),
    Made(Result<Document, Problem>),
    Open(Document),
    SignOut,
    Close,
}

#[derive(Debug)]
enum Listing {
    Loading,
    Loaded(Listed),
    Failed(Problem),
}

#[derive(Debug)]
struct Browse {
    connection: Connection,
    listing: Listing,
}

#[derive(Debug, Default)]
pub(crate) struct ServerDialog {
    open: bool,
    address: String,
    email: String,
    password: String,
    code: String,
    needs_code: bool,
    mode: Mode,
    token: String,
    name: String,
    note: Option<Note>,
    project_name: String,
    project_organization: Option<Uuid>,
    signing_in: bool,
    problem: Option<Problem>,
    browse: Option<Browse>,
}

impl ServerDialog {
    pub(crate) fn open(&mut self) {
        self.open = true;
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn open_link(&mut self, link: InviteLink) {
        self.open = true;
        self.mode = match link.kind {
            Kind::Join => Mode::Invite,
            Kind::Reset => Mode::Reset,
        };
        self.address = link.server;
        self.token = link.token;
        self.note = None;
        self.forget_code();
        self.problem = self.browse.is_some().then_some(Problem::SignedIn);
    }

    #[cfg(test)]
    pub(crate) fn is_signing_in(&self) -> bool {
        self.signing_in
    }

    pub(crate) fn project_name(&self, project: Uuid) -> Option<String> {
        let Some(Browse {
            listing: Listing::Loaded(listed),
            ..
        }) = &self.browse
        else {
            return None;
        };
        listed
            .shelves
            .iter()
            .find(|shelf| shelf.project.id == project)
            .map(|shelf| shelf.project.name.clone())
    }

    pub(crate) fn documents_of(&self, project: Uuid) -> Vec<Document> {
        let Some(Browse {
            listing: Listing::Loaded(listed),
            ..
        }) = &self.browse
        else {
            return Vec::new();
        };
        listed
            .shelves
            .iter()
            .find(|shelf| shelf.project.id == project)
            .map(|shelf| shelf.documents.clone())
            .unwrap_or_default()
    }

    pub(crate) fn organization_of(&self, document: &Document) -> Option<(Uuid, String)> {
        let Some(Browse {
            listing: Listing::Loaded(listed),
            ..
        }) = &self.browse
        else {
            return None;
        };
        listed
            .shelves
            .iter()
            .find(|shelf| shelf.project.id == document.project_id)
            .map(|shelf| (shelf.project.organization_id, shelf.organization.clone()))
    }

    pub(crate) fn first_organization(&self) -> Option<(Uuid, String)> {
        let Some(Browse {
            listing: Listing::Loaded(listed),
            ..
        }) = &self.browse
        else {
            return None;
        };
        listed
            .memberships
            .first()
            .map(|membership| (membership.organization_id, membership.name.clone()))
    }

    pub(crate) fn administered(&self) -> Vec<(Uuid, String)> {
        let Some(Browse {
            listing: Listing::Loaded(listed),
            ..
        }) = &self.browse
        else {
            return Vec::new();
        };
        listed
            .memberships
            .iter()
            .filter(|membership| membership.role == Role::Administrator)
            .map(|membership| (membership.organization_id, membership.name.clone()))
            .collect()
    }

    pub(crate) fn is_server_admin(&self) -> bool {
        matches!(
            &self.browse,
            Some(Browse {
                listing: Listing::Loaded(Listed {
                    me: Some(Me {
                        server_admin: true,
                        ..
                    }),
                    ..
                }),
                ..
            })
        )
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Address(address) => self.address = address,
            Message::Email(email) => self.email = email,
            Message::Password(password) => self.password = password,
            Message::Code(code) => self.code = code,
            Message::SignIn => {
                return match self.mode {
                    Mode::SignIn => self.sign_in(),
                    Mode::Invite => self.join(),
                    Mode::Reset => self.reset(),
                    Mode::Forgot => self.ask_reset(),
                };
            }
            Message::Mode(mode) => {
                self.mode = mode;
                self.problem = None;
                self.note = None;
                self.forget_code();
            }
            Message::Token(token) => self.paste_token(token),
            Message::Name(name) => self.name = name,
            Message::ResetDone(Ok(())) => {
                self.signing_in = false;
                self.mode = Mode::SignIn;
                self.password.clear();
                self.token.clear();
                self.note = Some(Note::PasswordChanged);
            }
            Message::SignedIn(Ok(connection)) => {
                if self.open {
                    self.token.clear();
                    return self.browse(connection);
                }
            }
            Message::ResetAsked(Ok(())) => {
                self.signing_in = false;
                self.mode = Mode::Reset;
                self.note = Some(Note::ResetSent);
            }
            Message::SignedIn(Err(Problem::CodeRequired)) => {
                self.signing_in = false;
                self.problem = None;
                self.needs_code = true;
            }
            Message::SignedIn(Err(problem))
            | Message::ResetDone(Err(problem))
            | Message::ResetAsked(Err(problem)) => {
                self.signing_in = false;
                self.problem = Some(problem);
            }
            Message::Loaded(Err(Problem::Expired)) => self.end(Some(Problem::Expired)),
            Message::Loaded(result) => {
                if let Some(browse) = &mut self.browse {
                    browse.listing = match result {
                        Ok(listed) => Listing::Loaded(listed),
                        Err(problem) => Listing::Failed(problem),
                    };
                }
            }
            Message::Make(project) => return self.make(project),
            Message::ProjectName(name) => self.project_name = name,
            Message::ProjectOrganization(choice) => self.project_organization = Some(choice.id),
            Message::MakeProject => return self.make_project(),
            Message::ProjectMade(Ok(made)) => self.add_shelf(made),
            Message::Made(Ok(document)) => self.add(document),
            Message::Made(Err(problem)) | Message::ProjectMade(Err(problem)) => {
                self.problem = Some(problem);
            }
            Message::SignOut => return self.sign_out(),
            Message::Open(_) | Message::Close => self.close(),
        }
        Task::none()
    }

    pub(crate) fn resume(&mut self, connection: Connection) -> Task<Message> {
        let from_link = self.mode != Mode::SignIn && !self.token.is_empty();
        if !from_link {
            connection.api.server().clone_into(&mut self.address);
        }
        let task = self.browse(connection);
        if from_link {
            self.problem = Some(Problem::SignedIn);
        }
        task
    }

    fn end(&mut self, problem: Option<Problem>) {
        self.browse = None;
        if self.token.is_empty() {
            self.mode = Mode::SignIn;
        }
        self.signing_in = false;
        self.problem = problem;
    }

    fn sign_out(&mut self) -> Task<Message> {
        let Some(Browse { connection, .. }) = self.browse.take() else {
            return Task::none();
        };
        self.end(None);
        let Connection { api, token, .. } = connection;
        Task::perform(
            async move {
                if let Err(error) = api.sign_out(&token).await {
                    tracing::warn!(%error, "The server did not end the session");
                }
            },
            |()| (),
        )
        .discard()
    }

    fn paste_token(&mut self, text: String) {
        let words = || {
            text.split_whitespace()
                .map(|word| word.trim_end_matches(['.', ',', ';', ')']))
        };
        if let Some(link) = words().find_map(InviteLink::parse) {
            self.address = link.server;
            self.token = link.token;
            return;
        }
        let token = words()
            .find(|word| word.starts_with("pwi_") || word.starts_with("pwr_"))
            .map(str::to_owned);
        let address = words()
            .find(|word| word.starts_with("https://") || word.starts_with("http://"))
            .map(str::to_owned);
        match token {
            Some(token) => {
                if let Some(address) = address {
                    self.address = address;
                }
                self.token = token;
            }
            None => self.token = text,
        }
    }

    fn forget_code(&mut self) {
        self.code.clear();
        self.needs_code = false;
    }

    fn close(&mut self) {
        self.open = false;
        self.signing_in = false;
        self.forget_code();
        self.password.clear();
        self.token.clear();
        self.problem = None;
        self.note = None;
    }

    fn ready(&self) -> bool {
        let fields = match self.mode {
            Mode::SignIn if self.needs_code => {
                vec![&self.address, &self.email, &self.password, &self.code]
            }
            Mode::SignIn => vec![&self.address, &self.email, &self.password],
            Mode::Invite => vec![&self.address, &self.token, &self.name, &self.password],
            Mode::Reset => vec![&self.address, &self.token, &self.password],
            Mode::Forgot => vec![&self.address, &self.email],
        };
        !self.signing_in && fields.iter().all(|field| !field.trim().is_empty())
    }

    fn start(&mut self) -> Option<Api> {
        if !self.ready() {
            return None;
        }
        let Ok(api) = Api::new(self.address.trim()) else {
            self.problem = Some(Problem::Address);
            return None;
        };
        self.signing_in = true;
        self.problem = None;
        self.note = None;
        Some(api)
    }

    fn join(&mut self) -> Task<Message> {
        let Some(api) = self.start() else {
            return Task::none();
        };
        let token = self.token.clone();
        let name = self.name.trim().to_owned();
        let password = self.password.clone();
        Task::perform(
            async move {
                let joined = api
                    .accept_invite(&token, &name, &password, &device_name())
                    .await
                    .map_err(problem)?;
                let user_name = if joined.user_name.is_empty() {
                    name
                } else {
                    joined.user_name
                };
                Ok(Connection {
                    api,
                    token: joined.token,
                    user_name,
                })
            },
            Message::SignedIn,
        )
    }

    fn reset(&mut self) -> Task<Message> {
        let Some(api) = self.start() else {
            return Task::none();
        };
        let token = self.token.clone();
        let password = self.password.clone();
        Task::perform(
            async move { api.reset_password(&token, &password).await.map_err(problem) },
            Message::ResetDone,
        )
    }

    fn ask_reset(&mut self) -> Task<Message> {
        let Some(api) = self.start() else {
            return Task::none();
        };
        let email = self.email.trim().to_owned();
        Task::perform(
            async move { api.request_password_reset(&email).await.map_err(problem) },
            Message::ResetAsked,
        )
    }

    fn sign_in(&mut self) -> Task<Message> {
        let Some(api) = self.start() else {
            return Task::none();
        };
        let email = self.email.trim().to_owned();
        let password = self.password.clone();
        let code = self.needs_code.then(|| self.code.trim().to_owned());
        Task::perform(
            async move {
                let signed = api
                    .sign_in(&email, &password, &device_name(), code.as_deref())
                    .await
                    .map_err(problem)?;
                Ok(Connection {
                    api,
                    token: signed.token,
                    user_name: signed.user_name,
                })
            },
            Message::SignedIn,
        )
    }

    fn browse(&mut self, connection: Connection) -> Task<Message> {
        self.signing_in = false;
        self.password.clear();
        self.forget_code();
        self.problem = None;
        self.browse = Some(Browse {
            connection: connection.clone(),
            listing: Listing::Loading,
        });
        Task::perform(shelves(connection), Message::Loaded)
    }

    fn make(&mut self, project: Uuid) -> Task<Message> {
        let Some(browse) = &self.browse else {
            return Task::none();
        };
        self.problem = None;
        let Connection { api, token, .. } = browse.connection.clone();
        Task::perform(
            async move {
                api.create_document(&token, project, MAIN_FILE)
                    .await
                    .map_err(problem)
            },
            Message::Made,
        )
    }

    fn add(&mut self, document: Document) {
        let Some(Browse {
            listing: Listing::Loaded(listed),
            ..
        }) = &mut self.browse
        else {
            return;
        };
        if let Some(shelf) = listed
            .shelves
            .iter_mut()
            .find(|shelf| shelf.project.id == document.project_id)
        {
            shelf.documents.push(document);
            shelf
                .documents
                .sort_by(|first, second| first.path.cmp(&second.path));
        }
    }

    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let content = match &self.browse {
            Some(browse) => self.browse_view(browse, localizer),
            None => self.form_view(localizer),
        };
        let card = container(content)
            .padding(gap::L)
            .width(size::DIALOG)
            .style(style::popup);
        presswork_ui::widget::dialog(card)
    }

    fn form_view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let label = |id: &str| {
            text(localizer.text(id))
                .size(font_size::SMALL)
                .style(style::muted)
        };
        let field = |value: &str, placeholder: &str| {
            text_input(placeholder, value)
                .padding([gap::XS + gap::XXS, gap::S])
                .style(style::field)
        };
        let (title_id, password_id, submit_id) = match self.mode {
            Mode::SignIn => ("server-title", "server-password", "server-sign-in"),
            Mode::Invite => ("server-invite-title", "server-password", "server-join"),
            Mode::Reset => (
                "server-reset-title",
                "server-new-password",
                "server-set-password",
            ),
            Mode::Forgot => (
                "server-forgot-title",
                "server-password",
                "server-send-reset",
            ),
        };
        let mut form = column![
            title(localizer.text(title_id)),
            column![
                label("server-address"),
                field(&self.address, &localizer.text("server-address-placeholder"))
                    .on_input(Message::Address)
            ]
            .spacing(gap::XS),
        ]
        .spacing(gap::M);
        form = match self.mode {
            Mode::SignIn | Mode::Forgot => form.push(
                column![
                    label("server-email"),
                    field(&self.email, "")
                        .on_input(Message::Email)
                        .on_submit(Message::SignIn)
                ]
                .spacing(gap::XS),
            ),
            Mode::Invite | Mode::Reset => {
                let token_id = if self.mode == Mode::Invite {
                    "server-invite-token"
                } else {
                    "server-reset-token"
                };
                form.push(
                    column![
                        label(token_id),
                        field(&self.token, "").on_input(Message::Token)
                    ]
                    .spacing(gap::XS),
                )
            }
        };
        if self.mode == Mode::Invite {
            form = form.push(
                column![
                    label("server-name"),
                    field(&self.name, "").on_input(Message::Name)
                ]
                .spacing(gap::XS),
            );
        }
        let mut password = column![
            label(password_id),
            field(&self.password, "")
                .secure(true)
                .on_input(Message::Password)
                .on_submit(Message::SignIn)
        ]
        .spacing(gap::XS);
        if self.mode != Mode::SignIn {
            let hint = if self.mode == Mode::Invite {
                "server-invite-hint"
            } else {
                "server-password-hint"
            };
            password = password.push(label(hint));
        }
        if self.mode != Mode::Forgot {
            form = form.push(password);
        }
        if self.mode == Mode::SignIn && self.needs_code {
            form = form.push(self.code_view(localizer));
        }
        if let Some(note) = self.note {
            form = form.push(note_view(note, localizer));
        }
        form = form.push(self.problem_view(localizer));
        form.push(self.buttons_view(submit_id, localizer)).into()
    }

    fn code_view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let label = |id: &str| {
            text(localizer.text(id))
                .size(font_size::SMALL)
                .style(style::muted)
        };
        column![
            label("server-code"),
            text_input("", &self.code)
                .padding([gap::XS + gap::XXS, gap::S])
                .style(style::field)
                .on_input(Message::Code)
                .on_submit(Message::SignIn),
            label("server-code-hint"),
        ]
        .spacing(gap::XS)
        .into()
    }

    fn buttons_view<'a>(&self, submit_id: &str, localizer: &Localizer) -> Element<'a, Message> {
        let modes: Vec<(Mode, &str)> = match self.mode {
            Mode::SignIn => vec![
                (Mode::Invite, "server-have-invite"),
                (Mode::Reset, "server-have-reset"),
                (Mode::Forgot, "server-forgot"),
            ],
            Mode::Invite | Mode::Reset | Mode::Forgot => vec![(Mode::SignIn, "server-back")],
        };
        let mut links = row![].spacing(gap::S);
        for (mode, id) in modes {
            links = links.push(
                button(text(localizer.text(id)).size(font_size::SMALL))
                    .padding([gap::XXS, gap::XS])
                    .style(style::link)
                    .on_press(Message::Mode(mode)),
            );
        }
        let submit = match (self.signing_in, self.mode) {
            (true, Mode::SignIn) => "server-signing-in",
            (true, _) => "server-busy",
            (false, _) => submit_id,
        };
        column![
            links,
            row![
                space::horizontal(),
                dialog_button(localizer.text("server-cancel"), style::secondary)
                    .on_press(Message::Close),
                dialog_button(localizer.text(submit), style::primary)
                    .on_press_maybe(self.ready().then_some(Message::SignIn)),
            ]
            .spacing(gap::S)
            .align_y(iced::alignment::Vertical::Center),
        ]
        .spacing(gap::S)
        .into()
    }

    fn browse_view<'a>(
        &'a self,
        browse: &'a Browse,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let mut list = column![].spacing(gap::XXS);
        match &browse.listing {
            Listing::Loading => {
                list = list.push(text(localizer.text("server-loading")).style(style::muted));
            }
            Listing::Failed(problem) => {
                list = list
                    .push(text(problem_text(problem, localizer)).style(style::tone(Tone::Danger)));
            }
            Listing::Loaded(listed) if listed.shelves.is_empty() => {
                let id = if self.administered().is_empty() {
                    "server-no-projects"
                } else {
                    "server-no-projects-admin"
                };
                list = list.push(text(localizer.text(id)).style(style::muted));
            }
            Listing::Loaded(listed) => {
                for shelf in &listed.shelves {
                    list = list.push(shelf_view(shelf, localizer));
                }
            }
        }
        let buttons = row![
            dialog_button(localizer.text("server-sign-out"), style::secondary)
                .on_press(Message::SignOut),
            space::horizontal(),
            dialog_button(localizer.text("server-close"), style::secondary)
                .on_press(Message::Close),
        ];
        column![
            title(localizer.text("server-browse-title")),
            container(scrollable(list)).max_height(LIST_HEIGHT),
        ]
        .push(self.project_form(localizer))
        .push(self.problem_view(localizer))
        .push(buttons)
        .spacing(gap::M)
        .into()
    }

    fn project_form<'a>(&'a self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        let choices: Vec<OrganizationChoice> = self
            .administered()
            .into_iter()
            .map(|(id, name)| OrganizationChoice { id, name })
            .collect();
        let first = choices.first()?.id;
        let selected = self.project_organization.unwrap_or(first);
        let mut form = row![
            text_input(&localizer.text("server-new-project"), &self.project_name)
                .on_input(Message::ProjectName)
                .on_submit(Message::MakeProject)
                .padding([gap::XS + gap::XXS, gap::S])
                .style(style::field),
        ]
        .spacing(gap::S)
        .align_y(iced::alignment::Vertical::Center);
        if choices.len() > 1 {
            let current = choices.iter().find(|choice| choice.id == selected).cloned();
            form = form.push(
                pick_list(choices, current, Message::ProjectOrganization)
                    .text_size(font_size::SMALL)
                    .padding([gap::XS, gap::S])
                    .style(style::choice)
                    .menu_style(style::choices),
            );
        }
        let ready = !self.project_name.trim().is_empty();
        Some(
            form.push(
                dialog_button(localizer.text("server-make-project"), style::secondary)
                    .on_press_maybe(ready.then_some(Message::MakeProject)),
            )
            .into(),
        )
    }

    fn make_project(&mut self) -> Task<Message> {
        let name = self.project_name.trim().to_owned();
        let administered = self.administered();
        let Some(browse) = &self.browse else {
            return Task::none();
        };
        let organization = self
            .project_organization
            .and_then(|id| administered.iter().find(|(known, _)| *known == id))
            .or_else(|| administered.first())
            .cloned();
        let Some((organization, organization_name)) = organization else {
            return Task::none();
        };
        if name.is_empty() {
            return Task::none();
        }
        self.problem = None;
        let Connection { api, token, .. } = browse.connection.clone();
        Task::perform(
            async move {
                let project = api
                    .create_project(&token, organization, &name)
                    .await
                    .map_err(problem)?;
                Ok(Shelf {
                    organization: organization_name,
                    project,
                    documents: Vec::new(),
                })
            },
            Message::ProjectMade,
        )
    }

    fn add_shelf(&mut self, made: Shelf) {
        self.project_name.clear();
        if let Some(Browse {
            listing: Listing::Loaded(listed),
            ..
        }) = &mut self.browse
        {
            listed.shelves.push(made);
        }
    }

    fn problem_view<'a>(&self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        self.problem.as_ref().map(|problem| {
            text(problem_text(problem, localizer))
                .size(font_size::SMALL)
                .style(style::tone(Tone::Danger))
                .into()
        })
    }
}

fn shelf_view<'a>(shelf: &'a Shelf, localizer: &Localizer) -> Element<'a, Message> {
    let mut args = FluentArgs::new();
    args.set("organization", shelf.organization.clone());
    args.set("project", shelf.project.name.clone());
    let mut rows = column![
        container(
            text(localizer.format("server-project", &args))
                .font(font::UI_SEMIBOLD)
                .size(font_size::SMALL)
        )
        .padding([gap::XS, gap::XXS])
    ];
    for document in &shelf.documents {
        rows = rows.push(entry(
            Icon::FileText,
            document.path.clone(),
            Message::Open(document.clone()),
        ));
    }
    if shelf.documents.is_empty() {
        rows = rows.push(entry(
            Icon::FilePlus,
            localizer.text("server-make-main"),
            Message::Make(shelf.project.id),
        ));
    }
    rows.into()
}

fn entry<'a>(symbol: Icon, words: String, message: Message) -> Element<'a, Message> {
    button(
        row![icon(symbol).size(size::ICON_SMALL), text(words)]
            .spacing(gap::S)
            .align_y(iced::alignment::Vertical::Center),
    )
    .width(Fill)
    .padding([gap::XS + gap::XXS, gap::S])
    .style(style::menu_item)
    .on_press(message)
    .into()
}

fn title<'a>(words: String) -> Element<'a, Message> {
    text(words)
        .font(font::UI_SEMIBOLD)
        .size(font_size::LARGE)
        .into()
}

async fn shelves(connection: Connection) -> Result<Listed, Problem> {
    let Connection { api, token, .. } = connection;
    let mut shelves = Vec::new();
    let memberships = api.organizations(&token).await.map_err(problem)?;
    for membership in &memberships {
        let projects = api
            .projects(&token, membership.organization_id)
            .await
            .map_err(problem)?;
        for project in projects {
            let documents = api.documents(&token, project.id).await.map_err(problem)?;
            shelves.push(Shelf {
                organization: membership.name.clone(),
                project,
                documents,
            });
        }
    }
    let me = api.me(&token).await.ok();
    Ok(Listed {
        memberships,
        shelves,
        me,
    })
}

fn note_view<'a>(note: Note, localizer: &Localizer) -> Element<'a, Message> {
    let id = match note {
        Note::PasswordChanged => "server-password-changed",
        Note::ResetSent => "server-reset-sent",
    };
    text(localizer.text(id))
        .size(font_size::SMALL)
        .style(style::tone(Tone::Success))
        .into()
}

pub(crate) fn problem(error: ClientError) -> Problem {
    match error {
        ClientError::Address => Problem::Address,
        ClientError::Token => Problem::Token,
        ClientError::Refused { code, .. } if code == "unauthenticated" => Problem::Expired,
        ClientError::Refused { code, .. } if code == "code_required" => Problem::CodeRequired,
        ClientError::Refused { message, .. } => Problem::Refused(message),
        ClientError::Status(status) => Problem::Status(status),
        _ => Problem::Unreachable,
    }
}

pub(crate) fn problem_text(problem: &Problem, localizer: &Localizer) -> String {
    match problem {
        Problem::Address => localizer.text("server-problem-address"),
        Problem::Token => localizer.text("server-problem-token"),
        Problem::Expired => localizer.text("server-problem-expired"),
        Problem::Unreachable => localizer.text("server-problem-unreachable"),
        Problem::CodeRequired => localizer.text("server-code-hint"),
        Problem::SignedIn => localizer.text("server-problem-signed-in"),
        Problem::Refused(message) => message.clone(),
        Problem::Status(status) => {
            let mut args = FluentArgs::new();
            args.set("status", *status);
            localizer.format("server-problem-status", &args)
        }
    }
}

pub(crate) fn device_name() -> String {
    let system = match std::env::consts::OS {
        "windows" => "Windows",
        "macos" => "macOS",
        "linux" => "Linux",
        other => other,
    };
    format!("Presswork on {system}")
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_api::{Document, Membership, Project, Role};
    use uuid::Uuid;

    use super::*;
    use crate::i18n::Localizer;
    use crate::testing::{Route, run_task, serve};

    fn filled() -> ServerDialog {
        let mut dialog = ServerDialog::default();
        dialog.open();
        let _ = dialog.update(Message::Address("https://press.example.com".to_owned()));
        let _ = dialog.update(Message::Email("ann@example.com".to_owned()));
        let _ = dialog.update(Message::Password("correct horse battery".to_owned()));
        dialog
    }

    fn clicks(dialog: &ServerDialog, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(dialog.view(&localizer));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    fn shows(dialog: &ServerDialog, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(dialog.view(&localizer)).find(words).is_ok()
    }

    #[test]
    fn each_text_of_the_dialog_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_form_asks_for_the_address_the_email_and_the_password() {
        let mut dialog = ServerDialog::default();
        dialog.open();

        for words in [
            "Connect to a server",
            "Server address",
            "Email address",
            "Password",
            "Sign in",
            "Cancel",
        ] {
            assert!(shows(&dialog, words), "{words} is not in the dialog");
        }
    }

    #[test]
    fn sign_in_waits_until_each_field_has_text() {
        let mut dialog = ServerDialog::default();
        dialog.open();
        let _ = dialog.update(Message::Address("https://press.example.com".to_owned()));

        assert!(clicks(&dialog, "Sign in").is_empty());
        assert!(matches!(
            clicks(&filled(), "Sign in").as_slice(),
            [Message::SignIn]
        ));
    }

    #[test]
    fn an_address_without_http_is_a_problem_at_once() {
        let mut dialog = filled();
        let _ = dialog.update(Message::Address("press.example.com".to_owned()));

        let _ = dialog.update(Message::SignIn);

        assert!(shows(
            &dialog,
            "The server address must start with http:// or https://."
        ));
        assert!(!dialog.is_signing_in());
    }

    #[test]
    fn while_signing_in_the_button_waits() {
        let mut dialog = filled();

        let _ = dialog.update(Message::SignIn);

        assert!(dialog.is_signing_in());
        assert!(shows(&dialog, "Signing in…"));
        assert!(clicks(&dialog, "Signing in…").is_empty());
    }

    #[test]
    fn a_refusal_shows_the_message_of_the_server() {
        let mut dialog = filled();
        let _ = dialog.update(Message::SignIn);

        let _ = dialog.update(Message::SignedIn(Err(Problem::Refused(
            "The email address or the password is not correct.".to_owned(),
        ))));

        assert!(!dialog.is_signing_in());
        assert!(shows(
            &dialog,
            "The email address or the password is not correct."
        ));
    }

    fn ann() -> Connection {
        Connection {
            api: Api::new("https://press.example.com").unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    #[test]
    fn an_unauthenticated_refusal_is_an_ended_session() {
        let refusal = |code: &str| ClientError::Refused {
            code: code.to_owned(),
            message: "Sign in to use this function.".to_owned(),
        };

        assert_eq!(problem(refusal("unauthenticated")), Problem::Expired);
        assert_eq!(
            problem(refusal("forbidden")),
            Problem::Refused("Sign in to use this function.".to_owned())
        );
    }

    #[test]
    fn a_resumed_session_lists_the_projects_without_a_sign_in() {
        let mut dialog = ServerDialog::default();

        let _ = dialog.resume(ann());
        dialog.open();

        assert!(shows(&dialog, "Open a server document"));
        let _ = dialog.update(Message::Close);
        dialog.open();
        assert!(shows(&dialog, "Open a server document"));
    }

    #[test]
    fn an_ended_session_returns_to_the_sign_in_form() {
        let mut dialog = ServerDialog::default();
        let _ = dialog.resume(ann());
        dialog.open();

        let _ = dialog.update(Message::Loaded(Err(Problem::Expired)));

        assert!(shows(&dialog, "The session ended. Sign in again."));
        assert!(shows(&dialog, "Sign in"));
        assert!(shows(&dialog, "https://press.example.com"));
    }

    #[test]
    fn sign_out_returns_to_the_sign_in_form() {
        let mut dialog = ServerDialog::default();
        let _ = dialog.resume(ann());
        dialog.open();

        assert!(matches!(
            clicks(&dialog, "Sign out").as_slice(),
            [Message::SignOut]
        ));
        let _ = dialog.update(Message::SignOut);

        assert!(shows(&dialog, "Sign in"));
        assert!(!shows(&dialog, "Sign out"));
    }

    #[test]
    fn an_unreachable_server_shows_a_problem() {
        let mut dialog = filled();
        let _ = dialog.update(Message::SignIn);

        let _ = dialog.update(Message::SignedIn(Err(Problem::Unreachable)));

        assert!(shows(
            &dialog,
            "Presswork cannot connect to the server. Make sure that the address is correct."
        ));
    }

    #[test]
    fn cancel_closes_the_dialog_and_forgets_the_password() {
        let mut dialog = filled();

        assert!(matches!(
            clicks(&dialog, "Cancel").as_slice(),
            [Message::Close]
        ));
        let _ = dialog.update(Message::Close);

        assert!(!dialog.is_open());
        dialog.open();
        assert!(!shows(&dialog, "correct horse battery"));
        assert!(clicks(&dialog, "Sign in").is_empty());
    }

    const PRESS: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0001);
    const NOTES: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0002);
    const ATLAS: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0003);
    const MAIN: Uuid = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_0004);

    fn connection() -> Connection {
        Connection {
            api: Api::new("https://press.example.com").unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn main_document(project: Uuid) -> Document {
        Document {
            id: MAIN,
            project_id: project,
            path: "main.typ".to_owned(),
        }
    }

    fn shelves() -> Vec<Shelf> {
        let project = |id, name: &str| Project {
            id,
            organization_id: PRESS,
            name: name.to_owned(),
        };
        vec![
            Shelf {
                organization: "Field Press".to_owned(),
                project: project(NOTES, "Field Notes"),
                documents: vec![main_document(NOTES)],
            },
            Shelf {
                organization: "Field Press".to_owned(),
                project: project(ATLAS, "Atlas"),
                documents: Vec::new(),
            },
        ]
    }

    fn membership(role: Role) -> Membership {
        Membership {
            organization_id: PRESS,
            name: "Field Press".to_owned(),
            role,
        }
    }

    fn listed() -> Listed {
        Listed {
            memberships: vec![membership(Role::Member)],
            shelves: shelves(),
            me: None,
        }
    }

    #[test]
    fn only_organizations_with_the_administrator_role_are_administered() {
        let mut dialog = browsing();
        assert_eq!(dialog.administered(), Vec::<(Uuid, String)>::new());

        let _ = dialog.update(Message::Loaded(Ok(Listed {
            memberships: vec![membership(Role::Administrator)],
            shelves: Vec::new(),
            me: None,
        })));

        assert_eq!(dialog.administered(), [(PRESS, "Field Press".to_owned())]);
    }

    fn browsing() -> ServerDialog {
        let mut dialog = filled();
        let _ = dialog.update(Message::SignIn);
        let _ = dialog.update(Message::SignedIn(Ok(connection())));
        dialog
    }

    #[test]
    fn after_the_sign_in_the_dialog_lists_the_documents() {
        let mut dialog = browsing();
        assert!(dialog.is_open());
        assert!(shows(&dialog, "Presswork gets the projects."));

        let _ = dialog.update(Message::Loaded(Ok(listed())));

        assert!(shows(&dialog, "Open a server document"));
        assert!(shows(&dialog, "Field Press · Field Notes"));
        assert!(shows(&dialog, "main.typ"));
    }

    #[test]
    fn a_click_on_a_document_opens_it() {
        let mut dialog = browsing();
        let _ = dialog.update(Message::Loaded(Ok(listed())));

        let messages = clicks(&dialog, "main.typ");

        assert!(
            matches!(messages.as_slice(), [Message::Open(document)] if document.id == MAIN),
            "{messages:?}"
        );
        let _ = dialog.update(Message::Open(main_document(NOTES)));
        assert!(!dialog.is_open());
    }

    #[test]
    fn a_project_without_documents_offers_a_main_file() {
        let mut dialog = browsing();
        let _ = dialog.update(Message::Loaded(Ok(listed())));

        assert!(matches!(
            clicks(&dialog, "Make main.typ").as_slice(),
            [Message::Make(ATLAS)]
        ));
        let _ = dialog.update(Message::Made(Ok(main_document(ATLAS))));

        assert!(!shows(&dialog, "Make main.typ"));
    }

    #[test]
    fn a_listed_document_knows_its_organization() {
        let mut dialog = browsing();
        let _ = dialog.update(Message::Loaded(Ok(listed())));

        assert_eq!(
            dialog.organization_of(&main_document(NOTES)),
            Some((PRESS, "Field Press".to_owned()))
        );
        assert_eq!(dialog.organization_of(&main_document(Uuid::nil())), None);
    }

    #[test]
    fn a_failed_list_shows_the_problem() {
        let mut dialog = browsing();

        let _ = dialog.update(Message::Loaded(Err(Problem::Unreachable)));

        assert!(shows(
            &dialog,
            "Presswork cannot connect to the server. Make sure that the address is correct."
        ));
    }

    #[test]
    fn the_device_name_tells_the_operating_system() {
        let name = device_name();

        assert!(name.starts_with("Presswork on "), "{name}");
    }

    fn json(value: impl serde::Serialize) -> serde_json::Value {
        serde_json::to_value(value).unwrap()
    }

    fn server() -> String {
        let session = presswork_api::Session {
            id: Uuid::from_u128(5),
            device: device_name(),
            created_at: "2026-11-28T09:00:00Z".parse().unwrap(),
            last_used_at: "2026-11-28T09:00:00Z".parse().unwrap(),
            current: true,
        };
        let shelves = shelves();
        serve(vec![
            Route::json(
                "POST /api/v1/sessions",
                &json(presswork_api::SignedIn {
                    token: "pws_ann".to_owned(),
                    session,
                    user_name: "Ann".to_owned(),
                }),
            ),
            Route::json(
                "GET /api/v1/organizations",
                &json([membership(Role::Member)]),
            ),
            Route::json(
                &format!("GET /api/v1/organizations/{PRESS}/projects"),
                &json([&shelves[0].project, &shelves[1].project]),
            ),
            Route::json(
                &format!("GET /api/v1/projects/{NOTES}/documents"),
                &json([main_document(NOTES)]),
            ),
            Route::json(
                &format!("GET /api/v1/projects/{ATLAS}/documents"),
                &json(Vec::<Document>::new()),
            ),
            Route::json(
                &format!("POST /api/v1/projects/{ATLAS}/documents"),
                &json(main_document(ATLAS)),
            ),
        ])
    }

    fn on(base: &str) -> ServerDialog {
        let mut dialog = filled();
        let _ = dialog.update(Message::Address(base.to_owned()));
        dialog
    }

    fn closed_address() -> String {
        "http://127.0.0.1:1".to_owned()
    }

    #[test]
    fn a_sign_in_on_a_server_lists_its_projects_and_documents() {
        let base = server();
        let mut dialog = on(&base);

        let signed = run_task(dialog.update(Message::SignIn));
        let [Message::SignedIn(Ok(connection))] = signed.as_slice() else {
            panic!("{signed:?}");
        };
        let loaded = run_task(dialog.update(Message::SignedIn(Ok(connection.clone()))));

        assert_eq!(connection.user_name, "Ann");
        assert_eq!(connection.token, "pws_ann");
        assert!(
            matches!(loaded.as_slice(), [Message::Loaded(Ok(found))] if *found == listed()),
            "{loaded:?}"
        );
    }

    #[test]
    fn make_main_typ_asks_the_server_for_the_file() {
        let base = server();
        let mut dialog = on(&base);
        let signed = run_task(dialog.update(Message::SignIn));
        let [Message::SignedIn(Ok(connection))] = signed.as_slice() else {
            panic!("{signed:?}");
        };
        let _ = dialog.update(Message::SignedIn(Ok(connection.clone())));
        let _ = dialog.update(Message::Loaded(Ok(listed())));

        let made = run_task(dialog.update(Message::Make(ATLAS)));

        assert!(
            matches!(made.as_slice(), [Message::Made(Ok(document))] if *document == main_document(ATLAS)),
            "{made:?}"
        );
    }

    #[test]
    fn a_refusal_gives_the_message_of_the_server() {
        let base = serve(vec![
            Route::json(
                "POST /api/v1/sessions",
                &serde_json::json!({
                    "code": "unauthorized",
                    "message": "The email address or the password is not correct."
                }),
            )
            .status(401),
        ]);
        let mut dialog = on(&base);

        let signed = run_task(dialog.update(Message::SignIn));

        assert!(
            matches!(
                signed.as_slice(),
                [Message::SignedIn(Err(Problem::Refused(message)))]
                    if message == "The email address or the password is not correct."
            ),
            "{signed:?}"
        );
    }

    #[test]
    fn a_pasted_invite_message_fills_in_the_server_address_and_the_token() {
        let mut args = FluentArgs::new();
        args.set("organization", "Field Press");
        args.set("server", "https://press.example.com");
        args.set("token", "pwi_abc123");
        args.set("until", "2026-12-11");
        let message = Localizer::english().format("members-invite-message", &args);
        let mut dialog = ServerDialog::default();
        dialog.open();
        let _ = dialog.update(Message::Mode(Mode::Invite));

        let _ = dialog.update(Message::Token(message));

        assert_eq!(dialog.address, "https://press.example.com");
        assert_eq!(dialog.token, "pwi_abc123");
        let _ = dialog.update(Message::Token("pwr_typed".to_owned()));
        assert_eq!(
            (dialog.address.as_str(), dialog.token.as_str()),
            ("https://press.example.com", "pwr_typed")
        );
        let _ = dialog.update(Message::Token("pw".to_owned()));
        assert_eq!(dialog.token, "pw");
    }

    fn link(kind: Kind, token: &str) -> InviteLink {
        InviteLink {
            kind,
            server: "https://press.example.com".to_owned(),
            token: token.to_owned(),
        }
    }

    #[test]
    fn a_join_link_opens_the_invite_form_with_the_server_and_the_token() {
        let mut dialog = ServerDialog::default();

        dialog.open_link(link(Kind::Join, "pwi_abc123"));

        assert!(dialog.is_open());
        assert!(shows(&dialog, "Join with an invite"));
        assert_eq!(dialog.address, "https://press.example.com");
        assert_eq!(dialog.token, "pwi_abc123");
        assert!(clicks(&dialog, "Join").is_empty());
        assert!(!dialog.is_signing_in());
    }

    #[test]
    fn a_reset_link_opens_the_reset_form() {
        let mut dialog = ServerDialog::default();

        dialog.open_link(link(Kind::Reset, "pwr_abc123"));

        assert!(shows(&dialog, "Set a new password"));
        assert_eq!(dialog.token, "pwr_abc123");
    }

    #[test]
    fn a_link_while_signed_in_asks_to_sign_out_first() {
        let mut dialog = ServerDialog::default();
        let _ = dialog.resume(ann());

        dialog.open_link(link(Kind::Join, "pwi_abc123"));

        assert!(shows(&dialog, "Open a server document"));
        assert!(shows(
            &dialog,
            "You are signed in. To use the link, sign out."
        ));
        let _ = dialog.update(Message::SignOut);
        assert!(shows(&dialog, "Join with an invite"));
        assert_eq!(dialog.token, "pwi_abc123");
    }

    #[test]
    fn a_kept_session_after_a_link_asks_to_sign_out_first() {
        let mut dialog = ServerDialog::default();
        dialog.open_link(link(Kind::Join, "pwi_abc123"));

        let _ = dialog.resume(ann());

        assert!(shows(
            &dialog,
            "You are signed in. To use the link, sign out."
        ));
    }

    #[test]
    fn a_sign_out_after_a_join_returns_to_the_sign_in_form() {
        let mut dialog = invited("https://press.example.com", "pwi_used");
        let _ = dialog.update(Message::SignedIn(Ok(connection())));

        let _ = dialog.update(Message::SignOut);

        assert!(shows(&dialog, "Connect to a server"));
        assert!(!shows(&dialog, "pwi_used"));
    }

    #[test]
    fn a_pasted_link_fills_in_the_server_address_and_the_token() {
        let mut dialog = ServerDialog::default();
        dialog.open();
        let _ = dialog.update(Message::Mode(Mode::Invite));

        let _ = dialog.update(Message::Token(
            "presswork://join?server=https%3A%2F%2Fpress.example.com&token=pwi_abc".to_owned(),
        ));

        assert_eq!(dialog.address, "https://press.example.com");
        assert_eq!(dialog.token, "pwi_abc");
    }

    #[test]
    fn a_user_with_two_factor_sign_in_must_type_a_code() {
        let base = serve(vec![
            Route::json(
                "POST /api/v1/sessions",
                &serde_json::json!({
                    "code": "code_required",
                    "message": "Type the code from your authenticator app, or a recovery code."
                }),
            )
            .status(401),
        ]);
        let mut dialog = on(&base);

        let signed = run_task(dialog.update(Message::SignIn));
        let _ = dialog.update(Message::SignedIn(Err(Problem::CodeRequired)));

        assert!(
            matches!(
                signed.as_slice(),
                [Message::SignedIn(Err(Problem::CodeRequired))]
            ),
            "{signed:?}"
        );
        assert!(shows(&dialog, "Code from your authenticator app"));
        assert!(shows(
            &dialog,
            "Type the 6-digit code from your authenticator app, or one of your recovery codes."
        ));
        assert!(clicks(&dialog, "Sign in").is_empty());
        let _ = dialog.update(Message::Code("123 456".to_owned()));
        assert!(matches!(
            clicks(&dialog, "Sign in").as_slice(),
            [Message::SignIn]
        ));
        let _ = dialog.update(Message::Mode(Mode::Forgot));
        let _ = dialog.update(Message::Mode(Mode::SignIn));
        assert!(!shows(&dialog, "Code from your authenticator app"));
    }

    #[test]
    fn an_answer_without_a_message_gives_its_status() {
        let base = serve(vec![
            Route::new("POST /api/v1/sessions", "broken").status(500),
        ]);
        let mut dialog = on(&base);

        let signed = run_task(dialog.update(Message::SignIn));
        let _ = dialog.update(Message::SignedIn(Err(Problem::Status(500))));

        assert!(
            matches!(
                signed.as_slice(),
                [Message::SignedIn(Err(Problem::Status(500)))]
            ),
            "{signed:?}"
        );
        assert!(shows(&dialog, "The server answered with the status 500."));
    }

    #[test]
    fn a_server_that_does_not_answer_is_unreachable() {
        let mut dialog = on(&closed_address());

        let signed = run_task(dialog.update(Message::SignIn));

        assert!(
            matches!(
                signed.as_slice(),
                [Message::SignedIn(Err(Problem::Unreachable))]
            ),
            "{signed:?}"
        );
    }

    #[test]
    fn a_failed_main_file_shows_the_problem() {
        let mut dialog = browsing();
        let _ = dialog.update(Message::Loaded(Ok(listed())));

        let _ = dialog.update(Message::Made(Err(Problem::Status(502))));

        assert!(shows(&dialog, "The server answered with the status 502."));
    }

    #[test]
    fn make_without_a_list_does_nothing() {
        let mut dialog = filled();

        let made = run_task(dialog.update(Message::Make(ATLAS)));

        assert_eq!(made.len(), 0);
    }

    #[test]
    fn a_sign_in_after_the_dialog_closed_does_not_list_projects() {
        let mut dialog = filled();
        let _ = dialog.update(Message::SignIn);
        let _ = dialog.update(Message::Close);

        let _ = dialog.update(Message::SignedIn(Ok(connection())));

        dialog.open();
        assert!(shows(&dialog, "Server address"));
    }

    #[test]
    fn a_listed_project_gives_its_name() {
        let mut dialog = browsing();
        assert_eq!(dialog.project_name(NOTES), None);

        let _ = dialog.update(Message::Loaded(Ok(listed())));
        let _ = dialog.update(Message::Made(Ok(main_document(Uuid::nil()))));

        assert_eq!(dialog.project_name(NOTES), Some("Field Notes".to_owned()));
        assert_eq!(dialog.project_name(Uuid::nil()), None);
    }

    #[test]
    fn without_projects_a_member_asks_an_administrator() {
        let mut dialog = browsing();

        let _ = dialog.update(Message::Loaded(Ok(Listed::default())));

        assert!(shows(
            &dialog,
            "Your organizations have no projects. Ask an administrator of your organization to make one."
        ));
        assert!(!shows(&dialog, "Make project"));
    }

    fn administering() -> ServerDialog {
        let mut dialog = browsing();
        let _ = dialog.update(Message::Loaded(Ok(Listed {
            memberships: vec![membership(Role::Administrator)],
            shelves: Vec::new(),
            me: None,
        })));
        dialog
    }

    #[test]
    fn an_administrator_makes_the_first_project() {
        let project = Project {
            id: ATLAS,
            organization_id: PRESS,
            name: "Atlas".to_owned(),
        };
        let base = serve(vec![
            Route::json(
                &format!("POST /api/v1/organizations/{PRESS}/projects"),
                &json(&project),
            )
            .status(201),
        ]);
        let mut dialog = administering();
        assert!(shows(
            &dialog,
            "Your organizations have no projects yet. Make the first project below."
        ));
        assert!(clicks(&dialog, "Make project").is_empty());
        let _ = dialog.update(Message::ProjectName("Atlas".to_owned()));
        assert!(matches!(
            clicks(&dialog, "Make project").as_slice(),
            [Message::MakeProject]
        ));
        if let Some(browse) = &mut dialog.browse {
            browse.connection = Connection {
                api: Api::new(&base).unwrap(),
                ..browse.connection.clone()
            };
        }

        let made = run_task(dialog.update(Message::MakeProject));
        let [Message::ProjectMade(Ok(shelf))] = made.as_slice() else {
            panic!("{made:?}");
        };
        let _ = dialog.update(Message::ProjectMade(Ok(shelf.clone())));

        assert!(shows(&dialog, "Field Press · Atlas"));
        assert!(shows(&dialog, "Make main.typ"));
        assert_eq!(dialog.project_name, "");
    }

    fn invited(base: &str, token: &str) -> ServerDialog {
        let mut dialog = ServerDialog::default();
        dialog.open();
        for message in [
            Message::Mode(Mode::Invite),
            Message::Address(base.to_owned()),
            Message::Token(token.to_owned()),
            Message::Name("Bob".to_owned()),
            Message::Password("correct horse battery".to_owned()),
        ] {
            let _ = dialog.update(message);
        }
        dialog
    }

    #[test]
    fn the_sign_in_form_offers_an_invite_and_a_reset() {
        let mut dialog = ServerDialog::default();
        dialog.open();

        assert!(matches!(
            clicks(&dialog, "Use an invite").as_slice(),
            [Message::Mode(Mode::Invite)]
        ));
        assert!(matches!(
            clicks(&dialog, "Use a reset token").as_slice(),
            [Message::Mode(Mode::Reset)]
        ));
    }

    #[test]
    fn the_invite_form_asks_for_the_token_the_name_and_the_password() {
        let mut dialog = ServerDialog::default();
        dialog.open();
        let _ = dialog.update(Message::Mode(Mode::Invite));

        for words in [
            "Join with an invite",
            "Invite token",
            "Your name",
            "Password",
            "Back to sign-in",
        ] {
            assert!(shows(&dialog, words), "{words} is not in the form");
        }
        assert!(clicks(&dialog, "Join").is_empty());
        assert!(matches!(
            clicks(&invited("https://press.example.com", "pwi_x"), "Join").as_slice(),
            [Message::SignIn]
        ));
    }

    #[test]
    fn an_invite_signs_in_with_the_name_of_the_account() {
        let joined = presswork_api::Joined {
            organization_id: PRESS,
            role: Role::Member,
            token: "pws_bob".to_owned(),
            session: presswork_api::Session {
                id: Uuid::from_u128(6),
                device: device_name(),
                created_at: "2026-11-29T09:00:00Z".parse().unwrap(),
                last_used_at: "2026-11-29T09:00:00Z".parse().unwrap(),
                current: true,
            },
            user_name: "Bob Lee".to_owned(),
        };
        let base = serve(vec![
            Route::json("POST /api/v1/invites/pwi_good/accept", &json(joined)).status(201),
        ]);
        let mut dialog = invited(&base, " pwi_good ");

        let signed = run_task(dialog.update(Message::SignIn));

        assert!(
            matches!(
                signed.as_slice(),
                [Message::SignedIn(Ok(connection))]
                    if connection.token == "pws_bob" && connection.user_name == "Bob Lee"
            ),
            "{signed:?}"
        );
        assert!(shows(&dialog, "Wait…"));
    }

    #[test]
    fn a_token_that_is_not_valid_is_a_problem() {
        let mut dialog = invited(&closed_address(), "pwi_ab/cd");

        let signed = run_task(dialog.update(Message::SignIn));
        let [Message::SignedIn(Err(problem))] = signed.as_slice() else {
            panic!("{signed:?}");
        };
        let _ = dialog.update(Message::SignedIn(Err(problem.clone())));

        assert_eq!(*problem, Problem::Token);
        assert!(shows(
            &dialog,
            "The token is not correct. Copy all of the token that your administrator gave you."
        ));
    }

    #[test]
    fn a_reset_sets_the_password_and_returns_to_the_sign_in() {
        let base = serve(vec![
            Route::new("POST /api/v1/password-resets/pwr_good", "").status(204),
        ]);
        let mut dialog = ServerDialog::default();
        dialog.open();
        for message in [
            Message::Mode(Mode::Reset),
            Message::Address(base.clone()),
            Message::Token("pwr_good".to_owned()),
            Message::Password("a brand new password".to_owned()),
        ] {
            let _ = dialog.update(message);
        }
        assert!(shows(&dialog, "Set a new password"));

        let done = run_task(dialog.update(Message::SignIn));
        assert!(
            matches!(done.as_slice(), [Message::ResetDone(Ok(()))]),
            "{done:?}"
        );
        let _ = dialog.update(Message::ResetDone(Ok(())));

        assert!(shows(&dialog, "Connect to a server"));
        assert!(shows(
            &dialog,
            "Your password is changed. Sign in with the new password."
        ));
        assert!(!shows(&dialog, "a brand new password"));
    }

    #[test]
    fn a_forgotten_password_asks_the_server_for_a_reset_token() {
        let base = serve(vec![
            Route::new("POST /api/v1/password-resets", "").status(202),
        ]);
        let mut dialog = ServerDialog::default();
        dialog.open();
        assert!(matches!(
            clicks(&dialog, "Forgotten password").as_slice(),
            [Message::Mode(Mode::Forgot)]
        ));
        let _ = dialog.update(Message::Mode(Mode::Forgot));
        assert!(shows(&dialog, "Get a reset token"));
        assert!(clicks(&dialog, "Send a reset token").is_empty());
        let _ = dialog.update(Message::Address(base));
        let _ = dialog.update(Message::Email("ann@example.com".to_owned()));

        let asked = run_task(dialog.update(Message::SignIn));
        assert!(
            matches!(asked.as_slice(), [Message::ResetAsked(Ok(()))]),
            "{asked:?}"
        );
        let _ = dialog.update(Message::ResetAsked(Ok(())));

        assert!(shows(&dialog, "Set a new password"));
        assert!(shows(
            &dialog,
            "If the email address has an account, the server sent a reset token to it. Type the token and a new password."
        ));
    }

    #[test]
    fn a_server_without_email_tells_why_it_sends_no_token() {
        let mut dialog = ServerDialog::default();
        dialog.open();
        let _ = dialog.update(Message::Mode(Mode::Forgot));

        let _ = dialog.update(Message::ResetAsked(Err(Problem::Refused(
            "This server cannot send email. Ask an administrator for a reset token.".to_owned(),
        ))));

        assert!(shows(&dialog, "Get a reset token"));
        assert!(shows(
            &dialog,
            "This server cannot send email. Ask an administrator for a reset token."
        ));
    }

    #[test]
    fn close_forgets_the_token() {
        let mut dialog = invited("https://press.example.com", "pwi_secret");

        let _ = dialog.update(Message::Close);

        dialog.open();
        assert!(!shows(&dialog, "pwi_secret"));
    }

    #[test]
    fn the_debug_text_of_a_connection_hides_the_token() {
        let text = format!("{:?}", connection());

        assert!(!text.contains("pws_ann"), "{text}");
        assert!(text.contains("[removed]"), "{text}");
    }
}
