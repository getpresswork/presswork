use iced::alignment::Horizontal;
use iced::widget::{column, container, operation};
use iced::{Element, Fill, Task, window};
use presswork_ui::widget::text;
use presswork_ui::{font_size, line_height, space as gap, style};

use super::{App, EDITOR, Message, hairline};
use crate::i18n::FluentArgs;
use crate::menu::Item;
use crate::workspace::Workspace;

const TEXT_WIDTH: f32 = 880.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Shown {
    #[default]
    Window,
    Text,
}

impl App {
    pub(super) fn toggle_focus(&mut self) -> Task<Message> {
        let (shown, mode) = match self.shown {
            Shown::Window => (Shown::Text, window::Mode::Fullscreen),
            Shown::Text => (Shown::Window, window::Mode::Windowed),
        };
        tracing::debug!(?shown, "Focus mode changed");
        self.shown = shown;
        let workspace = self.select_workspace(Workspace::Write);
        Task::batch([
            workspace,
            window::set_mode(self.main_window, mode),
            operation::focus(EDITOR),
        ])
    }

    pub(super) fn shows_only_text(&self) -> bool {
        self.shown == Shown::Text && self.shows_write()
    }

    pub(super) fn text_area(&self) -> Element<'_, Message> {
        let page = column![]
            .push(self.find_area())
            .push(self.find.is_open().then(hairline))
            .push(self.editor_text());
        let mut args = FluentArgs::new();
        args.set(
            "shortcut",
            Item::Focus.keys(&self.localizer).unwrap_or_default(),
        );
        let hint = text(self.localizer.format("focus-leave", &args))
            .size(font_size::CAPTION)
            .line_height(line_height::CAPTION)
            .style(style::muted);
        container(
            column![container(page).max_width(TEXT_WIDTH).height(Fill), hint]
                .spacing(gap::S)
                .align_x(Horizontal::Center),
        )
        .center_x(Fill)
        .height(Fill)
        .padding([gap::L, gap::M])
        .style(style::page)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use iced::{Size, keyboard};
    use iced_test::Simulator;

    use super::super::send;
    use super::*;

    fn app() -> App {
        App::with_toolchains(presswork_log::LogStore::with_capacity(10), None)
    }

    fn shows(app: &App, words: &str) -> bool {
        // A narrow bar has no labels, and the width of a label comes from its font.
        crate::testing::load_fonts();
        let size = Size::new(1280.0, 800.0);
        Simulator::with_size(iced::Settings::default(), size, app.view())
            .find(words)
            .is_ok()
    }

    #[test]
    fn focus_mode_shows_only_the_text() {
        let mut app = app();
        assert!(shows(&app, "Research") && shows(&app, "Structure"));

        send(&mut app, Message::MenuItem(Item::Focus));

        assert!(app.shows_only_text());
        assert!(!shows(&app, "Research") && !shows(&app, "Structure"));
        let hint = if cfg!(target_os = "macos") {
            "Push Ctrl+Cmd+F to leave focus mode."
        } else {
            "Push F11 to leave focus mode."
        };
        assert!(shows(&app, hint));

        send(&mut app, Message::MenuItem(Item::Focus));
        assert!(!app.shows_only_text());
        assert!(shows(&app, "Research"));
    }

    #[test]
    fn f11_starts_and_stops_focus_mode() {
        let mut app = app();
        for on in [true, false] {
            send(
                &mut app,
                Message::Key(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(keyboard::key::Named::F11),
                    modified_key: keyboard::Key::Named(keyboard::key::Named::F11),
                    physical_key: keyboard::key::Physical::Code(keyboard::key::Code::F11),
                    location: keyboard::Location::Standard,
                    modifiers: keyboard::Modifiers::empty(),
                    text: None,
                    repeat: false,
                }),
            );
            assert_eq!(app.shows_only_text(), on);
        }
    }

    #[test]
    fn control_command_f_starts_and_stops_focus_mode_on_macos() {
        let mut app = app();
        for on in [true, false] {
            send(
                &mut app,
                Message::Key(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Character("f".into()),
                    modified_key: keyboard::Key::Character("f".into()),
                    physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyF),
                    location: keyboard::Location::Standard,
                    modifiers: keyboard::Modifiers::CTRL | keyboard::Modifiers::LOGO,
                    text: None,
                    repeat: false,
                }),
            );
            assert_eq!(app.shows_only_text(), on && cfg!(target_os = "macos"));
            assert_eq!(app.find.is_open(), !cfg!(target_os = "macos"));
        }
    }

    #[test]
    fn a_different_workspace_shows_the_whole_window() {
        let mut app = app();
        send(&mut app, Message::MenuItem(Item::Focus));

        send(&mut app, Message::SelectWorkspace(Workspace::Home));

        assert!(!app.shows_only_text());
    }

    #[test]
    fn the_size_of_the_full_screen_is_not_the_place_of_the_window() {
        let mut app = app();
        let window = app.main_window();
        let resize = |app: &mut App, width: f32| {
            send(app, Message::WindowResized(window, Size::new(width, 900.0)));
        };
        resize(&mut app, 1200.0);
        app.places.current.settle(false);
        let place = app.places.current.place();

        send(&mut app, Message::MenuItem(Item::Focus));
        resize(&mut app, 2560.0);
        app.places.current.settle(false);

        assert_eq!(app.places.current.place(), place);
    }
}
