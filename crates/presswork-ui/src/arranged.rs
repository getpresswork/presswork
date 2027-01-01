//! The base of the widgets that only put other widgets in their places.

use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{Clipboard, Shell, mouse, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

/// The widgets to put in their places.
pub(crate) struct Parts<'p, 'a, Message> {
    elements: &'p mut [Element<'a, Message>],
    trees: &'p mut [Tree],
    renderer: &'p Renderer,
}

impl<Message> Parts<'_, '_, Message> {
    /// The part with this number, as wide as the given size and not higher than it.
    pub(crate) fn layout(&mut self, number: usize, most: Size) -> Node {
        let limits = Limits::new(Size::new(most.width, 0.0), most);
        self.elements[number].as_widget_mut().layout(
            &mut self.trees[number],
            self.renderer,
            &limits,
        )
    }
}

type Arrange<'a, Message> = Box<dyn Fn(&mut Parts<'_, '_, Message>, Size) -> Node + 'a>;

struct Arranged<'a, Message> {
    parts: Vec<Element<'a, Message>>,
    arrange: Arrange<'a, Message>,
}

/// Puts each part in its place with one function. The function gets the largest size, and its
/// node has one child for each part. A part without a width does not show.
pub(crate) fn arranged<'a, Message: 'a>(
    parts: Vec<Element<'a, Message>>,
    arrange: impl Fn(&mut Parts<'_, '_, Message>, Size) -> Node + 'a,
) -> Element<'a, Message> {
    Element::new(Arranged {
        parts,
        arrange: Box::new(arrange),
    })
}

fn shows(layout: &Layout<'_>) -> bool {
    layout.bounds().width > 0.0
}

impl<Message> Widget<Message, Theme, Renderer> for Arranged<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        self.parts.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.parts);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &Limits) -> Node {
        let mut parts = Parts {
            elements: &mut self.parts,
            trees: &mut tree.children,
            renderer,
        };
        (self.arrange)(&mut parts, limits.max())
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let trees = tree.children.iter_mut();
        for ((part, tree), layout) in self.parts.iter_mut().zip(trees).zip(layout.children()) {
            if shows(&layout) {
                part.as_widget_mut()
                    .operate(tree, layout, renderer, operation);
            }
        }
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
        let trees = tree.children.iter_mut();
        for ((part, tree), layout) in self.parts.iter_mut().zip(trees).zip(layout.children()) {
            if shows(&layout) {
                part.as_widget_mut().update(
                    tree, event, layout, cursor, renderer, clipboard, shell, viewport,
                );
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
        self.parts
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .filter(|(_, layout)| shows(layout))
            .map(|((part, tree), layout)| {
                part.as_widget()
                    .mouse_interaction(tree, layout, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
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
        for ((part, tree), layout) in self.parts.iter().zip(&tree.children).zip(layout.children()) {
            if shows(&layout) {
                part.as_widget()
                    .draw(tree, renderer, theme, style, layout, cursor, viewport);
            }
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
        let trees = tree.children.iter_mut();
        let shown = self.parts.iter_mut().zip(trees).zip(layout.children());
        let overlays: Vec<_> = shown
            .filter(|(_, layout)| shows(layout))
            .filter_map(|((part, tree), layout)| {
                part.as_widget_mut()
                    .overlay(tree, layout, renderer, viewport, translation)
            })
            .collect();
        (!overlays.is_empty()).then(|| overlay::Group::with_children(overlays).overlay())
    }
}
