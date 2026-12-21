use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

const BRACKETS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Space,
    Word,
    Punctuation,
}

fn class(grapheme: &str, big: bool) -> Class {
    match grapheme.chars().next() {
        None => Class::Space,
        Some(first) if first.is_whitespace() => Class::Space,
        Some(first) if big || first.is_alphanumeric() || first == '_' => Class::Word,
        Some(_) => Class::Punctuation,
    }
}

pub(crate) fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |index| index + 1)
}

pub(crate) fn line_end(text: &str, at: usize) -> usize {
    match text[at..].find('\n') {
        Some(index) if text[at..at + index].ends_with('\r') => at + index - 1,
        Some(index) => at + index,
        None => text.len(),
    }
}

pub(crate) fn next_line(text: &str, at: usize) -> Option<usize> {
    text[at..].find('\n').map(|index| at + index + 1)
}

pub(crate) fn previous_line(text: &str, at: usize) -> Option<usize> {
    let start = line_start(text, at);
    (start > 0).then(|| line_start(text, start - 1))
}

pub(crate) fn next(text: &str, at: usize) -> usize {
    let end = line_end(text, at);
    at + text[at..end].graphemes(true).next().map_or(0, str::len)
}

pub(crate) fn previous(text: &str, at: usize) -> usize {
    let start = line_start(text, at);
    text[start..at]
        .grapheme_indices(true)
        .next_back()
        .map_or(at, |(index, _)| start + index)
}

pub(crate) fn on_character(text: &str, at: usize) -> usize {
    if at == line_end(text, at) {
        previous(text, at)
    } else {
        at
    }
}

pub(crate) fn indentation(text: &str, at: usize) -> usize {
    let start = line_start(text, at);
    let line = &text[start..line_end(text, at)];
    start + line.len() - line.trim_start().len()
}

pub(crate) fn column(text: &str, at: usize) -> usize {
    text[line_start(text, at)..at].graphemes(true).count()
}

pub(crate) fn at_column(text: &str, line: usize, column: usize) -> usize {
    let end = line_end(text, line);
    let at = text[line..end]
        .grapheme_indices(true)
        .nth(column)
        .map_or(end, |(index, _)| line + index);
    on_character(text, at)
}

pub(crate) fn is_blank(text: &str, at: usize) -> bool {
    text[line_start(text, at)..line_end(text, at)]
        .trim()
        .is_empty()
}

pub(crate) fn word_forward(text: &str, at: usize, big: bool) -> usize {
    let mut graphemes = text[at..].grapheme_indices(true);
    let Some((_, first)) = graphemes.next() else {
        return at;
    };
    let first = class(first, big);
    let mut left = first == Class::Space;
    for (index, grapheme) in graphemes {
        let found = class(grapheme, big);
        left |= found != first;
        let empty_line = grapheme.contains('\n') && line_start(text, at + index) == at + index;
        if left && (found != Class::Space || empty_line) {
            return at + index;
        }
    }
    text.len()
}

pub(crate) fn word_backward(text: &str, at: usize, big: bool) -> usize {
    let mut run = None;
    let mut last = 0;
    for (index, grapheme) in text[..at].grapheme_indices(true).rev() {
        let found = class(grapheme, big);
        match run {
            None if found == Class::Space => {
                if grapheme.contains('\n') && line_start(text, index) == index {
                    return index;
                }
            }
            None => {
                run = Some(found);
                last = index;
            }
            Some(run) if run == found => last = index,
            Some(_) => break,
        }
    }
    last
}

pub(crate) fn word_end(text: &str, at: usize, big: bool) -> usize {
    let mut run = None;
    let mut last = at;
    for (index, grapheme) in text[at..].grapheme_indices(true).skip(1) {
        let found = class(grapheme, big);
        match run {
            None if found == Class::Space => {}
            Some(run) if run != found => break,
            _ => {
                run = Some(found);
                last = at + index;
            }
        }
    }
    last
}

pub(crate) fn run(text: &str, at: usize, big: bool) -> Range<usize> {
    let end = line_end(text, at);
    let start = line_start(text, at);
    let Some(first) = text[at..end].graphemes(true).next() else {
        return at..at;
    };
    let wanted = class(first, big);
    let after = text[at..end]
        .grapheme_indices(true)
        .find(|(_, grapheme)| class(grapheme, big) != wanted)
        .map_or(end, |(index, _)| at + index);
    let before = text[start..at]
        .grapheme_indices(true)
        .rev()
        .take_while(|(_, grapheme)| class(grapheme, big) == wanted)
        .last()
        .map_or(at, |(index, _)| start + index);
    before..after
}

pub(crate) fn is_space(text: &str, at: usize) -> bool {
    text[at..].chars().next().is_none_or(char::is_whitespace)
}

pub(crate) fn word(text: &str, at: usize, big: bool, around: bool) -> Range<usize> {
    let inner = run(text, at, big);
    if !around {
        return inner;
    }
    let end = line_end(text, at);
    if inner.end < end && (is_space(text, at) || is_space(text, inner.end)) {
        return inner.start..run(text, inner.end, big).end;
    }
    let start = line_start(text, at);
    let before = text[start..inner.start].trim_end().len();
    start + before..inner.end
}

pub(crate) fn paragraph_forward(text: &str, at: usize) -> usize {
    let mut line = at;
    let mut in_text = !is_blank(text, at);
    while let Some(next) = next_line(text, line) {
        let blank = is_blank(text, next);
        if blank && in_text {
            return next;
        }
        in_text |= !blank;
        line = next;
    }
    text.len()
}

pub(crate) fn paragraph_backward(text: &str, at: usize) -> usize {
    let mut line = at;
    let mut in_text = !is_blank(text, at);
    while let Some(previous) = previous_line(text, line) {
        let blank = is_blank(text, previous);
        if blank && in_text {
            return previous;
        }
        in_text |= !blank;
        line = previous;
    }
    0
}

pub(crate) fn paragraph(text: &str, at: usize, around: bool) -> (usize, usize) {
    let blank = is_blank(text, at);
    let mut first = line_start(text, at);
    while let Some(line) = previous_line(text, first).filter(|line| is_blank(text, *line) == blank)
    {
        first = line;
    }
    let last_of = |from: usize, blank: bool| {
        let mut last = from;
        while let Some(line) = next_line(text, last).filter(|line| is_blank(text, *line) == blank) {
            last = line;
        }
        last
    };
    let last = last_of(line_start(text, at), blank);
    if around {
        (first, last_of(last, !blank))
    } else {
        (first, last)
    }
}

pub(crate) fn matching(text: &str, at: usize) -> Option<usize> {
    let found = text[at..].chars().next()?;
    for (open, close) in BRACKETS {
        if found == open {
            return closing(text, at, open, close);
        }
        if found == close {
            return opening(text, at, open, close);
        }
    }
    None
}

fn closing(text: &str, at: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0_usize;
    for (index, found) in text[at..].char_indices().skip(1) {
        if found == open {
            depth += 1;
        } else if found == close {
            if depth == 0 {
                return Some(at + index);
            }
            depth -= 1;
        }
    }
    None
}

fn opening(text: &str, at: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0_usize;
    for (index, found) in text[..at].char_indices().rev() {
        if found == close {
            depth += 1;
        } else if found == open {
            if depth == 0 {
                return Some(index);
            }
            depth -= 1;
        }
    }
    None
}

pub(crate) fn next_match(text: &str, at: usize) -> Option<usize> {
    let end = line_end(text, at);
    text[at..end]
        .char_indices()
        .find(|(_, found)| {
            BRACKETS
                .iter()
                .any(|(open, close)| found == open || found == close)
        })
        .and_then(|(index, _)| matching(text, at + index))
}

pub(crate) fn between(text: &str, at: usize, name: char, around: bool) -> Option<Range<usize>> {
    let (start, end) = match name {
        '(' | ')' | 'b' => enclosing(text, at, '(', ')')?,
        '[' | ']' => enclosing(text, at, '[', ']')?,
        '{' | '}' | 'B' => enclosing(text, at, '{', '}')?,
        '"' | '\'' | '`' | '$' | '*' | '_' => quotes(text, at, name)?,
        _ => return None,
    };
    Some(if around {
        start..end + 1
    } else {
        start + 1..end
    })
}

fn enclosing(text: &str, at: usize, open: char, close: char) -> Option<(usize, usize)> {
    let start = if text[at..].starts_with(open) {
        at
    } else {
        opening(text, at, open, close)?
    };
    closing(text, start, open, close).map(|end| (start, end))
}

fn quotes(text: &str, at: usize, quote: char) -> Option<(usize, usize)> {
    let start = line_start(text, at);
    let line = &text[start..line_end(text, at)];
    let places: Vec<usize> = line
        .match_indices(quote)
        .map(|(index, _)| index)
        .filter(|index| !line[..*index].ends_with('\\'))
        .map(|index| start + index)
        .collect();
    places
        .as_chunks::<2>()
        .0
        .iter()
        .map(|[open, close]| (*open, *close))
        .find(|(_, end)| at <= *end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_have_a_start_and_an_end_without_the_line_break() {
        let text = "ab\r\ncd\n";

        assert_eq!((line_start(text, 1), line_end(text, 1)), (0, 2));
        assert_eq!((line_start(text, 5), line_end(text, 5)), (4, 6));
        assert_eq!(
            (next_line(text, 1), previous_line(text, 5)),
            (Some(4), Some(0))
        );
        assert_eq!((next_line(text, 7), previous_line(text, 1)), (None, None));
    }

    #[test]
    fn words_go_over_punctuation_spaces_and_empty_lines() {
        let text = "one, two\n\nthree";
        let steps = |big| {
            let mut at = 0;
            std::iter::from_fn(|| {
                at = word_forward(text, at, big);
                (at < text.len()).then_some(at)
            })
            .collect::<Vec<_>>()
        };

        assert_eq!(steps(false), [3, 5, 9, 10]);
        assert_eq!(steps(true), [5, 9, 10]);
        assert_eq!(word_backward(text, 10, false), 9);
        assert_eq!(word_backward(text, 9, false), 5);
        assert_eq!(word_backward(text, 5, false), 3);
        assert_eq!(word_end(text, 0, false), 2);
        assert_eq!(word_end(text, 2, false), 3);
    }

    #[test]
    fn a_word_object_takes_the_space_after_it_or_before_it() {
        let text = "one two";

        assert_eq!(word(text, 1, false, false), 0..3);
        assert_eq!(word(text, 1, false, true), 0..4);
        assert_eq!(word(text, 5, false, true), 3..7);
    }

    #[test]
    fn brackets_and_quotes_give_the_text_between_them() {
        let text = "#f(a, (b), \"c d\") $x$";

        assert_eq!(between(text, 3, '(', false), Some(3..16));
        assert_eq!(between(text, 7, 'b', true), Some(6..9));
        assert_eq!(between(text, 13, '"', false), Some(12..15));
        assert_eq!(between(text, 0, '$', false), Some(19..20));
        assert_eq!(between(text, 0, '[', false), None);
        assert_eq!(matching(text, 2), Some(16));
        assert_eq!(matching(text, 16), Some(2));
    }

    #[test]
    fn paragraphs_end_at_blank_lines() {
        let text = "a\nb\n\nc\n";

        assert_eq!(paragraph(text, 2, false), (0, 2));
        assert_eq!(paragraph(text, 0, true), (0, 4));
        assert_eq!(paragraph_forward(text, 0), 4);
        assert_eq!(paragraph_backward(text, 5), 4);
    }
}
