//! The splash screen: a picture that shows while Presswork starts.
//!
//! The graphics and the fonts of the app take most of the start, and the app cannot draw before
//! they are ready. A process can also have only one event loop. Thus a second process, which
//! needs neither, draws the picture until the app has drawn its first window.

use std::io;
use std::num::NonZeroU32;
use std::process::{ChildStdin, Command, Stdio};
use std::rc::Rc;
use std::thread;

use presswork_ui::font;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{Options, Tree};
use softbuffer::{Context, Surface};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop, EventLoopBuilder};
use winit::window::{Window, WindowAttributes, WindowId};

use crate::release_name;

/// The argument that makes this program show the splash screen, and not the app.
pub(crate) const ARGUMENT: &str = "--splash";

const BACKGROUND: &[u8] = include_bytes!("../splash/splash.png");
const WIDTH: f32 = 800.0;
const HEIGHT: f32 = 500.0;

/// Shows the splash screen until the value is dropped.
///
/// Presswork also starts without it, so an error has no effect.
pub(crate) fn start() -> Option<ChildStdin> {
    let mut child = Command::new(std::env::current_exe().ok()?)
        .arg(ARGUMENT)
        // The desktop gives these to the first window of the app.
        .env_remove("DESKTOP_STARTUP_ID")
        .env_remove("XDG_ACTIVATION_TOKEN")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let open = child.stdin.take();
    thread::spawn(move || child.wait());
    open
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
        let _ = io::copy(&mut io::stdin().lock(), &mut io::sink());
        let _ = proxy.send_event(Close);
    });
    let mut screen = Screen {
        background,
        shown: None,
    };
    let _ = event_loop.run_app(&mut screen);
}

#[derive(Debug)]
struct Close;

fn event_loop() -> Result<EventLoop<Close>, winit::error::EventLoopError> {
    let mut builder = EventLoop::with_user_event();
    stay_out_of_the_dock(&mut builder);
    builder.build()
}

#[cfg(target_os = "macos")]
fn stay_out_of_the_dock(builder: &mut EventLoopBuilder<Close>) {
    use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};

    builder
        .with_activation_policy(ActivationPolicy::Accessory)
        .with_activate_ignoring_other_apps(false);
}

#[cfg(not(target_os = "macos"))]
const fn stay_out_of_the_dock(_builder: &mut EventLoopBuilder<Close>) {}

struct Screen {
    background: Picture,
    shown: Option<Shown>,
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

    fn draw(&mut self, background: &Picture) -> Option<()> {
        let PhysicalSize { width, height } = self.window.inner_size();
        self.surface
            .resize(NonZeroU32::new(width)?, NonZeroU32::new(height)?)
            .ok()?;
        let mut buffer = self.surface.buffer_mut().ok()?;
        let picture = picture(background, width, height)?;
        for (pixel, [red, green, blue]) in buffer.iter_mut().zip(&picture.pixels) {
            *pixel = u32::from_be_bytes([0, *red, *green, *blue]);
        }
        self.window.pre_present_notify();
        buffer.present().ok()
    }
}

impl ApplicationHandler<Close> for Screen {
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
                if shown.draw(&self.background).is_none() {
                    event_loop.exit();
                }
            }
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                shown.window.request_redraw();
            }
            WindowEvent::CloseRequested => event_loop.exit(),
            _ => {}
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, _: Close) {
        event_loop.exit();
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

fn picture(background: &Picture, width: u32, height: u32) -> Option<Picture> {
    let mut picture =
        background.scaled(usize::try_from(width).ok()?, usize::try_from(height).ok()?);
    let text = text(width, height)?;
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

fn text(width: u32, height: u32) -> Option<Pixmap> {
    let mut options = Options::default();
    let fonts = options.fontdb_mut();
    fonts.load_font_data(font::INTER_REGULAR.to_vec());
    fonts.load_font_data(font::INTER_SEMIBOLD.to_vec());
    let release = release_name::short(env!("CARGO_PKG_VERSION"));
    let text = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}">
        <g font-family="Inter" fill="white">
        <text x="36" y="436" font-size="37" font-weight="600" letter-spacing="-0.9">Presswork</text>
        <text x="37" y="464" font-size="16">{release}</text>
        </g></svg>"#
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

    #[test]
    fn the_name_and_the_release_are_white_on_the_background() {
        let background = Picture::decode(BACKGROUND).unwrap();
        let shown = picture(&background, 800, 500).unwrap();
        let plain = background.scaled(800, 500);
        let changed: Vec<usize> = (0..shown.pixels.len())
            .filter(|index| shown.pixels[*index] == [255; 3] && plain.pixels[*index] != [255; 3])
            .collect();
        let rows = |from: usize, to: usize| {
            changed
                .iter()
                .filter(|index| (from..to).contains(&(*index / 800)))
                .count()
        };

        assert!(rows(400, 440) > 500, "the name shows");
        assert!(rows(450, 470) > 50, "the release shows");
        assert!(changed.iter().all(|index| index % 800 < 300));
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
