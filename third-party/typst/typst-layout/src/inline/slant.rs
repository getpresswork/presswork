// Presswork changed this file. Refer to third-party/typst/README.md.
//! Room between an italic letter and the upright character after it.
//!
//! An italic letter leans to the right, out of its own advance width. So the
//! letter can touch the character after it: a bracket, a question mark, or the
//! number of a footnote.

use typst_library::layout::Em;
use typst_library::text::{FontInstance, FontStyle};
use typst_utils::Scalar;

use super::deco::BezPathBuilder;
use super::*;

/// The distance that the two characters get.
const ROOM: f64 = 0.075;

/// The largest addition. A letter such as "f" touches the next character only
/// with its tip, and a larger space there looks like a space between words.
const LARGEST: f64 = 0.17;

/// The heights at which the two outlines are compared, in em from the baseline.
const HEIGHTS: Range = 0..100;
const LOWEST: f64 = -0.5;
const STEP: f64 = 0.02;

/// Adds the room that is missing after each run of italic text. A space that the
/// author put there stays as it is.
pub fn add_room_after_italics(items: &mut [(Range, Item)]) {
    let mut before = None;
    let mut space = Abs::zero();
    for i in 0..items.len() {
        let room = match &items[i].1 {
            Item::Tag(_) | Item::Skip(_) => continue,
            Item::Absolute(amount, _) => {
                space += *amount;
                continue;
            }
            Item::Text(text) if text.glyphs.is_empty() => continue,
            Item::Text(text) => before
                .filter(|_| space.approx_empty())
                .and_then(|before: usize| items[before].1.text())
                .and_then(|before| missing_room(before, text)),
            _ => {
                before = None;
                continue;
            }
        };
        if let Some(room) = room
            && let Some(before) = before
            && let Some(text) = items[before].1.text_mut()
            && let Some(glyph) = text.glyphs.to_mut().last_mut()
        {
            glyph.add_room(room);
        }
        before = Some(i);
        space = Abs::zero();
    }
}

/// The room that is missing between two runs of text, in em of the first run.
fn missing_room(before: &ShapedText, after: &ShapedText) -> Option<Em> {
    if before.dir != Dir::LTR || after.dir != Dir::LTR {
        return None;
    }
    let left = before.glyphs.last()?;
    let right = after.glyphs.first()?;
    if left.is_space() || right.is_space() || !leans(&left.font) || leans(&right.font) {
        return None;
    }

    let scale = right.size / left.size;
    let ends = edges(&left.font, left.glyph_id, Scalar::ONE, height(left, 1.0), true);
    let starts =
        edges(&right.font, right.glyph_id, scale.into(), height(right, scale), false);

    let start = left.x_advance.get() + right.x_offset.get() * scale;
    let distance = HEIGHTS
        .filter_map(|i| {
            // A tip that ends just below the other outline is also too close.
            let near = i.saturating_sub(1)..(i + 2).min(HEIGHTS.end);
            let next = starts[near].iter().copied().flatten().min()?;
            Some(start + next.get() - left.x_offset.get() - ends[i]?.get())
        })
        .min_by(f64::total_cmp)?;

    let missing = (ROOM - distance).min(LARGEST);
    (missing > 0.0).then(|| Em::new(missing))
}

/// Whether the letters of a font lean.
fn leans(font: &FontInstance) -> bool {
    font.font().info().variant.style != FontStyle::Normal
}

/// The height of the baseline of a glyph.
fn height(glyph: &ShapedGlyph, scale: f64) -> Scalar {
    Scalar::new(glyph.y_offset.get() * scale)
}

/// The left or the right edge of the outline of a glyph at each height.
#[comemo::memoize]
fn edges(
    font: &FontInstance,
    glyph: u16,
    scale: Scalar,
    baseline: Scalar,
    right: bool,
) -> Vec<Option<Scalar>> {
    let mut edges = vec![None; HEIGHTS.end];
    let mut builder =
        BezPathBuilder::new(font.units_per_em(), Abs::raw(scale.get()), 0.0);
    font.ttf().outline_glyph(ttf_parser::GlyphId(glyph), &mut builder);

    let mut add = |x: f64, step: usize| {
        let x = Scalar::new(x);
        let edge: &mut Option<Scalar> = &mut edges[step];
        *edge = Some(match *edge {
            Some(old) if right => old.max(x),
            Some(old) => old.min(x),
            None => x,
        });
    };

    let mut last = kurbo::Point::ZERO;
    let mut first = last;
    kurbo::flatten(builder.finish(), STEP / 4.0, |element| {
        let next = match element {
            kurbo::PathEl::MoveTo(point) => {
                (last, first) = (point, point);
                return;
            }
            kurbo::PathEl::LineTo(point) => point,
            _ => first,
        };
        // The outline has its heights below the baseline as positive numbers.
        let step = |y: f64| (baseline.get() - y - LOWEST) / STEP;
        let (from, to) = (step(last.y), step(next.y));
        let (low, high) = (from.min(to), from.max(to));
        let steps = (low.floor().max(0.0) as usize)
            ..(high.floor().max(0.0) as usize + 1).min(HEIGHTS.end);
        for i in steps {
            for at in [low.max(i as f64), high.min(i as f64 + 1.0)] {
                let share = if from == to { 0.0 } else { (at - from) / (to - from) };
                add(last.x + share * (next.x - last.x), i);
            }
            if from == to {
                add(next.x, i);
            }
        }
        last = next;
    });

    edges
}
