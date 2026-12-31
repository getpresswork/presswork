//! The splash screen: a picture that shows while Presswork starts.
//!
//! The graphics and the fonts of the app take most of the start, and the app cannot draw before
//! they are ready. A process can also have only one event loop. Thus a second process, which
//! needs neither, draws the picture until the app has drawn its first window.
//!
//! The app writes the names of the things that it loads to the input of the second process, one
//! on each line. The second process writes one byte when a person can see the picture.

use std::collections::VecDeque;
use std::io::{self, BufRead, Read, Write};
use std::num::NonZeroU32;
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::thread;
use std::time::{Duration, Instant};

use futures::FutureExt;
use futures::channel::oneshot;
use futures::future::{BoxFuture, Shared};
use presswork_ui::font;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};
use skrifa::instance::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider};
use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopBuilder};
use winit::window::{Window, WindowAttributes, WindowId};

use crate::appearance::{self, Appearance};
use crate::i18n::Localizer;
use crate::release_name;

/// The argument that makes this program show the splash screen, and not the app.
pub(crate) const ARGUMENT: &str = "--splash";

const BACKGROUND: &[u8] = include_bytes!("../splash/splash.png");
const WIDTH: f32 = 800.0;
const HEIGHT: f32 = 500.0;
const LINE_SIZE: f32 = 13.0;
/// The part of the picture at the left of the engraving.
const LINE_WIDTH: f32 = 248.0;
const LEFT: f32 = 37.0;
/// The red of the column at the right of the picture.
const RED: &str = "#ee5a3f";
const MARK_SIZE: f32 = 19.0;

/// The time that the picture stays at least.
const HOLD: Duration = Duration::from_secs(2);
/// The time that the app waits for the picture at most.
const PATIENCE: Duration = Duration::from_secs(3);
/// The time that the picture stays after the app drew its first window. The desktop needs some
/// time to show this window, and an empty place would show in this time.
const OVERLAP: Duration = Duration::from_millis(200);
/// The time that each line stays at least. Most things load in some milliseconds.
const LINE_TIME: Duration = Duration::from_millis(300);

/// The splash screen, which shows until this value is dropped.
pub(crate) struct Splash {
    lines: Box<dyn Write>,
    held: Shared<BoxFuture<'static, ()>>,
}

impl Splash {
    /// Presswork also starts without the splash screen, so an error has no effect.
    pub(crate) fn start() -> Option<Self> {
        let mut child = Command::new(std::env::current_exe().ok()?)
            .arg(ARGUMENT)
            // The desktop gives these to the first window of the app.
            .env_remove("DESKTOP_STARTUP_ID")
            .env_remove("XDG_ACTIVATION_TOKEN")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let lines = child.stdin.take()?;
        let mut answer = child.stdout.take()?;
        let (sender, seen) = oneshot::channel();
        thread::spawn(move || {
            if answer.read_exact(&mut [0]).is_ok() {
                let _ = sender.send(());
            } else {
                drop(sender);
            }
            child.wait()
        });
        let held = hold(seen, PATIENCE, HOLD).boxed().shared();
        Some(Self {
            lines: Box::new(lines),
            held,
        })
    }

    #[cfg(test)]
    pub(crate) fn empty() -> Self {
        Self {
            lines: Box::new(io::sink()),
            held: futures::future::ready(()).boxed().shared(),
        }
    }

    /// Shows the name of a thing that the app loads now.
    pub(crate) fn say(&mut self, name: &str) {
        if let Some(line) = name.lines().next() {
            let _ = writeln!(self.lines, "{line}");
        }
    }

    /// Waits until a person had the time to look at the picture.
    pub(crate) fn held(&self) -> impl Future<Output = ()> + Send + 'static {
        self.held.clone()
    }
}

async fn hold(seen: oneshot::Receiver<()>, patience: Duration, time: Duration) {
    if let Ok(Ok(())) = tokio::time::timeout(patience, seen).await {
        tokio::time::sleep(time).await;
    }
}

/// Draws the splash screen until the standard input closes.
pub(crate) fn show() {
    let Some(background) = Picture::decode(BACKGROUND) else {
        return;
    };
    let Ok(event_loop) = event_loop() else {
        return;
    };
    let proxy = event_loop.create_proxy();
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            let _ = proxy.send_event(News::Line(line));
        }
        thread::sleep(OVERLAP);
        let _ = proxy.send_event(News::Close);
    });
    let mut screen = Screen {
        background,
        localizer: Appearance::load(appearance::appearance_file()).localizer(),
        lines: Lines::default(),
        shown: None,
        seen: false,
    };
    let _ = event_loop.run_app(&mut screen);
}

#[derive(Debug)]
enum News {
    Line(String),
    Close,
}

fn event_loop() -> Result<EventLoop<News>, winit::error::EventLoopError> {
    let mut builder = EventLoop::with_user_event();
    stay_out_of_the_dock(&mut builder);
    builder.build()
}

#[cfg(target_os = "macos")]
fn stay_out_of_the_dock(builder: &mut EventLoopBuilder<News>) {
    use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};

    builder
        .with_activation_policy(ActivationPolicy::Accessory)
        .with_activate_ignoring_other_apps(false);
}

#[cfg(not(target_os = "macos"))]
const fn stay_out_of_the_dock(_builder: &mut EventLoopBuilder<News>) {}

/// The lines in their sequence. Each one stays long enough that a person can read it.
#[derive(Debug, Default)]
struct Lines {
    shown: Option<(String, Instant)>,
    waiting: VecDeque<String>,
}

impl Lines {
    fn add(&mut self, line: String) {
        self.waiting.push_back(line);
    }

    /// Shows the next line if its time has come. Returns if the picture changes.
    fn turn(&mut self, now: Instant) -> bool {
        if self.next_turn().is_some_and(|next| now < next) {
            return false;
        }
        let Some(line) = self.waiting.pop_front() else {
            return false;
        };
        self.shown = Some((line, now));
        true
    }

    /// The time of the next line. It is in the past if the line can show now.
    fn next_turn(&self) -> Option<Instant> {
        let (_, since) = self.shown.as_ref()?;
        (!self.waiting.is_empty()).then(|| *since + LINE_TIME)
    }

    fn text(&self) -> &str {
        self.shown.as_ref().map_or("", |(line, _)| line)
    }
}

struct Screen {
    background: Picture,
    localizer: Localizer,
    lines: Lines,
    shown: Option<Shown>,
    seen: bool,
}

impl Screen {
    fn turn_lines(&mut self, event_loop: &ActiveEventLoop) {
        if self.lines.turn(Instant::now())
            && let Some(shown) = &self.shown
        {
            shown.window.request_redraw();
        }
        event_loop.set_control_flow(
            self.lines
                .next_turn()
                .map_or(ControlFlow::Wait, ControlFlow::WaitUntil),
        );
    }
}

struct Shown {
    window: Rc<Window>,
    surface: Surface<Rc<Window>, Rc<Window>>,
}

impl Shown {
    fn open(event_loop: &ActiveEventLoop) -> Option<Self> {
        let window = Rc::new(event_loop.create_window(attributes(event_loop)).ok()?);
        let context = Context::new(Rc::clone(&window)).ok()?;
        let surface = Surface::new(&context, Rc::clone(&window)).ok()?;
        Some(Self { window, surface })
    }

    fn draw(&mut self, background: &Picture, localizer: &Localizer, line: &str) -> Option<()> {
        let PhysicalSize { width, height } = self.window.inner_size();
        self.surface
            .resize(NonZeroU32::new(width)?, NonZeroU32::new(height)?)
            .ok()?;
        let mut buffer = self.surface.buffer_mut().ok()?;
        let version = env!("CARGO_PKG_VERSION");
        let picture = picture(background, localizer, version, line, width, height)?;
        for (pixel, [red, green, blue]) in buffer.iter_mut().zip(&picture.pixels) {
            *pixel = u32::from_be_bytes([0, *red, *green, *blue]);
        }
        self.window.pre_present_notify();
        buffer.present().ok()
    }
}

impl ApplicationHandler<News> for Screen {
    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        if matches!(cause, StartCause::ResumeTimeReached { .. }) {
            self.turn_lines(event_loop);
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.shown = Shown::open(event_loop);
        match &self.shown {
            Some(shown) => shown.window.request_redraw(),
            None => event_loop.exit(),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(shown) = &mut self.shown else {
            return;
        };
        match event {
            WindowEvent::RedrawRequested => {
                if shown
                    .draw(&self.background, &self.localizer, self.lines.text())
                    .is_none()
                {
                    event_loop.exit();
                } else if !self.seen {
                    self.seen = true;
                    let mut answer = io::stdout().lock();
                    let _ = answer.write_all(b"\n").and_then(|()| answer.flush());
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                shown.window.request_redraw();
            }
            WindowEvent::CloseRequested => event_loop.exit(),
            _ => {}
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, news: News) {
        match news {
            News::Line(line) => {
                self.lines.add(line);
                self.turn_lines(event_loop);
            }
            News::Close => event_loop.exit(),
        }
    }
}

fn attributes(event_loop: &ActiveEventLoop) -> WindowAttributes {
    let size = LogicalSize::new(WIDTH, HEIGHT);
    let mut attributes = Window::default_attributes()
        .with_title("Presswork")
        .with_inner_size(size)
        .with_resizable(false)
        .with_decorations(false)
        .with_active(false);
    if let Some(monitor) = event_loop.primary_monitor() {
        attributes = attributes.with_position(center(
            monitor.position(),
            monitor.size(),
            size.to_physical(monitor.scale_factor()),
        ));
    }
    for_the_desktop(attributes)
}

#[cfg(target_os = "linux")]
fn for_the_desktop(attributes: WindowAttributes) -> WindowAttributes {
    use winit::platform::wayland::WindowAttributesExtWayland;
    use winit::platform::x11::{WindowAttributesExtX11, WindowType};

    let id = crate::APPLICATION_ID;
    let attributes = WindowAttributesExtX11::with_name(attributes, id, id)
        .with_x11_window_type(vec![WindowType::Splash]);
    WindowAttributesExtWayland::with_name(attributes, id, id)
}

#[cfg(windows)]
fn for_the_desktop(attributes: WindowAttributes) -> WindowAttributes {
    use winit::platform::windows::WindowAttributesExtWindows;

    attributes
        .with_skip_taskbar(true)
        .with_undecorated_shadow(true)
}

#[cfg(not(any(target_os = "linux", windows)))]
const fn for_the_desktop(attributes: WindowAttributes) -> WindowAttributes {
    attributes
}

fn center(
    corner: PhysicalPosition<i32>,
    monitor: PhysicalSize<u32>,
    window: PhysicalSize<u32>,
) -> PhysicalPosition<i32> {
    let half = |outer: u32, inner: u32| (outer.saturating_sub(inner) / 2).cast_signed();
    PhysicalPosition::new(
        corner.x + half(monitor.width, window.width),
        corner.y + half(monitor.height, window.height),
    )
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Picture {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 3]>,
}

impl Picture {
    fn decode(file: &[u8]) -> Option<Self> {
        let mut decoder = png::Decoder::new(io::Cursor::new(file));
        decoder.set_transformations(png::Transformations::EXPAND);
        let mut reader = decoder.read_info().ok()?;
        let mut bytes = vec![0; reader.output_buffer_size()?];
        let frame = reader.next_frame(&mut bytes).ok()?;
        (frame.color_type == png::ColorType::Rgb).then_some(())?;
        Some(Self {
            width: usize::try_from(frame.width).ok()?,
            height: usize::try_from(frame.height).ok()?,
            pixels: bytes.as_chunks().0.to_vec(),
        })
    }

    /// Each new pixel is the average of the pixels that it covers, so the thin lines of the
    /// engraving stay even on each screen.
    fn scaled(&self, width: usize, height: usize) -> Self {
        let columns: Vec<_> = (0..width).map(|x| covered(x, self.width, width)).collect();
        let pixels = (0..height)
            .flat_map(|y| {
                let rows = covered(y, self.height, height);
                columns
                    .iter()
                    .map(move |columns| self.average(rows.clone(), columns.clone()))
            })
            .collect();
        Self {
            width,
            height,
            pixels,
        }
    }

    fn average(&self, rows: std::ops::Range<usize>, columns: std::ops::Range<usize>) -> [u8; 3] {
        let count = rows.len() * columns.len();
        let mut sum = [0; 3];
        for y in rows {
            for pixel in &self.pixels[y * self.width..][columns.clone()] {
                for (sum, part) in sum.iter_mut().zip(pixel) {
                    *sum += usize::from(*part);
                }
            }
        }
        sum.map(|sum| u8::try_from(sum / count).unwrap_or(u8::MAX))
    }
}

/// The pixels of the old side that pixel `index` of the new side covers, at least one.
fn covered(index: usize, old: usize, new: usize) -> std::ops::Range<usize> {
    let start = index * old / new;
    start..((index + 1) * old).div_ceil(new).max(start + 1)
}

fn picture(
    background: &Picture,
    localizer: &Localizer,
    version: &str,
    line: &str,
    width: u32,
    height: u32,
) -> Option<Picture> {
    let mut picture =
        background.scaled(usize::try_from(width).ok()?, usize::try_from(height).ok()?);
    let text = text(localizer, version, line, width, height)?;
    for (under, over) in picture.pixels.iter_mut().zip(text.pixels()) {
        let rest = u16::from(u8::MAX - over.alpha());
        for (under, over) in under
            .iter_mut()
            .zip([over.red(), over.green(), over.blue()])
        {
            let mixed = u16::from(over) + u16::from(*under) * rest / u16::from(u8::MAX);
            *under = u8::try_from(mixed).unwrap_or(u8::MAX);
        }
    }
    Some(picture)
}

/// The line with its last characters removed if it is too long. A line with a character that the
/// font does not have is empty.
fn fitted(line: &str) -> Option<String> {
    let font = FontRef::new(font::INTER_REGULAR).ok()?;
    let characters = font.charmap();
    let widths = font.glyph_metrics(Size::new(LINE_SIZE), LocationRef::default());
    let mut width = 0.0;
    let mut end = line.len();
    for (index, character) in line.char_indices() {
        width += widths.advance_width(characters.map(character)?)?;
        if width > LINE_WIDTH {
            end = end.min(index);
        }
    }
    let line = line[..end].trim_end();
    (!line.is_empty()).then(|| format!("{line}…"))
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;")
}

/// The mark in the corner at the top. A final release does not have it.
fn mark(localizer: &Localizer, version: &str) -> Option<String> {
    if !release_name::is_prerelease(version) {
        return None;
    }
    let words = localizer.text("release-prerelease");
    let font = FontRef::new(font::INTER_SEMIBOLD).ok()?;
    let characters = font.charmap();
    let widths = font.glyph_metrics(Size::new(MARK_SIZE), LocationRef::default());
    let width: f32 = words
        .chars()
        .filter_map(|character| widths.advance_width(characters.map(character)?))
        .sum();
    let width = LEFT + width + LEFT / 2.0;
    let words = escaped(&words);
    Some(format!(
        r#"<rect y="36" width="{width}" height="40" fill="{RED}"/>
        <text x="{LEFT}" y="63" font-size="{MARK_SIZE}" font-weight="600">{words}</text>"#
    ))
}

fn text(
    localizer: &Localizer,
    version: &str,
    line: &str,
    width: u32,
    height: u32,
) -> Option<Pixmap> {
    let mut options = Options::default();
    let fonts = options.fontdb_mut();
    fonts.load_font_data(font::INTER_REGULAR.to_vec());
    fonts.load_font_data(font::INTER_SEMIBOLD.to_vec());
    let mark = mark(localizer, version).unwrap_or_default();
    let release = escaped(&release_name::short(localizer, version));
    let line = escaped(&fitted(line).unwrap_or_default());
    let text = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}">
        <g font-family="Inter" fill="white">
        <text x="36" y="404" font-size="37" font-weight="600" letter-spacing="-0.9">Presswork</text>
        <text x="{LEFT}" y="432" font-size="16">{release}</text>
        <text x="{LEFT}" y="464" font-size="{LINE_SIZE}" fill-opacity="0.8">{line}</text>
        {mark}</g></svg>"#
    );
    let tree = Tree::from_str(&text, &options).ok()?;
    let mut pixels = Pixmap::new(width, height)?;
    let side = |pixels| u16::try_from(pixels).map(f32::from).ok();
    let transform = Transform::from_scale(side(width)? / WIDTH, side(height)? / HEIGHT);
    resvg::render(&tree, transform, &mut pixels.as_mut());
    Some(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checks(width: usize, height: usize) -> Picture {
        let pixels = (0..width * height)
            .map(|index| {
                if (index % width + index / width).is_multiple_of(2) {
                    [200, 100, 0]
                } else {
                    [100, 0, 50]
                }
            })
            .collect();
        Picture {
            width,
            height,
            pixels,
        }
    }

    #[test]
    fn a_picture_at_half_the_size_has_the_average_of_each_four_pixels() {
        let small = checks(8, 4).scaled(4, 2);

        assert_eq!(small.pixels, [[150, 50, 25]; 8]);
    }

    #[test]
    fn a_picture_at_its_own_size_does_not_change() {
        let picture = checks(5, 3);

        assert_eq!(picture.scaled(5, 3), picture);
    }

    #[test]
    fn a_larger_picture_repeats_the_pixels() {
        let picture = checks(2, 1);
        let [first, second] = [picture.pixels[0], picture.pixels[1]];

        assert_eq!(picture.scaled(4, 1).pixels, [first, first, second, second]);
    }

    #[test]
    fn the_background_has_two_pixels_for_each_point() {
        let background = Picture::decode(BACKGROUND).unwrap();

        assert_eq!((background.width, background.height), (1600, 1000));
    }

    /// The pixels that the text changes, as columns and rows.
    fn written(line: &str) -> Vec<(usize, usize)> {
        written_for("1.0.0", line)
    }

    fn written_for(version: &str, line: &str) -> Vec<(usize, usize)> {
        let background = Picture::decode(BACKGROUND).unwrap();
        let shown = picture(&background, &Localizer::english(), version, line, 800, 500).unwrap();
        let plain = background.scaled(800, 500);
        (0..shown.pixels.len())
            .filter(|index| shown.pixels[*index] != plain.pixels[*index])
            .map(|index| (index % 800, index / 800))
            .collect()
    }

    #[test]
    fn the_name_and_the_release_stay_at_their_place_above_the_line() {
        let without = written("");
        let with = written("Dictionaries");
        let rows = |from: usize, to: usize| {
            without
                .iter()
                .filter(|(_, row)| (from..to).contains(row))
                .count()
        };

        assert!(rows(370, 412) > 500, "the name shows");
        assert!(rows(418, 437) > 50, "the release shows");
        assert_eq!(rows(440, 500), 0);
        assert_eq!(with[..without.len()], without);
        assert!(with.len() > without.len() + 50, "the line shows");
    }

    #[test]
    fn a_prerelease_has_a_mark_at_the_top_and_a_final_release_has_none() {
        let at_the_top = |version: &str| {
            let changed = written_for(version, "");
            changed.iter().filter(|(_, row)| *row < 200).count()
        };

        for version in ["1.0.0-alpha.3", "1.0.0-beta.1", "1.0.0-rc.1"] {
            assert!(at_the_top(version) > 40 * 150, "{version}");
        }
        assert_eq!(at_the_top("1.0.0"), 0);
    }

    #[test]
    fn the_longest_stage_ends_before_the_engraving() {
        let changed = written_for("1.0.0-rc.10", "");

        assert!(changed.iter().all(|(column, _)| *column < 320));
    }

    #[test]
    fn a_long_line_ends_before_the_engraving() {
        let name = "A Complete and Unabridged History of the Printing Offices of the World";

        let line = fitted(name).unwrap();

        assert!(line.starts_with("A Complete and Unabridged History") && line.ends_with('…'));
        assert!(line.len() < name.len());
        assert!(written(name).iter().all(|(column, _)| *column < 300));
    }

    #[test]
    fn a_line_with_signs_of_markup_shows_as_it_is() {
        assert!(written("R&D <b>").len() > written("R").len());
    }

    #[test]
    fn a_line_with_characters_that_the_font_does_not_have_is_empty() {
        assert_eq!(
            fitted("Größe, Ελλάδα, Москва").unwrap(),
            "Größe, Ελλάδα, Москва…"
        );
        assert_eq!(fitted("活版印刷"), None);
        assert_eq!(written("活版印刷"), written(""));
    }

    #[test]
    fn each_line_stays_long_enough_to_read_it() {
        let start = Instant::now();
        let mut lines = Lines::default();
        for line in ["Fonts", "Settings", "Pages"] {
            lines.add(line.to_owned());
        }

        assert!(lines.turn(start));
        assert_eq!(lines.text(), "Fonts");
        assert_eq!(lines.next_turn(), Some(start + LINE_TIME));
        assert!(!lines.turn(start + LINE_TIME / 2));
        assert_eq!(lines.text(), "Fonts");
        assert!(lines.turn(start + LINE_TIME));
        assert!(lines.turn(start + LINE_TIME * 2));
        assert_eq!(lines.text(), "Pages");
        assert_eq!(lines.next_turn(), None);
        assert!(!lines.turn(start + LINE_TIME * 9));
        assert_eq!(lines.text(), "Pages");
    }

    #[test]
    fn a_line_after_a_long_wait_shows_at_once() {
        let start = Instant::now();
        let mut lines = Lines::default();
        lines.add("Settings".to_owned());
        assert!(lines.turn(start));

        lines.add("Pages".to_owned());

        assert!(lines.turn(start + LINE_TIME * 5));
        assert_eq!(lines.text(), "Pages");
    }

    const LONG: Duration = Duration::from_hours(1);

    #[tokio::test]
    async fn the_picture_stays_for_its_time_after_a_person_sees_it() {
        let time = Duration::from_millis(20);
        let (sender, seen) = oneshot::channel();
        sender.send(()).unwrap();
        let start = Instant::now();

        hold(seen, LONG, time).await;

        assert!(start.elapsed() >= time);
    }

    #[tokio::test]
    async fn the_app_does_not_wait_for_a_picture_that_does_not_show() {
        let (sender, seen) = oneshot::channel();
        drop(sender);
        hold(seen, LONG, LONG).await;

        let (_sender, seen) = oneshot::channel();
        hold(seen, Duration::ZERO, LONG).await;
    }

    #[test]
    fn the_window_is_in_the_center_of_the_screen() {
        let corner = center(
            PhysicalPosition::new(1920, -100),
            PhysicalSize::new(2560, 1440),
            PhysicalSize::new(1600, 1000),
        );

        assert_eq!(corner, PhysicalPosition::new(1920 + 480, -100 + 220));
    }

    #[test]
    fn a_window_larger_than_the_screen_starts_at_its_corner() {
        let corner = center(
            PhysicalPosition::new(0, 0),
            PhysicalSize::new(640, 480),
            PhysicalSize::new(800, 500),
        );

        assert_eq!(corner, PhysicalPosition::new(0, 0));
    }
}
