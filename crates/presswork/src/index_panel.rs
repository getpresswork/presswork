use iced::alignment::Vertical;
use iced::keyboard::{self, key};
use iced::widget::{button, column, container, row, tooltip};
use iced::{Element, Event, Fill, event, padding, window};
use presswork_typst::{Analysis, BookIndex, IndexTerm, SourceRange};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::style;
use presswork_ui::widget::{scrollable, small_button};
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font_size, size, space as gap};

use crate::chrome;
use crate::i18n::{FluentArgs, Localizer};
use crate::{right_click, tool_header};

pub(crate) const NAME_INPUT: &str = "index-name-input";
const MAX_INDENT: u16 = 6;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 12] = [
    "index-title",
    "index-toggle",
    "menu-index",
    "index-mark",
    "index-print",
    "index-empty",
    "index-see",
    "index-rename",
    "index-needs-project",
    "index-needs-words",
    "index-file-taken",
    "index-needs-engine",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    Toggle,
    Mark,
    Print,
    Go(usize),
    Rename(usize),
    Name(String),
    SubmitName,
    CancelName,
    Copy(String),
}

#[derive(Debug, Default)]
pub(crate) struct IndexPanel {
    open: bool,
    index: BookIndex,
    selected: Option<Vec<String>>,
    next: usize,
    renaming: Option<(Vec<String>, String)>,
}

impl IndexPanel {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
        self.renaming = None;
    }

    pub(crate) fn open(&mut self) {
        self.open = true;
    }

    pub(crate) fn set_analysis(&mut self, analysis: Option<&Analysis>) {
        self.index = analysis.map_or_else(BookIndex::default, Analysis::book_index);
    }

    pub(crate) fn go(&mut self, place: usize) -> Option<SourceRange> {
        let term = self.index.terms.get(place)?;
        if self.selected.as_ref() == Some(&term.path) {
            self.next += 1;
        } else {
            self.selected = Some(term.path.clone());
            self.next = 0;
        }
        let count = term.marks.len().max(1);
        term.marks.get(self.next % count).cloned()
    }

    pub(crate) fn start_rename(&mut self, place: usize) {
        self.renaming = self.index.terms.get(place).and_then(|term| {
            let name = term.path.last()?.clone();
            Some((term.path.clone(), name))
        });
    }

    pub(crate) fn is_renaming(&self) -> bool {
        self.open && self.renaming.is_some()
    }

    pub(crate) fn set_name(&mut self, name: String) {
        if let Some((_, renaming)) = &mut self.renaming {
            *renaming = name;
        }
    }

    pub(crate) fn cancel_rename(&mut self) {
        self.renaming = None;
    }

    pub(crate) fn take_rename(&mut self) -> Option<(Vec<String>, String)> {
        let (path, name) = self.renaming.take()?;
        let name = name.trim().to_owned();
        (!name.is_empty() && path.last() != Some(&name)).then_some((path, name))
    }

    pub(crate) fn view(
        &self,
        localizer: &Localizer,
        note: Option<String>,
        can_mark: bool,
    ) -> Element<'_, Message> {
        let mut actions = vec![tool_header::action(
            Icon::Plus,
            localizer.text("index-mark"),
            Message::Mark,
            "index-mark",
        )];
        if !self.index.terms.is_empty() && !self.index.is_printed {
            actions.push(tool_header::action(
                Icon::BookPlus,
                localizer.text("index-print"),
                Message::Print,
                "index-print",
            ));
        }
        let body: Element<'_, Message> = if let Some(note) = note {
            tool_header::inset(text(note).size(font_size::SMALL).style(style::muted))
        } else if self.index.terms.is_empty() {
            tool_header::inset(
                column![
                    text(localizer.text("index-empty"))
                        .size(font_size::SMALL)
                        .style(style::muted),
                    small_button(localizer.text("index-mark"), style::secondary)
                        .on_press_maybe(can_mark.then_some(Message::Mark)),
                ]
                .spacing(gap::S),
            )
        } else {
            let rows = self
                .index
                .terms
                .iter()
                .enumerate()
                .map(|(place, term)| self.term_row(place, term, localizer));
            scrollable(column(rows).spacing(gap::XXS))
                .height(Fill)
                .into()
        };
        container(
            column![
                tool_header::inset(tool_header::view(
                    localizer,
                    "index",
                    localizer.text("index-title"),
                    actions,
                    Message::Toggle,
                )),
                body
            ]
            .spacing(gap::S),
        )
        .padding(tool_header::AROUND_LISTS)
        .width(Fill)
        .height(Fill)
        .style(style::panel)
        .into()
    }

    fn term_row<'a>(
        &'a self,
        place: usize,
        term: &'a IndexTerm,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let depth = u16::try_from(term.path.len().saturating_sub(1))
            .unwrap_or(MAX_INDENT)
            .min(MAX_INDENT);
        let indent = f32::from(depth) * gap::M;
        if let Some((path, name)) = &self.renaming
            && *path == term.path
        {
            let field = text_input("", name)
                .id(NAME_INPUT)
                .on_input(Message::Name)
                .on_submit(Message::SubmitName)
                .size(font_size::SMALL)
                .padding([gap::XS, gap::S])
                .style(style::field);
            return container(field).padding(padding::left(indent)).into();
        }
        let selected = self.selected.as_ref() == Some(&term.path);
        let name = term.path.last().map_or("", String::as_str);
        let content = row![
            line(name).width(Fill),
            text(places(term, localizer))
                .size(font_size::SMALL)
                .style(style::muted),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let entry = button(content)
            .padding(
                padding::left(gap::S + indent)
                    .right(gap::S)
                    .top(gap::XS)
                    .bottom(gap::XS),
            )
            .width(Fill)
            .style(style::list_item(selected))
            .on_press(Message::Go(place));
        let rename = (selected && !term.marks.is_empty()).then(|| {
            let pencil = button(icon(Icon::Pencil).size(size::ICON_SMALL))
                .padding(gap::XS)
                .style(style::ghost)
                .on_press(Message::Rename(place));
            chrome::tip(
                pencil,
                localizer.text("index-rename"),
                tooltip::Position::Left,
            )
        });
        let row = row![entry]
            .push(rename)
            .spacing(gap::XXS)
            .align_y(Vertical::Center);
        let has_marks = !term.marks.is_empty();
        right_click::row_menu(row, &term.path, localizer, move |localizer| {
            let rename = Message::Rename(place);
            vec![
                right_click::go(localizer, Message::Go(place)),
                right_click::entry(localizer, Icon::Pencil, "index-rename", rename)
                    .enabled(has_marks),
                right_click::copy(localizer, Message::Copy(name.to_owned())),
            ]
        })
    }
}

pub(crate) fn panel_key(
    event: Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    let Event::Keyboard(keyboard::Event::KeyPressed { key: pressed, .. }) = event else {
        return None;
    };
    (pressed == keyboard::Key::Named(key::Named::Escape)).then_some(Message::CancelName)
}

fn places(term: &IndexTerm, localizer: &Localizer) -> String {
    let mut places: Vec<String> = term.pages.iter().map(|page| page.label.clone()).collect();
    if !term.see.is_empty() {
        let mut args = FluentArgs::new();
        args.set("terms", term.see.join("; "));
        places.push(localizer.format("index-see", &args));
    }
    places.join(", ")
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_typst::{IndexPage, PagePoint};

    use super::*;
    use crate::testing::from_menu;

    fn term(path: &[&str], pages: &[&str], marks: &[usize]) -> IndexTerm {
        IndexTerm {
            path: path.iter().map(|name| (*name).to_owned()).collect(),
            pages: pages
                .iter()
                .map(|label| IndexPage {
                    label: (*label).to_owned(),
                    point: PagePoint {
                        page: 0,
                        x: 0.0,
                        y: 0.0,
                    },
                })
                .collect(),
            see: Vec::new(),
            marks: marks
                .iter()
                .map(|start| SourceRange::Main(*start..start + 5))
                .collect(),
        }
    }

    fn panel() -> IndexPanel {
        let mut stock = term(&["stock"], &[], &[40]);
        stock.see = vec!["paper".to_owned()];
        IndexPanel {
            open: true,
            index: BookIndex {
                terms: vec![
                    term(&["paper"], &["1", "3"], &[10, 30]),
                    term(&["paper", "grain"], &["1"], &[20]),
                    stock,
                ],
                is_printed: false,
            },
            ..IndexPanel::default()
        }
    }

    fn shows(panel: &IndexPanel, words: &str) -> bool {
        simulator(panel.view(&Localizer::english(), None, true))
            .find(words)
            .is_ok()
    }

    fn clicks(panel: &IndexPanel, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(&localizer, None, true));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    #[test]
    fn each_text_of_the_index_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_panel_shows_the_terms_with_their_pages() {
        let panel = panel();

        for words in ["Book index", "paper", "1, 3", "grain", "see paper"] {
            assert!(shows(&panel, words), "{words}");
        }
        assert_eq!(clicks(&panel, "grain"), [Message::Go(1)]);
    }

    #[test]
    fn a_click_goes_to_each_mark_of_the_term_in_turn() {
        let mut panel = panel();

        let places: Vec<_> = (0..3).map(|_| panel.go(0)).collect();
        assert_eq!(
            places,
            [
                Some(SourceRange::Main(10..15)),
                Some(SourceRange::Main(30..35)),
                Some(SourceRange::Main(10..15)),
            ]
        );
        assert_eq!(panel.go(1), Some(SourceRange::Main(20..25)));
        assert_eq!(panel.go(9), None);
    }

    #[test]
    fn a_new_name_needs_words_and_a_change() {
        let mut panel = panel();
        panel.start_rename(1);
        assert_eq!(panel.take_rename(), None);

        panel.start_rename(1);
        panel.set_name("  fiber ".to_owned());
        assert_eq!(
            panel.take_rename(),
            Some((
                vec!["paper".to_owned(), "grain".to_owned()],
                "fiber".to_owned()
            ))
        );

        panel.start_rename(1);
        panel.set_name(" ".to_owned());
        assert_eq!(panel.take_rename(), None);
        panel.start_rename(9);
        assert!(panel.renaming.is_none());
    }

    #[test]
    fn escape_keeps_the_old_name() {
        let mut panel = panel();
        panel.start_rename(0);
        assert!(panel.is_renaming());
        let id = window::Id::unique();
        let press = crate::testing::key_press;

        assert_eq!(
            panel_key(press(key::Named::Escape), event::Status::Captured, id),
            Some(Message::CancelName)
        );
        assert_eq!(
            panel_key(press(key::Named::Enter), event::Status::Ignored, id),
            None
        );
        panel.cancel_rename();
        assert!(!panel.is_renaming());
    }

    #[test]
    fn an_empty_index_tells_how_to_start() {
        let panel = IndexPanel::default();

        assert!(shows(&panel, "Mark the selected words"));
        assert_eq!(clicks(&panel, "Mark the selected words"), [Message::Mark]);
        assert!(
            simulator(panel.view(&Localizer::english(), Some("No engine".to_owned()), true))
                .find("No engine")
                .is_ok()
        );
    }

    #[test]
    fn the_menu_of_a_term_has_its_commands() {
        let panel = panel();
        let localizer = Localizer::english();
        let chosen = |command| {
            let ui = simulator(panel.view(&localizer, None, true));
            from_menu(ui, "grain", command)
        };

        assert_eq!(chosen("Go to this place"), [Message::Go(1)]);
        assert_eq!(chosen("Change the name of the term"), [Message::Rename(1)]);
        assert_eq!(chosen("Copy the text"), [Message::Copy("grain".to_owned())]);
    }
}
