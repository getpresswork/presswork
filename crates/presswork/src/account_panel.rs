use iced::alignment::Vertical;
use iced::widget::{column, image, row};
use iced::{Element, Fill, Task};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use presswork_api::{AccessToken, CreatedAccessToken, MeChange, Session, SummaryEmail};
use presswork_api::{RecoveryCodes, TwoFactorSetup};
use presswork_client::ClientError;
use presswork_i18n::dates;
use presswork_ui::confirm::confirms;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::small_button;
use presswork_ui::widget::{pick_list, text, text_input};
use presswork_ui::{font, font_size, space as gap};
use uuid::Uuid;

use crate::admin_panel::Choice;
use crate::confirm::{self, Asked};
use crate::i18n::{FluentArgs, Localizer};
use crate::server_dialog::{self, Connection, Problem};

const MIN_PASSWORD_CHARACTERS: usize = 12;
const QR_SCALE: usize = 4;
const QR_QUIET: usize = 4;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 54] = [
    "menu-account",
    "account-title",
    "admin-group-account",
    "admin-section-sessions",
    "admin-section-tokens",
    "account-sessions-note",
    "account-this-device",
    "account-session-line",
    "account-session-end",
    "account-sign-out",
    "account-tokens-note",
    "account-token-name",
    "account-token-make",
    "account-token-made",
    "account-token-line",
    "account-token-until",
    "account-token-no-end",
    "account-token-used",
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
    "admin-section-two-factor",
    "account-two-factor-note",
    "account-two-factor-set-up",
    "account-two-factor-scan",
    "account-two-factor-key",
    "account-two-factor-code",
    "account-two-factor-turn-on",
    "account-two-factor-cancel",
    "account-two-factor-on",
    "account-two-factor-off-note",
    "account-two-factor-turn-off",
    "account-recovery-note",
    "account-recovery-copy",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Page {
    Sessions,
    Tokens,
    Password,
    TwoFactor,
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
    pub(crate) two_factor: bool,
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
    KeepToken,
    Revoked(Result<(), Problem>),
    Current(String),
    Password(String),
    Repeat(String),
    Change,
    Changed(Result<(), Problem>),
    WrongPassword,
    Summary(SummaryEmail),
    SummaryChanged(Result<Option<SummaryEmail>, Problem>),
    StartTwoFactor,
    TwoFactorStarted(Result<TwoFactorSetup, Problem>),
    TwoFactorCode(String),
    TurnOnTwoFactor,
    TurnedOn(Result<RecoveryCodes, Problem>),
    TurnOffTwoFactor,
    TurnedOff(Result<(), Problem>),
    CancelTwoFactor,
    CopyRecoveryCodes,
    SignOut,
}

#[derive(Debug)]
struct PendingSetup {
    setup: TwoFactorSetup,
    qr: Option<image::Handle>,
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
    setup: Option<PendingSetup>,
    two_factor_code: String,
    two_factor_busy: bool,
    recovery_codes: Option<RecoveryCodes>,
    problem: Option<Problem>,
    asked: Asked,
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
            setup: None,
            two_factor_code: String::new(),
            two_factor_busy: false,
            recovery_codes: None,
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
                let sessions = api.sessions(&token).await;
                let tokens = api.access_tokens(&token).await;
                let me = api.me(&token).await.map_err(server_dialog::problem)?;
                Ok(AccountData {
                    sessions: sessions.map_err(server_dialog::problem)?,
                    tokens: tokens.map_err(server_dialog::problem)?,
                    summary_email: me.summary_email,
                    two_factor: me.two_factor,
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
            Message::KeepToken => self.asked.cancel(),
            Message::Revoke(id) => {
                if !self.asked.confirms(id) {
                    return Task::none();
                }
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
            message @ (Message::StartTwoFactor
            | Message::TwoFactorStarted(_)
            | Message::TwoFactorCode(_)
            | Message::TurnOnTwoFactor
            | Message::TurnedOn(_)
            | Message::TurnOffTwoFactor
            | Message::TurnedOff(_)
            | Message::CancelTwoFactor
            | Message::CopyRecoveryCodes) => return self.update_two_factor(message),
            Message::Changed(Err(problem)) => {
                self.password_state = None;
                self.problem = Some(problem);
            }
            Message::Loaded(Err(problem))
            | Message::SummaryChanged(Err(problem))
            | Message::Ended(Err(problem))
            | Message::Made(Err(problem))
            | Message::Revoked(Err(problem)) => self.problem = Some(problem),
            Message::SignOut => {}
        }
        Task::none()
    }

    fn update_two_factor(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::StartTwoFactor => {
                let (api, token) = self.context();
                return Task::perform(
                    async move {
                        api.start_two_factor(&token)
                            .await
                            .map_err(server_dialog::problem)
                    },
                    Message::TwoFactorStarted,
                );
            }
            Message::TwoFactorStarted(Ok(setup)) => {
                let qr = qr_image(&setup.uri);
                self.setup = Some(PendingSetup { setup, qr });
                self.two_factor_code.clear();
                self.recovery_codes = None;
            }
            Message::TwoFactorCode(code) => self.two_factor_code = code,
            Message::TurnOnTwoFactor | Message::TurnOffTwoFactor => {
                let code = self.two_factor_code.trim().to_owned();
                if code.is_empty() || self.two_factor_busy {
                    return Task::none();
                }
                self.two_factor_busy = true;
                let (api, token) = self.context();
                if matches!(message, Message::TurnOnTwoFactor) {
                    return Task::perform(
                        async move {
                            api.turn_on_two_factor(&token, &code)
                                .await
                                .map_err(server_dialog::problem)
                        },
                        Message::TurnedOn,
                    );
                }
                return Task::perform(
                    async move {
                        api.turn_off_two_factor(&token, &code)
                            .await
                            .map_err(server_dialog::problem)
                    },
                    Message::TurnedOff,
                );
            }
            Message::TurnedOn(Ok(codes)) => {
                self.recovery_codes = Some(codes);
                self.cancel_two_factor();
                return self.load();
            }
            Message::TurnedOff(Ok(())) => {
                self.recovery_codes = None;
                self.cancel_two_factor();
                return self.load();
            }
            Message::CancelTwoFactor => self.cancel_two_factor(),
            Message::CopyRecoveryCodes => {
                if let Some(recovery) = &self.recovery_codes {
                    return iced::clipboard::write(recovery.codes.join("\n"));
                }
            }
            Message::TwoFactorStarted(Err(problem))
            | Message::TurnedOn(Err(problem))
            | Message::TurnedOff(Err(problem)) => {
                self.two_factor_busy = false;
                self.problem = Some(problem);
            }
            _ => {}
        }
        Task::none()
    }

    fn cancel_two_factor(&mut self) {
        self.setup = None;
        self.two_factor_code.clear();
        self.two_factor_busy = false;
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

    fn time(&self, at: Timestamp, localizer: &Localizer) -> String {
        dates::day_and_time(localizer, at, Timestamp::now(), &self.zone)
    }

    pub(crate) fn view<'a>(&'a self, page: Page, localizer: &Localizer) -> Element<'a, Message> {
        let Some(data) = &self.data else {
            let mut waiting = column![match &self.problem {
                Some(problem) => problem_text(problem, localizer),
                None => skeleton(3).lines(2).view(),
            }];
            if page == Page::Sessions {
                waiting = waiting.push(sign_out_button(localizer));
            }
            return waiting.spacing(gap::S).into();
        };
        let mut content = match page {
            Page::Sessions => self.sessions_view(&data.sessions, localizer),
            Page::Tokens => self.tokens_view(&data.tokens, localizer),
            Page::Password => self.password_view(localizer),
            Page::TwoFactor => self.two_factor_view(data.two_factor, localizer),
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
            args.set("created", self.time(session.created_at, localizer));
            args.set("used", self.time(session.last_used_at, localizer));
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
        list.push(sign_out_button(localizer))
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

    fn two_factor_view<'a>(
        &'a self,
        on: bool,
        localizer: &Localizer,
    ) -> iced::widget::Column<'a, Message> {
        let note = |id: &str| {
            text(localizer.text(id))
                .size(font_size::SMALL)
                .style(style::muted)
        };
        let code_field = text_input(
            &localizer.text("account-two-factor-code"),
            &self.two_factor_code,
        )
        .on_input(Message::TwoFactorCode)
        .padding([gap::XS + gap::XXS, gap::S])
        .style(style::field)
        .width(Fill);
        let ready = !self.two_factor_code.trim().is_empty() && !self.two_factor_busy;
        let mut page = column![note("account-two-factor-note")].spacing(gap::S);
        if let Some(recovery) = &self.recovery_codes {
            let mut codes = column![].spacing(gap::XXS);
            for code in &recovery.codes {
                codes = codes.push(text(code.clone()).font(font::MONO));
            }
            page = page.push(
                column![
                    text(localizer.text("account-recovery-note")).size(font_size::SMALL),
                    codes,
                    confirms(
                        small_button(localizer.text("account-recovery-copy"), style::secondary)
                            .on_press(Message::CopyRecoveryCodes)
                    ),
                ]
                .spacing(gap::S),
            );
        }
        if on {
            return page.push(
                column![
                    text(localizer.text("account-two-factor-on")).style(style::tone(Tone::Success)),
                    note("account-two-factor-off-note"),
                    row![
                        code_field.on_submit(Message::TurnOffTwoFactor),
                        small_button(
                            localizer.text("account-two-factor-turn-off"),
                            style::secondary
                        )
                        .on_press_maybe(ready.then_some(Message::TurnOffTwoFactor)),
                    ]
                    .spacing(gap::S)
                    .align_y(Vertical::Center),
                ]
                .spacing(gap::S),
            );
        }
        let Some(pending) = &self.setup else {
            return page.push(
                small_button(localizer.text("account-two-factor-set-up"), style::primary)
                    .on_press(Message::StartTwoFactor),
            );
        };
        let mut setup = column![note("account-two-factor-scan")].spacing(gap::S);
        if let Some(qr) = &pending.qr {
            setup = setup.push(image(qr.clone()).filter_method(image::FilterMethod::Nearest));
        }
        page.push(
            setup
                .push(
                    row![
                        text(localizer.text("account-two-factor-key")).size(font_size::SMALL),
                        text(grouped_key(&pending.setup.secret)).font(font::MONO),
                    ]
                    .spacing(gap::S)
                    .align_y(Vertical::Center),
                )
                .push(
                    row![
                        code_field.on_submit(Message::TurnOnTwoFactor),
                        small_button(localizer.text("account-two-factor-turn-on"), style::primary)
                            .on_press_maybe(ready.then_some(Message::TurnOnTwoFactor)),
                        small_button(
                            localizer.text("account-two-factor-cancel"),
                            style::secondary
                        )
                        .on_press(Message::CancelTwoFactor),
                    ]
                    .spacing(gap::S)
                    .align_y(Vertical::Center),
                ),
        )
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
                        confirms(
                            small_button(localizer.text("members-copy"), style::secondary)
                                .on_press(Message::Copy)
                        ),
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
            list = list.push(self.token_row(access_token, localizer));
        }
        list
    }

    fn token_row<'a>(
        &self,
        access_token: &'a AccessToken,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        args.set("created", self.time(access_token.created_at, localizer));
        args.set(
            "expires",
            access_token.expires_at.map_or_else(
                || localizer.text("account-token-no-end"),
                |end| {
                    let mut until = FluentArgs::new();
                    until.set("date", self.time(end, localizer));
                    localizer.format("account-token-until", &until)
                },
            ),
        );
        args.set(
            "used",
            access_token.last_used_at.map_or_else(
                || localizer.text("account-token-never"),
                |used| {
                    let mut phrase = FluentArgs::new();
                    phrase.set("date", self.time(used, localizer));
                    localizer.format("account-token-used", &phrase)
                },
            ),
        );
        let revoke: Element<'_, Message> = if self.asked.is(access_token.id) {
            confirm::question(
                localizer,
                localizer.text("account-token-revoke-confirm"),
                Message::Revoke(access_token.id),
                Message::KeepToken,
            )
        } else {
            small_button(localizer.text("account-token-revoke"), style::secondary)
                .on_press(Message::Revoke(access_token.id))
                .into()
        };
        row![
            column![
                text(&access_token.name).font(font::UI_SEMIBOLD),
                text(localizer.format("account-token-line", &args))
                    .size(font_size::SMALL)
                    .style(style::muted),
            ]
            .width(Fill),
            revoke,
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center)
        .into()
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

fn grouped_key(secret: &str) -> String {
    secret
        .as_bytes()
        .chunks(4)
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
        .collect::<Vec<_>>()
        .join(" ")
}

fn qr_pixels(content: &str) -> Option<(u32, Vec<u8>)> {
    let code = qrcode::QrCode::new(content.as_bytes()).ok()?;
    let modules = code.width();
    let side = (modules + 2 * QR_QUIET) * QR_SCALE;
    let mut pixels = vec![255; side * side * 4];
    for (index, color) in code.to_colors().into_iter().enumerate() {
        if color != qrcode::Color::Dark {
            continue;
        }
        let left = (index % modules + QR_QUIET) * QR_SCALE;
        let top = (index / modules + QR_QUIET) * QR_SCALE;
        for y in top..top + QR_SCALE {
            let start = (y * side + left) * 4;
            for pixel in pixels[start..start + QR_SCALE * 4].chunks_mut(4) {
                pixel[..3].fill(0);
            }
        }
    }
    Some((u32::try_from(side).ok()?, pixels))
}

fn qr_image(content: &str) -> Option<image::Handle> {
    let (side, pixels) = qr_pixels(content)?;
    Some(image::Handle::from_rgba(side, side, pixels))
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

fn sign_out_button<'a>(localizer: &Localizer) -> Element<'a, Message> {
    small_button(localizer.text("account-sign-out"), style::secondary)
        .on_press(Message::SignOut)
        .into()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_client::Api;

    use super::*;
    use crate::testing::{Route, run_task, serve, waits};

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
            two_factor: false,
        }
    }

    fn me(summary_email: Option<SummaryEmail>) -> presswork_api::Me {
        presswork_api::Me {
            id: Uuid::from_u128(10),
            name: "Ann".to_owned(),
            email: "ann@example.com".to_owned(),
            server_admin: false,
            summary_email,
            two_factor: false,
        }
    }

    fn clicks(panel: &AccountPanel, page: Page, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(page, &localizer));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    fn reload_routes() -> Vec<Route> {
        let data = data();
        vec![
            Route::json("GET /api/v1/sessions", &json(&data.sessions)),
            Route::json("GET /api/v1/access-tokens", &json(&data.tokens)),
            Route::json("GET /api/v1/me", &json(me(Some(SummaryEmail::Daily)))),
        ]
    }

    #[test]
    fn two_factor_setup_shows_the_key_and_turns_on_with_a_code() {
        let setup = TwoFactorSetup {
            secret: "GEZDGNBVGY3TQOJQ".to_owned(),
            uri: "otpauth://totp/Presswork:ann%40example.com?secret=GEZDGNBVGY3TQOJQ".to_owned(),
        };
        let codes = RecoveryCodes {
            codes: vec!["abcde-fghij".to_owned(), "klmno-pqrst".to_owned()],
        };
        let mut routes = reload_routes();
        routes.push(Route::json(
            "POST /api/v1/me/two-factor/setup",
            &json(&setup),
        ));
        routes.push(Route::json("POST /api/v1/me/two-factor", &json(&codes)));
        let base = serve(routes);
        let mut panel = loaded(&base);
        assert!(matches!(
            clicks(&panel, Page::TwoFactor, "Set up two-factor sign-in").as_slice(),
            [Message::StartTwoFactor]
        ));

        let started = run_task(panel.update(Message::StartTwoFactor));
        assert!(
            matches!(started.as_slice(), [Message::TwoFactorStarted(Ok(found))] if *found == setup),
            "{started:?}"
        );
        let _ = panel.update(Message::TwoFactorStarted(Ok(setup)));
        assert!(shows(&panel, Page::TwoFactor, "GEZD GNBV GY3T QOJQ"));
        assert!(panel.setup.as_ref().unwrap().qr.is_some());
        assert!(clicks(&panel, Page::TwoFactor, "Turn on").is_empty());
        let _ = panel.update(Message::TwoFactorCode("123456".to_owned()));
        let turned_on = run_task(panel.update(Message::TurnOnTwoFactor));
        assert!(
            matches!(turned_on.as_slice(), [Message::TurnedOn(Ok(found))] if *found == codes),
            "{turned_on:?}"
        );
        let reload = run_task(panel.update(Message::TurnedOn(Ok(codes))));

        assert!(matches!(reload.as_slice(), [Message::Loaded(Ok(_))]));
        assert!(panel.setup.is_none());
        assert!(shows(&panel, Page::TwoFactor, "abcde-fghij"));
        assert!(shows(
            &panel,
            Page::TwoFactor,
            "Save these recovery codes in a safe place now. If you do not have your phone, you can sign in with a recovery code. Each code works one time. The server does not show these codes again."
        ));
    }

    #[test]
    fn two_factor_off_needs_a_code() {
        let mut routes = reload_routes();
        routes.push(Route::new("POST /api/v1/me/two-factor/off", "").status(204));
        let base = serve(routes);
        let mut panel = loaded(&base);
        let _ = panel.update(Message::Loaded(Ok(AccountData {
            two_factor: true,
            ..data()
        })));
        assert!(shows(&panel, Page::TwoFactor, "Two-factor sign-in is on."));
        assert!(clicks(&panel, Page::TwoFactor, "Turn off").is_empty());

        let _ = panel.update(Message::TwoFactorCode("abcde-fghij".to_owned()));
        let turned_off = run_task(panel.update(Message::TurnOffTwoFactor));

        assert!(
            matches!(turned_off.as_slice(), [Message::TurnedOff(Ok(()))]),
            "{turned_off:?}"
        );
        let _ = panel.update(Message::TurnedOff(Ok(())));
        assert_eq!(panel.two_factor_code, "");
    }

    #[test]
    fn the_qr_code_has_a_white_border_and_a_dark_finder_pattern() {
        let (side, pixels) = qr_pixels("otpauth://totp/Presswork:ann").unwrap();
        let side = side as usize;
        let pixel = |x: usize, y: usize| &pixels[(y * side + x) * 4..(y * side + x) * 4 + 4];
        let border = QR_QUIET * QR_SCALE;

        assert_eq!(pixels.len(), side * side * 4);
        assert_eq!(pixel(0, 0), [255, 255, 255, 255]);
        assert_eq!(pixel(border, border), [0, 0, 0, 255]);
        assert_eq!(pixel(side - 1, side - 1), [255, 255, 255, 255]);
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
        assert!(waits(panel.view(Page::Sessions, &Localizer::english())));

        let messages = run_task(task);

        assert!(
            matches!(messages.as_slice(), [Message::Loaded(Ok(found))] if *found == data),
            "{messages:?}"
        );
    }

    #[test]
    fn this_device_can_sign_out_also_before_the_account_loads() {
        let base = serve(Vec::new());
        let (panel, _) = AccountPanel::open(connection(&base));

        for panel in [panel, loaded(&base)] {
            let localizer = Localizer::english();
            let mut ui = simulator(panel.view(Page::Sessions, &localizer));
            ui.click("Sign out on this device").unwrap();

            let clicked: Vec<Message> = ui.into_messages().collect();
            assert!(
                matches!(clicked.as_slice(), [Message::SignOut]),
                "{clicked:?}"
            );
        }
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
        let time = panel.time(Timestamp::UNIX_EPOCH, &Localizer::english());

        assert!(shows(
            &panel,
            Page::Tokens,
            &format!("Made {time} · no end date · not used yet")
        ));
        assert_eq!(run_task(panel.update(Message::Revoke(CI))).len(), 0);
        assert!(shows(&panel, Page::Tokens, "Revoke the token"));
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
