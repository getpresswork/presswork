use std::mem;

use iced::advanced::widget::operation::scrollable::{AbsoluteOffset, Scrollable};
use iced::advanced::widget::operation::{Focusable, Outcome, TextInput};
use iced::advanced::widget::{Id, Operation};
use iced::widget::container;
use iced::{Element, Rectangle, Vector};

use crate::control::CONTROL;
use crate::space;

pub const DIALOG: &str = "dialog";
pub const PROBLEM: &str = "problem";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The first text field of a dialog.
    First,
    Next,
    Previous,
    /// The field before the first problem.
    Problem,
}

/// Marks a text about a wrong value, so that [`Step::Problem`] finds it.
pub fn problem<'a, Message: 'a>(text: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(text).id(PROBLEM).into()
}

/// Moves the focus. The scroll area around the new place shows it.
#[must_use]
pub fn step<T: Send + 'static>(step: Step) -> impl Operation<T> {
    Fields {
        step,
        enters: false,
        inside: false,
        dialogs: 0,
        found: Vec::new(),
        problem: None,
        areas: Areas::default(),
    }
}

/// Reports which element has the focus. A control without a name has the name
/// [`CONTROL`].
#[must_use]
pub fn focused() -> impl Operation<Option<Id>> {
    Focused(None)
}

struct Focused(Option<Id>);

impl Operation<Option<Id>> for Focused {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Option<Id>>)) {
        operate(self);
    }

    fn focusable(&mut self, id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if state.is_focused() {
            self.0 = id.cloned();
        }
    }

    fn finish(&self) -> Outcome<Option<Id>> {
        Outcome::Some(self.0.clone())
    }
}

struct Field {
    dialog: usize,
    focused: bool,
    is_control: bool,
    scroll: Option<Scroll>,
}

struct Fields {
    step: Step,
    enters: bool,
    inside: bool,
    dialogs: usize,
    found: Vec<Field>,
    /// The number of fields before the problem, and its place.
    problem: Option<(usize, Option<Scroll>)>,
    areas: Areas,
}

/// The scroll areas around the current widget.
#[derive(Default)]
struct Areas {
    seen: usize,
    enters: Option<Area>,
    around: Vec<Area>,
}

#[derive(Clone, Copy)]
struct Area {
    index: usize,
    view: Rectangle,
    translation: Vector,
}

/// A new position of a scroll area.
#[derive(Clone, Copy)]
struct Scroll {
    area: usize,
    top: f32,
}

impl Areas {
    fn area(&mut self, view: Rectangle, translation: Vector) {
        self.enters = Some(Area {
            index: self.seen,
            view,
            translation,
        });
        self.seen += 1;
    }

    fn enter(&mut self) -> bool {
        let area = self.enters.take();
        self.around.extend(area);
        area.is_some()
    }

    /// The scroll that shows the full place, if a part of it is out of view.
    fn scroll_to(&self, place: Rectangle) -> Option<Scroll> {
        let area = self.around.last()?;
        let shown = area.translation.y;
        let first = place.y - space::M - area.view.y;
        let last = place.y + place.height + space::M - area.view.y - area.view.height;
        let top = if first < shown {
            first
        } else if last > shown {
            last
        } else {
            return None;
        };
        Some(Scroll {
            area: area.index,
            top: top.max(0.0),
        })
    }
}

impl Fields {
    fn next(&self) -> Option<Focus> {
        if self.step == Step::Problem {
            let (before, scroll) = self.problem?;
            return Some(Focus::new(before.checked_sub(1), scroll, false));
        }
        let fields: Vec<(usize, &Field)> = self
            .found
            .iter()
            .enumerate()
            .filter(|(_, field)| field.dialog == self.dialogs)
            .filter(|(_, field)| !field.is_control || self.step != Step::First)
            .collect();
        let current = fields.iter().position(|(_, field)| field.focused);
        let next = match (self.step, current) {
            (Step::First | Step::Problem, Some(current)) => current,
            (Step::Next, Some(current)) => (current + 1) % fields.len(),
            (Step::Previous, Some(current)) => (current + fields.len() - 1) % fields.len(),
            (_, None) if self.dialogs == 0 => return None,
            (Step::First | Step::Next | Step::Problem, None) => 0,
            (Step::Previous, None) => fields.len().saturating_sub(1),
        };
        let next = fields.get(next);
        Some(Focus::new(
            next.map(|(index, _)| *index),
            next.and_then(|(_, field)| field.scroll),
            self.step != Step::First,
        ))
    }
}

impl<T: Send + 'static> Operation<T> for Fields {
    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&Id::new(DIALOG)) {
            self.enters = true;
            self.dialogs += 1;
            self.problem = None;
        }
        if id == Some(&Id::new(PROBLEM)) && self.problem.is_none() {
            self.problem = Some((self.found.len(), self.areas.scroll_to(bounds)));
        }
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.areas.area(bounds, translation);
    }

    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        let outer = self.inside;
        self.inside |= mem::take(&mut self.enters);
        let is_area = self.areas.enter();
        operate(self);
        if is_area {
            self.areas.around.pop();
        }
        self.inside = outer;
    }

    fn focusable(&mut self, id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        self.found.push(Field {
            dialog: if self.inside { self.dialogs } else { 0 },
            focused: state.is_focused(),
            is_control: id == Some(&Id::new(CONTROL)),
            scroll: self.areas.scroll_to(bounds),
        });
    }

    fn finish(&self) -> Outcome<T> {
        self.next()
            .map_or(Outcome::None, |focus| Outcome::Chain(Box::new(focus)))
    }
}

struct Focus {
    target: Option<usize>,
    scroll: Option<Scroll>,
    selects: bool,
    seen: usize,
    areas: usize,
}

impl Focus {
    fn new(target: Option<usize>, scroll: Option<Scroll>, selects: bool) -> Self {
        Self {
            target,
            scroll,
            selects,
            seen: 0,
            areas: 0,
        }
    }
}

impl<T: 'static> Operation<T> for Focus {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        _translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if let Some(scroll) = self.scroll
            && scroll.area == self.areas
        {
            state.scroll_to(AbsoluteOffset {
                x: None,
                y: Some(scroll.top),
            });
        }
        self.areas += 1;
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        if self.target != Some(self.seen) {
            state.unfocus();
        } else if !state.is_focused() {
            state.focus();
        }
        self.seen += 1;
    }

    fn finish(&self) -> Outcome<T> {
        match self.target.filter(|_| self.selects) {
            Some(target) => Outcome::Chain(Box::new(Select { target, seen: 0 })),
            None => Outcome::None,
        }
    }
}

/// Selects the text of the field that got the focus, so that the next character
/// replaces it. The focus itself moves the cursor, thus this is a second step.
struct Select {
    target: usize,
    seen: usize,
}

impl<T> Operation<T> for Select {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn text_input(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn TextInput) {
        if self.seen == self.target {
            state.select_all();
        }
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, _state: &mut dyn Focusable) {
        self.seen += 1;
    }
}

#[cfg(test)]
mod tests {
    use iced::Fill;
    use iced::advanced::widget::operation::focusable::focus;
    use iced::widget::{button, column, space, stack};

    use super::*;
    use crate::control::WithKeys as _;
    use crate::testing::Page;
    use crate::widget::{scrollable, text, text_input};

    fn fields(names: &[&'static str]) -> Element<'static, ()> {
        column(
            names
                .iter()
                .map(|name| text_input("", "").id(*name).on_input(|_| ()).into()),
        )
        .into()
    }

    fn dialog(names: &[&'static str]) -> Element<'static, ()> {
        dialog_of(fields(names))
    }

    fn focused(view: Element<'static, ()>, from: Option<&'static str>, steps: &[Step]) -> String {
        let mut page = Page::new(view);
        if let Some(from) = from {
            page.operate(focus(Id::new(from)));
        }
        for next in steps {
            page.operate(step(*next));
        }
        page.focused(&["page", "one", "two", "three", "over", CONTROL])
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

    fn with_buttons() -> Element<'static, ()> {
        let press = button("Save").on_press(()).with_keys();
        let gray = button("Later").with_keys();
        let card = column![
            button("Close").on_press(()).with_keys(),
            fields(&["one"]),
            gray,
            press
        ];
        stack![
            container(button("Page").on_press(()).with_keys())
                .width(Fill)
                .height(Fill),
            container(card).id(DIALOG)
        ]
        .into()
    }

    #[test]
    fn a_dialog_opens_at_its_first_text_field_and_tab_goes_to_the_buttons() {
        use Step::{First, Next, Previous};

        for (steps, field) in [
            (&[First][..], "one"),
            (&[First, Next], CONTROL),
            (&[First, Next, Next], CONTROL),
            (&[First, Next, Next, Next], "one"),
            (&[First, Previous], CONTROL),
            (&[First, Previous, Next], "one"),
        ] {
            assert_eq!(focused(with_buttons(), None, steps), field, "{steps:?}");
        }
    }

    #[test]
    fn a_page_without_a_dialog_steps_from_a_field_to_its_buttons() {
        use Step::{First, Next};

        for (steps, field) in [
            (&[Next][..], CONTROL),
            (&[Next, Next], "two"),
            (&[First], "one"),
        ] {
            let page = column![
                fields(&["one"]),
                button("Save").on_press(()).with_keys(),
                fields(&["two"])
            ];

            assert_eq!(focused(page.into(), Some("one"), steps), field);
        }
    }

    fn long_form() -> Element<'static, ()> {
        let form = column![
            fields(&["one"]),
            space().height(900.0),
            fields(&["two"]),
            problem(text("Write a number.").height(20.0)),
            space().height(900.0),
            fields(&["three"]),
        ];
        dialog_of(scrollable(form).height(200.0).into())
    }

    fn dialog_of(form: Element<'static, ()>) -> Element<'static, ()> {
        container(form).id(DIALOG).into()
    }

    #[test]
    fn a_step_scrolls_to_the_new_field() {
        let mut page = Page::new(long_form());

        for (next, field) in [
            (Step::Next, "one"),
            (Step::Next, "two"),
            (Step::Next, "three"),
            (Step::Previous, "two"),
            (Step::Previous, "one"),
        ] {
            page.operate(step(next));

            assert_eq!(page.focused(&["one", "two", "three"]), field);
            assert!(page.shows(field), "{field}");
        }
    }

    #[test]
    fn a_problem_shows_and_the_field_before_it_has_the_focus() {
        let mut page = Page::new(long_form());
        assert!(!page.shows(PROBLEM));

        page.operate(step(Step::Problem));

        assert!(page.shows(PROBLEM));
        assert_eq!(page.focused(&["one", "two", "three"]), "two");
    }

    #[test]
    fn a_form_without_a_problem_keeps_its_focus() {
        let field = focused(page_with_dialog(), Some("two"), &[Step::Problem]);

        assert_eq!(field, "two");
    }
}
