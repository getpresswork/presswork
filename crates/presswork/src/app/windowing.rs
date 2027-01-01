use std::path::{Path, PathBuf};

use iced::{Subscription, Task, event, keyboard, window};
use presswork_editor::{Editor, Vim};
use presswork_log::LogStore;
use presswork_ui::scale::set_scale;

use super::{App, Message, escape_key};
use crate::appearance::{Appearance, Scale};
use crate::i18n::Localizer;
use crate::offline_queue::{Entry, OfflineQueue};
use crate::scratchpad::Scratchpad;
use crate::search_everywhere;
use crate::windows::{Opened, Request};
use crate::workspace::Workspace;
use crate::{
    chrome, corrections_panel, double_shift, file_panel, index_panel, menu, right_click, unsaved,
};

impl App {
    pub(crate) fn another(store: LogStore) -> Self {
        let mut app = Self::new(store);
        app.offline = OfflineQueue::default();
        app.scratchpad = Scratchpad::default();
        app.editor = Editor::new(&app.scratchpad.text());
        app.saved = app.editor.revision();
        app.workspace = Workspace::Home;
        app
    }

    pub(crate) fn start_window(&mut self) -> Task<Message> {
        Task::batch([
            iced::system::theme().map(Message::SystemTheme),
            self.request_compile(),
            self.load_dictionaries(),
            self.resume_session(),
        ])
    }

    pub(crate) fn project_name(&self) -> Option<&str> {
        let project = self.project.as_ref()?;
        Some(&project.manifest().name)
    }

    pub(crate) fn main_window(&self) -> window::Id {
        self.main_window
    }

    pub(crate) fn owns(&self, id: window::Id) -> bool {
        self.windows().contains(&id)
    }

    pub(crate) fn windows(&self) -> Vec<window::Id> {
        std::iter::once(self.main_window)
            .chain(self.preview_window)
            .chain(self.reader_window())
            .collect()
    }

    pub(crate) fn holds(&self) -> Vec<Opened> {
        let project = self
            .project
            .as_ref()
            .map(|project| Opened::Project(project.root().to_path_buf()));
        let scratchpad = self.scratchpad.is_kept().then_some(Opened::Scratchpad);
        project.into_iter().chain(scratchpad).collect()
    }

    pub(crate) fn set_elsewhere(&mut self, elsewhere: Vec<Opened>) {
        self.elsewhere = elsewhere;
    }

    pub(crate) fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.requests)
    }

    pub(super) fn open_elsewhere(&mut self, root: &Path) -> bool {
        let open = self.elsewhere.iter().any(|opened| opened.is_project(root));
        if open {
            self.requests
                .push(Request::Focus(Opened::Project(root.to_path_buf())));
        }
        open
    }

    pub(super) fn scratchpad_elsewhere(&mut self) -> bool {
        let elsewhere = !self.scratchpad.is_kept() && self.elsewhere.contains(&Opened::Scratchpad);
        if elsewhere {
            self.requests.push(Request::Focus(Opened::Scratchpad));
        }
        elsewhere
    }

    pub(super) fn new_window(&mut self) -> Task<Message> {
        self.menu = None;
        self.requests.push(Request::NewWindow);
        Task::none()
    }

    pub(super) fn quit_all(&mut self) -> Task<Message> {
        self.requests.push(Request::QuitAll);
        self.quit_window()
    }

    pub(crate) fn quit_window(&mut self) -> Task<Message> {
        self.menu = None;
        self.after_question(super::Pending::Quit)
    }

    pub(super) fn close_this_window(&mut self) {
        self.keep_place();
        self.requests.push(Request::Close);
    }

    pub(crate) fn localizer(&self) -> Localizer {
        self.localizer.clone()
    }

    pub(crate) fn appearance(&self) -> &Appearance {
        &self.appearance
    }

    pub(crate) fn scale(&self) -> f32 {
        self.appearance.scale().factor()
    }

    pub(super) fn change_scale(&mut self, change: impl FnOnce(Scale) -> Scale) -> Task<Message> {
        self.appearance.set_scale(change(self.appearance.scale()));
        self.scaled()
    }

    pub(crate) fn scaled(&self) -> Task<Message> {
        set_scale(self.scale());
        let bars = self
            .windows()
            .into_iter()
            .map(|id| chrome::center_buttons(id, self.scale()));
        Task::batch(bars.chain([Task::done(Message::Measure)]))
    }

    pub(super) fn measure(&self) -> Task<Message> {
        let id = self.main_window;
        window::size(id).map(move |size| Message::WindowResized(id, size))
    }

    pub(super) fn set_localizer(&mut self, localizer: Localizer) {
        right_click::name_field_commands(&localizer);
        self.localizer = localizer;
    }

    pub(super) fn change_appearance(&mut self, item: menu::Item) {
        match item {
            menu::Item::Brightness(brightness) => self.appearance.set_brightness(brightness),
            menu::Item::Scheme(scheme) => self.appearance.choose(scheme),
            menu::Item::Motion => self.appearance.set_motion(!self.appearance.motion()),
            menu::Item::Autosave => self.appearance.set_autosave(!self.appearance.autosave()),
            menu::Item::Language(language) => {
                self.appearance.set_language(language);
                self.set_localizer(self.appearance.localizer());
            }
            _ => {}
        }
    }

    pub(crate) fn follow_appearance(&mut self, appearance: &Appearance) {
        if appearance.vim() != self.vim.is_some() {
            self.vim = appearance.vim().then(Vim::default);
        }
        if appearance.language() != self.appearance.language() {
            self.set_localizer(appearance.localizer());
        }
        self.appearance = appearance.clone();
    }

    pub(crate) fn hand_over_queue(&mut self) -> (Option<PathBuf>, Vec<Entry>) {
        self.offline.hand_over()
    }

    pub(crate) fn take_over_queue(&mut self, file: Option<PathBuf>, entries: Vec<Entry>) {
        self.offline.take_over(file, entries);
    }

    /// Gets the texts that a closed window did not send.
    pub(crate) fn take_unsent_texts(&mut self) {
        if let Some(live) = &mut self.live {
            live.take_unsent_texts();
        }
    }

    pub(crate) fn release_scratchpad(&mut self) -> Option<PathBuf> {
        if self.in_scratchpad() {
            self.scratchpad.keep(&self.editor);
        }
        self.scratchpad.release()
    }

    pub(crate) fn take_scratchpad(&mut self, file: Option<PathBuf>) -> Task<Message> {
        self.scratchpad = Scratchpad::new(file);
        if !self.in_scratchpad() {
            return Task::none();
        }
        self.editor = Editor::new(&self.scratchpad.text());
        self.saved = self.editor.revision();
        self.scratchpad.mark_kept(&self.editor);
        self.request_compile()
    }

    pub(crate) fn input_subscription(&self) -> Subscription<Message> {
        let menu = if self.menu.is_some() {
            event::listen_with(menu::menu_key)
        } else {
            Subscription::none()
        };
        let dialog = if self.pending.is_some() {
            event::listen_with(unsaved::dialog_key)
        } else if self.search.is_some() {
            event::listen_with(search_everywhere::key).map(Message::Search)
        } else if let Some(keys) = self.form_keys() {
            keys
        } else if self.file_panel.is_busy() {
            event::listen_with(file_panel::panel_key).map(Message::Files)
        } else if self.index.is_renaming() {
            event::listen_with(index_panel::panel_key).map(Message::Index)
        } else if let Some(escape) = self.wiki_escape() {
            event::listen_with(escape)
        } else if self.beside.corrections.is_busy() {
            event::listen_with(corrections_panel::panel_key).map(Message::Corrections)
        } else if self.find.is_open() && self.menu.is_none() {
            event::listen_with(escape_key)
        } else {
            Subscription::none()
        };
        Subscription::batch([
            keyboard::listen().map(Message::Key),
            double_shift::taps().map(|()| Message::DoubleShift),
            event::listen_with(minimize_key),
            menu,
            dialog,
        ])
    }
}

fn minimize_key(event: iced::Event, _status: event::Status, window: window::Id) -> Option<Message> {
    let iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key,
        physical_key,
        modifiers,
        ..
    }) = event
    else {
        return None;
    };
    (cfg!(target_os = "macos")
        && modifiers == keyboard::Modifiers::LOGO
        && key.to_latin(physical_key) == Some('m'))
    .then_some(Message::Window(window, chrome::Action::Minimize))
}

#[cfg(test)]
mod tests {
    use super::super::send;
    use super::*;
    use crate::menu::Item;

    fn app() -> App {
        App::with_toolchains(LogStore::with_capacity(10), None)
    }

    #[test]
    fn command_m_minimizes_the_window_with_the_focus_on_macos() {
        use iced::keyboard::key::{Code, Physical};
        let id = window::Id::unique();
        let press = |modifiers| {
            let event = iced::Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Character("m".into()),
                modified_key: keyboard::Key::Character("m".into()),
                physical_key: Physical::Code(Code::KeyM),
                location: keyboard::Location::Standard,
                modifiers,
                text: None,
                repeat: false,
            });
            minimize_key(event, event::Status::Captured, id)
        };

        let message = press(keyboard::Modifiers::LOGO);
        assert_eq!(
            matches!(message, Some(Message::Window(window, chrome::Action::Minimize)) if window == id),
            cfg!(target_os = "macos")
        );
        assert!(press(keyboard::Modifiers::LOGO | keyboard::Modifiers::ALT).is_none());
        assert!(press(keyboard::Modifiers::empty()).is_none());
    }

    #[test]
    fn the_keys_change_the_size_of_the_interface() {
        use iced::keyboard::key::{Code, Physical};
        let mut app = app();
        let press = |key: &str| {
            Message::Key(keyboard::Event::KeyPressed {
                key: keyboard::Key::Character(key.into()),
                modified_key: keyboard::Key::Character(key.into()),
                physical_key: Physical::Code(Code::F24),
                location: keyboard::Location::Standard,
                modifiers: keyboard::Modifiers::COMMAND,
                text: None,
                repeat: false,
            })
        };

        for (key, percent) in [("=", 110), ("+", 125), ("-", 110)] {
            send(&mut app, press(key));
            assert_eq!(app.appearance.scale().percent(), percent, "{key}");
            assert!((presswork_ui::scale::scale() - app.scale()).abs() < f32::EPSILON);
        }
        for (typed, percent) in [(137, 137), (20, 75), (900, 200)] {
            send(&mut app, Message::MenuItem(Item::Size(typed)));
            assert_eq!(app.appearance.scale().percent(), percent);
            assert!((presswork_ui::scale::scale() - app.scale()).abs() < f32::EPSILON);
        }
        send(&mut app, Message::MenuItem(Item::UsualSize));
        assert_eq!(app.appearance.scale().percent(), 100);
        send(&mut app, Message::Measure);
    }

    #[test]
    fn new_window_and_quit_ask_the_windows() {
        let mut app = app();

        send(&mut app, Message::MenuItem(Item::NewWindow));
        assert_eq!(app.take_requests(), [Request::NewWindow]);

        send(&mut app, Message::MenuItem(Item::Quit));
        assert_eq!(app.take_requests(), [Request::QuitAll, Request::Close]);
    }

    #[test]
    fn the_scratchpad_of_another_window_is_not_opened_here() {
        let mut app = app();
        app.set_elsewhere(vec![Opened::Scratchpad]);

        send(&mut app, Message::OpenScratchpad);

        assert_eq!(app.take_requests(), [Request::Focus(Opened::Scratchpad)]);
    }

    #[test]
    fn each_state_of_the_window_listens_to_the_keys() {
        let mut app = app();
        let _ = app.start_window();
        let _ = app.input_subscription();
        for item in [Item::Settings, Item::Settings] {
            send(&mut app, Message::MenuItem(item));
            let _ = app.input_subscription();
        }
        send(&mut app, Message::ToggleMenu);
        let _ = app.input_subscription();
        send(&mut app, Message::CloseMenu);
        send(&mut app, Message::MenuItem(Item::Search));
        let _ = app.input_subscription();

        assert!(app.search.is_some());
    }

    #[test]
    fn a_window_with_the_scratchpad_file_gives_it_back_with_its_text() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("scratchpad.typ");
        std::fs::write(&file, "Kept text").unwrap();
        let mut app = app();

        let _ = app.take_scratchpad(Some(file.clone()));

        assert_eq!(app.holds(), [Opened::Scratchpad]);
        assert_eq!(app.editor.document().buffer().to_string(), "Kept text");
        assert_eq!(app.release_scratchpad(), Some(file));
        assert_eq!(app.holds(), Vec::<Opened>::new());
    }

    #[test]
    fn a_window_owns_its_main_window_and_its_preview() {
        let app = app();

        assert!(app.owns(app.main_window()));
        assert!(!app.owns(window::Id::unique()));
        assert_eq!(app.windows(), [app.main_window()]);
    }
}
