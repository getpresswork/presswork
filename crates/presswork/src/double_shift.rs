use std::hash::Hash as _;
use std::time::{Duration, Instant};

use iced::advanced::subscription::{self, EventStream, Hasher, Recipe};
use iced::futures::StreamExt as _;
use iced::futures::stream::BoxStream;
use iced::keyboard::{self, key};
use iced::{Event, Subscription, mouse};

pub(crate) const LIMIT: Duration = Duration::from_millis(400);

#[derive(Debug, Default)]
pub(crate) struct DoubleShift {
    held: bool,
    tapped: Option<Instant>,
}

impl DoubleShift {
    pub(crate) fn see(&mut self, event: &Event, now: Instant) -> bool {
        match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) if is_shift(key) => {
                self.held = true;
            }
            Event::Keyboard(keyboard::Event::KeyReleased { key, .. }) if is_shift(key) => {
                return self.release(now);
            }
            Event::Keyboard(keyboard::Event::KeyPressed { .. })
            | Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::WheelScrolled { .. }) => {
                *self = Self::default();
            }
            _ => {}
        }
        false
    }

    fn release(&mut self, now: Instant) -> bool {
        let before = self.tapped.take();
        if !std::mem::take(&mut self.held) {
            return false;
        }
        if before.is_some_and(|before| now.duration_since(before) <= LIMIT) {
            return true;
        }
        self.tapped = Some(now);
        false
    }
}

fn is_shift(key: &keyboard::Key) -> bool {
    *key == keyboard::Key::Named(key::Named::Shift)
}

struct Taps;

impl Recipe for Taps {
    type Output = ();

    fn hash(&self, state: &mut Hasher) {
        std::any::TypeId::of::<Self>().hash(state);
    }

    fn stream(self: Box<Self>, input: EventStream) -> BoxStream<'static, ()> {
        let mut shift = DoubleShift::default();
        input
            .filter_map(move |event| {
                let tapped = match event {
                    subscription::Event::Interaction { event, .. } => {
                        shift.see(&event, Instant::now())
                    }
                    subscription::Event::SystemThemeChanged(_) => false,
                };
                std::future::ready(tapped.then_some(()))
            })
            .boxed()
    }
}

pub(crate) fn taps() -> Subscription<()> {
    subscription::from_recipe(Taps)
}

#[cfg(test)]
mod tests {
    use iced::futures::{executor, stream};
    use iced::keyboard::key::Named;
    use iced::{event, window};

    use super::*;

    fn pressed(key: Named) -> Event {
        crate::testing::key_press(key)
    }

    fn released(named: Named) -> Event {
        let key = keyboard::Key::Named(named);
        Event::Keyboard(keyboard::Event::KeyReleased {
            key: key.clone(),
            modified_key: key,
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
        })
    }

    fn tap() -> [Event; 2] {
        [pressed(Named::Shift), released(Named::Shift)]
    }

    fn opens(events: &[Event]) -> bool {
        let mut shift = DoubleShift::default();
        let now = Instant::now();
        let opened: Vec<bool> = events.iter().map(|event| shift.see(event, now)).collect();
        opened.contains(&true)
    }

    #[test]
    fn two_taps_of_shift_are_a_double_shift() {
        assert!(opens(&[tap(), tap()].concat()));
        assert!(!opens(&tap()));
    }

    #[test]
    fn capital_letters_with_a_new_shift_for_each_letter_are_not_a_double_shift() {
        let capital = [
            pressed(Named::Shift),
            pressed(Named::F20),
            released(Named::F20),
            released(Named::Shift),
        ];

        assert!(!opens(&[capital.clone(), capital.clone()].concat()));
        assert!(!opens(&[&capital[..], &tap()].concat()));
        assert!(!opens(&[&tap(), &capital[..]].concat()));
    }

    #[test]
    fn a_letter_that_is_released_late_is_not_a_double_shift() {
        let events = [
            pressed(Named::Shift),
            pressed(Named::F20),
            released(Named::Shift),
            pressed(Named::Shift),
            released(Named::F20),
            pressed(Named::F21),
            released(Named::Shift),
        ];

        assert!(!opens(&events));
    }

    #[test]
    fn a_key_or_a_click_between_the_taps_starts_again() {
        let click = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));

        for between in [pressed(Named::Space), click] {
            assert!(!opens(&[&tap()[..], &[between], &tap()].concat()));
        }
    }

    #[test]
    fn two_slow_taps_are_not_a_double_shift() {
        let mut shift = DoubleShift::default();
        let start = Instant::now();
        let late = start + LIMIT + Duration::from_millis(1);

        let opened: Vec<bool> = [(start, tap()), (late, tap()), (late, tap())]
            .iter()
            .flat_map(|(now, tap)| tap.iter().map(|event| (*now, event)))
            .map(|(now, event)| shift.see(event, now))
            .collect();

        assert_eq!(opened, [false, false, false, false, false, true]);
    }

    #[test]
    fn the_keys_that_a_text_field_uses_count_too() {
        let count = |status: event::Status, events: Vec<Event>| {
            let input = stream::iter(events.into_iter().map(move |event| {
                subscription::Event::Interaction {
                    window: window::Id::unique(),
                    event,
                    status,
                }
            }));
            executor::block_on(Box::new(Taps).stream(input.boxed()).count())
        };
        let typed = [&tap()[..], &[pressed(Named::F20)], &tap()].concat();

        assert_eq!(count(event::Status::Captured, typed), 0);
        assert_eq!(count(event::Status::Ignored, [tap(), tap()].concat()), 1);
    }
}
