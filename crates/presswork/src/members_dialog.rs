use std::fmt;

use iced::alignment::Vertical;
use iced::widget::{
    button, column, container, opaque, pick_list, row, scrollable, space, text, text_input,
};
use iced::{Element, Fill, Task};
use jiff::tz::TimeZone;
use presswork_api::{
    AuditAction, AuditEvent, CreatedInvite, NewInvite, OrganizationMember, PendingInvite, Role,
};
use presswork_ui::style::{self, Tone};
use presswork_ui::{font, font_size, size, space as gap};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::server_dialog::{self, Connection, Problem};

const LIST_HEIGHT: f32 = 300.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 28] = [
    "menu-members",
    "members-title",
    "members-loading",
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
    "members-copy",
    "members-close",
    "members-tab-members",
    "members-tab-activity",
    "members-no-activity",
    "audit-server-command",
    "audit-role-administrator",
    "audit-role-member",
    "audit-invite-made",
    "audit-invite-revoked",
    "audit-invite-accepted",
    "audit-role-changed",
    "audit-member-removed",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Choice<T> {
    pub(crate) value: T,
    name: String,
}

impl<T> fmt::Display for Choice<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Team {
    pub(crate) members: Vec<OrganizationMember>,
    pub(crate) invites: Vec<PendingInvite>,
    pub(crate) events: Vec<AuditEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum View {
    #[default]
    Members,
    Activity,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Organization(Choice<Uuid>),
    Show(View),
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
    Revoke(Uuid),
    Revoked(Uuid, Result<(), Problem>),
    Close,
}

#[derive(Debug)]
pub(crate) struct MembersDialog {
    connection: Connection,
    organizations: Vec<(Uuid, String)>,
    organization: Uuid,
    team: Option<Team>,
    email: String,
    role: Role,
    removing: Option<Uuid>,
    created: Option<CreatedInvite>,
    problem: Option<Problem>,
    view: View,
    zone: TimeZone,
}

impl MembersDialog {
    pub(crate) fn open(
        connection: Connection,
        organizations: Vec<(Uuid, String)>,
        organization: Uuid,
    ) -> (Self, Task<Message>) {
        let mut dialog = Self {
            connection,
            organizations,
            organization,
            team: None,
            email: String::new(),
            role: Role::Member,
            removing: None,
            created: None,
            problem: None,
            view: View::Members,
            zone: TimeZone::system(),
        };
        let task = dialog.load();
        (dialog, task)
    }

    fn load(&mut self) -> Task<Message> {
        let Connection { api, token, .. } = self.connection.clone();
        let organization = self.organization;
        Task::perform(
            async move {
                let members = api.memberships(&token, organization).await;
                let invites = api.invites(&token, organization).await;
                let events = api.audit(&token, organization).await;
                Ok(Team {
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
            Message::Show(view) => self.view = view,
            Message::Organization(choice) => {
                if choice.value != self.organization {
                    self.organization = choice.value;
                    self.team = None;
                    self.created = None;
                    self.removing = None;
                    self.problem = None;
                    return self.load();
                }
            }
            Message::Loaded(organization, result) => {
                if organization == self.organization {
                    match result {
                        Ok(team) => self.team = Some(team),
                        Err(problem) => self.problem = Some(problem),
                    }
                }
            }
            Message::Role(user, choice) => return self.change_role(user, choice.value),
            Message::Changed(Ok(changed)) => {
                if let Some(member) = self.member_mut(changed.id) {
                    *member = changed;
                }
            }
            Message::Remove(user) => return self.remove(user),
            Message::Removed(user, Ok(())) => {
                if let Some(team) = &mut self.team {
                    team.members.retain(|member| member.id != user);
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
            Message::Revoke(invite) => return self.revoke(invite),
            Message::Revoked(invite, Ok(())) => {
                if let Some(team) = &mut self.team {
                    team.invites.retain(|pending| pending.id != invite);
                }
            }
            Message::Changed(Err(problem))
            | Message::Removed(_, Err(problem))
            | Message::Invited(Err(problem))
            | Message::Revoked(_, Err(problem)) => self.problem = Some(problem),
            Message::Close => {}
        }
        Task::none()
    }

    fn member_mut(&mut self, user: Uuid) -> Option<&mut OrganizationMember> {
        self.team
            .as_mut()?
            .members
            .iter_mut()
            .find(|member| member.id == user)
    }

    fn change_role(&mut self, user: Uuid, role: Role) -> Task<Message> {
        if self
            .member_mut(user)
            .is_none_or(|member| member.role == role)
        {
            return Task::none();
        }
        self.problem = None;
        let Connection { api, token, .. } = self.connection.clone();
        let organization = self.organization;
        Task::perform(
            async move {
                api.change_role(&token, organization, user, role)
                    .await
                    .map_err(server_dialog::problem)
            },
            Message::Changed,
        )
    }

    fn remove(&mut self, user: Uuid) -> Task<Message> {
        if self.removing != Some(user) {
            self.removing = Some(user);
            return Task::none();
        }
        self.removing = None;
        self.problem = None;
        let Connection { api, token, .. } = self.connection.clone();
        let organization = self.organization;
        Task::perform(
            async move {
                api.remove_member(&token, organization, user)
                    .await
                    .map_err(server_dialog::problem)
            },
            move |result| Message::Removed(user, result),
        )
    }

    fn can_invite(&self) -> bool {
        let email = self.email.trim();
        email.len() >= 3 && email.contains('@')
    }

    fn invite(&mut self) -> Task<Message> {
        if !self.can_invite() {
            return Task::none();
        }
        self.problem = None;
        self.created = None;
        let Connection { api, token, .. } = self.connection.clone();
        let organization = self.organization;
        let invite = NewInvite {
            email: self.email.trim().to_owned(),
            role: self.role,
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
        self.problem = None;
        let Connection { api, token, .. } = self.connection.clone();
        let organization = self.organization;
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
        let name = self
            .organizations
            .iter()
            .find(|(id, _)| *id == self.organization)
            .map_or_else(String::new, |(_, name)| name.clone());
        let mut args = FluentArgs::new();
        args.set("organization", name);
        let mut content = column![
            text(localizer.format("members-title", &args))
                .font(font::UI_SEMIBOLD)
                .size(font_size::LARGE)
        ]
        .spacing(gap::M);
        if self.organizations.len() > 1 {
            let choices: Vec<Choice<Uuid>> = self
                .organizations
                .iter()
                .map(|(id, name)| Choice {
                    value: *id,
                    name: name.clone(),
                })
                .collect();
            let selected = choices
                .iter()
                .find(|choice| choice.value == self.organization)
                .cloned();
            content = content.push(choose(choices, selected, Message::Organization));
        }
        let tab = |view: View, id: &str| {
            button(text(localizer.text(id)).size(font_size::SMALL))
                .padding([gap::XXS, gap::S])
                .style(style::tab(self.view == view))
                .on_press(Message::Show(view))
        };
        content = content.push(row![
            tab(View::Members, "members-tab-members"),
            tab(View::Activity, "members-tab-activity")
        ]);
        content = match (&self.team, self.view) {
            (None, _) => content.push(text(localizer.text("members-loading")).style(style::muted)),
            (Some(team), View::Members) => content
                .push(
                    container(scrollable(self.team_view(team, localizer))).max_height(LIST_HEIGHT),
                )
                .push(self.invite_view(localizer)),
            (Some(team), View::Activity) => content.push(
                container(scrollable(self.activity_view(team, localizer))).max_height(LIST_HEIGHT),
            ),
        };
        if let Some(problem) = &self.problem {
            content = content.push(
                text(server_dialog::problem_text(problem, localizer))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        content = content.push(row![
            space::horizontal(),
            action(localizer.text("members-close"), style::secondary).on_press(Message::Close)
        ]);
        let card = container(content)
            .padding(gap::L)
            .width(size::DIALOG)
            .style(style::popup);
        opaque(container(card).center(Fill).style(style::scrim))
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
            let time = event
                .created_at
                .to_zoned_datetime(self.zone.clone())
                .strftime("%Y-%m-%d %H:%M")
                .to_string();
            list = list.push(column![
                text(event_text(event, localizer)),
                text(time).size(font_size::SMALL).style(style::muted),
            ]);
        }
        list.into()
    }

    fn team_view<'a>(&'a self, team: &'a Team, localizer: &Localizer) -> Element<'a, Message> {
        let roles = roles(localizer);
        let mut list = column![].spacing(gap::XS);
        for member in &team.members {
            let id = member.id;
            let selected = roles
                .iter()
                .find(|choice| choice.value == member.role)
                .cloned();
            let remove = if self.removing == Some(id) {
                let mut args = FluentArgs::new();
                args.set("name", member.name.clone());
                action(
                    localizer.format("members-remove-confirm", &args),
                    style::primary,
                )
            } else {
                action(localizer.text("members-remove"), style::secondary)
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
                    remove.on_press(Message::Remove(id)),
                ]
                .spacing(gap::S)
                .align_y(Vertical::Center),
            );
        }
        list = list.push(
            text(localizer.text("members-invites"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::SMALL),
        );
        if team.invites.is_empty() {
            list = list.push(
                text(localizer.text("members-no-invites"))
                    .size(font_size::SMALL)
                    .style(style::muted),
            );
        }
        for invite in &team.invites {
            let mut args = FluentArgs::new();
            args.set("date", invite.expires_at.strftime("%Y-%m-%d").to_string());
            let role = role_name(invite.role, localizer);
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
                    action(localizer.text("members-revoke"), style::secondary)
                        .on_press(Message::Revoke(invite.id)),
                ]
                .spacing(gap::S)
                .align_y(Vertical::Center),
            );
        }
        list.into()
    }

    fn invite_view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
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
                action(localizer.text("members-make-invite"), style::primary)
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
                    text(localizer.format("members-invite-made", &args)).size(font_size::SMALL),
                    row![
                        text(&created.token).font(font::MONO).width(Fill),
                        action(localizer.text("members-copy"), style::secondary)
                            .on_press(Message::Copy),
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
    let id = match event.action {
        AuditAction::InviteMade => "audit-invite-made",
        AuditAction::InviteRevoked => "audit-invite-revoked",
        AuditAction::InviteAccepted => "audit-invite-accepted",
        AuditAction::RoleChanged => "audit-role-changed",
        AuditAction::MemberRemoved => "audit-member-removed",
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

fn choose<'a, T: Clone + PartialEq + 'a>(
    choices: Vec<Choice<T>>,
    selected: Option<Choice<T>>,
    on_select: impl Fn(Choice<T>) -> Message + 'a,
) -> Element<'a, Message> {
    pick_list(choices, selected, on_select)
        .text_size(font_size::SMALL)
        .padding([gap::XS, gap::S])
        .style(style::choice)
        .menu_style(style::choices)
        .into()
}

fn action<'a>(
    words: String,
    look: fn(&iced::Theme, button::Status) -> button::Style,
) -> button::Button<'a, Message> {
    button(text(words).size(font_size::SMALL))
        .padding([gap::XS, gap::S])
        .style(look)
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use jiff::Timestamp;
    use presswork_client::Api;

    use super::*;
    use crate::testing::{Route, run_task, serve};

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
        }
    }

    fn team() -> Team {
        Team {
            members: vec![
                member(ANN, "Ann", Role::Administrator),
                member(BOB, "Bob", Role::Member),
            ],
            invites: vec![PendingInvite {
                id: INVITE,
                email: "dee@example.com".to_owned(),
                role: Role::Member,
                expires_at: "2026-12-06T10:00:00Z".parse().unwrap(),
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

    fn loaded(server: &str) -> MembersDialog {
        let (mut dialog, _) = MembersDialog::open(connection(server), organizations(), PRESS);
        let _ = dialog.update(Message::Loaded(PRESS, Ok(team())));
        dialog
    }

    fn shows(dialog: &MembersDialog, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(dialog.view(&localizer)).find(words).is_ok()
    }

    fn clicks(dialog: &MembersDialog, label: &str) -> Vec<Message> {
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
                &format!("GET /api/v1/organizations/{PRESS}/audit"),
                &json(team().events),
            ),
        ]);
        let (dialog, task) = MembersDialog::open(connection(&base), organizations(), PRESS);
        assert!(shows(&dialog, "Presswork gets the members."));

        let messages = run_task(task);

        assert!(
            matches!(messages.as_slice(), [Message::Loaded(PRESS, Ok(found))] if *found == team()),
            "{messages:?}"
        );
    }

    #[test]
    fn the_activity_tells_who_did_what() {
        let mut dialog = loaded("http://127.0.0.1:1");
        assert!(matches!(
            clicks(&dialog, "Activity").as_slice(),
            [Message::Show(View::Activity)]
        ));

        let _ = dialog.update(Message::Show(View::Activity));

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
    fn the_dialog_shows_each_member_and_each_invite() {
        let dialog = loaded("http://127.0.0.1:1");

        for words in [
            "Members of Field Press",
            "Ann",
            "bob@example.com",
            "dee@example.com",
            "Member · Valid until 2026-12-06",
            "Invite a person",
        ] {
            assert!(shows(&dialog, words), "{words} is not in the dialog");
        }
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

        assert!(run_task(dialog.update(Message::Remove(BOB))).is_empty());
        assert!(shows(&dialog, "Remove Bob?"));
        let removed = run_task(dialog.update(Message::Remove(BOB)));

        assert!(
            matches!(removed.as_slice(), [Message::Removed(BOB, Ok(()))]),
            "{removed:?}"
        );
        let _ = dialog.update(Message::Removed(BOB, Ok(())));
        assert!(!shows(&dialog, "bob@example.com"));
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
        };
        let base = serve(vec![
            Route::json(
                &format!("POST /api/v1/organizations/{PRESS}/invites"),
                &json(&created),
            )
            .status(201),
        ]);
        let mut dialog = loaded(&base);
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
    fn revoke_removes_the_invite() {
        let base = serve(vec![
            Route::new(
                &format!("DELETE /api/v1/organizations/{PRESS}/invites/{INVITE}"),
                "",
            )
            .status(204),
        ]);
        let mut dialog = loaded(&base);
        assert!(matches!(
            clicks(&dialog, "Revoke").as_slice(),
            [Message::Revoke(INVITE)]
        ));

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
        let (mut dialog, _) = MembersDialog::open(
            connection("http://127.0.0.1:1"),
            vec![
                (PRESS, "Field Press".to_owned()),
                (OTHER, "Other Press".to_owned()),
            ],
            PRESS,
        );
        let _ = dialog.update(Message::Loaded(PRESS, Ok(team())));

        let _ = dialog.update(Message::Organization(Choice {
            value: OTHER,
            name: "Other Press".to_owned(),
        }));
        let _ = dialog.update(Message::Loaded(PRESS, Ok(team())));

        assert!(shows(&dialog, "Members of Other Press"));
        assert!(shows(&dialog, "Presswork gets the members."));
    }
}
