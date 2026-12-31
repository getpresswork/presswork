use std::time::{Duration, Instant};

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::mouse::ScrollDelta;
use iced::{
    Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, keyboard, window,
};

use crate::entrance::motion;

/// GTK moves its content 2.5 times as far as the fingers on the touchpad.
/// Other systems give the distance with their own factor.
pub const TOUCHPAD: f32 = if cfg!(target_os = "linux") { 2.5 } else { 1.0 };
/// The friction of GTK for content that moves on after a swipe.
const FRICTION: f32 = 4.0;
/// Only the movement of this time before the end of a swipe gives its speed.
const SWIPE: Duration = Duration::from_millis(150);
/// The stiffness of the spring that pulls the content to the end of a step. The
/// content gets there in about 0.15 seconds, without a jerk at the start.
const SPRING: f32 = 36.0;
const FRAME: Duration = Duration::from_millis(16);
/// The time of a frame is not exact. A difference up to this part of the usual
/// time does not change the movement.
const JITTER: f32 = 0.35;
/// A scroll ends when no event of the wheel comes for this time.
const REST: Duration = Duration::from_millis(200);
const LEAST_DISTANCE: f32 = 0.5;
const LEAST_SPEED: f32 = 30.0;

struct Wheel<'a, Message> {
    content: Element<'a, Message>,
    motion: bool,
    lifts: bool,
}

/// The wheel and the touchpad move the content as far as in other
/// applications of the system, and the content glides there. On macOS, a click
/// with the Control key is a right-click.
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

fn is_opposite(one: Vector, other: Vector) -> bool {
    one.x * other.x + one.y * other.y < 0.0
}

#[derive(Debug, Default)]
struct Roll {
    /// The rest of the steps of the wheel.
    left: Vector,
    speed: Vector,
    swipe: Vec<(Instant, Vector)>,
    seen: Option<Instant>,
    /// The usual time between two frames, in seconds.
    frame: f32,
}

impl Roll {
    fn is_moving(&self) -> bool {
        self.left != Vector::ZERO || self.speed != Vector::ZERO
    }

    fn turn(&mut self, distance: Vector) {
        self.swipe.clear();
        if self.left == Vector::ZERO || is_opposite(self.left, distance) {
            self.left = Vector::ZERO;
            self.speed = Vector::ZERO;
        }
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

    /// The time since the last frame. The frames come at a regular rate, but the
    /// program sees them a little early or late.
    fn passed(&mut self, now: Instant) -> f32 {
        let Some(seen) = self.seen.replace(now) else {
            if self.frame == 0.0 {
                self.frame = FRAME.as_secs_f32();
            }
            return self.frame;
        };
        let passed = now.saturating_duration_since(seen).as_secs_f32();
        if (passed - self.frame).abs() > self.frame * JITTER {
            self.frame = passed.min(0.05);
            return passed;
        }
        self.frame += (passed - self.frame) * 0.1;
        self.frame
    }

    fn advance(&mut self, now: Instant) -> Vector {
        let passed = self.passed(now);
        let moved = if self.left == Vector::ZERO {
            let kept = (-FRICTION * passed).exp();
            let moved = self.speed * ((1.0 - kept) / FRICTION);
            self.speed *= kept;
            moved
        } else {
            self.follow_spring(passed)
        };
        self.rest();
        moved
    }

    /// The movement of a spring that does not swing. Its speed changes without a
    /// jump, also when the next step comes before the end of this one.
    fn follow_spring(&mut self, passed: f32) -> Vector {
        let before = self.left;
        let kept = (-SPRING * passed).exp();
        let pull = self.speed - before * SPRING;
        self.left = (before - pull * passed) * kept;
        self.speed = (self.speed - pull * (SPRING * passed)) * kept;
        if length(self.left) < LEAST_DISTANCE && length(self.speed) < LEAST_SPEED {
            self.left = Vector::ZERO;
            self.speed = Vector::ZERO;
        }
        before - self.left
    }

    fn rest(&mut self) {
        if self.left == Vector::ZERO && length(self.speed) < LEAST_SPEED {
            self.speed = Vector::ZERO;
        }
        if !self.is_moving() {
            self.seen = None;
        }
    }
}

/// The place where a scroll started. It stays with this place until it ends,
/// also when the pointer moves to a different pane.
#[derive(Debug, Clone, Copy)]
struct Hold {
    place: Point,
    last: Instant,
    lifted: bool,
}

struct State {
    roll: Roll,
    hold: Option<Hold>,
    /// The part of a pixel that the content did not move yet.
    rest: Vector,
    scale: f32,
    keys: keyboard::Modifiers,
    /// The left button went down as the right button.
    is_right: bool,
}

impl State {
    fn new() -> Self {
        Self {
            roll: Roll::default(),
            hold: None,
            rest: Vector::ZERO,
            scale: 1.0,
            keys: keyboard::Modifiers::empty(),
            is_right: false,
        }
    }

    /// The place that gets this event of the wheel.
    fn place(&mut self, pointer: Point, delta: ScrollDelta, now: Instant) -> Point {
        let lifted = matches!(delta, ScrollDelta::Pixels { x: 0.0, y: 0.0 });
        let place = match self.hold {
            Some(hold)
                if lifted || !hold.lifted && now.saturating_duration_since(hold.last) <= REST =>
            {
                hold.place
            }
            Some(hold) if hold.place != pointer => {
                self.stop();
                pointer
            }
            _ => pointer,
        };
        self.hold = Some(Hold {
            place,
            last: now,
            lifted,
        });
        place
    }

    fn stop(&mut self) {
        self.roll = Roll::default();
        self.hold = None;
    }

    /// The event for this distance in whole pixels of the screen. Text and pages
    /// between two pixels are not sharp and seem to shake.
    fn scrolled(&mut self, distance: Vector) -> Option<Event> {
        let all = (distance + self.rest) * self.scale;
        let whole = Vector::new(all.x.round(), all.y.round()) * (1.0 / self.scale);
        self.rest = distance + self.rest - whole;
        (whole != Vector::ZERO).then(|| scrolled(whole))
    }

    /// The distance for a step of the wheel. With Shift, the content moves to
    /// the side. macOS changes the direction itself.
    fn distance(&self, x: f32, y: f32, height: f32) -> Vector {
        let (x, y) = if self.keys.shift() && !cfg!(target_os = "macos") {
            (y, x)
        } else {
            (x, y)
        };
        Vector::new(x, y) * step(height)
    }

    /// The event of the right button for a click with the Control key.
    fn right_click(&mut self, event: &Event) -> Option<Event> {
        let event = match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if self.keys.control() =>
            {
                self.is_right = true;
                mouse::Event::ButtonPressed(mouse::Button::Right)
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if std::mem::take(&mut self.is_right) =>
            {
                mouse::Event::ButtonReleased(mouse::Button::Right)
            }
            _ => return None,
        };
        Some(Event::Mouse(event))
    }

    /// The events that the content gets for this event.
    fn events(
        &mut self,
        event: &Event,
        wheel: (bool, bool),
        height: f32,
        now: Instant,
    ) -> [Option<Event>; 2] {
        let (motion, lifts) = wheel;
        match event {
            // The wheel changes the zoom, and nothing glides.
            Event::Mouse(mouse::Event::WheelScrolled { .. }) if self.keys.command() => {
                [Some(event.clone()), None]
            }
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: ScrollDelta::Lines { x, y },
            }) => {
                let distance = self.distance(*x, *y, height);
                if !motion {
                    return [self.scrolled(distance), None];
                }
                self.roll.turn(distance);
                [None, None]
            }
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: ScrollDelta::Pixels { x, y },
            }) if lifts => {
                if *x == 0.0 && *y == 0.0 {
                    if motion {
                        self.roll.lift(now);
                    }
                    return [None, None];
                }
                let distance = Vector::new(*x, *y) * (TOUCHPAD / self.scale);
                self.roll.pull(distance, now);
                [self.scrolled(distance), None]
            }
            Event::Window(window::Event::RedrawRequested(now)) if self.roll.is_moving() => {
                let moved = self.roll.advance(*now);
                [self.scrolled(moved), Some(event.clone())]
            }
            Event::Window(window::Event::Rescaled(scale)) => {
                self.scale = scale.max(0.1);
                [Some(event.clone()), None]
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                self.keys = *modifiers;
                [Some(event.clone()), None]
            }
            Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::CursorLeft)
            | Event::Keyboard(keyboard::Event::KeyPressed { .. })
            | Event::Touch(_)
            | Event::Window(window::Event::Unfocused) => {
                self.stop();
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
        tree::State::new(State::new())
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
        let right_click = if cfg!(target_os = "macos") {
            state.right_click(event)
        } else {
            None
        };
        let event = right_click.as_ref().unwrap_or(event);
        let now = Instant::now();
        let mut is_behind_a_menu = false;
        if let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event {
            match cursor.position() {
                Some(pointer) => {
                    state.place(pointer, *delta, now);
                }
                None => is_behind_a_menu = true,
            }
        }
        let events = if is_behind_a_menu {
            [Some(event.clone()), None]
        } else {
            let height = layout.bounds().height;
            state.events(event, (self.motion, self.lifts), height, now)
        };
        let held = state
            .hold
            .filter(|_| cursor.position().is_some())
            .map_or(cursor, |hold| mouse::Cursor::Available(hold.place));
        if state.roll.is_moving() {
            shell.request_redraw();
        }
        for event in events.iter().flatten() {
            let cursor = match event {
                Event::Mouse(mouse::Event::WheelScrolled { .. }) => held,
                _ => cursor,
            };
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

    use iced::Settings;
    use iced::keyboard::Modifiers;
    use iced::widget::{button, column, row, scrollable, space};
    use iced_test::Simulator;

    use super::*;

    const HEIGHT: f32 = 1000.0;

    fn state() -> State {
        State::new()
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

        let events = state().events(&down, (false, false), HEIGHT, Instant::now());

        assert_eq!(moved(&events), Some((0.0, -100.0)));
    }

    #[test]
    fn a_step_with_shift_moves_the_content_to_the_side() {
        let mut state = state();
        let shift = Event::Keyboard(keyboard::Event::ModifiersChanged(Modifiers::SHIFT));
        let _ = state.events(&shift, (false, false), HEIGHT, Instant::now());
        let turn = if cfg!(target_os = "macos") {
            ScrollDelta::Lines { x: -1.0, y: 0.0 }
        } else {
            ScrollDelta::Lines { x: 0.0, y: -1.0 }
        };

        let events = state.events(&wheel_event(turn), (false, false), HEIGHT, Instant::now());

        assert_eq!(moved(&events), Some((-100.0, 0.0)));
    }

    #[test]
    fn a_click_with_the_control_key_is_a_right_click() {
        let pressed = |button| Event::Mouse(mouse::Event::ButtonPressed(button));
        let released = |button| Event::Mouse(mouse::Event::ButtonReleased(button));
        let (left, right) = (mouse::Button::Left, mouse::Button::Right);
        let keys = |keys| Event::Keyboard(keyboard::Event::ModifiersChanged(keys));
        let mut state = state();
        let hold = |state: &mut State, modifiers| {
            let _ = state.events(&keys(modifiers), (false, false), HEIGHT, Instant::now());
        };

        assert_eq!(state.right_click(&pressed(left)), None);
        hold(&mut state, Modifiers::CTRL);
        assert_eq!(state.right_click(&pressed(left)), Some(pressed(right)));
        hold(&mut state, Modifiers::empty());
        assert_eq!(state.right_click(&released(left)), Some(released(right)));
        assert_eq!(state.right_click(&released(left)), None);
    }

    #[test]
    fn a_step_with_the_control_key_stays_a_step_for_the_zoom() {
        let mut state = state();
        let control = Event::Keyboard(keyboard::Event::ModifiersChanged(Modifiers::COMMAND));
        let _ = state.events(&control, (true, true), HEIGHT, Instant::now());
        let step = wheel_event(ScrollDelta::Lines { x: 0.0, y: 1.0 });

        let events = state.events(&step, (true, true), HEIGHT, Instant::now());

        assert_eq!(events, [Some(step), None]);
        assert!(!state.roll.is_moving());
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

        assert_eq!(whole(first), (0.0, -11.0));
        assert_eq!(whole(all), (0.0, -100.0));
        assert!(!roll.is_moving());
    }

    /// The movement in each frame, with a step of the wheel each `every` frames.
    fn frames(steps: usize, every: usize, time: impl Fn(u64) -> u64) -> Vec<f32> {
        let mut roll = Roll::default();
        let start = Instant::now();
        (0..steps * every + 20)
            .map(|frame| {
                if frame % every == 0 && frame < steps * every {
                    roll.turn(Vector::new(0.0, -100.0));
                }
                if !roll.is_moving() {
                    return 0.0;
                }
                -roll.advance(after(start, time(frame as u64))).y
            })
            .collect()
    }

    #[test]
    fn a_step_starts_and_ends_without_a_jerk() {
        let moved = frames(1, 1, |frame| frame * 16);

        let jerk = moved
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(moved[0], f32::max);

        assert!(jerk < 12.0, "{moved:?}");
    }

    #[test]
    fn steps_that_come_soon_after_each_other_become_one_movement() {
        let moved = frames(6, 6, |frame| frame * 16);

        let least = moved[6..36].iter().copied().fold(f32::MAX, f32::min);

        assert!(least > 5.0, "{moved:?}");
    }

    #[test]
    fn frames_that_come_early_or_late_do_not_change_the_movement() {
        let even = frames(1, 1, |frame| frame * 16);
        let shaky = frames(1, 1, |frame| {
            frame * 16
                + match frame % 4 {
                    1 => 4,
                    2 => 1,
                    3 => 3,
                    _ => 0,
                }
        });

        for (even, shaky) in even.iter().zip(&shaky) {
            assert!((even - shaky).abs() < 1.5, "{even} {shaky}");
        }
    }

    #[test]
    fn a_step_in_the_other_direction_starts_at_once() {
        let mut roll = Roll::default();
        let start = Instant::now();
        roll.turn(Vector::new(0.0, -100.0));
        let _ = roll.advance(start);

        roll.turn(Vector::new(0.0, 100.0));

        assert!(roll.advance(after(start, 16)).y > 0.0);
    }

    #[test]
    fn the_content_moves_in_whole_pixels_and_loses_no_part() {
        let mut state = state();
        state.scale = 2.0;

        let moved: Vec<_> = (0..4)
            .map(|_| state.scrolled(Vector::new(0.0, 0.3)))
            .collect();

        let half = Some(scrolled(Vector::new(0.0, 0.5)));
        assert_eq!(moved, [half.clone(), None, half, None]);
    }

    #[test]
    fn a_scroll_belongs_to_the_place_where_it_started_until_it_ends() {
        let mut state = state();
        let (text, page) = (Point::new(50.0, 50.0), Point::new(150.0, 50.0));
        let start = Instant::now();
        let step = ScrollDelta::Lines { x: 0.0, y: -1.0 };
        let _ = state.place(text, step, start);

        assert_eq!(state.place(page, step, after(start, 150)), text);
        assert_eq!(state.place(page, step, after(start, 300)), text);
        assert_eq!(state.place(page, step, after(start, 600)), page);
    }

    #[test]
    fn a_new_swipe_in_a_different_place_stops_the_first_one() {
        let mut state = state();
        let (text, page) = (Point::new(50.0, 50.0), Point::new(150.0, 50.0));
        let start = Instant::now();
        let swipe = ScrollDelta::Pixels { x: 0.0, y: -10.0 };
        let lift = ScrollDelta::Pixels { x: 0.0, y: 0.0 };
        let _ = state.place(text, swipe, start);
        assert_eq!(state.place(page, lift, after(start, 10)), text);
        state.roll.speed = Vector::new(0.0, -900.0);

        assert_eq!(state.place(page, swipe, after(start, 50)), page);

        assert!(!state.roll.is_moving());
    }

    #[test]
    fn the_glide_stays_in_its_list_when_the_pointer_moves_to_the_next_list() {
        let list = |name: &'static str| {
            scrollable(space().width(100.0).height(5000.0))
                .height(500.0)
                .on_scroll(move |viewport| (name, viewport.absolute_offset().y > 0.0))
        };
        let content = Element::new(Wheel {
            content: row![list("text"), list("pages")].into(),
            motion: true,
            lifts: false,
        });
        let size = Size::new(400.0, HEIGHT);
        let mut ui = Simulator::with_size(Settings::default(), size, content);
        ui.point_at(Point::new(50.0, 50.0));
        let _ = ui.simulate([wheel_event(ScrollDelta::Lines { x: 0.0, y: -2.0 })]);

        ui.point_at(Point::new(150.0, 50.0));
        let start = Instant::now();
        let _ =
            ui.simulate((0..5).map(|frame| {
                Event::Window(window::Event::RedrawRequested(after(start, frame * 16)))
            }));

        let moved: Vec<_> = ui
            .into_messages()
            .filter_map(|(name, is_away)| is_away.then_some(name))
            .collect();
        assert!(moved.len() > 1);
        assert!(moved.iter().all(|name| *name == "text"), "{moved:?}");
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
        let _ = fine.events(&rescaled, (false, true), HEIGHT, Instant::now());

        let events = plain.events(&swipe, (false, true), HEIGHT, Instant::now());
        let fine = fine.events(&swipe, (false, true), HEIGHT, Instant::now());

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

        let events = state.events(&press, (true, true), HEIGHT, Instant::now());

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
