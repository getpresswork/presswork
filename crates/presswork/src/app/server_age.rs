use fluent_bundle::FluentArgs;
use presswork_client::Outdated;
use presswork_ui::icon::Icon;
use presswork_ui::style::Tone;

use super::App;
use super::notices::NoticeAction;
use crate::live_session::State;
use crate::server_dialog::server_host;

pub(super) const RELEASES: &str = "https://github.com/getpresswork/presswork/releases";

/// The version of the server, compared with the version of this Presswork.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ServerAge {
    Usual,
    Older,
    Refused(Outdated),
}

impl ServerAge {
    pub(super) fn is_refused(self) -> bool {
        matches!(self, Self::Refused(_))
    }
}

/// The icon, its tone, the text, and the tooltip of the server in the status bar.
type ServerState = (Icon, Option<Tone>, &'static str, &'static str);

impl App {
    pub(super) fn server_state(&self) -> ServerState {
        let Some(live) = &self.live else {
            return (
                Icon::CloudOff,
                None,
                "status-server-none",
                "status-server-tip-none",
            );
        };
        match live.link() {
            State::Live if live.has_older_server() => (
                Icon::Cloud,
                Some(Tone::Warning),
                "status-server-live",
                "status-server-tip-older",
            ),
            State::Live => (
                Icon::Cloud,
                Some(Tone::Success),
                "status-server-live",
                "status-server-tip-live",
            ),
            State::Connecting => (
                Icon::RefreshCw,
                Some(Tone::Warning),
                "status-server-connecting",
                "status-server-tip-connecting",
            ),
            State::Offline => (
                Icon::CloudOff,
                Some(Tone::Danger),
                "status-server-offline",
                "status-server-tip-offline",
            ),
            State::Incompatible(_) => (
                Icon::CloudAlert,
                Some(Tone::Danger),
                "status-server-incompatible",
                "status-server-tip-incompatible",
            ),
            State::SignedOut => (
                Icon::CloudAlert,
                Some(Tone::Danger),
                "status-server-signed-out",
                "status-server-tip-signed-out",
            ),
        }
    }

    pub(super) fn server_age(&self) -> ServerAge {
        let Some(live) = &self.live else {
            return ServerAge::Usual;
        };
        match live.link() {
            State::Incompatible(outdated) => ServerAge::Refused(outdated),
            _ if live.has_older_server() => ServerAge::Older,
            _ => ServerAge::Usual,
        }
    }

    pub(super) fn tell_server_age(&mut self, before: ServerAge) {
        let now = self.server_age();
        if now == before {
            return;
        }
        self.settle_offers();
        let Some(live) = &self.live else {
            return;
        };
        let mut args = FluentArgs::new();
        let server = live.connection().api.server();
        args.set("server", server_host(server).to_owned());
        match now {
            ServerAge::Usual => {}
            ServerAge::Older => {
                self.notice = Some(self.localizer.format("server-is-older", &args));
            }
            ServerAge::Refused(Outdated::Server) => {
                let text = self.localizer.format("server-too-old", &args);
                self.offer(text, NoticeAction::Reconnect);
            }
            ServerAge::Refused(Outdated::Client) => {
                let text = self.localizer.format("server-app-too-old", &args);
                self.offer(text, NoticeAction::UpdateApp);
            }
        }
    }

    pub(super) fn connect_again(&mut self) {
        if let Some(live) = &mut self.live {
            live.connect_again();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use iced_test::simulator;
    use presswork_log::LogStore;

    use super::super::tests::signed_in;
    use super::super::{Message, send, server_dialog};
    use super::*;
    use crate::live_session::Event;

    fn connected() -> App {
        let mut app = App::with_toolchains(LogStore::with_capacity(10), None);
        signed_in(&mut app);
        send(&mut app, Message::Server(server_dialog::Message::Close));
        app
    }

    fn receive(app: &mut App, events: impl IntoIterator<Item = Event>) {
        for event in events {
            send(app, Message::Live(event));
        }
    }

    fn shows(app: &App, words: &str) -> bool {
        simulator(app.view()).find(words).is_ok()
    }

    #[test]
    fn a_server_that_is_too_old_gives_a_notice_that_stays() {
        let mut app = connected();

        receive(&mut app, [Event::Refused(Outdated::Server)]);

        assert!(shows(&app, "press.example.com · Not compatible"));
        let notice = app.shown_notice().unwrap();
        assert!(notice.contains("press.example.com is too old"), "{notice}");
        assert!(shows(&app, "Try again"));

        app.notice = None;
        receive(&mut app, [Event::Refused(Outdated::Server)]);
        assert!(app.shown_notice().is_some());
    }

    #[test]
    fn try_again_connects_now_and_tells_the_result() {
        let mut app = connected();
        receive(&mut app, [Event::Refused(Outdated::Server)]);

        send(&mut app, Message::NoticeAction);
        assert!(shows(&app, "press.example.com · Connecting"));
        assert_eq!(app.shown_notice(), None);

        receive(&mut app, [Event::Refused(Outdated::Server)]);
        assert!(app.shown_notice().is_some());
    }

    #[test]
    fn the_notice_goes_away_when_the_server_accepts_the_connection() {
        for end in [Event::Connected(7), Event::Disconnected] {
            let mut app = connected();
            receive(&mut app, [Event::Refused(Outdated::Server), end]);

            assert_eq!(app.shown_notice(), None);
        }
    }

    #[test]
    fn a_presswork_that_is_too_old_opens_the_release_page() {
        static OPENED: Mutex<Vec<String>> = Mutex::new(Vec::new());
        let mut app = connected();
        app.opener.link = |page| {
            OPENED.lock().unwrap().push(page.to_owned());
            true
        };
        receive(&mut app, [Event::Refused(Outdated::Client)]);
        assert!(app.shown_notice().unwrap().contains("update Presswork"));

        send(&mut app, Message::NoticeAction);

        assert_eq!(*OPENED.lock().unwrap(), [RELEASES]);
    }

    #[test]
    fn an_older_server_that_works_gives_one_notice() {
        let mut app = connected();

        receive(&mut app, [Event::Connected(7), Event::ServerIsOlder(true)]);
        assert!(shows(&app, "press.example.com · Ann"));
        assert!(app.shown_notice().unwrap().contains("older version"));

        app.notice = None;
        receive(
            &mut app,
            [
                Event::Disconnected,
                Event::Connected(8),
                Event::ServerIsOlder(true),
            ],
        );
        assert_eq!(app.shown_notice(), None);
    }
}
