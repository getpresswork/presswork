use iced::alignment::Vertical;
use iced::widget::text_editor::{self, Content};
use iced::widget::{column, row};
use iced::{Element, Fill, Task};
use jiff::tz::TimeZone;
use presswork_api::HouseStyleText;
use presswork_i18n::dates;
use presswork_language::{HouseStyle, StyleError};
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::small_button;
use presswork_ui::widget::text;
use presswork_ui::{font, font_size, space as gap};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::proofreading;
use crate::right_click;
use crate::server_dialog::{self, Connection, Problem};

const FIELD_HEIGHT: f32 = 360.0;
const EXAMPLE: &str = "[[rule]]\ntext = \"organise\"\nreplacement = \"organize\"";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 9] = [
    "admin-section-house-style",
    "house-style-note",
    "house-style-changed",
    "house-style-save",
    "house-style-error-file",
    "house-style-error-missing",
    "house-style-error-both",
    "house-style-error-empty",
    "house-style-error-pattern",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Uuid, Result<HouseStyleText, Problem>),
    Edit(text_editor::Action),
    Save,
    Saved(Uuid, Result<HouseStyleText, Problem>),
}

#[derive(Debug)]
pub(crate) struct HouseStylePanel {
    connection: Connection,
    organization: Uuid,
    content: Content,
    saved: Option<HouseStyleText>,
    error: Option<StyleError>,
    problem: Option<Problem>,
    saving: bool,
    zone: TimeZone,
}

impl HouseStylePanel {
    pub(crate) fn open(connection: Connection, organization: Uuid) -> (Self, Task<Message>) {
        let task = load(&connection, organization, Message::Loaded);
        let panel = Self {
            connection,
            organization,
            content: Content::new(),
            saved: None,
            error: None,
            problem: None,
            saving: false,
            zone: TimeZone::system(),
        };
        (panel, task)
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(organization, result) if organization == self.organization => {
                match result {
                    Ok(style) => {
                        self.content = Content::with_text(&style.text);
                        self.error = HouseStyle::parse(&style.text).err();
                        self.saved = Some(style);
                    }
                    Err(problem) => self.problem = Some(problem),
                }
            }
            Message::Edit(action) => {
                let changes = action.is_edit();
                self.content.perform(action);
                if changes {
                    self.error = HouseStyle::parse(&self.text()).err();
                    self.problem = None;
                }
            }
            Message::Save => return self.save(),
            Message::Saved(organization, result) if organization == self.organization => {
                self.saving = false;
                match result {
                    Ok(style) => self.saved = Some(style),
                    Err(problem) => self.problem = Some(problem),
                }
            }
            Message::Loaded(..) | Message::Saved(..) => {}
        }
        Task::none()
    }

    fn text(&self) -> String {
        let text = self.content.text();
        let text = text.trim_end();
        if text.is_empty() {
            String::new()
        } else {
            format!("{text}\n")
        }
    }

    fn can_save(&self) -> bool {
        self.error.is_none()
            && !self.saving
            && self
                .saved
                .as_ref()
                .is_some_and(|saved| saved.text.trim_end() != self.text().trim_end())
    }

    fn save(&mut self) -> Task<Message> {
        if !self.can_save() {
            return Task::none();
        }
        self.saving = true;
        self.problem = None;
        let Connection { api, token, .. } = self.connection.clone();
        let organization = self.organization;
        let text = self.text();
        Task::perform(
            async move {
                api.set_house_style(&token, organization, &text)
                    .await
                    .map_err(server_dialog::problem)
            },
            move |result| Message::Saved(organization, result),
        )
    }

    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let mut content = column![
            text(localizer.text("house-style-note"))
                .size(font_size::SMALL)
                .style(style::muted),
        ]
        .spacing(gap::M);
        if let Some(saved) = &self.saved {
            content =
                content
                    .push(right_click::text_area(
                        iced::widget::text_editor(&self.content)
                            .placeholder(EXAMPLE)
                            .on_action(Message::Edit)
                            .font(font::MONO)
                            .height(FIELD_HEIGHT)
                            .padding(gap::S)
                            .style(style::area_or_error(self.error.is_none())),
                        &self.content,
                    ))
                    .push(self.error.as_ref().map(|error| {
                        danger(proofreading::shared_style_error_text(localizer, error))
                    }))
                    .push(
                        row![
                            text(self.changed(saved, localizer))
                                .size(font_size::SMALL)
                                .style(style::muted)
                                .width(Fill),
                            small_button(localizer.text("house-style-save"), style::primary)
                                .on_press_maybe(self.can_save().then_some(Message::Save)),
                        ]
                        .spacing(gap::M)
                        .align_y(Vertical::Center),
                    );
        } else if self.problem.is_none() {
            content = content.push(skeleton(6).view());
        }
        content
            .push(
                self.problem
                    .as_ref()
                    .map(|problem| danger(server_dialog::problem_text(problem, localizer))),
            )
            .into()
    }

    fn changed(&self, saved: &HouseStyleText, localizer: &Localizer) -> String {
        let (Some(updated), Some(name)) = (saved.updated_at, &saved.updated_by_name) else {
            return String::new();
        };
        let mut args = FluentArgs::new();
        args.set("name", name.clone());
        args.set(
            "time",
            dates::day_and_time(localizer, updated, jiff::Timestamp::now(), &self.zone),
        );
        localizer.format("house-style-changed", &args)
    }
}

pub(crate) fn load<T: Send + 'static>(
    connection: &Connection,
    organization: Uuid,
    message: impl Fn(Uuid, Result<HouseStyleText, Problem>) -> T + Send + 'static,
) -> Task<T> {
    let Connection { api, token, .. } = connection.clone();
    Task::perform(
        async move {
            api.house_style(&token, organization)
                .await
                .map_err(server_dialog::problem)
        },
        move |result| message(organization, result),
    )
}

fn danger<'a>(words: String) -> Element<'a, Message> {
    text(words)
        .size(font_size::SMALL)
        .style(style::tone(Tone::Danger))
        .into()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use iced_test::simulator;
    use presswork_client::Api;

    use super::*;
    use crate::testing::{Route, run_task, serve, waits};

    const PRESS: Uuid = Uuid::from_u128(1);
    const GUILD: Uuid = Uuid::from_u128(2);
    const RULE: &str = "[[rule]]\ntext = \"colour\"\nreplacement = \"color\"\n";

    fn style(text: &str) -> HouseStyleText {
        HouseStyleText {
            text: text.to_owned(),
            updated_at: Some("2026-12-21T14:03:00Z".parse().unwrap()),
            updated_by_name: Some("Ann".to_owned()),
        }
    }

    fn opened(server: &str) -> (HouseStylePanel, Task<Message>) {
        let connection = Connection {
            api: Api::new(server).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        };
        let (mut panel, task) = HouseStylePanel::open(connection, PRESS);
        panel.zone = TimeZone::UTC;
        (panel, task)
    }

    fn loaded(text: &str) -> HouseStylePanel {
        let (mut panel, _) = opened("http://127.0.0.1:1");
        let _ = panel.update(Message::Loaded(PRESS, Ok(style(text))));
        panel
    }

    fn write(panel: &mut HouseStylePanel, text: &str) {
        let _ = panel.update(Message::Edit(text_editor::Action::SelectAll));
        let _ = panel.update(Message::Edit(text_editor::Action::Edit(
            text_editor::Edit::Paste(Arc::new(text.to_owned())),
        )));
    }

    fn shows(panel: &HouseStylePanel, words: &str) -> bool {
        simulator(panel.view(&Localizer::english()))
            .find(words)
            .is_ok()
    }

    #[test]
    fn each_text_of_the_panel_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_rules_come_from_the_server_and_go_back_after_a_change() {
        let route = format!("/api/v1/organizations/{PRESS}/house-style");
        let base = serve(vec![
            Route::json(
                &format!("GET {route}"),
                &serde_json::to_value(style("")).unwrap(),
            ),
            Route::json(
                &format!("PUT {route}"),
                &serde_json::to_value(style(RULE)).unwrap(),
            ),
        ]);
        let (mut panel, task) = opened(&base);
        assert!(waits(panel.view(&Localizer::english())));
        for message in run_task(task) {
            let _ = panel.update(message);
        }
        assert!(!panel.can_save());

        write(&mut panel, RULE);
        assert!(panel.can_save());
        let save = panel.update(Message::Save);
        assert!(!panel.can_save());
        for message in run_task(save) {
            let _ = panel.update(message);
        }

        assert_eq!(panel.saved, Some(style(RULE)));
        assert!(!panel.can_save());
        let changed = "2026-12-21T14:03:00Z".parse().unwrap();
        let time = dates::day_and_time(
            &Localizer::english(),
            changed,
            jiff::Timestamp::now(),
            &TimeZone::UTC,
        );
        assert!(shows(&panel, &format!("Ann changed it on {time}.")));
    }

    #[test]
    fn a_rule_that_is_not_valid_shows_its_problem_and_stays_here() {
        let mut panel = loaded(RULE);

        write(&mut panel, "[[rule]]\npattern = \"(\"\n");

        assert!(!panel.can_save());
        assert!(shows(
            &panel,
            "The pattern of rule 1 is not valid: unclosed group."
        ));

        write(&mut panel, "[[rule]]\ntext = \"grey\"\n");
        assert!(panel.can_save());
    }

    #[test]
    fn the_rules_of_another_organization_do_not_replace_the_text() {
        let mut panel = loaded(RULE);

        let _ = panel.update(Message::Loaded(GUILD, Ok(style("# Guild\n"))));
        let _ = panel.update(Message::Saved(GUILD, Ok(style("# Guild\n"))));

        assert_eq!(panel.text(), RULE);
        assert_eq!(panel.saved, Some(style(RULE)));
    }

    #[test]
    fn a_refused_change_keeps_the_text_and_can_go_again() {
        let mut panel = loaded("");
        write(&mut panel, RULE);
        let _ = panel.update(Message::Save);

        let _ = panel.update(Message::Saved(
            PRESS,
            Err(Problem::Refused("The house style is too large.".to_owned())),
        ));

        assert_eq!(panel.text(), RULE);
        assert!(panel.can_save());
        assert!(shows(&panel, "The house style is too large."));
    }

    #[test]
    fn a_house_style_that_does_not_load_shows_the_problem() {
        let (mut panel, _) = opened("http://127.0.0.1:1");

        let _ = panel.update(Message::Loaded(PRESS, Err(Problem::Unreachable)));

        assert!(!waits(panel.view(&Localizer::english())));
        assert!(!panel.can_save());
    }
}
