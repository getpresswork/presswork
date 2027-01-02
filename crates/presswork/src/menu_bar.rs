//! The menu bar at the top of the screen on macOS. The other systems have only the menu in the
//! window.

use crate::i18n::Localizer;
use crate::menu::Item;
use crate::release_name;

/// All commands for a server. A person sees only the ones that operate now.
const SERVER: [Item; 4] = [Item::Share, Item::Connect, Item::Account, Item::Admin];

/// A command that macOS does for each app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum System {
    About,
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Minimize,
    Zoom,
    AllToFront,
}

impl System {
    fn text_id(self) -> &'static str {
        match self {
            Self::About => "menu-bar-about",
            Self::Services => "menu-bar-services",
            Self::Hide => "menu-bar-hide",
            Self::HideOthers => "menu-bar-hide-others",
            Self::ShowAll => "menu-bar-show-all",
            Self::Undo => "menu-bar-undo",
            Self::Redo => "menu-bar-redo",
            Self::Cut => "menu-bar-cut",
            Self::Copy => "menu-bar-copy",
            Self::Paste => "menu-bar-paste",
            Self::SelectAll => "menu-bar-select-all",
            Self::Minimize => "window-minimize",
            Self::Zoom => "menu-bar-zoom",
            Self::AllToFront => "menu-bar-all-to-front",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Entry {
    Command(Item),
    System(System),
    Line,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Title {
    App,
    File,
    Edit,
    Format,
    Book,
    View,
    Window,
    Help,
}

impl Title {
    fn text_id(self) -> &'static str {
        match self {
            Self::App => "app-title",
            Self::File => "menu-bar-file",
            Self::Edit => "menu-bar-edit",
            Self::Format => "menu-bar-format",
            Self::Book => "menu-bar-book",
            Self::View => "menu-bar-view",
            Self::Window => "menu-bar-window",
            Self::Help => "menu-bar-help",
        }
    }
}

/// The menus from left to right. The server commands are different before and after the sign-in.
fn menus(server: &[Item]) -> Vec<(Title, Vec<Entry>)> {
    use Entry::{Command, Line, System as Of};

    vec![
        (
            Title::App,
            vec![
                Of(System::About),
                Line,
                Command(Item::Settings),
                Line,
                Of(System::Services),
                Line,
                Of(System::Hide),
                Of(System::HideOthers),
                Of(System::ShowAll),
                Line,
                Command(Item::Quit),
            ],
        ),
        (Title::File, file_menu(server)),
        (
            Title::Edit,
            vec![
                Of(System::Undo),
                Of(System::Redo),
                Line,
                Of(System::Cut),
                Of(System::Copy),
                Of(System::Paste),
                Of(System::SelectAll),
                Line,
                Command(Item::Find),
                Command(Item::Search),
            ],
        ),
        (
            Title::Format,
            vec![
                Command(Item::Bold),
                Command(Item::Italic),
                Line,
                Command(Item::Image),
                Command(Item::Table),
                Command(Item::Math),
                Line,
                Command(Item::Comment),
                Command(Item::RenameLabel),
                Command(Item::Index),
                Command(Item::Format),
            ],
        ),
        (
            Title::Book,
            vec![
                Command(Item::Details),
                Command(Item::Design),
                Command(Item::Cover),
                Command(Item::PythonCover),
                Line,
                Command(Item::LockPages),
                Command(Item::Tests),
                Line,
                Command(Item::Correction),
            ],
        ),
        (
            Title::View,
            vec![
                Command(Item::Larger),
                Command(Item::Smaller),
                Command(Item::UsualSize),
                Line,
                Command(Item::Focus),
                Command(Item::Logs),
            ],
        ),
        (
            Title::Window,
            vec![
                Of(System::Minimize),
                Of(System::Zoom),
                Line,
                Of(System::AllToFront),
            ],
        ),
        (
            Title::Help,
            vec![
                Command(Item::Documentation),
                Command(Item::Packages),
                Command(Item::Typst),
                Line,
                Command(Item::SupportBundle),
            ],
        ),
    ]
}

fn file_menu(server: &[Item]) -> Vec<Entry> {
    let mut entries = vec![
        Entry::Command(Item::NewProject),
        Entry::Command(Item::NewWindow),
        Entry::Command(Item::OpenFolder),
        Entry::Line,
        Entry::Command(Item::Close),
        Entry::Command(Item::Save),
        Entry::Line,
    ];
    entries.extend(server.iter().copied().map(Entry::Command));
    entries
}

fn commands(menus: &[(Title, Vec<Entry>)]) -> impl Iterator<Item = Item> {
    menus.iter().flat_map(|(_, entries)| {
        entries.iter().filter_map(|entry| match entry {
            Entry::Command(item) => Some(*item),
            Entry::System(_) | Entry::Line => None,
        })
    })
}

#[cfg(test)]
pub(crate) fn items(server: &[Item]) -> Vec<Item> {
    commands(&menus(server)).collect()
}

/// The text of a command, which in one case is different from the menu in the window.
fn text_id(item: Item) -> &'static str {
    match item {
        Item::Quit => "menu-bar-quit",
        other => other.text_id(),
    }
}

/// The keys of a command as the system reads them. The names of the keys are in English.
fn keys(item: Item, english: &Localizer) -> Option<String> {
    item.keys(english).map(|keys| keys.to_lowercase())
}

fn version(localizer: &Localizer) -> String {
    release_name::number(localizer, env!("CARGO_PKG_VERSION"))
}

#[cfg(target_os = "macos")]
pub(crate) use native::MenuBar;

#[cfg(target_os = "macos")]
mod native {
    use std::sync::Arc;

    use futures::channel::mpsc::{UnboundedReceiver, unbounded};
    use muda::{
        AboutMetadata, IsMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Result, Submenu,
    };

    use winit::platform::macos::{close_system_panel, give_menu_keys_to_window};

    use super::{
        Entry, Item, Localizer, SERVER, System, Title, commands, keys, menus, text_id, version,
    };
    use crate::i18n::Language;

    /// The menu bar that macOS shows now.
    #[derive(Default)]
    pub(crate) struct MenuBar {
        shown: Option<Shown>,
    }

    struct Shown {
        language: Language,
        server: Vec<Item>,
        rows: Vec<Row>,
        /// The menus operate only while this value exists.
        _menu: Menu,
    }

    struct Row {
        item: Item,
        entry: MenuItem,
        is_enabled: bool,
    }

    impl MenuBar {
        /// The commands that a person chooses in the menu bar.
        pub(crate) fn chosen() -> UnboundedReceiver<Item> {
            let (sender, receiver) = unbounded();
            MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
                let everything = menus(&SERVER);
                let chosen = commands(&everything).find(|item| event.id == item.text_id());
                // The window knows best what its keys do, for example Cmd+F in a source. Only a
                // window with a file closes the file first, so this command never uses the keys.
                let is_done = if chosen == Some(Item::Close) {
                    close_system_panel()
                } else {
                    give_menu_keys_to_window()
                };
                if is_done {
                    return;
                }
                if let Some(item) = chosen {
                    // The app does not receive commands after its end.
                    let _ = sender.unbounded_send(item);
                }
            })));
            receiver
        }

        /// Shows the menus with the commands that operate now. Call it on the main thread.
        pub(crate) fn show(
            &mut self,
            localizer: &Localizer,
            server: Vec<Item>,
            is_enabled: impl Fn(Item) -> bool,
        ) {
            let language = localizer.language();
            if let Some(shown) = &mut self.shown
                && shown.language == language
                && shown.server == server
            {
                for row in &mut shown.rows {
                    let enabled = is_enabled(row.item);
                    if enabled != row.is_enabled {
                        row.entry.set_enabled(enabled);
                        row.is_enabled = enabled;
                    }
                }
                return;
            }
            match build(localizer, &server, is_enabled) {
                Ok((menu, rows)) => {
                    self.shown = Some(Shown {
                        language,
                        server,
                        rows,
                        _menu: menu,
                    });
                }
                Err(error) => tracing::warn!(%error, "macOS did not accept the menu bar"),
            }
        }
    }

    fn build(
        localizer: &Localizer,
        server: &[Item],
        is_enabled: impl Fn(Item) -> bool,
    ) -> Result<(Menu, Vec<Row>)> {
        let english = Localizer::english();
        let menu = Menu::new();
        let mut rows = Vec::new();
        let mut named = Vec::new();
        for (title, entries) in menus(server) {
            let submenu = Submenu::new(localizer.text(title.text_id()), true);
            for entry in entries {
                match entry {
                    Entry::Command(item) => {
                        let enabled = is_enabled(item);
                        let text = localizer.text(text_id(item));
                        let entry = MenuItem::with_id(item.text_id(), text, enabled, None);
                        if let Some(keys) = keys(item, &english).and_then(|keys| keys.parse().ok())
                        {
                            entry.set_key_accelerator(Some(keys))?;
                        }
                        submenu.append(&entry)?;
                        rows.push(Row {
                            item,
                            entry,
                            is_enabled: enabled,
                        });
                    }
                    Entry::System(command) => submenu.append(&system(command, localizer))?,
                    Entry::Line => submenu.append(&PredefinedMenuItem::separator())?,
                }
            }
            menu.append(&submenu as &dyn IsMenuItem)?;
            named.push((title, submenu));
        }
        menu.init_for_nsapp();
        for (title, submenu) in named {
            match title {
                Title::Window => submenu.set_as_windows_menu_for_nsapp(),
                Title::Help => submenu.set_as_help_menu_for_nsapp(),
                Title::App
                | Title::File
                | Title::Edit
                | Title::Format
                | Title::Book
                | Title::View => {}
            }
        }
        Ok((menu, rows))
    }

    fn system(command: System, localizer: &Localizer) -> PredefinedMenuItem {
        let text = localizer.text(command.text_id());
        let text = Some(text.as_str());
        match command {
            System::About => {
                let about = AboutMetadata {
                    name: Some(localizer.text("app-title")),
                    version: Some(version(localizer)),
                    ..AboutMetadata::default()
                };
                PredefinedMenuItem::about(text, Some(about))
            }
            System::Services => PredefinedMenuItem::services(text),
            System::Hide => PredefinedMenuItem::hide(text),
            System::HideOthers => PredefinedMenuItem::hide_others(text),
            System::ShowAll => PredefinedMenuItem::show_all(text),
            System::Undo => PredefinedMenuItem::undo(text),
            System::Redo => PredefinedMenuItem::redo(text),
            System::Cut => PredefinedMenuItem::cut(text),
            System::Copy => PredefinedMenuItem::copy(text),
            System::Paste => PredefinedMenuItem::paste(text),
            System::SelectAll => PredefinedMenuItem::select_all(text),
            System::Minimize => PredefinedMenuItem::minimize(text),
            System::Zoom => PredefinedMenuItem::zoom(text),
            System::AllToFront => PredefinedMenuItem::bring_all_to_front(text),
        }
    }

    #[cfg(test)]
    mod tests {
        use muda::accelerator::KeyAccelerator;

        use super::*;

        #[test]
        fn macos_accepts_the_keys_of_each_command() {
            let english = Localizer::english();
            for item in commands(&menus(&[])) {
                if let Some(keys) = keys(item, &english) {
                    assert!(keys.parse::<KeyAccelerator>().is_ok(), "{item:?}: {keys}");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn each_command_is_in_the_menu_bar_one_time() {
        let menus = menus(&SERVER);
        let ids: Vec<&str> = commands(&menus).map(Item::text_id).collect();
        let different: BTreeSet<&str> = ids.iter().copied().collect();

        assert_eq!(ids.len(), different.len());
    }

    #[test]
    fn two_commands_do_not_have_the_same_keys() {
        let menus = menus(&SERVER);
        let english = Localizer::english();
        let all: Vec<String> = commands(&menus)
            .filter_map(|item| keys(item, &english))
            .collect();
        let different: BTreeSet<&String> = all.iter().collect();

        assert_eq!(all.len(), different.len());
    }

    #[test]
    fn each_text_of_the_menu_bar_is_in_the_messages() {
        let localizer = Localizer::english();
        for (title, entries) in menus(&SERVER) {
            let ids = entries.iter().filter_map(|entry| match entry {
                Entry::Command(item) => Some(text_id(*item)),
                Entry::System(command) => Some(command.text_id()),
                Entry::Line => None,
            });
            for id in ids.chain([title.text_id()]) {
                assert_ne!(localizer.text(id), id);
            }
        }
    }

    #[test]
    fn the_file_menu_has_the_server_commands_that_operate_now() {
        let menus = menus(&[Item::Connect]);
        let (_, file) = &menus[1];

        assert_eq!(file.last(), Some(&Entry::Command(Item::Connect)));
        assert!(!file.contains(&Entry::Command(Item::Account)));
    }

    #[test]
    fn a_menu_does_not_start_or_end_with_a_line() {
        for (title, entries) in menus(&[Item::Connect]) {
            assert_ne!(entries.first(), Some(&Entry::Line), "{title:?}");
            assert_ne!(entries.last(), Some(&Entry::Line), "{title:?}");
        }
    }

    #[test]
    fn the_version_is_short() {
        assert!(!version(&Localizer::english()).contains('-'));
    }
}
