use iced::alignment::Vertical;
use iced::widget::{Column, column, row};
use iced::{Element, Fill, Task};
use jiff::tz::TimeZone;
use presswork_api::{
    CreatedOrganization, FailedJob, NewOrganization, OffsiteState, ResetLink, ServerOrganization,
    ServerOverview, ServerUser,
};
use presswork_i18n::{dates, numbers};
use presswork_ui::confirm::confirms;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::small_button;
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font, font_size, space as gap};
use uuid::Uuid;

use crate::admin_panel::figure_list;
use crate::confirm::{self, Asked};
use crate::i18n::{FluentArgs, Localizer};
use crate::server_dialog::{self, Connection, Problem};

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 46] = [
    "admin-group-organization",
    "admin-group-server",
    "admin-section-server",
    "admin-section-organizations",
    "admin-section-users",
    "admin-section-jobs",
    "server-stat-version",
    "server-stat-database",
    "server-stat-started",
    "server-stat-organizations",
    "server-stat-users",
    "server-stat-admins",
    "server-stat-sessions",
    "server-stat-files",
    "server-stat-storage",
    "server-stat-queued",
    "server-stat-running",
    "server-stat-failed",
    "server-backups-title",
    "server-backups-off",
    "server-backups-on",
    "server-backups-none",
    "server-backups-last",
    "server-offsite-off",
    "server-offsite-on",
    "server-offsite-none",
    "server-offsite-last",
    "server-offsite-failed",
    "server-org-new",
    "server-org-name",
    "server-org-admin",
    "server-org-make",
    "server-org-made",
    "server-org-emailed",
    "server-org-line",
    "server-user-line",
    "server-user-seen",
    "server-user-signed-out",
    "server-user-admin",
    "server-user-make-admin",
    "server-user-remove-admin",
    "server-user-reset",
    "server-job-line",
    "server-reset-made",
    "server-reset-emailed",
    "server-jobs-none",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Server,
    Organizations,
    Users,
    Jobs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ServerData {
    pub(crate) overview: Box<ServerOverview>,
    pub(crate) organizations: Vec<ServerOrganization>,
    pub(crate) users: Vec<ServerUser>,
    pub(crate) jobs: Vec<FailedJob>,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Result<ServerData, Problem>),
    OrganizationName(String),
    Administrator(String),
    MakeOrganization,
    OrganizationMade(Result<CreatedOrganization, Problem>),
    MakeAdministrator(Uuid),
    KeepRole,
    ServerRole(Uuid, bool),
    RoleChanged(Result<ServerUser, Problem>),
    Reset(Uuid),
    ResetMade(Result<ResetLink, Problem>),
    Copy(String),
}

#[derive(Debug)]
pub(crate) struct ServerPanel {
    connection: Connection,
    data: Option<ServerData>,
    name: String,
    administrator: String,
    made: Option<CreatedOrganization>,
    reset: Option<ResetLink>,
    problem: Option<Problem>,
    asked: Asked,
    zone: TimeZone,
}

impl ServerPanel {
    pub(crate) fn open(connection: Connection) -> (Self, Task<Message>) {
        let mut panel = Self {
            connection,
            data: None,
            name: String::new(),
            administrator: String::new(),
            made: None,
            reset: None,
            problem: None,
            asked: Asked::default(),
            zone: TimeZone::system(),
        };
        let task = panel.load();
        (panel, task)
    }

    fn load(&mut self) -> Task<Message> {
        let Connection { api, token, .. } = self.connection.clone();
        Task::perform(
            async move {
                let overview = api.server_overview(&token).await;
                let organizations = api.server_organizations(&token).await;
                let users = api.server_users(&token).await;
                let jobs = api.failed_jobs(&token).await;
                Ok(ServerData {
                    overview: Box::new(overview.map_err(server_dialog::problem)?),
                    organizations: organizations.map_err(server_dialog::problem)?,
                    users: users.map_err(server_dialog::problem)?,
                    jobs: jobs.map_err(server_dialog::problem)?,
                })
            },
            Message::Loaded,
        )
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(Ok(data)) => self.data = Some(data),
            Message::OrganizationName(name) => self.name = name,
            Message::Administrator(email) => self.administrator = email,
            Message::MakeOrganization => return self.make_organization(),
            Message::OrganizationMade(Ok(made)) => {
                self.made = Some(made);
                self.name.clear();
                self.administrator.clear();
                return self.load();
            }
            Message::MakeAdministrator(user) => {
                if self.asked.confirms(user) {
                    return self.update(Message::ServerRole(user, true));
                }
            }
            Message::KeepRole => self.asked.cancel(),
            Message::ServerRole(user, server_admin) => {
                let (api, token) = self.context();
                return Task::perform(
                    async move {
                        api.change_server_role(&token, user, server_admin)
                            .await
                            .map_err(server_dialog::problem)
                    },
                    Message::RoleChanged,
                );
            }
            Message::RoleChanged(Ok(_)) => return self.load(),
            Message::Reset(user) => {
                self.reset = None;
                let (api, token) = self.context();
                return Task::perform(
                    async move {
                        api.create_reset_link(&token, user)
                            .await
                            .map_err(server_dialog::problem)
                    },
                    Message::ResetMade,
                );
            }
            Message::ResetMade(Ok(link)) => self.reset = Some(link),
            Message::Copy(words) => return iced::clipboard::write(words),
            Message::Loaded(Err(problem))
            | Message::OrganizationMade(Err(problem))
            | Message::RoleChanged(Err(problem))
            | Message::ResetMade(Err(problem)) => self.problem = Some(problem),
        }
        Task::none()
    }

    fn context(&mut self) -> (presswork_client::Api, String) {
        self.problem = None;
        let Connection { api, token, .. } = self.connection.clone();
        (api, token)
    }

    fn can_make(&self) -> bool {
        !self.name.trim().is_empty() && self.administrator.contains('@')
    }

    fn make_organization(&mut self) -> Task<Message> {
        if !self.can_make() {
            return Task::none();
        }
        self.made = None;
        let request = NewOrganization {
            name: self.name.trim().to_owned(),
            administrator: self.administrator.trim().to_owned(),
        };
        let (api, token) = self.context();
        Task::perform(
            async move {
                api.create_organization(&token, &request)
                    .await
                    .map_err(server_dialog::problem)
            },
            Message::OrganizationMade,
        )
    }

    fn time(&self, at: jiff::Timestamp, localizer: &Localizer) -> String {
        dates::day_and_time(localizer, at, jiff::Timestamp::now(), &self.zone)
    }

    pub(crate) fn view<'a>(&'a self, page: Page, localizer: &Localizer) -> Element<'a, Message> {
        let Some(data) = &self.data else {
            return match &self.problem {
                Some(problem) => problem_text(problem, localizer),
                None => skeleton(6).view(),
            };
        };
        let mut content = match page {
            Page::Server => self.server_view(&data.overview, localizer),
            Page::Organizations => self.organizations_view(&data.organizations, localizer),
            Page::Users => self.users_view(&data.users, localizer),
            Page::Jobs => self.jobs_view(&data.jobs, localizer),
        };
        if let Some(problem) = &self.problem {
            content = content.push(problem_text(problem, localizer));
        }
        content.spacing(gap::M).into()
    }

    fn server_view<'a>(
        &self,
        overview: &ServerOverview,
        localizer: &Localizer,
    ) -> iced::widget::Column<'a, Message> {
        let figures = vec![
            (overview.version.clone(), "server-stat-version"),
            (
                overview.database_version.to_string(),
                "server-stat-database",
            ),
            (
                self.time(overview.started_at, localizer),
                "server-stat-started",
            ),
            (
                overview.organizations.to_string(),
                "server-stat-organizations",
            ),
            (overview.users.to_string(), "server-stat-users"),
            (overview.server_admins.to_string(), "server-stat-admins"),
            (overview.active_sessions.to_string(), "server-stat-sessions"),
            (overview.library_files.to_string(), "server-stat-files"),
            (
                numbers::size(localizer, overview.library_bytes.try_into().unwrap_or(0)),
                "server-stat-storage",
            ),
            (overview.jobs.queued.to_string(), "server-stat-queued"),
            (overview.jobs.running.to_string(), "server-stat-running"),
            (overview.jobs.failed.to_string(), "server-stat-failed"),
        ];
        let figures: Vec<(String, String)> = figures
            .into_iter()
            .map(|(value, id)| (value, localizer.text(id)))
            .collect();
        let list = figure_list(&figures);
        let mut backups = column![
            text(localizer.text("server-backups-title"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::SMALL)
        ]
        .spacing(gap::XXS);
        match &overview.backups {
            None => {
                backups = backups.push(
                    text(localizer.text("server-backups-off")).style(style::tone(Tone::Warning)),
                );
            }
            Some(state) => {
                let mut args = FluentArgs::new();
                args.set("time", state.time.clone());
                args.set("folder", state.folder.clone());
                args.set("keep", state.keep);
                backups = backups.push(text(localizer.format("server-backups-on", &args)));
                let newest = match &state.last {
                    None => localizer.text("server-backups-none"),
                    Some(file) => {
                        let mut args = FluentArgs::new();
                        args.set("count", state.files);
                        args.set("name", file.name.clone());
                        args.set("size", numbers::size(localizer, file.bytes));
                        args.set("date", self.time(file.modified_at, localizer));
                        localizer.format("server-backups-last", &args)
                    }
                };
                backups = backups.push(text(newest).size(font_size::SMALL).style(style::muted));
                backups = self.offsite_view(state.offsite.as_ref(), backups, localizer);
            }
        }
        list.push(backups)
    }

    fn offsite_view<'a>(
        &self,
        offsite: Option<&OffsiteState>,
        mut backups: Column<'a, Message>,
        localizer: &Localizer,
    ) -> Column<'a, Message> {
        let Some(offsite) = offsite else {
            return backups.push(
                text(localizer.text("server-offsite-off"))
                    .size(font_size::SMALL)
                    .style(style::muted),
            );
        };
        let mut args = FluentArgs::new();
        args.set("bucket", offsite.bucket.clone());
        backups = backups.push(text(localizer.format("server-offsite-on", &args)));
        let last = match &offsite.last {
            None => localizer.text("server-offsite-none"),
            Some(file) => {
                let mut args = FluentArgs::new();
                args.set("name", file.name.clone());
                args.set("size", numbers::size(localizer, file.bytes));
                args.set("date", self.time(file.modified_at, localizer));
                localizer.format("server-offsite-last", &args)
            }
        };
        backups = backups.push(text(last).size(font_size::SMALL).style(style::muted));
        if let Some(error) = &offsite.error {
            let mut args = FluentArgs::new();
            args.set("error", error.clone());
            backups = backups.push(
                text(localizer.format("server-offsite-failed", &args))
                    .style(style::tone(Tone::Warning)),
            );
        }
        backups
    }

    fn organizations_view<'a>(
        &'a self,
        organizations: &'a [ServerOrganization],
        localizer: &Localizer,
    ) -> iced::widget::Column<'a, Message> {
        let mut list = column![
            text(localizer.text("server-org-new"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::SMALL),
            row![
                field(&localizer.text("server-org-name"), &self.name)
                    .on_input(Message::OrganizationName),
                field(&localizer.text("server-org-admin"), &self.administrator)
                    .on_input(Message::Administrator)
                    .on_submit(Message::MakeOrganization),
                small_button(localizer.text("server-org-make"), style::primary)
                    .on_press_maybe(self.can_make().then_some(Message::MakeOrganization)),
            ]
            .spacing(gap::S)
            .align_y(Vertical::Center),
        ]
        .spacing(gap::S);
        if let Some(made) = &self.made {
            let mut args = FluentArgs::new();
            args.set("email", made.invite.email.clone());
            args.set("name", made.name.clone());
            list = list.push(token_view(
                localizer.format(
                    if made.invite.emailed {
                        "server-org-emailed"
                    } else {
                        "server-org-made"
                    },
                    &args,
                ),
                &made.invite.token,
                localizer,
            ));
        }
        for organization in organizations {
            let mut args = FluentArgs::new();
            args.set("members", organization.members);
            args.set("projects", organization.projects);
            args.set(
                "storage",
                numbers::size(localizer, organization.file_bytes.try_into().unwrap_or(0)),
            );
            list = list.push(column![
                text(&organization.name).font(font::UI_SEMIBOLD),
                text(localizer.format("server-org-line", &args))
                    .size(font_size::SMALL)
                    .style(style::muted),
            ]);
        }
        list
    }

    fn users_view<'a>(
        &'a self,
        users: &'a [ServerUser],
        localizer: &Localizer,
    ) -> iced::widget::Column<'a, Message> {
        let mut list = column![].spacing(gap::S);
        if let Some(link) = &self.reset {
            let mut args = FluentArgs::new();
            args.set("email", link.email.clone());
            list = list.push(token_view(
                localizer.format(
                    if link.emailed {
                        "server-reset-emailed"
                    } else {
                        "server-reset-made"
                    },
                    &args,
                ),
                &link.token,
                localizer,
            ));
        }
        for user in users {
            let mut args = FluentArgs::new();
            args.set("organizations", user.organizations);
            args.set(
                "seen",
                user.last_seen.map_or_else(
                    || localizer.text("server-user-signed-out"),
                    |seen| {
                        let mut phrase = FluentArgs::new();
                        phrase.set("date", self.time(seen, localizer));
                        localizer.format("server-user-seen", &phrase)
                    },
                ),
            );
            let role: Element<'_, Message> = if user.server_admin {
                small_button(localizer.text("server-user-remove-admin"), style::secondary)
                    .on_press(Message::ServerRole(user.id, false))
                    .into()
            } else if self.asked.is(user.id) {
                let mut args = FluentArgs::new();
                args.set("name", user.name.clone());
                confirm::question(
                    localizer,
                    localizer.format("server-user-make-admin-confirm", &args),
                    Message::MakeAdministrator(user.id),
                    Message::KeepRole,
                )
            } else {
                small_button(localizer.text("server-user-make-admin"), style::secondary)
                    .on_press(Message::MakeAdministrator(user.id))
                    .into()
            };
            let mut name = row![text(&user.name).font(font::UI_SEMIBOLD)].spacing(gap::S);
            if user.server_admin {
                name = name.push(
                    text(localizer.text("server-user-admin"))
                        .size(font_size::SMALL)
                        .style(style::tone(Tone::Accent)),
                );
            }
            list = list.push(
                row![
                    column![
                        name,
                        text(format!(
                            "{} · {}",
                            user.email,
                            localizer.format("server-user-line", &args)
                        ))
                        .size(font_size::SMALL)
                        .style(style::muted),
                    ]
                    .width(Fill),
                    role,
                    small_button(localizer.text("server-user-reset"), style::secondary)
                        .on_press(Message::Reset(user.id)),
                ]
                .spacing(gap::S)
                .align_y(Vertical::Center),
            );
        }
        list
    }

    fn jobs_view<'a>(
        &self,
        jobs: &'a [FailedJob],
        localizer: &Localizer,
    ) -> iced::widget::Column<'a, Message> {
        let mut list = column![].spacing(gap::S);
        if jobs.is_empty() {
            list = list.push(text(localizer.text("server-jobs-none")).style(style::muted));
        }
        for job in jobs {
            let mut args = FluentArgs::new();
            args.set("kind", job.kind.clone());
            args.set("attempts", job.attempts);
            args.set("time", self.time(job.updated_at, localizer));
            list = list.push(column![
                text(localizer.format("server-job-line", &args)).font(font::UI_SEMIBOLD),
                text(job.last_error.clone().unwrap_or_default())
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            ]);
        }
        list
    }
}

fn field<'a>(placeholder: &str, value: &str) -> presswork_ui::field::TextInput<'a, Message> {
    text_input(placeholder, value)
        .padding([gap::XS + gap::XXS, gap::S])
        .style(style::field)
}

fn token_view<'a>(note: String, token: &str, localizer: &Localizer) -> Element<'a, Message> {
    column![
        text(note).size(font_size::SMALL),
        row![
            text(token.to_owned()).font(font::MONO).width(Fill),
            confirms(
                small_button(localizer.text("members-copy"), style::secondary)
                    .on_press(Message::Copy(token.to_owned()))
            ),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center),
    ]
    .spacing(gap::XS)
    .into()
}

fn problem_text<'a>(problem: &Problem, localizer: &Localizer) -> Element<'a, Message> {
    text(server_dialog::problem_text(problem, localizer))
        .size(font_size::SMALL)
        .style(style::tone(Tone::Danger))
        .into()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use jiff::Timestamp;
    use presswork_api::{BackupFile, BackupState, CreatedInvite, JobCounts, Role};
    use presswork_client::Api;

    use super::*;
    use crate::testing::{Route, run_task, serve, waits};

    const BOB: Uuid = Uuid::from_u128(2);

    fn connection(server: &str) -> Connection {
        Connection {
            api: Api::new(server).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn data() -> ServerData {
        ServerData {
            overview: Box::new(ServerOverview {
                version: "0.3.0".to_owned(),
                database_version: 21,
                started_at: Timestamp::UNIX_EPOCH,
                organizations: 2,
                users: 3,
                server_admins: 1,
                active_sessions: 3,
                library_files: 4,
                library_bytes: 5_000_000,
                jobs: JobCounts {
                    queued: 0,
                    running: 1,
                    failed: 1,
                },
                backups: Some(BackupState {
                    folder: "/srv/backups".to_owned(),
                    time: "03:00".to_owned(),
                    keep: 7,
                    files: 2,
                    last: Some(BackupFile {
                        name: "presswork-2026-11-29T030000Z.tar.gz".to_owned(),
                        bytes: 12_000_000,
                        modified_at: Timestamp::UNIX_EPOCH,
                    }),
                    offsite: None,
                }),
            }),
            organizations: vec![ServerOrganization {
                id: Uuid::from_u128(1),
                name: "Field Press".to_owned(),
                created_at: Timestamp::UNIX_EPOCH,
                members: 3,
                projects: 2,
                file_bytes: 5_000_000,
            }],
            users: vec![ServerUser {
                id: BOB,
                name: "Bob".to_owned(),
                email: "bob@example.com".to_owned(),
                created_at: Timestamp::UNIX_EPOCH,
                organizations: 1,
                server_admin: false,
                last_seen: None,
            }],
            jobs: vec![FailedJob {
                id: Uuid::from_u128(9),
                kind: "ocr".to_owned(),
                attempts: 3,
                last_error: Some("Tesseract has no data for lat.".to_owned()),
                updated_at: Timestamp::UNIX_EPOCH,
            }],
        }
    }

    fn loaded(server: &str) -> ServerPanel {
        let (mut panel, _) = ServerPanel::open(connection(server));
        let _ = panel.update(Message::Loaded(Ok(data())));
        panel
    }

    fn shows(panel: &ServerPanel, page: Page, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(panel.view(page, &localizer)).find(words).is_ok()
    }

    fn json(value: impl serde::Serialize) -> serde_json::Value {
        serde_json::to_value(value).unwrap()
    }

    #[test]
    fn each_text_of_the_server_pages_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_panel_loads_the_server() {
        let data = data();
        let base = serve(vec![
            Route::json("GET /api/v1/server/overview", &json(&data.overview)),
            Route::json(
                "GET /api/v1/server/organizations",
                &json(&data.organizations),
            ),
            Route::json("GET /api/v1/server/users", &json(&data.users)),
            Route::json("GET /api/v1/server/jobs", &json(&data.jobs)),
        ]);
        let (panel, task) = ServerPanel::open(connection(&base));
        assert!(waits(panel.view(Page::Server, &Localizer::english())));

        let messages = run_task(task);

        assert!(
            matches!(messages.as_slice(), [Message::Loaded(Ok(found))] if *found == data),
            "{messages:?}"
        );
    }

    #[test]
    fn the_server_page_shows_the_counts_and_the_backups() {
        let panel = loaded("http://127.0.0.1:1");

        for words in [
            "0.3.0",
            "Presswork server",
            "Server administrators",
            "5 MB",
            "A backup each day at 03:00 UTC in /srv/backups. The server keeps 7 files.",
        ] {
            assert!(shows(&panel, Page::Server, words), "{words} is not shown");
        }
    }

    #[test]
    fn the_server_page_shows_the_off_site_copies_and_their_error() {
        let mut panel = loaded("http://127.0.0.1:1");
        assert!(shows(
            &panel,
            Page::Server,
            "Off-site copies are off. Set backup_s3_bucket in the server settings to send each backup to object storage."
        ));
        let mut copied = data();
        let backups = copied.overview.backups.as_mut().unwrap();
        backups.offsite = Some(OffsiteState {
            bucket: "press-backups".to_owned(),
            last: None,
            error: None,
        });
        let _ = panel.update(Message::Loaded(Ok(copied.clone())));
        assert!(shows(
            &panel,
            Page::Server,
            "The server sends a copy of each backup to the bucket press-backups."
        ));
        assert!(shows(&panel, Page::Server, "No copy is in the bucket yet."));

        let offsite = copied
            .overview
            .backups
            .as_mut()
            .and_then(|backups| backups.offsite.as_mut())
            .unwrap();
        offsite.last = Some(BackupFile {
            name: "presswork-2026-11-29T030000Z.tar.gz".to_owned(),
            bytes: 12_000_000,
            modified_at: Timestamp::UNIX_EPOCH,
        });
        offsite.error = Some("the object storage failed: Access Denied".to_owned());
        let _ = panel.update(Message::Loaded(Ok(copied)));

        assert!(shows(
            &panel,
            Page::Server,
            "The last copy failed: the object storage failed: Access Denied"
        ));
        let last = format!(
            "The last copy is presswork-2026-11-29T030000Z.tar.gz (12 MB, {}).",
            panel.time(Timestamp::UNIX_EPOCH, &Localizer::english())
        );
        assert!(shows(&panel, Page::Server, &last), "{last}");
    }

    #[test]
    fn without_a_backup_folder_the_server_page_tells_how_to_turn_backups_on() {
        let mut panel = loaded("http://127.0.0.1:1");
        let mut off = data();
        off.overview.backups = None;

        let _ = panel.update(Message::Loaded(Ok(off)));

        assert!(shows(
            &panel,
            Page::Server,
            "Scheduled backups are off. Set backup_folder in the server settings to make a backup each day."
        ));
    }

    #[test]
    fn a_new_organization_needs_a_name_and_an_email_and_shows_the_invite() {
        let made = CreatedOrganization {
            id: Uuid::from_u128(3),
            name: "Second Press".to_owned(),
            invite: CreatedInvite {
                token: "pwi_first".to_owned(),
                email: "dee@example.com".to_owned(),
                role: Role::Administrator,
                expires_at: Timestamp::UNIX_EPOCH,
                emailed: true,
            },
        };
        let base = serve(vec![
            Route::json("POST /api/v1/server/organizations", &json(&made)).status(201),
        ]);
        let mut panel = loaded(&base);
        assert!(run_task(panel.update(Message::MakeOrganization)).is_empty());
        let _ = panel.update(Message::OrganizationName("Second Press".to_owned()));
        let _ = panel.update(Message::Administrator("dee@example.com".to_owned()));

        let result = run_task(panel.update(Message::MakeOrganization));
        let _ = panel.update(Message::OrganizationMade(Ok(made)));

        assert!(matches!(
            result.as_slice(),
            [Message::OrganizationMade(Ok(_))]
        ));
        assert!(shows(&panel, Page::Organizations, "pwi_first"));
        assert!(shows(
            &panel,
            Page::Organizations,
            "The server sent this invite token to dee@example.com, the first administrator of Second Press. It is valid for 7 days and one use."
        ));
        assert!(shows(&panel, Page::Organizations, "Field Press"));
        assert!(shows(
            &panel,
            Page::Organizations,
            "3 members · 2 projects · 5 MB"
        ));
    }

    #[test]
    fn a_user_with_a_session_shows_the_time_of_its_last_use() {
        let mut panel = loaded("http://127.0.0.1:1");
        let mut seen = data();
        seen.users[0].last_seen = Some(Timestamp::UNIX_EPOCH);

        let _ = panel.update(Message::Loaded(Ok(seen)));

        let time = panel.time(Timestamp::UNIX_EPOCH, &Localizer::english());
        let line = format!("bob@example.com · 1 organization · last seen {time}");
        assert!(shows(&panel, Page::Users, &line), "{line}");
    }

    #[test]
    fn a_reset_token_for_a_user_shows_with_copy() {
        let link = ResetLink {
            token: "pwr_new".to_owned(),
            email: "bob@example.com".to_owned(),
            expires_at: Timestamp::UNIX_EPOCH,
            emailed: false,
        };
        let base = serve(vec![
            Route::json(
                &format!("POST /api/v1/server/users/{BOB}/password-reset"),
                &json(&link),
            )
            .status(201),
        ]);
        let mut panel = loaded(&base);
        assert!(shows(
            &panel,
            Page::Users,
            "bob@example.com · 1 organization · not signed in"
        ));

        let made = run_task(panel.update(Message::Reset(BOB)));
        let link_copy = link.clone();
        let _ = panel.update(Message::ResetMade(Ok(link)));

        assert!(matches!(made.as_slice(), [Message::ResetMade(Ok(_))]));
        assert!(shows(&panel, Page::Users, "pwr_new"));
        assert!(shows(
            &panel,
            Page::Users,
            "Give this reset token to bob@example.com. It is valid for 24 hours and one use."
        ));

        let _ = panel.update(Message::ResetMade(Ok(ResetLink {
            emailed: true,
            ..link_copy
        })));
        assert!(shows(
            &panel,
            Page::Users,
            "The server sent this reset token to bob@example.com. It is valid for 24 hours and one use."
        ));
    }

    #[test]
    fn the_server_role_goes_to_the_server_and_a_refusal_shows() {
        let mut panel = loaded("http://127.0.0.1:1");
        assert!(shows(&panel, Page::Users, "Make server administrator"));

        let _ = panel.update(Message::RoleChanged(Err(Problem::Refused(
            "The server must keep one server administrator or more.".to_owned(),
        ))));

        assert!(shows(
            &panel,
            Page::Users,
            "The server must keep one server administrator or more."
        ));
    }

    #[test]
    fn the_jobs_page_lists_the_failed_jobs_with_their_errors() {
        let mut panel = loaded("http://127.0.0.1:1");

        assert!(shows(&panel, Page::Jobs, "Tesseract has no data for lat."));
        let mut none = data();
        none.jobs.clear();
        let _ = panel.update(Message::Loaded(Ok(none)));
        assert!(shows(&panel, Page::Jobs, "No jobs failed."));
    }
}
