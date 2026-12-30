use iced::{Point, Rectangle};
use presswork_ui::{size, space};

/// The width of the area that takes the pointer.
pub(crate) const LANE: f32 = 14.0;
const LEAST_HANDLE: f32 = 24.0;

/// What the pointer does with the handle.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) enum Grip {
    #[default]
    Free,
    Over,
    /// The distance from the top of the handle to the pointer.
    Held(f32),
}

/// The scroll bar at the right edge of a text that is higher than its area.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ScrollBar {
    pub(crate) handle: Rectangle,
    track: Rectangle,
    farthest: f32,
}

impl ScrollBar {
    pub(crate) fn new(area: Rectangle, scroll: f32, farthest: f32) -> Option<Self> {
        if farthest <= 0.0 {
            return None;
        }
        let track = Rectangle {
            x: area.x + area.width - size::SCROLLBAR - space::XXS,
            y: area.y + space::XXS,
            width: size::SCROLLBAR,
            height: (area.height - 2.0 * space::XXS).max(0.0),
        };
        let part = area.height / (area.height + farthest);
        let height = (track.height * part).max(LEAST_HANDLE).min(track.height);
        let handle = Rectangle {
            y: track.y + (track.height - height) * (scroll / farthest),
            height,
            ..track
        };
        Some(Self {
            handle,
            track,
            farthest,
        })
    }

    pub(crate) fn takes(&self, point: Point) -> bool {
        let right = self.track.x + self.track.width + space::XXS;
        let below = point.y - self.track.y;
        (right - LANE..right).contains(&point.x) && (0.0..=self.track.height).contains(&below)
    }

    /// A press beside the handle moves the center of the handle to the pointer.
    pub(crate) fn hold(&self, point: Point) -> f32 {
        let top = self.handle.y;
        if (top..=top + self.handle.height).contains(&point.y) {
            point.y - top
        } else {
            self.handle.height / 2.0
        }
    }

    pub(crate) fn scroll(&self, pointer: f32, hold: f32) -> f32 {
        let travel = self.track.height - self.handle.height;
        if travel <= 0.0 {
            return 0.0;
        }
        let part = (pointer - hold - self.track.y) / travel;
        (part.clamp(0.0, 1.0) * self.farthest).round()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Rectangle = Rectangle {
        x: 10.0,
        y: 20.0,
        width: 300.0,
        height: 404.0,
    };

    #[test]
    fn a_text_that_fits_has_no_bar() {
        assert_eq!(ScrollBar::new(AREA, 0.0, 0.0), None);
    }

    #[test]
    fn the_handle_shows_the_part_and_the_place_of_the_text() {
        let handle = |scroll| ScrollBar::new(AREA, scroll, 404.0).unwrap().handle;

        assert_eq!(handle(0.0).height, 200.0);
        assert_eq!(handle(0.0).y, 22.0);
        assert_eq!(handle(404.0).y + 200.0, 422.0);
    }

    #[test]
    fn the_handle_of_a_long_text_stays_large_enough_to_grab() {
        let bar = ScrollBar::new(AREA, 0.0, 1_000_000.0).unwrap();

        assert_eq!(bar.handle.height, LEAST_HANDLE);
    }

    #[test]
    fn the_place_of_the_handle_gives_back_the_scroll() {
        let bar = ScrollBar::new(AREA, 101.0, 404.0).unwrap();
        let grab = Point::new(305.0, bar.handle.y + 30.0);

        assert_eq!(bar.scroll(grab.y, bar.hold(grab)), 101.0);
    }

    #[test]
    fn a_press_beside_the_handle_moves_its_center_to_the_pointer() {
        let bar = ScrollBar::new(AREA, 0.0, 404.0).unwrap();
        let below = Point::new(305.0, 322.0);

        let moved = ScrollBar::new(AREA, bar.scroll(below.y, bar.hold(below)), 404.0).unwrap();

        assert_eq!(moved.handle.center_y(), 322.0);
    }
}
