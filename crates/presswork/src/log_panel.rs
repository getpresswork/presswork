use std::collections::VecDeque;
use std::time::Duration;

use iced::alignment::{Horizontal, Vertical};
use iced::futures::{Stream, StreamExt};
use iced::widget::text::Wrapping;
use iced::widget::{button, column, container, row, space};
use iced::{Element, Fill, Subscription};
use jiff::tz::TimeZone;
use presswork_editor::Action;
use presswork_log::{Level, LogEntry, LogFilter, LogStore};
use presswork_ui::color::Colors;
use presswork_ui::icon::Icon;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::scrollable;
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font, font_size, line_height, size, space as gap};

use crate::i18n::Localizer;
use crate::test_output::TestOutput;
use crate::{right_click, tool_header};

const TABS: [(Option<Level>, &str); 3] = [
    (None, "logs-tab-all"),
    (Some(Level::Warn), "logs-tab-warnings"),
    (Some(Level::Error), "logs-tab-errors"),
];

/// Each update draws the window again, and a picture can itself write to the log. Without this
/// pause, such a picture makes the next one without an end.
const PAUSE: Duration = Duration::from_millis(250);

const COPY: &str = "logs-copy";
const FILTERS_HEIGHT: f32 = 26.0;
const SEARCH_WIDTH: f32 = 220.0;
const TIME_WIDTH: f32 = 96.0;
const LEVEL_WIDTH: f32 = 52.0;
const AREA_WIDTH: f32 = 96.0;
const TIMES_WIDTH: f32 = 64.0;

#[derive(Debug)]
pub(crate) struct LogPanel {
    store: LogStore,
    entries: VecDeque<LogEntry>,
    last_sequence: u64,
    filter: LogFilter,
    open: bool,
    time_zone: TimeZone,
    /// The output of the Python tests, after their first run.
    tests: Option<TestOutput>,
    shows_tests: bool,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Toggle,
    Show(Level),
    Close,
    Changed,
    LevelSelected(Option<Level>),
    SearchChanged(String),
    Copy,
    CopyLine(String),
    TestsSelected,
    /// Opens the output of the Python tests, at the part about this test.
    ShowTests(Option<String>),
    Output(Action),
    OutputScrolled(usize),
}

/// Equal entries side by side are one row, with the last of them.
#[derive(Debug)]
struct Row<'a> {
    entry: &'a LogEntry,
    times: usize,
}

impl Row<'_> {
    fn time(&self, format: &str, time_zone: &TimeZone) -> String {
        self.entry
            .time
            .to_zoned_datetime(time_zone.clone())
            .strftime(format)
            .to_string()
    }

    fn fields(&self) -> String {
        self.entry
            .fields
            .iter()
            .map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn times(&self) -> String {
        if self.times > 1 {
            format!("× {}", self.times)
        } else {
            String::new()
        }
    }

    fn line(&self, time_zone: &TimeZone) -> String {
        [
            self.time("%Y-%m-%d %H:%M:%S%.3f", time_zone).as_str(),
            self.entry.level.as_str(),
            self.entry.area(),
            &self.entry.message,
            &self.fields(),
            &self.times(),
        ]
        .into_iter()
        .flat_map(str::lines)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
    }
}

impl LogPanel {
    pub(crate) fn new(store: LogStore) -> Self {
        let mut panel = Self {
            store,
            entries: VecDeque::new(),
            last_sequence: 0,
            filter: LogFilter::default(),
            open: false,
            time_zone: TimeZone::system(),
            tests: None,
            shows_tests: false,
        };
        panel.load();
        panel
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    #[cfg(test)]
    pub(crate) fn shows_tests(&self) -> bool {
        self.open && self.shows_tests
    }

    pub(crate) fn start_tests(&mut self) {
        self.tests.get_or_insert_default().clear();
    }

    pub(crate) fn add_test_output(&mut self, lines: &str) {
        if let Some(tests) = &mut self.tests {
            tests.add(lines);
        }
    }

    /// The output belongs to the project.
    pub(crate) fn close_project(&mut self) {
        self.tests = None;
        self.shows_tests = false;
    }

    pub(crate) fn counts(&self) -> (usize, usize) {
        let count = |level| {
            self.entries
                .iter()
                .filter(|entry| entry.level == level && entry.is_from_presswork())
                .map(LogEntry::times)
                .sum()
        };
        (count(Level::Error), count(Level::Warn))
    }

    /// Gives the text for the clipboard, if there is one.
    pub(crate) fn update(&mut self, message: Message) -> Option<String> {
        match message {
            Message::Toggle => {
                self.open = !self.open;
                self.filter.level = None;
                self.shows_tests = false;
            }
            Message::Show(level) => {
                self.open = true;
                self.filter.level = Some(level);
                self.shows_tests = false;
            }
            Message::Close => self.open = false,
            Message::Changed => self.load(),
            Message::LevelSelected(level) => {
                self.filter.level = level;
                self.shows_tests = false;
            }
            Message::TestsSelected => self.shows_tests = self.tests.is_some(),
            Message::ShowTests(id) => {
                let Some(tests) = &mut self.tests else {
                    return None;
                };
                self.open = true;
                self.shows_tests = true;
                if let Some(id) = id {
                    tests.show(&id);
                }
            }
            Message::Output(action) => self.tests.as_mut()?.update(action),
            Message::OutputScrolled(top) => self.tests.as_mut()?.scrolled(top),
            Message::SearchChanged(text) => self.filter.text = text,
            Message::Copy => return self.copied(),
            Message::CopyLine(words) => return Some(words),
        }
        None
    }

    pub(crate) fn subscription(&self) -> Subscription<Message> {
        Subscription::run_with(self.store.clone(), |store| {
            changes(store.watch(), || tokio::time::sleep(PAUSE))
        })
    }

    pub(crate) fn view<'a>(
        &'a self,
        localizer: &Localizer,
        colors: &'a Colors,
    ) -> Element<'a, Message> {
        let tests = self.tests.as_ref().filter(|_| self.shows_tests);
        let (body, has_text) = match tests {
            Some(tests) => {
                let output = tests.view(colors, Message::Output, Message::OutputScrolled);
                (container(output).height(Fill).into(), !tests.is_empty())
            }
            None => self.entries(localizer),
        };
        let copy = has_text.then(|| {
            let id = if tests.is_some() {
                "logs-copy-output"
            } else {
                "logs-copy"
            };
            tool_header::copy(localizer.text(id), Message::Copy, COPY)
        });
        let header = tool_header::view(
            localizer,
            "logs",
            localizer.text("logs-title"),
            copy.into_iter().collect(),
            Message::Close,
        );
        container(column![header, self.filters(localizer), body].spacing(gap::S))
            .padding([gap::S, gap::M])
            .width(Fill)
            .height(size::PANEL)
            .style(style::panel)
            .into()
    }

    /// The log entries, and whether there are any.
    fn entries(&self, localizer: &Localizer) -> (Element<'_, Message>, bool) {
        let rows = self.rows();
        let body: Element<'_, Message> = if rows.is_empty() {
            container(
                text(localizer.text("logs-empty"))
                    .size(font_size::SMALL)
                    .style(style::muted),
            )
            .center(Fill)
            .into()
        } else {
            let rows = rows.iter().map(|row| {
                let words = row.line(&self.time_zone);
                right_click::row_menu(
                    entry_row(row, &self.time_zone),
                    row.entry.sequence,
                    localizer,
                    move |localizer| {
                        vec![right_click::copy(
                            localizer,
                            Message::CopyLine(words.clone()),
                        )]
                    },
                )
            });
            scrollable(column(rows).spacing(gap::XS))
                .anchor_bottom()
                .height(Fill)
                .into()
        };
        let table = column![columns(localizer), body].spacing(gap::S);
        (table.into(), !rows.is_empty())
    }

    fn filters(&self, localizer: &Localizer) -> Element<'_, Message> {
        let level = (!self.shows_tests).then_some(self.filter.level);
        let tests = self.tests.as_ref().map(|_| {
            let words = localizer.text("tests-title");
            tab(words, self.shows_tests, Message::TestsSelected)
        });
        let tabs = row(TABS.into_iter().map(|(of, id)| {
            let words = localizer.text(id);
            tab(words, level == Some(of), Message::LevelSelected(of))
        }))
        .extend(tests)
        .spacing(gap::XXS);
        // The field does not search in the output, but the tabs keep their place.
        if self.shows_tests {
            return tabs.height(FILTERS_HEIGHT).align_y(Vertical::Center).into();
        }
        let search = text_input(&localizer.text("logs-find"), &self.filter.text)
            .on_input(Message::SearchChanged)
            .icon(iced::widget::text_input::Icon {
                font: font::ICONS,
                code_point: Icon::Search.unicode(),
                size: Some(size::ICON_SMALL.into()),
                spacing: gap::XS,
                side: iced::widget::text_input::Side::Left,
            })
            .size(font_size::SMALL)
            .padding([gap::XS, gap::S])
            .width(SEARCH_WIDTH)
            .style(style::field);
        row![tabs, space().width(Fill), search]
            .spacing(gap::S)
            .align_y(Vertical::Center)
            .into()
    }

    fn rows(&self) -> Vec<Row<'_>> {
        let mut rows: Vec<Row<'_>> = Vec::new();
        for entry in self
            .entries
            .iter()
            .filter(|entry| self.filter.matches(entry))
        {
            match rows.last_mut() {
                Some(last) if entry.is_repeat_of(last.entry) => {
                    last.entry = entry;
                    last.times += entry.times();
                }
                _ => rows.push(Row {
                    entry,
                    times: entry.times(),
                }),
            }
        }
        rows
    }

    fn copied(&self) -> Option<String> {
        if self.shows_tests {
            return self.tests.as_ref()?.copied();
        }
        let lines: Vec<String> = self
            .rows()
            .iter()
            .map(|row| row.line(&self.time_zone))
            .collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    fn load(&mut self) {
        let capacity = self.store.capacity();
        for entry in self.store.after(self.last_sequence) {
            self.last_sequence = entry.sequence;
            let is_repeat = self
                .entries
                .back()
                .is_some_and(|last| entry.is_repeat_of(last));
            if is_repeat {
                self.entries.pop_back();
            } else if self.entries.len() == capacity {
                self.entries.pop_front();
            }
            self.entries.push_back(entry);
        }
    }
}

fn changes<P: Future<Output = ()>>(
    signals: impl Stream<Item = ()>,
    pause: impl Fn() -> P,
) -> impl Stream<Item = Message> {
    signals.then(move |()| {
        let pause = pause();
        async move {
            pause.await;
            Message::Changed
        }
    })
}

fn tab<'a>(words: String, is_selected: bool, message: Message) -> Element<'a, Message> {
    button(text(words).size(font_size::SMALL))
        .padding([gap::XXS, gap::S])
        .style(style::tab(is_selected))
        .on_press(message)
        .into()
}

fn columns<'a>(localizer: &Localizer) -> Element<'a, Message> {
    let heading = |id: &str| {
        text(localizer.text(id))
            .size(font_size::CAPTION)
            .line_height(line_height::CAPTION)
            .font(font::UI_MEDIUM)
            .style(style::muted)
    };
    row![
        heading("logs-column-time").width(TIME_WIDTH),
        heading("logs-column-level").width(LEVEL_WIDTH),
        heading("logs-column-area").width(AREA_WIDTH),
        heading("logs-column-message"),
    ]
    .spacing(gap::S)
    .into()
}

fn level_tone(level: Level) -> Tone {
    match level {
        Level::Error => Tone::Danger,
        Level::Warn => Tone::Warning,
        Level::Info => Tone::Info,
        Level::Debug | Level::Trace => Tone::Neutral,
    }
}

fn entry_row<'a>(shown: &Row<'a>, time_zone: &TimeZone) -> Element<'a, Message> {
    let entry = shown.entry;
    let muted = |words: String| {
        text(words)
            .font(font::MONO)
            .size(font_size::SMALL)
            .style(style::muted)
    };
    let level = text(entry.level.as_str())
        .font(font::MONO)
        .size(font_size::SMALL)
        .style(style::tone(level_tone(entry.level)))
        .width(LEVEL_WIDTH);
    let fields = shown.fields();
    let words = row![text(entry.message.as_str()).size(font_size::SMALL)]
        .extend((!fields.is_empty()).then(|| muted(fields).into()))
        .spacing(gap::S)
        .width(Fill)
        .wrap()
        .vertical_spacing(0.0);
    // The number always has its place, so it does not make the message shorter when it comes.
    let times = muted(shown.times())
        .width(TIMES_WIDTH)
        .align_x(Horizontal::Right)
        .wrapping(Wrapping::None);
    row![
        muted(shown.time("%H:%M:%S%.3f", time_zone)).width(TIME_WIDTH),
        level,
        muted(entry.area().to_owned()).width(AREA_WIDTH),
        words,
        times,
    ]
    .spacing(gap::S)
    .align_y(Vertical::Top)
    .into()
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use iced::Rectangle;
    use iced::futures::FutureExt;
    use iced_test::selector::id;
    use iced_test::simulator;
    use jiff::Timestamp;
    use presswork_ui::color::LIGHT;

    use super::*;
    use crate::testing::from_menu;

    fn entry(level: Level, message: &str) -> LogEntry {
        LogEntry {
            level,
            message: message.to_owned(),
            target: "presswork::app".to_owned(),
            ..LogEntry::default()
        }
    }

    fn panel_with(entries: impl IntoIterator<Item = LogEntry>) -> LogPanel {
        let store = LogStore::with_capacity(10);
        for entry in entries {
            store.push(entry);
        }
        LogPanel {
            time_zone: TimeZone::fixed(jiff::tz::offset(2)),
            ..LogPanel::new(store)
        }
    }

    fn one_of_each_level() -> LogPanel {
        panel_with([
            entry(Level::Debug, "Workspace selected"),
            entry(Level::Info, "Compiled"),
            entry(Level::Warn, "Font not found"),
            entry(Level::Error, "Connection lost"),
        ])
    }

    fn messages(panel: &LogPanel) -> Vec<String> {
        panel
            .rows()
            .iter()
            .map(|row| row.entry.message.clone())
            .collect()
    }

    fn click(panel: &mut LogPanel, words: &str) {
        let mut ui = simulator(panel.view(&Localizer::english(), &LIGHT));
        ui.click(words).unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        for message in messages {
            panel.update(message);
        }
    }

    fn times(panel: &LogPanel) -> Vec<usize> {
        panel.rows().iter().map(|row| row.times).collect()
    }

    #[test]
    fn starts_closed() {
        assert!(!LogPanel::new(LogStore::with_capacity(10)).is_open());
    }

    #[test]
    fn toggle_opens_and_closes_the_panel() {
        let mut panel = LogPanel::new(LogStore::with_capacity(10));

        panel.update(Message::Toggle);
        assert!(panel.is_open());

        panel.update(Message::Toggle);
        assert!(!panel.is_open());
    }

    #[test]
    fn loads_the_entries_that_exist_at_the_start() {
        let store = LogStore::with_capacity(10);
        store.push(entry(Level::Info, "Presswork started"));

        let panel = LogPanel::new(store);

        assert_eq!(messages(&panel), ["Presswork started"]);
    }

    #[test]
    fn changed_adds_the_new_entries() {
        let store = LogStore::with_capacity(10);
        let mut panel = LogPanel::new(store.clone());

        store.push(entry(Level::Info, "Compiled"));
        panel.update(Message::Changed);

        assert_eq!(messages(&panel), ["Compiled"]);
    }

    #[test]
    fn the_panel_starts_with_the_entries_of_all_levels() {
        assert_eq!(messages(&one_of_each_level()).len(), 4);
    }

    #[test]
    fn the_warnings_tab_shows_only_warnings() {
        let mut panel = one_of_each_level();

        click(&mut panel, "Warnings");

        assert_eq!(messages(&panel), ["Font not found"]);
    }

    #[test]
    fn the_errors_tab_shows_only_errors() {
        let mut panel = one_of_each_level();

        click(&mut panel, "Errors");

        assert_eq!(messages(&panel), ["Connection lost"]);
    }

    #[test]
    fn the_all_tab_brings_the_other_entries_back() {
        let mut panel = one_of_each_level();
        click(&mut panel, "Errors");

        click(&mut panel, "All");

        assert_eq!(messages(&panel).len(), 4);
    }

    #[test]
    fn toggle_opens_the_panel_at_all_entries() {
        let mut panel = one_of_each_level();
        panel.update(Message::Show(Level::Error));
        panel.update(Message::Close);

        panel.update(Message::Toggle);

        assert_eq!(messages(&panel).len(), 4);
    }

    #[test]
    fn equal_entries_side_by_side_are_one_row_with_their_number() {
        let panel = panel_with([
            entry(Level::Info, "Compiled"),
            entry(Level::Error, "Cannot find id"),
            entry(Level::Error, "Cannot find id"),
            entry(Level::Error, "Cannot find id"),
        ]);

        let mut ui = simulator(panel.view(&Localizer::english(), &LIGHT));

        assert_eq!(messages(&panel), ["Compiled", "Cannot find id"]);
        assert!(ui.find("× 3").is_ok());
        assert!(ui.find("× 1").is_err());
    }

    #[test]
    fn a_row_for_many_entries_has_the_time_of_the_last_one() {
        let panel = panel_with([1, 2].map(|second| LogEntry {
            time: Timestamp::constant(second, 0),
            ..entry(Level::Error, "Cannot find id")
        }));

        let mut ui = simulator(panel.view(&Localizer::english(), &LIGHT));

        assert!(ui.find("02:00:02.000").is_ok());
    }

    #[test]
    fn an_entry_that_comes_again_later_adds_to_its_row() {
        let store = LogStore::with_capacity(10);
        store.push(entry(Level::Error, "Cannot find id"));
        let mut panel = LogPanel::new(store.clone());

        for _ in 0..2 {
            store.push(entry(Level::Error, "Cannot find id"));
            panel.update(Message::Changed);
        }

        assert_eq!(times(&panel), [3]);
    }

    #[test]
    fn equal_errors_are_one_row_if_the_tab_hides_the_entries_between_them() {
        let mut panel = panel_with([
            entry(Level::Error, "Cannot find id"),
            entry(Level::Info, "Compiled"),
            entry(Level::Error, "Cannot find id"),
        ]);
        assert_eq!(times(&panel), [1, 1, 1]);

        panel.update(Message::LevelSelected(Some(Level::Error)));

        assert_eq!(times(&panel), [2]);
    }

    fn row_bounds(message: &str, fields: &[(String, String)], times: usize) -> [Rectangle; 3] {
        crate::testing::load_fonts();
        let entry = LogEntry {
            fields: fields.to_vec(),
            ..entry(Level::Error, message)
        };
        let row = Row {
            entry: &entry,
            times,
        };
        let shown = container(entry_row(&row, &TimeZone::UTC)).id("row");
        let mut ui = simulator(container(shown).width(700));
        let row = ui.find(id("row")).unwrap().bounds();
        let message = ui.find(message).unwrap().bounds();
        let fields = ui.find("id=44").map_or(row, |fields| fields.bounds());
        [row, message, fields]
    }

    #[test]
    fn the_number_of_equal_entries_does_not_change_the_height_of_a_row() {
        for words in 1..40 {
            let message = ["word"; 40][..words].join(" ");

            let [once, ..] = row_bounds(&message, &[], 1);
            let [often, ..] = row_bounds(&message, &[], 12_345);

            assert!((once.height - often.height).abs() < 0.01, "{words}");
        }
    }

    #[test]
    fn the_fields_of_a_long_message_get_their_own_line() {
        let field = [("id".to_owned(), "44".to_owned())];
        let [short, message, fields] = row_bounds("Lost", &field, 1);
        assert!((fields.y - message.y).abs() < 0.01);

        let long = ["word"; 200].join(" ");
        let [row, message, fields] = row_bounds(&long, &field, 1);

        assert!((fields.x - message.x).abs() < 0.01, "{fields:?}");
        assert!(fields.y >= message.y + message.height, "{fields:?}");
        assert!((row.height - message.height - short.height).abs() < 0.01);
    }

    #[test]
    fn copy_gives_one_line_for_each_row_with_the_oldest_first() {
        let time = |second| Timestamp::constant(second, 120_000_000);
        let mut panel = panel_with([
            LogEntry {
                time: time(0),
                fields: vec![("pages".to_owned(), "214".to_owned())],
                ..entry(Level::Info, "Compiled")
            },
            LogEntry {
                time: time(1),
                ..entry(Level::Error, "Cannot find id")
            },
            LogEntry {
                time: time(2),
                ..entry(Level::Error, "Cannot find id")
            },
        ]);

        let copied = panel.update(Message::Copy);

        assert_eq!(
            copied.as_deref(),
            Some(
                "1970-01-01 02:00:00.120 INFO app Compiled pages=214\n\
                 1970-01-01 02:00:02.120 ERROR app Cannot find id × 2"
            )
        );
    }

    #[test]
    fn copy_gives_only_the_rows_of_the_tab_and_the_search() {
        let mut panel = panel_with([
            entry(Level::Info, "Connection made"),
            entry(Level::Error, "Font not found"),
            entry(Level::Error, "Connection lost"),
        ]);
        panel.update(Message::LevelSelected(Some(Level::Error)));
        panel.update(Message::SearchChanged("connection".to_owned()));

        let copied = panel.update(Message::Copy).unwrap();

        assert!(copied.ends_with("ERROR app Connection lost"), "{copied}");
        assert_eq!(copied.lines().count(), 1);
    }

    #[test]
    fn a_message_with_many_lines_is_one_line_in_the_copy() {
        let mut panel = panel_with([entry(Level::Error, "It failed:\r\n\nno place")]);

        let copied = panel.update(Message::Copy).unwrap();

        assert!(copied.ends_with("It failed: no place"), "{copied}");
        assert_eq!(copied.lines().count(), 1);
    }

    #[test]
    fn the_output_of_the_tests_has_a_tab_after_their_first_run() {
        let mut panel = panel_with([entry(Level::Info, "Started")]);
        panel.update(Message::Toggle);
        let tests = Localizer::english().text("tests-title");
        let has_tab = |panel: &LogPanel| {
            let mut ui = simulator(panel.view(&Localizer::english(), &LIGHT));
            ui.find(tests.as_str()).is_ok()
        };
        assert!(!has_tab(&panel));

        panel.start_tests();
        panel.add_test_output("test_ink PASSED\n");
        assert!(!panel.shows_tests());
        click(&mut panel, &tests);
        assert!(panel.shows_tests());
        assert_eq!(panel.copied().as_deref(), Some("test_ink PASSED\n"));
        click(&mut panel, "All");
        assert!(!panel.shows_tests());

        panel.close_project();
        assert!(!has_tab(&panel));
    }

    #[test]
    fn a_new_run_replaces_the_output_of_the_tests() {
        let mut panel = panel_with([]);
        panel.start_tests();
        panel.add_test_output("old\n");

        panel.start_tests();
        panel.add_test_output("new\n");

        panel.update(Message::ShowTests(None));
        assert_eq!(panel.copied().as_deref(), Some("new\n"));
    }

    #[test]
    fn copy_without_rows_gives_nothing() {
        assert_eq!(panel_with([]).update(Message::Copy), None);
    }

    #[test]
    fn a_click_on_the_copy_button_sends_copy() {
        let panel = one_of_each_level();
        let mut ui = simulator(panel.view(&Localizer::english(), &LIGHT));

        ui.click(id(COPY)).unwrap();

        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            matches!(messages.as_slice(), [Message::Copy]),
            "{messages:?}"
        );
    }

    #[test]
    fn the_copy_button_shows_only_with_rows() {
        let localizer = Localizer::english();
        let mut panel = one_of_each_level();
        assert!(
            simulator(panel.view(&localizer, &LIGHT))
                .find(id(COPY))
                .is_ok()
        );

        panel.update(Message::SearchChanged("nothing".to_owned()));

        assert!(
            simulator(panel.view(&localizer, &LIGHT))
                .find(id(COPY))
                .is_err()
        );
    }

    #[test]
    fn an_update_waits_for_its_pause() {
        let store = LogStore::with_capacity(10);
        let mut changes = Box::pin(changes(store.watch(), std::future::pending));

        store.push(entry(Level::Error, "a"));

        assert!(changes.next().now_or_never().is_none());
    }

    #[test]
    fn the_entries_of_one_pause_give_one_more_update() {
        let store = LogStore::with_capacity(100);
        let pauses = Cell::new(0);
        let pause = || {
            if pauses.replace(pauses.get() + 1) == 0 {
                for number in 0..50 {
                    store.push(entry(Level::Error, &number.to_string()));
                }
            }
            std::future::ready(())
        };
        let mut changes = Box::pin(changes(store.watch(), pause));
        store.push(entry(Level::Error, "first"));

        let updates = (0..9).map_while(|_| changes.next().now_or_never()).count();

        assert_eq!(updates, 2);
    }

    #[test]
    fn search_hides_entries_without_the_text() {
        let store = LogStore::with_capacity(10);
        store.push(entry(Level::Info, "Compiled"));
        store.push(entry(Level::Info, "Exported"));
        let mut panel = LogPanel::new(store);

        panel.update(Message::SearchChanged("export".to_owned()));

        assert_eq!(messages(&panel), ["Exported"]);
    }

    #[test]
    fn counts_the_errors_and_the_warnings() {
        let store = LogStore::with_capacity(10);
        for level in [Level::Error, Level::Warn, Level::Warn, Level::Info] {
            store.push(entry(level, "a"));
        }

        store.push(LogEntry {
            target: "wgpu_core::device".to_owned(),
            ..entry(Level::Warn, "a")
        });

        let panel = LogPanel::new(store);

        assert_eq!(panel.counts(), (1, 2));
    }

    #[test]
    fn show_opens_the_panel_at_a_level() {
        let mut panel = LogPanel::new(LogStore::with_capacity(10));

        panel.update(Message::Show(Level::Error));

        assert!(panel.is_open());
        assert_eq!(panel.filter.level, Some(Level::Error));
    }

    #[test]
    fn keeps_at_most_the_capacity_of_the_store() {
        let store = LogStore::with_capacity(2);
        let mut panel = LogPanel::new(store.clone());

        for message in ["a", "b", "c"] {
            store.push(entry(Level::Info, message));
            panel.update(Message::Changed);
        }

        assert_eq!(messages(&panel), ["b", "c"]);
    }

    #[test]
    fn view_shows_the_messages_of_the_entries() {
        let store = LogStore::with_capacity(10);
        store.push(entry(Level::Info, "Compiled"));
        let panel = LogPanel::new(store);
        let localizer = Localizer::english();

        let mut ui = simulator(panel.view(&localizer, &LIGHT));

        assert!(ui.find("Compiled").is_ok());
    }

    #[test]
    fn view_tells_when_no_entry_agrees_with_the_filter() {
        let panel = LogPanel::new(LogStore::with_capacity(10));
        let localizer = Localizer::english();

        let mut ui = simulator(panel.view(&localizer, &LIGHT));

        assert!(ui.find("No log entries agree with the filter.").is_ok());
    }

    #[test]
    fn the_hide_button_closes_the_panel() {
        let panel = LogPanel::new(LogStore::with_capacity(10));
        let mut ui = simulator(panel.view(&Localizer::english(), &LIGHT));

        ui.click(id(tool_header::hide_id("logs"))).unwrap();

        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            matches!(messages.as_slice(), [Message::Close]),
            "{messages:?}"
        );
    }

    #[test]
    fn each_text_of_the_panel_has_english_text() {
        let localizer = Localizer::english();
        let ids = [
            "logs-toggle",
            "logs-title",
            "logs-find",
            "logs-empty",
            "logs-column-time",
            "logs-column-level",
            "logs-column-area",
            "logs-column-message",
            "logs-copy",
            "logs-copy-output",
        ]
        .into_iter()
        .chain(TABS.map(|(_, id)| id));

        for id in ids {
            assert_ne!(localizer.text(id), id);
        }
    }

    #[test]
    fn the_menu_of_a_line_copies_only_that_line() {
        let mut panel = one_of_each_level();
        let localizer = Localizer::english();

        let messages = from_menu(
            simulator(panel.view(&localizer, &LIGHT)),
            "Font not found",
            "Copy the text",
        );

        let copied = messages
            .into_iter()
            .find_map(|message| panel.update(message))
            .unwrap();
        assert!(copied.ends_with("Font not found"), "{copied}");
        assert_eq!(copied.lines().count(), 1);
    }
}
