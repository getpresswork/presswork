//! The text of a page for a person who reads it. Typst draws it in the background.

use std::ops::Range;
use std::sync::{Arc, LazyLock};

use iced::widget::{Column, image};
use iced::{Color, Element, Task};
use presswork_editor::{Editor, Mark, MarkKind};
use presswork_text::Position;
use presswork_typst::{Fonts, Note, NoteLook, NoteProblem, render_note};
use presswork_ui::color::Colors;
use presswork_ui::{font, font_size};
use uuid::Uuid;

use super::Message;
use crate::background::background;
use crate::history_view::text_now;
use crate::newest::Newest;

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
pub(crate) struct Strip {
    image: image::Handle,
    width: f32,
    height: f32,
}

pub(crate) type Drawn = Result<Vec<Strip>, NoteProblem>;

/// What a picture of the text depends on.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Wanted {
    text: (u64, u64),
    width: f32,
    colors: [Color; 2],
}

#[derive(Debug, Default)]
pub(super) struct Reading {
    asked: Option<Wanted>,
    draws: bool,
    work: Newest,
    shown: Option<Vec<Strip>>,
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
    ) -> Task<Message> {
        let wanted = Wanted {
            text: (editor.id(), editor.revision()),
            width: width.min(WIDTH).round(),
            colors: [colors.ink, colors.page],
        };
        if self.draws || self.asked == Some(wanted) {
            return Task::none();
        }
        self.asked = Some(wanted);
        self.draws = true;
        let (text, look) = (text_now(editor), look(wanted.width, colors));
        let drawn = background("wiki-page", move || drawn(&text, &look));
        self.work.only(Task::perform(drawn, move |drawn| {
            let drawn = drawn.unwrap_or_else(|| Ok(Vec::new()));
            Message::Drawn(page, drawn)
        }))
    }

    pub(super) fn set(&mut self, drawn: Drawn) {
        self.draws = false;
        match drawn {
            Ok(strips) => {
                self.shown = Some(strips);
                self.problem = None;
            }
            Err(problem) => self.problem = Some(problem),
        }
    }

    #[cfg(test)]
    pub(super) fn draw_now(&mut self, editor: &Editor, width: f32, colors: &Colors) {
        self.set(drawn(&text_now(editor), &look(width.min(WIDTH), colors)));
    }

    pub(super) fn problem(&self) -> Option<&NoteProblem> {
        self.problem.as_ref()
    }

    /// The wrong part of the text.
    pub(super) fn marks(&self, editor: &Editor) -> Vec<Mark> {
        let is_now = self
            .asked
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
        let strips = self.shown.as_ref()?;
        let strips = strips.iter().map(|strip| {
            let scale = (room / strip.width).min(1.0);
            image(strip.image.clone())
                .width(strip.width * scale)
                .height(strip.height * scale)
                .into()
        });
        Some(Column::with_children(strips).into())
    }
}

fn drawn(text: &str, look: &NoteLook) -> Drawn {
    let Note { strips, .. } = render_note(&FONTS, text, &[], look)?;
    let strips = strips.into_iter().map(|strip| Strip {
        image: image::Handle::from_rgba(strip.image.width, strip.image.height, strip.image.rgba),
        width: strip.width,
        height: strip.height,
    });
    Ok(strips.collect())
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
    use presswork_ui::color::{DARK, LIGHT};

    use super::*;
    use crate::testing::run_task;

    const PAGE: Uuid = Uuid::from_u128(1);

    #[test]
    fn the_text_draws_again_only_after_a_change() {
        let mut reading = Reading::default();
        let editor = Editor::new("= Paper");

        let first = reading.draw(PAGE, &editor, 500.0, &LIGHT);
        assert!(run_task(reading.draw(PAGE, &editor, 400.0, &LIGHT)).is_empty());
        let [Message::Drawn(PAGE, Ok(strips))] = &run_task(first)[..] else {
            panic!("the text has no picture");
        };
        assert!((strips[0].width - 500.0).abs() < 0.1);
        reading.set(Ok(strips.clone()));

        assert!(run_task(reading.draw(PAGE, &editor, 500.0, &LIGHT)).is_empty());
        assert_eq!(run_task(reading.draw(PAGE, &editor, 500.0, &DARK)).len(), 1);
    }

    #[test]
    fn a_wrong_text_has_a_mark() {
        let mut reading = Reading::default();
        let editor = Editor::new("Ask #nobody.");

        let drawn = run_task(reading.draw(PAGE, &editor, 500.0, &LIGHT));
        let Some(Message::Drawn(_, drawn)) = drawn.into_iter().next() else {
            panic!("no answer");
        };
        reading.set(drawn);

        assert!(reading.view(WIDTH).is_none());
        let marks = reading.marks(&editor);
        assert_eq!(marks[0].range, Position::new(5)..Position::new(11));
    }

    #[test]
    fn the_lines_of_a_page_are_not_too_long() {
        let mut reading = Reading::default();

        reading.draw_now(&Editor::new("Ink"), 2_000.0, &LIGHT);

        let width = reading.shown.unwrap()[0].width;
        assert!((width - WIDTH).abs() < 0.1, "{width}");
    }
}
