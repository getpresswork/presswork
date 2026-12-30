use std::ops::RangeInclusive;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay, text};
use iced::alignment::Horizontal;
use iced::keyboard::{self, key};
use iced::widget::text_input::{self, State as InputState};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, window};

use crate::field::{FieldMenu, text_input as text_field};
use crate::{font_size, space};

pub type FieldLook = fn(&Theme, text_input::Status) -> text_input::Style;

type Paragraph = <Renderer as text::Renderer>::Paragraph;

/// A field for a whole number, such as a size in percent.
///
/// The number counts when a person presses Enter or leaves the field. A number outside the
/// limits becomes the nearest limit. Escape, or text without a number, gives the number from
/// before.
pub fn number_field<'a, Message: 'a>(
    shown: String,
    limits: RangeInclusive<u16>,
    width: f32,
    look: FieldLook,
    on_number: impl Fn(u16) -> Message + 'a,
) -> Element<'a, Message> {
    Element::new(NumberField {
        input: field(&shown, width, look),
        shown,
        limits,
        width,
        look,
        on_number: Box::new(on_number),
    })
}

struct NumberField<'a, Message> {
    input: FieldMenu<'a, Edit>,
    shown: String,
    limits: RangeInclusive<u16>,
    width: f32,
    look: FieldLook,
    on_number: Box<dyn Fn(u16) -> Message + 'a>,
}

#[derive(Debug, Clone)]
enum Edit {
    Text(String),
    Enter,
}

#[derive(Debug, Default)]
struct State {
    draft: Option<String>,
    focused: bool,
    /// The press of the mouse that gave the focus to the field is not over.
    enters: bool,
}

fn field<'a>(value: &str, width: f32, look: FieldLook) -> FieldMenu<'a, Edit> {
    text_field("", value)
        .on_input(Edit::Text)
        .on_submit(Edit::Enter)
        .align_x(Horizontal::Center)
        .size(font_size::SMALL)
        .padding([space::XS, space::XS])
        .width(width)
        .style(look)
        .with_menu()
}

/// The number at the start of the text. A sign after it, such as %, does not matter.
fn number(text: &str, limits: &RangeInclusive<u16>) -> Option<u16> {
    let digits: String = text
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    if digits.is_empty() {
        return None;
    }
    let number = digits.parse().unwrap_or(u16::MAX);
    Some(number.clamp(*limits.start(), *limits.end()))
}

impl<Message> NumberField<'_, Message> {
    fn finish(&self, state: &mut State, shell: &mut Shell<'_, Message>) {
        let Some(draft) = state.draft.take() else {
            return;
        };
        shell.invalidate_layout();
        shell.request_redraw();
        if draft != self.shown
            && let Some(number) = number(&draft, &self.limits)
        {
            shell.publish((self.on_number)(number));
        }
    }
}

fn is_press(event: &Event) -> bool {
    matches!(
        event,
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
    )
}

fn is_release(event: &Event) -> bool {
    matches!(
        event,
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
    )
}

fn is_escape(event: &Event) -> bool {
    matches!(
        event,
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(key::Named::Escape),
            ..
        })
    )
}

impl<Message> Widget<Message, Theme, Renderer> for NumberField<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.input as &dyn Widget<Edit, Theme, Renderer>)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&[&self.input as &dyn Widget<Edit, Theme, Renderer>]);
    }

    fn size(&self) -> Size<Length> {
        Widget::<Edit, Theme, Renderer>::size(&self.input)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_ref::<State>();
        let value = state.draft.as_ref().unwrap_or(&self.shown);
        self.input = field(value, self.width, self.look);
        Widget::<Edit, Theme, Renderer>::layout(
            &mut self.input,
            &mut tree.children[0],
            renderer,
            limits,
        )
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
        let had_focus = state.focused;
        let mut edits = Vec::new();
        let mut inner = Shell::new(&mut edits);
        self.input.update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            &mut inner,
            viewport,
        );
        if inner.is_event_captured() {
            shell.capture_event();
        }
        if inner.is_layout_invalid() {
            shell.invalidate_layout();
        }
        shell.request_redraw_at(inner.redraw_request());
        shell.input_method_mut().merge(inner.input_method());

        if is_escape(event) && had_focus {
            state.draft = None;
            shell.invalidate_layout();
        }
        for edit in edits {
            match edit {
                Edit::Text(text) => {
                    state.draft = Some(text);
                    shell.invalidate_layout();
                }
                Edit::Enter => self.finish(state, shell),
            }
        }

        let input = tree.children[0].children[0]
            .state
            .downcast_mut::<InputState<Paragraph>>();
        state.focused = input.is_focused();
        if state.focused && !had_focus {
            state.enters = is_press(event);
        } else if state.enters && is_release(event) {
            state.enters = false;
            input.select_all();
            shell.request_redraw();
        } else if had_focus && !state.focused {
            self.finish(state, shell);
        }
        if had_focus != state.focused
            && !matches!(event, Event::Window(window::Event::RedrawRequested(_)))
        {
            shell.request_redraw();
        }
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
        Widget::<Edit, Theme, Renderer>::draw(
            &self.input,
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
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
        Widget::<Edit, Theme, Renderer>::mouse_interaction(
            &self.input,
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        _layout: Layout<'b>,
        _renderer: &Renderer,
        _viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let menu = self.input.menu(&mut tree.children[0], translation)?;
        Some(overlay::Element::new(Box::new(menu)))
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        Widget::<Edit, Theme, Renderer>::operate(
            &mut self.input,
            &mut tree.children[0],
            layout,
            renderer,
            operation,
        );
    }
}

#[cfg(test)]
mod tests {
    use iced::keyboard::key::Named;
    use iced_test::{Simulator, simulator};

    use super::*;
    use crate::style;

    fn page<'a>() -> Simulator<'a, u16> {
        simulator(iced::widget::column![
            number_field("110%".to_owned(), 75..=200, 60.0, style::field, |number| {
                number
            }),
            iced::widget::space().height(60.0),
            crate::widget::text("Other"),
        ])
    }

    fn typed(text: &str, end: impl FnOnce(&mut Simulator<'_, u16>)) -> Vec<u16> {
        let mut page = page();
        page.click("110%").unwrap();
        page.typewrite(text);
        end(&mut page);
        page.into_messages().collect()
    }

    fn enter(page: &mut Simulator<'_, u16>) {
        page.tap_key(Named::Enter);
    }

    #[test]
    fn a_click_selects_the_number_and_enter_sets_the_new_one() {
        assert_eq!(typed("125", enter), [125]);
        assert_eq!(typed("137 %", enter), [137]);
    }

    #[test]
    fn a_number_outside_the_limits_becomes_the_nearest_limit() {
        assert_eq!(typed("5", enter), [75]);
        assert_eq!(typed("900", enter), [200]);
        assert_eq!(typed("99999999999999", enter), [200]);
    }

    #[test]
    fn a_click_somewhere_else_sets_the_number() {
        let set = typed("150", |page| {
            page.click("Other").unwrap();
        });

        assert_eq!(set, [150]);
    }

    #[test]
    fn escape_and_text_without_a_number_give_the_number_from_before() {
        let mut page = page();
        for text in ["150", "ink"] {
            page.click(iced::Point::new(30.0, 10.0)).unwrap();
            page.typewrite(text);
            page.tap_key(if text == "ink" {
                Named::Enter
            } else {
                Named::Escape
            });
            assert!(page.find("110%").is_ok(), "{text}");
        }

        assert_eq!(page.into_messages().count(), 0);
    }

    #[test]
    fn the_same_number_changes_nothing() {
        assert_eq!(typed("", enter), <[u16; 0]>::default());
    }
}
