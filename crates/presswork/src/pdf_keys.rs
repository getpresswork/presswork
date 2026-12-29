//! The keys and the zoom with the wheel in the PDF reader.

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::keyboard::{self, Modifiers, key::Named};
use iced::mouse::ScrollDelta;
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, touch};

/// The distance on a touchpad that is one step of the zoom.
const PIXELS_OF_A_STEP: f32 = 60.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReaderKey {
    Up,
    Down,
    PageUp,
    PageDown,
    Start,
    End,
    Find,
    ZoomIn,
    ZoomOut,
    FitWidth,
    Back,
    Delete,
    Escape,
}

impl ReaderKey {
    fn of(event: &Event) -> Option<Self> {
        let Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            physical_key,
            modifiers,
            ..
        }) = event
        else {
            return None;
        };
        if modifiers.command() && !modifiers.alt() {
            return match key {
                keyboard::Key::Named(Named::Home) => Some(Self::Start),
                keyboard::Key::Named(Named::End) => Some(Self::End),
                _ => match key.to_latin(*physical_key) {
                    Some('f') => Some(Self::Find),
                    Some('+' | '=') => Some(Self::ZoomIn),
                    Some('-') => Some(Self::ZoomOut),
                    Some('0') => Some(Self::FitWidth),
                    _ => None,
                },
            };
        }
        let keyboard::Key::Named(named) = key else {
            return None;
        };
        if modifiers.alt() {
            return (*named == Named::ArrowLeft).then_some(Self::Back);
        }
        match named {
            Named::ArrowUp => Some(Self::Up),
            Named::ArrowDown => Some(Self::Down),
            Named::PageUp => Some(Self::PageUp),
            Named::Space if modifiers.shift() => Some(Self::PageUp),
            Named::PageDown | Named::Space => Some(Self::PageDown),
            Named::Home => Some(Self::Start),
            Named::End => Some(Self::End),
            Named::Delete => Some(Self::Delete),
            Named::Escape => Some(Self::Escape),
            _ => None,
        }
    }
}

struct ReaderKeys<'a, Message> {
    content: Element<'a, Message>,
    on_key: Box<dyn Fn(ReaderKey) -> Message + 'a>,
    starts_active: bool,
}

/// The keys operate after a click in the reader. A reader that fills the window has the
/// keys from the start.
pub(crate) fn reader_keys<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    starts_active: bool,
    on_key: impl Fn(ReaderKey) -> Message + 'a,
) -> Element<'a, Message> {
    Element::new(ReaderKeys {
        content: content.into(),
        on_key: Box::new(on_key),
        starts_active,
    })
}

struct Focus {
    active: bool,
    modifiers: Modifiers,
    turned: f32,
}

impl Focus {
    /// The zoom for this turn of the wheel.
    fn turn(&mut self, delta: ScrollDelta) -> Option<ReaderKey> {
        self.turned += match delta {
            ScrollDelta::Lines { y, .. } => y,
            ScrollDelta::Pixels { y, .. } => y / PIXELS_OF_A_STEP,
        };
        if self.turned.abs() < 1.0 {
            return None;
        }
        let step = if self.turned > 0.0 {
            ReaderKey::ZoomIn
        } else {
            ReaderKey::ZoomOut
        };
        self.turned = 0.0;
        Some(step)
    }
}

impl<Message> Widget<Message, Theme, Renderer> for ReaderKeys<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Focus>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Focus {
            active: self.starts_active,
            modifiers: Modifiers::empty(),
            turned: 0.0,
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
        let focus = tree.state.downcast_mut::<Focus>();
        if let Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) = event {
            focus.modifiers = *modifiers;
            focus.turned = 0.0;
        }
        if let Event::Mouse(mouse::Event::WheelScrolled { delta }) = event
            && focus.modifiers.command()
            && cursor.is_over(layout.bounds())
        {
            if let Some(zoom) = focus.turn(*delta) {
                shell.publish((self.on_key)(zoom));
            }
            shell.capture_event();
            return;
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
        let focus = tree.state.downcast_mut::<Focus>();
        if matches!(
            event,
            Event::Mouse(mouse::Event::ButtonPressed(_))
                | Event::Touch(touch::Event::FingerPressed { .. })
        ) {
            focus.active = cursor.is_over(layout.bounds());
            return;
        }
        if focus.active
            && !cursor.is_levitating()
            && !shell.is_event_captured()
            && let Some(key) = ReaderKey::of(event)
        {
            shell.publish((self.on_key)(key));
            shell.capture_event();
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
    use iced::Point;
    use iced::widget::space;
    use iced_test::simulator;

    use super::*;
    use crate::testing::key_press;

    const INSIDE: Point = Point::new(20.0, 20.0);

    fn sent(active: bool, place: Point, events: Vec<Event>) -> Vec<ReaderKey> {
        let content = space().width(200).height(100);
        let mut ui = simulator(reader_keys(content, active, |key| key));
        ui.point_at(place);
        let _ = ui.simulate(events);
        ui.into_messages().collect()
    }

    fn with(named: Named, modifiers: Modifiers) -> Event {
        let mut event = key_press(named);
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            modifiers: held, ..
        }) = &mut event
        {
            *held = modifiers;
        }
        event
    }

    fn letter(letter: &str, modifiers: Modifiers) -> Event {
        let mut event =
            simulator::press_key(keyboard::Key::Character(letter.into()), Some(letter.into()));
        if let Event::Keyboard(keyboard::Event::KeyPressed {
            modifiers: held, ..
        }) = &mut event
        {
            *held = modifiers;
        }
        event
    }

    fn turn(delta: ScrollDelta) -> Event {
        Event::Mouse(mouse::Event::WheelScrolled { delta })
    }

    #[test]
    fn the_keys_go_through_the_file() {
        for (event, key) in [
            (key_press(Named::PageDown), ReaderKey::PageDown),
            (key_press(Named::PageUp), ReaderKey::PageUp),
            (key_press(Named::Space), ReaderKey::PageDown),
            (with(Named::Space, Modifiers::SHIFT), ReaderKey::PageUp),
            (key_press(Named::Home), ReaderKey::Start),
            (with(Named::End, Modifiers::COMMAND), ReaderKey::End),
            (key_press(Named::ArrowDown), ReaderKey::Down),
            (key_press(Named::ArrowUp), ReaderKey::Up),
            (with(Named::ArrowLeft, Modifiers::ALT), ReaderKey::Back),
            (key_press(Named::Delete), ReaderKey::Delete),
            (key_press(Named::Escape), ReaderKey::Escape),
            (letter("f", Modifiers::COMMAND), ReaderKey::Find),
            (letter("+", Modifiers::COMMAND), ReaderKey::ZoomIn),
            (letter("=", Modifiers::COMMAND), ReaderKey::ZoomIn),
            (letter("-", Modifiers::COMMAND), ReaderKey::ZoomOut),
            (letter("0", Modifiers::COMMAND), ReaderKey::FitWidth),
        ] {
            assert_eq!(sent(true, INSIDE, vec![event.clone()]), [key], "{event:?}");
        }
        assert_eq!(
            sent(true, INSIDE, vec![letter("f", Modifiers::empty())]),
            []
        );
    }

    #[test]
    fn a_reader_beside_the_text_has_the_keys_after_a_click_in_it() {
        let keys = || vec![key_press(Named::PageDown)];
        let click_and_keys = || simulator::click().chain(keys()).collect::<Vec<_>>();

        assert_eq!(sent(false, INSIDE, keys()), []);
        assert_eq!(sent(false, INSIDE, click_and_keys()), [ReaderKey::PageDown]);
        assert_eq!(sent(true, Point::new(600.0, 400.0), click_and_keys()), []);
    }

    #[test]
    fn the_wheel_changes_the_zoom_only_with_the_control_key() {
        let held = Event::Keyboard(keyboard::Event::ModifiersChanged(Modifiers::COMMAND));
        let up = turn(ScrollDelta::Lines { x: 0.0, y: 1.0 });
        let swipe = turn(ScrollDelta::Pixels { x: 0.0, y: -40.0 });

        assert_eq!(sent(true, INSIDE, vec![up.clone()]), []);
        assert_eq!(
            sent(true, INSIDE, vec![held.clone(), up, swipe.clone()]),
            [ReaderKey::ZoomIn]
        );
        assert_eq!(
            sent(true, INSIDE, vec![held, swipe.clone(), swipe]),
            [ReaderKey::ZoomOut]
        );
    }
}
