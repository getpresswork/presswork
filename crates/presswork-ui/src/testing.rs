use iced::advanced::widget::operation::Outcome;
use iced::advanced::widget::operation::focusable::find_focused;
use iced::advanced::widget::{Id, Operation};
use iced::advanced::{clipboard, mouse};
use iced::{Element, Event, Rectangle, Size, Theme, Vector};
use iced_test::core::Pixels;
use iced_test::core::renderer::Headless;
use iced_test::core::widget::operation::{Scrollable, black_box};
use iced_test::runtime::user_interface::{Cache, UserInterface};

/// A view that keeps its focus and its scroll positions between the operations.
pub(crate) struct Page<Message: 'static> {
    ui: UserInterface<'static, Message, Theme, iced::Renderer>,
    renderer: iced::Renderer,
}

impl<Message: 'static> Page<Message> {
    pub(crate) fn new(view: Element<'static, Message>) -> Self {
        let mut renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
            iced::Font::DEFAULT,
            Pixels(14.0),
            Some("tiny-skia"),
        ))
        .unwrap();
        let size = Size::new(200.0, 400.0);
        let ui = UserInterface::build(view, size, Cache::default(), &mut renderer);
        Self { ui, renderer }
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
            is_shown: false,
        };
        self.ui.operate(&self.renderer, &mut place);
        place.is_shown
    }

    pub(crate) fn send(&mut self, events: &[Event]) -> Vec<Message> {
        let mut messages = Vec::new();
        let _ = self.ui.update(
            events,
            mouse::Cursor::Unavailable,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        messages
    }
}

struct Place {
    name: &'static str,
    area: Option<Rectangle>,
    is_shown: bool,
}

impl Place {
    fn found(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&Id::new(self.name)) {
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
