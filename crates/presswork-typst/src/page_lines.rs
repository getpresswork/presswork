use typst::layout::{ParLine, Point};

/// How far a piece of text can be from the baseline of its line, as a part of its
/// size.
pub(crate) const NEW_LINE: f64 = 0.5;

/// The lines of all paragraphs on a page, as the engine set them.
pub(crate) struct PageLines<'a>(pub(crate) &'a [(Point, ParLine)]);

impl PageLines<'_> {
    /// The line that a piece of text belongs to. The parts of a formula can be
    /// above or below their line, so the text stays on the current line if it is
    /// near. If a line contains a table with its own lines, the high line that
    /// contains all of it is the correct one.
    pub(crate) fn line_at(&self, at: Point, near: f64, current: Option<usize>) -> Option<usize> {
        let (x, y) = (at.x.to_pt(), at.y.to_pt());
        self.0
            .iter()
            .enumerate()
            .filter_map(|(index, (start, line))| {
                let (left, baseline) = (start.x.to_pt(), start.y.to_pt());
                let (above, below) = (line.ascent.to_pt(), line.descent.to_pt());
                let away = (baseline - above - y).max(y - baseline - below).max(0.0);
                let beside = x < left - near || x > left + line.width.to_pt() + near;
                let away = if current == Some(index) && away <= near {
                    -1.0
                } else {
                    away
                };
                (away <= near && !beside).then_some((away, above + below, index))
            })
            .min_by(|first, second| {
                let nearer = first.0.total_cmp(&second.0);
                nearer.then(second.1.total_cmp(&first.1))
            })
            .map(|(_, _, index)| index)
    }
}
