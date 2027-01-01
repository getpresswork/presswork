//! What the boards and the calendar share: a column of cards, and the drag of an item to a new
//! place.

use iced::alignment::Vertical;
use iced::widget::scrollable::Direction;
use iced::widget::{Column, Row, column, container, mouse_area, pin, responsive, row, stack};
use iced::{Element, Fill, Length, Point, Size, Theme, mouse, padding};
use presswork_i18n::numbers;
use presswork_ui::line::line;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style;
use presswork_ui::theme::colors;
use presswork_ui::widget::{group_title, scrollable, scrollbar, text};
use presswork_ui::{size, space as gap};
use uuid::Uuid;

use crate::i18n::Localizer;
use crate::tool_header;

/// The width of the details of a card.
const DETAILS_WIDTH: f32 = 340.0;
/// A narrow panel has less room for the labels than a dialog.
const LABEL_WIDTH: f32 = 88.0;
const COPY_WIDTH: f32 = 200.0;
const COPY_HEIGHT: f32 = 24.0;
const COPY_FROM_POINTER: f32 = 12.0;
/// A hand that clicks also moves the pointer a little.
const DRAG_START: f32 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Hold<P> {
    Grab(Uuid),
    Move(Point),
    Over(P),
    Drop(P),
    Release,
    LetGo,
}

#[derive(Debug, Clone, Copy)]
struct Grabbed {
    item: Uuid,
    from: Option<Point>,
    at: Option<Point>,
}

impl Grabbed {
    fn move_to(&mut self, point: Point) {
        let from = *self.from.get_or_insert(point);
        if self.at.is_some() || from.distance(point) >= DRAG_START {
            self.at = Some(point);
        }
    }
}

#[derive(Debug)]
pub(crate) struct Drag<P> {
    grabbed: Option<Grabbed>,
    over: Option<P>,
}

impl<P> Default for Drag<P> {
    fn default() -> Self {
        Self {
            grabbed: None,
            over: None,
        }
    }
}

impl<P: Copy + PartialEq + 'static> Drag<P> {
    /// The item that a person released, and the place. After a click, the place is the one where
    /// the item was before.
    pub(crate) fn update(&mut self, hold: Hold<P>) -> Option<(Uuid, P)> {
        match hold {
            Hold::Grab(item) => {
                self.grabbed = Some(Grabbed {
                    item,
                    from: None,
                    at: None,
                });
            }
            Hold::Move(point) => {
                if let Some(grabbed) = &mut self.grabbed {
                    grabbed.move_to(point);
                }
            }
            Hold::Over(place) => self.over = Some(place),
            Hold::LetGo => *self = Self::default(),
            Hold::Drop(place) => return self.release(place),
            // The pointer can be between two places, but the mark shows only one.
            Hold::Release => match self.over {
                Some(place) => return self.release(place),
                None => self.grabbed = None,
            },
        }
        None
    }

    fn release(&mut self, place: P) -> Option<(Uuid, P)> {
        self.over = None;
        Some((self.grabbed.take()?.item, place))
    }

    /// The item that moves with the pointer, and the position of the pointer.
    fn moved(&self) -> Option<(Uuid, Point)> {
        let grabbed = self.grabbed?;
        Some((grabbed.item, grabbed.at?))
    }

    pub(crate) fn dragged(&self) -> Option<Uuid> {
        self.moved().map(|(item, _)| item)
    }

    pub(crate) fn drags(&self, item: Uuid) -> bool {
        self.dragged() == Some(item)
    }

    /// Returns `true` if the pointer is over the place.
    pub(crate) fn is_over(&self, place: P) -> bool {
        self.over == Some(place)
    }

    /// An item that a person can drag.
    pub(crate) fn item<'a, M: Clone + 'a>(
        &self,
        id: Uuid,
        content: impl Into<Element<'a, M>>,
        message: fn(Hold<P>) -> M,
    ) -> Element<'a, M> {
        let hand = if self.dragged().is_some() {
            mouse::Interaction::Grabbing
        } else {
            mouse::Interaction::Grab
        };
        mouse_area(content)
            .on_press(message(Hold::Grab(id)))
            .interaction(hand)
            .into()
    }

    /// A place that takes an item.
    pub(crate) fn target<'a, M: Clone + 'a>(
        &self,
        place: P,
        content: Element<'a, M>,
        height: Length,
        look: fn(&Theme) -> container::Style,
        message: fn(Hold<P>) -> M,
    ) -> Element<'a, M> {
        let chosen = self.dragged().is_some() && self.over == Some(place);
        mouse_area(
            container(content)
                .width(Fill)
                .height(height)
                .clip(true)
                .style(move |theme| {
                    if chosen {
                        landing(&look(theme), theme)
                    } else {
                        look(theme)
                    }
                }),
        )
        .on_enter(message(Hold::Over(place)))
        .on_release(message(Hold::Drop(place)))
        .into()
    }

    /// The name of the item below the pointer moves over the places.
    pub(crate) fn with_copy<'a, M: Clone + 'a>(
        &self,
        places: Element<'a, M>,
        name: impl Fn(Uuid) -> Option<&'a str>,
        message: fn(Hold<P>) -> M,
    ) -> Element<'a, M> {
        let mut places = mouse_area(places).on_exit(message(Hold::LetGo));
        if self.grabbed.is_some() {
            places = places
                .on_move(move |point| message(Hold::Move(point)))
                .on_release(message(Hold::Release));
        }
        let copy = self.moved().and_then(|(item, pointer)| {
            let name = name(item)?;
            Some(responsive(move |view| {
                let copy = container(line(name))
                    .padding([gap::XS, gap::S])
                    .width(COPY_WIDTH)
                    .style(style::popup);
                pin(copy).position(copy_position(pointer, view)).into()
            }))
        });
        // The stack is always here, because a different tree of widgets loses the
        // position of the scrollable lists.
        stack![places].push(copy).into()
    }
}

fn copy_position(pointer: Point, view: Size) -> Point {
    let inside =
        |at: f32, length: f32, limit: f32| (at + COPY_FROM_POINTER).min(limit - length).max(0.0);
    Point::new(
        inside(pointer.x, COPY_WIDTH, view.width),
        inside(pointer.y, COPY_HEIGHT, view.height),
    )
}

/// The place below the pointer during a drag. It keeps its form.
fn landing(place: &container::Style, theme: &Theme) -> container::Style {
    container::Style {
        background: Some(colors(theme).accent_soft.into()),
        ..*place
    }
}

/// A card. The card with open details has the color of a selected row.
pub(crate) fn card(is_open: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let card = style::card(theme);
        if is_open {
            let colors = colors(theme);
            return container::Style {
                background: Some(colors.accent_soft.into()),
                border: card.border.color(colors.accent_line),
                ..card
            };
        }
        card
    }
}

/// The title of a column, the number of its cards, and the cards. The scroll bar is in the
/// margin, so the cards keep their width.
pub(crate) fn cards<'a, M: 'a>(
    title: String,
    cards: Vec<Element<'a, M>>,
    localizer: &Localizer,
) -> Element<'a, M> {
    let count = text(numbers::grouped(localizer, cards.len())).style(style::muted);
    with_title(row![group_title(title), count].spacing(gap::S), cards)
}

/// A column while its cards load. The title is at its place from the start.
pub(crate) fn waits<'a, M: 'a>(title: String) -> Element<'a, M> {
    let card = container(skeleton(1).lines(2).view())
        .padding(gap::S)
        .width(Fill)
        .style(card(false));
    with_title(row![group_title(title)], vec![card.into()])
}

fn with_title<'a, M: 'a>(title: Row<'a, M>, cards: Vec<Element<'a, M>>) -> Element<'a, M> {
    let cards = Column::with_children(cards)
        .spacing(gap::S)
        .padding(padding::right(gap::S));
    let cards = scrollable(cards)
        .direction(Direction::Vertical(scrollbar()))
        .height(Fill);
    container(column![title, cards].spacing(gap::M))
        .padding(padding::all(gap::S).right(0.0))
        .width(Fill)
        .into()
}

/// The panel at the right of a board, with the details of the selected card.
pub(crate) fn details<'a, M: Clone + 'a>(
    localizer: &Localizer,
    name: &str,
    title: String,
    content: impl Into<Element<'a, M>>,
    close: M,
) -> Element<'a, M> {
    let header = tool_header::view(localizer, name, title, Vec::new(), close);
    let header = container(header)
        .padding(padding::horizontal(gap::M))
        .center_y(size::HEADER)
        .width(Fill);
    let content = container(content)
        .padding(padding::all(gap::M).top(gap::XS))
        .width(Fill);
    column![header, scrollable(content).height(Fill)]
        .width(DETAILS_WIDTH)
        .into()
}

/// A line of the details: a label and its control.
pub(crate) fn field<'a, M: 'a>(label: String, control: Element<'a, M>) -> Element<'a, M> {
    let label = container(text(label).style(style::muted)).padding(padding::top(gap::XS));
    row![label.width(LABEL_WIDTH), container(control).width(Fill)]
        .align_y(Vertical::Top)
        .into()
}

#[cfg(test)]
mod tests {
    use iced::Settings;
    use iced::widget::space;
    use iced_test::selector::id;
    use iced_test::simulator::Simulator;

    use super::*;

    const ITEM: Uuid = Uuid::from_u128(1);

    #[test]
    fn a_drag_ends_at_the_marked_place() {
        let mut drag = Drag::default();

        for hold in [Hold::Grab(ITEM), Hold::Over(1), Hold::Over(2)] {
            assert_eq!(drag.update(hold), None);
        }

        assert_eq!(drag.update(Hold::Release), Some((ITEM, 2)));
        assert_eq!(drag.update(Hold::Release), None);
    }

    #[test]
    fn a_marked_place_keeps_its_form() {
        for theme in [Theme::Light, Theme::Dark] {
            let place = style::area(&theme);

            let marked = landing(&place, &theme);

            assert_eq!(marked.border, place.border);
            assert_ne!(marked.background, place.background);
        }
    }

    #[test]
    fn a_drag_out_of_the_board_has_no_result() {
        let mut drag = Drag::default();

        for hold in [Hold::Grab(ITEM), Hold::Over(1), Hold::LetGo] {
            assert_eq!(drag.update(hold), None);
        }

        assert_eq!(drag.update(Hold::Drop(1)), None);
    }

    #[test]
    fn a_hand_that_shakes_does_not_drag() {
        let mut drag: Drag<u8> = Drag::default();
        let _ = drag.update(Hold::Grab(ITEM));

        let _ = drag.update(Hold::Move(Point::new(100.0, 100.0)));
        let _ = drag.update(Hold::Move(Point::new(102.0, 101.0)));
        assert!(!drag.drags(ITEM));

        let _ = drag.update(Hold::Move(Point::new(110.0, 101.0)));
        assert!(drag.drags(ITEM));
    }

    #[test]
    fn the_open_card_has_the_color_of_a_selected_row() {
        let theme = presswork_ui::theme::light();

        let open = card(true)(&theme);

        let accent = colors(&theme).accent_soft;
        assert_eq!(open.background, Some(accent.into()));
        assert_ne!(card(false)(&theme).background, open.background);
    }

    #[test]
    fn the_cards_keep_their_width_when_the_scroll_bar_comes() {
        let width = |count: usize| {
            let cards_in = (0..count).map(|number| {
                container(space().height(60.0))
                    .width(Fill)
                    .id(format!("card-{number}"))
                    .into()
            });
            let localizer = Localizer::english();
            let column: Element<'_, ()> = cards("To do".to_owned(), cards_in.collect(), &localizer);
            let size = Size::new(200.0, 300.0);
            let mut ui = Simulator::with_size(Settings::default(), size, column);
            ui.find(id("card-0")).unwrap().bounds().width
        };

        assert!((width(2) - width(20)).abs() < 0.01);
        assert!((width(2) - 200.0 + 2.0 * gap::S).abs() < 0.01);
    }
}
