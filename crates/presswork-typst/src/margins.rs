use typst::introspection::{Location, Tag};
use typst::layout::{Frame, FrameItem, PlaceElem, Transform};
use typst::pdf::ArtifactElem;
use typst::syntax::Span;
use typst::text::TextItem;
use typst_layout::{Page, PagedDocument};

use crate::area::{Area, text_rect};

const TOLERANCE: f64 = 0.5;
const OVERHANG: f64 = 0.3;

/// A line of text that goes out of the text area of its page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Outside {
    pub(crate) page: usize,
    pub(crate) distance: f64,
    pub(crate) span: Span,
    pub(crate) area: Area,
    baseline: f64,
}

pub(crate) fn text_outside(document: &PagedDocument) -> Vec<Outside> {
    let mut search = Search::default();
    for (number, page) in document.pages().iter().enumerate() {
        search.text_area = text_area(page);
        search.page = number;
        search.frame(&page.frame, Transform::identity());
    }
    search.found
}

pub(crate) fn text_area(page: &Page) -> Area {
    let margin = page.margin;
    Area {
        x: margin.left.to_pt(),
        y: margin.top.to_pt(),
        width: (page.frame.width() - margin.left - margin.right).to_pt(),
        height: (page.frame.height() - margin.top - margin.bottom).to_pt(),
    }
}

#[derive(Default)]
struct Search {
    page: usize,
    text_area: Area,
    /// The open elements with text that can be in the margins.
    free: Vec<Location>,
    found: Vec<Outside>,
}

impl Search {
    fn frame(&mut self, frame: &Frame, transform: Transform) {
        for (position, item) in frame.items() {
            let transform = transform.pre_concat(Transform::translate(position.x, position.y));
            match item {
                FrameItem::Group(group) => {
                    self.frame(&group.frame, transform.pre_concat(group.transform));
                }
                FrameItem::Tag(Tag::Start(content, _)) => {
                    if content.is::<ArtifactElem>() || content.is::<PlaceElem>() {
                        self.free.extend(content.location());
                    }
                }
                FrameItem::Tag(Tag::End(location, ..)) => {
                    self.free.retain(|open| open != location);
                }
                FrameItem::Text(text) if self.free.is_empty() && !text.text.trim().is_empty() => {
                    self.text(text, transform);
                }
                FrameItem::Text(_)
                | FrameItem::Shape(..)
                | FrameItem::Image(..)
                | FrameItem::Link(..) => {}
            }
        }
    }

    fn text(&mut self, text: &TextItem, transform: Transform) {
        let area = Area::of(text_rect(text), transform);
        // The ink of the glyphs is exact, but it needs more time than the area.
        if self.distance(text, area) <= 0.0 {
            return;
        }
        let ink = Area::of(text.bbox(), transform);
        let distance = self.distance(text, ink);
        if distance <= 0.0 || !ink.width.is_finite() {
            return;
        }
        let baseline = transform.ty.to_pt();
        if let Some(last) = self.found.last_mut()
            && last.page == self.page
            && (last.baseline - baseline).abs() < TOLERANCE
        {
            last.distance = last.distance.max(distance);
            last.area = last.area.union(area);
            return;
        }
        self.found.push(Outside {
            page: self.page,
            distance,
            span: text
                .glyphs
                .first()
                .map_or_else(Span::detached, |glyph| glyph.span.0),
            area,
            baseline,
        });
    }

    /// The largest distance between an edge of the text area and the text that
    /// is outside. Typst puts some punctuation a small distance into the
    /// margin at the side. A formula in a line can be higher than the line, so
    /// it can go into the margin above the first line. This text is not outside.
    fn distance(&self, text: &TextItem, area: Area) -> f64 {
        let size = text.size.to_pt();
        let hangs = |character: Option<char>| {
            if character.is_some_and(|character| !character.is_alphanumeric()) {
                OVERHANG * size
            } else {
                TOLERANCE
            }
        };
        let letters = text.text.trim();
        let edge = self.text_area;
        [
            (edge.x - area.x, hangs(letters.chars().next())),
            (
                area.x + area.width - edge.x - edge.width,
                hangs(letters.chars().next_back()),
            ),
            (edge.y - area.y, size),
            (area.y + area.height - edge.y - edge.height, size),
        ]
        .into_iter()
        .filter(|(distance, tolerance)| distance > tolerance)
        .map(|(distance, _)| distance)
        .fold(0.0, f64::max)
    }
}
