//! A field whose problem waits until the person stops to type.

use std::time::{Duration, Instant};

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::widget::operation::{Focusable, Operation};
use iced::advanced::widget::{Id, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::keyboard::{self, Key, key::Named};
use iced::{
    Border, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme, Vector, window,
};

use crate::{radius, space, theme};

/// After this time without a key, the value is complete.
const PAUSE: Duration = Duration::from_secs(1);

/// What Enter does in the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Enter {
    /// The value is complete.
    Ends,
    /// The text gets a new line, and the person continues.
    NewLine,
}

/// The place of the problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    Below,
    /// The field has this width, in pixels.
    AtTheSide(u16),
}

pub(crate) struct LateProblem<'a, Message> {
    /// The field, the hint, and the problem.
    parts: [Element<'a, Message>; 3],
    place: Place,
    enter: Enter,
    is_wrong: bool,
}

/// The problem takes the place of the hint. While the person types, the value is not complete,
/// so the problem waits for a pause, for Enter, or for the next field. Then it stays until the
/// value is correct.
pub(crate) fn late_problem<'a, Message: 'a>(
    field: impl Into<Element<'a, Message>>,
    hint: Option<Element<'a, Message>>,
    problem: Option<Element<'a, Message>>,
    is_wrong: bool,
    place: Place,
    enter: Enter,
) -> Element<'a, Message> {
    let nothing = || iced::widget::space().into();
    Element::new(LateProblem {
        parts: [
            field.into(),
            hint.unwrap_or_else(nothing),
            problem.unwrap_or_else(nothing),
        ],
        place,
        enter,
        is_wrong,
    })
}

const FIELD: usize = 0;
const HINT: usize = 1;
const PROBLEM: usize = 2;

#[derive(Debug)]
struct State {
    /// The time of the last key in the field.
    typed: Option<Instant>,
    shows_problem: bool,
    /// The place of the field. A row can also have buttons.
    input: Rectangle,
}

impl State {
    fn follow(&mut self, is_wrong: bool, now: Instant) {
        if !is_wrong {
            self.shows_problem = false;
        } else if self.typed.is_none_or(|typed| now >= typed + PAUSE) {
            self.shows_problem = true;
        }
    }
}

#[derive(Clone, Copy)]
struct Input {
    bounds: Rectangle,
    has_focus: bool,
}

/// Finds the first control that can have the focus.
struct FindInput(Option<Input>);

impl Operation for FindInput {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        if self.0.is_none() {
            operate(self);
        }
    }

    fn focusable(&mut self, _id: Option<&Id>, bounds: Rectangle, state: &mut dyn Focusable) {
        self.0.get_or_insert(Input {
            bounds,
            has_focus: state.is_focused(),
        });
    }
}

impl<Message> LateProblem<'_, Message> {
    /// The part beside the field that shows now.
    fn note(tree: &Tree) -> usize {
        if tree.state.downcast_ref::<State>().shows_problem {
            PROBLEM
        } else {
            HINT
        }
    }

    fn input(
        &mut self,
        field: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
    ) -> Option<Input> {
        let mut find = FindInput(None);
        self.parts[FIELD]
            .as_widget_mut()
            .operate(field, layout, renderer, &mut find);
        find.0
    }
}

impl<Message> Widget<Message, Theme, Renderer> for LateProblem<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            typed: None,
            shows_problem: self.is_wrong,
            input: Rectangle::default(),
        })
    }

    fn children(&self) -> Vec<Tree> {
        self.parts.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        state.follow(self.is_wrong, Instant::now());
        tree.diff_children(&self.parts);
    }

    fn size(&self) -> Size<Length> {
        let width = match self.place {
            Place::Below => self.parts[FIELD].as_widget().size().width,
            Place::AtTheSide(_) => Length::Fill,
        };
        Size::new(width, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let shows_problem = tree.state.downcast_ref::<State>().shows_problem;
        let full = limits.max();
        let width = match self.place {
            Place::Below => full.width,
            Place::AtTheSide(width) => f32::from(width).min(full.width),
        };
        let mut node = |part: usize, width: f32| {
            let limits = layout::Limits::new(Size::ZERO, Size::new(width, full.height));
            self.parts[part]
                .as_widget_mut()
                .layout(&mut tree.children[part], renderer, &limits)
        };
        let field = node(FIELD, width);
        let size = field.size();
        let beside = match self.place {
            Place::Below => full.width,
            Place::AtTheSide(_) => (full.width - width - space::S).max(0.0),
        };
        let mut hint = node(HINT, beside);
        let mut problem = node(PROBLEM, beside);
        // A problem without a hint has no place yet, so it gets one when it shows.
        let seen = if shows_problem {
            problem.size().height
        } else {
            0.0
        };
        let height = hint.size().height.max(seen);
        let size = match self.place {
            Place::Below => {
                let top = size.height + space::XXS;
                hint.move_to_mut(Point::new(0.0, top));
                problem.move_to_mut(Point::new(0.0, top));
                let below = if height > 0.0 {
                    top + height
                } else {
                    size.height
                };
                let notes = hint.size().width.max(problem.size().width);
                Size::new(size.width.max(notes), below)
            }
            Place::AtTheSide(_) => {
                let height = size.height.max(height);
                let left = width + space::S;
                let middle = |node: &layout::Node| (height - node.size().height) / 2.0;
                let (hint_top, problem_top) = (middle(&hint), middle(&problem));
                hint.move_to_mut(Point::new(left, hint_top));
                problem.move_to_mut(Point::new(left, problem_top));
                Size::new(full.width, height)
            }
        };
        let input = self.input(&mut tree.children[FIELD], Layout::new(&field), renderer);
        tree.state.downcast_mut::<State>().input =
            input.map_or_else(|| field.bounds(), |input| input.bounds);
        layout::Node::with_children(size, vec![field, hint, problem])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        for part in [FIELD, Self::note(tree)] {
            self.parts[part].as_widget_mut().operate(
                &mut tree.children[part],
                layout.child(part),
                renderer,
                operation,
            );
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
        self.parts[FIELD].as_widget_mut().update(
            &mut tree.children[FIELD],
            event,
            layout.child(FIELD),
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let now = match event {
            Event::Window(window::Event::RedrawRequested(now)) => *now,
            _ => Instant::now(),
        };
        let input = self.input(&mut tree.children[FIELD], layout.child(FIELD), renderer);
        let has_focus = input.is_some_and(|input| input.has_focus);
        let state = tree.state.downcast_mut::<State>();
        match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) if has_focus => {
                let ends = self.enter == Enter::Ends && *key == Key::Named(Named::Enter);
                state.typed = (!ends).then_some(now);
            }
            _ if !has_focus => state.typed = None,
            _ => {}
        }
        let before = state.shows_problem;
        state.follow(self.is_wrong, now);
        if state.shows_problem != before {
            shell.invalidate_layout();
            shell.request_redraw();
        } else if self.is_wrong
            && !state.shows_problem
            && let Some(typed) = state.typed
        {
            shell.request_redraw_at(typed + PAUSE);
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
        self.parts[FIELD].as_widget().mouse_interaction(
            &tree.children[FIELD],
            layout.child(FIELD),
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
        for part in [FIELD, Self::note(tree)] {
            self.parts[part].as_widget().draw(
                &tree.children[part],
                renderer,
                theme,
                style,
                layout.child(part),
                cursor,
                viewport,
            );
        }
        let state = tree.state.downcast_ref::<State>();
        if state.shows_problem {
            let border = Border {
                color: theme::colors(theme).danger,
                width: 1.0,
                radius: radius::MEDIUM.into(),
            };
            let quad = Quad {
                bounds: state.input + (layout.position() - Point::ORIGIN),
                border,
                ..Quad::default()
            };
            renderer.fill_quad(quad, Color::TRANSPARENT);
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
        self.parts[FIELD].as_widget_mut().overlay(
            &mut tree.children[FIELD],
            layout.child(FIELD),
            renderer,
            viewport,
            translation,
        )
    }
}

#[cfg(test)]
mod tests {
    use iced::advanced::widget::operation::focusable::focus;
    use iced::widget::{container, row};

    use super::*;
    use crate::form;
    use crate::testing::Page;
    use crate::widget::{dialog_button, field, text};

    const PROBLEM_WORDS: &str = "Use 2cm.";

    fn margin(value: &str, wrong: bool) -> Element<'static, String> {
        let input = field("", value).on_input(|value| value).id("margin");
        let wrong = wrong.then(|| PROBLEM_WORDS.to_owned());
        container(form::with_note(input, Some("Hint".to_owned()), wrong))
            .id("line")
            .into()
    }

    fn typed(key: Key) -> Event {
        let letter = match &key {
            Key::Character(letter) => Some(letter.clone()),
            _ => None,
        };
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::default(),
            text: letter,
            repeat: false,
        })
    }

    /// The person typed "2." into the field, and wants to type "2.5cm".
    fn half_a_value() -> Page<String> {
        let mut page = Page::new(margin("2", false));
        page.operate(focus(Id::new("margin")));
        let values = page.send(&[typed(Key::Character(".".into()))]);
        assert_eq!(values.len(), 1);
        let mut page = page.showing(margin("2.", true));
        assert!(page.words(PROBLEM_WORDS).is_none());
        page
    }

    fn redraw(after: Duration) -> Event {
        Event::Window(window::Event::RedrawRequested(Instant::now() + after))
    }

    #[test]
    fn a_value_has_no_problem_while_the_person_types() {
        let mut page = half_a_value();
        page.send(&[redraw(Duration::from_millis(500))]);

        assert!(page.words(PROBLEM_WORDS).is_none());
        assert!(page.words("Hint").is_some());
    }

    #[test]
    fn the_problem_comes_after_a_pause() {
        let mut page = half_a_value();
        page.send(&[redraw(Duration::ZERO)]);
        let next = page.next_picture().unwrap();
        assert!(next <= Instant::now() + PAUSE);

        page.send(&[redraw(PAUSE)]);

        assert!(page.words(PROBLEM_WORDS).is_some());
        assert!(page.words("Hint").is_none());
    }

    #[test]
    fn enter_shows_the_problem_at_once() {
        let mut page = half_a_value();
        page.send(&[typed(Key::Named(Named::Enter))]);

        assert!(page.words(PROBLEM_WORDS).is_some());
    }

    #[test]
    fn a_new_line_in_a_text_does_not_show_the_problem() {
        let rules = |wrong: bool| -> Element<'static, String> {
            let input = field("", "[").on_input(|value| value).id("rules");
            let wrong = wrong.then(|| PROBLEM_WORDS.to_owned());
            form::with_note_for_lines(input, "Hint".to_owned(), wrong)
        };
        let mut page = Page::new(rules(false));
        page.operate(focus(Id::new("rules")));
        page.send(&[typed(Key::Character("[".into()))]);
        let mut page = page.showing(rules(true));

        page.send(&[typed(Key::Named(Named::Enter))]);
        assert!(page.words(PROBLEM_WORDS).is_none());

        page.send(&[redraw(2 * PAUSE)]);
        assert!(page.words(PROBLEM_WORDS).is_some());
    }

    #[test]
    fn the_problem_comes_when_the_person_leaves_the_field() {
        let mut page = half_a_value();
        page.point_at(Point::new(150.0, 300.0));
        page.press();

        assert!(page.words(PROBLEM_WORDS).is_some());
    }

    #[test]
    fn a_problem_stays_until_the_value_is_correct() {
        let mut page = half_a_value();
        page.send(&[typed(Key::Named(Named::Enter))]);
        page.send(&[typed(Key::Character("5".into()))]);
        let mut page = page.showing(margin("2.5", true));
        assert!(page.words(PROBLEM_WORDS).is_some());

        let mut page = page.showing(margin("2.5cm", false));
        assert!(page.words(PROBLEM_WORDS).is_none());
    }

    #[test]
    fn a_wrong_value_from_a_file_has_its_problem_from_the_start() {
        let mut page = Page::new(margin("wide", true));

        assert!(page.words(PROBLEM_WORDS).is_some());
    }

    #[test]
    fn the_lines_below_do_not_move_for_a_problem() {
        let mut page = half_a_value();
        let before = page.bounds("line");
        page.send(&[typed(Key::Named(Named::Enter))]);

        assert_eq!(page.bounds("line"), before);
    }

    #[test]
    fn only_the_field_gets_a_red_edge() {
        let line = |is_right| -> Element<'static, String> {
            let button = dialog_button("Lock".to_owned(), |_, _| {
                iced::widget::button::Style::default()
            });
            let parts = row![field("", "1-"), button.on_press(String::new())].spacing(space::S);
            form::checked(parts, is_right)
        };
        let red = |is_right| {
            let picture = Page::new(line(is_right)).picture(Instant::now());
            let danger = theme::colors(&theme::light()).danger.into_rgba8();
            let columns = picture
                .chunks(4)
                .take(200)
                .enumerate()
                .filter(|(_, pixel)| pixel[..3] == danger[..3])
                .map(|(column, _)| column);
            columns.max()
        };

        assert_eq!(red(true), None);
        let button = Page::new(line(false)).words("Lock").unwrap().x;
        let last = red(false).unwrap();
        assert!(iced::Pixels::from(u32::try_from(last).unwrap()).0 < button);
    }

    #[test]
    fn a_field_without_a_problem_has_the_size_of_the_field() {
        let height = |view: Element<'static, String>| {
            Page::new(container(view).id("part").into()).bounds("part")
        };

        let alone = height(field("", "Ink").into());
        assert_eq!(height(form::checked(field("", "Ink"), true)), alone);
        assert_eq!(height(form::checked(text("Ink"), false)).height, 16.0);
    }
}
