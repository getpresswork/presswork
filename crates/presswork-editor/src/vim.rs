use std::ops::Range;

use presswork_text::{Position, SelectionRange};
use unicode_segmentation::UnicodeSegmentation;

use crate::action::{Action, Motion};
use crate::boundary;
use crate::editor::Editor;
use crate::vim_text as find;

const MOTIONS: &str = "hjkl wbeWBE0^$G{}%;,+-";
const MAX_COUNT: usize = 9999;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VimMode {
    #[default]
    Normal,
    Insert,
    Visual,
    VisualLine,
}

impl VimMode {
    #[must_use]
    pub fn is_visual(self) -> bool {
        matches!(self, Self::Visual | Self::VisualLine)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum VimKey {
    Character { typed: char, latin: char },
    Row(Action),
    Escape,
    Enter,
    Backspace,
    Redo,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VimEffect {
    Act(Action),
    Copy(String),
    Find,
    FindNext,
    FindPrevious,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operator {
    Delete,
    Change,
    Yank,
    Indent,
    Outdent,
}

impl Operator {
    fn of(key: char) -> Option<Self> {
        match key {
            'd' => Some(Self::Delete),
            'c' => Some(Self::Change),
            'y' => Some(Self::Yank),
            '>' => Some(Self::Indent),
            '<' => Some(Self::Outdent),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct CharacterSearch {
    forward: bool,
    till: bool,
}

impl CharacterSearch {
    fn of(key: char) -> Option<Self> {
        let (forward, till) = match key {
            'f' => (true, false),
            't' => (true, true),
            'F' => (false, false),
            'T' => (false, true),
            _ => return None,
        };
        Some(Self { forward, till })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pending {
    Search(CharacterSearch),
    Replace,
    Object { around: bool },
    Go,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Span {
    Exclusive,
    Inclusive,
    Lines,
}

#[derive(Debug, Clone, Default)]
struct Register {
    text: String,
    lines: bool,
}

#[derive(Debug, Clone, Default)]
struct Change {
    keys: Vec<VimKey>,
    typed: Vec<Action>,
}

#[derive(Debug, Default)]
pub struct Vim {
    mode: VimMode,
    count: Option<usize>,
    operator: Option<(Operator, Option<usize>)>,
    pending: Option<Pending>,
    register: Register,
    goal: Option<usize>,
    search: Option<(CharacterSearch, char)>,
    keys: Vec<VimKey>,
    recording: Option<Change>,
    last: Option<Change>,
    own: usize,
}

struct Scene<'a> {
    text: String,
    editor: &'a Editor,
    cursor: usize,
    anchor: usize,
    selected: Range<usize>,
}

impl<'a> Scene<'a> {
    fn new(editor: &'a Editor, mode: VimMode) -> Self {
        let buffer = editor.document().buffer();
        let range = editor.document().selection().primary();
        let cursor = cursor_of(editor, mode);
        let anchor = if range.head < range.anchor {
            boundary::previous_grapheme(buffer, range.anchor)
        } else {
            range.anchor
        };
        Self {
            text: buffer.to_string(),
            editor,
            cursor: cursor.offset(),
            anchor: anchor.offset(),
            selected: range.start().offset()..range.end().offset(),
        }
    }

    fn hides(&self, line: usize) -> bool {
        self.editor
            .folds()
            .iter()
            .any(|fold| fold.start.offset() < line && line <= fold.end.offset())
    }

    fn line_from(&self, count: usize, down: bool) -> Option<usize> {
        let mut line = find::line_start(&self.text, self.cursor);
        let start = line;
        let mut left = count;
        while left > 0 {
            let next = if down {
                find::next_line(&self.text, line)
            } else {
                find::previous_line(&self.text, line)
            };
            let Some(next) = next else {
                break;
            };
            line = next;
            if !self.hides(line) {
                left -= 1;
            }
        }
        (line != start).then_some(line)
    }

    fn line_break(&self) -> &'static str {
        boundary::line_break(self.editor.document().buffer())
    }
}

fn cursor_of(editor: &Editor, mode: VimMode) -> Position {
    let range = editor.document().selection().primary();
    match mode {
        VimMode::Normal => range.start(),
        VimMode::Visual | VimMode::VisualLine if range.head > range.anchor => {
            boundary::previous_grapheme(editor.document().buffer(), range.head)
        }
        VimMode::Insert | VimMode::Visual | VimMode::VisualLine => range.head,
    }
}

fn move_to(offset: usize) -> VimEffect {
    VimEffect::Act(Action::MoveTo {
        position: Position::new(offset),
        extend: false,
        goal: None,
    })
}

fn replace(range: Range<usize>, text: String, cursor: usize) -> VimEffect {
    VimEffect::Act(Action::Replace {
        range: Position::new(range.start)..Position::new(range.end),
        text,
        select: cursor..cursor,
    })
}

fn switch_case(text: &str) -> String {
    text.chars()
        .flat_map(|character| {
            if character.is_uppercase() {
                character.to_lowercase().collect::<Vec<_>>()
            } else {
                character.to_uppercase().collect()
            }
        })
        .collect()
}

impl Vim {
    #[must_use]
    pub fn mode(&self) -> VimMode {
        self.mode
    }

    #[must_use]
    pub fn cursor(&self, editor: &Editor) -> Position {
        cursor_of(editor, self.mode)
    }

    #[must_use]
    pub fn waits_for_row(&self) -> bool {
        self.pending == Some(Pending::Go) && self.operator.is_none()
    }

    pub fn press(&mut self, key: VimKey, editor: &Editor) -> Vec<VimEffect> {
        let before = self.mode;
        let effects = if before == VimMode::Insert {
            if key == VimKey::Escape {
                self.leave_insert()
            } else {
                Vec::new()
            }
        } else if before == VimMode::Normal && !self.waits() && is_character(&key, '.') {
            self.repeat(editor)
        } else {
            self.keys.push(key.clone());
            let effects = self.command(key, &Scene::new(editor, before));
            if !self.waits() {
                self.record(before, &effects);
            }
            effects
        };
        self.own = effects
            .iter()
            .filter(|effect| matches!(effect, VimEffect::Act(_)))
            .count();
        effects
    }

    pub fn typed(&mut self, action: &Action) {
        if self.own > 0 {
            self.own -= 1;
        } else if self.mode == VimMode::Insert {
            if matches!(
                action,
                Action::Insert(_) | Action::Newline | Action::Delete(_) | Action::Paste(_)
            ) {
                if let Some(change) = &mut self.recording {
                    change.typed.push(action.clone());
                }
            } else {
                self.recording = None;
                self.last = None;
            }
        }
    }

    pub fn follow_selection(&mut self, editor: &Editor) {
        self.goal = None;
        let empty = editor.document().selection().primary().is_empty();
        if self.mode == VimMode::Normal && !empty {
            self.reset();
            self.mode = VimMode::Visual;
        } else if self.mode.is_visual() && empty {
            self.mode = VimMode::Normal;
        }
    }

    #[must_use]
    pub fn settle(&self, editor: &Editor) -> Option<Action> {
        if self.mode != VimMode::Normal {
            return None;
        }
        let buffer = editor.document().buffer();
        let selection = editor.document().selection();
        let cursor = cursor_of(editor, self.mode);
        let line = buffer.line_of(cursor);
        let at_end = cursor == buffer.line_end(line) && cursor > buffer.line_start(line);
        let position = if at_end {
            boundary::previous_grapheme(buffer, cursor)
        } else {
            cursor
        };
        let settled = selection.ranges().len() == 1
            && selection.primary().is_empty()
            && selection.primary().head == position;
        (!settled).then(|| Action::MoveTo {
            position,
            extend: false,
            goal: editor.goal(),
        })
    }

    fn waits(&self) -> bool {
        self.count.is_some() || self.operator.is_some() || self.pending.is_some()
    }

    fn reset(&mut self) {
        self.count = None;
        self.operator = None;
        self.pending = None;
        self.keys.clear();
    }

    fn record(&mut self, before: VimMode, effects: &[VimEffect]) {
        let change = Change {
            keys: std::mem::take(&mut self.keys),
            typed: Vec::new(),
        };
        let edits = effects.iter().any(|effect| {
            matches!(
                effect,
                VimEffect::Act(Action::Replace { .. } | Action::ReplaceAll(_))
            )
        });
        if self.mode == VimMode::Insert {
            self.recording = (before == VimMode::Normal).then_some(change);
        } else if edits && before == VimMode::Normal {
            self.last = Some(change);
        }
    }

    fn leave_insert(&mut self) -> Vec<VimEffect> {
        self.mode = VimMode::Normal;
        self.goal = None;
        if let Some(change) = self.recording.take() {
            self.last = Some(change);
        }
        vec![
            VimEffect::Act(Action::SingleCursor),
            VimEffect::Act(Action::Move {
                motion: Motion::LeftInLine,
                extend: false,
            }),
        ]
    }

    fn repeat(&mut self, editor: &Editor) -> Vec<VimEffect> {
        let Some(change) = self.last.clone() else {
            return Vec::new();
        };
        let scene = Scene::new(editor, self.mode);
        let mut effects = Vec::new();
        for key in change.keys {
            effects.extend(self.command(key, &scene));
        }
        if self.mode == VimMode::Insert {
            effects.extend(change.typed.into_iter().map(VimEffect::Act));
            effects.extend(self.leave_insert());
        }
        effects
    }

    fn take_count(&mut self) -> Option<usize> {
        let of_operator = self.operator.as_mut().and_then(|(_, count)| count.take());
        match (of_operator, self.count.take()) {
            (None, count) | (count, None) => count,
            (Some(first), Some(second)) => Some(first.saturating_mul(second).min(MAX_COUNT)),
        }
    }

    fn command(&mut self, key: VimKey, scene: &Scene<'_>) -> Vec<VimEffect> {
        let (typed, latin) = match key {
            VimKey::Character { typed, latin } => (typed, latin),
            VimKey::Enter => ('+', '+'),
            VimKey::Backspace => ('h', 'h'),
            VimKey::Escape => return self.cancel(scene),
            VimKey::Row(action) => {
                self.reset();
                return vec![VimEffect::Act(action)];
            }
            VimKey::Redo => {
                let count = self.take_count().unwrap_or(1);
                self.reset();
                return vec![VimEffect::Act(Action::Redo); count];
            }
        };
        if let Some(pending) = self.pending.take() {
            return self.finish_pending(pending, typed, latin, scene);
        }
        if let Some(digit) = latin.to_digit(10)
            && (digit > 0 || self.count.is_some())
        {
            let digit = usize::try_from(digit).unwrap_or_default();
            self.count = Some((self.count.unwrap_or(0) * 10 + digit).min(MAX_COUNT));
            return Vec::new();
        }
        if let Some(search) = CharacterSearch::of(latin) {
            self.pending = Some(Pending::Search(search));
            return Vec::new();
        }
        if latin == 'g' {
            self.pending = Some(Pending::Go);
            return Vec::new();
        }
        if matches!(latin, 'i' | 'a') && (self.operator.is_some() || self.mode.is_visual()) {
            self.pending = Some(Pending::Object {
                around: latin == 'a',
            });
            return Vec::new();
        }
        if MOTIONS.contains(latin) {
            return self.travel(latin, scene);
        }
        self.goal = None;
        if self.mode.is_visual() {
            self.visual_command(latin, scene)
        } else {
            self.normal_command(latin, scene)
        }
    }

    fn cancel(&mut self, scene: &Scene<'_>) -> Vec<VimEffect> {
        self.reset();
        if self.mode.is_visual() {
            self.mode = VimMode::Normal;
            return vec![move_to(scene.cursor)];
        }
        Vec::new()
    }

    fn finish_pending(
        &mut self,
        pending: Pending,
        typed: char,
        latin: char,
        scene: &Scene<'_>,
    ) -> Vec<VimEffect> {
        match pending {
            Pending::Search(search) => {
                self.search = Some((search, typed));
                let count = self.take_count().unwrap_or(1);
                let target = search_character(scene, search, typed, count, false);
                self.arrive(target, scene)
            }
            Pending::Replace => self.replace_characters(typed, scene),
            Pending::Go if latin == 'g' => {
                let line = self.take_count().unwrap_or(1);
                self.arrive(Some((line_number(&scene.text, line), Span::Lines)), scene)
            }
            Pending::Object { around } => self.object(latin, around, scene),
            Pending::Go => {
                self.reset();
                Vec::new()
            }
        }
    }

    fn travel(&mut self, key: char, scene: &Scene<'_>) -> Vec<VimEffect> {
        let count = self.take_count();
        let target = self.motion(key, count, scene);
        if !matches!(key, 'j' | 'k' | '$') {
            self.goal = None;
        }
        self.arrive(target, scene)
    }

    fn motion(
        &mut self,
        key: char,
        given: Option<usize>,
        scene: &Scene<'_>,
    ) -> Option<(usize, Span)> {
        let text = scene.text.as_str();
        let count = given.unwrap_or(1);
        let times = |step: &dyn Fn(usize) -> usize| {
            let mut at = scene.cursor;
            for _ in 0..count {
                let next = step(at);
                if next == at {
                    break;
                }
                at = next;
            }
            at
        };
        let big = key.is_ascii_uppercase();
        match key {
            'h' => Some((times(&|at| find::previous(text, at)), Span::Exclusive)),
            'l' | ' ' => Some((times(&|at| find::next(text, at)), Span::Exclusive)),
            'j' | 'k' => {
                let goal = self
                    .goal
                    .unwrap_or_else(|| find::column(text, scene.cursor));
                self.goal = Some(goal);
                let line = scene.line_from(count, key == 'j')?;
                Some((find::at_column(text, line, goal), Span::Lines))
            }
            '+' | '-' => {
                let line = scene.line_from(count, key == '+')?;
                Some((find::indentation(text, line), Span::Lines))
            }
            'w' | 'W' => Some(self.next_word(count, big, scene)),
            'b' | 'B' => Some((
                times(&|at| find::word_backward(text, at, big)),
                Span::Exclusive,
            )),
            'e' | 'E' => Some((times(&|at| find::word_end(text, at, big)), Span::Inclusive)),
            '0' => Some((find::line_start(text, scene.cursor), Span::Exclusive)),
            '^' => Some((find::indentation(text, scene.cursor), Span::Exclusive)),
            '$' => {
                self.goal = Some(usize::MAX);
                let line = scene.line_from(count - 1, true).unwrap_or(scene.cursor);
                Some((find::line_end(text, line), Span::Exclusive))
            }
            'G' => {
                let line = given.unwrap_or(usize::MAX);
                Some((line_number(text, line), Span::Lines))
            }
            '}' => Some((
                times(&|at| find::paragraph_forward(text, at)),
                Span::Exclusive,
            )),
            '{' => Some((
                times(&|at| find::paragraph_backward(text, at)),
                Span::Exclusive,
            )),
            '%' => find::next_match(text, scene.cursor).map(|at| (at, Span::Inclusive)),
            ';' | ',' => {
                let (mut search, character) = self.search?;
                search.forward ^= key == ',';
                search_character(scene, search, character, count, true)
            }
            _ => None,
        }
    }

    fn next_word(&self, count: usize, big: bool, scene: &Scene<'_>) -> (usize, Span) {
        let text = scene.text.as_str();
        let operator = self.operator.map(|(operator, _)| operator);
        if operator == Some(Operator::Change) && !find::is_space(text, scene.cursor) {
            let mut at = find::previous(text, find::run(text, scene.cursor, big).end);
            for _ in 1..count {
                at = find::word_end(text, at, big);
            }
            return (at, Span::Inclusive);
        }
        let mut at = scene.cursor;
        for _ in 0..count {
            at = find::word_forward(text, at, big);
        }
        if operator.is_some() && text[scene.cursor..at].contains('\n') {
            let words = scene.cursor.max(text[..at].trim_end().len());
            at = find::line_end(text, words);
        }
        (at, Span::Exclusive)
    }

    fn arrive(&mut self, target: Option<(usize, Span)>, scene: &Scene<'_>) -> Vec<VimEffect> {
        let operator = self.operator.take();
        let Some((to, span)) = target else {
            self.reset();
            return Vec::new();
        };
        let Some((operator, _)) = operator else {
            if self.mode.is_visual() {
                let to = find::on_character(&scene.text, to);
                return vec![self.select(scene.anchor, to, scene)];
            }
            return vec![move_to(find::on_character(&scene.text, to))];
        };
        let (first, last) = (scene.cursor.min(to), scene.cursor.max(to));
        match span {
            Span::Exclusive => self.operate(operator, first..last, scene),
            Span::Inclusive => self.operate(operator, first..find::next(&scene.text, last), scene),
            Span::Lines => self.operate_lines(operator, first, last, scene),
        }
    }

    fn select(&self, anchor: usize, cursor: usize, scene: &Scene<'_>) -> VimEffect {
        let text = scene.text.as_str();
        let lines = self.mode == VimMode::VisualLine;
        let before = |at: usize| {
            if lines {
                find::line_start(text, at)
            } else {
                at
            }
        };
        let after = |at: usize| {
            if lines || at == find::line_end(text, at) {
                find::next_line(text, at).unwrap_or(text.len())
            } else {
                find::next(text, at)
            }
        };
        let (anchor, head) = if cursor < anchor {
            (after(anchor), before(cursor))
        } else {
            (before(anchor), after(cursor))
        };
        VimEffect::Act(Action::Select(SelectionRange::new(
            Position::new(anchor),
            Position::new(head),
        )))
    }

    fn object(&mut self, name: char, around: bool, scene: &Scene<'_>) -> Vec<VimEffect> {
        let text = scene.text.as_str();
        self.count = None;
        let operator = self.operator.take().map(|(operator, _)| operator);
        if name == 'p' {
            let (first, last) = find::paragraph(text, scene.cursor, around);
            return if let Some(operator) = operator {
                self.operate_lines(operator, first, last, scene)
            } else {
                self.mode = VimMode::VisualLine;
                vec![self.select(first, last, scene)]
            };
        }
        let range = match name {
            'w' | 'W' => Some(find::word(text, scene.cursor, name == 'W', around)),
            _ => find::between(text, scene.cursor, name, around),
        };
        match (range, operator) {
            (Some(range), Some(operator)) => self.operate(operator, range, scene),
            (Some(range), None) if !range.is_empty() => {
                self.mode = VimMode::Visual;
                vec![VimEffect::Act(Action::Select(SelectionRange::new(
                    Position::new(range.start),
                    Position::new(range.end),
                )))]
            }
            _ => Vec::new(),
        }
    }

    fn operate(
        &mut self,
        operator: Operator,
        range: Range<usize>,
        scene: &Scene<'_>,
    ) -> Vec<VimEffect> {
        if matches!(operator, Operator::Indent | Operator::Outdent) {
            return self.operate_lines(operator, range.start, range.end, scene);
        }
        self.mode = if operator == Operator::Change {
            VimMode::Insert
        } else {
            VimMode::Normal
        };
        if range.is_empty() {
            return vec![move_to(range.start)];
        }
        let text = scene.text[range.clone()].to_owned();
        self.register = Register {
            text: text.clone(),
            lines: false,
        };
        if operator == Operator::Yank {
            return vec![VimEffect::Copy(text), move_to(range.start)];
        }
        vec![replace(range, String::new(), 0)]
    }

    fn operate_lines(
        &mut self,
        operator: Operator,
        first: usize,
        last: usize,
        scene: &Scene<'_>,
    ) -> Vec<VimEffect> {
        self.mode = VimMode::Normal;
        let text = scene.text.as_str();
        let start = find::line_start(text, first);
        let end = find::line_end(text, last);
        let after = find::next_line(text, last);
        if matches!(operator, Operator::Indent | Operator::Outdent) {
            let step = scene.editor.indent();
            return shift_lines(text, start, last, operator == Operator::Indent, step);
        }
        self.register = Register {
            text: format!("{}{}", &text[start..end], scene.line_break()),
            lines: true,
        };
        match operator {
            Operator::Yank => vec![
                VimEffect::Copy(self.register.text.clone()),
                move_to(scene.cursor.min(first)),
            ],
            Operator::Change => {
                self.mode = VimMode::Insert;
                let start = find::indentation(text, start);
                vec![replace(start..end.max(start), String::new(), 0)]
            }
            _ => {
                let range = match after {
                    Some(after) => start..after,
                    None if start > 0 => find::line_end(text, start - 1)..end,
                    None => start..end,
                };
                vec![replace(range, String::new(), 0)]
            }
        }
    }

    fn normal_command(&mut self, key: char, scene: &Scene<'_>) -> Vec<VimEffect> {
        let text = scene.text.as_str();
        if let Some(operator) = Operator::of(key) {
            if let Some((waiting, _)) = self.operator {
                if waiting != operator {
                    self.reset();
                    return Vec::new();
                }
                return self.whole_lines(operator, scene);
            }
            self.operator = Some((operator, self.count.take()));
            return Vec::new();
        }
        if self.operator.is_some() {
            self.reset();
            return Vec::new();
        }
        let shortcut = match key {
            'x' => Some((Operator::Delete, 'l')),
            'X' => Some((Operator::Delete, 'h')),
            'D' => Some((Operator::Delete, '$')),
            'C' => Some((Operator::Change, '$')),
            's' => Some((Operator::Change, 'l')),
            _ => None,
        };
        if let Some((operator, motion)) = shortcut {
            self.operator = Some((operator, None));
            return self.travel(motion, scene);
        }
        match key {
            'S' => return self.whole_lines(Operator::Change, scene),
            'Y' => return self.whole_lines(Operator::Yank, scene),
            'r' => {
                self.pending = Some(Pending::Replace);
                return Vec::new();
            }
            _ => {}
        }
        let count = self.take_count().unwrap_or(1);
        match key {
            'i' => self.insert_at(scene.cursor),
            'a' => self.insert_at(find::next(text, scene.cursor)),
            'I' => self.insert_at(find::indentation(text, scene.cursor)),
            'A' => self.insert_at(find::line_end(text, scene.cursor)),
            'o' | 'O' => self.open_line(key == 'o', scene),
            'p' | 'P' => self.put(count, key == 'p', scene),
            'J' => {
                let last = scene.line_from(count.max(2) - 1, true);
                last.map_or_else(Vec::new, |last| join(text, scene.cursor, last))
            }
            '~' => {
                let end = (0..count).fold(scene.cursor, |at, _| find::next(text, at));
                let switched = switch_case(&text[scene.cursor..end]);
                let length = switched.len();
                vec![replace(scene.cursor..end, switched, length)]
            }
            'u' => vec![VimEffect::Act(Action::Undo); count],
            'v' | 'V' => {
                self.mode = if key == 'v' {
                    VimMode::Visual
                } else {
                    VimMode::VisualLine
                };
                vec![self.select(scene.cursor, scene.cursor, scene)]
            }
            _ => search_command(key),
        }
    }

    fn visual_command(&mut self, key: char, scene: &Scene<'_>) -> Vec<VimEffect> {
        let text = scene.text.as_str();
        let operator = match key {
            'x' => Some(Operator::Delete),
            's' => Some(Operator::Change),
            _ => Operator::of(key),
        };
        let selected = scene.selected.clone();
        let (first, last) = (
            scene.cursor.min(scene.anchor),
            scene.cursor.max(scene.anchor),
        );
        if let Some(operator) = operator {
            self.count = None;
            return if self.mode == VimMode::VisualLine {
                self.operate_lines(operator, first, last, scene)
            } else {
                self.operate(operator, selected, scene)
            };
        }
        self.count = None;
        match key {
            'v' | 'V' => {
                let mode = if key == 'v' {
                    VimMode::Visual
                } else {
                    VimMode::VisualLine
                };
                if self.mode == mode {
                    return self.cancel(scene);
                }
                self.mode = mode;
                vec![self.select(scene.anchor, scene.cursor, scene)]
            }
            'o' => vec![self.select(scene.cursor, scene.anchor, scene)],
            'r' => {
                self.pending = Some(Pending::Replace);
                Vec::new()
            }
            'J' => {
                self.mode = VimMode::Normal;
                let last = if find::line_start(text, last) == find::line_start(text, first) {
                    find::next_line(text, last)
                } else {
                    Some(last)
                };
                last.map_or_else(Vec::new, |last| join(text, first, last))
            }
            'u' | 'U' | '~' => {
                self.mode = VimMode::Normal;
                let old = &text[selected.clone()];
                let new = match key {
                    'u' => old.to_lowercase(),
                    'U' => old.to_uppercase(),
                    _ => switch_case(old),
                };
                vec![replace(selected, new, 0)]
            }
            'p' | 'P' => {
                let register = Register {
                    text: text[selected.clone()].to_owned(),
                    lines: self.mode == VimMode::VisualLine,
                };
                self.mode = VimMode::Normal;
                let new = std::mem::replace(&mut self.register, register);
                vec![replace(selected, new.text, 0)]
            }
            _ => search_command(key),
        }
    }

    fn whole_lines(&mut self, operator: Operator, scene: &Scene<'_>) -> Vec<VimEffect> {
        let count = self.take_count().unwrap_or(1);
        self.operator = None;
        let last = scene.line_from(count - 1, true).unwrap_or(scene.cursor);
        self.operate_lines(operator, scene.cursor, last, scene)
    }

    fn insert_at(&mut self, at: usize) -> Vec<VimEffect> {
        self.mode = VimMode::Insert;
        vec![move_to(at)]
    }

    fn open_line(&mut self, below: bool, scene: &Scene<'_>) -> Vec<VimEffect> {
        self.mode = VimMode::Insert;
        let text = scene.text.as_str();
        let start = find::line_start(text, scene.cursor);
        let indentation = &text[start..find::indentation(text, scene.cursor)];
        if below {
            let new = format!("{}{indentation}", scene.line_break());
            let end = find::line_end(text, scene.cursor);
            let length = new.len();
            return vec![replace(end..end, new, length)];
        }
        let new = format!("{indentation}{}", scene.line_break());
        vec![replace(start..start, new, indentation.len())]
    }

    fn put(&self, count: usize, after: bool, scene: &Scene<'_>) -> Vec<VimEffect> {
        let text = scene.text.as_str();
        if self.register.text.is_empty() {
            return Vec::new();
        }
        let new = self.register.text.repeat(count);
        if !self.register.lines {
            let at = if after {
                find::next(text, scene.cursor)
            } else {
                scene.cursor
            };
            let last = new
                .grapheme_indices(true)
                .next_back()
                .filter(|_| !new.contains('\n'))
                .map_or(0, |(index, _)| index);
            return vec![replace(at..at, new, last)];
        }
        let indentation = find::indentation(&new, 0);
        if !after {
            let at = find::line_start(text, scene.cursor);
            return vec![replace(at..at, new, indentation)];
        }
        if let Some(at) = find::next_line(text, scene.cursor) {
            return vec![replace(at..at, new, indentation)];
        }
        let line_break = scene.line_break();
        let new = format!("{line_break}{}", new.trim_end_matches(['\r', '\n']));
        let cursor = line_break.len() + indentation;
        vec![replace(text.len()..text.len(), new, cursor)]
    }

    fn replace_characters(&mut self, with: char, scene: &Scene<'_>) -> Vec<VimEffect> {
        let text = scene.text.as_str();
        if self.mode.is_visual() {
            self.reset();
            self.mode = VimMode::Normal;
            let new: String = text[scene.selected.clone()]
                .graphemes(true)
                .map(|old| {
                    if old.contains('\n') {
                        old.to_owned()
                    } else {
                        with.to_string()
                    }
                })
                .collect();
            return vec![replace(scene.selected.clone(), new, 0)];
        }
        let count = self.take_count().unwrap_or(1);
        let mut end = scene.cursor;
        for _ in 0..count {
            let next = find::next(text, end);
            if next == end {
                return Vec::new();
            }
            end = next;
        }
        let cursor = with.len_utf8() * (count - 1);
        vec![replace(
            scene.cursor..end,
            with.to_string().repeat(count),
            cursor,
        )]
    }
}

fn is_character(key: &VimKey, wanted: char) -> bool {
    matches!(key, VimKey::Character { latin, .. } if *latin == wanted)
}

fn search_command(key: char) -> Vec<VimEffect> {
    match key {
        '/' => vec![VimEffect::Find],
        'n' => vec![VimEffect::FindNext],
        'N' => vec![VimEffect::FindPrevious],
        _ => Vec::new(),
    }
}

fn line_number(text: &str, line: usize) -> usize {
    let mut at = 0;
    for _ in 1..line {
        let Some(next) = find::next_line(text, at) else {
            break;
        };
        at = next;
    }
    find::indentation(text, at)
}

fn search_character(
    scene: &Scene<'_>,
    search: CharacterSearch,
    character: char,
    count: usize,
    again: bool,
) -> Option<(usize, Span)> {
    let text = scene.text.as_str();
    if search.forward {
        let from = find::next(text, scene.cursor);
        let from = if search.till && again {
            find::next(text, from)
        } else {
            from
        };
        let (index, _) = text[from..find::line_end(text, from)]
            .match_indices(character)
            .nth(count - 1)?;
        let found = from + index;
        let to = if search.till {
            find::previous(text, found)
        } else {
            found
        };
        return Some((to, Span::Inclusive));
    }
    let start = find::line_start(text, scene.cursor);
    let until = if search.till && again {
        find::previous(text, scene.cursor)
    } else {
        scene.cursor
    };
    let (index, _) = text[start..until]
        .rmatch_indices(character)
        .nth(count - 1)?;
    let found = start + index;
    let to = if search.till {
        found + character.len_utf8()
    } else {
        found
    };
    Some((to, Span::Exclusive))
}

fn shift_lines(text: &str, start: usize, last: usize, indent: bool, step: usize) -> Vec<VimEffect> {
    let mut edits = Vec::new();
    let mut line = Some(start);
    while let Some(at) = line.filter(|at| *at <= last) {
        if indent && !find::is_blank(text, at) {
            edits.push((at, 0, " ".repeat(step)));
        } else if !indent {
            let spaces = text[at..].chars().take(step);
            let width = spaces.take_while(|character| *character == ' ').count();
            let width = if text[at..].starts_with('\t') {
                1
            } else {
                width
            };
            if width > 0 {
                edits.push((at, width, String::new()));
            }
        }
        line = find::next_line(text, at);
    }
    if edits.is_empty() {
        return Vec::new();
    }
    let first = edits.iter().find(|(at, ..)| *at == start);
    let cursor = first.map_or(find::indentation(text, start), |(_, width, new)| {
        find::indentation(text, start) + new.len() - width
    });
    let edits = edits
        .into_iter()
        .map(|(at, width, new)| (Position::new(at)..Position::new(at + width), new))
        .collect();
    vec![VimEffect::Act(Action::ReplaceAll(edits)), move_to(cursor)]
}

fn join(text: &str, first: usize, last: usize) -> Vec<VimEffect> {
    let mut edits = Vec::new();
    let mut line = first;
    while let Some(next) = find::next_line(text, line).filter(|next| *next <= last) {
        let end = find::line_end(text, line);
        let start = find::indentation(text, next);
        let glued = find::line_end(text, next) == start
            || text[start..].starts_with(')')
            || text[..end].ends_with(' ');
        let space = if glued { "" } else { " " };
        edits.push((Position::new(end)..Position::new(start), space.to_owned()));
        line = next;
    }
    let Some((joined, _)) = edits.first() else {
        return Vec::new();
    };
    let joined = joined.start.offset();
    vec![VimEffect::Act(Action::ReplaceAll(edits)), move_to(joined)]
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    struct Session {
        vim: Vim,
        editor: Editor,
        copied: Vec<String>,
    }

    impl Session {
        fn new(marked: &str) -> Self {
            let at = marked.find('|').unwrap();
            let mut editor = Editor::new(&marked.replacen('|', "", 1));
            let start = Action::MoveTo {
                position: Position::new(at),
                extend: false,
                goal: None,
            };
            editor.perform(start, Instant::now()).unwrap();
            Self {
                vim: Vim::default(),
                editor,
                copied: Vec::new(),
            }
        }

        fn act(&mut self, action: Action) {
            self.vim.typed(&action);
            self.editor.perform(action, Instant::now()).unwrap();
        }

        fn keys(&mut self, keys: &str) -> &mut Self {
            for key in keys.chars() {
                let key = match key {
                    '\u{1b}' => VimKey::Escape,
                    '\n' if self.vim.mode() == VimMode::Insert => {
                        self.act(Action::Newline);
                        continue;
                    }
                    '\n' => VimKey::Enter,
                    '\u{12}' => VimKey::Redo,
                    typed if self.vim.mode() == VimMode::Insert => {
                        self.act(Action::Insert(typed.to_string()));
                        continue;
                    }
                    typed => VimKey::Character {
                        typed,
                        latin: typed,
                    },
                };
                for effect in self.vim.press(key, &self.editor) {
                    match effect {
                        VimEffect::Act(action) => self.act(action),
                        VimEffect::Copy(text) => self.copied.push(text),
                        VimEffect::Find | VimEffect::FindNext | VimEffect::FindPrevious => {}
                    }
                }
                if let Some(action) = self.vim.settle(&self.editor) {
                    self.act(action);
                }
            }
            self
        }

        fn marked(&self) -> String {
            let mut text = self.editor.document().buffer().to_string();
            text.insert(self.vim.cursor(&self.editor).offset(), '|');
            text
        }

        fn selected(&self) -> String {
            self.editor.selected_text()
        }
    }

    fn after(marked: &str, keys: &str) -> String {
        Session::new(marked).keys(keys).marked()
    }

    #[track_caller]
    fn check(cases: &[(&str, &str, &str)]) {
        for (before, keys, expected) in cases {
            assert_eq!(after(before, keys), *expected, "{keys:?} on {before:?}");
        }
    }

    #[test]
    fn motions_move_the_cursor() {
        check(&[
            ("a|bc", "h", "|abc"),
            ("ab|c", "l", "ab|c"),
            ("|abc\nd\nefg", "2lj", "abc\n|d\nefg"),
            ("|abc\nd\nefg", "2ljj", "abc\nd\nef|g"),
            ("|abc\ndef", "$j", "abc\nde|f"),
            ("one\ntwo\nth|ree", "2k", "on|e\ntwo\nthree"),
            ("|one two", "w", "one |two"),
            ("|one two", "e", "on|e two"),
            ("one tw|o", "b", "one |two"),
            ("|a.b c", "W", "a.b |c"),
            ("  ab|c", "^", "  |abc"),
            ("  ab|c", "0", "|  abc"),
            ("|abc", "$", "ab|c"),
            ("|a\nb\nc", "G", "a\nb\n|c"),
            ("a\nb\n|c", "gg", "|a\nb\nc"),
            ("|a\nb\nc", "2G", "a\n|b\nc"),
            ("|a\n\nb", "}", "a\n|\nb"),
            ("|f(a)", "%", "f(a|)"),
            ("|a\n  b", "\n", "a\n  |b"),
        ]);
    }

    #[test]
    fn a_search_for_a_character_stays_in_the_line() {
        check(&[
            ("|a.b.c", "f.", "a|.b.c"),
            ("|a.b.c", "2f.", "a.b|.c"),
            ("|a.b.c", "t.", "|a.b.c"),
            ("|abc.d.", "t.;", "abc.|d."),
            ("|a.b.c", "f.;", "a.b|.c"),
            ("a.b.|c", "F.", "a.b|.c"),
            ("a.b.|c", "F.;,", "a.b|.c"),
            ("|a\n.", "f.", "|a\n."),
        ]);
    }

    #[test]
    fn delete_uses_a_motion_an_object_or_lines() {
        check(&[
            ("|one two", "dw", "|two"),
            ("one |two\nthree", "dw", "one| \nthree"),
            ("|one two three", "d2w", "|three"),
            ("|one two three four", "2d2w", "|"),
            ("one| two", "D", "on|e"),
            ("|abc", "x", "|bc"),
            ("ab|c", "x", "a|b"),
            ("|abcd", "3x", "|d"),
            ("a|bc", "X", "|bc"),
            ("a\n|b\nc", "dd", "a\n|c"),
            ("a\n|b", "dd", "|a"),
            ("|a\nb\nc", "dj", "|c"),
            ("|a\nb\nc", "2dd", "|c"),
            ("a.b|c.d", "df.", "a.b|d"),
            ("one t|wo three", "diw", "one | three"),
            ("one t|wo three", "daw", "one |three"),
            ("f(a|b, c)", "di(", "f(|)"),
            ("a $x| + 1$ b", "di$", "a $|$ b"),
            ("a\nb|\n\nc", "dap", "|c"),
            ("a\n|b", "dk", "|"),
        ]);
    }

    #[test]
    fn change_opens_the_insert_mode() {
        check(&[
            ("|one two", "cwX\u{1b}", "|X two"),
            ("|one two", "C", "|"),
            ("  o|ne\ntwo", "ccX\u{1b}", "  |X\ntwo"),
            ("\"o|ld\"", "ci\"new\u{1b}", "\"ne|w\""),
            ("|abc", "sX\u{1b}", "|Xbc"),
            ("a|b", "iX\u{1b}", "a|Xb"),
            ("|ab", "aX\u{1b}", "a|Xb"),
            ("  a|b", "IX\u{1b}", "  |Xab"),
            ("|ab", "AX\u{1b}", "ab|X"),
            ("  a|b\nc", "oX\u{1b}", "  ab\n  |X\nc"),
            ("  a|b", "OX\u{1b}", "  |X\n  ab"),
        ]);
    }

    #[test]
    fn yank_and_put_use_the_register() {
        check(&[
            ("|one two", "yw$p", "one twoone| "),
            ("|a\nb", "yyp", "a\n|a\nb"),
            ("a\n|b", "yyp", "a\nb\n|b"),
            ("|a\nb", "ddp", "b\n|a"),
            ("a\n|b", "yyP", "a\n|b\nb"),
            ("|ab", "xp", "b|a"),
            ("|ab", "x3p", "baa|a"),
        ]);
        let mut session = Session::new("|one two");
        session.keys("yiw");
        assert_eq!(session.copied, ["one"]);
    }

    #[test]
    fn visual_mode_includes_the_character_at_the_cursor() {
        let mut session = Session::new("|one two");
        session.keys("ve");
        assert_eq!(session.selected(), "one");
        assert_eq!(session.marked(), "on|e two");
        session.keys("d");
        assert_eq!(session.marked(), "| two");

        check(&[
            ("on|e two", "vbd", "| two"),
            ("|one", "vlo\u{1b}", "|one"),
            ("|a\nb\nc", "Vjd", "|c"),
            ("a\nb\n|c", "Vkd", "|a"),
            ("|one two", "wviwUb", "|one TWO"),
            ("|one two", "yiwwviwp", "one |one"),
            ("|a\nb\nc", "VjJ", "a| b\nc"),
            ("|abc", "vlrx", "|xxc"),
        ]);
    }

    #[test]
    fn a_selection_with_the_mouse_opens_the_visual_mode() {
        let mut session = Session::new("one |two");
        session.act(Action::SelectWord(Position::new(5)));
        session.vim.follow_selection(&session.editor);
        assert_eq!(session.vim.mode(), VimMode::Visual);

        session.keys("d");
        assert_eq!(session.marked(), "one| ");
    }

    #[test]
    fn other_changes_keep_the_normal_mode() {
        check(&[
            ("|a\n  b", "J", "a| b"),
            ("|a\nb\nc", "3J", "a| b c"),
            ("|aBc", "2~", "Ab|c"),
            ("|abc", "rx", "|xbc"),
            ("|abc", "2rx", "x|xc"),
            ("|abc", "4rx", "|abc"),
            ("|a\nb", ">j", "  |a\n  b"),
            ("    |a", "<<", "  |a"),
        ]);
    }

    #[test]
    fn undo_and_redo_have_keys() {
        check(&[
            ("|one two", "dwu", "|one two"),
            ("|one two", "dwu\u{12}", "|two"),
        ]);
    }

    #[test]
    fn a_point_repeats_the_last_change() {
        check(&[
            ("|a b c d", "dw..", "|d"),
            ("|one two", "cwX\u{1b}w.", "X |X"),
            ("|a\nb", "Ax\u{1b}j.", "ax\nb|x"),
            ("|abcdef", "2x.", "|ef"),
        ]);
    }

    #[test]
    fn an_unknown_command_or_escape_clears_the_keys() {
        check(&[
            ("|one two", "dz", "|one two"),
            ("|one two", "d\u{1b}w", "one |two"),
            ("|one two", "3\u{1b}x", "|ne two"),
        ]);
    }

    #[test]
    fn letters_with_accents_and_other_scripts_are_one_character() {
        check(&[
            ("|e\u{301}a", "x", "|a"),
            ("|\u{43c}\u{438}\u{440} a", "w", "\u{43c}\u{438}\u{440} |a"),
            ("|\u{65e5}\u{672c}", "l", "\u{65e5}|\u{672c}"),
        ]);
    }
}
