//! The field for a message, such as a comment. It grows with its text. Enter sends the message,
//! and Shift+Enter starts a new line.

use iced::advanced::layout::{self, Layout};
use iced::advanced::text::highlighter::PlainText;
use iced::advanced::widget::{Id, Operation, Tree, Widget, tree};
use iced::advanced::{Clipboard, Shell, mouse, renderer};
use iced::keyboard::Key;
use iced::keyboard::key::Named;
use iced::widget::text::Wrapping;
use iced::widget::text_editor::{
    Action, Binding, Content, KeyPress, Motion, State as EditorState, Status, TextEditor,
};
use iced::{Element, Event, Length, Padding, Pixels, Rectangle, Renderer, Size, Theme, window};

use crate::field::FieldMenu;
use crate::line_height::{self, BODY_PIXELS};
use crate::{font_size, space, style};

/// A longer message scrolls in its field.
const MOST_LINES: u16 = 6;

pub struct MessageField<'a, Message> {
    id: Option<Id>,
    placeholder: String,
    value: String,
    on_input: Box<dyn Fn(String) -> Message + 'a>,
    on_send: Option<Message>,
    lines: u16,
    size: Pixels,
    padding: Padding,
}

/// A field with the height of a small button.
#[must_use]
pub fn message_field<'a, Message>(
    placeholder: String,
    value: &str,
    on_input: impl Fn(String) -> Message + 'a,
) -> MessageField<'a, Message> {
    MessageField {
        id: None,
        placeholder,
        value: value.to_owned(),
        on_input: Box::new(on_input),
        on_send: None,
        lines: 1,
        size: font_size::SMALL.into(),
        padding: [space::XS, space::S].into(),
    }
}

impl<Message> MessageField<'_, Message> {
    #[must_use]
    pub fn id(mut self, id: impl Into<Id>) -> Self {
        self.id = Some(id.into());
        self
    }

    #[must_use]
    pub fn on_send(mut self, message: Message) -> Self {
        self.on_send = Some(message);
        self
    }

    /// The height of the empty field.
    #[must_use]
    pub fn lines(mut self, lines: u16) -> Self {
        self.lines = lines;
        self
    }

    /// A field with the height of a button in a dialog.
    #[must_use]
    pub fn large(mut self) -> Self {
        self.size = font_size::BODY.into();
        self.padding = [space::XS + space::XXS, space::S].into();
        self
    }

    fn editor<'b>(
        &'b self,
        content: &'b Content,
        status: Status,
    ) -> TextEditor<'b, PlainText, Change, Theme, Renderer> {
        let can_send = self.on_send.is_some();
        let editor = TextEditor::new(content)
            .placeholder(self.placeholder.as_str())
            .on_action(Change::Edit)
            .key_binding(move |press| binding(press, can_send))
            .size(self.size)
            .line_height(line_height::BODY)
            .wrapping(Wrapping::WordOrGlyph)
            .padding(self.padding)
            .min_height(f32::from(self.lines) * BODY_PIXELS)
            .style(move |theme, _| style::large_field(theme, status));
        match &self.id {
            Some(id) => editor.id(id.clone()),
            None => editor,
        }
    }
}

#[derive(Debug, Clone)]
enum Change {
    Edit(Action),
    Send,
}

fn binding(press: KeyPress, can_send: bool) -> Option<Binding<Change>> {
    let sends = can_send
        && matches!(press.status, Status::Focused { .. })
        && press.key == Key::Named(Named::Enter)
        && !press.modifiers.shift();
    if sends {
        return Some(Binding::Custom(Change::Send));
    }
    Binding::from_key_press(press)
}

pub(crate) struct State {
    content: Content,
    /// Only a text that is higher than its field takes the wheel of the mouse.
    is_cut: bool,
    drawn: Option<Status>,
    /// The value from before the changes that the application did not get until now. A view
    /// with this value is older than the text of the field, and it does not replace the text.
    unseen: Option<String>,
}

impl State {
    fn of(value: &str) -> Self {
        let mut content = Content::with_text(value);
        content.perform(Action::Move(Motion::DocumentEnd));
        Self {
            content,
            is_cut: false,
            drawn: None,
            unseen: None,
        }
    }

    fn take(&mut self, value: &str) {
        *self = Self {
            drawn: self.drawn,
            ..Self::of(value)
        };
    }

    pub(crate) fn has_selection(&self) -> bool {
        self.content.selection().is_some()
    }

    /// The text with the line ends of Presswork, also after a paste from Windows.
    fn words(&self) -> String {
        let lines: Vec<String> = self.content.lines().map(|line| line.text.into()).collect();
        lines.join("\n")
    }
}

fn status(editor: &Tree, bounds: Rectangle, cursor: mouse::Cursor) -> Status {
    let is_hovered = cursor.is_over(bounds);
    let editor = editor.state.downcast_ref::<EditorState<PlainText>>();
    if editor.is_focused() {
        Status::Focused { is_hovered }
    } else if is_hovered {
        Status::Hovered
    } else {
        Status::Active
    }
}

impl<Message: Clone> Widget<Message, Theme, Renderer> for MessageField<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::of(&self.value))
    }

    fn children(&self) -> Vec<Tree> {
        let content = Content::new();
        let editor = self.editor(&content, Status::Active);
        vec![Tree::new(&editor as &dyn Widget<Change, Theme, Renderer>)]
    }

    fn diff(&self, tree: &mut Tree) {
        let state = tree.state.downcast_mut::<State>();
        if state.words() == self.value {
            state.unseen = None;
        } else if state.unseen.as_deref() != Some(self.value.as_str()) {
            state.take(&self.value);
        }
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<State>();
        let most = f32::from(MOST_LINES) * BODY_PIXELS + self.padding.y();
        let editor = &mut tree.children[0];
        let node = self
            .editor(&state.content, Status::Active)
            .layout(editor, renderer, limits);
        state.is_cut = node.size().height > most;
        if !state.is_cut {
            return node;
        }
        self.editor(&state.content, Status::Active)
            .height(most)
            .layout(editor, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        let state = tree.state.downcast_ref::<State>();
        self.editor(&state.content, Status::Active).operate(
            &mut tree.children[0],
            layout,
            renderer,
            operation,
        );
        let words = if self.value.is_empty() {
            &self.placeholder
        } else {
            &self.value
        };
        operation.text(None, layout.bounds(), words);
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
        let state = tree.state.downcast_mut::<State>();
        let is_wheel = matches!(event, Event::Mouse(mouse::Event::WheelScrolled { .. }));
        if is_wheel && !state.is_cut {
            return;
        }
        let editor = &mut tree.children[0];
        let mut changes = Vec::new();
        let mut own = Shell::new(&mut changes);
        self.editor(&state.content, Status::Active).update(
            editor, event, layout, cursor, renderer, clipboard, &mut own, viewport,
        );
        if own.is_event_captured() {
            shell.capture_event();
        }
        shell.request_redraw_at(own.redraw_request());
        shell.request_input_method(own.input_method());
        for change in changes {
            match change {
                Change::Edit(action) => {
                    let is_edit = action.is_edit();
                    state.content.perform(action);
                    if is_edit {
                        state.unseen.get_or_insert_with(|| self.value.clone());
                        shell.publish((self.on_input)(state.words()));
                    }
                    shell.invalidate_layout();
                    shell.request_redraw();
                }
                Change::Send => {
                    if let Some(message) = &self.on_send {
                        shell.publish(message.clone());
                    }
                }
            }
        }
        let status = status(editor, layout.bounds(), cursor);
        if matches!(event, Event::Window(window::Event::RedrawRequested(_))) {
            // The application got each change before this frame. It did not accept this one.
            if state.unseen.take().is_some() && state.words() != self.value {
                state.take(&self.value);
                shell.invalidate_layout();
            }
            state.drawn = Some(status);
        } else if state.drawn.is_some_and(|drawn| drawn != status) {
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
        let state = tree.state.downcast_ref::<State>();
        self.editor(&state.content, Status::Active)
            .mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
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
        let state = tree.state.downcast_ref::<State>();
        let editor = &tree.children[0];
        let status = status(editor, layout.bounds(), cursor);
        self.editor(&state.content, status)
            .draw(editor, renderer, theme, style, layout, cursor, viewport);
    }
}

impl<'a, Message: Clone + 'a> From<MessageField<'a, Message>> for Element<'a, Message> {
    fn from(field: MessageField<'a, Message>) -> Self {
        let has_text = !field.value.is_empty();
        Element::new(FieldMenu::of_message(Element::new(field), has_text))
    }
}

#[cfg(test)]
mod tests {
    use iced::advanced::widget::operation::focusable::focus;
    use iced::keyboard::{self, Modifiers, key};
    use iced::mouse::ScrollDelta;
    use iced::widget::{column, container, scrollable};
    use iced::{Point, Vector};

    use super::*;
    use crate::testing::Page;

    const FIELD: &str = "field";
    const AROUND: &str = "around";
    const LIST: &str = "list";

    fn view(value: &str) -> Element<'static, String> {
        let field = message_field("Write a reply".to_owned(), value, |text| text)
            .id(FIELD)
            .on_send("sent".to_owned());
        container(field).id(AROUND).into()
    }

    /// A page where the field has the focus.
    fn page(value: &str) -> Page<String> {
        let mut page = Page::new(view(value));
        page.operate(focus(Id::new(FIELD)));
        page
    }

    fn press(key: Key, modifiers: Modifiers, text: Option<&str>) -> Event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            modified_key: key.clone(),
            key,
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: keyboard::Location::Standard,
            modifiers,
            text: text.map(Into::into),
            repeat: false,
        })
    }

    fn letter(letter: &str) -> Event {
        press(
            Key::Character(letter.into()),
            Modifiers::empty(),
            Some(letter),
        )
    }

    fn redraw() -> Event {
        Event::Window(window::Event::RedrawRequested(std::time::Instant::now()))
    }

    fn enter(modifiers: Modifiers) -> Event {
        press(Key::Named(Named::Enter), modifiers, Some("\r"))
    }

    fn height(value: &str) -> f32 {
        page(value).bounds(AROUND).height
    }

    #[test]
    fn a_letter_goes_after_the_text() {
        assert_eq!(page("Dr").send(&[letter("y")]), ["Dry"]);
    }

    #[test]
    fn letters_that_arrive_together_all_stay() {
        let letters = [letter("D"), letter("r"), letter("y")];

        assert_eq!(page("").send(&letters), ["D", "Dr", "Dry"]);
    }

    /// `responsive` makes its content again for each layout, with the value from before the
    /// letters of the same frame.
    #[test]
    fn letters_that_arrive_together_all_stay_in_a_part_that_follows_its_size() {
        let view = iced::widget::responsive(|_| {
            message_field("Write a reply".to_owned(), "", |text| text)
                .id(FIELD)
                .into()
        });
        let mut page = Page::new(view.into());
        page.operate(focus(Id::new(FIELD)));
        let letters = [letter("D"), letter("r"), letter("y")];

        assert_eq!(page.send(&letters), ["D", "Dr", "Dry"]);
    }

    #[test]
    fn an_older_view_does_not_take_a_letter_away() {
        let mut page = page("");
        let _ = page.send(&[letter("D")]);

        let mut page = page.showing(view(""));

        assert_eq!(page.send(&[letter("r")]), ["Dr"]);
    }

    #[test]
    fn a_change_that_the_application_refuses_goes_away_with_the_next_frame() {
        let mut page = page("Dry");
        let _ = page.send(&[letter("!")]);
        let mut page = page.showing(view("Dry"));

        let _ = page.send(&[redraw()]);

        assert_eq!(page.send(&[letter("?")]), ["Dry?"]);
    }

    #[test]
    fn enter_sends_and_shift_enter_starts_a_line() {
        assert_eq!(page("Dry").send(&[enter(Modifiers::empty())]), ["sent"]);
        assert_eq!(page("Dry").send(&[enter(Modifiers::SHIFT)]), ["Dry\n"]);
    }

    #[test]
    fn a_shortcut_types_nothing() {
        let comma = press(Key::Character(",".into()), Modifiers::COMMAND, Some(","));

        assert_eq!(page("Dry").send(&[comma]), [""; 0]);
    }

    #[test]
    fn the_field_has_the_height_of_its_text_and_then_it_stops() {
        let line = BODY_PIXELS;
        let one = height("");

        assert!((one - 24.0).abs() < 0.1, "{one}");
        assert!((height("One") - one).abs() < 0.1);
        assert!((height("One\nTwo\nThree") - one - 2.0 * line).abs() < 0.1);
        assert!((height(&"Line\n".repeat(30)) - one - 5.0 * line).abs() < 0.1);
    }

    #[test]
    fn a_long_line_wraps() {
        assert!(height("The ink on this page is still wet, and the next page is dry.") > 30.0);
    }

    #[test]
    fn a_pasted_text_gets_the_line_ends_of_presswork() {
        let mut page = page("");
        page.clipboard.0 = Some("One\r\nTwo".to_owned());

        let pasted = page.send(&[press(Key::Character("v".into()), Modifiers::COMMAND, None)]);

        assert_eq!(pasted, ["One\nTwo"]);
    }

    #[test]
    fn a_new_value_replaces_the_text_and_the_cursor_is_at_its_end() {
        let mut page = page("Ask @a").showing(view("Ask @Ann Lee "));

        assert_eq!(page.send(&[letter("!")]), ["Ask @Ann Lee !"]);
    }

    #[test]
    fn the_wheel_moves_the_list_around_a_short_message() {
        let wheel = Event::Mouse(mouse::Event::WheelScrolled {
            delta: ScrollDelta::Lines { x: 0.0, y: -2.0 },
        });
        let below = |value: &str| {
            let list = column![view(value), iced::widget::space().height(900)];
            let mut page = Page::new(scrollable(list).id(LIST).into());
            page.point_at(Point::new(20.0, 10.0));
            page.send(std::slice::from_ref(&wheel));
            page.offset(LIST)
        };

        assert!(below("Short").y > 0.0);
        assert_eq!(below(&"Line\n".repeat(30)), Vector::ZERO);
    }
}
