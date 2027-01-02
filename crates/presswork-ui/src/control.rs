use std::borrow::Borrow;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::operation::Focusable;
use iced::advanced::widget::{Id, Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, overlay, renderer};
use iced::keyboard::key::Named;
use iced::keyboard::{self, Key};
use iced::mouse::{Button, Cursor, Interaction};
use iced::widget;
use iced::{Border, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

use crate::confirm::Confirms;
use crate::radius;
use crate::theme::colors;

/// The name of all controls, so that an operation can separate them from the text fields.
pub(crate) const CONTROL: &str = "control";
const RING: f32 = 2.0;

struct Control<'a, Message> {
    content: Element<'a, Message>,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Press,
    Choice,
}

#[derive(Default)]
struct State {
    focused: bool,
}

impl Focusable for State {
    fn is_focused(&self) -> bool {
        self.focused
    }

    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

/// Lets a person use a control with the keyboard. Space and Enter press a button or a check
/// box, and they open a list, as the arrow keys do. A control gets the focus only from an
/// operation such as [`crate::focus::step`], so a click shows no ring.
pub trait WithKeys<'a, Message> {
    fn with_keys(self) -> Element<'a, Message>;
}

impl<'a, Message: Clone + 'a> WithKeys<'a, Message> for widget::Button<'a, Message> {
    fn with_keys(self) -> Element<'a, Message> {
        control(self, Kind::Press)
    }
}

impl<'a, Message: 'a> WithKeys<'a, Message> for Confirms<'a, Message> {
    fn with_keys(self) -> Element<'a, Message> {
        control(self, Kind::Press)
    }
}

impl<'a, Message: 'a> WithKeys<'a, Message> for widget::Checkbox<'a, Message> {
    fn with_keys(self) -> Element<'a, Message> {
        control(self, Kind::Press)
    }
}

/// The choice changes only when the person selects an entry of the open list.
impl<'a, T, L, V, Message> WithKeys<'a, Message> for widget::PickList<'a, T, L, V, Message>
where
    T: Clone + ToString + PartialEq + 'a,
    L: Borrow<[T]> + 'a,
    V: Borrow<T> + 'a,
    Message: Clone + 'a,
{
    fn with_keys(self) -> Element<'a, Message> {
        control(self, Kind::Choice)
    }
}

fn control<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    kind: Kind,
) -> Element<'a, Message> {
    Element::new(Control {
        content: content.into(),
        kind,
    })
}

impl Kind {
    /// A key that has the same effect as a click.
    fn clicks(self, key: Named) -> bool {
        match key {
            Named::Enter | Named::Space => true,
            Named::ArrowDown | Named::ArrowUp => self == Self::Choice,
            _ => false,
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Control<'_, Message> {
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
        let bounds = layout.bounds();
        let state = tree.state.downcast_mut::<State>();
        let over = Cursor::Available(bounds.center());
        // A button without a message does not react to the pointer.
        let is_enabled = self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            over,
            &bounds,
            renderer,
        ) != Interaction::default();
        if is_enabled {
            operation.focusable(Some(&Id::new(CONTROL)), bounds, state);
        } else {
            state.focused = false;
        }
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let content = &mut tree.children[0];
        if state.focused {
            match event {
                Event::Mouse(mouse::Event::ButtonPressed(_)) => {
                    state.focused = false;
                    shell.request_redraw();
                }
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: Key::Named(key),
                    modifiers,
                    ..
                }) if modifiers.is_empty() && self.kind.clicks(*key) => {
                    let over = Cursor::Available(layout.bounds().center());
                    let mut send = |event: &Event| {
                        // A button ignores an event after one that is captured.
                        let mut messages = Vec::new();
                        let mut own = Shell::new(&mut messages);
                        self.content.as_widget_mut().update(
                            content, event, layout, over, renderer, clipboard, &mut own, viewport,
                        );
                        let is_used = own.is_event_captured();
                        shell.merge(own, |message| message);
                        is_used
                    };
                    // An open list uses the key itself.
                    if !send(event) {
                        send(&Event::Mouse(mouse::Event::ButtonPressed(Button::Left)));
                        send(&Event::Mouse(mouse::Event::ButtonReleased(Button::Left)));
                    }
                    shell.capture_event();
                    return;
                }
                _ => {}
            }
        }
        self.content.as_widget_mut().update(
            content, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> Interaction {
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
        cursor: Cursor,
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
        if !tree.state.downcast_ref::<State>().focused {
            return;
        }
        // The ring goes around the control, but the edge of a scroll area does not cut it.
        let around = layout.bounds().expand(2.0 * RING);
        if let Some(bounds) = around.intersection(viewport) {
            renderer.fill_quad(
                renderer::Quad {
                    bounds,
                    border: Border {
                        color: colors(theme).accent,
                        width: RING,
                        radius: (radius::MEDIUM + 2.0 * RING).into(),
                    },
                    ..renderer::Quad::default()
                },
                Color::TRANSPARENT,
            );
        }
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
    use iced::widget::{button, checkbox};

    use super::*;
    use crate::focus::{DIALOG, Step, step};
    use crate::testing::Page;
    use crate::widget::pick_list;

    fn key(key: Named, modifiers: Modifiers) -> Event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(key),
            modified_key: Key::Named(key),
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Enter),
            location: keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        })
    }

    fn dialog(control: Element<'static, String>) -> Page<String> {
        let mut page = Page::new(iced::widget::container(control).id(DIALOG).into());
        page.operate(step(Step::Next));
        page
    }

    #[test]
    fn space_and_enter_press_a_button() {
        let save = button("Save").on_press("saved".to_owned());
        let mut page = dialog(save.with_keys());

        assert_eq!(
            page.send(&[key(Named::Space, Modifiers::empty())]),
            ["saved"]
        );
        assert_eq!(
            page.send(&[key(Named::Enter, Modifiers::empty())]),
            ["saved"]
        );
        assert_eq!(page.send(&[key(Named::Enter, Modifiers::ALT)]), [""; 0]);
    }

    #[test]
    fn space_changes_a_check_box() {
        let guides = checkbox(false).on_toggle(|checked| checked.to_string());
        let mut page = dialog(guides.with_keys());

        assert_eq!(
            page.send(&[key(Named::Space, Modifiers::empty())]),
            ["true"]
        );
    }

    fn names() -> Page<String> {
        let names = ["one", "two", "three"].map(str::to_owned);
        let list = pick_list(names, Some("two".to_owned()), |name| name);
        dialog(list.with_keys())
    }

    #[test]
    fn each_key_opens_a_list_and_only_enter_changes_the_choice() {
        for opens in [Named::Enter, Named::Space, Named::ArrowDown, Named::ArrowUp] {
            let mut page = names();
            let mut press = |named| page.send(&[key(named, Modifiers::empty())]);

            assert_eq!(press(opens), [""; 0], "{opens:?}");
            assert_eq!(press(Named::ArrowDown), [""; 0], "{opens:?}");
            assert_eq!(press(Named::Enter), ["three"], "{opens:?}");
        }
    }

    #[test]
    fn escape_closes_a_list_and_it_opens_again() {
        let mut page = names();
        let mut press = |named| page.send(&[key(named, Modifiers::empty())]);
        press(Named::Enter);
        press(Named::Escape);

        assert_eq!(press(Named::ArrowUp), [""; 0]);
        assert_eq!(press(Named::ArrowUp), [""; 0]);
        assert_eq!(press(Named::Space), ["one"]);
    }

    #[test]
    fn a_button_without_the_focus_ignores_the_keys() {
        let save = button("Save").on_press("saved".to_owned());
        let mut page = Page::new(save.with_keys());

        assert_eq!(page.send(&[key(Named::Enter, Modifiers::empty())]), [""; 0]);
    }
}
