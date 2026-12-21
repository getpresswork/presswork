use std::f32::consts::PI;
use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::thread;
use std::time::{Duration, Instant};

use iced::keyboard::key::Named;
use iced::theme::{Base as _, Mode};
use iced::{Event, Point, Rectangle, Size};
use iced_test::core::renderer::{Headless, Style};
use iced_test::core::widget::operation::{Outcome, black_box, focusable};
use iced_test::core::widget::{Id, Operation};
use iced_test::core::{Pixels, clipboard, mouse, window};
use iced_test::runtime::user_interface::{Cache, UserInterface};
use iced_test::selector::{Candidate, Selector};
use iced_test::simulator;
use presswork_editor::Action as EditorAction;
use presswork_preview::Action as PreviewAction;
use presswork_ui::{font, font_size};
use serde::Serialize;

use crate::app::{App, Message, Pane, resize, send};
use crate::film_colleague::{Colleague, Errand};

const LEAD: Duration = Duration::from_secs(60);
const MARK_REST: Duration = Duration::from_millis(1600);
const SETTLE: usize = 4;
const CLICK: u64 = 90;
const BEND: f32 = 0.05;
const WOBBLE: [u64; 11] = [0, 9, 3, 15, 6, 1, 12, 4, 18, 7, 2];
const NANOSECONDS: u64 = 1_000_000_000;

type Ui<'a> = UserInterface<'a, Message, iced::Theme, iced::Renderer>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Shot {
    pub(crate) width: u16,
    pub(crate) height: u16,
    pub(crate) scale: f32,
    pub(crate) rate: u32,
    pub(crate) editor_only: bool,
}

pub(crate) const DESKTOP: Shot = Shot {
    width: 1920,
    height: 1080,
    scale: 1.5,
    rate: 60,
    editor_only: false,
};
pub(crate) const PHONE: Shot = Shot {
    width: 1080,
    height: 1230,
    scale: 1.5,
    rate: 30,
    editor_only: false,
};
pub(crate) const PHONE_EDITOR: Shot = Shot {
    scale: 2.0,
    editor_only: true,
    ..PHONE
};

impl Shot {
    fn window(self) -> Size {
        Size::new(
            f32::from(self.width) / self.scale,
            f32::from(self.height) / self.scale,
        )
    }

    fn pixels(self) -> Size<u32> {
        Size::new(u32::from(self.width), u32::from(self.height))
    }
}

pub(crate) fn time_of(picture: u32, rate: u32) -> Duration {
    Duration::from_nanos(u64::from(picture) * NANOSECONDS / u64::from(rate))
}

pub(crate) fn pictures_in(length: Duration, rate: u32) -> u32 {
    u32::try_from(length.as_millis() * u128::from(rate) / 1000).unwrap()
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
        self.start + time_of(picture, self.rate)
    }
}

fn rest_after(character: char) -> u64 {
    match character {
        '.' => 160,
        ',' => 80,
        '\n' => 120,
        ' ' => 10,
        _ => 0,
    }
}

pub(crate) fn keystrokes(text: &str, pace: u64) -> (Vec<(Duration, char)>, Duration) {
    let mut at = 0;
    let keys = text
        .chars()
        .zip(WOBBLE.into_iter().cycle())
        .map(|(character, wobble)| {
            let struck = Duration::from_millis(at);
            at += pace + wobble + rest_after(character);
            (struck, character)
        })
        .collect();
    (keys, Duration::from_millis(at))
}

pub(crate) fn on_path(from: Point, to: Point, share: f32) -> Point {
    if share >= 1.0 {
        return to;
    }
    let share = share.max(0.0);
    let eased = share * share * (3.0 - 2.0 * share);
    let bend = (PI * eased).sin() * BEND;
    let way = to - from;
    Point::new(
        from.x + way.x * eased - way.y * bend,
        from.y + way.y * eased + way.x * bend,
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
    Window { x: f32, y: f32 },
    Page { x: f32, y: f32 },
    Id(&'static str),
    Words(String),
    Beginning(&'static str),
    Tool { words: String, symbol: String },
    Field,
}

pub(crate) enum Step {
    Tell(Box<Message>),
    Key(char),
    Focus(String),
    Unfocus,
    Move { to: Target, length: Duration },
    Press,
    Release,
    Colleague(Errand),
}

#[derive(Default)]
pub(crate) struct Script {
    now: Duration,
    end: Duration,
    steps: Vec<(Duration, Step)>,
}

impl Script {
    pub(crate) fn starts_at(target: Target) -> Self {
        Self::default().moves(target, 0)
    }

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

    pub(crate) fn focus(self, id: impl Into<String>) -> Self {
        self.step(Step::Focus(id.into()))
    }

    pub(crate) fn unfocus(self) -> Self {
        self.step(Step::Unfocus)
    }

    pub(crate) fn moves(self, to: Target, milliseconds: u64) -> Self {
        let length = Duration::from_millis(milliseconds);
        self.step(Step::Move { to, length }).wait(milliseconds)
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

    pub(crate) fn types(self, text: &str, pace: u64) -> Self {
        self.strikes(text, pace, Step::Key)
    }

    pub(crate) fn colleague_stands_after(self, words: &'static str) -> Self {
        self.step(Step::Colleague(Errand::StandAfter(words)))
    }

    pub(crate) fn colleague_types(self, text: &str, pace: u64) -> Self {
        self.strikes(text, pace, |character| {
            Step::Colleague(Errand::Type(character))
        })
    }

    pub(crate) fn length(&self) -> Duration {
        self.end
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
}

pub(crate) struct Scene {
    pub(crate) name: &'static str,
    pub(crate) length: Duration,
    pub(crate) phone: Shot,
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
struct Track {
    width: u16,
    height: u16,
    rate: u32,
    pictures: Vec<Option<Place>>,
    clicks: Vec<u32>,
}

struct Recorder {
    app: App,
    colleague: Option<Colleague>,
    cache: Cache,
    renderer: iced::Renderer,
    shot: Shot,
    pointer: Option<Point>,
    travel: Option<Travel>,
    held: bool,
}

impl Recorder {
    fn new(app: App, colleague: Option<Colleague>, shot: Shot) -> Self {
        load_fonts();
        let renderer = futures::executor::block_on(<iced::Renderer as Headless>::new(
            font::UI,
            Pixels(font_size::BODY),
            Some("tiny-skia"),
        ))
        .unwrap();
        Self {
            app,
            colleague,
            cache: Cache::default(),
            renderer,
            shot,
            pointer: None,
            travel: None,
            held: false,
        }
    }

    fn with_ui<T>(
        &mut self,
        act: impl FnOnce(&mut Ui<'_>, &mut iced::Renderer, &mut Vec<Message>) -> T,
    ) -> (T, Vec<Message>) {
        let mut messages = Vec::new();
        let cache = std::mem::take(&mut self.cache);
        let mut ui = UserInterface::build(
            self.app.view(),
            self.shot.window(),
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
        let messages = self.answers(events);
        self.tell(messages);
    }

    fn answers(&mut self, events: &[Event]) -> Vec<Message> {
        let cursor = self.cursor();
        let ((), messages) = self.with_ui(|ui, renderer, messages| {
            let _ = ui.update(events, cursor, renderer, &mut clipboard::Null, messages);
        });
        messages
    }

    fn tell(&mut self, messages: Vec<Message>) {
        if messages.is_empty() {
            return;
        }
        let edits = messages.iter().any(changes_the_text);
        let marks = messages.iter().any(marks_the_page);
        for message in messages {
            send(&mut self.app, message);
        }
        if edits {
            self.app.compile_now();
            self.app.draw_equation();
        } else {
            self.app.render_pages_now();
        }
        if marks {
            thread::sleep(MARK_REST);
        }
    }

    fn perform(&mut self, at: Duration, step: Step) {
        self.advance(at);
        match step {
            Step::Tell(message) => self.tell(vec![*message]),
            Step::Key(character) => self.events(&key(character)),
            Step::Focus(id) => self.operate(&mut focusable::focus::<()>(Id::from(id))),
            Step::Unfocus => self.operate(&mut focusable::unfocus::<()>()),
            Step::Move { to, length } => {
                let to = self.place_of(&to);
                self.travel = Some(Travel {
                    from: self.pointer.unwrap_or(to),
                    to,
                    start: at,
                    length,
                });
                self.advance(at);
            }
            Step::Press => {
                self.held = true;
                self.events(&[Event::Mouse(mouse::Event::ButtonPressed(
                    mouse::Button::Left,
                ))]);
            }
            Step::Release => {
                self.held = false;
                self.events(&[Event::Mouse(mouse::Event::ButtonReleased(
                    mouse::Button::Left,
                ))]);
            }
            Step::Colleague(errand) => {
                let messages = self.colleague.as_mut().unwrap().run(&errand);
                self.tell(messages);
            }
        }
    }

    fn operate(&mut self, operation: &mut dyn Operation) {
        let _ = self.with_ui(|ui, renderer, _| ui.operate(renderer, operation));
    }

    fn advance(&mut self, time: Duration) {
        let Some(travel) = self.travel else {
            return;
        };
        let position = travel.at(time);
        if travel.is_over(time) {
            self.travel = None;
        }
        if self.pointer != Some(position) {
            self.pointer = Some(position);
            self.events(&[Event::Mouse(mouse::Event::CursorMoved { position })]);
        }
    }

    fn place_of(&mut self, target: &Target) -> Point {
        let window = self.shot.window();
        let found = match target {
            Target::Window { x, y } => {
                return Point::new(window.width * x, window.height * y);
            }
            Target::Page { x, y } => {
                let page = Id::new("page-0");
                return self
                    .find(|candidate| (candidate.id() == Some(&page)).then(|| candidate.bounds()))
                    .map(|page| Point::new(page.x + page.width * x, page.y + page.height * y))
                    .unwrap();
            }
            Target::Id(id) => {
                let id = Id::from(*id);
                self.find(|candidate| {
                    (candidate.id() == Some(&id))
                        .then(|| candidate.visible_bounds())
                        .flatten()
                })
            }
            Target::Words(words) => self.find(|candidate| words_in(&candidate, |all| all == words)),
            Target::Beginning(words) => {
                self.find(|candidate| words_in(&candidate, |all| all.starts_with(words)))
            }
            Target::Tool { words, symbol } => self
                .find(|candidate| words_in(&candidate, |all| all == words))
                .or_else(|| self.find(|candidate| words_in(&candidate, |all| all == symbol))),
            Target::Field => self.find_last(|candidate| match candidate {
                Candidate::Focusable {
                    id: None,
                    visible_bounds,
                    ..
                } => visible_bounds,
                _ => None,
            }),
        };
        found
            .unwrap_or_else(|| panic!("The window does not show {target:?}"))
            .center()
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

    fn find_last(
        &mut self,
        wanted: impl FnMut(Candidate<'_>) -> Option<Rectangle> + Send,
    ) -> Option<Rectangle> {
        let mut operation = Selector::find_all(wanted);
        let _ = self.with_ui(|ui, renderer, _| {
            ui.operate(renderer, &mut black_box(&mut operation));
        });
        match operation.finish() {
            Outcome::Some(found) => found.last().copied(),
            _ => None,
        }
    }

    fn picture(&mut self, now: Instant) -> Vec<u8> {
        for _ in 0..SETTLE {
            let messages = self.answers(&[redraw(now)]);
            if messages.is_empty() {
                break;
            }
            self.tell(messages);
        }
        let theme = self.app.theme();
        let base = theme.base();
        let cursor = self.cursor();
        let shot = self.shot;
        let (pixels, _) = self.with_ui(|ui, renderer, messages| {
            let _ = ui.update(
                &[Event::Mouse(mouse::Event::CursorLeft)],
                mouse::Cursor::Unavailable,
                renderer,
                &mut clipboard::Null,
                messages,
            );
            let _ = ui.update(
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
            renderer.screenshot(shot.pixels(), shot.scale, base.background_color)
        });
        pixels
    }

    fn place(&self) -> Option<Place> {
        self.pointer.map(|point| Place {
            x: point.x * self.shot.scale,
            y: point.y * self.shot.scale,
            held: self.held,
        })
    }
}

fn redraw(now: Instant) -> Event {
    Event::Window(window::Event::RedrawRequested(now))
}

fn key(character: char) -> Vec<Event> {
    if character == '\n' {
        simulator::tap_key(Named::Enter, None).collect()
    } else {
        simulator::typewrite(&character.to_string()).collect()
    }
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

fn changes_the_text(message: &Message) -> bool {
    matches!(
        message,
        Message::Editor(_)
            | Message::Complete(_)
            | Message::Table(_)
            | Message::Math(_)
            | Message::Live(_)
    )
}

fn marks_the_page(message: &Message) -> bool {
    matches!(
        message,
        Message::Preview(PreviewAction::Click(_))
            | Message::Typeset(_)
            | Message::Editor(EditorAction::Move { .. } | EditorAction::MoveTo { .. })
    )
}

fn load_fonts() {
    static FONTS: Once = Once::new();
    FONTS.call_once(|| {
        let mut system = iced_test::renderer::graphics::text::font_system()
            .write()
            .unwrap();
        for font in crate::fonts() {
            system.load_font(font);
        }
    });
}

fn directory() -> PathBuf {
    std::env::var_os("PRESSWORK_FILM").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/film"),
        PathBuf::from,
    )
}

fn write_png(path: &Path, shot: Shot, pixels: &[u8]) {
    let file = BufWriter::new(File::create(path).unwrap());
    let size = shot.pixels();
    let mut encoder = png::Encoder::new(file, size.width, size.height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(pixels).unwrap();
    writer.finish().unwrap();
}

pub(crate) fn record(scene: &Scene) {
    for (version, shot) in [("desktop", DESKTOP), ("phone", scene.phone)] {
        let folder = directory().join(format!("{}-{version}", scene.name));
        if folder.exists() {
            std::fs::remove_dir_all(&folder).unwrap();
        }
        std::fs::create_dir_all(&folder).unwrap();
        record_shot(scene, shot, &folder);
    }
}

fn record_shot(scene: &Scene, shot: Shot, into: &Path) {
    let Stage {
        mut app,
        colleague,
        folder,
    } = (scene.stage)();
    send(&mut app, Message::SystemTheme(Mode::Light));
    resize(&mut app, shot.window().width);
    if shot.editor_only {
        send(&mut app, Message::Pane(Pane::Preview));
    }
    app.compile_now();
    thread::sleep(MARK_REST);
    let clock = Clock::behind(Instant::now(), shot.rate);
    let mut recorder = Recorder::new(app, colleague, shot);
    let mut steps = (scene.script)().in_order().into_iter().peekable();
    let mut track = Track {
        width: shot.width,
        height: shot.height,
        rate: shot.rate,
        pictures: Vec::new(),
        clicks: Vec::new(),
    };
    for picture in 0..pictures_in(scene.length, shot.rate) {
        let time = time_of(picture, shot.rate);
        while let Some((at, step)) = steps.next_if(|(at, _)| *at <= time) {
            if matches!(step, Step::Press) {
                track.clicks.push(picture + 1);
            }
            recorder.perform(at, step);
        }
        recorder.advance(time);
        let pixels = recorder.picture(clock.at(picture));
        write_png(&into.join(format!("{:05}.png", picture + 1)), shot, &pixels);
        track.pictures.push(recorder.place());
    }
    assert!(
        steps.next().is_none(),
        "{} ends before its last step",
        scene.name
    );
    let file = BufWriter::new(File::create(into.join("pointer.json")).unwrap());
    serde_json::to_writer(file, &track).unwrap();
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
    fn the_keys_have_small_differences_and_a_rest_after_a_sentence() {
        let (keys, length) = keystrokes("ab. c", 40);
        let times: Vec<u128> = keys.iter().map(|(at, _)| at.as_millis()).collect();

        assert_eq!(times, [0, 40, 89, 292, 357]);
        assert_eq!(length, Duration::from_millis(403));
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

        assert!((middle.y - 5.0).abs() < 0.01);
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
        assert_eq!(length, Duration::from_millis(209));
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
