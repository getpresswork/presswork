use std::path::{Path, PathBuf};

use iced::widget::space;
use iced::{Element, Subscription, Task, Theme, window};
use presswork_log::LogStore;

use crate::app::{self, App};
use crate::files;
use crate::instance;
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
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    App(u32, Box<app::Message>),
    Focused(window::Id),
    Instance(instance::Request),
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
}

impl Windows {
    pub(crate) fn new(first: App, store: LogStore, make: fn(LogStore) -> App) -> Self {
        Self {
            slots: vec![Slot { key: 0, app: first }],
            next: 1,
            focused: None,
            store,
            make,
        }
    }

    pub(crate) fn wrap(key: u32, task: Task<app::Message>) -> Task<Message> {
        task.map(move |message| Message::App(key, Box::new(message)))
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::App(key, message) => self.call(key, |app| app.update(*message)),
            Message::Focused(id) => {
                self.focused = Some(id);
                match self.active() {
                    Some(key) => self.call(key, |app| app.update(app::Message::Focused)),
                    None => Task::none(),
                }
            }
            Message::Instance(request) => match self.holder(&request).or_else(|| self.active()) {
                Some(key) => self.call(key, |app| app.update(app::Message::Instance(request))),
                None => Task::none(),
            },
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
            Request::NewWindow => self.open_window(),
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
        }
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

    fn open_window(&mut self) -> Task<Message> {
        let key = self.next;
        self.next += 1;
        let mut app = (self.make)(self.store.clone());
        let started = app.start_window();
        self.slots.push(Slot { key, app });
        Self::wrap(key, started)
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
        match self.slots.first_mut() {
            Some(heir) => {
                heir.app.take_over_queue(file, entries);
                if scratchpad.is_some() {
                    tasks.push(Self::wrap(heir.key, heir.app.take_scratchpad(scratchpad)));
                }
            }
            None => tasks.push(iced::exit()),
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
    use crate::menu::Item;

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
    fn new_window_adds_a_window_with_its_own_key() {
        let mut windows = windows();

        send(&mut windows, 0, app::Message::MenuItem(Item::NewWindow));
        send(&mut windows, 1, app::Message::MenuItem(Item::NewWindow));

        assert_eq!(windows.keys(), [0, 1, 2]);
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
