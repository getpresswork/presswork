use std::collections::BTreeSet;
use std::ops::Range;

use presswork_text::{Assoc, Buffer, ChangeSet, Edit, Position, SelectionRange, TextError};

use crate::action::Emphasis;
use crate::boundary;

/// The spaces of one step in Typst text.
pub(crate) const INDENT: usize = 2;

#[derive(Debug)]
pub(crate) struct Rewrite {
    pub(crate) changes: ChangeSet,
    pub(crate) ranges: Vec<SelectionRange>,
}

impl Rewrite {
    fn new(
        buffer: &Buffer,
        edits: Vec<Edit>,
        ranges: impl FnOnce(&ChangeSet) -> Vec<SelectionRange>,
    ) -> Result<Self, TextError> {
        let changes = ChangeSet::new(buffer.len(), edits)?;
        let ranges = ranges(&changes);
        Ok(Self { changes, ranges })
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Marker {
    length: usize,
    next: Option<String>,
    is_heading: bool,
}

fn marker(line: &str) -> Option<Marker> {
    let item = |length: usize, next: String| {
        Some(Marker {
            length,
            next: Some(next),
            is_heading: false,
        })
    };
    if line.starts_with("- ") || line.starts_with("+ ") {
        return item(2, line[..2].to_owned());
    }
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 && line[digits..].starts_with(". ") {
        let next = line[..digits].parse::<u64>().ok()?.checked_add(1)?;
        return item(digits + 2, format!("{next}. "));
    }
    let signs = line.bytes().take_while(|byte| *byte == b'=').count();
    if signs > 0 && line[signs..].starts_with(' ') {
        return Some(Marker {
            length: signs + 1,
            next: None,
            is_heading: true,
        });
    }
    let term = line.strip_prefix("/ ")?.find(": ")?;
    Some(Marker {
        length: term + 4,
        next: None,
        is_heading: false,
    })
}

fn offsets(range: Range<usize>) -> Range<Position> {
    Position::new(range.start)..Position::new(range.end)
}

fn directed(range: SelectionRange, start: Position, end: Position) -> SelectionRange {
    if range.anchor > range.head {
        SelectionRange::new(end, start)
    } else {
        SelectionRange::new(start, end)
    }
}

pub(crate) fn surround(
    buffer: &Buffer,
    ranges: &[SelectionRange],
    emphasis: Emphasis,
) -> Result<Rewrite, TextError> {
    let text = buffer.to_string();
    let targets: Vec<Range<usize>> = ranges
        .iter()
        .map(|range| target(buffer, &text, *range))
        .collect();
    let mut edits: Vec<Edit> = Vec::new();
    let mut done = 0;
    for target in &targets {
        let found = marks(&text, target, emphasis);
        let first = found.first().map_or(done, |edit| edit.range.start.offset());
        if first >= done {
            edits.extend(found);
            done = edits
                .last()
                .map_or(done, |edit| edit.range.end.offset())
                .max(target.end);
        }
    }
    Rewrite::new(buffer, edits, |changes| {
        ranges
            .iter()
            .zip(&targets)
            .map(|(range, target)| {
                let place = |offset, assoc| changes.map_position(Position::new(offset), assoc);
                if target.is_empty() {
                    let before = place(target.start, Assoc::Before).offset();
                    let mark = usize::from(!is_in_empty_pair(&text, target.start, emphasis));
                    return SelectionRange::cursor(Position::new(before + mark));
                }
                if range.is_empty() {
                    let at = range.head.offset();
                    let assoc = if at == target.end {
                        Assoc::Before
                    } else {
                        Assoc::After
                    };
                    return SelectionRange::cursor(place(at, assoc));
                }
                let start = place(target.start, Assoc::After);
                let end = place(target.end, Assoc::Before);
                directed(*range, start, end.max(start))
            })
            .collect()
    })
}

fn target(buffer: &Buffer, text: &str, range: SelectionRange) -> Range<usize> {
    let (start, end) = (range.start().offset(), range.end().offset());
    let selected = &text[start..end];
    let content = selected.trim();
    if !content.is_empty() {
        let first = start + selected.len() - selected.trim_start().len();
        return first..first + content.len();
    }
    let word = boundary::word_at(buffer, range.head);
    let word = word.start.offset()..word.end.offset();
    if range.is_empty() && text[word.clone()].chars().any(char::is_alphanumeric) {
        word
    } else {
        end..end
    }
}

/// Returns `true` if the position is between two marks that a first push of the keys
/// made. Marks at the side of a word belong to other text.
fn is_in_empty_pair(text: &str, at: usize, emphasis: Emphasis) -> bool {
    let (mark, _) = emphasis.marks();
    let sides = text[..at]
        .strip_suffix(mark)
        .zip(text[at..].strip_prefix(mark));
    sides.is_some_and(|(before, after)| {
        let is_free = |side: Option<char>| {
            side.is_none_or(|side| !side.is_alphanumeric() && !mark.contains(side))
        };
        is_free(before.chars().next_back()) && is_free(after.chars().next())
    })
}

fn marks(text: &str, target: &Range<usize>, emphasis: Emphasis) -> Vec<Edit> {
    let (mark, call) = emphasis.marks();
    if is_in_empty_pair(text, target.start, emphasis) && target.is_empty() {
        let pair = target.start - mark.len()..target.start + mark.len();
        return vec![Edit::delete(offsets(pair))];
    }
    if target.is_empty() {
        return vec![Edit::insert(Position::new(target.start), mark.repeat(2))];
    }
    if let Some((open, close)) = present(text, target, mark, call) {
        return vec![Edit::delete(offsets(open)), Edit::delete(offsets(close))];
    }
    pieces(text, target)
        .into_iter()
        .flat_map(|piece| {
            let inner = &text[piece.clone()];
            let joins = |one: Option<char>, other: Option<char>| {
                one.is_some_and(char::is_alphanumeric) && other.is_some_and(char::is_alphanumeric)
            };
            let before = text[..piece.start].chars().next_back();
            let after = text[piece.end..].chars().next();
            let is_part = joins(before, inner.chars().next())
                || joins(inner.chars().next_back(), after)
                || inner.contains(mark);
            let (open, close) = if is_part { (call, "]") } else { (mark, mark) };
            [
                Edit::insert(Position::new(piece.start), open),
                Edit::insert(Position::new(piece.end), close),
            ]
        })
        .collect()
}

fn present(
    text: &str,
    target: &Range<usize>,
    mark: &str,
    call: &str,
) -> Option<(Range<usize>, Range<usize>)> {
    let inner = &text[target.clone()];
    [(mark, mark), (call, "]")]
        .into_iter()
        .find_map(|(open, close)| {
            let content = inner
                .strip_prefix(open)
                .and_then(|inner| inner.strip_suffix(close));
            if content.is_some_and(|content| !content.is_empty() && !content.contains(mark)) {
                return Some((
                    target.start..target.start + open.len(),
                    target.end - close.len()..target.end,
                ));
            }
            let is_around =
                text[..target.start].ends_with(open) && text[target.end..].starts_with(close);
            is_around.then(|| {
                (
                    target.start - open.len()..target.start,
                    target.end..target.end + close.len(),
                )
            })
        })
}

fn pieces(text: &str, target: &Range<usize>) -> Vec<Range<usize>> {
    let mut pieces: Vec<Range<usize>> = Vec::new();
    let mut continues = false;
    let mut start = target.start;
    while start < target.end {
        let next = text[start..target.end]
            .find('\n')
            .map_or(target.end, |at| start + at + 1);
        let line = &text[start..next];
        let body = line.trim_start().trim_end_matches(['\r', '\n']);
        let content = body.trim_end();
        let first = start + line.len() - line.trim_start().len();
        let line_start = text[..start].rfind('\n').map_or(0, |at| at + 1);
        let found = marker(body).filter(|_| text[line_start..first].trim().is_empty());
        let skipped = found.as_ref().map_or(0, |marker| marker.length);
        let piece = first + skipped.min(content.len())..first + content.len();
        if piece.is_empty() {
            continues = false;
        } else {
            match pieces.last_mut() {
                Some(last) if continues && found.is_none() => last.end = piece.end,
                _ => pieces.push(piece),
            }
            continues = !found.is_some_and(|marker| marker.is_heading);
        }
        start = next;
    }
    pieces
}

fn touched(buffer: &Buffer, range: SelectionRange) -> Range<usize> {
    let first = buffer.line_of(range.start());
    let last = buffer.line_of(range.end());
    if last > first && range.end() == buffer.line_start(last) {
        first..last
    } else {
        first..last + 1
    }
}

fn lines_of(buffer: &Buffer, ranges: &[SelectionRange]) -> Vec<usize> {
    let lines: BTreeSet<usize> = ranges
        .iter()
        .flat_map(|range| touched(buffer, *range))
        .collect();
    lines.into_iter().collect()
}

fn blocks_of(buffer: &Buffer, ranges: &[SelectionRange]) -> Vec<Range<usize>> {
    lines_of(buffer, ranges)
        .chunk_by(|one, next| one + 1 == *next)
        .filter_map(|lines| Some(*lines.first()?..lines.last()? + 1))
        .collect()
}

fn line_text(buffer: &Buffer, line: usize) -> String {
    buffer
        .slice(buffer.line_start(line)..buffer.line_end(line))
        .into_owned()
}

fn whole_lines(ranges: &[SelectionRange], changes: &ChangeSet) -> Vec<SelectionRange> {
    ranges
        .iter()
        .map(|range| {
            if range.is_empty() {
                return SelectionRange::cursor(changes.map_position(range.head, Assoc::After));
            }
            let start = changes.map_position(range.start(), Assoc::Before);
            let end = changes.map_position(range.end(), Assoc::After);
            directed(*range, start, end)
        })
        .collect()
}

pub(crate) fn comment(
    buffer: &Buffer,
    ranges: &[SelectionRange],
    prefix: &str,
) -> Result<Rewrite, TextError> {
    let mut lines: Vec<(usize, String)> = lines_of(buffer, ranges)
        .into_iter()
        .map(|line| (buffer.line_start(line).offset(), line_text(buffer, line)))
        .collect();
    if lines.iter().any(|(_, text)| !text.trim().is_empty()) {
        lines.retain(|(_, text)| !text.trim().is_empty());
    }
    let indent = |text: &str| text.len() - text.trim_start().len();
    let is_comment = lines
        .iter()
        .all(|(_, text)| text.trim_start().starts_with(prefix));
    let column = lines
        .iter()
        .map(|(_, text)| indent(text))
        .min()
        .unwrap_or_default();
    let edits = lines
        .iter()
        .map(|(start, text)| {
            if !is_comment {
                return Edit::insert(Position::new(start + column), format!("{prefix} "));
            }
            let first = start + indent(text);
            let after = &text.trim_start()[prefix.len()..];
            let length = prefix.len() + usize::from(after.starts_with(' '));
            Edit::delete(offsets(first..first + length))
        })
        .collect();
    Rewrite::new(buffer, edits, |changes| whole_lines(ranges, changes))
}

pub(crate) fn indent(
    buffer: &Buffer,
    ranges: &[SelectionRange],
    out: bool,
    step: usize,
) -> Result<Rewrite, TextError> {
    let edits = lines_of(buffer, ranges)
        .into_iter()
        .filter_map(|line| {
            let (start, text) = (buffer.line_start(line).offset(), line_text(buffer, line));
            if !out {
                return (!text.trim().is_empty())
                    .then(|| Edit::insert(Position::new(start), " ".repeat(step)));
            }
            let spaces = text
                .bytes()
                .take(step)
                .take_while(|byte| *byte == b' ')
                .count();
            let length = if text.starts_with('\t') { 1 } else { spaces };
            (length > 0).then(|| Edit::delete(offsets(start..start + length)))
        })
        .collect();
    Rewrite::new(buffer, edits, |changes| whole_lines(ranges, changes))
}

pub(crate) fn spans_lines(buffer: &Buffer, ranges: &[SelectionRange]) -> bool {
    ranges
        .iter()
        .any(|range| buffer.line_of(range.start()) != buffer.line_of(range.end()))
}

pub(crate) fn move_lines(
    buffer: &Buffer,
    ranges: &[SelectionRange],
    down: bool,
) -> Result<Rewrite, TextError> {
    let count = buffer.line_count();
    let mut edits = Vec::new();
    let mut shifts: Vec<(Range<usize>, usize)> = Vec::new();
    for block in blocks_of(buffer, ranges) {
        let (start, end) = (
            buffer.line_start(block.start),
            buffer.line_end(block.end - 1),
        );
        if down {
            let next = block.end;
            if next >= count || (next + 1 == count && line_text(buffer, next).is_empty()) {
                continue;
            }
            let line_break = buffer.slice(end..buffer.line_start(next));
            let moved = format!("{}{line_break}", line_text(buffer, next));
            shifts.push((block, moved.len()));
            edits.push(Edit::insert(start, moved));
            edits.push(Edit::delete(end..buffer.line_end(next)));
        } else if let Some(previous) = block.start.checked_sub(1) {
            let line_break = buffer.slice(buffer.line_end(previous)..start);
            let moved = format!("{line_break}{}", line_text(buffer, previous));
            shifts.push((block, moved.len()));
            edits.push(Edit::delete(buffer.line_start(previous)..start));
            edits.push(Edit::insert(end, moved));
        }
    }
    let ranges = ranges
        .iter()
        .map(|range| {
            let line = buffer.line_of(range.start());
            let shift = shifts
                .iter()
                .find(|(block, _)| block.contains(&line))
                .map_or(0, |(_, shift)| *shift);
            let shifted = |position: Position| {
                let offset = position.offset();
                Position::new(if down { offset + shift } else { offset - shift })
            };
            SelectionRange::new(shifted(range.anchor), shifted(range.head))
        })
        .collect();
    Rewrite::new(buffer, edits, |_| ranges)
}

pub(crate) fn duplicate(buffer: &Buffer, ranges: &[SelectionRange]) -> Result<Rewrite, TextError> {
    if ranges.iter().any(|range| !range.is_empty()) && !spans_lines(buffer, ranges) {
        return duplicate_words(buffer, ranges);
    }
    let line_break = boundary::line_break(buffer);
    let mut edits = Vec::new();
    let mut shifts: Vec<(Range<usize>, usize)> = Vec::new();
    let mut total = 0;
    for block in blocks_of(buffer, ranges) {
        let end = buffer.line_end(block.end - 1);
        let copy = format!(
            "{line_break}{}",
            buffer.slice(buffer.line_start(block.start)..end)
        );
        total += copy.len();
        shifts.push((block, total));
        edits.push(Edit::insert(end, copy));
    }
    let ranges = ranges
        .iter()
        .map(|range| {
            let line = buffer.line_of(range.start());
            let shift = shifts
                .iter()
                .find(|(block, _)| block.contains(&line))
                .map_or(0, |(_, shift)| *shift);
            let shifted = |position: Position| Position::new(position.offset() + shift);
            SelectionRange::new(shifted(range.anchor), shifted(range.head))
        })
        .collect();
    Rewrite::new(buffer, edits, |_| ranges)
}

fn duplicate_words(buffer: &Buffer, ranges: &[SelectionRange]) -> Result<Rewrite, TextError> {
    let mut edits = Vec::new();
    let mut copies = Vec::new();
    let mut total = 0;
    for range in ranges {
        if !range.is_empty() {
            let words = buffer.slice(range.start()..range.end());
            total += words.len();
            edits.push(Edit::insert(range.end(), words));
        }
        let shifted = |position: Position| Position::new(position.offset() + total);
        copies.push(SelectionRange::new(
            shifted(range.anchor),
            shifted(range.head),
        ));
    }
    Rewrite::new(buffer, edits, |_| copies)
}

pub(crate) fn newline(buffer: &Buffer, ranges: &[SelectionRange]) -> Result<Rewrite, TextError> {
    let line_break = boundary::line_break(buffer);
    let mut places = Vec::new();
    let mut edits = Vec::new();
    for range in ranges {
        let line = buffer.line_of(range.start());
        let line_start = buffer.line_start(line);
        let before = buffer.slice(line_start..range.start());
        let content = before.trim_start();
        let indentation = &before[..before.len() - content.len()];
        let item = marker(content).filter(|marker| marker.next.is_some());
        let is_empty = item.as_ref().is_some_and(|marker| {
            range.is_empty()
                && content[marker.length..].trim().is_empty()
                && buffer
                    .slice(range.head..buffer.line_end(line))
                    .trim()
                    .is_empty()
        });
        if is_empty {
            let first = Position::new(line_start.offset() + indentation.len());
            places.push(first);
            edits.push(Edit::delete(first..buffer.line_end(line)));
            continue;
        }
        let next = item.and_then(|marker| marker.next).unwrap_or_default();
        places.push(range.end());
        edits.push(Edit::replace(
            range.start()..range.end(),
            format!("{line_break}{indentation}{next}"),
        ));
    }
    Rewrite::new(buffer, edits, |changes| {
        places
            .iter()
            .map(|place| SelectionRange::cursor(changes.map_position(*place, Assoc::After)))
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(marked: &str) -> (Buffer, Vec<SelectionRange>) {
        let mut text = String::new();
        let mut anchor = None;
        let mut ranges = Vec::new();
        for letter in marked.chars() {
            let at = Position::new(text.len());
            match letter {
                '⟨' => anchor = Some(at),
                '⟩' => ranges.push(SelectionRange::new(anchor.take().unwrap(), at)),
                '|' => ranges.push(SelectionRange::cursor(at)),
                _ => text.push(letter),
            }
        }
        (Buffer::from(text.as_str()), ranges)
    }

    fn shown(buffer: &Buffer, rewrite: &Rewrite) -> String {
        let mut changed = buffer.clone();
        changed.apply(&rewrite.changes).unwrap();
        let mut text = changed.to_string();
        let mut signs = Vec::new();
        for range in &rewrite.ranges {
            if range.is_empty() {
                signs.push((range.head.offset(), "|"));
            } else {
                signs.push((range.start().offset(), "⟨"));
                signs.push((range.end().offset(), "⟩"));
            }
        }
        for (offset, sign) in signs.into_iter().rev() {
            text.insert_str(offset, sign);
        }
        text
    }

    fn bold(marked: &str) -> String {
        let (buffer, ranges) = read(marked);
        shown(
            &buffer,
            &surround(&buffer, &ranges, Emphasis::Strong).unwrap(),
        )
    }

    fn lines(
        marked: &str,
        change: impl Fn(&Buffer, &[SelectionRange]) -> Result<Rewrite, TextError>,
    ) -> String {
        let (buffer, ranges) = read(marked);
        shown(&buffer, &change(&buffer, &ranges).unwrap())
    }

    #[test]
    fn bold_goes_around_the_selection_and_away_again() {
        assert_eq!(bold("Good ⟨fine paper⟩."), "Good *⟨fine paper⟩*.");
        assert_eq!(bold("Good *⟨fine paper⟩*."), "Good ⟨fine paper⟩.");
        assert_eq!(bold("Good ⟨*fine paper*⟩."), "Good ⟨fine paper⟩.");
        assert_eq!(bold("Good⟨ fine ⟩paper."), "Good *⟨fine⟩* paper.");
    }

    #[test]
    fn bold_without_a_selection_takes_the_word_or_waits_for_text() {
        assert_eq!(bold("Good pa|per."), "Good *pa|per*.");
        assert_eq!(bold("Good paper|."), "Good *paper|*.");
        assert_eq!(bold("Good *pa|per*."), "Good pa|per.");
        assert_eq!(bold("Good |"), "Good *|*");
        assert_eq!(bold("|"), "*|*");
    }

    #[test]
    fn a_part_of_a_word_needs_the_function() {
        assert_eq!(bold("Print⟨ing⟩ press"), "Print#strong[⟨ing⟩] press");
        assert_eq!(bold("Print#strong[⟨ing⟩] press"), "Print⟨ing⟩ press");
        assert_eq!(bold("⟨a *b* c⟩"), "#strong[⟨a *b* c⟩]");
        let (buffer, ranges) = read("⟨Übung⟩ x");
        let italic = surround(&buffer, &ranges, Emphasis::Emph).unwrap();
        assert_eq!(shown(&buffer, &italic), "_⟨Übung⟩_ x");
    }

    #[test]
    fn bold_stays_inside_each_paragraph_heading_and_item() {
        assert_eq!(bold("⟨One\ntwo.\n\nThree.⟩"), "*⟨One\ntwo.*\n\n*Three.⟩*");
        assert_eq!(
            bold("⟨= Paper\nText.\n- a\n  b\n- \n3. c\n/ T: d⟩"),
            "⟨= *Paper*\n*Text.*\n- *a\n  b*\n- \n3. *c*\n/ T: *d⟩*"
        );
    }

    #[test]
    fn each_cursor_gets_its_own_marks() {
        assert_eq!(bold("a| b|"), "*a|* *b|*");
        assert_eq!(bold("⟨a⟩ ⟨b⟩"), "*⟨a⟩* *⟨b⟩*");
        assert_eq!(bold("pa|p|er"), "*pa|p|er*");
    }

    #[test]
    fn a_comment_goes_on_and_off_for_all_lines() {
        let change = |buffer: &Buffer, ranges: &[SelectionRange]| comment(buffer, ranges, "//");

        assert_eq!(lines("Go|od", change), "// Go|od");
        assert_eq!(lines("// Go|od", change), "Go|od");
        assert_eq!(lines("//Go|od", change), "Go|od");
        assert_eq!(
            lines("⟨  a\n\n    b\n⟩c", change),
            "⟨  // a\n\n  //   b\n⟩c"
        );
        assert_eq!(lines("⟨  // a\n\n  //   b⟩", change), "⟨  a\n\n    b⟩");
        assert_eq!(lines("⟨// a\nb⟩", change), "⟨// // a\n// b⟩");
        assert_eq!(lines("|", change), "// |");
    }

    #[test]
    fn the_selected_lines_move_as_a_block() {
        let down = |buffer: &Buffer, ranges: &[SelectionRange]| move_lines(buffer, ranges, true);
        let up = |buffer: &Buffer, ranges: &[SelectionRange]| move_lines(buffer, ranges, false);

        assert_eq!(lines("a|\nb\nc", down), "b\na|\nc");
        assert_eq!(lines("a\nb\nc|", up), "a\nc|\nb");
        assert_eq!(lines("a\n⟨b\nc⟩\nd", up), "⟨b\nc⟩\na\nd");
        assert_eq!(lines("a\n⟨b\nc⟩\nd", down), "a\nd\n⟨b\nc⟩");
        assert_eq!(lines("|a\r\nb", down), "b\r\n|a");
        assert_eq!(lines("a|\nb\nc|\nd", down), "b\na|\nd\nc|");
        assert_eq!(lines("a|\nb", up), "a|\nb");
        assert_eq!(lines("a\nb|\n", down), "a\nb|\n");
    }

    #[test]
    fn a_copy_of_the_lines_comes_below_them() {
        assert_eq!(lines("a|b\nc", duplicate), "ab\na|b\nc");
        assert_eq!(lines("⟨a\nb⟩", duplicate), "a\nb\n⟨a\nb⟩");
        assert_eq!(lines("a|\nb\nc|", duplicate), "a\na|\nb\nc\nc|");
    }

    #[test]
    fn a_copy_of_selected_words_comes_after_them() {
        assert_eq!(lines("a ⟨b⟩ c", duplicate), "a b⟨b⟩ c");
        assert_eq!(lines("⟨a⟩ ⟨bc⟩ d|", duplicate), "a⟨a⟩ bc⟨bc⟩ d|");
        assert_eq!(lines("a\n⟨b\n⟩c", duplicate), "a\nb\n⟨b\n⟩c");
    }

    #[test]
    fn lines_go_in_and_out() {
        let deeper =
            |buffer: &Buffer, ranges: &[SelectionRange]| indent(buffer, ranges, false, INDENT);
        let back =
            |buffer: &Buffer, ranges: &[SelectionRange]| indent(buffer, ranges, true, INDENT);

        assert_eq!(lines("⟨- a\n\n- b⟩", deeper), "⟨  - a\n\n  - b⟩");
        assert_eq!(lines("⟨  - a\n\n - b⟩", back), "⟨- a\n\n- b⟩");
        assert_eq!(lines("\t- a|", back), "- a|");
        assert_eq!(lines("- a|", back), "- a|");
        let (buffer, ranges) = read("⟨a\nb⟩");
        assert!(spans_lines(&buffer, &ranges));
        let (buffer, ranges) = read("⟨a⟩\n|b");
        assert!(!spans_lines(&buffer, &ranges));
    }

    #[test]
    fn a_new_line_continues_a_list_until_an_empty_item() {
        assert_eq!(lines("- a|", newline), "- a\n- |");
        assert_eq!(lines("  + a|b", newline), "  + a\n  + |b");
        assert_eq!(lines("9. a|", newline), "9. a\n10. |");
        assert_eq!(lines("- a\n- |", newline), "- a\n|");
        assert_eq!(lines("  - |", newline), "  |");
        assert_eq!(lines("- |a", newline), "- \n- |a");
        assert_eq!(lines("= Paper|", newline), "= Paper\n|");
        assert_eq!(lines("-a|", newline), "-a\n|");
        assert_eq!(lines("|- a", newline), "\n|- a");
        assert_eq!(lines("- a ⟨b⟩", newline), "- a \n- |");
    }
    #[test]
    fn a_second_push_removes_the_empty_marks() {
        assert_eq!(bold("Good | paper."), "Good *|* paper.");
        assert_eq!(bold("Good *|* paper."), "Good | paper.");
        assert_eq!(bold("*|*"), "|");
        assert_eq!(bold("*fine*|*paper*"), "*fine**|**paper*");
    }
}
