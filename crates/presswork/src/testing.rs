use presswork_ui::context_menu;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Once};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

use iced::futures::{Stream, StreamExt};
use iced::keyboard::{self, key};
use iced::{Rectangle, Task};
use iced_test::core::renderer::Headless;
use iced_test::core::widget::operation::{Outcome, black_box};
use iced_test::core::widget::{Id, Operation};
use iced_test::core::{Pixels, clipboard, mouse};
use iced_test::runtime::user_interface::{Cache, State, UserInterface};
use iced_test::selector::{Candidate, Selector, id};
use iced_test::simulator;
use presswork_ui::skeleton;

use crate::app::{self, App};

/// A line of smaller text is not as high as the title of a page.
const TITLE: f32 = 22.0;

pub(crate) fn key_press(named: key::Named) -> iced::Event {
    let pressed = keyboard::Key::Named(named);
    iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: pressed.clone(),
        modified_key: pressed,
        physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    })
}

/// Returns `true` if a skeleton is in the place of data that loads.
pub(crate) fn waits<'a, Message: 'a>(element: impl Into<iced::Element<'a, Message>>) -> bool {
    simulator(element).find(id(skeleton::ID)).is_ok()
}

#[derive(Debug, Clone)]
pub(crate) struct Route {
    request: String,
    status: u16,
    body: Vec<u8>,
}

impl Route {
    pub(crate) fn new(request: &str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            request: request.to_owned(),
            status: 200,
            body: body.into(),
        }
    }

    pub(crate) fn json(request: &str, value: &serde_json::Value) -> Self {
        Self::new(request, value.to_string())
    }

    pub(crate) fn status(mut self, status: u16) -> Self {
        self.status = status;
        self
    }
}

pub(crate) fn serve(routes: Vec<Route>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { break };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request = String::new();
            reader.read_line(&mut request).unwrap();
            let mut length = 0;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap() == 0 || line == "\r\n" {
                    break;
                }
                if let Some((name, value)) = line.split_once(':')
                    && name.eq_ignore_ascii_case("content-length")
                {
                    length = value.trim().parse().unwrap_or(0);
                }
            }
            let mut body = vec![0; length];
            let _ = reader.read_exact(&mut body);
            let mut parts = request.split_whitespace();
            let method = parts.next().unwrap_or("GET");
            let target = parts.next().unwrap_or("/");
            let path = target.split('?').next().unwrap_or(target);
            let route = routes
                .iter()
                .find(|route| route.request == format!("{method} {target}"))
                .or_else(|| {
                    routes
                        .iter()
                        .find(|route| route.request == format!("{method} {path}"))
                })
                .cloned()
                .unwrap_or_else(|| Route::new(target, "missing").status(404));
            let head = format!(
                "HTTP/1.1 {} Test\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                route.status,
                route.body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&route.body);
        }
    });
    base
}

pub(crate) fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

pub(crate) fn collect<T>(stream: impl Stream<Item = T>) -> Vec<T> {
    runtime().block_on(stream.collect())
}

pub(crate) fn run_task<T: Send + 'static>(task: Task<T>) -> Vec<T> {
    let mut outputs = Vec::new();
    run_actions(task, |action| {
        if let iced_runtime::Action::Output(output) = action {
            outputs.push(output);
        }
    });
    outputs
}

/// A task can wait until its last action is gone, so `act` gets each action
/// immediately.
pub(crate) fn run_actions<T: Send + 'static>(
    task: Task<T>,
    mut act: impl FnMut(iced_runtime::Action<T>),
) {
    let Some(stream) = iced_runtime::task::into_stream(task) else {
        return;
    };
    runtime().block_on(stream.for_each(|action| {
        act(action);
        std::future::ready(())
    }));
}

type Ui<'a> = UserInterface<'a, app::Message, iced::Theme, iced::Renderer>;

pub(crate) struct Hands {
    pub(crate) app: App,
    cache: Cache,
    renderer: iced::Renderer,
    size: iced::Size,
    cursor: mouse::Cursor,
    /// The time of the work that a person waits for. It does not count the first layout of a
    /// step, because the window has that layout already.
    time: Duration,
}

pub(crate) fn load_fonts() {
    static FONTS: Once = Once::new();
    FONTS.call_once(|| {
        let mut system = iced::advanced::graphics::text::font_system()
            .write()
            .unwrap();
        for font in crate::fonts() {
            system.load_font(font);
        }
    });
}

fn renderer() -> iced::Renderer {
    load_fonts();
    iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
        presswork_ui::font::UI,
        Pixels(presswork_ui::font_size::BODY),
        Some("tiny-skia"),
    ))
    .unwrap()
}

/// The shape of the pointer at a place of an element.
pub(crate) fn pointer_over<Message>(
    element: iced::Element<'_, Message>,
    place: iced::Point,
) -> mouse::Interaction {
    let mut renderer = renderer();
    let size = iced::Size::new(1280.0, 800.0);
    let mut ui = UserInterface::build(element, size, Cache::default(), &mut renderer);
    let cursor = mouse::Cursor::Available(place);
    let moved = iced::Event::Mouse(mouse::Event::CursorMoved { position: place });
    let clipboard = &mut clipboard::Null;
    let (state, _) = ui.update(&[moved], cursor, &mut renderer, clipboard, &mut Vec::new());
    match state {
        State::Updated {
            mouse_interaction, ..
        } => mouse_interaction,
        State::Outdated => mouse::Interaction::None,
    }
}

impl Hands {
    pub(crate) fn on(app: App) -> Self {
        let renderer = renderer();
        Self {
            app,
            cache: Cache::default(),
            renderer,
            size: iced::Size::new(1280.0, 800.0),
            cursor: mouse::Cursor::Unavailable,
            time: Duration::ZERO,
        }
    }

    pub(crate) fn tell(&mut self, message: app::Message) {
        let runtime = runtime();
        let _inside = runtime.enter();
        let start = Instant::now();
        let task = self.app.update(message);
        self.time += start.elapsed();
        self.run(task);
    }

    /// Returns the time since the last call.
    pub(crate) fn take_time(&mut self) -> Duration {
        std::mem::take(&mut self.time)
    }

    /// Gives the events to the window and draws it one time.
    pub(crate) fn frame(&mut self, events: Vec<iced::Event>) {
        self.events(events);
        self.draw();
    }

    pub(crate) fn does(&mut self, message: app::Message) {
        self.tell(message);
        self.draw();
    }

    pub(crate) fn moves_to(&mut self, place: iced::Point) {
        self.cursor = mouse::Cursor::Available(place);
        self.frame(vec![iced::Event::Mouse(mouse::Event::CursorMoved {
            position: place,
        })]);
    }

    pub(crate) fn resizes_to(&mut self, size: iced::Size) {
        self.size = size;
        self.does(app::Message::WindowResized(self.app.main_window(), size));
    }

    /// Makes the layout and the list of the things to draw, as the window does for each frame.
    fn draw(&mut self) {
        let mut messages = Vec::new();
        let cache = std::mem::take(&mut self.cache);
        let start = Instant::now();
        let mut ui = UserInterface::build(self.app.view(), self.size, cache, &mut self.renderer);
        let event = iced::Event::Window(iced::window::Event::RedrawRequested(start));
        let _ = ui.update(
            &[event],
            self.cursor,
            &mut self.renderer,
            &mut clipboard::Null,
            &mut messages,
        );
        let style = iced::advanced::renderer::Style {
            text_color: iced::Color::BLACK,
        };
        ui.draw(&mut self.renderer, &self.app.theme(), &style, self.cursor);
        self.cache = ui.into_cache();
        self.time += start.elapsed();
        for message in messages {
            self.tell(message);
        }
    }

    pub(crate) fn pointer(&mut self) -> mouse::Interaction {
        let cursor = self.cursor;
        let (state, _) = self.with_ui(|ui, renderer, messages| {
            ui.update(&[], cursor, renderer, &mut clipboard::Null, messages)
                .0
        });
        match state {
            State::Updated {
                mouse_interaction, ..
            } => mouse_interaction,
            State::Outdated => mouse::Interaction::None,
        }
    }

    fn run(&mut self, task: Task<app::Message>) {
        for action in ready_actions(task) {
            if let iced_runtime::Action::Widget(operation) = action {
                self.operate(operation);
            }
        }
    }

    pub(crate) fn types(&mut self, text: &str) {
        self.events(simulator::typewrite(text).collect());
    }

    pub(crate) fn press(&mut self, named: key::Named, modifiers: keyboard::Modifiers) {
        let mut event = key_press(named);
        if let iced::Event::Keyboard(keyboard::Event::KeyPressed {
            modifiers: held, ..
        }) = &mut event
        {
            *held = modifiers;
        }
        self.events(vec![event]);
    }

    /// The scroll areas report to the app their position when the window draws.
    pub(crate) fn redraw(&mut self) {
        let now = std::time::Instant::now();
        self.events(vec![iced::Event::Window(
            iced::window::Event::RedrawRequested(now),
        )]);
        self.tell(app::Message::LayoutShown(self.app.main_window()));
    }

    pub(crate) fn press_letter(&mut self, letter: &str, modifiers: keyboard::Modifiers) {
        let key = keyboard::Key::Character(letter.into());
        self.events(vec![iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        })]);
    }

    pub(crate) fn visible_part(&mut self, id: &'static str) -> f32 {
        let id = Id::new(id);
        let mut found = Selector::find(move |candidate: Candidate<'_>| {
            (candidate.id() == Some(&id)).then(|| {
                let visible = candidate.visible_bounds().map_or(0.0, |part| part.area());
                visible / candidate.bounds().area()
            })
        });
        self.with_ui(|ui, renderer, _| ui.operate(renderer, &mut black_box(&mut found)));
        match found.finish() {
            Outcome::Some(Some(part)) => part,
            _ => 0.0,
        }
    }

    pub(crate) fn shows(&mut self, words: &str) -> bool {
        let words = words.to_owned();
        let mut found = Selector::find(words.as_str());
        self.with_ui(|ui, renderer, _| ui.operate(renderer, &mut black_box(&mut found)));
        matches!(found.finish(), Outcome::Some(Some(_)))
    }

    fn events(&mut self, events: Vec<iced::Event>) {
        for event in events {
            let cursor = self.cursor;
            let (status, mut messages) = self.with_ui(|ui, renderer, messages| {
                let (_, statuses) = ui.update(
                    std::slice::from_ref(&event),
                    cursor,
                    renderer,
                    &mut clipboard::Null,
                    messages,
                );
                statuses[0]
            });
            if let (iced::event::Status::Ignored, iced::Event::Keyboard(event)) = (status, event) {
                messages.push(app::Message::Key(event));
            }
            for message in messages {
                self.tell(message);
            }
        }
    }

    /// The name of the field or control that has the focus.
    pub(crate) fn focused(&mut self) -> Option<Id> {
        let mut found = presswork_ui::focus::focused();
        self.with_ui(|ui, renderer, _| ui.operate(renderer, &mut black_box(&mut found)));
        match found.finish() {
            Outcome::Some(name) => name,
            _ => None,
        }
    }

    pub(crate) fn operate(&mut self, mut operation: Box<dyn Operation>) {
        loop {
            self.with_ui(|ui, renderer, _| ui.operate(renderer, operation.as_mut()));
            match operation.finish() {
                Outcome::Chain(next) => operation = next,
                _ => break,
            }
        }
    }

    fn with_ui<T>(
        &mut self,
        act: impl FnOnce(&mut Ui<'_>, &mut iced::Renderer, &mut Vec<app::Message>) -> T,
    ) -> (T, Vec<app::Message>) {
        let mut messages = Vec::new();
        let cache = std::mem::take(&mut self.cache);
        let mut ui = UserInterface::build(self.app.view(), self.size, cache, &mut self.renderer);
        let start = Instant::now();
        let result = act(&mut ui, &mut self.renderer, &mut messages);
        self.time += start.elapsed();
        self.cache = ui.into_cache();
        (result, messages)
    }
}

#[derive(Default)]
struct Woken(AtomicBool);

impl Wake for Woken {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::Relaxed);
    }
}

fn next_ready<S: Stream + Unpin>(stream: &mut S) -> Option<S::Item> {
    let woken = Arc::new(Woken::default());
    let waker = Waker::from(Arc::clone(&woken));
    let mut context = Context::from_waker(&waker);
    loop {
        match stream.poll_next_unpin(&mut context) {
            Poll::Ready(next) => return next,
            Poll::Pending if woken.0.swap(false, Ordering::Relaxed) => {}
            Poll::Pending => return None,
        }
    }
}

/// The actions that a task has now. The task can have more of them after the widgets did a
/// part of the work. The rest of the task does not run.
pub(crate) fn ready_actions<T: Send + 'static>(
    task: Task<T>,
) -> impl Iterator<Item = iced_runtime::Action<T>> {
    let mut actions = iced_runtime::task::into_stream(task);
    std::iter::from_fn(move || next_ready(actions.as_mut()?))
}

#[test]
fn an_action_after_tasks_that_pause_is_not_lost() {
    let pause = || {
        let mut paused = false;
        Task::future(std::future::poll_fn(move |context| {
            if std::mem::replace(&mut paused, true) {
                return Poll::Ready(1);
            }
            context.waker().wake_by_ref();
            Poll::Pending
        }))
    };
    let task = Task::batch([pause(), pause(), Task::done(2)]);
    let mut actions = iced_runtime::task::into_stream(task).unwrap();

    let mut found = Vec::new();
    while let Some(action) = next_ready(&mut actions) {
        if let iced_runtime::Action::Output(number) = action {
            found.push(number);
        }
    }

    found.sort_unstable();
    assert_eq!(found, [1, 1, 2]);
}

/// The words of a right-click menu that opens on the element with these words.
pub(crate) fn right_click<Message>(
    ui: &mut iced_test::Simulator<'_, Message>,
    words: &str,
) -> bool {
    let place = ui.find(words).unwrap().bounds().center();
    ui.point_at(place);
    let press = mouse::Event::ButtonPressed(mouse::Button::Right);
    ui.simulate([iced::Event::Mouse(press)]);
    ui.find(iced_test::selector::id(context_menu::MENU)).is_ok()
}

/// The messages after a right-click on a row and a click on a command of its menu.
pub(crate) fn from_menu<Message>(
    mut ui: iced_test::Simulator<'_, Message>,
    row: &str,
    command: &str,
) -> Vec<Message> {
    assert!(right_click(&mut ui, row), "{row} has no menu");
    // A button of the row can have the same words, but the menu comes after the row.
    let mut reached = false;
    let in_menu = move |candidate: Candidate<'_>| {
        reached |= candidate.id() == Some(&Id::new(context_menu::MENU));
        match candidate {
            Candidate::Text {
                content, bounds, ..
            } if reached && content == command => Some(bounds.center()),
            _ => None,
        }
    };
    let place = ui.find(in_menu).unwrap();
    ui.point_at(place);
    ui.simulate(simulator::click());
    ui.into_messages().collect()
}

/// The title of a page. The same words in the top bar or in a list are not as high.
pub(crate) fn title(words: &'static str) -> impl FnMut(Candidate<'_>) -> Option<Rectangle> + Send {
    move |candidate| match candidate {
        Candidate::Text {
            bounds, content, ..
        } if content == words && bounds.height > TITLE => Some(bounds),
        _ => None,
    }
}
