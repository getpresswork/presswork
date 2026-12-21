pub(crate) const NARROW_WINDOW: f32 = 1000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Room {
    #[default]
    Wide,
    NarrowWithPane,
    NarrowWithSide,
}

impl Room {
    pub(crate) fn resized(self, width: f32) -> Self {
        if width >= NARROW_WINDOW {
            Self::Wide
        } else if self == Self::Wide {
            Self::NarrowWithPane
        } else {
            self
        }
    }

    pub(crate) fn shows_side(self) -> bool {
        self != Self::NarrowWithPane
    }

    pub(crate) fn shows_pane(self, side_is_open: bool) -> bool {
        self != Self::NarrowWithSide || !side_is_open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrow_window_hides_the_side_panels_first() {
        let room = Room::default().resized(760.0);

        assert!(!room.shows_side());
        assert!(room.shows_pane(true));
        assert_eq!(room.resized(1280.0), Room::Wide);
    }

    #[test]
    fn a_narrow_window_keeps_its_choice_when_its_size_changes() {
        let room = Room::NarrowWithSide.resized(800.0);

        assert!(room.shows_side());
        assert!(!room.shows_pane(true));
        assert!(room.shows_pane(false));
    }
}
