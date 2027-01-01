//! Keeps the middle of wide content in the middle of its scroll area.

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, window};

use crate::scroll_area::{Shown, scroll_to_left, shown};

const MIDDLE: f32 = 0.5;

struct Middle<'a, Message> {
    content: Element<'a, Message>,
}

/// A scroll area for pages. Without this widget, a page that becomes wider than the area shows
/// its left part. With it, a new width of the page or of the area keeps the same part in the
/// middle, and a page starts with its middle.
pub fn keeps_the_middle<'a, Message: 'a>(
    area: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    Element::new(Middle {
        content: area.into(),
    })
}

#[derive(Debug, Default)]
struct State {
    shown: Shown,
}

/// Returns the part of the width that is in the middle of the area.
fn part_in_the_middle(shown: Shown) -> f32 {
    if shown.content.width <= shown.area.width {
        return MIDDLE;
    }
    (shown.offset.x + shown.area.width * MIDDLE) / shown.content.width
}

/// Returns the new left end of the view if one of the two widths changed.
fn moved(before: Shown, now: Shown) -> Option<f32> {
    let is_same = |before: f32, now: f32| (before - now).abs() < 0.01;
    if is_same(before.content.width, now.content.width)
        && is_same(before.area.width, now.area.width)
    {
        return None;
    }
    let end = (now.content.width - now.area.width).max(0.0);
    let left = part_in_the_middle(before) * now.content.width - now.area.width * MIDDLE;
    Some(left.clamp(0.0, end))
}

impl<Message> Widget<Message, Theme, Renderer> for Middle<'_, Message> {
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

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let area = &mut tree.children[0];
        let node = self.content.as_widget_mut().layout(area, renderer, limits);
        let state = tree.state.downcast_mut::<State>();
        let now = shown(&mut self.content, area, Layout::new(&node), renderer);
        if let Some(mut now) = now {
            if let Some(left) = moved(state.shown, now) {
                scroll_to_left(&mut self.content, area, Layout::new(&node), renderer, left);
                now.offset.x = left;
            }
            state.shown = now;
        }
        node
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
        let area = &mut tree.children[0];
        self.content.as_widget_mut().update(
            area, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        // A person can scroll between two layouts.
        if matches!(event, Event::Window(window::Event::RedrawRequested(_)))
            && let Some(now) = shown(&mut self.content, area, layout, renderer)
        {
            tree.state.downcast_mut::<State>().shown = now;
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
    use iced::widget::scrollable::Direction;
    use iced::widget::space;

    use super::*;
    use crate::testing::Page;
    use crate::widget::{scrollable, scrollbar};

    /// The area of a test page has a width of 200 pixels.
    fn pages(width: f32) -> Element<'static, String> {
        keeps_the_middle(
            scrollable(space().width(width).height(900.0))
                .id("pages")
                .direction(Direction::Both {
                    vertical: scrollbar(),
                    horizontal: scrollbar(),
                })
                .width(Length::Fill)
                .height(Length::Fill),
        )
    }

    #[test]
    fn a_wide_page_starts_with_its_middle() {
        let mut page = Page::new(pages(600.0));

        assert_eq!(page.offset("pages"), Vector::new(200.0, 0.0));
    }

    #[test]
    fn a_page_that_becomes_wider_shows_its_middle() {
        let mut page = Page::new(pages(150.0)).showing(pages(300.0));

        assert_eq!(page.offset("pages"), Vector::new(50.0, 0.0));
    }

    #[test]
    fn a_new_width_keeps_the_part_that_a_person_looks_at() {
        let mut page = Page::new(pages(400.0));
        page.scroll("pages", Vector::new(300.0, 120.0));

        let mut page = page.showing(pages(800.0));

        // 300 of 400 pixels were in the middle of the area.
        assert_eq!(page.offset("pages"), Vector::new(500.0, 120.0));
    }

    #[test]
    fn a_narrow_area_keeps_the_middle() {
        let mut page = Page::new(pages(400.0)).resized(Size::new(100.0, 400.0));

        assert_eq!(page.offset("pages"), Vector::new(150.0, 0.0));
    }
}
