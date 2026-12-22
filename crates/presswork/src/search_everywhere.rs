use std::cmp::Reverse;
use std::path::PathBuf;
use std::time::Duration;

use iced::alignment::Vertical;
use iced::keyboard::{self, key};
use iced::widget::{button, column, container, mouse_area, opaque, row, text, text_input};
use iced::{Element, Event, Fill, event, padding, window};
use presswork_ui::entrance::{Ground, entrance};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::widget::scrollable;
use presswork_ui::{font_size, size, space as gap, style};

use crate::i18n::Localizer;
use crate::menu;
use crate::workspace::Workspace;

pub(crate) const INPUT: &str = "search-everywhere";
pub(crate) const DOUBLE_SHIFT: Duration = Duration::from_millis(400);
const EACH_KIND: usize = 6;
const RECENT: usize = 15;
const LOOSE: u32 = 100;
const LINE: char = ':';
const WIDTH: f32 = 600.0;
const LIST_HEIGHT: f32 = 420.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 14] = [
    "search-line",
    "search-line-hint",
    "search-structure",
    "search-page",
    "search-everywhere",
    "search-recent-files",
    "search-recent-placeholder",
    "search-workspace",
    "search-everywhere-tip",
    "search-everywhere-placeholder",
    "search-files",
    "search-commands",
    "search-projects",
    "search-nothing",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Target {
    File(PathBuf),
    Action(menu::Item),
    Workspace(Workspace),
    Project(PathBuf),
    Heading(usize),
    Figure(usize),
    Line(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Recent,
    Files,
    Structure,
    Commands,
    Projects,
}

impl Kind {
    fn text_id(self) -> &'static str {
        match self {
            Self::Recent => "search-recent-files",
            Self::Files => "search-files",
            Self::Structure => "search-structure",
            Self::Commands => "search-commands",
            Self::Projects => "search-projects",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub(crate) kind: Kind,
    pub(crate) icon: Icon,
    pub(crate) label: String,
    pub(crate) detail: String,
    pub(crate) target: Target,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    Query(String),
    Up,
    Down,
    Submit,
    Run(usize),
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    Stay,
    Close,
    Run(Target),
}

#[derive(Debug, Default)]
pub(crate) struct SearchEverywhere {
    query: String,
    selected: usize,
    recent: bool,
}

impl SearchEverywhere {
    pub(crate) fn recent_files(count: usize) -> Self {
        Self {
            query: String::new(),
            selected: usize::from(count > 1),
            recent: true,
        }
    }

    pub(crate) fn for_a_line() -> Self {
        Self {
            query: LINE.to_string(),
            ..Self::default()
        }
    }

    pub(crate) fn line(&self) -> Option<usize> {
        self.query
            .trim()
            .strip_prefix(LINE)?
            .trim_start()
            .parse()
            .ok()
    }

    fn nothing(&self) -> &'static str {
        if self.query.trim() == LINE.to_string() {
            "search-line-hint"
        } else {
            "search-nothing"
        }
    }

    pub(crate) fn is_recent(&self) -> bool {
        self.recent
    }

    pub(crate) fn update(&mut self, message: Message, entries: &[Entry]) -> Outcome {
        match message {
            Message::Query(query) => {
                self.query = query;
                self.selected = 0;
            }
            Message::Up | Message::Down => {
                let count = matches(entries, &self.query).len();
                if count > 0 {
                    let step = if message == Message::Up { count - 1 } else { 1 };
                    self.selected = (self.selected + step) % count;
                }
            }
            Message::Submit => return self.run(self.selected, entries),
            Message::Run(position) => return self.run(position, entries),
            Message::Close => return Outcome::Close,
        }
        Outcome::Stay
    }

    fn placeholder(&self) -> &'static str {
        if self.recent {
            "search-recent-placeholder"
        } else {
            "search-everywhere-placeholder"
        }
    }

    fn run(&self, position: usize, entries: &[Entry]) -> Outcome {
        matches(entries, &self.query)
            .get(position)
            .map_or(Outcome::Stay, |index| {
                Outcome::Run(entries[*index].target.clone())
            })
    }

    pub(crate) fn view<'a>(
        &'a self,
        entries: &[Entry],
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let field = row![
            icon(Icon::Search)
                .size(size::ICON_SMALL)
                .style(style::muted),
            text_input(&localizer.text(self.placeholder()), &self.query)
                .id(INPUT)
                .on_input(Message::Query)
                .on_submit(Message::Submit)
                .padding([gap::XS + gap::XXS, gap::S])
                .style(style::field),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let shown = matches(entries, &self.query);
        let mut list = column![].spacing(gap::XXS);
        let mut kind = None;
        for (position, index) in shown.iter().enumerate() {
            let entry = &entries[*index];
            if kind != Some(entry.kind) {
                kind = Some(entry.kind);
                list = list.push(
                    container(
                        text(localizer.text(entry.kind.text_id()))
                            .size(font_size::CAPTION)
                            .style(style::muted),
                    )
                    .padding([gap::XS, gap::S]),
                );
            }
            list = list.push(entry_row(entry, position, position == self.selected));
        }
        if shown.is_empty() {
            list = list.push(
                container(text(localizer.text(self.nothing())).style(style::muted)).padding(gap::S),
            );
        }
        let card = container(column![field, scrollable(list)].spacing(gap::S))
            .padding(gap::S)
            .width(WIDTH)
            .max_height(LIST_HEIGHT)
            .style(style::popup);
        opaque(
            mouse_area(
                container(opaque(entrance(card, Ground::Dialog)))
                    .center_x(Fill)
                    .height(Fill)
                    .padding(padding::top(size::TOP_BAR * 3.0)),
            )
            .on_press(Message::Close),
        )
    }
}

fn entry_row<'a>(entry: &Entry, position: usize, selected: bool) -> Element<'a, Message> {
    let mut content = row![
        icon(entry.icon).size(size::ICON_SMALL),
        text(entry.label.clone()),
    ]
    .spacing(gap::S)
    .align_y(Vertical::Center);
    if !entry.detail.is_empty() {
        content = content.push(
            text(entry.detail.clone())
                .size(font_size::SMALL)
                .style(style::muted),
        );
    }
    button(content)
        .width(Fill)
        .padding([gap::XS, gap::S])
        .style(style::list_item(selected))
        .on_press(Message::Run(position))
        .into()
}

pub(crate) fn matches(entries: &[Entry], query: &str) -> Vec<usize> {
    let mut found: Vec<(Kind, Reverse<u32>, usize)> = entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            let words = match entry.target {
                Target::Line(_) => return Some((entry.kind, Reverse(0), index)),
                Target::Action(_)
                | Target::Workspace(_)
                | Target::Heading(_)
                | Target::Figure(_) => entry.label.clone(),
                Target::File(_) | Target::Project(_) => {
                    format!("{} {}", entry.label, entry.detail)
                }
            };
            let least = if entry.kind == Kind::Structure {
                LOOSE + 1
            } else {
                0
            };
            score(&words, query)
                .filter(|score| *score >= least)
                .map(|score| (entry.kind, Reverse(score), index))
        })
        .collect();
    found.sort();
    let mut kept = Vec::new();
    let mut counted = (None, 0);
    for (kind, _, index) in found {
        if counted.0 == Some(kind) {
            counted.1 += 1;
        } else {
            counted = (Some(kind), 1);
        }
        let limit = if kind == Kind::Recent {
            RECENT
        } else {
            EACH_KIND
        };
        if counted.1 <= limit {
            kept.push(index);
        }
    }
    kept
}

fn score(words: &str, query: &str) -> Option<u32> {
    let words = words.to_lowercase();
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Some(0);
    }
    if let Some(at) = words.find(&query) {
        let start = words[..at]
            .chars()
            .next_back()
            .is_none_or(|before| !before.is_alphanumeric());
        let base = if at == 0 {
            3_000
        } else if start {
            2_000
        } else {
            1_000
        };
        return Some(base - u32::try_from(at.min(500)).unwrap_or(500));
    }
    let mut rest = words.chars();
    query
        .chars()
        .filter(|wanted| !wanted.is_whitespace())
        .all(|wanted| rest.any(|found| found == wanted))
        .then_some(LOOSE)
}

pub(crate) fn key(event: Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    let Event::Keyboard(keyboard::Event::KeyPressed { key: pressed, .. }) = event else {
        return None;
    };
    match pressed {
        keyboard::Key::Named(key::Named::Escape) => Some(Message::Close),
        keyboard::Key::Named(key::Named::ArrowUp) => Some(Message::Up),
        keyboard::Key::Named(key::Named::ArrowDown) => Some(Message::Down),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;
    use crate::testing::key_press;

    fn entry(kind: Kind, label: &str, detail: &str, target: Target) -> Entry {
        Entry {
            kind,
            icon: Icon::FileText,
            label: label.to_owned(),
            detail: detail.to_owned(),
            target,
        }
    }

    fn entries() -> Vec<Entry> {
        vec![
            entry(
                Kind::Projects,
                "Field Notes",
                "",
                Target::Project(PathBuf::from("notes")),
            ),
            entry(
                Kind::Commands,
                "Settings…",
                "",
                Target::Action(menu::Item::Settings),
            ),
            entry(
                Kind::Files,
                "press.typ",
                "chapters",
                Target::File(PathBuf::from("chapters/press.typ")),
            ),
            entry(
                Kind::Files,
                "main.typ",
                "",
                Target::File(PathBuf::from("main.typ")),
            ),
            entry(
                Kind::Commands,
                "Write",
                "Workspace",
                Target::Workspace(Workspace::Write),
            ),
        ]
    }

    fn labels(entries: &[Entry], query: &str) -> Vec<String> {
        matches(entries, query)
            .into_iter()
            .map(|index| entries[index].label.clone())
            .collect()
    }

    #[test]
    fn each_text_of_the_search_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_heading_shows_only_with_words_that_it_contains() {
        let mut entries = entries();
        for (index, title) in ["1 Paper and ink", "2 Printing a page"].iter().enumerate() {
            entries.push(entry(Kind::Structure, title, "", Target::Heading(index)));
        }

        assert!(!labels(&entries, "").contains(&"1 Paper and ink".to_owned()));
        assert_eq!(labels(&entries, "ink"), ["1 Paper and ink"]);
        assert_eq!(
            labels(&entries, "pa"),
            ["press.typ", "1 Paper and ink", "2 Printing a page"]
        );
        assert_eq!(labels(&entries, "pink"), [] as [&str; 0]);
    }

    #[test]
    fn files_come_first_then_commands_then_projects() {
        assert_eq!(
            labels(&entries(), ""),
            ["press.typ", "main.typ", "Settings…", "Write", "Field Notes"]
        );
    }

    #[test]
    fn a_start_of_a_word_comes_before_a_match_in_a_word() {
        assert_eq!(labels(&entries(), "ma"), ["main.typ"]);
        assert_eq!(labels(&entries(), "press"), ["press.typ"]);
        assert_eq!(labels(&entries(), "chap"), ["press.typ"]);
        assert_eq!(labels(&entries(), "STG"), ["Settings…"]);
        assert_eq!(labels(&entries(), "zzz"), Vec::<String>::new());
    }

    #[test]
    fn the_keys_move_the_selection_and_enter_runs_it() {
        let entries = entries();
        let mut search = SearchEverywhere::default();
        let _ = search.update(Message::Query("typ".to_owned()), &entries);

        assert_eq!(search.update(Message::Up, &entries), Outcome::Stay);
        assert_eq!(
            search.update(Message::Submit, &entries),
            Outcome::Run(Target::File(PathBuf::from("chapters/press.typ")))
        );
        let _ = search.update(Message::Down, &entries);
        assert_eq!(
            search.update(Message::Submit, &entries),
            Outcome::Run(Target::File(PathBuf::from("main.typ")))
        );
        assert_eq!(search.update(Message::Close, &entries), Outcome::Close);
    }

    #[test]
    fn the_recent_files_select_the_file_before_the_open_one() {
        let recent =
            |label: &str| entry(Kind::Recent, label, "", Target::File(PathBuf::from(label)));
        let entries: Vec<Entry> = (0..20)
            .map(|index| recent(&format!("{index}.typ")))
            .collect();
        let mut search = SearchEverywhere::recent_files(entries.len());

        assert!(search.is_recent());
        assert_eq!(matches(&entries, "").len(), RECENT);
        assert_eq!(
            search.update(Message::Submit, &entries),
            Outcome::Run(Target::File(PathBuf::from("1.typ")))
        );
        assert_eq!(
            SearchEverywhere::recent_files(1).update(Message::Submit, &entries[..1]),
            Outcome::Run(Target::File(PathBuf::from("0.typ")))
        );
    }

    #[test]
    fn a_new_query_selects_the_first_entry() {
        let entries = entries();
        let mut search = SearchEverywhere::default();
        let _ = search.update(Message::Down, &entries);

        let _ = search.update(Message::Query("set".to_owned()), &entries);

        assert_eq!(
            search.update(Message::Submit, &entries),
            Outcome::Run(Target::Action(menu::Item::Settings))
        );
    }

    #[test]
    fn a_click_on_an_entry_runs_it() {
        let entries = entries();
        let search = SearchEverywhere::default();
        let localizer = Localizer::english();
        let mut ui = simulator(search.view(&entries, &localizer));

        ui.click("Settings…").unwrap();

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Message::Run(2)]);
    }

    #[test]
    fn the_popup_says_when_nothing_matches() {
        let entries = entries();
        let mut search = SearchEverywhere::default();
        let _ = search.update(Message::Query("zzz".to_owned()), &entries);
        let localizer = Localizer::english();

        let mut ui = simulator(search.view(&entries, &localizer));

        assert!(ui.find("Nothing found").is_ok());
    }

    #[test]
    fn escape_and_the_arrows_have_their_messages() {
        let window = window::Id::unique();
        let press = |named| key(key_press(named), event::Status::Ignored, window);

        assert_eq!(press(key::Named::Escape), Some(Message::Close));
        assert_eq!(press(key::Named::ArrowUp), Some(Message::Up));
        assert_eq!(press(key::Named::ArrowDown), Some(Message::Down));
        assert_eq!(press(key::Named::Enter), None);
    }
}
