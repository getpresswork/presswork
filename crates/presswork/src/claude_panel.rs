//! The page of an administrator for Claude: the money of a month, and the persons who can use it.

use iced::alignment::Vertical;
use iced::widget::{button, column, row, space};
use iced::{Element, Fill, Task};
use presswork_api::{ClaudeAccess, ClaudeAccount, ClaudePerson, ClaudeState, MAX_MONTHLY_LIMIT};
use presswork_i18n::numbers;
use presswork_ui::avatar::avatar;
use presswork_ui::control::WithKeys as _;
use presswork_ui::page::{Section, table};
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{checkbox, small_button, text, text_input};
use presswork_ui::{font_size, space as gap};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::lift_dialog::cents;
use crate::server_dialog::{Connection, Problem, problem, problem_text};

const LABEL_WIDTH: f32 = 200.0;
const AMOUNT_WIDTH: f32 = 96.0;
const BILLIONTHS_PER_CENT: i64 = 10_000_000;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 10] = [
    "admin-section-claude",
    "claude-no-key",
    "claude-off",
    "claude-old-server",
    "claude-limit",
    "claude-limit-hint",
    "claude-save",
    "claude-spent",
    "claude-people",
    "claude-used",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Uuid, Result<ClaudeState, Problem>),
    Limit(String),
    SaveLimit,
    Permit(Uuid, bool),
    Changed(Uuid, Result<ClaudeAccount, Problem>),
}

#[derive(Debug)]
pub(crate) struct ClaudePanel {
    connection: Connection,
    organization: Uuid,
    has_key: bool,
    account: Option<ClaudeAccount>,
    /// The amount in the field, if the person changed it.
    limit: Option<String>,
    problem: Option<Problem>,
}

impl ClaudePanel {
    pub(crate) fn open(connection: Connection, organization: Uuid) -> (Self, Task<Message>) {
        let panel = Self {
            connection,
            organization,
            has_key: true,
            account: None,
            limit: None,
            problem: None,
        };
        let task = panel.load();
        (panel, task)
    }

    pub(crate) fn load(&self) -> Task<Message> {
        let Connection { api, token, .. } = self.connection.clone();
        let organization = self.organization;
        Task::perform(
            async move {
                let state = api.claude(&token, organization, None).await;
                state.map_err(problem)
            },
            move |state| Message::Loaded(organization, state),
        )
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(organization, _) | Message::Changed(organization, _)
                if organization != self.organization => {}
            Message::Loaded(_, Ok(state)) => {
                self.has_key = state.access != ClaudeAccess::NoKey;
                self.account = state.account;
                self.problem = None;
            }
            Message::Changed(_, Ok(account)) => {
                self.account = Some(account);
                self.problem = None;
            }
            Message::Loaded(_, Err(problem)) | Message::Changed(_, Err(problem)) => {
                self.problem = Some(problem);
            }
            Message::Limit(limit) => self.limit = Some(limit),
            Message::SaveLimit => return self.save_limit(),
            Message::Permit(person, permitted) => return self.permit(person, permitted),
        }
        Task::none()
    }

    fn save_limit(&mut self) -> Task<Message> {
        let Some(limit) = self.limit.as_deref().and_then(amount) else {
            return Task::none();
        };
        self.limit = None;
        if let Some(account) = &mut self.account {
            account.monthly_limit = limit;
        }
        let Connection { api, token, .. } = self.connection.clone();
        let organization = self.organization;
        Task::perform(
            async move {
                let changed = api.set_claude_limit(&token, organization, limit).await;
                changed.map_err(problem)
            },
            move |changed| Message::Changed(organization, changed),
        )
    }

    fn permit(&mut self, person: Uuid, permitted: bool) -> Task<Message> {
        let people = self
            .account
            .iter_mut()
            .flat_map(|account| &mut account.people);
        for shown in people.filter(|shown| shown.user_id == person) {
            shown.permitted = permitted;
        }
        let Connection { api, token, .. } = self.connection.clone();
        let organization = self.organization;
        Task::perform(
            async move {
                let changed = api.permit_claude(&token, organization, person, permitted);
                changed.await.map_err(problem)
            },
            move |changed| Message::Changed(organization, changed),
        )
    }

    pub(crate) fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let trouble = self.problem.as_ref().map(|problem| {
            let words = match problem {
                Problem::Status(404) => localizer.text("claude-old-server"),
                problem => problem_text(problem, localizer),
            };
            small(words, Tone::Danger)
        });
        let Some(account) = &self.account else {
            return trouble.unwrap_or_else(|| skeleton(4).view());
        };
        let mut content = column![].push(trouble);
        if !self.has_key {
            content = content.push(small(localizer.text("claude-no-key"), Tone::Warning));
        } else if account.monthly_limit == 0 {
            content = content.push(small(localizer.text("claude-off"), Tone::Warning));
        }
        content
            .push(self.money(account, localizer))
            .push(
                Section::new(localizer.text("claude-people")).push(table(
                    account
                        .people
                        .iter()
                        .map(|person| row_of(person, localizer)),
                )),
            )
            .spacing(gap::XL)
            .into()
    }

    fn money(&self, account: &ClaudeAccount, localizer: &Localizer) -> Element<'_, Message> {
        let label = |id: &str| {
            text(localizer.text(id))
                .style(style::muted)
                .width(LABEL_WIDTH)
        };
        let dollars = |cents: u64| numbers::money(localizer, cents, "USD");
        let saved = numbers::decimal(
            localizer,
            &format!(
                "{}.{:02}",
                account.monthly_limit / 100,
                account.monthly_limit % 100
            ),
        );
        let shown = self.limit.clone().unwrap_or(saved);
        let is_correct = amount(&shown).is_some();
        let can_save = is_correct && self.limit.is_some();
        // The rest of a cent counts as a full one, so that a small cost does not look like none.
        let spent = u64::try_from(account.spent)
            .unwrap_or_default()
            .div_ceil(BILLIONTHS_PER_CENT.unsigned_abs());
        column![
            row![label("claude-spent"), text(dollars(spent))],
            row![
                label("claude-limit"),
                text_input("", &shown)
                    .on_input(Message::Limit)
                    .on_submit(Message::SaveLimit)
                    .width(AMOUNT_WIDTH)
                    .padding([gap::XS, gap::S])
                    .style(style::field_or_error(is_correct)),
                space().width(gap::S),
                small_button(localizer.text("claude-save"), style::secondary)
                    .on_press_maybe(can_save.then_some(Message::SaveLimit))
                    .with_keys(),
            ]
            .align_y(Vertical::Center),
            small(localizer.text("claude-limit-hint"), Tone::Neutral),
        ]
        .spacing(gap::S)
        .into()
    }
}

/// An administrator can always use Claude, so that box does not change.
fn row_of<'a>(person: &ClaudePerson, localizer: &Localizer) -> Element<'a, Message> {
    let id = person.user_id;
    let mut args = FluentArgs::new();
    args.set("tables", person.tables);
    args.set("cents", cents(localizer, person.spent));
    let used = (person.tables > 0).then(|| {
        text(localizer.format("claude-used", &args))
            .size(font_size::SMALL)
            .style(style::muted)
    });
    let name = row![
        avatar(&person.name, Some(id.as_u128())),
        text(person.name.clone()).width(Fill)
    ]
    .push(used)
    .spacing(gap::S)
    .align_y(Vertical::Center);
    row![
        checkbox(person.permitted).on_toggle_maybe(
            (!person.administrator).then_some(move |permitted| Message::Permit(id, permitted))
        ),
        button(name)
            .width(Fill)
            .padding(0)
            .style(style::still_item(false))
            .on_press_maybe(
                (!person.administrator).then_some(Message::Permit(id, !person.permitted))
            ),
    ]
    .spacing(gap::S)
    .align_y(Vertical::Center)
    .into()
}

fn small<'a>(words: String, tone: Tone) -> Element<'a, Message> {
    text(words)
        .size(font_size::SMALL)
        .style(style::tone(tone))
        .into()
}

/// Reads an amount in dollars, and gives it in cents.
fn amount(typed: &str) -> Option<u32> {
    let typed = typed.trim().trim_start_matches('$').replace(',', ".");
    let (dollars, cents) = typed.split_once('.').unwrap_or((&typed, ""));
    let is_number = |digits: &str| digits.bytes().all(|byte| byte.is_ascii_digit());
    if dollars.is_empty() || cents.len() > 2 || !is_number(dollars) || !is_number(cents) {
        return None;
    }
    let dollars: u32 = dollars.parse().ok()?;
    let cents: u32 = format!("{cents:0<2}").parse().ok()?;
    let amount = dollars.checked_mul(100)?.checked_add(cents)?;
    (amount <= MAX_MONTHLY_LIMIT).then_some(amount)
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_client::Api;

    use super::*;

    const ANN: Uuid = Uuid::from_u128(1);
    const BEN: Uuid = Uuid::from_u128(2);
    const PRESS: Uuid = Uuid::from_u128(9);

    fn account() -> ClaudeAccount {
        let person = |user_id, name: &str, administrator, tables, spent| ClaudePerson {
            user_id,
            name: name.to_owned(),
            administrator,
            permitted: administrator,
            tables,
            spent,
        };
        ClaudeAccount {
            monthly_limit: 500,
            spent: 41_000_000,
            people: vec![
                person(ANN, "Ann Hale", true, 12, 41_000_000),
                person(BEN, "Ben Cole", false, 0, 0),
            ],
        }
    }

    fn panel() -> ClaudePanel {
        let connection = Connection {
            api: Api::new("http://127.0.0.1:1").unwrap(),
            token: String::new(),
            user_name: String::new(),
        };
        let (mut panel, _) = ClaudePanel::open(connection, PRESS);
        let _ = panel.update(Message::Loaded(
            PRESS,
            Ok(ClaudeState {
                access: ClaudeAccess::Ready,
                account: Some(account()),
            }),
        ));
        panel
    }

    fn shows(panel: &ClaudePanel, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(panel.view(&localizer)).find(words).is_ok()
    }

    #[test]
    fn each_text_of_the_page_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn an_administrator_sees_the_money_and_who_used_it() {
        let panel = panel();

        assert!(shows(&panel, "$0.05"));
        assert!(shows(&panel, "Ann Hale"));
        assert!(shows(&panel, "12 tables, 4.10 cents"));
        assert!(shows(&panel, "Ben Cole"));
    }

    #[test]
    fn a_click_permits_claude_to_a_member() {
        let mut panel = panel();
        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(&localizer));
        ui.click("Ben Cole").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();

        assert!(matches!(messages[..], [Message::Permit(BEN, true)]));
        let _ = panel.update(messages[0].clone());
        assert!(panel.account.unwrap().people[1].permitted);
    }

    #[test]
    fn an_administrator_always_has_claude() {
        let panel = panel();
        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(&localizer));
        ui.click("Ann Hale").unwrap();

        assert_eq!(ui.into_messages().count(), 0);
    }

    #[test]
    fn an_amount_is_in_dollars_with_the_mark_of_each_language() {
        assert_eq!(amount("5"), Some(500));
        assert_eq!(amount("$12.5"), Some(1_250));
        assert_eq!(amount(" 0,07 "), Some(7));
        assert_eq!(amount("10000"), Some(MAX_MONTHLY_LIMIT));
        for wrong in ["", "10000.01", "5.001", "five", "-1", "1.2.3"] {
            assert_eq!(amount(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_new_limit_goes_to_the_server_only_if_it_is_an_amount() {
        let mut panel = panel();

        let _ = panel.update(Message::Limit("much".to_owned()));
        let _ = panel.update(Message::SaveLimit);
        assert_eq!(panel.account.as_ref().unwrap().monthly_limit, 500);

        let _ = panel.update(Message::Limit("20".to_owned()));
        let _ = panel.update(Message::SaveLimit);
        assert_eq!(panel.account.as_ref().unwrap().monthly_limit, 2_000);
        assert_eq!(panel.limit, None);
    }

    #[test]
    fn a_server_without_a_key_and_an_old_server_have_their_own_text() {
        let mut panel = panel();
        let _ = panel.update(Message::Loaded(
            PRESS,
            Ok(ClaudeState {
                access: ClaudeAccess::NoKey,
                account: Some(account()),
            }),
        ));
        assert!(shows(&panel, &Localizer::english().text("claude-no-key")));

        panel.account = None;
        let _ = panel.update(Message::Loaded(PRESS, Err(Problem::Status(404))));
        assert!(shows(
            &panel,
            &Localizer::english().text("claude-old-server")
        ));
    }

    #[test]
    fn the_answer_for_a_different_organization_does_not_show() {
        let mut panel = panel();

        let _ = panel.update(Message::Changed(Uuid::nil(), Err(Problem::Unreachable)));

        assert_eq!(panel.problem, None);
    }
}
