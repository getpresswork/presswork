use std::ops::Range;

const SPARE: usize = 4;

/// The rows of a long list. All rows have the same height, so a view can draw
/// only the rows that a person sees.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rows {
    pub count: usize,
    /// The height of one row with the gap below it.
    pub height: f32,
}

impl Rows {
    #[must_use]
    pub fn offset(self, rows: usize) -> f32 {
        f32::from(u16::try_from(rows).unwrap_or(u16::MAX)) * self.height
    }

    #[must_use]
    pub fn top(self, top: f32, view: f32) -> f32 {
        top.min(self.offset(self.count) - view).max(0.0)
    }

    #[must_use]
    pub fn visible(self, top: f32, view: f32) -> Range<usize> {
        let top = self.top(top, view);
        let above = (0..self.count)
            .take_while(|row| self.offset(row + 1) <= top)
            .count();
        let seen = (above..self.count)
            .take_while(|row| self.offset(*row) < top + view)
            .count();
        above.saturating_sub(SPARE)..(above + seen + SPARE).min(self.count)
    }

    #[must_use]
    pub fn below(self, visible: &Range<usize>) -> f32 {
        self.offset(self.count - visible.end)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROWS: Rows = Rows {
        count: 500,
        height: 20.0,
    };

    #[test]
    fn the_rows_in_view_have_some_spare_rows_around_them() {
        assert_eq!(ROWS.visible(0.0, 200.0), 0..14);
        assert_eq!(ROWS.visible(4000.0, 200.0), 196..214);
        assert_eq!(ROWS.visible(4010.0, 200.0), 196..215);
    }

    #[test]
    fn a_position_after_the_end_shows_the_last_rows() {
        assert_eq!(ROWS.visible(90_000.0, 200.0), 486..500);
    }

    #[test]
    fn a_short_list_shows_all_its_rows_from_the_top() {
        let rows = Rows { count: 3, ..ROWS };

        assert_eq!(rows.visible(4000.0, 200.0), 0..3);
        assert_eq!(Rows { count: 0, ..ROWS }.visible(0.0, 200.0), 0..0);
    }

    #[test]
    fn the_space_and_the_rows_have_the_height_of_the_full_list() {
        let visible = ROWS.visible(4000.0, 200.0);
        let drawn = ROWS.offset(visible.len());

        let height = ROWS.offset(visible.start) + drawn + ROWS.below(&visible);

        assert!((height - ROWS.offset(500)).abs() < f32::EPSILON);
    }
}
