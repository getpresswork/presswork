use iced::advanced::layout::{self, Layout};
use iced::advanced::mouse::click::{Click, Kind};
use iced::advanced::renderer::{self, Quad};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Renderer as _, Shell, mouse, overlay};
use iced::{
    Element, Event, Fill, Length, Point, Rectangle, Renderer, Size, Theme, Vector, border, window,
};

use crate::size::ISLAND_GAP;
use crate::theme::colors;

/// The part of the panes at the two sides of the gap that also takes the pointer.
const REACH: f32 = 2.0;
const LINE: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// The first pane is at the left.
    Beside,
    /// The first pane is at the top.
    Above,
}

/// The extent of the first pane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Extent {
    Pixels(f32),
    /// A part of the area without the gap, from 0 to 1.
    Share(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    /// The pointer gives the first pane a new extent.
    Drag(Extent),
    /// The person released the edge.
    Release,
    /// A double-click gives the panes their usual extent.
    Reset,
}

pub struct Split<'a, Message> {
    panes: [Element<'a, Message>; 2],
    shows: [bool; 2],
    direction: Direction,
    extent: Extent,
    least: [f32; 2],
    on_change: Box<dyn Fn(Change) -> Message + 'a>,
}

/// Two panes with a gap between them. A person drags the gap to change the extent of
/// the panes. If one pane does not show, the other one fills the area.
pub fn split<'a, Message: 'a>(
    direction: Direction,
    extent: Extent,
    first: Option<Element<'a, Message>>,
    second: Option<Element<'a, Message>>,
    on_change: impl Fn(Change) -> Message + 'a,
) -> Split<'a, Message> {
    let shows = [first.is_some(), second.is_some()];
    let pane =
        |pane: Option<Element<'a, Message>>| pane.unwrap_or_else(|| iced::widget::space().into());
    Split {
        panes: [pane(first), pane(second)],
        shows,
        direction,
        extent,
        least: [0.0; 2],
        on_change: Box::new(on_change),
    }
}

impl<Message> Split<'_, Message> {
    /// The least extent of each pane. The second pane gets its least extent first.
    #[must_use]
    pub fn least(mut self, first: f32, second: f32) -> Self {
        self.least = [first, second];
        self
    }

    fn along(&self, point: Point) -> f32 {
        match self.direction {
            Direction::Beside => point.x,
            Direction::Above => point.y,
        }
    }

    fn free(&self, area: Size) -> f32 {
        let length = match self.direction {
            Direction::Beside => area.width,
            Direction::Above => area.height,
        };
        (length - ISLAND_GAP).max(0.0)
    }

    fn keep(&self, first: f32, free: f32) -> f32 {
        let [least, rest] = self.least;
        first.max(least).min(free - rest).clamp(0.0, free).round()
    }

    fn first(&self, free: f32) -> f32 {
        let wanted = match self.extent {
            Extent::Pixels(pixels) => pixels,
            Extent::Share(share) => free * share,
        };
        self.keep(wanted, free)
    }

    fn pane(&self, area: Size, along: f32) -> Size {
        match self.direction {
            Direction::Beside => Size::new(along, area.height),
            Direction::Above => Size::new(area.width, along),
        }
    }

    /// The area between the two panes.
    fn gap(&self, layout: Layout<'_>) -> Option<Rectangle> {
        if self.shows != [true, true] {
            return None;
        }
        let area = layout.bounds();
        let first = layout.child(0).bounds();
        Some(match self.direction {
            Direction::Beside => Rectangle {
                x: first.x + first.width,
                width: ISLAND_GAP,
                ..area
            },
            Direction::Above => Rectangle {
                y: first.y + first.height,
                height: ISLAND_GAP,
                ..area
            },
        })
    }

    fn holds(&self, layout: Layout<'_>, cursor: mouse::Cursor) -> bool {
        self.gap(layout).is_some_and(|gap| {
            let reach = match self.direction {
                Direction::Beside => gap.expand([0.0, REACH]),
                Direction::Above => gap.expand([REACH, 0.0]),
            };
            cursor.is_over(reach)
        })
    }
}

#[derive(Default)]
struct State {
    /// The distance from the end of the first pane to the pointer.
    hold: Option<f32>,
    is_over: bool,
    last_click: Option<Click>,
}

impl<Message> Widget<Message, Theme, Renderer> for Split<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.panes.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.panes);
    }

    fn size(&self) -> Size<Length> {
        Size::new(Fill, Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let area = limits.max();
        let free = self.free(area);
        let (sizes, start) = match self.shows {
            [true, true] => {
                let first = self.first(free);
                let sizes = [self.pane(area, first), self.pane(area, free - first)];
                (sizes, first + ISLAND_GAP)
            }
            [true, false] => ([area, Size::ZERO], 0.0),
            _ => ([Size::ZERO, area], 0.0),
        };
        let place = match self.direction {
            Direction::Beside => Point::new(start, 0.0),
            Direction::Above => Point::new(0.0, start),
        };
        let nodes = self
            .panes
            .iter_mut()
            .zip(&mut tree.children)
            .zip(sizes)
            .zip([Point::ORIGIN, place])
            .map(|(((pane, tree), size), place)| {
                let limits = layout::Limits::new(Size::ZERO, size);
                pane.as_widget_mut()
                    .layout(tree, renderer, &limits)
                    .move_to(place)
            })
            .collect();
        layout::Node::with_children(area, nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        for ((pane, tree), layout) in self
            .panes
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            pane.as_widget_mut()
                .operate(tree, layout, renderer, operation);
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
        let is_over = self.holds(layout, cursor);
        let state = tree.state.downcast_mut::<State>();
        let end = |layout: Layout<'_>| {
            let first = layout.child(0).bounds();
            self.along(Point::new(first.x + first.width, first.y + first.height))
        };
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
                if is_over && let Some(pointer) = cursor.position() =>
            {
                let click = Click::new(pointer, mouse::Button::Left, state.last_click);
                state.last_click = Some(click);
                if click.kind() == Kind::Double {
                    state.hold = None;
                    shell.publish((self.on_change)(Change::Reset));
                } else {
                    state.hold = Some(self.along(pointer) - end(layout));
                }
                shell.capture_event();
                shell.request_redraw();
                return;
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if let Some(hold) = state.hold => {
                let area = layout.bounds();
                let free = self.free(area.size());
                let start = self.along(area.position());
                let first = self.keep(self.along(*position) - hold - start, free);
                let extent = match self.extent {
                    Extent::Pixels(_) => Extent::Pixels(first),
                    Extent::Share(_) => Extent::Share(first / free.max(1.0)),
                };
                if extent != self.extent {
                    shell.publish((self.on_change)(Change::Drag(extent)));
                }
                shell.capture_event();
                return;
            }
            // Without the focus, the window does not always get the release.
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
            | Event::Window(window::Event::Unfocused)
                if state.hold.take().is_some() =>
            {
                shell.publish((self.on_change)(Change::Release));
                shell.request_redraw();
            }
            _ => {}
        }
        if state.is_over != is_over {
            state.is_over = is_over;
            shell.request_redraw();
        }
        let cursor = if is_over || state.hold.is_some() {
            mouse::Cursor::Unavailable
        } else {
            cursor
        };
        for ((pane, tree), layout) in self
            .panes
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            pane.as_widget_mut().update(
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
        let is_held = tree.state.downcast_ref::<State>().hold.is_some();
        if is_held || self.holds(layout, cursor) {
            return match self.direction {
                Direction::Beside => mouse::Interaction::ResizingColumn,
                Direction::Above => mouse::Interaction::ResizingRow,
            };
        }
        self.panes
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((pane, tree), layout)| {
                pane.as_widget()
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
        for ((pane, tree), layout) in self.panes.iter().zip(&tree.children).zip(layout.children()) {
            pane.as_widget()
                .draw(tree, renderer, theme, style, layout, cursor, viewport);
        }
        let state = tree.state.downcast_ref::<State>();
        if (state.hold.is_some() || state.is_over)
            && let Some(gap) = self.gap(layout)
        {
            let inset = (ISLAND_GAP - LINE) / 2.0;
            let line = match self.direction {
                Direction::Beside => gap.shrink([ISLAND_GAP, inset]),
                Direction::Above => gap.shrink([inset, ISLAND_GAP]),
            };
            renderer.fill_quad(
                Quad {
                    bounds: line,
                    border: border::rounded(LINE / 2.0),
                    ..Quad::default()
                },
                colors(theme).accent,
            );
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
            &mut self.panes,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Split<'a, Message>> for Element<'a, Message> {
    fn from(split: Split<'a, Message>) -> Self {
        Element::new(split)
    }
}

#[cfg(test)]
mod tests {
    use iced::mouse::Interaction;
    use iced::widget::{button, container};

    use super::*;
    use crate::testing::Page;

    const FIRST: &str = "first";
    const SECOND: &str = "second";

    fn pane(name: &'static str) -> Element<'static, Change> {
        let press = button("Press").width(Fill).height(Fill);
        container(press.on_press(Change::Release))
            .id(name)
            .width(Fill)
            .height(Fill)
            .into()
    }

    fn panes(direction: Direction, extent: Extent) -> Element<'static, Change> {
        split(
            direction,
            extent,
            Some(pane(FIRST)),
            Some(pane(SECOND)),
            |change| change,
        )
        .least(40.0, 60.0)
        .into()
    }

    fn page(direction: Direction, extent: Extent) -> Page<Change> {
        Page::new(panes(direction, extent))
    }

    fn drag(page: &mut Page<Change>, from: Point, to: Point) -> Vec<Change> {
        page.point_at(from);
        let mut messages = page.press();
        let moved = mouse::Event::CursorMoved { position: to };
        messages.extend(page.send(&[Event::Mouse(moved)]));
        messages.extend(page.release());
        messages
    }

    /// The widths of the two panes in an area with a width of 200.
    fn widths(extent: Extent) -> (f32, f32) {
        let mut page = page(Direction::Beside, extent);
        (page.bounds(FIRST).width, page.bounds(SECOND).width)
    }

    #[test]
    fn the_second_pane_gets_the_rest_of_the_area() {
        assert_eq!(widths(Extent::Pixels(80.0)), (80.0, 114.0));
        assert_eq!(widths(Extent::Share(0.5)), (97.0, 97.0));
    }

    #[test]
    fn each_pane_keeps_its_least_width() {
        assert_eq!(widths(Extent::Pixels(10.0)), (40.0, 154.0));
        assert_eq!(widths(Extent::Pixels(500.0)), (134.0, 60.0));
    }

    #[test]
    fn a_pane_alone_fills_the_area() {
        let alone = split(
            Direction::Beside,
            Extent::Pixels(80.0),
            None,
            Some(pane(SECOND)),
            |change| change,
        );
        let mut page = Page::new(alone.into());

        assert_eq!(page.bounds(SECOND).width, 200.0);
    }

    #[test]
    fn a_drag_of_the_gap_changes_the_width_and_ends_with_the_release() {
        let mut page = page(Direction::Beside, Extent::Pixels(80.0));

        let messages = drag(&mut page, Point::new(83.0, 50.0), Point::new(103.0, 300.0));

        assert_eq!(
            messages,
            [Change::Drag(Extent::Pixels(100.0)), Change::Release]
        );
    }

    #[test]
    fn a_drag_of_the_gap_below_a_pane_changes_its_share() {
        let mut page = page(Direction::Above, Extent::Share(0.5));

        let messages = drag(&mut page, Point::new(50.0, 200.0), Point::new(50.0, 101.5));

        let [Change::Drag(Extent::Share(share)), Change::Release] = messages[..] else {
            panic!("{messages:?}");
        };
        assert!((share - 0.25).abs() < 0.01, "{share}");
    }

    #[test]
    fn a_double_click_on_the_gap_gives_the_usual_width() {
        let mut page = page(Direction::Beside, Extent::Pixels(120.0));
        let gap = Point::new(123.0, 50.0);

        let mut messages = drag(&mut page, gap, gap);
        messages.extend(drag(&mut page, gap, gap));

        assert_eq!(messages, [Change::Release, Change::Reset]);
    }

    #[test]
    fn the_gap_shows_that_a_person_can_drag_it() {
        let mut page = page(Direction::Beside, Extent::Pixels(80.0));

        page.point_at(Point::new(79.0, 50.0));
        assert_eq!(page.pointer(), Interaction::ResizingColumn);
        page.point_at(Point::new(40.0, 50.0));
        assert_eq!(page.pointer(), Interaction::Pointer);
    }
}
