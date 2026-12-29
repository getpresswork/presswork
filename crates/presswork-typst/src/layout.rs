use std::collections::HashMap;
use std::mem;

use serde::Serialize;
use typst::foundations::{Content, Label, StyleChain};
use typst::introspection::{Introspector as _, Location, Tag};
use typst::layout::{
    Abs, FlowSpaceCause, Frame, FrameItem, Inherit, ParLine, ParLineEnd, PlaceElem, Point, Rect,
    Transform,
};
use typst::model::{FigureCaption, FigureElem, FootnoteEntry, HeadingElem, OutlineElem, ParElem};
use typst::pdf::{ArtifactElem, ArtifactKind};
use typst::syntax::{Source, Span};
use typst::text::{FontStyle, TextItem};
use typst::visualize::{Geometry, Paint, Shape};
use typst::{World as _, WorldExt as _};
use typst_layout::{Page, PagedDocument};

use crate::area::Area;
use crate::ide::Analysis;
use crate::outline::point_of;
use crate::page_lines::{NEW_LINE, PageLines};
use crate::page_names::PageNames;
use crate::world::World;

/// Where all content is on the pages, for a test of a layout. The lengths are in
/// points, from the top left corner of the page.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Layout {
    pub pages: Vec<LayoutPage>,
    pub labels: Vec<LayoutLabel>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LayoutPage {
    /// The place of the page in the document. The first page is 1.
    pub number: usize,
    /// The page number that a reader sees, for example "iv". A page without a printed
    /// number has its place in brackets, for example "[3]".
    pub label: String,
    pub width: f64,
    pub height: f64,
    pub margin: PageMargin,
    pub lines: Vec<LayoutLine>,
    pub spaces: Vec<LayoutSpace>,
    pub drawings: Vec<Drawing>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct PageMargin {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LayoutLine {
    pub part: Part,
    /// All lines of one paragraph have the same number.
    pub paragraph: Option<usize>,
    pub baseline: f64,
    pub ascent: f64,
    pub descent: f64,
    pub text: String,
    pub runs: Vec<Run>,
    pub setting: Option<LineSetting>,
    pub source: Option<Place>,
}

/// How the engine set a line of a paragraph.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct LineSetting {
    /// The place of the line in its paragraph. The first line is 0.
    pub index: usize,
    /// The number of lines in the paragraph.
    pub count: usize,
    /// The left end of the column.
    pub x: f64,
    pub width: f64,
    /// The width of the text with its natural spaces.
    pub natural: f64,
    /// How much a justified line changes its spaces, from -1 to 1.
    pub ratio: f64,
    /// The space that the line adds at each place, because the largest permitted
    /// spaces do not fill it.
    pub extra: f64,
    pub end: LineEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LineEnd {
    Paragraph,
    Break,
    Hyphen,
    Dash,
    Word,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    Text,
    Heading,
    Note,
    Caption,
    Contents,
    Header,
    Footer,
    /// Other content that is not a part of the text, for example a watermark.
    Artifact,
}

/// A piece of text with one font.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Run {
    pub text: String,
    pub x: f64,
    pub baseline: f64,
    pub width: f64,
    pub size: f64,
    pub font: String,
    pub weight: u16,
    pub style: &'static str,
    pub color: Option<String>,
}

/// A vertical space between two lines or blocks.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LayoutSpace {
    pub x: f64,
    pub y: f64,
    pub amount: f64,
    pub cause: SpaceCause,
    pub source: Option<Place>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SpaceCause {
    Leading,
    Paragraph,
    Above,
    Below,
    /// An element for vertical space.
    V,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Drawing {
    pub kind: DrawingKind,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DrawingKind {
    Image,
    Line,
    Rectangle,
    Curve,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LayoutLabel {
    pub name: String,
    /// The place of the page in the document. The first page is 1.
    pub page: usize,
    pub x: f64,
    pub y: f64,
    pub text: String,
}

/// A place in a source file. The first line and the first column are 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Place {
    /// The path in the project, or the name of the package and the path in it.
    pub file: String,
    pub line: usize,
    pub column: usize,
}

impl Analysis {
    /// Where all content is on the pages.
    #[must_use]
    pub fn layout(&self) -> Option<Layout> {
        let document = self.document()?;
        let mut walk = Walk {
            world: self.world(),
            paragraphs: HashMap::new(),
            open: Vec::new(),
            parked: HashMap::new(),
        };
        let pages = document
            .pages()
            .iter()
            .enumerate()
            .map(|(index, page)| walk.page(self.page_names(), index, page))
            .collect();
        Some(Layout {
            pages,
            labels: labels(document),
        })
    }
}

fn labels(document: &PagedDocument) -> Vec<LayoutLabel> {
    document
        .introspector()
        .query_labelled()
        .iter()
        .filter_map(|element| {
            let point = point_of(document, element)?;
            Some(LayoutLabel {
                name: element.label().map(Label::resolve)?.to_string(),
                page: point.page + 1,
                x: point.x,
                y: point.y,
                text: label_text(element),
            })
        })
        .collect()
}

/// The words of a figure are its caption.
fn label_text(element: &Content) -> String {
    let text = match element.to_packed::<FigureElem>() {
        Some(figure) => figure
            .caption
            .get_ref(StyleChain::default())
            .as_ref()
            .map_or_default(|caption| caption.body.plain_text()),
        None => element.plain_text(),
    };
    text.trim().to_owned()
}

pub(crate) fn place(world: &World, span: Span) -> Option<Place> {
    let id = span.id()?;
    let source = world.source(id).ok()?;
    Place::of(world, &source, world.range(span)?.start)
}

impl Place {
    pub(crate) fn of(world: &World, source: &Source, offset: usize) -> Option<Self> {
        let id = source.id();
        let file = world.path_in_project(id).map_or_else(
            || format!("{id:?}"),
            |path| path.to_string_lossy().replace('\\', "/"),
        );
        let lines = source.lines();
        Some(Self {
            file,
            line: lines.byte_to_line(offset)? + 1,
            column: lines.byte_to_column(offset)? + 1,
        })
    }
}

#[derive(Clone, Copy)]
enum Element {
    Paragraph,
    Part(Part),
    /// Content that starts its own paragraphs.
    Apart,
}

struct Walk<'a> {
    world: &'a World,
    paragraphs: HashMap<Location, usize>,
    open: Vec<(Location, Element)>,
    /// The open elements of each footnote that continues on the next page.
    parked: HashMap<Location, Vec<(Location, Element)>>,
}

struct Found<'a> {
    set: PageLines<'a>,
    /// The line in `lines` for each line of a paragraph.
    known: HashMap<usize, usize>,
    /// The line that the text before this one is in.
    current: Option<usize>,
    lines: Vec<LayoutLine>,
    drawings: Vec<Drawing>,
}

impl Walk<'_> {
    fn page(&mut self, names: &PageNames, index: usize, page: &Page) -> LayoutPage {
        let frame = &page.frame;
        let mut found = Found {
            set: PageLines(frame.par_lines()),
            known: HashMap::new(),
            current: None,
            lines: Vec::new(),
            drawings: Vec::new(),
        };
        self.frame(frame, Transform::identity(), &mut found);
        let margin = page.margin.map(Abs::to_pt);
        LayoutPage {
            number: index + 1,
            label: names.name(index),
            width: frame.width().to_pt(),
            height: frame.height().to_pt(),
            margin: PageMargin {
                left: margin.left,
                top: margin.top,
                right: margin.right,
                bottom: margin.bottom,
            },
            lines: found.lines,
            spaces: frame
                .flow_spaces()
                .iter()
                .map(|(corner, space)| LayoutSpace {
                    x: corner.x.to_pt(),
                    y: corner.y.to_pt(),
                    amount: space.amount.to_pt(),
                    cause: match space.cause {
                        FlowSpaceCause::Leading => SpaceCause::Leading,
                        FlowSpaceCause::Par => SpaceCause::Paragraph,
                        FlowSpaceCause::Above => SpaceCause::Above,
                        FlowSpaceCause::Below => SpaceCause::Below,
                        FlowSpaceCause::V => SpaceCause::V,
                    },
                    source: place(self.world, space.source),
                })
                .collect(),
            drawings: found.drawings,
        }
    }

    fn frame(&mut self, frame: &Frame, transform: Transform, found: &mut Found<'_>) {
        for (position, item) in frame.items() {
            let at = transform.pre_concat(Transform::translate(position.x, position.y));
            match item {
                FrameItem::Group(group) => {
                    // A footnote is apart from the text around it, and its next
                    // part can be on the next page.
                    let note = group
                        .parent
                        .filter(|parent| parent.inherit == Inherit::No)
                        .map(|parent| parent.location);
                    let around = note.map(|note| {
                        let open = self.parked.remove(&note).unwrap_or_default();
                        mem::replace(&mut self.open, open)
                    });
                    self.frame(&group.frame, at.pre_concat(group.transform), found);
                    if let (Some(note), Some(around)) = (note, around) {
                        let open = mem::replace(&mut self.open, around);
                        self.parked.insert(note, open);
                    }
                }
                FrameItem::Tag(Tag::Start(content, _)) => self.start(content),
                FrameItem::Tag(Tag::End(location, ..)) => {
                    if let Some(index) = self.open.iter().rposition(|(open, _)| open == location) {
                        self.open.remove(index);
                    }
                }
                FrameItem::Text(text) => self.text(text, at, found),
                FrameItem::Shape(shape, _) => found.drawings.push(drawing(shape, at)),
                FrameItem::Image(_, size, _) => found.drawings.push(area(
                    DrawingKind::Image,
                    Area::of(Rect::from_pos_size(Point::zero(), *size), at),
                )),
                FrameItem::Link(..) => {}
            }
        }
    }

    fn start(&mut self, content: &Content) {
        let Some(location) = content.location() else {
            return;
        };
        let element = if content.is::<ParElem>() {
            let next = self.paragraphs.len();
            self.paragraphs.entry(location).or_insert(next);
            Element::Paragraph
        } else if content.is::<HeadingElem>() {
            Element::Part(Part::Heading)
        } else if content.is::<FootnoteEntry>() {
            Element::Part(Part::Note)
        } else if content.is::<FigureCaption>() {
            Element::Part(Part::Caption)
        } else if content.is::<OutlineElem>() {
            Element::Part(Part::Contents)
        } else if let Some(artifact) = content.to_packed::<ArtifactElem>() {
            Element::Part(match artifact.kind.get(StyleChain::default()) {
                ArtifactKind::Header => Part::Header,
                ArtifactKind::Footer => Part::Footer,
                _ => Part::Artifact,
            })
        } else if content.is::<FigureElem>() || content.is::<PlaceElem>() {
            Element::Apart
        } else {
            return;
        };
        self.open.push((location, element));
    }

    fn part(&self) -> Part {
        let part = self
            .open
            .iter()
            .rev()
            .find_map(|(_, element)| match element {
                Element::Part(part) => Some(*part),
                Element::Paragraph | Element::Apart => None,
            });
        part.unwrap_or(Part::Text)
    }

    fn paragraph(&self) -> Option<usize> {
        match self.open.last()? {
            (location, Element::Paragraph) => self.paragraphs.get(location).copied(),
            _ => None,
        }
    }

    fn text(&self, text: &TextItem, at: Transform, found: &mut Found<'_>) {
        let origin = Point::zero().transform(at);
        let size = text.size.to_pt();
        let baseline = origin.y.to_pt();
        let part = self.part();
        let paragraph = self.paragraph();
        let current = found.current.and_then(|line| {
            let known = found.known.iter().find(|(_, known)| **known == line);
            known.map(|(set, _)| *set)
        });
        let set = found
            .set
            .line_at(origin, NEW_LINE * size, current)
            .filter(|_| at.is_only_translate());
        let same_place = |line: &LayoutLine| {
            line.part == part && (line.baseline - baseline).abs() <= NEW_LINE * size
        };
        let line = match set {
            Some(set) => found.known.get(&set).copied(),
            None => found.current.filter(|line| same_place(&found.lines[*line])),
        };
        let line = line.unwrap_or_else(|| {
            let facts = set.map(|set| &found.set.0[set]);
            found.lines.push(LayoutLine {
                part,
                paragraph,
                baseline: facts.map_or(baseline, |(start, _)| start.y.to_pt()),
                ascent: facts.map_or_else(
                    || text.font.metrics().ascender.at(text.size).to_pt(),
                    |(_, line)| line.ascent.to_pt(),
                ),
                descent: facts.map_or_else(
                    || -text.font.metrics().descender.at(text.size).to_pt(),
                    |(_, line)| line.descent.to_pt(),
                ),
                text: String::new(),
                runs: Vec::new(),
                setting: facts.map(|(start, line)| setting(*start, line)),
                source: None,
            });
            let line = found.lines.len() - 1;
            if let Some(set) = set {
                found.known.insert(set, line);
            }
            line
        });
        found.current = Some(line);
        let line = &mut found.lines[line];
        line.paragraph = line.paragraph.or(paragraph);
        // Words that Typst adds, such as "Figure 1", have no source.
        line.source = line.source.take().or_else(|| {
            let mut spans = text.glyphs.iter().map(|glyph| glyph.span.0);
            place(self.world, spans.find(|span| !span.is_detached())?)
        });
        line.text.push_str(&text.text);
        line.runs.push(run(text, origin));
    }
}

fn setting(start: Point, line: &ParLine) -> LineSetting {
    LineSetting {
        index: line.index,
        count: line.count,
        x: start.x.to_pt(),
        width: line.width.to_pt(),
        natural: line.natural.to_pt(),
        ratio: line.ratio,
        extra: line.extra.to_pt(),
        end: match line.end {
            ParLineEnd::Par => LineEnd::Paragraph,
            ParLineEnd::Break => LineEnd::Break,
            ParLineEnd::Hyphen => LineEnd::Hyphen,
            ParLineEnd::Dash => LineEnd::Dash,
            ParLineEnd::Word => LineEnd::Word,
        },
    }
}

fn run(text: &TextItem, origin: Point) -> Run {
    let info = text.font.info();
    Run {
        text: text.text.to_string(),
        x: origin.x.to_pt(),
        baseline: origin.y.to_pt(),
        width: text.width().to_pt(),
        size: text.size.to_pt(),
        font: info.family.clone(),
        weight: info.variant.weight.to_number(),
        style: match info.variant.style {
            FontStyle::Normal => "normal",
            FontStyle::Italic => "italic",
            FontStyle::Oblique => "oblique",
        },
        color: match &text.fill {
            Paint::Solid(color) => Some(color.to_hex().to_string()),
            Paint::Gradient(_) | Paint::Tiling(_) => None,
        },
    }
}

fn drawing(shape: &Shape, at: Transform) -> Drawing {
    let kind = match shape.geometry {
        Geometry::Line(_) => DrawingKind::Line,
        Geometry::Rect(_) => DrawingKind::Rectangle,
        Geometry::Curve(_) => DrawingKind::Curve,
    };
    area(kind, Area::of(shape.geometry.bbox(None), at))
}

fn area(kind: DrawingKind, area: Area) -> Drawing {
    Drawing {
        kind,
        x: area.x,
        y: area.y,
        width: area.width,
        height: area.height,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::fonts::Fonts;
    use crate::job::analyze;

    const PAGE: &str = "#set page(width: 200pt, height: 160pt, margin: 20pt)\n\
                        #set text(size: 10pt, hyphenate: false)\n";

    fn layout(text: &str) -> Layout {
        let text = format!("{PAGE}{text}");
        let world = World::new(std::sync::Arc::new(Fonts::embedded()), None);
        let output = analyze(&Mutex::new(world), &text);
        output.analysis.unwrap().layout().unwrap()
    }

    fn line<'a>(layout: &'a Layout, words: &str) -> &'a LayoutLine {
        let mut lines = layout.pages.iter().flat_map(|page| &page.lines);
        lines.find(|line| line.text.contains(words)).unwrap()
    }

    #[track_caller]
    fn assert_near(value: f64, expected: f64) {
        assert!((value - expected).abs() < 0.01, "{value} is not {expected}");
    }

    #[test]
    fn a_page_has_its_size_its_margins_and_its_number() {
        let layout = layout("#set page(numbering: \"i\")\nA\n#pagebreak()\nB");

        let page = &layout.pages[1];
        assert_eq!((page.number, page.label.as_str()), (2, "ii"));
        assert_near(page.width, 200.0);
        assert_near(page.height, 160.0);
        assert_near(page.margin.left, 20.0);
        assert_near(page.margin.bottom, 20.0);
    }

    #[test]
    fn the_lines_of_a_paragraph_have_their_place_and_their_setting() {
        let layout = layout(
            "#set par(justify: true, leading: 5pt)\n\
             The hand press needs two men and a boy, and the ink dries in one day.",
        );

        let lines = &layout.pages[0].lines;
        let settings: Vec<_> = lines.iter().map(|line| line.setting.unwrap()).collect();
        assert_eq!(
            settings.iter().map(|set| set.index).collect::<Vec<_>>(),
            [0, 1]
        );
        assert!(settings.iter().all(|set| set.count == 2));
        assert_eq!(
            [settings[0].end, settings[1].end],
            [LineEnd::Word, LineEnd::Paragraph]
        );
        assert_eq!(lines[0].paragraph, lines[1].paragraph);
        assert_near(settings[0].x, 20.0);
        assert_near(settings[0].width, 160.0);
        let right = lines[0].runs.last().map(|run| run.x + run.width).unwrap();
        assert_near(right, 180.0);
        let space = &layout.pages[0].spaces[0];
        assert_eq!(space.cause, SpaceCause::Leading);
        assert_near(space.amount, 5.0);
    }

    #[test]
    fn a_line_tells_its_part_of_the_page() {
        let layout = layout(
            "#set page(header: [Top words], footer: [Low words])\n\
             = A chapter\nThe text#footnote[A small note.]\n\
             #figure(rect(width: 20pt, height: 8pt), caption: [A plate])",
        );

        for (words, part) in [
            ("Top", Part::Header),
            ("Low", Part::Footer),
            ("chapter", Part::Heading),
            ("The text", Part::Text),
            ("small", Part::Note),
            ("plate", Part::Caption),
        ] {
            assert_eq!(line(&layout, words).part, part, "{words}");
        }
    }

    #[test]
    fn a_paragraph_goes_on_after_a_note_and_a_new_page() {
        let text = "One two three four#footnote[Small words.] five six seven eight nine ten \
                    eleven. "
            .repeat(6);
        let layout = layout(&text);

        let paragraphs: Vec<_> = layout
            .pages
            .iter()
            .flat_map(|page| &page.lines)
            .filter(|line| line.part == Part::Text)
            .map(|line| line.paragraph)
            .collect();
        assert!(layout.pages.len() > 1);
        assert!(paragraphs[0].is_some());
        assert!(paragraphs.iter().all(|number| *number == paragraphs[0]));
    }

    #[test]
    fn two_cells_that_touch_have_a_line_each() {
        let layout = layout("#table(columns: (50%, 50%), inset: 0pt)[Paper][Weight]");

        assert_near(line(&layout, "Paper").runs[0].x, 20.0);
        assert_near(line(&layout, "Weight").runs[0].x, 100.0);
    }

    #[test]
    fn a_run_has_its_font() {
        let layout = layout("Ink and #text(size: 7pt, fill: rgb(\"#aa0000\"))[*_paint_*]");

        let runs = &layout.pages[0].lines[0].runs;
        let last = runs.last().unwrap();
        assert_eq!((last.text.as_str(), last.style), ("paint", "italic"));
        assert_eq!(last.weight, 700);
        assert_near(last.size, 7.0);
        assert_eq!(last.color.as_deref(), Some("#aa0000"));
        assert!(last.x > runs[0].x);
    }

    #[test]
    fn a_label_and_a_drawing_have_their_place() {
        let layout = layout("#v(30pt)\n#rect(width: 40pt, height: 8pt)<box>");

        let label = &layout.labels[0];
        assert_eq!((label.name.as_str(), label.page), ("box", 1));
        let drawing = &layout.pages[0].drawings[0];
        assert_eq!(drawing.kind, DrawingKind::Rectangle);
        assert_near(drawing.width, 40.0);
        assert_near(drawing.y, label.y);
    }

    #[test]
    fn a_line_and_a_space_name_their_source() {
        let layout = layout("One\n#v(9pt)\nTwo");

        let source = line(&layout, "Two").source.clone().unwrap();
        assert_eq!(
            (source.file.as_str(), source.line, source.column),
            ("main.typ", 5, 1)
        );
        let space = layout.pages[0]
            .spaces
            .iter()
            .find(|space| space.cause == SpaceCause::V);
        assert_eq!(space.unwrap().source.as_ref().unwrap().line, 4);
    }

    #[test]
    fn a_caption_names_its_own_words_and_not_the_words_of_typst() {
        let layout = layout("#figure(rect(), caption: [Ink]) <ink>");

        let caption = line(&layout, "Ink");
        assert_eq!(
            caption.source.as_ref().map(|source| source.column),
            Some(27)
        );
        assert_eq!(layout.labels[0].text, "Ink");
    }

    #[test]
    fn the_text_in_a_turned_box_is_a_line() {
        let layout = layout("#rotate(90deg)[Turned words]");
        assert_eq!(layout.pages[0].lines[0].text, "Turned words");
    }
}
