use std::path::{Path, PathBuf};

use iced::widget::space;
use iced::{Element, Subscription, Task, Theme, window};
use presswork_log::LogStore;
use presswork_typst::TriedPackage;

use crate::app::{self, App};
use crate::files;
use crate::i18n::Localizer;
use crate::instance;
#[cfg(any(target_os = "macos", test))]
use crate::menu::Item;
#[cfg(target_os = "macos")]
use crate::menu_bar::MenuBar;
use crate::open_windows::{OpenWindow, OpenWindows, Shown};
use crate::splash::Splash;
use crate::start::{self, Start};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Opened {
    Project(PathBuf),
    Scratchpad,
}

impl Opened {
    pub(crate) fn is_project(&self, root: &Path) -> bool {
        match self {
            Self::Project(open) => files::is_same_folder(open, root),
            Self::Scratchpad => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Request {
    NewWindow,
    Close,
    QuitAll,
    Focus(Opened),
    /// Shows a project in its window, or in a new one.
    Show(Shown),
    /// A book shows the draft of a package.
    Try(Shown, TriedPackage),
    /// The files of a draft changed on the disk.
    DraftSaved(PathBuf),
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    App(u32, Box<app::Message>),
    Focused(window::Id),
    /// The splash screen was there long enough, so the window can open.
    Open(u32),
    Instance(instance::Request),
    #[cfg(any(target_os = "macos", test))]
    Menu(Item),
    KeepOpen,
    Drawn,
}

struct Slot {
    key: u32,
    app: App,
}

pub(crate) struct Windows {
    slots: Vec<Slot>,
    next: u32,
    focused: Option<window::Id>,
    store: LogStore,
    make: fn(LogStore) -> App,
    open: OpenWindows,
    splash: Option<Splash>,
    /// The windows of the last session that open behind the window of the asked path.
    behind: Vec<u32>,
    #[cfg(target_os = "macos")]
    menu_bar: MenuBar,
}

impl Windows {
    pub(crate) fn new(first: App, store: LogStore, make: fn(LogStore) -> App) -> Self {
        Self {
            slots: vec![Slot { key: 0, app: first }],
            next: 1,
            focused: None,
            store,
            make,
            open: OpenWindows::default(),
            splash: None,
            behind: Vec::new(),
            #[cfg(target_os = "macos")]
            menu_bar: MenuBar::default(),
        }
    }

    /// The splash screen closes after the first window of the app is on the screen.
    pub(crate) fn keep_splash(&mut self, splash: Option<Splash>) {
        self.splash = splash;
    }

    /// Shows the names of the things that load after the start of the windows.
    pub(crate) fn tell_splash(&mut self) {
        let Some(splash) = &mut self.splash else {
            return;
        };
        let texts = self
            .slots
            .first()
            .map_or_else(Localizer::english, |slot| slot.app.localizer());
        let projects: Vec<&str> = self
            .slots
            .iter()
            .filter_map(|slot| slot.app.project_name())
            .collect();
        for name in &projects {
            splash.say(name);
        }
        splash.say(&texts.text("splash-dictionaries"));
        if !projects.is_empty() {
            splash.say(&texts.text("splash-pages"));
        }
    }

    pub(crate) fn open_first_window(&mut self) -> Task<Message> {
        self.open_main_window(0)
    }

    /// A window can cover the splash screen, so it waits until the splash screen was there
    /// long enough. Everything else loads in the meantime, also a project from the Finder, and
    /// the window opens at the place of that project.
    fn open_main_window(&mut self, key: u32) -> Task<Message> {
        match &self.splash {
            Some(splash) => Task::perform(splash.held(), move |()| Message::Open(key)),
            None => self.open_now(key),
        }
    }

    fn open_now(&mut self, key: u32) -> Task<Message> {
        // In the center, a second window hides the first one.
        let position = if key == 0 {
            window::Position::Centered
        } else {
            window::Position::Default
        };
        let opened = self.call(key, |app| app.open_main_window(position));
        if !self.leaves_front(key) {
            return opened;
        }
        // A new window opens in front. The person asked for the first window.
        match self.slots.first() {
            Some(first) => opened.chain(window::gain_focus(first.app.main_window())),
            None => opened,
        }
    }

    /// Whether the window is one of the last session, which opens behind the asked one.
    fn leaves_front(&mut self, key: u32) -> bool {
        let before = self.behind.len();
        self.behind.retain(|behind| *behind != key);
        self.behind.len() < before
    }

    pub(crate) fn start(&mut self, start: Option<Start>, file: Option<PathBuf>) -> Task<Message> {
        let (open, mut before) = OpenWindows::load(file);
        self.open = open;
        let first = if let Some(start) = &start {
            before.retain(|window| window.shown != Shown::Home);
            before
                .iter()
                .position(|window| window.has_project_of(start))
                .map(|index| before.remove(index))
        } else if before.is_empty() {
            None
        } else {
            Some(before.remove(0))
        };
        let mut tasks = Vec::new();
        match (first, &start) {
            (Some(window), _) => tasks.push(self.call(0, |app| app.reopen(window))),
            (None, None) => tasks.push(self.call(0, App::request_compile)),
            (None, Some(_)) => {}
        }
        let asked = start.is_some();
        if let Some(start) = start {
            tasks.push(self.call(0, |app| app.open_at_start(start)));
        }
        for window in before {
            if asked {
                self.behind.push(self.next);
            }
            tasks.push(self.open_window(Some(window)));
        }
        Task::batch(tasks)
    }

    pub(crate) fn wrap(key: u32, task: Task<app::Message>) -> Task<Message> {
        task.map(move |message| Message::App(key, Box::new(message)))
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        #[cfg(target_os = "macos")]
        self.show_menu_bar();
        Task::batch([task, self.keep_open_later()])
    }

    /// The menu bar has the commands of the window with the focus.
    #[cfg(target_os = "macos")]
    fn show_menu_bar(&mut self) {
        // macOS permits a menu only on the main thread, and a test runs on a different one.
        if cfg!(test) {
            return;
        }
        let active = self.active();
        let Some(slot) = self.slots.iter().find(|slot| Some(slot.key) == active) else {
            return;
        };
        let app = &slot.app;
        self.menu_bar
            .show(&app.localizer(), app.server_items(), |item| {
                app.offers(item)
            });
    }

    #[cfg(any(target_os = "macos", test))]
    fn menu_command(&mut self, item: Item) -> Task<Message> {
        let Some(key) = self.active() else {
            return Task::none();
        };
        let beside = self.focused.filter(|id| {
            self.owner(*id)
                .is_some_and(|slot| slot.app.main_window() != *id)
        });
        let message = match (item, beside) {
            (Item::Close, Some(id)) => app::Message::Window(id, crate::chrome::Action::Close),
            _ => app::Message::MenuItem(item),
        };
        self.call(key, |app| app.update(message))
    }

    fn keep_open_later(&mut self) -> Task<Message> {
        if self.open.waits() {
            return Task::none();
        }
        let now = self.open_windows();
        self.open.wait_for(&now).map_or_else(Task::none, |pause| {
            Task::perform(async move { tokio::time::sleep(pause).await }, |()| {
                Message::KeepOpen
            })
        })
    }

    fn open_windows(&self) -> Vec<OpenWindow> {
        self.slots
            .iter()
            .map(|slot| slot.app.open_window())
            .collect()
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::App(key, message) => self.call(key, |app| app.update(*message)),
            Message::Focused(id) => {
                self.focused = Some(id);
                match self.active() {
                    Some(key) => self.call(key, |app| app.update(app::Message::Focused)),
                    None => Task::none(),
                }
            }
            Message::KeepOpen => {
                for slot in &mut self.slots {
                    slot.app.keep_place();
                }
                let now = self.open_windows();
                self.open.keep(now);
                Task::none()
            }
            Message::Open(key) => self.open_now(key),
            Message::Drawn => {
                self.splash = None;
                Task::none()
            }
            Message::Instance(request) => match self.holder(&request).or_else(|| self.active()) {
                Some(key) => self.call(key, |app| app.update(app::Message::Instance(request))),
                None => Task::none(),
            },
            #[cfg(any(target_os = "macos", test))]
            Message::Menu(item) => self.menu_command(item),
        }
    }

    pub(crate) fn view(&self, id: window::Id) -> Element<'_, Message> {
        match self.slots.iter().find(|slot| slot.app.owns(id)) {
            Some(slot) => {
                let key = slot.key;
                slot.app
                    .view_window(id)
                    .map(move |message| Message::App(key, Box::new(message)))
            }
            None => space().into(),
        }
    }

    pub(crate) fn title(&self, id: window::Id) -> String {
        self.owner(id)
            .map_or_else(String::new, |slot| slot.app.window_title(id))
    }

    pub(crate) fn theme(&self, id: window::Id) -> Theme {
        self.owner(id)
            .or_else(|| self.slots.first())
            .map_or(Theme::Light, |slot| slot.app.window_theme(id))
    }

    pub(crate) fn scale_factor(&self, id: window::Id) -> f32 {
        self.owner(id)
            .or_else(|| self.slots.first())
            .map_or(1.0, |slot| slot.app.scale())
    }

    pub(crate) fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions: Vec<Subscription<Message>> = self
            .slots
            .iter()
            .map(|slot| slot.app.subscription().with(slot.key).map(slot_message))
            .collect();
        if let Some(slot) = self
            .active()
            .and_then(|key| self.slots.iter().find(|slot| slot.key == key))
        {
            subscriptions.push(
                slot.app
                    .input_subscription()
                    .with(slot.key)
                    .map(slot_message),
            );
        }
        subscriptions.push(window::events().filter_map(focus_event));
        if self.splash.is_some() {
            subscriptions.push(window::frames().map(|_| Message::Drawn));
        }
        Subscription::batch(subscriptions)
    }

    fn owner(&self, id: window::Id) -> Option<&Slot> {
        self.slots.iter().find(|slot| slot.app.owns(id))
    }

    fn holder(&self, request: &instance::Request) -> Option<u32> {
        let instance::Request::Open(path) = request else {
            return None;
        };
        let (Start::Folder(root) | Start::File { root, .. }) = start::target(path, Path::new(""))
        else {
            return None;
        };
        self.slots
            .iter()
            .find(|slot| slot.app.holds().iter().any(|held| held.is_project(&root)))
            .map(|slot| slot.key)
    }

    pub(crate) fn first(&mut self) -> &mut App {
        &mut self.slots[0].app
    }

    fn active(&self) -> Option<u32> {
        self.focused
            .and_then(|id| self.owner(id))
            .or_else(|| self.slots.last())
            .map(|slot| slot.key)
    }

    fn call(
        &mut self,
        key: u32,
        run: impl FnOnce(&mut App) -> Task<app::Message>,
    ) -> Task<Message> {
        let elsewhere: Vec<Opened> = self
            .slots
            .iter()
            .filter(|slot| slot.key != key)
            .flat_map(|slot| slot.app.holds())
            .collect();
        let Some(slot) = self.slots.iter_mut().find(|slot| slot.key == key) else {
            return Task::none();
        };
        slot.app.set_elsewhere(elsewhere);
        let before = slot.app.appearance().clone();
        let task = Self::wrap(key, run(&mut slot.app));
        let requests = slot.app.take_requests();
        let after = slot.app.appearance().clone();
        let mut tasks = vec![task];
        if after != before {
            for other in self.slots.iter_mut().filter(|slot| slot.key != key) {
                other.app.follow_appearance(&after);
                if after.scale() != before.scale() {
                    tasks.push(Self::wrap(other.key, other.app.scaled()));
                }
            }
        }
        for request in requests {
            tasks.push(self.request(key, request));
        }
        Task::batch(tasks)
    }

    fn request(&mut self, key: u32, request: Request) -> Task<Message> {
        match request {
            Request::NewWindow => self.open_window(None),
            Request::Close => self.close(key),
            Request::QuitAll => {
                let others: Vec<u32> = self
                    .slots
                    .iter()
                    .map(|slot| slot.key)
                    .filter(|other| *other != key)
                    .collect();
                Task::batch(
                    others
                        .into_iter()
                        .map(|other| self.call(other, App::quit_window)),
                )
            }
            Request::Focus(Opened::Project(root)) => self
                .slots
                .iter()
                .find(|slot| slot.app.holds().iter().any(|held| held.is_project(&root)))
                .map_or_else(Task::none, |slot| {
                    window::gain_focus(slot.app.main_window())
                }),
            Request::Focus(Opened::Scratchpad) => self.share_scratchpad(key),
            Request::Show(shown) => self.show(shown).1,
            Request::Try(book, package) => {
                let (key, shown) = self.show(book.clone());
                let tried = self.call(key, |app| app.try_package(book, package));
                Task::batch([shown, tried])
            }
            Request::DraftSaved(folder) => {
                let books: Vec<u32> = self
                    .slots
                    .iter()
                    .filter(|slot| slot.app.tries(&folder))
                    .map(|slot| slot.key)
                    .collect();
                let compiled = books
                    .into_iter()
                    .map(|key| self.call(key, App::request_compile));
                Task::batch(compiled)
            }
        }
    }

    fn show(&mut self, shown: Shown) -> (u32, Task<Message>) {
        if let Some(slot) = self.slots.iter().find(|slot| slot.app.is_shown(&shown)) {
            return (slot.key, window::gain_focus(slot.app.main_window()));
        }
        let key = self.next;
        (key, self.open_window(Some(OpenWindow::of(shown))))
    }

    fn share_scratchpad(&mut self, key: u32) -> Task<Message> {
        let Some(holder) = self
            .slots
            .iter()
            .find(|slot| slot.key != key && slot.app.holds().contains(&Opened::Scratchpad))
            .map(|slot| (slot.key, slot.app.in_scratchpad(), slot.app.main_window()))
        else {
            return Task::none();
        };
        let (holder, showing, main) = holder;
        if showing {
            let open = self.call(holder, |app| app.update(app::Message::OpenScratchpad));
            return Task::batch([window::gain_focus(main), open]);
        }
        let file = self
            .slots
            .iter_mut()
            .find(|slot| slot.key == holder)
            .and_then(|slot| slot.app.release_scratchpad());
        let taken = self.call(key, |app| app.take_scratchpad(file));
        let open = self.call(key, |app| app.update(app::Message::OpenScratchpad));
        Task::batch([taken, open])
    }

    fn open_window(&mut self, before: Option<OpenWindow>) -> Task<Message> {
        let key = self.next;
        self.next += 1;
        let app = (self.make)(self.store.clone());
        let signed_in = self.slots.iter().find_map(|slot| slot.app.connection());
        self.slots.push(Slot { key, app });
        let opened = before.map_or_else(Task::none, |window| {
            self.call(key, |app| app.reopen(window))
        });
        let connected = signed_in.map_or_else(Task::none, |connection| {
            self.call(key, |app| app.use_connection(connection))
        });
        let started = self.call(key, App::start_window);
        let shown = self.open_main_window(key);
        Task::batch([opened, connected, started, shown])
    }

    fn close(&mut self, key: u32) -> Task<Message> {
        let Some(index) = self.slots.iter().position(|slot| slot.key == key) else {
            return Task::none();
        };
        let mut slot = self.slots.remove(index);
        let mut tasks: Vec<Task<Message>> =
            slot.app.windows().into_iter().map(window::close).collect();
        let (file, entries) = slot.app.hand_over_queue();
        let scratchpad = slot.app.release_scratchpad();
        drop(slot);
        if let Some(heir) = self.slots.first_mut() {
            heir.app.take_over_queue(file, entries);
            heir.app.take_unsent_texts();
            if scratchpad.is_some() {
                tasks.push(Self::wrap(heir.key, heir.app.take_scratchpad(scratchpad)));
            }
        } else {
            self.open.keep(Vec::new());
            tasks.push(iced::exit());
        }
        Task::batch(tasks)
    }

    #[cfg(test)]
    fn keys(&self) -> Vec<u32> {
        self.slots.iter().map(|slot| slot.key).collect()
    }

    #[cfg(test)]
    fn app(&self, key: u32) -> &App {
        &self.slots.iter().find(|slot| slot.key == key).unwrap().app
    }
}

fn slot_message((key, message): (u32, app::Message)) -> Message {
    Message::App(key, Box::new(message))
}

fn focus_event((id, event): (window::Id, window::Event)) -> Option<Message> {
    matches!(event, window::Event::Focused).then_some(Message::Focused(id))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::appearance::Brightness;
    use crate::chrome;
    use crate::saved_session::SavedSession;

    fn test_app(store: LogStore) -> App {
        App::with_toolchains(store, None)
    }

    fn windows() -> Windows {
        let store = LogStore::with_capacity(10);
        Windows::new(test_app(store.clone()), store, test_app)
    }

    fn send(windows: &mut Windows, key: u32, message: app::Message) {
        let _ = windows.update(Message::App(key, Box::new(message)));
    }

    fn book() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"Book\"\n",
        )
        .unwrap();
        fs::write(folder.path().join("main.typ"), "= Book").unwrap();
        folder
    }

    #[test]
    fn a_window_opens_only_after_the_splash_screen_was_there_long_enough() {
        let mut windows = windows();
        windows.keep_splash(Some(Splash::empty()));
        let waits = windows.app(0).main_window();

        let _ = windows.open_first_window();
        assert_eq!(windows.app(0).main_window(), waits);

        let _ = windows.update(Message::Open(0));
        assert_ne!(windows.app(0).main_window(), waits);
    }

    #[test]
    fn new_window_adds_a_window_with_its_own_key() {
        let mut windows = windows();

        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));
        send(&mut windows, 1, app::Message::MenuItem(Item::NewWindow));

        assert_eq!(windows.keys(), [0, 1, 2]);
    }

    #[test]
    fn a_command_of_the_menu_bar_goes_to_the_window_with_the_focus() {
        let mut windows = windows();
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));
        let first = windows.app(0).main_window();
        let _ = windows.update(Message::Focused(first));

        let _ = windows.update(Message::Menu(Item::Close));

        assert_eq!(windows.keys(), [1]);
    }

    #[test]
    fn close_in_the_menu_bar_keeps_the_project_of_a_preview_window() {
        let mut windows = windows();
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));
        let detach = presswork_preview::Action::Detach;
        send(&mut windows, 0, app::Message::Preview(detach));
        let preview = windows.app(0).preview_window().unwrap();
        let _ = windows.update(Message::Focused(preview));

        let _ = windows.update(Message::Menu(Item::Close));

        assert_eq!(windows.keys(), [0, 1]);
    }

    #[test]
    fn a_new_window_uses_the_sign_in_of_the_open_one() {
        let mut windows = windows();
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));
        assert!(windows.app(1).connection().is_none());
        let kept = SavedSession {
            server: "http://127.0.0.1:9".to_owned(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        };
        send(&mut windows, 0, app::Message::SessionLoaded(Some(kept)));

        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));

        let connection = windows.app(2).connection().unwrap();
        assert_eq!(connection.user_name, "Ann");
    }

    #[test]
    fn a_close_request_of_the_desktop_closes_only_its_window() {
        let mut windows = windows();
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));
        let target = windows.app(1).main_window();

        for key in [0, 1] {
            let request = app::Message::Window(target, chrome::Action::Close);
            send(&mut windows, key, request);
        }

        assert_eq!(windows.keys(), [0]);
    }

    #[test]
    fn closing_a_window_removes_only_that_window() {
        let mut windows = windows();
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));
        let main = windows.app(1).main_window();

        send(
            &mut windows,
            1,
            app::Message::Window(main, chrome::Action::Close),
        );

        assert_eq!(windows.keys(), [0]);
    }

    #[test]
    fn quit_closes_each_window_without_changes() {
        let mut windows = windows();
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));

        send(&mut windows, 1, app::Message::MenuItem(Item::Quit));

        assert_eq!(windows.keys(), Vec::<u32>::new());
    }

    #[test]
    fn a_project_that_is_open_in_a_window_does_not_open_in_another() {
        let folder = book();
        let mut windows = windows();
        let root = folder.path().to_path_buf();
        send(
            &mut windows,
            0,
            app::Message::FolderPicked(Some(root.clone())),
        );
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));

        send(&mut windows, 1, app::Message::FolderPicked(Some(root)));

        assert_eq!(windows.app(0).holds().len(), 1);
        assert_eq!(windows.app(1).holds(), Vec::<Opened>::new());
    }

    #[test]
    fn a_book_tries_a_draft_in_its_own_window_or_in_a_new_one() {
        let (folder, draft) = (book(), tempfile::tempdir().unwrap());
        let mut windows = windows();
        let ask = |windows: &mut Windows| {
            let package = TriedPackage {
                name: "paper".to_owned(),
                folder: draft.path().to_path_buf(),
            };
            let shown = Shown::Folder(folder.path().to_path_buf());
            let _ = windows.request(0, Request::Try(shown, package));
        };

        ask(&mut windows);
        ask(&mut windows);

        assert_eq!(windows.keys(), [0, 1]);
        assert!(windows.app(1).tries(draft.path()));
        assert!(!windows.app(0).tries(draft.path()));
        let _ = windows.request(0, Request::DraftSaved(draft.path().to_path_buf()));
        assert!(windows.app(1).tries(draft.path()));
    }

    fn start(windows: &mut Windows, path: &Path) {
        let request = instance::Request::Open(path.to_path_buf());
        let _ = windows.update(Message::Instance(request));
    }

    #[test]
    fn a_file_from_another_start_opens_in_the_window_of_its_project() {
        let (first, second) = (book(), book());
        fs::write(first.path().join("notes.typ"), "Notes.").unwrap();
        let mut windows = windows();
        for (key, folder) in [(0, &first), (1, &second)] {
            let root = folder.path().to_path_buf();
            send(&mut windows, key, app::Message::FolderPicked(Some(root)));
            send(&mut windows, key, app::Message::MenuItem(Item::NewWindow));
        }
        let typed = presswork_editor::Action::Insert("Mine. ".to_owned());
        send(&mut windows, 0, app::Message::Editor(typed));

        start(&mut windows, &first.path().join("notes.typ"));

        let main = |key: u32| windows.title(windows.app(key).main_window());
        assert_eq!(main(0), "notes.typ · Book – Presswork");
        assert_eq!(main(1), "main.typ · Book – Presswork");
        assert_eq!(main(2), "Presswork");
        start(&mut windows, first.path());
        start(&mut windows, &first.path().join("main.typ"));
        let undo = presswork_editor::Action::Undo;
        send(&mut windows, 0, app::Message::Editor(undo));
        assert_eq!(windows.app(0).text(), "= Book");
    }

    #[test]
    fn a_project_from_another_start_opens_in_the_focused_window() {
        let (first, second) = (book(), book());
        let mut windows = windows();
        let root = first.path().to_path_buf();
        send(&mut windows, 0, app::Message::FolderPicked(Some(root)));

        start(&mut windows, &second.path().join("main.typ"));

        assert!(windows.app(0).holds()[0].is_project(second.path()));
        start(&mut windows, &second.path().join("gone.typ"));
        assert!(windows.app(0).holds()[0].is_project(second.path()));
    }

    fn started(start: Option<Start>, file: &Path) -> Windows {
        let mut windows = windows();
        let _ = windows.start(start, Some(file.to_path_buf()));
        windows
    }

    fn two_books(file: &Path, first: &Path, second: &Path) {
        let mut windows = started(None, file);
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));
        for (key, folder) in [(0, first), (1, second)] {
            let root = folder.to_path_buf();
            send(&mut windows, key, app::Message::FolderPicked(Some(root)));
        }
        let _ = windows.update(Message::KeepOpen);
    }

    #[test]
    fn after_a_sudden_stop_the_same_windows_open_again() {
        let (first, second, data) = (book(), book(), tempfile::tempdir().unwrap());
        let file = data.path().join("open.json");
        two_books(&file, first.path(), second.path());

        let windows = started(None, &file);

        assert_eq!(windows.keys(), [0, 1]);
        assert!(windows.app(0).holds()[0].is_project(first.path()));
        assert!(windows.app(1).holds()[0].is_project(second.path()));
        assert_eq!(started(None, &file).keys(), [0]);
    }

    #[test]
    fn a_start_with_a_faulty_project_file_shows_the_fault() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("presswork.toml"), "name = \"Harbor\"\n").unwrap();
        let data = tempfile::tempdir().unwrap();

        let path = start::target(folder.path(), Path::new(""));
        let windows = started(Some(path), &data.path().join("open.json"));

        let app = windows.app(0);
        assert!(
            iced_test::simulator(app.view())
                .find("Open presswork.toml")
                .is_ok()
        );
    }

    #[test]
    fn after_a_sudden_stop_the_asked_book_stays_in_front() {
        let (first, second, third) = (book(), book(), book());
        let data = tempfile::tempdir().unwrap();
        let file = data.path().join("open.json");
        two_books(&file, first.path(), second.path());
        let asked = start::target(third.path(), Path::new(""));

        let mut windows = started(Some(asked), &file);

        // Without a splash screen, each window of the last session opened and went behind.
        assert_eq!(windows.keys(), [0, 1, 2]);
        assert!(windows.app(0).holds()[0].is_project(third.path()));
        assert_eq!(windows.behind.len(), 0);
        windows.behind = vec![1, 2];
        assert!(windows.leaves_front(1));
        assert!(!windows.leaves_front(1));
        assert!(!windows.leaves_front(0));
        assert_eq!(windows.behind, vec![2]);
    }

    #[test]
    fn without_an_asked_path_no_window_goes_behind() {
        let (first, second, data) = (book(), book(), tempfile::tempdir().unwrap());
        let file = data.path().join("open.json");
        two_books(&file, first.path(), second.path());

        let windows = started(None, &file);

        assert_eq!(windows.behind.len(), 0);
    }

    #[test]
    fn after_a_sudden_stop_a_path_opens_next_to_the_other_windows() {
        let (first, second, third) = (book(), book(), book());
        fs::write(second.path().join("notes.typ"), "Notes.").unwrap();
        let data = tempfile::tempdir().unwrap();
        let file = data.path().join("open.json");
        let path = |folder: &tempfile::TempDir, name: &str| {
            Some(start::target(&folder.path().join(name), Path::new("")))
        };

        two_books(&file, first.path(), second.path());
        let windows = started(path(&second, "notes.typ"), &file);
        assert_eq!(windows.keys(), [0, 1]);
        assert_eq!(windows.app(0).text(), "Notes.");
        assert!(windows.app(1).holds()[0].is_project(first.path()));

        two_books(&file, first.path(), second.path());
        let windows = started(path(&third, "main.typ"), &file);
        assert_eq!(windows.keys(), [0, 1, 2]);
        assert!(windows.app(0).holds()[0].is_project(third.path()));
    }

    #[test]
    fn after_the_last_window_closes_the_next_start_shows_home() {
        let (first, second, data) = (book(), book(), tempfile::tempdir().unwrap());
        let file = data.path().join("open.json");
        two_books(&file, first.path(), second.path());
        let mut windows = started(None, &file);
        let _ = windows.update(Message::KeepOpen);
        assert!(file.exists());

        send(&mut windows, 0, app::Message::MenuItem(Item::Quit));

        assert_eq!(windows.keys(), Vec::<u32>::new());
        assert!(!file.exists());
    }

    #[test]
    fn the_input_goes_to_the_focused_window() {
        let mut windows = windows();
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));
        assert_eq!(windows.active(), Some(1));

        let first = windows.app(0).main_window();
        let _ = windows.update(Message::Focused(first));

        assert_eq!(windows.active(), Some(0));
    }

    #[test]
    fn a_change_of_the_appearance_goes_to_each_window() {
        let mut windows = windows();
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));

        send(
            &mut windows,
            1,
            app::Message::MenuItem(Item::Brightness(Brightness::Dark)),
        );

        assert_eq!(windows.app(0).appearance().brightness(), Brightness::Dark);
        send(&mut windows, 1, app::Message::MenuItem(Item::Larger));
        let main = windows.app(0).main_window();
        assert!((windows.scale_factor(main) - 1.1).abs() < 0.001);
        assert!((windows.scale_factor(window::Id::unique()) - 1.1).abs() < 0.001);
    }

    #[test]
    fn each_window_shows_only_its_own_windows() {
        let mut windows = windows();
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));
        let second = windows.app(1).main_window();

        assert!(windows.owner(second).is_some_and(|slot| slot.key == 1));
        assert!(windows.owner(window::Id::unique()).is_none());
    }

    fn with_scratchpad(windows: &mut Windows, folder: &tempfile::TempDir) {
        let file = folder.path().join("scratchpad.typ");
        fs::write(&file, "Kept text").unwrap();
        let _ = windows.slots[0].app.take_scratchpad(Some(file));
    }

    #[test]
    fn the_scratchpad_opens_in_the_window_that_shows_it() {
        let data = tempfile::tempdir().unwrap();
        let mut windows = windows();
        with_scratchpad(&mut windows, &data);
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));

        send(&mut windows, 1, app::Message::OpenScratchpad);

        assert_eq!(windows.app(0).holds(), [Opened::Scratchpad]);
        assert_eq!(windows.app(1).holds(), Vec::<Opened>::new());
    }

    #[test]
    fn the_scratchpad_moves_to_a_window_when_its_holder_shows_a_project() {
        let data = tempfile::tempdir().unwrap();
        let folder = book();
        let mut windows = windows();
        with_scratchpad(&mut windows, &data);
        send(
            &mut windows,
            0,
            app::Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));

        send(&mut windows, 1, app::Message::OpenScratchpad);

        assert!(!windows.app(0).holds().contains(&Opened::Scratchpad));
        assert_eq!(windows.app(1).holds(), [Opened::Scratchpad]);
    }

    #[test]
    fn a_closed_window_gives_its_scratchpad_to_a_window_that_stays() {
        let data = tempfile::tempdir().unwrap();
        let mut windows = windows();
        with_scratchpad(&mut windows, &data);
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));
        let first = windows.app(0).main_window();

        send(
            &mut windows,
            0,
            app::Message::Window(first, chrome::Action::Close),
        );

        assert_eq!(windows.keys(), [1]);
        assert_eq!(windows.app(1).holds(), [Opened::Scratchpad]);
    }

    #[test]
    fn a_request_of_another_start_goes_to_the_active_window() {
        let mut windows = windows();
        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));

        let _ = windows.update(Message::Instance(instance::Request::Show));

        assert_eq!(windows.keys(), [0, 1]);
        assert_eq!(windows.active(), Some(1));
    }

    #[test]
    fn an_unknown_window_gets_an_empty_view_and_the_first_theme() {
        let mut windows = windows();
        send(
            &mut windows,
            0,
            app::Message::MenuItem(Item::Brightness(Brightness::Dark)),
        );
        let unknown = window::Id::unique();
        let main = windows.app(0).main_window();

        assert_eq!(windows.title(unknown), "");
        assert_eq!(windows.title(main), windows.app(0).window_title(main));
        assert_eq!(windows.theme(unknown), windows.app(0).window_theme(main));
        let _ = windows.view(unknown);
        let _ = windows.view(main);
        let _ = windows.subscription();
    }

    #[test]
    fn a_project_path_matches_the_same_folder_only() {
        let folder = book();
        let other = book();
        let open = Opened::Project(folder.path().to_path_buf());

        assert!(open.is_project(folder.path()));
        assert!(!open.is_project(other.path()));
        assert!(!Opened::Scratchpad.is_project(folder.path()));
    }
}
