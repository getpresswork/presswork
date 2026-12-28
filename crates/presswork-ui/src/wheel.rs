use std::time::{Duration, Instant};

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::mouse::ScrollDelta;
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, keyboard, window};

use crate::entrance::motion;
use crate::keys::without_shortcut_text;

/// GTK moves its content 2.5 times as far as the fingers on the touchpad.
/// Other systems give the distance with their own factor.
pub const TOUCHPAD: f32 = if cfg!(target_os = "linux") { 2.5 } else { 1.0 };
/// The friction of GTK for content that moves on after a swipe.
const FRICTION: f32 = 4.0;
/// Only the movement of this time before the end of a swipe gives its speed.
const SWIPE: Duration = Duration::from_millis(150);
/// The time in which about two thirds of a step pass.
const GLIDE: f32 = 0.04;
const FRAME: Duration = Duration::from_millis(16);
const LEAST_DISTANCE: f32 = 0.5;
const LEAST_SPEED: f32 = 30.0;

struct Wheel<'a, Message> {
    content: Element<'a, Message>,
    motion: bool,
    lifts: bool,
}

/// The wheel and the touchpad move the content as far as in other
/// applications of the system, and the content glides there.
pub fn wheel<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    Element::new(Wheel {
        content: content.into(),
        motion: motion(),
        lifts: cfg!(target_os = "linux"),
    })
}

/// The distance for one step of the wheel, as in GTK.
fn step(height: f32) -> f32 {
    height.max(1.0).powf(2.0 / 3.0)
}

fn length(vector: Vector) -> f32 {
    vector.x.hypot(vector.y)
}

#[derive(Debug, Default)]
struct Roll {
    left: Vector,
    speed: Vector,
    swipe: Vec<(Instant, Vector)>,
    seen: Option<Instant>,
}

impl Roll {
    fn is_moving(&self) -> bool {
        self.left != Vector::ZERO || self.speed != Vector::ZERO
    }

    fn turn(&mut self, distance: Vector) {
        self.speed = Vector::ZERO;
        self.swipe.clear();
        self.left += distance;
    }

    fn pull(&mut self, distance: Vector, now: Instant) {
        self.left = Vector::ZERO;
        self.speed = Vector::ZERO;
        self.seen = None;
        self.forget_before(now);
        self.swipe.push((now, distance));
    }

    fn lift(&mut self, now: Instant) {
        self.forget_before(now);
        let Some((first, _)) = self.swipe.first() else {
            return;
        };
        let time = now.saturating_duration_since(*first).max(FRAME);
        let distance = self
            .swipe
            .iter()
            .skip(1)
            .fold(Vector::ZERO, |sum, (_, distance)| sum + *distance);
        self.speed = distance * (1.0 / time.as_secs_f32());
        self.seen = Some(now);
        self.swipe.clear();
        self.rest();
    }

    fn forget_before(&mut self, now: Instant) {
        self.swipe
            .retain(|(time, _)| now.saturating_duration_since(*time) <= SWIPE);
    }

    fn advance(&mut self, now: Instant) -> Vector {
        let passed = self
            .seen
            .map_or(FRAME, |seen| now.saturating_duration_since(seen))
            .as_secs_f32();
        self.seen = Some(now);
        let mut moved = self.left * (1.0 - (-passed / GLIDE).exp());
        self.left -= moved;
        if length(self.left) < LEAST_DISTANCE {
            moved += self.left;
            self.left = Vector::ZERO;
        }
        let kept = (-FRICTION * passed).exp();
        moved += self.speed * ((1.0 - kept) / FRICTION);
        self.speed *= kept;
        self.rest();
        moved
    }

    fn rest(&mut self) {
        if length(self.speed) < LEAST_SPEED {
            self.speed = Vector::ZERO;
        }
        if !self.is_moving() {
            self.seen = None;
        }
    }
}

struct State {
    roll: Roll,
    scale: f32,
    shift: bool,
}

impl State {
    /// The distance for a step of the wheel. With Shift, the content moves to
    /// the side. macOS changes the direction itself.
    fn distance(&self, x: f32, y: f32, height: f32) -> Vector {
        let (x, y) = if self.shift && !cfg!(target_os = "macos") {
            (y, x)
        } else {
            (x, y)
        };
        Vector::new(x, y) * step(height)
    }

    /// The events that the content gets for this event.
    fn events(&mut self, event: &Event, wheel: (bool, bool), height: f32) -> [Option<Event>; 2] {
        let (motion, lifts) = wheel;
        match event {
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: ScrollDelta::Lines { x, y },
            }) => {
                let distance = self.distance(*x, *y, height);
                if !motion {
                    return [Some(scrolled(distance)), None];
                }
                self.roll.turn(distance);
                [None, None]
            }
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: ScrollDelta::Pixels { x, y },
            }) if lifts => {
                let now = Instant::now();
                if *x == 0.0 && *y == 0.0 {
                    if motion {
                        self.roll.lift(now);
                    }
                    return [None, None];
                }
                let distance = Vector::new(*x, *y) * (TOUCHPAD / self.scale);
                self.roll.pull(distance, now);
                [Some(scrolled(distance)), None]
            }
            Event::Window(window::Event::RedrawRequested(now)) if self.roll.is_moving() => {
                let moved = self.roll.advance(*now);
                [Some(scrolled(moved)), Some(event.clone())]
            }
            Event::Window(window::Event::Rescaled(scale)) => {
                self.scale = scale.max(0.1);
                [Some(event.clone()), None]
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                self.shift = modifiers.shift();
                [Some(event.clone()), None]
            }
            Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::CursorLeft)
            | Event::Keyboard(keyboard::Event::KeyPressed { .. })
            | Event::Touch(_)
            | Event::Window(window::Event::Unfocused) => {
                self.roll = Roll::default();
                [Some(event.clone()), None]
            }
            _ => [Some(event.clone()), None],
        }
    }
}

fn scrolled(distance: Vector) -> Event {
    Event::Mouse(mouse::Event::WheelScrolled {
        delta: ScrollDelta::Pixels {
            x: distance.x,
            y: distance.y,
        },
    })
}

impl<Message> Widget<Message, Theme, Renderer> for Wheel<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            roll: Roll::default(),
            scale: 1.0,
            shift: false,
        })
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
        let is_behind_a_menu = cursor.position().is_none()
            && matches!(event, Event::Mouse(mouse::Event::WheelScrolled { .. }));
        let events = if let Some(key) = without_shortcut_text(event) {
            [Some(key), None]
        } else if is_behind_a_menu {
            [Some(event.clone()), None]
        } else {
            state.events(event, (self.motion, self.lifts), layout.bounds().height)
        };
        if state.roll.is_moving() {
            shell.request_redraw();
        }
        for event in events.iter().flatten() {
            // A widget ignores an event that comes after a captured event in
            // the same shell. Then the buttons do not get the event for the
            // frame, and they look disabled.
            let mut messages = Vec::new();
            let mut own = Shell::new(&mut messages);
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                layout,
                cursor,
                renderer,
                clipboard,
                &mut own,
                viewport,
            );
            shell.merge(own, |message| message);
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
    use std::cell::Cell;

    use iced::keyboard::Modifiers;
    use iced::widget::{button, column, scrollable, space};
    use iced::{Point, Settings};
    use iced_test::Simulator;

    use super::*;

    const HEIGHT: f32 = 1000.0;

    fn state() -> State {
        State {
            roll: Roll::default(),
            scale: 1.0,
            shift: false,
        }
    }

    fn wheel_event(delta: ScrollDelta) -> Event {
        Event::Mouse(mouse::Event::WheelScrolled { delta })
    }

    fn moved(events: &[Option<Event>; 2]) -> Option<(f32, f32)> {
        events.iter().flatten().find_map(|event| match event {
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: ScrollDelta::Pixels { x, y },
            }) => Some((x.round(), y.round())),
            _ => None,
        })
    }

    fn after(start: Instant, milliseconds: u64) -> Instant {
        start + Duration::from_millis(milliseconds)
    }

    fn whole(vector: Vector) -> (f32, f32) {
        (vector.x.round(), vector.y.round())
    }

    #[test]
    fn a_step_moves_the_content_as_far_as_in_gtk() {
        let down = wheel_event(ScrollDelta::Lines { x: 0.0, y: -1.0 });

        let events = state().events(&down, (false, false), HEIGHT);

        assert_eq!(moved(&events), Some((0.0, -100.0)));
    }

    #[test]
    fn a_step_with_shift_moves_the_content_to_the_side() {
        let mut state = state();
        let shift = Event::Keyboard(keyboard::Event::ModifiersChanged(Modifiers::SHIFT));
        let _ = state.events(&shift, (false, false), HEIGHT);
        let turn = if cfg!(target_os = "macos") {
            ScrollDelta::Lines { x: -1.0, y: 0.0 }
        } else {
            ScrollDelta::Lines { x: 0.0, y: -1.0 }
        };

        let events = state.events(&wheel_event(turn), (false, false), HEIGHT);

        assert_eq!(moved(&events), Some((-100.0, 0.0)));
    }

    #[test]
    fn a_step_glides_to_its_whole_distance() {
        let mut roll = Roll::default();
        let start = Instant::now();
        roll.turn(Vector::new(0.0, -100.0));

        let first = roll.advance(start);
        let mut all = first;
        for frame in 1..30 {
            all += roll.advance(after(start, frame * 16));
        }

        assert_eq!(whole(first), (0.0, -33.0));
        assert_eq!(whole(all), (0.0, -100.0));
        assert!(!roll.is_moving());
    }

    #[test]
    fn a_slow_computer_gets_to_the_end_in_the_same_time() {
        let mut roll = Roll::default();
        let start = Instant::now();
        roll.turn(Vector::new(0.0, -100.0));

        let _ = roll.advance(start);
        let _ = roll.advance(after(start, 250));

        assert!(!roll.is_moving());
    }

    #[test]
    fn fingers_on_the_touchpad_move_the_content_as_far_as_in_other_applications() {
        let swipe = wheel_event(ScrollDelta::Pixels { x: 0.0, y: -10.0 });
        let mut plain = state();
        let mut fine = state();
        let rescaled = Event::Window(window::Event::Rescaled(2.0));
        let _ = fine.events(&rescaled, (false, true), HEIGHT);

        let events = plain.events(&swipe, (false, true), HEIGHT);
        let fine = fine.events(&swipe, (false, true), HEIGHT);

        assert_eq!(moved(&events), Some((0.0, (-10.0 * TOUCHPAD).round())));
        assert_eq!(moved(&fine), Some((0.0, (-5.0 * TOUCHPAD).round())));
    }

    #[test]
    fn the_content_moves_on_after_a_swipe_and_stops() {
        let mut roll = Roll::default();
        let start = Instant::now();
        for frame in 0..=10 {
            roll.pull(Vector::new(0.0, -10.0), after(start, frame * 10));
        }
        roll.lift(after(start, 100));

        let mut all = Vector::ZERO;
        for frame in 1..200 {
            all += roll.advance(after(start, 100 + frame * 16));
        }

        assert_eq!(whole(all), (0.0, -243.0));
        assert!(!roll.is_moving());
    }

    #[test]
    fn the_content_stays_if_the_fingers_rest_before_they_lift() {
        let mut roll = Roll::default();
        let start = Instant::now();
        roll.pull(Vector::new(0.0, -40.0), start);
        roll.pull(Vector::new(0.0, -40.0), after(start, 10));

        roll.lift(after(start, 400));

        assert!(!roll.is_moving());
    }

    #[test]
    fn a_click_stops_the_content() {
        let mut state = state();
        state.roll.turn(Vector::new(0.0, -100.0));
        let press = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));

        let events = state.events(&press, (true, true), HEIGHT);

        assert!(!state.roll.is_moving());
        assert_eq!(events, [Some(press), None]);
    }

    #[test]
    fn a_list_in_the_window_gets_the_distance() {
        let list = scrollable(space().width(100.0).height(5000.0))
            .on_scroll(|viewport| viewport.absolute_offset().y.round());
        let size = Size::new(200.0, HEIGHT);
        let mut ui = Simulator::with_size(Settings::default(), size, wheel(list));
        ui.point_at(Point::new(50.0, 50.0));

        let _ = ui.simulate([wheel_event(ScrollDelta::Lines { x: 0.0, y: -2.0 })]);

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), [200.0]);
    }

    #[test]
    fn a_button_does_not_look_disabled_while_the_content_glides() {
        let seen = Cell::new(None);
        let list = scrollable(space().width(100.0).height(5000.0)).height(500.0);
        let button = button("Save").on_press(()).style(|theme, status| {
            seen.set(Some(status));
            button::primary(theme, status)
        });
        let content = Element::new(Wheel {
            content: column![list, button].into(),
            motion: true,
            lifts: false,
        });
        let size = Size::new(200.0, HEIGHT);
        let mut ui = Simulator::with_size(Settings::default(), size, content);
        ui.point_at(Point::new(50.0, 50.0));

        let _ = ui.simulate([wheel_event(ScrollDelta::Lines { x: 0.0, y: -2.0 })]);
        let _ = ui.snapshot(&Theme::Light).unwrap();

        assert_eq!(seen.get(), Some(button::Status::Active));
    }
}
