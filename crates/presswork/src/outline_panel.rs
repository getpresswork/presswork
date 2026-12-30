use std::path::Path;

use iced::alignment::Vertical;
use iced::widget::{button, column, container, responsive, row, space};
use iced::{Element, Fill, padding};
use presswork_typst::{Analysis, Figure, Heading, LabelKind, PagePoint, SourceRange};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::rows::Rows;
use presswork_ui::skeleton::skeleton;
use presswork_ui::widget::scrollable;
use presswork_ui::widget::text;
use presswork_ui::{font, font_size, size, space as gap, style};

use crate::i18n::Localizer;
use crate::{right_click, tool_header};

const MAX_INDENT_LEVEL: u16 = 6;
pub(crate) const LIST: &str = "outline-list";
const CURRENT_CRUMB: f32 = 0.5;
const WAITING_ROWS: usize = 6;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Message {
    Toggle,
    Select(usize),
    SelectFigure(usize),
    Scrolled(f32),
    Copy(String),
}

#[derive(PartialEq)]
enum Row {
    Heading(usize),
    Figure(usize, usize),
}

#[derive(Debug)]
pub(crate) struct OutlinePanel {
    open: bool,
    headings: Vec<Heading>,
    figures: Vec<Figure>,
    has_pages: bool,
    top: f32,
    followed: Option<usize>,
}

const ROWS: Rows = Rows {
    count: 0,
    height: size::ROW + gap::XXS,
};

impl Default for OutlinePanel {
    fn default() -> Self {
        Self {
            open: true,
            headings: Vec::new(),
            figures: Vec::new(),
            has_pages: false,
            top: 0.0,
            followed: None,
        }
    }
}

impl OutlinePanel {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
        self.top = 0.0;
    }

    pub(crate) fn scrolled(&mut self, top: f32) {
        self.top = top;
    }

    pub(crate) fn set_headings(&mut self, headings: Vec<Heading>) {
        self.headings = headings;
    }

    pub(crate) fn set_analysis(&mut self, analysis: Option<&Analysis>) {
        self.set_headings(analysis.map_or_else(Vec::new, Analysis::outline));
        self.figures = analysis.map_or_else(Vec::new, Analysis::figures);
        self.has_pages = analysis.is_some();
    }

    pub(crate) fn headings(&self) -> &[Heading] {
        &self.headings
    }

    pub(crate) fn figures(&self) -> &[Figure] {
        &self.figures
    }

    /// The place of the heading before an offset, or of the first heading in the file.
    pub(crate) fn place_near(&self, file: Option<&Path>, offset: usize) -> Option<PagePoint> {
        let before = self.trail(file, offset).last().copied();
        let in_file = |heading: &&Heading| match &heading.source {
            Some(SourceRange::Main(_)) => file.is_none(),
            Some(SourceRange::File(path, _)) => file == Some(path.as_path()),
            None => false,
        };
        before
            .and_then(|index| self.headings.get(index))
            .or_else(|| self.headings.iter().find(in_file))
            .and_then(|heading| heading.point)
    }

    pub(crate) fn heading(&self, index: usize) -> Option<&Heading> {
        self.headings.get(index)
    }

    pub(crate) fn figure(&self, index: usize) -> Option<&Figure> {
        self.figures.get(index)
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut next = 0;
        let mut level = 0;
        for (index, heading) in self.headings.iter().enumerate() {
            while self
                .figures
                .get(next)
                .is_some_and(|figure| comes_before(figure.point, heading.point))
            {
                rows.push(Row::Figure(next, level));
                next += 1;
            }
            rows.push(Row::Heading(index));
            level = heading.level;
        }
        rows.extend((next..self.figures.len()).map(|index| Row::Figure(index, level)));
        rows
    }

    pub(crate) fn follow(&mut self, current: Option<usize>) -> Option<f32> {
        let current = current.filter(|_| self.open);
        if self.followed == current {
            return None;
        }
        self.followed = current;
        let current = Row::Heading(current?);
        let place = self.rows().into_iter().position(|row| row == current)?;
        Some(ROWS.offset(place))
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

    pub(crate) fn trail_view(&self, trail: Vec<usize>) -> Element<'_, Message> {
        responsive(move |room| self.crumbs(&trail, room.width))
            .height(size::BREADCRUMBS)
            .into()
    }

    fn crumbs(&self, trail: &[usize], room: f32) -> Element<'_, Message> {
        let parents = u16::try_from(trail.len().saturating_sub(1)).unwrap_or(u16::MAX);
        let share = room * (1.0 - CURRENT_CRUMB) / f32::from(parents.max(1));
        let mut crumbs = row![].spacing(gap::XXS).align_y(Vertical::Center);
        for (position, index) in trail.iter().enumerate() {
            let Some(heading) = self.headings.get(*index) else {
                continue;
            };
            if position > 0 {
                crumbs = crumbs.push(text("›").size(font_size::SMALL).style(style::muted));
            }
            let crumb = button(line(heading.title.as_str()).size(font_size::SMALL))
                .padding([0.0, gap::XS])
                .style(style::ghost)
                .on_press(Message::Select(*index));
            let is_current = position + 1 == trail.len();
            crumbs = crumbs.push(if is_current {
                container(crumb)
            } else {
                container(crumb).max_width(share)
            });
        }
        container(crumbs)
            .padding([0.0, gap::S])
            .center_y(Fill)
            .width(Fill)
            .into()
    }

    fn list<'a>(
        &'a self,
        rows: &[Row],
        current: Option<usize>,
        height: f32,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let all = Rows {
            count: rows.len(),
            ..ROWS
        };
        let visible = all.visible(self.top, height);
        let above = all.offset(visible.start);
        let below = all.below(&visible);
        let shown = rows[visible].iter().map(|row| match *row {
            Row::Heading(index) => heading_row(
                index,
                &self.headings[index],
                current == Some(index),
                localizer,
            ),
            Row::Figure(index, level) => figure_row(index, &self.figures[index], level, localizer),
        });
        scrollable(column![
            space().height(above),
            column(shown).spacing(gap::XXS),
            space().height(below)
        ])
        .id(LIST)
        .height(Fill)
        .on_scroll(|viewport| Message::Scrolled(viewport.absolute_offset().y))
        .into()
    }

    pub(crate) fn view<'a>(
        &'a self,
        localizer: &'a Localizer,
        current: Option<usize>,
        note: Option<String>,
    ) -> Element<'a, Message> {
        let is_empty = self.headings.is_empty() && self.figures.is_empty();
        let note =
            note.or_else(|| (is_empty && self.has_pages).then(|| localizer.text("outline-empty")));
        let body: Element<'_, Message> = if let Some(note) = note {
            tool_header::inset(text(note).size(font_size::SMALL).style(style::muted))
        } else if is_empty {
            skeleton(WAITING_ROWS).gap(gap::XXS).view()
        } else {
            let rows = self.rows();
            responsive(move |size| self.list(&rows, current, size.height, localizer)).into()
        };
        container(
            column![
                tool_header::inset(tool_header::view(
                    localizer,
                    "outline",
                    localizer.text("outline-title"),
                    Vec::new(),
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
}

fn comes_before(figure: Option<PagePoint>, heading: Option<PagePoint>) -> bool {
    match (figure, heading) {
        (Some(figure), Some(heading)) => {
            figure.page < heading.page || (figure.page == heading.page && figure.y < heading.y)
        }
        _ => false,
    }
}

pub(crate) fn figure_text(figure: &Figure, localizer: &Localizer) -> (Icon, String) {
    let (symbol, kind) = match figure.kind {
        LabelKind::Table => (Icon::Table, "outline-table"),
        LabelKind::Listing => (Icon::Code, "outline-listing"),
        LabelKind::Equation => (Icon::Sigma, "outline-equation"),
        LabelKind::Heading | LabelKind::Figure | LabelKind::Other => {
            (Icon::Image, "outline-figure")
        }
    };
    let title = if figure.caption.is_empty() {
        localizer.text(kind)
    } else {
        figure.caption.clone()
    };
    (symbol, title)
}

pub(crate) fn heading_text(heading: &Heading) -> String {
    match &heading.number {
        Some(number) => format!("{number} {}", heading.title),
        None => heading.title.clone(),
    }
}

fn figure_row<'a>(
    index: usize,
    figure: &'a Figure,
    level: usize,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let (symbol, title) = figure_text(figure, localizer);
    let depth = u16::try_from(level)
        .unwrap_or(MAX_INDENT_LEVEL)
        .min(MAX_INDENT_LEVEL);
    let content = row![
        icon(symbol).size(size::ICON_SMALL).style(style::muted),
        line(title).width(Fill),
        text(figure.page.clone().unwrap_or_default())
            .font(font::MONO)
            .size(font_size::SMALL)
            .style(style::muted)
    ]
    .spacing(gap::S)
    .align_y(Vertical::Center);
    let row = button(content)
        .padding(
            padding::left(gap::S + f32::from(depth) * gap::M)
                .right(gap::S)
                .top(gap::XS)
                .bottom(gap::XS),
        )
        .width(Fill)
        .height(size::ROW)
        .style(style::list_item(false))
        .on_press(Message::SelectFigure(index));
    with_menu(
        row.into(),
        ("figure", index),
        Message::SelectFigure(index),
        figure_text(figure, localizer).1,
        localizer,
    )
}

fn heading_row<'a>(
    index: usize,
    heading: &'a Heading,
    current: bool,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let title = heading_text(heading);
    let depth = u16::try_from(heading.level.saturating_sub(1))
        .unwrap_or(MAX_INDENT_LEVEL)
        .min(MAX_INDENT_LEVEL);
    let content = row![
        line(title).width(Fill),
        text(heading.page.clone().unwrap_or_default())
            .font(font::MONO)
            .size(font_size::SMALL)
            .style(style::muted)
    ]
    .spacing(gap::S)
    .align_y(Vertical::Center);
    let row = button(content)
        .padding(
            padding::left(gap::S + f32::from(depth) * gap::M)
                .right(gap::S)
                .top(gap::XS)
                .bottom(gap::XS),
        )
        .width(Fill)
        .height(size::ROW)
        .style(style::list_item(current))
        .on_press(Message::Select(index));
    with_menu(
        row.into(),
        ("heading", index),
        Message::Select(index),
        heading_text(heading),
        localizer,
    )
}

fn with_menu<'a>(
    row: Element<'a, Message>,
    name: (&'static str, usize),
    select: Message,
    words: String,
    localizer: &Localizer,
) -> Element<'a, Message> {
    right_click::row_menu(row, name, localizer, move |localizer| {
        vec![
            right_click::go(localizer, select.clone()),
            right_click::copy(localizer, Message::Copy(words.clone())),
        ]
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::testing::from_menu;
    use iced::{Event, Point, mouse};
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
        let mut ui = simulator(panel.trail_view(vec![0, 1, 3]));

        assert!(ui.find("›").is_ok());
        ui.click("Paper").unwrap();

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Message::Select(1)]);
    }

    fn figure(kind: LabelKind, caption: &str, page: usize) -> Figure {
        Figure {
            kind,
            caption: caption.to_owned(),
            source: Some(SourceRange::Main(0..1)),
            point: Some(PagePoint {
                page,
                x: 0.0,
                y: 0.0,
            }),
            page: Some((page + 1).to_string()),
        }
    }

    #[test]
    fn each_figure_shows_after_the_heading_of_its_page() {
        let at = |title: &str, page| Heading {
            point: Some(PagePoint {
                page,
                x: 0.0,
                y: 10.0,
            }),
            ..heading(title, None)
        };
        let mut panel = OutlinePanel::default();
        panel.set_headings(vec![at("One", 0), at("Two", 2)]);
        panel.figures = vec![
            figure(LabelKind::Table, "Prices", 1),
            figure(LabelKind::Figure, "", 3),
        ];

        let order: Vec<String> = panel
            .rows()
            .into_iter()
            .map(|row| match row {
                Row::Heading(index) => format!("h{index}"),
                Row::Figure(index, level) => format!("f{index}@{level}"),
            })
            .collect();
        assert_eq!(order, ["h0", "f0@1", "h1", "f1@1"]);

        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(&localizer, None, None));
        assert!(ui.find("Prices").is_ok());
        assert!(ui.find("Figure").is_ok());
        ui.click("Prices").unwrap();
        assert_eq!(
            ui.into_messages().collect::<Vec<_>>(),
            [Message::SelectFigure(0)]
        );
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

        assert_eq!(panel.trail(None, 3).last(), Some(&0));
        assert_eq!(panel.trail(None, 19).last(), Some(&0));
        assert_eq!(panel.trail(None, 20).last(), Some(&2));
    }

    #[test]
    fn text_before_the_first_heading_has_no_current_heading() {
        let mut panel = OutlinePanel::default();
        panel.set_headings(vec![heading("One", Some(SourceRange::Main(10..15)))]);

        assert_eq!(panel.trail(None, 4), [] as [usize; 0]);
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
    fn the_hide_button_closes_the_panel() {
        let panel = panel();
        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(&localizer, Some(0), None));

        ui.click(iced_test::selector::id(tool_header::hide_id("outline")))
            .unwrap();

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Message::Toggle]);
    }

    fn long_panel() -> OutlinePanel {
        let mut panel = OutlinePanel::default();
        panel.set_headings(
            (0..3000)
                .map(|number| heading(&format!("Part {number}"), None))
                .collect(),
        );
        panel
    }

    #[test]
    fn a_long_structure_builds_only_the_rows_that_show() {
        let mut panel = long_panel();
        let localizer = Localizer::english();
        let shows = |panel: &OutlinePanel| {
            let mut ui = simulator(panel.view(&localizer, None, None));
            ["Part 0", "Part 1000", "Part 2999"].map(|title| ui.find(title).is_ok())
        };

        assert_eq!(shows(&panel), [true, false, false]);
        panel.scrolled(1000.0 * ROWS.height);
        assert_eq!(shows(&panel), [false, true, false]);
        panel.scrolled(1_000_000.0);
        assert_eq!(shows(&panel), [false, false, true]);
    }

    #[test]
    fn the_wheel_moves_the_rows_of_a_long_structure() {
        let panel = long_panel();
        let localizer = Localizer::english();
        let mut ui = simulator(panel.view(&localizer, None, None));

        ui.point_at(Point::new(60.0, 300.0));
        ui.simulate([Event::Mouse(mouse::Event::WheelScrolled {
            delta: mouse::ScrollDelta::Pixels { x: 0.0, y: -270.0 },
        })]);

        assert_eq!(ui.into_messages().last(), Some(Message::Scrolled(270.0)));
    }

    #[test]
    fn a_panel_that_opens_again_starts_at_the_top() {
        let mut panel = long_panel();
        panel.scrolled(900.0);

        panel.toggle();
        panel.toggle();

        assert!(panel.top.abs() < f32::EPSILON);
    }

    #[test]
    fn view_tells_when_the_document_has_no_headings() {
        let panel = OutlinePanel {
            has_pages: true,
            ..OutlinePanel::default()
        };
        let localizer = Localizer::english();

        let mut ui = simulator(panel.view(&localizer, Some(0), None));

        assert!(
            ui.find("The document has no headings and no figures.")
                .is_ok()
        );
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
            "outline-errors",
            "outline-needs-engine",
            "outline-figure",
            "outline-table",
            "outline-listing",
            "outline-equation",
        ] {
            assert_ne!(localizer.text(id), id);
        }
    }
    #[test]
    fn a_panel_without_pages_does_not_say_that_the_document_has_no_headings() {
        let panel = OutlinePanel::default();
        let localizer = Localizer::english();

        let mut ui = simulator(panel.view(&localizer, None, None));

        assert!(
            ui.find("The document has no headings and no figures.")
                .is_err()
        );
        assert!(
            ui.find(iced_test::selector::id(presswork_ui::skeleton::ID))
                .is_ok()
        );
    }

    #[test]
    fn the_menu_of_a_heading_goes_to_it_and_copies_its_words() {
        let panel = panel();
        let localizer = Localizer::english();
        let ui = || simulator(panel.view(&localizer, Some(0), None));

        assert_eq!(
            from_menu(ui(), "Two", "Go to this place"),
            [Message::Select(2)]
        );
        assert_eq!(
            from_menu(ui(), "Two", "Copy the text"),
            [Message::Copy("Two".to_owned())]
        );
    }

    #[test]
    fn the_menu_of_a_figure_copies_its_caption() {
        let mut panel = panel();
        panel.figures = vec![figure(LabelKind::Figure, "A candle", 0)];
        let localizer = Localizer::english();

        assert_eq!(
            from_menu(
                simulator(panel.view(&localizer, Some(0), None)),
                "A candle",
                "Copy the text"
            ),
            [Message::Copy("A candle".to_owned())]
        );
    }
}
