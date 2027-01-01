use std::cell::Cell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::{
    Border, Color, Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector, window,
};

use crate::{radius, theme};

const TIME: Duration = Duration::from_millis(140);
const RISE: f32 = 8.0;

thread_local! {
    static MOTION: Cell<bool> = const { Cell::new(false) };
}

pub fn set_motion(motion: bool) {
    MOTION.set(motion);
}

pub(crate) fn motion() -> bool {
    MOTION.get()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    Window,
    Island,
    Panel,
    Dialog,
}

impl Ground {
    pub(crate) fn color(self, theme: &Theme) -> Color {
        let colors = theme::colors(theme);
        match self {
            Self::Window => colors.chrome,
            Self::Island => colors.page,
            Self::Panel => colors.panel,
            Self::Dialog => colors.raised,
        }
    }

    fn radius(self) -> f32 {
        match self {
            Self::Window | Self::Island | Self::Panel => 0.0,
            Self::Dialog => radius::MEDIUM,
        }
    }

    fn rise(self) -> f32 {
        match self {
            Self::Window | Self::Island | Self::Panel => 0.0,
            Self::Dialog => RISE,
        }
    }
}

pub struct Entrance<'a, Message> {
    content: Element<'a, Message>,
    ground: Ground,
    key: u64,
    motion: bool,
}

pub fn entrance<'a, Message>(
    content: impl Into<Element<'a, Message>>,
    ground: Ground,
) -> Entrance<'a, Message> {
    Entrance {
        content: content.into(),
        ground,
        key: 0,
        motion: motion(),
    }
}

impl<Message> Entrance<'_, Message> {
    #[must_use]
    pub fn key(mut self, key: impl Hash) -> Self {
        let mut hasher = DefaultHasher::new();
        key.hash(&mut hasher);
        self.key = hasher.finish();
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    Waiting,
    Moving { started: Instant, now: Instant },
    Done,
}

impl Phase {
    fn next(self, motion: bool, now: Instant) -> Self {
        match self {
            Self::Waiting if motion => Self::Moving { started: now, now },
            Self::Moving { started, .. }
                if motion && now.saturating_duration_since(started) < TIME =>
            {
                Self::Moving { started, now }
            }
            Self::Waiting | Self::Moving { .. } | Self::Done => Self::Done,
        }
    }

    fn left(self) -> f32 {
        match self {
            Self::Waiting | Self::Done => 0.0,
            Self::Moving { started, now } => {
                let passed = now.saturating_duration_since(started).as_secs_f32();
                (1.0 - passed / TIME.as_secs_f32()).clamp(0.0, 1.0).powi(3)
            }
        }
    }
}

struct State {
    key: u64,
    phase: Phase,
}

impl<Message> Widget<Message, Theme, Renderer> for Entrance<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            key: self.key,
            phase: Phase::Waiting,
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        if state.key != self.key {
            state.key = self.key;
            state.phase = Phase::Waiting;
        }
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
        if let Event::Window(window::Event::RedrawRequested(now)) = event {
            let state = tree.state.downcast_mut::<State>();
            state.phase = state.phase.next(self.motion, *now);
            if matches!(state.phase, Phase::Moving { .. }) {
                shell.request_redraw();
            }
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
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
        let left = tree.state.downcast_ref::<State>().phase.left();
        let content = self.content.as_widget();
        let tree = &tree.children[0];
        if left <= 0.0 {
            content.draw(tree, renderer, theme, style, layout, cursor, viewport);
            return;
        }
        let bounds = layout.bounds();
        let shift = Vector::new(0.0, self.ground.rise() * left);
        renderer.with_translation(shift, |renderer| {
            let viewport = *viewport - shift;
            content.draw(tree, renderer, theme, style, layout, cursor, &viewport);
            renderer.with_layer(bounds, |renderer| {
                renderer.fill_quad(
                    Quad {
                        bounds,
                        border: Border {
                            radius: self.ground.radius().into(),
                            ..Border::default()
                        },
                        ..Quad::default()
                    },
                    self.ground.color(theme).scale_alpha(left),
                );
            });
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
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Entrance<'a, Message>> for Element<'a, Message> {
    fn from(entrance: Entrance<'a, Message>) -> Self {
        Element::new(entrance)
    }
}

#[cfg(test)]
mod tests {
    use iced::widget::button;
    use iced_test::simulator;

    use super::*;
    use crate::widget::text;

    #[derive(Debug, Clone, PartialEq)]
    struct Pressed;

    #[test]
    fn an_entrance_starts_covered_and_ends_after_its_time() {
        let start = Instant::now();
        let first = Phase::Waiting.next(true, start);
        assert!((first.left() - 1.0).abs() < f32::EPSILON);

        let middle = first.next(true, start + TIME / 2);
        assert!(middle.left() > 0.0 && middle.left() < 0.5, "{middle:?}");

        assert_eq!(middle.next(true, start + TIME), Phase::Done);
        assert_eq!(Phase::Done.next(true, start), Phase::Done);
    }

    #[test]
    fn without_motion_the_content_shows_at_once() {
        let now = Instant::now();

        assert_eq!(Phase::Waiting.next(false, now), Phase::Done);
        assert_eq!(
            Phase::Waiting.next(true, now).next(false, now),
            Phase::Done,
            "the switch also stops an entrance that moves"
        );
    }

    #[test]
    fn the_content_gets_the_events_while_it_enters() {
        set_motion(true);
        let mut ui = simulator(entrance(
            button(text("Open")).on_press(Pressed),
            Ground::Dialog,
        ));

        ui.click("Open").unwrap();

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Pressed]);
    }

    #[test]
    fn the_ground_covers_the_first_picture_only() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("entrance");
        let light = crate::theme::light();
        let words = || text("Paper matters.");
        let mut plain = simulator::<Pressed, _, _>(words());
        assert!(
            plain
                .snapshot(&light)
                .unwrap()
                .matches_image(&file)
                .unwrap()
        );
        let same = |motion: bool, wait: bool| {
            set_motion(motion);
            let mut ui = simulator::<Pressed, _, _>(entrance(words(), Ground::Window));
            if wait {
                let _ = ui.snapshot(&light).unwrap();
                std::thread::sleep(TIME * 2);
            }
            ui.snapshot(&light).unwrap().matches_image(&file).unwrap()
        };

        assert!(same(false, false));
        assert!(!same(true, false));
        assert!(same(true, true));
    }

    #[test]
    fn a_new_key_starts_a_new_entrance() {
        let of = |key: &str| entrance::<Pressed>(text("Paper"), Ground::Island).key(key);
        let first = of("docs");
        let widget: &dyn Widget<Pressed, Theme, Renderer> = &first;
        let mut tree = Tree::new(widget);
        tree.state.downcast_mut::<State>().phase = Phase::Done;

        Widget::<Pressed, Theme, Renderer>::diff(&of("docs"), &mut tree);
        assert_eq!(tree.state.downcast_ref::<State>().phase, Phase::Done);

        Widget::<Pressed, Theme, Renderer>::diff(&of("packages"), &mut tree);
        assert_eq!(tree.state.downcast_ref::<State>().phase, Phase::Waiting);
    }
}
