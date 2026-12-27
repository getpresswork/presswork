use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

struct PassBy<'a, Message> {
    content: Element<'a, Message>,
    passes: fn(&Event) -> bool,
}

/// The content does not get the events that pass. A text field writes each
/// character that it gets, also with Alt, and then the shortcut is lost.
pub fn pass_by<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    passes: fn(&Event) -> bool,
) -> Element<'a, Message> {
    Element::new(PassBy {
        content: content.into(),
        passes,
    })
}

impl<Message> Widget<Message, Theme, Renderer> for PassBy<'_, Message> {
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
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
        self.content.as_widget_mut().layout(tree, renderer, limits)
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
            .operate(tree, layout, renderer, operation);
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
        if (self.passes)(event) {
            return;
        }
        self.content.as_widget_mut().update(
            tree, event, layout, cursor, renderer, clipboard, shell, viewport,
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
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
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
        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
    }
}

#[cfg(test)]
mod tests {
    use crate::widget::text_input;
    use iced::keyboard::{self, Key, Location, Modifiers, key};
    use iced_test::simulator;

    use super::*;

    fn digit(modifiers: Modifiers) -> Event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Character("5".into()),
            modified_key: Key::Character("5".into()),
            physical_key: key::Physical::Code(key::Code::Digit5),
            location: Location::Standard,
            modifiers,
            text: Some("5".into()),
            repeat: false,
        })
    }

    fn with_alt(event: &Event) -> bool {
        matches!(event, Event::Keyboard(keyboard::Event::KeyPressed { modifiers, .. })
            if modifiers.alt())
    }

    #[test]
    fn a_text_field_does_not_write_a_key_that_passes() {
        let field = text_input("Search", "").on_input(|text| text);
        let mut ui = simulator(pass_by(field, with_alt));
        ui.click("Search").unwrap();

        let status = ui.simulate([digit(Modifiers::ALT)]);
        assert_eq!(status, [iced::event::Status::Ignored]);
        ui.simulate([digit(Modifiers::empty())]);

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), ["5"]);
    }
}
