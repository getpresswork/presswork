use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::widget::container;
use iced::{Border, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

use crate::{radius, size, style, theme};

struct Island<'a, Message> {
    content: Element<'a, Message>,
}

pub fn island<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    Element::new(Island {
        content: container(content).style(style::page).into(),
    })
}

/// An island for a panel beside the text.
pub fn panel<'a, Message: 'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    Element::new(Island {
        content: container(content).style(style::panel).into(),
    })
}

impl<Message> Widget<Message, Theme, Renderer> for Island<'_, Message> {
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
        let ring = layout.bounds().expand(size::ISLAND_GAP);
        renderer.with_layer(layout.bounds(), |renderer| {
            renderer.fill_quad(
                Quad {
                    bounds: ring,
                    border: Border {
                        color: theme::colors(theme).chrome,
                        width: size::ISLAND_GAP,
                        radius: (radius::ISLAND + size::ISLAND_GAP).into(),
                    },
                    ..Quad::default()
                },
                Color::TRANSPARENT,
            );
        });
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
    use std::fs::{self, File};
    use std::io::BufReader;

    use crate::widget::text;
    use iced::widget::{button, container, space};
    use iced::{Fill, Settings};
    use iced_test::{Simulator, simulator};

    use super::*;
    use crate::color::LIGHT;

    #[derive(Debug, Clone, PartialEq)]
    struct Pressed;

    #[test]
    fn an_island_gives_its_content_the_events() {
        let mut ui = simulator(island(button(text("Open")).on_press(Pressed)));

        ui.click("Open").unwrap();

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Pressed]);
    }

    #[test]
    fn an_island_has_round_corners_on_the_color_of_the_window() {
        const SIDE: u16 = 60;
        let gap = size::ISLAND_GAP;
        let window = container(island::<Pressed>(space().width(Fill).height(Fill)))
            .padding(gap)
            .style(style::chrome);
        let side = f32::from(SIDE);
        let mut ui = Simulator::with_size(Settings::default(), (side, side), window);
        let folder = tempfile::tempdir().unwrap();
        ui.snapshot(&theme::light())
            .unwrap()
            .matches_image(folder.path().join("island"))
            .unwrap();
        let file = fs::read_dir(folder.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|extension| extension == "png"))
            .unwrap();
        let mut reader = png::Decoder::new(BufReader::new(File::open(file).unwrap()))
            .read_info()
            .unwrap();
        let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut bytes).unwrap();
        let width = usize::try_from(info.width).unwrap();
        let scale = width / usize::from(SIDE);
        let pixel = |x: usize, y: usize| {
            let start = 4 * (y * scale * width + x * scale);
            [bytes[start], bytes[start + 1], bytes[start + 2]]
        };
        let rgb = |color: Color| {
            let [red, green, blue, _] = color.into_rgba8();
            [red, green, blue]
        };

        assert_eq!(pixel(2, 30), rgb(LIGHT.chrome));
        assert_eq!(pixel(7, 7), rgb(LIGHT.chrome));
        assert_eq!(pixel(52, 52), rgb(LIGHT.chrome));
        assert_eq!(pixel(30, 7), rgb(LIGHT.page));
        assert_eq!(pixel(30, 30), rgb(LIGHT.page));
    }
}
