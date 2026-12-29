// Presswork changed this file. Refer to third-party/typst/README.md.
use std::hash::{Hash, Hasher};
use std::iter::zip;
use std::ops::Range;
use std::sync::Arc;

use crate::is_newline;

/// The number of bytes that a comparison of two texts reads at a time.
const BLOCK: usize = 64;

/// A text buffer and metadata about lines.
///
/// This is internally reference-counted and thus cheap to clone.
#[derive(Clone)]
pub struct Lines<S>(Arc<LinesInner<S>>);

/// The internal representation of [`Lines`].
#[derive(Clone)]
struct LinesInner<T> {
    lines: Vec<Line>,
    text: T,
}

/// Metadata about a line.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Line {
    /// The UTF-8 byte offset where the line starts.
    byte_idx: usize,
    /// The UTF-16 codepoint offset where the line starts.
    utf16_idx: usize,
}

impl<T: AsRef<str>> Lines<T> {
    /// Create from the text buffer and compute the line metadata.
    pub fn new(text: T) -> Self {
        let lines = lines(text.as_ref());
        Lines(Arc::new(LinesInner { lines, text }))
    }

    /// The text as a string slice.
    pub fn text(&self) -> &str {
        self.0.text.as_ref()
    }

    /// Get the length of the file in UTF-8 encoded bytes.
    pub fn len_bytes(&self) -> usize {
        self.0.text.as_ref().len()
    }

    /// Get the length of the file in UTF-16 code units.
    pub fn len_utf16(&self) -> usize {
        let last = self.0.lines.last().unwrap();
        last.utf16_idx + len_utf16(&self.text()[last.byte_idx..])
    }

    /// Get the length of the file in lines.
    pub fn len_lines(&self) -> usize {
        self.0.lines.len()
    }

    /// Return the index of the UTF-16 code unit at the byte index.
    pub fn byte_to_utf16(&self, byte_idx: usize) -> Option<usize> {
        let line_idx = self.byte_to_line(byte_idx)?;
        let line = self.0.lines.get(line_idx)?;
        let head = self.text().get(line.byte_idx..byte_idx)?;
        Some(line.utf16_idx + len_utf16(head))
    }

    /// Return the index of the line that contains the given byte index.
    pub fn byte_to_line(&self, byte_idx: usize) -> Option<usize> {
        (byte_idx <= self.text().len()).then(|| {
            match self.0.lines.binary_search_by_key(&byte_idx, |line| line.byte_idx) {
                Ok(i) => i,
                Err(i) => i - 1,
            }
        })
    }

    /// Return the index of the column at the byte index.
    ///
    /// The column is defined as the number of characters in the line before the
    /// byte index.
    pub fn byte_to_column(&self, byte_idx: usize) -> Option<usize> {
        let line = self.byte_to_line(byte_idx)?;
        let start = self.line_to_byte(line)?;
        let head = self.text().get(start..byte_idx)?;
        Some(head.chars().count())
    }

    /// Return the index of the line and column at the byte index.
    pub fn byte_to_line_column(&self, byte_idx: usize) -> Option<(usize, usize)> {
        let line = self.byte_to_line(byte_idx)?;
        let start = self.line_to_byte(line)?;
        let head = self.text().get(start..byte_idx)?;
        let col = head.chars().count();
        Some((line, col))
    }

    /// Return the byte index at the UTF-16 code unit.
    pub fn utf16_to_byte(&self, utf16_idx: usize) -> Option<usize> {
        let line = self.0.lines.get(
            match self.0.lines.binary_search_by_key(&utf16_idx, |line| line.utf16_idx) {
                Ok(i) => i,
                Err(i) => i - 1,
            },
        )?;

        let text = self.text();
        let mut k = line.utf16_idx;
        for (i, c) in text[line.byte_idx..].char_indices() {
            if k >= utf16_idx {
                return Some(line.byte_idx + i);
            }
            k += c.len_utf16();
        }

        (k == utf16_idx).then_some(text.len())
    }

    /// Return the byte position at which the given line starts.
    pub fn line_to_byte(&self, line_idx: usize) -> Option<usize> {
        self.0.lines.get(line_idx).map(|line| line.byte_idx)
    }

    /// Return the range which encloses the given line.
    pub fn line_to_range(&self, line_idx: usize) -> Option<Range<usize>> {
        let start = self.line_to_byte(line_idx)?;
        let end = self.line_to_byte(line_idx + 1).unwrap_or(self.text().len());
        Some(start..end)
    }

    /// Return the byte index of the given (line, column) pair, or `None` if
    /// either is out-of-range.
    ///
    /// The column defines the number of characters to go beyond the start of
    /// the line.
    pub fn line_column_to_byte(
        &self,
        line_idx: usize,
        column_idx: usize,
    ) -> Option<usize> {
        let range = self.line_to_range(line_idx)?;
        let line = &self.text()[range.clone()];
        let mut chars = line.chars();
        for _ in 0..column_idx {
            chars.next()?;
        }
        Some(range.start + (line.len() - chars.as_str().len()))
    }
}

impl Lines<String> {
    /// Fully replace the source text.
    ///
    /// This performs a naive (suffix/prefix-based) diff of the old and new text
    /// to produce the smallest single edit that transforms old into new and
    /// then calls [`edit`](Self::edit) with it.
    ///
    /// Returns whether any changes were made.
    pub fn replace(&mut self, new: &str) -> bool {
        let Some((prefix, suffix)) = self.replacement_range(new) else {
            return false;
        };

        let old = self.text();
        let replace = prefix..old.len() - suffix;
        let with = &new[prefix..new.len() - suffix];
        self.edit(replace, with);

        true
    }

    /// Returns the common prefix and suffix lengths.
    /// Returns [`None`] if the old and new strings are equal.
    pub fn replacement_range(&self, new: &str) -> Option<(usize, usize)> {
        let old = self.text();

        let mut prefix = common_prefix(old.as_bytes(), new.as_bytes());

        if prefix == old.len() && prefix == new.len() {
            return None;
        }

        while !old.is_char_boundary(prefix) || !new.is_char_boundary(prefix) {
            prefix -= 1;
        }

        let mut suffix =
            common_suffix(&old.as_bytes()[prefix..], &new.as_bytes()[prefix..]);

        while !old.is_char_boundary(old.len() - suffix)
            || !new.is_char_boundary(new.len() - suffix)
        {
            suffix -= 1;
        }

        Some((prefix, suffix))
    }

    /// Edit the source file by replacing the given range.
    ///
    /// Returns the range in the new source that was ultimately reparsed.
    ///
    /// The method panics if the `replace` range is out of bounds.
    #[track_caller]
    pub fn edit(&mut self, replace: Range<usize>, with: &str) {
        // The edit can join or split a \r and a \n. Thus, the line of the
        // character before the edit is the first one to read again.
        let first = self.byte_to_line(replace.start.saturating_sub(1)).unwrap();

        let inner = Arc::make_mut(&mut self.0);
        let start = inner.lines[first];

        // The first line start after the edit. This line and all later ones only
        // move, so that a small edit in a long text does not read the full rest.
        let later = inner.lines.partition_point(|line| line.byte_idx <= replace.end);
        let moved = inner.lines.get(later).copied();

        // Update the text itself.
        inner.text.replace_range(replace.clone(), with);
        let end_byte = moved.map_or(inner.text.len(), |line| {
            line.byte_idx - replace.end + replace.start + with.len()
        });

        // Recalculate the line starts up to the first one that only moves.
        let changed: Vec<_> = lines_from(
            start.byte_idx,
            start.utf16_idx,
            &inner.text[start.byte_idx..end_byte],
        )
        .collect();

        if let (Some(from), Some(to)) = (moved, changed.last()) {
            for line in &mut inner.lines[later + 1..] {
                line.byte_idx = line.byte_idx - from.byte_idx + to.byte_idx;
                line.utf16_idx = line.utf16_idx - from.utf16_idx + to.utf16_idx;
            }
            inner.lines.splice(first + 1..=later, changed);
        } else {
            inner.lines.splice(first + 1.., changed);
        }
    }
}

impl<S: Hash> Hash for Lines<S> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.text.hash(state);
    }
}

impl<S: AsRef<str>> AsRef<str> for Lines<S> {
    fn as_ref(&self) -> &str {
        self.0.text.as_ref()
    }
}

/// The number of equal bytes at the start. Compares blocks first, which is much
/// faster for long texts.
fn common_prefix(a: &[u8], b: &[u8]) -> usize {
    let equal = BLOCK
        * zip(a.chunks_exact(BLOCK), b.chunks_exact(BLOCK))
            .take_while(|(x, y)| x == y)
            .count();
    equal + zip(&a[equal..], &b[equal..]).take_while(|(x, y)| x == y).count()
}

/// The number of equal bytes at the end.
fn common_suffix(a: &[u8], b: &[u8]) -> usize {
    let equal = BLOCK
        * zip(a.rchunks_exact(BLOCK), b.rchunks_exact(BLOCK))
            .take_while(|(x, y)| x == y)
            .count();
    let (a, b) = (&a[..a.len() - equal], &b[..b.len() - equal]);
    equal
        + zip(a.iter().rev(), b.iter().rev())
            .take_while(|(x, y)| x == y)
            .count()
}

/// Create a line vector.
fn lines(text: &str) -> Vec<Line> {
    std::iter::once(Line { byte_idx: 0, utf16_idx: 0 })
        .chain(lines_from(0, 0, text))
        .collect()
}

/// Compute a line iterator from an offset.
fn lines_from(
    byte_offset: usize,
    utf16_offset: usize,
    text: &str,
) -> impl Iterator<Item = Line> + '_ {
    let mut s = unscanny::Scanner::new(text);
    let mut utf16_idx = utf16_offset;

    std::iter::from_fn(move || {
        s.eat_until(|c: char| {
            utf16_idx += c.len_utf16();
            is_newline(c)
        });

        if s.done() {
            return None;
        }

        if s.eat() == Some('\r') && s.eat_if('\n') {
            utf16_idx += 1;
        }

        Some(Line { byte_idx: byte_offset + s.cursor(), utf16_idx })
    })
}

/// The number of code units this string would use if it was encoded in
/// UTF16. This runs in linear time.
fn len_utf16(string: &str) -> usize {
    string.chars().map(char::len_utf16).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Source;

    const TEST: &str = "ä\tcde\nf💛g\r\nhi\rjkl";

    #[test]
    fn test_source_file_new() {
        let lines = Lines::new(TEST);
        assert_eq!(
            lines.0.lines,
            [
                Line { byte_idx: 0, utf16_idx: 0 },
                Line { byte_idx: 7, utf16_idx: 6 },
                Line { byte_idx: 15, utf16_idx: 12 },
                Line { byte_idx: 18, utf16_idx: 15 },
            ]
        );
    }

    #[test]
    fn test_source_file_pos_to_line() {
        let lines = Lines::new(TEST);
        assert_eq!(lines.byte_to_line(0), Some(0));
        assert_eq!(lines.byte_to_line(2), Some(0));
        assert_eq!(lines.byte_to_line(6), Some(0));
        assert_eq!(lines.byte_to_line(7), Some(1));
        assert_eq!(lines.byte_to_line(8), Some(1));
        assert_eq!(lines.byte_to_line(12), Some(1));
        assert_eq!(lines.byte_to_line(21), Some(3));
        assert_eq!(lines.byte_to_line(22), None);
    }

    #[test]
    fn test_source_file_pos_to_column() {
        let lines = Lines::new(TEST);
        assert_eq!(lines.byte_to_column(0), Some(0));
        assert_eq!(lines.byte_to_column(2), Some(1));
        assert_eq!(lines.byte_to_column(6), Some(5));
        assert_eq!(lines.byte_to_column(7), Some(0));
        assert_eq!(lines.byte_to_column(8), Some(1));
        assert_eq!(lines.byte_to_column(12), Some(2));
    }

    #[test]
    fn test_source_file_utf16() {
        #[track_caller]
        fn roundtrip(lines: &Lines<&str>, byte_idx: usize, utf16_idx: usize) {
            let middle = lines.byte_to_utf16(byte_idx).unwrap();
            let result = lines.utf16_to_byte(middle).unwrap();
            assert_eq!(middle, utf16_idx);
            assert_eq!(result, byte_idx);
        }

        let lines = Lines::new(TEST);
        roundtrip(&lines, 0, 0);
        roundtrip(&lines, 2, 1);
        roundtrip(&lines, 3, 2);
        roundtrip(&lines, 8, 7);
        roundtrip(&lines, 12, 9);
        roundtrip(&lines, 21, 18);
        assert_eq!(lines.byte_to_utf16(22), None);
        assert_eq!(lines.utf16_to_byte(19), None);
    }

    #[test]
    fn test_source_file_roundtrip() {
        #[track_caller]
        fn roundtrip(lines: &Lines<&str>, byte_idx: usize) {
            let line = lines.byte_to_line(byte_idx).unwrap();
            let column = lines.byte_to_column(byte_idx).unwrap();
            let result = lines.line_column_to_byte(line, column).unwrap();
            assert_eq!(result, byte_idx);
        }

        let lines = Lines::new(TEST);
        roundtrip(&lines, 0);
        roundtrip(&lines, 7);
        roundtrip(&lines, 12);
        roundtrip(&lines, 21);
    }

    #[test]
    fn test_source_file_edit() {
        // This tests only the non-parser parts. The reparsing itself is
        // tested separately.
        #[track_caller]
        fn test(prev: &str, range: Range<usize>, with: &str, after: &str) {
            let reference = Lines::new(after);

            let mut edited = Lines::new(prev.to_string());
            edited.edit(range.clone(), with);
            assert_eq!(edited.text(), reference.text());
            assert_eq!(edited.0.lines, reference.0.lines);

            let mut replaced = Lines::new(prev.to_string());
            replaced.replace(&{
                let mut s = prev.to_string();
                s.replace_range(range, with);
                s
            });
            assert_eq!(replaced.text(), reference.text());
            assert_eq!(replaced.0.lines, reference.0.lines);
        }

        // Test inserting at the beginning.
        test("abc\n", 0..0, "hi\n", "hi\nabc\n");
        test("\nabc", 0..0, "hi\r", "hi\r\nabc");

        // Test editing in the middle.
        test(TEST, 4..16, "❌", "ä\tc❌i\rjkl");

        // Test appending.
        test("abc\ndef", 7..7, "hi", "abc\ndefhi");
        test("abc\ndef\n", 8..8, "hi", "abc\ndef\nhi");

        // Test appending with adjoining \r and \n.
        test("abc\ndef\r", 8..8, "\nghi", "abc\ndef\r\nghi");

        // Test removing the text between \r and \n.
        test("abc\rdef\nghi", 4..7, "", "abc\r\nghi");

        // Test inserting text between \r and \n.
        test("abc\r\nghi", 4..4, "def", "abc\rdef\nghi");

        // Test removing everything.
        test(TEST, 0..21, "", "");
    }

    /// The edits come from a fixed sequence of numbers.
    #[test]
    fn test_source_file_many_edits() {
        const PARTS: [&str; 11] =
            ["", "a", "word", "\n", "\r", "\r\n", "\u{2028}", "é", "💛", "\n\nb", " "];
        let mut state = 7u64;
        let mut below = |limit: usize| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 33) as usize % limit
        };

        let mut edited = Lines::new(TEST.repeat(20));
        let mut replaced = edited.clone();
        for _ in 0..2000 {
            let text = edited.text();
            let boundary = |mut at: usize| {
                while !text.is_char_boundary(at) {
                    at -= 1;
                }
                at
            };
            let start = boundary(below(text.len() + 1));
            let end = boundary((start + below(12)).min(text.len())).max(start);
            let with = PARTS[below(PARTS.len())].repeat(1 + below(3));

            edited.edit(start..end, &with);
            replaced.replace(edited.text());

            let reference = Lines::new(edited.text());
            assert_eq!(edited.0.lines, reference.0.lines);
            assert_eq!(replaced.text(), edited.text());
            assert_eq!(replaced.0.lines, reference.0.lines);
        }
    }

    #[test]
    fn test_common_prefix_and_suffix() {
        for len in [0, 1, 63, 64, 65, 200] {
            for at in [0, 1, 62, 63, 64, 130, 199] {
                let text = vec![b'a'; len];
                let mut other = text.clone();
                if let Some(byte) = other.get_mut(at) {
                    *byte = b'b';
                }
                assert_eq!(common_prefix(&text, &other), at.min(len));
                let after = if at < len { len - at - 1 } else { len };
                assert_eq!(common_suffix(&text, &other), after);
            }
        }
    }

    /// The two letters end with the same byte, but no part of a letter is a common end.
    #[test]
    fn test_source_file_replace_letters_with_an_equal_last_byte() {
        for (prev, next) in [("é", "©"), ("©", "₩"), ("aéb", "aũb"), ("‘", "☘")]
        {
            let mut source = Source::detached(prev);

            source.replace(next);

            assert_eq!(source.text(), next);
            assert!(source.root().spanless_eq(Source::detached(next).root()));
        }
    }
}
