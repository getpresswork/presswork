use std::ops::Range;
use std::path::{Path, PathBuf};

use iced::alignment::Horizontal;
use iced::widget::{button, column, container, rich_text, row, space, span};
use iced::{Border, Element, Fill, Font};
use presswork_editor::Editor;
use presswork_project::Project;
use presswork_text::{Position, Query, Search};
use presswork_ui::color::Colors;
use presswork_ui::icon::Icon;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{Look, scrollable, small_button};
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font, font_size, radius, space as gap};

use crate::files::display_path;
use crate::find_bar::toggle;
use crate::i18n::{FluentArgs, Localizer};
use crate::{right_click, tool_header};

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 5] = [
    "search-toggle",
    "search-title",
    "search-placeholder",
    "search-replace-all",
    "search-more",
];

pub(crate) const SEARCH_INPUT: &str = "project-search-input";

const EXTENSIONS: [&str; 9] = [
    "typ", "bib", "yml", "yaml", "toml", "json", "csv", "txt", "md",
];
const MANIFEST: &str = "presswork.toml";
const SHOWN: usize = 300;
const BEFORE: usize = 24;
const AFTER: usize = 60;
const NUMBER_WIDTH: f32 = 28.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    Toggle,
    Query(String),
    Replacement(String),
    MatchCase,
    WholeWord,
    Pattern,
    Submit,
    Open(PathBuf, Range<usize>),
    ReplaceAll,
    Copy(String),
    CopyPath(PathBuf),
}

#[derive(Debug, PartialEq, Eq)]
struct Line {
    range: Range<usize>,
    number: usize,
    before: String,
    found: String,
    after: String,
}

#[derive(Debug)]
struct FoundFile {
    path: PathBuf,
    name: String,
    count: usize,
    lines: Vec<Line>,
}

#[derive(Debug, Default)]
pub(crate) struct ProjectSearch {
    open: bool,
    query: Query,
    replacement: String,
    search: Option<Search>,
    invalid: bool,
    files: Vec<FoundFile>,
    root: Option<PathBuf>,
    stale: bool,
    current: Option<(PathBuf, u64, u64)>,
}

impl ProjectSearch {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
        self.stale = true;
    }

    pub(crate) fn open(&mut self, selected: Option<String>) {
        self.open = true;
        self.stale = true;
        if let Some(text) = selected {
            self.query.text = text;
            self.compile();
        }
    }

    pub(crate) fn search_again(&mut self) {
        self.stale = true;
    }

    pub(crate) fn update(&mut self, message: Message) {
        match message {
            Message::Query(text) => self.query.text = text,
            Message::MatchCase => self.query.match_case = !self.query.match_case,
            Message::WholeWord => self.query.whole_word = !self.query.whole_word,
            Message::Pattern => self.query.pattern = !self.query.pattern,
            Message::Submit => {}
            Message::Replacement(text) => {
                self.replacement = text;
                return;
            }
            Message::Toggle
            | Message::Open(..)
            | Message::ReplaceAll
            | Message::Copy(_)
            | Message::CopyPath(_) => return,
        }
        self.compile();
    }

    fn compile(&mut self) {
        (self.search, self.invalid) = match Search::new(&self.query) {
            Ok(search) => (search, false),
            Err(_) => (None, true),
        };
        self.stale = true;
    }

    pub(crate) fn needs_search(&self, project: Option<&Project>) -> bool {
        self.open && (self.stale || self.root.as_deref() != project.map(Project::root))
    }

    pub(crate) fn start(&mut self, project: Option<&Project>) -> Vec<PathBuf> {
        self.stale = false;
        self.current = None;
        self.files.clear();
        self.root = project.map(|project| project.root().to_path_buf());
        match project {
            Some(project) if self.search.is_some() => project
                .files()
                .iter()
                .filter(|path| is_searched(path))
                .cloned()
                .collect(),
            _ => Vec::new(),
        }
    }

    pub(crate) fn set_text(&mut self, path: &Path, text: &str) {
        let Some(search) = &self.search else {
            return;
        };
        let found = search.find(text);
        let place = self
            .files
            .binary_search_by(|file| file.path.as_path().cmp(path));
        if found.is_empty() {
            if let Ok(index) = place {
                self.files.remove(index);
            }
            return;
        }
        let file = FoundFile {
            path: path.to_path_buf(),
            name: display_path(path),
            count: found.len(),
            lines: lines(text, &found),
        };
        match place {
            Ok(index) => self.files[index] = file,
            Err(index) => self.files.insert(index, file),
        }
    }

    pub(crate) fn refresh(&mut self, path: Option<&Path>, editor: &Editor) {
        let Some(path) = path.filter(|path| self.open && is_searched(path)) else {
            return;
        };
        let current = (path.to_path_buf(), editor.id(), editor.revision());
        if self.search.is_none() || self.current.as_ref() == Some(&current) {
            return;
        }
        self.current = Some(current);
        self.set_text(path, &editor.document().buffer().text());
    }

    pub(crate) fn found_files(&self) -> Vec<PathBuf> {
        self.files.iter().map(|file| file.path.clone()).collect()
    }

    pub(crate) fn replacements(&self, text: &str) -> Vec<(Range<Position>, String)> {
        let Some(search) = &self.search else {
            return Vec::new();
        };
        search
            .find(text)
            .into_iter()
            .map(|found| {
                (
                    Position::new(found.start)..Position::new(found.end),
                    search.replacement(text, found, &self.replacement),
                )
            })
            .collect()
    }

    fn total(&self) -> usize {
        self.files.iter().map(|file| file.count).sum()
    }

    fn replace_button(&self, localizer: &Localizer) -> Element<'_, Message> {
        let mut args = FluentArgs::new();
        args.set("count", self.total());
        let (id, look): (_, Look) = match (self.files.is_empty(), self.replacement.is_empty()) {
            (true, _) => ("search-replace-all", style::secondary),
            (false, true) => ("search-delete-count", style::danger),
            (false, false) => ("search-replace-count", style::secondary),
        };
        small_button(localizer.format(id, &args), look)
            .on_press_maybe((!self.files.is_empty()).then_some(Message::ReplaceAll))
            .into()
    }

    pub(crate) fn deletes(&self) -> bool {
        self.replacement.is_empty()
    }

    pub(crate) fn view(&self, localizer: &Localizer, colors: &Colors) -> Element<'_, Message> {
        let find = text_input(&localizer.text("search-placeholder"), &self.query.text)
            .id(SEARCH_INPUT)
            .on_input(Message::Query)
            .on_submit(Message::Submit)
            .size(font_size::SMALL)
            .padding([gap::XS, gap::S])
            .style(style::field);
        let replace = text_input(&localizer.text("replace-placeholder"), &self.replacement)
            .on_input(Message::Replacement)
            .size(font_size::SMALL)
            .padding([gap::XS, gap::S])
            .style(style::field);
        let options = row![
            toggle(
                Icon::CaseSensitive,
                self.query.match_case,
                Message::MatchCase,
                localizer.text("find-match-case")
            ),
            toggle(
                Icon::WholeWord,
                self.query.whole_word,
                Message::WholeWord,
                localizer.text("find-whole-word")
            ),
            toggle(
                Icon::Regex,
                self.query.pattern,
                Message::Pattern,
                localizer.text("find-pattern")
            ),
            space::horizontal(),
            self.replace_button(localizer),
        ]
        .spacing(gap::XS);
        let content = column![
            tool_header::inset(tool_header::view(
                localizer,
                "search",
                localizer.text("search-title"),
                Vec::new(),
                Message::Toggle,
            )),
            tool_header::inset(find),
            tool_header::inset(replace),
            tool_header::inset(options),
            tool_header::inset(self.summary(localizer)),
            scrollable(self.results(localizer, colors)).height(Fill),
        ]
        .spacing(gap::S);
        container(content)
            .padding(tool_header::AROUND_LISTS)
            .width(Fill)
            .height(Fill)
            .style(style::panel)
            .into()
    }

    fn summary(&self, localizer: &Localizer) -> Element<'_, Message> {
        if self.invalid {
            return text(localizer.text("find-invalid"))
                .size(font_size::SMALL)
                .style(style::tone(Tone::Danger))
                .into();
        }
        let words = if self.query.text.is_empty() {
            String::new()
        } else if self.files.is_empty() {
            localizer.text("find-none")
        } else {
            localizer.format("search-count", &self.counts())
        };
        text(words)
            .size(font_size::SMALL)
            .style(style::muted)
            .into()
    }

    fn counts(&self) -> FluentArgs<'static> {
        let mut args = FluentArgs::new();
        args.set("total", self.total());
        args.set("files", self.files.len());
        args
    }

    fn results(&self, localizer: &Localizer, colors: &Colors) -> Element<'_, Message> {
        let mut results = column![].spacing(gap::XXS).width(Fill);
        let mut left = SHOWN;
        for file in &self.files {
            if left == 0 {
                break;
            }
            results = results.push(
                container(
                    row![
                        text(&file.name)
                            .size(font_size::SMALL)
                            .font(font::UI_SEMIBOLD)
                            .width(Fill),
                        text(file.count).size(font_size::SMALL).style(style::muted),
                    ]
                    .spacing(gap::S),
                )
                .padding([gap::XS, gap::S]),
            );
            for line in file.lines.iter().take(left) {
                left -= 1;
                results = results.push(line_view(&file.path, line, localizer, colors));
            }
        }
        if self
            .files
            .iter()
            .map(|file| file.lines.len())
            .sum::<usize>()
            > SHOWN
            || self.files.iter().any(|file| file.count > file.lines.len())
        {
            results = results.push(tool_header::inset(
                text(localizer.text("search-more"))
                    .size(font_size::SMALL)
                    .style(style::muted),
            ));
        }
        results.into()
    }
}

fn line_view<'a>(
    path: &Path,
    line: &'a Line,
    localizer: &Localizer,
    colors: &Colors,
) -> Element<'a, Message> {
    let found = Border {
        color: colors.warning,
        width: 1.0,
        radius: radius::SMALL.into(),
    };
    let words: Vec<iced::widget::text::Span<'a, (), Font>> = vec![
        span(line.before.as_str()),
        span(line.found.as_str())
            .background(colors.editor.find_match)
            .border(found),
        span(line.after.as_str()),
    ];
    let row = button(
        row![
            text(line.number)
                .size(font_size::SMALL)
                .style(style::muted)
                .font(font::MONO)
                .width(NUMBER_WIDTH)
                .align_x(Horizontal::Right),
            rich_text(words).size(font_size::SMALL).width(Fill),
        ]
        .spacing(gap::S),
    )
    .padding([gap::XXS, gap::S])
    .width(Fill)
    .style(style::list_item(false))
    .on_press(Message::Open(path.to_path_buf(), line.range.clone()));
    let path = path.to_path_buf();
    right_click::row_menu(
        row,
        (path.clone(), line.range.start),
        localizer,
        move |localizer| {
            let words = format!("{}{}{}", line.before, line.found, line.after);
            vec![
                right_click::go(localizer, Message::Open(path.clone(), line.range.clone())),
                right_click::copy(localizer, Message::Copy(words)),
                right_click::entry(
                    localizer,
                    Icon::Link,
                    right_click::COPY_PATH,
                    Message::CopyPath(path.clone()),
                ),
            ]
        },
    )
}

fn is_searched(path: &Path) -> bool {
    path != Path::new(MANIFEST)
        && path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                EXTENSIONS
                    .iter()
                    .any(|known| extension.eq_ignore_ascii_case(known))
            })
}

fn lines(text: &str, found: &[Range<usize>]) -> Vec<Line> {
    let mut number = 1;
    let mut counted = 0;
    let mut lines = Vec::new();
    for range in found.iter().take(SHOWN) {
        number += text[counted..range.start].matches('\n').count();
        counted = range.start;
        let start = text[..range.start].rfind('\n').map_or(0, |at| at + 1);
        let end = text[range.end..]
            .find('\n')
            .map_or(text.len(), |at| range.end + at);
        let words = &text[range.clone()];
        let first = words.lines().next().unwrap_or_default();
        let after = if first.len() == words.len() {
            text[range.end..end].trim_end()
        } else {
            ""
        };
        lines.push(Line {
            range: range.clone(),
            number,
            before: last_part(text[start..range.start].trim_start()),
            found: first.to_owned(),
            after: first_part(after),
        });
    }
    lines
}

/// The part starts with a complete word. Only a word that is longer than the part is cut.
fn last_part(words: &str) -> String {
    let Some((at, cut)) = words.char_indices().rev().nth(BEFORE) else {
        return words.to_owned();
    };
    let part = &words[at + cut.len_utf8()..];
    let whole = if cut.is_whitespace() {
        part
    } else {
        part.split_once(char::is_whitespace)
            .map_or("", |(_, rest)| rest)
    };
    let shown = if whole.trim().is_empty() { part } else { whole };
    format!("\u{2026}{}", shown.trim_start())
}

/// The part ends with a complete word. Only a word that is longer than the part is cut.
fn first_part(words: &str) -> String {
    let Some((at, cut)) = words.char_indices().nth(AFTER) else {
        return words.to_owned();
    };
    let part = &words[..at];
    let whole = if cut.is_whitespace() {
        part
    } else {
        part.rsplit_once(char::is_whitespace)
            .map_or("", |(rest, _)| rest)
    };
    let shown = if whole.trim().is_empty() { part } else { whole };
    format!("{}\u{2026}", shown.trim_end())
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_ui::color::LIGHT;

    use super::*;
    use crate::testing::from_menu;

    const ONE: &str = "= One\n  The cat sat.\nA cat and a cat.\n";

    fn search(query: &str) -> ProjectSearch {
        let mut search = ProjectSearch::default();
        search.open(Some(query.to_owned()));
        search
    }

    #[test]
    fn a_result_has_its_line_and_the_words_around_it() {
        let mut search = search("cat");

        search.set_text(Path::new("one.typ"), ONE);

        let line = &search.files[0].lines[0];
        assert_eq!(search.files[0].count, 3);
        assert_eq!(line.number, 2);
        assert_eq!(&ONE[line.range.clone()], "cat");
        assert_eq!(
            [line.before.as_str(), &line.found, &line.after],
            ["The ", "cat", " sat."]
        );
        assert_eq!(search.files[0].lines[2].number, 3);
    }

    #[test]
    fn long_lines_show_only_the_words_near_the_result() {
        let text = format!("{} cat {}", "é".repeat(80), "ü".repeat(80));
        let mut search = search("cat");

        search.set_text(Path::new("one.typ"), &text);

        let line = &search.files[0].lines[0];
        assert_eq!(line.before.chars().count(), BEFORE + 1);
        assert!(line.before.starts_with('\u{2026}'));
        assert_eq!(line.after.chars().count(), AFTER + 1);
        assert!(line.after.ends_with('\u{2026}'));
    }

    #[test]
    fn the_words_around_a_result_are_complete() {
        for (before, after, shown) in [
            (
                "Good books start with good ",
                ". The weight, the grain, and the color of the sheet change how it looks.",
                [
                    "\u{2026}books start with good ",
                    ". The weight, the grain, and the color of the sheet change\u{2026}",
                ],
            ),
            (
                "A good book starts on the strong ",
                " that comes from the mill in the north, where the water is clear all year.",
                [
                    "\u{2026}starts on the strong ",
                    " that comes from the mill in the north, where the water is\u{2026}",
                ],
            ),
        ] {
            let mut search = search("paper");

            search.set_text(Path::new("one.typ"), &format!("{before}paper{after}"));

            let line = &search.files[0].lines[0];
            assert_eq!([line.before.as_str(), &line.after], shown);
        }
    }

    #[test]
    fn a_result_on_more_lines_shows_its_first_line() {
        let mut search = search("cat");
        search.update(Message::Pattern);
        search.update(Message::Query(r"sat\.\nA".to_owned()));

        search.set_text(Path::new("one.typ"), ONE);

        let line = &search.files[0].lines[0];
        assert_eq!(
            [line.before.as_str(), &line.found, &line.after],
            ["The cat ", "sat.", ""]
        );
    }

    #[test]
    fn files_stay_in_order_and_a_file_without_a_result_goes_away() {
        let mut search = search("cat");
        for name in ["two.typ", "one.typ", "three.typ"] {
            search.set_text(Path::new(name), "cat");
        }

        search.set_text(Path::new("three.typ"), "dog");

        assert_eq!(
            search.found_files(),
            [PathBuf::from("one.typ"), PathBuf::from("two.typ")]
        );
    }

    #[test]
    fn the_editor_replaces_the_results_of_its_file() {
        let mut search = search("cat");
        let path = PathBuf::from("one.typ");
        search.set_text(&path, ONE);

        search.refresh(Some(&path), &Editor::new("One cat."));

        assert_eq!(search.total(), 1);
    }

    #[test]
    fn replacements_expand_the_groups_of_a_pattern() {
        let mut search = search("cat");
        search.update(Message::Pattern);
        search.update(Message::Query(r"(\w+) cat".to_owned()));
        search.update(Message::Replacement("$1 dog".to_owned()));

        let replaced: Vec<String> = search
            .replacements(ONE)
            .into_iter()
            .map(|(_, text)| text)
            .collect();

        assert_eq!(replaced, ["The dog", "A dog", "a dog"]);
    }

    #[test]
    fn only_the_text_files_of_the_book_are_searched() {
        for (name, searched) in [
            ("chapters/one.typ", true),
            ("works.BIB", true),
            ("cover.svg", false),
            ("cover.png", false),
            (MANIFEST, false),
        ] {
            assert_eq!(is_searched(Path::new(name)), searched, "{name}");
        }
    }

    #[test]
    fn a_click_on_a_result_opens_its_place() {
        let localizer = Localizer::english();
        let mut search = search("sat");
        search.set_text(Path::new("one.typ"), ONE);
        let mut ui = simulator(search.view(&localizer, &LIGHT));

        assert!(ui.find("1 result in 1 file").is_ok());
        ui.click("2").unwrap();

        let start = ONE.find("sat").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        assert_eq!(
            messages,
            [Message::Open(PathBuf::from("one.typ"), start..start + 3)]
        );
    }

    #[test]
    fn a_pattern_that_is_not_valid_gives_a_note() {
        let localizer = Localizer::english();
        let mut search = search("cat");
        search.update(Message::Pattern);
        search.update(Message::Query("(".to_owned()));

        let mut ui = simulator(search.view(&localizer, &LIGHT));

        assert!(ui.find("Invalid pattern").is_ok());
    }

    #[test]
    fn the_hide_button_closes_the_panel() {
        let search = search("cat");
        let mut ui = simulator(search.view(&Localizer::english(), &LIGHT));

        ui.click(iced_test::selector::id(tool_header::hide_id("search")))
            .unwrap();

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Message::Toggle]);
    }

    #[test]
    fn each_text_of_the_panel_is_in_the_english_messages() {
        let localizer = Localizer::english();
        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
        let args = search("cat").counts();
        assert_ne!(localizer.format("search-count", &args), "search-count");
    }

    #[test]
    fn the_menu_of_a_result_goes_to_it_and_copies_the_line_or_the_path() {
        let localizer = Localizer::english();
        let mut search = search("sat");
        search.set_text(Path::new("one.typ"), ONE);
        let line = ONE.lines().nth(1).unwrap().trim().to_owned();
        let start = ONE.find("sat").unwrap();
        let chosen = |command| from_menu(simulator(search.view(&localizer, &LIGHT)), "2", command);

        assert_eq!(
            chosen("Go to this place"),
            [Message::Open(PathBuf::from("one.typ"), start..start + 3)]
        );
        assert_eq!(chosen("Copy the text"), [Message::Copy(line)]);
        assert_eq!(
            chosen("Copy the path"),
            [Message::CopyPath(PathBuf::from("one.typ"))]
        );
    }
}
