use typst::layout::{Frame, FrameItem, Point};
use typst::text::TextItem;
use typst::utils::Scalar;
use typst_layout::PagedDocument;
use typst_render::RenderOptions;

use crate::export::ExportError;

const PIXELS_PER_POINT: f64 = 2.5;
const LONGEST_SIDE: f64 = 3000.0;
const NEW_LINE: f64 = 0.5;
const WORD_SPACE: f64 = 0.15;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofPage {
    pub text: String,
    pub image: Vec<u8>,
}

pub fn proof_pages(document: &PagedDocument) -> Result<Vec<ProofPage>, ExportError> {
    document
        .pages()
        .iter()
        .map(|page| {
            let side = page.frame.width().to_pt().max(page.frame.height().to_pt());
            let options = RenderOptions {
                pixel_per_pt: Scalar::new(PIXELS_PER_POINT.min(LONGEST_SIDE / side.max(1.0))),
                render_bleed: false,
            };
            let image = typst_render::render(page, &options)
                .encode_png()
                .map_err(|error| ExportError::Encode(error.to_string()))?;
            let mut text = PageText::default();
            text.frame(&page.frame, Point::zero());
            Ok(ProofPage {
                text: text.words,
                image,
            })
        })
        .collect()
}

#[derive(Default)]
struct PageText {
    words: String,
    end: Option<Point>,
}

impl PageText {
    fn frame(&mut self, frame: &Frame, offset: Point) {
        for (position, item) in frame.items() {
            let at = offset + *position;
            match item {
                FrameItem::Group(group) => {
                    let shift = Point::new(group.transform.tx, group.transform.ty);
                    self.frame(&group.frame, at + shift);
                }
                FrameItem::Text(text) => self.text(text, at),
                FrameItem::Tag(_)
                | FrameItem::Shape(..)
                | FrameItem::Image(..)
                | FrameItem::Link(..) => {}
            }
        }
    }

    fn text(&mut self, text: &TextItem, at: Point) {
        let size = text.size.to_pt();
        if let Some(end) = self.end {
            if (at.y - end.y).to_pt().abs() > NEW_LINE * size {
                self.words.push('\n');
            } else if (at.x - end.x).to_pt() > WORD_SPACE * size
                && !self.words.ends_with(char::is_whitespace)
            {
                self.words.push(' ');
            }
        }
        self.words.push_str(&text.text);
        self.end = Some(Point::new(at.x + text.width(), at.y));
    }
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
        let today = Datetime::from_ymd(2026, 12, 21).unwrap();
        let mut world = World::new(Arc::new(Fonts::embedded()), Some(today));
        world.set_main_text(text);
        compile(&world).document.unwrap()
    }

    fn width(image: &[u8]) -> u32 {
        u32::from_be_bytes(image[16..20].try_into().unwrap())
    }

    #[test]
    fn each_page_has_its_image_and_its_text() {
        let document = document(
            "#set page(width: 200pt, height: 100pt)\n= Paper\nGood *books* start here.\n#pagebreak()\nInk",
        );

        let pages = proof_pages(&document).unwrap();

        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].text, "Paper\nGood books start here.");
        assert_eq!(pages[1].text, "Ink");
        assert_eq!(width(&pages[0].image), 500);
    }

    #[test]
    fn a_poster_has_a_smaller_scale() {
        let document = document("#set page(width: 3000pt, height: 1000pt)\nPoster");

        let pages = proof_pages(&document).unwrap();

        assert_eq!(width(&pages[0].image), 3000);
    }
}
