use std::ops::RangeInclusive;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::mouse::ScrollDelta;
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, keyboard};

/// A person can make the pages as small as this, in percent.
const SMALLEST: u16 = 25;
const LARGEST: u16 = 400;
/// The change of the size for one step of the wheel.
const STEP: f32 = 0.1;
/// This distance of a touchpad changes the size by the factor `e`, as in browsers.
const DISTANCE: f32 = 100.0;
/// A smaller change waits for the next movement of the fingers.
const LEAST: f32 = 0.02;

struct Zoom<'a, Message> {
    content: Element<'a, Message>,
    on_zoom: Box<dyn Fn(f32) -> Message + 'a>,
}

#[derive(Default)]
struct State {
    active: bool,
    /// The change that is not in a message yet, as a logarithm.
    rest: f32,
}

/// The wheel with Ctrl (Cmd on macOS) and a pinch on the touchpad change the size of the
/// content. The message gets the factor.
pub fn zoom<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    on_zoom: impl Fn(f32) -> Message + 'a,
) -> Element<'a, Message> {
    Element::new(Zoom {
        content: content.into(),
        on_zoom: Box::new(on_zoom),
    })
}

/// The new size in percent. Each factor changes it by one point or more.
#[must_use]
pub fn percent(current: f32, factor: f32) -> u16 {
    let wanted = current * factor;
    let mut sizes: RangeInclusive<u16> = SMALLEST..=LARGEST;
    if factor > 1.0 {
        let next = wanted.max(current + 1.0);
        sizes
            .find(|size| f32::from(*size) >= next - 0.5)
            .unwrap_or(LARGEST)
    } else {
        let next = wanted.min(current - 1.0);
        sizes
            .rev()
            .find(|size| f32::from(*size) <= next + 0.5)
            .unwrap_or(SMALLEST)
    }
}

impl State {
    /// The factor for this step, when the change is large enough to show.
    fn turn(&mut self, delta: ScrollDelta) -> Option<f32> {
        self.rest += match delta {
            ScrollDelta::Lines { y, .. } => y * STEP,
            ScrollDelta::Pixels { y, .. } => y / DISTANCE,
        };
        (self.rest.abs() >= LEAST).then(|| std::mem::take(&mut self.rest).exp())
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Zoom<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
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
        let state = tree.state.downcast_mut::<State>();
        match event {
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                state.active = modifiers.command();
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta })
                if state.active && cursor.is_over(layout.bounds()) =>
            {
                if let Some(factor) = state.turn(*delta) {
                    shell.publish((self.on_zoom)(factor));
                }
                shell.capture_event();
                return;
            }
            _ => {}
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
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
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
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
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

#[cfg(test)]
mod tests {
    use iced::keyboard::Modifiers;
    use iced::widget::{scrollable, space};
    use iced::{Point, Settings};
    use iced_test::Simulator;

    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    enum Message {
        Zoom(f32),
        Scrolled,
    }

    fn messages(modifiers: Modifiers, deltas: &[ScrollDelta]) -> Vec<Message> {
        let pages =
            scrollable(space().width(200.0).height(2000.0)).on_scroll(|_| Message::Scrolled);
        let mut ui = Simulator::with_size(
            Settings::default(),
            Size::new(200.0, 200.0),
            zoom(pages, Message::Zoom),
        );
        ui.point_at(Point::new(50.0, 50.0));
        let turns = deltas
            .iter()
            .map(|delta| Event::Mouse(mouse::Event::WheelScrolled { delta: *delta }));
        let _ = ui.simulate(
            std::iter::once(Event::Keyboard(keyboard::Event::ModifiersChanged(
                modifiers,
            )))
            .chain(turns),
        );
        ui.into_messages().collect()
    }

    fn fingers(y: f32) -> ScrollDelta {
        ScrollDelta::Pixels { x: 0.0, y }
    }

    #[test]
    fn the_wheel_with_the_command_key_zooms_and_does_not_scroll() {
        let step = ScrollDelta::Lines { x: 0.0, y: 1.0 };

        assert_eq!(
            messages(Modifiers::COMMAND, &[step]),
            [Message::Zoom(STEP.exp())]
        );
    }

    #[test]
    fn the_wheel_without_a_key_scrolls() {
        let step = ScrollDelta::Lines { x: 0.0, y: -1.0 };

        assert_eq!(messages(Modifiers::empty(), &[step]), [Message::Scrolled]);
    }

    #[test]
    fn small_movements_of_the_fingers_add_up() {
        let sent = messages(Modifiers::COMMAND, &[fingers(1.5), fingers(1.5)]);

        assert_eq!(sent, [Message::Zoom(0.03_f32.exp())]);
    }

    #[test]
    fn a_factor_changes_the_size_by_one_point_or_more() {
        assert_eq!(percent(100.0, 1.25), 125);
        assert_eq!(percent(100.0, 0.8), 80);
        assert_eq!(percent(30.0, 1.001), 31);
        assert_eq!(percent(30.0, 0.999), 29);
    }

    #[test]
    fn a_size_stays_in_its_limits() {
        assert_eq!(percent(390.0, 2.0), LARGEST);
        assert_eq!(percent(26.0, 0.1), SMALLEST);
        assert_eq!(percent(400.0, 1.1), LARGEST);
        assert_eq!(percent(25.0, 0.9), SMALLEST);
    }
}
