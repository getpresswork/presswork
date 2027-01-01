use iced::widget::{column, container, row};
use iced::{Element, Fill};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use presswork_i18n::dates;
use presswork_ui::icon::Icon;
use presswork_ui::line::width_of;
use presswork_ui::widget::scrollable;
use presswork_ui::widget::text;
use presswork_ui::{font, font_size, size, space as gap, style};

use crate::i18n::Localizer;
use crate::tool_header;

const CLEAR: &str = "notifications-clear-button";
const KEPT: usize = 100;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 4] = [
    "notifications-title",
    "notifications-empty",
    "notifications-clear",
    "notifications-toggle",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Message {
    Toggle,
    Clear,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    time: String,
    text: String,
}

#[derive(Debug, Default)]
pub(crate) struct Notifications {
    open: bool,
    entries: Vec<Entry>,
    last: Option<String>,
    good_news: Option<String>,
    number: u64,
    unread: usize,
}

pub(crate) fn clock(localizer: &Localizer) -> String {
    dates::time(localizer, Timestamp::now(), &TimeZone::system())
}

impl Notifications {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    #[cfg(test)]
    fn count(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn update(&mut self, message: Message) {
        match message {
            Message::Toggle => {
                self.open = !self.open;
                self.unread = 0;
            }
            Message::Clear => self.entries.clear(),
        }
    }

    pub(crate) fn unread(&self) -> usize {
        self.unread
    }

    pub(crate) fn mark_read(&mut self) {
        self.unread = 0;
    }

    /// Returns true if the notice is new.
    pub(crate) fn record(&mut self, notice: Option<&str>, time: impl FnOnce() -> String) {
        if notice == self.last.as_deref() {
            return;
        }
        self.last = notice.map(str::to_owned);
        let Some(notice) = notice else {
            return;
        };
        self.number += 1;
        self.add(notice, time());
    }

    /// Puts a notice with a button into the list.
    pub(crate) fn record_offer(&mut self, text: &str, time: impl FnOnce() -> String) {
        if self.entries.first().is_none_or(|entry| entry.text != text) {
            self.add(text, time());
        }
    }

    fn add(&mut self, text: &str, time: String) {
        let text = text.to_owned();
        self.entries.insert(0, Entry { time, text });
        self.entries.truncate(KEPT);
        if !self.open {
            self.unread += 1;
        }
    }

    /// The number of the last notice.
    pub(crate) fn number(&self) -> u64 {
        self.number
    }

    pub(crate) fn set_good_news(&mut self, text: &str) {
        self.good_news = Some(text.to_owned());
    }

    pub(crate) fn is_good_news(&self, notice: Option<&str>) -> bool {
        notice.is_some() && notice == self.good_news.as_deref()
    }

    pub(crate) fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let mut actions = Vec::new();
        if !self.entries.is_empty() {
            actions.push(tool_header::action(
                Icon::Trash2,
                localizer.text("notifications-clear"),
                Message::Clear,
                CLEAR,
            ));
        }
        let header = tool_header::view(
            localizer,
            "notifications",
            localizer.text("notifications-title"),
            actions,
            Message::Toggle,
        );
        let body: Element<'_, Message> = if self.entries.is_empty() {
            text(localizer.text("notifications-empty"))
                .size(font_size::SMALL)
                .style(style::muted)
                .into()
        } else {
            let time_width = self
                .entries
                .iter()
                .map(|entry| width_of(&entry.time, font_size::SMALL, font::UI).ceil())
                .fold(0.0, f32::max);
            let rows = self.entries.iter().map(|entry| {
                row![
                    text(entry.time.as_str())
                        .size(font_size::SMALL)
                        .style(style::muted)
                        .width(time_width),
                    text(entry.text.as_str()).size(font_size::SMALL).width(Fill),
                ]
                .spacing(gap::S)
                .into()
            });
            scrollable(column(rows).spacing(gap::XS))
                .height(Fill)
                .into()
        };
        container(column![header, body].spacing(gap::S))
            .padding([gap::S, gap::M])
            .width(Fill)
            .height(size::PANEL)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    fn at(time: &str) -> impl FnOnce() -> String + '_ {
        move || time.to_owned()
    }

    #[test]
    fn each_new_notice_goes_to_the_top_of_the_list_once() {
        let mut notifications = Notifications::default();

        notifications.record(Some("Saved."), at("09:00"));
        notifications.record(Some("Saved."), at("09:01"));
        notifications.record(None, at("09:02"));
        notifications.record(Some("Update ready."), at("09:03"));
        notifications.record(Some("Saved."), at("09:04"));

        let texts: Vec<(&str, &str)> = notifications
            .entries
            .iter()
            .map(|entry| (entry.time.as_str(), entry.text.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                ("09:04", "Saved."),
                ("09:03", "Update ready."),
                ("09:00", "Saved.")
            ]
        );
    }

    #[test]
    fn the_same_offer_two_times_in_a_row_is_one_entry() {
        let mut notifications = Notifications::default();

        notifications.record_offer("Update ready.", at("09:00"));
        notifications.record_offer("Update ready.", at("09:01"));
        notifications.record(Some("Saved."), at("09:02"));
        notifications.record_offer("Update ready.", at("09:03"));

        assert_eq!(notifications.count(), 3);
        assert_eq!(notifications.unread(), 3);
    }

    #[test]
    fn the_list_keeps_the_newest_notices() {
        let mut notifications = Notifications::default();
        for index in 0..KEPT + 5 {
            notifications.record(Some(&format!("Notice {index}")), at("10:00"));
        }

        assert_eq!(notifications.count(), KEPT);
        assert_eq!(
            notifications.entries[0].text,
            format!("Notice {}", KEPT + 4)
        );
    }

    #[test]
    fn the_tool_window_shows_the_list_and_clears_it() {
        let localizer = Localizer::english();
        let mut notifications = Notifications::default();
        assert!(
            simulator(notifications.view(&localizer))
                .find("No notifications yet.")
                .is_ok()
        );
        notifications.record(Some("The export is ready."), at("11:30"));
        let mut ui = simulator(notifications.view(&localizer));

        assert!(ui.find("11:30").is_ok());
        ui.click(iced_test::selector::id(CLEAR)).unwrap();
        for message in ui.into_messages() {
            notifications.update(message);
        }

        assert_eq!(notifications.count(), 0);
    }

    #[test]
    fn a_notice_is_new_until_the_list_opens_or_the_person_closes_it() {
        let mut notifications = Notifications::default();
        notifications.record(Some("Saved."), at("09:00"));
        notifications.record(Some("Update ready."), at("09:01"));
        assert_eq!(notifications.unread(), 2);

        notifications.update(Message::Toggle);
        notifications.record(Some("Exported."), at("09:02"));
        assert_eq!(notifications.unread(), 0);

        notifications.update(Message::Toggle);
        notifications.record(Some("Saved."), at("09:03"));
        notifications.mark_read();
        assert_eq!(notifications.unread(), 0);
    }

    #[test]
    fn the_hide_button_closes_the_tool_window() {
        let notifications = Notifications::default();
        let mut ui = simulator(notifications.view(&Localizer::english()));

        ui.click(iced_test::selector::id(tool_header::hide_id(
            "notifications",
        )))
        .unwrap();

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Message::Toggle]);
    }

    #[test]
    fn each_text_of_the_notifications_is_in_english() {
        let localizer = Localizer::english();
        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id);
        }
    }
}
