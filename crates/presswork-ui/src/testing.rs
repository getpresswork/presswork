use std::borrow::Cow;
use std::time::Instant;

use iced::advanced::graphics::text::font_system;
use iced::advanced::widget::operation::Outcome;
use iced::advanced::widget::operation::focusable::find_focused;
use iced::advanced::widget::{Id, Operation};
use iced::advanced::{clipboard, mouse, renderer};
use iced::{Color, Element, Event, Point, Rectangle, Size, Theme, Vector, window};
use iced_test::core::Pixels;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::operation::scrollable::{AbsoluteOffset, scroll_to};
use iced_test::core::widget::operation::{Scrollable, black_box};
use iced_test::runtime::user_interface::{Cache, State, UserInterface};

use crate::font;
use crate::theme::light;

const SIZE: Size = Size::new(200.0, 400.0);
const PICTURE: Size<u32> = Size::new(200, 400);

pub(crate) fn load_icons() {
    font_system()
        .write()
        .unwrap()
        .load_font(Cow::Borrowed(font::LUCIDE));
}

/// A view that keeps its focus and its scroll positions between the operations.
pub(crate) struct Page<Message: 'static> {
    ui: UserInterface<'static, Message, Theme, iced::Renderer>,
    renderer: iced::Renderer,
    size: Size,
    cursor: mouse::Cursor,
    state: State,
    pub(crate) clipboard: Memory,
}

/// A clipboard that only the test sees.
#[derive(Debug, Default)]
pub(crate) struct Memory(pub(crate) Option<String>);

impl clipboard::Clipboard for Memory {
    fn read(&self, _kind: clipboard::Kind) -> Option<String> {
        self.0.clone()
    }

    fn write(&mut self, _kind: clipboard::Kind, contents: String) {
        self.0 = Some(contents);
    }
}

impl<Message: 'static> Page<Message> {
    pub(crate) fn new(view: Element<'static, Message>) -> Self {
        let mut renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
            iced::Font::DEFAULT,
            Pixels(14.0),
            Some("tiny-skia"),
        ))
        .unwrap();
        let ui = UserInterface::build(view, SIZE, Cache::default(), &mut renderer);
        Self {
            ui,
            renderer,
            size: SIZE,
            cursor: mouse::Cursor::Unavailable,
            state: State::Outdated,
            clipboard: Memory::default(),
        }
    }

    pub(crate) fn resized(mut self, size: Size) -> Self {
        self.ui = self.ui.relayout(size, &mut self.renderer);
        self.size = size;
        self
    }

    /// The same page after a message changed its view.
    pub(crate) fn showing(mut self, view: Element<'static, Message>) -> Self {
        let cache = self.ui.into_cache();
        self.ui = UserInterface::build(view, self.size, cache, &mut self.renderer);
        self
    }

    pub(crate) fn operate(&mut self, operation: impl Operation + 'static) {
        let mut operation: Box<dyn Operation> = Box::new(operation);
        loop {
            self.ui.operate(&self.renderer, operation.as_mut());
            match operation.finish() {
                Outcome::Chain(next) => operation = next,
                _ => return,
            }
        }
    }

    pub(crate) fn focused(&mut self, names: &[&'static str]) -> String {
        let mut found = find_focused();
        self.ui.operate(&self.renderer, &mut black_box(&mut found));
        match found.finish() {
            Outcome::Some(id) => names
                .iter()
                .find(|name| Id::new(name) == id)
                .unwrap()
                .to_string(),
            _ => "nothing".to_owned(),
        }
    }

    /// Whether all of the element with this name is in the scroll area around it.
    pub(crate) fn shows(&mut self, name: &'static str) -> bool {
        let mut place = Place {
            name,
            area: None,
            bounds: None,
            is_shown: false,
        };
        self.ui.operate(&self.renderer, &mut place);
        place.is_shown
    }

    pub(crate) fn bounds(&mut self, name: &'static str) -> Rectangle {
        self.find(name).unwrap()
    }

    pub(crate) fn has(&mut self, name: &'static str) -> bool {
        self.find(name).is_some()
    }

    /// Moves the content of a scroll area, as the wheel does.
    pub(crate) fn scroll(&mut self, name: &'static str, offset: Vector) {
        self.operate(scroll_to::<()>(
            Id::new(name),
            AbsoluteOffset {
                x: Some(offset.x),
                y: Some(offset.y),
            },
        ));
        self.send(&[Event::Window(
            window::Event::RedrawRequested(Instant::now()),
        )]);
    }

    pub(crate) fn offset(&mut self, name: &'static str) -> Vector {
        let mut offset = Offset {
            name,
            offset: Vector::ZERO,
        };
        self.ui.operate(&self.renderer, &mut offset);
        offset.offset
    }

    fn find(&mut self, name: &'static str) -> Option<Rectangle> {
        let mut place = Place {
            name,
            area: None,
            bounds: None,
            is_shown: false,
        };
        self.ui.operate(&self.renderer, &mut place);
        place.bounds
    }

    pub(crate) fn send(&mut self, events: &[Event]) -> Vec<Message> {
        let mut messages = Vec::new();
        let (state, _) = self.ui.update(
            events,
            self.cursor,
            &mut self.renderer,
            &mut self.clipboard,
            &mut messages,
        );
        self.state = state;
        messages
    }

    pub(crate) fn point_at(&mut self, position: Point) {
        self.cursor = mouse::Cursor::Available(position);
        self.send(&[Event::Mouse(mouse::Event::CursorMoved { position })]);
    }

    pub(crate) fn press(&mut self) -> Vec<Message> {
        self.send(&[Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))])
    }

    pub(crate) fn release(&mut self) -> Vec<Message> {
        self.send(&[Event::Mouse(mouse::Event::ButtonReleased(
            mouse::Button::Left,
        ))])
    }

    pub(crate) fn right_press(&mut self) -> Vec<Message> {
        self.send(&[Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Right,
        ))])
    }

    /// The area of a text in the page or in its open menu.
    pub(crate) fn words(&mut self, words: &'static str) -> Option<Rectangle> {
        let mut found = Words { words, area: None };
        self.ui.operate(&self.renderer, &mut found);
        found.area
    }

    pub(crate) fn drag(&mut self, from: Point, to: Point) -> Vec<Message> {
        self.point_at(from);
        let mut messages = self.press();
        self.point_at(to);
        messages.extend(self.release());
        messages
    }

    /// The shape of the pointer after the last event.
    pub(crate) fn pointer(&self) -> mouse::Interaction {
        match self.state {
            State::Updated {
                mouse_interaction, ..
            } => mouse_interaction,
            State::Outdated => mouse::Interaction::None,
        }
    }

    /// The time at which the page asked for its next picture.
    pub(crate) fn next_picture(&self) -> Option<Instant> {
        match self.state {
            State::Updated {
                redraw_request: window::RedrawRequest::At(time),
                ..
            } => Some(time),
            _ => None,
        }
    }

    pub(crate) fn picture(&mut self, now: Instant) -> Vec<u8> {
        self.send(&[Event::Window(window::Event::RedrawRequested(now))]);
        let style = renderer::Style {
            text_color: Color::BLACK,
        };
        self.ui
            .draw(&mut self.renderer, &light(), &style, self.cursor);
        self.renderer.screenshot(PICTURE, 1.0, Color::WHITE)
    }
}

struct Offset {
    name: &'static str,
    offset: Vector,
}

impl Operation for Offset {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        if id == Some(&Id::new(self.name)) {
            self.offset = translation;
        }
    }
}

struct Words {
    words: &'static str,
    area: Option<Rectangle>,
}

impl Operation for Words {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn text(&mut self, _id: Option<&Id>, bounds: Rectangle, text: &str) {
        if text == self.words {
            self.area = Some(bounds);
        }
    }
}

struct Place {
    name: &'static str,
    area: Option<Rectangle>,
    bounds: Option<Rectangle>,
    is_shown: bool,
}

impl Place {
    fn found(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&Id::new(self.name)) {
            self.bounds = Some(bounds);
            self.is_shown = self.area.is_none_or(|area| bounds.is_within(&area));
        }
    }
}

impl Operation for Place {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        self.found(id, bounds);
    }

    fn focusable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        _state: &mut dyn iced::advanced::widget::operation::Focusable,
    ) {
        self.found(id, bounds);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.area = Some(bounds + translation);
    }
}
