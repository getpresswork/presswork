use presswork_project::{BaselineFrom, LengthUnit, TypesetSettings};
use typst::foundations::Content;
use typst::introspection::{Location, Tag};
use typst::layout::{Frame, FrameItem, GridElem, ParLine, ParLineEnd, PlaceElem, Point, Transform};
use typst::model::{FigureCaption, FigureElem, FootnoteEntry, ParElem, TableElem};
use typst::pdf::ArtifactElem;
use typst::syntax::Span;
use typst::text::TextItem;
use typst_layout::PagedDocument;

use crate::area::{Area, text_rect};
use crate::ide::Analysis;
use crate::margins::text_outside;
use crate::preflight::{Problem, ProblemKind};

const NEW_LINE: f64 = 0.5;
pub(crate) const HYPHENS: [char; 3] = ['\u{ad}', '-', '\u{2010}'];
const GRID_TOLERANCE: f64 = 0.1;
const TIE: f64 = 1e-6;
const SIZE_TOLERANCE: f64 = 0.05;
const MICROMETERS_PER_POINT: f64 = 25_400.0 / 72.0;
const MEASURED_LETTERS: usize = 16;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Line {
    pub(crate) page: usize,
    y: f64,
    size: f64,
    pub(crate) text: String,
    spacing: u32,
    pub(crate) letterspacing: f64,
    pub(crate) span: Span,
    area: Area,
    /// The place in the list of the lines of the page, and the end of the line.
    set: Option<(usize, ParLineEnd)>,
}

impl Line {
    fn ends_with_hyphen(&self) -> bool {
        matches!(self.set, Some((_, ParLineEnd::Hyphen))) || self.text.trim_end().ends_with(HYPHENS)
    }
}

pub(crate) struct Finding {
    pub(crate) page: usize,
    pub(crate) kind: ProblemKind,
    span: Span,
    pub(crate) area: Area,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    pub start: f64,
    pub step: f64,
    pub from: BaselineFrom,
}

impl Grid {
    /// The first grid line of a page with this top margin.
    #[must_use]
    pub fn first_line(&self, top_margin: f64) -> f64 {
        match self.from {
            BaselineFrom::Page => self.start,
            BaselineFrom::Margin => self.start + top_margin,
        }
    }

    #[must_use]
    pub fn offset(&self, y: f64, top_margin: f64) -> f64 {
        let start = self.first_line(top_margin);
        let steps = ((y - start) / self.step - 0.5).ceil();
        let offset = y - (start + steps * self.step);
        if (offset + self.step / 2.0).abs() < TIE {
            offset + self.step
        } else {
            offset
        }
    }
}

impl Analysis {
    #[must_use]
    pub fn baseline_grid(&self, settings: &TypesetSettings) -> Option<Grid> {
        let document = self.document()?;
        grid(document, &paragraphs(document), settings)
    }

    #[must_use]
    pub fn quality(&self, settings: &TypesetSettings) -> Vec<Problem> {
        let Some(document) = self.document() else {
            return Vec::new();
        };
        let paragraphs = paragraphs(document);
        let mut found = Vec::new();
        for lines in &paragraphs {
            found.extend(faults(lines, settings));
        }
        if let (Some(step), Some(grid)) = (
            settings.baseline_grid,
            grid(document, &paragraphs, settings),
        ) {
            check_grid(document, &paragraphs, grid, step.unit, &mut found);
        }
        if settings.margins {
            found.extend(text_outside(document).into_iter().map(|outside| Finding {
                page: outside.page,
                kind: ProblemKind::OutsideMargins {
                    distance: micrometers(outside.distance),
                },
                span: outside.span,
                area: outside.area,
            }));
        }
        found.sort_by_key(|finding| finding.page);
        found
            .into_iter()
            .map(|finding| Problem {
                page: Some(finding.page),
                page_name: Some(self.page_names().name(finding.page)),
                kind: finding.kind,
                source: self.source_range(finding.span),
                area: Some(finding.area),
            })
            .collect()
    }
}

pub(crate) fn faults(lines: &[Line], settings: &TypesetSettings) -> Vec<Finding> {
    let mut found = Vec::new();
    check(lines, settings, &mut found);
    found
}

fn check(lines: &[Line], settings: &TypesetSettings, found: &mut Vec<Finding>) {
    let hyphen_limit = usize::try_from(settings.stacked_hyphens).unwrap_or(usize::MAX);
    let short_limit = usize::try_from(settings.short_last_line).unwrap_or(usize::MAX);
    let mut add = |line: &Line, kind, area| {
        found.push(Finding {
            page: line.page,
            kind,
            span: line.span,
            area,
        });
    };
    if settings.orphans
        && let [first, second, ..] = lines
        && moved(first, second)
    {
        add(first, ProblemKind::Orphan, first.area);
    }
    let mut run: Option<(usize, usize)> = None;
    for (index, line) in lines.iter().enumerate() {
        if line.ends_with_hyphen() {
            let (start, count) = run.unwrap_or((index, 0));
            run = Some((start, count + 1));
            continue;
        }
        if let Some((start, count)) = run.take()
            && count > hyphen_limit
        {
            add(
                &lines[start],
                ProblemKind::StackedHyphens { lines: count },
                run_area(&lines[start..start + count]),
            );
        }
    }
    let Some((last, before)) = lines.split_last() else {
        return;
    };
    for line in before {
        if line.spacing > settings.loose_spacing {
            add(
                line,
                ProblemKind::LooseLine {
                    spacing: line.spacing,
                },
                line.area,
            );
        }
    }
    let Some(previous) = before.last() else {
        return;
    };
    if settings.widows && moved(previous, last) {
        add(last, ProblemKind::Widow, last.area);
    }
    let characters = last
        .text
        .chars()
        .filter(|character| !character.is_whitespace())
        .count();
    if characters < short_limit {
        add(last, ProblemKind::ShortLastLine { characters }, last.area);
    }
}

fn body_size(paragraphs: &[Vec<Line>]) -> Option<f64> {
    let mut sizes: Vec<(f64, usize)> = Vec::new();
    for line in paragraphs.iter().flatten() {
        match sizes
            .iter_mut()
            .find(|(size, _)| (size - line.size).abs() < SIZE_TOLERANCE)
        {
            Some((_, count)) => *count += 1,
            None => sizes.push((line.size, 1)),
        }
    }
    sizes
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(size, _)| size)
}

fn body_lines(paragraphs: &[Vec<Line>]) -> impl Iterator<Item = &Line> {
    let size = body_size(paragraphs);
    paragraphs
        .iter()
        .flatten()
        .filter(move |line| size.is_some_and(|size| (line.size - size).abs() < SIZE_TOLERANCE))
}

fn top_margin(document: &PagedDocument, page: usize) -> f64 {
    document
        .pages()
        .get(page)
        .map_or(0.0, |page| page.margin.top.to_pt())
}

fn grid(
    document: &PagedDocument,
    paragraphs: &[Vec<Line>],
    settings: &TypesetSettings,
) -> Option<Grid> {
    let step = settings.baseline_grid?.points();
    let start = if let Some(start) = settings.baseline_start {
        start.points()
    } else {
        let (page, y) = body_lines(paragraphs)
            .map(|line| (line.page, line.y))
            .min_by(|first, second| first.0.cmp(&second.0).then(first.1.total_cmp(&second.1)))?;
        match settings.baseline_from {
            BaselineFrom::Page => y,
            BaselineFrom::Margin => y - top_margin(document, page),
        }
    };
    Some(Grid {
        start,
        step,
        from: settings.baseline_from,
    })
}

fn check_grid(
    document: &PagedDocument,
    paragraphs: &[Vec<Line>],
    grid: Grid,
    unit: LengthUnit,
    found: &mut Vec<Finding>,
) {
    for line in body_lines(paragraphs) {
        let offset = grid.offset(line.y, top_margin(document, line.page));
        if offset.abs() > GRID_TOLERANCE {
            found.push(Finding {
                page: line.page,
                kind: ProblemKind::OffGrid {
                    offset: micrometers(offset),
                    unit,
                },
                span: line.span,
                area: line.area,
            });
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a distance on a page is far below the limit of i32"
)]
fn micrometers(points: f64) -> i32 {
    (points * MICROMETERS_PER_POINT).round() as i32
}

fn run_area(lines: &[Line]) -> Area {
    let mut area = lines[0].area;
    for pair in lines.windows(2) {
        if moved(&pair[0], &pair[1]) {
            break;
        }
        area = area.union(pair[1].area);
    }
    area
}

fn moved(before: &Line, after: &Line) -> bool {
    after.page != before.page || after.y < before.y
}

#[derive(Default)]
struct Paragraphs {
    lines: Vec<Vec<Line>>,
    open: Vec<Open>,
}

struct Page<'a> {
    number: usize,
    lines: &'a [(Point, ParLine)],
}

impl Page<'_> {
    /// The line that a piece of text belongs to. The parts of a formula can be
    /// above or below their line, so the text stays on the current line if it is
    /// near. If a line contains a table with its own lines, the high line that
    /// contains all of it is the correct one.
    fn line_at(&self, at: Point, near: f64, current: Option<usize>) -> Option<(usize, ParLineEnd)> {
        let (x, y) = (at.x.to_pt(), at.y.to_pt());
        self.lines
            .iter()
            .enumerate()
            .filter_map(|(index, (start, line))| {
                let (left, baseline) = (start.x.to_pt(), start.y.to_pt());
                let (above, below) = (line.ascent.to_pt(), line.descent.to_pt());
                let away = (baseline - above - y).max(y - baseline - below).max(0.0);
                let beside = x < left - near || x > left + line.width.to_pt() + near;
                let away = if current == Some(index) && away <= near {
                    -1.0
                } else {
                    away
                };
                (away <= near && !beside).then_some((away, above + below, index, line.end))
            })
            .min_by(|first, second| {
                let nearer = first.0.total_cmp(&second.0);
                nearer.then(second.1.total_cmp(&first.1))
            })
            .map(|(_, _, index, end)| (index, end))
    }
}

struct Open {
    location: Location,
    lines: Option<usize>,
    artifact: bool,
}

pub(crate) fn paragraphs(document: &PagedDocument) -> Vec<Vec<Line>> {
    let mut paragraphs = Paragraphs::default();
    for (page, content) in document.pages().iter().enumerate() {
        let on_page = Page {
            number: page,
            lines: content.frame.par_lines(),
        };
        paragraphs.frame(&content.frame, Point::zero(), &on_page);
    }
    paragraphs.lines
}

impl Paragraphs {
    fn frame(&mut self, frame: &Frame, offset: Point, page: &Page<'_>) {
        for (position, item) in frame.items() {
            let at = offset + *position;
            match item {
                FrameItem::Group(group) => {
                    let shift = Point::new(group.transform.tx, group.transform.ty);
                    self.frame(&group.frame, at + shift, page);
                }
                FrameItem::Tag(Tag::Start(content, _)) => self.start(content),
                FrameItem::Tag(Tag::End(location, ..)) => {
                    if self
                        .open
                        .last()
                        .is_some_and(|open| open.location == *location)
                    {
                        self.open.pop();
                    }
                }
                FrameItem::Text(text) => self.text(text, at, page),
                FrameItem::Shape(..) | FrameItem::Image(..) | FrameItem::Link(..) => {}
            }
        }
    }

    fn start(&mut self, content: &Content) {
        let Some(location) = content.location() else {
            return;
        };
        let artifact =
            content.is::<ArtifactElem>() || self.open.last().is_some_and(|outer| outer.artifact);
        let paragraph = content.is::<ParElem>();
        // The tags of a floating figure stay at its place in the text, but its caption
        // and its table can come between two lines of a paragraph.
        let stands_apart = content.is::<FootnoteEntry>()
            || content.is::<FigureElem>()
            || content.is::<FigureCaption>()
            || content.is::<TableElem>()
            || content.is::<GridElem>()
            || content.is::<PlaceElem>();
        if !artifact && !paragraph && !stands_apart {
            return;
        }
        let lines = (paragraph && !artifact).then(|| {
            self.lines.push(Vec::new());
            self.lines.len() - 1
        });
        self.open.push(Open {
            location,
            lines,
            artifact,
        });
    }

    fn text(&mut self, text: &TextItem, at: Point, page: &Page<'_>) {
        let Some(index) = self.open.last().and_then(|open| open.lines) else {
            return;
        };
        let lines = &mut self.lines[index];
        let y = at.y.to_pt();
        let area = Area::of(text_rect(text), Transform::translate(at.x, at.y));
        let last = lines.last().filter(|line| line.page == page.number);
        let size = last.map_or(0.0, |line| line.size).max(text.size.to_pt());
        let current = last.and_then(|line| line.set).map(|(index, _)| index);
        let set = page.line_at(at, NEW_LINE * size, current);
        let continues = last.is_some_and(|line| match (line.set, set) {
            (Some((this, _)), Some((other, _))) => this == other,
            (Some(_), None) => true,
            (None, _) => (line.y - y).abs() <= NEW_LINE * line.size,
        });
        let is_complete = lines
            .last()
            .and_then(|line| line.set)
            .is_some_and(|(_, end)| end == ParLineEnd::Par);
        if !continues && is_complete {
            return;
        }
        if !continues {
            lines.push(Line {
                page: page.number,
                y,
                size: text.size.to_pt(),
                text: String::new(),
                spacing: 100,
                letterspacing: letterspacing(text),
                span: text
                    .glyphs
                    .first()
                    .map_or_else(Span::detached, |glyph| glyph.span.0),
                area,
                set,
            });
        }
        if let Some(line) = lines.last_mut() {
            line.text.push_str(&text.text);
            line.spacing = line.spacing.max(spacing(text));
            line.area = line.area.union(area);
        }
    }
}

fn spacing(text: &TextItem) -> u32 {
    text.glyphs
        .iter()
        .filter(|glyph| {
            let range = usize::from(glyph.range.start)..usize::from(glyph.range.end);
            text.text.get(range) == Some(" ")
        })
        .filter_map(|glyph| {
            let natural = text.font.x_advance(glyph.id)?.get();
            (natural > 0.0).then(|| percent(glyph.x_advance.get() / natural))
        })
        .max()
        .unwrap_or(100)
}

/// The space that most of the first letters have in addition to their width, in
/// parts of the type size. Kerning changes only some of the letters.
fn letterspacing(text: &TextItem) -> f64 {
    let mut spaces: Vec<f64> = text
        .glyphs
        .iter()
        .filter(|glyph| text.text.get(glyph.range()) != Some(" "))
        .take(MEASURED_LETTERS)
        .filter_map(|glyph| Some(glyph.x_advance.get() - text.font.x_advance(glyph.id)?.get()))
        .collect();
    spaces.sort_by(f64::total_cmp);
    spaces.get(spaces.len() / 2).copied().unwrap_or(0.0)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a spacing ratio is a small positive number"
)]
fn percent(ratio: f64) -> u32 {
    (ratio * 100.0).round().clamp(0.0, f64::from(u32::MAX)) as u32
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use presswork_project::{Length, LengthUnit};
    use typst::foundations::Datetime;

    use super::*;
    use crate::fonts::Fonts;
    use crate::job::analyze;
    use crate::world::World;

    fn layout(text: &str) -> Vec<Vec<Line>> {
        let world = Mutex::new(World::new(
            Arc::new(Fonts::embedded()),
            Datetime::from_ymd(2026, 11, 20),
        ));
        let analysis = analyze(&world, text).analysis.unwrap();
        paragraphs(analysis.document().unwrap())
    }

    fn line(page: usize, y: f64, text: &str) -> Line {
        Line {
            page,
            y,
            size: 10.0,
            text: text.to_owned(),
            spacing: 100,
            letterspacing: 0.0,
            span: Span::detached(),
            area: Area {
                x: 0.0,
                y: y - 8.0,
                width: 100.0,
                height: 10.0,
            },
            set: None,
        }
    }

    fn kinds(lines: &[Line]) -> Vec<(usize, ProblemKind)> {
        kinds_with(lines, &TypesetSettings::default())
    }

    fn kinds_with(lines: &[Line], settings: &TypesetSettings) -> Vec<(usize, ProblemKind)> {
        let mut found = Vec::new();
        check(lines, settings, &mut found);
        found
            .into_iter()
            .map(|finding| (finding.page, finding.kind))
            .collect()
    }

    #[test]
    fn a_floating_figure_is_not_a_part_of_a_paragraph() {
        for words in 20..90 {
            let text = format!(
                "#set page(width: 220pt, height: 130pt, margin: 10pt)\n#lorem({words})\n\
                 #figure(placement: top, table[Cell], caption: [Words below])\n\n#lorem(12)"
            );
            for line in layout(&text).concat() {
                assert!(!line.text.contains("below"), "{words}: {}", line.text);
                assert!(!line.text.contains("Cell"), "{words}: {}", line.text);
            }
        }
    }

    #[test]
    fn the_limits_of_the_report_come_from_the_settings() {
        let short = [
            line(0, 20.0, "A paragraph that ends with"),
            line(0, 34.0, "it."),
        ];
        let mut wide = line(0, 20.0, "Wide spaces in this line");
        wide.spacing = 186;
        let loose = [wide, line(0, 34.0, "and the end of the paragraph.")];
        let hyphenated = |y| line(0, y, "hyphen\u{ad}");
        let hyphens = [
            line(0, 10.0, "Start"),
            hyphenated(24.0),
            hyphenated(38.0),
            hyphenated(52.0),
            line(0, 66.0, "and the end of the paragraph."),
        ];
        let settings = TypesetSettings {
            short_last_line: 3,
            loose_spacing: 200,
            stacked_hyphens: 2,
            ..TypesetSettings::default()
        };

        assert_eq!(kinds_with(&short, &settings), []);
        assert_eq!(kinds_with(&loose, &settings), []);
        assert_eq!(
            kinds_with(&hyphens, &settings),
            [(0, ProblemKind::StackedHyphens { lines: 3 })]
        );
    }

    #[test]
    fn widows_and_orphans_can_be_switched_off() {
        let orphan = [
            line(0, 500.0, "The first"),
            line(1, 20.0, "and the rest"),
            line(1, 34.0, "of it."),
        ];
        let widow = [
            line(0, 480.0, "The first line"),
            line(0, 494.0, "and a second line"),
            line(1, 20.0, "and the end."),
        ];
        let off = TypesetSettings {
            widows: false,
            orphans: false,
            ..TypesetSettings::default()
        };

        assert_eq!(kinds_with(&orphan, &off), []);
        assert_eq!(kinds_with(&widow, &off), []);
    }

    const NARROW: &str =
        "#set page(width: 120pt, height: auto, margin: 10pt)\n#set text(size: 10pt)\n";

    #[test]
    fn each_paragraph_gives_its_lines_in_order() {
        let paragraphs = layout(&format!(
            "{NARROW}= A heading\n\nThe first paragraph has enough words for two or three lines.\n\nShort one."
        ));

        assert_eq!(paragraphs.len(), 2);
        assert!(paragraphs[0].len() >= 2, "{paragraphs:?}");
        assert!(paragraphs[0].windows(2).all(|pair| pair[0].y < pair[1].y));
        assert_eq!(paragraphs[1].len(), 1);
        assert_eq!(paragraphs[1][0].text, "Short one.");
    }

    #[test]
    fn a_high_formula_does_not_split_its_line() {
        let paragraphs = layout(&format!(
            "{NARROW}The ratio is $1 / x^2$ here and\\ $H_2$ in $display(sum_(i = 1)^n a_i / b_i)$ too."
        ));

        let texts: Vec<usize> = paragraphs.iter().map(Vec::len).collect();
        assert_eq!(texts, [2], "{paragraphs:?}");
    }

    #[test]
    fn a_line_in_the_next_column_is_a_new_line() {
        let paragraphs = layout(
            "#set page(width: 200pt, height: 50pt, margin: 5pt, columns: 2)\n\
             #set text(size: 10pt, costs: (widow: 0%, orphan: 0%))\n\
             One two three four five six seven eight nine ten eleven twelve thirteen.",
        );

        assert_eq!(paragraphs.len(), 1);
        let lines = &paragraphs[0];
        assert!(lines.windows(2).any(|pair| pair[1].y < pair[0].y));
        assert!(lines.iter().all(|line| line.text.len() < 30), "{lines:?}");
    }

    #[test]
    fn a_hyphen_from_the_layout_ends_a_line() {
        let paragraphs = layout(&format!(
            "{NARROW}#set par(justify: true)\n#set text(lang: \"en\", hyphenate: true)\n\
             Internationalization characteristics misunderstanding responsibilities."
        ));

        assert!(
            paragraphs[0].iter().any(Line::ends_with_hyphen),
            "{paragraphs:?}"
        );
    }

    #[test]
    fn a_paragraph_can_continue_on_the_next_page() {
        let paragraphs = layout(
            "#set page(width: 120pt, height: 60pt, margin: 5pt)\n#set text(size: 10pt, costs: (widow: 0%, orphan: 0%))\n\
             #lorem(40)",
        );

        assert_eq!(paragraphs.len(), 1);
        let pages: Vec<usize> = paragraphs[0].iter().map(|line| line.page).collect();
        assert_eq!(pages.first(), Some(&0));
        assert!(pages.last() > Some(&0), "{pages:?}");
    }

    fn words(paragraph: &[Line]) -> String {
        paragraph
            .iter()
            .map(|line| line.text.trim())
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn headers_and_page_numbers_are_not_lines_of_a_paragraph() {
        let paragraphs = layout(
            "#set page(width: 120pt, height: 70pt, margin: 20pt, numbering: \"1\", header: [Head])\n\
             #set text(size: 10pt, costs: (widow: 0%, orphan: 0%))\n\
             One two three four five six seven eight nine ten eleven twelve thirteen.",
        );

        assert_eq!(paragraphs.len(), 1);
        assert!(paragraphs[0].last().unwrap().page > 0);
        assert_eq!(
            words(&paragraphs[0]),
            "One two three four five six seven eight nine ten eleven twelve thirteen."
        );
    }

    #[test]
    fn a_paragraph_in_a_footer_is_not_examined() {
        let paragraphs = layout(
            "#set page(width: 120pt, height: 90pt, margin: 30pt, footer: [One.\n\nTwo.])\nText.",
        );

        let texts: Vec<String> = paragraphs.iter().map(|lines| words(lines)).collect();
        assert_eq!(texts, ["Text."]);
    }

    #[test]
    fn notes_and_figures_between_two_pages_are_not_lines_of_the_paragraph() {
        let paragraphs = layout(
            "#set page(width: 150pt, height: 120pt, margin: 10pt)\n\
             #set text(size: 10pt, costs: (widow: 0%, orphan: 0%))\n\
             #figure(placement: top, caption: [Plate])[Press]\n\
             One#footnote[Note] two three four five six seven eight nine ten eleven twelve \
             thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty twenty-one.",
        );

        let text = paragraphs
            .iter()
            .map(|lines| words(lines))
            .find(|text| text.starts_with("One"))
            .unwrap();
        assert!(!text.contains("Note"), "{text}");
        assert!(!text.contains("Plate"), "{text}");
        assert!(text.ends_with("twenty-one."), "{text}");
    }

    #[test]
    fn a_hyphenated_line_ends_with_a_soft_hyphen() {
        let paragraphs = layout(&format!(
            "{NARROW}#set par(justify: true)\n#set text(lang: \"en\", hyphenate: true)\n\
             Extraordinarily comprehensive internationalization considerations."
        ));

        assert!(
            paragraphs[0]
                .iter()
                .any(|line| line.text.ends_with('\u{ad}')),
            "{paragraphs:?}"
        );
    }

    #[test]
    fn justified_lines_give_the_width_of_their_word_spaces() {
        let paragraphs = layout(&format!(
            "{NARROW}#set par(justify: true)\n#set text(hyphenate: false)\n\
             A typesetter considers incomprehensibilities thoroughly."
        ));

        let lines = &paragraphs[0];
        assert!(
            lines[..lines.len() - 1]
                .iter()
                .any(|line| line.spacing > 150),
            "{lines:?}"
        );
        assert_eq!(lines.last().map(|line| line.spacing), Some(100));
    }

    #[test]
    fn the_report_gives_the_page_and_the_source_of_each_problem() {
        let world = Mutex::new(World::new(
            Arc::new(Fonts::embedded()),
            Datetime::from_ymd(2026, 11, 20),
        ));
        let analysis = analyze(&world, "A line of text \\ it.").analysis.unwrap();

        let problems = analysis.quality(&TypesetSettings::default());

        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(problems[0].page, Some(0));
        assert_eq!(
            problems[0].kind,
            ProblemKind::ShortLastLine { characters: 3 }
        );
        assert!(matches!(
            problems[0].source,
            Some(crate::outline::SourceRange::Main(_))
        ));
    }

    const GRID: &str = "#set page(width: 200pt, height: auto, margin: 10pt)\n\
                        #set text(size: 10pt, top-edge: 10pt, bottom-edge: 0pt)\n\
                        #set par(leading: 2pt, spacing: 2pt)\n";

    fn grid_problems(text: &str, settings: &TypesetSettings) -> Vec<Problem> {
        let world = Mutex::new(World::new(
            Arc::new(Fonts::embedded()),
            Datetime::from_ymd(2026, 11, 21),
        ));
        analyze(&world, text)
            .analysis
            .unwrap()
            .quality(settings)
            .into_iter()
            .filter(|problem| matches!(problem.kind, ProblemKind::OffGrid { .. }))
            .collect()
    }

    fn twelve_points(start: Option<&str>) -> TypesetSettings {
        TypesetSettings {
            baseline_grid: Some(Length::parse("12pt").unwrap()),
            baseline_start: start.map(|start| Length::parse(start).unwrap()),
            ..TypesetSettings::default()
        }
    }

    #[test]
    fn body_lines_on_the_baseline_grid_have_no_problem() {
        let text = format!(
            "{GRID}The first paragraph has enough words to fill two lines here.\n\nThe second one."
        );

        assert_eq!(grid_problems(&text, &twelve_points(Some("20pt"))), []);
        assert_eq!(grid_problems(&text, &TypesetSettings::default()), []);
    }

    #[test]
    fn a_body_line_off_the_baseline_grid_is_a_problem() {
        let text = format!("{GRID}The first one.\n\nThe second one.\n\n#v(5pt)\nThe third one.");

        let found = grid_problems(&text, &twelve_points(Some("20pt")));

        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            matches!(found[0].kind, ProblemKind::OffGrid { offset, unit: LengthUnit::Pt } if offset != 0),
            "{found:?}"
        );
        assert!(found[0].area.is_some_and(|area| area.y > 40.0), "{found:?}");
    }

    #[test]
    fn without_a_start_the_first_body_line_sets_the_baseline_grid() {
        let text = format!("{GRID}#v(3pt)\nThe first one.\n\nThe second one.\n\nThe third one.");

        assert_eq!(grid_problems(&text, &twelve_points(None)), []);
        assert_eq!(grid_problems(&text, &twelve_points(Some("20pt"))).len(), 3);
    }

    #[test]
    fn lines_in_a_different_size_do_not_count_for_the_baseline_grid() {
        let text = format!(
            "{GRID}The first one.\n\nThe second one.\n\nThe third one.\n\n\
             #v(3pt)\n#text(size: 8pt)[A small note.]"
        );

        assert_eq!(grid_problems(&text, &twelve_points(Some("20pt"))), []);
    }

    #[test]
    fn a_running_head_does_not_set_the_baseline_grid() {
        let text = format!(
            "{GRID}#set page(height: 200pt, margin: (top: 40pt, rest: 10pt), header: [Running head])\n\
             The first one.\n\nThe second one."
        );

        assert_eq!(grid_problems(&text, &twelve_points(None)), []);
    }

    const TWO_MARGINS: &str = "#set page(width: 200pt, height: 100pt, margin: 10pt)\n\
                               #set text(size: 10pt, top-edge: 10pt, bottom-edge: 0pt)\n\
                               First page.\n#pagebreak()\n\
                               #set page(margin: (top: 15pt))\nSecond page.";

    #[test]
    fn a_grid_from_the_margin_starts_again_at_each_top_margin() {
        let from_margin = TypesetSettings {
            baseline_from: BaselineFrom::Margin,
            ..twelve_points(None)
        };

        assert_eq!(grid_problems(TWO_MARGINS, &from_margin), []);
        assert_eq!(grid_problems(TWO_MARGINS, &twelve_points(None)).len(), 1);
    }

    #[test]
    fn a_start_with_a_grid_from_the_margin_counts_from_the_margin() {
        let settings = |start| TypesetSettings {
            baseline_from: BaselineFrom::Margin,
            ..twelve_points(Some(start))
        };

        assert_eq!(grid_problems(TWO_MARGINS, &settings("10pt")), []);
        assert_eq!(grid_problems(TWO_MARGINS, &settings("20pt")).len(), 2);
    }

    fn outside(text: &str, settings: &TypesetSettings) -> Vec<(Option<usize>, i32)> {
        let world = Mutex::new(World::new(
            Arc::new(Fonts::embedded()),
            Datetime::from_ymd(2026, 12, 27),
        ));
        let text = format!("#set page(width: 200pt, height: 100pt, margin: 20pt)\n{text}");
        analyze(&world, &text)
            .analysis
            .unwrap()
            .quality(settings)
            .into_iter()
            .filter_map(|problem| match problem.kind {
                ProblemKind::OutsideMargins { distance } => Some((problem.page, distance)),
                _ => None,
            })
            .collect()
    }

    fn outside_text(text: &str) -> Vec<(Option<usize>, i32)> {
        outside(text, &TypesetSettings::default())
    }

    #[test]
    fn text_that_goes_into_a_margin_is_a_problem() {
        let right = outside_text("Text.\n#pagebreak()\n#box(width: 175pt)[#h(1fr)Wide]");
        let left = outside_text("#move(dx: -12pt)[Text]");
        let top = outside_text("#move(dy: -15pt)[Text]");
        let bottom = outside_text("#v(1fr)\n#move(dy: 15pt)[Text]");

        let near = |found: &[(Option<usize>, i32)], page, points: f64| {
            matches!(found, [(on, distance)]
                if *on == Some(page) && (distance - micrometers(points)).abs() < 200)
        };
        assert!(near(&right, 1, 15.0), "{right:?}");
        assert!(near(&left, 0, 12.0), "{left:?}");
        assert_eq!((top.len(), bottom.len()), (1, 1));
    }

    #[test]
    fn a_line_outside_the_margins_is_one_problem() {
        let line = "#move(dx: -12pt)[One #strong[two] three]";

        assert_eq!(outside_text(line).len(), 1);
        assert_eq!(outside_text(&format!("{line}\n\n{line}")).len(), 2);
    }

    #[test]
    fn a_long_word_outside_the_margins_is_a_problem() {
        let text = "#set text(hyphenate: false)\n#lorem(3) #(\"abcdefgh\" * 6) end.";

        assert_eq!(outside_text(text).len(), 1);
    }

    #[test]
    fn text_that_belongs_in_the_margins_is_not_a_problem() {
        let text = "#set page(header: [Chapter], footer: [Note], numbering: \"1\",\n\
                    background: place(top + left)[Draft], foreground: place(top + left)[Copy])\n\
                    Text. #place(dx: -18pt)[Side]";

        assert_eq!(outside_text(text), []);
    }

    #[test]
    fn punctuation_that_typst_hangs_into_the_margin_is_not_a_problem() {
        let text = "#set par(justify: true)\n“Go,” she said, “and take the long, slow, \
                    quiet road, the one-way, tree-lined, wind-swept, sun-lit road.”";

        assert_eq!(outside_text(text), []);
    }

    #[test]
    fn descenders_on_the_last_line_are_not_a_problem() {
        assert_eq!(outside_text("#v(1fr)\ngypsy, jumpy"), []);
        assert_eq!(outside_text("ÅÉ"), []);
    }

    #[test]
    fn math_on_the_first_line_of_a_page_is_not_a_problem() {
        assert_eq!(outside_text("$sqrt(n^2 + 55) hat(theta)_62$ is here."), []);
        assert_eq!(outside_text("The sum $sum_i^n p_i = x/y$ is here."), []);
        assert_eq!(outside_text("#rotate(90deg, reflow: true)[Rotated]"), []);
    }

    #[test]
    fn a_space_in_a_margin_is_not_a_problem() {
        assert_eq!(outside_text("#move(dx: -30pt)[~~]Text"), []);
    }

    #[test]
    fn a_project_can_switch_off_the_check_of_the_margins() {
        let off = TypesetSettings {
            margins: false,
            ..TypesetSettings::default()
        };

        assert_eq!(outside("#move(dx: -12pt)[Text]", &off), []);
    }

    #[test]
    fn the_offset_goes_to_the_nearest_grid_line() {
        let grid = Grid {
            start: 10.0,
            step: 12.0,
            from: BaselineFrom::Page,
        };

        assert!(grid.offset(22.0, 0.0).abs() < 1e-9);
        assert!((grid.offset(27.0, 0.0) - 5.0).abs() < 1e-9);
        assert!((grid.offset(33.0, 0.0) + 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_line_in_the_middle_between_two_grid_lines_is_below_the_upper_one() {
        let grid = Grid {
            start: 10.0,
            step: 12.0,
            from: BaselineFrom::Page,
        };

        assert!((grid.offset(28.0, 0.0) - 6.0).abs() < 1e-9);
        assert!((grid.offset(4.0, 0.0) - 6.0).abs() < 1e-9);
    }

    #[test]
    fn each_problem_has_the_area_of_its_line() {
        let world = Mutex::new(World::new(
            Arc::new(Fonts::embedded()),
            Datetime::from_ymd(2026, 11, 21),
        ));
        let analysis = analyze(&world, &format!("{NARROW}A line of text \\ it."))
            .analysis
            .unwrap();

        let problems = analysis.quality(&TypesetSettings::default());

        let area = problems[0].area.unwrap();
        assert!((area.x - 10.0).abs() < 0.5, "{area:?}");
        assert!(area.width > 5.0 && area.width < 20.0, "{area:?}");
        assert!(area.y > 15.0 && area.y < 30.0, "{area:?}");
        assert!(area.height > 9.0 && area.height < 15.0, "{area:?}");
    }

    #[test]
    fn stacked_hyphens_have_the_area_of_all_their_lines() {
        let hyphenated = |y| line(0, y, "hyphen\u{ad}");
        let lines = [
            line(0, 10.0, "Start"),
            hyphenated(24.0),
            hyphenated(38.0),
            hyphenated(52.0),
            hyphenated(66.0),
            line(0, 80.0, "and the end of the paragraph."),
        ];
        let mut found = Vec::new();

        check(&lines, &TypesetSettings::default(), &mut found);

        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].area,
            Area {
                x: 0.0,
                y: 16.0,
                width: 100.0,
                height: 52.0
            }
        );
    }

    #[test]
    fn a_first_line_alone_before_a_break_is_an_orphan() {
        let lines = [
            line(0, 500.0, "The first"),
            line(1, 20.0, "and the rest"),
            line(1, 34.0, "of it."),
        ];

        assert_eq!(kinds(&lines), [(0, ProblemKind::Orphan)]);
    }

    #[test]
    fn a_last_line_alone_after_a_break_is_a_widow() {
        let lines = [
            line(0, 480.0, "The first line"),
            line(0, 494.0, "and a second line"),
            line(1, 20.0, "and the end."),
        ];

        assert_eq!(kinds(&lines), [(1, ProblemKind::Widow)]);
    }

    #[test]
    fn a_new_column_is_a_break() {
        let lines = [
            line(0, 480.0, "The first line"),
            line(0, 494.0, "and a second line"),
            line(0, 20.0, "and the end."),
        ];

        assert_eq!(kinds(&lines), [(0, ProblemKind::Widow)]);
    }

    #[test]
    fn a_short_last_line_is_a_problem() {
        let lines = [
            line(0, 20.0, "A paragraph that ends with"),
            line(0, 34.0, "it."),
        ];

        assert_eq!(
            kinds(&lines),
            [(0, ProblemKind::ShortLastLine { characters: 3 })]
        );
        assert_eq!(kinds(&[line(0, 20.0, "Short.")]), []);
    }

    #[test]
    fn more_than_three_hyphens_in_sequence_are_a_problem() {
        let hyphenated = |y| line(0, y, "hyphen\u{ad}");
        let mut lines = vec![
            line(0, 10.0, "Start"),
            hyphenated(24.0),
            hyphenated(38.0),
            hyphenated(52.0),
            line(0, 66.0, "and the end of the paragraph."),
        ];
        assert_eq!(kinds(&lines), []);

        lines.insert(4, hyphenated(60.0));
        assert_eq!(
            kinds(&lines),
            [(0, ProblemKind::StackedHyphens { lines: 4 })]
        );
    }

    #[test]
    fn a_line_with_wide_word_spaces_is_loose() {
        let mut first = line(0, 20.0, "Wide spaces in this line");
        first.spacing = 186;
        let mut last = line(0, 34.0, "and the end of the paragraph.");
        last.spacing = 300;

        assert_eq!(
            kinds(&[first, last]),
            [(0, ProblemKind::LooseLine { spacing: 186 })]
        );
    }
}
