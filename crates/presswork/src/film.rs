use std::collections::VecDeque;
use std::fs::File;
use std::io::BufWriter;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use iced::keyboard::{self, key::Named};
use iced::theme::{Base as _, Mode};
use iced::{Event, Point, Rectangle, Size, Vector, event};
use iced_test::core::renderer::{Headless, Style};
use iced_test::core::widget::operation::{Outcome, black_box, focusable};
use iced_test::core::widget::{Id, Operation};
use iced_test::core::window::RedrawRequest;
use iced_test::core::{Pixels, clipboard, mouse, window};
use iced_test::runtime::Action;
use iced_test::runtime::user_interface::{Cache, State, UserInterface};
use iced_test::selector::{Candidate, Selector};
use iced_test::simulator;
use presswork_editor::{Action as EditorAction, CompletionEvent};
use presswork_preview::{Action as PreviewAction, PROBLEM_WAIT};
use presswork_typst::CoverField;
use presswork_ui::wheel::TOUCHPAD;
use presswork_ui::{font, font_size};
use serde::{Deserialize, Serialize};

use crate::app::editor_menu::TextMenuMessage;
use crate::app::{App, Message, resize, send};
use crate::cover_dialog::Message as CoverMessage;
use crate::file_panel::Message as FilesMessage;
use crate::film_colleague::{Colleague, Errand};
use crate::history_view::Message as HistoryMessage;
use crate::image_dialog::Message as ImageMessage;
use crate::library_view::Message as LibraryMessage;
use crate::menu;
use crate::pdf_view::Message as ReaderMessage;
use crate::project_search::Message as SearchMessage;
use crate::repair_search;
use crate::test_panel::{Message as TestMessage, Wish};
use crate::testing::{load_fonts, ready_actions, run_actions, run_task, runtime};
use crate::typeset_view::Message as TypesetMessage;

mod places;

const LEAD: Duration = Duration::from_secs(60);
const MARK_REST: Duration = Duration::from_millis(1600);
const SETTLE: usize = 4;
const TIP_WAIT: Duration = Duration::from_millis(600);
pub(crate) const PREVIEW_PAGES: &str = "preview-pages";
const CLICK: u64 = 90;
/// A thing stands still for this time at the start and at the end of a drag.
const HOLD: u64 = 300;
/// The space above the page after a scroll to it.
const PAGE_MARGIN: f32 = 12.0;
/// The spelling check runs when a person stops for this time.
const SPELLING_REST: Duration = Duration::from_millis(600);
/// The pixels for each point of a page that the film shows alone.
const PAGE_SCALE: f32 = 2.6;
const BEND: f32 = 0.12;
/// A test typesets the pages one time for this number of letters.
const LETTERS: usize = 6;
/// The time between two answers of a search.
const ANSWER_PACE: Duration = Duration::from_millis(100);
pub(crate) const BACKSPACE: char = '\u{8}';
const NANOSECONDS: u64 = 1_000_000_000;

type Ui<'a> = UserInterface<'a, Message, iced::Theme, iced::Renderer>;

/// The parts of `film/film.json` that the recorder uses.
#[derive(Debug, Deserialize)]
pub(crate) struct Plan {
    pub(crate) rate: u32,
    window: Window,
    shots: Vec<Shot>,
    /// The fast part. Each screen shows one or more scenes at the same time.
    rush: Vec<Screen>,
    wall: Wall,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub(crate) struct Window {
    units: [u16; 2],
    scale: f32,
}

/// The form of one recording.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reel {
    pub(crate) rate: u32,
    pub(crate) window: Window,
    /// The size of the window in the film as a share of its own size.
    pub(crate) shown: f32,
    pub(crate) pictures: u32,
    /// The application does its own work at its usual time: it saves the text, and the pages
    /// follow each change. The film shows such work only where a scene asks for it.
    pub(crate) works_alone: bool,
}

#[derive(Debug, Deserialize)]
struct Shot {
    scene: String,
    /// The time of the first picture in milliseconds.
    start: u64,
    /// The scale of the window, if the scene needs a larger window.
    scale: Option<f32>,
}

#[derive(Debug, Deserialize)]
struct Screen {
    start: u64,
    clips: Vec<Clip>,
}

#[derive(Debug, Deserialize)]
struct Clip {
    scene: String,
    /// The time from the start of the screen to the first picture of the scene.
    #[serde(default)]
    delay: u64,
    scale: Option<f32>,
}

/// The pictures of all short scenes together. It has no scene of its own.
#[derive(Debug, Deserialize)]
struct Wall {
    start: u64,
}

impl Plan {
    pub(crate) fn read() -> Self {
        let file = film_folder().join("film.json");
        serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
    }

    /// The picture that is nearest to a time.
    fn picture_at(&self, milliseconds: u64) -> u32 {
        pictures_in(Duration::from_millis(2 * milliseconds), self.rate).div_ceil(2)
    }

    /// The start, the end, and the scale of the window of a scene. A shot ends at the
    /// start of the next one, and a scene of the fast part ends with its screen.
    fn time_of(&self, scene: &str) -> (u64, u64, Option<f32>) {
        let starts = self.rush.iter().map(|screen| screen.start);
        let starts = starts.chain([self.wall.start]);
        let ends = self.shots.iter().map(|shot| shot.start).chain(starts);
        let mut parts = Vec::new();
        for (shot, end) in self.shots.iter().zip(ends.clone().skip(1)) {
            parts.push((&shot.scene, shot.start, end, shot.scale));
        }
        for (screen, end) in self.rush.iter().zip(ends.skip(self.shots.len() + 1)) {
            for clip in &screen.clips {
                parts.push((&clip.scene, screen.start + clip.delay, end, clip.scale));
            }
        }
        let found = parts.into_iter().find(|(name, ..)| *name == scene);
        let (_, start, end, scale) =
            found.unwrap_or_else(|| panic!("film.json has no scene {scene}"));
        (start, end, scale)
    }

    /// A smaller scale gives a larger window with the same number of pixels.
    fn window_of(&self, scene: &str) -> Window {
        let (.., scale) = self.time_of(scene);
        self.window.with_scale(scale.unwrap_or(self.window.scale))
    }

    fn pictures(&self, scene: &str) -> u32 {
        let (start, end, _) = self.time_of(scene);
        self.picture_at(end) - self.picture_at(start)
    }

    fn reel_of(&self, scene: &str) -> Reel {
        let window = self.window_of(scene);
        Reel {
            rate: self.rate,
            window,
            shown: window.scale / self.window.scale,
            pictures: self.pictures(scene),
            works_alone: false,
        }
    }
}

impl Window {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the window is small"
    )]
    fn with_scale(self, scale: f32) -> Self {
        let units = self
            .units
            .map(|side| (f32::from(side) * self.scale / scale).round() as u16);
        Self { units, scale }
    }

    fn size(self) -> Size {
        let [width, height] = self.units.map(f32::from);
        Size::new(width, height)
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the window is smaller than the film"
    )]
    fn pixels(self) -> Size<u32> {
        let [width, height] = self
            .units
            .map(|side| (f32::from(side) * self.scale).round() as u32);
        Size::new(width, height)
    }
}

pub(crate) fn film_folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../film")
}

pub(crate) fn time_of(picture: u32, rate: u32) -> Duration {
    Duration::from_nanos(u64::from(picture) * NANOSECONDS / u64::from(rate))
}

pub(crate) fn pictures_in(length: Duration, rate: u32) -> u32 {
    u32::try_from(length.as_millis() * u128::from(rate) / 1000).unwrap()
}

/// The number of answers that a search shows between two pictures.
fn answers_due(before: Duration, now: Duration) -> u128 {
    now.as_nanos() / ANSWER_PACE.as_nanos() - before.as_nanos() / ANSWER_PACE.as_nanos()
}

#[derive(Debug, Clone, Copy)]
struct Clock {
    start: Instant,
    rate: u32,
}

impl Clock {
    fn behind(now: Instant, rate: u32) -> Self {
        Self {
            start: now.checked_sub(LEAD).unwrap(),
            rate,
        }
    }

    fn at(self, picture: u32) -> Instant {
        self.after(time_of(picture, self.rate))
    }

    fn after(self, time: Duration) -> Instant {
        self.start + time
    }
}

fn rest_after(character: char) -> u64 {
    match character {
        '.' => 180,
        '\n' => 150,
        _ => 0,
    }
}

pub(crate) fn keystrokes(text: &str, pace: u64) -> (Vec<(Duration, char)>, Duration) {
    let mut at = 0;
    let keys = text
        .chars()
        .map(|character| {
            let struck = Duration::from_millis(at);
            at += pace + rest_after(character);
            (struck, character)
        })
        .collect();
    (keys, Duration::from_millis(at))
}

/// The part of a movement that is done after a part of its time. The speed and
/// its change are zero at both ends, as in the movement of a hand.
fn eased(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share.powi(3) * (10.0 - 15.0 * share + 6.0 * share.powi(2))
}

pub(crate) fn on_path(from: Point, to: Point, share: f32) -> Point {
    if share >= 1.0 {
        return to;
    }
    let done = eased(share);
    let bend = done * (1.0 - done) * BEND;
    let way = to - from;
    Point::new(
        from.x + way.x * done - way.y * bend,
        from.y + way.y * done + way.x * bend,
    )
}

#[derive(Debug, Clone, Copy)]
struct Travel {
    from: Point,
    to: Point,
    start: Duration,
    length: Duration,
}

impl Travel {
    fn at(self, time: Duration) -> Point {
        let passed = time.saturating_sub(self.start);
        if passed >= self.length {
            return self.to;
        }
        let share = passed.as_secs_f32() / self.length.as_secs_f32();
        on_path(self.from, self.to, share)
    }

    fn is_over(self, time: Duration) -> bool {
        time >= self.start + self.length
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Target {
    Window {
        x: f32,
        y: f32,
    },
    Id(&'static str),
    /// A place in a widget, as a share of its width and its height.
    In {
        id: &'static str,
        x: f32,
        y: f32,
    },
    Words(String),
    /// Words of the open file in the editor.
    InText(String),
    /// The place after some words of the open file.
    AfterText(String),
    /// The empty line at the end of the open file.
    EmptyLine,
    /// Words of one line on the pages that the preview shows.
    OnPages(String),
    /// The text field that has these words.
    Field(String),
    /// The control on the right of a label.
    Control(String),
    /// The row of the open list with this text in its message.
    Choice(String),
    /// A distance from the center of the words.
    Near {
        words: String,
        x: f32,
        y: f32,
    },
}

pub(crate) enum Step {
    Tell(Box<Message>),
    Key(char),
    Focus(String),
    SelectAll,
    Move {
        to: Target,
        length: Duration,
    },
    Leave,
    Return,
    Scroll {
        by: f32,
        length: Duration,
    },
    ScrollToPage {
        page: usize,
        length: Duration,
    },
    Press,
    Release,
    /// The mark of a click, without the click.
    Touch(bool),
    /// The two clicks of a double-click. The widgets measure the time between them with the
    /// real clock, so they come together.
    PressTwice,
    RightClick,
    Colleague(Errand),
    /// The pages wait, or they come again.
    Hold(bool),
    /// Work that the application does in the background.
    Work(fn(&mut App)),
    ShowTip,
    Shortcut(keyboard::Key, keyboard::Modifiers),
    /// The words below the window, until the next ones.
    Caption(String),
    /// The camera shows these things. Without one, it shows the complete window.
    Look(Vec<Target>),
    Expect(Sight),
}

/// A result that the viewer must see.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Sight {
    Thing(Target),
    OnThePages(String),
}

#[derive(Default)]
pub(crate) struct Script {
    now: Duration,
    end: Duration,
    /// The recorder does the steps before this time before the first picture.
    start: Duration,
    steps: Vec<(Duration, Step)>,
}

impl Script {
    pub(crate) fn at(mut self, milliseconds: u64) -> Self {
        self.now = Duration::from_millis(milliseconds);
        self
    }

    pub(crate) fn wait(mut self, milliseconds: u64) -> Self {
        self.pass(Duration::from_millis(milliseconds));
        self
    }

    pub(crate) fn tell(self, message: Message) -> Self {
        self.step(Step::Tell(Box::new(message)))
    }

    pub(crate) fn works(self, work: fn(&mut App)) -> Self {
        self.step(Step::Work(work))
    }

    /// Shows the tip of the thing under the pointer, until the end of the scene.
    pub(crate) fn shows_tip(self) -> Self {
        self.step(Step::ShowTip)
    }

    pub(crate) fn focus(self, id: impl Into<String>) -> Self {
        self.step(Step::Focus(id.into()))
    }

    pub(crate) fn strikes_keys(self, key: keyboard::Key, held: keyboard::Modifiers) -> Self {
        self.step(Step::Shortcut(key, held))
    }

    pub(crate) fn caption(self, words: String) -> Self {
        self.step(Step::Caption(words))
    }

    pub(crate) fn looks_at(self, things: Vec<Target>) -> Self {
        self.step(Step::Look(things))
    }

    pub(crate) fn expects(self, sight: Sight) -> Self {
        self.step(Step::Expect(sight))
    }

    pub(crate) fn selects_all(self) -> Self {
        self.step(Step::SelectAll)
    }

    /// Starts the pictures. The steps before it only prepare the window.
    pub(crate) fn films(mut self) -> Self {
        self.start = self.now;
        self
    }

    /// Turns the wheel with a soft start and a soft stop. A positive distance goes down.
    pub(crate) fn scrolls(self, by: f32, milliseconds: u64) -> Self {
        let length = Duration::from_millis(milliseconds);
        self.step(Step::Scroll { by, length }).wait(milliseconds)
    }

    /// The preview shows a part of this page before. The pointer is on the pages.
    pub(crate) fn scrolls_to_page(self, page: usize, milliseconds: u64) -> Self {
        let length = Duration::from_millis(milliseconds);
        self.step(Step::ScrollToPage { page, length })
            .wait(milliseconds)
    }

    pub(crate) fn moves(self, to: Target, milliseconds: u64) -> Self {
        let length = Duration::from_millis(milliseconds);
        self.step(Step::Move { to, length }).wait(milliseconds)
    }

    /// The pointer goes out of the window.
    pub(crate) fn leaves(self) -> Self {
        self.step(Step::Leave)
    }

    /// The pointer comes back to the place where it went away.
    pub(crate) fn returns(self) -> Self {
        self.step(Step::Return)
    }

    pub(crate) fn press(self) -> Self {
        self.step(Step::Press)
    }

    pub(crate) fn release(self) -> Self {
        self.step(Step::Release)
    }

    pub(crate) fn click(self) -> Self {
        self.press().wait(CLICK).release()
    }

    pub(crate) fn double_click(self) -> Self {
        let first = self.step(Step::Touch(true)).wait(CLICK);
        let second = first.step(Step::Touch(false)).wait(CLICK);
        second.step(Step::PressTwice).wait(CLICK).release()
    }

    pub(crate) fn right_click(self) -> Self {
        let pressed = self.step(Step::Touch(true)).step(Step::RightClick);
        pressed.wait(CLICK).step(Step::Touch(false))
    }

    /// The pointer is on the thing already.
    pub(crate) fn drags(self, to: Target, milliseconds: u64) -> Self {
        let held = self.press().wait(HOLD).moves(to, milliseconds);
        held.wait(HOLD).release()
    }

    pub(crate) fn types(self, text: &str, pace: u64) -> Self {
        self.strikes(text, pace, |character| match character {
            '\t' => Step::Shortcut(Named::Tab.into(), keyboard::Modifiers::empty()),
            _ => Step::Key(character),
        })
    }

    pub(crate) fn colleague_stands_after(self, words: &'static str) -> Self {
        self.step(Step::Colleague(Errand::StandAfter(words)))
    }

    pub(crate) fn colleague_does(self, errand: Errand) -> Self {
        self.step(Step::Colleague(errand))
    }

    pub(crate) fn colleague_types(self, text: &str, pace: u64) -> Self {
        self.strikes(text, pace, |character| {
            Step::Colleague(Errand::Type(character))
        })
    }

    /// The next edits do not change the pages before `shows_pages`. The viewer then
    /// sees the change, because the camera needs some time to go to the page.
    pub(crate) fn holds_pages(self) -> Self {
        self.step(Step::Hold(true))
    }

    pub(crate) fn shows_pages(self) -> Self {
        self.step(Step::Hold(false))
    }

    pub(crate) fn length(&self) -> Duration {
        self.end.saturating_sub(self.start)
    }

    pub(crate) fn steps(&self) -> &[(Duration, Step)] {
        &self.steps
    }

    /// Makes the script longer at some places. A place is the number of the steps before it.
    pub(crate) fn stretched(mut self, places: &[usize], by: Duration) -> Self {
        let more = |before: usize| {
            let passed = places.iter().filter(|place| **place <= before).count();
            by * u32::try_from(passed).unwrap()
        };
        let all = self.steps.len();
        for (number, (at, _)) in self.steps.iter_mut().enumerate() {
            *at += more(number);
        }
        self.now += more(all);
        self.end += more(all);
        self
    }

    fn strikes(mut self, text: &str, pace: u64, step: impl Fn(char) -> Step) -> Self {
        let (keys, length) = keystrokes(text, pace);
        for (after, character) in keys {
            self.steps.push((self.now + after, step(character)));
        }
        self.pass(length);
        self
    }

    fn step(mut self, step: Step) -> Self {
        self.steps.push((self.now, step));
        self
    }

    fn pass(&mut self, length: Duration) {
        self.now += length;
        self.end = self.end.max(self.now);
    }

    fn in_order(mut self) -> Vec<(Duration, Step)> {
        self.steps.sort_by_key(|(at, _)| *at);
        self.steps
    }
}

pub(crate) struct Stage {
    pub(crate) app: App,
    pub(crate) colleague: Option<Colleague>,
    pub(crate) folder: Option<tempfile::TempDir>,
    /// The number of pages that the cover gets.
    pub(crate) cover_pages: usize,
    /// The pages that the film also shows alone, from 1.
    pub(crate) pages: Range<usize>,
}

pub(crate) struct Scene {
    pub(crate) name: &'static str,
    pub(crate) stage: fn() -> Stage,
    pub(crate) script: fn() -> Script,
}

#[derive(Debug, Serialize)]
struct Place {
    x: f32,
    y: f32,
    held: bool,
}

#[derive(Debug, Serialize)]
struct Picture {
    /// The number of the file. Equal pictures have the same file.
    file: u32,
    pointer: Option<Place>,
    /// The distance that the pages are scrolled. The window shows only whole units.
    scrolled: Option<f32>,
    /// The part of the way of the wheel that the window does not show.
    rest: f32,
}

#[derive(Debug, Serialize)]
struct Track {
    rate: u32,
    #[serde(flatten)]
    notes: Notes,
    /// The left, top, right and bottom side of the pages in the window, in pixels.
    area: Option<[f32; 4]>,
    /// The pictures, from 0, that show a new letter from the keyboard.
    typed: Vec<u32>,
    /// The pictures, from 0, that show the effect of a message from the script.
    told: Vec<u32>,
    pictures: Vec<Picture>,
}

/// The captions and the places for the camera, with their times in milliseconds.
#[derive(Debug, Default, Serialize)]
struct Notes {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    captions: Vec<(u128, String)>,
    /// The left, top, right and bottom side of a part of the window, or nothing for all of it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    looks: Vec<(u128, Option<[f32; 4]>)>,
}

#[derive(Debug, Clone, Copy)]
struct Roll {
    from: f32,
    by: f32,
    start: Duration,
    length: Duration,
    done: f32,
}

impl Roll {
    /// The distance from the last turn of the wheel to this time.
    fn turn(&mut self, time: Duration) -> f32 {
        let passed = time.saturating_sub(self.start).as_secs_f32() / self.length.as_secs_f32();
        let now = self.by * eased(passed);
        let step = now - self.done;
        self.done = now;
        step
    }

    fn is_over(self, time: Duration) -> bool {
        time >= self.start + self.length
    }
}

/// What the script did since the last picture.
#[derive(Default)]
struct Work {
    typed: bool,
    told: bool,
}

#[derive(Default)]
struct Mouse {
    held: bool,
    /// The tip of the thing under the pointer stays.
    tips: bool,
}

struct Recorder {
    /// The scene and its last caption, for the message of a fault.
    place: String,
    app: App,
    colleague: Option<Colleague>,
    cover_pages: usize,
    answers: VecDeque<Message>,
    roll: Option<Roll>,
    cache: Cache,
    renderer: iced::Renderer,
    reel: Reel,
    /// Without pictures, the recorder does not wait for a mark to go away.
    rehearses: bool,
    clock: Clock,
    /// The time at which the pictures start.
    start: Duration,
    notes: Notes,
    pointer: Option<Point>,
    left_at: Option<Point>,
    travel: Option<Travel>,
    mouse: Mouse,
    wrong_since: Option<Duration>,
    /// The time of the last step or picture.
    now: Duration,
    /// The time of the next spelling check.
    spelling_at: Option<Duration>,
    /// The pages do not show the last edits.
    holds: bool,
    work: Work,
    /// The application changed after the last picture.
    stale: bool,
    /// The time at which a widget wants a new picture.
    redraw: RedrawRequest,
}

impl Recorder {
    fn new(name: &str, stage: Stage, reel: Reel) -> (Self, Option<tempfile::TempDir>) {
        let Stage {
            mut app,
            colleague,
            folder,
            cover_pages,
            ..
        } = stage;
        send(&mut app, Message::SystemTheme(Mode::Light));
        resize(&mut app, reel.window.size().width);
        app.compile_now();
        app.forget_compile_time();
        load_fonts();
        let renderer = futures::executor::block_on(<iced::Renderer as Headless>::new(
            font::UI,
            Pixels(font_size::BODY),
            Some("tiny-skia"),
        ))
        .unwrap();
        let recorder = Self {
            place: name.to_owned(),
            app,
            colleague,
            cover_pages,
            answers: VecDeque::new(),
            roll: None,
            cache: Cache::default(),
            renderer,
            reel,
            rehearses: false,
            clock: Clock::behind(Instant::now(), reel.rate),
            start: Duration::ZERO,
            notes: Notes::default(),
            wrong_since: None,
            now: Duration::ZERO,
            spelling_at: Some(Duration::ZERO),
            holds: false,
            work: Work::default(),
            pointer: None,
            left_at: None,
            travel: None,
            mouse: Mouse::default(),
            stale: true,
            redraw: RedrawRequest::NextFrame,
        };
        (recorder, folder)
    }

    fn with_ui<T>(
        &mut self,
        act: impl FnOnce(&mut Ui<'_>, &mut iced::Renderer, &mut Vec<Message>) -> T,
    ) -> (T, Vec<Message>) {
        let mut messages = Vec::new();
        let cache = std::mem::take(&mut self.cache);
        let mut ui = UserInterface::build(
            self.app.view(),
            self.reel.window.size(),
            cache,
            &mut self.renderer,
        );
        let result = act(&mut ui, &mut self.renderer, &mut messages);
        self.cache = ui.into_cache();
        (result, messages)
    }

    fn cursor(&self) -> mouse::Cursor {
        self.pointer
            .map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available)
    }

    fn events(&mut self, events: &[Event]) {
        let messages = self.replies(events);
        self.tell(messages);
    }

    fn replies(&mut self, events: &[Event]) -> Vec<Message> {
        let cursor = self.cursor();
        let (state, messages) = self.with_ui(|ui, renderer, messages| {
            ui.update(events, cursor, renderer, &mut clipboard::Null, messages)
                .0
        });
        self.redraw = self.redraw.min(wish_of(&state));
        messages
    }

    fn tell(&mut self, messages: Vec<Message>) {
        if messages.is_empty() {
            return;
        }
        self.stale = true;
        let edits = messages.iter().any(changes_the_text);
        let typed = messages
            .iter()
            .any(|message| matches!(message, Message::Editor(EditorAction::Insert(_))));
        let accepted = messages
            .iter()
            .any(|message| matches!(message, Message::Complete(CompletionEvent::Accept)));
        let marks = messages.iter().any(marks_the_page);
        for message in messages {
            self.pass_on(message);
        }
        if edits || (self.reel.works_alone && self.app.pages_are_late()) {
            if !self.holds {
                self.compile();
            }
            self.app.draw_equation();
            self.app.help_now(typed, accepted);
        } else {
            self.app.render_pages_now();
        }
        if marks && !self.rehearses {
            thread::sleep(MARK_REST);
        }
    }

    fn compile(&mut self) {
        self.app.compile_now();
        self.app.forget_compile_time();
        self.spelling_at = Some(self.now + SPELLING_REST);
    }

    fn pass_on(&mut self, message: Message) {
        if let Some(wish) = self.wish_for_tests(&message) {
            self.start_tests(&wish);
            return;
        }
        match message {
            Message::Typeset(TypesetMessage::FindRepair(_)) => {
                self.answers.extend(run_task(self.app.update(message)));
            }
            Message::Library(LibraryMessage::Reader(..))
            | Message::Source(_)
            | Message::Preview(
                PreviewAction::GoToPage(_)
                | PreviewAction::Scrolled(_)
                | PreviewAction::Thumbnails
                | PreviewAction::Click(_),
            )
            | Message::Typeset(TypesetMessage::Show(_))
            | Message::History(HistoryMessage::ShowPages(_)) => self.run_to_the_end(message),
            Message::Cover(change) => {
                let draws = is_complete(&change);
                send(&mut self.app, Message::Cover(change));
                if draws {
                    self.app.draw_cover(self.cover_pages);
                }
            }
            // The script gives the answer of the network.
            Message::Library(LibraryMessage::LookUp) => send(&mut self.app, message),
            message if self.reel.works_alone && has_an_answer(&message) => {
                self.run_to_the_end(message);
            }
            message if self.reel.works_alone => {
                let runtime = runtime();
                let _inside = runtime.enter();
                for action in ready_actions(self.app.update(message)) {
                    match action {
                        Action::Widget(operation) => self.operate_to_the_end(operation),
                        Action::Output(answer) => self.pass_on(answer),
                        _ => {}
                    }
                }
            }
            message => send(&mut self.app, message),
        }
    }

    /// The recorder does not run Python. The script gives the results of the tests.
    fn start_tests(&mut self, wish: &Wish) {
        self.stale = true;
        self.app.test_panel().start(wish);
    }

    fn wish_for_tests(&mut self, message: &Message) -> Option<Wish> {
        match message {
            Message::Tests(TestMessage::SetUp) => Some(Wish::SetUp),
            Message::Tests(TestMessage::Run) => Some(Wish::All),
            Message::Tests(TestMessage::Save(index)) => {
                let id = self.app.test_panel().id(*index)?.to_owned();
                Some(Wish::Save(id))
            }
            _ => None,
        }
    }

    /// Runs the tasks of a message and of each message that comes from them.
    fn run_to_the_end(&mut self, message: Message) {
        let mut waiting = VecDeque::from([message]);
        while let Some(message) = waiting.pop_front() {
            let task = self.app.update(message);
            run_actions(task, |action| match action {
                Action::Output(message) => waiting.push_back(message),
                Action::Widget(mut operation) => {
                    self.operate(operation.as_mut());
                    drop(operation.finish());
                }
                _ => {}
            });
        }
    }

    fn hear_answer(&mut self) {
        let answer = self.answers.pop_front();
        self.tell(answer.into_iter().collect());
    }

    fn perform(&mut self, at: Duration, step: Step) {
        self.advance(at);
        self.stale = true;
        match step {
            Step::Tell(message) => {
                self.work.told = true;
                self.tell(vec![*message]);
            }
            Step::Key(character) => {
                self.work.typed = true;
                self.events(&key(character));
            }
            Step::Focus(id) => self.operate(&mut focusable::focus::<()>(Id::from(id))),
            Step::SelectAll => {
                let key = keyboard::Key::Character("a".into());
                self.events(&shortcut(&key, keyboard::Modifiers::COMMAND));
            }
            Step::Scroll { by, length } => {
                self.roll = Some(Roll {
                    from: self.scrolled().unwrap_or_default(),
                    by,
                    start: at,
                    length,
                    done: 0.0,
                });
            }
            Step::ScrollToPage { page, length } => {
                let way = self.way_to_page(page - 1);
                let way = way.unwrap_or_else(|| panic!("{}: No page {page}", self.place));
                let by = (way - PAGE_MARGIN).round();
                self.perform(at, Step::Scroll { by, length });
            }
            Step::Move { to, length } => {
                if self.reel.works_alone {
                    self.mouse.tips = false;
                }
                let to = self.place_of(&to);
                self.travel = Some(Travel {
                    from: self.pointer.unwrap_or(to),
                    to,
                    start: at,
                    length,
                });
                self.advance(at);
            }
            Step::Leave => {
                self.left_at = self.pointer.take();
                self.events(&[Event::Mouse(mouse::Event::CursorLeft)]);
            }
            Step::Return => {
                if let Some(place) = self.left_at.take() {
                    self.pointer = Some(place);
                    self.events(&[Event::Mouse(mouse::Event::CursorMoved { position: place })]);
                }
            }
            Step::Press => {
                self.mouse.held = true;
                self.events(&[pressed(mouse::Button::Left)]);
            }
            Step::Release => {
                self.mouse.held = false;
                self.events(&[released(mouse::Button::Left)]);
            }
            Step::Touch(held) => self.mouse.held = held,
            Step::PressTwice => {
                self.mouse.held = true;
                // The editor measures the time between the clicks with a real clock.
                self.events(&[pressed, released, pressed].map(|event| event(mouse::Button::Left)));
            }
            Step::RightClick => {
                self.events(&[pressed(mouse::Button::Right)]);
                self.events(&[released(mouse::Button::Right)]);
            }
            Step::Colleague(errand) => {
                self.work.typed |= matches!(errand, Errand::Type(_));
                let messages = self.colleague.as_mut().unwrap().run(&errand);
                self.tell(messages);
            }
            Step::Hold(holds) => {
                self.holds = holds;
                if !holds {
                    self.compile();
                }
            }
            Step::Work(work) => {
                work(&mut self.app);
                self.app.render_pages_now();
            }
            Step::ShowTip => {
                // The widget measures its delay with the real clock.
                if !self.rehearses {
                    thread::sleep(TIP_WAIT);
                }
                (self.mouse.tips, self.stale) = (true, true);
            }
            Step::Shortcut(key, held) => self.strike(&key, held),
            Step::Caption(_) | Step::Look(_) | Step::Expect(_) => self.note(at, step),
        }
    }

    /// Does a step that changes nothing in the window.
    fn note(&mut self, at: Duration, step: Step) {
        let time = at.saturating_sub(self.start).as_millis();
        match step {
            Step::Caption(words) => {
                let (name, _) = self.place.split_once(", ").unwrap_or((&self.place, ""));
                self.place = format!("{name}, at \u{201c}{words}\u{201d}");
                self.notes.captions.push((time, words));
            }
            Step::Look(things) => {
                let area = things
                    .iter()
                    .map(|thing| self.area_of(thing))
                    .reduce(|all, one| all.union(&one))
                    .map(|area| [area.x, area.y, area.x + area.width, area.y + area.height]);
                self.notes.looks.push((time, area));
            }
            Step::Expect(Sight::Thing(thing)) => {
                let _ = self.area_of(&thing);
            }
            Step::Expect(Sight::OnThePages(words)) => {
                let shown = self.words_on_pages();
                assert!(
                    shown.contains(&words),
                    "{}: The pages do not show \u{201c}{words}\u{201d}. They show:\n{shown}",
                    self.place
                );
            }
            _ => {}
        }
    }

    /// As in the real window, a key that no widget uses goes to the application.
    fn strike(&mut self, key: &keyboard::Key, held: keyboard::Modifiers) {
        for event in shortcut(key, held) {
            let cursor = self.cursor();
            let (status, mut messages) = self.with_ui(|ui, renderer, messages| {
                let events = std::slice::from_ref(&event);
                ui.update(events, cursor, renderer, &mut clipboard::Null, messages)
                    .1[0]
            });
            if let (event::Status::Ignored, Event::Keyboard(event)) = (status, event) {
                messages.push(Message::Key(event));
            }
            self.tell(messages);
        }
    }

    fn operate(&mut self, operation: &mut dyn Operation) {
        let _ = self.with_ui(|ui, renderer, _| ui.operate(renderer, operation));
    }

    fn operate_to_the_end(&mut self, mut operation: Box<dyn Operation>) {
        loop {
            self.operate(operation.as_mut());
            match operation.finish() {
                Outcome::Chain(next) => operation = next,
                _ => break,
            }
        }
    }

    fn advance(&mut self, time: Duration) {
        self.now = time;
        self.turn_wheel(time);
        let Some(travel) = self.travel else {
            return;
        };
        let position = travel.at(time);
        if travel.is_over(time) {
            self.travel = None;
        }
        if self.pointer != Some(position) {
            self.pointer = Some(position);
            self.stale = true;
            self.events(&[Event::Mouse(mouse::Event::CursorMoved { position })]);
        }
    }

    fn turn_wheel(&mut self, time: Duration) {
        let Some(roll) = &mut self.roll else {
            return;
        };
        let step = roll.turn(time);
        if roll.is_over(time) {
            self.roll = None;
        }
        if step != 0.0 {
            self.events(&[Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Pixels {
                    x: 0.0,
                    y: -step / TOUCHPAD,
                },
            })]);
        }
    }

    fn place_of(&mut self, target: &Target) -> Point {
        let area = self.area_of(target);
        // The pointer does not cover the words that it shows.
        if matches!(target, Target::OnPages(_)) {
            return Point::new(area.center_x(), area.y + area.height);
        }
        area.center()
    }

    fn area_of(&mut self, target: &Target) -> Rectangle {
        // The questions to the widgets lose the reports that the application did not get.
        if self.reel.works_alone && self.stale {
            self.settle(self.clock.after(self.now));
        }
        let window = self.reel.window.size();
        let found = match target {
            Target::Window { x, y } => {
                let place = Point::new(window.width * x, window.height * y);
                Some(Rectangle::new(place, Size::ZERO))
            }
            Target::Near { words, x, y } => self
                .find(|candidate| words_in(&candidate, |all| all == words))
                .map(|area| area + Vector::new(*x, *y)),
            Target::Id(id) => self.area_of_widget(id),
            Target::In { id, x, y } => self.area_of_widget(id).map(|area| {
                let way = Vector::new(area.width * x, area.height * y);
                Rectangle::new(area.position() + way, Size::ZERO)
            }),
            Target::Words(words) => self.find(|candidate| words_in(&candidate, |all| all == words)),
            Target::InText(words) => self.area_in_text(words),
            Target::AfterText(words) => self.area_of_the_last_letter(words).map(|area| {
                let end = Point::new(area.x + area.width + 1.0, area.center_y());
                Rectangle::new(end, Size::ZERO)
            }),
            Target::EmptyLine => self.area_of_the_empty_line(),
            Target::OnPages(words) => self.area_on_pages(words),
            Target::Field(words) => self.find(|candidate| match candidate {
                Candidate::TextInput {
                    visible_bounds,
                    state,
                    ..
                } if state.text() == words => visible_bounds,
                _ => None,
            }),
            Target::Control(label) => self.area_of_control(label),
            Target::Choice(value) => self.area_of_choice(value),
        };
        found.unwrap_or_else(|| panic!("{}: The window does not show {target:?}", self.place))
    }

    fn area_of_widget(&mut self, id: &'static str) -> Option<Rectangle> {
        let id = Id::from(id);
        self.find(|candidate| {
            (candidate.id() == Some(&id))
                .then(|| candidate.visible_bounds())
                .flatten()
        })
    }

    fn find(
        &mut self,
        wanted: impl FnMut(Candidate<'_>) -> Option<Rectangle> + Send,
    ) -> Option<Rectangle> {
        let mut operation = Selector::find(wanted);
        let _ = self.with_ui(|ui, renderer, _| {
            ui.operate(renderer, &mut black_box(&mut operation));
        });
        match operation.finish() {
            Outcome::Some(found) => found,
            _ => None,
        }
    }

    /// Lets the widgets and the application answer each other before a picture.
    fn settle(&mut self, now: Instant) {
        for _ in 0..SETTLE {
            let messages = self.replies(&[redraw(now)]);
            if messages.is_empty() {
                break;
            }
            self.tell(messages);
        }
        let window = self.app.main_window();
        send(&mut self.app, Message::LayoutShown(window));
    }

    /// Gives no picture if it is the same as the last one. As in the real window, the
    /// widgets report when they want a new picture.
    fn picture(&mut self, now: Instant) -> Option<Vec<u8>> {
        let is_due = match self.redraw {
            RedrawRequest::NextFrame => true,
            RedrawRequest::At(time) => time <= now,
            RedrawRequest::Wait => false,
        };
        if !(self.stale || is_due) {
            return None;
        }
        self.settle(now);
        let theme = self.app.theme();
        let base = theme.base();
        let cursor = self.cursor();
        let (size, scale) = (self.reel.window.pixels(), self.reel.window.scale);
        let tips = self.mouse.tips;
        let ((pixels, state), _) = self.with_ui(|ui, renderer, messages| {
            if !tips {
                let _ = ui.update(
                    &[Event::Mouse(mouse::Event::CursorLeft)],
                    mouse::Cursor::Unavailable,
                    renderer,
                    &mut clipboard::Null,
                    messages,
                );
            }
            let (state, _) = ui.update(
                &[redraw(now)],
                cursor,
                renderer,
                &mut clipboard::Null,
                messages,
            );
            let style = Style {
                text_color: base.text_color,
            };
            ui.draw(renderer, &theme, &style, cursor);
            let pixels = renderer.screenshot(size, scale, base.background_color);
            (pixels, state)
        });
        self.stale = false;
        self.redraw = wish_of(&state);
        Some(pixels)
    }

    /// Does the work that the application does at its own time.
    fn works_until(&mut self, time: Duration) {
        if !self.reel.works_alone {
            return;
        }
        self.stale |= self.app.saves_at(self.clock.after(time));
        if self.spelling_at.take_if(|at| *at <= time).is_some() {
            self.app.proofread_now();
            self.stale = true;
        }
    }

    /// The application shows an error in the text only after a wait. The recorder
    /// has no timers, so an error must go away before the end of that wait.
    fn examine_text(&mut self, time: Duration) {
        let error = self.app.text_error().filter(|_| !self.holds);
        let Some(error) = error else {
            self.wrong_since = None;
            return;
        };
        let since = *self.wrong_since.get_or_insert(time);
        assert!(
            time < since + PROBLEM_WAIT,
            "The text has an error from {since:?} to {time:?}: {error}"
        );
    }

    fn scrolled(&mut self) -> Option<f32> {
        let pages = Id::new(PREVIEW_PAGES);
        let found = self.find(|candidate| match candidate {
            Candidate::Scrollable {
                id: Some(id),
                translation,
                ..
            } if *id == pages => Some(Rectangle::new(Point::ORIGIN + translation, Size::ZERO)),
            _ => None,
        });
        found.map(|place| place.y)
    }

    fn rest(&self, scrolled: Option<f32>) -> f32 {
        match (self.roll, scrolled) {
            (Some(roll), Some(shown)) => roll.from + roll.done - shown,
            _ => 0.0,
        }
    }

    fn area(&mut self) -> Option<[f32; 4]> {
        let pages = Id::new(PREVIEW_PAGES);
        let place =
            self.find(|candidate| (candidate.id() == Some(&pages)).then(|| candidate.bounds()))?;
        let (right, bottom) = (place.x + place.width, place.y + place.height);
        Some([place.x, place.y, right, bottom].map(|side| side * self.reel.window.scale))
    }

    fn place(&self) -> Option<Place> {
        self.pointer.map(|point| Place {
            x: point.x * self.reel.shown,
            y: point.y * self.reel.shown,
            held: self.mouse.held,
        })
    }
}

fn pressed(button: mouse::Button) -> Event {
    Event::Mouse(mouse::Event::ButtonPressed(button))
}

fn released(button: mouse::Button) -> Event {
    Event::Mouse(mouse::Event::ButtonReleased(button))
}

fn redraw(now: Instant) -> Event {
    Event::Window(window::Event::RedrawRequested(now))
}

fn key(character: char) -> Vec<Event> {
    match character {
        '\n' => simulator::tap_key(Named::Enter, None).collect(),
        BACKSPACE => simulator::tap_key(Named::Backspace, None).collect(),
        _ => simulator::typewrite(&character.to_string()).collect(),
    }
}

/// A person holds some keys and pushes one more.
fn shortcut(key: &keyboard::Key, held: keyboard::Modifiers) -> [Event; 3] {
    [
        Event::Keyboard(keyboard::Event::ModifiersChanged(held)),
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key.clone(),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: held,
            text: None,
            repeat: false,
        }),
        Event::Keyboard(keyboard::Event::ModifiersChanged(
            keyboard::Modifiers::empty(),
        )),
    ]
}

fn words_in(candidate: &Candidate<'_>, agrees: impl Fn(&str) -> bool) -> Option<Rectangle> {
    match candidate {
        Candidate::Text {
            content,
            visible_bounds,
            ..
        } if agrees(content) => *visible_bounds,
        _ => None,
    }
}

/// The application draws no cover while a length has no unit.
fn is_complete(change: &CoverMessage) -> bool {
    match change {
        CoverMessage::Set(CoverField::Sheet, text) => text.ends_with("mm"),
        _ => true,
    }
}

fn changes_the_text(message: &Message) -> bool {
    matches!(
        message,
        Message::Editor(_)
            | Message::Complete(_)
            | Message::Table(_)
            | Message::Math(_)
            | Message::Design(_)
            | Message::Live(_)
            | Message::Library(_)
            | Message::Source(ReaderMessage::Insert)
            | Message::NoticeAction
            | Message::Index(_)
            | Message::Image(ImageMessage::Insert)
            | Message::ProjectSearch(SearchMessage::ReplaceAll)
            | Message::MenuItem(menu::Item::Format)
            | Message::Typeset(TypesetMessage::Repair(repair_search::Message::Use))
    )
}

/// The application calculates something in the background, and then shows it.
fn has_an_answer(message: &Message) -> bool {
    if let Message::Files(FilesMessage::Open(file)) = message {
        return file.extension().is_some_and(|extension| extension == "pdf");
    }
    matches!(
        message,
        Message::TextMenu(TextMenuMessage::Open) | Message::Complete(CompletionEvent::Correct)
    )
}

fn marks_the_page(message: &Message) -> bool {
    if let Message::Typeset(message) = message {
        return !matches!(message, TypesetMessage::Repair(_));
    }
    matches!(
        message,
        Message::Preview(PreviewAction::Click(_))
            | Message::Files(FilesMessage::Open(_))
            | Message::Editor(EditorAction::Move { .. } | EditorAction::MoveTo { .. })
    )
}

/// A lower rate gives a fast look at the film.
pub(crate) fn rate() -> Option<u32> {
    let rate = std::env::var("PRESSWORK_FILM_RATE").ok()?;
    Some(rate.parse().unwrap())
}

fn directory() -> PathBuf {
    std::env::var_os("PRESSWORK_FILM").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/film"),
        PathBuf::from,
    )
}

fn write_png(path: &Path, size: Size<u32>, pixels: &[u8]) {
    let file = BufWriter::new(File::create(path).unwrap());
    let mut encoder = png::Encoder::new(file, size.width, size.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(pixels).unwrap();
    writer.finish().unwrap();
}

/// Makes the list of the scenes of a file, and one test that records each scene.
macro_rules! scenes {
    ($($name:ident: $stage:expr, $script:expr;)+) => {
        const SCENES: &[crate::film::Scene] = &[$(crate::film::Scene {
            name: stringify!($name),
            stage: $stage,
            script: $script,
        }),+];

        mod record {
            $(
                #[test]
                #[ignore = "writes the pictures of a film scene"]
                fn $name() {
                    crate::film::record(super::SCENES, stringify!($name));
                }
            )+
        }

        #[test]
        fn each_script_ends_before_its_scene() {
            crate::film::examine_lengths(SCENES);
        }
    };
}
pub(crate) use scenes;

pub(crate) fn examine_lengths(scenes: &[Scene]) {
    let plan = Plan::read();
    for scene in scenes {
        let length = (scene.script)().length();

        assert!(
            pictures_in(length, plan.rate) < plan.pictures(scene.name),
            "{}: {length:?}",
            scene.name
        );
    }
}

pub(crate) fn record(scenes: &[Scene], name: &str) {
    let scene = scenes.iter().find(|scene| scene.name == name).unwrap();
    let mut plan = Plan::read();
    plan.rate = rate().unwrap_or(plan.rate);
    record_scene(name, (scene.stage)(), (scene.script)(), plan.reel_of(name));
}

/// Writes each new picture. Many pictures of a calm scene are equal.
struct Album<'a> {
    folder: &'a Path,
    size: Size<u32>,
    last: Vec<u8>,
    files: u32,
}

impl Album<'_> {
    fn add(&mut self, pixels: Option<Vec<u8>>) -> u32 {
        if let Some(pixels) = pixels.filter(|pixels| *pixels != self.last) {
            self.files += 1;
            let file = self.folder.join(format!("{:05}.png", self.files));
            write_png(&file, self.size, &pixels);
            self.last = pixels;
        }
        self.files
    }
}

fn wish_of(state: &State) -> RedrawRequest {
    match state {
        State::Outdated => RedrawRequest::NextFrame,
        State::Updated { redraw_request, .. } => *redraw_request,
    }
}

/// Does the steps of a script without pictures. It stops at a step that does not find its
/// place, and at a result that does not show.
pub(crate) fn rehearse(name: &str, stage: Stage, script: Script, reel: Reel) {
    let (mut recorder, folder) = Recorder::new(name, stage, reel);
    recorder.rehearses = true;
    let (mut before, mut letters) = (Duration::ZERO, 0);
    let mut steps = script.in_order().into_iter().peekable();
    while let Some((at, step)) = steps.next() {
        for _ in 0..answers_due(before, at) {
            recorder.hear_answer();
        }
        before = at;
        let is_letter = |step: &Step| matches!(step, Step::Key(_));
        let has_more = is_letter(&step) && steps.peek().is_some_and(|(_, next)| is_letter(next));
        letters = if has_more { letters + 1 } else { 0 };
        let skips = !recorder.holds && letters % LETTERS != 0;
        recorder.holds |= skips;
        recorder.perform(at, step);
        recorder.holds &= !skips;
        recorder.works_until(at);
        recorder.examine_text(at);
        recorder.settle(recorder.clock.after(at));
    }
    drop(folder);
}

/// Records a scene in a new folder with its name.
pub(crate) fn record_scene(name: &str, stage: Stage, script: Script, reel: Reel) {
    let into = directory().join(name);
    if into.exists() {
        std::fs::remove_dir_all(&into).unwrap();
    }
    std::fs::create_dir_all(&into).unwrap();
    let alone = stage.pages.clone();
    let (mut recorder, folder) = Recorder::new(name, stage, reel);
    let clock = recorder.clock;
    let start = script.start;
    recorder.start = start;
    let mut steps = script.in_order().into_iter().peekable();
    let _ = recorder.picture(clock.at(0));
    while let Some((at, step)) = steps.next_if(|(at, _)| *at < start) {
        recorder.perform(at, step);
        let _ = recorder.picture(clock.at(0));
    }
    recorder.advance(start);
    thread::sleep(MARK_REST);
    let _ = recorder.picture(clock.at(0));
    recorder.stale = true;
    let mut album = Album {
        folder: &into,
        size: reel.window.pixels(),
        last: Vec::new(),
        files: 0,
    };
    let (mut pictures, mut typed, mut told) = (Vec::new(), Vec::new(), Vec::new());
    let mut before = start;
    for picture in 0..reel.pictures {
        let time = start + time_of(picture, reel.rate);
        for _ in 0..answers_due(before, time) {
            recorder.hear_answer();
        }
        before = time;
        while let Some((at, step)) = steps.next_if(|(at, _)| *at <= time) {
            recorder.perform(at, step);
        }
        recorder.advance(time);
        let work = std::mem::take(&mut recorder.work);
        if work.typed {
            typed.push(picture);
        }
        if work.told {
            told.push(picture);
        }
        recorder.works_until(time);
        recorder.examine_text(time);
        let pixels = recorder.picture(clock.at(picture));
        let scrolled = recorder.scrolled();
        pictures.push(Picture {
            file: album.add(pixels),
            pointer: recorder.place(),
            scrolled,
            rest: recorder.rest(scrolled),
        });
    }
    let track = Track {
        rate: reel.rate,
        notes: std::mem::take(&mut recorder.notes),
        area: recorder.area(),
        typed,
        told,
        pictures,
    };
    let file = BufWriter::new(File::create(into.join("track.json")).unwrap());
    serde_json::to_writer(file, &track).unwrap();
    for page in alone {
        let picture = recorder.app.page_picture(page - 1, PAGE_SCALE);
        write_png(
            &into.join(format!("page-{page:03}.png")),
            Size::new(picture.width, picture.height),
            &picture.rgba,
        );
    }
    drop(folder);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_of_a_picture_comes_only_from_its_number() {
        assert_eq!(time_of(0, 60), Duration::ZERO);
        assert_eq!(time_of(60, 60), Duration::from_secs(1));
        assert_eq!(time_of(45, 30), Duration::from_millis(1500));
    }

    #[test]
    fn a_scene_has_its_length_times_the_rate_pictures() {
        assert_eq!(pictures_in(Duration::from_secs(8), 60), 480);
        assert_eq!(pictures_in(Duration::from_millis(1500), 30), 45);
    }

    fn plan(rate: u32, starts: [u64; 3]) -> Plan {
        let shot = |scene: &str, start| Shot {
            scene: scene.to_owned(),
            start,
            scale: None,
        };
        let clip = |scene: &str, delay| Clip {
            scene: scene.to_owned(),
            delay,
            scale: None,
        };
        Plan {
            rate,
            window: Window {
                units: [800, 601],
                scale: 1.5,
            },
            shots: vec![shot("write", starts[0])],
            rush: vec![Screen {
                start: starts[1],
                clips: vec![clip("quote", 0), clip("chat", 500)],
            }],
            wall: Wall { start: starts[2] },
        }
    }

    #[test]
    fn a_shot_starts_at_the_picture_that_is_nearest_to_its_time() {
        let plan = plan(30, [0, 0, 0]);

        assert_eq!(
            [0, 1016, 1017, 1050].map(|time| plan.picture_at(time)),
            [0, 30, 31, 32]
        );
    }

    #[test]
    fn a_shot_ends_at_the_start_of_the_next_one() {
        let plan = plan(60, [0, 2554, 3791]);

        assert_eq!(plan.pictures("write"), 153);
        assert_eq!(plan.pictures("write") + plan.pictures("quote"), 227);
        assert_eq!(plan.pictures("quote") - plan.pictures("chat"), 30);
    }

    #[test]
    fn a_window_has_its_scale_times_as_many_pixels() {
        assert_eq!(plan(60, [0; 3]).window.pixels(), Size::new(1200, 902));
    }

    #[test]
    fn a_scene_with_a_smaller_scale_has_a_larger_window_with_the_same_pixels() {
        let mut plan = plan(60, [0; 3]);
        plan.window.units = [1200, 592];
        plan.rush[0].clips[0].scale = Some(1.2);

        assert_eq!(plan.window_of("write").units, [1200, 592]);
        assert_eq!(plan.window_of("quote").units, [1500, 740]);
        assert_eq!(plan.window_of("quote").pixels(), plan.window.pixels());
    }

    #[test]
    fn a_search_shows_ten_answers_in_one_second_at_each_rate() {
        for rate in [2, 30, 60] {
            let shown: u128 = (0..rate)
                .map(|picture| answers_due(time_of(picture, rate), time_of(picture + 1, rate)))
                .sum();

            assert_eq!(shown, 10, "{rate}");
        }
    }

    #[test]
    fn the_wheel_starts_and_stops_softly() {
        let mut roll = Roll {
            from: 0.0,
            by: 300.0,
            start: Duration::from_secs(1),
            length: Duration::from_secs(2),
            done: 0.0,
        };

        let turns = [500, 1200, 2000, 2800, 3000, 3500]
            .map(|time| roll.turn(Duration::from_millis(time)).round());

        assert_eq!(turns, [0.0, 3.0, 147.0, 147.0, 3.0, 0.0]);
        assert!(!roll.is_over(Duration::from_millis(2999)));
        assert!(roll.is_over(Duration::from_secs(3)));
    }

    #[test]
    fn a_scroll_takes_its_time_in_the_script() {
        let script = Script::default().scrolls(300.0, 1200).selects_all();
        let steps = script.in_order();

        assert!(matches!(steps[0], (Duration::ZERO, Step::Scroll { .. })));
        assert_eq!(steps[1].0, Duration::from_millis(1200));
        assert!(matches!(steps[1].1, Step::SelectAll));
    }

    #[test]
    fn only_a_sheet_with_its_unit_draws_a_new_cover() {
        let sheet = |text: &str| CoverMessage::Set(CoverField::Sheet, text.to_owned());

        assert!(!is_complete(&sheet("0.25")));
        assert!(is_complete(&sheet("0.25mm")));
        assert!(is_complete(&CoverMessage::Colors(1)));
    }

    #[test]
    fn the_clock_of_a_scene_stays_behind_the_clock_of_the_computer() {
        let now = Instant::now();
        let clock = Clock::behind(now, 60);

        assert!(clock.at(60 * 59) < now);
        assert_eq!(clock.at(60) - clock.at(0), Duration::from_secs(1));
    }

    #[test]
    fn the_same_text_has_the_same_rhythm_each_time() {
        assert_eq!(keystrokes("Good paper.", 40), keystrokes("Good paper.", 40));
    }

    #[test]
    fn the_keys_have_one_pace_and_a_rest_after_a_sentence() {
        let (keys, length) = keystrokes("ab. c", 40);
        let times: Vec<u128> = keys.iter().map(|(at, _)| at.as_millis()).collect();

        assert_eq!(times, [0, 40, 80, 300, 340]);
        assert_eq!(length, Duration::from_millis(380));
        assert_eq!(
            keys.iter().map(|(_, key)| *key).collect::<String>(),
            "ab. c"
        );
    }

    #[test]
    fn the_pointer_starts_and_stops_at_the_ends_of_its_path() {
        let (from, to) = (Point::new(10.0, 20.0), Point::new(210.0, 120.0));

        assert_eq!(on_path(from, to, 0.0), from);
        assert_eq!(on_path(from, to, 1.0), to);
        assert_eq!(on_path(from, to, 1.5), to);
    }

    #[test]
    fn the_pointer_is_slow_at_the_ends_and_fast_in_the_middle() {
        let (from, to) = (Point::ORIGIN, Point::new(100.0, 0.0));
        let x = |share| on_path(from, to, share).x;

        assert!(x(0.1) < 5.0);
        assert!((x(0.5) - 50.0).abs() < 0.01);
        assert!(x(0.9) > 95.0);
    }

    #[test]
    fn the_path_of_the_pointer_has_a_small_bend() {
        let middle = on_path(Point::ORIGIN, Point::new(100.0, 0.0), 0.5);

        assert!((middle.y - 3.0).abs() < 0.01);
    }

    #[test]
    fn a_move_without_length_is_a_jump() {
        let travel = Travel {
            from: Point::ORIGIN,
            to: Point::new(5.0, 5.0),
            start: Duration::from_secs(1),
            length: Duration::ZERO,
        };

        assert_eq!(travel.at(Duration::from_secs(1)), Point::new(5.0, 5.0));
        assert!(travel.is_over(Duration::from_secs(1)));
    }

    #[test]
    fn the_steps_before_the_film_do_not_make_the_script_longer() {
        let script = Script::default().wait(500).films().types("ab", 100);

        assert_eq!(script.length(), Duration::from_millis(200));
        assert_eq!(script.start, Duration::from_millis(500));
    }

    #[test]
    fn steps_of_two_persons_go_in_the_order_of_time() {
        let script = Script::default()
            .types("ab", 100)
            .at(50)
            .colleague_types("c", 100);
        let length = script.length();
        let times: Vec<u128> = script
            .in_order()
            .iter()
            .map(|(at, _)| at.as_millis())
            .collect();

        assert_eq!(times, [0, 50, 100]);
        assert_eq!(length, Duration::from_millis(200));
    }

    #[test]
    fn a_click_holds_the_button_for_a_short_time() {
        let script = Script::default().click();

        assert_eq!(script.length(), Duration::from_millis(CLICK));
        let steps = script.in_order();
        assert!(matches!(steps[0].1, Step::Press));
        assert!(matches!(steps[1].1, Step::Release));
    }
}
