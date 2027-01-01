use typst::layout::{Abs, Frame, Point, Sides, Size};
use typst::utils::{Scalar, hash128};
use typst_layout::{Page, PagedDocument};
use typst_render::RenderOptions;

const PIXELS_FOR_A_POINT: f32 = 2.0;
/// The most pixels at one side of a picture.
const LONGER_SIDE: f32 = 2_400.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Insets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PageImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub bleed: Insets,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PageSize {
    pub width: f32,
    pub height: f32,
    pub bleed: Insets,
    pub margin: Insets,
}

#[must_use]
pub fn page_sizes(document: &PagedDocument, bleed: bool) -> Vec<PageSize> {
    document
        .pages()
        .iter()
        .map(|page| {
            let shown = shown_bleed(page, bleed);
            PageSize {
                width: points(page.frame.width()) + shown.left + shown.right,
                height: points(page.frame.height()) + shown.top + shown.bottom,
                bleed: shown,
                margin: insets(page.margin),
            }
        })
        .collect()
}

#[must_use]
pub fn page_key(document: &PagedDocument, index: usize, bleed: bool) -> Option<u128> {
    let page = document.pages().get(index)?;
    Some(hash128(&(page, bleed)))
}

#[must_use]
pub fn render_page(
    document: &PagedDocument,
    index: usize,
    pixel_per_pt: f32,
    bleed: bool,
) -> Option<PageImage> {
    let page = document.pages().get(index)?;
    let options = RenderOptions {
        pixel_per_pt: Scalar::new(f64::from(pixel_per_pt)),
        render_bleed: bleed,
    };
    let pixmap = typst_render::render(page, &options);
    Some(PageImage {
        width: pixmap.width(),
        height: pixmap.height(),
        rgba: pixmap.take(),
        bleed: shown_bleed(page, bleed),
    })
}

/// The picture of a part of a page: the place of its top, and its height.
pub(crate) fn render_strip(page: &Page, (top, height): (Abs, Abs), pixel_per_pt: f32) -> PageImage {
    let mut frame = Frame::soft(Size::new(page.frame.width(), height));
    frame.push_frame(Point::with_y(-top), page.frame.clone());
    let strip = Page {
        frame,
        ..page.clone()
    };
    let options = RenderOptions {
        pixel_per_pt: Scalar::new(f64::from(pixel_per_pt)),
        render_bleed: false,
    };
    let pixmap = typst_render::render(&strip, &options);
    PageImage {
        width: pixmap.width(),
        height: pixmap.height(),
        rgba: pixmap.take(),
        bleed: Insets::default(),
    }
}

/// A PNG file with a page. A very large page, or a page with photos, has fewer pixels. `None`
/// if the file is always larger than `most_bytes`.
pub(crate) fn page_picture(
    document: &PagedDocument,
    index: usize,
    most_bytes: usize,
) -> Option<Vec<u8>> {
    let page = document.pages().get(index)?;
    let longer = points(page.frame.width().max(page.frame.height()));
    let sharp = (LONGER_SIDE / longer).min(PIXELS_FOR_A_POINT);
    [sharp, sharp / 2.0, sharp / 4.0]
        .into_iter()
        .find_map(|pixel_per_pt| {
            let options = RenderOptions {
                pixel_per_pt: Scalar::new(f64::from(pixel_per_pt)),
                render_bleed: false,
            };
            let file = typst_render::render(page, &options).encode_png().ok()?;
            (file.len() <= most_bytes).then_some(file)
        })
}

fn shown_bleed(page: &Page, bleed: bool) -> Insets {
    if bleed {
        insets(page.bleed)
    } else {
        Insets::default()
    }
}

fn insets(sides: Sides<Abs>) -> Insets {
    Insets {
        left: points(sides.left),
        top: points(sides.top),
        right: points(sides.right),
        bottom: points(sides.bottom),
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "page lengths are far below the limits of f32"
)]
pub(crate) fn points(length: Abs) -> f32 {
    length.to_pt() as f32
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use typst::foundations::Datetime;

    use super::*;
    use crate::compile::compile;
    use crate::fonts::Fonts;
    use crate::world::World;

    fn document(text: &str) -> PagedDocument {
        let today = Datetime::from_ymd(2026, 11, 15).unwrap();
        let mut world = World::new(Arc::new(Fonts::embedded()), Some(today));
        world.set_main_text(text);
        compile(&world).document.unwrap()
    }

    #[test]
    fn a_page_renders_at_the_requested_scale() {
        let document = document("#set page(width: 100pt, height: 50pt)\nText.");

        let image = render_page(&document, 0, 2.0, false).unwrap();

        assert_eq!((image.width, image.height), (200, 100));
        assert_eq!(image.rgba.len(), 200 * 100 * 4);
        assert_eq!(&image.rgba[..4], &[255, 255, 255, 255]);
    }

    #[test]
    fn a_picture_with_too_many_bytes_has_fewer_pixels() {
        let document = document("#set page(width: 100pt, height: 50pt)\n#lorem(12)");
        // The width is in the first block of a PNG file.
        let width = |most_bytes: usize| {
            let file = page_picture(&document, 0, most_bytes)?;
            Some(u32::from_be_bytes(file[16..20].try_into().unwrap()))
        };
        let sharp = page_picture(&document, 0, usize::MAX).unwrap().len();

        assert_eq!(width(sharp), Some(200));
        assert_eq!(width(sharp - 1), Some(100));
        assert_eq!(width(10), None);
    }

    #[test]
    fn page_sizes_include_the_bleed_only_on_request() {
        const MARGIN: Insets = Insets {
            left: 4.0,
            top: 6.0,
            right: 4.0,
            bottom: 4.0,
        };
        let document = document(
            "#set page(width: 100pt, height: 50pt, bleed: 5pt, margin: (top: 6pt, rest: 4pt))\nText.",
        );

        let plain = page_sizes(&document, false);
        let bled = page_sizes(&document, true);

        assert_eq!(
            plain,
            [PageSize {
                width: 100.0,
                height: 50.0,
                bleed: Insets::default(),
                margin: MARGIN,
            }]
        );
        assert_eq!(
            bled,
            [PageSize {
                width: 110.0,
                height: 60.0,
                bleed: Insets {
                    left: 5.0,
                    top: 5.0,
                    right: 5.0,
                    bottom: 5.0
                },
                margin: MARGIN,
            }]
        );
    }

    #[test]
    fn a_page_key_changes_only_with_the_page() {
        let before = document("One.\n#pagebreak()\nTwo.");
        let after = document("One.\n#pagebreak()\nThree.");

        let key =
            |document: &PagedDocument, index, bleed| page_key(document, index, bleed).unwrap();

        assert_eq!(key(&before, 0, false), key(&after, 0, false));
        assert_ne!(key(&before, 1, false), key(&after, 1, false));
        assert_ne!(key(&before, 0, false), key(&before, 0, true));
        assert_eq!(page_key(&before, 2, false), None);
    }

    #[test]
    fn a_page_that_does_not_exist_gives_no_image() {
        let document = document("One page.");

        assert_eq!(render_page(&document, 1, 1.0, false), None);
    }

    #[test]
    fn the_bleed_renders_around_the_page_on_request() {
        let document = document("#set page(width: 100pt, height: 50pt, bleed: 5pt)\nText.");

        let plain = render_page(&document, 0, 1.0, false).unwrap();
        let bled = render_page(&document, 0, 1.0, true).unwrap();

        assert_eq!((plain.width, plain.height), (100, 50));
        assert_eq!(plain.bleed, Insets::default());
        assert_eq!((bled.width, bled.height), (110, 60));
        assert_eq!(
            bled.bleed,
            Insets {
                left: 5.0,
                top: 5.0,
                right: 5.0,
                bottom: 5.0
            }
        );
    }
}
