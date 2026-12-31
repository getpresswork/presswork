use iced::Element;
use iced::alignment::Vertical;
use iced::widget::{button, container, row, tooltip};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::{line, width_of};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::text;
use presswork_ui::{font, font_size, size, space as gap};

use super::{App, Message};
use crate::chrome;
use crate::i18n::FluentArgs;
use crate::live_session::State;
use crate::menu;
use crate::server_dialog::server_host;

const NAME_WIDTH: f32 = 180.0;

/// Where the open project is, and whether the server has all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Computer,
    Synced,
    Syncing,
    Offline,
    Refused,
    SignedOut,
}

impl Place {
    fn icon(self) -> Icon {
        match self {
            Self::Computer => Icon::Laptop,
            Self::Synced => Icon::CloudCheck,
            Self::Syncing => Icon::RefreshCw,
            Self::Offline => Icon::CloudOff,
            Self::Refused | Self::SignedOut => Icon::CloudAlert,
        }
    }

    fn tone(self) -> Option<Tone> {
        match self {
            Self::Computer | Self::Synced | Self::Syncing => None,
            Self::Offline => Some(Tone::Warning),
            Self::Refused | Self::SignedOut => Some(Tone::Danger),
        }
    }

    fn text_id(self) -> &'static str {
        match self {
            Self::Computer => "place-computer",
            Self::Synced => "place-synced",
            Self::Syncing => "place-syncing",
            Self::Offline => "place-offline",
            Self::Refused | Self::SignedOut => "place-refused",
        }
    }

    fn tip_id(self) -> &'static str {
        match self {
            Self::Computer => "place-tip-computer",
            Self::Synced => "place-tip-synced",
            Self::Syncing => "place-tip-syncing",
            Self::Offline => "place-tip-offline",
            Self::Refused => "place-tip-refused",
            Self::SignedOut => "place-tip-signed-out",
        }
    }
}

impl App {
    fn place(&self) -> Option<Place> {
        self.project.as_ref()?;
        if self.server_project.is_none() {
            return Some(Place::Computer);
        }
        let Some(live) = &self.live else {
            return Some(Place::Offline);
        };
        Some(match live.link() {
            State::Live if self.texts_arrive() => Place::Syncing,
            State::Live => Place::Synced,
            State::Connecting => Place::Syncing,
            State::Offline => Place::Offline,
            State::Incompatible(_) => Place::Refused,
            State::SignedOut => Place::SignedOut,
        })
    }

    /// The width of the sign with its words.
    pub(super) fn place_width(&self) -> f32 {
        let Some(place) = self.place() else {
            return 0.0;
        };
        let words = self.localizer.text(place.text_id());
        let name = self.project_name().unwrap_or_default();
        width_of(name, font_size::BODY, font::UI_MEDIUM).min(NAME_WIDTH)
            + width_of(&words, font_size::SMALL, font::UI)
            + size::ICON_SMALL
            + 2.0 * gap::S
            + gap::XS
            + gap::S
    }

    /// The name of the open project and where it is. Without space for the words, only the
    /// icon shows.
    pub(super) fn place_sign(&self, has_words: bool) -> Option<Element<'_, Message>> {
        let place = self.place()?;
        let tint = move |theme: &iced::Theme| match place.tone() {
            Some(tone) => style::tone(tone)(theme),
            None => style::muted(theme),
        };
        let symbol = icon(place.icon()).size(size::ICON_SMALL).style(tint);
        let mut state = row![symbol].spacing(gap::XS).align_y(Vertical::Center);
        if has_words {
            let words = self.localizer.text(place.text_id());
            state = state.push(text(words).size(font_size::SMALL).style(tint));
        }
        let mut sign = row![].spacing(gap::S).align_y(Vertical::Center);
        if has_words {
            let name = line(self.project_name().unwrap_or_default()).font(font::UI_MEDIUM);
            sign = sign.push(container(name).max_width(NAME_WIDTH));
        }
        let can_share = self.server_items().contains(&menu::Item::Share);
        let sign = sign.push(state);
        let sign: Element<'_, Message> = if can_share {
            button(sign)
                .padding([gap::XS, gap::S])
                .style(style::ghost)
                .on_press(Message::MenuItem(menu::Item::Share))
                .into()
        } else {
            container(sign).padding([gap::XS, gap::S]).into()
        };
        let tip = self.place_tip(place, can_share);
        Some(chrome::tip(sign, tip, tooltip::Position::Bottom))
    }

    fn place_tip(&self, place: Place, can_share: bool) -> String {
        let mut args = FluentArgs::new();
        args.set("name", self.project_name().unwrap_or_default().to_owned());
        let server = self
            .live
            .as_ref()
            .map(|live| server_host(live.connection().api.server()).to_owned());
        args.set("server", server.unwrap_or_default());
        let id = if can_share {
            "place-tip-share"
        } else {
            place.tip_id()
        };
        self.localizer.format(id, &args)
    }
}

#[cfg(test)]
mod tests {
    use iced_test::Simulator;
    use presswork_i18n::Language;

    use super::super::send;
    use super::super::server_projects::tests::{administers, all_arrive, opened};
    use super::super::tests::{app, chaptered, open, signed_in};
    use super::*;
    use crate::chrome::Controls;
    use crate::i18n::Localizer;
    use crate::live_session;

    fn shows(app: &App, width: f32, words: &str) -> bool {
        let mut ui = Simulator::with_size(iced::Settings::default(), (width, 800.0), app.view());
        ui.find(words).is_ok()
    }

    #[test]
    fn a_folder_of_this_computer_stays_there_also_with_a_server_connection() {
        let mut app = app();
        assert_eq!(app.place(), None);
        open(&mut app, &chaptered());
        assert_eq!(app.place(), Some(Place::Computer));

        signed_in(&mut app);
        send(&mut app, Message::Live(live_session::Event::Connected(7)));

        assert_eq!(app.place(), Some(Place::Computer));
        assert!(shows(&app, 1280.0, "On this computer"));
    }

    #[test]
    fn a_project_of_the_server_is_synced_when_all_its_texts_are_here() {
        let (mut app, _receiver) = opened();
        assert_eq!(app.place(), Some(Place::Syncing));

        all_arrive(&mut app);

        assert_eq!(app.place(), Some(Place::Synced));
        assert!(shows(&app, 1280.0, "Synced"));
    }

    #[test]
    fn a_lost_connection_shows_that_the_changes_wait() {
        let (mut app, _receiver) = opened();
        all_arrive(&mut app);

        send(&mut app, Message::Live(live_session::Event::Disconnected));

        assert_eq!(app.place(), Some(Place::Offline));
        assert!(shows(&app, 1280.0, "Offline"));
    }

    #[test]
    fn the_place_keeps_its_words_beside_longer_names_of_the_tabs() {
        let mut app = app();
        open(&mut app, &chaptered());
        app.localizer = Localizer::new(Language::Spanish);

        assert!(shows(&app, 1280.0, "En este equipo"));
    }

    #[test]
    fn a_narrow_window_shows_only_the_icon_of_the_place() {
        let mut app = app();
        open(&mut app, &chaptered());
        let laptop = Icon::Laptop.unicode().to_string();
        let narrow = app.bar_width(Controls::CURRENT, true) + app.place_width() - 1.0;

        assert!(shows(&app, narrow, &laptop));
        assert!(!shows(&app, narrow, "On this computer"));
    }

    #[test]
    fn a_click_on_the_place_puts_a_local_project_on_the_server() {
        let mut app = app();
        open(&mut app, &chaptered());
        signed_in(&mut app);
        administers(&mut app);
        let mut ui = Simulator::with_size(iced::Settings::default(), (1280.0, 800.0), app.view());

        ui.click("On this computer").unwrap();

        let shares = |message| matches!(message, Message::MenuItem(menu::Item::Share));
        assert!(ui.into_messages().any(shares));
    }

    #[test]
    fn each_place_has_its_texts() {
        let app = app();
        for place in [
            Place::Computer,
            Place::Synced,
            Place::Syncing,
            Place::Offline,
            Place::Refused,
            Place::SignedOut,
        ] {
            for id in [place.text_id(), place.tip_id()] {
                assert_ne!(app.localizer.text(id), id);
            }
        }
    }
}
