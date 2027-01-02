//! The view of the administration: the sections at the left, and the page of one section.

use iced::Length::FillPortion;
use iced::alignment::Horizontal::Right;
use iced::alignment::Vertical;
use iced::widget::{button, column, container, row};
use iced::{Element, Fill};
use jiff::Timestamp;
use jiff::civil::Date;
use presswork_api::{AuditAction, AuditEvent, CreatedInvite, OrganizationMember, Role};
use presswork_i18n::{dates, numbers};
use presswork_ui::avatar::{avatar, server};
use presswork_ui::confirm::confirms;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::island::{self, island};
use presswork_ui::page::{Page, Section as Part, facts, table};
use presswork_ui::sidebar::Sidebar;
use presswork_ui::skeleton::{Mark, skeleton};
use presswork_ui::status::{status, trouble};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{dialog_button, field, list_title, note, small_button, text};
use presswork_ui::{columns, font, size, space as gap};

use super::{AdminPanel, Choice, Message, Section, Team, choose};
use crate::author::person;
use crate::confirm;
use crate::i18n::{FluentArgs, Localizer};
use crate::server_dialog;

/// The overview shows only this number of events and of members.
const FEW: usize = 8;
const ROLE_WIDTH: f32 = 140.0;

impl AdminPanel {
    /// The sections have their own island, as the panels beside the text.
    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let close = dialog_button(localizer.text("admin-close"), style::secondary);
        let page = Page::new(localizer.text(self.section.text_id()))
            .control(close.on_press(Message::Close))
            .push(self.section_view(localizer))
            .push_maybe(
                self.problem
                    .as_ref()
                    .map(|wrong| trouble(server_dialog::problem_text(wrong, localizer))),
            );
        row![island::panel(self.sidebar(localizer)), island(page.view())]
            .spacing(size::ISLAND_GAP)
            .into()
    }

    fn section_view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        if let Some(page) = self.section.account_page() {
            return self.account.view(page, localizer).map(Message::Account);
        }
        if let (Section::HouseStyle, Some(style)) = (self.section, &self.house_style) {
            return style.view(localizer).map(Message::HouseStyle);
        }
        if let (Section::Claude, Some(claude)) = (self.section, &self.claude) {
            return claude.view(localizer).map(Message::Claude);
        }
        if let (Section::Isbns, Some(isbns)) = (self.section, &self.isbns) {
            return isbns.view(localizer).map(Message::Isbns);
        }
        match (self.section.page(), &self.server, &self.team) {
            (Some(page), Some(server), _) => server.view(page, localizer).map(Message::Server),
            (Some(_), None, _) | (None, _, None) if self.problem.is_some() => column![].into(),
            (Some(_), None, _) | (None, _, None) => {
                let rows = skeleton(4).lines(2);
                match self.section {
                    Section::Members | Section::Activity => rows.mark(Mark::Person).view(),
                    _ => rows.view(),
                }
            }
            (None, _, Some(team)) => match self.section {
                Section::Members => self.members_view(team, localizer),
                Section::Invites => self.invites_view(team, localizer),
                Section::Activity => self.activity_view(team, localizer),
                _ => self.overview_view(team, localizer),
            },
        }
    }

    fn sidebar<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let title = if self.organizations.is_empty() && self.server.is_none() {
            "account-title"
        } else {
            "admin-title"
        };
        let add = |sidebar: Sidebar<'a, Message>, sections: &[Section]| {
            sections.iter().fold(sidebar, |sidebar, &section| {
                let words = localizer.text(section.text_id());
                let is_open = self.section == section;
                sidebar.item(Some(section.icon()), words, is_open, Message::Show(section))
            })
        };
        let sidebar = Sidebar::new(localizer.text(title));
        let mut sidebar = add(
            sidebar.group(localizer.text("admin-group-account")),
            &Section::ACCOUNT,
        );
        let choices: Vec<_> = self
            .organizations
            .iter()
            .map(|(id, name)| Choice {
                value: *id,
                name: name.clone(),
            })
            .collect();
        let selected = choices
            .iter()
            .find(|choice| Some(choice.value) == self.organization)
            .cloned();
        if let Some(organization) = &selected {
            sidebar = if choices.len() > 1 {
                let choice = choose(choices.clone(), selected, Message::Organization);
                sidebar
                    .group(localizer.text("admin-group-organization"))
                    .push(choice)
            } else {
                sidebar.group(organization.name.clone())
            };
            sidebar = add(sidebar, &Section::ORGANIZATION);
        }
        if self.server.is_some() {
            sidebar = add(
                sidebar.group(localizer.text("admin-group-server")),
                &Section::SERVER,
            );
        }
        sidebar.view()
    }

    fn overview_view<'a>(&'a self, team: &'a Team, localizer: &Localizer) -> Element<'a, Message> {
        let all = |section: Section| {
            button(note(localizer.text("admin-show-all")).style(style::tone(Tone::Accent)))
                .padding(0)
                .style(style::link)
                .on_press(Message::Show(section))
        };
        let activity = Part::new(localizer.text("admin-section-activity"))
            .control(all(Section::Activity))
            .push(self.events(team.events.iter().take(FEW), localizer));
        let members = team.members.iter().take(FEW).map(|member| {
            row![
                avatar(&member.name, Some(member.id.as_u128())),
                text(&member.name).width(Fill),
                note(role_name(member.role, localizer)),
            ]
            .spacing(gap::S)
            .align_y(Vertical::Center)
            .into()
        });
        let members = Part::new(localizer.text("admin-section-members"))
            .beside_the_title(note(numbers::whole(localizer, team.members.len())))
            .control(all(Section::Members))
            .push(table(members));
        let content = Part::new(localizer.text("admin-content"))
            .push(facts(figures(team, localizer)))
            .push_maybe(files_note(
                team.overview.files_in_progress,
                "admin-files-in-progress",
                Tone::Info,
                localizer,
            ))
            .push_maybe(files_note(
                team.overview.files_failed,
                "admin-files-failed",
                Tone::Danger,
                localizer,
            ));
        columns::columns(activity, column![members, content].spacing(gap::XL))
    }

    /// The events of one day have one title, so each row only has the time.
    fn activity_view<'a>(&self, team: &'a Team, localizer: &Localizer) -> Element<'a, Message> {
        self.events(team.events.iter(), localizer)
    }

    fn events<'a>(
        &self,
        events: impl Iterator<Item = &'a AuditEvent>,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let mut days: Vec<(Date, Vec<Element<'a, Message>>)> = Vec::new();
        for event in events {
            let day = event.created_at.to_zoned_datetime(self.zone.clone()).date();
            let row = self.event_row(event, localizer);
            match days.last_mut() {
                Some((last, rows)) if *last == day => rows.push(row),
                _ => days.push((day, vec![row])),
            }
        }
        if days.is_empty() {
            return text(localizer.text("members-no-activity"))
                .style(style::muted)
                .into();
        }
        let today = Timestamp::now().to_zoned_datetime(self.zone.clone()).date();
        let days = days.into_iter().map(|(day, rows)| {
            column![list_title(dates::day(localizer, day, today)), table(rows)]
                .spacing(gap::XXS)
                .into()
        });
        column(days).spacing(gap::L).into()
    }

    fn event_row<'a>(&self, event: &'a AuditEvent, localizer: &Localizer) -> Element<'a, Message> {
        let actor = event.actor_name.as_deref();
        row![
            actor.map_or_else(server, |name| {
                avatar(name, event.actor_id.map(|id| id.as_u128()))
            }),
            text(event_text(event, localizer)).width(Fill),
            note(dates::time(localizer, event.created_at, &self.zone)),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center)
        .into()
    }

    fn members_view<'a>(&'a self, team: &'a Team, localizer: &Localizer) -> Element<'a, Message> {
        table(
            team.members
                .iter()
                .map(|member| self.member_row(member, localizer)),
        )
    }

    fn member_row<'a>(
        &'a self,
        member: &'a OrganizationMember,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let id = member.id;
        let roles = roles(localizer);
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
        let role = choose(roles, selected, move |choice| Message::Role(id, choice));
        row![
            container(person(id, &member.name, &member.email)).width(FillPortion(3)),
            container(role).width(ROLE_WIDTH),
            container(remove).width(FillPortion(4)).align_x(Right),
        ]
        .spacing(gap::M)
        .align_y(Vertical::Center)
        .into()
    }

    fn invites_view<'a>(&'a self, team: &'a Team, localizer: &Localizer) -> Element<'a, Message> {
        let waiting = Part::new(localizer.text("members-invites"));
        let waiting = if team.invites.is_empty() {
            waiting.push(text(localizer.text("members-no-invites")).style(style::muted))
        } else {
            waiting.push(table(team.invites.iter().map(|invite| {
                let mut args = FluentArgs::new();
                let (now, end) = (Timestamp::now(), invite.expires_at);
                args.set("date", dates::day_of(localizer, end, now, &self.zone));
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
                row![
                    icon(Icon::Mail).size(size::ICON).style(style::muted),
                    text(&invite.email).width(FillPortion(3)),
                    text(role_name(invite.role, localizer)).width(FillPortion(2)),
                    note(localizer.format("members-valid-until", &args)).width(FillPortion(2)),
                    container(revoke).width(FillPortion(3)).align_x(Right),
                ]
                .spacing(gap::S)
                .align_y(Vertical::Center)
                .into()
            })))
        };
        column![self.invite_form(localizer), waiting]
            .spacing(gap::XL)
            .into()
    }

    fn invite_form<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let roles = roles(localizer);
        let selected = roles
            .iter()
            .find(|choice| choice.value == self.role)
            .cloned();
        let make = dialog_button(localizer.text("members-make-invite"), style::primary)
            .on_press_maybe(self.can_invite().then_some(Message::Invite));
        let email = field(&localizer.text("members-email-placeholder"), &self.email)
            .on_input(Message::Email)
            .on_submit(Message::Invite);
        let role = presswork_ui::widget::choice(roles, selected, Message::InviteRole);
        Part::new(localizer.text("members-invite-title"))
            .push(
                row![email, role.width(ROLE_WIDTH), make]
                    .spacing(gap::S)
                    .align_y(Vertical::Center),
            )
            .push_maybe(
                self.created
                    .as_ref()
                    .map(|created| self.created_invite(created, localizer)),
            )
            .into()
    }

    fn created_invite<'a>(
        &self,
        created: &'a CreatedInvite,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        args.set("email", created.email.clone());
        let id = if created.emailed {
            "members-invite-emailed"
        } else {
            "members-invite-made"
        };
        let copy = |words: &str, message: Message| {
            confirms(small_button(localizer.text(words), style::secondary).on_press(message))
        };
        let message = self.invite_message(created, localizer);
        column![
            text(localizer.format(id, &args)),
            row![
                text(&created.token).font(font::MONO).width(Fill),
                copy("members-copy", Message::Copy),
                copy("members-copy-message", Message::CopyInvite(message)),
            ]
            .spacing(gap::S)
            .align_y(Vertical::Center),
        ]
        .spacing(gap::XS)
        .into()
    }
}

/// The invites are not in this list if none waits.
fn figures<'a>(team: &Team, localizer: &Localizer) -> Vec<(String, Element<'a, Message>)> {
    let overview = &team.overview;
    let storage = overview.file_bytes.try_into().unwrap_or(0);
    let invites = (overview.invites > 0)
        .then(|| {
            (
                "admin-stat-invites",
                numbers::whole(localizer, overview.invites),
            )
        })
        .into_iter();
    invites
        .chain([
            (
                "admin-stat-projects",
                numbers::whole(localizer, overview.projects),
            ),
            (
                "admin-stat-documents",
                numbers::whole(localizer, overview.documents),
            ),
            (
                "admin-stat-open-tickets",
                numbers::whole(localizer, overview.open_tickets),
            ),
            (
                "admin-stat-works",
                numbers::whole(localizer, overview.works),
            ),
            (
                "admin-stat-files",
                numbers::whole(localizer, overview.files),
            ),
            ("admin-stat-storage", numbers::size(localizer, storage)),
        ])
        .map(|(id, value)| (localizer.text(id), text(value).into()))
        .collect()
}

fn files_note<'a>(
    count: i64,
    id: &str,
    tone: Tone,
    localizer: &Localizer,
) -> Option<Element<'a, Message>> {
    (count > 0).then(|| {
        let mut args = FluentArgs::new();
        args.set("count", count);
        status(tone, localizer.format(id, &args))
    })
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
    let count: usize = event.subject.parse().unwrap_or_default();
    args.set("count", count);
    args.set("number", numbers::grouped(localizer, count));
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
        AuditAction::WikiPageDeleted => "audit-wiki-page-deleted",
        AuditAction::WikiPageRestored => "audit-wiki-page-restored",
        AuditAction::IsbnsAdded => "audit-isbns-added",
        AuditAction::IsbnTaken => "audit-isbn-taken",
        AuditAction::IsbnFreed => "audit-isbn-freed",
        AuditAction::IsbnRemoved => "audit-isbn-removed",
    };
    localizer.format(id, &args)
}

fn role_name(role: Role, localizer: &Localizer) -> String {
    localizer.text(match role {
        Role::Administrator => "members-role-administrator",
        Role::Member => "members-role-member",
    })
}

pub(super) fn roles(localizer: &Localizer) -> Vec<Choice<Role>> {
    [Role::Member, Role::Administrator]
        .into_iter()
        .map(|role| Choice {
            value: role,
            name: role_name(role, localizer),
        })
        .collect()
}
