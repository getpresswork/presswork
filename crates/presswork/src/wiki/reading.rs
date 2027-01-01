//! The text of a page for a person who reads it. Typst draws it in the background.

use std::ops::Range;
use std::sync::{Arc, LazyLock};

use iced::widget::{Column, image, mouse_area, pin, space, stack};
use iced::{Color, Element, Task, mouse};
use presswork_api::numbers_in;
use presswork_editor::{Editor, Mark, MarkKind};
use presswork_text::Position;
use presswork_typst::{
    Fonts, Note, NoteLink, NoteLook, NoteProblem, NoteReference, NoteTarget, render_note,
};
use presswork_ui::color::Colors;
use presswork_ui::{font, font_size};
use uuid::Uuid;

use super::Message;
use crate::background::background;
use crate::history_view::text_now;
use crate::linked_text::TextLink;
use crate::newest::Newest;
use crate::page_titles::PageTitles;

/// The longest line that a person reads well.
pub(super) const WIDTH: f32 = 720.0;
/// A screen with a high density shows each pixel. On other screens, the picture becomes smaller.
const PIXEL_PER_PT: f32 = 2.0;

static FONTS: LazyLock<Arc<Fonts>> = LazyLock::new(|| {
    let files = [
        font::INTER_REGULAR,
        font::INTER_MEDIUM,
        font::INTER_SEMIBOLD,
        font::JETBRAINS_MONO,
        font::JETBRAINS_MONO_BOLD,
        font::JETBRAINS_MONO_ITALIC,
    ];
    Arc::new(Fonts::embedded().and(&files))
});

#[derive(Debug, Clone)]
struct Strip {
    image: image::Handle,
    width: f32,
    height: f32,
}

#[derive(Debug, Clone)]
struct Link {
    to: TextLink,
    /// The distances from the left and from the top, the width, and the height.
    place: [f32; 4],
}

/// The pictures of a text, and the places of its links.
#[derive(Debug, Clone, Default)]
pub(crate) struct Picture {
    strips: Vec<Strip>,
    links: Vec<Link>,
}

pub(crate) type Drawn = Result<Picture, NoteProblem>;

/// What a picture of the text depends on.
#[derive(Debug, Clone)]
struct Wanted {
    text: (u64, u64),
    width: f32,
    colors: [Color; 2],
    titles: PageTitles,
}

impl Wanted {
    fn is_same(&self, other: &Self) -> bool {
        self.text == other.text
            && self.width.to_bits() == other.width.to_bits()
            && self.colors == other.colors
            && self.titles.is_same(&other.titles)
    }
}

#[derive(Debug, Default)]
pub(super) struct Reading {
    asked: Option<Wanted>,
    draws: bool,
    work: Newest,
    shown: Option<Picture>,
    /// The colors changed after the last picture.
    has_old_colors: bool,
    problem: Option<NoteProblem>,
}

impl Reading {
    /// Draws the text again if it changed. Only one drawing works at a time, and the next one
    /// has all changes until then.
    pub(super) fn draw(
        &mut self,
        page: Uuid,
        editor: &Editor,
        width: f32,
        colors: &Colors,
        titles: &PageTitles,
    ) -> Task<Message> {
        let wanted = Wanted {
            text: (editor.id(), editor.revision()),
            width: width.min(WIDTH).round(),
            colors: [colors.ink, colors.page],
            titles: titles.clone(),
        };
        let asked = self.asked.as_ref();
        if self.draws || asked.is_some_and(|asked| asked.is_same(&wanted)) {
            return Task::none();
        }
        self.has_old_colors |= asked.is_some_and(|asked| asked.colors != wanted.colors);
        let (text, look) = (text_now(editor), look(wanted.width, colors));
        let titles = titles.clone();
        self.asked = Some(wanted);
        self.draws = true;
        let drawn = background("wiki-page", move || drawn(&text, &look, &titles));
        self.work.only(Task::perform(drawn, move |drawn| {
            let drawn = drawn.unwrap_or_else(|| Ok(Picture::default()));
            Message::Drawn(page, drawn)
        }))
    }

    pub(super) fn set(&mut self, drawn: Drawn) {
        self.draws = false;
        match drawn {
            Ok(picture) => {
                self.shown = Some(picture);
                self.has_old_colors = false;
                self.problem = None;
            }
            Err(problem) => {
                if self.has_old_colors {
                    self.shown = None;
                }
                self.problem = Some(problem);
            }
        }
    }

    #[cfg(test)]
    pub(super) fn draw_now(
        &mut self,
        editor: &Editor,
        width: f32,
        colors: &Colors,
        titles: &PageTitles,
    ) {
        let look = look(width.min(WIDTH), colors);
        self.set(drawn(&text_now(editor), &look, titles));
    }

    pub(super) fn problem(&self) -> Option<&NoteProblem> {
        self.problem.as_ref()
    }

    /// The wrong part of the text.
    pub(super) fn marks(&self, editor: &Editor) -> Vec<Mark> {
        let is_now = self
            .asked
            .as_ref()
            .is_some_and(|asked| !self.draws && asked.text == (editor.id(), editor.revision()));
        let place = self
            .problem
            .as_ref()
            .and_then(|problem| problem.place.clone());
        place
            .filter(|_| is_now)
            .map(|(_, Range { start, end })| Mark {
                range: Position::new(start)..Position::new(end),
                kind: MarkKind::Error,
            })
            .into_iter()
            .collect()
    }

    /// The last picture without a problem. Nothing before the first drawing. In a smaller room,
    /// the picture is smaller until the next one comes.
    pub(super) fn view<'a>(&self, room: f32) -> Option<Element<'a, Message>> {
        let Picture { strips, links } = self.shown.as_ref()?;
        let width = strips.first().map_or(WIDTH, |strip| strip.width);
        let scale = (room / width).min(1.0);
        let strips = strips.iter().map(|strip| {
            image(strip.image.clone())
                .width(strip.width * scale)
                .height(strip.height * scale)
                .into()
        });
        let text = Column::with_children(strips);
        let links = links.iter().map(|link| {
            let [x, y, width, height] = link.place.map(|length| length * scale);
            let area = mouse_area(space().width(width).height(height))
                .interaction(mouse::Interaction::Pointer)
                .on_press(Message::Follow(link.to.clone()));
            pin(area).x(x).y(y).into()
        });
        Some(stack![text].extend(links).into())
    }
}

/// The references to other pages and to the tasks and the tickets, with the words that show.
fn references(text: &str, titles: &PageTitles) -> (Vec<NoteReference>, Vec<i64>) {
    let found = numbers_in(text).into_iter().map(|(range, number)| {
        let words = titles.link_text(number);
        (NoteReference { range, words }, number)
    });
    found.unzip()
}

fn drawn(text: &str, look: &NoteLook, titles: &PageTitles) -> Drawn {
    let (references, numbers) = references(text, titles);
    let Note { strips, links } = render_note(&FONTS, text, &references, look)?;
    let strips = strips.into_iter().map(|strip| Strip {
        image: image::Handle::from_rgba(strip.image.width, strip.image.height, strip.image.rgba),
        width: strip.width,
        height: strip.height,
    });
    let links = links.into_iter().filter_map(|link| {
        let NoteLink {
            target,
            x,
            y,
            width,
            height,
        } = link;
        let to = match target {
            NoteTarget::Reference(index) => TextLink::Number(*numbers.get(index)?),
            NoteTarget::Web(address) => TextLink::Web(address),
        };
        Some(Link {
            to,
            place: [x, y, width, height],
        })
    });
    Ok(Picture {
        strips: strips.collect(),
        links: links.collect(),
    })
}

fn look(width: f32, colors: &Colors) -> NoteLook {
    let rgb = |color: Color| {
        let [red, green, blue, _] = color.into_rgba8();
        [red, green, blue]
    };
    NoteLook {
        width,
        size: font_size::LARGE,
        headings: font::UI_FAMILY,
        code: font::MONO_FAMILY,
        ink: rgb(colors.ink),
        ground: rgb(colors.page),
        area: rgb(colors.panel),
        line: rgb(colors.rule),
        link: rgb(colors.accent),
        pixel_per_pt: PIXEL_PER_PT,
    }
}

#[cfg(test)]
mod tests {
    use iced::Point;
    use iced_test::simulator;
    use presswork_ui::color::{DARK, LIGHT};

    use super::*;
    use crate::page_titles::titles;
    use crate::testing::run_task;

    const PAGE: Uuid = Uuid::from_u128(1);

    #[test]
    fn the_text_draws_again_only_after_a_change() {
        let mut reading = Reading::default();
        let editor = Editor::new("= Paper");

        let none = PageTitles::default();

        let first = reading.draw(PAGE, &editor, 500.0, &LIGHT, &none);
        assert!(run_task(reading.draw(PAGE, &editor, 400.0, &LIGHT, &none)).is_empty());
        let [Message::Drawn(PAGE, Ok(picture))] = &run_task(first)[..] else {
            panic!("the text has no picture");
        };
        assert!((picture.strips[0].width - 500.0).abs() < 0.1);
        reading.set(Ok(picture.clone()));

        assert!(run_task(reading.draw(PAGE, &editor, 500.0, &LIGHT, &none)).is_empty());
        let dark = run_task(reading.draw(PAGE, &editor, 500.0, &DARK, &none));
        assert_eq!(dark.len(), 1);
    }

    #[test]
    fn a_wrong_text_has_a_mark() {
        let mut reading = Reading::default();
        let editor = Editor::new("Ask #nobody.");

        let none = PageTitles::default();
        let drawn = run_task(reading.draw(PAGE, &editor, 500.0, &LIGHT, &none));
        let Some(Message::Drawn(_, drawn)) = drawn.into_iter().next() else {
            panic!("no answer");
        };
        reading.set(drawn);

        assert!(reading.view(WIDTH).is_none());
        let marks = reading.marks(&editor);
        assert_eq!(marks[0].range, Position::new(5)..Position::new(11));
    }

    #[test]
    fn a_wrong_text_keeps_no_picture_in_old_colors() {
        let mut reading = Reading::default();
        let none = PageTitles::default();
        let mut draw = |text: &str, colors: &Colors| {
            let drawn = run_task(reading.draw(PAGE, &Editor::new(text), 500.0, colors, &none));
            let Some(Message::Drawn(_, drawn)) = drawn.into_iter().next() else {
                panic!("no answer");
            };
            reading.set(drawn);
            reading.view(WIDTH).is_some()
        };

        assert!(draw("Ask Ann.", &LIGHT));
        assert!(draw("Ask #nobody.", &LIGHT));
        assert!(!draw("Ask #nobody.", &DARK));
        assert!(draw("Ask Ann.", &DARK));
    }

    #[test]
    fn the_lines_of_a_page_are_not_too_long() {
        let mut reading = Reading::default();

        reading.draw_now(&Editor::new("Ink"), 2_000.0, &LIGHT, &PageTitles::default());

        let width = reading.shown.unwrap().strips[0].width;
        assert!((width - WIDTH).abs() < 0.1, "{width}");
    }

    #[test]
    fn a_click_follows_a_link_also_in_a_smaller_room() {
        let mut reading = Reading::default();
        let editor = Editor::new("#12");
        reading.draw_now(&editor, WIDTH, &LIGHT, &titles(&[(12, "House rules")]));
        let link = reading.shown.as_ref().unwrap().links[0].clone();
        assert!(link.place[2] > 60.0, "{link:?}");

        for room in [WIDTH, WIDTH / 2.0] {
            let scale = room / WIDTH;
            let [x, y, width, height] = link.place.map(|length| length * scale);
            let mut ui = simulator(reading.view(room).unwrap());
            ui.point_at(Point::new(x + width - 2.0, y + height / 2.0));
            let _ = ui.simulate(iced_test::simulator::click());
            ui.point_at(Point::new(x + width + 4.0, y + height / 2.0));
            let _ = ui.simulate(iced_test::simulator::click());

            let found: Vec<Message> = ui.into_messages().collect();
            assert!(
                matches!(found[..], [Message::Follow(TextLink::Number(12))]),
                "{found:?}"
            );
        }
    }

    #[test]
    fn a_new_title_of_a_page_draws_its_links_again() {
        let mut reading = Reading::default();
        let editor = Editor::new("See #12.");
        let old = titles(&[(12, "House style")]);
        let drawn = run_task(reading.draw(PAGE, &editor, 500.0, &LIGHT, &old));
        assert_eq!(drawn.len(), 1);
        reading.set(Ok(Picture::default()));

        let new = titles(&[(12, "House rules")]);
        let drawn = run_task(reading.draw(PAGE, &editor, 500.0, &LIGHT, &new));

        assert_eq!(drawn.len(), 1);
    }
}
