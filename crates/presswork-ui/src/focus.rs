use std::mem;

use iced::Rectangle;
use iced::advanced::widget::operation::{Focusable, Outcome};
use iced::advanced::widget::{Id, Operation};

pub const DIALOG: &str = "dialog";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    First,
    Next,
    Previous,
}

#[must_use]
pub fn step<T: Send + 'static>(step: Step) -> impl Operation<T> {
    Fields {
        step,
        enters: false,
        inside: false,
        dialogs: 0,
        found: Vec::new(),
    }
}

struct Field {
    dialog: usize,
    focused: bool,
}

struct Fields {
    step: Step,
    enters: bool,
    inside: bool,
    dialogs: usize,
    found: Vec<Field>,
}

impl Fields {
    fn next(&self) -> Option<Focus> {
        let fields: Vec<(usize, bool)> = self
            .found
            .iter()
            .enumerate()
            .filter(|(_, field)| field.dialog == self.dialogs)
            .map(|(index, field)| (index, field.focused))
            .collect();
        let current = fields.iter().position(|(_, focused)| *focused);
        let next = match (self.step, current) {
            (Step::First, Some(current)) => current,
            (Step::Next, Some(current)) => (current + 1) % fields.len(),
            (Step::Previous, Some(current)) => (current + fields.len() - 1) % fields.len(),
            (_, None) if self.dialogs == 0 => return None,
            (Step::First | Step::Next, None) => 0,
            (Step::Previous, None) => fields.len().saturating_sub(1),
        };
        Some(Focus {
            target: fields.get(next).map(|(index, _)| *index),
            seen: 0,
        })
    }
}

impl<T: Send + 'static> Operation<T> for Fields {
    fn container(&mut self, id: Option<&Id>, _bounds: Rectangle) {
        if id == Some(&Id::new(DIALOG)) {
            self.enters = true;
            self.dialogs += 1;
        }
    }

    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        let outer = self.inside;
        self.inside |= mem::take(&mut self.enters);
        operate(self);
        self.inside = outer;
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        self.found.push(Field {
            dialog: if self.inside { self.dialogs } else { 0 },
            focused: state.is_focused(),
        });
    }

    fn finish(&self) -> Outcome<T> {
        self.next()
            .map_or(Outcome::None, |focus| Outcome::Chain(Box::new(focus)))
    }
}

struct Focus {
    target: Option<usize>,
    seen: usize,
}

impl<T> Operation<T> for Focus {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if self.target != Some(self.seen) {
            state.unfocus();
        } else if !state.is_focused() {
            state.focus();
        }
        self.seen += 1;
    }
}

#[cfg(test)]
mod tests {
    use crate::widget::text_input;
    use iced::advanced::widget::operation::focusable::{find_focused, focus};
    use iced::widget::{column, container, stack};
    use iced::{Element, Size};
    use iced_test::core::Pixels;
    use iced_test::core::renderer::Headless;
    use iced_test::runtime::user_interface::{Cache, UserInterface};

    use super::*;

    fn fields(names: &[&'static str]) -> Element<'static, ()> {
        column(
            names
                .iter()
                .map(|name| text_input("", "").id(*name).on_input(|_| ()).into()),
        )
        .into()
    }

    fn dialog(names: &[&'static str]) -> Element<'static, ()> {
        container(fields(names)).id(DIALOG).into()
    }

    fn focused(view: Element<'static, ()>, from: Option<&'static str>, steps: &[Step]) -> String {
        let mut renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
            iced::Font::DEFAULT,
            Pixels(14.0),
            Some("tiny-skia"),
        ))
        .unwrap();
        let size = Size::new(200.0, 400.0);
        let mut ui = UserInterface::<(), iced::Theme, iced::Renderer>::build(
            view,
            size,
            Cache::default(),
            &mut renderer,
        );
        let mut operations: Vec<Box<dyn Operation>> = Vec::new();
        if let Some(from) = from {
            operations.push(Box::new(focus(Id::new(from))));
        }
        for next in steps {
            operations.push(Box::new(step(*next)));
        }
        for mut operation in operations {
            loop {
                ui.operate(&renderer, operation.as_mut());
                match operation.finish() {
                    Outcome::Chain(next) => operation = next,
                    _ => break,
                }
            }
        }
        let mut found = find_focused();
        ui.operate(
            &renderer,
            &mut iced_test::core::widget::operation::black_box(&mut found),
        );
        match found.finish() {
            Outcome::Some(id) => ["page", "one", "two", "three", "over"]
                .into_iter()
                .find(|name| Id::new(name) == id)
                .unwrap()
                .to_owned(),
            _ => "nothing".to_owned(),
        }
    }

    fn page_with_dialog() -> Element<'static, ()> {
        stack![fields(&["page"]), dialog(&["one", "two", "three"])].into()
    }

    #[test]
    fn the_steps_go_around_in_the_dialog() {
        use Step::{First, Next, Previous};

        for (steps, field) in [
            (&[First][..], "one"),
            (&[Next], "one"),
            (&[Previous], "three"),
            (&[First, Next], "two"),
            (&[First, Next, Next, Next], "one"),
            (&[First, Previous], "three"),
        ] {
            assert_eq!(focused(page_with_dialog(), Some("page"), steps), field);
        }
    }

    #[test]
    fn the_first_step_keeps_the_field_that_the_dialog_selected() {
        let field = focused(page_with_dialog(), Some("two"), &[Step::First]);

        assert_eq!(field, "two");
    }

    #[test]
    fn the_last_dialog_gets_the_steps() {
        let view = stack![dialog(&["one", "two"]), dialog(&["over"])];

        assert_eq!(focused(view.into(), Some("one"), &[Step::Next]), "over");
    }

    #[test]
    fn a_dialog_without_fields_takes_the_focus_from_the_page() {
        let view = stack![fields(&["page"]), dialog(&[])];

        let field = focused(view.into(), Some("page"), &[Step::First]);

        assert_eq!(field, "nothing");
    }

    #[test]
    fn a_page_without_a_dialog_steps_only_from_a_field_with_the_focus() {
        let page = || fields(&["one", "two"]);

        assert_eq!(focused(page(), Some("two"), &[Step::Next]), "one");
        assert_eq!(focused(page(), None, &[Step::Next]), "nothing");
    }
}
