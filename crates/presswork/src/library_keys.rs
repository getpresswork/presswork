use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::keyboard::{self, key::Named};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, touch};

const ROWS_OF_A_PAGE: isize = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Key {
    Move(isize),
    /// To the right in a tree, or to the left.
    Side(bool),
    Open,
    Escape,
    Words(String),
}

impl Key {
    fn of(event: &Event) -> Option<Self> {
        let Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modifiers,
            text,
            repeat,
            ..
        }) = event
        else {
            return None;
        };
        if modifiers.command() || modifiers.alt() {
            return None;
        }
        match key {
            keyboard::Key::Named(Named::ArrowUp) => Some(Self::Move(-1)),
            keyboard::Key::Named(Named::ArrowDown) => Some(Self::Move(1)),
            keyboard::Key::Named(Named::ArrowRight) => Some(Self::Side(true)),
            keyboard::Key::Named(Named::ArrowLeft) => Some(Self::Side(false)),
            keyboard::Key::Named(Named::PageUp) => Some(Self::Move(-ROWS_OF_A_PAGE)),
            keyboard::Key::Named(Named::PageDown) => Some(Self::Move(ROWS_OF_A_PAGE)),
            keyboard::Key::Named(Named::Enter) if !repeat => Some(Self::Open),
            keyboard::Key::Named(Named::Escape) => Some(Self::Escape),
            keyboard::Key::Character(_) => text.as_ref().map(|text| Self::Words(text.to_string())),
            _ => None,
        }
    }
}

pub(crate) struct Keys<'a, Message> {
    content: Element<'a, Message>,
    on_key: Box<dyn Fn(Key) -> Option<Message> + 'a>,
}

pub(crate) fn keys<'a, Message>(
    content: impl Into<Element<'a, Message>>,
    on_key: impl Fn(Key) -> Option<Message> + 'a,
) -> Keys<'a, Message> {
    Keys {
        content: content.into(),
        on_key: Box::new(on_key),
    }
}

#[derive(Default)]
struct Focus {
    active: bool,
}

impl<Message> Widget<Message, Theme, Renderer> for Keys<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Focus>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Focus::default())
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
            && let Some(key) = Key::of(event)
            && let Some(message) = (self.on_key)(key)
        {
            shell.publish(message);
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

impl<'a, Message: 'a> From<Keys<'a, Message>> for Element<'a, Message> {
    fn from(keys: Keys<'a, Message>) -> Self {
        Element::new(keys)
    }
}

#[cfg(test)]
mod tests {
    use iced::Point;
    use iced::widget::{column, container, space};
    use iced_test::simulator;
    use presswork_ui::widget::text_input;

    use super::*;
    use crate::testing::key_press;

    const INSIDE: Point = Point::new(20.0, 90.0);
    const FIELD: Point = Point::new(20.0, 10.0);
    const OUTSIDE: Point = Point::new(600.0, 400.0);

    fn sent(place: Point, events: impl IntoIterator<Item = Event>) -> Vec<Key> {
        let panel = container(column![
            text_input("Filter", "").on_input(|words| Key::Words(format!("typed {words}"))),
            space().height(80),
        ])
        .width(200);
        let mut ui = simulator(keys(panel, Some));
        ui.point_at(place);
        let _ = ui.simulate(simulator::click());
        let _ = ui.simulate(events);
        ui.into_messages().collect()
    }

    fn letter(letter: &str) -> Event {
        simulator::press_key(keyboard::Key::Character(letter.into()), Some(letter.into()))
    }

    #[test]
    fn the_keys_operate_after_a_click_in_the_panel() {
        let events = || {
            [
                key_press(Named::ArrowDown),
                key_press(Named::PageUp),
                key_press(Named::Enter),
                key_press(Named::Escape),
                letter("p"),
            ]
        };

        assert_eq!(
            sent(INSIDE, events()),
            [
                Key::Move(1),
                Key::Move(-ROWS_OF_A_PAGE),
                Key::Open,
                Key::Escape,
                Key::Words("p".to_owned()),
            ]
        );
        assert_eq!(sent(OUTSIDE, events()), []);
    }

    #[test]
    fn a_field_keeps_its_letters_and_gives_the_arrows_to_the_list() {
        let events = [letter("p"), key_press(Named::ArrowDown)];

        assert_eq!(
            sent(FIELD, events),
            [Key::Words("typed p".to_owned()), Key::Move(1)]
        );
    }

    #[test]
    fn a_shortcut_of_the_window_is_no_key_of_the_panel() {
        let Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key,
            location,
            text,
            repeat,
            ..
        }) = letter("s")
        else {
            panic!("a letter is a key press");
        };
        let shortcut = Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modified_key,
            physical_key,
            location,
            modifiers: keyboard::Modifiers::COMMAND,
            text,
            repeat,
        });

        assert_eq!(Key::of(&shortcut), None);
    }
}
