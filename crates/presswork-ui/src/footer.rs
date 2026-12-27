use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

use crate::space;

struct Footer<'a, Message> {
    /// The body and the footer.
    parts: [Element<'a, Message>; 2],
}

/// The footer keeps its full height in a low window, and the body gets the rest.
/// A column gives the height to its first parts, so the buttons go out of view.
pub fn with_footer<'a, Message: 'a>(
    body: impl Into<Element<'a, Message>>,
    footer: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    Element::new(Footer {
        parts: [body.into(), footer.into()],
    })
}

impl<Message> Widget<Message, Theme, Renderer> for Footer<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        self.parts.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.parts);
    }

    fn size(&self) -> Size<Length> {
        let [body, footer] = self.parts.each_ref().map(|part| part.as_widget().size());
        Size::new(body.width.enclose(footer.width), Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let limits = limits.width(self.size().width).loose();
        let [body, footer] = &mut self.parts;
        let footer = footer
            .as_widget_mut()
            .layout(&mut tree.children[1], renderer, &limits);
        let below = footer.size().height + space::M;
        let body = body.as_widget_mut().layout(
            &mut tree.children[0],
            renderer,
            &limits.shrink(Size::new(0.0, below)),
        );
        let (above, width) = (body.size().height, body.size().width);
        let size = Size::new(width.max(footer.size().width), above + below);
        let footer = footer.translate(Vector::new(0.0, above + space::M));
        layout::Node::with_children(size, vec![body, footer])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            for ((part, tree), layout) in self
                .parts
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
            {
                part.as_widget_mut()
                    .operate(tree, layout, renderer, operation);
            }
        });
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
        for ((part, tree), layout) in self
            .parts
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            part.as_widget_mut().update(
                tree, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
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
            part.as_widget()
                .draw(tree, renderer, theme, style, layout, cursor, viewport);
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
        overlay::from_children(
            &mut self.parts,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

#[cfg(test)]
mod tests {
    use iced::widget::{column, container, space as gap};
    use iced_test::selector::id;
    use iced_test::simulator;

    use super::*;
    use crate::style;
    use crate::widget::{dialog_button, scrollable, text_input};

    #[derive(Debug, Clone, PartialEq)]
    enum Message {
        Saved,
        Typed(String),
    }

    fn form<'a>(rows: f32) -> Element<'a, Message> {
        let field = text_input("Title", "").on_input(Message::Typed);
        let body = container(scrollable(column![field, gap().height(rows)])).id("body");
        let save = dialog_button("Save".to_owned(), style::primary).on_press(Message::Saved);
        with_footer(body, container(save).id("footer"))
    }

    fn heights(rows: f32, window: f32) -> [Rectangle; 2] {
        let mut ui = simulator(container(form(rows)).max_height(window));
        ["body", "footer"].map(|name| ui.find(id(name)).unwrap().bounds())
    }

    #[test]
    fn the_footer_stays_in_view_and_the_body_gets_the_rest() {
        let [body, footer] = heights(900.0, 200.0);

        assert!(
            (footer.y + footer.height - 200.0).abs() < 0.01,
            "{footer:?}"
        );
        assert!((footer.y - body.height - space::M).abs() < 0.01, "{body:?}");
    }

    #[test]
    fn a_body_with_little_content_stays_low() {
        let [body, footer] = heights(40.0, 600.0);

        assert!(body.height < 80.0, "{body:?}");
        assert!(
            (footer.y - body.height - space::M).abs() < 0.01,
            "{footer:?}"
        );
    }

    #[test]
    fn the_body_and_the_footer_get_their_events() {
        let mut ui = simulator(container(form(900.0)).max_height(200.0));

        ui.click("Title").unwrap();
        ui.typewrite("I");
        ui.click("Save").unwrap();

        let messages: Vec<Message> = ui.into_messages().collect();
        assert_eq!(messages, [Message::Typed("I".to_owned()), Message::Saved]);
    }
}
