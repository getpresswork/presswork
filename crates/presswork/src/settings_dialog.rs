use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, space, tooltip};
use iced::{Center, Element, Fill};
use presswork_i18n::{fold, numbers};
use presswork_ui::control::WithKeys as _;
use presswork_ui::icon::icon;
use presswork_ui::number_field::number_field;
use presswork_ui::theme::Scheme;
use presswork_ui::widget::{checkbox, dialog_button, small_button};
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font, font_size, line_height, size, space as gap, style};

use crate::app::Message as AppMessage;
use crate::appearance::{Appearance, Brightness, Scale};
use crate::chrome;
use crate::i18n::{FluentArgs, Language, Localizer};
use crate::menu::Item;
use crate::release_name;

const LABEL_WIDTH: f32 = 120.0;
const TREE_WIDTH: f32 = 150.0;
const WIDTH: f32 = 640.0;
const PAGE_HEIGHT: f32 = 260.0;
const SIZE_WIDTH: f32 = 64.0;
pub(crate) const SEARCH: &str = "settings-search";

const LANGUAGES: [Option<Language>; 3] = [None, Some(Language::English), Some(Language::Spanish)];

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 13] = [
    "settings-language",
    "settings-scale",
    "settings-title",
    "settings-colors",
    "settings-brightness",
    "settings-editor",
    "settings-close",
    "settings-appearance",
    "settings-spelling",
    "settings-dictionaries",
    "settings-no-dictionary",
    "settings-search",
    "settings-nothing",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Section {
    #[default]
    Appearance,
    Editor,
    Spelling,
}

impl Section {
    const ALL: [Self; 3] = [Self::Appearance, Self::Editor, Self::Spelling];

    fn text_id(self) -> &'static str {
        match self {
            Self::Appearance => "settings-appearance",
            Self::Editor => "settings-editor",
            Self::Spelling => "settings-spelling",
        }
    }

    fn items(self) -> Vec<Item> {
        match self {
            Self::Appearance => Scheme::ALL
                .map(Item::Scheme)
                .into_iter()
                .chain(LANGUAGES.map(Item::Language))
                .chain(Brightness::ALL.map(Item::Brightness))
                .chain([Item::Motion, Item::BusyNotice])
                .chain([Item::Larger, Item::Smaller, Item::UsualSize])
                .collect(),
            Self::Editor => vec![Item::Autosave, Item::Vim],
            Self::Spelling => vec![Item::PersonalWords],
        }
    }

    fn labels(self) -> &'static [&'static str] {
        match self {
            Self::Appearance => &[
                "settings-language",
                "settings-colors",
                "settings-brightness",
                "settings-scale",
            ],
            Self::Editor => &["settings-editor"],
            Self::Spelling => &["settings-dictionaries"],
        }
    }

    fn matches(self, query: &str, localizer: &Localizer) -> bool {
        let query = fold(query.trim());
        if query.is_empty() {
            return true;
        }
        let item_texts = self.items().into_iter().map(Item::text_id);
        std::iter::once(self.text_id())
            .chain(self.labels().iter().copied())
            .chain(item_texts)
            .any(|id| fold(&localizer.text(id)).contains(&query))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    Section(Section),
    Query(String),
    Dictionaries,
}

#[derive(Debug, Default)]
pub(crate) struct SettingsDialog {
    open: bool,
    section: Section,
    query: String,
}

impl SettingsDialog {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
        self.query.clear();
    }

    pub(crate) fn update(&mut self, message: Message) {
        match message {
            Message::Section(section) => self.section = section,
            Message::Query(query) => self.query = query,
            Message::Dictionaries => self.toggle(),
        }
    }

    fn shown(&self, localizer: &Localizer) -> Vec<Section> {
        Section::ALL
            .into_iter()
            .filter(|section| section.matches(&self.query, localizer))
            .collect()
    }

    pub(crate) fn view<'a>(
        &self,
        localizer: &Localizer,
        appearance: &Appearance,
        dictionaries: &[String],
    ) -> Element<'a, AppMessage> {
        let shown = self.shown(localizer);
        let current = if shown.contains(&self.section) {
            Some(self.section)
        } else {
            shown.first().copied()
        };
        let tree = column(shown.iter().map(|section| {
            button(text(localizer.text(section.text_id())).size(font_size::SMALL))
                .width(Fill)
                .padding([gap::XS, gap::S])
                .style(style::list_item(Some(*section) == current))
                .on_press(AppMessage::Settings(Message::Section(*section)))
                .with_keys()
        }))
        .spacing(gap::XXS)
        .width(TREE_WIDTH);
        let page = current.map_or_else(
            || {
                text(localizer.text("settings-nothing"))
                    .size(font_size::SMALL)
                    .style(style::muted)
                    .into()
            },
            |section| page(section, localizer, appearance, dictionaries),
        );
        let search = text_input(&localizer.text("settings-search"), &self.query)
            .id(SEARCH)
            .on_input(|query| AppMessage::Settings(Message::Query(query)))
            .size(font_size::SMALL)
            .padding([gap::XS, gap::S])
            .style(style::field);
        let content = column![
            text(localizer.text("settings-title"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::LARGE)
                .line_height(line_height::LARGE),
            search,
            row![tree, container(page).width(Fill).height(PAGE_HEIGHT)].spacing(gap::L),
            row![
                text(release_name::title(localizer, env!("CARGO_PKG_VERSION")))
                    .size(font_size::SMALL)
                    .style(style::muted),
                space::horizontal(),
                dialog_button(localizer.text("settings-close"), style::secondary)
                    .on_press(AppMessage::MenuItem(Item::Settings))
                    .with_keys(),
            ]
            .align_y(Center),
        ]
        .spacing(gap::M);
        let card = container(content)
            .padding(gap::L)
            .width(WIDTH)
            .style(style::popup);
        presswork_ui::widget::dialog(card)
    }
}

fn page<'a>(
    section: Section,
    localizer: &Localizer,
    appearance: &Appearance,
    dictionaries: &[String],
) -> Element<'a, AppMessage> {
    let choice = |item: Item, selected: bool| -> Element<'a, AppMessage> {
        button(text(localizer.text(item.text_id())).size(font_size::SMALL))
            .padding([gap::XS, gap::S])
            .style(style::tab(selected))
            .on_press(AppMessage::MenuItem(item))
            .with_keys()
    };
    let check = |item: Item, on: bool| {
        checkbox(on)
            .label(localizer.text(item.text_id()))
            .text_size(font_size::SMALL)
            .on_toggle(move |_| AppMessage::MenuItem(item))
            .with_keys()
    };
    let lines: Vec<Element<'a, AppMessage>> = match section {
        Section::Appearance => {
            let schemes = row(Scheme::ALL
                .map(|scheme| choice(Item::Scheme(scheme), scheme == appearance.scheme())))
            .spacing(gap::XS)
            .wrap();
            let brightness = row(Brightness::ALL.map(|brightness| {
                choice(
                    Item::Brightness(brightness),
                    brightness == appearance.brightness(),
                )
            }))
            .spacing(gap::XS);
            let languages = row(LANGUAGES.map(|language| {
                choice(Item::Language(language), language == appearance.language())
            }))
            .spacing(gap::XS);
            vec![
                line(localizer.text("settings-language"), languages),
                line(localizer.text("settings-colors"), schemes),
                line(localizer.text("settings-brightness"), brightness),
                line(
                    localizer.text("settings-scale"),
                    size_row(localizer, appearance),
                ),
                line(String::new(), check(Item::Motion, appearance.motion())),
                line(
                    String::new(),
                    check(Item::BusyNotice, appearance.busy_notice()),
                ),
            ]
        }
        Section::Editor => vec![
            check(Item::Autosave, appearance.autosave()),
            check(Item::Vim, appearance.vim()),
        ],
        Section::Spelling => {
            let open = |words, message| {
                small_button(words, style::secondary)
                    .on_press(message)
                    .with_keys()
            };
            vec![
                text(spelling_text(localizer, dictionaries))
                    .size(font_size::SMALL)
                    .into(),
                row![
                    open(
                        localizer.text("settings-dictionaries"),
                        AppMessage::Settings(Message::Dictionaries),
                    ),
                    open(
                        localizer.text(Item::PersonalWords.text_id()),
                        AppMessage::MenuItem(Item::PersonalWords),
                    ),
                ]
                .spacing(gap::S)
                .into(),
            ]
        }
    };
    column![
        text(localizer.text(section.text_id())).font(font::UI_SEMIBOLD),
        column(lines).spacing(gap::M),
    ]
    .spacing(gap::M)
    .into()
}

fn spelling_text(localizer: &Localizer, dictionaries: &[String]) -> String {
    if dictionaries.is_empty() {
        return localizer.text("settings-no-dictionary");
    }
    let languages: Vec<String> = dictionaries
        .iter()
        .map(|tag| localizer.text(&format!("dictionary-{tag}")))
        .collect();
    let mut args = FluentArgs::new();
    args.set("languages", languages.join(", "));
    localizer.format("settings-languages", &args)
}

fn size_row<'a>(localizer: &Localizer, appearance: &Appearance) -> Element<'a, AppMessage> {
    let step = |item: Item| {
        let symbol = button(icon(item.icon()).size(size::ICON_SMALL))
            .padding([gap::XS + gap::XXS, gap::S])
            .style(style::secondary)
            .on_press(AppMessage::MenuItem(item))
            .with_keys();
        chrome::tip(
            symbol,
            localizer.text(item.text_id()),
            tooltip::Position::Bottom,
        )
    };
    let percent = appearance.scale().percent();
    let back = (appearance.scale() != Scale::default()).then(|| step(Item::UsualSize));
    row![
        step(Item::Smaller),
        number_field(
            numbers::percent(localizer, percent),
            Scale::LIMITS,
            SIZE_WIDTH,
            style::field,
            |percent| AppMessage::MenuItem(Item::Size(percent)),
        ),
        step(Item::Larger),
    ]
    .push(back)
    .spacing(gap::S)
    .align_y(Vertical::Center)
    .into()
}

fn line<'a>(label: String, control: impl Into<Element<'a, AppMessage>>) -> Element<'a, AppMessage> {
    row![
        text(label)
            .size(font_size::SMALL)
            .style(style::muted)
            .width(LABEL_WIDTH),
        control.into(),
    ]
    .align_y(Vertical::Center)
    .into()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    fn dialog(section: Section, query: &str) -> SettingsDialog {
        let mut dialog = SettingsDialog::default();
        dialog.update(Message::Section(section));
        dialog.update(Message::Query(query.to_owned()));
        dialog
    }

    #[test]
    fn the_appearance_shows_the_size_of_the_interface() {
        let localizer = Localizer::english();
        let mut appearance = Appearance::default();

        for (percent, change) in [
            ("100%", Scale::default as fn() -> Scale),
            ("110%", || Scale::default().larger()),
        ] {
            appearance.set_scale(change());
            let dialog = dialog(Section::Appearance, "");
            let mut ui = simulator(dialog.view(&localizer, &appearance, &[]));
            assert!(ui.find(percent).is_ok(), "{percent}");
        }
    }

    #[test]
    fn a_person_can_type_the_size_of_the_interface() {
        let localizer = Localizer::english();
        let appearance = Appearance::default();
        let dialog = dialog(Section::Appearance, "");
        let mut ui = simulator(dialog.view(&localizer, &appearance, &[]));

        ui.click("100%").unwrap();
        ui.typewrite("137");
        ui.tap_key(iced::keyboard::key::Named::Enter);

        let messages: Vec<AppMessage> = ui.into_messages().collect();
        assert!(
            matches!(messages[..], [AppMessage::MenuItem(Item::Size(137))]),
            "{messages:?}"
        );
    }

    #[test]
    fn the_dialog_shows_the_version_and_its_name() {
        let localizer = Localizer::english();
        let dialog = dialog(Section::Editor, "");
        let release = release_name::title(&localizer, env!("CARGO_PKG_VERSION"));

        let mut ui = simulator(dialog.view(&localizer, &Appearance::default(), &[]));

        assert!(ui.find(release.as_str()).is_ok());
    }

    #[test]
    fn each_control_sends_its_command() {
        let localizer = Localizer::english();
        for (section, label, item) in [
            (
                Section::Appearance,
                "Adwaita",
                Item::Scheme(Scheme::Adwaita),
            ),
            (
                Section::Appearance,
                "Cyanotype",
                Item::Scheme(Scheme::Cyanotype),
            ),
            (
                Section::Appearance,
                "Español",
                Item::Language(Some(Language::Spanish)),
            ),
            (
                Section::Appearance,
                "Dark",
                Item::Brightness(Brightness::Dark),
            ),
            (
                Section::Spelling,
                "Open personal dictionary",
                Item::PersonalWords,
            ),
            (Section::Editor, "Close", Item::Settings),
        ] {
            let dialog = dialog(section, "");
            let mut ui = simulator(dialog.view(&localizer, &Appearance::default(), &[]));

            ui.click(label).unwrap();

            let messages: Vec<AppMessage> = ui.into_messages().collect();
            assert!(
                matches!(messages.as_slice(), [AppMessage::MenuItem(sent)] if *sent == item),
                "{label}: {messages:?}"
            );
        }
    }

    #[test]
    fn the_smallest_window_shows_all_color_schemes_in_one_row() {
        let settings = iced::Settings {
            fonts: crate::fonts(),
            default_font: font::UI,
            ..iced::Settings::default()
        };
        let dialog = dialog(Section::Appearance, "");
        let view = dialog.view(&Localizer::english(), &Appearance::default(), &[]);
        let mut ui = iced_test::Simulator::with_size(settings, chrome::MINIMUM_SIZE, view);
        let mut bounds = |words: &str| ui.find(words).unwrap().bounds();
        let first = bounds(Scheme::ALL[0].name());
        let close = bounds("Close");

        for name in Scheme::ALL.map(Scheme::name) {
            let label = bounds(name);
            assert!((label.y - first.y).abs() < 0.5, "{name}: {label:?}");
            assert!(
                (label.height - first.height).abs() < 0.5,
                "{name}: {label:?}"
            );
            assert!(
                label.x + label.width <= close.x + close.width,
                "{name}: {label:?}"
            );
        }
    }

    #[test]
    fn the_smallest_window_shows_the_button_that_closes_the_settings() {
        let localizer = Localizer::english();
        let dialog = dialog(Section::Appearance, "");
        let view = dialog.view(&localizer, &Appearance::default(), &[]);

        assert!(chrome::fits_smallest_window(view, "Close"));
    }

    #[test]
    fn the_spelling_page_tells_which_languages_have_a_dictionary() {
        let localizer = Localizer::english();
        let none = "No dictionary is installed. Presswork does not check the spelling.";
        let two = "Presswork checks the spelling of: English (United States), German (Austria).";
        let tags = ["en-US", "de-AT"].map(str::to_owned);

        for (installed, words) in [(&tags[..0], none), (&tags[..], two)] {
            let dialog = dialog(Section::Spelling, "");
            let mut ui = simulator(dialog.view(&localizer, &Appearance::default(), installed));
            assert!(ui.find(words).is_ok(), "{words}");
        }
    }

    #[test]
    fn a_click_on_a_section_shows_its_page() {
        let localizer = Localizer::english();
        let dialog = dialog(Section::Appearance, "");
        let mut ui = simulator(dialog.view(&localizer, &Appearance::default(), &[]));

        ui.click("Spelling").unwrap();

        let messages: Vec<AppMessage> = ui.into_messages().collect();
        assert!(
            matches!(
                messages.as_slice(),
                [AppMessage::Settings(Message::Section(Section::Spelling))]
            ),
            "{messages:?}"
        );
    }

    #[test]
    fn the_search_keeps_only_the_sections_with_the_words() {
        let localizer = Localizer::english();
        let vim = dialog(Section::Appearance, "VIM");

        assert_eq!(vim.shown(&localizer), [Section::Editor]);
        let mut ui = simulator(vim.view(&localizer, &Appearance::default(), &[]));
        assert!(ui.find("Adwaita").is_err());
        assert!(
            ui.find(localizer.text(Item::Vim.text_id()).as_str())
                .is_ok()
        );

        let nothing = dialog(Section::Appearance, "zzz");
        assert_eq!(nothing.shown(&localizer), Vec::<Section>::new());
        let mut ui = simulator(nothing.view(&localizer, &Appearance::default(), &[]));
        assert!(ui.find("No setting has these words.").is_ok());
    }

    #[test]
    fn closing_the_dialog_clears_the_search() {
        let mut dialog = dialog(Section::Editor, "dark");
        dialog.toggle();
        dialog.toggle();

        assert_eq!(dialog.query, "");
        assert_eq!(dialog.section, Section::Editor);
    }

    #[test]
    fn each_text_of_the_settings_is_in_english() {
        let localizer = Localizer::english();
        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id);
        }
        for item in [Item::Settings]
            .into_iter()
            .chain(Section::ALL.into_iter().flat_map(Section::items))
        {
            assert_ne!(localizer.text(item.text_id()), item.text_id());
        }
    }
}
