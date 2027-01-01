use iced::advanced::widget::{Id, operate};
use iced::widget::column;
use iced::{Element, Task, keyboard};
use presswork_ui::reveal::reveal_row;
use presswork_ui::size;

use super::{App, Message, hairline};
use crate::outline_panel;
use crate::strip;

const HIDDEN: [&str; 12] = [
    strip::NOTIFICATIONS,
    strip::FILES,
    strip::SEARCH,
    strip::OUTLINE,
    strip::INDEX,
    strip::TESTS,
    strip::TICKETS,
    strip::CORRECTIONS,
    strip::RELATED,
    strip::LOGS,
    strip::CHAT,
    strip::INBOX,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SideTool {
    Files,
    Search,
    Tickets,
    Corrections,
    Structure,
    Index,
    Tests,
    Related,
}

const GROUPS: [&[SideTool]; 2] = [
    &[
        SideTool::Files,
        SideTool::Search,
        SideTool::Tickets,
        SideTool::Corrections,
    ],
    &[
        SideTool::Structure,
        SideTool::Index,
        SideTool::Tests,
        SideTool::Related,
    ],
];

impl App {
    fn is_side_open(&self, tool: SideTool) -> bool {
        match tool {
            SideTool::Files => self.file_panel.is_open(),
            SideTool::Search => self.project_search.is_open(),
            SideTool::Tickets => self.tickets.is_open(),
            SideTool::Corrections => self.beside.corrections.is_open(),
            SideTool::Structure => self.outline.is_open(),
            SideTool::Index => self.index.is_open(),
            SideTool::Tests => self.beside.tests.is_open(),
            SideTool::Related => self.related.is_open(),
        }
    }

    fn close_side(&mut self, tool: SideTool) {
        match tool {
            SideTool::Files => self.file_panel.toggle(),
            SideTool::Search => self.project_search.toggle(),
            SideTool::Tickets => self.tickets.hide(),
            SideTool::Corrections => self.beside.corrections.toggle(),
            SideTool::Structure => self.outline.toggle(),
            SideTool::Index => self.index.toggle(),
            SideTool::Tests => self.beside.tests.toggle(),
            SideTool::Related => self.related.toggle(),
        }
    }

    pub(super) fn open_side_tools(&self) -> Vec<SideTool> {
        GROUPS
            .into_iter()
            .flatten()
            .copied()
            .filter(|tool| self.is_side_open(*tool))
            .collect()
    }

    pub(super) fn keep_one_in_each_group(&mut self, before: &[SideTool]) {
        let open = self.open_side_tools();
        for group in GROUPS {
            let shown: Vec<SideTool> = group
                .iter()
                .copied()
                .filter(|tool| open.contains(tool))
                .collect();
            let newest = shown.iter().find(|tool| !before.contains(tool));
            let Some(kept) = newest.or_else(|| shown.first()).copied() else {
                continue;
            };
            for tool in shown {
                if tool != kept {
                    self.close_side(tool);
                }
            }
        }
    }

    pub(super) fn tool_window_key(
        &mut self,
        key: &keyboard::Key,
        physical: keyboard::key::Physical,
        modifiers: keyboard::Modifiers,
    ) -> Option<Task<Message>> {
        if *key == keyboard::Key::Named(keyboard::key::Named::Escape) && modifiers.shift() {
            return Some(self.hide_tool_windows());
        }
        if marks_for_index(modifiers) && key.to_latin(physical) == Some('x') {
            return Some(self.mark_for_index());
        }
        if modifiers == keyboard::Modifiers::ALT | keyboard::Modifiers::SHIFT
            && key.to_latin(physical) == Some('f')
        {
            return Some(self.format_file());
        }
        if *key == keyboard::Key::Named(keyboard::key::Named::F11) && modifiers.is_empty() {
            return Some(self.toggle_focus());
        }
        if cfg!(target_os = "macos")
            && modifiers == keyboard::Modifiers::CTRL | keyboard::Modifiers::LOGO
            && key.to_latin(physical) == Some('f')
        {
            return Some(self.toggle_focus());
        }
        if *key == keyboard::Key::Named(keyboard::key::Named::F6) && modifiers.shift() {
            return Some(self.start_rename());
        }
        if !strip::jumps(modifiers) || self.open_form().is_some() {
            return None;
        }
        let digit = key.to_latin(physical)?;
        let (id, _) = strip::KEYS.into_iter().find(|(_, key)| *key == digit)?;
        if let Some(tool) = self.tools().into_iter().find(|tool| tool.id == id) {
            return Some(self.update(tool.message));
        }
        let needs_server = [strip::TICKETS, strip::RELATED, strip::CHAT, strip::INBOX];
        (needs_server.contains(&id) && self.server_project.is_none())
            .then(|| self.tell("tool-needs-server"))
    }

    fn hide_tool_windows(&mut self) -> Task<Message> {
        let open: Vec<Message> = self
            .tools()
            .into_iter()
            .filter(|tool| tool.open && HIDDEN.contains(&tool.id))
            .map(|tool| tool.message)
            .collect();
        Task::batch(open.into_iter().map(|message| self.update(message)))
    }

    pub(super) fn with_breadcrumbs<'a>(
        &'a self,
        editor: Element<'a, Message>,
    ) -> Element<'a, Message> {
        // The editor has the same place with and without the path. In a new
        // place it takes the keyboard from the find bar.
        let path = Some(self.heading_trail()).filter(|trail| !trail.is_empty());
        column![editor]
            .push(path.is_some().then(hairline))
            .push(path.map(|trail| self.outline.trail_view(trail).map(Message::Outline)))
            .into()
    }

    pub(super) fn heading_trail(&self) -> Vec<usize> {
        let cursor = self.cursor().offset();
        if self.main_active() {
            return self.outline.trail(None, self.pages_map.to_compiled(cursor));
        }
        self.outline.trail(self.file.as_deref(), cursor)
    }

    pub(super) fn show_current_heading(&mut self) -> Task<Message> {
        if !self.outline.is_open() || !self.shows_write() {
            self.outline.follow(None);
            return Task::none();
        }
        let current = self.heading_trail().last().copied();
        self.outline.follow(current).map_or_else(Task::none, |top| {
            operate(reveal_row(Id::new(outline_panel::LIST), top, size::ROW))
        })
    }
}

fn marks_for_index(modifiers: keyboard::Modifiers) -> bool {
    if cfg!(target_os = "macos") {
        modifiers.logo() && modifiers.shift() && !modifiers.alt()
    } else {
        modifiers.alt() && modifiers.shift() && !modifiers.control()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use iced_test::selector::id;
    use iced_test::simulator;

    use super::super::send;
    use super::*;
    use crate::appearance::Brightness;

    fn opened() -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"The Book\"\n",
        )
        .unwrap();
        fs::write(
            folder.path().join("main.typ"),
            "= Paper\n== Weights\nText.\n",
        )
        .unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        (app, folder)
    }

    #[test]
    fn the_keys_of_a_tool_window_for_teams_tell_that_it_needs_a_server() {
        for key in ["6", "8", "9", "0"] {
            let (mut app, _folder) = opened();
            let modifiers = if cfg!(target_os = "macos") {
                keyboard::Modifiers::LOGO
            } else {
                keyboard::Modifiers::ALT
            };

            press(&mut app, key, modifiers);

            let words = "This tool window needs a document on a server.";
            assert_eq!(app.shown_notice(), Some(words), "{key}");
        }
    }

    fn click(app: &mut App, target: impl Into<Id>) {
        let mut ui = simulator(app.view());
        ui.click(id(target)).unwrap();
        for message in ui.into_messages() {
            send(app, message);
        }
    }

    #[test]
    fn the_wheel_at_the_end_of_the_left_strip_opens_the_settings() {
        let (mut app, _folder) = opened();
        let mut ui = simulator(app.view());
        let logs = ui.find(id(strip::LOGS)).unwrap().bounds();
        let wheel = ui.find(id(strip::SETTINGS)).unwrap().bounds();
        drop(ui);
        assert!(wheel.y > logs.y, "{logs:?} {wheel:?}");

        click(&mut app, strip::SETTINGS);

        assert!(app.settings.is_open());
    }

    #[test]
    fn the_strip_changes_light_and_dark_without_the_settings() {
        let (mut app, _folder) = opened();

        click(&mut app, strip::BRIGHTNESS);
        let mut ui = simulator(app.view());
        ui.click("Dark").unwrap();
        for message in ui.into_messages() {
            send(&mut app, message);
        }

        assert_eq!(app.appearance().brightness(), Brightness::Dark);
        assert_eq!(app.menu, None);
        assert!(!app.settings.is_open());
    }

    fn press(app: &mut App, character: &str, modifiers: keyboard::Modifiers) {
        send(
            app,
            Message::Key(keyboard::Event::KeyPressed {
                key: keyboard::Key::Character(character.into()),
                modified_key: keyboard::Key::Character(character.into()),
                physical_key: keyboard::key::Physical::Unidentified(
                    keyboard::key::NativeCode::Unidentified,
                ),
                location: keyboard::Location::Standard,
                modifiers,
                text: None,
                repeat: false,
            }),
        );
    }

    fn jump() -> keyboard::Modifiers {
        if cfg!(target_os = "macos") {
            keyboard::Modifiers::COMMAND
        } else {
            keyboard::Modifiers::ALT
        }
    }

    #[test]
    fn alt_shift_x_marks_the_word_at_the_cursor_for_the_index() {
        let (mut app, folder) = opened();
        let keys = if cfg!(target_os = "macos") {
            keyboard::Modifiers::COMMAND | keyboard::Modifiers::SHIFT
        } else {
            keyboard::Modifiers::ALT | keyboard::Modifiers::SHIFT
        };
        send(
            &mut app,
            Message::Editor(presswork_editor::Action::MoveTo {
                position: presswork_text::Position::new(21),
                extend: false,
                goal: None,
            }),
        );

        press(&mut app, "x", keys);

        let text = app.editor.document().buffer().to_string();
        assert!(text.ends_with("Text#index(\"Text\").\n"), "{text}");
        assert!(folder.path().join("index.typ").exists());
    }

    #[test]
    fn a_tool_window_takes_the_place_of_its_group() {
        let (mut app, _folder) = opened();
        assert_eq!(
            app.open_side_tools(),
            [SideTool::Files, SideTool::Structure]
        );

        press(&mut app, "3", jump());
        assert_eq!(
            app.open_side_tools(),
            [SideTool::Search, SideTool::Structure]
        );
        press(&mut app, "5", jump());
        assert_eq!(app.open_side_tools(), [SideTool::Search, SideTool::Index]);
        press(&mut app, "1", jump());
        press(&mut app, "5", jump());
        assert_eq!(app.open_side_tools(), [SideTool::Files]);
    }

    #[test]
    fn a_number_key_opens_and_closes_its_tool_window() {
        let (mut app, _folder) = opened();
        let open = app.file_panel.is_open();

        press(&mut app, "1", jump());
        assert_ne!(app.file_panel.is_open(), open);
        press(&mut app, "1", jump());
        assert_eq!(app.file_panel.is_open(), open);

        let outline = app.outline.is_open();
        press(&mut app, "7", jump());
        assert_ne!(app.outline.is_open(), outline);
    }

    #[test]
    fn shift_escape_hides_the_open_tool_windows() {
        let (mut app, _folder) = opened();
        if !app.outline.is_open() {
            send(&mut app, Message::Outline(outline_panel::Message::Toggle));
        }
        send(
            &mut app,
            Message::Key(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                modified_key: keyboard::Key::Named(keyboard::key::Named::Escape),
                physical_key: keyboard::key::Physical::Unidentified(
                    keyboard::key::NativeCode::Unidentified,
                ),
                location: keyboard::Location::Standard,
                modifiers: keyboard::Modifiers::SHIFT,
                text: None,
                repeat: false,
            }),
        );

        assert!(!app.outline.is_open());
        assert!(!app.file_panel.is_open());
    }

    #[test]
    fn the_editor_shows_the_headings_above_the_cursor() {
        let (mut app, _folder) = opened();
        app.compile_now();
        let end = "= Paper\n== Weights\nText.\n".len() - 2;
        let _ = app.select_range(end, end);

        let mut ui = iced_test::simulator(app.view());

        assert!(ui.find("›").is_ok());
        assert!(ui.find("Weights").is_ok());
    }
}
