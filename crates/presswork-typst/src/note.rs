//! A text that a person reads in the window, and not on paper: one column without edges, in the
//! colors and the fonts of the interface.

use std::ops::Range;
use std::sync::Arc;

use typst::foundations::Repr as _;
use typst::layout::{Abs, Frame, FrameItem, Point, Transform};
use typst::model::Destination;
use typst::syntax::{LinkedNode, Side, SyntaxKind, parse};
use typst_layout::PagedDocument;

use crate::clock::today;
use crate::compile::{Severity, compile_note};
use crate::fonts::Fonts;
use crate::render::{PageImage, points, render_strip};
use crate::world::World;

/// The height of one picture in points. A very high picture does not fit into the memory of a
/// graphics card.
const STRIP: f32 = 1_000.0;
/// The most pixels of all pictures of a text. A longer text has fewer pixels for each point.
const MOST_PIXELS: f32 = 24_000_000.0;
const LEAST_WIDTH: f32 = 80.0;
/// The room for the letters that go below or above a line, as a part of the font size.
const MARGIN: f32 = 0.4;

/// The start of the address of a reference. A browser does not know it.
const REFERENCE: &str = "presswork-reference:";

type Rgb = [u8; 3];

/// The look of the text. A point is a pixel of the interface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteLook {
    pub width: f32,
    pub size: f32,
    /// The family of the headings. The text has the standard font of Typst.
    pub headings: &'static str,
    pub code: &'static str,
    pub ink: Rgb,
    pub ground: Rgb,
    /// The ground of code.
    pub area: Rgb,
    pub line: Rgb,
    pub link: Rgb,
    pub pixel_per_pt: f32,
}

/// A part of the text, such as `#12`, that shows as a link with other words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteReference {
    pub range: Range<usize>,
    pub words: String,
}

/// The pictures of a text, from its top to its end.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Note {
    pub strips: Vec<NoteStrip>,
    pub links: Vec<NoteLink>,
}

/// A place of a link. A link on two lines has two places.
#[derive(Debug, Clone, PartialEq)]
pub struct NoteLink {
    pub target: NoteTarget,
    /// The place in points, from the top left corner of the first picture.
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoteTarget {
    /// The index of the reference.
    Reference(usize),
    Web(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteStrip {
    pub image: PageImage,
    /// The size in points.
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteProblem {
    pub message: String,
    /// The line, counted from 1, and the place in the text.
    pub place: Option<(usize, Range<usize>)>,
}

/// Draws the text. It reads no files and no packages: the text comes from other persons, and it
/// must look the same for each of them.
///
/// A reference in code or in a comment stays as it is.
pub fn render_note(
    fonts: &Arc<Fonts>,
    text: &str,
    references: &[NoteReference],
    look: &NoteLook,
) -> Result<Note, NoteProblem> {
    let rules = rules(look);
    let written = Written::new(text, references);
    let mut world = World::new(Arc::clone(fonts), today()).with_packages(Vec::new());
    world.set_main_text(&format!("{rules}{}", written.text));
    let compiled = compile_note(&world);
    if let Some(document) = compiled.document {
        return Ok(strips(&document, look.pixel_per_pt));
    }
    let error = compiled
        .diagnostics
        .into_iter()
        .find(|found| found.severity == Severity::Error);
    let Some(error) = error else {
        return Ok(Note::default());
    };
    let place = error.main_range().map(|range| {
        let at = |offset: usize| {
            let place = written.place(offset.saturating_sub(rules.len()));
            place.min(text.len())
        };
        let (start, end) = (at(range.start), at(range.end));
        let line = text.as_bytes()[..start]
            .split(|byte| *byte == b'\n')
            .count();
        (line, start..end)
    });
    Err(NoteProblem {
        message: error.message,
        place,
    })
}

/// The text with a link of Typst in the place of each reference.
struct Written {
    text: String,
    /// The ends of each link: in this text, and in the text of the person.
    ends: Vec<(Range<usize>, Range<usize>)>,
}

impl Written {
    fn new(text: &str, references: &[NoteReference]) -> Self {
        let mut written = Self {
            text: String::with_capacity(text.len()),
            ends: Vec::new(),
        };
        let root = (!references.is_empty()).then(|| parse(text));
        let mut end = 0;
        for (index, NoteReference { range, words }) in references.iter().enumerate() {
            let shows = root.as_ref().is_some_and(|root| {
                let leaf = LinkedNode::new(root).leaf_at(range.start, Side::After);
                leaf.is_some_and(|leaf| leaf.kind() == SyntaxKind::Hash)
            });
            if range.start < end || !shows {
                continue;
            }
            written.text.push_str(&text[end..range.start]);
            let start = written.text.len();
            let (address, words) = (format!("{REFERENCE}{index}"), words.as_str().repr());
            // The semicolon ends the code, so the next character belongs to the text.
            let link = format!("#link(\"{address}\", {words});");
            written.text.push_str(&link);
            written
                .ends
                .push((start..written.text.len(), range.clone()));
            end = range.end;
        }
        written.text.push_str(&text[end..]);
        written
    }

    /// The place in the text of the person.
    fn place(&self, offset: usize) -> usize {
        let before = self.ends.iter().rfind(|(own, _)| own.start <= offset);
        match before {
            None => offset,
            Some((own, place)) if offset < own.end => place.start,
            Some((own, place)) => place.end + (offset - own.end),
        }
    }
}

/// The rules before the text. They end with a new line, so the text starts at the start of a
/// line.
fn rules(look: &NoteLook) -> String {
    let NoteLook {
        size,
        headings,
        code,
        ..
    } = look;
    let width = look.width.max(LEAST_WIDTH);
    let color = |[red, green, blue]: Rgb| format!("rgb({red}, {green}, {blue})");
    let (ink, ground, area) = (color(look.ink), color(look.ground), color(look.area));
    let (line, reference) = (color(look.line), color(look.link));
    format!(
        "#set page(width: {width}pt, height: auto, margin: (x: 0pt, y: {margin}pt), \
         fill: {ground}, numbering: none);\
         #set text(size: {size}pt, fill: {ink});\
         #set par(leading: 0.75em, spacing: 1.15em);\
         #set line(stroke: {line});#set table(stroke: 1pt + {line}, inset: 8pt);\
         #show table: pad.with(x: 0.5pt);\
         #show heading: set text(font: \"{headings}\", weight: 600);\
         #show heading: set block(above: 1.7em, below: 0.9em);\
         #show heading.where(level: 1): set text(size: {h1}pt);\
         #show heading.where(level: 2): set text(size: {h2}pt);\
         #show heading.where(level: 3): set text(size: {h3}pt);\
         #show link: set text(fill: {reference});\
         #show raw: set text(font: \"{code}\", size: {raw}pt);\
         #show raw.where(block: true): block.with(width: 100%, inset: 10pt, radius: 4pt, \
         fill: {area});\n",
        h1 = size * 1.125,
        h2 = size,
        h3 = size * 0.9,
        raw = size * 0.85,
        margin = size * MARGIN,
    )
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "the number of strips and the sizes are small and not negative"
)]
fn strips(document: &PagedDocument, pixel_per_pt: f32) -> Note {
    let pages = document.pages();
    let size = |index: usize| {
        let frame = &pages[index].frame;
        (points(frame.width()), points(frame.height()))
    };
    let area: f32 = (0..pages.len())
        .map(|index| size(index).0 * size(index).1)
        .sum();
    let most = (MOST_PIXELS / area.max(1.0)).sqrt();
    let scale = pixel_per_pt.min(most);
    let mut strips: Vec<NoteStrip> = Vec::new();
    let mut links = Vec::new();
    let mut above = 0.0;
    for (index, page) in pages.iter().enumerate() {
        let (_, height) = size(index);
        let mut found = Vec::new();
        collect_links(&page.frame, Transform::identity(), &mut found);
        links.extend(found.into_iter().map(|link| NoteLink {
            y: link.y + above,
            ..link
        }));
        let mut top = 0.0;
        for _ in 0..(height / STRIP).ceil() as usize {
            let part = STRIP.min(height - top);
            let place = (Abs::pt(f64::from(top)), Abs::pt(f64::from(part)));
            let image = render_strip(page, place, scale);
            // A strip has full pixels, so its size is not exactly the size of the part.
            let height = image.height as f32 / scale;
            strips.push(NoteStrip {
                width: image.width as f32 / scale,
                height,
                image,
            });
            above += height;
            top += STRIP;
        }
    }
    Note { strips, links }
}

fn collect_links(frame: &Frame, place: Transform, links: &mut Vec<NoteLink>) {
    for (at, item) in frame.items() {
        let here = place.pre_concat(Transform::translate(at.x, at.y));
        match item {
            FrameItem::Group(group) => {
                collect_links(&group.frame, here.pre_concat(group.transform), links);
            }
            FrameItem::Link(Destination::Url(url), size) => {
                let address = url.as_str();
                let target = match address.strip_prefix(REFERENCE) {
                    Some(index) => index.parse().ok().map(NoteTarget::Reference),
                    None => Some(NoteTarget::Web(address.to_owned())),
                };
                let start = Point::zero().transform(here);
                let end = size.to_point().transform(here);
                links.extend(target.map(|target| NoteLink {
                    target,
                    x: points(start.x.min(end.x)),
                    y: points(start.y.min(end.y)),
                    width: points((end.x - start.x).abs()),
                    height: points((end.y - start.y).abs()),
                }));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOK: NoteLook = NoteLook {
        width: 400.0,
        size: 16.0,
        headings: "Libertinus Serif",
        code: "DejaVu Sans Mono",
        ink: [220, 221, 222],
        ground: [30, 31, 34],
        area: [43, 45, 48],
        line: [67, 69, 74],
        link: [84, 138, 247],
        pixel_per_pt: 1.0,
    };

    fn note(text: &str) -> Result<Note, NoteProblem> {
        render_note(&Arc::new(Fonts::embedded()), text, &[], &LOOK)
    }

    /// The text with the references to the pages 12 and 7.
    fn with_references(text: &str) -> Result<Note, NoteProblem> {
        let references: Vec<NoteReference> = [("#12", "House \"rules\" #1"), ("#7", "Paper")]
            .into_iter()
            .filter_map(|(sign, words)| {
                let start = text.find(sign)?;
                Some(NoteReference {
                    range: start..start + sign.len(),
                    words: words.to_owned(),
                })
            })
            .collect();
        render_note(&Arc::new(Fonts::embedded()), text, &references, &LOOK)
    }

    fn targets(note: &Note) -> Vec<NoteTarget> {
        note.links.iter().map(|link| link.target.clone()).collect()
    }

    #[test]
    fn a_reference_in_the_text_is_a_link() {
        let note = with_references("See #12. Then #7;\n\nAnd https://typst.app too.").unwrap();

        let web = NoteTarget::Web("https://typst.app".to_owned());
        assert_eq!(
            targets(&note),
            [NoteTarget::Reference(0), NoteTarget::Reference(1), web]
        );
        let [first, second, third] = &note.links[..] else {
            panic!("{:?}", note.links);
        };
        assert!(first.x > 10.0 && first.width > 60.0 && first.height > 5.0);
        assert!(second.x > first.x + first.width, "{first:?} {second:?}");
        assert!(third.y > first.y + 16.0);
    }

    #[test]
    fn a_reference_in_code_is_not_a_link() {
        for text in ["`#12`", "```\n#12\n```", "// #12", "#let a = \"#12\""] {
            assert_eq!(targets(&with_references(text).unwrap()), [], "{text}");
        }
    }

    #[test]
    fn a_link_below_the_first_picture_has_its_place_in_the_text() {
        let text = format!("{}See #12.", "A line.\n\n".repeat(60));

        let note = with_references(&text).unwrap();

        let height: f32 = note.strips.iter().map(|strip| strip.height).sum();
        let link = &note.links[0];
        assert!(link.y > STRIP && link.y > height - 40.0 && link.y < height);
    }

    #[test]
    fn a_problem_after_a_reference_has_its_place_in_the_text() {
        let text = "As in #12.\nAsk #nobody first.";

        let problem = with_references(text).unwrap_err();

        let (line, range) = problem.place.unwrap();
        assert_eq!(line, 2);
        assert_eq!(&text[range], "nobody");
    }

    #[test]
    fn a_note_has_the_width_of_the_window_and_the_height_of_its_text() {
        let short = note("One line.").unwrap();
        let long = note("One line.\n\nTwo lines.").unwrap();

        assert_eq!(short.strips.len(), 1);
        assert_eq!(short.strips[0].image.width, 400);
        assert!(short.strips[0].height < 30.0);
        assert!(long.strips[0].height > short.strips[0].height + 16.0);
    }

    #[test]
    fn a_strip_has_the_proportions_of_its_picture() {
        let look = NoteLook {
            size: 15.7,
            pixel_per_pt: 2.0,
            ..LOOK
        };
        let note = render_note(&Arc::new(Fonts::embedded()), "One line.", &[], &look).unwrap();

        let strip = &note.strips[0];
        let pixels = [strip.image.width, strip.image.height].map(f64::from);
        assert!((f64::from(strip.width) * 2.0 - pixels[0]).abs() < 0.001);
        assert!((f64::from(strip.height) * 2.0 - pixels[1]).abs() < 0.001);
    }

    #[test]
    fn a_note_has_the_colors_of_the_window() {
        let image = &note("#text(size: 60pt)[I]").unwrap().strips[0].image;

        let (pixels, _) = image.rgba.as_chunks::<4>();
        assert_eq!(pixels.last().unwrap()[..3], LOOK.ground);
        // The renderer blends the letter with the ground, so the last digit can differ.
        let is_ink = |pixel: &[u8; 4]| {
            let pairs = pixel.iter().zip(LOOK.ink);
            pairs
                .map(|(shown, ink)| shown.abs_diff(ink))
                .all(|difference| difference <= 2)
        };
        assert!(pixels.iter().any(is_ink));
    }

    #[test]
    fn a_long_note_is_more_than_one_picture() {
        let text = "= Paper\n\nA line.\n\n".repeat(60);

        let strips = note(&text).unwrap().strips;

        assert!(strips.len() > 2);
        assert!(
            strips[..strips.len() - 1]
                .iter()
                .all(|strip| strip.height == STRIP)
        );
        assert!(strips.iter().all(|strip| strip.image.height <= 1_000));
    }

    #[test]
    fn a_very_long_note_has_fewer_pixels() {
        let text = "Line.\n\n".repeat(4_000);

        let strips = note(&text).unwrap().strips;

        let pixels: u64 = strips
            .iter()
            .map(|strip| u64::from(strip.image.width) * u64::from(strip.image.height))
            .sum();
        assert!(pixels < 25_000_000, "{pixels}");
    }

    #[test]
    fn a_problem_names_its_line_and_place_in_the_text() {
        let text = "= Paper\n\nAsk #nobody first.";

        let problem = note(text).unwrap_err();

        let (line, range) = problem.place.unwrap();
        assert_eq!(line, 3);
        assert_eq!(&text[range], "nobody");
    }

    #[test]
    fn a_note_reads_no_files() {
        assert!(note("#read(\"/etc/hostname\")").is_err());
        assert!(note("#import \"@preview/sketch:0.1.0\"").is_err());
    }

    #[test]
    fn an_empty_note_has_only_its_margins() {
        let height: f32 = note("")
            .unwrap()
            .strips
            .iter()
            .map(|strip| strip.height)
            .sum();

        assert!((height - 12.8).abs() < 1.0, "{height}");
    }
}
