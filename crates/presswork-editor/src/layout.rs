use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use iced::advanced::graphics::text::Paragraph;
use iced::advanced::graphics::text::cosmic_text::{Cursor, LayoutRun};
use iced::advanced::text::{self, Paragraph as _, Span, Text};
use iced::alignment::Vertical;
use iced::font::{Style as FontStyle, Weight};
use iced::{Color, Font, Pixels, Point, Rectangle, Size};
use presswork_text::Position;
use presswork_ui::color::Colors;
use presswork_ui::font;

use crate::editor::Editor;
use crate::highlight::{Highlighter, Language, Role, Style};

pub(crate) const TEXT_SIZE: f32 = 14.0;
pub(crate) const LINE_HEIGHT: f32 = 1.6;
const BREAK_WIDTH: f32 = TEXT_SIZE * 0.5;
/// The bytes of text that one frame puts in new rows, besides the lines in view. A
/// computer needs a few milliseconds for them.
const PART: usize = 32_000;

pub(crate) fn row_height() -> f32 {
    TEXT_SIZE * LINE_HEIGHT
}

#[derive(Debug, Clone)]
pub(crate) struct Line {
    pub(crate) start: usize,
    pub(crate) len: usize,
    pub(crate) top: f32,
    pub(crate) height: f32,
    pub(crate) hidden: bool,
    pub(crate) paragraph: Paragraph,
    hash: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Key {
    editor: u64,
    revision: u64,
    folds: u64,
    width: u32,
    colors: Colors,
    language: Option<Language>,
}

#[derive(Debug, Default)]
pub(crate) struct Layout {
    lines: Vec<Line>,
    key: Option<Key>,
    cache: HashMap<u64, Paragraph>,
    /// The first line that can still have the rows of an earlier width.
    unwrapped: usize,
}

impl Layout {
    /// To put a long text in rows for a new width takes much more time than a frame has.
    /// Thus only the first part gets its rows here. `wrap_screen` and `wrap_part` do the
    /// rest.
    pub(crate) fn update(
        &mut self,
        editor: &Editor,
        highlighter: &mut Highlighter,
        colors: &Colors,
        width: f32,
    ) {
        let key = Key {
            editor: editor.id(),
            revision: editor.revision(),
            folds: editor.fold_revision(),
            width: width.to_bits(),
            colors: *colors,
            language: highlighter.language(),
        };
        if self.key == Some(key) {
            return;
        }
        let only_width = self.key.is_some_and(|old| {
            Key {
                width: key.width,
                ..old
            } == key
        });
        if only_width {
            self.key = Some(key);
            self.unwrapped = 0;
            self.wrap_part(editor, highlighter, colors);
            return;
        }
        if self.key.is_none_or(|old| old.colors != *colors) {
            self.cache.clear();
        }
        let is_same_look = self.key.is_some_and(|old| {
            highlighter.version() == Some((old.editor, old.revision))
                && Key {
                    revision: key.revision,
                    folds: key.folds,
                    ..old
                } == key
        });
        let changed = highlighter.sync(editor);
        let new_len = editor.document().buffer().len();
        self.key = Some(key);
        if is_same_look && changed != (0..new_len) {
            self.shape_lines(editor, highlighter, colors, changed);
        } else {
            self.shape_all(editor, highlighter, colors);
        }
        for line in &mut self.lines {
            let is_hidden = editor
                .folds()
                .iter()
                .any(|fold| fold.start.offset() <= line.start && line.start < fold.end.offset());
            if line.hidden != is_hidden {
                line.hidden = is_hidden;
                line.height = height(&line.paragraph, is_hidden);
            }
        }
        self.wrap_part(editor, highlighter, colors);
    }

    fn shape_all(&mut self, editor: &Editor, highlighter: &Highlighter, colors: &Colors) {
        let lines = 0..editor.document().buffer().line_count();
        let earlier = std::mem::take(&mut self.cache);
        self.lines = self.shaped(editor, highlighter, colors, lines, earlier);
        self.unwrapped = 0;
    }

    /// Shapes only the lines of an edit. The text before and after the changed range is the
    /// same as before, so the other lines only move.
    fn shape_lines(
        &mut self,
        editor: &Editor,
        highlighter: &Highlighter,
        colors: &Colors,
        changed: Range<usize>,
    ) {
        let buffer = editor.document().buffer();
        let line_of = |offset| buffer.line_of(Position::new(offset));
        // A line break of two characters can be half in the range. Thus one more line on each
        // side is new.
        let first = line_of(changed.start).saturating_sub(1);
        let last = (line_of(changed.end) + 1).min(buffer.line_count() - 1);
        let after = buffer.line_count() - 1 - last;
        let old = first..self.lines.len() - after;
        let (old_len, new_len) = (self.text_len(), buffer.len());

        let new = self.shaped(editor, highlighter, colors, first..last + 1, HashMap::new());
        let end = first + new.len();
        if self.unwrapped >= old.end {
            self.unwrapped = self.unwrapped - old.end + end;
        } else {
            self.unwrapped = self.unwrapped.min(first);
        }
        let gone: Vec<u64> = self.lines.splice(old, new).map(|line| line.hash).collect();
        for line in &mut self.lines[end..] {
            line.start = line.start + new_len - old_len;
        }
        for hash in gone {
            if self.lines.iter().all(|line| line.hash != hash) {
                self.cache.remove(&hash);
            }
        }
        for index in first..end {
            self.wrap(editor, highlighter, colors, index);
        }
    }

    /// The paragraphs of some lines. A line with the text and the colors of an earlier line
    /// takes its paragraph.
    fn shaped(
        &mut self,
        editor: &Editor,
        highlighter: &Highlighter,
        colors: &Colors,
        lines: Range<usize>,
        mut earlier: HashMap<u64, Paragraph>,
    ) -> Vec<Line> {
        let buffer = editor.document().buffer();
        let width = self.key.map_or(0.0, |key| f32::from_bits(key.width));
        let text = buffer.line_start(lines.start).offset()..buffer.line_end(lines.end - 1).offset();
        let spans = highlighter.spans(text);
        let mut next_span = 0;
        #[cfg(test)]
        tests::READ.set(tests::READ.get() + lines.len());
        lines
            .map(|index| {
                let start = buffer.line_start(index).offset();
                let end = buffer.line_end(index).offset();
                let text = buffer.line(index).unwrap_or_default();
                let pieces = pieces(&spans, &mut next_span, start..end);
                let hash = hash_line(&text, &pieces);
                let paragraph = self
                    .cache
                    .get(&hash)
                    .cloned()
                    .or_else(|| earlier.remove(&hash))
                    .unwrap_or_else(|| shape(&text, &pieces, colors, width));
                self.cache.insert(hash, paragraph.clone());
                Line {
                    start,
                    len: end - start,
                    top: 0.0,
                    height: height(&paragraph, false),
                    hidden: false,
                    paragraph,
                    hash,
                }
            })
            .collect()
    }

    /// Whether each line has the rows of the current width.
    pub(crate) fn is_wrapped(&self) -> bool {
        self.unwrapped >= self.lines.len()
    }

    /// Puts the lines from `first` in rows until they fill the height.
    pub(crate) fn wrap_screen(
        &mut self,
        editor: &Editor,
        highlighter: &Highlighter,
        colors: &Colors,
        first: usize,
        height: f32,
    ) {
        if self.is_wrapped() {
            return;
        }
        let mut filled = 0.0;
        for index in first..self.lines.len() {
            if filled >= height {
                break;
            }
            self.wrap(editor, highlighter, colors, index);
            filled += self.lines[index].height;
        }
        self.stack();
    }

    /// Puts the next part of the text in rows.
    pub(crate) fn wrap_part(
        &mut self,
        editor: &Editor,
        highlighter: &Highlighter,
        colors: &Colors,
    ) {
        let mut done = 0;
        while !self.is_wrapped() && done < PART {
            if self.wrap(editor, highlighter, colors, self.unwrapped) {
                done += self.lines[self.unwrapped].len;
            }
            self.unwrapped += 1;
        }
        self.stack();
    }

    /// Gives a line the rows of the current width. Gives `false` if it has them.
    ///
    /// To find the glyphs of a text takes much more time than to put them in rows. Thus
    /// a new width keeps the glyphs.
    fn wrap(
        &mut self,
        editor: &Editor,
        highlighter: &Highlighter,
        colors: &Colors,
        index: usize,
    ) -> bool {
        let (Some(key), Some(line)) = (self.key, self.lines.get_mut(index)) else {
            return false;
        };
        let fits = |paragraph: &Paragraph| paragraph.bounds().width.to_bits() == key.width;
        if fits(&line.paragraph) {
            return false;
        }
        let equal = self.cache.get(&line.hash).filter(|equal| fits(equal));
        line.paragraph = if let Some(equal) = equal {
            equal.clone()
        } else {
            // A paragraph that the cache also holds would be copied.
            self.cache.remove(&line.hash);
            let width = f32::from_bits(key.width);
            let mut paragraph = std::mem::take(&mut line.paragraph);
            paragraph.resize(Size::new(width, f32::INFINITY));
            if paragraph.wrapping() == text::Wrapping::Glyph || starts_with_empty_row(&paragraph) {
                let range = line.start..line.start + line.len;
                let text = editor.document().buffer().line(index).unwrap_or_default();
                let pieces = pieces(&highlighter.spans(range.clone()), &mut 0, range);
                paragraph = shape(&text, &pieces, colors, width);
            }
            self.cache.insert(line.hash, paragraph.clone());
            paragraph
        };
        line.height = height(&line.paragraph, line.hidden);
        true
    }

    fn stack(&mut self) {
        let mut top = 0.0;
        for line in &mut self.lines {
            line.top = top;
            top += line.height;
        }
    }

    pub(crate) fn lines(&self) -> &[Line] {
        &self.lines
    }

    pub(crate) fn text_len(&self) -> usize {
        self.lines.last().map_or(0, |line| line.start + line.len)
    }

    pub(crate) fn height(&self) -> f32 {
        self.lines.last().map_or(0.0, |line| line.top + line.height)
    }

    pub(crate) fn line_index(&self, position: Position) -> usize {
        self.lines
            .partition_point(|line| line.start <= position.offset())
            .saturating_sub(1)
    }

    pub(crate) fn visible(&self, range: Range<f32>) -> impl Iterator<Item = (usize, &Line)> {
        let first = self
            .lines
            .partition_point(|line| line.top + line.height <= range.start);
        self.lines
            .iter()
            .enumerate()
            .skip(first)
            .take_while(move |(_, line)| line.top < range.end)
            .filter(|(_, line)| !line.hidden)
    }

    pub(crate) fn caret(&self, position: Position) -> Rectangle {
        let Some(line) = self.lines.get(self.line_index(position)) else {
            return Rectangle::new(Point::ORIGIN, Size::new(0.0, row_height()));
        };
        let column = position.offset().saturating_sub(line.start).min(line.len);
        let buffer = line.paragraph.buffer();
        let runs: Vec<LayoutRun<'_>> = buffer.layout_runs().collect();
        let run = runs
            .iter()
            .rev()
            .find(|run| run.glyphs.first().is_none_or(|glyph| glyph.start <= column));
        match run {
            Some(run) => Rectangle::new(
                Point::new(caret_x(run, column), line.top + run.line_top),
                Size::new(0.0, run.line_height),
            ),
            None => Rectangle::new(Point::new(0.0, line.top), Size::new(0.0, row_height())),
        }
    }

    /// The right edge of the words in the rows that are in the range. Without words,
    /// each place is after the edge.
    pub(crate) fn words_end(&self, range: Range<f32>) -> f32 {
        let rows = self.visible(range.clone()).flat_map(|(_, line)| {
            let runs = line.paragraph.buffer().layout_runs();
            runs.map(|run| (line.top + run.line_top, run))
        });
        rows.filter(|(top, run)| *top < range.end && top + run.line_height > range.start)
            .flat_map(|(_, run)| run.glyphs.iter().map(|glyph| glyph.x + glyph.w))
            .fold(f32::NEG_INFINITY, f32::max)
    }

    pub(crate) fn hit(&self, point: Point) -> Position {
        let Some(last) = self.lines.iter().rev().find(|line| !line.hidden) else {
            return Position::default();
        };
        if point.y >= self.height() {
            return Position::new(last.start + last.len);
        }
        let index = self
            .lines
            .partition_point(|line| line.top + line.height <= point.y)
            .min(self.lines.len() - 1);
        let line = &self.lines[index];
        let local = Point::new(
            point.x.max(0.0),
            (point.y - line.top).clamp(0.0, (line.height - 1.0).max(0.0)),
        );
        let column = match line.paragraph.hit_test(local) {
            Some(text::Hit::CharOffset(column)) => column,
            None => 0,
        };
        Position::new(line.start + column.min(line.len))
    }

    pub(crate) fn vertical(
        &self,
        head: Position,
        goal: Option<f32>,
        delta: f32,
    ) -> (Position, f32) {
        let caret = self.caret(head);
        let goal = goal.unwrap_or(caret.x);
        let y = caret.center_y() + delta;
        if y < 0.0 {
            return (Position::default(), goal);
        }
        (self.hit(Point::new(goal, y)), goal)
    }

    pub(crate) fn selection(&self, range: Range<Position>) -> Vec<Rectangle> {
        let mut rows = Vec::new();
        if range.start >= range.end {
            return rows;
        }
        let first = self.line_index(range.start);
        let last = self.line_index(range.end);
        for line in self.lines[first..=last].iter().filter(|line| !line.hidden) {
            let start = range
                .start
                .offset()
                .saturating_sub(line.start)
                .min(line.len);
            let end = range.end.offset().saturating_sub(line.start).min(line.len);
            let selects_break = range.end.offset() > line.start + line.len;
            let runs: Vec<LayoutRun<'_>> = line.paragraph.buffer().layout_runs().collect();
            for run in &runs {
                if let Some((x, width)) = run.highlight(Cursor::new(0, start), Cursor::new(0, end))
                    && width > 0.0
                {
                    rows.push(Rectangle::new(
                        Point::new(x, line.top + run.line_top),
                        Size::new(width, run.line_height),
                    ));
                }
            }
            if selects_break {
                let (x, top, height) = runs.last().map_or((0.0, line.top, row_height()), |run| {
                    (run.line_w, line.top + run.line_top, run.line_height)
                });
                match rows.last_mut() {
                    Some(row) if (row.y - top).abs() < 0.5 => row.width += BREAK_WIDTH,
                    _ => rows.push(Rectangle::new(
                        Point::new(x, top),
                        Size::new(BREAK_WIDTH, height),
                    )),
                }
            }
        }
        rows
    }
}

fn height(paragraph: &Paragraph, hidden: bool) -> f32 {
    if hidden {
        0.0
    } else {
        paragraph.min_height().max(row_height())
    }
}

fn pieces(
    spans: &[(Range<usize>, Style)],
    next_span: &mut usize,
    line: Range<usize>,
) -> Vec<(Range<usize>, Style)> {
    let mut pieces: Vec<(Range<usize>, Style)> = Vec::new();
    let mut covered = line.start;
    while let Some((range, style)) = spans.get(*next_span) {
        if range.start >= line.end {
            break;
        }
        let start = range.start.max(line.start);
        let end = range.end.min(line.end);
        if start < end {
            if covered < start {
                pieces.push((covered - line.start..start - line.start, Style::default()));
            }
            pieces.push((start - line.start..end - line.start, *style));
            covered = end;
        }
        if range.end > line.end {
            break;
        }
        *next_span += 1;
    }
    if covered < line.end {
        pieces.push((
            covered - line.start..line.end - line.start,
            Style::default(),
        ));
    }
    pieces
}

fn hash_line(text: &str, pieces: &[(Range<usize>, Style)]) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    pieces.hash(&mut hasher);
    hasher.finish()
}

fn shape(text: &str, pieces: &[(Range<usize>, Style)], colors: &Colors, width: f32) -> Paragraph {
    #[cfg(test)]
    tests::SHAPED.set(tests::SHAPED.get() + 1);
    let spans: Vec<Span<'_, ()>> = pieces
        .iter()
        .map(|(range, style)| {
            Span::new(&text[range.clone()])
                .color(color(colors, style.role))
                .font(font_of(*style))
        })
        .collect();
    let paragraph = |wrapping| {
        Paragraph::with_spans(Text {
            content: spans.as_slice(),
            bounds: Size::new(width, f32::INFINITY),
            size: Pixels(TEXT_SIZE),
            line_height: text::LineHeight::Relative(LINE_HEIGHT),
            font: font::MONO,
            align_x: text::Alignment::Left,
            align_y: Vertical::Top,
            shaping: text::Shaping::Advanced,
            wrapping,
        })
    };
    let by_words = paragraph(text::Wrapping::WordOrGlyph);
    if starts_with_empty_row(&by_words) {
        paragraph(text::Wrapping::Glyph)
    } else {
        by_words
    }
}

/// A word that is too long for the first row goes below the indentation as a
/// whole. Then only the number of the line stands in the first row.
fn starts_with_empty_row(paragraph: &Paragraph) -> bool {
    let mut rows = paragraph.buffer().layout_runs();
    let is_empty = rows.next().is_some_and(|row| {
        let mut glyphs = row.glyphs.iter();
        glyphs.all(|glyph| row.text[glyph.start..glyph.end].trim().is_empty())
    });
    is_empty && rows.next().is_some()
}

pub(crate) fn color(colors: &Colors, role: Option<Role>) -> Color {
    let editor = colors.editor;
    match role {
        None => colors.ink,
        Some(Role::Comment) => editor.comment,
        Some(Role::Keyword) => editor.keyword,
        Some(Role::Function) => editor.function,
        Some(Role::String) => editor.string,
        Some(Role::Number) => editor.number,
        Some(Role::Heading) => editor.heading,
        Some(Role::Operator) => editor.operator,
        Some(Role::Reference) => editor.reference,
        Some(Role::Error) => editor.error,
    }
}

pub(crate) fn font_of(style: Style) -> Font {
    Font {
        weight: if style.bold {
            Weight::Bold
        } else {
            Weight::Normal
        },
        style: if style.italic {
            FontStyle::Italic
        } else {
            FontStyle::Normal
        },
        ..font::MONO
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a cluster has few bytes, so the fraction is exact"
)]
fn caret_x(run: &LayoutRun<'_>, column: usize) -> f32 {
    for glyph in run.glyphs {
        if glyph.start == column {
            return if run.rtl { glyph.x + glyph.w } else { glyph.x };
        }
        if glyph.start < column && column < glyph.end {
            let fraction = (column - glyph.start) as f32 / (glyph.end - glyph.start) as f32;
            return glyph.x + glyph.w * fraction;
        }
    }
    run.glyphs.last().map_or(
        0.0,
        |glyph| {
            if run.rtl { glyph.x } else { glyph.x + glyph.w }
        },
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::Cell;
    use std::sync::Once;

    use presswork_ui::color::LIGHT;

    use super::*;

    thread_local! {
        /// How many lines of text this test shaped.
        pub(crate) static SHAPED: Cell<usize> = const { Cell::new(0) };
        pub(crate) static READ: Cell<usize> = const { Cell::new(0) };
    }

    pub(crate) fn load_fonts() {
        static FONTS: Once = Once::new();
        FONTS.call_once(|| {
            let mut font_system = iced::advanced::graphics::text::font_system()
                .write()
                .unwrap();
            for bytes in font::all() {
                font_system.load_font(bytes);
            }
        });
    }

    fn layout(text: &str, width: f32) -> Layout {
        load_fonts();
        let mut layout = Layout::default();
        layout.update(
            &Editor::new(text),
            &mut Highlighter::default(),
            &LIGHT,
            width,
        );
        layout
    }

    fn positions(text: &str) -> Vec<Position> {
        (0..=text.len())
            .filter(|&offset| text.is_char_boundary(offset))
            .map(Position::new)
            .collect()
    }

    fn glyph_ids(text: &str) -> Vec<u16> {
        load_fonts();
        shape(text, &[(0..text.len(), Style::default())], &LIGHT, 400.0)
            .buffer()
            .layout_runs()
            .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.glyph_id))
            .collect()
    }

    #[test]
    fn the_editor_shows_each_character_as_typed() {
        for text in ["==", "---", "->", "=>", "...", "!=", "<=", ">=", "//", "/*"] {
            let alone: Vec<u16> = text
                .chars()
                .flat_map(|character| glyph_ids(&character.to_string()))
                .collect();
            assert_eq!(glyph_ids(text), alone, "{text}");
        }
    }

    #[test]
    fn lines_stack_from_the_top() {
        let layout = layout("a\nb\nc", 400.0);

        let tops: Vec<f32> = layout.lines().iter().map(|line| line.top).collect();
        assert_eq!(tops, [0.0, row_height(), 2.0 * row_height()]);
        assert!((layout.height() - 3.0 * row_height()).abs() < 0.01);
    }

    #[test]
    fn a_long_line_wraps_at_the_width() {
        let text = "word ".repeat(40);
        let layout = layout(&text, 200.0);

        assert_eq!(layout.lines().len(), 1);
        assert!(layout.lines()[0].height > 2.0 * row_height());
    }

    #[test]
    fn the_caret_moves_right_along_a_line() {
        let layout = layout("abc", 400.0);

        let xs: Vec<f32> = positions("abc")
            .into_iter()
            .map(|position| layout.caret(position).x)
            .collect();
        assert!(xs.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn a_hit_at_the_caret_finds_the_same_position() {
        let text = "Typst and Presswork make books.\n\nA second paragraph wraps here.";
        let layout = layout(text, 160.0);

        for position in positions(text) {
            let caret = layout.caret(position);
            let hit = layout.hit(Point::new(caret.x + 0.5, caret.center_y()));
            assert_eq!(hit, position, "caret {caret:?}");
        }
    }

    #[test]
    fn vertical_movement_keeps_the_goal_column() {
        let layout = layout("abcdef\nab\nabcdef", 400.0);

        let (down, goal) = layout.vertical(Position::new(5), None, row_height());
        assert_eq!(down, Position::new(9));

        let (again, _) = layout.vertical(down, Some(goal), row_height());
        assert_eq!(again, Position::new(15));
    }

    #[test]
    fn vertical_movement_stops_at_the_ends_of_the_text() {
        let layout = layout("ab\ncd", 400.0);

        assert_eq!(
            layout.vertical(Position::new(1), None, -row_height()).0,
            Position::new(0)
        );
        assert_eq!(
            layout.vertical(Position::new(4), None, row_height()).0,
            Position::new(5)
        );
    }

    #[test]
    fn the_words_end_at_the_longest_row_of_the_range() {
        let layout = layout("Ink\nInk and paper\n\nInk", 400.0);
        let row = row_height();
        let end = |position| layout.caret(Position::new(position)).x;

        assert!((layout.words_end(0.0..row) - end(3)).abs() < 0.5);
        assert!((layout.words_end(row * 0.5..row * 1.5) - end(17)).abs() < 0.5);
        assert!(layout.words_end(row * 2.0..row * 3.0) < 0.0);
    }

    #[test]
    fn a_selection_has_one_rectangle_for_each_row() {
        let text = "word ".repeat(40);
        let layout = layout(&text, 200.0);

        let rows = layout.selection(Position::new(0)..Position::new(text.len()));

        assert!(rows.len() > 2);
        assert!(rows.windows(2).all(|pair| pair[0].y < pair[1].y));
    }

    fn folded_layout(text: &str, hidden: Range<usize>) -> Layout {
        load_fonts();
        let mut editor = Editor::new(text);
        editor
            .perform(
                crate::Action::Fold(Position::new(hidden.start)..Position::new(hidden.end)),
                std::time::Instant::now(),
            )
            .unwrap();
        let mut layout = Layout::default();
        layout.update(&editor, &mut Highlighter::default(), &LIGHT, 400.0);
        layout
    }

    #[test]
    fn folded_lines_have_no_height_and_do_not_show() {
        let layout = folded_layout("head\nbody\ntail", 5..10);

        let tops: Vec<f32> = layout.lines().iter().map(|line| line.top).collect();
        assert_eq!(tops, [0.0, row_height(), row_height()]);
        let shown: Vec<usize> = layout
            .visible(0.0..1000.0)
            .map(|(index, _)| index)
            .collect();
        assert_eq!(shown, [0, 2]);
        assert_eq!(
            layout.hit(Point::new(1.0, row_height() * 1.5)),
            Position::new(10)
        );
    }

    #[test]
    fn a_selection_over_a_fold_has_no_hidden_rows() {
        let layout = folded_layout("head\nbody\ntail", 5..10);

        let rows = layout.selection(Position::new(0)..Position::new(14));

        assert!(
            rows.iter()
                .all(|row| row.y < 0.5 || (row.y - row_height()).abs() < 0.5),
            "{rows:?}"
        );
    }

    #[test]
    fn a_click_below_a_fold_at_the_end_goes_to_the_last_shown_line() {
        let layout = folded_layout("head\nbody", 5..9);

        assert_eq!(
            layout.hit(Point::new(1.0, 10.0 * row_height())),
            Position::new(4)
        );
    }

    #[test]
    fn a_selection_over_a_line_break_marks_the_break() {
        let layout = layout("ab\n\ncd", 400.0);

        let rows = layout.selection(Position::new(1)..Position::new(5));

        assert_eq!(rows.len(), 3);
        assert!(rows.iter().all(|row| row.width > 0.0));
    }
    #[test]
    fn a_long_word_starts_next_to_its_indentation() {
        let word = "a_name_that_is_too_long_for_one_row_of_the_editor";
        let text = format!("    {word}");

        let layout = layout(&text, 200.0);

        let start = layout.caret(Position::new(0));
        let first = layout.caret(Position::new(5));
        assert_eq!(first.y, start.y);
        assert!(layout.caret(Position::new(text.len())).y > start.y);
    }

    #[test]
    fn a_long_word_after_other_words_goes_to_the_next_row() {
        let text = "one two a_name_that_is_long";

        let layout = layout(text, 200.0);

        assert!(layout.caret(Position::new(9)).y > layout.caret(Position::new(0)).y);
    }

    /// The place and the size of each caret, and the height.
    fn places(layout: &Layout, text: &str) -> (Vec<Rectangle>, f32) {
        let carets = positions(text).into_iter();
        (
            carets.map(|position| layout.caret(position)).collect(),
            layout.height(),
        )
    }

    #[test]
    fn a_new_width_puts_the_text_in_the_same_rows_as_a_new_layout() {
        load_fonts();
        let text = "= A title\n\nWords that need more than one row, \u{65e5}\u{672c} too.\n    \
            a_name_that_is_too_long_for_one_row_of_the_editor\n#let x = 1";
        let editor = Editor::new(text);
        let mut highlighter = Highlighter::default();
        let mut resized = Layout::default();

        for width in [500.0, 200.0, 90.0, 320.0, 800.0] {
            resized.update(&editor, &mut highlighter, &LIGHT, width);

            assert_eq!(places(&resized, text), places(&layout(text, width), text));
        }
    }

    /// A text with more parts than one frame puts in rows.
    fn long_text() -> String {
        let words = "Words of a long chapter that need more than one row. ".repeat(20);
        let lines: Vec<String> = (0..200).map(|line| format!("{line} {words}")).collect();
        lines.join("\n")
    }

    #[test]
    fn a_new_width_of_a_long_text_comes_in_parts() {
        load_fonts();
        let text = long_text();
        let editor = Editor::new(&text);
        let mut highlighter = Highlighter::default();
        let mut parts = Layout::default();
        parts.update(&editor, &mut highlighter, &LIGHT, 700.0);
        assert!(parts.is_wrapped());
        let width = |layout: &Layout, line: usize| layout.lines()[line].paragraph.bounds().width;

        parts.update(&editor, &mut highlighter, &LIGHT, 300.0);
        assert!(!parts.is_wrapped());
        assert_eq!((width(&parts, 0), width(&parts, 150)), (300.0, 700.0));

        parts.wrap_screen(&editor, &highlighter, &LIGHT, 150, 500.0);
        assert_eq!((width(&parts, 150), width(&parts, 199)), (300.0, 700.0));

        while !parts.is_wrapped() {
            parts.wrap_part(&editor, &highlighter, &LIGHT);
        }
        let tops =
            |layout: &Layout| -> Vec<f32> { layout.lines().iter().map(|line| line.top).collect() };
        let mut whole = Layout::default();
        whole.update(&editor, &mut highlighter, &LIGHT, 300.0);
        assert_eq!(tops(&parts), tops(&whole));
    }

    #[test]
    fn an_edit_between_the_parts_loses_no_line() {
        load_fonts();
        let mut editor = Editor::new(&long_text());
        let mut highlighter = Highlighter::default();
        let mut layout = Layout::default();
        layout.update(&editor, &mut highlighter, &LIGHT, 700.0);
        layout.update(&editor, &mut highlighter, &LIGHT, 300.0);
        let shaped = SHAPED.get();

        editor
            .perform(
                crate::Action::Insert("x".to_owned()),
                std::time::Instant::now(),
            )
            .unwrap();
        layout.update(&editor, &mut highlighter, &LIGHT, 300.0);
        while !layout.is_wrapped() {
            layout.wrap_part(&editor, &highlighter, &LIGHT);
        }

        assert_eq!(SHAPED.get(), shaped + 1);
        let is_wrapped = |line: &Line| line.paragraph.bounds().width.to_bits() == 300_f32.to_bits();
        assert!(layout.lines().iter().all(is_wrapped));
    }

    /// What a person sees of each line, and the place of the line in the text.
    fn seen(layout: &Layout) -> Vec<(usize, usize, u64, u32, u32, bool)> {
        layout
            .lines()
            .iter()
            .map(|line| {
                let (top, height) = (line.top.to_bits(), line.height.to_bits());
                (line.start, line.len, line.hash, top, height, line.hidden)
            })
            .collect()
    }

    fn whole(editor: &Editor, width: f32) -> Layout {
        let mut layout = Layout::default();
        layout.update(editor, &mut Highlighter::default(), &LIGHT, width);
        layout
    }

    #[test]
    fn an_edit_gives_the_same_lines_as_a_new_layout() {
        const PIECES: [&str; 14] = [
            "ink", "\n", "\r\n", "\r", "*", "_", "$", "/*", "*/", "```", "#[", "]", "= é\n", "",
        ];
        load_fonts();
        let text = "= Ink\n\nThe *old* press // of oak\n#let a = [One\ntwo]\r\n/* gone\n*/ $x$\n";
        let mut editor = Editor::new(&text.repeat(4));
        let mut highlighter = Highlighter::default();
        let mut layout = Layout::default();
        layout.update(&editor, &mut highlighter, &LIGHT, 200.0);
        let mut random = 7_usize;
        let mut next = |end: usize| {
            random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345) % (1 << 31);
            (random >> 8) % end
        };

        for step in 0..400 {
            let places = positions(&editor.document().buffer().text());
            let start = next(places.len());
            let end = (start + next(6)).min(places.len() - 1);
            for (position, extend) in [(places[start], false), (places[end], true)] {
                let goal = None;
                let select = crate::Action::MoveTo {
                    position,
                    extend,
                    goal,
                };
                editor.perform(select, std::time::Instant::now()).unwrap();
            }
            let piece = crate::Action::Insert(PIECES[next(PIECES.len())].to_owned());
            editor.perform(piece, std::time::Instant::now()).unwrap();
            layout.update(&editor, &mut highlighter, &LIGHT, 200.0);

            assert_eq!(seen(&layout), seen(&whole(&editor, 200.0)), "step {step}");
            assert_eq!(layout.text_len(), editor.document().buffer().len());
        }
        let used: std::collections::HashSet<u64> =
            layout.lines().iter().map(|line| line.hash).collect();
        assert_eq!(layout.cache.len(), used.len());
    }

    #[test]
    fn an_edit_reads_only_the_lines_near_it() {
        load_fonts();
        let mut editor = Editor::new(&long_text());
        let mut highlighter = Highlighter::default();
        let mut layout = Layout::default();
        layout.update(&editor, &mut highlighter, &LIGHT, 300.0);
        let read = READ.get();

        let word = crate::Action::Insert("x".to_owned());
        editor.perform(word, std::time::Instant::now()).unwrap();
        layout.update(&editor, &mut highlighter, &LIGHT, 300.0);

        assert!(READ.get() - read < 5, "{} lines", READ.get() - read);
    }

    #[test]
    fn a_new_width_keeps_the_glyphs_of_the_text() {
        load_fonts();
        let editor = Editor::new("Words that need more than one row.\n\n#let x = 1");
        let mut highlighter = Highlighter::default();
        let mut layout = Layout::default();
        layout.update(&editor, &mut highlighter, &LIGHT, 500.0);
        let shaped = SHAPED.get();

        layout.update(&editor, &mut highlighter, &LIGHT, 120.0);

        assert_eq!(SHAPED.get(), shaped);
    }
}
