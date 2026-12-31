use iced::alignment::{Horizontal, Vertical};
use iced::keyboard::{self, key};
use iced::widget::{
    Row, button, column, container, mouse_area, opaque, pin, row, rule, space, stack,
};
use iced::{Element, Event, Fill, Padding, event, window};
use presswork_ui::entrance::{Ground, entrance};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::theme::Scheme;
use presswork_ui::widget::text;
use presswork_ui::{font_size, size, space as gap, style};

use crate::app::Message;
use crate::appearance::Brightness;
use crate::chrome::{self, Controls};
use crate::i18n::{Language, Localizer};
use crate::strip;

const MENU: &str = "presswork-menu-items";
const BRIGHTNESS: &str = "brightness-menu-items";
const PEOPLE: &str = "people-menu-items";

/// The menu that is open in a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Menu {
    Presswork,
    Brightness,
    People,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Item {
    NewProject,
    OpenFolder,
    NewWindow,
    Save,
    Close,
    Share,
    Connect,
    Account,
    Admin,
    Typst,
    Documentation,
    Packages,
    Tests,
    PersonalWords,
    Bold,
    Italic,
    Comment,
    Image,
    Table,
    Design,
    Math,
    Index,
    RenameLabel,
    Format,
    LockPages,
    Details,
    Cover,
    Focus,
    Settings,
    Scheme(Scheme),
    Brightness(Brightness),
    Language(Option<Language>),
    Vim,
    Motion,
    BusyNotice,
    Autosave,
    Larger,
    Smaller,
    UsualSize,
    Size(u16),
    Logs,
    SupportBundle,
    Find,
    Search,
    Quit,
}

impl Item {
    pub(crate) fn text_id(self) -> &'static str {
        match self {
            Self::NewProject => "menu-new-project",
            Self::OpenFolder => "menu-open-folder",
            Self::NewWindow => "menu-new-window",
            Self::Save => "menu-save",
            Self::Close => "menu-close",
            Self::Share => "menu-share",
            Self::Connect => "menu-connect",
            Self::Account => "menu-account",
            Self::Admin => "menu-admin",
            Self::Typst => "menu-typst",
            Self::Documentation => "menu-docs",
            Self::Packages => "menu-packages",
            Self::Tests => "menu-tests",
            Self::PersonalWords => "settings-personal-words",
            Self::Bold => "menu-bold",
            Self::Italic => "menu-italic",
            Self::Comment => "menu-comment",
            Self::Image => "menu-image",
            Self::Table => "menu-table",
            Self::Design => "menu-design",
            Self::Math => "menu-math",
            Self::Index => "menu-index",
            Self::RenameLabel => "menu-rename-label",
            Self::Format => "menu-format",
            Self::LockPages => "menu-lock-pages",
            Self::Details => "book-details-open",
            Self::Cover => "menu-cover",
            Self::Focus => "menu-focus",
            Self::Settings => "menu-settings",
            Self::Scheme(Scheme::Islands) => "settings-islands",
            Self::Scheme(Scheme::Adwaita) => "settings-adwaita",
            Self::Scheme(Scheme::Cyanotype) => "settings-cyanotype",
            Self::Scheme(Scheme::HighContrast) => "settings-high-contrast",
            Self::Language(None) => "settings-language-system",
            Self::Language(Some(Language::English)) => "settings-language-english",
            Self::Language(Some(Language::Spanish)) => "settings-language-spanish",
            Self::Brightness(Brightness::System) => "settings-system",
            Self::Brightness(Brightness::Light) => "settings-light",
            Self::Brightness(Brightness::Dark) => "settings-dark",
            Self::Vim => "settings-vim",
            Self::Motion => "settings-motion",
            Self::BusyNotice => "settings-busy",
            Self::Autosave => "settings-autosave",
            Self::Larger => "menu-larger",
            Self::Smaller => "menu-smaller",
            Self::UsualSize => "menu-usual-size",
            Self::Size(_) => "settings-scale",
            Self::Logs => "menu-logs",
            Self::SupportBundle => "menu-support-bundle",
            Self::Find => "menu-find",
            Self::Search => "search-everywhere",
            Self::Quit => "menu-quit",
        }
    }

    pub(crate) fn icon(self) -> Icon {
        match self {
            Self::NewProject => Icon::FolderPlus,
            Self::OpenFolder => Icon::FolderOpen,
            Self::NewWindow => Icon::AppWindow,
            Self::Save | Self::Autosave => Icon::Save,
            Self::Close => Icon::X,
            Self::Share => Icon::CloudUpload,
            Self::Connect => Icon::Server,
            Self::Account => Icon::CircleUserRound,
            Self::Admin => Icon::ShieldCheck,
            Self::Typst => Icon::Package,
            Self::Documentation => Icon::BookText,
            Self::Packages => Icon::PackageSearch,
            Self::Tests => Icon::FlaskConical,
            Self::PersonalWords => Icon::SpellCheck,
            Self::Bold => Icon::Bold,
            Self::Italic => Icon::Italic,
            Self::Comment => Icon::MessageSquareCode,
            Self::Image => Icon::Image,
            Self::Table => Icon::Table,
            Self::Design => Icon::Ruler,
            Self::Math => Icon::Sigma,
            Self::Index => Icon::BookA,
            Self::RenameLabel => Icon::Tag,
            Self::Format => Icon::Braces,
            Self::LockPages => Icon::Lock,
            Self::Details => Icon::BookMarked,
            Self::Cover => Icon::BookImage,
            Self::Focus => Icon::Maximize,
            Self::Settings => Icon::Settings,
            Self::Scheme(_) => Icon::Palette,
            Self::Language(_) => Icon::Languages,
            Self::Brightness(Brightness::System) => Icon::SunMoon,
            Self::Brightness(Brightness::Light) => Icon::Sun,
            Self::Brightness(Brightness::Dark) => Icon::Moon,
            Self::Vim => Icon::Keyboard,
            Self::Motion => Icon::Sparkles,
            Self::BusyNotice => Icon::Bell,
            Self::Larger => Icon::ZoomIn,
            Self::Smaller => Icon::ZoomOut,
            Self::UsualSize | Self::Size(_) => Icon::Scaling,
            Self::Logs => Icon::ScrollText,
            Self::SupportBundle => Icon::LifeBuoy,
            Self::Find | Self::Search => Icon::Search,
            Self::Quit => Icon::Power,
        }
    }

    pub(crate) fn keys(self, localizer: &Localizer) -> Option<String> {
        let key = |key| Some(chrome::shortcut(localizer, key));
        match self {
            Self::OpenFolder => key('O'),
            Self::NewWindow => Some(chrome::shift_shortcut(localizer, 'N')),
            Self::Save => key('S'),
            Self::Close => key('W'),
            Self::Find => key('F'),
            Self::Quit => key('Q'),
            Self::Bold => key('B'),
            Self::Italic => key('I'),
            Self::Comment => key('/'),
            Self::Settings => key(','),
            Self::Search => key('K'),
            Self::Larger => key('+'),
            Self::Smaller => key('-'),
            Self::UsualSize if !cfg!(target_os = "macos") => key('0'),
            Self::Documentation => Some("F1".to_owned()),
            Self::Focus if cfg!(target_os = "macos") => Some("Ctrl+Cmd+F".to_owned()),
            Self::Focus => Some("F11".to_owned()),
            Self::RenameLabel => Some("Shift+F6".to_owned()),
            Self::Format if cfg!(target_os = "macos") => Some("Option+Shift+F".to_owned()),
            Self::Format => Some("Alt+Shift+F".to_owned()),
            Self::Index if cfg!(target_os = "macos") => {
                Some(chrome::shift_shortcut(localizer, 'X'))
            }
            Self::Index => Some("Alt+Shift+X".to_owned()),
            Self::UsualSize
            | Self::Size(_)
            | Self::NewProject
            | Self::Share
            | Self::Connect
            | Self::Account
            | Self::Admin
            | Self::Typst
            | Self::Packages
            | Self::Tests
            | Self::PersonalWords
            | Self::LockPages
            | Self::Image
            | Self::Table
            | Self::Design
            | Self::Math
            | Self::Details
            | Self::Cover
            | Self::Scheme(_)
            | Self::Brightness(_)
            | Self::Language(_)
            | Self::Vim
            | Self::Motion
            | Self::BusyNotice
            | Self::Autosave
            | Self::Logs
            | Self::SupportBundle => None,
        }
    }
}

pub(crate) fn view<'a>(
    localizer: &Localizer,
    can_save: bool,
    server: &[Item],
    controls: Controls,
) -> Element<'a, Message> {
    let items = column![
        entry(localizer, Item::NewProject, true),
        entry(localizer, Item::OpenFolder, true),
        entry(localizer, Item::NewWindow, true),
        entry(localizer, Item::Save, can_save),
        separator(),
    ]
    .extend(server.iter().map(|item| entry(localizer, *item, true)))
    .extend([
        separator(),
        entry(localizer, Item::Typst, true),
        entry(localizer, Item::Documentation, true),
        entry(localizer, Item::Packages, true),
        entry(localizer, Item::Tests, can_save),
        separator(),
        entry(localizer, Item::Settings, true),
        entry(localizer, Item::Logs, true),
        entry(localizer, Item::SupportBundle, true),
        separator(),
        entry(localizer, Item::Quit, true),
    ]);
    let card = container(items)
        .id(MENU)
        .padding(gap::XS)
        .width(size::MENU)
        .style(style::popup);
    stack![
        outside(),
        pin(opaque(entrance(card, Ground::Dialog)))
            .x(controls.inset())
            .y(size::TOP_BAR),
    ]
    .into()
}

/// The menu for light and dark, beside its button in the left strip.
pub(crate) fn brightness<'a>(localizer: &Localizer, current: Brightness) -> Element<'a, Message> {
    let items = column(Brightness::ALL.map(|brightness| {
        let item = Item::Brightness(brightness);
        let content = entry_content(localizer, item)
            .push((brightness == current).then(|| icon(Icon::Check).size(size::ICON_SMALL)));
        entry_button(content, item, true)
    }));
    let card = container(items)
        .id(BRIGHTNESS)
        .padding(gap::XS)
        .width(size::MENU)
        .style(style::popup);
    let place = container(opaque(entrance(card, Ground::Dialog)))
        .padding(
            Padding::default()
                .left(size::STRIP)
                .bottom(size::STATUS_BAR + strip::BELOW_BRIGHTNESS),
        )
        .height(Fill)
        .align_y(Vertical::Bottom);
    stack![outside(), place].into()
}

/// The list of the persons in the file, above its button in the status bar.
pub(crate) fn people(list: Element<'_, Message>) -> Element<'_, Message> {
    let card = container(list)
        .id(PEOPLE)
        .padding(gap::XS)
        .width(size::MENU)
        .style(style::popup);
    let place = container(opaque(entrance(card, Ground::Dialog)))
        .padding(
            Padding::default()
                .right(size::STRIP)
                .bottom(size::STATUS_BAR),
        )
        .width(Fill)
        .height(Fill)
        .align_x(Horizontal::Right)
        .align_y(Vertical::Bottom);
    stack![outside(), place].into()
}

/// A click beside an open menu closes it.
fn outside<'a>() -> Element<'a, Message> {
    mouse_area(space().width(Fill).height(Fill))
        .on_press(Message::CloseMenu)
        .on_right_press(Message::CloseMenu)
        .into()
}

pub(crate) fn menu_key(
    event: Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    let Event::Keyboard(keyboard::Event::KeyPressed { key: pressed, .. }) = event else {
        return None;
    };
    (pressed == keyboard::Key::Named(key::Named::Escape)).then_some(Message::CloseMenu)
}

fn entry<'a>(localizer: &Localizer, item: Item, enabled: bool) -> Element<'a, Message> {
    let mut content = entry_content(localizer, item);
    if let Some(keys) = item.keys(localizer) {
        let keys = text(keys).size(font_size::SMALL);
        content = content.push(if enabled {
            keys.style(style::muted)
        } else {
            keys
        });
    }
    entry_button(content, item, enabled)
}

fn entry_content<'a>(localizer: &Localizer, item: Item) -> Row<'a, Message> {
    row![
        icon(item.icon()).size(size::ICON_SMALL),
        text(localizer.text(item.text_id())),
        space::horizontal(),
    ]
    .spacing(gap::S)
    .align_y(Vertical::Center)
}

fn entry_button(content: Row<'_, Message>, item: Item, enabled: bool) -> Element<'_, Message> {
    button(content)
        .width(Fill)
        .padding([gap::XS + gap::XXS, gap::S])
        .style(style::menu_item)
        .on_press_maybe(enabled.then_some(Message::MenuItem(item)))
        .into()
}

fn separator<'a>() -> Element<'a, Message> {
    container(rule::horizontal(1).style(style::hairline))
        .padding([gap::XS, gap::XXS])
        .into()
}

#[cfg(test)]
mod tests {
    use iced::keyboard::key;
    use iced::{Element, Point, Settings, event, window};
    use iced_test::simulator::{self, simulator};
    use iced_test::{Simulator, selector};
    use presswork_ui::size;

    use super::*;
    use crate::app::Message;
    use crate::chrome::Controls;
    use crate::i18n::Localizer;
    use crate::testing::key_press;

    const LABELS: [(&str, Item); 13] = [
        ("New project…", Item::NewProject),
        ("Open folder…", Item::OpenFolder),
        ("New window", Item::NewWindow),
        ("Save", Item::Save),
        ("Connect to a server…", Item::Connect),
        ("Typst versions and dictionaries", Item::Typst),
        ("Typst documentation", Item::Documentation),
        ("Typst packages", Item::Packages),
        ("Python tests", Item::Tests),
        ("Settings…", Item::Settings),
        ("Logs", Item::Logs),
        ("Make a support bundle…", Item::SupportBundle),
        ("Quit", Item::Quit),
    ];

    fn menu(can_save: bool, controls: Controls) -> Element<'static, Message> {
        view(&Localizer::english(), can_save, &[Item::Connect], controls)
    }

    #[test]
    fn the_menu_shows_only_the_server_commands_that_operate_now() {
        let shown = [
            ("Put on the server…", Item::Share),
            ("Account…", Item::Account),
            ("Administration…", Item::Admin),
        ];
        let mut without = simulator(menu(true, Controls::Custom));
        for (label, _) in shown {
            assert!(without.find(label).is_err(), "{label}");
        }

        for (label, item) in shown {
            let mut ui = simulator(view(
                &Localizer::english(),
                true,
                &shown.map(|(_, item)| item),
                Controls::Custom,
            ));
            ui.click(label).unwrap();

            let messages: Vec<Message> = ui.into_messages().collect();
            assert!(
                matches!(messages.as_slice(), [Message::MenuItem(sent)] if *sent == item),
                "{label}: {messages:?}"
            );
        }
    }

    #[test]
    fn the_menu_shows_each_command() {
        let mut ui = simulator(menu(true, Controls::Custom));

        for (label, _) in LABELS {
            assert!(ui.find(label).is_ok(), "{label} is not in the menu");
        }
    }

    #[test]
    fn the_menu_shows_the_keys_of_the_commands() {
        let modifier = if cfg!(target_os = "macos") {
            "Cmd"
        } else {
            "Ctrl"
        };
        let mut ui = simulator(menu(true, Controls::Custom));

        for letter in ['O', 'S', 'Q'] {
            let keys = format!("{modifier}+{letter}");
            assert!(ui.find(keys.as_str()).is_ok(), "{keys} is not in the menu");
        }
    }

    #[test]
    fn the_book_index_has_its_keys_in_the_usual_form() {
        let expected = if cfg!(target_os = "macos") {
            "Shift+Cmd+X"
        } else {
            "Alt+Shift+X"
        };

        let keys = Item::Index.keys(&Localizer::english());

        assert_eq!(keys.as_deref(), Some(expected));
    }

    #[test]
    fn each_item_sends_its_command() {
        for (label, item) in LABELS {
            let mut ui = simulator(menu(true, Controls::Custom));

            ui.click(label).unwrap();

            let messages: Vec<Message> = ui.into_messages().collect();
            assert!(
                matches!(messages.as_slice(), [Message::MenuItem(sent)] if *sent == item),
                "{label}: {messages:?}"
            );
        }
    }

    #[test]
    fn save_is_not_available_without_a_project() {
        let mut ui = simulator(menu(false, Controls::Custom));

        ui.click("Save").unwrap();

        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(messages.is_empty(), "{messages:?}");
    }

    #[test]
    fn a_click_outside_of_the_menu_closes_it() {
        let mut ui = Simulator::with_size(
            Settings::default(),
            (800.0, 600.0),
            menu(true, Controls::Custom),
        );

        ui.point_at(Point::new(600.0, 400.0));
        let _ = ui.simulate(simulator::click());

        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            matches!(messages.as_slice(), [Message::CloseMenu]),
            "{messages:?}"
        );
    }

    #[test]
    fn the_menu_for_light_and_dark_is_beside_its_button() {
        let strip = strip::view(
            strip::Side::Left,
            Vec::new(),
            [strip::BRIGHTNESS, strip::SETTINGS]
                .map(|id| strip::Tool {
                    id,
                    symbol: Icon::SunMoon,
                    words: String::new(),
                    unread: 0,
                    open: false,
                    message: Message::CloseMenu,
                })
                .into(),
        );
        let window = stack![
            iced::widget::column![strip, space().height(size::STATUS_BAR)],
            brightness(&Localizer::english(), Brightness::Light)
        ];
        let mut ui = simulator(window);

        let button = ui.find(selector::id(strip::BRIGHTNESS)).unwrap().bounds();
        let menu = ui.find(selector::id(BRIGHTNESS)).unwrap().bounds();

        assert!(menu.x >= button.x + button.width, "{button:?} {menu:?}");
        let (end, below) = (button.y + button.height, menu.y + menu.height);
        assert!((end - below).abs() < 0.5, "{button:?} {menu:?}");
    }

    #[test]
    fn the_menu_for_light_and_dark_marks_the_current_choice() {
        for current in Brightness::ALL {
            let mut ui = simulator(brightness(&Localizer::english(), current));
            let check = ui.find(Icon::Check.unicode().to_string()).unwrap().bounds();
            let words = Localizer::english().text(Item::Brightness(current).text_id());
            let row = ui.find(words).unwrap().bounds();

            assert!(
                (check.center_y() - row.center_y()).abs() < 2.0,
                "{current:?}"
            );
        }
    }

    #[test]
    fn the_menu_opens_under_the_mark() {
        for controls in [Controls::Custom, Controls::Native] {
            let mut ui = simulator(menu(true, controls));

            let card = ui.find(selector::id(MENU)).unwrap().bounds();

            assert!(
                (card.x - controls.inset()).abs() < 0.5,
                "{controls:?}: {card:?}"
            );
            assert!(card.y >= size::TOP_BAR, "{card:?}");
        }
    }

    #[test]
    fn escape_closes_the_menu() {
        let id = window::Id::unique();

        assert!(matches!(
            menu_key(key_press(key::Named::Escape), event::Status::Captured, id),
            Some(Message::CloseMenu)
        ));
        assert!(menu_key(key_press(key::Named::Enter), event::Status::Ignored, id).is_none());
    }
}
