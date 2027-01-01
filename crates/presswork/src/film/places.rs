//! Finds the words of the text in the editor and on the pages. The widgets do not give these
//! places, so the recorder puts the pointer on the window and reads the answers. The application
//! gets none of them.

use std::iter::successors;
use std::time::{Duration, Instant};

use iced::{Event, Point, Rectangle, Size};
use iced_test::core::widget::operation::{Outcome, black_box, focusable};
use iced_test::core::widget::{Id, Operation};
use iced_test::core::{clipboard, mouse};
use iced_test::runtime::user_interface::State;
use iced_test::selector::Candidate;
use presswork_preview::Action as PreviewAction;
use presswork_typst::{LayoutLine, PagePoint};

use super::{PREVIEW_PAGES, Recorder, Ui, redraw, words_in};
use crate::app::Message;
use crate::film_scenes::EDITOR;

/// Longer than the time after which the editor reports the word under the pointer.
const REST: Duration = Duration::from_secs(5);
const STEP: f32 = 4.0;
const FINE: f32 = 0.5;
/// The height of a row of the editor.
const ROW: f32 = 22.4;
/// A control is not higher than this number of labels. A higher widget is behind the control.
const HIGH_CONTROL: f32 = 3.0;
const PAGE_STEP: f32 = 24.0;
/// The distance between the two points that give the scale of a page.
const ACROSS: f32 = 40.0;

struct Probe<'a, 'b> {
    ui: &'a mut Ui<'b>,
    renderer: &'a mut iced::Renderer,
    last: Option<usize>,
}

impl<'a, 'b> Probe<'a, 'b> {
    fn new(ui: &'a mut Ui<'b>, renderer: &'a mut iced::Renderer) -> Self {
        Self {
            ui,
            renderer,
            last: None,
        }
    }

    fn events(&mut self, events: &[Event], point: Point) -> Vec<Message> {
        let mut messages = Vec::new();
        let cursor = mouse::Cursor::Available(point);
        let _ = self.ui.update(
            events,
            cursor,
            self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        messages
    }

    /// The place in the text below a point. The editor reports only a different place.
    fn letter_at(&mut self, point: Point) -> Option<usize> {
        let moved = Event::Mouse(mouse::Event::CursorMoved { position: point });
        let mut messages = self.events(&[moved], point);
        messages.extend(self.events(&[redraw(Instant::now() + REST)], point));
        for message in messages {
            if let Message::Hover(place) = message {
                self.last = place.map(presswork_text::Position::offset);
            }
        }
        self.last
    }

    fn left_of_text(&mut self, area: Rectangle) -> Option<f32> {
        let mut left = area.x;
        while self.letter_at(Point::new(left, area.y + STEP)).is_none() {
            left += STEP;
            if left > area.x + area.width {
                return None;
            }
        }
        Some(left + STEP)
    }

    fn press_at(&mut self, point: Point) -> Vec<Message> {
        let events = [
            mouse::Event::CursorMoved { position: point },
            mouse::Event::ButtonPressed(mouse::Button::Left),
            mouse::Event::ButtonReleased(mouse::Button::Left),
        ];
        self.events(&events.map(Event::Mouse), point)
    }

    fn has_hand_at(&mut self, point: Point) -> bool {
        let moved = Event::Mouse(mouse::Event::CursorMoved { position: point });
        let (state, _) = self.ui.update(
            &[moved],
            mouse::Cursor::Available(point),
            self.renderer,
            &mut clipboard::Null,
            &mut Vec::new(),
        );
        let hand = mouse::Interaction::Pointer;
        matches!(state, State::Updated { mouse_interaction, .. } if mouse_interaction == hand)
    }

    fn page_at(&mut self, point: Point) -> Option<PagePoint> {
        self.press_at(point)
            .into_iter()
            .find_map(|message| match message {
                Message::Preview(PreviewAction::Click(place)) => Some(place),
                _ => None,
            })
    }

    /// The first place from `from` to `to` at which the letters start at `offset` or after it.
    fn first(&mut self, offset: usize, line: impl Fn(f32) -> Point, from: f32, to: f32) -> f32 {
        let (mut before, mut after) = (from, to);
        while after - before > FINE {
            let middle = f32::midpoint(before, after);
            if self
                .letter_at(line(middle))
                .is_none_or(|place| place >= offset)
            {
                after = middle;
            } else {
                before = middle;
            }
        }
        after
    }
}

impl Recorder {
    /// The text of all pages. Each line ends with a space.
    pub(super) fn words_on_pages(&self) -> String {
        let layout = self.app.layout_of_the_pages().unwrap_or_default();
        let lines = layout.pages.iter().flat_map(|page| &page.lines);
        lines.flat_map(|line| [line.text.as_str(), " "]).collect()
    }

    /// The first line of the pages with some words: the position of its page from 0, and the
    /// place of the words on it in points.
    fn place_on_pages(&self, words: &str) -> Option<(usize, Rectangle)> {
        let layout = self.app.layout_of_the_pages()?;
        layout.pages.iter().find_map(|page| {
            let line = page.lines.iter().find(|line| line.text.contains(words))?;
            let (left, width) = part_of(line, words)?;
            let top = line.baseline - line.ascent;
            let place = Rectangle {
                x: units(left),
                y: units(top),
                width: units(width),
                height: units(line.ascent + line.descent),
            };
            Some((page.number - 1, place))
        })
    }

    /// The place of some words of the open file. They are on one line of the editor.
    pub(super) fn area_in_text(&mut self, words: &str) -> Option<Rectangle> {
        let start = self.app.text().find(words)?;
        self.ask_the_editor(|probe, area| find_in_text(probe, area, start, start + words.len()))
    }

    /// The words can start in the row before.
    pub(super) fn area_of_the_last_letter(&mut self, words: &str) -> Option<Rectangle> {
        let end = self.app.text().find(words)? + words.len();
        let start = end - words.chars().next_back()?.len_utf8();
        self.ask_the_editor(|probe, area| find_in_text(probe, area, start, end))
    }

    pub(super) fn area_of_the_empty_line(&mut self) -> Option<Rectangle> {
        let end = self.app.text().len();
        self.ask_the_editor(|probe, area| {
            let left = probe.left_of_text(area)?;
            let down = |y| Point::new(left, y);
            let (top, bottom) = (area.y + STEP, area.y + area.height);
            let row = probe.first(end, down, top, bottom);
            let found = probe.letter_at(down(row + ROW / 2.0)) == Some(end);
            let size = Size::new(area.x + area.width - left, ROW);
            found.then(|| Rectangle::new(down(row), size))
        })
    }

    fn ask_the_editor(
        &mut self,
        question: impl FnOnce(&mut Probe<'_, '_>, Rectangle) -> Option<Rectangle>,
    ) -> Option<Rectangle> {
        let area = self.area_of_widget(EDITOR)?;
        let pointer = self.pointer;
        let (found, _) = self.with_ui(|ui, renderer, _| {
            let mut probe = Probe::new(ui, renderer);
            let found = question(&mut probe, area);
            let moved = pointer.map_or(mouse::Event::CursorLeft, |position| {
                mouse::Event::CursorMoved { position }
            });
            probe.events(&[Event::Mouse(moved)], pointer.unwrap_or(Point::ORIGIN));
            found
        });
        found
    }

    /// The place of some words of one line on the pages that the preview shows.
    pub(super) fn area_on_pages(&mut self, words: &str) -> Option<Rectangle> {
        let (page, place) = self.place_on_pages(words)?;
        let area = self.area_of_widget(PREVIEW_PAGES)?;
        let found = self.on_page(page, place)?;
        area.intersects(&found).then_some(found)
    }

    /// The distance from the top of the preview to the top of a page that it shows.
    pub(super) fn way_to_page(&mut self, page: usize) -> Option<f32> {
        let corner = Rectangle::new(Point::ORIGIN, Size::ZERO);
        let top = self.on_page(page, corner)?.y;
        Some(top - self.area_of_widget(PREVIEW_PAGES)?.y)
    }

    /// The place in the window of a place on a page. The preview shows a part of the page.
    fn on_page(&mut self, page: usize, place: Rectangle) -> Option<Rectangle> {
        let area = self.area_of_widget(PREVIEW_PAGES)?;
        let focused = self.focused();
        let (found, _) = self.with_ui(|ui, renderer, _| {
            let mut probe = Probe::new(ui, renderer);
            let middle = area.center_x();
            let mut down = area.y + PAGE_STEP / 2.0;
            while down < area.y + area.height {
                let point = Point::new(middle - ACROSS, down);
                let other = Point::new(middle + ACROSS, down);
                let ends = (probe.page_at(point), probe.page_at(other));
                if let (Some(first), Some(second)) = ends
                    && first.page == page
                    && second.page == page
                {
                    return Some(on_window(point, first, second, place));
                }
                down += PAGE_STEP;
            }
            None
        });
        if let Some(id) = focused {
            self.operate(&mut focusable::focus::<()>(id));
        }
        found
    }

    pub(super) fn area_of_control(&mut self, label: &str) -> Option<Rectangle> {
        let label = self.find(|candidate| words_in(&candidate, |all| all == label))?;
        let focusable = self.find(|candidate| match candidate {
            Candidate::Focusable {
                bounds,
                visible_bounds,
                ..
            } if bounds.x > label.x + label.width
                && bounds.height < HIGH_CONTROL * label.height
                && (bounds.y..bounds.y + bounds.height).contains(&label.center_y()) =>
            {
                visible_bounds
            }
            _ => None,
        });
        focusable.or_else(|| self.area_of_hand(label))
    }

    /// A list that the keyboard does not reach. The pointer has the form of a hand on it.
    fn area_of_hand(&mut self, label: Rectangle) -> Option<Rectangle> {
        let side = self.reel.window.size().width;
        let (found, _) = self.with_ui(|ui, renderer, _| {
            let mut probe = Probe::new(ui, renderer);
            let across = |x| Point::new(x, label.center_y());
            let places = successors(Some(label.x + label.width), |x| Some(x + STEP));
            let places = places.take_while(|x| *x < side);
            let tried = places.map(|x| (x, probe.has_hand_at(across(x))));
            let on_it = tried.skip_while(|(_, hand)| !hand);
            let on_it = on_it.take_while(|(_, hand)| *hand);
            let on_it: Vec<f32> = on_it.map(|(x, _)| x).collect();
            let (first, last) = (on_it.first()?, on_it.last()?);
            Some(Rectangle::new(across(*first), Size::new(last - first, 0.0)))
        });
        found
    }

    /// The pointer is on the control of the open list. A press closes the list, so each one has
    /// a press on the control after it.
    pub(super) fn area_of_choice(&mut self, value: &str) -> Option<Rectangle> {
        let control = self.pointer?;
        let bottom = self.reel.window.size().height;
        let (rows, _) = self.with_ui(|ui, renderer, _| {
            let mut probe = Probe::new(ui, renderer);
            let mut is_row = |down| {
                let chosen = probe.press_at(Point::new(control.x, down));
                probe.press_at(control);
                let mut words = chosen.iter().map(|message| format!("{message:?}"));
                words.any(|words| words.contains(value))
            };
            let mut rows = |step| {
                let places = successors(Some(control.y), |down| Some(down + step));
                let places = places.take_while(|down| (0.0..bottom).contains(down));
                let tried = places.map(|down| (down, is_row(down)));
                let rows = tried.skip_while(|(_, found)| !found);
                let rows = rows.take_while(|(_, found)| *found);
                let rows: Vec<f32> = rows.map(|(down, _)| down).collect();
                (!rows.is_empty()).then_some(rows)
            };
            // A list without space below the control opens above it.
            rows(STEP).or_else(|| rows(-STEP)).unwrap_or_default()
        });
        let (first, last) = (rows.first()?, rows.last()?);
        let middle = Point::new(control.x, f32::midpoint(*first, *last));
        Some(Rectangle::new(middle, Size::ZERO))
    }

    fn focused(&mut self) -> Option<Id> {
        let mut operation = focusable::find_focused();
        self.operate(&mut black_box(&mut operation));
        match operation.finish() {
            Outcome::Some(id) => Some(id),
            _ => None,
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "the places on a page fit into f32"
)]
fn units(length: f64) -> f32 {
    length as f32
}

fn letters_in(text: &str) -> f64 {
    f64::from(u32::try_from(text.chars().count()).unwrap())
}

/// The left side and the width of some words in a line.
fn part_of(line: &LayoutLine, words: &str) -> Option<(f64, f64)> {
    let share = |text: &str, left: f64, width: f64| {
        let letters = |part: &str| letters_in(part) / letters_in(text);
        let start = text.find(words)?;
        Some((
            left + width * letters(&text[..start]),
            width * letters(words),
        ))
    };
    let mut runs = line.runs.iter();
    if let Some(found) = runs.find_map(|run| share(&run.text, run.x, run.width)) {
        return Some(found);
    }
    let (first, last) = (line.runs.first()?, line.runs.last()?);
    share(&line.text, first.x, last.x + last.width - first.x)
}

fn on_window(point: Point, first: PagePoint, second: PagePoint, place: Rectangle) -> Rectangle {
    let (x, y) = (units(first.x), units(first.y));
    let scale = 2.0 * ACROSS / (units(second.x) - x);
    Rectangle::new(
        Point::new(
            point.x + (place.x - x) * scale,
            point.y + (place.y - y) * scale,
        ),
        Size::new(place.width * scale, place.height * scale),
    )
}

fn find_in_text(
    probe: &mut Probe<'_, '_>,
    area: Rectangle,
    start: usize,
    end: usize,
) -> Option<Rectangle> {
    let top = area.y + STEP;
    let left = probe.left_of_text(area)?;
    let down = |y| Point::new(left, y);
    let bottom = area.y + area.height;
    if probe.letter_at(down(top))? > start {
        return None;
    }
    // The row ends where the next one starts after the first letter.
    let end_of_row = probe.first(start + 1, down, top, bottom);
    let first = probe.letter_at(down(end_of_row - 2.0 * FINE))?;
    let start_of_row = probe.first(first, down, area.y, end_of_row);
    let end_of_row = end_of_row.min(start_of_row + ROW);
    let middle = f32::midpoint(start_of_row, end_of_row);
    let across = |x| Point::new(x, middle);
    let right = area.x + area.width;
    let from = if first == start {
        left - STEP
    } else {
        probe.first(start, across, left, right)
    };
    if probe.letter_at(across(from + 2.0 * FINE)) != Some(start) {
        return None;
    }
    let to = probe.first(end, across, from, right);
    let size = Size::new(to - from, end_of_row - start_of_row);
    let ends_in_the_row = to < right - FINE;
    ends_in_the_row.then(|| Rectangle::new(Point::new(from, start_of_row), size))
}
