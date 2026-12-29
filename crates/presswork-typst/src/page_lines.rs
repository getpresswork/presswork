use typst::layout::{ParLine, Point};

/// How far a piece of text can be from the baseline of its line, as a part of its
/// size.
pub(crate) const NEW_LINE: f64 = 0.5;

/// The difference between two equal positions, in points.
const EQUAL: f64 = 0.01;

/// The lines of all paragraphs on a page, as the engine set them.
pub(crate) struct PageLines<'a>(pub(crate) &'a [(Point, ParLine)]);

impl PageLines<'_> {
    /// The line that a piece of text belongs to. The parts of a formula can be
    /// above or below their line, so the text stays on the current line if it is
    /// near. If a line contains a table with its own lines, the high line that
    /// contains all of it is the correct one. A line that contains the start of
    /// the text comes before the current line that ends there, because two cells of
    /// a table can touch.
    pub(crate) fn line_at(&self, at: Point, near: f64, current: Option<usize>) -> Option<usize> {
        let (x, y) = (at.x.to_pt(), at.y.to_pt());
        self.0
            .iter()
            .enumerate()
            .filter_map(|(index, (start, line))| {
                let (left, baseline) = (start.x.to_pt(), start.y.to_pt());
                let (above, below) = (line.ascent.to_pt(), line.descent.to_pt());
                let away = (baseline - above - y).max(y - baseline - below).max(0.0);
                let right = left + line.width.to_pt();
                let beside = x < left - near || x > right + near;
                let outside = x < left - EQUAL || x > right - EQUAL;
                let away = if current == Some(index) && away <= near {
                    -1.0
                } else {
                    away
                };
                (away <= near && !beside).then_some((outside, away, above + below, index))
            })
            .min_by(|first, second| {
                let inside = first.0.cmp(&second.0);
                let nearer = first.1.total_cmp(&second.1);
                inside.then(nearer).then(second.2.total_cmp(&first.2))
            })
            .map(|(.., index)| index)
    }
}
