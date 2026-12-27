use std::hash::{Hash, Hasher};

use typst::layout::{Abs, Frame, FrameItem, Point, Transform};
use typst::utils::hash128;
use typst_layout::PagedDocument;

const STEPS_IN_A_POINT: f64 = 1000.0;

/// A key for each page that is the same while the page looks the same. It does
/// not contain the number of the page or the places in the source.
#[must_use]
pub fn page_prints(document: &PagedDocument) -> Vec<u128> {
    document
        .pages()
        .iter()
        .map(|page| {
            let content = Visible(&page.frame, Point::zero());
            hash128(&(page.frame.size(), &page.fill, content))
        })
        .collect()
}

/// The pages of `after` that are different from the page with the same number of
/// `before`, or that `before` does not have.
#[must_use]
pub fn changed_pages(before: &[u128], after: &[u128]) -> Vec<usize> {
    (0..after.len())
        .filter(|page| before.get(*page) != after.get(*page))
        .collect()
}

struct Visible<'a>(&'a Frame, Point);

impl Hash for Visible<'_> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for (position, item) in self.0.items() {
            let at = self.1 + *position;
            match item {
                FrameItem::Tag(_) | FrameItem::Link(..) => {}
                FrameItem::Group(group) if group.clip.is_none() && only_moves(&group.transform) => {
                    let shift = Point::new(group.transform.tx, group.transform.ty);
                    Visible(&group.frame, at + shift).hash(state);
                }
                FrameItem::Group(group) => {
                    (0u8, place(at), group.transform, &group.clip).hash(state);
                    Visible(&group.frame, Point::zero()).hash(state);
                    u8::MAX.hash(state);
                }
                FrameItem::Text(text) => {
                    (1u8, place(at), &text.font, text.size).hash(state);
                    (&text.fill, &text.stroke).hash(state);
                    for glyph in &text.glyphs {
                        (glyph.id, glyph.x_advance, glyph.x_offset).hash(state);
                        (glyph.y_advance, glyph.y_offset).hash(state);
                    }
                }
                FrameItem::Shape(shape, _) => (2u8, place(at), shape).hash(state),
                FrameItem::Image(image, size, _) => (3u8, place(at), image, size).hash(state),
            }
        }
    }
}

fn only_moves(transform: &Transform) -> bool {
    Transform {
        tx: Abs::zero(),
        ty: Abs::zero(),
        ..*transform
    }
    .is_identity()
}

/// A sum of positions can have a small error, which must not change the key.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a position on a page is far below the limit of i64"
)]
fn place(point: Point) -> (i64, i64) {
    let round = |length: Abs| (length.to_pt() * STEPS_IN_A_POINT).round() as i64;
    (round(point.x), round(point.y))
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use typst::foundations::Datetime;

    use super::*;
    use crate::fonts::Fonts;
    use crate::job::analyze;
    use crate::world::World;

    fn prints(text: &str) -> Vec<u128> {
        let today = Datetime::from_ymd(2026, 11, 15).unwrap();
        let world = Mutex::new(World::new(Arc::new(Fonts::embedded()), Some(today)));
        let output = analyze(&world, text);
        page_prints(output.analysis.unwrap().shared_document().unwrap())
    }

    #[test]
    fn a_change_of_the_source_that_does_not_show_keeps_the_prints() {
        let before = prints("One word.\n#pagebreak()\nTwo words.");
        let after = prints("// A comment.\nOne\nword.\n#pagebreak()\n#[Two words.]");

        assert_eq!(changed_pages(&before, &after), [] as [usize; 0]);
    }

    #[test]
    fn a_change_on_one_page_gives_only_this_page() {
        let before = prints("One.\n#pagebreak()\nTwo.\n#pagebreak()\nThree.");
        let after = prints("One.\n#pagebreak()\nTen.\n#pagebreak()\nThree.");

        assert_eq!(changed_pages(&before, &after), [1]);
    }

    #[test]
    fn a_new_page_changes_all_the_pages_after_it() {
        let before = prints("One.\n#pagebreak()\nTwo.");
        let after = prints("One.\n#pagebreak()\nNew.\n#pagebreak()\nTwo.");

        assert_eq!(changed_pages(&before, &after), [1, 2]);
    }

    #[test]
    fn a_color_and_a_line_are_part_of_a_print() {
        let plain = prints("#rect[Text]");

        assert_ne!(plain, prints("#rect[#text(red)[Text]]"));
        assert_ne!(plain, prints("#rect(stroke: 2pt)[Text]"));
    }
}
