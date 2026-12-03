use iced::alignment::Vertical;
use iced::widget::{column, pick_list, row, text, text_input};
use iced::{Element, Fill, Task};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use presswork_api::{AccessToken, CreatedAccessToken, MeChange, Session, SummaryEmail};
use presswork_client::ClientError;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::small_button;
use presswork_ui::{font, font_size, space as gap};
use uuid::Uuid;

use crate::admin_panel::Choice;
use crate::i18n::{FluentArgs, Localizer};
use crate::server_dialog::{self, Connection, Problem};

const MIN_PASSWORD_CHARACTERS: usize = 12;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 40] = [
    "menu-account",
    "account-title",
    "admin-group-account",
    "admin-section-sessions",
    "admin-section-tokens",
    "account-loading",
    "account-sessions-note",
    "account-this-device",
    "account-session-line",
    "account-session-end",
    "account-tokens-note",
    "account-token-name",
    "account-token-make",
    "account-token-made",
    "account-token-line",
    "account-token-until",
    "account-token-no-end",
    "account-token-never",
    "account-token-revoke",
    "account-no-tokens",
    "account-expiry-month",
    "account-expiry-quarter",
    "account-expiry-year",
    "account-expiry-never",
    "admin-section-password",
    "account-password-note",
    "account-password-current",
    "account-password-new",
    "account-password-repeat",
    "account-password-different",
    "account-password-change",
    "account-password-changed",
    "account-password-wrong",
    "admin-section-email",
    "account-summary-note",
    "account-summary-label",
    "account-summary-daily",
    "account-summary-weekly",
    "account-summary-off",
    "account-summary-old-server",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Sessions,
    Tokens,
    Password,
    Email,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Expiry {
    Month,
    #[default]
    Quarter,
    Year,
    Never,
}

impl Expiry {
    const ALL: [Self; 4] = [Self::Month, Self::Quarter, Self::Year, Self::Never];

    fn text_id(self) -> &'static str {
        match self {
            Self::Month => "account-expiry-month",
            Self::Quarter => "account-expiry-quarter",
            Self::Year => "account-expiry-year",
            Self::Never => "account-expiry-never",
        }
    }

    fn end(self, now: Timestamp) -> Option<Timestamp> {
        let days = match self {
            Self::Month => 30,
            Self::Quarter => 90,
            Self::Year => 365,
            Self::Never => return None,
        };
        now.checked_add(SignedDuration::from_hours(days * 24)).ok()
    }

    fn choice(self, localizer: &Localizer) -> Choice<Self> {
        Choice {
            value: self,
            name: localizer.text(self.text_id()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AccountData {
    pub(crate) sessions: Vec<Session>,
    pub(crate) tokens: Vec<AccessToken>,
    pub(crate) summary_email: Option<SummaryEmail>,
}

const SUMMARY_CHOICES: [SummaryEmail; 3] =
    [SummaryEmail::Daily, SummaryEmail::Weekly, SummaryEmail::Off];

fn summary_choice(setting: SummaryEmail, localizer: &Localizer) -> Choice<SummaryEmail> {
    Choice {
        value: setting,
        name: localizer.text(match setting {
            SummaryEmail::Daily => "account-summary-daily",
            SummaryEmail::Weekly => "account-summary-weekly",
            SummaryEmail::Off => "account-summary-off",
        }),
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Result<AccountData, Problem>),
    End(Uuid),
    Ended(Result<(), Problem>),
    Name(String),
    Expiry(Choice<Expiry>),
    Make,
    Made(Result<CreatedAccessToken, Problem>),
    Copy,
    Revoke(Uuid),
    Revoked(Result<(), Problem>),
    Current(String),
    Password(String),
    Repeat(String),
    Change,
    Changed(Result<(), Problem>),
    WrongPassword,
    Summary(SummaryEmail),
    SummaryChanged(Result<Option<SummaryEmail>, Problem>),
}

#[derive(Debug)]
pub(crate) struct AccountPanel {
    connection: Connection,
    data: Option<AccountData>,
    name: String,
    expiry: Expiry,
    made: Option<CreatedAccessToken>,
    current: String,
    password: String,
    repeat: String,
    password_state: Option<PasswordState>,
    problem: Option<Problem>,
    zone: TimeZone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PasswordState {
    Changing,
    Changed,
    Wrong,
}

impl AccountPanel {
    pub(crate) fn open(connection: Connection) -> (Self, Task<Message>) {
        let mut panel = Self {
            connection,
            data: None,
            name: String::new(),
            expiry: Expiry::default(),
            made: None,
            current: String::new(),
            password: String::new(),
            repeat: String::new(),
            password_state: None,
            problem: None,
            zone: TimeZone::system(),
        };
        let task = panel.load();
        (panel, task)
    }

    fn load(&mut self) -> Task<Message> {
        let Connection { api, token, .. } = self.connection.clone();
        Task::perform(
            async move {
                let sessions = api.sessions(&token).await;
                let tokens = api.access_tokens(&token).await;
                let me = api.me(&token).await;
                Ok(AccountData {
                    sessions: sessions.map_err(server_dialog::problem)?,
                    tokens: tokens.map_err(server_dialog::problem)?,
                    summary_email: me.map_err(server_dialog::problem)?.summary_email,
                })
            },
            Message::Loaded,
        )
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(Ok(data)) => self.data = Some(data),
            Message::End(session) => return self.end(session),
            Message::Name(name) => self.name = name,
            Message::Expiry(choice) => self.expiry = choice.value,
            Message::Make => return self.make(Timestamp::now()),
            Message::Made(Ok(made)) => {
                self.made = Some(made);
                self.name.clear();
                return self.load();
            }
            Message::Copy => {
                if let Some(made) = &self.made {
                    return iced::clipboard::write(made.token.clone());
                }
            }
            Message::Revoke(id) => {
                let (api, token) = self.context();
                return Task::perform(
                    async move {
                        api.revoke_access_token(&token, id)
                            .await
                            .map_err(server_dialog::problem)
                    },
                    Message::Revoked,
                );
            }
            Message::Current(current) => self.current = current,
            Message::Password(password) => self.password = password,
            Message::Repeat(repeat) => self.repeat = repeat,
            Message::Change => return self.change(),
            Message::Changed(Ok(())) => {
                self.current.clear();
                self.password.clear();
                self.repeat.clear();
                self.password_state = Some(PasswordState::Changed);
                return self.load();
            }
            Message::WrongPassword => self.password_state = Some(PasswordState::Wrong),
            Message::Summary(setting) => {
                let (api, token) = self.context();
                let change = MeChange {
                    summary_email: Some(setting),
                };
                return Task::perform(
                    async move {
                        api.change_me(&token, &change)
                            .await
                            .map(|me| me.summary_email)
                            .map_err(server_dialog::problem)
                    },
                    Message::SummaryChanged,
                );
            }
            Message::SummaryChanged(Ok(setting)) => {
                if let Some(data) = &mut self.data {
                    data.summary_email = setting;
                }
            }
            Message::Ended(Ok(())) | Message::Revoked(Ok(())) => return self.load(),
            Message::Changed(Err(problem)) => {
                self.password_state = None;
                self.problem = Some(problem);
            }
            Message::Loaded(Err(problem))
            | Message::SummaryChanged(Err(problem))
            | Message::Ended(Err(problem))
            | Message::Made(Err(problem))
            | Message::Revoked(Err(problem)) => self.problem = Some(problem),
        }
        Task::none()
    }

    fn context(&mut self) -> (presswork_client::Api, String) {
        self.problem = None;
        let Connection { api, token, .. } = self.connection.clone();
        (api, token)
    }

    fn end(&mut self, session: Uuid) -> Task<Message> {
        let current = self.data.as_ref().is_none_or(|data| {
            data.sessions
                .iter()
                .any(|known| known.id == session && known.current)
        });
        if current {
            return Task::none();
        }
        let (api, token) = self.context();
        Task::perform(
            async move {
                api.end_session(&token, session)
                    .await
                    .map_err(server_dialog::problem)
            },
            Message::Ended,
        )
    }

    fn make(&mut self, now: Timestamp) -> Task<Message> {
        let name = self.name.trim().to_owned();
        if name.is_empty() {
            return Task::none();
        }
        self.made = None;
        let expires_at = self.expiry.end(now);
        let (api, token) = self.context();
        Task::perform(
            async move {
                api.create_access_token(&token, &name, expires_at)
                    .await
                    .map_err(server_dialog::problem)
            },
            Message::Made,
        )
    }

    fn password_ready(&self) -> bool {
        !self.current.is_empty()
            && self.password.chars().count() >= MIN_PASSWORD_CHARACTERS
            && self.password == self.repeat
            && self.password_state != Some(PasswordState::Changing)
    }

    fn change(&mut self) -> Task<Message> {
        if !self.password_ready() {
            return Task::none();
        }
        self.password_state = Some(PasswordState::Changing);
        let (current, password) = (self.current.clone(), self.password.clone());
        let (api, token) = self.context();
        Task::perform(
            async move {
                match api.change_password(&token, &current, &password).await {
                    Ok(()) => Message::Changed(Ok(())),
                    Err(ClientError::Refused { code, .. }) if code == "wrong_credentials" => {
                        Message::WrongPassword
                    }
                    Err(error) => Message::Changed(Err(server_dialog::problem(error))),
                }
            },
            std::convert::identity,
        )
    }

    fn time(&self, at: Timestamp) -> String {
        at.to_zoned_datetime(self.zone.clone())
            .strftime("%Y-%m-%d %H:%M")
            .to_string()
    }

    pub(crate) fn view<'a>(&'a self, page: Page, localizer: &Localizer) -> Element<'a, Message> {
        let Some(data) = &self.data else {
            let mut waiting = column![text(localizer.text("account-loading")).style(style::muted)];
            if let Some(problem) = &self.problem {
                waiting = waiting.push(problem_text(problem, localizer));
            }
            return waiting.spacing(gap::S).into();
        };
        let mut content = match page {
            Page::Sessions => self.sessions_view(&data.sessions, localizer),
            Page::Tokens => self.tokens_view(&data.tokens, localizer),
            Page::Password => self.password_view(localizer),
            Page::Email => email_view(data.summary_email, localizer),
        };
        if let Some(problem) = &self.problem {
            content = content.push(problem_text(problem, localizer));
        }
        content.spacing(gap::M).into()
    }

    fn sessions_view<'a>(
        &self,
        sessions: &'a [Session],
        localizer: &Localizer,
    ) -> iced::widget::Column<'a, Message> {
        let mut list = column![
            text(localizer.text("account-sessions-note"))
                .size(font_size::SMALL)
                .style(style::muted)
        ]
        .spacing(gap::S);
        for session in sessions {
            let mut name = row![text(&session.device).font(font::UI_SEMIBOLD)].spacing(gap::S);
            if session.current {
                name = name.push(
                    text(localizer.text("account-this-device"))
                        .size(font_size::SMALL)
                        .style(style::tone(Tone::Accent)),
                );
            }
            let mut args = FluentArgs::new();
            args.set("created", self.time(session.created_at));
            args.set("used", self.time(session.last_used_at));
            let mut line = row![
                column![
                    name,
                    text(localizer.format("account-session-line", &args))
                        .size(font_size::SMALL)
                        .style(style::muted),
                ]
                .width(Fill)
            ]
            .spacing(gap::S)
            .align_y(Vertical::Center);
            if !session.current {
                line = line.push(
                    small_button(localizer.text("account-session-end"), style::secondary)
                        .on_press(Message::End(session.id)),
                );
            }
            list = list.push(line);
        }
        list
    }

    fn password_view<'a>(&self, localizer: &Localizer) -> iced::widget::Column<'a, Message> {
        let change = small_button(localizer.text("account-password-change"), style::primary)
            .on_press_maybe(self.password_ready().then_some(Message::Change));
        let mut form = column![
            text(localizer.text("account-password-note"))
                .size(font_size::SMALL)
                .style(style::muted),
            password_field(
                &localizer.text("account-password-current"),
                &self.current,
                Message::Current
            ),
            password_field(
                &localizer.text("account-password-new"),
                &self.password,
                Message::Password
            ),
            password_field(
                &localizer.text("account-password-repeat"),
                &self.repeat,
                Message::Repeat
            ),
        ]
        .spacing(gap::S);
        if !self.repeat.is_empty() && self.password != self.repeat {
            form = form.push(
                text(localizer.text("account-password-different"))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        form = form.push(change);
        match self.password_state {
            Some(PasswordState::Changed) => {
                form = form.push(
                    text(localizer.text("account-password-changed"))
                        .size(font_size::SMALL)
                        .style(style::tone(Tone::Accent)),
                );
            }
            Some(PasswordState::Wrong) => {
                form = form.push(
                    text(localizer.text("account-password-wrong"))
                        .size(font_size::SMALL)
                        .style(style::tone(Tone::Danger)),
                );
            }
            Some(PasswordState::Changing) | None => {}
        }
        form
    }

    fn tokens_view<'a>(
        &'a self,
        tokens: &'a [AccessToken],
        localizer: &Localizer,
    ) -> iced::widget::Column<'a, Message> {
        let choices: Vec<Choice<Expiry>> = Expiry::ALL
            .iter()
            .map(|expiry| expiry.choice(localizer))
            .collect();
        let make = small_button(localizer.text("account-token-make"), style::primary)
            .on_press_maybe((!self.name.trim().is_empty()).then_some(Message::Make));
        let mut list = column![
            text(localizer.text("account-tokens-note"))
                .size(font_size::SMALL)
                .style(style::muted),
            row![
                text_input(&localizer.text("account-token-name"), &self.name)
                    .on_input(Message::Name)
                    .on_submit(Message::Make)
                    .padding([gap::XS + gap::XXS, gap::S])
                    .style(style::field)
                    .width(Fill),
                pick_list(
                    choices,
                    Some(self.expiry.choice(localizer)),
                    Message::Expiry
                ),
                make,
            ]
            .spacing(gap::S)
            .align_y(Vertical::Center),
        ]
        .spacing(gap::S);
        if let Some(made) = &self.made {
            let mut args = FluentArgs::new();
            args.set("name", made.access_token.name.clone());
            list = list.push(
                column![
                    text(localizer.format("account-token-made", &args)).size(font_size::SMALL),
                    row![
                        text(made.token.clone()).font(font::MONO).width(Fill),
                        small_button(localizer.text("members-copy"), style::secondary)
                            .on_press(Message::Copy),
                    ]
                    .spacing(gap::S)
                    .align_y(Vertical::Center),
                ]
                .spacing(gap::XS),
            );
        }
        if tokens.is_empty() {
            list = list.push(text(localizer.text("account-no-tokens")).style(style::muted));
        }
        for access_token in tokens {
            let mut args = FluentArgs::new();
            args.set("created", self.time(access_token.created_at));
            args.set(
                "expires",
                access_token.expires_at.map_or_else(
                    || localizer.text("account-token-no-end"),
                    |end| {
                        let mut until = FluentArgs::new();
                        until.set("date", self.time(end));
                        localizer.format("account-token-until", &until)
                    },
                ),
            );
            args.set(
                "used",
                access_token.last_used_at.map_or_else(
                    || localizer.text("account-token-never"),
                    |used| self.time(used),
                ),
            );
            list = list.push(
                row![
                    column![
                        text(&access_token.name).font(font::UI_SEMIBOLD),
                        text(localizer.format("account-token-line", &args))
                            .size(font_size::SMALL)
                            .style(style::muted),
                    ]
                    .width(Fill),
                    small_button(localizer.text("account-token-revoke"), style::secondary)
                        .on_press(Message::Revoke(access_token.id)),
                ]
                .spacing(gap::S)
                .align_y(Vertical::Center),
            );
        }
        list
    }
}

fn email_view<'a>(
    setting: Option<SummaryEmail>,
    localizer: &Localizer,
) -> iced::widget::Column<'a, Message> {
    let Some(setting) = setting else {
        return column![text(localizer.text("account-summary-old-server")).style(style::muted)];
    };
    let choices: Vec<Choice<SummaryEmail>> = SUMMARY_CHOICES
        .iter()
        .map(|choice| summary_choice(*choice, localizer))
        .collect();
    column![
        text(localizer.text("account-summary-note"))
            .size(font_size::SMALL)
            .style(style::muted),
        row![
            text(localizer.text("account-summary-label")).width(Fill),
            pick_list(
                choices,
                Some(summary_choice(setting, localizer)),
                |choice: Choice<SummaryEmail>| Message::Summary(choice.value)
            ),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center),
    ]
    .spacing(gap::S)
}

fn password_field<'a>(
    placeholder: &str,
    value: &str,
    on_input: fn(String) -> Message,
) -> Element<'a, Message> {
    text_input(placeholder, value)
        .secure(true)
        .on_input(on_input)
        .on_submit(Message::Change)
        .padding([gap::XS + gap::XXS, gap::S])
        .style(style::field)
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
    use presswork_client::Api;

    use super::*;
    use crate::testing::{Route, run_task, serve};

    const PHONE: Uuid = Uuid::from_u128(1);
    const LAPTOP: Uuid = Uuid::from_u128(2);
    const CI: Uuid = Uuid::from_u128(7);

    fn connection(server: &str) -> Connection {
        Connection {
            api: Api::new(server).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn session(id: Uuid, device: &str, current: bool) -> Session {
        Session {
            id,
            device: device.to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
            last_used_at: Timestamp::UNIX_EPOCH,
            current,
        }
    }

    fn data() -> AccountData {
        AccountData {
            sessions: vec![
                session(PHONE, "Phone", false),
                session(LAPTOP, "Laptop", true),
            ],
            tokens: vec![AccessToken {
                id: CI,
                name: "CI".to_owned(),
                created_at: Timestamp::UNIX_EPOCH,
                expires_at: None,
                last_used_at: None,
            }],
            summary_email: Some(SummaryEmail::Daily),
        }
    }

    fn me(summary_email: Option<SummaryEmail>) -> presswork_api::Me {
        presswork_api::Me {
            id: Uuid::from_u128(10),
            name: "Ann".to_owned(),
            email: "ann@example.com".to_owned(),
            server_admin: false,
            summary_email,
        }
    }

    #[test]
    fn the_summary_choice_changes_the_setting_on_the_server() {
        let base = serve(vec![Route::json(
            "PATCH /api/v1/me",
            &json(me(Some(SummaryEmail::Weekly))),
        )]);
        let mut panel = loaded(&base);
        assert!(shows(
            &panel,
            Page::Email,
            "Summary of unread notifications"
        ));

        let changed = run_task(panel.update(Message::Summary(SummaryEmail::Weekly)));
        assert!(
            matches!(
                changed.as_slice(),
                [Message::SummaryChanged(Ok(Some(SummaryEmail::Weekly)))]
            ),
            "{changed:?}"
        );
        let _ = panel.update(Message::SummaryChanged(Ok(Some(SummaryEmail::Weekly))));

        assert_eq!(
            panel.data.unwrap().summary_email,
            Some(SummaryEmail::Weekly)
        );
    }

    #[test]
    fn an_older_server_has_no_summary_email() {
        let mut panel = loaded("http://127.0.0.1:9");
        let _ = panel.update(Message::Loaded(Ok(AccountData {
            summary_email: None,
            ..data()
        })));

        assert!(shows(
            &panel,
            Page::Email,
            "This server cannot send summary emails. Ask the administrator to update it."
        ));
    }

    fn loaded(server: &str) -> AccountPanel {
        let (mut panel, _) = AccountPanel::open(connection(server));
        let _ = panel.update(Message::Loaded(Ok(data())));
        panel
    }

    fn shows(panel: &AccountPanel, page: Page, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(panel.view(page, &localizer)).find(words).is_ok()
    }

    fn json(value: impl serde::Serialize) -> serde_json::Value {
        serde_json::to_value(value).unwrap()
    }

    #[test]
    fn each_text_of_the_account_pages_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_panel_loads_the_sessions_and_the_tokens() {
        let data = data();
        let base = serve(vec![
            Route::json("GET /api/v1/sessions", &json(&data.sessions)),
            Route::json("GET /api/v1/access-tokens", &json(&data.tokens)),
            Route::json("GET /api/v1/me", &json(me(Some(SummaryEmail::Daily)))),
        ]);
        let (panel, task) = AccountPanel::open(connection(&base));
        assert!(shows(
            &panel,
            Page::Sessions,
            "Presswork gets your account."
        ));

        let messages = run_task(task);

        assert!(
            matches!(messages.as_slice(), [Message::Loaded(Ok(found))] if *found == data),
            "{messages:?}"
        );
    }

    #[test]
    fn only_the_other_devices_have_sign_out() {
        let base = serve(vec![
            Route::new(&format!("DELETE /api/v1/sessions/{PHONE}"), "").status(204),
        ]);
        let mut panel = loaded(&base);
        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(Page::Sessions, &localizer));
        assert!(ui.find("Phone").is_ok());
        assert!(ui.find("This device").is_ok());
        ui.click("Sign out").unwrap();
        let clicked: Vec<Message> = ui.into_messages().collect();
        assert!(
            matches!(clicked.as_slice(), [Message::End(id)] if *id == PHONE),
            "{clicked:?}"
        );

        assert!(run_task(panel.update(Message::End(LAPTOP))).is_empty());
        let ended = run_task(panel.update(Message::End(PHONE)));

        assert!(
            matches!(ended.as_slice(), [Message::Ended(Ok(()))]),
            "{ended:?}"
        );
    }

    #[test]
    fn a_new_token_needs_a_name_and_shows_once_with_copy() {
        let created = CreatedAccessToken {
            token: "pwt_new".to_owned(),
            access_token: AccessToken {
                id: Uuid::from_u128(8),
                name: "Build server".to_owned(),
                created_at: Timestamp::UNIX_EPOCH,
                expires_at: None,
                last_used_at: None,
            },
        };
        let base = serve(vec![
            Route::json("POST /api/v1/access-tokens", &json(&created)).status(201),
        ]);
        let mut panel = loaded(&base);
        assert!(run_task(panel.update(Message::Make)).is_empty());
        let _ = panel.update(Message::Name("Build server".to_owned()));

        let result = run_task(panel.update(Message::Make));
        let _ = panel.update(Message::Made(Ok(created)));

        assert!(
            matches!(result.as_slice(), [Message::Made(Ok(made))] if made.token == "pwt_new"),
            "{result:?}"
        );
        assert!(shows(&panel, Page::Tokens, "pwt_new"));
        assert!(shows(
            &panel,
            Page::Tokens,
            "Copy this token for Build server now. The server does not show it again."
        ));
        assert_eq!(panel.name, "");
    }

    #[test]
    fn the_token_list_shows_the_times_and_revoke() {
        let base = serve(vec![
            Route::new(&format!("DELETE /api/v1/access-tokens/{CI}"), "").status(204),
        ]);
        let mut panel = loaded(&base);
        let time = panel.time(Timestamp::UNIX_EPOCH);

        assert!(shows(
            &panel,
            Page::Tokens,
            &format!("Made {time} · no end date · last used never")
        ));
        let revoked = run_task(panel.update(Message::Revoke(CI)));
        assert!(
            matches!(revoked.as_slice(), [Message::Revoked(Ok(()))]),
            "{revoked:?}"
        );

        let _ = panel.update(Message::Loaded(Ok(AccountData {
            tokens: Vec::new(),
            ..data()
        })));
        assert!(shows(&panel, Page::Tokens, "You have no access tokens."));
    }

    fn typed(panel: &mut AccountPanel, current: &str, password: &str, repeat: &str) {
        let _ = panel.update(Message::Current(current.to_owned()));
        let _ = panel.update(Message::Password(password.to_owned()));
        let _ = panel.update(Message::Repeat(repeat.to_owned()));
    }

    #[test]
    fn a_new_password_needs_twelve_characters_typed_two_times() {
        let mut panel = loaded("http://127.0.0.1:9");

        typed(&mut panel, "old password", "short", "short");
        assert!(run_task(panel.update(Message::Change)).is_empty());
        typed(
            &mut panel,
            "old password",
            "a new staple horse",
            "a new stapel horse",
        );
        assert!(shows(
            &panel,
            Page::Password,
            "The two new passwords are not the same."
        ));
        assert!(run_task(panel.update(Message::Change)).is_empty());
        typed(&mut panel, "", "a new staple horse", "a new staple horse");
        assert!(run_task(panel.update(Message::Change)).is_empty());
    }

    #[test]
    fn a_password_change_clears_the_fields_and_tells_what_happened() {
        let base = serve(vec![Route::new("POST /api/v1/me/password", "").status(204)]);
        let mut panel = loaded(&base);
        typed(
            &mut panel,
            "correct horse battery",
            "a new staple horse",
            "a new staple horse",
        );

        let changed = run_task(panel.update(Message::Change));
        assert!(
            matches!(changed.as_slice(), [Message::Changed(Ok(()))]),
            "{changed:?}"
        );
        let _ = panel.update(Message::Changed(Ok(())));

        assert_eq!(
            (
                panel.current.as_str(),
                panel.password.as_str(),
                panel.repeat.as_str()
            ),
            ("", "", "")
        );
        assert!(shows(
            &panel,
            Page::Password,
            "Your password changed. Your other devices are signed out and your access tokens are revoked."
        ));
    }

    #[test]
    fn a_wrong_current_password_shows_a_clear_problem() {
        let refusal = presswork_api::ApiError {
            code: "wrong_credentials".to_owned(),
            message: "The email address or the password is not correct.".to_owned(),
        };
        let base = serve(vec![
            Route::json("POST /api/v1/me/password", &json(&refusal)).status(401),
        ]);
        let mut panel = loaded(&base);
        typed(
            &mut panel,
            "a wrong password",
            "a new staple horse",
            "a new staple horse",
        );

        let result = run_task(panel.update(Message::Change));
        assert!(
            matches!(result.as_slice(), [Message::WrongPassword]),
            "{result:?}"
        );
        let _ = panel.update(Message::WrongPassword);

        assert_eq!(panel.password, "a new staple horse");
        assert!(shows(
            &panel,
            Page::Password,
            "The current password is not correct."
        ));
    }

    #[test]
    fn the_expiry_choice_sets_the_end_of_a_new_token() {
        let now: Timestamp = "2026-12-03T00:00:00Z".parse().unwrap();

        assert_eq!(
            Expiry::default().end(now),
            Some("2027-03-03T00:00:00Z".parse().unwrap())
        );
        assert_eq!(
            Expiry::Month.end(now),
            Some("2027-01-02T00:00:00Z".parse().unwrap())
        );
        assert_eq!(
            Expiry::Year.end(now),
            Some("2027-12-03T00:00:00Z".parse().unwrap())
        );
        assert_eq!(Expiry::Never.end(now), None);
    }
}
