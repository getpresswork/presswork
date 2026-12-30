use std::hash::{DefaultHasher, Hash, Hasher};

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, InputMethod, Shell, mouse, overlay};
use iced::alignment::Vertical;
use iced::keyboard::key::Named;
use iced::keyboard::{self, Key};
use iced::widget::{button, column, container, row, rule, space};
use iced::{
    Border, Color, Element, Event, Fill, Length, Point, Rectangle, Renderer, Size, Theme, Vector,
    window,
};

use crate::entrance::{Ground, entrance};
use crate::icon::{Icon, icon};
use crate::theme::colors;
use crate::widget::text;
use crate::{font_size, radius, size, space as gap, style};

/// The name of the open menu for the tests.
pub const MENU: &str = "context-menu";

/// A command in a menu that opens with a right-click.
#[derive(Debug, Clone)]
pub struct Entry<Message> {
    icon: Icon,
    words: String,
    keys: Option<String>,
    message: Option<Message>,
    starts_group: bool,
}

impl<Message> Entry<Message> {
    pub fn new(icon: Icon, words: impl Into<String>, message: Message) -> Self {
        Self {
            icon,
            words: words.into(),
            keys: None,
            message: Some(message),
            starts_group: false,
        }
    }

    /// The keys that do the same.
    #[must_use]
    pub fn keys(mut self, keys: impl Into<String>) -> Self {
        self.keys = Some(keys.into());
        self
    }

    /// A command that cannot operate now stays in the menu, but it is faint.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.message = self.message.filter(|_| enabled);
        self
    }

    /// A line separates this command from the command before it.
    #[must_use]
    pub fn group(mut self) -> Self {
        self.starts_group = true;
        self
    }

    #[must_use]
    pub fn words(&self) -> &str {
        &self.words
    }

    /// A command that cannot operate now has no message.
    #[must_use]
    pub fn message(&self) -> Option<&Message> {
        self.message.as_ref()
    }

    pub fn map<B>(self, change: impl FnOnce(Message) -> B) -> Entry<B> {
        Entry {
            icon: self.icon,
            words: self.words,
            keys: self.keys,
            message: self.message.map(change),
            starts_group: self.starts_group,
        }
    }
}

type Entries<'a, Message> = Box<dyn Fn() -> Vec<Entry<Message>> + 'a>;

pub struct ContextMenu<'a, Message> {
    content: Element<'a, Message>,
    name: u64,
    entries: Entries<'a, Message>,
    marks: bool,
    ready: bool,
}

/// Opens a menu at the pointer after a right-click on `content`.
///
/// `name` identifies the thing that the commands are for. If a different thing comes to
/// this place, for example because a row above it went away, the menu closes.
/// `entries` runs only while the menu is open.
pub fn context_menu<'a, Message>(
    content: impl Into<Element<'a, Message>>,
    name: impl Hash,
    entries: impl Fn() -> Vec<Entry<Message>> + 'a,
) -> ContextMenu<'a, Message> {
    let mut hasher = DefaultHasher::new();
    name.hash(&mut hasher);
    ContextMenu {
        content: content.into(),
        name: hasher.finish(),
        entries: Box::new(entries),
        marks: true,
        ready: true,
    }
}

impl<Message> ContextMenu<'_, Message> {
    /// Without this, a border shows which thing the open menu is for.
    #[must_use]
    pub fn without_mark(mut self) -> Self {
        self.marks = false;
        self
    }

    /// The menu waits until the app knows all commands, so no command comes later and
    /// moves the others.
    #[must_use]
    pub fn ready(mut self, ready: bool) -> Self {
        self.ready = ready;
        self
    }
}

pub(crate) struct State {
    name: u64,
    /// The menu goes below or above this area. For the pointer, it is a point.
    anchor: Option<Rectangle>,
    /// The entry that the arrow keys selected.
    selected: Option<usize>,
    /// The place of the text cursor in the content, if the content has the focus.
    text_cursor: Option<Rectangle>,
}

impl State {
    pub(crate) fn new(name: u64) -> Self {
        Self {
            name,
            anchor: None,
            selected: None,
            text_cursor: None,
        }
    }

    pub(crate) fn open(&mut self, anchor: Rectangle) {
        self.anchor = Some(anchor);
        self.selected = None;
    }
}

impl State {
    pub(crate) fn follow_text_cursor(&mut self, event: &Event, method: &InputMethod) {
        if let Event::Window(window::Event::RedrawRequested(_)) = event {
            self.text_cursor = match method {
                InputMethod::Enabled { cursor, .. } => Some(*cursor),
                InputMethod::Disabled => None,
            };
        }
    }

    /// The place for the menu, if the event opens it.
    pub(crate) fn anchor_of(
        &self,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Rectangle> {
        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => cursor
                .position_over(bounds)
                .map(|pointer| Rectangle::new(pointer, Size::ZERO)),
            _ if is_menu_key(event) => self.text_cursor,
            _ => None,
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.anchor.is_some()
    }
}

/// Whether the event is the key that opens the menu for the text cursor.
#[must_use]
pub fn is_menu_key(event: &Event) -> bool {
    let Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
        return false;
    };
    match key {
        Key::Named(Named::ContextMenu) => true,
        Key::Named(Named::F10) => *modifiers == keyboard::Modifiers::SHIFT,
        _ => false,
    }
}

impl<Message> Widget<Message, Theme, Renderer> for ContextMenu<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::new(self.name))
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content), Tree::empty()]
    }

    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        if state.name != self.name {
            *state = State::new(self.name);
        }
        tree.children[0].diff(&self.content);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
        let state = tree.state.downcast_mut::<State>();
        state.follow_text_cursor(event, shell.input_method());
        if shell.is_event_captured() {
            return;
        }
        if let Some(anchor) = state.anchor_of(event, layout.bounds(), cursor) {
            state.open(anchor);
            tree.children[1] = Tree::empty();
            shell.capture_event();
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(
            &tree.children[0],
            layout,
            cursor,
            viewport,
            renderer,
        )
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content.as_widget().draw(
            &tree.children[0],
            renderer,
            theme,
            style,
            layout,
            cursor,
            viewport,
        );
        if self.marks && tree.state.downcast_ref::<State>().anchor.is_some() {
            let border = Border {
                color: colors(theme).accent,
                width: 1.0,
                radius: radius::SMALL.into(),
            };
            let quad = Quad {
                bounds: layout.bounds(),
                border,
                ..Quad::default()
            };
            renderer.fill_quad(quad, Color::TRANSPARENT);
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let state = tree.state.downcast_mut::<State>();
        let [content_tree, menu_tree] = tree.children.as_mut_slice() else {
            return None;
        };
        let opens = state.anchor.filter(|_| self.ready);
        let entries = opens.map_or_default(|_| (self.entries)());
        let Some(anchor) = opens.filter(|_| !entries.is_empty()) else {
            if self.ready {
                state.anchor = None;
            }
            return self.content.as_widget_mut().overlay(
                content_tree,
                layout,
                renderer,
                viewport,
                translation,
            );
        };
        let menu = Menu::new(entries, anchor + translation, state, menu_tree);
        Some(overlay::Element::new(Box::new(menu)))
    }
}

impl<'a, Message: 'a> From<ContextMenu<'a, Message>> for Element<'a, Message> {
    fn from(menu: ContextMenu<'a, Message>) -> Self {
        Element::new(menu)
    }
}

/// The number of the entry in each row of the menu. A line has no entry.
fn rows<Message>(entries: &[Entry<Message>]) -> Vec<Option<usize>> {
    let mut rows = Vec::new();
    for (number, entry) in entries.iter().enumerate() {
        if entry.starts_group && number > 0 {
            rows.push(None);
        }
        rows.push(Some(number));
    }
    rows
}

/// The buttons send the number of their entry.
fn card<'a, Message>(
    entries: &[Entry<Message>],
    rows: &[Option<usize>],
    selected: Option<usize>,
) -> Element<'a, usize> {
    let mut items = column![];
    for row_entry in rows {
        let Some(number) = *row_entry else {
            let line = rule::horizontal(1).style(style::hairline);
            items = items.push(container(line).padding([gap::XS, gap::XXS]));
            continue;
        };
        let entry = &entries[number];
        let enabled = entry.message.is_some();
        let keys = entry.keys.clone().map(|keys| {
            let keys = text(keys).size(font_size::SMALL);
            if enabled {
                keys.style(style::muted)
            } else {
                keys
            }
        });
        let content = row![
            icon(entry.icon).size(size::ICON_SMALL),
            text(entry.words.clone()),
            space::horizontal(),
        ]
        .push(keys)
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let is_selected = selected == Some(number);
        items = items.push(
            button(content)
                .width(Fill)
                .padding([gap::XS + gap::XXS, gap::S])
                // The menu is new for each event, so a button does not know its own state.
                .style(move |theme, _| {
                    let status = if is_selected {
                        button::Status::Hovered
                    } else if enabled {
                        button::Status::Active
                    } else {
                        button::Status::Disabled
                    };
                    style::menu_item(theme, status)
                })
                .on_press_maybe(enabled.then_some(number)),
        );
    }
    let card = container(items)
        .id(MENU)
        .padding(gap::XS)
        .width(size::MENU)
        .style(style::popup);
    entrance(card, Ground::Dialog).into()
}

pub(crate) struct Menu<'b, Message> {
    card: Element<'b, usize>,
    rows: Vec<Option<usize>>,
    messages: Vec<Option<Message>>,
    anchor: Rectangle,
    state: &'b mut State,
    tree: &'b mut Tree,
}

impl<'b, Message> Menu<'b, Message> {
    /// The menu at the place that opened it.
    pub(crate) fn of(
        entries: Vec<Entry<Message>>,
        translation: Vector,
        state: &'b mut State,
        tree: &'b mut Tree,
    ) -> Option<Self> {
        let anchor = state.anchor?;
        Some(Self::new(entries, anchor + translation, state, tree))
    }

    fn new(
        entries: Vec<Entry<Message>>,
        anchor: Rectangle,
        state: &'b mut State,
        tree: &'b mut Tree,
    ) -> Self {
        let rows = rows(&entries);
        let card = card(&entries, &rows, state.selected);
        tree.diff(&card);
        Self {
            card,
            rows,
            messages: entries.into_iter().map(|entry| entry.message).collect(),
            anchor,
            state,
            tree,
        }
    }
}

impl<Message> Menu<'_, Message> {
    fn close(&mut self, shell: &mut Shell<'_, Message>) {
        self.state.anchor = None;
        shell.request_redraw();
    }

    fn choose(&mut self, number: usize, shell: &mut Shell<'_, Message>) {
        if let Some(message) = self.messages.get_mut(number).and_then(Option::take) {
            shell.publish(message);
            self.close(shell);
        }
    }

    /// The entry at the pointer, if it can operate.
    fn at(&self, layout: Layout<'_>, cursor: mouse::Cursor) -> Option<usize> {
        let place = cursor.position()?;
        let row = layout
            .children()
            .next()?
            .children()
            .position(|row| row.bounds().contains(place))?;
        self.rows[row].filter(|number| self.messages[*number].is_some())
    }

    /// The next entry that can operate, in the direction of the arrow key.
    fn next(&self, down: bool) -> Option<usize> {
        let count = self.messages.len();
        let first = match self.state.selected {
            Some(selected) if down => selected + 1,
            Some(selected) => selected + count - 1,
            None if down => 0,
            None => count - 1,
        };
        (0..count)
            .map(|step| (first + if down { step } else { count - step % count }) % count)
            .find(|number| self.messages[*number].is_some())
    }

    fn press(&mut self, key: &Key, shell: &mut Shell<'_, Message>) {
        match key {
            Key::Named(Named::Escape | Named::ContextMenu | Named::F10) => self.close(shell),
            Key::Named(Named::ArrowDown) => self.state.selected = self.next(true),
            Key::Named(Named::ArrowUp) => self.state.selected = self.next(false),
            Key::Named(Named::Enter | Named::Space) if let Some(number) = self.state.selected => {
                self.choose(number, shell);
            }
            _ => {}
        }
        shell.request_redraw();
    }
}

impl<Message> overlay::Overlay<Message, Theme, Renderer> for Menu<'_, Message> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let limits = layout::Limits::new(Size::ZERO, bounds);
        let card = self
            .card
            .as_widget_mut()
            .layout(self.tree, renderer, &limits);
        card.clone()
            .move_to(place(self.anchor, card.size(), bounds))
    }

    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.card
            .as_widget_mut()
            .operate(self.tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        if self.state.anchor.is_none() {
            return;
        }
        let is_over = cursor.is_over(layout.bounds());
        match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                self.press(key, shell);
                shell.capture_event();
                return;
            }
            // A click beside the menu only closes it. A right-click can open the next menu.
            Event::Mouse(mouse::Event::ButtonPressed(button)) if !is_over => {
                self.close(shell);
                if *button != mouse::Button::Right {
                    shell.capture_event();
                }
                return;
            }
            Event::Mouse(mouse::Event::WheelScrolled { .. })
            | Event::Window(window::Event::Unfocused | window::Event::Resized(_)) => {
                self.close(shell);
                return;
            }
            // The pointer and the arrow keys move the same mark.
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let selected = self.at(layout, cursor);
                if selected != self.state.selected {
                    self.state.selected = selected;
                    shell.request_redraw();
                }
            }
            _ => {}
        }
        let mut chosen = Vec::new();
        let mut own = Shell::new(&mut chosen);
        self.card.as_widget_mut().update(
            self.tree,
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            &mut own,
            &layout.bounds(),
        );
        shell.request_redraw_at(own.redraw_request());
        if own.is_event_captured() || (is_over && matches!(event, Event::Mouse(_))) {
            shell.capture_event();
        }
        if let Some(number) = chosen.pop() {
            self.choose(number, shell);
        }
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        if !cursor.is_over(layout.bounds()) {
            return mouse::Interaction::None;
        }
        self.card
            .as_widget()
            .mouse_interaction(self.tree, layout, cursor, &layout.bounds(), renderer)
            .max(mouse::Interaction::Idle)
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.card.as_widget().draw(
            self.tree,
            renderer,
            theme,
            style,
            layout,
            cursor,
            &layout.bounds(),
        );
    }
}

/// Below and right of the anchor, or on its other side if the window ends there.
fn place(anchor: Rectangle, card: Size, window: Size) -> Point {
    let before_or_after = |start: f32, end: f32, length: f32, room: f32| {
        if end + length <= room {
            end
        } else if start >= length {
            start - length
        } else {
            (room - length).max(0.0)
        }
    };
    Point::new(
        before_or_after(anchor.x, anchor.x, card.width, window.width),
        before_or_after(
            anchor.y,
            anchor.y + anchor.height,
            card.height,
            window.height,
        ),
    )
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use iced::advanced::mouse::Button;
    use iced::widget::{column, container};

    use super::*;
    use crate::testing::Page;
    use crate::widget::text_input;

    const ROW: &str = "row";
    const OTHER: &str = "other";

    fn entries(name: &str) -> Vec<Entry<String>> {
        vec![
            Entry::new(Icon::Pencil, "Rename", format!("rename {name}")).keys("F2"),
            Entry::new(Icon::Lock, "Lock", format!("lock {name}")).enabled(false),
            Entry::new(Icon::Trash2, "Delete", format!("delete {name}")).group(),
        ]
    }

    fn row_of(name: &'static str) -> Element<'static, String> {
        let row = button(text(name)).width(180).on_press(name.to_owned());
        container(context_menu(row, name, move || entries(name)))
            .id(name)
            .into()
    }

    fn view(rows: &[&'static str]) -> Element<'static, String> {
        column(rows.iter().copied().map(row_of)).into()
    }

    fn page() -> Page<String> {
        Page::new(view(&[ROW, OTHER])).resized(Size::new(600.0, 400.0))
    }

    fn right_click(page: &mut Page<String>, row: &'static str) -> Vec<String> {
        let place = page.bounds(row).center();
        page.point_at(place);
        page.send(&[Event::Mouse(mouse::Event::ButtonPressed(Button::Right))])
    }

    fn key(name: Named) -> Event {
        let key = Key::Named(name);
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::empty(),
            text: None,
            repeat: false,
        })
    }

    fn click(page: &mut Page<String>, at: Point) -> Vec<String> {
        page.point_at(at);
        let mut messages = page.press();
        messages.extend(page.release());
        messages
    }

    /// The center of the first or the last entry of the open menu.
    fn entry(page: &mut Page<String>, last: bool) -> Point {
        let menu = page.bounds(MENU);
        let from_edge = 16.0;
        let y = if last {
            menu.y + menu.height - from_edge
        } else {
            menu.y + from_edge
        };
        Point::new(menu.center_x(), y)
    }

    #[test]
    fn a_right_click_opens_the_menu_at_the_pointer() {
        let mut page = page();
        assert!(!page.has(MENU));

        assert_eq!(right_click(&mut page, ROW), Vec::<String>::new());

        let pointer = page.bounds(ROW).center();
        assert_eq!(page.bounds(MENU).position(), pointer);
    }

    #[test]
    fn a_click_on_an_entry_sends_its_message_and_closes_the_menu() {
        let mut page = page();
        right_click(&mut page, ROW);
        let delete = entry(&mut page, true);

        assert_eq!(click(&mut page, delete), ["delete row"]);

        assert!(!page.has(MENU));
    }

    #[test]
    fn a_click_beside_the_menu_only_closes_it() {
        let mut page = page();
        right_click(&mut page, OTHER);
        let row = page.bounds(ROW).center();

        assert_eq!(click(&mut page, row), Vec::<String>::new());

        assert!(!page.has(MENU));
        assert_eq!(click(&mut page, row), [ROW]);
    }

    #[test]
    fn a_right_click_on_a_different_row_opens_its_menu() {
        let mut page = page();
        right_click(&mut page, OTHER);
        right_click(&mut page, ROW);
        let rename = entry(&mut page, false);

        assert_eq!(click(&mut page, rename), ["rename row"]);
    }

    #[test]
    fn the_arrow_keys_go_past_an_entry_that_cannot_operate() {
        let mut page = page();
        right_click(&mut page, ROW);

        let down = key(Named::ArrowDown);
        let messages = page.send(&[down.clone(), down, key(Named::Enter)]);

        assert_eq!(messages, ["delete row"]);
    }

    #[test]
    fn the_arrow_keys_go_around_the_end() {
        let mut page = page();
        right_click(&mut page, ROW);
        let up = key(Named::ArrowUp);
        let messages = page.send(&[up.clone(), up, key(Named::Enter)]);
        assert_eq!(messages, ["rename row"]);

        right_click(&mut page, ROW);
        let down = key(Named::ArrowDown);
        let messages = page.send(&[down.clone(), down.clone(), down, key(Named::Enter)]);
        assert_eq!(messages, ["rename row"]);
    }

    #[test]
    fn escape_closes_the_menu() {
        let mut page = page();
        right_click(&mut page, ROW);

        page.send(&[key(Named::Escape)]);

        assert!(!page.has(MENU));
    }

    #[test]
    fn a_scroll_closes_the_menu() {
        let mut page = page();
        right_click(&mut page, ROW);
        let delta = mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 };

        page.send(&[Event::Mouse(mouse::Event::WheelScrolled { delta })]);

        assert!(!page.has(MENU));
    }

    #[test]
    fn the_menu_closes_when_a_different_row_takes_the_place() {
        let mut page = page();
        right_click(&mut page, ROW);

        let mut page = page.showing(view(&[OTHER]));

        assert!(!page.has(MENU));
    }

    fn dark_pixels(picture: &[u8]) -> usize {
        let ink = |pixel: &&[u8; 4]| pixel[..3].iter().all(|part| *part < 100);
        picture.as_chunks().0.iter().filter(ink).count()
    }

    #[test]
    fn only_the_words_of_a_command_that_can_operate_are_dark() {
        let picture = |enabled: bool| {
            let row = container(space()).width(180).height(20).id(ROW);
            let menu = context_menu(row, ROW, move || {
                vec![Entry::new(Icon::Pencil, "Rename", String::new()).enabled(enabled)]
            });
            let mut page = Page::new(menu.without_mark().into());
            right_click(&mut page, ROW);
            let start = Instant::now();
            page.picture(start);
            page.picture(start + Duration::from_secs(1))
        };

        assert!(dark_pixels(&picture(true)) > 20);
        assert_eq!(dark_pixels(&picture(false)), 0);
    }

    #[test]
    fn the_pointer_and_the_arrow_keys_move_the_same_mark() {
        let mut page = page();
        right_click(&mut page, ROW);
        let menu = page.bounds(MENU);

        page.point_at(Point::new(menu.center_x(), menu.y + menu.height - 14.0));
        let messages = page.send(&[key(Named::ArrowDown), key(Named::Enter)]);

        assert_eq!(messages, ["rename row"]);
    }

    #[test]
    fn the_menu_waits_until_all_its_commands_are_known() {
        let menu = |ready| {
            let row = container(space()).width(180).height(20).id(ROW);
            context_menu(row, ROW, || entries(ROW)).ready(ready).into()
        };
        let mut page = Page::new(menu(false)).resized(Size::new(600.0, 400.0));
        right_click(&mut page, ROW);
        assert!(!page.has(MENU));

        let mut page = page.showing(menu(true));

        assert!(page.has(MENU));
    }

    #[test]
    fn the_menu_stays_when_only_the_look_of_its_row_changes() {
        let mut page = page();
        right_click(&mut page, ROW);

        let mut page = page.showing(view(&[ROW, OTHER]));

        assert!(page.has(MENU));
    }

    #[test]
    fn the_menu_key_opens_the_menu_at_the_text_cursor() {
        let field = text_input("", "Ink").id("field").on_input(|text| text);
        let menu = context_menu(field, "field", || entries("field"));
        let mut page = Page::new(menu.into()).resized(Size::new(600.0, 400.0));
        page.send(&[key(Named::ContextMenu)]);
        assert!(!page.has(MENU), "the field does not have the focus");
        let field = page.bounds("field");
        click(&mut page, field.center());
        page.send(&[Event::Window(window::Event::RedrawRequested(
            std::time::Instant::now(),
        ))]);

        page.send(&[key(Named::ContextMenu)]);

        assert!(page.bounds(MENU).y >= field.center_y());
    }

    #[test]
    fn the_menu_opens_on_the_other_side_at_the_end_of_the_window() {
        let window = Size::new(600.0, 400.0);
        let card = Size::new(100.0, 90.0);
        let at = |x, y| place(Rectangle::new(Point::new(x, y), Size::ZERO), card, window);

        assert_eq!(at(10.0, 10.0), Point::new(10.0, 10.0));
        assert_eq!(at(590.0, 10.0), Point::new(490.0, 10.0));
        assert_eq!(at(10.0, 390.0), Point::new(10.0, 300.0));
    }

    #[test]
    fn a_menu_that_fits_on_no_side_stays_in_the_window() {
        let window = Size::new(600.0, 100.0);
        let card = Size::new(100.0, 90.0);
        let anchor = Rectangle::new(Point::new(10.0, 50.0), Size::ZERO);

        assert_eq!(place(anchor, card, window), Point::new(10.0, 10.0));
    }
}
