use std::time::{Duration, Instant};

use iced::advanced::layout::{self, Layout};
use iced::advanced::text::{Alignment, LineHeight, Renderer as _, Shaping, Text, Wrapping};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay, renderer};
use iced::alignment::Vertical;
use iced::{Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, window};

use crate::icon::Icon;
use crate::theme::colors;
use crate::{font, size};

const TIME: Duration = Duration::from_millis(1500);

pub struct Confirms<'a, Message> {
    button: Element<'a, Message>,
    ink: fn(&Theme) -> Color,
}

/// Shows a check mark in place of the content of the button for a moment after each press, for
/// an action with a result that is not on the screen, such as a copy. The button needs a
/// padding. Its keys go around this: `confirms(button).with_keys()`.
#[must_use]
pub fn confirms<'a, Message>(button: impl Into<Element<'a, Message>>) -> Confirms<'a, Message> {
    Confirms {
        button: button.into(),
        ink: |theme| colors(theme).success,
    }
}

impl<Message> Confirms<'_, Message> {
    /// For a button with the accent color, on which the success color is not easy to see.
    #[must_use]
    pub fn on_accent(mut self) -> Self {
        self.ink = |theme| colors(theme).on_accent;
        self
    }
}

#[derive(Default)]
struct State {
    /// The time at which the usual content comes back.
    until: Option<Instant>,
}

impl<Message> Widget<Message, Theme, Renderer> for Confirms<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.button)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.button));
    }

    fn size(&self) -> Size<Length> {
        self.button.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.button.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.button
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
        self.button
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
        let mut messages = Vec::new();
        let mut own = Shell::new(&mut messages);
        self.button.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            &mut own,
            viewport,
        );
        let is_pressed = !own.is_empty();
        shell.merge(own, |message| message);
        let state = tree.state.downcast_mut::<State>();
        if is_pressed {
            state.until = Some(Instant::now() + TIME);
            shell.request_redraw();
        }
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            state.until = state.until.filter(|until| now < until);
            if let Some(until) = state.until {
                shell.request_redraw_at(until);
            }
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
        self.button.as_widget().mouse_interaction(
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
        let button = self.button.as_widget();
        let content = &tree.children[0];
        if tree.state.downcast_ref::<State>().until.is_none() {
            button.draw(content, renderer, theme, style, layout, cursor, viewport);
            return;
        }
        let bounds = layout.bounds();
        // The viewport cuts the text of a button, but not its ground. Only the padding is in
        // this one.
        let edge = Rectangle {
            height: 1.0,
            ..bounds
        };
        button.draw(content, renderer, theme, style, layout, cursor, &edge);
        renderer.fill_text(
            Text {
                content: Icon::Check.unicode().to_string(),
                bounds: bounds.size(),
                size: size::ICON.into(),
                line_height: LineHeight::Relative(1.0),
                font: font::ICONS,
                align_x: Alignment::Center,
                align_y: Vertical::Center,
                shaping: Shaping::Basic,
                wrapping: Wrapping::None,
            },
            bounds.center(),
            (self.ink)(theme),
            *viewport,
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
        self.button.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Confirms<'a, Message>> for Element<'a, Message> {
    fn from(confirms: Confirms<'a, Message>) -> Self {
        Element::new(confirms)
    }
}

#[cfg(test)]
mod tests {
    use iced::keyboard::{self, Key, Location, Modifiers, key};
    use iced::widget::{Button, button, container};

    use super::*;
    use crate::control::WithKeys as _;
    use crate::focus::{DIALOG, Step, step};
    use crate::icon::icon;
    use crate::style::{self, Tone};
    use crate::testing::{Page, load_icons};
    use crate::widget::small_button;

    const NAME: &str = "copy";

    fn copy() -> Button<'static, &'static str> {
        small_button("Copy".to_owned(), style::secondary)
    }

    fn page(button: impl Into<Element<'static, &'static str>>) -> Page<&'static str> {
        let mut page = Page::new(container(button).id(NAME).into());
        let center = page.bounds(NAME).center();
        page.point_at(center);
        page
    }

    fn click(page: &mut Page<&'static str>) -> Vec<&'static str> {
        page.press();
        page.release()
    }

    #[test]
    fn a_click_shows_the_check_mark_for_a_moment() {
        let mut page = page(confirms(copy().on_press("copied")));
        let now = Instant::now();
        let usual = page.picture(now);

        click(&mut page);

        assert!(page.picture(now) != usual);
        assert!(page.picture(now + TIME * 2) == usual);
    }

    #[test]
    fn the_page_draws_again_when_the_check_mark_goes_away() {
        let mut page = page(confirms(copy().on_press("copied")));
        let now = Instant::now();
        click(&mut page);

        page.picture(now);
        let next = page.next_picture().unwrap();

        assert!(next >= now + TIME, "{:?}", next - now);
        page.picture(next);
        assert_eq!(page.next_picture(), None);
    }

    #[test]
    fn the_check_mark_takes_the_place_of_the_icon() {
        let of = |shown: iced::widget::Text<'static>| {
            button(shown)
                .padding(4)
                .style(style::ghost)
                .on_press("copied")
        };
        load_icons();
        let mark = icon(Icon::Check).style(style::tone(Tone::Success));
        let now = Instant::now();
        let mut page_with_icon = page(confirms(of(icon(Icon::Copy))));

        click(&mut page_with_icon);

        assert!(page_with_icon.picture(now) == page(of(mark)).picture(now));
    }

    #[test]
    fn a_click_during_the_check_mark_also_sends_its_message() {
        let mut page = page(confirms(copy().on_press("copied")));

        assert_eq!(click(&mut page), ["copied"]);
        page.picture(Instant::now());
        assert_eq!(click(&mut page), ["copied"]);
    }

    #[test]
    fn the_size_of_the_button_stays_the_same() {
        let mut plain = page(copy().on_press("copied"));
        let mut page = page(confirms(copy().on_press("copied")));

        click(&mut page);
        page.picture(Instant::now());

        assert_eq!(page.bounds(NAME), plain.bounds(NAME));
    }

    #[test]
    fn a_click_on_a_disabled_button_shows_no_check_mark() {
        let mut page = page(confirms(copy()));
        let now = Instant::now();
        let usual = page.picture(now);

        assert_eq!(click(&mut page), [""; 0]);

        assert!(page.picture(now) == usual);
    }

    #[test]
    fn the_keys_show_the_check_mark_too() {
        let button = confirms(copy().on_press("copied")).with_keys();
        let mut page = Page::new(container(button).id(DIALOG).into());
        page.operate(step(Step::Next));
        let now = Instant::now();
        let usual = page.picture(now);

        let messages = page.send(&[Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(key::Named::Enter),
            modified_key: Key::Named(key::Named::Enter),
            physical_key: key::Physical::Code(key::Code::Enter),
            location: Location::Standard,
            modifiers: Modifiers::empty(),
            text: None,
            repeat: false,
        })]);

        assert_eq!(messages, ["copied"]);
        assert!(page.picture(now) != usual);
    }
}
