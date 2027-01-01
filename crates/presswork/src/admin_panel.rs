use std::fmt;

use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, rule, space};
use iced::{Element, Fill, Task};
use jiff::tz::TimeZone;
use presswork_api::{
    AuditAction, AuditEvent, CreatedInvite, NewInvite, OrganizationMember, OrganizationOverview,
    PendingInvite, Role, RoleChange,
};
use presswork_i18n::{dates, numbers};
use presswork_ui::confirm::confirms;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{pick_list, text, text_input};
use presswork_ui::{font, font_size, line_height, size, space as gap};
use uuid::Uuid;

use presswork_ui::widget::scrollable;
use presswork_ui::widget::small_button;

use crate::account_panel::{self, AccountPanel};
use crate::claude_panel::{self, ClaudePanel};
use crate::confirm::{self, Asked};
use crate::house_style_panel::{self, HouseStylePanel};
use crate::i18n::{FluentArgs, Localizer};
use crate::invite_link::{InviteLink, Kind};
use crate::server_dialog::{self, Connection, Problem};
use crate::server_panel::{self, Page, ServerPanel};

const SIDEBAR_WIDTH: f32 = 240.0;
const CONTENT_WIDTH: f32 = 860.0;
const FIGURE_LABEL: f32 = 200.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 52] = [
    "menu-admin",
    "admin-title",
    "admin-close",
    "admin-section-overview",
    "admin-section-members",
    "admin-section-invites",
    "admin-section-activity",
    "admin-stat-members",
    "admin-stat-administrators",
    "admin-stat-invites",
    "admin-stat-projects",
    "admin-stat-documents",
    "admin-stat-open-tickets",
    "admin-stat-works",
    "admin-stat-files",
    "admin-stat-storage",
    "admin-files-in-progress",
    "admin-files-failed",
    "members-role-administrator",
    "members-role-member",
    "members-remove",
    "members-remove-confirm",
    "members-invites",
    "members-no-invites",
    "members-valid-until",
    "members-revoke",
    "members-invite-title",
    "members-email-placeholder",
    "members-make-invite",
    "members-invite-made",
    "members-invite-emailed",
    "members-copy",
    "members-copy-message",
    "members-invite-message",
    "members-no-activity",
    "audit-server-command",
    "audit-role-administrator",
    "audit-role-member",
    "audit-invite-made",
    "audit-invite-revoked",
    "audit-invite-accepted",
    "audit-role-changed",
    "audit-member-removed",
    "audit-permission-requested",
    "audit-permission-allowed",
    "audit-permission-refused",
    "audit-project-archived",
    "audit-project-deleted",
    "audit-project-restored",
    "audit-package-archived",
    "audit-package-deleted",
    "audit-package-restored",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Choice<T> {
    pub(crate) value: T,
    pub(crate) name: String,
}

impl<T> fmt::Display for Choice<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Team {
    pub(crate) overview: OrganizationOverview,
    pub(crate) members: Vec<OrganizationMember>,
    pub(crate) invites: Vec<PendingInvite>,
    pub(crate) events: Vec<AuditEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Section {
    #[default]
    Overview,
    Members,
    Invites,
    HouseStyle,
    Claude,
    Activity,
    Server,
    Organizations,
    Users,
    Jobs,
    Sessions,
    Tokens,
    Password,
    TwoFactor,
    Email,
}

impl Section {
    const ACCOUNT: [Self; 5] = [
        Self::Sessions,
        Self::Tokens,
        Self::Password,
        Self::TwoFactor,
        Self::Email,
    ];
    const ORGANIZATION: [Self; 6] = [
        Self::Overview,
        Self::Members,
        Self::Invites,
        Self::HouseStyle,
        Self::Claude,
        Self::Activity,
    ];
    const SERVER: [Self; 4] = [Self::Server, Self::Organizations, Self::Users, Self::Jobs];

    fn page(self) -> Option<Page> {
        match self {
            Self::Server => Some(Page::Server),
            Self::Organizations => Some(Page::Organizations),
            Self::Users => Some(Page::Users),
            Self::Jobs => Some(Page::Jobs),
            Self::Overview
            | Self::Members
            | Self::Invites
            | Self::HouseStyle
            | Self::Claude
            | Self::Activity
            | Self::Sessions
            | Self::Tokens
            | Self::Password
            | Self::TwoFactor
            | Self::Email => None,
        }
    }

    fn account_page(self) -> Option<account_panel::Page> {
        match self {
            Self::Sessions => Some(account_panel::Page::Sessions),
            Self::Tokens => Some(account_panel::Page::Tokens),
            Self::Password => Some(account_panel::Page::Password),
            Self::TwoFactor => Some(account_panel::Page::TwoFactor),
            Self::Email => Some(account_panel::Page::Email),
            _ => None,
        }
    }

    fn text_id(self) -> &'static str {
        match self {
            Self::Overview => "admin-section-overview",
            Self::Members => "admin-section-members",
            Self::Invites => "admin-section-invites",
            Self::HouseStyle => "admin-section-house-style",
            Self::Claude => "admin-section-claude",
            Self::Activity => "admin-section-activity",
            Self::Server => "admin-section-server",
            Self::Organizations => "admin-section-organizations",
            Self::Users => "admin-section-users",
            Self::Jobs => "admin-section-jobs",
            Self::Sessions => "admin-section-sessions",
            Self::Tokens => "admin-section-tokens",
            Self::Password => "admin-section-password",
            Self::TwoFactor => "admin-section-two-factor",
            Self::Email => "admin-section-email",
        }
    }

    fn icon(self) -> Icon {
        match self {
            Self::Overview => Icon::LayoutDashboard,
            Self::Members => Icon::Users,
            Self::Invites => Icon::MailPlus,
            Self::HouseStyle => Icon::SpellCheck,
            Self::Claude => Icon::Table,
            Self::Activity => Icon::History,
            Self::Server => Icon::Server,
            Self::Organizations => Icon::Building2,
            Self::Users => Icon::UserCog,
            Self::Jobs => Icon::ListChecks,
            Self::Sessions => Icon::MonitorSmartphone,
            Self::Tokens => Icon::KeyRound,
            Self::Password => Icon::LockKeyhole,
            Self::TwoFactor => Icon::ShieldCheck,
            Self::Email => Icon::Mail,
        }
    }
}
#[derive(Debug, Clone)]
pub(crate) enum Message {
    Organization(Choice<Uuid>),
    Show(Section),
    Server(server_panel::Message),
    Account(account_panel::Message),
    HouseStyle(house_style_panel::Message),
    Claude(claude_panel::Message),
    Loaded(Uuid, Result<Team, Problem>),
    Role(Uuid, Choice<Role>),
    Changed(Result<OrganizationMember, Problem>),
    Remove(Uuid),
    Removed(Uuid, Result<(), Problem>),
    Email(String),
    InviteRole(Choice<Role>),
    Invite,
    Invited(Result<CreatedInvite, Problem>),
    Copy,
    CopyInvite(String),
    Revoke(Uuid),
    Keep,
    Revoked(Uuid, Result<(), Problem>),
    Close,
}

#[derive(Debug)]
pub(crate) struct AdminPanel {
    connection: Connection,
    organizations: Vec<(Uuid, String)>,
    organization: Option<Uuid>,
    server: Option<ServerPanel>,
    account: AccountPanel,
    house_style: Option<HouseStylePanel>,
    claude: Option<ClaudePanel>,
    team: Option<Team>,
    email: String,
    role: Role,
    created: Option<CreatedInvite>,
    problem: Option<Problem>,
    asked: Asked,
    section: Section,
    zone: TimeZone,
}

impl AdminPanel {
    pub(crate) fn open(
        connection: Connection,
        organizations: Vec<(Uuid, String)>,
        organization: Option<Uuid>,
        server_admin: bool,
    ) -> (Self, Task<Message>) {
        let (server, server_task) = if server_admin {
            let (server, task) = ServerPanel::open(connection.clone());
            (Some(server), task.map(Message::Server))
        } else {
            (None, Task::none())
        };
        let (account, account_task) = AccountPanel::open(connection.clone());
        let mut panel = Self {
            section: if organization.is_some() {
                Section::Overview
            } else if server.is_some() {
                Section::Server
            } else {
                Section::Sessions
            },
            connection,
            organizations,
            organization,
            server,
            account,
            house_style: None,
            claude: None,
            team: None,
            email: String::new(),
            role: Role::Member,
            created: None,
            problem: None,
            asked: Asked::default(),
            zone: TimeZone::system(),
        };
        let task = panel.load();
        let style_task = panel.open_house_style();
        (
            panel,
            Task::batch([
                task,
                style_task,
                server_task,
                account_task.map(Message::Account),
            ]),
        )
    }

    fn open_house_style(&mut self) -> Task<Message> {
        let Some(organization) = self.organization else {
            return Task::none();
        };
        let (panel, task) = HouseStylePanel::open(self.connection.clone(), organization);
        self.house_style = Some(panel);
        task.map(Message::HouseStyle)
    }

    /// The costs change while the administration is open, so each visit loads them again.
    fn open_claude(&mut self) -> Task<Message> {
        let Some(organization) = self
            .organization
            .filter(|_| self.section == Section::Claude)
        else {
            return Task::none();
        };
        let task = if let Some(claude) = &self.claude {
            claude.load()
        } else {
            let (panel, task) = ClaudePanel::open(self.connection.clone(), organization);
            self.claude = Some(panel);
            task
        };
        task.map(Message::Claude)
    }

    fn load(&mut self) -> Task<Message> {
        let Some(organization) = self.organization else {
            return Task::none();
        };
        let Connection { api, token, .. } = self.connection.clone();
        Task::perform(
            async move {
                let overview = api.overview(&token, organization).await;
                let members = api.memberships(&token, organization).await;
                let invites = api.invites(&token, organization).await;
                let events = api.audit(&token, organization).await;
                Ok(Team {
                    overview: overview.map_err(server_dialog::problem)?,
                    members: members.map_err(server_dialog::problem)?,
                    invites: invites.map_err(server_dialog::problem)?,
                    events: events.map_err(server_dialog::problem)?,
                })
            },
            move |result| Message::Loaded(organization, result),
        )
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Show(section) => {
                self.section = section;
                return self.open_claude();
            }
            Message::Server(message) => {
                if let Some(server) = &mut self.server {
                    return server.update(message).map(Message::Server);
                }
            }
            Message::Account(message) => {
                return self.account.update(message).map(Message::Account);
            }
            Message::HouseStyle(message) => {
                if let Some(style) = &mut self.house_style {
                    return style.update(message).map(Message::HouseStyle);
                }
            }
            Message::Claude(message) => {
                if let Some(claude) = &mut self.claude {
                    return claude.update(message).map(Message::Claude);
                }
            }
            Message::Organization(choice) => {
                if Some(choice.value) != self.organization {
                    self.organization = Some(choice.value);
                    self.team = None;
                    self.claude = None;
                    self.created = None;
                    self.asked.cancel();
                    self.problem = None;
                    return Task::batch([self.load(), self.open_house_style(), self.open_claude()]);
                }
            }
            Message::Loaded(organization, result) => {
                if Some(organization) == self.organization {
                    match result {
                        Ok(team) => self.team = Some(team),
                        Err(problem) => self.problem = Some(problem),
                    }
                }
            }
            Message::Role(user, choice) => return self.change_role(user, choice.value),
            Message::Remove(user) => {
                if self.asked.confirms(user) {
                    return self.remove(user);
                }
            }
            Message::Email(email) => self.email = email,
            Message::InviteRole(choice) => self.role = choice.value,
            Message::Invite => return self.invite(),
            Message::Invited(Ok(created)) => {
                self.created = Some(created);
                self.email.clear();
                return self.load();
            }
            Message::Copy => {
                if let Some(created) = &self.created {
                    return iced::clipboard::write(created.token.clone());
                }
            }
            Message::CopyInvite(message) => return iced::clipboard::write(message),
            Message::Revoke(invite) => {
                if self.asked.confirms(invite) {
                    return self.revoke(invite);
                }
            }
            Message::Keep => self.asked.cancel(),
            Message::Changed(Ok(changed)) => {
                if let Some(team) = &mut self.team
                    && let Some(member) = team
                        .members
                        .iter_mut()
                        .find(|member| member.id == changed.id)
                {
                    *member = changed;
                }
                return self.load();
            }
            Message::Removed(user, Ok(())) => {
                if let Some(team) = &mut self.team {
                    team.members.retain(|member| member.id != user);
                }
                return self.load();
            }
            Message::Revoked(invite, Ok(())) => {
                if let Some(team) = &mut self.team {
                    team.invites.retain(|pending| pending.id != invite);
                }
                return self.load();
            }
            Message::Changed(Err(problem))
            | Message::Removed(_, Err(problem))
            | Message::Invited(Err(problem))
            | Message::Revoked(_, Err(problem)) => self.problem = Some(problem),
            Message::Close => {}
        }
        Task::none()
    }

    fn member(&self, user: Uuid) -> Option<&OrganizationMember> {
        self.team
            .as_ref()?
            .members
            .iter()
            .find(|member| member.id == user)
    }

    fn context(&mut self) -> Option<(presswork_client::Api, String, Uuid)> {
        let organization = self.organization?;
        self.problem = None;
        let Connection { api, token, .. } = self.connection.clone();
        Some((api, token, organization))
    }

    fn change_role(&mut self, user: Uuid, role: Role) -> Task<Message> {
        if self.member(user).is_none_or(|member| member.role == role) {
            return Task::none();
        }
        let Some((api, token, organization)) = self.context() else {
            return Task::none();
        };
        Task::perform(
            async move {
                let change = RoleChange {
                    role,
                    role_id: None,
                };
                api.change_role(&token, organization, user, change)
                    .await
                    .map_err(server_dialog::problem)
            },
            Message::Changed,
        )
    }

    fn remove(&mut self, user: Uuid) -> Task<Message> {
        let Some((api, token, organization)) = self.context() else {
            return Task::none();
        };
        Task::perform(
            async move {
                api.remove_member(&token, organization, user)
                    .await
                    .map_err(server_dialog::problem)
            },
            move |result| Message::Removed(user, result),
        )
    }

    pub(crate) fn invite_message(&self, created: &CreatedInvite, localizer: &Localizer) -> String {
        let organization = self
            .organizations
            .iter()
            .find(|(id, _)| Some(*id) == self.organization)
            .map_or_else(String::new, |(_, name)| name.clone());
        let mut args = FluentArgs::new();
        args.set("organization", organization);
        let link = InviteLink {
            kind: Kind::Join,
            server: self.connection.api.server().to_owned(),
            token: created.token.clone(),
        };
        args.set("link", link.text());
        args.set("server", link.server);
        args.set("token", link.token);
        args.set(
            "until",
            dates::day_of(
                localizer,
                created.expires_at,
                jiff::Timestamp::now(),
                &self.zone,
            ),
        );
        localizer.format("members-invite-message", &args)
    }

    fn can_invite(&self) -> bool {
        let email = self.email.trim();
        email.len() >= 3 && email.contains('@')
    }

    fn invite(&mut self) -> Task<Message> {
        if !self.can_invite() {
            return Task::none();
        }
        self.created = None;
        let invite = NewInvite {
            email: self.email.trim().to_owned(),
            role: self.role,
            role_id: None,
        };
        let Some((api, token, organization)) = self.context() else {
            return Task::none();
        };
        Task::perform(
            async move {
                api.create_invite(&token, organization, &invite)
                    .await
                    .map_err(server_dialog::problem)
            },
            Message::Invited,
        )
    }

    fn revoke(&mut self, invite: Uuid) -> Task<Message> {
        let Some((api, token, organization)) = self.context() else {
            return Task::none();
        };
        Task::perform(
            async move {
                api.revoke_invite(&token, organization, invite)
                    .await
                    .map_err(server_dialog::problem)
            },
            move |result| Message::Revoked(invite, result),
        )
    }
    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let body = if let Some(page) = self.section.account_page() {
            self.account.view(page, localizer).map(Message::Account)
        } else if let (Section::HouseStyle, Some(style)) = (self.section, &self.house_style) {
            style.view(localizer).map(Message::HouseStyle)
        } else if let (Section::Claude, Some(claude)) = (self.section, &self.claude) {
            claude.view(localizer).map(Message::Claude)
        } else {
            match (self.section.page(), &self.server, &self.team) {
                (Some(page), Some(server), _) => server.view(page, localizer).map(Message::Server),
                (Some(_), None, _) | (None, _, None) if self.problem.is_some() => column![].into(),
                (Some(_), None, _) | (None, _, None) => skeleton(4).lines(2).view(),
                (None, _, Some(team)) => match self.section {
                    Section::Members => self.members_view(team, localizer),
                    Section::Invites => self.invites_view(team, localizer),
                    Section::Activity => self.activity_view(team, localizer),
                    _ => overview_view(&team.overview, localizer),
                },
            }
        };
        let mut content = column![
            text(localizer.text(self.section.text_id()))
                .font(font::UI_SEMIBOLD)
                .size(font_size::LARGE)
                .line_height(line_height::LARGE),
            body,
        ]
        .spacing(gap::M)
        .max_width(CONTENT_WIDTH);
        if let Some(problem) = &self.problem {
            content = content.push(
                text(server_dialog::problem_text(problem, localizer))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        row![
            self.sidebar(localizer),
            rule::vertical(1).style(style::hairline),
            scrollable(container(content).padding(gap::M))
                .width(Fill)
                .height(Fill),
        ]
        .into()
    }

    fn section_buttons<'a>(
        &self,
        sections: &[Section],
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let mut list = column![].spacing(gap::XXS);
        for &section in sections {
            list = list.push(
                button(
                    row![
                        icon(section.icon()).size(size::ICON_SMALL),
                        text(localizer.text(section.text_id())),
                    ]
                    .spacing(gap::S)
                    .align_y(Vertical::Center),
                )
                .width(Fill)
                .padding([gap::XS + gap::XXS, gap::S])
                .style(style::tab(self.section == section))
                .on_press(Message::Show(section)),
            );
        }
        list.into()
    }

    fn sidebar<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let group = |id: &str| {
            text(localizer.text(id))
                .font(font::UI_SEMIBOLD)
                .size(font_size::SMALL)
                .style(style::muted)
        };
        let title = if self.organizations.is_empty() && self.server.is_none() {
            "account-title"
        } else {
            "admin-title"
        };
        let mut sidebar = column![
            text(localizer.text(title))
                .font(font::UI_SEMIBOLD)
                .size(font_size::LARGE)
                .line_height(line_height::LARGE),
            group("admin-group-account"),
            self.section_buttons(&Section::ACCOUNT, localizer),
        ]
        .spacing(gap::S);
        let choices: Vec<Choice<Uuid>> = self
            .organizations
            .iter()
            .map(|(id, name)| Choice {
                value: *id,
                name: name.clone(),
            })
            .collect();
        if !choices.is_empty() {
            let selected = choices
                .iter()
                .find(|choice| Some(choice.value) == self.organization)
                .cloned();
            sidebar = sidebar.push(group("admin-group-organization"));
            sidebar = if choices.len() > 1 {
                sidebar.push(choose(choices, selected, Message::Organization))
            } else {
                sidebar.push(
                    text(selected.map_or_else(String::new, |choice| choice.name))
                        .style(style::muted),
                )
            };
            sidebar = sidebar.push(self.section_buttons(&Section::ORGANIZATION, localizer));
        }
        if self.server.is_some() {
            sidebar = sidebar
                .push(group("admin-group-server"))
                .push(self.section_buttons(&Section::SERVER, localizer));
        }
        sidebar = sidebar.push(space::vertical()).push(
            small_button(localizer.text("admin-close"), style::secondary).on_press(Message::Close),
        );
        container(sidebar)
            .width(SIDEBAR_WIDTH)
            .height(Fill)
            .padding(gap::M)
            .into()
    }
    fn activity_view<'a>(&self, team: &'a Team, localizer: &Localizer) -> Element<'a, Message> {
        let mut list = column![].spacing(gap::S);
        if team.events.is_empty() {
            list = list.push(
                text(localizer.text("members-no-activity"))
                    .size(font_size::SMALL)
                    .style(style::muted),
            );
        }
        for event in &team.events {
            let time = dates::day_and_time(
                localizer,
                event.created_at,
                jiff::Timestamp::now(),
                &self.zone,
            );
            list = list.push(column![
                text(event_text(event, localizer)),
                text(time).size(font_size::SMALL).style(style::muted),
            ]);
        }
        list.into()
    }

    fn members_view<'a>(&'a self, team: &'a Team, localizer: &Localizer) -> Element<'a, Message> {
        let roles = roles(localizer);
        let mut list = column![].spacing(gap::S);
        for member in &team.members {
            let id = member.id;
            let selected = roles
                .iter()
                .find(|choice| choice.value == member.role)
                .cloned();
            let remove: Element<'_, Message> = if self.asked.is(id) {
                let mut args = FluentArgs::new();
                args.set("name", member.name.clone());
                confirm::question(
                    localizer,
                    localizer.format("members-remove-confirm", &args),
                    Message::Remove(id),
                    Message::Keep,
                )
            } else {
                small_button(localizer.text("members-remove"), style::secondary)
                    .on_press(Message::Remove(id))
                    .into()
            };
            list = list.push(
                row![
                    column![
                        text(&member.name).font(font::UI_SEMIBOLD),
                        text(&member.email)
                            .size(font_size::SMALL)
                            .style(style::muted)
                    ]
                    .width(Fill),
                    choose(roles.clone(), selected, move |choice| Message::Role(
                        id, choice
                    )),
                    remove,
                ]
                .spacing(gap::S)
                .align_y(Vertical::Center),
            );
        }
        list.into()
    }

    fn invites_view<'a>(&'a self, team: &'a Team, localizer: &Localizer) -> Element<'a, Message> {
        let mut list = column![
            self.invite_form(localizer),
            text(localizer.text("members-invites"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::SMALL),
        ]
        .spacing(gap::S);
        if team.invites.is_empty() {
            list = list.push(
                text(localizer.text("members-no-invites"))
                    .size(font_size::SMALL)
                    .style(style::muted),
            );
        }
        for invite in &team.invites {
            let mut args = FluentArgs::new();
            args.set(
                "date",
                dates::day_of(
                    localizer,
                    invite.expires_at,
                    jiff::Timestamp::now(),
                    &self.zone,
                ),
            );
            let role = role_name(invite.role, localizer);
            let revoke: Element<'_, Message> = if self.asked.is(invite.id) {
                confirm::question(
                    localizer,
                    localizer.text("members-revoke-confirm"),
                    Message::Revoke(invite.id),
                    Message::Keep,
                )
            } else {
                small_button(localizer.text("members-revoke"), style::secondary)
                    .on_press(Message::Revoke(invite.id))
                    .into()
            };
            list = list.push(
                row![
                    column![
                        text(&invite.email),
                        text(format!(
                            "{role} · {}",
                            localizer.format("members-valid-until", &args)
                        ))
                        .size(font_size::SMALL)
                        .style(style::muted)
                    ]
                    .width(Fill),
                    revoke,
                ]
                .spacing(gap::S)
                .align_y(Vertical::Center),
            );
        }
        list.into()
    }

    fn invite_form<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let roles = roles(localizer);
        let selected = roles
            .iter()
            .find(|choice| choice.value == self.role)
            .cloned();
        let mut section = column![
            text(localizer.text("members-invite-title"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::SMALL),
            row![
                text_input(&localizer.text("members-email-placeholder"), &self.email)
                    .on_input(Message::Email)
                    .on_submit(Message::Invite)
                    .padding([gap::XS + gap::XXS, gap::S])
                    .style(style::field),
                choose(roles, selected, Message::InviteRole),
                small_button(localizer.text("members-make-invite"), style::primary)
                    .on_press_maybe(self.can_invite().then_some(Message::Invite)),
            ]
            .spacing(gap::S)
            .align_y(Vertical::Center),
        ]
        .spacing(gap::XS);
        if let Some(created) = &self.created {
            let mut args = FluentArgs::new();
            args.set("email", created.email.clone());
            section = section.push(
                column![
                    text(localizer.format(
                        if created.emailed {
                            "members-invite-emailed"
                        } else {
                            "members-invite-made"
                        },
                        &args
                    ))
                    .size(font_size::SMALL),
                    row![
                        text(&created.token).font(font::MONO).width(Fill),
                        confirms(
                            small_button(localizer.text("members-copy"), style::secondary)
                                .on_press(Message::Copy)
                        ),
                        confirms(
                            small_button(localizer.text("members-copy-message"), style::secondary)
                                .on_press(Message::CopyInvite(
                                    self.invite_message(created, localizer)
                                ))
                        ),
                    ]
                    .spacing(gap::S)
                    .align_y(Vertical::Center),
                ]
                .spacing(gap::XS),
            );
        }
        section.into()
    }
}

pub(crate) fn figure_list<'a, M: 'a>(figures: &[(String, String)]) -> iced::widget::Column<'a, M> {
    let mut list = column![].spacing(gap::XS);
    for (value, label) in figures {
        list = list.push(row![
            text(label.clone()).style(style::muted).width(FIGURE_LABEL),
            text(value.clone()),
        ]);
    }
    column![list].spacing(gap::M)
}
fn overview_view<'a>(
    overview: &OrganizationOverview,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let figures = [
        ("admin-stat-members", overview.members.to_string()),
        (
            "admin-stat-administrators",
            overview.administrators.to_string(),
        ),
        ("admin-stat-invites", overview.invites.to_string()),
        ("admin-stat-projects", overview.projects.to_string()),
        ("admin-stat-documents", overview.documents.to_string()),
        ("admin-stat-open-tickets", overview.open_tickets.to_string()),
        ("admin-stat-works", overview.works.to_string()),
        ("admin-stat-files", overview.files.to_string()),
        (
            "admin-stat-storage",
            numbers::size(localizer, overview.file_bytes.try_into().unwrap_or(0)),
        ),
    ];
    let figures: Vec<(String, String)> = figures
        .iter()
        .map(|(id, value)| (value.clone(), localizer.text(id)))
        .collect();
    let mut list = figure_list(&figures);
    for (count, id, tone) in [
        (
            overview.files_in_progress,
            "admin-files-in-progress",
            Tone::Info,
        ),
        (overview.files_failed, "admin-files-failed", Tone::Danger),
    ] {
        if count > 0 {
            let mut args = FluentArgs::new();
            args.set("count", count);
            list = list.push(
                text(localizer.format(id, &args))
                    .size(font_size::SMALL)
                    .style(style::tone(tone)),
            );
        }
    }
    list.into()
}

fn event_text(event: &AuditEvent, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    args.set(
        "actor",
        event
            .actor_name
            .clone()
            .unwrap_or_else(|| localizer.text("audit-server-command")),
    );
    args.set("subject", event.subject.clone());
    let role = match Role::parse(&event.detail) {
        Some(Role::Administrator) => localizer.text("audit-role-administrator"),
        Some(Role::Member) => localizer.text("audit-role-member"),
        None => event.detail.clone(),
    };
    args.set("role", role);
    if event.action.is_about_permission() {
        // A permission without an end is not about one project.
        let (permission, project) = event
            .detail
            .split_once(": ")
            .unwrap_or((&event.detail, "none"));
        args.set("permission", permission.to_owned());
        args.set("project", project.to_owned());
    } else {
        args.set("project", event.detail.clone());
    }
    args.set("versions", event.detail.clone());
    let id = match event.action {
        AuditAction::InviteMade => "audit-invite-made",
        AuditAction::InviteRevoked => "audit-invite-revoked",
        AuditAction::InviteAccepted => "audit-invite-accepted",
        AuditAction::RoleChanged => "audit-role-changed",
        AuditAction::MemberRemoved => "audit-member-removed",
        AuditAction::PermissionRequested => "audit-permission-requested",
        AuditAction::PermissionAllowed => "audit-permission-allowed",
        AuditAction::PermissionRefused => "audit-permission-refused",
        AuditAction::ProjectArchived => "audit-project-archived",
        AuditAction::ProjectDeleted => "audit-project-deleted",
        AuditAction::ProjectRestored => "audit-project-restored",
        AuditAction::PackageArchived => "audit-package-archived",
        AuditAction::PackageDeleted => "audit-package-deleted",
        AuditAction::PackageRestored => "audit-package-restored",
        AuditAction::RoleMade => "audit-role-made",
        AuditAction::RoleEdited => "audit-role-edited",
        AuditAction::RoleDeleted => "audit-role-deleted",
        AuditAction::ProjectAssigned => "audit-project-assigned",
        AuditAction::ProjectUnassigned => "audit-project-unassigned",
    };
    localizer.format(id, &args)
}

fn role_name(role: Role, localizer: &Localizer) -> String {
    localizer.text(match role {
        Role::Administrator => "members-role-administrator",
        Role::Member => "members-role-member",
    })
}

fn roles(localizer: &Localizer) -> Vec<Choice<Role>> {
    [Role::Member, Role::Administrator]
        .into_iter()
        .map(|role| Choice {
            value: role,
            name: role_name(role, localizer),
        })
        .collect()
}

pub(crate) fn choose<'a, T: Clone + PartialEq + 'a, M: Clone + 'a>(
    choices: Vec<Choice<T>>,
    selected: Option<Choice<T>>,
    on_select: impl Fn(Choice<T>) -> M + 'a,
) -> Element<'a, M> {
    pick_list(choices, selected, on_select)
        .text_size(font_size::SMALL)
        .padding([gap::XS, gap::S])
        .style(style::choice)
        .menu_style(style::choices)
        .into()
}

#[cfg(test)]
mod tests {
    use iced_test::selector::Candidate;
    use iced_test::simulator;
    use jiff::Timestamp;
    use presswork_client::Api;

    use super::*;
    use crate::i18n::Language;
    use crate::testing::{Route, run_task, serve, waits};

    const PRESS: Uuid = Uuid::from_u128(1);
    const OTHER: Uuid = Uuid::from_u128(2);
    const ANN: Uuid = Uuid::from_u128(10);
    const BOB: Uuid = Uuid::from_u128(11);
    const INVITE: Uuid = Uuid::from_u128(20);

    fn connection(server: &str) -> Connection {
        Connection {
            api: Api::new(server).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn member(id: Uuid, name: &str, role: Role) -> OrganizationMember {
        OrganizationMember {
            id,
            name: name.to_owned(),
            email: format!("{}@example.com", name.to_lowercase()),
            role,
            joined_at: Timestamp::UNIX_EPOCH,
            role_id: None,
        }
    }

    fn team() -> Team {
        Team {
            overview: OrganizationOverview {
                members: 2,
                administrators: 1,
                invites: 1,
                file_bytes: 2_500_000,
                files_failed: 1,
                ..OrganizationOverview::default()
            },
            members: vec![
                member(ANN, "Ann", Role::Administrator),
                member(BOB, "Bob", Role::Member),
            ],
            invites: vec![PendingInvite {
                id: INVITE,
                email: "dee@example.com".to_owned(),
                role: Role::Member,
                expires_at: "2026-12-06T10:00:00Z".parse().unwrap(),
                role_id: None,
            }],
            events: vec![
                event(
                    60,
                    AuditAction::RoleChanged,
                    Some("Ann"),
                    "Bob",
                    "administrator",
                ),
                event(
                    61,
                    AuditAction::InviteAccepted,
                    Some("Bob"),
                    "Bob",
                    "member",
                ),
                event(
                    62,
                    AuditAction::InviteMade,
                    None,
                    "ann@example.com",
                    "administrator",
                ),
            ],
        }
    }

    fn event(
        id: u128,
        action: AuditAction,
        actor: Option<&str>,
        subject: &str,
        detail: &str,
    ) -> AuditEvent {
        AuditEvent {
            id: Uuid::from_u128(id),
            action,
            actor_id: None,
            actor_name: actor.map(str::to_owned),
            subject: subject.to_owned(),
            detail: detail.to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
        }
    }

    fn organizations() -> Vec<(Uuid, String)> {
        vec![(PRESS, "Field Press".to_owned())]
    }

    fn loaded(server: &str) -> AdminPanel {
        let (mut dialog, _) =
            AdminPanel::open(connection(server), organizations(), Some(PRESS), false);
        let _ = dialog.update(Message::Loaded(PRESS, Ok(team())));
        dialog
    }

    fn shows(dialog: &AdminPanel, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(dialog.view(&localizer)).find(words).is_ok()
    }

    fn clicks(dialog: &AdminPanel, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(dialog.view(&localizer));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    fn json(value: impl serde::Serialize) -> serde_json::Value {
        serde_json::to_value(value).unwrap()
    }

    fn role_choice(role: Role) -> Choice<Role> {
        roles(&Localizer::english())
            .into_iter()
            .find(|choice| choice.value == role)
            .unwrap()
    }

    #[test]
    fn each_text_of_the_dialog_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_dialog_loads_the_members_and_the_invites() {
        let base = serve(vec![
            Route::json(
                &format!("GET /api/v1/organizations/{PRESS}/memberships"),
                &json(team().members),
            ),
            Route::json(
                &format!("GET /api/v1/organizations/{PRESS}/invites"),
                &json(team().invites),
            ),
            Route::json(
                &format!("GET /api/v1/organizations/{PRESS}/overview"),
                &json(team().overview),
            ),
            Route::json(
                &format!("GET /api/v1/organizations/{PRESS}/audit"),
                &json(team().events),
            ),
        ]);
        let (dialog, task) =
            AdminPanel::open(connection(&base), organizations(), Some(PRESS), false);
        assert!(waits(dialog.view(&Localizer::english())));

        let messages = run_task(task);

        assert!(
            messages.iter().any(
                |message| matches!(message, Message::Loaded(PRESS, Ok(found)) if *found == team())
            ),
            "{messages:?}"
        );
        assert!(
            messages
                .iter()
                .any(|message| matches!(message, Message::Account(_))),
            "{messages:?}"
        );
    }

    #[test]
    fn each_person_sees_the_account_sections() {
        let (mut dialog, _) =
            AdminPanel::open(connection("http://127.0.0.1:1"), Vec::new(), None, false);

        assert!(shows(&dialog, "Account"));
        assert!(waits(dialog.view(&Localizer::english())));
        assert!(!shows(&dialog, "Administration"));

        let _ = dialog.update(Message::Show(Section::Tokens));
        assert!(shows(&dialog, "Access tokens"));
    }

    #[test]
    fn the_house_style_of_the_organization_has_its_section() {
        let mut dialog = loaded("http://127.0.0.1:1");
        assert!(matches!(
            clicks(&dialog, "House style").as_slice(),
            [Message::Show(Section::HouseStyle)]
        ));

        let _ = dialog.update(Message::Show(Section::HouseStyle));
        assert!(waits(dialog.view(&Localizer::english())));

        let _ = dialog.update(Message::HouseStyle(house_style_panel::Message::Loaded(
            PRESS,
            Ok(presswork_api::HouseStyleText::default()),
        )));
        assert!(shows(&dialog, "Save"));
    }

    #[test]
    fn the_activity_tells_who_did_what() {
        let mut dialog = loaded("http://127.0.0.1:1");
        assert!(matches!(
            clicks(&dialog, "Activity").as_slice(),
            [Message::Show(Section::Activity)]
        ));

        let _ = dialog.update(Message::Show(Section::Activity));

        for words in [
            "Ann changed the role of Bob to administrator.",
            "A server command made an invite for ann@example.com as administrator.",
            "Bob accepted an invite as member.",
        ] {
            assert!(shows(&dialog, words), "{words} is not in the activity");
        }
        assert!(!shows(&dialog, "Invite a person"));
    }

    #[test]
    fn the_overview_shows_the_counts_and_the_problems() {
        let dialog = loaded("http://127.0.0.1:1");

        for words in [
            "Administration",
            "Field Press",
            "Library storage",
            "2.5 MB",
            "1 library file failed. The Research workspace shows the problem.",
            "Members",
            "Invites",
            "Activity",
        ] {
            assert!(shows(&dialog, words), "{words} is not in the overview");
        }
        assert!(!shows(&dialog, "bob@example.com"));
    }

    fn day(at: &str) -> String {
        let zone = TimeZone::system();
        dates::day_of(
            &Localizer::english(),
            at.parse().unwrap(),
            Timestamp::now(),
            &zone,
        )
    }

    #[test]
    fn the_titles_of_the_sections_are_at_the_height_of_the_first_title() {
        let localizer = Localizer::english();
        let mut dialog = loaded("http://127.0.0.1:1");
        let _ = dialog.update(Message::Show(Section::Members));
        let mut ui = simulator(dialog.view(&localizer));

        let first = ui.find("Administration").unwrap().bounds();
        let section = ui
            .find(|candidate: Candidate<'_>| match candidate {
                Candidate::Text {
                    content, bounds, ..
                } if content == "Members" && bounds.x > SIDEBAR_WIDTH => Some(bounds),
                _ => None,
            })
            .unwrap();

        assert!((first.y - section.y).abs() < 0.01, "{first:?} {section:?}");
        let edge = SIDEBAR_WIDTH + 1.0 + gap::M;
        assert!((section.x - edge).abs() < 0.01, "{section:?}");
    }

    #[test]
    fn each_section_shows_its_part() {
        let mut dialog = loaded("http://127.0.0.1:1");
        assert!(matches!(
            clicks(&dialog, "Invites").as_slice(),
            [Message::Show(Section::Invites)]
        ));

        let _ = dialog.update(Message::Show(Section::Members));
        for words in ["Ann", "bob@example.com"] {
            assert!(shows(&dialog, words), "{words} is not in the members");
        }
        let _ = dialog.update(Message::Show(Section::Invites));
        for words in [
            "dee@example.com",
            &format!("Member · Valid until {}", day("2026-12-06T10:00:00Z")),
            "Invite a person",
        ] {
            assert!(shows(&dialog, words), "{words} is not in the invites");
        }
    }

    #[test]
    fn a_server_administrator_without_an_organization_sees_the_server_pages() {
        let (dialog, _) =
            AdminPanel::open(connection("http://127.0.0.1:1"), Vec::new(), None, true);

        for words in ["Server", "Organizations", "Users", "Jobs"] {
            assert!(shows(&dialog, words), "{words} is not in the panel");
        }
        assert!(waits(dialog.view(&Localizer::english())));
        assert!(!shows(&dialog, "Members"));
    }

    #[test]
    fn an_organization_administrator_sees_no_server_pages() {
        let dialog = loaded("http://127.0.0.1:1");

        assert!(!shows(&dialog, "Jobs"));
    }

    #[test]
    fn remove_asks_once_more_before_it_removes() {
        let base = serve(vec![
            Route::new(
                &format!("DELETE /api/v1/organizations/{PRESS}/memberships/{BOB}"),
                "",
            )
            .status(204),
        ]);
        let mut dialog = loaded(&base);
        let _ = dialog.update(Message::Show(Section::Members));

        assert!(run_task(dialog.update(Message::Remove(BOB))).is_empty());
        assert!(shows(&dialog, "Remove Bob"));
        let removed = run_task(dialog.update(Message::Remove(BOB)));

        assert!(
            matches!(removed.as_slice(), [Message::Removed(BOB, Ok(()))]),
            "{removed:?}"
        );
        let _ = dialog.update(Message::Removed(BOB, Ok(())));
        assert!(!shows(&dialog, "bob@example.com"));
    }

    #[test]
    fn a_double_click_does_not_remove_a_member() {
        for language in [Language::English, Language::Spanish] {
            let localizer = Localizer::new(language);
            let mut dialog = loaded("http://127.0.0.1:1");
            let _ = dialog.update(Message::Show(Section::Members));
            let mut ui = simulator(dialog.view(&localizer));
            let first = ui.click(localizer.text("members-remove").as_str()).unwrap();
            let asked: Vec<Message> = ui.into_messages().collect();
            assert!(matches!(asked[..], [Message::Remove(ANN)]), "{asked:?}");
            let _ = dialog.update(Message::Remove(ANN));

            let mut ui = simulator(dialog.view(&localizer));
            ui.point_at(first.bounds().center());
            let _ = ui.simulate(iced_test::simulator::click());

            let second: Vec<Message> = ui.into_messages().collect();
            assert!(matches!(second[..], [Message::Keep]), "{second:?}");
            let _ = dialog.update(Message::Keep);
            assert!(!shows(&dialog, "Remove Ann"));
        }
    }

    #[test]
    fn a_new_role_goes_to_the_server() {
        let base = serve(vec![Route::json(
            &format!("PATCH /api/v1/organizations/{PRESS}/memberships/{BOB}"),
            &json(member(BOB, "Bob", Role::Administrator)),
        )]);
        let mut dialog = loaded(&base);

        assert!(run_task(dialog.update(Message::Role(BOB, role_choice(Role::Member)))).is_empty());
        let changed = run_task(dialog.update(Message::Role(BOB, role_choice(Role::Administrator))));
        let [Message::Changed(Ok(bob))] = changed.as_slice() else {
            panic!("{changed:?}");
        };
        let _ = dialog.update(Message::Changed(Ok(bob.clone())));

        assert_eq!(
            dialog.team.as_ref().unwrap().members[1].role,
            Role::Administrator
        );
    }

    #[test]
    fn a_refusal_shows_the_message_of_the_server() {
        let mut dialog = loaded("http://127.0.0.1:1");
        let _ = dialog.update(Message::Show(Section::Members));

        let _ = dialog.update(Message::Removed(
            ANN,
            Err(Problem::Refused(
                "An organization must keep one administrator or more.".to_owned(),
            )),
        ));

        assert!(shows(
            &dialog,
            "An organization must keep one administrator or more."
        ));
        assert!(shows(&dialog, "ann@example.com"));
    }

    #[test]
    fn an_invite_needs_an_email_address_and_shows_its_token() {
        let created = CreatedInvite {
            token: "pwi_new_token".to_owned(),
            email: "eve@example.com".to_owned(),
            role: Role::Member,
            expires_at: Timestamp::UNIX_EPOCH,
            emailed: false,
        };
        let base = serve(vec![
            Route::json(
                &format!("POST /api/v1/organizations/{PRESS}/invites"),
                &json(&created),
            )
            .status(201),
        ]);
        let mut dialog = loaded(&base);
        let _ = dialog.update(Message::Show(Section::Invites));
        assert!(clicks(&dialog, "Make invite").is_empty());
        let _ = dialog.update(Message::Email("eve@example.com".to_owned()));
        assert!(matches!(
            clicks(&dialog, "Make invite").as_slice(),
            [Message::Invite]
        ));

        let invited = run_task(dialog.update(Message::Invite));
        assert!(
            matches!(invited.as_slice(), [Message::Invited(Ok(found))] if found.token == "pwi_new_token"),
            "{invited:?}"
        );
        let _ = dialog.update(Message::Invited(Ok(created)));

        assert!(shows(&dialog, "pwi_new_token"));
        assert!(shows(&dialog, "Copy"));
        assert_eq!(dialog.email, "");
    }

    #[test]
    fn the_invite_message_has_the_steps_the_server_the_token_and_the_end() {
        let base = serve(Vec::new());
        let mut dialog = loaded(&base);
        let _ = dialog.update(Message::Show(Section::Invites));
        let created = CreatedInvite {
            token: "pwi_new_token".to_owned(),
            email: "eve@example.com".to_owned(),
            role: Role::Member,
            expires_at: "2026-12-11T12:00:00Z".parse().unwrap(),
            emailed: false,
        };
        let _ = dialog.update(Message::Invited(Ok(created.clone())));
        assert!(matches!(
            clicks(&dialog, "Copy invite message").as_slice(),
            [Message::CopyInvite(_)]
        ));

        let message = dialog.invite_message(&created, &Localizer::english());

        for part in [
            "You have an invite to Field Press on Presswork.",
            "Connect to a server…",
            &format!("Server address: {base}"),
            "Invite token: pwi_new_token",
            &day("2026-12-11T12:00:00Z"),
        ] {
            assert!(message.contains(part), "{part} is not in {message}");
        }
        let link = message
            .lines()
            .find_map(|line| line.strip_prefix("Invite link: "))
            .and_then(crate::invite_link::InviteLink::parse);
        assert_eq!(
            link,
            Some(crate::invite_link::InviteLink {
                kind: crate::invite_link::Kind::Join,
                server: base.clone(),
                token: "pwi_new_token".to_owned(),
            }),
            "{message}"
        );
    }

    #[test]
    fn an_emailed_invite_tells_that_the_server_sent_it() {
        let mut dialog = loaded(&serve(Vec::new()));
        let _ = dialog.update(Message::Show(Section::Invites));

        let _ = dialog.update(Message::Invited(Ok(CreatedInvite {
            token: "pwi_sent".to_owned(),
            email: "eve@example.com".to_owned(),
            role: Role::Member,
            expires_at: Timestamp::UNIX_EPOCH,
            emailed: true,
        })));

        assert!(shows(
            &dialog,
            "The server sent this invite token to eve@example.com. It is valid for 7 days and one use."
        ));
        assert!(shows(&dialog, "pwi_sent"));
    }

    #[test]
    fn revoke_removes_the_invite() {
        let base = serve(vec![
            Route::new(
                &format!("DELETE /api/v1/organizations/{PRESS}/invites/{INVITE}"),
                "",
            )
            .status(204),
        ]);
        let mut dialog = loaded(&base);
        let _ = dialog.update(Message::Show(Section::Invites));
        assert!(matches!(
            clicks(&dialog, "Revoke").as_slice(),
            [Message::Revoke(INVITE)]
        ));

        assert_eq!(run_task(dialog.update(Message::Revoke(INVITE))).len(), 0);
        assert!(shows(&dialog, "Revoke the invite"));
        let revoked = run_task(dialog.update(Message::Revoke(INVITE)));
        let _ = dialog.update(Message::Revoked(INVITE, Ok(())));

        assert!(
            matches!(revoked.as_slice(), [Message::Revoked(INVITE, Ok(()))]),
            "{revoked:?}"
        );
        assert!(shows(&dialog, "No invites wait."));
    }

    #[test]
    fn a_second_organization_can_be_chosen() {
        let (mut dialog, _) = AdminPanel::open(
            connection("http://127.0.0.1:1"),
            vec![
                (PRESS, "Field Press".to_owned()),
                (OTHER, "Other Press".to_owned()),
            ],
            Some(PRESS),
            false,
        );
        let _ = dialog.update(Message::Loaded(PRESS, Ok(team())));

        let _ = dialog.update(Message::Organization(Choice {
            value: OTHER,
            name: "Other Press".to_owned(),
        }));
        let _ = dialog.update(Message::Loaded(PRESS, Ok(team())));

        assert_eq!(dialog.organization, Some(OTHER));
        assert!(waits(dialog.view(&Localizer::english())));
    }
}
