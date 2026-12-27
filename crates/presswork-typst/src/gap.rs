use comemo::Track as _;
use typst::World as _;
use typst::diag::SourceResult;
use typst::engine::{Engine, Route, Sink, Traced};
use typst::foundations::{Content, NativeElement, StyleChain};
use typst::introspection::Introspector;
use typst::layout::{Abs, Point, RegionEnd, RegionEndCause};
use typst::math::EquationElem;
use typst::model::{FigureElem, HeadingElem, Outlinable, Refable, TableElem};
use typst::syntax::{LinkedNode, Span, SyntaxKind};
use typst::utils::Protected;
use typst_layout::PagedDocument;

use crate::area::Area;
use crate::ide::{Analysis, PagePoint};
use crate::outline::{SourceRange, source_range};
use crate::world::World;

const FIRST_WORDS: usize = 60;
/// The free space of a list does not contain the space below its markers.
const INDENT: f64 = 36.0;

/// Free space on a page, and why the next content is not there. The lengths are
/// in points.
#[derive(Debug, Clone, PartialEq)]
pub struct Gap {
    pub page: usize,
    pub area: Area,
    pub cause: GapCause,
    /// The content that has no place in the free space.
    pub next: GapContent,
    /// The height that this content needs, if the engine knows it.
    pub need: Option<f64>,
    /// The title of a heading that moved to the next page with the content.
    pub heading: Option<String>,
    pub source: Option<SourceRange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapCause {
    /// The next line does not fit.
    Line,
    /// The next line fits, but not the lines that must stay with it.
    Lines,
    /// The next block does not fit.
    Block,
    /// The next part of a block that started on this page does not fit.
    Rest,
    /// The footnote of the next content does not fit.
    Footnote,
    /// Floating figures must come before the next content.
    Floats,
    ColumnBreak,
    PageBreak,
    DocumentEnd,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GapContent {
    /// For example "Figure 3.29", or the caption of a figure without a number.
    Figure(String),
    Heading(String),
    Table,
    Equation,
    List,
    Code,
    Other,
}

impl Analysis {
    /// The free space at a point on a page, if the point is not on the content.
    #[must_use]
    pub fn gap_at(&self, point: PagePoint) -> Option<Gap> {
        let document = self.document()?;
        let page = document.pages().get(point.page)?;
        let ends = page.frame.region_ends();
        let near = |beside: f64| {
            ends.iter()
                .map(|(corner, end)| (area(*corner, end), end))
                .find(|(area, _)| contains(*area, beside, point))
        };
        let found = near(0.0).or_else(|| near(INDENT));
        found.map(|(area, end)| self.gap(document, point.page, area, end))
    }

    fn gap(&self, document: &PagedDocument, page: usize, area: Area, end: &RegionEnd) -> Gap {
        let world = self.world();
        let cause = match end.cause {
            RegionEndCause::Line => GapCause::Line,
            RegionEndCause::Lines => GapCause::Lines,
            RegionEndCause::Block => GapCause::Block,
            RegionEndCause::Rest => GapCause::Rest,
            RegionEndCause::Footnote => GapCause::Footnote,
            RegionEndCause::Floats => GapCause::Floats,
            RegionEndCause::Break => GapCause::ColumnBreak,
            RegionEndCause::End if page + 1 == document.pages().len() => GapCause::DocumentEnd,
            RegionEndCause::End => GapCause::PageBreak,
        };
        Gap {
            page,
            area,
            cause,
            next: content(world, document, &end.next),
            need: end.need.map(Abs::to_pt),
            heading: element::<HeadingElem>(document, &end.sticky).map(|heading| title(&heading)),
            source: end
                .next
                .iter()
                .chain(&end.sticky)
                .find_map(|span| source_range(world, *span)),
        }
    }
}

fn area(corner: Point, end: &RegionEnd) -> Area {
    Area {
        x: corner.x.to_pt(),
        y: corner.y.to_pt(),
        width: end.size.x.to_pt(),
        height: end.size.y.to_pt(),
    }
}

fn contains(area: Area, beside: f64, point: PagePoint) -> bool {
    (area.x - beside..=area.x + area.width + beside).contains(&point.x)
        && (area.y..=area.y + area.height).contains(&point.y)
}

fn content(world: &World, document: &PagedDocument, spans: &[Span]) -> GapContent {
    if let Some(figure) = element::<FigureElem>(document, spans) {
        return GapContent::Figure(name(world, document, &figure));
    }
    if let Some(heading) = element::<HeadingElem>(document, spans) {
        return GapContent::Heading(title(&heading));
    }
    if element::<TableElem>(document, spans).is_some() {
        return GapContent::Table;
    }
    if element::<EquationElem>(document, spans).is_some() {
        return GapContent::Equation;
    }
    spans
        .iter()
        .find_map(|span| written_as(world, *span))
        .unwrap_or(GapContent::Other)
}

/// Finds the element with one of the sources. An outer element is first.
fn element<T: NativeElement>(document: &PagedDocument, spans: &[Span]) -> Option<Content> {
    if spans.is_empty() {
        return None;
    }
    let elements = document.introspector().query(&T::ELEM.select());
    spans
        .iter()
        .find_map(|span| elements.iter().find(|element| element.span() == *span))
        .cloned()
}

fn written_as(world: &World, span: Span) -> Option<GapContent> {
    let source = world.source(span.id()?).ok()?;
    let node = LinkedNode::new(source.root()).find(span)?;
    match node.kind() {
        SyntaxKind::ListItem | SyntaxKind::EnumItem | SyntaxKind::TermItem => {
            Some(GapContent::List)
        }
        SyntaxKind::Raw => Some(GapContent::Code),
        SyntaxKind::Equation => Some(GapContent::Equation),
        _ => None,
    }
}

fn title(heading: &Content) -> String {
    let words = heading
        .to_packed::<HeadingElem>()
        .map(|heading| heading.body.plain_text());
    first_words(words.as_deref().unwrap_or_default())
}

fn first_words(text: &str) -> String {
    let text = text.trim();
    let mut words: String = text.chars().take(FIRST_WORDS).collect();
    if words.len() < text.len() {
        words.truncate(words.trim_end().len());
        words.push('…');
    }
    words
}

/// The number of a figure, for example "Figure 3.29", or else its caption.
fn name(world: &World, document: &PagedDocument, figure: &Content) -> String {
    if let Some(Ok(number)) = number(world, document, figure)
        && !number.trim().is_empty()
    {
        return number;
    }
    let caption = figure
        .to_packed::<FigureElem>()
        .and_then(|figure| figure.caption.get_cloned(StyleChain::default()))
        .map(|caption| caption.body.plain_text());
    first_words(caption.as_deref().unwrap_or_default())
}

fn number(
    world: &World,
    document: &PagedDocument,
    figure: &Content,
) -> Option<SourceResult<String>> {
    let refable = figure.with::<dyn Refable>()?;
    let numbering = refable.numbering()?;
    let world: &dyn typst::World = world;
    let traced = Traced::default();
    let mut sink = Sink::new();
    let introspector: &dyn Introspector = &**document.introspector();
    let library = world.library();
    let mut engine = Engine {
        library,
        world: world.track(),
        introspector: Protected::new(introspector.track()),
        traced: traced.track(),
        sink: sink.track_mut(),
        route: Route::default(),
    };
    let numbers = refable.counter().display_at(
        &mut engine,
        figure.location()?,
        StyleChain::new(&library.styles),
        numbering,
        figure.span(),
    );
    let outlinable = figure.with::<dyn Outlinable>()?;
    Some(numbers.map(|numbers| {
        outlinable
            .prefix(numbers)
            .plain_text()
            .replace("\u{a0}", " ")
            .into()
    }))
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use typst::foundations::Datetime;

    use super::*;
    use crate::fonts::Fonts;
    use crate::job::analyze;

    const PAGE: &str =
        "#set page(width: 200pt, height: 200pt, margin: 20pt)\n#set block(spacing: 10pt)\n";

    fn analysis(text: &str) -> Analysis {
        let today = Datetime::from_ymd(2026, 11, 20);
        let world = Mutex::new(World::new(Arc::new(Fonts::embedded()), today));
        analyze(&world, &format!("{PAGE}{text}")).analysis.unwrap()
    }

    fn at(analysis: &Analysis, page: usize, x: f64, y: f64) -> Option<Gap> {
        analysis.gap_at(PagePoint { page, x, y })
    }

    /// The space immediately above the bottom margin of the first page.
    fn gap(text: &str) -> Gap {
        at(&analysis(text), 0, 100.0, 175.0).unwrap()
    }

    fn source_of(text: &str, gap: &Gap) -> String {
        let Some(SourceRange::Main(range)) = gap.source.clone() else {
            panic!("{gap:?}");
        };
        format!("{PAGE}{text}")[range].to_owned()
    }

    #[test]
    fn a_figure_that_does_not_fit_gives_its_number_and_its_height() {
        let text = "#rect(height: 100pt)\n#figure(rect(height: 80pt), caption: [A frame])";

        let gap = gap(text);

        assert_eq!(gap.cause, GapCause::Block);
        assert_eq!(gap.next, GapContent::Figure("Figure 1".to_owned()));
        assert!((gap.area.height - 60.0).abs() < 0.01, "{gap:?}");
        assert!(gap.need.unwrap() > 90.0, "{gap:?}");
        assert_eq!(gap.heading, None);
        assert!(source_of(text, &gap).starts_with("figure("));
    }

    #[test]
    fn a_figure_without_a_number_gives_its_caption() {
        let text = "#rect(height: 100pt)\n#figure(rect(height: 80pt), caption: [A frame], numbering: none)";

        assert_eq!(gap(text).next, GapContent::Figure("A frame".to_owned()));
    }

    #[test]
    fn a_heading_that_moves_with_the_content_is_in_the_result() {
        let alone = gap("#rect(height: 90pt)\n#rect(height: 80pt)");
        let gap = gap("#rect(height: 90pt)\n= The results\n#rect(height: 80pt)");

        assert_eq!(gap.heading.as_deref(), Some("The results"));
        assert_eq!(gap.next, GapContent::Other);
        assert!(gap.need > alone.need, "{gap:?} {alone:?}");
        assert!((gap.area.height - 70.0).abs() < 0.01, "{gap:?}");
    }

    #[test]
    fn lines_that_must_stay_together_move_together() {
        let text = "#rect(height: 135pt)\nOne #linebreak() two #linebreak() three";

        let gap = gap(text);

        assert_eq!(gap.cause, GapCause::Lines);
        assert!(gap.need.unwrap() > gap.area.height, "{gap:?}");
        assert_eq!(source_of(text, &gap), "One");
    }

    #[test]
    fn a_list_continues_and_a_table_row_does_not_fit() {
        let row = "#rect(height: 100pt)\n#table(rows: 40pt, [A], [B])";
        let table = gap(row);
        assert_eq!(table.next, GapContent::Table);
        assert_eq!(table.cause, GapCause::Rest);
        assert!(table.need.is_none());

        let list = gap("#rect(height: 120pt)\n- One\n- #rect(height: 60pt)");
        assert_eq!(list.cause, GapCause::Block);
        assert_eq!(list.need, Some(60.0));
    }

    #[test]
    fn a_list_that_cannot_start_and_a_code_block_have_names() {
        let list = gap("#rect(height: 130pt)\n- #rect(height: 60pt)");
        assert_eq!(list.next, GapContent::List);
        assert!(list.need > Some(60.0), "{list:?}");

        let code = gap(
            "#show raw.where(block: true): set block(breakable: false)\n#rect(height: 130pt)\n```\n1\n2\n3\n```",
        );
        assert_eq!(code.next, GapContent::Code);

        let equation = gap("#rect(height: 140pt)\n$ 1 / (2 / (3 / 4)) $");
        assert_eq!(equation.next, GapContent::Equation);
    }

    #[test]
    fn the_space_beside_an_indented_list_belongs_to_its_free_space() {
        let analysis = analysis("#rect(height: 120pt)\n- One\n- #rect(height: 60pt)");

        let inside = at(&analysis, 0, 100.0, 175.0);
        assert!(inside.is_some());
        assert_eq!(at(&analysis, 0, 22.0, 175.0), inside);
    }

    #[test]
    fn a_footnote_without_space_keeps_the_line_away() {
        let gap = gap("#rect(height: 140pt)\nA line.#footnote[Its note.]");

        assert_eq!(gap.cause, GapCause::Footnote);
        assert_eq!(gap.need, None);
    }

    #[test]
    fn floating_figures_before_a_flush_come_first() {
        let gap = gap(
            "#rect(height: 100pt)\n#place(auto, float: true, rect(height: 100pt))\n#place.flush()\nText.",
        );

        assert_eq!(gap.cause, GapCause::Floats);
    }

    #[test]
    fn each_column_has_its_own_free_space() {
        let analysis = analysis(
            "#set page(columns: 2)\n#rect(height: 100pt)\n#colbreak()\n#rect(height: 90pt)\n#rect(height: 80pt)",
        );

        let first = at(&analysis, 0, 40.0, 175.0).unwrap();
        let second = at(&analysis, 0, 160.0, 175.0).unwrap();

        assert_eq!(first.cause, GapCause::ColumnBreak);
        assert_eq!(second.cause, GapCause::Block);
        assert!(first.area.x + first.area.width <= second.area.x);
    }

    #[test]
    fn the_end_of_a_page_run_and_of_the_document_have_a_reason() {
        let analysis = analysis("One.\n#pagebreak()\nTwo.");

        let first = at(&analysis, 0, 100.0, 120.0).unwrap();
        assert_eq!(first.cause, GapCause::PageBreak);
        assert!(first.area.height > 140.0, "{first:?}");
        let last = at(&analysis, 1, 100.0, 120.0).unwrap();
        assert_eq!(last.cause, GapCause::DocumentEnd);
    }

    #[test]
    fn a_blank_page_and_the_space_above_a_footnote_have_a_reason() {
        let analysis =
            analysis("One.#footnote[Its note.]\n#pagebreak()\n#pagebreak(to: \"odd\")\nTwo.");

        let above = at(&analysis, 0, 100.0, 120.0).unwrap();
        assert_eq!(above.cause, GapCause::PageBreak);
        assert!(above.area.y + above.area.height < 175.0, "{above:?}");
        let blank = at(&analysis, 1, 100.0, 120.0).unwrap();
        assert_eq!(blank.cause, GapCause::PageBreak);
    }

    #[test]
    fn the_margin_and_the_content_are_not_free_space() {
        let analysis = analysis("#rect(height: 100pt)\n#rect(height: 80pt)");

        assert_eq!(at(&analysis, 0, 100.0, 190.0), None);
        assert_eq!(at(&analysis, 0, 100.0, 60.0), None);
        assert_eq!(at(&analysis, 7, 100.0, 60.0), None);
    }

    #[test]
    fn a_long_title_ends_after_the_first_words() {
        let words = first_words(&"word ".repeat(30));

        assert!(words.ends_with("word…"), "{words}");
        assert_eq!(first_words(" Short "), "Short");
    }
}
