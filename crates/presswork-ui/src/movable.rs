use std::panic::Location;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::alignment::{Horizontal, Vertical};
use iced::{
    Element, Event, Fill, Length, Padding, Point, Rectangle, Renderer, Size, Theme, Vector, window,
};

pub struct Movable<'a, Message> {
    card: Element<'a, Message>,
    caller: &'static Location<'static>,
    align_x: Horizontal,
    align_y: Vertical,
    padding: Padding,
}

/// Fills the area, with the card in its center. A person can move the card: a press on a part
/// that no control takes holds it. The place in the code that calls this function is the name
/// of the card, so a different card in the same area starts at its usual place.
#[track_caller]
#[must_use]
pub fn movable<'a, Message>(card: impl Into<Element<'a, Message>>) -> Movable<'a, Message> {
    Movable {
        card: card.into(),
        caller: Location::caller(),
        align_x: Horizontal::Center,
        align_y: Vertical::Center,
        padding: Padding::ZERO,
    }
}

impl<Message> Movable<'_, Message> {
    #[must_use]
    pub fn align_x(mut self, align_x: Horizontal) -> Self {
        self.align_x = align_x;
        self
    }

    #[must_use]
    pub fn align_y(mut self, align_y: Vertical) -> Self {
        self.align_y = align_y;
        self
    }

    /// The least distance from the edges at the usual place. A person can move the card
    /// to the edge.
    #[must_use]
    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }
}

struct State {
    caller: &'static Location<'static>,
    /// The distance from the usual place to the place that the person gave the card.
    wanted: Vector,
    /// The part of this distance that keeps the card in the area.
    shown: Vector,
    /// The point of the pointer at which the card is at its usual place.
    hold: Option<Point>,
}

impl State {
    fn new(caller: &'static Location<'static>) -> Self {
        Self {
            caller,
            wanted: Vector::ZERO,
            shown: Vector::ZERO,
            hold: None,
        }
    }
}

fn keep_in(area: Size, card: Rectangle, wanted: Vector) -> Vector {
    let keep = |wanted: f32, start: f32, free: f32| wanted.min(free - start).max(-start);
    Vector::new(
        keep(wanted.x, card.x, area.width - card.width),
        keep(wanted.y, card.y, area.height - card.height),
    )
}

impl<Message> Widget<Message, Theme, Renderer> for Movable<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new(self.caller))
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.card)]
    }

    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        if state.caller != self.caller {
            *state = State::new(self.caller);
        }
        tree.diff_children(std::slice::from_ref(&self.card));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Fill, Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<State>();
        let content = &mut tree.children[0];
        layout::positioned(
            limits,
            Fill,
            Fill,
            self.padding,
            |limits| {
                self.card
                    .as_widget_mut()
                    .layout(content, renderer, &limits.loose())
            },
            |card, room| {
                let card = card.align(self.align_x.into(), self.align_y.into(), room);
                state.shown = keep_in(limits.max(), card.bounds(), state.wanted);
                card.translate(state.shown)
            },
        )
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.card.as_widget_mut().operate(
            &mut tree.children[0],
            layout.child(0),
            renderer,
            operation,
        );
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let card = layout.child(0);
        self.card.as_widget_mut().update(
            &mut tree.children[0],
            event,
            card,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let state = tree.state.downcast_mut::<State>();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(button))
                if let Some(pointer) = cursor.position_over(card.bounds()) =>
            {
                if *button == mouse::Button::Left {
                    state.hold = (!shell.is_event_captured()).then(|| pointer - state.shown);
                }
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if let Some(hold) = state.hold => {
                state.wanted = *position - hold;
                shell.invalidate_layout();
                shell.request_redraw();
            }
            // Without the focus, the window does not always get the release.
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Window(window::Event::Unfocused) => state.hold = None,
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if tree.state.downcast_ref::<State>().hold.is_some() {
            return mouse::Interaction::Grabbing;
        }
        self.card.as_widget().mouse_interaction(
            &tree.children[0],
            layout.child(0),
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.card.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout.child(0),
            cursor,
            viewport,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.card.as_widget_mut().overlay(
            &mut tree.children[0],
            layout.child(0),
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Movable<'a, Message>> for Element<'a, Message> {
    fn from(movable: Movable<'a, Message>) -> Self {
        Element::new(movable)
    }
}

#[cfg(test)]
mod tests {
    use iced::mouse::Interaction;
    use iced::widget::{Container, button, column, container, stack};

    use super::*;
    use crate::testing::Page;
    use crate::widget::{pick_list, text};

    const CARD: &str = "card";
    const LIST: &str = "list";
    const HEAD: Vector = Vector::new(4.0, 4.0);

    fn card() -> Container<'static, String> {
        let names = ["one", "two"].map(str::to_owned);
        let list = pick_list(names, None::<String>, |name| name);
        let save = button("Save").on_press("saved".to_owned());
        container(column![text("Title"), save, container(list).id(LIST)])
            .id(CARD)
            .width(120)
            .height(160)
    }

    fn page() -> Page<String> {
        Page::new(movable(card()).into())
    }

    fn place(page: &mut Page<String>) -> Point {
        page.bounds(CARD).position()
    }

    fn drag(page: &mut Page<String>, by: Vector) {
        let head = place(page) + HEAD;
        page.drag(head, head + by);
    }

    #[test]
    fn a_drag_moves_the_card_also_when_the_pointer_leaves_it() {
        let mut page = page();
        let usual = place(&mut page);
        let by = Vector::new(20.0, 100.0);

        drag(&mut page, by);

        assert_eq!(place(&mut page), usual + by);
    }

    #[test]
    fn the_card_stays_after_the_release() {
        let mut page = page();
        drag(&mut page, Vector::new(20.0, 100.0));
        let moved = place(&mut page);

        page.point_at(Point::new(4.0, 4.0));

        assert_eq!(place(&mut page), moved);
    }

    #[test]
    fn a_second_drag_starts_where_the_card_is() {
        let mut page = page();
        let usual = place(&mut page);
        drag(&mut page, Vector::new(900.0, 900.0));

        drag(&mut page, Vector::new(-10.0, -20.0));

        let edge = usual + Vector::new(40.0, 120.0);
        assert_eq!(place(&mut page), edge - Vector::new(10.0, 20.0));
    }

    #[test]
    fn a_drag_on_a_button_presses_it_and_does_not_move_the_card() {
        let mut page = page();
        let usual = place(&mut page);
        let save = usual + Vector::new(10.0, 24.0);

        let messages = page.drag(save, save + Vector::new(4.0, 4.0));

        assert_eq!(messages, ["saved"]);
        assert_eq!(place(&mut page), usual);
    }

    #[test]
    fn the_card_stays_in_the_window() {
        let mut page = page();
        for (by, corner) in [
            (Vector::new(-900.0, -900.0), Point::ORIGIN),
            (Vector::new(900.0, 900.0), Point::new(80.0, 240.0)),
        ] {
            drag(&mut page, by);

            assert_eq!(place(&mut page), corner);
        }
    }

    #[test]
    fn a_smaller_window_brings_the_card_back_in() {
        let mut page = page();
        drag(&mut page, Vector::new(900.0, 900.0));

        let mut page = page.resized(Size::new(150.0, 200.0));

        assert_eq!(place(&mut page), Point::new(30.0, 40.0));
    }

    #[test]
    fn a_list_opens_at_the_moved_card() {
        let mut page = page();
        drag(&mut page, Vector::new(30.0, -100.0));
        let list = page.bounds(LIST);

        page.point_at(list.center());
        page.press();
        page.release();
        page.point_at(list.center() + Vector::new(0.0, list.height));

        assert_eq!(page.press(), ["one"]);
    }

    #[test]
    fn the_pointer_is_a_closed_hand_only_during_the_move() {
        let mut page = page();
        let head = place(&mut page) + HEAD;
        page.point_at(head);
        assert_ne!(page.pointer(), Interaction::Grabbing);

        page.press();
        page.point_at(head + Vector::new(20.0, 20.0));
        assert_eq!(page.pointer(), Interaction::Grabbing);

        page.release();
        assert_ne!(page.pointer(), Interaction::Grabbing);
    }

    #[test]
    fn a_window_without_the_focus_ends_the_move() {
        let mut page = page();
        let head = place(&mut page) + HEAD;
        page.point_at(head);
        page.press();

        page.send(&[Event::Window(window::Event::Unfocused)]);
        let before = place(&mut page);
        page.point_at(head + Vector::new(20.0, 20.0));

        assert_eq!(place(&mut page), before);
    }

    #[test]
    fn a_new_view_of_the_same_card_keeps_its_place() {
        let view = || movable(card()).into();
        let mut page = Page::new(view());
        drag(&mut page, Vector::new(20.0, 20.0));
        let moved = place(&mut page);

        assert_eq!(place(&mut page.showing(view())), moved);
    }

    #[test]
    fn a_card_that_opens_again_starts_at_its_usual_place() {
        let page_below = || text("Page").into();
        let open = || stack([page_below(), movable(card()).into()]).into();
        let mut page = Page::new(open());
        let usual = place(&mut page);
        drag(&mut page, Vector::new(20.0, 20.0));

        let mut page = page.showing(stack([page_below()]).into()).showing(open());

        assert_eq!(place(&mut page), usual);
    }

    #[test]
    fn a_different_card_starts_at_its_usual_place() {
        let mut page = page();
        let usual = place(&mut page);
        drag(&mut page, Vector::new(20.0, 20.0));

        let mut page = page.showing(movable(card()).into());

        assert_eq!(place(&mut page), usual);
    }

    #[test]
    fn the_usual_place_is_the_place_in_a_container() {
        for (align_x, align_y, padding) in [
            (Horizontal::Center, Vertical::Center, Padding::new(16.0)),
            (Horizontal::Left, Vertical::Center, Padding::new(24.0)),
            (Horizontal::Center, Vertical::Top, Padding::ZERO.top(95.0)),
        ] {
            let frame = container(card())
                .width(Fill)
                .height(Fill)
                .align_x(align_x)
                .align_y(align_y)
                .padding(padding);
            let movable = movable(card())
                .align_x(align_x)
                .align_y(align_y)
                .padding(padding);

            assert_eq!(
                Page::new(movable.into()).bounds(CARD),
                Page::new(frame.into()).bounds(CARD)
            );
        }
    }
}
