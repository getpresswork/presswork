//! The frame that a person draws around a table on a page of a PDF file.

use std::fmt;

use data_encoding::BASE64;
use iced::widget::image;
use iced::{Point, Size};
use presswork_ocr::{Area, PageImage, PageText, Word};

/// A smaller frame is a click, or a hand that moved.
const SMALLEST: Size = Size::new(24.0, 12.0);

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Frame {
    pub(crate) page: usize,
    from: Point,
    to: Point,
}

impl Frame {
    /// The area of the frame inside of its page.
    pub(crate) fn area(&self, page: Size) -> Area {
        let limit = |place: Point| {
            Point::new(
                place.x.clamp(0.0, page.width),
                place.y.clamp(0.0, page.height),
            )
        };
        let (from, to) = (limit(self.from), limit(self.to));
        Area {
            x: from.x.min(to.x),
            y: from.y.min(to.y),
            width: (from.x - to.x).abs(),
            height: (from.y - to.y).abs(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum Framing {
    #[default]
    Off,
    Waits,
    /// The last frame gave no picture.
    Failed,
    Draws(Frame),
    /// The picture of the area comes from the file.
    Cuts(Frame),
}

impl Framing {
    pub(crate) fn is_on(self) -> bool {
        self != Self::Off
    }

    pub(crate) fn frame(self) -> Option<Frame> {
        match self {
            Self::Draws(frame) | Self::Cuts(frame) => Some(frame),
            Self::Off | Self::Waits | Self::Failed => None,
        }
    }

    pub(crate) fn press(&mut self, page: usize, place: Point) {
        if !matches!(self, Self::Cuts(_)) {
            *self = Self::Draws(Frame {
                page,
                from: place,
                to: place,
            });
        }
    }

    pub(crate) fn drag(&mut self, page: usize, place: Point) {
        if let Self::Draws(frame) = self
            && frame.page == page
        {
            frame.to = place;
        }
    }

    /// Ends the frame. A frame that is too small does not count, so the person can draw again.
    pub(crate) fn release(&mut self, page: Size) -> Option<(usize, Area)> {
        let Self::Draws(frame) = *self else {
            return None;
        };
        let area = frame.area(page);
        if area.width < SMALLEST.width || area.height < SMALLEST.height {
            *self = Self::Waits;
            return None;
        }
        *self = Self::Cuts(frame);
        Some((frame.page, area))
    }
}

/// The picture of a table and the words that the page has there.
#[derive(Clone)]
pub(crate) struct Cutout {
    pub(crate) picture: image::Handle,
    /// A PNG file in base64.
    pub(crate) png: String,
    /// In points.
    pub(crate) width: f32,
    pub(crate) lines: Vec<Vec<Word>>,
    /// The exact text of the file, or nothing if the words are only a recognized text.
    pub(crate) text: String,
    pub(crate) citation: Option<String>,
}

impl fmt::Debug for Cutout {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Cutout")
            .field("width", &self.width)
            .finish_non_exhaustive()
    }
}

impl Cutout {
    /// Cuts the area out of the image of its page, which has `scale` pixels for one point.
    pub(crate) fn new(
        page: &PageImage,
        scale: f32,
        area: Area,
        text: Option<&PageText>,
        citation: Option<String>,
    ) -> Option<Self> {
        let picture = presswork_lift::cut(page, scale, area);
        let png = presswork_lift::png(&picture)
            .inspect_err(|error| tracing::warn!(%error, "The picture of the table was not made"))
            .ok()?;
        Some(Self {
            picture: image::Handle::from_rgba(picture.width, picture.height, picture.rgba),
            png: BASE64.encode(&png),
            width: area.width,
            lines: text.map_or_default(|text| text.lines_in(area)),
            text: text
                .filter(|text| !text.is_recognized())
                .map_or_default(|text| text.columns_in(area)),
            citation,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: Size = Size::new(200.0, 300.0);

    fn drawn(from: Point, to: Point) -> Framing {
        let mut framing = Framing::Waits;
        framing.press(2, from);
        framing.drag(2, to);
        framing
    }

    #[test]
    fn a_frame_goes_from_corner_to_corner_in_each_direction() {
        let mut framing = drawn(Point::new(120.0, 90.0), Point::new(20.0, 40.0));

        let (page, area) = framing.release(PAGE).unwrap();

        assert_eq!(page, 2);
        assert_eq!(
            area,
            Area {
                x: 20.0,
                y: 40.0,
                width: 100.0,
                height: 50.0
            }
        );
        assert!(matches!(framing, Framing::Cuts(_)));
    }

    #[test]
    fn a_frame_ends_at_the_edge_of_its_page() {
        let framing = drawn(Point::new(100.0, 200.0), Point::new(900.0, -5.0));

        let area = framing.frame().unwrap().area(PAGE);

        assert_eq!((area.x, area.y), (100.0, 0.0));
        assert_eq!((area.width, area.height), (100.0, 200.0));
    }

    #[test]
    fn a_click_is_no_frame_and_the_person_can_draw_again() {
        let mut framing = drawn(Point::new(20.0, 20.0), Point::new(24.0, 21.0));

        assert_eq!(framing.release(PAGE), None);
        assert_eq!(framing, Framing::Waits);
    }

    #[test]
    fn a_drag_over_a_different_page_does_not_change_the_frame() {
        let mut framing = drawn(Point::new(20.0, 20.0), Point::new(80.0, 80.0));
        let before = framing;

        framing.drag(3, Point::new(150.0, 150.0));

        assert_eq!(framing, before);
    }

    #[test]
    fn a_log_does_not_get_the_picture_or_the_words() {
        let page = PageImage {
            width: 2,
            height: 2,
            rgba: vec![0; 16],
        };
        let area = Area {
            x: 0.0,
            y: 0.0,
            width: 2.0,
            height: 2.0,
        };

        let cutout = Cutout::new(&page, 1.0, area, None, None).unwrap();

        assert_eq!(format!("{cutout:?}"), "Cutout { width: 2.0, .. }");
    }
}
