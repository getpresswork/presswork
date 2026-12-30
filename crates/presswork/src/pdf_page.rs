use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse};
use iced::keyboard::{self, Key};
use iced::{
    Border, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, window,
};
use presswork_ui::theme::colors;

const MARK_RADIUS: f32 = 2.0;
const FRAME_WIDTH: f32 = 2.0;
const FRAME_ALPHA: f32 = 0.08;
/// A hand moves a little during a click.
const CLICK_DISTANCE: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Gesture {
    Press(Point),
    Word(Point),
    Drag(Point),
    /// A press and a release at the same place.
    Click(Point),
    /// The end of a drag or of a double click.
    Release,
    /// The right button, before its menu opens.
    Menu(Point),
}

impl Gesture {
    pub(crate) fn scaled(self, scale: f32) -> Self {
        let at = |place: Point| Point::new(place.x * scale, place.y * scale);
        match self {
            Self::Press(place) => Self::Press(at(place)),
            Self::Word(place) => Self::Word(at(place)),
            Self::Drag(place) => Self::Drag(at(place)),
            Self::Click(place) => Self::Click(at(place)),
            Self::Release => Self::Release,
            Self::Menu(place) => Self::Menu(at(place)),
        }
    }
}

pub(crate) struct PageText<'a, Message> {
    size: Size,
    marks: Vec<(Rectangle, Color)>,
    hands: Vec<Rectangle>,
    frames: bool,
    frame: Option<Rectangle>,
    on_gesture: Box<dyn Fn(Gesture) -> Message + 'a>,
    on_copy: Option<Message>,
    on_scale: Option<fn(f32) -> Message>,
}

impl<'a, Message> PageText<'a, Message> {
    pub(crate) fn new(size: Size, on_gesture: impl Fn(Gesture) -> Message + 'a) -> Self {
        Self {
            size,
            marks: Vec::new(),
            hands: Vec::new(),
            frames: false,
            frame: None,
            on_gesture: Box::new(on_gesture),
            on_copy: None,
            on_scale: None,
        }
    }

    pub(crate) fn marks(mut self, marks: Vec<(Rectangle, Color)>) -> Self {
        self.marks = marks;
        self
    }

    /// The areas where a click does something.
    pub(crate) fn hands(mut self, hands: Vec<Rectangle>) -> Self {
        self.hands = hands;
        self
    }

    /// The person draws a frame on the page and does not select text.
    pub(crate) fn frames(mut self, frames: bool, frame: Option<Rectangle>) -> Self {
        self.frames = frames;
        self.frame = frame;
        self
    }

    pub(crate) fn on_copy(mut self, message: Option<Message>) -> Self {
        self.on_copy = message;
        self
    }

    pub(crate) fn on_scale(mut self, message: fn(f32) -> Message) -> Self {
        self.on_scale = Some(message);
        self
    }
}

#[derive(Default)]
struct Hold {
    held: bool,
    click: Option<mouse::Click>,
    /// The place of a press that is a click if the button goes up near it.
    pressed: Option<Point>,
}

fn copies(event: &Event) -> bool {
    let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
        return false;
    };
    modifiers.command() && matches!(key.as_ref(), Key::Character("c" | "C"))
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for PageText<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Hold>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Hold::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.size.width.into(), self.size.height.into())
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, self.size.width, self.size.height)
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let hold = tree.state.downcast_mut::<Hold>();
        let bounds = layout.bounds();
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(place) = cursor.position_in(bounds) else {
                    return;
                };
                let click = mouse::Click::new(place, mouse::Button::Left, hold.click);
                hold.held = true;
                hold.click = Some(click);
                hold.pressed = (click.kind() == mouse::click::Kind::Single).then_some(place);
                let gesture = match click.kind() {
                    mouse::click::Kind::Single => Gesture::Press(place),
                    mouse::click::Kind::Double | mouse::click::Kind::Triple => Gesture::Word(place),
                };
                shell.publish((self.on_gesture)(gesture));
                shell.capture_event();
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if std::mem::take(&mut hold.held) {
                    let click = hold.pressed.take().map(Gesture::Click);
                    shell.publish((self.on_gesture)(click.unwrap_or(Gesture::Release)));
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if let Some(place) = cursor.position_in(bounds) {
                    shell.publish((self.on_gesture)(Gesture::Menu(place)));
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) if hold.held => {
                if let Some(place) = cursor.position() {
                    let place = place - Vector::new(bounds.x, bounds.y);
                    hold.pressed = hold
                        .pressed
                        .filter(|pressed| pressed.distance(place) < CLICK_DISTANCE);
                    shell.publish((self.on_gesture)(Gesture::Drag(place)));
                }
            }
            Event::Window(window::Event::Rescaled(scale)) => {
                if let Some(message) = self.on_scale {
                    shell.publish(message(*scale));
                }
            }
            event if copies(event) => {
                if let Some(message) = &self.on_copy {
                    shell.publish(message.clone());
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        _tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let Some(place) = cursor.position_in(layout.bounds()) else {
            return mouse::Interaction::None;
        };
        if self.frames {
            mouse::Interaction::Crosshair
        } else if self.hands.iter().any(|area| area.contains(place)) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::Text
        }
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let offset = Vector::new(bounds.x, bounds.y);
        for (area, color) in &self.marks {
            let area = *area + offset;
            if area.intersection(viewport).is_none() {
                continue;
            }
            renderer.fill_quad(
                Quad {
                    bounds: area,
                    border: Border {
                        radius: MARK_RADIUS.into(),
                        ..Border::default()
                    },
                    ..Quad::default()
                },
                *color,
            );
        }
        if let Some(frame) = self.frame {
            let accent = colors(theme).accent;
            renderer.fill_quad(
                Quad {
                    bounds: frame + offset,
                    border: Border {
                        color: accent,
                        width: FRAME_WIDTH,
                        radius: MARK_RADIUS.into(),
                    },
                    ..Quad::default()
                },
                accent.scale_alpha(FRAME_ALPHA),
            );
        }
    }
}

impl<'a, Message: Clone + 'a> From<PageText<'a, Message>> for Element<'a, Message> {
    fn from(page: PageText<'a, Message>) -> Self {
        Element::new(page)
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    fn page<'a>() -> PageText<'a, Option<Gesture>> {
        PageText::new(Size::new(200.0, 100.0), Some)
    }

    #[test]
    fn a_press_and_a_move_give_a_selection() {
        let mut ui = simulator(page());

        ui.point_at(Point::new(10.0, 20.0));
        let _ = ui.simulate([
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            Event::Mouse(mouse::Event::CursorMoved {
                position: Point::new(10.0, 20.0),
            }),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            Event::Mouse(mouse::Event::CursorMoved {
                position: Point::new(10.0, 20.0),
            }),
        ]);

        assert_eq!(
            ui.into_messages().collect::<Vec<_>>(),
            [
                Some(Gesture::Press(Point::new(10.0, 20.0))),
                Some(Gesture::Drag(Point::new(10.0, 20.0))),
                Some(Gesture::Click(Point::new(10.0, 20.0))),
            ]
        );
    }

    #[test]
    fn a_release_far_from_the_press_is_no_click() {
        let mut ui = simulator(page());
        ui.point_at(Point::new(10.0, 20.0));
        let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))]);

        ui.point_at(Point::new(60.0, 20.0));
        let _ = ui.simulate([
            Event::Mouse(mouse::Event::CursorMoved {
                position: Point::new(60.0, 20.0),
            }),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ]);

        assert_eq!(
            ui.into_messages().collect::<Vec<_>>(),
            [
                Some(Gesture::Press(Point::new(10.0, 20.0))),
                Some(Gesture::Drag(Point::new(60.0, 20.0))),
                Some(Gesture::Release),
            ]
        );
    }

    #[test]
    fn a_right_click_tells_its_place() {
        let mut ui = simulator(page());

        ui.point_at(Point::new(10.0, 20.0));
        let _ = ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Right,
        ))]);

        assert_eq!(
            ui.into_messages().collect::<Vec<_>>(),
            [Some(Gesture::Menu(Point::new(10.0, 20.0)))]
        );
    }

    #[test]
    fn the_pointer_is_a_cross_while_a_person_draws_a_frame() {
        let pointer = |page: PageText<'_, Option<Gesture>>| {
            crate::testing::pointer_over(page.into(), Point::new(10.0, 20.0))
        };

        assert_eq!(pointer(page()), mouse::Interaction::Text);
        assert_eq!(
            pointer(page().frames(true, None)),
            mouse::Interaction::Crosshair
        );
    }

    #[test]
    fn a_second_click_selects_the_word() {
        let mut ui = simulator(page());

        ui.point_at(Point::new(10.0, 20.0));
        let _ = ui.simulate(simulator::click());
        let _ = ui.simulate(simulator::click());

        let gestures: Vec<_> = ui.into_messages().skip(2).collect();
        assert_eq!(
            gestures,
            [
                Some(Gesture::Word(Point::new(10.0, 20.0))),
                Some(Gesture::Release),
            ]
        );
    }

    #[test]
    fn a_press_outside_the_page_gives_nothing() {
        let mut ui = simulator(page());

        ui.point_at(Point::new(300.0, 20.0));
        let _ = ui.simulate(simulator::click());

        assert_eq!(ui.into_messages().count(), 0);
    }

    fn copy_keys() -> Event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Character("c".into()),
            modified_key: Key::Character("c".into()),
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyC),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::COMMAND,
            text: None,
            repeat: false,
        })
    }

    #[test]
    fn the_copy_keys_operate_only_with_a_selection() {
        let mut without = simulator(page());
        let _ = without.simulate([copy_keys()]);
        assert_eq!(without.into_messages().count(), 0);

        let mut with = simulator(page().on_copy(Some(None)));
        let _ = with.simulate([copy_keys()]);
        assert_eq!(with.into_messages().collect::<Vec<_>>(), [None]);
    }
}
