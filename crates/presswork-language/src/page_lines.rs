//! Text with the line breaks of a printed page, for example from a PDF file.

use std::collections::HashSet;

/// A line of a page has this number of characters. A shorter line is a list or a poem, and a
/// longer one is a paragraph.
const USUAL_LINE: std::ops::RangeInclusive<usize> = 25..=160;
/// The characters of a justified line vary. In the middle of a sentence, only a clear
/// difference, in percent, is the end of a paragraph.
const SHORT_LINE: usize = 85;
/// Each third line break is in a sentence.
const BREAKS_IN_SENTENCES: usize = 3;
/// Each fifth line can have the signs of code.
const LINES_OF_CODE: usize = 5;
const BULLETS: &str = "•◦▪‣·*";
/// A hyphen before these words belongs to a word that is not complete, as in "pre- and postwar".
const JOINING_WORDS: [&str; 12] = [
    "and", "or", "to", "und", "oder", "bis", "et", "ou", "y", "o", "e", "en",
];
const LIGATURES: [(char, &str); 7] = [
    ('ﬀ', "ff"),
    ('ﬁ', "fi"),
    ('ﬂ', "fl"),
    ('ﬃ', "ffi"),
    ('ﬄ', "ffl"),
    ('ﬅ', "st"),
    ('ﬆ', "st"),
];
const SOFT_HYPHEN: char = '\u{AD}';

/// The text looks like a part of a printed page: its lines end in the middle of sentences.
#[must_use]
pub fn has_page_lines(text: &str) -> bool {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let words = || lines.iter().filter(|line| !line.is_empty());
    let code = words().filter(|line| is_code(line)).count();
    if code * LINES_OF_CODE >= words().count() {
        return false;
    }
    let breaks = lines
        .windows(2)
        .filter(|pair| !pair[0].is_empty() && !pair[1].is_empty());
    let (mut all, mut in_sentences) = (0_usize, 0);
    for pair in breaks {
        all += 1;
        in_sentences += usize::from(goes_on(pair[0], pair[1]));
    }
    USUAL_LINE.contains(&usual_length(&lines))
        && in_sentences > 0
        && in_sentences * BREAKS_IN_SENTENCES >= all
}

/// The paragraphs of a text with the lines of a page. `knows` is true for a word of a dictionary.
#[must_use]
pub fn paragraphs_of_lines(text: &str, knows: impl Fn(&str) -> bool) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let usual = usual_length(&lines);
    let indented = lines.iter().filter(|line| is_indented(line)).count();
    let has_indents = indented * 2 < lines.len();
    let mut paragraphs: Vec<Vec<&str>> = Vec::new();
    let mut above: Option<&str> = None;
    for line in lines {
        let words = line.trim();
        if words.is_empty() {
            above = None;
            continue;
        }
        let starts = above.is_none_or(|above| {
            (has_indents && is_indented(line) && !above.ends_with(is_hyphen))
                || starts_after(above, words, usual)
        });
        match paragraphs.last_mut() {
            Some(paragraph) if !starts => paragraph.push(words),
            _ => paragraphs.push(vec![words]),
        }
        above = Some(words);
    }
    let words = Words::new(text, &knows);
    paragraphs
        .iter()
        .map(|lines| joined(lines.iter().copied(), &words))
        .collect()
}

/// The lines of one paragraph as one line. `around` has more of the same text. If it has a word
/// with its hyphen, the word keeps the hyphen at a line end too.
#[must_use]
pub fn joined_lines(lines: &str, around: &str, knows: impl Fn(&str) -> bool) -> String {
    joined(lines.lines(), &Words::new(around, &knows))
}

/// What decides if a hyphen at the end of a line belongs to the word.
struct Words<'a> {
    knows: &'a dyn Fn(&str) -> bool,
    /// The parts of words on each side of a hyphen that is not at the end of a line.
    with_hyphen: HashSet<(&'a str, &'a str)>,
}

impl<'a> Words<'a> {
    fn new(text: &'a str, knows: &'a dyn Fn(&str) -> bool) -> Self {
        let mut with_hyphen = HashSet::new();
        for word in text
            .split_whitespace()
            .filter(|word| word.contains(is_hyphen))
        {
            let parts: Vec<&str> = word
                .split(is_hyphen)
                .map(|part| part.trim_matches(|sign: char| !sign.is_alphanumeric()))
                .collect();
            let pairs = parts.windows(2).map(|pair| (pair[0], pair[1]));
            with_hyphen.extend(pairs.filter(|(start, end)| !start.is_empty() && !end.is_empty()));
        }
        Self { knows, with_hyphen }
    }

    fn knows(&self, word: &str) -> bool {
        (self.knows)(word) || (self.knows)(&word.to_lowercase())
    }
}

fn joined<'a>(lines: impl Iterator<Item = &'a str>, words: &Words<'_>) -> String {
    let mut text = String::new();
    for line in lines.map(str::trim).filter(|line| !line.is_empty()) {
        match seam(&text, line, words) {
            Seam::Space => text.push(' '),
            Seam::None => {}
            Seam::Divided => {
                text.pop();
            }
        }
        text.push_str(line);
    }
    text.chars()
        .filter(|letter| *letter != SOFT_HYPHEN)
        .fold(String::new(), |mut plain, letter| {
            match LIGATURES.iter().find(|(sign, _)| *sign == letter) {
                Some((_, letters)) => plain.push_str(letters),
                None => plain.push(letter),
            }
            plain
        })
}

/// What comes between two lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seam {
    Space,
    None,
    /// The hyphen only divides the word, so it goes away.
    Divided,
}

fn seam(text: &str, next: &str, words: &Words<'_>) -> Seam {
    let Some(last) = text.chars().next_back() else {
        return Seam::None;
    };
    if last == SOFT_HYPHEN {
        return Seam::None;
    }
    let first = next.chars().next().unwrap_or(' ');
    if last == '—' || first == '—' || (is_east_asian(last) && is_east_asian(first)) {
        return Seam::None;
    }
    let before = &text[..text.len() - last.len_utf8()];
    if !is_hyphen(last) || !before.ends_with(char::is_alphanumeric) {
        return Seam::Space;
    }
    let start = before
        .rfind(|letter: char| !letter.is_alphanumeric())
        .map_or(0, |at| {
            at + before[at..].chars().next().map_or(1, char::len_utf8)
        });
    let start = &before[start..];
    let end = next
        .find(|letter: char| !letter.is_alphanumeric())
        .map_or(next, |end| &next[..end]);
    hyphen(start, end, words)
}

/// The start of a word, a hyphen at the end of the line, and the end of the word.
fn hyphen(start: &str, end: &str, words: &Words<'_>) -> Seam {
    if end.is_empty() || !start.chars().all(char::is_alphabetic) {
        return Seam::None;
    }
    let whole = format!("{start}{end}");
    if words.knows(&whole) {
        return Seam::Divided;
    }
    if JOINING_WORDS.contains(&end) && words.knows(end) {
        return Seam::Space;
    }
    let is_capital = end.starts_with(char::is_uppercase);
    let is_all_capitals = !whole.chars().any(char::is_lowercase);
    if (is_capital && !is_all_capitals) || end.starts_with(|first: char| first.is_ascii_digit()) {
        return Seam::None;
    }
    let has_hyphen =
        words.with_hyphen.contains(&(start, end)) || (words.knows(start) && words.knows(end));
    if has_hyphen {
        Seam::None
    } else {
        Seam::Divided
    }
}

/// The next line starts a paragraph, because its first word has room in the line above.
fn starts_after(above: &str, next: &str, usual: usize) -> bool {
    if above.ends_with(is_hyphen) {
        return false;
    }
    if next.starts_with(|first| BULLETS.contains(first))
        || is_number(above)
        || is_number(next)
        || is_note(next)
    {
        return true;
    }
    let word = next.split_whitespace().next().unwrap_or(next);
    let with_word = length(above) + 1 + length(word);
    if ends_sentence(above) {
        return with_word <= usual || is_item(next);
    }
    with_word * 100 <= usual * SHORT_LINE && !next.starts_with(char::is_lowercase)
}

/// The sentence goes on in the next line.
fn goes_on(line: &str, next: &str) -> bool {
    let is_small = next.starts_with(char::is_lowercase);
    is_small && !ends_sentence(line) && length(line) >= *USUAL_LINE.start() / 2
}

/// A sentence ends at the end of the line. The number of a footnote can come after it.
fn ends_sentence(line: &str) -> bool {
    let words = line.trim_end_matches(|sign: char| sign.is_ascii_digit());
    words
        .trim_end_matches(['"', '\'', '”', '’', '»', ')', ']', '*'])
        .ends_with(['.', '!', '?', ':', ';', '…'])
}

/// Only a number stands in the line, for example the number of the page.
fn is_number(line: &str) -> bool {
    line.chars().any(|sign| sign.is_ascii_digit())
        && line
            .chars()
            .all(|sign| sign.is_ascii_digit() || matches!(sign, ' ' | '-' | '–' | '—' | '[' | ']'))
}

/// The first line of a footnote, such as `12See the letters`.
fn is_note(line: &str) -> bool {
    let words = line.trim_start_matches(|sign: char| sign.is_ascii_digit());
    let mut letters = words
        .chars()
        .skip_while(|sign| matches!(sign, '"' | '“' | '‘'));
    words.len() < line.len()
        && letters.next().is_some_and(char::is_uppercase)
        && letters.next().is_some_and(char::is_lowercase)
}

/// A line such as `3. Ink` or `b) Ink`.
fn is_item(line: &str) -> bool {
    let Some(mark) = line.split_whitespace().next() else {
        return false;
    };
    let Some(number) = mark.strip_suffix(['.', ')']) else {
        return false;
    };
    let is_letter = mark.ends_with(')') && length(number) == 1;
    is_letter || (number.len() <= 3 && number.chars().all(|sign| sign.is_ascii_digit()))
}

fn is_code(line: &str) -> bool {
    let has_sign = line.contains(['{', '}', '`', '\\', '|']) || line.ends_with(';');
    let is_typst = line.starts_with('#') || line.contains("](") || line.contains(")[");
    has_sign || is_typst || line.starts_with("//") || line.contains(" = ") || line.contains("()")
}

fn is_indented(line: &str) -> bool {
    line.starts_with('\t') || line.starts_with("  ") || line.starts_with('\u{2003}')
}

fn is_hyphen(sign: char) -> bool {
    matches!(sign, '-' | '\u{2010}' | SOFT_HYPHEN)
}

fn is_east_asian(letter: char) -> bool {
    matches!(
        letter,
        '\u{3000}'..='\u{30FF}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{FF00}'..='\u{FFEF}'
    )
}

/// The length of a full line. A line is full if its sentence goes on in the next line. A text
/// without such a line has the length of its longer lines.
fn usual_length(lines: &[&str]) -> usize {
    let mut full: Vec<usize> = lines
        .windows(2)
        .map(|pair| (pair[0].trim(), pair[1].trim()))
        .filter(|(line, next)| !line.is_empty() && goes_on(line, next))
        .map(|(line, _)| length(line))
        .collect();
    if !full.is_empty() {
        full.sort_unstable();
        return full[full.len() / 4];
    }
    let mut all: Vec<usize> = lines
        .iter()
        .map(|line| length(line.trim()))
        .filter(|length| *length > 0)
        .collect();
    all.sort_unstable();
    all.get(all.len() * 3 / 4).copied().unwrap_or_default()
}

fn length(text: &str) -> usize {
    text.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORDS: [&str; 20] = [
        "paper",
        "well",
        "known",
        "and",
        "or",
        "pre",
        "war",
        "candle",
        "the",
        "together",
        "ink",
        "island",
        "publishing",
        "error",
        "mother",
        "in",
        "law",
        "post",
        "printed",
        "maker",
    ];

    const PAGE: &str = "The wick of a candle draws the melted wax up-\n\
        ward, and the flame burns it. A good candle keeps\n\
        its shape until the end.\n\
        A bad one runs down at the side, because the cup\n\
        below the flame has a low edge.";

    fn paragraphs(text: &str) -> Vec<String> {
        paragraphs_of_lines(text, |word| WORDS.contains(&word))
    }

    fn line(text: &str) -> String {
        joined_lines(text, text, |word| WORDS.contains(&word))
    }

    #[test]
    fn the_lines_of_a_page_become_paragraphs() {
        assert_eq!(
            paragraphs(PAGE),
            [
                "The wick of a candle draws the melted wax upward, and the flame burns it. \
                 A good candle keeps its shape until the end.",
                "A bad one runs down at the side, because the cup below the flame has a low edge.",
            ]
        );
    }

    #[test]
    fn an_empty_line_or_an_indent_starts_a_paragraph() {
        let first = "The ink must dry before you fold the sheets.";
        let second = "Then the sheets go to the binder in a box.";

        for between in ["\n\n", "\n \n\n", "\r\n\r\n", "\n  ", "\n\t"] {
            let text = format!("{first}{between}{second}\nThe binder sews them together.");
            let found = paragraphs(&text);
            assert_eq!(found[0], first, "{between:?}");
            assert!(found[1].starts_with(second), "{between:?}");
        }
    }

    #[test]
    fn a_heading_a_list_and_a_page_number_stand_alone() {
        let text = "On paper\n\
            Good books start with good paper, and each sheet\n\
            needs a test. Look at these three things:\n\
            • the weight of the sheet and the direction of its\n\
            grain\n\
            • the color\n\
            12\n\
            The printer answers the other questions.";

        assert_eq!(
            paragraphs(text),
            [
                "On paper",
                "Good books start with good paper, and each sheet needs a test. \
                 Look at these three things:",
                "• the weight of the sheet and the direction of its grain",
                "• the color",
                "12",
                "The printer answers the other questions.",
            ]
        );
    }

    #[test]
    fn a_footnote_starts_a_paragraph() {
        let text = "The printers of the town had three presses.12 They\n\
            used them for books and for the small bills of the\n\
            12See the letters of the printer, where the third\n\
            press has its first picture.";

        assert_eq!(
            paragraphs(text)[1],
            "12See the letters of the printer, where the third press has its first picture."
        );
    }

    #[test]
    fn a_hyphen_stays_only_if_it_belongs_to_the_word() {
        for (text, joined) in [
            ("good pa-\nper", "good paper"),
            ("a well-\nknown book", "a well-known book"),
            ("her mother-in-\nlaw", "her mother-in-law"),
            ("pre-\nand post-war", "pre- and post-war"),
            ("an err-\nor", "an error"),
            ("PUB-\nLISHING", "PUBLISHING"),
            ("Anglo-\nAmerican", "Anglo-American"),
            ("1914-\n1918", "1914-1918"),
            ("the taper-\ning", "the tapering"),
            (
                "a dip-mold, and the dip-\nmold",
                "a dip-mold, and the dip-mold",
            ),
            ("good pa\u{AD}\nper", "good paper"),
            ("good pa\u{2010}\nper", "good paper"),
            ("one thing -\nthen", "one thing - then"),
            ("he waited—\nthen", "he waited—then"),
            ("the ﬁrst ﬂame", "the first flame"),
            ("好的\n纸", "好的纸"),
        ] {
            assert_eq!(line(text), joined, "{text:?}");
        }
    }

    #[test]
    fn a_word_without_a_dictionary_loses_the_hyphen_of_its_line_end() {
        assert_eq!(joined_lines("good pa-\nper", "", |_| false), "good paper");
        assert_eq!(
            joined_lines("well-\nknown", "a well-known book", |_| false),
            "well-known"
        );
    }

    #[test]
    fn a_page_of_a_book_has_page_lines() {
        for text in [
            PAGE,
            "The ink must dry before you fold\nthe sheets.",
            "the grain of the sheet, and the wa-\ntermark",
        ] {
            assert!(has_page_lines(text), "{text}");
        }
    }

    #[test]
    fn other_texts_have_no_page_lines() {
        for text in [
            "",
            "One line of a paragraph that is not from a page.",
            "The first paragraph of a letter is here.\n\nthe second one starts small",
            "Ann Field\n12 Mill Lane\nOxford",
            "Tyger Tyger, burning bright,\nIn the forests of the night;\nWhat immortal hand or eye,\nCould frame thy fearful symmetry?",
            "let first = the_first_line(of_the_code);\nlet second = the_second_line(of_the_code);",
            "#figure(image(\"press.png\"), caption: [A press])\nwith a caption below the picture",
            "paper\nink\nglue\nthread",
            "- the weight of the sheet and its color\n- the direction of the grain in the sheet",
        ] {
            assert!(!has_page_lines(text), "{text}");
        }
    }

    #[test]
    fn a_very_long_text_is_read_in_a_moment() {
        let text = vec![PAGE; 4_000].join("\n\n");
        let start = std::time::Instant::now();

        assert!(has_page_lines(&text));
        assert_eq!(paragraphs(&text).len(), 8_000);

        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
    }
}
