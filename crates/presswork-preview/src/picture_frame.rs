//! The frame of a picture on a page. A person pulls a corner of it to change the size.

use std::time::{Duration, Instant};

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::text::{self, Renderer as _, Text};
use iced::advanced::widget::{Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse};
use iced::alignment::Vertical;
use iced::{
    Border, Color, Element, Event, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector,
    keyboard, window,
};
use presswork_typst::{Area, Picture, Resized};
use presswork_ui::color::Colors;
use presswork_ui::line::width_of;
use presswork_ui::{font, font_size, line_height, space as gap};

/// The frame stays for this time if no new pages come after a change.
const LONGEST_WAIT: Duration = Duration::from_secs(2);
const LINE: f32 = 1.5;
const HANDLE: f32 = 8.0;
const HANDLE_RADIUS: f32 = 2.0;
/// The distance from a corner at which the pointer takes it.
const REACH: f32 = 8.0;
/// A picture with a shorter side has no space for the corners.
const SHORTEST: f32 = 24.0;
const LABEL_RADIUS: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Corner {
    is_right: bool,
    is_bottom: bool,
}

const CORNERS: [Corner; 4] = [
    Corner {
        is_right: false,
        is_bottom: false,
    },
    Corner {
        is_right: true,
        is_bottom: false,
    },
    Corner {
        is_right: false,
        is_bottom: true,
    },
    Corner {
        is_right: true,
        is_bottom: true,
    },
];

impl Corner {
    fn of(self, bounds: Rectangle) -> Point {
        Point::new(
            bounds.x + if self.is_right { bounds.width } else { 0.0 },
            bounds.y + if self.is_bottom { bounds.height } else { 0.0 },
        )
    }

    fn pointer(self) -> mouse::Interaction {
        if self.is_right == self.is_bottom {
            mouse::Interaction::ResizingDiagonallyDown
        } else {
            mouse::Interaction::ResizingDiagonallyUp
        }
    }

    /// The direction from the point that stays to this corner.
    fn direction(self, bounds: Rectangle, is_centered: bool) -> Vector {
        let width = if is_centered {
            bounds.width / 2.0
        } else {
            bounds.width
        };
        Vector::new(
            if self.is_right { width } else { -width },
            if self.is_bottom {
                bounds.height
            } else {
                -bounds.height
            },
        )
    }

    /// The bounds with a new width and the same proportions.
    fn resized(self, bounds: Rectangle, width: f32, is_centered: bool) -> Rectangle {
        let height = bounds.height * width / bounds.width;
        let x = if is_centered {
            bounds.x + (bounds.width - width) / 2.0
        } else if self.is_right {
            bounds.x
        } else {
            bounds.x + bounds.width - width
        };
        let y = if self.is_bottom {
            bounds.y
        } else {
            bounds.y + bounds.height - height
        };
        Rectangle::new(Point::new(x, y), Size::new(width, height))
    }
}

/// The place of the page in the widget.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Place {
    /// The pixels for one point of the page.
    pub(crate) scale: f32,
    /// The pixels before the edge of the trimmed page.
    pub(crate) bleed: Vector,
}

impl Place {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "page coordinates are far below the limits of f32"
    )]
    fn bounds(self, area: Area) -> Rectangle {
        Rectangle::new(
            Point::new(area.x as f32, area.y as f32),
            Size::new(area.width as f32, area.height as f32),
        ) * self.scale
            + self.bleed
    }
}

/// The pages that the pictures belong to, and the number of the page.
pub(crate) type Pages = (u64, usize);

pub(crate) struct PictureFrames<'a, Message> {
    pages: Pages,
    place: Place,
    find: Box<dyn Fn() -> Vec<Picture> + 'a>,
    on_resize: Box<dyn Fn(Resized) -> Message + 'a>,
}

/// The pictures are found when the pointer comes to the page for the first time.
pub(crate) fn picture_frames<'a, Message>(
    pages: Pages,
    place: Place,
    find: impl Fn() -> Vec<Picture> + 'a,
    on_resize: impl Fn(Resized) -> Message + 'a,
) -> PictureFrames<'a, Message> {
    PictureFrames {
        pages,
        place,
        find: Box::new(find),
        on_resize: Box::new(on_resize),
    }
}

#[derive(Debug)]
struct Pull {
    picture: Picture,
    corner: Corner,
    /// The distance from the corner to the pointer at the start.
    offset: Vector,
    /// The width on the page, in points.
    width: f64,
}

#[derive(Default)]
struct State {
    pages: Option<Pages>,
    pictures: Vec<Picture>,
    hovered: Option<(usize, Option<Corner>)>,
    pull: Option<Pull>,
    /// The new bounds of a picture, until the new pages come.
    changed: Option<(Rectangle, Instant)>,
}

impl State {
    /// The pictures can be at a different place on new pages.
    fn follow(&mut self, pages: Pages, find: impl Fn() -> Vec<Picture>) {
        if self.pages == Some(pages) {
            return;
        }
        self.pages = Some(pages);
        self.pictures = find();
        self.hovered = None;
        self.changed = None;
        if let Some(pull) = &mut self.pull {
            let same = self
                .pictures
                .iter()
                .find(|picture| picture.area == pull.picture.area);
            match same {
                Some(picture) => pull.picture = picture.clone(),
                None => self.pull = None,
            }
        }
    }

    fn at(&self, place: Place, point: Point) -> Option<(usize, Option<Corner>)> {
        self.pictures
            .iter()
            .enumerate()
            .rev()
            .find_map(|(index, picture)| {
                let bounds = place.bounds(picture.area);
                if bounds.width.min(bounds.height) < SHORTEST {
                    return None;
                }
                let corner = CORNERS.into_iter().find(|corner| {
                    let distance = point - corner.of(bounds);
                    distance.x.abs().max(distance.y.abs()) <= REACH
                });
                (corner.is_some() || bounds.contains(point)).then_some((index, corner))
            })
    }
}

impl Pull {
    fn to(&mut self, place: Place, point: Point) {
        let bounds = place.bounds(self.picture.area);
        let direction = self.corner.direction(bounds, self.picture.is_centered);
        let still = self.corner.of(bounds) - direction;
        let reached = point - self.offset - still;
        let length = direction.x.mul_add(direction.x, direction.y * direction.y);
        let ratio = reached.x.mul_add(direction.x, reached.y * direction.y) / length;
        let smallest = SHORTEST / bounds.width.min(bounds.height);
        self.width = self
            .picture
            .nearest(self.picture.area.width * f64::from(ratio.max(smallest)));
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "page coordinates are far below the limits of f32"
    )]
    fn bounds(&self, place: Place) -> Rectangle {
        self.corner.resized(
            place.bounds(self.picture.area),
            self.width as f32 * place.scale,
            self.picture.is_centered,
        )
    }

    fn is_change(&self) -> bool {
        self.picture.value(self.width) != self.picture.value(self.picture.area.width)
    }
}

impl<Message> Widget<Message, Theme, Renderer> for PictureFrames<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::default())
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        _tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        layout::atomic(limits, Length::Fill, Length::Fill)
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
        let state = tree.state.downcast_mut::<State>();
        let origin = layout.position() - Point::ORIGIN;
        // A pull goes on when the pointer leaves the pages.
        let point = cursor.land().position().map(|point| point - origin);
        if state.pull.is_some() || state.changed.is_some() {
            state.follow(self.pages, &self.find);
        }
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(pull) = &mut state.pull {
                    if let Some(point) = point {
                        pull.to(self.place, point);
                    }
                    shell.request_redraw();
                    shell.capture_event();
                    return;
                }
                let hovered = cursor.position_over(layout.bounds()).and_then(|point| {
                    state.follow(self.pages, &self.find);
                    state.at(self.place, point - origin)
                });
                if state.hovered != hovered {
                    state.hovered = hovered;
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::CursorLeft) => {
                if state.pull.is_none() && state.hovered.take().is_some() {
                    shell.request_redraw();
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let Some(point) = cursor.position_over(layout.bounds()) else {
                    return;
                };
                let point = point - origin;
                state.follow(self.pages, &self.find);
                if let Some((index, Some(corner))) = state.at(self.place, point) {
                    let picture = state.pictures[index].clone();
                    state.changed = None;
                    state.pull = Some(Pull {
                        corner,
                        offset: point - corner.of(self.place.bounds(picture.area)),
                        width: picture.area.width,
                        picture,
                    });
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if let Some(pull) = state.pull.take() {
                    if pull.is_change() {
                        state.changed = Some((pull.bounds(self.place), Instant::now()));
                        shell.publish((self.on_resize)(pull.picture.resized(pull.width)));
                    }
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Named(keyboard::key::Named::Escape),
                ..
            }) => {
                if state.pull.take().is_some() {
                    shell.request_redraw();
                    shell.capture_event();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                if let Some((_, since)) = state.changed {
                    if now.saturating_duration_since(since) < LONGEST_WAIT {
                        shell.request_redraw_at(since + LONGEST_WAIT);
                    } else {
                        state.changed = None;
                    }
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();
        if let Some(pull) = &state.pull {
            return pull.corner.pointer();
        }
        match state.hovered {
            Some((_, Some(corner))) if cursor.is_over(layout.bounds()) => corner.pointer(),
            _ => mouse::Interaction::None,
        }
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let is_current = state.pages == Some(self.pages);
        let hovered = state
            .hovered
            .filter(|_| is_current && cursor.is_over(layout.bounds()))
            .and_then(|(index, _)| state.pictures.get(index));
        let (bounds, value) = match (&state.pull, state.changed, hovered) {
            (Some(pull), _, _) => (
                pull.bounds(self.place),
                Some(pull.picture.value(pull.width)),
            ),
            (None, Some((bounds, _)), _) if is_current => (bounds, None),
            (None, _, Some(picture)) => (self.place.bounds(picture.area), None),
            _ => return,
        };
        let bounds = bounds + (layout.position() - Point::ORIGIN);
        let colors = presswork_ui::theme::colors(theme);
        renderer.with_layer(*viewport, |renderer| {
            draw_box(
                renderer,
                bounds,
                Color::TRANSPARENT,
                colors.accent_fill,
                0.0,
            );
            for corner in CORNERS {
                let point = corner.of(bounds) - Vector::new(HANDLE / 2.0, HANDLE / 2.0);
                draw_box(
                    renderer,
                    Rectangle::new(point, Size::new(HANDLE, HANDLE)),
                    Color::WHITE,
                    colors.accent_fill,
                    HANDLE_RADIUS,
                );
            }
            if let Some(value) = value {
                draw_label(renderer, bounds, value, colors, *viewport);
            }
        });
    }
}

fn draw_box(renderer: &mut Renderer, bounds: Rectangle, fill: Color, line: Color, radius: f32) {
    renderer.fill_quad(
        Quad {
            bounds,
            border: Border {
                color: line,
                width: LINE,
                radius: radius.into(),
            },
            ..Quad::default()
        },
        fill,
    );
}

/// The size, in the middle below the picture. It stays in the visible part of the page.
fn draw_label(
    renderer: &mut Renderer,
    picture: Rectangle,
    value: String,
    colors: &Colors,
    visible: Rectangle,
) {
    let words = Size::new(
        width_of(&value, font_size::CAPTION, font::UI).ceil(),
        line_height::CAPTION
            .to_absolute(Pixels(font_size::CAPTION))
            .0,
    );
    let size = Size::new(
        2.0f32.mul_add(gap::S, words.width),
        2.0f32.mul_add(gap::XXS, words.height),
    );
    let lowest = visible.y + visible.height - size.height - gap::S;
    let label = Rectangle::new(
        Point::new(
            picture.center_x() - size.width / 2.0,
            (picture.y + picture.height + gap::S).min(lowest),
        ),
        size,
    );
    draw_box(
        renderer,
        label,
        colors.accent_fill,
        colors.accent_fill,
        LABEL_RADIUS,
    );
    renderer.fill_text(
        Text {
            content: value,
            bounds: Size::new(words.width + 1.0, words.height),
            size: Pixels(font_size::CAPTION),
            line_height: line_height::CAPTION,
            font: font::UI,
            align_x: text::Alignment::Left,
            align_y: Vertical::Top,
            shaping: text::Shaping::Advanced,
            wrapping: text::Wrapping::None,
        },
        label.position() + Vector::new(gap::S, gap::XXS),
        colors.on_accent,
        label,
    );
}

impl<'a, Message: 'a> From<PictureFrames<'a, Message>> for Element<'a, Message> {
    fn from(frames: PictureFrames<'a, Message>) -> Self {
        Element::new(frames)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    use iced::advanced::clipboard;
    use iced_test::core::renderer::Headless;
    use iced_test::runtime::user_interface::{Cache, State as Shown, UserInterface};
    use iced_test::simulator;
    use presswork_typst::{Analysis, Fonts, World, analyze};

    use super::*;
    use crate::testing::pixel;

    /// A page of 240 by 200 points with a text area of 200 points.
    const PAGE: &str = "#set page(width: 240pt, height: 200pt, margin: 20pt)\n";
    const PLATE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40pt\" \
                         height=\"20pt\"><rect width=\"40\" height=\"20\"/></svg>";
    const PLACE: Place = Place {
        scale: 1.0,
        bleed: Vector::ZERO,
    };
    const SIZE: Size = Size::new(240.0, 200.0);

    fn analysis(text: &str) -> Analysis {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("plate.svg"), PLATE).unwrap();
        let world = World::open(
            Arc::new(Fonts::embedded()),
            None,
            folder.path().to_path_buf(),
            Path::new("main.typ"),
        );
        let output = analyze(&Mutex::new(world), &format!("{PAGE}{text}"));
        assert!(output.has_pages(), "{:?}", output.diagnostics);
        output.analysis.unwrap()
    }

    /// The widget keeps its state between two views, as in the app.
    struct Page<'a> {
        ui: UserInterface<'a, Resized, Theme, Renderer>,
        renderer: Renderer,
        cursor: mouse::Cursor,
        pointer: mouse::Interaction,
    }

    impl<'a> Page<'a> {
        fn new(analysis: &'a Analysis) -> Self {
            Self::with(picture_frames(
                (1, 0),
                PLACE,
                || analysis.pictures(0),
                |resized| resized,
            ))
        }

        fn with(frames: PictureFrames<'a, Resized>) -> Self {
            let mut renderer = iced::futures::executor::block_on(<Renderer as Headless>::new(
                iced::Font::DEFAULT,
                Pixels(14.0),
                Some("tiny-skia"),
            ))
            .unwrap();
            let ui = UserInterface::build(frames, SIZE, Cache::default(), &mut renderer);
            Self {
                ui,
                renderer,
                cursor: mouse::Cursor::Unavailable,
                pointer: mouse::Interaction::None,
            }
        }

        fn showing(mut self, frames: PictureFrames<'a, Resized>) -> Self {
            let cache = self.ui.into_cache();
            self.ui = UserInterface::build(frames, SIZE, cache, &mut self.renderer);
            self
        }

        fn send(&mut self, event: Event) -> Vec<Resized> {
            let mut messages = Vec::new();
            let (shown, _) = self.ui.update(
                &[event],
                self.cursor,
                &mut self.renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            if let Shown::Updated {
                mouse_interaction, ..
            } = shown
            {
                self.pointer = mouse_interaction;
            }
            messages
        }

        fn point_at(&mut self, x: f32, y: f32) {
            self.move_to(mouse::Cursor::Available(Point::new(x, y)));
        }

        fn move_to(&mut self, cursor: mouse::Cursor) {
            self.cursor = cursor;
            self.send(moved(cursor));
        }

        fn press(&mut self) {
            self.send(Event::Mouse(mouse::Event::ButtonPressed(
                mouse::Button::Left,
            )));
        }

        fn release(&mut self) -> Vec<Resized> {
            self.send(Event::Mouse(mouse::Event::ButtonReleased(
                mouse::Button::Left,
            )))
        }

        fn pull(&mut self, from: (f32, f32), to: (f32, f32)) -> Vec<String> {
            self.point_at(from.0, from.1);
            self.press();
            self.point_at(to.0, to.1);
            values(self.release())
        }
    }

    fn moved(cursor: mouse::Cursor) -> Event {
        let position = cursor.land().position().unwrap();
        Event::Mouse(mouse::Event::CursorMoved { position })
    }

    fn values(messages: Vec<Resized>) -> Vec<String> {
        messages
            .into_iter()
            .flat_map(|resized| resized.edits)
            .map(|(_, value)| value)
            .collect()
    }

    /// A picture of 100 by 50 points in the upper left corner of the text area.
    const PLAIN: &str = "#image(\"plate.svg\", width: 50%)";

    #[test]
    fn a_corner_changes_the_size_and_the_opposite_corner_stays() {
        for (from, to, expected) in [
            ((120.0, 70.0), (170.0, 95.0), "75%"),
            ((20.0, 20.0), (70.0, 45.0), "25%"),
            ((120.0, 20.0), (140.0, 10.0), "60%"),
            ((20.0, 70.0), (40.0, 60.0), "40%"),
        ] {
            let analysis = analysis(PLAIN);

            assert_eq!(Page::new(&analysis).pull(from, to), [expected]);
        }
    }

    #[test]
    fn a_figure_changes_on_both_sides_of_its_middle() {
        let analysis = analysis("#figure(image(\"plate.svg\", width: 50%))");

        let values = Page::new(&analysis).pull((170.0, 70.0), (195.0, 95.0));

        assert_eq!(values, ["75%"]);
    }

    #[test]
    fn the_place_in_the_corner_does_not_change_the_size() {
        let analysis = analysis(PLAIN);

        assert_eq!(
            Page::new(&analysis).pull((124.0, 73.0), (124.0, 73.0)),
            [""; 0]
        );
        assert_eq!(
            Page::new(&analysis).pull((124.0, 73.0), (174.0, 98.0)),
            ["75%"]
        );
    }

    #[test]
    fn a_click_on_the_picture_stays_free_for_the_page() {
        let analysis = analysis(PLAIN);
        let mut page = Page::new(&analysis);

        assert_eq!(page.pull((70.0, 45.0), (170.0, 95.0)), [""; 0]);
        assert_eq!(page.pointer, mouse::Interaction::None);
    }

    #[test]
    fn the_pointer_shows_the_direction_of_the_corner() {
        let analysis = analysis(PLAIN);
        let mut page = Page::new(&analysis);

        page.point_at(120.0, 70.0);
        assert_eq!(page.pointer, mouse::Interaction::ResizingDiagonallyDown);
        page.point_at(120.0, 20.0);
        assert_eq!(page.pointer, mouse::Interaction::ResizingDiagonallyUp);
        page.point_at(200.0, 150.0);
        assert_eq!(page.pointer, mouse::Interaction::None);
    }

    #[test]
    fn escape_ends_a_pull_without_a_change() {
        let analysis = analysis(PLAIN);
        let mut page = Page::new(&analysis);
        page.point_at(120.0, 70.0);
        page.press();
        page.point_at(170.0, 95.0);

        page.send(Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Escape),
            modified_key: keyboard::Key::Named(keyboard::key::Named::Escape),
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::Escape),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        }));

        assert_eq!(values(page.release()), [""; 0]);
    }

    #[test]
    fn a_pull_goes_on_when_the_pointer_leaves_the_pages() {
        let analysis = analysis(PLAIN);
        let mut page = Page::new(&analysis);
        page.point_at(120.0, 70.0);
        page.press();

        page.move_to(mouse::Cursor::Levitating(Point::new(170.0, 95.0)));

        assert_eq!(values(page.release()), ["75%"]);
    }

    #[test]
    fn a_picture_that_is_too_small_has_no_corners() {
        let analysis = analysis("#image(\"plate.svg\", width: 20%)");

        assert_eq!(
            Page::new(&analysis).pull((60.0, 40.0), (120.0, 70.0)),
            [""; 0]
        );
    }

    fn pulled_to_new_pages(text: &str) -> Vec<String> {
        let first = analysis(PLAIN);
        let second = analysis(text);
        let mut page = Page::new(&first);
        page.point_at(120.0, 70.0);
        page.press();

        let mut page = page.showing(picture_frames(
            (2, 0),
            PLACE,
            || second.pictures(0),
            |resized| resized,
        ));
        page.point_at(170.0, 95.0);
        values(page.release())
    }

    #[test]
    fn a_pull_goes_on_after_new_pages_if_the_picture_is_at_the_same_place() {
        assert_eq!(
            pulled_to_new_pages("#image(\"plate.svg\", width: 100pt)\nInk."),
            ["150pt"]
        );
        assert_eq!(
            pulled_to_new_pages("Ink.\n#image(\"plate.svg\", width: 100pt)"),
            [""; 0]
        );
    }

    #[test]
    fn a_frame_shows_around_the_picture_below_the_pointer() {
        let analysis = analysis("#image(\"plate.svg\", width: 50%)");
        let blue = |point: Point| {
            let mut ui = simulator(picture_frames(
                (1, 0),
                PLACE,
                || analysis.pictures(0),
                |resized: Resized| resized,
            ));
            ui.point_at(point);
            let _ = ui.simulate([moved(mouse::Cursor::Available(point))]);
            let folder = tempfile::tempdir().unwrap();
            ui.snapshot(&presswork_ui::theme::light())
                .unwrap()
                .matches_image(folder.path().join("frame"))
                .unwrap();
            // The snapshot has two pixels for each point.
            let [red, _, blue, _] = pixel(folder.path(), 140, 41);
            blue.saturating_sub(red) > 60
        };

        assert!(blue(Point::new(70.0, 45.0)));
        assert!(!blue(Point::new(200.0, 150.0)));
    }
}
