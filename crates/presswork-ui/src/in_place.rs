use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{mouse, renderer};
use iced::{Element, Length, Rectangle, Renderer, Size, Theme};

struct InPlace<'a, Message> {
    /// The text that shows, and the text whose place it takes.
    texts: [Element<'a, Message>; 2],
}

/// Shows a text in the place of a different one. The place keeps the height of the higher text,
/// so the lines below do not move. The hidden text only has a height: a view cannot find it.
pub fn in_place_of<'a, Message: 'a>(
    shown: impl Into<Element<'a, Message>>,
    hidden: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    Element::new(InPlace {
        texts: [shown.into(), hidden.into()],
    })
}

impl<Message> Widget<Message, Theme, Renderer> for InPlace<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        self.texts.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.texts);
    }

    fn size(&self) -> Size<Length> {
        let [shown, hidden] = self.texts.each_ref().map(|text| text.as_widget().size());
        Size::new(shown.width.enclose(hidden.width), Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let nodes: Vec<layout::Node> = self
            .texts
            .iter_mut()
            .zip(&mut tree.children)
            .map(|(text, tree)| text.as_widget_mut().layout(tree, renderer, limits))
            .collect();
        let size = nodes
            .iter()
            .fold(Size::ZERO, |size, node| size.max(node.size()));
        layout::Node::with_children(size, nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let [shown, _] = &mut self.texts;
        shown
            .as_widget_mut()
            .operate(&mut tree.children[0], layout.child(0), renderer, operation);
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
        let [shown, _] = &self.texts;
        shown.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout.child(0),
            cursor,
            viewport,
        );
    }
}

#[cfg(test)]
mod tests {
    use iced::widget::container;
    use iced_test::selector::id;
    use iced_test::simulator;

    use super::*;
    use crate::widget::text;

    fn place<'a>(shown: &'a str, hidden: &'a str) -> Element<'a, String> {
        container(in_place_of(text(shown), text(hidden)))
            .id("place")
            .into()
    }

    fn height(shown: &str, hidden: &str) -> f32 {
        let mut ui = simulator(place(shown, hidden));
        ui.find(id("place")).unwrap().bounds().height
    }

    #[test]
    fn the_place_has_the_height_of_the_higher_text() {
        let two_lines = height("one\ntwo", "one\ntwo");

        assert!((height("one", "one\ntwo") - two_lines).abs() < 0.01);
        assert!((height("one\ntwo", "one") - two_lines).abs() < 0.01);
    }

    #[test]
    fn a_view_finds_only_the_text_that_shows() {
        let mut ui = simulator(place("Problem", "Hint"));

        assert!(ui.find("Problem").is_ok());
        assert!(ui.find("Hint").is_err());
    }
}
