use std::time::Duration;

use iced::alignment::Vertical;
use iced::widget::{button, column, container, mouse_area, row, space, stack, tooltip};
use iced::{Element, Fill, Length, Size, Task, Theme, mouse, padding, window};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::wheel::wheel;
use presswork_ui::widget::text;
use presswork_ui::{font_size, line_height, size, space as gap, style};

#[cfg(target_os = "macos")]
use winit::platform::macos::set_titlebar_height;

use crate::app::Message;
use crate::i18n::{FluentArgs, Localizer};

pub(crate) const MINIMUM_SIZE: Size = Size::new(720.0, 480.0);
pub(crate) const TOP_BAR: &str = "top-bar";
pub(crate) const STATUS_BAR: &str = "status-bar";
/// The room for the window buttons of macOS. They have the same size at each interface scale.
const TRAFFIC_LIGHTS: f32 = 84.0;
const OUTLINE: bool = cfg!(target_os = "linux");
pub(crate) const TIP_DELAY: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Controls {
    Native,
    Custom,
}

impl Controls {
    pub(crate) const CURRENT: Self = if cfg!(target_os = "macos") {
        Self::Native
    } else {
        Self::Custom
    };

    pub(crate) fn inset(self, scale: f32) -> f32 {
        match self {
            Self::Native => TRAFFIC_LIGHTS / scale,
            Self::Custom => gap::S,
        }
    }

    /// macOS shows the commands in the menu bar at the top of the screen.
    pub(crate) fn has_menu(self) -> bool {
        self == Self::Custom
    }
}

impl Default for Controls {
    fn default() -> Self {
        Self::CURRENT
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Drag,
    Resize(Edge),
    Minimize,
    ToggleMaximize,
    SystemMenu,
    Close,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edge {
    North,
    South,
    East,
    West,
    NorthEast,
    NorthWest,
    SouthEast,
    SouthWest,
}

impl Edge {
    fn direction(self) -> window::Direction {
        match self {
            Self::North => window::Direction::North,
            Self::South => window::Direction::South,
            Self::East => window::Direction::East,
            Self::West => window::Direction::West,
            Self::NorthEast => window::Direction::NorthEast,
            Self::NorthWest => window::Direction::NorthWest,
            Self::SouthEast => window::Direction::SouthEast,
            Self::SouthWest => window::Direction::SouthWest,
        }
    }

    fn interaction(self) -> mouse::Interaction {
        match self {
            Self::North | Self::South => mouse::Interaction::ResizingVertically,
            Self::East | Self::West => mouse::Interaction::ResizingHorizontally,
            Self::NorthWest | Self::SouthEast => mouse::Interaction::ResizingDiagonallyDown,
            Self::NorthEast | Self::SouthWest => mouse::Interaction::ResizingDiagonallyUp,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Frame {
    pub(crate) id: window::Id,
    pub(crate) controls: Controls,
    pub(crate) scale: f32,
    pub(crate) maximized: bool,
}

pub(crate) fn settings(size: Size, controls: Controls) -> window::Settings {
    window::Settings {
        size,
        min_size: Some(MINIMUM_SIZE),
        decorations: controls == Controls::Native,
        exit_on_close_request: false,
        icon: crate::icons::window_icon(),
        platform_specific: platform(),
        ..window::Settings::default()
    }
}

#[cfg(target_os = "macos")]
fn platform() -> window::settings::PlatformSpecific {
    window::settings::PlatformSpecific {
        title_hidden: true,
        titlebar_transparent: true,
        fullsize_content_view: true,
    }
}

#[cfg(target_os = "windows")]
fn platform() -> window::settings::PlatformSpecific {
    window::settings::PlatformSpecific {
        undecorated_shadow: true,
        corner_preference: window::settings::platform::CornerPreference::Round,
        ..window::settings::PlatformSpecific::default()
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn platform() -> window::settings::PlatformSpecific {
    window::settings::PlatformSpecific {
        application_id: crate::APPLICATION_ID.to_owned(),
        ..window::settings::PlatformSpecific::default()
    }
}

pub(crate) fn open(settings: window::Settings, scale: f32) -> (window::Id, Task<Message>) {
    let (id, opened) = window::open(settings);
    (id, opened.then(move |id| center_buttons(id, scale)))
}

/// Puts the window buttons of macOS at the center of the top bar.
#[cfg(target_os = "macos")]
pub(crate) fn center_buttons(id: window::Id, scale: f32) -> Task<Message> {
    let height = f64::from(size::TOP_BAR * scale);
    window::run(id, move |window| {
        let is_done = window
            .window_handle()
            .is_ok_and(|handle| set_titlebar_height(handle, height));
        if !is_done {
            tracing::warn!("The window buttons are not at the center of the top bar");
        }
    })
    .discard()
}

/// The top bar contains its own window buttons on the other systems.
#[cfg(not(target_os = "macos"))]
pub(crate) fn center_buttons(_id: window::Id, _scale: f32) -> Task<Message> {
    Task::none()
}

pub(crate) fn perform(id: window::Id, action: Action) -> Task<Message> {
    match action {
        Action::Drag => window::drag(id),
        Action::Resize(edge) => window::drag_resize(id, edge.direction()),
        Action::Minimize => window::minimize(id, true),
        Action::ToggleMaximize => window::toggle_maximize(id),
        Action::SystemMenu => window::show_system_menu(id),
        Action::Close => window::close(id),
    }
}

pub(crate) fn bar<'a>(
    frame: Frame,
    localizer: &Localizer,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let content = container(content)
        .width(Fill)
        .height(Fill)
        .align_y(Vertical::Center);
    let inset = padding::left(frame.controls.inset(frame.scale));
    let bar = match frame.controls {
        Controls::Custom => row![content, window_buttons(frame, localizer)].padding(inset),
        Controls::Native => row![content].padding(inset.right(gap::S)),
    };
    let id = frame.id;
    let area = mouse_area(
        container(bar.height(size::TOP_BAR))
            .id(TOP_BAR)
            .width(Fill)
            .style(style::chrome),
    )
    .on_press(Message::Window(id, Action::Drag))
    .on_double_click(Message::Window(id, Action::ToggleMaximize));
    match frame.controls {
        Controls::Custom => area
            .on_right_press(Message::Window(id, Action::SystemMenu))
            .into(),
        Controls::Native => area.into(),
    }
}

pub(crate) fn shortcut(localizer: &Localizer, key: char) -> String {
    key_text(localizer, key, "shortcut-mac", "shortcut")
}

pub(crate) fn shift_shortcut(localizer: &Localizer, key: char) -> String {
    key_text(localizer, key, "shortcut-shift-mac", "shortcut-shift")
}

fn key_text(localizer: &Localizer, key: char, mac: &str, other: &str) -> String {
    let mut args = FluentArgs::new();
    args.set("key", key.to_string());
    let id = if cfg!(target_os = "macos") {
        mac
    } else {
        other
    };
    localizer.format(id, &args)
}

pub(crate) fn tip<'a, M: 'a>(
    content: impl Into<Element<'a, M>>,
    words: String,
    position: tooltip::Position,
) -> Element<'a, M> {
    let card = container(
        text(words)
            .size(font_size::CAPTION)
            .line_height(line_height::CAPTION),
    )
    .padding([gap::XXS, gap::S])
    .style(style::popup);
    tooltip(content, card, position)
        .gap(gap::XS)
        .delay(TIP_DELAY)
        .into()
}

pub(crate) fn window<'a>(
    frame: Frame,
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    wheel(framed(frame, OUTLINE, content.into()))
}

/// A maximized window has the same widgets around its content, but they do not show.
/// With other widgets, iced would forget the state of the full window, for example the
/// rows of a long text, the scroll positions, and the focus.
fn framed<'a>(frame: Frame, outline: bool, content: Element<'a, Message>) -> Element<'a, Message> {
    if frame.controls == Controls::Native {
        return content;
    }
    let content: Element<'a, Message> = if outline && frame.maximized {
        container(content).into()
    } else if outline {
        container(content).padding(1).style(style::outline).into()
    } else {
        content
    };
    let edges = (!frame.maximized).then(|| edges(frame.id));
    stack![content].push(edges).into()
}

fn window_buttons<'a>(frame: Frame, localizer: &Localizer) -> Element<'a, Message> {
    let (symbol, words) = if frame.maximized {
        (Icon::Copy, "window-restore")
    } else {
        (Icon::Square, "window-maximize")
    };
    row![
        window_button(
            frame.id,
            "window-minimize",
            Icon::Minus,
            localizer.text("window-minimize"),
            Action::Minimize
        ),
        window_button(
            frame.id,
            "window-maximize",
            symbol,
            localizer.text(words),
            Action::ToggleMaximize
        ),
        window_button(
            frame.id,
            "window-close",
            Icon::X,
            localizer.text("window-close"),
            Action::Close
        ),
    ]
    .into()
}

fn window_button<'a>(
    id: window::Id,
    name: &'static str,
    symbol: Icon,
    words: String,
    action: Action,
) -> Element<'a, Message> {
    let look: fn(&Theme, button::Status) -> button::Style = if action == Action::Close {
        style::close_button
    } else {
        style::window_button
    };
    let control = button(container(icon(symbol).size(size::ICON_SMALL)).center(Fill))
        .width(size::WINDOW_BUTTON)
        .height(size::TOP_BAR)
        .padding(0)
        .style(look)
        .on_press(Message::Window(id, action));
    container(tip(control, words, tooltip::Position::Bottom))
        .id(name)
        .into()
}

fn edges<'a>(id: window::Id) -> Element<'a, Message> {
    let edge = |edge: Edge, width: Length, height: Length| -> Element<'a, Message> {
        mouse_area(space().width(width).height(height))
            .interaction(edge.interaction())
            .on_press(Message::Window(id, Action::Resize(edge)))
            .into()
    };
    let thickness = Length::Fixed(size::RESIZE_EDGE);
    column![
        row![
            edge(Edge::NorthWest, thickness, thickness),
            edge(Edge::North, Length::Fill, thickness),
            edge(Edge::NorthEast, thickness, thickness),
        ],
        row![
            edge(Edge::West, thickness, Length::Fill),
            space::horizontal(),
            edge(Edge::East, thickness, Length::Fill),
        ]
        .height(Length::Fill),
        row![
            edge(Edge::SouthWest, thickness, thickness),
            edge(Edge::South, Length::Fill, thickness),
            edge(Edge::SouthEast, thickness, thickness),
        ],
    ]
    .into()
}

/// `true` if the smallest window shows the words in their full height.
#[cfg(test)]
pub(crate) fn fits_smallest_window<Message>(view: Element<'_, Message>, words: &str) -> bool {
    let settings = iced::Settings::default();
    let mut ui = iced_test::Simulator::with_size(settings, MINIMUM_SIZE, view);
    let shown = ui.find(words).unwrap().visible_bounds();
    shown.is_some_and(|shown| shown.height >= 16.0 && shown.y + shown.height <= MINIMUM_SIZE.height)
}

#[cfg(test)]
mod tests {
    use iced::advanced::widget::operation::Outcome;
    use iced::advanced::widget::operation::focusable::{find_focused, focus};
    use iced::advanced::widget::{Id, Operation};
    use iced::futures::executor::block_on;
    use iced::widget::{container, space};
    use iced::{Element, Fill, Pixels, Point, Settings, Size, mouse, window};
    use iced_test::core::renderer::Headless;
    use iced_test::core::widget::operation::black_box;
    use iced_test::runtime::user_interface::{Cache, UserInterface};
    use iced_test::simulator::{self, simulator};
    use iced_test::{Simulator, selector};
    use presswork_ui::icon::Icon;
    use presswork_ui::widget::{text, text_input};

    use super::*;
    use crate::app::Message;
    use crate::i18n::Localizer;

    const AREA: (f32, f32) = (800.0, 300.0);

    fn frame(controls: Controls, maximized: bool) -> Frame {
        Frame {
            id: window::Id::unique(),
            controls,
            scale: 1.0,
            maximized,
        }
    }

    fn bar_with_content(frame: Frame) -> Element<'static, Message> {
        bar(
            frame,
            &Localizer::english(),
            container(text("Content")).id("content"),
        )
    }

    fn filled() -> Element<'static, Message> {
        container(space().width(Fill).height(Fill))
            .id("content")
            .into()
    }

    fn press(element: Element<'_, Message>, point: Point, button: mouse::Button) -> Vec<Message> {
        let mut ui = Simulator::with_size(Settings::default(), AREA, element);
        ui.point_at(point);
        let _ = ui.simulate([
            iced::Event::Mouse(mouse::Event::ButtonPressed(button)),
            iced::Event::Mouse(mouse::Event::ButtonReleased(button)),
        ]);
        ui.into_messages().collect()
    }

    fn sends(messages: &[Message], id: window::Id, action: Action) -> bool {
        messages
            .iter()
            .any(|message| matches!(message, Message::Window(target, sent) if *target == id && *sent == action))
    }

    #[test]
    fn window_buttons_send_their_actions() {
        for (button, action) in [
            ("window-minimize", Action::Minimize),
            ("window-maximize", Action::ToggleMaximize),
            ("window-close", Action::Close),
        ] {
            let frame = frame(Controls::Custom, false);
            let mut ui = simulator(bar_with_content(frame));

            ui.click(selector::id(button)).unwrap();

            let messages: Vec<Message> = ui.into_messages().collect();
            assert_eq!(messages.len(), 1, "{button}: {messages:?}");
            assert!(sends(&messages, frame.id, action), "{button}: {messages:?}");
        }
    }

    #[test]
    fn the_window_buttons_fill_the_height_of_the_bar() {
        let mut ui = simulator(bar_with_content(frame(Controls::Custom, false)));

        let close = ui.find(selector::id("window-close")).unwrap().bounds();

        assert!((close.height - size::TOP_BAR).abs() < 0.5, "{close:?}");
    }

    #[test]
    fn native_controls_leave_space_for_the_traffic_lights() {
        let mut ui = simulator(bar_with_content(frame(Controls::Native, false)));

        assert!(ui.find(selector::id("window-close")).is_err());
        let content = ui.find(selector::id("content")).unwrap().bounds();
        assert!(content.x >= 72.0, "{content:?}");
    }

    #[test]
    fn the_space_for_the_traffic_lights_does_not_change_with_the_scale() {
        for scale in [0.75, 1.0, 2.0] {
            let bar = Frame {
                scale,
                ..frame(Controls::Native, false)
            };
            let mut ui = simulator(bar_with_content(bar));

            let content = ui.find(selector::id("content")).unwrap().bounds();

            assert!(
                (content.x * scale - TRAFFIC_LIGHTS).abs() < 0.5,
                "{scale}: {content:?}"
            );
        }
    }

    #[test]
    fn the_content_is_at_the_center_of_the_bar_on_each_system() {
        for controls in [Controls::Custom, Controls::Native] {
            let mut ui = simulator(bar_with_content(frame(controls, false)));

            let content = ui.find(selector::id("content")).unwrap().bounds();

            let middle = size::TOP_BAR / 2.0;
            assert!(
                (content.center_y() - middle).abs() < 0.5,
                "{controls:?}: {content:?}"
            );
        }
    }

    #[test]
    fn a_press_on_an_empty_area_drags_the_window() {
        let frame = frame(Controls::Custom, false);

        let messages = press(
            bar_with_content(frame),
            Point::new(400.0, 16.0),
            mouse::Button::Left,
        );

        assert!(sends(&messages, frame.id, Action::Drag), "{messages:?}");
    }

    #[test]
    fn a_double_click_on_an_empty_area_maximizes_the_window() {
        let frame = frame(Controls::Custom, false);
        let mut ui = Simulator::with_size(Settings::default(), AREA, bar_with_content(frame));

        ui.point_at(Point::new(400.0, 16.0));
        let _ = ui.simulate(simulator::click());
        let _ = ui.simulate(simulator::click());

        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            sends(&messages, frame.id, Action::ToggleMaximize),
            "{messages:?}"
        );
    }

    #[test]
    fn a_right_click_on_an_empty_area_opens_the_window_menu() {
        let custom = frame(Controls::Custom, false);
        let native = frame(Controls::Native, false);
        let at = Point::new(400.0, 16.0);

        let messages = press(bar_with_content(custom), at, mouse::Button::Right);
        assert!(
            sends(&messages, custom.id, Action::SystemMenu),
            "{messages:?}"
        );

        let messages = press(bar_with_content(native), at, mouse::Button::Right);
        assert!(
            !sends(&messages, native.id, Action::SystemMenu),
            "{messages:?}"
        );
    }

    #[test]
    fn a_maximized_window_shows_the_restore_symbol() {
        let square = Icon::Square.unicode().to_string();
        let restore = Icon::Copy.unicode().to_string();

        let mut ui = simulator(bar_with_content(frame(Controls::Custom, true)));
        assert!(ui.find(restore.clone()).is_ok());
        assert!(ui.find(square.clone()).is_err());

        let mut ui = simulator(bar_with_content(frame(Controls::Custom, false)));
        assert!(ui.find(square).is_ok());
        assert!(ui.find(restore).is_err());
    }

    #[test]
    fn edges_and_corners_resize_the_window() {
        let frame = frame(Controls::Custom, false);
        for (point, edge) in [
            (Point::new(400.0, 2.0), Edge::North),
            (Point::new(400.0, 298.0), Edge::South),
            (Point::new(2.0, 150.0), Edge::West),
            (Point::new(798.0, 150.0), Edge::East),
            (Point::new(2.0, 2.0), Edge::NorthWest),
            (Point::new(798.0, 2.0), Edge::NorthEast),
            (Point::new(2.0, 298.0), Edge::SouthWest),
            (Point::new(798.0, 298.0), Edge::SouthEast),
        ] {
            let messages = press(framed(frame, false, filled()), point, mouse::Button::Left);

            assert_eq!(messages.len(), 1, "{edge:?}: {messages:?}");
            assert!(
                sends(&messages, frame.id, Action::Resize(edge)),
                "{edge:?}: {messages:?}"
            );
        }

        let messages = press(
            framed(frame, false, filled()),
            Point::new(400.0, 150.0),
            mouse::Button::Left,
        );
        assert!(messages.is_empty(), "{messages:?}");
    }

    #[test]
    fn maximized_and_native_windows_have_no_resize_edges() {
        for frame in [
            frame(Controls::Custom, true),
            frame(Controls::Native, false),
        ] {
            let messages = press(
                framed(frame, true, filled()),
                Point::new(400.0, 2.0),
                mouse::Button::Left,
            );

            assert!(messages.is_empty(), "{frame:?}: {messages:?}");
        }
    }

    #[test]
    fn the_outline_takes_one_pixel_at_each_side() {
        let frame = frame(Controls::Custom, false);
        let content = |outline| {
            let mut ui =
                Simulator::with_size(Settings::default(), AREA, framed(frame, outline, filled()));
            ui.find(selector::id("content")).unwrap().bounds()
        };

        let outlined = content(true);
        assert_eq!((outlined.x, outlined.y), (1.0, 1.0));
        assert_eq!(
            (outlined.width, outlined.height),
            (AREA.0 - 2.0, AREA.1 - 2.0)
        );
        let plain = content(false);
        assert_eq!((plain.x, plain.y), (0.0, 0.0));
    }

    #[test]
    fn a_change_to_maximized_and_back_keeps_the_state_of_the_content() {
        let view = |maximized| {
            let field = text_input("", "").id("field").on_input(|_| Message::Save);
            framed(frame(Controls::Custom, maximized), true, field.into())
        };
        let mut renderer = block_on(<iced::Renderer as Headless>::new(
            iced::Font::DEFAULT,
            Pixels(14.0),
            Some("tiny-skia"),
        ))
        .unwrap();
        let mut ui =
            UserInterface::build(view(false), AREA.into(), Cache::default(), &mut renderer);
        ui.operate(&renderer, &mut focus::<()>(Id::new("field")));

        for maximized in [true, false] {
            ui = UserInterface::build(view(maximized), AREA.into(), ui.into_cache(), &mut renderer);

            let mut found = find_focused();
            ui.operate(&renderer, &mut black_box(&mut found));
            assert!(
                matches!(Operation::finish(&found), Outcome::Some(id) if id == Id::new("field"))
            );
        }
    }

    #[test]
    fn a_maximized_window_has_no_outline() {
        let mut ui = Simulator::with_size(
            Settings::default(),
            AREA,
            framed(frame(Controls::Custom, true), true, filled()),
        );

        let content = ui.find(selector::id("content")).unwrap().bounds();

        assert_eq!((content.x, content.y), (0.0, 0.0));
    }

    #[test]
    fn settings_hide_the_system_frame_only_for_custom_controls() {
        let size = Size::new(900.0, 700.0);
        let custom = settings(size, Controls::Custom);
        let native = settings(size, Controls::Native);

        assert!(!custom.decorations);
        assert!(native.decorations);
        assert_eq!(custom.size, size);
        assert_eq!(custom.min_size, Some(MINIMUM_SIZE));
        assert!(!custom.exit_on_close_request);
        assert!(!native.exit_on_close_request);
    }

    #[test]
    fn windows_show_the_icon_of_the_application() {
        let settings = settings(Size::new(900.0, 700.0), Controls::Custom);

        let (pixels, size) = settings.icon.unwrap().into_raw();
        assert_eq!(size, Size::new(64, 64));
        assert_eq!(pixels.len(), 64 * 64 * 4);
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    #[test]
    fn linux_windows_have_the_application_id() {
        let settings = settings(Size::new(900.0, 700.0), Controls::Custom);

        assert_eq!(
            settings.platform_specific.application_id,
            crate::APPLICATION_ID
        );
    }

    #[test]
    fn shortcuts_use_the_modifier_of_the_system() {
        let expected = if cfg!(target_os = "macos") {
            "Cmd+O"
        } else {
            "Ctrl+O"
        };

        assert_eq!(shortcut(&Localizer::english(), 'O'), expected);
    }

    #[test]
    fn shift_shortcuts_use_the_modifier_of_the_system() {
        let expected = if cfg!(target_os = "macos") {
            "Shift+Cmd+E"
        } else {
            "Ctrl+Shift+E"
        };

        assert_eq!(shift_shortcut(&Localizer::english(), 'E'), expected);
    }

    #[test]
    fn only_macos_keeps_the_system_buttons() {
        assert_eq!(
            Controls::CURRENT == Controls::Native,
            cfg!(target_os = "macos")
        );
    }
}
