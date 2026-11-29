use typst::utils::hash128;
use typst_layout::PagedDocument;

use crate::render::{PageImage, render_page};

const KEY_SCALE: f32 = 0.75;
const MAX_CELLS: usize = 4_000_000;
const CELL: u32 = 6;
const TINT: f32 = 0.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageChange {
    Changed,
    Added,
    Removed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PageDifference {
    pub before: Option<usize>,
    pub after: Option<usize>,
    pub change: PageChange,
}

#[must_use]
pub fn compare_pages(before: &PagedDocument, after: &PagedDocument) -> Vec<PageDifference> {
    let keys = |document: &PagedDocument| -> Vec<u128> {
        (0..document.pages().len())
            .map(|index| {
                render_page(document, index, KEY_SCALE, false)
                    .map_or(0, |image| hash128(&(image.width, image.height, image.rgba)))
            })
            .collect()
    };
    pair_pages(&keys(before), &keys(after))
}

fn pair_pages(before: &[u128], after: &[u128]) -> Vec<PageDifference> {
    let mut differences = Vec::new();
    let (mut from_before, mut from_after) = (0, 0);
    for (at_before, at_after) in matches(before, after)
        .into_iter()
        .chain([(before.len(), after.len())])
    {
        let removed = from_before..at_before;
        let added = from_after..at_after;
        let paired = removed.len().min(added.len());
        for offset in 0..paired {
            differences.push(PageDifference {
                before: Some(removed.start + offset),
                after: Some(added.start + offset),
                change: PageChange::Changed,
            });
        }
        for index in removed.start + paired..removed.end {
            differences.push(PageDifference {
                before: Some(index),
                after: None,
                change: PageChange::Removed,
            });
        }
        for index in added.start + paired..added.end {
            differences.push(PageDifference {
                before: None,
                after: Some(index),
                change: PageChange::Added,
            });
        }
        from_before = at_before + 1;
        from_after = at_after + 1;
    }
    differences
}

fn matches(before: &[u128], after: &[u128]) -> Vec<(usize, usize)> {
    let start = before
        .iter()
        .zip(after)
        .take_while(|(old, new)| old == new)
        .count();
    let end = before[start..]
        .iter()
        .rev()
        .zip(after[start..].iter().rev())
        .take_while(|(old, new)| old == new)
        .count();
    let mut found: Vec<(usize, usize)> = (0..start).map(|index| (index, index)).collect();
    let old = &before[start..before.len() - end];
    let new = &after[start..after.len() - end];
    found.extend(
        common(old, new)
            .into_iter()
            .map(|(old, new)| (start + old, start + new)),
    );
    found.extend((0..end).map(|offset| (before.len() - end + offset, after.len() - end + offset)));
    found
}

fn common(old: &[u128], new: &[u128]) -> Vec<(usize, usize)> {
    let width = new.len() + 1;
    if old.is_empty() || new.is_empty() || (old.len() + 1) * width > MAX_CELLS {
        return Vec::new();
    }
    let mut lengths = vec![0u32; (old.len() + 1) * width];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            lengths[i * width + j] = if old[i] == new[j] {
                lengths[(i + 1) * width + j + 1] + 1
            } else {
                lengths[(i + 1) * width + j].max(lengths[i * width + j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut found = Vec::new();
    while i < old.len() && j < new.len() {
        if old[i] == new[j] {
            found.push((i, j));
            i += 1;
            j += 1;
        } else if lengths[(i + 1) * width + j] >= lengths[i * width + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    found
}

#[must_use]
pub fn mark_differences(
    before: &PageImage,
    after: &PageImage,
    removed: [u8; 3],
    added: [u8; 3],
) -> (PageImage, PageImage) {
    let columns = before.width.max(after.width).div_ceil(CELL);
    let rows = before.height.max(after.height).div_ceil(CELL);
    let mut changed = Vec::new();
    for row in 0..rows {
        for column in 0..columns {
            if cell_differs(before, after, column, row) {
                changed.push((column, row));
            }
        }
    }
    (
        tint(before, &changed, removed),
        tint(after, &changed, added),
    )
}

fn pixel(image: &PageImage, x: u32, y: u32) -> Option<&[u8]> {
    if x >= image.width || y >= image.height {
        return None;
    }
    let at = usize::try_from((y * image.width + x) * 4).ok()?;
    image.rgba.get(at..at + 4)
}

fn cell_differs(before: &PageImage, after: &PageImage, column: u32, row: u32) -> bool {
    (row * CELL..(row + 1) * CELL).any(|y| {
        (column * CELL..(column + 1) * CELL).any(|x| pixel(before, x, y) != pixel(after, x, y))
    })
}

fn tint(image: &PageImage, cells: &[(u32, u32)], color: [u8; 3]) -> PageImage {
    let mut marked = image.clone();
    for &(column, row) in cells {
        for y in row * CELL..((row + 1) * CELL).min(image.height) {
            for x in column * CELL..((column + 1) * CELL).min(image.width) {
                let Ok(at) = usize::try_from((y * image.width + x) * 4) else {
                    continue;
                };
                for (channel, target) in color.iter().enumerate() {
                    if let Some(value) = marked.rgba.get_mut(at + channel) {
                        *value = blend(*value, *target);
                    }
                }
            }
        }
    }
    marked
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the blend of two bytes stays in 0 to 255"
)]
fn blend(value: u8, target: u8) -> u8 {
    (f32::from(value) * (1.0 - TINT) + f32::from(target) * TINT).round() as u8
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use typst::foundations::Datetime;

    use super::*;
    use crate::compile::compile;
    use crate::fonts::Fonts;
    use crate::world::World;

    const RED: [u8; 3] = [255, 0, 0];
    const GREEN: [u8; 3] = [0, 255, 0];

    fn changed(before: usize, after: usize) -> PageDifference {
        PageDifference {
            before: Some(before),
            after: Some(after),
            change: PageChange::Changed,
        }
    }

    fn added(after: usize) -> PageDifference {
        PageDifference {
            before: None,
            after: Some(after),
            change: PageChange::Added,
        }
    }

    fn removed(before: usize) -> PageDifference {
        PageDifference {
            before: Some(before),
            after: None,
            change: PageChange::Removed,
        }
    }

    #[test]
    fn same_pages_give_no_differences() {
        assert_eq!(pair_pages(&[1, 2, 3], &[1, 2, 3]), []);
        assert_eq!(pair_pages(&[], &[]), []);
    }

    #[test]
    fn a_changed_page_pairs_with_the_page_at_its_place() {
        assert_eq!(pair_pages(&[1, 2, 3], &[1, 9, 3]), [changed(1, 1)]);
    }

    #[test]
    fn an_inserted_page_does_not_change_the_pages_after_it() {
        assert_eq!(pair_pages(&[1, 2, 3], &[1, 7, 2, 3]), [added(1)]);
        assert_eq!(pair_pages(&[1, 2, 3], &[2, 3]), [removed(0)]);
        assert_eq!(
            pair_pages(&[1, 2, 3, 4], &[1, 8, 9, 3, 4, 5]),
            [changed(1, 1), added(2), added(5)]
        );
    }

    #[test]
    fn identical_pages_in_the_middle_keep_their_pairs() {
        assert_eq!(
            pair_pages(&[1, 2, 3, 4, 5], &[9, 2, 8, 4, 7]),
            [changed(0, 0), changed(2, 2), changed(4, 4)]
        );
        assert_eq!(pair_pages(&[1, 2], &[2, 1]), [removed(0), added(1)]);
    }

    fn document(text: &str) -> PagedDocument {
        let today = Datetime::from_ymd(2026, 11, 29).unwrap();
        let mut world = World::new(Arc::new(Fonts::embedded()), Some(today));
        world.set_main_text(text);
        compile(&world).document.unwrap()
    }

    #[test]
    fn typeset_documents_compare_by_the_content_of_their_pages() {
        let before = document("One.\n#pagebreak()\nTwo.\n#pagebreak()\nThree.");
        let after = document("One.\n#pagebreak()\nNew.\n#pagebreak()\nTwo.\n#pagebreak()\nThree!");

        assert_eq!(compare_pages(&before, &after), [added(1), changed(2, 3)]);
    }

    fn white(width: u32, height: u32) -> PageImage {
        PageImage {
            width,
            height,
            rgba: vec![255; usize::try_from(width * height * 4).unwrap()],
            ..PageImage::default()
        }
    }

    fn at(image: &PageImage, x: u32, y: u32) -> [u8; 4] {
        pixel(image, x, y).unwrap().try_into().unwrap()
    }

    #[test]
    fn a_changed_area_gets_a_tint_on_both_pages() {
        let before = white(12, 12);
        let mut after = white(12, 12);
        let dot = usize::try_from((12 + 7) * 4).unwrap();
        after.rgba[dot..dot + 3].copy_from_slice(&[0, 0, 0]);

        let (old, new) = mark_differences(&before, &after, RED, GREEN);

        assert_eq!(at(&old, 6, 0), [255, 166, 166, 255]);
        assert_eq!(at(&new, 11, 5), [166, 255, 166, 255]);
        assert_eq!(at(&old, 0, 0), [255, 255, 255, 255]);
        assert_eq!(at(&new, 7, 6), [255, 255, 255, 255]);
    }

    #[test]
    fn the_area_outside_the_smaller_page_is_a_change() {
        let (old, new) = mark_differences(&white(12, 6), &white(12, 12), RED, GREEN);

        assert_eq!(at(&old, 0, 0), [255, 255, 255, 255]);
        assert_eq!(at(&new, 0, 0), [255, 255, 255, 255]);
        assert_eq!(at(&new, 0, 6), [166, 255, 166, 255]);
        assert_eq!((old.width, old.height), (12, 6));
    }
}
