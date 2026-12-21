use std::path::Path;

use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, text};
use iced::{Element, Fill, padding};
use presswork_typst::{Heading, SourceRange};
use presswork_ui::widget::scrollable;
use presswork_ui::{font, font_size, size, space as gap, style};

use crate::i18n::Localizer;

const MAX_INDENT_LEVEL: u16 = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Message {
    Toggle,
    Select(usize),
}

#[derive(Debug)]
pub(crate) struct OutlinePanel {
    open: bool,
    headings: Vec<Heading>,
}

impl Default for OutlinePanel {
    fn default() -> Self {
        Self {
            open: true,
            headings: Vec::new(),
        }
    }
}

impl OutlinePanel {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub(crate) fn set_headings(&mut self, headings: Vec<Heading>) {
        self.headings = headings;
    }

    pub(crate) fn heading(&self, index: usize) -> Option<&Heading> {
        self.headings.get(index)
    }

    pub(crate) fn current(&self, cursor: usize) -> Option<usize> {
        self.headings
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, heading)| match &heading.source {
                Some(SourceRange::Main(range)) if range.start <= cursor => Some(index),
                _ => None,
            })
    }

    pub(crate) fn trail(&self, file: Option<&Path>, cursor: usize) -> Vec<usize> {
        let mut trail: Vec<usize> = Vec::new();
        for (index, heading) in self.headings.iter().enumerate() {
            let start = match (&heading.source, file) {
                (Some(SourceRange::Main(range)), None) => range.start,
                (Some(SourceRange::File(path, range)), Some(file)) if path == file => range.start,
                _ => continue,
            };
            if start > cursor {
                break;
            }
            while trail
                .last()
                .is_some_and(|last| self.headings[*last].level >= heading.level)
            {
                trail.pop();
            }
            trail.push(index);
        }
        trail
    }

    pub(crate) fn trail_view(&self, trail: &[usize]) -> Element<'_, Message> {
        let mut crumbs = row![].spacing(gap::XXS).align_y(Vertical::Center);
        for (position, index) in trail.iter().enumerate() {
            let Some(heading) = self.headings.get(*index) else {
                continue;
            };
            if position > 0 {
                crumbs = crumbs.push(text("›").size(font_size::SMALL).style(style::muted));
            }
            crumbs = crumbs.push(
                button(text(heading.title.as_str()).size(font_size::SMALL))
                    .padding([0.0, gap::XS])
                    .style(style::ghost)
                    .on_press(Message::Select(*index)),
            );
        }
        container(crumbs)
            .padding([gap::XXS, gap::S])
            .width(Fill)
            .into()
    }

    pub(crate) fn view(
        &self,
        localizer: &Localizer,
        cursor: Option<usize>,
        note: Option<String>,
    ) -> Element<'_, Message> {
        let note = note.or_else(|| {
            self.headings
                .is_empty()
                .then(|| localizer.text("outline-empty"))
        });
        let body: Element<'_, Message> = if let Some(note) = note {
            text(note).size(font_size::SMALL).style(style::muted).into()
        } else {
            let current = cursor.and_then(|cursor| self.current(cursor));
            let rows = self
                .headings
                .iter()
                .enumerate()
                .map(|(index, heading)| heading_row(index, heading, current == Some(index)));
            scrollable(column(rows).spacing(gap::XXS))
                .height(Fill)
                .into()
        };
        container(
            column![
                text(localizer.text("outline-title")).font(font::UI_SEMIBOLD),
                body
            ]
            .spacing(gap::S),
        )
        .padding([gap::S, gap::S])
        .width(size::PANEL)
        .height(Fill)
        .style(style::page)
        .into()
    }
}

fn heading_row(index: usize, heading: &Heading, current: bool) -> Element<'_, Message> {
    let title = match &heading.number {
        Some(number) => format!("{number} {}", heading.title),
        None => heading.title.clone(),
    };
    let depth = u16::try_from(heading.level.saturating_sub(1))
        .unwrap_or(MAX_INDENT_LEVEL)
        .min(MAX_INDENT_LEVEL);
    let content = row![
        container(
            text(title)
                .size(font_size::BODY)
                .wrapping(text::Wrapping::None)
        )
        .width(Fill)
        .clip(true),
        text(heading.page.clone().unwrap_or_default())
            .font(font::MONO)
            .size(font_size::SMALL)
            .style(style::muted)
    ]
    .spacing(gap::S)
    .align_y(Vertical::Center);
    button(content)
        .padding(
            padding::left(gap::S + f32::from(depth) * gap::M)
                .right(gap::S)
                .top(gap::XS)
                .bottom(gap::XS),
        )
        .width(Fill)
        .style(style::list_item(current))
        .on_press(Message::Select(index))
        .into()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use iced_test::simulator;

    fn heading(title: &str, source: Option<SourceRange>) -> Heading {
        Heading {
            level: 1,
            number: None,
            title: title.to_owned(),
            source,
            point: None,
            page: None,
        }
    }

    fn panel() -> OutlinePanel {
        let mut panel = OutlinePanel::default();
        panel.set_headings(vec![
            heading("One", Some(SourceRange::Main(0..5))),
            heading(
                "Part",
                Some(SourceRange::File(PathBuf::from("part.typ"), 0..6)),
            ),
            heading("Two", Some(SourceRange::Main(20..25))),
        ]);
        panel
    }

    fn nested() -> OutlinePanel {
        let level = |level, title: &str, start| Heading {
            level,
            ..heading(title, Some(SourceRange::Main(start..start + 3)))
        };
        let mut panel = OutlinePanel::default();
        panel.set_headings(vec![
            level(1, "Book", 0),
            level(2, "Paper", 10),
            heading(
                "Away",
                Some(SourceRange::File(PathBuf::from("a.typ"), 0..3)),
            ),
            level(3, "Weights", 20),
            level(2, "Ink", 40),
        ]);
        panel
    }

    #[test]
    fn the_trail_goes_from_the_top_heading_to_the_heading_of_the_cursor() {
        let panel = nested();

        assert_eq!(panel.trail(None, 25), [0, 1, 3]);
        assert_eq!(panel.trail(None, 45), [0, 4]);
        assert_eq!(panel.trail(None, 5), [0]);
        assert_eq!(panel.trail(Some(Path::new("a.typ")), 1), [2]);
        assert_eq!(
            panel.trail(Some(Path::new("b.typ")), 1),
            Vec::<usize>::new()
        );
    }

    #[test]
    fn a_click_on_a_crumb_goes_to_its_heading() {
        let panel = nested();
        let mut ui = simulator(panel.trail_view(&[0, 1, 3]));

        assert!(ui.find("›").is_ok());
        ui.click("Paper").unwrap();

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Message::Select(1)]);
    }

    #[test]
    fn starts_open() {
        assert!(OutlinePanel::default().is_open());
    }

    #[test]
    fn toggle_closes_and_opens_the_panel() {
        let mut panel = OutlinePanel::default();

        panel.toggle();
        assert!(!panel.is_open());

        panel.toggle();
        assert!(panel.is_open());
    }

    #[test]
    fn the_current_heading_is_the_last_heading_before_the_cursor() {
        let panel = panel();

        assert_eq!(panel.current(3), Some(0));
        assert_eq!(panel.current(19), Some(0));
        assert_eq!(panel.current(20), Some(2));
    }

    #[test]
    fn text_before_the_first_heading_has_no_current_heading() {
        let mut panel = OutlinePanel::default();
        panel.set_headings(vec![heading("One", Some(SourceRange::Main(10..15)))]);

        assert_eq!(panel.current(4), None);
    }

    #[test]
    fn view_shows_the_number_the_title_and_the_page_of_each_heading() {
        let mut panel = OutlinePanel::default();
        panel.set_headings(vec![Heading {
            number: Some("1.2".to_owned()),
            page: Some("iv".to_owned()),
            ..heading("Methods", Some(SourceRange::Main(0..10)))
        }]);
        let localizer = Localizer::english();

        let mut ui = simulator(panel.view(&localizer, Some(0), None));

        assert!(ui.find("1.2 Methods").is_ok());
        assert!(ui.find("iv").is_ok());
    }

    #[test]
    fn a_click_on_a_heading_selects_it() {
        let panel = panel();
        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(&localizer, Some(0), None));

        ui.click("Two").unwrap();

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Message::Select(2)]);
    }

    #[test]
    fn view_tells_when_the_document_has_no_headings() {
        let panel = OutlinePanel::default();
        let localizer = Localizer::english();

        let mut ui = simulator(panel.view(&localizer, Some(0), None));

        assert!(ui.find("The document has no headings.").is_ok());
    }

    #[test]
    fn a_note_replaces_the_headings() {
        let panel = panel();
        let localizer = Localizer::english();

        let mut ui = simulator(panel.view(&localizer, Some(0), Some("A note.".to_owned())));

        assert!(ui.find("A note.").is_ok());
        assert!(ui.find("One").is_err());
    }

    #[test]
    fn each_text_of_the_panel_has_english_text() {
        let localizer = Localizer::english();

        for id in [
            "outline-title",
            "outline-toggle",
            "outline-empty",
            "outline-needs-engine",
        ] {
            assert_ne!(localizer.text(id), id);
        }
    }
}
