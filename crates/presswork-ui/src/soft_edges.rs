//! A list that scrolls from side to side, without a hard cut through its words.

use std::f32::consts::PI;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::gradient::Linear;
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, window};

use crate::entrance::Ground;
use crate::scroll_area::{Shown, shown};
use crate::space;

const WIDTH: f32 = space::XL;
/// A gradient with this angle goes from the left to the right.
const TO_THE_RIGHT: f32 = PI / 2.0;
const TO_THE_LEFT: f32 = PI * 1.5;

struct SoftEdges<'a, Message> {
    list: Element<'a, Message>,
    ground: Ground,
}

/// The words at the left and the right end fade into the ground if the list continues there.
pub fn soft_edges<'a, Message: 'a>(
    list: impl Into<Element<'a, Message>>,
    ground: Ground,
) -> Element<'a, Message> {
    Element::new(SoftEdges {
        list: list.into(),
        ground,
    })
}

#[derive(Debug, Default)]
struct State {
    shown: Shown,
}

/// Returns whether the list continues at the left and at the right.
fn continues(shown: Shown) -> [bool; 2] {
    let hidden = shown.content.width - shown.area.width;
    [shown.offset.x > 0.5, shown.offset.x < hidden - 0.5]
}

impl<Message> Widget<Message, Theme, Renderer> for SoftEdges<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.list)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.list));
    }

    fn size(&self) -> Size<Length> {
        self.list.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.list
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
        self.list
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
        let list = &mut tree.children[0];
        self.list.as_widget_mut().update(
            list, event, layout, cursor, renderer, clipboard, shell, viewport,
        );
        if matches!(event, Event::Window(window::Event::RedrawRequested(_)))
            && let Some(now) = shown(&mut self.list, list, layout, renderer)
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
        self.list.as_widget().mouse_interaction(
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
        self.list.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        let [at_left, at_right] = continues(tree.state.downcast_ref::<State>().shown);
        let bounds = layout.bounds();
        let width = WIDTH.min(bounds.width);
        let edge = |x| Rectangle { x, width, ..bounds };
        let color = self.ground.color(theme);
        let edges = [
            (at_left, edge(bounds.x), TO_THE_LEFT),
            (
                at_right,
                edge(bounds.x + bounds.width - width),
                TO_THE_RIGHT,
            ),
        ];
        for (_, bounds, angle) in edges.into_iter().filter(|(continues, ..)| *continues) {
            let fade = Linear::new(angle)
                .add_stop(0.0, color.scale_alpha(0.0))
                .add_stop(1.0, color);
            let quad = Quad {
                bounds,
                ..Quad::default()
            };
            renderer.with_layer(bounds, |renderer| renderer.fill_quad(quad, fade));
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
        self.list.as_widget_mut().overlay(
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
    use std::time::Instant;

    use iced::widget::scrollable::{Direction, Scrollbar};
    use iced::widget::{container, scrollable};
    use iced::{Color, Fill};

    use super::*;
    use crate::testing::Page;

    /// A black list in an area with a width of 200 pixels.
    fn list(width: f32) -> Page<String> {
        let black = container("")
            .width(width)
            .height(20)
            .style(|_| container::background(Color::BLACK));
        let bar = Scrollbar::new().width(0).scroller_width(0);
        Page::new(soft_edges(
            scrollable(black)
                .id("list")
                .direction(Direction::Horizontal(bar))
                .width(Fill),
            Ground::Island,
        ))
    }

    /// The brightness of the first and of the last pixel in the list.
    fn ends(page: &mut Page<String>) -> [u8; 2] {
        let picture = page.picture(Instant::now());
        let row = 10 * 200 * 4;
        [picture[row], picture[row + 199 * 4]]
    }

    #[test]
    fn a_short_list_has_no_fade() {
        assert_eq!(ends(&mut list(200.0)), [0, 0]);
    }

    #[test]
    fn a_list_fades_only_at_the_end_where_it_continues() {
        let mut page = list(500.0);
        let [left, right] = ends(&mut page);
        assert_eq!(left, 0);
        assert!(right > 200, "{right}");

        page.scroll("list", Vector::new(100.0, 0.0));
        let [left, right] = ends(&mut page);
        assert!(left > 200 && right > 200, "{left} {right}");

        page.scroll("list", Vector::new(300.0, 0.0));
        let [left, right] = ends(&mut page);
        assert!(left > 200, "{left}");
        assert_eq!(right, 0);
    }
}
