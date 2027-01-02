//! The fixes of a recognized text. The scan itself does not change.

use std::ops::Range;

use crate::reader::{Area, Letter, PageText};

/// Different words for a part of the text that the program recognized. If the words are the same,
/// a person compared them with the scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fix {
    /// The place of the old words, in bytes from the start of the page.
    pub start: usize,
    pub was: String,
    pub words: String,
}

impl Fix {
    /// The place of the old words. A different version of the program can recognize a little more
    /// or less text before them, so the nearest place counts.
    fn place(&self, text: &str) -> Option<Range<usize>> {
        let is_letter = char::is_alphanumeric;
        let is_whole = |at: usize| {
            let (before, after) = (&text[..at], &text[at + self.was.len()..]);
            let is_cut = before.ends_with(is_letter) && self.was.starts_with(is_letter)
                || self.was.ends_with(is_letter) && after.starts_with(is_letter);
            !is_cut
        };
        let places = text.match_indices(&self.was).map(|(at, _)| at);
        let nearest = places
            .filter(|at| !self.was.is_empty() && is_whole(*at))
            .min_by_key(|at| at.abs_diff(self.start))?;
        Some(nearest..nearest + self.was.len())
    }
}

/// A part of the page with a fix.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece {
    /// The place in the recognized text. Without new words, it includes the space before it.
    was: Range<usize>,
    /// The place in the text with the fixes.
    now: Range<usize>,
}

/// The recognized text of a page with the fixes of the persons.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FixedText {
    pub text: PageText,
    recognized: String,
    pieces: Vec<Piece>,
}

/// The text of a page with its fixes, for a search.
#[must_use]
pub fn fixed(text: &str, fixes: &[Fix]) -> String {
    apply(text, fixes).0
}

/// The new text, and the changed parts in their order. Of two fixes for the same words, the
/// last one counts.
fn apply(text: &str, fixes: &[Fix]) -> (String, Vec<Piece>) {
    let mut chosen: Vec<(Range<usize>, &str)> = Vec::new();
    for fix in fixes.iter().rev() {
        let Some(place) = fix.place(text) else {
            continue;
        };
        let is_free = |(other, _): &(Range<usize>, &str)| {
            other.end <= place.start || place.end <= other.start
        };
        if chosen.iter().all(is_free) {
            chosen.push((place, &fix.words));
        }
    }
    chosen.sort_by_key(|(place, _)| place.start);
    let mut now = String::with_capacity(text.len());
    let mut pieces = Vec::with_capacity(chosen.len());
    let mut at = 0;
    for (mut was, words) in chosen {
        if words.is_empty() && text[at..was.start].ends_with(' ') {
            was.start -= 1;
        }
        now.push_str(&text[at..was.start]);
        let start = now.len();
        now.push_str(words);
        at = was.end;
        pieces.push(Piece {
            was,
            now: start..now.len(),
        });
    }
    now.push_str(&text[at..]);
    (now, pieces)
}

impl FixedText {
    #[must_use]
    pub fn new(recognized: &PageText, fixes: &[Fix]) -> Self {
        let (text, pieces) = apply(recognized.text(), fixes);
        let letters = letters(&text, recognized, &pieces);
        Self {
            text: recognized.with_text(text, letters),
            recognized: recognized.text().to_owned(),
            pieces,
        }
    }

    /// The fix that puts the words at a place of the text. It includes the fixes
    /// that are there, so that each part of the recognized text has one fix.
    #[must_use]
    pub fn change(&self, place: Range<usize>, words: &str) -> Option<Fix> {
        let text = self.text.text();
        let meets = |piece: &&Piece| place.start < piece.now.end && piece.now.start < place.end;
        let met: Vec<&Piece> = self.pieces.iter().filter(meets).collect();
        let start = met
            .first()
            .map_or(place.start, |piece| piece.now.start.min(place.start));
        let end = met
            .last()
            .map_or(place.end, |piece| piece.now.end.max(place.end));
        let was = self.recognized_place(start)..self.recognized_place(end);
        Some(Fix {
            start: was.start,
            was: self.recognized.get(was)?.to_owned(),
            words: [
                text.get(start..place.start)?,
                words,
                text.get(place.end..end)?,
            ]
            .concat(),
        })
    }

    /// If a person compared all words at this place with the scan.
    #[must_use]
    pub fn is_checked(&self, place: &Range<usize>) -> bool {
        let covers = |piece: &Piece| piece.now.start <= place.start && place.end <= piece.now.end;
        self.pieces.iter().any(covers)
    }

    /// The place in the recognized text, for a place that is not inside a fix.
    fn recognized_place(&self, now: usize) -> usize {
        let before = self.pieces.iter().take_while(|piece| piece.now.end <= now);
        before
            .last()
            .map_or(now, |piece| piece.was.end + (now - piece.now.end))
    }
}

/// The letters of the new text. The new words are at the place of the old ones, and each letter
/// has an equal part of it.
fn letters(text: &str, recognized: &PageText, pieces: &[Piece]) -> Vec<Letter> {
    let old = recognized.letters();
    let mut letters = Vec::with_capacity(old.len());
    let mut next = 0;
    // The distance between a place in the new text and in the old text.
    let moved = |letter: &Letter, piece: Option<&Piece>| {
        let (was, now) = piece.map_or((0, 0), |piece| (piece.was.end, piece.now.end));
        Letter {
            range: letter.range.start - was + now..letter.range.end - was + now,
            area: letter.area,
        }
    };
    let mut before = None;
    for piece in pieces {
        while let Some(letter) = old
            .get(next)
            .filter(|letter| letter.range.start < piece.was.start)
        {
            letters.push(moved(letter, before));
            next += 1;
        }
        let first = next;
        while old
            .get(next)
            .is_some_and(|letter| letter.range.start < piece.was.end)
        {
            next += 1;
        }
        letters.extend(spread(text, &piece.now, &old[first..next]));
        before = Some(piece);
    }
    letters.extend(old[next..].iter().map(|letter| moved(letter, before)));
    letters
}

/// The letters of the new words on the place of the old letters.
fn spread(text: &str, now: &Range<usize>, old: &[Letter]) -> Vec<Letter> {
    let signs: Vec<(usize, char)> = text[now.clone()].char_indices().collect();
    if old.is_empty() {
        return Vec::new();
    }
    let share = count(old.len()) / count(signs.len());
    signs
        .iter()
        .enumerate()
        .filter(|(_, (_, sign))| !sign.is_whitespace())
        .map(|(index, (at, sign))| {
            let start = now.start + at;
            Letter {
                range: start..start + sign.len_utf8(),
                area: part(old, count(index) * share, count(index + 1) * share),
            }
        })
        .collect()
}

/// The area between two places, measured in old letters.
fn part(old: &[Letter], from: f32, to: f32) -> Area {
    let mut found: Option<Area> = None;
    for (index, letter) in old.iter().enumerate() {
        let (start, end) = (count(index), count(index + 1));
        let (left, right) = (from.max(start), to.min(end));
        if right - left < 0.001 {
            continue;
        }
        let area = Area {
            x: letter.area.x + (left - start) * letter.area.width,
            width: (right - left) * letter.area.width,
            ..letter.area
        };
        match found {
            // The old words can end in the next line.
            Some(first) if !first.shares_line_with(area) => break,
            Some(first) => found = Some(first.joined(area)),
            None => found = Some(area),
        }
    }
    found.unwrap_or_else(|| old[old.len() - 1].area)
}

fn count(length: usize) -> f32 {
    u16::try_from(length).map_or(f32::from(u16::MAX), f32::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each letter is 10 points wide, and each line is 20 points high.
    fn page(text: &str) -> PageText {
        let (mut x, mut y) = (0.0, 0.0);
        let mut letters = Vec::new();
        for (at, sign) in text.char_indices() {
            if sign == '\n' {
                (x, y) = (0.0, y + 20.0);
                continue;
            }
            if sign != ' ' {
                letters.push(Letter {
                    range: at..at + sign.len_utf8(),
                    area: Area {
                        x,
                        y,
                        width: 10.0,
                        height: 12.0,
                    },
                });
            }
            x += 10.0;
        }
        PageText::new(text.to_owned(), letters).recognized()
    }

    fn fix(start: usize, was: &str, words: &str) -> Fix {
        Fix {
            start,
            was: was.to_owned(),
            words: words.to_owned(),
        }
    }

    const PAGE: &str = "The wick draws the rnelted wax.\nIt | was made in l861.";

    #[test]
    fn a_fix_can_stand_next_to_a_comma() {
        let text = fixed(
            "Hot wax, rnelted, in a mold",
            &[fix(9, "rnelted", "melted")],
        );

        assert_eq!(text, "Hot wax, melted, in a mold");
    }

    fn fixed_page() -> FixedText {
        FixedText::new(
            &page(PAGE),
            &[
                fix(19, "rnelted", "melted"),
                fix(35, "|", ""),
                fix(49, "l861.", "1861."),
            ],
        )
    }

    #[test]
    fn the_new_words_are_in_the_text() {
        let now = "The wick draws the melted wax.\nIt was made in 1861.";

        assert_eq!(fixed_page().text.text(), now);
        assert!(fixed_page().text.is_recognized());
    }

    #[test]
    fn the_new_words_are_at_the_place_of_the_old_ones() {
        let text = fixed_page().text;

        for (words, x, y, width) in [
            ("melted", 190.0, 0.0, 70.0),
            ("wax", 270.0, 0.0, 30.0),
            ("made", 90.0, 20.0, 40.0),
            ("1861", 170.0, 20.0, 40.0),
        ] {
            let (from, to) = text.find(words)[0];
            let areas = text.areas(from, to);
            assert_eq!(areas.len(), 1, "{words}");
            let found = areas[0];
            let far = (found.x - x).abs() + (found.y - y).abs() + (found.width - width).abs();
            assert!(far < 0.1, "{words}: {found:?}");
        }
    }

    #[test]
    fn a_fix_finds_its_words_after_a_small_change_of_the_text() {
        let text = "The wax and wax.";

        let near = |start| fixed(text, &[fix(start, "wax", "wick")]);

        assert_eq!(near(2), "The wick and wax.");
        assert_eq!(fixed(text, &[fix(0, "wa", "x")]), text, "a part");
        assert_eq!(fixed(text, &[fix(0, "ink", "x")]), text, "gone");
    }

    #[test]
    fn a_second_change_of_the_same_words_keeps_the_recognized_ones() {
        let page = fixed_page();
        let at = page.text.text().find("melted").unwrap();

        let change = page.change(at..at + "melted wax.".len(), "soft wax.");

        assert_eq!(change, Some(fix(19, "rnelted wax.", "soft wax.")));
    }

    #[test]
    fn a_change_after_a_fix_has_the_recognized_place() {
        let page = fixed_page();
        let at = page.text.text().find("made").unwrap();

        let change = page.change(at..at + 4, "cast").unwrap();

        assert_eq!(change, fix(PAGE.find("made").unwrap(), "made", "cast"));
    }

    #[test]
    fn the_last_fix_of_two_for_the_same_words_counts() {
        let both = [fix(4, "wax", "wick"), fix(0, "The wax", "A mold")];

        assert_eq!(fixed("The wax is soft.", &both), "A mold is soft.");
    }

    #[test]
    fn a_word_that_a_person_compared_is_checked() {
        let page = FixedText::new(&page("The Tnit wax."), &[fix(4, "Tnit", "Tnit")]);

        assert!(page.is_checked(&(4..8)));
        assert!(!page.is_checked(&(0..3)));
    }
}
