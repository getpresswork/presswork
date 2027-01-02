use std::cell::OnceCell;
use std::mem;
use std::time::{Duration, Instant};

use iced::advanced::graphics::text::Paragraph;
use iced::advanced::input_method::{self, InputMethod};
use iced::advanced::layout;
use iced::advanced::renderer::{self, Quad, Renderer as _};
use iced::advanced::text::{self, Paragraph as _, Renderer as _, Text};
use iced::advanced::widget::{self, Tree, Widget, operation};
use iced::advanced::{Clipboard, Shell, clipboard, mouse};
use iced::alignment::Vertical;
use iced::keyboard::{self, Key, key::Named, key::Physical};
use iced::{
    Border, Color, Element, Event, Length, Pixels, Point, Rectangle, Renderer, Size, Theme, Vector,
    border, window,
};
use presswork_text::{Position, SuggestionKind, Unit};
use presswork_ui::avatar::initials;
use presswork_ui::color::Colors;
use presswork_ui::context_menu::is_menu_key;
use presswork_ui::icon::Icon;
use presswork_ui::{font, style};

use crate::action::{Action, Deletion, Emphasis, Motion};
use crate::boundary;
use crate::complete::{self, CompletionEvent, CompletionList, Labels};
use crate::editor::{Editor, Place};
use crate::fold;
use crate::highlight::{Highlighter, Language};
use crate::hint::{self, Hint};
use crate::layout::{LINE_HEIGHT, Layout, TEXT_SIZE, row_height};
use crate::offer::{self, Offer};
use crate::scroll_bar::{self, Grip, ScrollBar};
use crate::vim::{Vim, VimKey, VimMode};

const COMMENT: &str = "//";
const PADDING_TOP: f32 = 16.0;
const PADDING_BOTTOM: f32 = 120.0;
const PADDING_RIGHT: f32 = 24.0;
const GUTTER_LEFT: f32 = 16.0;
const GUTTER_GAP: f32 = 16.0;
const MIN_DIGITS: usize = 3;
const MIN_TEXT_WIDTH: f32 = 80.0;
const CARET_WIDTH: f32 = 2.0;
const VIM_CURSOR_WIDTH: f32 = 9.0;
const VIM_CURSOR_TINT: f32 = 0.5;
const BLINK: Duration = Duration::from_millis(500);
const WHEEL_LINES: f32 = 3.0;
const MATCH_LINE: f32 = 1.0;
const SELECTION_RADIUS: f32 = 2.0;
const FOLD_ICON_SIZE: f32 = 12.0;
const FOLD_MARK_GAP: f32 = 6.0;
const LINE_NOTE_GAP: f32 = 16.0;
const FOLD_MARK_WIDTH: f32 = 24.0;
const FOLD_MARK_INSET: f32 = 3.0;
const MARK_THICKNESS: f32 = 1.5;
const MARK_OFFSET: f32 = 4.0;
const SUGGESTION_TINT: f32 = 0.14;
const STRIKE_HEIGHT: f32 = 0.55;
const DOT: f32 = 2.0;
const EMPTY_MARK_WIDTH: f32 = 6.0;
const HOVER_DELAY: Duration = Duration::from_millis(500);
const TOOLTIP_WIDTH: f32 = 420.0;
const HINT_WIDTH: f32 = 560.0;
const HINT_MARK: f32 = 2.0;
const MOST_COLUMNS: usize = 200;
/// How often the view looks for the cursor while the lines around it get new rows.
const MOST_REVEALS: usize = 4;
const MOST_EARLIER: usize = 4;
/// The bytes of the text in the earlier files together. The glyphs need much more memory
/// than the text.
const MOST_EARLIER_TEXT: usize = 500_000;
const TOOLTIP_PADDING: f32 = 8.0;
const TOOLTIP_GAP: f32 = 4.0;
const TOOLTIP_TEXT_SIZE: f32 = 13.0;
const REMOTE_TINT: f32 = 0.22;
const LABEL_PADDING: f32 = 3.0;
const LABEL_GAP: f32 = 4.0;
const LABEL_TEXT_SIZE: f32 = 11.0;
const LABEL_SHOWN: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq)]
pub struct RemoteCursor {
    pub id: u64,
    pub moves: u64,
    pub name: String,
    pub color: Color,
    pub selections: Vec<(Position, Position)>,
}

pub struct EditorView<'a, Message> {
    editor: &'a Editor,
    colors: &'a Colors,
    language: Option<Language>,
    on_action: Box<dyn Fn(Action) -> Message + 'a>,
    autofocus: bool,
    marks: Vec<Mark>,
    id: Option<widget::Id>,
    on_hover: Option<Box<dyn Fn(Option<Position>) -> Message + 'a>>,
    tooltip: Option<&'a Tooltip>,
    on_complete: Option<Box<dyn Fn(CompletionEvent) -> Message + 'a>>,
    completions: Option<&'a CompletionList>,
    hint: Option<&'a Hint>,
    offer: Option<Offer>,
    on_definition: Option<Box<dyn Fn(Position) -> Message + 'a>>,
    on_other_paste: Option<Box<dyn Fn() -> Message + 'a>>,
    on_menu: Option<Box<dyn Fn() -> Message + 'a>>,
    remote_cursors: &'a [RemoteCursor],
    on_view: Option<Box<dyn Fn(usize) -> Message + 'a>>,
    scroll_to: Option<(u64, usize)>,
    vim: Option<&'a Vim>,
    on_vim: Option<Box<dyn Fn(VimKey) -> Message + 'a>>,
    has_line_numbers: bool,
    line_notes: Vec<LineNote>,
}

/// Words after the end of a line that are not in the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineNote {
    /// The first line is 0.
    pub line: usize,
    pub words: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tooltip {
    pub position: Position,
    pub text: String,
    pub code: bool,
    /// The words below the text.
    pub docs: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkKind {
    Error,
    Warning,
    Match,
    Spelling,
    Style,
    Ticket,
    Reference,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub range: std::ops::Range<Position>,
    pub kind: MarkKind,
}

pub fn view<'a, Message>(
    editor: &'a Editor,
    colors: &'a Colors,
    on_action: impl Fn(Action) -> Message + 'a,
) -> EditorView<'a, Message> {
    EditorView {
        editor,
        colors,
        language: None,
        on_action: Box::new(on_action),
        autofocus: false,
        marks: Vec::new(),
        id: None,
        on_hover: None,
        tooltip: None,
        on_complete: None,
        completions: None,
        hint: None,
        offer: None,
        on_definition: None,
        on_other_paste: None,
        on_menu: None,
        remote_cursors: &[],
        on_view: None,
        scroll_to: None,
        vim: None,
        on_vim: None,
        has_line_numbers: true,
        line_notes: Vec::new(),
    }
}

impl<'a, Message> EditorView<'a, Message> {
    /// The language of the text. Without it, the text is Typst.
    #[must_use]
    pub fn language(mut self, language: Option<Language>) -> Self {
        self.language = language;
        self
    }

    #[must_use]
    pub fn autofocus(mut self, autofocus: bool) -> Self {
        self.autofocus = autofocus;
        self
    }

    #[must_use]
    pub fn marks(mut self, marks: Vec<Mark>) -> Self {
        self.marks = marks;
        self
    }

    #[must_use]
    pub fn line_notes(mut self, notes: Vec<LineNote>) -> Self {
        self.line_notes = notes;
        self
    }

    #[must_use]
    pub fn id(mut self, id: impl Into<widget::Id>) -> Self {
        self.id = Some(id.into());
        self
    }

    #[must_use]
    pub fn on_hover(mut self, on_hover: impl Fn(Option<Position>) -> Message + 'a) -> Self {
        self.on_hover = Some(Box::new(on_hover));
        self
    }

    #[must_use]
    pub fn tooltip(mut self, tooltip: Option<&'a Tooltip>) -> Self {
        self.tooltip = tooltip;
        self
    }

    #[must_use]
    pub fn on_complete(mut self, on_complete: impl Fn(CompletionEvent) -> Message + 'a) -> Self {
        self.on_complete = Some(Box::new(on_complete));
        self
    }

    #[must_use]
    pub fn completions(mut self, completions: Option<&'a CompletionList>) -> Self {
        self.completions = completions;
        self
    }

    #[must_use]
    pub fn hint(mut self, hint: Option<&'a Hint>) -> Self {
        self.hint = hint;
        self
    }

    #[must_use]
    pub fn offer(mut self, offer: Option<Offer>) -> Self {
        self.offer = offer;
        self
    }

    #[must_use]
    pub fn on_definition(mut self, on_definition: impl Fn(Position) -> Message + 'a) -> Self {
        self.on_definition = Some(Box::new(on_definition));
        self
    }

    #[must_use]
    pub fn on_menu(mut self, on_menu: impl Fn() -> Message + 'a) -> Self {
        self.on_menu = Some(Box::new(on_menu));
        self
    }

    #[must_use]
    pub fn on_other_paste(mut self, on_other_paste: impl Fn() -> Message + 'a) -> Self {
        self.on_other_paste = Some(Box::new(on_other_paste));
        self
    }

    #[must_use]
    pub fn remote_cursors(mut self, remote_cursors: &'a [RemoteCursor]) -> Self {
        self.remote_cursors = remote_cursors;
        self
    }

    #[must_use]
    pub fn on_view(mut self, on_view: impl Fn(usize) -> Message + 'a) -> Self {
        self.on_view = Some(Box::new(on_view));
        self
    }

    #[must_use]
    pub fn without_line_numbers(mut self) -> Self {
        self.has_line_numbers = false;
        self
    }

    #[must_use]
    pub fn scroll_to(mut self, request: Option<(u64, usize)>) -> Self {
        self.scroll_to = request;
        self
    }

    #[must_use]
    pub fn vim(mut self, vim: Option<&'a Vim>, on_key: impl Fn(VimKey) -> Message + 'a) -> Self {
        self.vim = vim;
        self.on_vim = Some(Box::new(on_key));
        self
    }

    fn remote_selections(&self) -> impl Iterator<Item = (&RemoteCursor, Position, Position)> {
        let len = self.editor.document().buffer().len();
        let clamp = move |position: Position| Position::new(position.offset().min(len));
        self.remote_cursors.iter().flat_map(move |cursor| {
            cursor
                .selections
                .iter()
                .map(move |(anchor, head)| (cursor, clamp(*anchor), clamp(*head)))
        })
    }

    fn draw_remote_tints(
        &self,
        state: &State,
        renderer: &mut Renderer,
        offset: Vector,
        visible: &std::ops::Range<f32>,
    ) {
        for (cursor, anchor, head) in self.remote_selections() {
            if anchor == head {
                continue;
            }
            for row in state.layout.selection(anchor.min(head)..anchor.max(head)) {
                if row.y + row.height < visible.start || row.y > visible.end {
                    continue;
                }
                renderer.fill_quad(
                    Quad {
                        bounds: row + offset,
                        ..Quad::default()
                    },
                    Color {
                        a: REMOTE_TINT,
                        ..cursor.color
                    },
                );
            }
        }
    }

    fn draw_remote_carets(
        &self,
        state: &State,
        renderer: &mut Renderer,
        bounds: Rectangle,
        visible: &std::ops::Range<f32>,
    ) {
        let origin = state.origin(bounds);
        let mut labelled = Vec::new();
        let mut space = self.label_space(state, bounds, visible);
        for (cursor, _, head) in self.remote_selections() {
            let caret = state.layout.caret(head);
            if caret.y + caret.height < visible.start || caret.y > visible.end {
                continue;
            }
            let x = origin.x + caret.x - CARET_WIDTH / 2.0;
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle::new(
                        Point::new(x, origin.y + caret.y),
                        Size::new(CARET_WIDTH, caret.height),
                    ),
                    ..Quad::default()
                },
                cursor.color,
            );
            if labelled.contains(&std::ptr::from_ref(cursor)) || !state.shows_name_of(cursor) {
                continue;
            }
            labelled.push(std::ptr::from_ref(cursor));
            let (name, label) = name_label(&state.layout, &cursor.name, caret, &space);
            self.draw_label(
                renderer,
                bounds,
                name,
                label + (origin - Point::ORIGIN),
                cursor,
            );
            space.taken.push(label);
        }
    }

    fn label_space(
        &self,
        state: &State,
        bounds: Rectangle,
        visible: &std::ops::Range<f32>,
    ) -> LabelSpace {
        let folds = self.editor.folds().iter().filter_map(|fold| {
            let header = fold::header_line(self.editor.document().buffer(), fold);
            fold_mark(state, Point::ORIGIN, header)
        });
        let carets = self.editor.document().selection().ranges().iter();
        let bar = state.scroll_bar(bounds).map_or(0.0, |_| scroll_bar::LANE);
        LabelSpace {
            visible: visible.clone(),
            right: bounds.width - state.gutter - bar,
            taken: carets
                .map(|range| {
                    let caret = state.layout.caret(range.head);
                    Rectangle::new(caret.position(), Size::new(CARET_WIDTH, caret.height))
                })
                .chain(folds)
                .collect(),
        }
    }

    fn draw_label(
        &self,
        renderer: &mut Renderer,
        bounds: Rectangle,
        name: String,
        label: Rectangle,
        cursor: &RemoteCursor,
    ) {
        renderer.with_layer(bounds, |renderer| {
            renderer.fill_quad(
                Quad {
                    bounds: label,
                    border: Border {
                        radius: 3.0.into(),
                        ..Border::default()
                    },
                    ..Quad::default()
                },
                cursor.color,
            );
            let words = label.shrink(LABEL_PADDING);
            renderer.fill_text(
                Text {
                    bounds: Size::new(words.width + 1.0, words.height),
                    ..small_label(name)
                },
                words.position(),
                self.colors.page,
                label,
            );
        });
    }

    fn shown_marks(
        &self,
        state: &State,
        visible: &std::ops::Range<f32>,
    ) -> impl Iterator<Item = &Mark> {
        let mut lines = state.layout.visible(visible.clone()).map(|(_, line)| line);
        let shown = match lines.next() {
            Some(first) => {
                let last = lines.last().unwrap_or(first);
                first.start..last.start + last.len
            }
            None => 0..0,
        };
        self.marks.iter().filter(move |mark| {
            mark.range.end.offset() >= shown.start && mark.range.start.offset() <= shown.end
        })
    }

    fn draw_matches(
        &self,
        state: &State,
        renderer: &mut Renderer,
        offset: Vector,
        visible: &std::ops::Range<f32>,
    ) {
        for mark in self.shown_marks(state, visible) {
            let (color, line) = match mark.kind {
                MarkKind::Match => (self.colors.editor.find_match, MATCH_LINE),
                MarkKind::Ticket => (self.colors.editor.ticket, 0.0),
                MarkKind::Error
                | MarkKind::Warning
                | MarkKind::Spelling
                | MarkKind::Style
                | MarkKind::Reference => {
                    continue;
                }
            };
            for row in state.layout.selection(mark.range.clone()) {
                renderer.fill_quad(
                    Quad {
                        bounds: row + offset,
                        border: Border {
                            color: self.colors.warning,
                            width: line,
                            radius: SELECTION_RADIUS.into(),
                        },
                        ..Quad::default()
                    },
                    color,
                );
            }
        }
    }

    fn shown_suggestions(
        &self,
        state: &State,
        visible: &std::ops::Range<f32>,
    ) -> impl Iterator<Item = (Color, Vec<Rectangle>, SuggestionKind)> {
        let mut lines = state.layout.visible(visible.clone()).map(|(_, line)| line);
        let shown = match lines.next() {
            Some(first) => {
                let last = lines.last().unwrap_or(first);
                first.start..last.start + last.len
            }
            None => 0..0,
        };
        let colors = self.colors;
        self.editor
            .document()
            .suggestions()
            .iter()
            .filter(move |suggestion| {
                suggestion.range.end.offset() >= shown.start
                    && suggestion.range.start.offset() <= shown.end
            })
            .map(move |suggestion| {
                let color = match suggestion.kind {
                    SuggestionKind::Insertion => colors.success,
                    SuggestionKind::Deletion => colors.danger,
                };
                (
                    color,
                    state.layout.selection(suggestion.range.clone()),
                    suggestion.kind,
                )
            })
    }

    fn draw_suggestion_tints(
        &self,
        state: &State,
        renderer: &mut Renderer,
        offset: Vector,
        visible: &std::ops::Range<f32>,
    ) {
        for (color, rows, _) in self.shown_suggestions(state, visible) {
            for row in rows {
                renderer.fill_quad(
                    Quad {
                        bounds: row + offset,
                        ..Quad::default()
                    },
                    Color {
                        a: SUGGESTION_TINT,
                        ..color
                    },
                );
            }
        }
    }

    fn draw_suggestion_lines(
        &self,
        state: &State,
        renderer: &mut Renderer,
        origin: Point,
        visible: &std::ops::Range<f32>,
    ) {
        for (color, rows, kind) in self.shown_suggestions(state, visible) {
            for row in rows {
                let y = match kind {
                    SuggestionKind::Insertion => row.y + row.height - MARK_OFFSET,
                    SuggestionKind::Deletion => row.y + row.height * STRIKE_HEIGHT,
                };
                renderer.fill_quad(
                    Quad {
                        bounds: Rectangle::new(
                            Point::new(origin.x + row.x, origin.y + y),
                            Size::new(row.width, MARK_THICKNESS),
                        ),
                        ..Quad::default()
                    },
                    color,
                );
            }
        }
    }

    fn draw_marks(
        &self,
        state: &State,
        renderer: &mut Renderer,
        origin: Point,
        visible: &std::ops::Range<f32>,
    ) {
        for mark in self.shown_marks(state, visible) {
            let color = match mark.kind {
                MarkKind::Error | MarkKind::Spelling => self.colors.editor.error,
                MarkKind::Warning | MarkKind::Style => self.colors.warning,
                MarkKind::Reference => self.colors.editor.reference,
                MarkKind::Match | MarkKind::Ticket => continue,
            };
            let rows = if mark.range.start < mark.range.end {
                state.layout.selection(mark.range.clone())
            } else {
                let caret = state.layout.caret(mark.range.start);
                vec![Rectangle::new(
                    caret.position(),
                    Size::new(EMPTY_MARK_WIDTH, caret.height),
                )]
            };
            for row in rows {
                if row.y + row.height < visible.start || row.y > visible.end {
                    continue;
                }
                // Between two pixels, some lines are thinner than others.
                let y = (origin.y + row.y + row.height - MARK_OFFSET).round();
                let (dash, step) = if matches!(mark.kind, MarkKind::Spelling | MarkKind::Style) {
                    (DOT, DOT * 2.0)
                } else {
                    (row.width, row.width.max(1.0))
                };
                let mut x = 0.0;
                while x < row.width {
                    renderer.fill_quad(
                        Quad {
                            bounds: Rectangle::new(
                                Point::new(origin.x + row.x + x, y),
                                Size::new(dash.min(row.width - x), MARK_THICKNESS),
                            ),
                            ..Quad::default()
                        },
                        color,
                    );
                    x += step;
                }
            }
        }
    }

    fn snap(&self, position: Position) -> Position {
        let buffer = self.editor.document().buffer();
        buffer.position(buffer.line_column(position, Unit::Byte), Unit::Byte)
    }

    fn key(
        &self,
        state: &mut State,
        (key, physical_key, modifiers, text): (&Key, Physical, keyboard::Modifiers, Option<&str>),
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let open = self.completions.is_some_and(|list| !list.items.is_empty());
        if self.vim_press(state, (key, physical_key, modifiers, text), shell) {
            if open && let Some(on_complete) = &self.on_complete {
                shell.publish(on_complete(CompletionEvent::Close));
            }
            shell.capture_event();
        } else if *key == Key::Named(Named::F12)
            && let Some(on_definition) = &self.on_definition
        {
            shell.publish(on_definition(
                self.editor.document().selection().primary().head,
            ));
            shell.capture_event();
        } else if let Some(event) = complete::completion_key(
            key,
            modifiers,
            open,
            self.hint.is_some() || self.offer.is_some(),
        ) && let Some(on_complete) = &self.on_complete
        {
            shell.publish(on_complete(event));
            shell.capture_event();
        } else if *key == Key::Named(Named::Escape)
            && self.editor.document().selection().ranges().len() > 1
        {
            shell.publish((self.on_action)(Action::SingleCursor));
            shell.capture_event();
        } else if let Some(folding) = fold_key(physical_key, modifiers) {
            if let Some(action) = self.fold_at_cursor(state, folding) {
                shell.publish((self.on_action)(action));
            }
            shell.capture_event();
        } else if let Some(command) = self
            .control_command(key.to_latin(physical_key), modifiers)
            .or_else(|| command(key, physical_key, self.with_vim(key, modifiers), text))
        {
            self.run(command, state, clipboard, shell);
            if let Some(focus) = &mut state.focus {
                focus.since = Instant::now();
            }
            shell.capture_event();
        }
    }

    fn with_vim(&self, key: &Key, modifiers: keyboard::Modifiers) -> keyboard::Modifiers {
        let visual = self.vim.is_some_and(|vim| vim.mode().is_visual());
        if visual && matches!(key, Key::Named(_)) {
            modifiers | keyboard::Modifiers::SHIFT
        } else {
            modifiers
        }
    }

    /// The text fields of macOS also have these keys.
    fn control_command(
        &self,
        letter: Option<char>,
        modifiers: keyboard::Modifiers,
    ) -> Option<Command> {
        if !cfg!(target_os = "macos")
            || modifiers != keyboard::Modifiers::CTRL
            || self.takes_commands()
        {
            return None;
        }
        let step = |motion| Action::Move {
            motion,
            extend: false,
        };
        let action = match letter? {
            'a' => step(Motion::LineStart),
            'e' => step(Motion::LineEnd),
            'b' => step(Motion::Left),
            'f' => step(Motion::Right),
            'h' => Action::Delete(Deletion::Backward),
            'd' => Action::Delete(Deletion::Forward),
            _ => return None,
        };
        Some(Command::Act(action))
    }

    fn takes_commands(&self) -> bool {
        self.vim.is_some_and(|vim| vim.mode() != VimMode::Insert)
    }

    fn vim_press(
        &self,
        state: &State,
        (key, physical_key, modifiers, text): (&Key, Physical, keyboard::Modifiers, Option<&str>),
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        let (Some(vim), Some(on_vim)) = (self.vim, &self.on_vim) else {
            return false;
        };
        let pressed = vim_key(key, physical_key, modifiers, text);
        let pressed = match pressed {
            Some(VimKey::Character { latin, .. })
                if vim.waits_for_row() && matches!(latin, 'j' | 'k') =>
            {
                let rows = if latin == 'j' { 1.0 } else { -1.0 };
                let extend = vim.mode().is_visual();
                Some(VimKey::Row(self.vertical(
                    state,
                    rows * row_height(),
                    extend,
                )))
            }
            pressed => pressed,
        };
        match pressed {
            Some(pressed) if vim.mode() != VimMode::Insert || pressed == VimKey::Escape => {
                shell.publish(on_vim(pressed));
                true
            }
            _ => {
                vim.mode() != VimMode::Insert
                    && *key == Key::Named(Named::Tab)
                    && !modifiers.control()
            }
        }
    }

    fn draw_carets(&self, state: &State, renderer: &mut Renderer, origin: Point) {
        for range in self.editor.document().selection().ranges() {
            let caret = state.layout.caret(range.head);
            renderer.fill_quad(
                Quad {
                    bounds: Rectangle::new(
                        Point::new(origin.x + caret.x - CARET_WIDTH / 2.0, origin.y + caret.y),
                        Size::new(CARET_WIDTH, caret.height),
                    ),
                    ..Quad::default()
                },
                self.colors.accent,
            );
        }
    }

    fn draw_vim_cursor(&self, vim: &Vim, state: &State, renderer: &mut Renderer, origin: Point) {
        let buffer = self.editor.document().buffer();
        let cursor = vim.cursor(self.editor);
        let caret = state.layout.caret(cursor);
        let next = state.layout.caret(boundary::next_grapheme(buffer, cursor));
        let width = if (next.y - caret.y).abs() < 1.0 && (next.x - caret.x).abs() > 1.0 {
            next.x - caret.x
        } else {
            VIM_CURSOR_WIDTH
        };
        renderer.fill_quad(
            Quad {
                bounds: Rectangle::new(
                    Point::new(origin.x + caret.x + width.min(0.0), origin.y + caret.y),
                    Size::new(width.abs(), caret.height),
                ),
                ..Quad::default()
            },
            Color {
                a: VIM_CURSOR_TINT,
                ..self.colors.accent
            },
        );
    }

    fn press(
        &self,
        state: &mut State,
        bounds: Rectangle,
        point: Option<Point>,
        shell: &mut Shell<'_, Message>,
    ) {
        let Some(point) = point else {
            if state.focus.is_some() {
                state.focus = None;
                state.dragging = false;
                shell.request_redraw();
            }
            return;
        };
        if let Some(action) = self.fold_click(state, bounds, point) {
            shell.publish((self.on_action)(action));
            shell.capture_event();
            return;
        }
        if state.modifiers.command()
            && let Some(on_definition) = &self.on_definition
        {
            if let Some(position) = self.text_at(state, bounds, point) {
                shell.publish(on_definition(position));
            }
            shell.capture_event();
            return;
        }
        let position = self.snap(state.layout.hit(state.to_content(bounds, point)));
        if state.modifiers.alt() {
            state.focus = Some(Focus::new());
            shell.publish((self.on_action)(Action::AddCursor(position)));
            shell.capture_event();
            return;
        }
        let click = mouse::Click::new(point, mouse::Button::Left, state.last_click);
        let action = match click.kind() {
            mouse::click::Kind::Single => Action::MoveTo {
                position,
                extend: state.modifiers.shift(),
                goal: None,
            },
            mouse::click::Kind::Double => Action::SelectWord(position),
            mouse::click::Kind::Triple => Action::SelectLine(position),
        };
        state.dragging = click.kind() == mouse::click::Kind::Single;
        state.last_click = Some(click);
        state.focus = Some(Focus::new());
        shell.publish((self.on_action)(action));
        shell.capture_event();
    }

    /// The commands of the menu are for the selection or for the text at the pointer. The
    /// event stays free, because the widget around the editor opens the menu.
    fn right_press(
        &self,
        state: &mut State,
        bounds: Rectangle,
        point: Point,
        shell: &mut Shell<'_, Message>,
    ) {
        let Some(on_menu) = &self.on_menu else {
            return;
        };
        let position = self.snap(state.layout.hit(state.to_content(bounds, point)));
        let selection = self.editor.document().selection();
        let is_selected = selection
            .ranges()
            .iter()
            .any(|range| !range.is_empty() && range.start() <= position && position <= range.end());
        if !is_selected {
            shell.publish((self.on_action)(Action::MoveTo {
                position,
                extend: false,
                goal: None,
            }));
        }
        state.focus = Some(Focus::new());
        shell.publish(on_menu());
    }

    fn fold_at_cursor(&self, state: &State, folding: bool) -> Option<Action> {
        let buffer = self.editor.document().buffer();
        let head = self.editor.document().selection().primary().head;
        let folds = self.editor.folds();
        if folding {
            return fold::innermost(state.regions(), buffer, head.offset(), folds)
                .map(|region| Action::Fold(region.positions()));
        }
        let line = buffer.line_of(head);
        folds
            .iter()
            .find(|fold| fold::header_line(buffer, fold) == line)
            .map(|fold| Action::Unfold(fold.clone()))
    }

    fn fold_click(&self, state: &State, bounds: Rectangle, point: Point) -> Option<Action> {
        let buffer = self.editor.document().buffer();
        let origin = state.origin(bounds);
        let folds = self.editor.folds();
        if let Some(fold) = folds.iter().find(|fold| {
            fold_mark(state, origin, fold::header_line(buffer, fold))
                .is_some_and(|mark| mark.contains(point))
        }) {
            return Some(Action::Unfold(fold.clone()));
        }
        let arrows = bounds.x + state.gutter - GUTTER_GAP..bounds.x + state.gutter;
        if !arrows.contains(&point.x) {
            return None;
        }
        let line = buffer.line_of(state.layout.hit(Point::new(0.0, point.y - origin.y)));
        if let Some(fold) = folds
            .iter()
            .find(|fold| fold::header_line(buffer, fold) == line)
        {
            return Some(Action::Unfold(fold.clone()));
        }
        fold::region_at(state.regions(), line).map(|region| Action::Fold(region.positions()))
    }

    fn draw_line_numbers(
        &self,
        state: &State,
        renderer: &mut Renderer,
        bounds: Rectangle,
        visible: &std::ops::Range<f32>,
    ) {
        let origin = state.origin(bounds);
        let head = self.editor.document().selection().primary().head;
        let current = state.layout.line_index(head);
        for (index, line) in state.layout.visible(visible.clone()) {
            let color = if index == current {
                self.colors.ink
            } else {
                self.colors.editor.line_number
            };
            let top = origin.y + line.top;
            renderer.fill_text(
                number_text((index + 1).to_string(), state.gutter - GUTTER_GAP),
                Point::new(origin.x - GUTTER_GAP, top),
                color,
                Rectangle::new(
                    Point::new(bounds.x, top),
                    Size::new(state.gutter, row_height()),
                ),
            );
        }
    }

    /// Writes each note after its line. A note that does not fit there is not shown.
    fn draw_line_notes(
        &self,
        state: &State,
        renderer: &mut Renderer,
        bounds: Rectangle,
        visible: &std::ops::Range<f32>,
    ) {
        if self.line_notes.is_empty() {
            return;
        }
        let origin = state.origin(bounds);
        let endless = Size::new(f32::INFINITY, f32::INFINITY);
        for (index, line) in state.layout.visible(visible.clone()) {
            let Some(note) = self.line_notes.iter().find(|note| note.line == index) else {
                continue;
            };
            let end = state.layout.caret(Position::new(line.start + line.len));
            let words =
                |bounds| small_text(note.words.as_str(), font::UI, bounds, text::Wrapping::None);
            let measured = <Renderer as text::Renderer>::Paragraph::with_text(words(endless));
            let size = measured.min_bounds();
            let corner = Point::new(
                origin.x + end.x + LINE_NOTE_GAP,
                origin.y + end.y + (end.height - size.height) / 2.0,
            );
            if corner.x + size.width < bounds.x + bounds.width - scroll_bar::LANE {
                let words = words(Size::new(size.width.ceil(), size.height.ceil()));
                renderer.fill_text(
                    words.with_content(note.words.clone()),
                    corner,
                    self.colors.ink_muted,
                    bounds,
                );
            }
        }
    }

    fn draw_folds(
        &self,
        state: &State,
        renderer: &mut Renderer,
        bounds: Rectangle,
        visible: &std::ops::Range<f32>,
    ) {
        let origin = state.origin(bounds);
        let buffer = self.editor.document().buffer();
        let folded: Vec<usize> = self
            .editor
            .folds()
            .iter()
            .map(|fold| fold::header_line(buffer, fold))
            .collect();
        for (index, line) in state.layout.visible(visible.clone()) {
            let is_folded = folded.contains(&index);
            let foldable = || fold::region_at(state.regions(), index).is_some();
            let shown = is_folded || (state.gutter_hover && foldable());
            if !shown {
                continue;
            }
            let symbol = if is_folded {
                Icon::ChevronRight
            } else {
                Icon::ChevronDown
            };
            let corner = Point::new(
                bounds.x + state.gutter - GUTTER_GAP + (GUTTER_GAP - FOLD_ICON_SIZE) / 2.0,
                origin.y + line.top + (row_height() - FOLD_ICON_SIZE) / 2.0,
            );
            renderer.fill_text(
                icon_text(symbol),
                corner,
                self.colors.editor.line_number,
                Rectangle::new(corner, Size::new(FOLD_ICON_SIZE, FOLD_ICON_SIZE)),
            );
            if let Some(mark) = is_folded.then(|| fold_mark(state, origin, index)).flatten() {
                renderer.fill_quad(
                    Quad {
                        bounds: mark,
                        border: Border {
                            radius: 4.0.into(),
                            ..Border::default()
                        },
                        ..Quad::default()
                    },
                    self.colors.hover,
                );
                renderer.fill_text(
                    icon_text(Icon::Ellipsis),
                    Point::new(
                        mark.x + (mark.width - FOLD_ICON_SIZE) / 2.0,
                        mark.y + (mark.height - FOLD_ICON_SIZE) / 2.0,
                    ),
                    self.colors.ink_muted,
                    mark,
                );
            }
        }
    }

    fn list_area(
        &self,
        state: &State,
        bounds: Rectangle,
    ) -> Option<(Rectangle, std::ops::Range<usize>)> {
        let list = self.completions.filter(|list| !list.items.is_empty())?;
        let origin = state.origin(bounds);
        let caret = state.layout.caret(list.from);
        let anchor = Rectangle::new(
            Point::new(origin.x + caret.x, origin.y + caret.y),
            Size::new(CARET_WIDTH, caret.height),
        );
        let visible = list.visible();
        Some((
            complete::list_bounds(anchor, list_width(list), visible.len(), bounds),
            visible,
        ))
    }

    fn choose(
        &self,
        state: &State,
        bounds: Rectangle,
        point: Point,
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        let Some((area, visible)) = self.list_area(state, bounds) else {
            return self.take_offer(state, bounds, point, shell);
        };
        if !area.contains(point) {
            return false;
        }
        let chosen = visible
            .enumerate()
            .find(|(row, _)| {
                point.y < area.y + complete::LIST_PADDING + complete::rows_height(row + 1)
            })
            .map(|(_, index)| index);
        if let (Some(index), Some(on_complete)) = (chosen, &self.on_complete) {
            shell.publish(on_complete(CompletionEvent::Choose(index)));
        }
        shell.capture_event();
        true
    }

    fn draw_completions(&self, state: &State, renderer: &mut Renderer, bounds: Rectangle) {
        let (Some(list), Some((area, visible))) = (self.completions, self.list_area(state, bounds))
        else {
            return;
        };
        let colors = self.colors;
        let detail = list
            .items
            .get(list.selected)
            .and_then(|item| item.detail.as_deref());
        let detail_width = area.width - 2.0 * TOOLTIP_PADDING;
        renderer.with_layer(bounds, |renderer| {
            fill_box(renderer, area, colors);
            for (row, index) in visible.enumerate() {
                let Some(item) = list.items.get(index) else {
                    continue;
                };
                let top = area.y + complete::LIST_PADDING + complete::rows_height(row);
                let row_bounds = Rectangle::new(
                    Point::new(area.x + complete::LIST_PADDING, top),
                    Size::new(
                        area.width - 2.0 * complete::LIST_PADDING,
                        complete::ROW_HEIGHT,
                    ),
                );
                if index == list.selected {
                    renderer.fill_quad(
                        Quad {
                            bounds: row_bounds,
                            border: Border {
                                radius: 4.0.into(),
                                ..Border::default()
                            },
                            ..Quad::default()
                        },
                        colors.accent_soft,
                    );
                }
                let inset = (complete::ROW_HEIGHT - TOOLTIP_TEXT_SIZE * LINE_HEIGHT) / 2.0;
                renderer.fill_text(
                    small_text(
                        item.label.clone(),
                        label_font(list.labels),
                        Size::new(row_bounds.width - 2.0 * TOOLTIP_PADDING, row_bounds.height),
                        text::Wrapping::None,
                    ),
                    Point::new(row_bounds.x + TOOLTIP_PADDING, top + inset),
                    colors.ink,
                    row_bounds,
                );
            }
            if let Some(detail) = detail {
                let text_size = Paragraph::with_text(small_text(
                    detail,
                    font::UI,
                    Size::new(detail_width, f32::INFINITY),
                    text::Wrapping::WordOrGlyph,
                ))
                .min_bounds();
                let size = Size::new(area.width, text_size.height + 2.0 * TOOLTIP_PADDING);
                let below = area.y + area.height + complete::LIST_GAP;
                let y = if below + size.height <= bounds.y + bounds.height {
                    below
                } else {
                    area.y - complete::LIST_GAP - size.height
                };
                let detail_box = Rectangle::new(Point::new(area.x, y), size);
                fill_box(renderer, detail_box, colors);
                renderer.fill_text(
                    small_text(
                        detail.to_owned(),
                        font::UI,
                        Size::new(detail_width, bounds.height),
                        text::Wrapping::WordOrGlyph,
                    ),
                    Point::new(detail_box.x + TOOLTIP_PADDING, y + TOOLTIP_PADDING),
                    colors.ink_muted,
                    bounds,
                );
            }
        });
    }

    fn text_at(&self, state: &State, bounds: Rectangle, point: Point) -> Option<Position> {
        if !bounds.contains(point) || point.x < bounds.x + state.gutter {
            return None;
        }
        let content = state.to_content(bounds, point);
        let position = self.snap(state.layout.hit(content));
        let caret = state.layout.caret(position);
        let near = content.x <= caret.x + row_height()
            && content.y <= caret.y + caret.height + row_height();
        if !near {
            return None;
        }
        if content.x < caret.x {
            Some(boundary::previous_grapheme(
                self.editor.document().buffer(),
                position,
            ))
        } else {
            Some(position)
        }
    }

    /// The scroll bar takes the events of the pointer over it. It gives `true` for these.
    fn scroll_bar(
        &self,
        state: &mut State,
        bounds: Rectangle,
        event: &Event,
        cursor: mouse::Cursor,
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        let Some(bar) = state.scroll_bar(bounds) else {
            state.grip = Grip::Free;
            return false;
        };
        let over = cursor
            .position()
            .filter(|point| !state.dragging && bar.takes(*point));
        let (grip, pointer) = match (event, state.grip) {
            (Event::Mouse(mouse::Event::CursorMoved { position }), Grip::Held(hold)) => {
                (Grip::Held(hold), Some(position.y))
            }
            // Without the focus, the window does not always get the release.
            (
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                | Event::Window(window::Event::Unfocused),
                Grip::Held(_),
            ) => (over.map_or(Grip::Free, |_| Grip::Over), None),
            (_, Grip::Held(_)) => return false,
            (Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)), _)
                if let Some(point) = over
                    && !self
                        .list_area(state, bounds)
                        .is_some_and(|(area, _)| area.contains(point)) =>
            {
                (Grip::Held(bar.hold(point)), Some(point.y))
            }
            (Event::Mouse(mouse::Event::CursorMoved { .. }), _) if over.is_some() => {
                self.hover(state, bounds, None, shell);
                (Grip::Over, None)
            }
            (Event::Mouse(mouse::Event::CursorMoved { .. } | mouse::Event::CursorLeft), _) => {
                if state.grip == Grip::Over {
                    state.grip = Grip::Free;
                    shell.request_redraw();
                }
                return false;
            }
            _ => return false,
        };
        state.grip = grip;
        if let (Grip::Held(hold), Some(pointer)) = (grip, pointer) {
            state.scroll = bar.scroll(pointer, hold);
            self.editor.keep_place(state.place(self.editor));
            shell.capture_event();
        }
        shell.request_redraw();
        true
    }

    fn draw_scroll_bar(&self, state: &State, renderer: &mut Renderer, bounds: Rectangle) {
        let Some(bar) = state.scroll_bar(bounds) else {
            return;
        };
        renderer.with_layer(bounds, |renderer| {
            renderer.fill_quad(
                Quad {
                    bounds: bar.handle,
                    border: border::rounded(bar.handle.width / 2.0),
                    ..Quad::default()
                },
                style::scroll_handle(self.colors.ink, state.grip != Grip::Free),
            );
        });
    }

    fn report_view(&self, state: &mut State, shell: &mut Shell<'_, Message>) {
        if let Some(on_view) = &self.on_view {
            let top = state.top_line();
            if state.reported_top != Some(top) {
                state.reported_top = Some(top);
                shell.publish(on_view(top));
            }
        }
    }

    /// A window that opens below the pointer also reports a position. No person pointed at the
    /// text then, so the first position starts no hover.
    fn point_at(
        &self,
        state: &mut State,
        bounds: Rectangle,
        point: Option<Point>,
        shell: &mut Shell<'_, Message>,
    ) {
        let before = mem::replace(&mut state.pointer, point);
        if point.is_none() || before.is_some_and(|before| point != Some(before)) {
            self.hover(state, bounds, point, shell);
        }
    }

    fn hover(
        &self,
        state: &mut State,
        bounds: Rectangle,
        point: Option<Point>,
        shell: &mut Shell<'_, Message>,
    ) {
        let over_gutter =
            point.is_some_and(|point| bounds.contains(point) && point.x < bounds.x + state.gutter);
        if over_gutter != state.gutter_hover {
            state.gutter_hover = over_gutter;
            shell.request_redraw();
        }
        let over_offer = point.is_some_and(|point| self.is_offer(state, bounds, point));
        if over_offer != state.offer_hover {
            state.offer_hover = over_offer;
            shell.request_redraw();
        }
        if self.on_hover.is_none() {
            return;
        }
        let target = point
            .filter(|_| !over_offer)
            .and_then(|point| self.text_at(state, bounds, point));
        if state.hover.map(|hover| hover.position) == target {
            return;
        }
        self.end_hover(state, shell);
        if let Some(position) = target {
            let since = Instant::now();
            state.hover = Some(Hover {
                position,
                since,
                reported: false,
            });
            shell.request_redraw_at(since + HOVER_DELAY);
        }
    }

    fn end_hover(&self, state: &mut State, shell: &mut Shell<'_, Message>) {
        if let Some(hover) = state.hover.take()
            && hover.reported
            && let Some(on_hover) = &self.on_hover
        {
            shell.publish(on_hover(None));
        }
    }

    fn redraw(
        &self,
        state: &mut State,
        bounds: Rectangle,
        now: Instant,
        shell: &mut Shell<'_, Message>,
    ) {
        if let Some(focus) = &mut state.focus
            && focus.window_focused
        {
            focus.now = now;
            let elapsed = now.saturating_duration_since(focus.since);
            let blinks = elapsed.as_millis() / BLINK.as_millis() + 1;
            let next = BLINK * u32::try_from(blinks).unwrap_or(u32::MAX);
            shell.request_redraw_at(focus.since + next);
            if !self.takes_commands() {
                shell.request_input_method(&self.input_method(state, bounds));
            }
        }
        if state.wrap_part(self.editor, self.colors) {
            shell.request_redraw();
        }
        self.report_hover(state, now, shell);
        if let Some(next) = state.note_moves(self.remote_cursors, now) {
            shell.request_redraw_at(next);
        }
    }

    fn report_hover(&self, state: &mut State, now: Instant, shell: &mut Shell<'_, Message>) {
        let Some(on_hover) = &self.on_hover else {
            return;
        };
        if let Some(hover) = &mut state.hover
            && !hover.reported
        {
            if now.saturating_duration_since(hover.since) >= HOVER_DELAY {
                hover.reported = true;
                shell.publish(on_hover(Some(hover.position)));
            } else {
                shell.request_redraw_at(hover.since + HOVER_DELAY);
            }
        }
    }

    fn draw_tooltip(
        &self,
        state: &State,
        renderer: &mut Renderer,
        bounds: Rectangle,
        tooltip: &Tooltip,
    ) {
        let origin = state.origin(bounds);
        let caret = state.layout.caret(tooltip.position);
        let anchor = Rectangle::new(
            Point::new(origin.x + caret.x, origin.y + caret.y),
            Size::new(CARET_WIDTH, caret.height),
        );
        if !bounds.intersects(&anchor) {
            return;
        }
        let font = if tooltip.code { font::MONO } else { font::UI };
        let width = TOOLTIP_WIDTH - 2.0 * TOOLTIP_PADDING;
        let measured = |words: &str, font: iced::Font| {
            Paragraph::with_text(small_text(
                words,
                font,
                Size::new(width, f32::INFINITY),
                text::Wrapping::WordOrGlyph,
            ))
            .min_bounds()
        };
        let text_size = measured(&tooltip.text, font);
        let docs_size = tooltip.docs.as_deref().map(|docs| measured(docs, font::UI));
        let docs_top = text_size.height + TOOLTIP_PADDING;
        let size = Size::new(
            docs_size.map_or(text_size.width, |docs| docs.width.max(text_size.width))
                + 2.0 * TOOLTIP_PADDING,
            docs_size.map_or(text_size.height, |docs| docs_top + docs.height)
                + 2.0 * TOOLTIP_PADDING,
        );
        let placed = tooltip_bounds(anchor, size, bounds);
        renderer.with_layer(bounds, |renderer| {
            fill_box(renderer, placed, self.colors);
            renderer.fill_text(
                small_text(
                    tooltip.text.clone(),
                    font,
                    Size::new(width, bounds.height),
                    text::Wrapping::WordOrGlyph,
                ),
                Point::new(placed.x + TOOLTIP_PADDING, placed.y + TOOLTIP_PADDING),
                self.colors.ink,
                bounds,
            );
            if let Some(docs) = &tooltip.docs {
                renderer.fill_text(
                    small_text(
                        docs.clone(),
                        font::UI,
                        Size::new(width, bounds.height),
                        text::Wrapping::WordOrGlyph,
                    ),
                    Point::new(
                        placed.x + TOOLTIP_PADDING,
                        placed.y + TOOLTIP_PADDING + docs_top,
                    ),
                    self.colors.ink,
                    bounds,
                );
            }
        });
    }

    fn offer_area(&self, state: &State, bounds: Rectangle) -> Option<Rectangle> {
        let offer = self.offer.as_ref()?;
        let origin = state.origin(bounds);
        let head = self.editor.document().selection().primary().head;
        let caret = state.layout.caret(head);
        let anchor = Rectangle::new(
            Point::new(origin.x + caret.x, origin.y + caret.y),
            Size::new(CARET_WIDTH, caret.height),
        );
        let width = words_width(&offer.words)
            + offer::KEYS_GAP
            + words_width(&offer.keys)
            + 2.0 * offer::PADDING;
        offer::place(anchor, width.ceil(), bounds)
    }

    fn is_offer(&self, state: &State, bounds: Rectangle, point: Point) -> bool {
        self.offer_area(state, bounds)
            .is_some_and(|area| area.contains(point))
    }

    fn take_offer(
        &self,
        state: &State,
        bounds: Rectangle,
        point: Point,
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        if !self.is_offer(state, bounds, point) {
            return false;
        }
        if let Some(on_complete) = &self.on_complete {
            shell.publish(on_complete(CompletionEvent::Correct));
        }
        shell.capture_event();
        true
    }

    fn draw_offer(&self, state: &State, renderer: &mut Renderer, bounds: Rectangle) {
        let (Some(offer), Some(area)) = (&self.offer, self.offer_area(state, bounds)) else {
            return;
        };
        let colors = self.colors;
        let top = area.y + (area.height - TOOLTIP_TEXT_SIZE * LINE_HEIGHT) / 2.0;
        let keys_width = words_width(&offer.keys);
        renderer.with_layer(bounds, |renderer| {
            fill_box(renderer, area, colors);
            if state.offer_hover {
                renderer.fill_quad(
                    Quad {
                        bounds: area.shrink(1.0),
                        border: Border {
                            radius: 5.0.into(),
                            ..Border::default()
                        },
                        ..Quad::default()
                    },
                    colors.hover,
                );
            }
            let words = [
                (&offer.words, area.x + offer::PADDING, colors.ink),
                (
                    &offer.keys,
                    area.x + area.width - offer::PADDING - keys_width,
                    colors.ink_muted,
                ),
            ];
            for (words, x, color) in words {
                renderer.fill_text(
                    small_text(
                        words.clone(),
                        font::UI,
                        Size::new(area.width, area.height),
                        text::Wrapping::None,
                    ),
                    Point::new(x, top),
                    color,
                    area,
                );
            }
        });
    }

    fn draw_hint(&self, state: &State, renderer: &mut Renderer, bounds: Rectangle, hint: &Hint) {
        let origin = state.origin(bounds);
        let line = state.layout.caret(hint.line);
        let start = state.layout.caret(hint.start);
        let left = if (start.y - line.y).abs() < 1.0 {
            start
        } else {
            line
        };
        let anchor = Rectangle::new(
            Point::new(origin.x + left.x, origin.y + line.y),
            Size::new(CARET_WIDTH, line.height),
        );
        if !bounds.intersects(&anchor) {
            return;
        }
        let width = HINT_WIDTH.min(bounds.width) - 2.0 * TOOLTIP_PADDING;
        let measured = |content: &str, font: iced::Font| {
            Paragraph::with_text(small_text(
                content,
                font,
                Size::new(width, f32::INFINITY),
                text::Wrapping::WordOrGlyph,
            ))
            .min_bounds()
        };
        let cell = measured("0", font::MONO);
        let columns = (1..MOST_COLUMNS)
            .take_while(|count| column(*count) * cell.width <= width)
            .count();
        let cells = hint::places(&hint.parts, columns);
        let rows = cells.last().map_or(1, |(row, _)| row + 1);
        let used =
            hint.parts.iter().zip(&cells).map(|(part, (_, at))| {
                column(at + part.text.trim_end().chars().count()) * cell.width
            });
        let mut size = Size::new(used.fold(0.0, f32::max), column(rows) * cell.height);
        let mut lines = Vec::new();
        for (words, font, color) in [
            (&hint.values, font::MONO, self.colors.accent),
            (&hint.docs, font::UI, self.colors.ink),
        ] {
            let Some(words) = words else { continue };
            let needs = measured(words, font);
            size.width = size.width.max(needs.width);
            size.height += TOOLTIP_GAP;
            lines.push((words, font, color, size.height));
            size.height += needs.height;
        }
        let size = Size::new(
            size.width.min(width) + 2.0 * TOOLTIP_PADDING,
            size.height + 2.0 * TOOLTIP_PADDING,
        );
        let placed = tooltip_bounds(anchor, size, bounds);
        let corner = Point::new(placed.x + TOOLTIP_PADDING, placed.y + TOOLTIP_PADDING);
        renderer.with_layer(bounds, |renderer| {
            fill_box(renderer, placed, self.colors);
            for (part, (row, at)) in hint.parts.iter().zip(cells) {
                let place = Point::new(
                    corner.x + column(at) * cell.width,
                    corner.y + column(row) * cell.height,
                );
                let words = part.text.trim_end_matches([' ', ',']);
                if part.current {
                    renderer.fill_quad(
                        Quad {
                            bounds: Rectangle::new(
                                Point::new(place.x - HINT_MARK, place.y),
                                Size::new(
                                    column(words.chars().count()) * cell.width + 2.0 * HINT_MARK,
                                    cell.height,
                                ),
                            ),
                            border: Border {
                                radius: 3.0.into(),
                                ..Border::default()
                            },
                            ..Quad::default()
                        },
                        self.colors.accent_soft,
                    );
                }
                let color = if part.current {
                    self.colors.ink
                } else {
                    self.colors.ink_muted
                };
                let line = Size::new(f32::INFINITY, cell.height);
                let words = small_text(part.text.clone(), font::MONO, line, text::Wrapping::None);
                renderer.fill_text(words, place, color, bounds);
            }
            for (words, font, color, top) in lines {
                let area = Size::new(width, bounds.height);
                let words = small_text(words.clone(), font, area, text::Wrapping::WordOrGlyph);
                renderer.fill_text(words, Point::new(corner.x, corner.y + top), color, bounds);
            }
        });
    }

    fn input_method(&self, state: &State, bounds: Rectangle) -> InputMethod<&'static str> {
        let caret = state
            .layout
            .caret(self.editor.document().selection().primary().head);
        let origin = state.origin(bounds);
        InputMethod::Enabled {
            cursor: Rectangle::new(
                Point::new(origin.x + caret.x, origin.y + caret.y),
                Size::new(1.0, caret.height),
            ),
            purpose: input_method::Purpose::Normal,
            preedit: None,
        }
    }

    fn run(
        &self,
        command: Command,
        state: &mut State,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let action = match command {
            Command::Act(action) => action,
            Command::Vertical { rows, extend } => self.vertical(state, rows * row_height(), extend),
            Command::Page { down, extend } => {
                let page = (state.viewport.height - row_height()).max(row_height());
                let delta = if down { page } else { -page };
                let action = self.vertical(state, delta, extend);
                state.scroll_by(delta);
                self.editor.keep_place(state.place(self.editor));
                action
            }
            Command::Copy | Command::Cut => {
                let text = self.editor.selected_text();
                if text.is_empty() {
                    return;
                }
                clipboard.write(clipboard::Kind::Standard, text);
                if command == Command::Copy {
                    return;
                }
                Action::Delete(Deletion::Backward)
            }
            Command::Paste => {
                let text = clipboard
                    .read(clipboard::Kind::Standard)
                    .filter(|text| !text.is_empty());
                let Some(text) = text else {
                    if let Some(on_other_paste) = &self.on_other_paste {
                        shell.publish(on_other_paste());
                    }
                    return;
                };
                Action::Paste(text)
            }
        };
        shell.publish((self.on_action)(action));
    }

    fn vertical(&self, state: &State, delta: f32, extend: bool) -> Action {
        let selection = self.editor.document().selection();
        if selection.ranges().len() > 1 {
            let heads = selection
                .ranges()
                .iter()
                .map(|range| self.snap(state.layout.vertical(range.head, None, delta).0))
                .collect();
            return Action::MoveEach { heads, extend };
        }
        let head = selection.primary().head;
        let (position, goal) = state.layout.vertical(head, self.editor.goal(), delta);
        Action::MoveTo {
            position: self.snap(position),
            extend,
            goal: Some(goal),
        }
    }
}

fn vim_key(
    key: &Key,
    physical_key: Physical,
    modifiers: keyboard::Modifiers,
    text: Option<&str>,
) -> Option<VimKey> {
    match key {
        Key::Named(Named::Escape) => return Some(VimKey::Escape),
        Key::Named(Named::Enter) => return Some(VimKey::Enter),
        Key::Named(Named::Backspace) => return Some(VimKey::Backspace),
        Key::Named(Named::Delete) => {
            return Some(VimKey::Character {
                typed: 'x',
                latin: 'x',
            });
        }
        _ => {}
    }
    let physical = key.to_latin(physical_key);
    if modifiers.control() && !modifiers.alt() {
        return match physical {
            Some('r') if !modifiers.shift() => Some(VimKey::Redo),
            Some('[') if !modifiers.shift() => Some(VimKey::Escape),
            _ => None,
        };
    }
    if (modifiers.command() && !modifiers.alt())
        || adds_next_place(physical, modifiers)
        || is_key_of_the_app(physical, modifiers)
    {
        return None;
    }
    let typed = text?.chars().next().filter(|typed| !typed.is_control())?;
    let latin = match physical {
        _ if typed.is_ascii() => typed,
        Some(latin) if modifiers.shift() => latin.to_ascii_uppercase(),
        Some(latin) => latin,
        None => typed,
    };
    Some(VimKey::Character { typed, latin })
}

/// The app uses these keys, thus the editor does not.
fn is_key_of_the_app(letter: Option<char>, modifiers: keyboard::Modifiers) -> bool {
    use keyboard::Modifiers;

    if cfg!(target_os = "macos") {
        return match letter.map(|letter| letter.to_ascii_lowercase()) {
            Some('f') => modifiers == Modifiers::ALT | Modifiers::SHIFT,
            Some('x') => modifiers == Modifiers::LOGO | Modifiers::SHIFT,
            _ => false,
        };
    }
    modifiers.alt()
        && !modifiers.control()
        && letter.is_some_and(|letter| letter.is_ascii_digit() || modifiers.shift())
}

fn adds_next_place(letter: Option<char>, modifiers: keyboard::Modifiers) -> bool {
    if cfg!(target_os = "macos") {
        letter == Some('g') && modifiers == keyboard::Modifiers::CTRL
    } else {
        letter == Some('j') && modifiers == keyboard::Modifiers::ALT
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Command {
    Act(Action),
    Vertical { rows: f32, extend: bool },
    Page { down: bool, extend: bool },
    Copy,
    Cut,
    Paste,
}

fn command(
    key: &Key,
    physical_key: Physical,
    modifiers: keyboard::Modifiers,
    text: Option<&str>,
) -> Option<Command> {
    let extend = modifiers.shift();
    let letter = key.to_latin(physical_key);
    if adds_next_place(letter, modifiers) {
        return Some(Command::Act(Action::SelectNext));
    }
    if is_key_of_the_app(letter, modifiers) {
        return None;
    }
    if modifiers.command() {
        let shortcut = match letter {
            Some('a') => Some(Command::Act(Action::SelectAll)),
            Some('b') if !extend => Some(Command::Act(Action::Surround(Emphasis::Strong))),
            Some('i') if !extend => Some(Command::Act(Action::Surround(Emphasis::Emph))),
            Some('/') => Some(Command::Act(Action::Comment(COMMENT.to_owned()))),
            Some('d') if !modifiers.alt() => Some(Command::Act(Action::Duplicate)),
            Some('l') if extend => Some(Command::Act(Action::SelectEvery)),
            Some('c') => Some(Command::Copy),
            Some('x') => Some(Command::Cut),
            Some('v') if !modifiers.alt() => Some(Command::Paste),
            Some('z') if extend => Some(Command::Act(Action::Redo)),
            Some('z') => Some(Command::Act(Action::Undo)),
            Some('y') => Some(Command::Act(Action::Redo)),
            _ => None,
        };
        if shortcut.is_some() {
            return shortcut;
        }
    }
    let jump = modifiers.jump();
    let line = modifiers.macos_command();
    let step = |motion| Some(Command::Act(Action::Move { motion, extend }));
    let deletion = |to_end, word, single| {
        Some(Command::Act(Action::Delete(if line {
            to_end
        } else if jump {
            word
        } else {
            single
        })))
    };
    let cursor_line = modifiers.command() && modifiers.alt();
    match key {
        Key::Named(Named::ArrowUp) if cursor_line => {
            Some(Command::Act(Action::AddCursorLine { down: false }))
        }
        Key::Named(Named::ArrowDown) if cursor_line => {
            Some(Command::Act(Action::AddCursorLine { down: true }))
        }
        Key::Named(Named::ArrowUp) if modifiers.alt() && !modifiers.command() => {
            Some(Command::Act(Action::MoveLines { down: false }))
        }
        Key::Named(Named::ArrowDown) if modifiers.alt() && !modifiers.command() => {
            Some(Command::Act(Action::MoveLines { down: true }))
        }
        Key::Named(Named::Enter) => Some(Command::Act(Action::Newline)),
        // The window uses these keys to change the tab.
        Key::Named(Named::Tab) if modifiers.control() => None,
        Key::Named(Named::Tab) => Some(Command::Act(Action::Indent { out: extend })),
        Key::Named(Named::Backspace) => deletion(
            Deletion::LineBackward,
            Deletion::WordBackward,
            Deletion::Backward,
        ),
        Key::Named(Named::Delete) => deletion(
            Deletion::LineForward,
            Deletion::WordForward,
            Deletion::Forward,
        ),
        Key::Named(Named::ArrowLeft) if line => step(Motion::LineStart),
        Key::Named(Named::ArrowRight) if line => step(Motion::LineEnd),
        Key::Named(Named::ArrowLeft) => step(if jump { Motion::WordLeft } else { Motion::Left }),
        Key::Named(Named::ArrowRight) => step(if jump {
            Motion::WordRight
        } else {
            Motion::Right
        }),
        Key::Named(Named::ArrowUp) if line => step(Motion::DocumentStart),
        Key::Named(Named::ArrowDown) if line => step(Motion::DocumentEnd),
        Key::Named(Named::ArrowUp) => Some(Command::Vertical { rows: -1.0, extend }),
        Key::Named(Named::ArrowDown) => Some(Command::Vertical { rows: 1.0, extend }),
        Key::Named(Named::Home) if modifiers.command() => step(Motion::DocumentStart),
        Key::Named(Named::End) if modifiers.command() => step(Motion::DocumentEnd),
        Key::Named(Named::Home) => step(Motion::LineStart),
        Key::Named(Named::End) => step(Motion::LineEnd),
        Key::Named(Named::PageUp) => Some(Command::Page {
            down: false,
            extend,
        }),
        Key::Named(Named::PageDown) => Some(Command::Page { down: true, extend }),
        _ => {
            let text = text?;
            let shortcut_only = modifiers.command() && !modifiers.alt();
            if shortcut_only || text.is_empty() || text.chars().any(char::is_control) {
                return None;
            }
            Some(Command::Act(Action::Insert(text.to_owned())))
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Hover {
    position: Position,
    since: Instant,
    reported: bool,
}

fn column(count: usize) -> f32 {
    f32::from(u16::try_from(count).unwrap_or(u16::MAX))
}

fn tooltip_bounds(anchor: Rectangle, size: Size, bounds: Rectangle) -> Rectangle {
    let above = anchor.y - TOOLTIP_GAP - size.height;
    let y = if above >= bounds.y {
        above
    } else {
        anchor.y + anchor.height + TOOLTIP_GAP
    };
    let x = anchor
        .x
        .min(bounds.x + bounds.width - size.width)
        .max(bounds.x);
    Rectangle::new(Point::new(x, y), size)
}

#[derive(Debug, Clone, Copy)]
struct Focus {
    since: Instant,
    now: Instant,
    window_focused: bool,
}

impl Focus {
    fn new() -> Self {
        let now = Instant::now();
        Self {
            since: now,
            now,
            window_focused: true,
        }
    }

    fn caret_visible(&self) -> bool {
        let elapsed = self.now.saturating_duration_since(self.since).as_millis();
        self.window_focused && (elapsed / BLINK.as_millis()).is_multiple_of(2)
    }
}

#[derive(Debug, Clone, Copy)]
struct Moved {
    id: u64,
    moves: u64,
    since: Instant,
    recent: bool,
}

/// The layout of a file that is not in the editor now. With it, the file shows again at
/// once.
#[derive(Debug)]
struct Earlier {
    editor: u64,
    layout: Layout,
    highlighter: Highlighter,
}

#[derive(Debug, Default)]
struct State {
    moved: Vec<Moved>,
    layout: Layout,
    highlighter: Highlighter,
    /// The files that were in the editor before, the last one first.
    earlier: Vec<Earlier>,
    scroll: f32,
    gutter: f32,
    gutter_digits: usize,
    viewport: Size,
    focus: Option<Focus>,
    last_click: Option<mouse::Click>,
    dragging: bool,
    modifiers: keyboard::Modifiers,
    revealed: Option<(u64, u64)>,
    editor: Option<u64>,
    width: f32,
    /// The last position of the pointer in the window.
    pointer: Option<Point>,
    hover: Option<Hover>,
    /// The parts that a person can fold. The search for them goes through the full text, so
    /// it waits until something needs them.
    regions: OnceCell<Vec<fold::Region>>,
    regions_of: Option<(u64, u64)>,
    gutter_hover: bool,
    offer_hover: bool,
    grip: Grip,
    reported_top: Option<usize>,
    scrolled: Option<u64>,
}

impl State {
    fn regions(&self) -> &[fold::Region] {
        self.regions.get_or_init(|| self.highlighter.regions())
    }

    fn change_file(&mut self, editor: u64) {
        let known = self.earlier.iter().position(|file| file.editor == editor);
        let next = known.map(|index| self.earlier.remove(index));
        let (layout, highlighter) =
            next.map_or_else(Default::default, |file| (file.layout, file.highlighter));
        let layout = std::mem::replace(&mut self.layout, layout);
        let highlighter = std::mem::replace(&mut self.highlighter, highlighter);
        if let Some(editor) = self.editor {
            self.earlier.insert(
                0,
                Earlier {
                    editor,
                    layout,
                    highlighter,
                },
            );
        }
        let mut text = 0;
        self.earlier.truncate(MOST_EARLIER);
        self.earlier.retain(|file| {
            text += file.layout.text_len();
            text <= MOST_EARLIER_TEXT
        });
    }

    fn note_moves(&mut self, cursors: &[RemoteCursor], now: Instant) -> Option<Instant> {
        self.moved = cursors
            .iter()
            .map(|cursor| {
                let since = self
                    .moved
                    .iter()
                    .find(|moved| moved.id == cursor.id && moved.moves == cursor.moves)
                    .map_or(now, |moved| moved.since);
                Moved {
                    id: cursor.id,
                    moves: cursor.moves,
                    since,
                    recent: now.saturating_duration_since(since) < LABEL_SHOWN,
                }
            })
            .collect();
        self.moved
            .iter()
            .filter(|moved| moved.recent)
            .map(|moved| moved.since + LABEL_SHOWN)
            .min()
    }

    fn shows_name_of(&self, cursor: &RemoteCursor) -> bool {
        self.moved
            .iter()
            .find(|moved| moved.id == cursor.id && moved.moves == cursor.moves)
            .is_none_or(|moved| moved.recent)
    }

    fn origin(&self, bounds: Rectangle) -> Point {
        Point::new(bounds.x + self.gutter, bounds.y + PADDING_TOP - self.scroll)
    }

    fn to_content(&self, bounds: Rectangle, point: Point) -> Point {
        let origin = self.origin(bounds);
        Point::new(point.x - origin.x, point.y - origin.y)
    }

    fn max_scroll(&self) -> f32 {
        (self.layout.height() + PADDING_TOP + PADDING_BOTTOM - self.viewport.height).max(0.0)
    }

    fn scroll_bar(&self, bounds: Rectangle) -> Option<ScrollBar> {
        ScrollBar::new(bounds, self.scroll, self.max_scroll())
    }

    fn scroll_by(&mut self, delta: f32) {
        self.scroll = (self.scroll + delta).clamp(0.0, self.max_scroll());
    }

    fn update_gutter(&mut self, line_count: usize) {
        let digits = line_count.to_string().len().max(MIN_DIGITS);
        if digits != self.gutter_digits {
            let numbers = Paragraph::with_text(number_text("0".repeat(digits).as_str(), 0.0));
            self.gutter = GUTTER_LEFT + numbers.min_width() + GUTTER_GAP;
            self.gutter_digits = digits;
        }
    }

    fn top_line(&self) -> usize {
        let start = self.scroll - PADDING_TOP;
        self.layout
            .visible(start..start + self.viewport.height)
            .next()
            .map_or(0, |(index, _)| index)
    }

    fn place(&self, editor: &Editor) -> Place {
        let line = self.top_line();
        let start = self.scroll - PADDING_TOP;
        let below = self
            .layout
            .lines()
            .get(line)
            .map_or(0.0, |line| start - line.top);
        Place {
            line,
            below,
            revision: editor.local_revision(),
        }
    }

    fn go_to(&mut self, place: Place) {
        if let Some(line) = self.layout.lines().get(place.line) {
            let start = line.top + place.below.min(line.height);
            self.scroll = (start + PADDING_TOP).clamp(0.0, self.max_scroll());
        }
    }

    fn lay_out(
        &mut self,
        editor: &Editor,
        language: Option<Language>,
        colors: &Colors,
        width: f32,
    ) {
        let id = Some(editor.id());
        let is_other = self.editor != id;
        if is_other {
            self.change_file(editor.id());
        }
        if self.highlighter.language() != language {
            self.highlighter.set_language(language);
            self.regions_of = None;
        }
        let place = if is_other {
            self.editor = id;
            self.scroll = 0.0;
            let place = editor.place();
            self.revealed = place.map(|place| (editor.id(), place.revision));
            place
        } else if (self.width - width).abs() > f32::EPSILON {
            Some(self.place(editor))
        } else {
            None
        };
        self.width = width;
        self.layout
            .update(editor, &mut self.highlighter, colors, width);
        if let Some(place) = place {
            self.go_to(place);
        }
        self.reveal(editor, colors);
        self.wrap_screen(editor, colors);
    }

    /// Gives the lines in view the rows of the current width. The first line in view
    /// keeps its place.
    fn wrap_screen(&mut self, editor: &Editor, colors: &Colors) {
        if self.layout.is_wrapped() {
            return;
        }
        let place = self.place(editor);
        self.wrap_from(editor, colors, place.line);
        self.go_to(place);
    }

    fn wrap_from(&mut self, editor: &Editor, colors: &Colors, line: usize) {
        // The part of the first line above the view does not fill the view.
        let first = self
            .layout
            .lines()
            .get(line)
            .map_or(0.0, |line| line.height);
        let height = self.viewport.height + first;
        self.layout
            .wrap_screen(editor, &self.highlighter, colors, line, height);
    }

    /// Gives one more part of a long text the rows of the current width. Gives `true` if
    /// a part is left.
    fn wrap_part(&mut self, editor: &Editor, colors: &Colors) -> bool {
        if self.layout.is_wrapped() {
            return false;
        }
        self.wrap_screen(editor, colors);
        let place = self.place(editor);
        self.layout.wrap_part(editor, &self.highlighter, colors);
        self.go_to(place);
        !self.layout.is_wrapped()
    }

    fn scroll_to_line(&mut self, line: usize) {
        if let Some(top) = self.layout.lines().get(line).map(|line| line.top) {
            self.scroll = (top + PADDING_TOP).clamp(0.0, self.max_scroll());
        }
    }

    fn reveal(&mut self, editor: &Editor, colors: &Colors) {
        let head = editor.document().selection().primary().head;
        let key = (editor.id(), editor.local_revision());
        if self.revealed != Some(key) {
            self.revealed = Some(key);
            for _ in 0..MOST_REVEALS {
                let is_exact = self.layout.is_wrapped();
                self.show_caret(editor, colors, head);
                if is_exact {
                    break;
                }
                // Lines above the cursor can get other rows, which move the cursor.
                self.wrap_screen(editor, colors);
            }
        }
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
    }
}

impl State {
    fn show_caret(&mut self, editor: &Editor, colors: &Colors, head: Position) {
        let line = self.layout.line_index(head);
        self.layout
            .wrap_screen(editor, &self.highlighter, colors, line, row_height());
        let caret = self.layout.caret(head);
        let top = caret.y + PADDING_TOP - row_height();
        let bottom = caret.y + caret.height + PADDING_TOP + row_height();
        if top < self.scroll {
            self.scroll = top;
        } else if bottom > self.scroll + self.viewport.height {
            self.scroll = bottom - self.viewport.height;
        }
    }
}

impl operation::Focusable for State {
    fn is_focused(&self) -> bool {
        self.focus.is_some()
    }

    fn focus(&mut self) {
        self.focus = Some(Focus::new());
    }

    fn unfocus(&mut self) {
        self.focus = None;
    }
}

fn label_font(labels: Labels) -> iced::Font {
    match labels {
        Labels::Code => font::MONO,
        Labels::Words => font::UI,
    }
}

/// The list and the box of its detail have this width.
fn list_width(list: &CompletionList) -> f32 {
    if list.labels == Labels::Code {
        return complete::LIST_WIDTH;
    }
    let longest = list
        .items
        .iter()
        .map(|item| {
            Paragraph::with_text(small_text(
                item.label.as_str(),
                label_font(list.labels),
                Size::INFINITE,
                text::Wrapping::None,
            ))
            .min_width()
        })
        .fold(0.0, f32::max);
    let around = 2.0 * (complete::LIST_PADDING + TOOLTIP_PADDING);
    (longest + around)
        .ceil()
        .clamp(complete::SMALLEST_WIDTH, complete::LIST_WIDTH)
}

fn small_text<Content>(
    content: Content,
    font: iced::Font,
    bounds: Size,
    wrapping: text::Wrapping,
) -> Text<Content> {
    Text {
        content,
        bounds,
        size: Pixels(TOOLTIP_TEXT_SIZE),
        line_height: text::LineHeight::Relative(LINE_HEIGHT),
        font,
        align_x: text::Alignment::Left,
        align_y: Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping,
    }
}

fn words_width(words: &str) -> f32 {
    Paragraph::with_text(small_text(
        words,
        font::UI,
        Size::INFINITE,
        text::Wrapping::None,
    ))
    .min_width()
}

/// The places of the text that a name can use. All lengths start at the text.
struct LabelSpace {
    visible: std::ops::Range<f32>,
    right: f32,
    taken: Vec<Rectangle>,
}

impl LabelSpace {
    fn is_free(&self, layout: &Layout, label: Rectangle) -> bool {
        let rows = label.y..label.y + label.height;
        self.visible.start <= rows.start
            && rows.end <= self.visible.end
            && label.x + label.width <= self.right
            && layout.words_end(rows) <= label.x + 0.5
            && !self.is_taken(label)
    }

    fn is_taken(&self, label: Rectangle) -> bool {
        let label = label.shrink(0.5);
        self.taken.iter().any(|taken| taken.intersects(&label))
    }
}

/// The name is next to the cursor, above it, or below it, but only where there
/// are no words. If all these places have words, the initials are in the margin.
fn name_label(
    layout: &Layout,
    name: &str,
    caret: Rectangle,
    space: &LabelSpace,
) -> (String, Rectangle) {
    let size = label_size(name);
    let middle = |size: Size| caret.y + (caret.height - size.height) / 2.0;
    let x = (caret.x - CARET_WIDTH / 2.0).min(space.right - size.width);
    let free = [
        Point::new(caret.x + LABEL_GAP, middle(size)),
        Point::new(x, caret.y - size.height),
        Point::new(x, caret.y + caret.height),
    ]
    .map(|place| Rectangle::new(place, size))
    .into_iter()
    .find(|label| space.is_free(layout, *label));
    if let Some(label) = free {
        return (name.to_owned(), label);
    }
    let name = initials(name);
    let size = label_size(&name);
    let mut label = Rectangle::new(Point::new(space.right - size.width, middle(size)), size);
    while space.is_taken(label) {
        label.y += row_height();
    }
    (name, label)
}

fn label_size(name: &str) -> Size {
    let paragraph = Paragraph::with_text(small_label(name));
    Size::new(
        paragraph.min_width() + 2.0 * LABEL_PADDING,
        paragraph.min_height() + 2.0 * LABEL_PADDING,
    )
}

fn small_label<Content>(content: Content) -> Text<Content> {
    Text {
        content,
        bounds: Size::new(f32::INFINITY, f32::INFINITY),
        size: Pixels(LABEL_TEXT_SIZE),
        line_height: text::LineHeight::Relative(1.2),
        font: font::UI,
        align_x: text::Alignment::Left,
        align_y: Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    }
}

fn fill_box(renderer: &mut Renderer, bounds: Rectangle, colors: &Colors) {
    renderer.fill_quad(
        Quad {
            bounds,
            border: Border {
                color: colors.rule,
                width: 1.0,
                radius: 6.0.into(),
            },
            ..Quad::default()
        },
        colors.raised,
    );
}

fn fold_mark(state: &State, origin: Point, header: usize) -> Option<Rectangle> {
    let line = state
        .layout
        .lines()
        .get(header)
        .filter(|line| !line.hidden)?;
    let caret = state.layout.caret(Position::new(line.start + line.len));
    Some(Rectangle::new(
        Point::new(
            origin.x + caret.x + FOLD_MARK_GAP,
            origin.y + caret.y + FOLD_MARK_INSET,
        ),
        Size::new(FOLD_MARK_WIDTH, caret.height - 2.0 * FOLD_MARK_INSET),
    ))
}

fn fold_key(physical_key: Physical, modifiers: keyboard::Modifiers) -> Option<bool> {
    if !modifiers.command() || !(modifiers.shift() || modifiers.alt()) {
        return None;
    }
    match physical_key {
        Physical::Code(keyboard::key::Code::BracketLeft) => Some(true),
        Physical::Code(keyboard::key::Code::BracketRight) => Some(false),
        _ => None,
    }
}

fn icon_text(symbol: Icon) -> Text<String> {
    Text {
        content: symbol.unicode().to_string(),
        bounds: Size::new(FOLD_ICON_SIZE, FOLD_ICON_SIZE),
        size: Pixels(FOLD_ICON_SIZE),
        line_height: text::LineHeight::Relative(1.0),
        font: font::ICONS,
        align_x: text::Alignment::Left,
        align_y: Vertical::Top,
        shaping: text::Shaping::Basic,
        wrapping: text::Wrapping::None,
    }
}

fn number_text<Content>(content: Content, width: f32) -> Text<Content> {
    Text {
        content,
        bounds: Size::new(width, row_height()),
        size: Pixels(TEXT_SIZE),
        line_height: text::LineHeight::Relative(LINE_HEIGHT),
        font: font::MONO,
        align_x: text::Alignment::Right,
        align_y: Vertical::Top,
        shaping: text::Shaping::Basic,
        wrapping: text::Wrapping::None,
    }
}

impl<Message> Widget<Message, Theme, Renderer> for EditorView<'_, Message> {
    fn tag(&self) -> widget::tree::Tag {
        widget::tree::Tag::of::<State>()
    }

    fn state(&self) -> widget::tree::State {
        widget::tree::State::new(State {
            focus: self.autofocus.then(Focus::new),
            ..State::default()
        })
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        _renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<State>();
        let size = limits.width(Length::Fill).height(Length::Fill).max();
        state.viewport = size;
        if self.has_line_numbers {
            state.update_gutter(self.editor.document().buffer().line_count());
        } else {
            state.gutter = GUTTER_LEFT;
        }
        let width = (size.width - state.gutter - PADDING_RIGHT).max(MIN_TEXT_WIDTH);
        state.lay_out(self.editor, self.language, self.colors, width);
        let version = Some((self.editor.id(), self.editor.revision()));
        if state.regions_of != version {
            state.regions = OnceCell::new();
            state.regions_of = version;
        }
        if let Some((request, line)) = self.scroll_to
            && state.scrolled != Some(request)
        {
            state.scrolled = Some(request);
            state.scroll_to_line(line);
            state.wrap_screen(self.editor, self.colors);
        }
        self.editor.keep_place(state.place(self.editor));
        layout::Node::new(size)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        _theme: &Theme,
        _style: &renderer::Style,
        layout: layout::Layout<'_>,
        _cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_ref::<State>();
        let bounds = layout.bounds();
        let colors = self.colors;
        renderer.fill_quad(
            Quad {
                bounds,
                ..Quad::default()
            },
            colors.page,
        );
        renderer.with_layer(bounds, |renderer| {
            let origin = state.origin(bounds);
            let offset = Vector::new(origin.x, origin.y);
            let visible =
                (state.scroll - PADDING_TOP)..(state.scroll - PADDING_TOP + bounds.height);
            let selection = self.editor.document().selection();
            let current = state.layout.line_index(selection.primary().head);
            if let Some(line) = state.layout.lines().get(current) {
                renderer.fill_quad(
                    Quad {
                        bounds: Rectangle::new(
                            Point::new(bounds.x, origin.y + line.top),
                            Size::new(bounds.width, line.height),
                        ),
                        ..Quad::default()
                    },
                    colors.editor.current_line,
                );
            }
            self.draw_matches(state, renderer, offset, &visible);
            self.draw_suggestion_tints(state, renderer, offset, &visible);
            self.draw_remote_tints(state, renderer, offset, &visible);
            for range in selection.ranges().iter().filter(|range| !range.is_empty()) {
                for row in state.layout.selection(range.start()..range.end()) {
                    if row.y + row.height < visible.start || row.y > visible.end {
                        continue;
                    }
                    renderer.fill_quad(
                        Quad {
                            bounds: row + offset,
                            border: Border {
                                radius: SELECTION_RADIUS.into(),
                                ..Border::default()
                            },
                            ..Quad::default()
                        },
                        colors.editor.selection,
                    );
                }
            }
            for (_, line) in state.layout.visible(visible.clone()) {
                renderer.fill_paragraph(
                    &line.paragraph,
                    Point::new(origin.x, origin.y + line.top),
                    colors.ink,
                    bounds,
                );
            }
            if self.has_line_numbers {
                self.draw_line_numbers(state, renderer, bounds, &visible);
                self.draw_folds(state, renderer, bounds, &visible);
            }
            self.draw_line_notes(state, renderer, bounds, &visible);
            self.draw_marks(state, renderer, origin, &visible);
            renderer.with_layer(bounds, |renderer| {
                self.draw_suggestion_lines(state, renderer, origin, &visible);
            });
            self.draw_remote_carets(state, renderer, bounds, &visible);
            let visible = state.focus.is_some_and(|focus| focus.caret_visible());
            let vim = self.vim.filter(|vim| vim.mode() != VimMode::Insert);
            if let Some(vim) = vim {
                if state.focus.is_some_and(|focus| focus.window_focused) {
                    self.draw_vim_cursor(vim, state, renderer, origin);
                }
            } else if visible {
                self.draw_carets(state, renderer, origin);
            }
        });
        self.draw_scroll_bar(state, renderer, bounds);
        if let Some(tooltip) = self.tooltip {
            self.draw_tooltip(state, renderer, bounds, tooltip);
        } else if let Some(hint) = self.hint
            && state.focus.is_some()
            && !self.takes_commands()
        {
            self.draw_hint(state, renderer, bounds, hint);
        }
        self.draw_offer(state, renderer, bounds);
        self.draw_completions(state, renderer, bounds);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: layout::Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) {
        let state = tree.state.downcast_mut::<State>();
        let bounds = layout.bounds();
        if matches!(
            event,
            Event::Keyboard(keyboard::Event::KeyPressed { .. })
                | Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::WheelScrolled { .. })
        ) {
            self.end_hover(state, shell);
        }
        if self.scroll_bar(state, bounds, event, cursor, shell) {
            self.report_view(state, shell);
            return;
        }
        match event {
            Event::Window(window::Event::Unfocused) => {
                if let Some(focus) = &mut state.focus {
                    focus.window_focused = false;
                }
            }
            Event::Window(window::Event::Focused) => {
                if let Some(focus) = &mut state.focus {
                    focus.window_focused = true;
                    focus.since = Instant::now();
                    shell.request_redraw();
                }
            }
            Event::Window(window::Event::RedrawRequested(now)) => {
                self.redraw(state, bounds, *now, shell);
            }
            Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
                state.modifiers = *modifiers;
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let point = cursor.position_over(bounds);
                if !point.is_some_and(|point| self.choose(state, bounds, point, shell)) {
                    self.press(state, bounds, point, shell);
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right))
                if let Some(point) = cursor.position_over(bounds) =>
            {
                self.right_press(state, bounds, point, shell);
            }
            _ if state.focus.is_some()
                && let Some(on_menu) = &self.on_menu
                && is_menu_key(event) =>
            {
                shell.publish(on_menu());
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) if state.dragging => {
                let target = self.snap(state.layout.hit(state.to_content(bounds, *position)));
                shell.publish((self.on_action)(Action::MoveTo {
                    position: target,
                    extend: true,
                    goal: None,
                }));
            }
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                self.point_at(state, bounds, Some(*position), shell);
            }
            Event::Mouse(mouse::Event::CursorLeft) => self.point_at(state, bounds, None, shell),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                state.dragging = false;
            }
            Event::Mouse(mouse::Event::WheelScrolled { delta }) if cursor.is_over(bounds) => {
                let pixels = match delta {
                    mouse::ScrollDelta::Lines { y, .. } => -y * WHEEL_LINES * row_height(),
                    mouse::ScrollDelta::Pixels { y, .. } => -y,
                };
                state.scroll_by(pixels);
                self.editor.keep_place(state.place(self.editor));
                shell.request_redraw();
                shell.capture_event();
            }
            Event::InputMethod(input_method::Event::Commit(text))
                if state.focus.is_some() && !self.takes_commands() =>
            {
                shell.publish((self.on_action)(Action::Insert(text.clone())));
                shell.capture_event();
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                physical_key,
                modifiers,
                text,
                ..
            }) if state.focus.is_some() => {
                self.key(
                    state,
                    (key, *physical_key, *modifiers, text.as_deref()),
                    clipboard,
                    shell,
                );
            }
            _ => {}
        }
        self.report_view(state, shell);
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: layout::Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        let state = tree.state.downcast_ref::<State>();
        if state.grip != Grip::Free {
            return mouse::Interaction::default();
        }
        let bounds = layout.bounds();
        if let Some(point) = cursor.position_over(bounds)
            && self.is_offer(state, bounds, point)
        {
            return mouse::Interaction::Pointer;
        }
        match cursor.position_in(bounds) {
            Some(point) if point.x >= state.gutter => mouse::Interaction::Text,
            _ => mouse::Interaction::default(),
        }
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: layout::Layout<'_>,
        _renderer: &Renderer,
        operation: &mut dyn widget::Operation,
    ) {
        let state = tree.state.downcast_mut::<State>();
        if let (Some(offer), Some(area)) = (&self.offer, self.offer_area(state, layout.bounds())) {
            operation.text(None, area, &offer.words);
        }
        operation.focusable(self.id.as_ref(), layout.bounds(), state);
    }
}

impl<'a, Message: 'a> From<EditorView<'a, Message>> for Element<'a, Message, Theme, Renderer> {
    fn from(view: EditorView<'a, Message>) -> Self {
        Element::new(view)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use iced::keyboard::key::Code;
    use iced::keyboard::{Location, Modifiers};
    use iced_test::core::renderer::Headless;
    use iced_test::runtime::user_interface::{self, Cache, UserInterface};
    use iced_test::{Simulator, simulator};
    use presswork_ui::color::{DARK, LIGHT};

    use super::*;
    use crate::hint::HintPart;
    use crate::layout::tests::{SHAPED, load_fonts};

    fn actions(text: &str, interact: impl FnOnce(&mut Simulator<'_, Action>)) -> Vec<Action> {
        load_fonts();
        let editor = Editor::new(text);
        let mut ui = simulator(view(&editor, &LIGHT, |action| action).autofocus(true));
        interact(&mut ui);
        ui.into_messages().collect()
    }

    fn actions_on(
        editor: &Editor,
        interact: impl FnOnce(&mut Simulator<'_, Action>),
    ) -> Vec<Action> {
        load_fonts();
        let mut ui = simulator(view(editor, &LIGHT, |action| action).autofocus(true));
        interact(&mut ui);
        ui.into_messages().collect()
    }

    fn two_cursors(text: &str, second: usize) -> Editor {
        let mut editor = Editor::new(text);
        editor
            .perform(Action::AddCursor(Position::new(second)), Instant::now())
            .unwrap();
        editor
    }

    fn arrow(key: Named, code: Code, modifiers: Modifiers) -> Event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Named(key),
            modified_key: Key::Named(key),
            physical_key: Physical::Code(code),
            location: Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        })
    }

    #[test]
    fn a_return_to_an_earlier_file_shapes_no_text() {
        load_fonts();
        let (one, other) = (Editor::new("= One\n\nInk."), Editor::new("= Two\n\nPaper."));
        let mut state = State::default();
        for editor in [&one, &other] {
            state.lay_out(editor, None, &LIGHT, 300.0);
        }
        let shaped = SHAPED.get();

        state.lay_out(&one, None, &LIGHT, 300.0);

        assert_eq!(SHAPED.get(), shaped);
        assert_eq!(state.layout.text_len(), one.document().buffer().len());
    }

    #[test]
    fn an_earlier_file_follows_the_changes_that_came_after_it() {
        load_fonts();
        let mut one = Editor::new("Ink");
        let mut state = State::default();
        state.lay_out(&one, None, &LIGHT, 300.0);
        state.lay_out(&Editor::new("{}"), Some(Language::Python), &LIGHT, 300.0);
        let more = Action::Insert("Black ".to_owned());
        one.perform(more, Instant::now()).unwrap();

        state.lay_out(&one, None, &DARK, 40.0);

        assert_eq!(state.layout.text_len(), "Black Ink".len());
        assert_eq!(state.highlighter.language(), None);
        assert_eq!(state.layout.lines().len(), 1);
        assert!(state.layout.height() > row_height());
    }

    #[test]
    fn the_editor_keeps_only_a_few_earlier_files() {
        load_fonts();
        let mut state = State::default();
        let editors: Vec<Editor> = (0..MOST_EARLIER + 2).map(|_| Editor::new("Ink")).collect();
        for editor in &editors {
            state.lay_out(editor, None, &LIGHT, 300.0);
        }

        let earlier: Vec<u64> = state.earlier.iter().map(|file| file.editor).collect();

        let expected: Vec<u64> = editors.iter().rev().skip(1).map(Editor::id).collect();
        assert_eq!(earlier, expected[..MOST_EARLIER]);
    }

    #[test]
    fn the_next_place_and_all_places_have_keys() {
        let next = if cfg!(target_os = "macos") {
            shortcut("g", Code::KeyG, Modifiers::CTRL)
        } else {
            shortcut("j", Code::KeyJ, Modifiers::ALT)
        };
        let actions = actions("cat cat", |ui| {
            ui.simulate([
                next.clone(),
                shortcut("l", Code::KeyL, Modifiers::COMMAND | Modifiers::SHIFT),
            ]);
        });

        assert_eq!(actions, [Action::SelectNext, Action::SelectEvery]);
    }

    #[test]
    fn control_alt_arrows_add_a_cursor_line() {
        let both = Modifiers::COMMAND | Modifiers::ALT;
        let actions = actions("ab\ncd", |ui| {
            ui.simulate([
                arrow(Named::ArrowDown, Code::ArrowDown, both),
                arrow(Named::ArrowUp, Code::ArrowUp, both),
            ]);
        });

        assert_eq!(
            actions,
            [
                Action::AddCursorLine { down: true },
                Action::AddCursorLine { down: false }
            ]
        );
    }

    #[test]
    fn alt_click_adds_a_cursor() {
        let actions = actions(ALPHABET, |ui| {
            ui.simulate([Event::Keyboard(keyboard::Event::ModifiersChanged(
                Modifiers::ALT,
            ))]);
            press(first_line(200.0))(ui);
        });

        assert!(
            matches!(actions.as_slice(), [Action::AddCursor(position)] if position.offset() > 0),
            "{actions:?}"
        );
    }

    #[test]
    fn escape_keeps_only_one_of_many_cursors() {
        let editor = two_cursors("ab\ncd", 3);

        let actions = actions_on(&editor, |ui| {
            ui.tap_key(Named::Escape);
        });

        assert_eq!(actions, [Action::SingleCursor]);
    }

    #[derive(Debug, PartialEq)]
    enum Sent {
        Action(Action),
        Key(VimKey),
    }

    fn sent(vim: &Vim, interact: impl FnOnce(&mut Simulator<'_, Sent>)) -> Vec<Sent> {
        load_fonts();
        let editor = Editor::new("ab\ncd");
        let mut ui = simulator(
            view(&editor, &LIGHT, Sent::Action)
                .autofocus(true)
                .vim(Some(vim), Sent::Key),
        );
        interact(&mut ui);
        ui.into_messages().collect()
    }

    #[test]
    fn letters_are_vim_commands_only_outside_the_insert_mode() {
        let mut vim = Vim::default();
        let letter = |typed| VimKey::Character {
            typed,
            latin: typed,
        };

        let commands = sent(&vim, |ui| {
            ui.typewrite("d");
        });
        assert_eq!(commands, [Sent::Key(letter('d'))]);

        let _ = vim.press(letter('i'), &Editor::new("ab"));
        let insert = sent(&vim, |ui| {
            ui.typewrite("d");
            ui.tap_key(Named::Escape);
        });
        assert_eq!(
            insert,
            [
                Sent::Action(Action::Insert("d".to_owned())),
                Sent::Key(VimKey::Escape)
            ]
        );
    }

    #[test]
    fn the_normal_mode_has_a_cursor_as_wide_as_a_character() {
        load_fonts();
        let editor = Editor::new("mm");
        let vim = Vim::default();
        let pixels = |focus| {
            let view = view(&editor, &LIGHT, |action| action)
                .autofocus(focus)
                .vim(Some(&vim), |_| Action::Undo);
            snapshot_pixels(view)
        };

        let (width, plain) = pixels(false);
        let (_, focused) = pixels(true);
        let columns: BTreeSet<usize> = plain
            .iter()
            .zip(&focused)
            .enumerate()
            .filter(|(_, (plain, focused))| plain != focused)
            .map(|(index, _)| index % width)
            .collect();

        assert!(columns.len() >= 7, "{columns:?}");
    }

    #[test]
    fn the_vim_mode_leaves_the_keys_of_the_app_to_the_app() {
        let format = vim_key(
            &Key::Character("F".into()),
            Physical::Code(Code::KeyF),
            Modifiers::ALT | Modifiers::SHIFT,
            Some("F"),
        );

        assert!(format.is_none());
    }

    #[test]
    fn shortcuts_with_control_stay_in_the_vim_mode() {
        let vim = Vim::default();

        let sent = sent(&vim, |ui| {
            ui.simulate([
                shortcut("a", Code::KeyA, Modifiers::COMMAND),
                shortcut("r", Code::KeyR, Modifiers::CTRL),
            ]);
        });

        assert_eq!(
            sent,
            [Sent::Action(Action::SelectAll), Sent::Key(VimKey::Redo)]
        );
    }

    #[test]
    fn the_control_keys_of_macos_move_and_delete() {
        let keys = [
            shortcut("a", Code::KeyA, Modifiers::CTRL),
            shortcut("e", Code::KeyE, Modifiers::CTRL),
            shortcut("b", Code::KeyB, Modifiers::CTRL),
            shortcut("f", Code::KeyF, Modifiers::CTRL),
            shortcut("h", Code::KeyH, Modifiers::CTRL),
            shortcut("d", Code::KeyD, Modifiers::CTRL),
        ];
        let step = |motion| Action::Move {
            motion,
            extend: false,
        };

        let actions = actions("ab", |ui| {
            ui.simulate(keys.clone());
        });
        let expected = [
            step(Motion::LineStart),
            step(Motion::LineEnd),
            step(Motion::Left),
            step(Motion::Right),
            Action::Delete(Deletion::Backward),
            Action::Delete(Deletion::Forward),
        ];
        assert_eq!(
            actions == expected,
            cfg!(target_os = "macos"),
            "{actions:?}"
        );

        if cfg!(target_os = "macos") {
            let sent = sent(&Vim::default(), |ui| {
                ui.simulate(keys);
            });
            assert_eq!(sent, []);
        }
    }

    #[test]
    fn g_and_j_move_by_one_row() {
        let mut vim = Vim::default();
        let go = VimKey::Character {
            typed: 'g',
            latin: 'g',
        };
        let _ = vim.press(go, &Editor::new("ab\ncd"));

        let sent = sent(&vim, |ui| {
            ui.typewrite("j");
        });

        assert!(
            matches!(
                sent.as_slice(),
                [Sent::Key(VimKey::Row(Action::MoveTo { position, extend: false, .. }))]
                    if position.offset() == 3
            ),
            "{sent:?}"
        );
    }

    #[test]
    fn escape_with_one_cursor_does_nothing() {
        let actions = actions("ab", |ui| {
            ui.tap_key(Named::Escape);
        });

        assert_eq!(actions, Vec::<Action>::new());
    }

    #[test]
    fn arrow_down_moves_each_cursor() {
        let editor = two_cursors("ab\ncd\nef", 3);

        let actions = actions_on(&editor, |ui| {
            ui.tap_key(Named::ArrowDown);
        });

        assert_eq!(
            actions,
            [Action::MoveEach {
                heads: vec![Position::new(3), Position::new(6)],
                extend: false
            }]
        );
    }

    const SECTION: &str = "= A\ntext\nmore";

    fn section() -> std::ops::Range<Position> {
        Position::new(4)..Position::new(13)
    }

    fn folded_section() -> Editor {
        let mut editor = Editor::new(SECTION);
        editor
            .perform(Action::Fold(section()), Instant::now())
            .unwrap();
        editor
    }

    fn arrow_gap() -> Point {
        load_fonts();
        let numbers = Paragraph::with_text(number_text("000", 0.0)).min_width();
        Point::new(
            GUTTER_LEFT + numbers + GUTTER_GAP / 2.0,
            PADDING_TOP + row_height() / 2.0,
        )
    }

    #[test]
    fn control_shift_bracket_folds_the_part_at_the_cursor() {
        let actions = actions(SECTION, |ui| {
            ui.simulate([shortcut(
                "[",
                Code::BracketLeft,
                Modifiers::COMMAND | Modifiers::SHIFT,
            )]);
        });

        assert_eq!(actions, [Action::Fold(section())]);
    }

    #[test]
    fn control_shift_closing_bracket_unfolds_the_line_of_the_cursor() {
        let editor = folded_section();

        let actions = actions_on(&editor, |ui| {
            ui.simulate([shortcut(
                "]",
                Code::BracketRight,
                Modifiers::COMMAND | Modifiers::SHIFT,
            )]);
        });

        assert_eq!(actions, [Action::Unfold(section())]);
    }

    #[test]
    fn a_click_on_the_arrow_of_a_heading_folds_it() {
        let actions = actions(SECTION, press(arrow_gap()));

        assert_eq!(actions, [Action::Fold(section())]);
    }

    #[test]
    fn a_click_on_the_arrow_of_a_folded_line_unfolds_it() {
        let editor = folded_section();

        let actions = actions_on(&editor, press(arrow_gap()));

        assert_eq!(actions, [Action::Unfold(section())]);
    }

    #[test]
    fn a_folded_editor_draws() {
        load_fonts();
        let editor = folded_section();
        let mut ui = simulator(view(&editor, &LIGHT, |action| action));

        assert!(ui.snapshot(&presswork_ui::theme::light()).is_ok());
    }

    fn shortcut(letter: &str, code: Code, modifiers: Modifiers) -> Event {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Character(letter.into()),
            modified_key: Key::Character(letter.into()),
            physical_key: Physical::Code(code),
            location: Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        })
    }

    fn press(point: Point) -> impl FnOnce(&mut Simulator<'_, Action>) {
        move |ui| {
            ui.point_at(point);
            ui.simulate([
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            ]);
        }
    }

    fn move_to(offset: usize, extend: bool, goal: Option<f32>) -> Action {
        Action::MoveTo {
            position: Position::new(offset),
            extend,
            goal,
        }
    }

    /// Lines that need more room than the window of the simulator.
    fn long_text() -> String {
        "The press stopped.\n".repeat(200)
    }

    fn drag_bar<Message>(ui: &mut Simulator<'_, Message>, from: Point, to: Point) {
        ui.point_at(from);
        ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))]);
        ui.point_at(to);
        ui.simulate([
            Event::Mouse(mouse::Event::CursorMoved { position: to }),
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ]);
    }

    #[test]
    fn a_drag_of_the_scroll_bar_shows_the_end_of_the_text() {
        load_fonts();
        let editor = Editor::new(&long_text());
        let mut ui = simulator(view(&editor, &LIGHT, |_| 0).on_view(|top| top));

        drag_bar(&mut ui, Point::new(1018.0, 10.0), Point::new(1018.0, 760.0));

        let last = ui.into_messages().last().unwrap();
        assert!(last > 150, "{last}");
    }

    #[test]
    fn a_drag_of_the_scroll_bar_changes_no_selection() {
        let moves = actions(&long_text(), |ui| {
            drag_bar(ui, Point::new(1018.0, 10.0), Point::new(500.0, 400.0));
        });

        assert_eq!(moves, []);
    }

    #[test]
    fn a_text_that_fits_takes_the_pointer_at_its_right_edge() {
        let moves = actions("One line.", press(Point::new(1018.0, 20.0)));

        assert_eq!(moves.len(), 1);
    }

    #[test]
    fn typing_inserts_text() {
        let actions = actions("", |ui| {
            ui.typewrite("ab");
        });

        assert_eq!(
            actions,
            [
                Action::Insert("a".to_owned()),
                Action::Insert("b".to_owned())
            ]
        );
    }

    #[test]
    fn named_keys_edit_and_move() {
        let actions = actions("ab", |ui| {
            for key in [
                Named::Enter,
                Named::Backspace,
                Named::Delete,
                Named::ArrowRight,
                Named::End,
            ] {
                ui.tap_key(key);
            }
        });

        assert_eq!(
            actions,
            [
                Action::Newline,
                Action::Delete(Deletion::Backward),
                Action::Delete(Deletion::Forward),
                Action::Move {
                    motion: Motion::Right,
                    extend: false
                },
                Action::Move {
                    motion: Motion::LineEnd,
                    extend: false
                },
            ]
        );
    }

    #[test]
    fn shortcuts_select_all_and_undo() {
        let actions = actions("ab", |ui| {
            ui.simulate([
                shortcut("a", Code::KeyA, Modifiers::COMMAND),
                shortcut("z", Code::KeyZ, Modifiers::COMMAND),
                shortcut("z", Code::KeyZ, Modifiers::COMMAND | Modifiers::SHIFT),
            ]);
        });

        assert_eq!(actions, [Action::SelectAll, Action::Undo, Action::Redo]);
    }

    #[test]
    fn down_moves_to_the_next_line_and_keeps_the_goal() {
        let actions = actions("abc\ndef", |ui| {
            ui.tap_key(Named::ArrowDown);
        });

        assert_eq!(actions, [move_to(4, false, Some(0.0))]);
    }

    #[test]
    fn a_click_in_the_gutter_puts_the_cursor_at_the_line_start() {
        let actions = actions(
            "abc\ndef",
            press(Point::new(4.0, PADDING_TOP + row_height() * 1.5)),
        );

        assert_eq!(actions, [move_to(4, false, None)]);
    }

    #[test]
    fn a_click_below_the_text_puts_the_cursor_at_the_end() {
        let actions = actions("abc\ndef", press(Point::new(300.0, 600.0)));

        assert_eq!(actions, [move_to(7, false, None)]);
    }

    #[test]
    fn marks_draw_under_the_text() {
        load_fonts();
        let editor = Editor::new("#let x = \nmore text");
        let marks = vec![
            Mark {
                range: Position::new(5)..Position::new(6),
                kind: MarkKind::Error,
            },
            Mark {
                range: Position::new(12)..Position::new(12),
                kind: MarkKind::Warning,
            },
        ];
        let mut ui = simulator(view(&editor, &LIGHT, |action| action).marks(marks));

        assert!(ui.snapshot(&presswork_ui::theme::light()).is_ok());
    }

    fn pixels_with_color(view: EditorView<'_, Action>, color: iced::Color) -> usize {
        let wanted = color.into_rgba8();
        let (_, pixels) = snapshot_pixels(view);
        pixels.iter().filter(|pixel| **pixel == wanted).count()
    }

    fn dark_rows<'a>(view: impl Into<Element<'a, Action>>, limit: u8) -> BTreeSet<usize> {
        let (width, pixels) = snapshot_pixels(view);
        pixels
            .chunks(width)
            .enumerate()
            .filter(|(_, row)| {
                row.iter()
                    .any(|pixel| pixel[..3].iter().all(|channel| *channel < limit))
            })
            .map(|(y, _)| y)
            .collect()
    }

    fn snapshot_pixels<'a>(view: impl Into<Element<'a, Action>>) -> (usize, Vec<[u8; 4]>) {
        let mut ui = simulator(view);
        let folder = tempfile::tempdir().unwrap();
        ui.snapshot(&presswork_ui::theme::light())
            .unwrap()
            .matches_image(folder.path().join("editor"))
            .unwrap();
        let file = std::fs::read_dir(folder.path())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| path.extension().is_some_and(|extension| extension == "png"))
            .unwrap();
        let decoder =
            png::Decoder::new(std::io::BufReader::new(std::fs::File::open(file).unwrap()));
        let mut reader = decoder.read_info().unwrap();
        let mut bytes = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut bytes).unwrap();
        let (pixels, _) = bytes.as_chunks::<4>();
        (usize::try_from(info.width).unwrap(), pixels.to_vec())
    }

    const LINE_TEN: usize = 9 * 9 + 1;

    fn blank() -> Editor {
        Editor::new(&"        \n".repeat(20))
    }

    #[test]
    fn a_line_number_stays_in_the_editor() {
        load_fonts();
        let editor = blank();
        let area = |height: f32| {
            iced::widget::container(view(&editor, &LIGHT, |action| action)).height(height)
        };

        let rows = dark_rows(area(40.0), 0xE0);
        let with_more_lines = dark_rows(area(80.0), 0xE0);
        let (width, _) = snapshot_pixels(area(40.0));
        let end = 40 * width / 1024;

        assert!(!rows.is_empty());
        assert!(rows.iter().all(|row| *row < end), "{rows:?} after {end}");
        assert!(with_more_lines.iter().any(|row| *row >= end));
    }

    #[test]
    fn a_tooltip_shows_its_text_in_one_line() {
        load_fonts();
        let editor = blank();
        let tooltip = Tooltip {
            position: Position::new(LINE_TEN),
            text: "The house style does not permit this text.".to_owned(),
            code: false,
            docs: None,
        };

        let plain = dark_rows(view(&editor, &LIGHT, |action| action), 0x50);
        let shown = dark_rows(
            view(&editor, &LIGHT, |action| action).tooltip(Some(&tooltip)),
            0x50,
        );
        let added = shown.difference(&plain).count();

        assert!((3..30).contains(&added), "{added} rows");
    }

    #[test]
    fn a_completion_detail_shows_its_text_in_one_line() {
        load_fonts();
        let editor = blank();
        let detailed = completion_list(LINE_TEN, &["alpha"]);
        let mut plain_list = detailed.clone();
        plain_list.items[0].detail = None;

        let plain = dark_rows(
            view(&editor, &LIGHT, |action| action).completions(Some(&plain_list)),
            0x70,
        );
        let shown = dark_rows(
            view(&editor, &LIGHT, |action| action).completions(Some(&detailed)),
            0x70,
        );
        let added = shown.difference(&plain).count();

        assert!((3..30).contains(&added), "{added} rows");
    }

    #[test]
    fn a_note_is_after_its_line_only_if_it_fits() {
        load_fonts();
        let editor = Editor::new("assert ink > 0\n");
        let noted = |words: String| {
            let note = LineNote { line: 0, words };
            snapshot_pixels(view(&editor, &LIGHT, |action| action).line_notes(vec![note]))
        };

        let none = noted(String::new());
        assert_ne!(noted("28.9 mm".to_owned()), none);
        assert_eq!(noted("28.9 mm, ".repeat(200)), none);
    }

    fn marked_pixels(kind: MarkKind, color: iced::Color) -> usize {
        let editor = Editor::new("        \nmore text");
        let marks = vec![Mark {
            range: Position::new(9)..Position::new(18),
            kind,
        }];
        pixels_with_color(view(&editor, &LIGHT, |action| action).marks(marks), color)
    }

    fn with_suggestion(delete: bool) -> Editor {
        let mut editor = Editor::new("        \nmore text");
        editor.set_suggesting(Some("Ann".to_owned()));
        let now = std::time::Instant::now();
        let at = |position: usize, extend: bool| Action::MoveTo {
            position: Position::new(position),
            extend,
            goal: None,
        };
        if delete {
            editor.perform(at(9, false), now).unwrap();
            editor.perform(at(18, true), now).unwrap();
            editor
                .perform(Action::Delete(crate::action::Deletion::Backward), now)
                .unwrap();
        } else {
            editor.perform(at(18, false), now).unwrap();
            editor
                .perform(Action::Insert(" and more".to_owned()), now)
                .unwrap();
        }
        editor
    }

    #[test]
    fn a_suggested_deletion_has_a_line_through_it_in_the_danger_color() {
        load_fonts();
        let danger = LIGHT.danger;
        let plain = Editor::new("        \nmore text");

        let struck = pixels_with_color(
            view(&with_suggestion(true), &LIGHT, |action| action),
            danger,
        );

        assert!(struck > 0, "{struck}");
        assert_eq!(
            pixels_with_color(view(&plain, &LIGHT, |action| action), danger),
            0
        );
    }

    #[test]
    fn a_suggested_insertion_has_a_line_below_it_in_the_success_color() {
        load_fonts();
        let success = LIGHT.success;

        let underlined = pixels_with_color(
            view(&with_suggestion(false), &LIGHT, |action| action),
            success,
        );

        assert!(underlined > 0, "{underlined}");
    }

    #[test]
    fn a_spelling_mark_is_a_dotted_line_in_the_error_color() {
        load_fonts();
        let error = LIGHT.editor.error;

        let solid = marked_pixels(MarkKind::Error, error);
        let dotted = marked_pixels(MarkKind::Spelling, error);

        assert!(dotted > 0, "{dotted}");
        assert!(dotted * 3 < solid * 2, "{dotted} of {solid}");
    }

    #[test]
    fn a_style_mark_is_a_dotted_line_in_the_warning_color() {
        load_fonts();
        let warning = LIGHT.warning;

        let solid = marked_pixels(MarkKind::Warning, warning);
        let dotted = marked_pixels(MarkKind::Style, warning);

        assert!(dotted > 0, "{dotted}");
        assert!(dotted * 3 < solid * 2, "{dotted} of {solid}");
    }

    #[test]
    fn a_reference_is_a_solid_line_in_the_reference_color() {
        load_fonts();
        let reference = LIGHT.editor.reference;

        let underlined = marked_pixels(MarkKind::Reference, reference);

        assert!(underlined > 0, "{underlined}");
        assert_eq!(marked_pixels(MarkKind::Match, reference), 0);
    }

    fn found(start: usize, end: usize) -> Vec<Mark> {
        vec![Mark {
            range: Position::new(start)..Position::new(end),
            kind: MarkKind::Match,
        }]
    }

    #[test]
    fn a_match_has_its_own_background() {
        load_fonts();
        let editor = Editor::new("        \nmore text");
        let find_match = LIGHT.editor.find_match;

        let plain = pixels_with_color(view(&editor, &LIGHT, |action| action), find_match);
        let marked = pixels_with_color(
            view(&editor, &LIGHT, |action| action).marks(found(0, 8)),
            find_match,
        );

        assert_eq!(plain, 0);
        assert!(marked > 100, "{marked}");
    }

    #[test]
    fn a_match_has_a_line_around_it() {
        load_fonts();
        let editor = Editor::new("        \nmore text");

        let plain = pixels_with_color(view(&editor, &LIGHT, |action| action), LIGHT.warning);
        let marked = pixels_with_color(
            view(&editor, &LIGHT, |action| action).marks(found(0, 8)),
            LIGHT.warning,
        );

        assert_eq!(plain, 0);
        assert!(marked > 50, "{marked}");
    }

    #[test]
    fn the_selection_covers_a_selected_match() {
        load_fonts();
        let mut editor = Editor::new("        \nmore text");
        for (offset, extend) in [(0, false), (8, true)] {
            editor
                .perform(
                    Action::MoveTo {
                        position: Position::new(offset),
                        extend,
                        goal: None,
                    },
                    Instant::now(),
                )
                .unwrap();
        }

        let marked = pixels_with_color(
            view(&editor, &LIGHT, |action| action).marks(found(0, 8)),
            LIGHT.editor.find_match,
        );

        assert_eq!(marked, 0);
    }

    #[test]
    fn the_view_gives_its_id_to_the_focus_operations() {
        load_fonts();
        let editor = Editor::new("ab");
        let mut ui = simulator(view(&editor, &LIGHT, |action| action).id("editor"));

        assert!(ui.find(widget::Id::from("editor")).is_ok());
    }

    #[derive(Debug, Clone, PartialEq)]
    enum Report {
        Act(Action),
        Hover(Option<Position>),
        Complete(CompletionEvent),
        Definition(Position),
    }

    fn definition_reports(
        text: &str,
        interact: impl FnOnce(&mut Simulator<'_, Report>),
    ) -> Vec<Report> {
        load_fonts();
        let mut editor = Editor::new(text);
        editor
            .perform(
                Action::Move {
                    motion: Motion::DocumentEnd,
                    extend: false,
                },
                Instant::now(),
            )
            .unwrap();
        let mut ui = simulator(
            view(&editor, &LIGHT, Report::Act)
                .autofocus(true)
                .on_definition(Report::Definition),
        );
        interact(&mut ui);
        ui.into_messages().collect()
    }

    #[test]
    fn f12_asks_for_the_definition_at_the_cursor() {
        let reports = definition_reports("#gap", |ui| {
            ui.tap_key(Named::F12);
        });

        assert_eq!(reports, [Report::Definition(Position::new(4))]);
    }

    #[test]
    fn a_command_click_asks_for_the_definition_at_the_click() {
        let reports = definition_reports(ALPHABET, |ui| {
            ui.simulate([Event::Keyboard(keyboard::Event::ModifiersChanged(
                Modifiers::COMMAND,
            ))]);
            ui.point_at(first_line(200.0));
            ui.simulate([
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            ]);
        });

        assert!(
            matches!(
                reports.as_slice(),
                [Report::Definition(position)] if position.offset() > 0 && position.offset() < ALPHABET.len()
            ),
            "{reports:?}"
        );
    }

    fn completion_list(from: usize, labels: &[&str]) -> CompletionList {
        CompletionList {
            from: Position::new(from),
            to: None,
            items: labels
                .iter()
                .map(|label| crate::complete::CompletionItem {
                    label: (*label).to_owned(),
                    detail: Some(format!("About {label}.")),
                    text: (*label).to_owned(),
                    select: label.len()..label.len(),
                })
                .collect(),
            labels: Labels::Code,
            selected: 0,
        }
    }

    fn completion_reports(
        text: &str,
        list: Option<&CompletionList>,
        interact: impl FnOnce(&mut Simulator<'_, Report>),
    ) -> Vec<Report> {
        load_fonts();
        let mut editor = Editor::new(text);
        editor
            .perform(
                Action::Move {
                    motion: Motion::DocumentEnd,
                    extend: false,
                },
                Instant::now(),
            )
            .unwrap();
        let mut ui = simulator(
            view(&editor, &LIGHT, Report::Act)
                .autofocus(true)
                .on_complete(Report::Complete)
                .completions(list),
        );
        interact(&mut ui);
        ui.into_messages().collect()
    }

    #[test]
    fn keys_go_to_an_open_completion_list() {
        let list = completion_list(1, &["text", "table"]);

        let reports = completion_reports("#te", Some(&list), |ui| {
            ui.tap_key(Named::ArrowDown);
            ui.tap_key(Named::Enter);
            ui.tap_key(Named::Escape);
        });

        assert_eq!(
            reports,
            [
                Report::Complete(CompletionEvent::Next),
                Report::Complete(CompletionEvent::Accept),
                Report::Complete(CompletionEvent::Close)
            ]
        );
    }

    #[test]
    fn control_space_asks_for_completions() {
        let reports = completion_reports("#te", None, |ui| {
            ui.simulate([Event::Keyboard(keyboard::Event::KeyPressed {
                key: Key::Named(Named::Space),
                modified_key: Key::Named(Named::Space),
                physical_key: Physical::Code(Code::Space),
                location: Location::Standard,
                modifiers: Modifiers::CTRL,
                text: Some(" ".into()),
                repeat: false,
            })]);
        });

        assert_eq!(reports, [Report::Complete(CompletionEvent::Request)]);
    }

    #[test]
    fn a_click_on_a_completion_row_chooses_it() {
        let list = completion_list(1, &["text", "table", "terms"]);
        let row = PADDING_TOP
            + row_height()
            + complete::LIST_GAP
            + complete::LIST_PADDING
            + complete::ROW_HEIGHT * 1.5;

        let reports = completion_reports("#te", Some(&list), |ui| {
            ui.point_at(Point::new(200.0, row));
            ui.simulate([
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
            ]);
        });

        assert_eq!(reports, [Report::Complete(CompletionEvent::Choose(1))]);
    }

    #[test]
    fn a_list_of_words_is_as_wide_as_its_longest_label() {
        load_fonts();
        let width = |labels, words: &str| {
            list_width(&CompletionList {
                labels,
                ..completion_list(0, &["Show", words])
            })
        };
        let long = "Accept each suggestion of the first chapter";
        let too_long = long.repeat(2);

        assert_eq!(width(Labels::Words, "Hide"), complete::SMALLEST_WIDTH);
        assert!(width(Labels::Words, long) > complete::SMALLEST_WIDTH);
        assert!(width(Labels::Words, long) < complete::LIST_WIDTH);
        assert_eq!(width(Labels::Words, &too_long), complete::LIST_WIDTH);
        assert_eq!(width(Labels::Code, "Hide"), complete::LIST_WIDTH);
    }

    #[test]
    fn a_view_with_completions_draws() {
        load_fonts();
        let editor = Editor::new("#te");
        let list = completion_list(1, &["text", "table", "terms"]);
        let mut ui = simulator(view(&editor, &LIGHT, |action| action).completions(Some(&list)));

        assert!(ui.snapshot(&presswork_ui::theme::light()).is_ok());
    }

    fn hovers(
        text: &str,
        interact: impl FnOnce(&mut Simulator<'_, Report>),
    ) -> Vec<Option<Position>> {
        load_fonts();
        let editor = Editor::new(text);
        let mut ui = simulator(
            view(&editor, &LIGHT, Report::Act)
                .autofocus(true)
                .on_hover(Report::Hover),
        );
        interact(&mut ui);
        ui.into_messages()
            .filter_map(|report| match report {
                Report::Hover(hover) => Some(hover),
                Report::Act(_) | Report::Complete(_) | Report::Definition(_) => None,
            })
            .collect()
    }

    fn point_at(ui: &mut Simulator<'_, Report>, point: Point) {
        ui.point_at(point);
        ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: point })]);
    }

    fn wait(ui: &mut Simulator<'_, Report>, time: Duration) {
        ui.simulate([Event::Window(window::Event::RedrawRequested(
            Instant::now() + time,
        ))]);
    }

    fn rest(ui: &mut Simulator<'_, Report>, point: Point, time: Duration) {
        point_at(ui, Point::new(point.x, 0.0));
        point_at(ui, point);
        wait(ui, time);
    }

    fn with_offer(editor: &Editor) -> EditorView<'_, Report> {
        view(editor, &LIGHT, Report::Act)
            .on_hover(Report::Hover)
            .on_complete(Report::Complete)
            .offer(Some(Offer {
                words: "Join the lines".to_owned(),
                keys: "Ctrl+.".to_owned(),
            }))
    }

    /// A point in the button below the first line, for a cursor at the start of the text.
    fn offer_point() -> Point {
        Point::new(
            80.0,
            PADDING_TOP + row_height() + offer::HEIGHT / 2.0 + TOOLTIP_GAP,
        )
    }

    #[test]
    fn a_click_on_the_offer_takes_it_and_does_not_move_the_cursor() {
        load_fonts();
        let editor = Editor::new("One\nTwo\nThree\nFour");
        let mut ui = simulator(with_offer(&editor));

        ui.point_at(offer_point());
        ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Left,
        ))]);

        assert_eq!(
            ui.into_messages().collect::<Vec<_>>(),
            [Report::Complete(CompletionEvent::Correct)]
        );
    }

    #[test]
    fn a_search_in_the_window_finds_the_offer() {
        load_fonts();
        let editor = Editor::new("One\nTwo\nThree\nFour");
        let mut ui = simulator(with_offer(&editor));

        let found = ui.find("Join the lines").unwrap();

        assert!(found.bounds().contains(offer_point()));
    }

    #[test]
    fn the_words_below_the_offer_show_no_help() {
        load_fonts();
        let editor = Editor::new("One\nTwo\nThree\nFour");
        let mut ui = simulator(with_offer(&editor));

        rest(&mut ui, offer_point(), REST);

        assert_eq!(ui.into_messages().count(), 0);
    }

    #[test]
    fn escape_closes_the_offer() {
        load_fonts();
        let editor = Editor::new("One");
        let mut ui = simulator(with_offer(&editor).autofocus(true));

        ui.tap_key(Named::Escape);

        assert_eq!(
            ui.into_messages().collect::<Vec<_>>(),
            [Report::Complete(CompletionEvent::Close)]
        );
    }

    const ALPHABET: &str = "abcdefghijklmnopqrstuvwxyz";
    const REST: Duration = Duration::from_millis(600);

    fn first_line(x: f32) -> Point {
        Point::new(x, PADDING_TOP + row_height() * 0.5)
    }

    /// `None` is the message for the menu.
    fn right_click(editor: &Editor, point: Point) -> Vec<Option<Action>> {
        load_fonts();
        let mut ui = simulator(view(editor, &LIGHT, Some).on_menu(|| None));
        ui.point_at(point);
        ui.simulate([Event::Mouse(mouse::Event::ButtonPressed(
            mouse::Button::Right,
        ))]);
        ui.into_messages().collect()
    }

    #[test]
    fn a_right_click_moves_the_cursor_and_then_asks_for_the_menu() {
        let messages = right_click(&Editor::new(ALPHABET), first_line(200.0));

        assert!(
            matches!(
                messages.as_slice(),
                [Some(Action::MoveTo { position, extend: false, .. }), None]
                    if position.offset() > 0
            ),
            "{messages:?}"
        );
    }

    #[test]
    fn a_right_click_on_the_selection_keeps_it() {
        let mut editor = Editor::new(ALPHABET);
        editor.perform(Action::SelectAll, Instant::now()).unwrap();

        let messages = right_click(&editor, first_line(200.0));

        assert_eq!(messages, [None]);
    }

    #[test]
    fn the_menu_key_asks_for_the_menu() {
        load_fonts();
        let editor = Editor::new(ALPHABET);
        let mut ui = simulator(view(&editor, &LIGHT, Some).autofocus(true).on_menu(|| None));
        ui.simulate([arrow(
            Named::ContextMenu,
            Code::ContextMenu,
            Modifiers::empty(),
        )]);

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), [None]);
    }

    #[test]
    fn resting_the_mouse_on_text_reports_its_position() {
        let hovers = hovers(ALPHABET, |ui| rest(ui, first_line(200.0), REST));

        assert!(
            matches!(
                hovers.as_slice(),
                [Some(position)] if position.offset() > 0 && position.offset() < ALPHABET.len()
            ),
            "{hovers:?}"
        );
    }

    #[test]
    fn a_window_that_opens_below_the_pointer_reports_nothing() {
        let hovers = hovers(ALPHABET, |ui| {
            point_at(ui, first_line(200.0));
            wait(ui, REST);
        });

        assert_eq!(hovers, []);
    }

    #[test]
    fn a_short_rest_reports_nothing() {
        let hovers = hovers(ALPHABET, |ui| {
            rest(ui, first_line(200.0), Duration::from_millis(100));
        });

        assert_eq!(hovers, []);
    }

    #[test]
    fn a_rest_after_the_end_of_a_line_reports_nothing() {
        let hovers = hovers("ab", |ui| rest(ui, first_line(600.0), REST));

        assert_eq!(hovers, []);
    }

    #[test]
    fn moving_the_mouse_away_ends_a_reported_hover() {
        let hovers = hovers(ALPHABET, |ui| {
            rest(ui, first_line(200.0), REST);
            let away = Point::new(200.0, 600.0);
            ui.point_at(away);
            ui.simulate([Event::Mouse(mouse::Event::CursorMoved { position: away })]);
        });

        assert_eq!(hovers.len(), 2, "{hovers:?}");
        assert_eq!(hovers[1], None);
    }

    #[test]
    fn a_key_ends_a_reported_hover() {
        let hovers = hovers(ALPHABET, |ui| {
            rest(ui, first_line(200.0), REST);
            ui.tap_key(Named::ArrowLeft);
        });

        assert_eq!(hovers.len(), 2, "{hovers:?}");
        assert_eq!(hovers[1], None);
    }

    fn screen() -> Rectangle {
        Rectangle::new(Point::ORIGIN, Size::new(800.0, 600.0))
    }

    fn caret_at(x: f32, y: f32) -> Rectangle {
        Rectangle::new(Point::new(x, y), Size::new(1.0, 22.0))
    }

    #[test]
    fn a_tooltip_goes_above_its_line() {
        let placed = tooltip_bounds(caret_at(100.0, 300.0), Size::new(200.0, 50.0), screen());

        assert_eq!(
            placed,
            Rectangle::new(
                Point::new(100.0, 300.0 - TOOLTIP_GAP - 50.0),
                Size::new(200.0, 50.0)
            )
        );
    }

    #[test]
    fn a_tooltip_without_room_above_goes_below_its_line() {
        let placed = tooltip_bounds(caret_at(100.0, 10.0), Size::new(200.0, 50.0), screen());

        assert!(
            (placed.y - (10.0 + 22.0 + TOOLTIP_GAP)).abs() < 0.01,
            "{placed:?}"
        );
    }

    #[test]
    fn a_tooltip_stays_inside_the_right_edge() {
        let placed = tooltip_bounds(caret_at(700.0, 300.0), Size::new(200.0, 50.0), screen());

        assert!((placed.x - 600.0).abs() < 0.01, "{placed:?}");
    }

    fn hint() -> Hint {
        let part = |text: &str, current| HintPart {
            text: text.to_owned(),
            current,
        };
        Hint {
            line: Position::new(8),
            start: Position::new(8),
            parts: vec![
                part("figure(", false),
                part("body, ", true),
                part("caption: none", false),
                part(")", false),
            ],
            values: Some("body: content".to_owned()),
            docs: Some("The content of the figure.".to_owned()),
        }
    }

    #[test]
    fn a_view_with_a_hint_draws() {
        load_fonts();
        let editor = Editor::new("#figure()");
        let hint = hint();
        let theme = presswork_ui::theme::light();
        let mut with = simulator(
            view(&editor, &LIGHT, |action| action)
                .autofocus(true)
                .hint(Some(&hint)),
        );
        let _ = with.simulate([]);

        assert!(with.snapshot(&theme).is_ok());
    }

    #[test]
    fn escape_closes_the_hint() {
        load_fonts();
        let editor = Editor::new("#figure()");
        let hint = hint();
        let mut ui = simulator(
            view(&editor, &LIGHT, |_| None)
                .autofocus(true)
                .hint(Some(&hint))
                .on_complete(Some),
        );

        ui.tap_key(Named::Escape);

        assert_eq!(
            ui.into_messages().flatten().collect::<Vec<_>>(),
            [CompletionEvent::Close]
        );
    }

    #[test]
    fn a_view_with_a_tooltip_draws() {
        load_fonts();
        let editor = Editor::new("#text(red)[Hi]");
        let tooltip = Tooltip {
            position: Position::new(1),
            text: "Customizes the look and layout of text.".to_owned(),
            code: false,
            docs: None,
        };
        let mut ui = simulator(view(&editor, &LIGHT, |action| action).tooltip(Some(&tooltip)));

        assert!(ui.snapshot(&presswork_ui::theme::light()).is_ok());
    }

    #[test]
    fn without_focus_keys_do_nothing() {
        load_fonts();
        let editor = Editor::new("ab");
        let mut ui = simulator(view(&editor, &LIGHT, |action| action));

        ui.typewrite("x");

        assert_eq!(ui.into_messages().count(), 0);
    }

    fn jump() -> Modifiers {
        if cfg!(target_os = "macos") {
            Modifiers::ALT
        } else {
            Modifiers::CTRL
        }
    }

    fn key_command(key: &Key, modifiers: Modifiers, text: Option<&str>) -> Option<Command> {
        let physical = match key {
            Key::Character(letter) => match letter.as_str() {
                "c" => Physical::Code(Code::KeyC),
                "v" => Physical::Code(Code::KeyV),
                "x" => Physical::Code(Code::KeyX),
                "y" => Physical::Code(Code::KeyY),
                _ => Physical::Code(Code::KeyQ),
            },
            _ => Physical::Code(Code::F24),
        };
        command(key, physical, modifiers, text)
    }

    #[test]
    fn the_command_key_deletes_a_word_or_to_the_end_of_the_line() {
        for (key, line, single) in [
            (Named::Backspace, Deletion::LineBackward, Deletion::Backward),
            (Named::Delete, Deletion::LineForward, Deletion::Forward),
        ] {
            let word_or_line = if cfg!(target_os = "macos") {
                line
            } else if key == Named::Backspace {
                Deletion::WordBackward
            } else {
                Deletion::WordForward
            };

            assert_eq!(
                key_command(&Key::Named(key), Modifiers::COMMAND, None),
                Some(Command::Act(Action::Delete(word_or_line)))
            );
            assert_eq!(
                key_command(&Key::Named(key), Modifiers::empty(), None),
                Some(Command::Act(Action::Delete(single)))
            );
        }
    }

    #[test]
    fn the_window_gets_the_keys_for_its_tabs() {
        for modifiers in [Modifiers::CTRL, Modifiers::CTRL | Modifiers::SHIFT] {
            let tab = Key::Named(Named::Tab);
            assert_eq!(key_command(&tab, modifiers, Some("\t")), None);
        }
    }

    #[test]
    fn the_key_map_gives_the_commands() {
        let none = Modifiers::empty();
        let named = Key::Named;
        let letter = |text: &str| Key::Character(text.into());
        let step = |motion| {
            Some(Command::Act(Action::Move {
                motion,
                extend: false,
            }))
        };

        assert_eq!(
            key_command(&named(Named::Tab), none, None),
            Some(Command::Act(Action::Indent { out: false }))
        );
        assert_eq!(
            key_command(&named(Named::Tab), Modifiers::SHIFT, None),
            Some(Command::Act(Action::Indent { out: true }))
        );
        for (down, arrow) in [(false, Named::ArrowUp), (true, Named::ArrowDown)] {
            assert_eq!(
                key_command(&named(arrow), Modifiers::ALT, None),
                Some(Command::Act(Action::MoveLines { down }))
            );
        }
        for (key, action) in [
            ("b", Action::Surround(Emphasis::Strong)),
            ("i", Action::Surround(Emphasis::Emph)),
            ("/", Action::Comment("//".to_owned())),
            ("d", Action::Duplicate),
        ] {
            assert_eq!(
                key_command(&letter(key), Modifiers::COMMAND, None),
                Some(Command::Act(action))
            );
        }
        assert_eq!(
            key_command(&letter("d"), Modifiers::COMMAND | Modifiers::ALT, Some("đ")),
            Some(Command::Act(Action::Insert("đ".to_owned())))
        );
        assert_eq!(
            key_command(&named(Named::Backspace), jump(), None),
            Some(Command::Act(Action::Delete(Deletion::WordBackward)))
        );
        assert_eq!(
            key_command(&named(Named::ArrowRight), jump(), None),
            step(Motion::WordRight)
        );
        assert_eq!(
            key_command(&named(Named::ArrowLeft), jump(), None),
            step(Motion::WordLeft)
        );
        assert_eq!(
            key_command(&named(Named::ArrowUp), Modifiers::SHIFT, None),
            Some(Command::Vertical {
                rows: -1.0,
                extend: true
            })
        );
        assert_eq!(
            key_command(&named(Named::Home), Modifiers::COMMAND, None),
            step(Motion::DocumentStart)
        );
        assert_eq!(
            key_command(&named(Named::End), Modifiers::COMMAND, None),
            step(Motion::DocumentEnd)
        );
        assert_eq!(
            key_command(&named(Named::Home), none, None),
            step(Motion::LineStart)
        );
        assert_eq!(
            key_command(&named(Named::PageUp), Modifiers::SHIFT, None),
            Some(Command::Page {
                down: false,
                extend: true
            })
        );
        assert_eq!(
            key_command(&named(Named::PageDown), none, None),
            Some(Command::Page {
                down: true,
                extend: false
            })
        );
        assert_eq!(
            key_command(&letter("c"), Modifiers::COMMAND, None),
            Some(Command::Copy)
        );
        assert_eq!(
            key_command(&letter("x"), Modifiers::COMMAND, None),
            Some(Command::Cut)
        );
        assert_eq!(
            key_command(&letter("v"), Modifiers::COMMAND, None),
            Some(Command::Paste)
        );
        assert_eq!(
            key_command(&letter("y"), Modifiers::COMMAND, None),
            Some(Command::Act(Action::Redo))
        );
    }

    #[test]
    fn only_printable_text_without_a_shortcut_key_is_typed() {
        let none = Modifiers::empty();
        let letter = |text: &str| Key::Character(text.into());

        assert_eq!(
            key_command(&letter("é"), none, Some("é")),
            Some(Command::Act(Action::Insert("é".to_owned())))
        );
        assert_eq!(
            key_command(&letter("@"), Modifiers::COMMAND | Modifiers::ALT, Some("@")),
            Some(Command::Act(Action::Insert("@".to_owned())))
        );
        assert_eq!(
            key_command(&letter("v"), Modifiers::COMMAND | Modifiers::ALT, None),
            None
        );
        assert_eq!(
            key_command(&letter("q"), Modifiers::COMMAND, Some("q")),
            None
        );
        assert_eq!(
            key_command(&letter("1"), Modifiers::ALT, Some("1")).is_some(),
            cfg!(target_os = "macos")
        );
        let format = key_command(&letter("f"), Modifiers::ALT | Modifiers::SHIFT, Some("F"));
        assert_eq!(format, None);
        let index = if cfg!(target_os = "macos") {
            Modifiers::LOGO | Modifiers::SHIFT
        } else {
            Modifiers::ALT | Modifiers::SHIFT
        };
        assert_eq!(key_command(&letter("x"), index, Some("X")), None);
        assert_eq!(key_command(&letter("q"), none, Some("\u{1}")), None);
        assert_eq!(key_command(&letter("q"), none, Some("")), None);
        assert_eq!(key_command(&Key::Unidentified, none, None), None);
    }

    #[test]
    fn cut_deletes_the_selection_and_copy_changes_nothing() {
        let mut editor = Editor::new("ab");
        editor.perform(Action::SelectAll, Instant::now()).unwrap();

        let actions = actions_on(&editor, |ui| {
            ui.simulate([
                shortcut("c", Code::KeyC, Modifiers::COMMAND),
                shortcut("x", Code::KeyX, Modifiers::COMMAND),
            ]);
        });

        assert_eq!(actions, [Action::Delete(Deletion::Backward)]);
    }

    #[test]
    fn copy_and_cut_without_a_selection_do_nothing() {
        let actions = actions("ab", |ui| {
            ui.simulate([
                shortcut("c", Code::KeyC, Modifiers::COMMAND),
                shortcut("x", Code::KeyX, Modifiers::COMMAND),
            ]);
        });

        assert_eq!(actions, Vec::<Action>::new());
    }

    #[test]
    fn page_down_moves_the_cursor_down() {
        let text = "line\n".repeat(200);

        let actions = actions(&text, |ui| {
            ui.tap_key(Named::PageDown);
        });

        assert!(
            matches!(
                actions.as_slice(),
                [Action::MoveTo { position, extend: false, .. }] if position.offset() > 5
            ),
            "{actions:?}"
        );
    }

    #[test]
    fn a_second_and_a_third_click_select_the_word_and_the_line() {
        let point = first_line(30.0);

        let actions = actions(ALPHABET, |ui| {
            press(point)(ui);
            press(point)(ui);
            press(point)(ui);
        });

        assert!(
            matches!(
                actions.as_slice(),
                [
                    Action::MoveTo { .. },
                    Action::SelectWord(_),
                    Action::SelectLine(_)
                ]
            ),
            "{actions:?}"
        );
    }

    #[test]
    fn a_drag_extends_the_selection() {
        let actions = actions(ALPHABET, |ui| {
            ui.point_at(first_line(10.0));
            ui.simulate([
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
                Event::Mouse(mouse::Event::CursorMoved {
                    position: first_line(200.0),
                }),
            ]);
        });

        assert!(
            matches!(
                actions.as_slice(),
                [
                    Action::MoveTo { extend: false, .. },
                    Action::MoveTo { extend: true, .. }
                ]
            ),
            "{actions:?}"
        );
    }

    #[test]
    fn the_input_method_inserts_its_text() {
        let actions = actions("", |ui| {
            ui.simulate([Event::InputMethod(input_method::Event::Commit(
                "ü".to_owned(),
            ))]);
        });

        assert_eq!(actions, [Action::Insert("ü".to_owned())]);
    }

    const PERSON: iced::Color = presswork_ui::color::rgb(0x00, 0x7A, 0xFF);

    fn bob(selections: &[(usize, usize)]) -> RemoteCursor {
        RemoteCursor {
            id: 9,
            moves: 1,
            name: "Bob".to_owned(),
            color: PERSON,
            selections: selections
                .iter()
                .map(|(anchor, head)| (Position::new(*anchor), Position::new(*head)))
                .collect(),
        }
    }

    fn pixels_near(view: EditorView<'_, Action>, color: iced::Color) -> usize {
        let wanted = color.into_rgba8();
        let (_, pixels) = snapshot_pixels(view);
        pixels
            .iter()
            .filter(|pixel| {
                pixel
                    .iter()
                    .zip(wanted)
                    .all(|(channel, want)| channel.abs_diff(want) <= 2)
            })
            .count()
    }

    #[test]
    fn a_remote_cursor_shows_in_the_color_of_its_person() {
        load_fonts();
        let editor = Editor::new("The press stopped.\nAt noon.");
        let cursors = [bob(&[(23, 23)])];

        let without = pixels_with_color(view(&editor, &LIGHT, |action| action), PERSON);
        let with = pixels_with_color(
            view(&editor, &LIGHT, |action| action).remote_cursors(&cursors),
            PERSON,
        );

        assert_eq!(without, 0);
        assert!(with > 0);
    }

    /// The label of a person at the end of the marked part of the text.
    fn label_after(
        before: &str,
        after: &str,
        taken: Vec<Rectangle>,
    ) -> (String, Rectangle, Layout) {
        load_fonts();
        let editor = Editor::new(&format!("{before}{after}"));
        let mut layout = Layout::default();
        layout.update(&editor, &mut Highlighter::default(), &LIGHT, 300.0);
        let caret = layout.caret(Position::new(before.len()));
        let space = LabelSpace {
            visible: -PADDING_TOP..400.0,
            right: 300.0 + PADDING_RIGHT,
            taken,
        };
        let (name, label) = name_label(&layout, "Bob Moss", caret, &space);
        (name, label, layout)
    }

    fn covers_words(layout: &Layout, label: Rectangle) -> bool {
        layout.words_end(label.y..label.y + label.height) > label.x + 0.5
    }

    #[test]
    fn the_name_of_a_person_covers_no_words() {
        let line = "The ink must dry before the sheets are folded";
        for (before, after, expected) in [
            ("The ink", "", "Bob Moss"),
            ("The ink", " must dry", "Bob Moss"),
            ("Ink\n\nThe ink", " must dry", "Bob Moss"),
            ("A line of text\nThe ink", " must dry\n\nInk", "Bob Moss"),
            (line, " two times in each direction.", "BM"),
            (
                &format!("{line}\n{line}"),
                &format!(" {line}\n{line}"),
                "BM",
            ),
        ] {
            let (name, label, layout) = label_after(before, after, Vec::new());

            assert_eq!(name, expected, "{before}|{after}");
            assert!(!covers_words(&layout, label), "{before}|{after}: {label:?}");
        }
    }

    #[test]
    fn a_person_at_the_start_of_a_line_has_the_full_name_on_the_empty_line_below() {
        let (name, label, layout) = label_after("", "The ink must dry\n\nInk", Vec::new());

        assert_eq!(name, "Bob Moss");
        assert!(!covers_words(&layout, label), "{label:?}");
    }

    #[test]
    fn the_names_of_two_persons_at_one_place_do_not_overlap() {
        let line = "The ink must dry before the sheets are folded";
        for after in ["", " two times in each direction."] {
            let (_, first, _) = label_after(line, after, Vec::new());

            let (_, second, _) = label_after(line, after, vec![first]);

            assert!(!first.intersects(&second), "{first:?} {second:?}");
        }
    }

    #[test]
    fn a_name_has_the_first_letters_of_its_first_and_last_word() {
        for (name, expected) in [
            ("Bob", "B"),
            ("ann marie field", "AF"),
            ("\u{00e9}lise Moss", "\u{00c9}M"),
            ("", ""),
        ] {
            assert_eq!(initials(name), expected);
        }
    }

    #[test]
    fn the_name_of_a_person_hides_until_the_next_move() {
        let mut state = State::default();
        let start = Instant::now();
        let mut cursors = [bob(&[(23, 23)])];
        assert!(state.shows_name_of(&cursors[0]));

        assert_eq!(state.note_moves(&cursors, start), Some(start + LABEL_SHOWN));
        assert!(state.shows_name_of(&cursors[0]));
        assert_eq!(state.note_moves(&cursors, start + LABEL_SHOWN), None);
        assert!(!state.shows_name_of(&cursors[0]));

        cursors[0].moves = 2;
        state.note_moves(&cursors, start + LABEL_SHOWN);
        assert!(state.shows_name_of(&cursors[0]));
    }

    #[test]
    fn a_remote_selection_has_a_tint_of_its_person() {
        load_fonts();
        let editor = Editor::new("The press stopped.\nAt noon.");
        let tint = presswork_ui::color::mix(LIGHT.page, PERSON, REMOTE_TINT);
        let caret = [bob(&[(19, 19)])];
        let selection = [bob(&[(19, 26)])];

        let without = pixels_near(
            view(&editor, &LIGHT, |action| action).remote_cursors(&caret),
            tint,
        );
        let with = pixels_near(
            view(&editor, &LIGHT, |action| action).remote_cursors(&selection),
            tint,
        );

        assert!(
            with > without + 100,
            "{with} tinted pixels, {without} without"
        );
    }

    #[test]
    fn a_remote_cursor_after_the_text_does_no_harm() {
        load_fonts();
        let editor = Editor::new("Proof");
        let cursors = [bob(&[(2, 400)])];

        let mut ui = simulator(view(&editor, &LIGHT, |action| action).remote_cursors(&cursors));

        assert!(ui.snapshot(&presswork_ui::theme::light()).is_ok());
    }

    #[test]
    fn a_ticket_mark_has_the_ticket_background() {
        load_fonts();
        let editor = Editor::new("The press stopped.\nAt noon.");
        let marks = vec![Mark {
            range: Position::new(19)..Position::new(26),
            kind: MarkKind::Ticket,
        }];

        let without =
            pixels_with_color(view(&editor, &LIGHT, |action| action), LIGHT.editor.ticket);
        let with = pixels_with_color(
            view(&editor, &LIGHT, |action| action).marks(marks),
            LIGHT.editor.ticket,
        );

        assert_eq!(without, 0);
        assert!(with > 100, "{with}");
    }

    #[derive(Debug, Clone, PartialEq)]
    enum Seen {
        Act(Action),
        Top(usize),
    }

    fn tops(
        editor: &Editor,
        scroll_to: Option<(u64, usize)>,
        interact: impl FnOnce(&mut Simulator<'_, Seen>),
    ) -> Vec<usize> {
        load_fonts();
        let mut ui = simulator(
            view(editor, &LIGHT, Seen::Act)
                .on_view(Seen::Top)
                .scroll_to(scroll_to),
        );
        interact(&mut ui);
        ui.into_messages()
            .filter_map(|seen| match seen {
                Seen::Top(line) => Some(line),
                Seen::Act(_) => None,
            })
            .collect()
    }

    fn redraw(ui: &mut Simulator<'_, Seen>) {
        ui.simulate([Event::Window(
            window::Event::RedrawRequested(Instant::now()),
        )]);
    }

    #[test]
    fn a_scroll_reports_the_new_top_line_one_time() {
        let editor = Editor::new(&"line\n".repeat(200));

        let tops = tops(&editor, None, |ui| {
            redraw(ui);
            ui.point_at(first_line(10.0));
            ui.simulate([Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { x: 0.0, y: -3.0 },
            })]);
            redraw(ui);
        });

        assert_eq!(tops, [0, 8]);
    }

    #[test]
    fn a_scroll_request_puts_its_line_at_the_top() {
        let editor = Editor::new(&"line\n".repeat(200));

        let tops = tops(&editor, Some((1, 50)), redraw);

        assert_eq!(tops, [50]);
    }

    #[test]
    fn a_view_that_comes_back_starts_at_the_same_line() {
        let editor = Editor::new(&"line\n".repeat(200));
        let scroll = |ui: &mut Simulator<'_, Seen>| {
            ui.point_at(first_line(10.0));
            ui.simulate([Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { x: 0.0, y: -3.0 },
            })]);
            redraw(ui);
        };

        assert_eq!(tops(&editor, None, scroll), [8]);
        assert_eq!(tops(&editor, None, redraw), [8]);
    }

    #[test]
    fn a_new_width_keeps_the_top_line() {
        load_fonts();
        let editor = Editor::new(&"Each line of this text needs two or three rows.\n".repeat(200));
        let mut state = State {
            viewport: Size::new(400.0, 300.0),
            ..State::default()
        };
        state.lay_out(&editor, None, &LIGHT, 600.0);
        state.scroll_to_line(120);
        let rows = state.layout.height();

        state.lay_out(&editor, None, &LIGHT, 120.0);

        assert!(state.layout.height() > 1.5 * rows);
        assert_eq!(state.top_line(), 120);
    }

    /// Lines with other numbers of rows, more than one frame puts in rows.
    fn chapter() -> String {
        (0..900)
            .map(|line| "Words of a long chapter. ".repeat(line % 13) + "\n")
            .collect()
    }

    fn row_width(state: &State, line: usize) -> f32 {
        state.layout.lines()[line].paragraph.bounds().width
    }

    #[test]
    fn the_lines_in_view_get_a_new_width_first_and_keep_their_place() {
        load_fonts();
        let editor = Editor::new(&chapter());
        let mut state = State {
            viewport: Size::new(400.0, 300.0),
            ..State::default()
        };
        state.lay_out(&editor, None, &LIGHT, 600.0);
        state.scroll_to_line(300);

        state.lay_out(&editor, None, &LIGHT, 200.0);

        assert!(!state.layout.is_wrapped());
        assert_eq!(state.top_line(), 300);
        let bottom = state.scroll - PADDING_TOP + 300.0;
        let last = state.layout.visible(0.0..bottom).last().unwrap().0;
        assert!((300..=last).all(|line| (row_width(&state, line) - 200.0).abs() < 0.5));

        while state.wrap_part(&editor, &LIGHT) {
            assert_eq!(state.top_line(), 300);
        }
        let place = state.scroll - PADDING_TOP - state.layout.lines()[300].top;
        assert!(place.abs() < 0.5, "{place}");
    }

    #[test]
    fn an_edit_shows_the_cursor_also_while_the_lines_get_a_new_width() {
        load_fonts();
        let mut editor = Editor::new(&chapter());
        let mut state = State {
            viewport: Size::new(400.0, 300.0),
            ..State::default()
        };
        state.lay_out(&editor, None, &LIGHT, 600.0);
        state.lay_out(&editor, None, &LIGHT, 200.0);
        let line = editor.document().buffer().line_start(350);

        editor
            .perform(
                Action::MoveTo {
                    position: line,
                    extend: false,
                    goal: None,
                },
                Instant::now(),
            )
            .unwrap();
        state.lay_out(&editor, None, &LIGHT, 200.0);

        let caret = state.layout.caret(line);
        let top = caret.y + PADDING_TOP - state.scroll;
        assert!(top >= 0.0 && top + caret.height <= 300.0, "{top}");
    }

    #[test]
    fn a_view_asks_for_frames_until_each_line_has_the_new_width() {
        load_fonts();
        let editor = Editor::new(&chapter());
        let mut renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
            iced::Font::DEFAULT,
            Pixels(TEXT_SIZE),
            Some("tiny-skia"),
        ))
        .unwrap();
        let view: Element<'_, ()> = view(&editor, &LIGHT, |_| ()).into();
        let mut ui = UserInterface::build(
            view,
            Size::new(800.0, 300.0),
            Cache::default(),
            &mut renderer,
        )
        .relayout(Size::new(300.0, 300.0), &mut renderer);

        let mut frames = 0;
        loop {
            let now = Event::Window(window::Event::RedrawRequested(Instant::now()));
            let (state, _) = ui.update(
                &[now],
                mouse::Cursor::Unavailable,
                &mut renderer,
                &mut clipboard::Null,
                &mut Vec::new(),
            );
            let user_interface::State::Updated { redraw_request, .. } = state else {
                panic!("the view must stay");
            };
            if redraw_request != window::RedrawRequest::NextFrame {
                break;
            }
            frames += 1;
        }

        assert!((1..20).contains(&frames), "{frames}");
    }

    #[test]
    fn an_edit_brings_the_caret_of_a_view_that_comes_back_into_view() {
        load_fonts();
        let mut editor = Editor::new(&"line\n".repeat(200));
        let state = |editor: &Editor| {
            let mut state = State {
                viewport: Size::new(400.0, 300.0),
                ..State::default()
            };
            state.lay_out(editor, None, &LIGHT, 300.0);
            state
        };
        let mut first = state(&editor);
        first.scroll_by(1000.0);
        editor.keep_place(first.place(&editor));

        assert!((state(&editor).scroll - 1000.0).abs() < 0.01);
        editor
            .perform(Action::Insert("x".to_owned()), Instant::now())
            .unwrap();
        assert!(state(&editor).scroll < 1.0);
    }

    #[test]
    fn a_remote_change_does_not_bring_the_caret_into_view() {
        load_fonts();
        let mut editor = Editor::new(&"line\n".repeat(200));
        let mut state = State {
            viewport: Size::new(400.0, 300.0),
            ..State::default()
        };
        let layout =
            |state: &mut State, editor: &Editor| state.lay_out(editor, None, &LIGHT, 300.0);
        layout(&mut state, &editor);
        state.scroll_by(1000.0);

        let end = editor.document().buffer().len();
        editor
            .apply_remote(
                &presswork_text::ChangeSet::new(
                    end,
                    [presswork_text::Edit::insert(Position::new(end), "more")],
                )
                .unwrap(),
                None,
            )
            .unwrap();
        layout(&mut state, &editor);

        assert!(
            (state.scroll - 1000.0).abs() < f32::EPSILON,
            "{}",
            state.scroll
        );
        editor
            .perform(Action::Insert("x".to_owned()), Instant::now())
            .unwrap();
        layout(&mut state, &editor);
        assert!(state.scroll < 1000.0);
    }

    #[test]
    fn the_wheel_and_the_window_focus_give_no_actions() {
        let text = "line\n".repeat(200);

        let actions = actions(&text, |ui| {
            ui.point_at(first_line(10.0));
            ui.simulate([
                Event::Mouse(mouse::Event::WheelScrolled {
                    delta: mouse::ScrollDelta::Lines { x: 0.0, y: -3.0 },
                }),
                Event::Mouse(mouse::Event::WheelScrolled {
                    delta: mouse::ScrollDelta::Pixels { x: 0.0, y: 40.0 },
                }),
                Event::Window(window::Event::Unfocused),
                Event::Window(window::Event::Focused),
                Event::Mouse(mouse::Event::CursorLeft),
            ]);
        });

        assert_eq!(actions, Vec::<Action>::new());
    }
}
