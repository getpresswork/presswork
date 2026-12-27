use iced::advanced::widget::operation::{Outcome, Scrollable};
use iced::advanced::widget::{Id, Operation};
use iced::widget::scrollable::AbsoluteOffset;
use iced::{Rectangle, Vector};

#[must_use]
pub fn reveal<T: Send + 'static>(list: Id, item: Id) -> impl Operation<T> {
    Find {
        list,
        item,
        shown: None,
        place: None,
    }
}

/// Reveals a row that the list has not drawn. The caller knows its place.
#[must_use]
pub fn reveal_row<T: Send + 'static>(list: Id, top: f32, height: f32) -> impl Operation<T> {
    FindRow {
        list,
        top,
        height,
        missing: 0.0,
    }
}

struct FindRow {
    list: Id,
    top: f32,
    height: f32,
    missing: f32,
}

impl<T: Send + 'static> Operation<T> for FindRow {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _content: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if id == Some(&self.list) {
            self.missing = missing(translation.y, bounds.height, self.top, self.height);
        }
    }

    fn finish(&self) -> Outcome<T> {
        if self.missing == 0.0 {
            return Outcome::None;
        }
        Outcome::Chain(Box::new(Move {
            list: self.list.clone(),
            offset: AbsoluteOffset {
                x: 0.0,
                y: self.missing,
            },
        }))
    }
}

struct Find {
    list: Id,
    item: Id,
    shown: Option<Rectangle>,
    place: Option<Rectangle>,
}

impl<T: Send + 'static> Operation<T> for Find {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _content: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if id == Some(&self.list) {
            self.shown = Some(bounds + translation);
        }
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&self.item) {
            self.place = Some(bounds);
        }
    }

    fn finish(&self) -> Outcome<T> {
        let (Some(shown), Some(place)) = (self.shown, self.place) else {
            return Outcome::None;
        };
        let offset = AbsoluteOffset {
            x: missing(shown.x, shown.width, place.x, place.width),
            y: missing(shown.y, shown.height, place.y, place.height),
        };
        if offset == (AbsoluteOffset { x: 0.0, y: 0.0 }) {
            return Outcome::None;
        }
        Outcome::Chain(Box::new(Move {
            list: self.list.clone(),
            offset,
        }))
    }
}

fn missing(start: f32, length: f32, item: f32, size: f32) -> f32 {
    let after = (item + size) - (start + length);
    let before = item - start;
    if before < 0.0 {
        before
    } else {
        after.clamp(0.0, before)
    }
}

struct Move {
    list: Id,
    offset: AbsoluteOffset,
}

impl<T> Operation<T> for Move {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content: Rectangle,
        _translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if id == Some(&self.list) {
            state.scroll_by(self.offset, bounds, content);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::missing;

    fn is(found: f32, wanted: f32) -> bool {
        (found - wanted).abs() < 0.01
    }

    #[test]
    fn an_item_in_the_view_does_not_move_the_list() {
        assert!(is(missing(100.0, 200.0, 100.0, 50.0), 0.0));
        assert!(is(missing(100.0, 200.0, 250.0, 50.0), 0.0));
    }

    #[test]
    fn an_item_outside_moves_the_list_only_as_far_as_necessary() {
        assert!(is(missing(100.0, 200.0, 60.0, 50.0), -40.0));
        assert!(is(missing(100.0, 200.0, 280.0, 50.0), 30.0));
    }

    #[test]
    fn an_item_that_is_longer_than_the_view_shows_its_start() {
        assert!(is(missing(100.0, 200.0, 180.0, 500.0), 80.0));
    }
}
