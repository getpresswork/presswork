//! The place in the source of a comment on a page, and the place on the pages of commented text.
//!
//! A page also has words that no single place of the source makes: page headers, the words that
//! a template writes at each figure, and values. A comment on such words goes to the nearest
//! place on the page that only one place of the source makes.

use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

use typst::World as _;
use typst::layout::{Frame, FrameItem, Point, Rect, Size, Transform};
use typst::syntax::{LinkedNode, Side, Source, Span, SyntaxKind};
use typst_layout::PagedDocument;

use crate::area::{Area, glyph_rect};
use crate::ide::{Analysis, PagePoint, element_page, is_text, project_path};
use crate::world::file_id;

/// The number of pages around a page without usable text that a search looks at.
const PAGES_AROUND: usize = 4;
/// The number of texts and pictures after the start of a commented text that a search looks at.
const THINGS_AFTER: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remark {
    /// The file of the source, or `None` for the main file.
    pub file: Option<PathBuf>,
    /// An empty range is a place in a text.
    pub range: Range<usize>,
    pub quote: Quote,
}

/// The words that show a person what the comment is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Quote {
    Source,
    /// Words of the page that are not at the place in the source.
    Page(String),
    /// A picture, with its description.
    Picture(Option<String>),
}

/// The span of a text with the place of a letter in it, or the span of a picture.
type Key = (Span, Option<u16>);

struct Piece {
    key: Key,
    distance: f64,
    words: Quote,
}

impl Analysis {
    /// Finds the place in the source for a comment at a point of a page.
    #[must_use]
    pub fn remark_at(&self, point: PagePoint) -> Option<Remark> {
        let document = self.document()?;
        let clicked = pieces(document, point.page, |area| {
            distance(area, (point.x, point.y))
        });
        let quote = clicked
            .first()
            .filter(|piece| piece.distance == 0.0)
            .map(|piece| piece.words.clone());
        if let Some(remark) = self.first_usable(document, point.page, &clicked) {
            let direct = quote.is_none() || remark.1;
            return Some(match quote {
                Some(quote) if !direct => Remark { quote, ..remark.0 },
                _ => remark.0,
            });
        }
        let quote = quote.unwrap_or(Quote::Source);
        (1..=PAGES_AROUND)
            .flat_map(|step| [point.page.checked_add(step), point.page.checked_sub(step)])
            .flatten()
            .find_map(|page| {
                let later = page > point.page;
                let near = pieces(document, page, |area| if later { area.y } else { -area.y });
                self.first_usable(document, page, &near)
            })
            .map(|(remark, _)| Remark {
                quote: quote.clone(),
                ..remark
            })
    }

    /// Returns the nearest piece that only one place of the source makes, and if it is the
    /// first piece.
    fn first_usable(
        &self,
        document: &PagedDocument,
        page: usize,
        pieces: &[Piece],
    ) -> Option<(Remark, bool)> {
        let counts = count(document, pieces);
        pieces.iter().enumerate().find_map(|(index, piece)| {
            let (span, at) = piece.key;
            let id = span.id()?;
            let file = if id == self.world().main() {
                None
            } else {
                Some(project_path(id)?)
            };
            let source = self.world().source(id).ok()?;
            let node = source.find(span)?;
            if at.is_some() != is_text(&node) {
                return None;
            }
            let alone = counts.get(&piece.key) == Some(&1);
            if !alone && element_page(document, &node) != Some(page) {
                return None;
            }
            let (range, quote) = match at {
                Some(at) => {
                    let place = (node.offset() + usize::from(at)).min(node.range().end);
                    (place..place, Quote::Source)
                }
                None => (node.range(), piece.words.clone()),
            };
            Some((Remark { file, range, quote }, index == 0))
        })
    }

    /// Finds the first point on the pages of each text in the source. Code has no point, and
    /// then the next text or picture gives it.
    #[must_use]
    pub fn points_of(&self, places: &[(Option<&Path>, Range<usize>)]) -> Vec<Option<PagePoint>> {
        let Some(document) = self.document() else {
            return vec![None; places.len()];
        };
        let sources: Vec<Option<Source>> = places
            .iter()
            .map(|(file, _)| {
                let id = match file {
                    None => self.world().main(),
                    Some(path) => file_id(path)?,
                };
                self.world().source(id).ok()
            })
            .collect();
        let things: Vec<Vec<Thing<'_>>> = places
            .iter()
            .zip(&sources)
            .map(|((_, range), source)| {
                source
                    .as_ref()
                    .map_or_default(|source| things_from(source, range.start))
            })
            .collect();
        let mut wanted: HashMap<Span, Vec<Found>> = things
            .iter()
            .flatten()
            .map(|thing| (thing.node.span(), Vec::new()))
            .collect();
        for (page, content) in document.pages().iter().enumerate() {
            find(&content.frame, Transform::identity(), page, &mut wanted);
        }
        things
            .iter()
            .map(|things| {
                things.iter().find_map(|thing| {
                    let found = wanted.get(&thing.node.span())?;
                    thing.point(document, found)
                })
            })
            .collect()
    }
}

/// A text or a picture in the source.
struct Thing<'a> {
    node: LinkedNode<'a>,
    within: Option<u16>,
}

impl Thing<'_> {
    fn point(&self, document: &PagedDocument, found: &[Found]) -> Option<PagePoint> {
        let nearest = found
            .iter()
            .filter(|found| found.at <= self.within)
            .map(|found| found.at)
            .max()?;
        let at_place = || found.iter().filter(|found| found.at == nearest);
        let first = at_place().next()?;
        let own = at_place()
            .any(|found| found.point.page != first.point.page)
            .then(|| element_page(document, &self.node))
            .flatten();
        at_place()
            .find(|found| Some(found.point.page) == own)
            .or(Some(first))
            .map(|found| found.point)
    }
}

struct Found {
    at: Option<u16>,
    point: PagePoint,
}

fn things_from(source: &Source, offset: usize) -> Vec<Thing<'_>> {
    let first = LinkedNode::new(source.root()).leaf_at(offset, Side::After);
    std::iter::successors(first, LinkedNode::next_leaf)
        .filter_map(|leaf| {
            if is_text(&leaf) {
                let within = offset.saturating_sub(leaf.offset());
                let within = Some(u16::try_from(within).unwrap_or(u16::MAX));
                return Some(Thing { node: leaf, within });
            }
            let start = leaf.offset();
            std::iter::successors(Some(leaf), |node| node.parent().cloned())
                .take_while(|node| node.offset() == start)
                .find(|node| node.kind() == SyntaxKind::FuncCall)
                .map(|node| Thing { node, within: None })
        })
        .take(THINGS_AFTER)
        .collect()
}

fn find(frame: &Frame, transform: Transform, page: usize, wanted: &mut HashMap<Span, Vec<Found>>) {
    for (position, item) in frame.items() {
        let at = transform.pre_concat(Transform::translate(position.x, position.y));
        match item {
            FrameItem::Group(group) => {
                find(&group.frame, at.pre_concat(group.transform), page, wanted);
            }
            FrameItem::Text(text) => {
                for (index, glyph) in text.glyphs.iter().enumerate() {
                    let (span, within) = glyph.span;
                    if let Some(found) = wanted.get_mut(&span) {
                        let area = Area::of(glyph_rect(text, index), at);
                        found.push(Found {
                            at: Some(within),
                            point: PagePoint {
                                page,
                                x: area.x,
                                y: area.y + area.height / 2.0,
                            },
                        });
                    }
                }
            }
            FrameItem::Image(_, size, span) => {
                if let Some(found) = wanted.get_mut(span) {
                    let area = Area::of(rect(*size), at);
                    found.push(Found {
                        at: None,
                        point: PagePoint {
                            page,
                            x: area.x,
                            y: area.y,
                        },
                    });
                }
            }
            _ => {}
        }
    }
}

/// Collects the texts and the pictures of a page, the nearest one first.
fn pieces(document: &PagedDocument, page: usize, distance: impl Fn(Area) -> f64) -> Vec<Piece> {
    let mut pieces = Vec::new();
    if let Some(page) = document.pages().get(page) {
        collect(&page.frame, Transform::identity(), &distance, &mut pieces);
    }
    // The last thing is on top.
    pieces.reverse();
    pieces.sort_by(|piece, other| piece.distance.total_cmp(&other.distance));
    pieces
}

fn collect(
    frame: &Frame,
    transform: Transform,
    distance: &impl Fn(Area) -> f64,
    pieces: &mut Vec<Piece>,
) {
    for (position, item) in frame.items() {
        let at = transform.pre_concat(Transform::translate(position.x, position.y));
        match item {
            FrameItem::Group(group) => {
                collect(
                    &group.frame,
                    at.pre_concat(group.transform),
                    distance,
                    pieces,
                );
            }
            FrameItem::Text(text) => {
                // The words of a template and the text of the book can be in one line.
                let mut nearest: HashMap<Span, (f64, u16)> = HashMap::new();
                for (index, glyph) in text.glyphs.iter().enumerate() {
                    let (span, within) = glyph.span;
                    let distance = distance(Area::of(glyph_rect(text, index), at));
                    let best = nearest.entry(span).or_insert((distance, within));
                    if distance < best.0 {
                        *best = (distance, within);
                    }
                }
                pieces.extend(nearest.into_iter().map(|(span, (distance, within))| Piece {
                    key: (span, Some(within)),
                    distance,
                    words: Quote::Page(text.text.trim().to_owned()),
                }));
            }
            FrameItem::Image(image, size, span) => pieces.push(Piece {
                key: (*span, None),
                distance: distance(Area::of(rect(*size), at)),
                words: Quote::Picture(image.alt().map(str::to_owned)),
            }),
            _ => {}
        }
    }
}

/// Counts in how many texts or pictures of the pages each piece is.
fn count(document: &PagedDocument, pieces: &[Piece]) -> HashMap<Key, usize> {
    let mut counts: HashMap<Key, usize> = pieces.iter().map(|piece| (piece.key, 0)).collect();
    for page in document.pages() {
        count_in(&page.frame, &mut counts);
    }
    counts
}

fn count_in(frame: &Frame, counts: &mut HashMap<Key, usize>) {
    for (_, item) in frame.items() {
        match item {
            FrameItem::Group(group) => count_in(&group.frame, counts),
            FrameItem::Text(text) => {
                let mut before = None;
                for glyph in &text.glyphs {
                    let key = (glyph.span.0, Some(glyph.span.1));
                    // Two glyphs can make one letter.
                    if before != Some(key)
                        && let Some(count) = counts.get_mut(&key)
                    {
                        *count += 1;
                    }
                    before = Some(key);
                }
            }
            FrameItem::Image(_, _, span) => {
                if let Some(count) = counts.get_mut(&(*span, None)) {
                    *count += 1;
                }
            }
            _ => {}
        }
    }
}

fn rect(size: Size) -> Rect {
    Rect::new(Point::zero(), size.to_point())
}

fn distance(area: Area, (x, y): (f64, f64)) -> f64 {
    let beside = (area.x - x).max(x - area.x - area.width).max(0.0);
    let above = (area.y - y).max(y - area.y - area.height).max(0.0);
    beside.hypot(above)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::{Arc, Mutex};

    use typst::foundations::Datetime;

    use super::*;
    use crate::fonts::Fonts;
    use crate::job::analyze;
    use crate::world::World;

    const DESIGN: &str = r#"#let book(title, body) = {
  set page(width: 300pt, height: 200pt, margin: 30pt, header: [A short book])
  page(title)
  set figure(supplement: [Plate])
  body
}
#let plate(words, path: "wax.svg") = figure(image(path, width: 20pt), caption: words)
"#;
    const MAIN: &str = r#"#import "design.typ": book, plate
#show: book.with("The History of a Candle")
= Wax
Bees make wax in a hive.
#image("bee.svg", width: 20pt, alt: "A bee")
#pagebreak()
#plate[A lump of wax]
#pagebreak()
#plate[A clean lump]
#pagebreak()
#v(1fr)
#pagebreak()
Fire melts it.
"#;
    const PICTURE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10"/></svg>"#;

    fn analysis() -> Analysis {
        let folder = tempfile::tempdir().unwrap();
        for (name, text) in [
            ("main.typ", MAIN),
            ("design.typ", DESIGN),
            ("bee.svg", PICTURE),
            ("wax.svg", PICTURE),
        ] {
            fs::write(folder.path().join(name), text).unwrap();
        }
        let world = Mutex::new(World::open(
            Arc::new(Fonts::embedded()),
            Datetime::from_ymd(2026, 11, 18),
            folder.path().to_path_buf(),
            Path::new("main.typ"),
        ));
        let output = analyze(&world, MAIN);
        assert_eq!(output.diagnostics, []);
        output.analysis.unwrap()
    }

    fn areas(frame: &Frame, transform: Transform, found: &mut Vec<(String, Area)>) {
        for (position, item) in frame.items() {
            let at = transform.pre_concat(Transform::translate(position.x, position.y));
            match item {
                FrameItem::Group(group) => {
                    areas(&group.frame, at.pre_concat(group.transform), found);
                }
                FrameItem::Text(text) => {
                    for (index, glyph) in text.glyphs.iter().enumerate() {
                        let rest = text.text[glyph.range().start..].to_owned();
                        found.push((rest, Area::of(glyph_rect(text, index), at)));
                    }
                }
                FrameItem::Image(_, size, _) => {
                    found.push(("picture".to_owned(), Area::of(rect(*size), at)));
                }
                _ => {}
            }
        }
    }

    /// Clicks the first letter of the words on a page.
    fn click(analysis: &Analysis, page: usize, words: &str) -> Remark {
        let document = analysis.document().unwrap();
        let mut found = Vec::new();
        areas(
            &document.pages()[page].frame,
            Transform::identity(),
            &mut found,
        );
        let (_, area) = found
            .iter()
            .find(|(rest, _)| rest.starts_with(words))
            .unwrap_or_else(|| panic!("{words} is not on the page"));
        let point = PagePoint {
            page,
            x: area.x + area.width / 2.0,
            y: area.y + area.height / 2.0,
        };
        analysis.remark_at(point).unwrap()
    }

    fn is_in(remark: &Remark, words: &str) -> bool {
        let start = MAIN.find(words).unwrap();
        remark.file.is_none() && (start..start + words.len()).contains(&remark.range.start)
    }

    fn source_from(remark: &Remark) -> &str {
        assert_eq!(remark.file, None);
        &MAIN[remark.range.start..]
    }

    #[test]
    fn a_comment_on_a_word_is_at_the_word_in_the_source() {
        let remark = click(&analysis(), 1, "hive");

        assert!(source_from(&remark).starts_with("hive."));
        assert_eq!((remark.range.len(), remark.quote), (0, Quote::Source));
    }

    #[test]
    fn a_comment_on_a_value_goes_to_the_nearest_text_and_keeps_the_words_of_the_page() {
        let remark = click(&analysis(), 0, "History");

        assert!(source_from(&remark).starts_with("Wax"));
        assert_eq!(
            remark.quote,
            Quote::Page("The History of a Candle".to_owned())
        );
    }

    #[test]
    fn a_comment_on_the_words_of_a_template_goes_to_the_text_of_the_book() {
        let analysis = analysis();
        for (page, words, text, quote) in [
            (2, "Plate", "A lump of wax", "Plate"),
            (3, "Plate", "A clean lump", "Plate"),
            (1, "A short book", "Wax", "A short book"),
        ] {
            let remark = click(&analysis, page, words);

            assert!(is_in(&remark, text), "{words}: {remark:?}");
            assert!(
                matches!(&remark.quote, Quote::Page(shown) if shown.starts_with(quote)),
                "{:?}",
                remark.quote
            );
        }
    }

    #[test]
    fn a_comment_on_a_picture_is_at_its_call() {
        let remark = click(&analysis(), 1, "picture");

        assert!(source_from(&remark).starts_with("image(\"bee.svg\""));
        assert!(MAIN[remark.range.clone()].ends_with("\"A bee\")"));
        assert_eq!(remark.quote, Quote::Picture(Some("A bee".to_owned())));
    }

    #[test]
    fn a_comment_on_the_picture_of_a_template_goes_to_the_text_beside_it() {
        let remark = click(&analysis(), 2, "picture");

        assert!(is_in(&remark, "A lump of wax"));
        assert_eq!(remark.quote, Quote::Picture(None));
    }

    #[test]
    fn a_comment_on_free_space_is_at_the_nearest_text() {
        let point = PagePoint {
            page: 5,
            x: 280.0,
            y: 190.0,
        };

        let remark = analysis().remark_at(point).unwrap();

        assert!(source_from(&remark).starts_with(". ") || source_from(&remark).starts_with(".\n"));
        assert_eq!(remark.quote, Quote::Source);
    }

    #[test]
    fn a_page_without_text_of_the_book_uses_the_page_after_it() {
        let point = PagePoint {
            page: 4,
            x: 150.0,
            y: 150.0,
        };

        assert!(source_from(&analysis().remark_at(point).unwrap()).starts_with("Fire"));
    }

    #[test]
    fn a_page_that_does_not_exist_and_has_no_page_near_it_has_no_place() {
        let point = PagePoint {
            page: 40,
            x: 0.0,
            y: 0.0,
        };

        assert_eq!(analysis().remark_at(point), None);
    }

    #[test]
    fn a_heading_that_is_also_in_the_contents_is_at_the_heading() {
        let text = "#outline()\n#pagebreak()\n= Results";
        let world = Mutex::new(World::new(Arc::new(Fonts::embedded()), None));
        let analysis = analyze(&world, text).analysis.unwrap();

        let heading = click(&analysis, 1, "Results");
        let entry = click(&analysis, 0, "Results");

        assert_eq!(heading.range.start, text.find("Results").unwrap());
        assert_eq!(heading.quote, Quote::Source);
        assert_eq!(entry.range, heading.range);
        assert_eq!(entry.quote, Quote::Page("Results".to_owned()));
    }

    #[test]
    fn commented_text_has_its_place_on_the_pages() {
        let analysis = analysis();
        let place = |words: &str| {
            let start = MAIN.find(words).unwrap();
            (None, start..start + words.len())
        };
        let design = DESIGN.find("Plate").unwrap();
        let places = [
            place("hive"),
            place("image(\"bee.svg\""),
            place("#pagebreak()\n#plate[A lump"),
            place("melts"),
            (Some(Path::new("design.typ")), design..design + 5),
            (Some(Path::new("lost.typ")), 0..1),
        ];

        let pages: Vec<Option<usize>> = analysis
            .points_of(&places)
            .into_iter()
            .map(|point| Some(point?.page))
            .collect();

        assert_eq!(pages, [Some(1), Some(1), Some(2), Some(5), Some(2), None]);
    }

    #[test]
    fn a_picture_has_its_place_at_its_corner() {
        let analysis = analysis();
        let start = MAIN.find("image(\"bee").unwrap();

        let point = analysis.points_of(&[(None, start..start + 5)])[0].unwrap();

        let picture = click(&analysis, 1, "picture");
        assert_eq!(point.x, 30.0);
        assert_eq!(
            analysis.remark_at(PagePoint {
                x: point.x + 1.0,
                y: point.y + 1.0,
                ..point
            }),
            Some(picture)
        );
    }
}
