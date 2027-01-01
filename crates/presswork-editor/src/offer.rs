use iced::{Point, Rectangle, Size};

pub(crate) const HEIGHT: f32 = 24.0;
pub(crate) const PADDING: f32 = 8.0;
/// The space between the words and the keys.
pub(crate) const KEYS_GAP: f32 = 12.0;
const GAP: f32 = 4.0;
/// The editor keeps one row below the cursor in view, and a row is a little lower than the button.
const OVERLAP: f32 = 3.0;

/// A button below the cursor for something that the person can do with the last change.
/// A click and its keys send `CompletionEvent::Correct`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub words: String,
    pub keys: String,
}

/// The place below the cursor, or above it at the lower edge of the text. Above, there is no gap,
/// so that the button covers only one line.
pub(crate) fn place(caret: Rectangle, width: f32, bounds: Rectangle) -> Option<Rectangle> {
    if !bounds.intersects(&caret) {
        return None;
    }
    let end = caret.y + caret.height;
    let below = (end + GAP).min(bounds.y + bounds.height - HEIGHT);
    let y = if below >= end - OVERLAP {
        below
    } else {
        caret.y - HEIGHT
    };
    let x = caret.x.min(bounds.x + bounds.width - width).max(bounds.x);
    Some(Rectangle::new(Point::new(x, y), Size::new(width, HEIGHT)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: Rectangle = Rectangle {
        x: 100.0,
        y: 50.0,
        width: 400.0,
        height: 300.0,
    };

    fn caret(x: f32, y: f32) -> Rectangle {
        Rectangle::new(Point::new(x, y), Size::new(2.0, 20.0))
    }

    fn top_left(caret: Rectangle) -> Option<(f32, f32)> {
        place(caret, 150.0, BOUNDS).map(|place| (place.x, place.y))
    }

    #[test]
    fn the_button_is_below_the_cursor_and_inside_the_text() {
        assert_eq!(top_left(caret(200.0, 100.0)), Some((200.0, 124.0)));
        assert_eq!(top_left(caret(480.0, 100.0)), Some((350.0, 124.0)));
    }

    #[test]
    fn the_button_covers_no_words_at_the_lower_edge() {
        assert_eq!(top_left(caret(200.0, 308.0)), Some((200.0, 326.0)));
        assert_eq!(top_left(caret(200.0, 320.0)), Some((200.0, 296.0)));
    }

    #[test]
    fn there_is_no_button_if_the_cursor_is_not_in_view() {
        assert_eq!(top_left(caret(200.0, 10.0)), None);
        assert_eq!(top_left(caret(200.0, 400.0)), None);
    }
}
