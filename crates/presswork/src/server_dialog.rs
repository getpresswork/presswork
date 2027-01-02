use std::fmt;

use iced::widget::{button, operation, row};
use iced::{Element, Task};
use presswork_api::{Document, IN_PROGRESS, Me, Membership, PackageDraft, Project, Rights, Role};
use presswork_client::{Api, ClientError};
use presswork_ui::control::WithKeys as _;
use presswork_ui::dialog::{Dialog, Width};
use presswork_ui::status::{status, trouble};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{dialog_button, field, text};
use presswork_ui::{font_size, form, space as gap};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::invite_link::{InviteLink, Kind};

const MAIN_FILE: &str = "main.typ";
/// The usual name of the main file of a package.
const LIBRARY: &str = "lib.typ";
pub(crate) const CODE_INPUT: &str = "server-code";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 47] = [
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
    "server-answer-wrong-credentials",
    "server-answer-wrong-code",
    "server-answer-mail-off",
    "server-answer-forbidden",
    "server-answer-link-not-valid",
    "server-answer-not-found",
    "server-answer-internal",
    "server-signed-in-title",
    "server-signed-in",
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
    /// The text for an answer that is always the same.
    Answer(&'static str),
    Refused(String),
    Status(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shelf {
    pub(crate) organization: String,
    pub(crate) project: Project,
    pub(crate) documents: Vec<Document>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Organization {
    pub(crate) id: Uuid,
    pub(crate) name: String,
}

impl fmt::Display for Organization {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Listed {
    pub(crate) memberships: Vec<Membership>,
    pub(crate) shelves: Vec<Shelf>,
    pub(crate) me: Option<Me>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum Shelves<'a> {
    Loading,
    Failed(&'a Problem),
    Loaded(&'a [Shelf]),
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
    OpenProject(Uuid),
    Rename(Uuid),
    NewName(String),
    SaveName,
    CancelName,
    Renamed(Result<Project, Problem>),
    Made(Result<Document, Problem>),
    Choose(Organization),
    SignOut,
    Close,
}

/// The field for the new name of a project.
pub(crate) const NAME_INPUT: &str = "project-name";

/// The new name of a project, before the server has it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Renaming {
    project: Uuid,
    name: String,
    waits: bool,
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

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Account {
    pub(crate) id: Option<Uuid>,
    pub(crate) administers: bool,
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
    signing_in: bool,
    problem: Option<Problem>,
    browse: Option<Browse>,
    renaming: Option<Renaming>,
}

impl ServerDialog {
    pub(crate) fn open(&mut self) {
        self.open = true;
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    #[cfg(test)]
    pub(crate) fn fields(&self) -> [&str; 3] {
        [&self.address, &self.email, &self.password]
    }

    pub(crate) fn form(&self) -> Option<Mode> {
        self.browse.is_none().then_some(self.mode)
    }

    pub(crate) fn needs_code(&self) -> bool {
        self.browse.is_none() && self.asks_for_code()
    }

    /// A person with an account and two-factor sign-in also needs a code for an invite.
    fn asks_for_code(&self) -> bool {
        self.needs_code && matches!(self.mode, Mode::SignIn | Mode::Invite)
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

    pub(crate) fn host(&self) -> Option<&str> {
        self.browse
            .as_ref()
            .map(|browse| server_host(browse.connection.api.server()))
    }

    pub(crate) fn shelves(&self) -> Shelves<'_> {
        match self.browse.as_ref().map(|browse| &browse.listing) {
            Some(Listing::Loaded(listed)) => Shelves::Loaded(&listed.shelves),
            Some(Listing::Failed(problem)) => Shelves::Failed(problem),
            Some(Listing::Loading) | None => Shelves::Loading,
        }
    }

    pub(crate) fn problem(&self) -> Option<&Problem> {
        self.problem.as_ref()
    }

    pub(crate) fn main_document(&self, project: Uuid) -> Option<Document> {
        main_document(&self.documents_of(project)).cloned()
    }

    pub(crate) fn refresh(&self) -> Task<Message> {
        self.browse.as_ref().map_or_else(Task::none, |browse| {
            Task::perform(shelves(browse.connection.clone()), Message::Loaded)
        })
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

    /// The part of a package that a project is, or `None` for a book.
    pub(crate) fn draft_of(&self, project: Uuid) -> Option<&PackageDraft> {
        let mut listed = self.listed().iter();
        let found = listed.find(|shelf| shelf.project.id == project)?;
        found.project.draft.as_ref()
    }

    /// All projects, or none before the list came.
    pub(crate) fn listed(&self) -> &[Shelf] {
        match self.shelves() {
            Shelves::Loaded(shelves) => shelves,
            Shelves::Loading | Shelves::Failed(_) => &[],
        }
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
            .map_or_default(|shelf| shelf.documents.clone())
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

    pub(crate) fn organizations(&self) -> Vec<Organization> {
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
            .map(|membership| Organization {
                id: membership.organization_id,
                name: membership.name.clone(),
            })
            .collect()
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

    pub(crate) fn account(&self, organization: Option<Uuid>) -> Account {
        let id = match &self.browse {
            Some(Browse {
                listing: Listing::Loaded(listed),
                ..
            }) => listed.me.as_ref().map(|me| me.id),
            _ => None,
        };
        Account {
            id,
            administers: self
                .administered()
                .iter()
                .any(|(administered, _)| Some(*administered) == organization),
        }
    }

    /// Nothing before the server answers.
    pub(crate) fn rights(&self, organization: Uuid) -> Option<Rights> {
        let Listing::Loaded(listed) = &self.browse.as_ref()?.listing else {
            return None;
        };
        listed
            .memberships
            .iter()
            .find(|membership| membership.organization_id == organization)
            .map(Membership::rights)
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
                    self.close();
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
                    match result {
                        Ok(listed) => browse.listing = Listing::Loaded(listed),
                        Err(problem) if matches!(browse.listing, Listing::Loaded(_)) => {
                            tracing::warn!(?problem, "The projects were not listed again");
                        }
                        Err(problem) => browse.listing = Listing::Failed(problem),
                    }
                }
            }
            Message::OpenProject(project) => {
                self.problem = None;
                if self.main_document(project).is_none() {
                    return self.make(project);
                }
            }
            Message::Made(Ok(document)) => self.add(document),
            Message::Made(Err(problem)) => self.problem = Some(problem),
            message @ (Message::Rename(_)
            | Message::NewName(_)
            | Message::SaveName
            | Message::CancelName
            | Message::Renamed(_)) => return self.rename(message),
            Message::SignOut => return self.sign_out(),
            Message::Close => self.close(),
            Message::Choose(_) => {}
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

    /// The project with a name field, and the name in the field.
    pub(crate) fn renaming(&self) -> Option<(Uuid, &str)> {
        let renaming = self.renaming.as_ref()?;
        Some((renaming.project, renaming.name.as_str()))
    }

    fn rename(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Rename(project) => {
                let Some(name) = self.project_name(project) else {
                    return Task::none();
                };
                self.problem = None;
                self.renaming = Some(Renaming {
                    project,
                    name,
                    waits: false,
                });
                return operation::focus(NAME_INPUT).chain(operation::select_all(NAME_INPUT));
            }
            Message::NewName(name) => {
                if let Some(renaming) = self.renaming.as_mut().filter(|renaming| !renaming.waits) {
                    renaming.name = name;
                }
            }
            Message::SaveName => return self.save_name(),
            Message::CancelName => self.renaming = None,
            Message::Renamed(Ok(project)) => {
                self.renaming = None;
                self.named(project);
            }
            Message::Renamed(Err(problem)) => {
                self.problem = Some(problem);
                if let Some(renaming) = &mut self.renaming {
                    renaming.waits = false;
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn save_name(&mut self) -> Task<Message> {
        let asked = self.renaming.as_ref().filter(|renaming| !renaming.waits);
        let Some((project, name)) =
            asked.map(|asked| (asked.project, asked.name.trim().to_owned()))
        else {
            return Task::none();
        };
        let old = self.project_name(project);
        let Some(browse) = self
            .browse
            .as_ref()
            .filter(|_| !name.is_empty() && old.as_ref() != Some(&name))
        else {
            self.renaming = None;
            return Task::none();
        };
        let Connection { api, token, .. } = browse.connection.clone();
        if let Some(renaming) = &mut self.renaming {
            renaming.waits = true;
        }
        self.problem = None;
        Task::perform(
            async move {
                api.rename_project(&token, project, &name)
                    .await
                    .map_err(problem)
            },
            Message::Renamed,
        )
    }

    fn named(&mut self, project: Project) {
        if let Some(Browse {
            listing: Listing::Loaded(listed),
            ..
        }) = &mut self.browse
            && let Some(shelf) = listed
                .shelves
                .iter_mut()
                .find(|shelf| shelf.project.id == project.id)
        {
            shelf.project = project;
        }
    }

    fn end(&mut self, problem: Option<Problem>) {
        self.browse = None;
        self.renaming = None;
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

    fn typed_code(&self) -> Option<String> {
        self.needs_code.then(|| self.code.trim().to_owned())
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
            Mode::Invite if self.needs_code => vec![
                &self.address,
                &self.token,
                &self.name,
                &self.password,
                &self.code,
            ],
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
        if !self.address.contains("://") {
            self.address = format!("https://{}", self.address.trim());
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
        let code = self.typed_code();
        Task::perform(
            async move {
                let joined = api
                    .accept_invite(&token, &name, &password, &device_name(), code.as_deref())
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
        let code = self.typed_code();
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

    /// Finds the main file of a project that had no files when the list came, or makes it.
    fn make(&self, project: Uuid) -> Task<Message> {
        let Some(browse) = &self.browse else {
            return Task::none();
        };
        let Connection { api, token, .. } = browse.connection.clone();
        Task::perform(
            async move {
                let documents = api.documents(&token, project).await.map_err(problem)?;
                match main_document(&documents) {
                    Some(document) => Ok(document.clone()),
                    None => api
                        .create_document(&token, project, MAIN_FILE)
                        .await
                        .map_err(problem),
                }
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
        match &self.browse {
            Some(browse) => self.signed_in_view(browse, localizer),
            None => self.form_view(localizer),
        }
    }

    fn form_view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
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
        let words = |id: &str| localizer.text(id);
        let input = |value: &str, placeholder: &str, change: fn(String) -> Message| {
            field(placeholder, value)
                .on_input(change)
                .on_submit(Message::SignIn)
        };
        let is_wrong = self.problem == Some(Problem::Address);
        let address = input(
            &self.address,
            &words("server-address-placeholder"),
            Message::Address,
        )
        .style(style::field_or_error(!is_wrong));
        let mut dialog = Dialog::new(words(title_id), Width::Question)
            .push(form::stacked(words("server-address"), address));
        dialog = match self.mode {
            Mode::SignIn | Mode::Forgot => dialog.push(form::stacked(
                words("server-email"),
                input(&self.email, "", Message::Email),
            )),
            Mode::Invite => dialog
                .push(form::stacked(
                    words("server-invite-token"),
                    input(&self.token, "", Message::Token),
                ))
                .push(form::stacked(
                    words("server-name"),
                    input(&self.name, "", Message::Name),
                )),
            Mode::Reset => dialog.push(form::stacked(
                words("server-reset-token"),
                input(&self.token, "", Message::Token),
            )),
        };
        let hint = match self.mode {
            Mode::SignIn | Mode::Forgot => None,
            Mode::Invite => Some(words("server-invite-hint")),
            Mode::Reset => Some(words("server-password-hint")),
        };
        if self.mode != Mode::Forgot {
            let password = input(&self.password, "", Message::Password).secure(true);
            dialog = dialog.push(form::stacked(
                words(password_id),
                form::with_note(password, hint, None),
            ));
        }
        let code = self.asks_for_code().then(|| self.code_view(localizer));
        let submit = match (self.signing_in, self.mode) {
            (true, Mode::SignIn) => "server-signing-in",
            (true, _) => "server-busy",
            (false, _) => submit_id,
        };
        dialog
            .push_maybe(code)
            .push_maybe(self.note.map(|note| note_view(note, localizer)))
            .push(self.links(localizer))
            .problem(self.problem_view(localizer))
            .leave(words("server-cancel"), Message::Close)
            .main(words(submit), self.ready().then_some(Message::SignIn))
            .view()
    }

    fn code_view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let code = field("", &self.code)
            .id(CODE_INPUT)
            .on_input(Message::Code)
            .on_submit(Message::SignIn);
        let hint = localizer.text("server-code-hint");
        form::stacked(
            localizer.text("server-code"),
            form::with_note(code, Some(hint), None),
        )
    }

    /// The other ways to a session.
    fn links<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let modes: Vec<(Mode, &str)> = match self.mode {
            Mode::SignIn => vec![
                (Mode::Invite, "server-have-invite"),
                (Mode::Reset, "server-have-reset"),
                (Mode::Forgot, "server-forgot"),
            ],
            Mode::Invite | Mode::Reset | Mode::Forgot => vec![(Mode::SignIn, "server-back")],
        };
        let mut links = row![].spacing(gap::L);
        for (mode, id) in modes {
            links = links.push(
                button(text(localizer.text(id)).size(font_size::SMALL))
                    .padding(0)
                    .style(style::link)
                    .on_press(Message::Mode(mode))
                    .with_keys(),
            );
        }
        links.wrap().into()
    }

    fn signed_in_view<'a>(&self, browse: &Browse, localizer: &Localizer) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        args.set(
            "server",
            server_host(browse.connection.api.server()).to_owned(),
        );
        args.set("user", browse.connection.user_name.clone());
        let sign_out = dialog_button(localizer.text("server-sign-out"), style::secondary)
            .on_press(Message::SignOut)
            .with_keys();
        Dialog::new(localizer.text("server-signed-in-title"), Width::Question)
            .push(text(localizer.format("server-signed-in", &args)))
            .problem(self.problem_view(localizer))
            .beside_the_buttons(sign_out)
            .leave(localizer.text("server-close"), Message::Close)
            .view()
    }

    pub(crate) fn add_shelf(&mut self, made: Shelf) {
        if let Some(Browse {
            listing: Listing::Loaded(listed),
            ..
        }) = &mut self.browse
        {
            listed
                .shelves
                .retain(|shelf| shelf.project.id != made.project.id);
            listed.shelves.push(made);
        }
    }

    fn problem_view<'a>(&self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        self.problem
            .as_ref()
            .map(|problem| trouble(problem_text(problem, localizer)))
    }
}

pub(crate) fn main_document(documents: &[Document]) -> Option<&Document> {
    documents
        .iter()
        .find(|document| document.path == MAIN_FILE)
        .or_else(|| documents.iter().find(|document| document.path == LIBRARY))
        .or_else(|| {
            documents.iter().find(|document| {
                std::path::Path::new(&document.path)
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("typ"))
            })
        })
}

pub(crate) fn server_host(server: &str) -> &str {
    let host = server
        .strip_prefix("https://")
        .or_else(|| server.strip_prefix("http://"))
        .unwrap_or(server);
    host.trim_end_matches('/')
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
    status(Tone::Success, localizer.text(id))
}

pub(crate) fn problem(error: ClientError) -> Problem {
    match error {
        ClientError::Address => Problem::Address,
        ClientError::Token => Problem::Token,
        ClientError::Refused { code, .. } if code == "unauthenticated" => Problem::Expired,
        ClientError::Refused { code, .. } if code == "code_required" => Problem::CodeRequired,
        ClientError::Refused { code, .. } if code == IN_PROGRESS => Problem::Unreachable,
        ClientError::Refused { code, message } => {
            answer(&code).map_or(Problem::Refused(message), Problem::Answer)
        }
        ClientError::Status(status) => Problem::Status(status),
        _ => Problem::Unreachable,
    }
}

/// The server writes in English. The app has its own text for the answers that are always the same.
fn answer(code: &str) -> Option<&'static str> {
    match code {
        "wrong_credentials" => Some("server-answer-wrong-credentials"),
        "wrong_code" => Some("server-answer-wrong-code"),
        "mail_off" => Some("server-answer-mail-off"),
        "forbidden" => Some("server-answer-forbidden"),
        "link_not_valid" => Some("server-answer-link-not-valid"),
        "not_found" => Some("server-answer-not-found"),
        "internal" => Some("server-answer-internal"),
        _ => None,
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
        Problem::Answer(id) => localizer.text(id),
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
    use presswork_i18n::Language;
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
        let _ = dialog.update(Message::Address("ftp://press.example.com".to_owned()));

        let _ = dialog.update(Message::SignIn);

        assert!(shows(
            &dialog,
            "The server address must start with http:// or https://."
        ));
        assert!(!dialog.is_signing_in());
    }

    #[test]
    fn an_address_without_its_start_uses_https() {
        let mut dialog = filled();
        let _ = dialog.update(Message::Address(" press.example.com ".to_owned()));

        let _ = dialog.update(Message::SignIn);

        assert_eq!(dialog.fields()[0], "https://press.example.com");
        assert!(dialog.is_signing_in());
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
            problem(refusal("conflict")),
            Problem::Refused("Sign in to use this function.".to_owned())
        );
    }

    #[test]
    fn an_answer_that_is_always_the_same_has_the_language_of_the_person() {
        let answer = problem(ClientError::Refused {
            code: "forbidden".to_owned(),
            message: "You do not have the permission for this function.".to_owned(),
        });

        assert_eq!(
            problem_text(&answer, &Localizer::english()),
            "You do not have the permission for this function."
        );
        assert_eq!(
            problem_text(&answer, &Localizer::new(Language::Spanish)),
            "No tiene permiso para usar esta función."
        );
    }

    #[test]
    fn long_links_go_to_the_next_line() {
        let dialog = filled();
        let localizer = Localizer::new(Language::Spanish);
        let mut ui = simulator(dialog.view(&localizer));

        let mut bounds = |words: &str| ui.find(words).unwrap().bounds();
        let (invite, forgot) = (
            bounds("Usar una invitación"),
            bounds("Olvidé mi contraseña"),
        );

        assert_eq!(invite.height, forgot.height);
        assert!(forgot.y > invite.y);
    }

    #[test]
    fn a_resumed_session_lists_the_projects_without_a_sign_in() {
        let mut dialog = ServerDialog::default();
        assert_eq!(dialog.host(), None);

        let _ = dialog.resume(ann());

        assert!(!dialog.is_open());
        assert_eq!(dialog.host(), Some("press.example.com"));
        assert!(matches!(dialog.shelves(), Shelves::Loading));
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

    fn main_file(project: Uuid) -> Document {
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
            draft: None,
        };
        vec![
            Shelf {
                organization: "Field Press".to_owned(),
                project: project(NOTES, "Field Notes"),
                documents: vec![main_file(NOTES)],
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
            role_name: None,
            permissions: None,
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
    fn after_the_sign_in_the_dialog_closes_and_has_the_projects() {
        let mut dialog = browsing();
        assert!(!dialog.is_open());
        assert!(matches!(dialog.shelves(), Shelves::Loading));

        let _ = dialog.update(Message::Loaded(Ok(listed())));

        assert!(matches!(dialog.shelves(), Shelves::Loaded(found) if found == shelves()));
    }

    #[test]
    fn a_project_opens_at_its_main_file() {
        let mut dialog = browsing();
        let _ = dialog.update(Message::Loaded(Ok(listed())));
        let named = |path: &str| Document {
            path: path.to_owned(),
            ..main_file(NOTES)
        };

        assert_eq!(dialog.main_document(NOTES), Some(main_file(NOTES)));
        assert_eq!(dialog.main_document(ATLAS), None);
        let found = |paths: &[&str]| {
            let documents: Vec<Document> = paths.iter().map(|path| named(path)).collect();
            main_document(&documents).map(|document| document.path.clone())
        };
        assert_eq!(
            found(&["chapters/one.typ", "main.typ"]),
            Some("main.typ".to_owned())
        );
        assert_eq!(
            found(&["notes.md", "paper.typ"]),
            Some("paper.typ".to_owned())
        );
        assert_eq!(found(&["notes.md"]), None);
    }

    #[test]
    fn a_new_main_file_goes_into_the_list() {
        let mut dialog = browsing();
        let _ = dialog.update(Message::Loaded(Ok(listed())));

        let _ = dialog.update(Message::Made(Ok(main_file(ATLAS))));

        assert_eq!(dialog.main_document(ATLAS), Some(main_file(ATLAS)));
    }

    #[test]
    fn a_failed_new_list_keeps_the_projects() {
        let mut dialog = browsing();
        let _ = dialog.update(Message::Loaded(Ok(listed())));

        let _ = dialog.update(Message::Loaded(Err(Problem::Unreachable)));

        assert!(matches!(dialog.shelves(), Shelves::Loaded(found) if found == shelves()));
    }

    #[test]
    fn a_listed_document_knows_its_organization() {
        let mut dialog = browsing();
        let _ = dialog.update(Message::Loaded(Ok(listed())));

        assert_eq!(
            dialog.organization_of(&main_file(NOTES)),
            Some((PRESS, "Field Press".to_owned()))
        );
        assert_eq!(dialog.organization_of(&main_file(Uuid::nil())), None);
    }

    #[test]
    fn a_failed_list_shows_the_problem() {
        let mut dialog = browsing();

        let _ = dialog.update(Message::Loaded(Err(Problem::Unreachable)));

        assert!(matches!(
            dialog.shelves(),
            Shelves::Failed(Problem::Unreachable)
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
                &json([main_file(NOTES)]),
            ),
            Route::json(
                &format!("GET /api/v1/projects/{ATLAS}/documents"),
                &json(Vec::<Document>::new()),
            ),
            Route::json(
                &format!("POST /api/v1/projects/{ATLAS}/documents"),
                &json(main_file(ATLAS)),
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
    fn an_empty_project_gets_a_main_file_before_it_opens() {
        let base = server();
        let mut dialog = on(&base);
        let signed = run_task(dialog.update(Message::SignIn));
        let [Message::SignedIn(Ok(connection))] = signed.as_slice() else {
            panic!("{signed:?}");
        };
        let _ = dialog.update(Message::SignedIn(Ok(connection.clone())));
        let _ = dialog.update(Message::Loaded(Ok(listed())));

        let made = run_task(dialog.update(Message::OpenProject(ATLAS)));

        assert!(
            matches!(made.as_slice(), [Message::Made(Ok(document))] if *document == main_file(ATLAS)),
            "{made:?}"
        );
        assert_eq!(
            run_task(dialog.update(Message::OpenProject(NOTES))).len(),
            0
        );
    }

    #[test]
    fn a_project_whose_files_came_after_the_list_keeps_its_main_file() {
        let base = server();
        let mut dialog = on(&base);
        let signed = run_task(dialog.update(Message::SignIn));
        let [Message::SignedIn(Ok(connection))] = signed.as_slice() else {
            panic!("{signed:?}");
        };
        let _ = dialog.update(Message::SignedIn(Ok(connection.clone())));
        let mut early = listed();
        early.shelves[0].documents.clear();
        let _ = dialog.update(Message::Loaded(Ok(early)));

        // The test server refuses a new file in this project.
        let found = run_task(dialog.update(Message::OpenProject(NOTES)));

        assert!(
            matches!(found.as_slice(), [Message::Made(Ok(document))] if *document == main_file(NOTES)),
            "{found:?}"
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

        assert!(shows(
            &dialog,
            "You are signed in to press.example.com as Ann."
        ));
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
        dialog.open();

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
    fn an_invite_for_an_account_with_two_factor_sign_in_also_needs_a_code() {
        let mut dialog = on("https://press.example.com");
        let _ = dialog.update(Message::Mode(Mode::Invite));
        let _ = dialog.update(Message::Token("pwi_abc".to_owned()));
        let _ = dialog.update(Message::Name("Ann".to_owned()));
        let _ = dialog.update(Message::Password("correct horse battery".to_owned()));
        assert!(dialog.ready());

        let _ = dialog.update(Message::SignedIn(Err(Problem::CodeRequired)));

        assert!(shows(&dialog, "Code from your authenticator app"));
        assert!(dialog.needs_code());
        assert!(!dialog.ready());
        let _ = dialog.update(Message::Code(" 123456 ".to_owned()));
        assert!(dialog.ready());
        assert_eq!(dialog.typed_code().as_deref(), Some("123456"));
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

        assert_eq!(dialog.problem(), Some(&Problem::Status(502)));
    }

    fn atlas(name: &str) -> String {
        format!(r#"{{"id":"{ATLAS}","organization_id":"{PRESS}","name":"{name}","draft":null}}"#)
    }

    fn renaming_atlas(base: &str, name: &str) -> ServerDialog {
        let mut dialog = filled();
        let _ = dialog.update(Message::SignIn);
        let _ = dialog.update(Message::SignedIn(Ok(Connection {
            api: Api::new(base).unwrap(),
            ..connection()
        })));
        let _ = dialog.update(Message::Loaded(Ok(listed())));
        let _ = dialog.update(Message::Rename(ATLAS));
        assert_eq!(dialog.renaming(), Some((ATLAS, "Atlas")));
        let _ = dialog.update(Message::NewName(name.to_owned()));
        dialog
    }

    #[test]
    fn a_new_name_of_a_project_goes_to_the_server_and_into_the_list() {
        let route = Route::new(
            &format!("PATCH /api/v1/projects/{ATLAS}"),
            atlas("World Atlas"),
        );
        let mut dialog = renaming_atlas(&serve(vec![route]), " World Atlas ");

        let answers = run_task(dialog.update(Message::SaveName));
        for answer in answers {
            let _ = dialog.update(answer);
        }

        assert_eq!(dialog.renaming(), None);
        assert_eq!(dialog.project_name(ATLAS).as_deref(), Some("World Atlas"));
    }

    #[test]
    fn an_empty_name_and_an_equal_name_change_nothing() {
        for name in ["  ", "Atlas"] {
            let mut dialog = renaming_atlas(&serve(Vec::new()), name);

            let answers = run_task(dialog.update(Message::SaveName));

            assert_eq!(answers.len(), 0, "{name:?}");
            assert_eq!(dialog.renaming(), None);
            assert_eq!(dialog.project_name(ATLAS).as_deref(), Some("Atlas"));
        }
    }

    #[test]
    fn a_name_that_the_server_refuses_stays_in_its_field() {
        let mut dialog = renaming_atlas(&serve(Vec::new()), "Field Notes");
        let _ = dialog.update(Message::SaveName);
        let _ = dialog.update(Message::NewName(
            "Typed while the server answers".to_owned(),
        ));

        let _ = dialog.update(Message::Renamed(Err(Problem::Status(409))));

        assert_eq!(dialog.renaming(), Some((ATLAS, "Field Notes")));
        assert_eq!(dialog.problem(), Some(&Problem::Status(409)));
        let _ = dialog.update(Message::CancelName);
        assert_eq!(dialog.renaming(), None);
    }

    #[test]
    fn make_without_a_list_does_nothing() {
        let mut dialog = filled();

        let made = run_task(dialog.update(Message::OpenProject(ATLAS)));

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
        let _ = dialog.update(Message::Made(Ok(main_file(Uuid::nil()))));

        assert_eq!(dialog.project_name(NOTES), Some("Field Notes".to_owned()));
        assert_eq!(dialog.project_name(Uuid::nil()), None);
    }

    #[test]
    fn a_project_from_this_app_goes_into_the_list() {
        let mut dialog = browsing();
        let _ = dialog.update(Message::Loaded(Ok(Listed::default())));

        dialog.add_shelf(shelves().remove(0));

        assert_eq!(dialog.project_name(NOTES), Some("Field Notes".to_owned()));
    }

    #[test]
    fn the_server_name_has_no_scheme_and_no_end_slash() {
        assert_eq!(
            server_host("https://press.example.com/"),
            "press.example.com"
        );
        assert_eq!(server_host("http://127.0.0.1:8080"), "127.0.0.1:8080");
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
