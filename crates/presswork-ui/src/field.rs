//! Text fields. Each field has a menu with the usual commands for a right-click.

use std::cell::RefCell;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::text::Renderer as TextRenderer;
use iced::advanced::widget::operation::{Focusable, Operation};
use iced::advanced::widget::{Id, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, overlay};
use iced::alignment::Horizontal;
use iced::keyboard::{self, Location, Modifiers, key};
use iced::widget::text::LineHeight;
use iced::widget::text_input::{Icon as InputIcon, State as InputState, Status, Style, Value};
use iced::{Element, Event, Length, Padding, Pixels, Rectangle, Renderer, Size, Theme, Vector};

use crate::context_menu::{Entry, Menu, State as MenuState};
use crate::icon::Icon;
use crate::line_height;
use crate::message_field::State as MessageState;

type Paragraph = <Renderer as TextRenderer>::Paragraph;

/// The words of a command, and the keys that do the same.
#[derive(Debug, Clone, Default)]
pub struct CommandWords {
    pub words: String,
    pub keys: String,
}

/// The words of the menu. They are the same for all fields of the app.
#[derive(Debug, Clone, Default)]
pub struct FieldWords {
    pub cut: CommandWords,
    pub copy: CommandWords,
    pub paste: CommandWords,
    pub select_all: CommandWords,
}

thread_local! {
    static WORDS: RefCell<FieldWords> = RefCell::default();
}

/// Sets the words for all fields. The app calls this at the start and for a new language.
pub fn set_words(words: FieldWords) {
    WORDS.set(words);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Command {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

impl Command {
    /// The field already knows these keys, so the menu presses them.
    fn key(self) -> (&'static str, key::Code) {
        match self {
            Self::Cut => ("x", key::Code::KeyX),
            Self::Copy => ("c", key::Code::KeyC),
            Self::Paste => ("v", key::Code::KeyV),
            Self::SelectAll => ("a", key::Code::KeyA),
        }
    }

    fn events(self, held: Modifiers) -> [Event; 4] {
        let (letter, code) = self.key();
        let key = keyboard::Key::Character(letter.into());
        let physical_key = key::Physical::Code(code);
        [
            keyboard::Event::ModifiersChanged(Modifiers::COMMAND),
            keyboard::Event::KeyPressed {
                key: key.clone(),
                modified_key: key.clone(),
                physical_key,
                location: Location::Standard,
                modifiers: Modifiers::COMMAND,
                text: None,
                repeat: false,
            },
            keyboard::Event::KeyReleased {
                modified_key: key.clone(),
                key,
                physical_key,
                location: Location::Standard,
                modifiers: Modifiers::COMMAND,
            },
            keyboard::Event::ModifiersChanged(held),
        ]
        .map(Event::Keyboard)
    }
}

/// One line of text that a person can change.
pub struct TextInput<'a, Message> {
    input: iced::widget::TextInput<'a, Message>,
    value: String,
    is_secret: bool,
    can_change: bool,
}

#[must_use]
pub fn text_input<'a, Message: Clone>(placeholder: &str, value: &str) -> TextInput<'a, Message> {
    TextInput {
        input: iced::widget::TextInput::new(placeholder, value).line_height(line_height::BODY),
        value: value.to_owned(),
        is_secret: false,
        can_change: false,
    }
}

impl<'a, Message: Clone> TextInput<'a, Message> {
    #[must_use]
    pub fn id(mut self, id: impl Into<Id>) -> Self {
        self.input = self.input.id(id);
        self
    }

    /// The field shows points in the place of the letters, and nobody can copy them.
    #[must_use]
    pub fn secure(mut self, is_secret: bool) -> Self {
        self.input = self.input.secure(is_secret);
        self.is_secret = is_secret;
        self
    }

    #[must_use]
    pub fn on_input(mut self, on_input: impl Fn(String) -> Message + 'a) -> Self {
        self.input = self.input.on_input(on_input);
        self.can_change = true;
        self
    }

    #[must_use]
    pub fn on_submit(mut self, message: Message) -> Self {
        self.input = self.input.on_submit(message);
        self
    }

    #[must_use]
    pub fn on_submit_maybe(mut self, message: Option<Message>) -> Self {
        self.input = self.input.on_submit_maybe(message);
        self
    }

    #[must_use]
    pub fn font(mut self, font: iced::Font) -> Self {
        self.input = self.input.font(font);
        self
    }

    #[must_use]
    pub fn icon(mut self, icon: InputIcon<iced::Font>) -> Self {
        self.input = self.input.icon(icon);
        self
    }

    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.input = self.input.width(width);
        self
    }

    #[must_use]
    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.input = self.input.padding(padding);
        self
    }

    #[must_use]
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.input = self.input.size(size);
        self
    }

    #[must_use]
    pub fn line_height(mut self, line_height: impl Into<LineHeight>) -> Self {
        self.input = self.input.line_height(line_height);
        self
    }

    #[must_use]
    pub fn align_x(mut self, alignment: impl Into<Horizontal>) -> Self {
        self.input = self.input.align_x(alignment);
        self
    }

    #[must_use]
    pub fn style(mut self, style: impl Fn(&Theme, Status) -> Style + 'a) -> Self {
        self.input = self.input.style(style);
        self
    }
}

impl<'a, Message: Clone + 'a> TextInput<'a, Message> {
    pub(crate) fn with_menu(self) -> FieldMenu<'a, Message> {
        FieldMenu {
            content: self.input.into(),
            selection: Selection::Of(self.value),
            is_secret: self.is_secret,
            can_change: self.can_change,
        }
    }
}

impl<'a, Message: Clone + 'a> From<TextInput<'a, Message>> for Element<'a, Message> {
    fn from(field: TextInput<'a, Message>) -> Self {
        Element::new(field.with_menu())
    }
}

/// The same menu for a field with more than one line.
pub fn field_menu<'a, Message: 'a>(
    field: impl Into<Element<'a, Message>>,
    has_selection: bool,
) -> Element<'a, Message> {
    Element::new(FieldMenu {
        content: field.into(),
        selection: Selection::Known(has_selection),
        is_secret: false,
        can_change: true,
    })
}

enum Selection {
    Known(bool),
    /// The field for a message knows its own selection.
    OfMessage {
        has_text: bool,
    },
    /// The field with this text knows its own selection.
    Of(String),
}

pub(crate) struct FieldMenu<'a, Message> {
    content: Element<'a, Message>,
    selection: Selection,
    is_secret: bool,
    can_change: bool,
}

struct State {
    menu: MenuState,
    /// The command waits for the next event, because the menu cannot change the field.
    chosen: Option<Command>,
    modifiers: Modifiers,
}

impl<'a, Message> FieldMenu<'a, Message> {
    pub(crate) fn of_message(content: Element<'a, Message>, has_text: bool) -> Self {
        Self {
            content,
            selection: Selection::OfMessage { has_text },
            is_secret: false,
            can_change: true,
        }
    }
}

impl<Message> FieldMenu<'_, Message> {
    fn has_selection(&self, field: &Tree) -> bool {
        match &self.selection {
            Selection::Known(is_there) => *is_there,
            Selection::OfMessage { .. } => {
                field.state.downcast_ref::<MessageState>().has_selection()
            }
            Selection::Of(value) => {
                let state = field.state.downcast_ref::<InputState<Paragraph>>();
                let value = Value::new(value);
                state.cursor().selection(&value).is_some()
            }
        }
    }

    /// The menu, if it is open.
    pub(crate) fn menu<'b>(&self, tree: &'b mut Tree, translation: Vector) -> Option<Commands<'b>> {
        let [field, menu] = tree.children.as_mut_slice() else {
            return None;
        };
        let state = tree.state.downcast_mut::<State>();
        if !state.menu.is_open() {
            return None;
        }
        Some(Commands {
            menu: Menu::of(self.entries(field), translation, &mut state.menu, menu)?,
            chosen: &mut state.chosen,
        })
    }

    fn entries(&self, field: &Tree) -> Vec<Entry<Command>> {
        let can_copy = !self.is_secret && self.has_selection(field);
        let has_text = match &self.selection {
            Selection::Known(_) => true,
            Selection::OfMessage { has_text } => *has_text,
            Selection::Of(value) => !value.is_empty(),
        };
        WORDS.with_borrow(|words| {
            let entry = |icon, command: &CommandWords, message| {
                Entry::new(icon, command.words.clone(), message).keys(command.keys.clone())
            };
            vec![
                entry(Icon::Scissors, &words.cut, Command::Cut)
                    .enabled(can_copy && self.can_change),
                entry(Icon::Copy, &words.copy, Command::Copy).enabled(can_copy),
                entry(Icon::ClipboardPaste, &words.paste, Command::Paste).enabled(self.can_change),
                entry(Icon::TextSelect, &words.select_all, Command::SelectAll).enabled(has_text),
            ]
        })
    }
}

/// Whether the field has the focus.
struct Focused(bool);

impl Operation for Focused {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn focusable(&mut self, _id: Option<&Id>, _bounds: Rectangle, state: &mut dyn Focusable) {
        self.0 |= state.is_focused();
    }
}

impl<Message> Widget<Message, Theme, Renderer> for FieldMenu<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State {
            menu: MenuState::new(0),
            chosen: None,
            modifiers: Modifiers::default(),
        })
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content), Tree::empty()]
    }

    fn diff(&self, tree: &mut Tree) {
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
        let [field, menu] = tree.children.as_mut_slice() else {
            return;
        };
        let state = tree.state.downcast_mut::<State>();
        let was_captured = shell.is_event_captured();
        let mut send = |field: &mut Tree, event: &Event, shell: &mut Shell<'_, Message>| {
            self.content.as_widget_mut().update(
                field, event, layout, cursor, renderer, clipboard, shell, viewport,
            );
        };
        if let Some(command) = state.chosen.take() {
            for event in command.events(state.modifiers) {
                send(field, &event, shell);
            }
            shell.request_redraw();
        }
        send(field, event, shell);
        if let Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) = event {
            state.modifiers = *modifiers;
        }
        state.menu.follow_text_cursor(event, shell.input_method());
        if was_captured {
            return;
        }
        let Some(anchor) = state.menu.anchor_of(event, layout.bounds(), cursor) else {
            // Two fields must not have the focus after a right-click in the second one.
            if is_right_press(event) {
                send(field, &press(), shell);
            }
            return;
        };
        if is_right_press(event) {
            let mut focused = Focused(false);
            self.content
                .as_widget_mut()
                .operate(field, layout, renderer, &mut focused);
            if !(focused.0 && self.has_selection(field)) {
                for event in [press(), release()] {
                    self.content.as_widget_mut().update(
                        field, &event, layout, cursor, renderer, clipboard, shell, viewport,
                    );
                }
            }
        }
        state.menu.open(anchor);
        *menu = Tree::empty();
        shell.capture_event();
        shell.request_redraw();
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
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        if tree.state.downcast_ref::<State>().menu.is_open() {
            let menu = self.menu(tree, translation)?;
            return Some(overlay::Element::new(Box::new(menu)));
        }
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

fn is_right_press(event: &Event) -> bool {
    matches!(
        event,
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right))
    )
}

fn press() -> Event {
    Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
}

fn release() -> Event {
    Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
}

/// The open menu. It gives the command to the field.
pub(crate) struct Commands<'b> {
    menu: Menu<'b, Command>,
    chosen: &'b mut Option<Command>,
}

impl<Message> overlay::Overlay<Message, Theme, Renderer> for Commands<'_> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        self.menu.layout(renderer, bounds)
    }

    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.menu.operate(layout, renderer, operation);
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
        let mut commands = Vec::new();
        let mut own = Shell::new(&mut commands);
        self.menu
            .update(event, layout, cursor, renderer, clipboard, &mut own);
        shell.request_redraw_at(own.redraw_request());
        if own.is_event_captured() {
            shell.capture_event();
        }
        if let Some(command) = commands.pop() {
            *self.chosen = Some(command);
            shell.request_redraw();
        }
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.menu.mouse_interaction(layout, cursor, renderer)
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.menu.draw(renderer, theme, style, layout, cursor);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Instant;

    use iced::widget::{column, space, text_editor};
    use iced::{Point, window};

    use super::*;
    use crate::testing::Page;

    fn command(words: &str) -> CommandWords {
        CommandWords {
            words: words.to_owned(),
            keys: String::new(),
        }
    }

    fn page(view: impl Into<Element<'static, String>>) -> Page<String> {
        set_words(FieldWords {
            cut: command("Cut"),
            copy: command("Copy"),
            paste: command("Paste"),
            select_all: command("Select all"),
        });
        Page::new(view.into())
    }

    fn field(name: &'static str, value: &str) -> TextInput<'static, String> {
        text_input("", value)
            .id(name)
            .on_input(|text| text)
            .width(180)
    }

    fn open_menu(page: &mut Page<String>, name: &'static str) {
        let middle = page.bounds(name).center();
        page.point_at(middle);
        page.right_press();
    }

    /// The texts of the field after a click on a command of its menu.
    fn choose(page: &mut Page<String>, name: &'static str, words: &'static str) -> Vec<String> {
        open_menu(page, name);
        let entry = page.words(words).unwrap().center();
        page.point_at(entry);
        page.press();
        page.release();
        let now = Instant::now();
        let texts = page.send(&[Event::Window(window::Event::RedrawRequested(now))]);
        page.send(&[Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(key::Named::Escape),
            modified_key: keyboard::Key::Named(key::Named::Escape),
            physical_key: key::Physical::Code(key::Code::Escape),
            location: Location::Standard,
            modifiers: Modifiers::empty(),
            text: None,
            repeat: false,
        })]);
        texts
    }

    #[test]
    fn the_menu_copies_and_cuts_the_selection() {
        for (words, expected) in [("Copy", vec![]), ("Cut", vec![String::new()])] {
            let mut page = page(field("title", "Ink"));

            assert_eq!(page.words("Cut"), None);
            assert_eq!(choose(&mut page, "title", "Select all"), [""; 0]);
            open_menu(&mut page, "title");
            let entry = page.words(words).unwrap().center();
            page.point_at(entry);
            page.press();
            page.release();
            let now = Instant::now();
            let texts = page.send(&[Event::Window(window::Event::RedrawRequested(now))]);

            assert_eq!(texts, expected, "{words}");
            assert_eq!(page.clipboard.0.as_deref(), Some("Ink"), "{words}");
        }
    }

    #[test]
    fn the_menu_pastes_at_the_pointer() {
        let mut page = page(field("title", "Ink"));
        page.clipboard.0 = Some(" and paper".to_owned());

        assert_eq!(choose(&mut page, "title", "Paste"), ["Ink and paper"]);
        assert_eq!(page.focused(&["title"]), "nothing");
    }

    #[test]
    fn nobody_can_copy_a_secret() {
        let mut page = page(field("password", "Ink").secure(true));
        let now = Instant::now();

        for words in ["Select all", "Copy"] {
            open_menu(&mut page, "password");
            let entry = page.words(words).unwrap().center();
            page.point_at(entry);
            page.press();
            page.release();
            page.send(&[Event::Window(window::Event::RedrawRequested(now))]);
        }

        assert_eq!(page.clipboard.0, None);
    }

    #[test]
    fn a_right_click_moves_the_focus_to_the_field() {
        let mut page = page(column![
            field("title", "Ink"),
            space().height(40),
            field("author", "Ann"),
        ]);
        let title = page.bounds("title").center();
        page.point_at(title);
        page.press();
        page.release();
        assert_eq!(page.focused(&["title", "author"]), "title");

        open_menu(&mut page, "author");

        assert_eq!(page.focused(&["title", "author"]), "author");
        assert_eq!(focused_fields(&mut page), 1);
    }

    #[test]
    fn the_menu_key_opens_the_menu_of_the_field_with_the_focus() {
        let mut page = page(field("title", "Ink"));
        let title = page.bounds("title").center();
        page.point_at(title);
        page.press();
        page.release();
        page.send(&[Event::Window(
            window::Event::RedrawRequested(Instant::now()),
        )]);

        page.send(&[Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(key::Named::ContextMenu),
            modified_key: keyboard::Key::Named(key::Named::ContextMenu),
            physical_key: key::Physical::Code(key::Code::ContextMenu),
            location: Location::Standard,
            modifiers: Modifiers::empty(),
            text: None,
            repeat: false,
        })]);

        assert!(page.words("Paste").is_some());
    }

    struct Count(Arc<AtomicUsize>);

    impl Operation for Count {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }

        fn focusable(&mut self, _: Option<&Id>, _: Rectangle, state: &mut dyn Focusable) {
            self.0
                .fetch_add(usize::from(state.is_focused()), Ordering::Relaxed);
        }
    }

    fn focused_fields(page: &mut Page<String>) -> usize {
        let count = Arc::default();
        page.operate(Count(Arc::clone(&count)));
        count.load(Ordering::Relaxed)
    }

    #[test]
    fn a_field_with_lines_has_the_same_menu() {
        let content = Box::leak(Box::new(text_editor::Content::with_text("Ink\nPaper")));
        content.perform(text_editor::Action::SelectAll);
        let editor = text_editor(content)
            .id("notes")
            .height(80)
            .on_action(|action| format!("{action:?}"));
        let mut page = page(field_menu(editor, true));
        page.point_at(Point::new(100.0, 40.0));
        page.press();
        page.release();
        page.right_press();
        let copy = page.words("Copy").unwrap().center();

        page.point_at(copy);
        page.press();
        page.release();
        page.send(&[Event::Window(
            window::Event::RedrawRequested(Instant::now()),
        )]);

        assert_eq!(page.clipboard.0.as_deref(), Some("Ink\nPaper"));
    }
}
