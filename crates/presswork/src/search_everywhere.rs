use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::path::PathBuf;

use iced::alignment::Vertical;
use iced::keyboard::{self, key};
use iced::widget::{button, column, container, mouse_area, opaque, row, space};
use iced::{Element, Event, Fill, event, padding, window};
use presswork_api::WikiMatch;
use presswork_i18n::fold;
use presswork_ui::entrance::{Ground, entrance};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::movable::movable;
use presswork_ui::widget::scrollable;
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font_size, line_height, size, space as gap, style};
use uuid::Uuid;

use crate::i18n::Localizer;
use crate::menu;
use crate::workspace::Workspace;

pub(crate) const INPUT: &str = "search-everywhere";
pub(crate) const LIST: &str = "search-everywhere-list";
pub(crate) const SELECTED: &str = "search-everywhere-selected";
const EACH_KIND: usize = 6;
const FIGURES: usize = 3;
const RECENT: usize = 15;
const LOOSE: u32 = 100;
const START_OF_NAME: u32 = 3_000;
const START_OF_WORD: u32 = 2_000;
const IN_A_WORD: u32 = 1_000;
const FARTHEST: u32 = 500;
const LINE: char = ':';
/// One letter is in almost each page.
const LEAST: usize = 2;
const WIDTH: f32 = 600.0;
const LIST_HEIGHT: f32 = 420.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 16] = [
    "search-wiki-pages",
    "search-wiki-texts",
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
    /// A page of the wiki.
    Page(Uuid),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    Recent,
    Files,
    Structure,
    Commands,
    Projects,
    /// The pages of the wiki with the words in the title.
    Pages,
    /// The pages with the words in the text. The server finds them, so they come later than the
    /// others. They are the last ones, so the others stay in their places.
    PageTexts,
}

impl Kind {
    fn text_id(self) -> &'static str {
        match self {
            Self::Recent => "search-recent-files",
            Self::Files => "search-files",
            Self::Structure => "search-structure",
            Self::Commands => "search-commands",
            Self::Projects => "search-projects",
            Self::Pages => "search-wiki-pages",
            Self::PageTexts => "search-wiki-texts",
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
    pub(crate) keys: Option<String>,
    pub(crate) is_on: bool,
}

impl Entry {
    pub(crate) fn new(
        kind: Kind,
        icon: Icon,
        label: String,
        detail: String,
        target: Target,
    ) -> Self {
        Self {
            kind,
            icon,
            label,
            detail,
            target,
            keys: None,
            is_on: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    Query(String),
    Up,
    Down,
    Submit,
    Run(usize),
    /// The person wrote no more words for a moment, so the server looks for them in the wiki.
    Ask(String),
    Found(String, Vec<WikiMatch>),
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
    found: Vec<WikiMatch>,
}

impl SearchEverywhere {
    pub(crate) fn recent_files(count: usize) -> Self {
        Self {
            query: String::new(),
            selected: usize::from(count > 1),
            recent: true,
            found: Vec::new(),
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

    /// The words that can be in the text of a page.
    pub(crate) fn words(&self) -> Option<&str> {
        let is_long = self.query.trim().chars().count() >= LEAST;
        let is_line = self.query.trim_start().starts_with(LINE);
        (is_long && !is_line && !self.recent).then_some(&self.query)
    }

    pub(crate) fn found(&self) -> &[WikiMatch] {
        &self.found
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
                if self.words().is_none() {
                    self.found.clear();
                }
            }
            Message::Found(query, found) if query == self.query => self.found = found,
            Message::Ask(_) | Message::Found(..) => {}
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
            let heading = (kind != Some(entry.kind)).then(|| {
                container(
                    text(localizer.text(entry.kind.text_id()))
                        .size(font_size::CAPTION)
                        .line_height(line_height::CAPTION)
                        .style(style::muted),
                )
                .padding([gap::XS, gap::S])
            });
            kind = Some(entry.kind);
            let is_selected = position == self.selected;
            let row = container(column![].push(heading).push(entry_row(
                entry,
                position,
                is_selected,
            )));
            list = list.push(if is_selected { row.id(SELECTED) } else { row });
        }
        if shown.is_empty() {
            list = list.push(
                container(text(localizer.text(self.nothing())).style(style::muted)).padding(gap::S),
            );
        }
        let card = container(column![field, scrollable(list).id(LIST)].spacing(gap::S))
            .padding(gap::S)
            .width(WIDTH)
            .max_height(LIST_HEIGHT)
            .style(style::popup);
        opaque(
            mouse_area(
                movable(entrance(card, Ground::Dialog))
                    .align_y(Vertical::Top)
                    .padding(padding::top(size::TOP_BAR * 2.5)),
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
            line(entry.detail.clone())
                .size(font_size::SMALL)
                .style(style::muted),
        );
    }
    content = content.push(space::horizontal());
    if entry.is_on {
        content = content.push(icon(Icon::Check).size(size::ICON_SMALL).style(style::muted));
    }
    if let Some(keys) = &entry.keys {
        content = content.push(
            text(keys.clone())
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
                // The server compared the words.
                Target::Page(_) if entry.kind == Kind::PageTexts => {
                    return Some((entry.kind, Reverse(0), index));
                }
                Target::Action(_)
                | Target::Workspace(_)
                | Target::Heading(_)
                | Target::Figure(_) => entry.label.clone(),
                Target::File(_) | Target::Project(_) | Target::Page(_) => {
                    format!("{} {}", entry.label, entry.detail)
                }
            };
            let least = if matches!(entry.kind, Kind::Structure | Kind::Pages) {
                LOOSE + 1
            } else {
                0
            };
            score(&words, query)
                .filter(|score| *score >= least)
                .map(|score| (entry.kind, Reverse(score), index))
        })
        .collect();
    let mut best = BTreeMap::new();
    for (kind, score, _) in &found {
        let rank = best.entry(*kind).or_insert(0);
        *rank = rank_of(score.0).max(*rank);
    }
    found.sort_by_key(|found| (Reverse(best.get(&found.0).copied()), *found));
    let mut kept = Vec::new();
    let mut counted = (None, 0);
    let mut figures = 0;
    for (kind, _, index) in found {
        let is_same = |kept: &usize| entries[*kept].target == entries[index].target;
        if kind == Kind::PageTexts && kept.iter().any(is_same) {
            continue;
        }
        if matches!(entries[index].target, Target::Figure(_)) {
            figures += 1;
            if figures > FIGURES {
                continue;
            }
        }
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

fn rank_of(score: u32) -> u32 {
    [START_OF_NAME, START_OF_WORD, IN_A_WORD]
        .iter()
        .filter(|start| score + FARTHEST >= **start)
        .count()
        .try_into()
        .unwrap_or(0)
}

fn score(words: &str, query: &str) -> Option<u32> {
    let words = fold(words);
    let query = fold(query.trim());
    if query.is_empty() {
        return Some(0);
    }
    if let Some(at) = words.find(&query) {
        let start = words[..at]
            .chars()
            .next_back()
            .is_none_or(|before| !before.is_alphanumeric());
        let base = if at == 0 {
            START_OF_NAME
        } else if start {
            START_OF_WORD
        } else {
            IN_A_WORD
        };
        return Some(base - u32::try_from(at).unwrap_or(FARTHEST).min(FARTHEST));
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
    use iced::Point;
    use iced_test::simulator;

    use super::*;
    use crate::testing::key_press;

    fn entry(kind: Kind, label: &str, detail: &str, target: Target) -> Entry {
        Entry::new(
            kind,
            Icon::FileText,
            label.to_owned(),
            detail.to_owned(),
            target,
        )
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
            ["1 Paper and ink", "2 Printing a page", "press.typ"]
        );
        assert_eq!(labels(&entries, "pink"), [] as [&str; 0]);
    }

    const RULES: Uuid = Uuid::from_u128(12);
    const PAPER: Uuid = Uuid::from_u128(7);

    fn with_pages() -> Vec<Entry> {
        let mut entries = entries();
        let pages = [
            (Kind::Pages, "House rules", "#12", RULES),
            (Kind::Pages, "Paper", "#7", PAPER),
            (
                Kind::PageTexts,
                "House rules",
                "The house has a style.",
                RULES,
            ),
            (Kind::PageTexts, "Paper", "… as the house wants it.", PAPER),
        ];
        entries.extend(
            pages.map(|(kind, title, detail, page)| entry(kind, title, detail, Target::Page(page))),
        );
        entries
    }

    #[test]
    fn a_page_shows_one_time_and_the_hits_of_the_server_come_last() {
        let entries = with_pages();
        let pages = |query| {
            let found = matches(&entries, query).into_iter();
            let found = found.map(|index| (entries[index].kind, entries[index].target.clone()));
            found
                .filter(|(_, target)| matches!(target, Target::Page(_)))
                .collect::<Vec<_>>()
        };

        assert_eq!(
            pages("house"),
            [
                (Kind::Pages, Target::Page(RULES)),
                (Kind::PageTexts, Target::Page(PAPER))
            ]
        );
        assert_eq!(pages("#7")[0], (Kind::Pages, Target::Page(PAPER)));
        let last = matches(&entries, "house").pop().unwrap();
        assert_eq!(entries[last].kind, Kind::PageTexts);
    }

    #[test]
    fn the_server_gets_only_words_that_can_find_a_page() {
        let words = |query: &str| {
            let mut search = SearchEverywhere::default();
            let _ = search.update(Message::Query(query.to_owned()), &[]);
            search.words().map(str::to_owned)
        };

        assert_eq!(words("paper"), Some("paper".to_owned()));
        assert_eq!(words("p "), None);
        assert_eq!(words(":120"), None);
        assert!(SearchEverywhere::recent_files(3).words().is_none());
    }

    #[test]
    fn hits_for_earlier_words_do_not_show() {
        let hit = WikiMatch {
            page: PAPER,
            excerpt: "Cotton".to_owned(),
        };
        let mut search = SearchEverywhere::default();
        let _ = search.update(Message::Query("cotton".to_owned()), &[]);

        let _ = search.update(Message::Found("cot".to_owned(), vec![hit.clone()]), &[]);
        assert_eq!(search.found(), []);
        let _ = search.update(Message::Found("cotton".to_owned(), vec![hit]), &[]);
        assert_eq!(search.found().len(), 1);
        let _ = search.update(Message::Query("c".to_owned()), &[]);
        assert_eq!(search.found(), []);
    }

    #[test]
    fn files_come_first_then_commands_then_projects() {
        assert_eq!(
            labels(&entries(), ""),
            ["press.typ", "main.typ", "Settings…", "Write", "Field Notes"]
        );
    }

    #[test]
    fn the_group_with_the_best_match_comes_first() {
        let mut entries = entries();
        for (index, title) in ["When tabs settle", "Metal type"].iter().enumerate() {
            entries.push(entry(Kind::Structure, title, "", Target::Heading(index)));
        }
        let table = Target::Action(menu::Item::Table);
        entries.push(entry(Kind::Commands, "Table…", "", table));

        assert_eq!(
            labels(&entries, "ta"),
            ["Table…", "When tabs settle", "Metal type", "press.typ"]
        );
        assert_eq!(labels(&entries, "set")[0], "Settings…");
    }

    #[test]
    fn at_most_three_figures_show() {
        let entries: Vec<Entry> = (0..9)
            .map(|index| entry(Kind::Structure, "Ink on paper", "", Target::Figure(index)))
            .chain([entry(Kind::Structure, "Ink", "", Target::Heading(0))])
            .collect();

        assert_eq!(labels(&entries, "ink").len(), 4);
    }

    #[test]
    fn an_entry_shows_its_keys() {
        let mut entries = entries();
        entries[1].keys = Some("Ctrl+,".to_owned());
        let search = SearchEverywhere::default();
        let localizer = Localizer::english();

        let mut ui = simulator(search.view(&entries, &localizer));

        assert!(ui.find("Ctrl+,").is_ok());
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
    fn a_press_closes_the_search_only_outside_of_the_card() {
        let entries = entries();
        let search = SearchEverywhere::default();
        let localizer = Localizer::english();
        let press = |target: Option<&str>| {
            let mut ui = simulator(search.view(&entries, &localizer));
            let point = target.map_or(Point::new(4.0, 4.0), |words| {
                ui.find(words).unwrap().bounds().center()
            });
            ui.point_at(point);
            ui.simulate(iced_test::simulator::click());
            ui.into_messages().collect::<Vec<_>>()
        };

        assert_eq!(press(Some("Commands")), []);
        assert_eq!(press(None), [Message::Close]);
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
