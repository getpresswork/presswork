use iced::Task;
use presswork_preview::PageNote;
use presswork_typst::{Area, Gap, GapCause, GapContent, PagePoint};

use super::{App, Message, Positions};
use crate::i18n::{FluentArgs, Localizer};

const MM_PER_PT: f64 = 25.4 / 72.0;
/// The free space starts at the baseline of the last line. The box starts below
/// the parts of letters that go under it. The length is in points.
const DROP: f64 = 6.0;

impl App {
    /// Shows why the free space at the point is there. A second click on the same
    /// free space closes the note.
    pub(super) fn explains_gap(&mut self, point: PagePoint) -> bool {
        let open = self.preview.note().map(|note| (note.page, note.area));
        self.preview.set_note(None);
        let found = self
            .pages_analysis
            .as_ref()
            .filter(|analysis| analysis.jump_from_click(point).is_none())
            .and_then(|analysis| analysis.gap_at(point));
        let Some(gap) = found else {
            return false;
        };
        let area = below_letters(gap.area);
        if open == Some((gap.page, area)) {
            return true;
        }
        self.preview.set_note(Some(PageNote {
            page: gap.page,
            area,
            text: explanation(&gap, &self.localizer),
            show: gap
                .source
                .is_some()
                .then(|| self.localizer.text("gap-show")),
        }));
        self.gap_source = gap.source;
        true
    }

    pub(super) fn show_gap_source(&mut self) -> Task<Message> {
        self.preview.set_note(None);
        let source = self.gap_source.take();
        self.show_source(source, Positions::Preview)
    }
}

fn below_letters(area: Area) -> Area {
    let drop = DROP.min(area.height / 2.0);
    Area {
        y: area.y + drop,
        height: area.height - drop,
        ..area
    }
}

fn explanation(gap: &Gap, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    args.set("next", name(&gap.next, localizer));
    args.set("left", millimeters(gap.area.height, f64::floor));
    if let Some(need) = gap.need {
        args.set("need", millimeters(need, f64::ceil));
    }
    if let Some(heading) = &gap.heading {
        args.set("heading", heading.as_str());
    }
    let id = match (gap.cause, gap.need, &gap.heading) {
        (GapCause::Line | GapCause::Lines, Some(_), Some(_)) => "gap-lines-with-heading",
        (GapCause::Line, Some(_), None) => "gap-line",
        (GapCause::Lines, Some(_), None) => "gap-lines",
        (GapCause::Block, Some(_), Some(_)) => "gap-block-with-heading",
        (GapCause::Block, Some(_), None) => "gap-block",
        (GapCause::Line | GapCause::Lines | GapCause::Block, None, _) => "gap-block-unknown",
        (GapCause::Rest, ..) => "gap-rest",
        (GapCause::Footnote, ..) => "gap-footnote",
        (GapCause::Floats, ..) => "gap-floats",
        (GapCause::ColumnBreak, ..) => "gap-column-break",
        (GapCause::PageBreak, ..) => "gap-page-break",
        (GapCause::DocumentEnd, ..) => "gap-document-end",
    };
    localizer.format(id, &args)
}

fn name(content: &GapContent, localizer: &Localizer) -> String {
    let (id, name) = match content {
        GapContent::Figure(name) if name.is_empty() => ("gap-figure-without-name", None),
        GapContent::Figure(name) => ("gap-figure", Some(name)),
        GapContent::Heading(name) => ("gap-heading", Some(name)),
        GapContent::Table => ("gap-table", None),
        GapContent::Equation => ("gap-equation", None),
        GapContent::List => ("gap-list", None),
        GapContent::Code => ("gap-code", None),
        GapContent::Other => ("gap-other", None),
    };
    let mut args = FluentArgs::new();
    if let Some(name) = name {
        args.set("name", name.as_str());
    }
    localizer.format(id, &args)
}

/// The free space is rounded down and the need is rounded up, so the numbers
/// never look as if the content fits.
fn millimeters(points: f64, round: fn(f64) -> f64) -> f64 {
    round(points * MM_PER_PT)
}

#[cfg(test)]
mod tests {
    use presswork_preview::Action;
    use presswork_typst::Area;

    use super::super::send;
    use super::*;

    const TEXT: &str = "#set page(width: 200pt, height: 200pt, margin: 20pt)\n#set block(spacing: 10pt)\n#rect(height: 100pt)\n#figure(rect(height: 80pt), caption: [A frame])";

    fn app() -> App {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        app.editor = presswork_editor::Editor::new(TEXT);
        app.compile_now();
        app
    }

    fn click(app: &mut App, y: f64) {
        let point = PagePoint {
            page: 0,
            x: 100.0,
            y,
        };
        send(app, Message::Preview(Action::Click(point)));
    }

    fn note(app: &App) -> Option<&str> {
        app.preview.note().map(|note| note.text.as_str())
    }

    fn gap(cause: GapCause, need: Option<f64>, heading: Option<&str>) -> String {
        let gap = Gap {
            page: 0,
            area: Area {
                height: 60.0,
                ..Area::default()
            },
            cause,
            next: GapContent::Table,
            need,
            heading: heading.map(str::to_owned),
            source: None,
        };
        explanation(&gap, &Localizer::english())
    }

    #[test]
    fn the_box_of_a_free_space_starts_below_the_letters_and_ends_at_the_same_place() {
        for (height, top) in [(60.0, 206.0), (8.0, 204.0)] {
            let shown = below_letters(Area {
                x: 40.0,
                y: 200.0,
                width: 300.0,
                height,
            });

            assert_eq!(shown.y, top);
            assert_eq!(shown.y + shown.height, 200.0 + height);
        }
    }

    #[test]
    fn a_click_on_free_space_gives_the_reason_and_a_second_click_closes_it() {
        let mut app = app();

        click(&mut app, 170.0);

        assert_eq!(
            note(&app),
            Some("Figure 1 needs 37 mm, and 21 mm are free.")
        );
        click(&mut app, 172.0);
        assert_eq!(note(&app), None);
    }

    #[test]
    fn the_button_of_the_note_selects_the_figure_in_the_source() {
        let mut app = app();
        click(&mut app, 170.0);

        send(&mut app, Message::Preview(Action::ShowGapSource));

        assert!(app.editor.selected_text().starts_with("figure("));
        assert_eq!(note(&app), None);
    }

    #[test]
    fn the_note_closes_with_its_button_with_other_clicks_and_with_new_pages() {
        let mut app = app();
        click(&mut app, 170.0);
        send(&mut app, Message::Preview(Action::CloseNote));
        assert_eq!(note(&app), None);

        click(&mut app, 170.0);
        click(&mut app, 5.0);
        assert_eq!(note(&app), None);

        click(&mut app, 170.0);
        send(
            &mut app,
            Message::Editor(presswork_editor::Action::Insert("Words. ".to_owned())),
        );
        app.compile_now();
        assert_eq!(note(&app), None);
    }

    #[test]
    fn each_cause_has_its_words() {
        for (cause, need, heading, words) in [
            (
                GapCause::Block,
                Some(100.0),
                None,
                "The next table needs 36 mm, and 21 mm are free.",
            ),
            (
                GapCause::Block,
                Some(100.0),
                Some("Results"),
                "The next table and the heading “Results” must be on the same page. They need 36 mm, and 21 mm are free.",
            ),
            (
                GapCause::Block,
                None,
                None,
                "The next table does not fit. 21 mm are free.",
            ),
            (
                GapCause::Line,
                Some(70.0),
                None,
                "The next line needs 25 mm, and 21 mm are free.",
            ),
            (
                GapCause::Lines,
                Some(70.0),
                None,
                "The next lines must stay together. They need 25 mm, and 21 mm are free.",
            ),
            (
                GapCause::Lines,
                Some(70.0),
                Some("Results"),
                "The heading “Results” must be on the same page as the text after it. They need 25 mm, and 21 mm are free.",
            ),
            (
                GapCause::ColumnBreak,
                None,
                None,
                "The source has a column break here.",
            ),
            (
                GapCause::DocumentEnd,
                None,
                None,
                "This is the end of the document.",
            ),
        ] {
            assert_eq!(gap(cause, need, heading), words);
        }
        for cause in [
            GapCause::Rest,
            GapCause::Footnote,
            GapCause::Floats,
            GapCause::PageBreak,
        ] {
            assert!(gap(cause, None, None).ends_with('.'));
        }
    }

    #[test]
    fn each_content_has_its_name() {
        let localizer = Localizer::english();
        for (content, words) in [
            (GapContent::Figure("Figure 3.29".to_owned()), "Figure 3.29"),
            (GapContent::Figure(String::new()), "The next figure"),
            (
                GapContent::Heading("Results".to_owned()),
                "The heading “Results”",
            ),
            (GapContent::Table, "The next table"),
            (GapContent::Equation, "The next equation"),
            (GapContent::List, "The next list"),
            (GapContent::Code, "The next code block"),
            (GapContent::Other, "The next block"),
        ] {
            assert_eq!(name(&content, &localizer), words);
        }
    }
}
