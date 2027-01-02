//! The words of a scan that the text recognition probably read wrong.

use std::ops::Range;

/// What the program read, and what the page can have. The usual pairs come first.
const ALIKE: [(&str, &str); 37] = [
    ("rn", "m"),
    ("m", "rn"),
    ("li", "h"),
    ("h", "li"),
    ("cl", "d"),
    ("d", "cl"),
    ("vv", "w"),
    ("ii", "n"),
    ("n", "ri"),
    ("ri", "n"),
    ("b", "h"),
    ("h", "b"),
    ("c", "e"),
    ("e", "c"),
    ("n", "u"),
    ("u", "n"),
    ("u", "i"),
    ("b", "li"),
    ("in", "m"),
    ("ni", "m"),
    ("m", "in"),
    ("l", "i"),
    ("i", "l"),
    ("l", "t"),
    ("t", "l"),
    ("t", "i"),
    ("i", "t"),
    ("f", "t"),
    ("t", "f"),
    ("f", "s"),
    ("o", "e"),
    ("e", "o"),
    ("a", "o"),
    ("o", "a"),
    ("v", "y"),
    ("y", "v"),
    ("g", "q"),
];

/// A name is not in the dictionary, and with a rare pair it is soon near to a word.
const USUAL_PAIRS: usize = 12;
/// The same is true for a short word of a different language.
const SHORT: usize = 3;

const DIGITS: [(char, char); 9] = [
    ('l', '1'),
    ('I', '1'),
    ('i', '1'),
    ('O', '0'),
    ('o', '0'),
    ('S', '5'),
    ('s', '5'),
    ('B', '8'),
    ('Z', '2'),
];

const LETTERS: [(char, char); 6] = [
    ('1', 'l'),
    ('0', 'o'),
    ('5', 's'),
    ('8', 'B'),
    ('6', 'b'),
    ('9', 'g'),
];

/// The letters after a number in "3rd", "1860s", "8vo", or "12a".
const AFTER_NUMBER: [&str; 24] = [
    "st", "nd", "rd", "th", "s", "d", "a", "b", "c", "e", "f", "ff", "n", "nn", "mo", "vo", "to",
    "mm", "cm", "m", "km", "kg", "g", "x",
];

/// Books rarely have these signs, so they are usually dirt or a line on the paper.
const STRAY: [char; 14] = [
    '|', '~', '^', '_', '\\', '¬', '`', '{', '}', '<', '>', '■', '□', '¦',
];

/// Signs that can stand between two spaces.
const ALONE: [char; 20] = [
    '—', '–', '-', '…', '.', '*', '&', '§', '¶', '†', '‡', '=', '+', '•', '·', '%', '/', '×', '#',
    '№',
];

/// The words that often lose the space next to them. "In" is not one of them, because many rare
/// words start with it.
const SMALL_WORDS: [&str; 13] = [
    "of", "to", "by", "the", "and", "was", "his", "for", "that", "with", "from", "not", "had",
];

/// Short words of other languages in names, titles, and quotations.
const FOREIGN: [&str; 24] = [
    "ad", "al", "das", "de", "del", "den", "der", "des", "di", "die", "du", "el", "en", "et", "la",
    "las", "le", "les", "los", "per", "sur", "und", "van", "von",
];

/// A word that a person must compare with the scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Doubt {
    /// The place in the text, from space to space.
    pub range: Range<usize>,
    /// The words that the page probably has. An empty text removes the sign.
    pub proposal: Option<String>,
}

/// The doubtful words of a recognized page, in their order. `knows` looks in the dictionaries.
///
/// A wrong word that is also a word, such as "modem" for "modern", is not in the list.
#[must_use]
pub fn doubts(text: &str, knows: impl Fn(&str) -> bool) -> Vec<Doubt> {
    let knows = |word: &str| knows(&word.replace('’', "'"));
    let tokens = tokens(text);
    let check = Check {
        has_language: has_language(&tokens, knows),
        knows: &knows,
    };
    let mut found = Vec::new();
    let mut tokens = tokens.iter().peekable();
    while let Some(token) = tokens.next() {
        if let Some(next) = tokens.next_if(|next| token.goes_on_in(next, text)) {
            found.extend(check.divided(token, next));
        } else if token.is_cut_at_the_end(tokens.peek().copied(), text) {
            // The rest of the word is on the next page or below a picture.
        } else if let Some(doubt) = check.token(token) {
            let hyphen = tokens
                .next_if(|next| check.lost_hyphen(token, next, text))
                .map(|_| format!("{}-", bare(token.words)));
            found.push(Doubt {
                proposal: hyphen.or(doubt.proposal),
                ..doubt
            });
        }
    }
    found
}

/// If the dictionaries have the language of a text. Without it, `doubts` finds only wrong digits and
/// signs.
#[must_use]
pub fn knows_language(text: &str, knows: impl Fn(&str) -> bool) -> bool {
    has_language(&tokens(text), knows)
}

fn has_language(tokens: &[Token<'_>], knows: impl Fn(&str) -> bool) -> bool {
    let words = tokens.iter().map(|token| bare(token.words));
    let words: Vec<&str> = words
        .filter(|word| word.len() > 2 && word.chars().all(char::is_lowercase))
        .collect();
    let count = words.iter().filter(|word| knows(word)).count();
    2 * count >= words.len()
}

fn bare(words: &str) -> &str {
    words.trim_matches(|sign: char| !sign.is_alphanumeric())
}

#[derive(Debug, Clone, Copy)]
struct Token<'a> {
    start: usize,
    words: &'a str,
}

fn tokens(text: &str) -> Vec<Token<'_>> {
    let mut found = Vec::new();
    let mut start = 0;
    for part in text.split_inclusive(char::is_whitespace) {
        let words = part.trim_end();
        if !words.is_empty() {
            found.push(Token { start, words });
        }
        start += part.len();
    }
    found
}

impl Token<'_> {
    fn end(&self) -> usize {
        self.start + self.words.len()
    }

    fn range(&self) -> Range<usize> {
        self.start..self.end()
    }

    fn before_hyphen(&self) -> Option<&str> {
        self.words.strip_suffix(['-', '\u{ad}'])
    }

    /// If the text has only the first part of a divided word.
    fn is_cut_at_the_end(&self, next: Option<&Token<'_>>, text: &str) -> bool {
        let after = &text[self.end()..next.map_or(text.len(), |next| next.start)];
        let is_last = next.is_none() || after.matches('\n').count() > 1;
        is_last
            && self
                .before_hyphen()
                .is_some_and(|words| words.chars().all(char::is_alphabetic))
    }

    /// If a hyphen at the end of the line divides the word.
    fn goes_on_in(&self, next: &Token<'_>, text: &str) -> bool {
        let is_word = |words: &str| words.ends_with(char::is_alphabetic);
        self.before_hyphen().is_some_and(is_word)
            && next.words.starts_with(char::is_alphabetic)
            && text[self.end()..next.start].matches('\n').count() == 1
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Reading {
    Right,
    Wrong(Option<String>),
}

struct Check<'a, K> {
    has_language: bool,
    knows: &'a K,
}

impl<K: Fn(&str) -> bool> Check<'_, K> {
    /// If the program did not see the hyphen at the end of the line, or read a different sign.
    fn lost_hyphen(&self, token: &Token<'_>, next: &Token<'_>, text: &str) -> bool {
        let (first, second) = (bare(token.words), bare(next.words));
        text[token.end()..next.start].contains('\n')
            && second.starts_with(char::is_lowercase)
            && (self.knows)(&format!("{first}{second}"))
    }

    fn token(&self, token: &Token<'_>) -> Option<Doubt> {
        match self.words(token.words) {
            Reading::Right => None,
            Reading::Wrong(proposal) => Some(Doubt {
                range: token.range(),
                proposal,
            }),
        }
    }

    /// A word with its second part in the next line. The doubt is at the part with the error.
    fn divided(&self, first: &Token<'_>, second: &Token<'_>) -> Option<Doubt> {
        let head = first.before_hyphen()?;
        let hyphen = &first.words[head.len()..];
        if self.words(&format!("{head}-{}", second.words)) == Reading::Right {
            return None;
        }
        let Reading::Wrong(proposal) = self.words(&format!("{head}{}", second.words)) else {
            return None;
        };
        let proposal = proposal.filter(|words| !words.contains(' '));
        if let Some(rest) = proposal
            .as_deref()
            .and_then(|words| words.strip_prefix(head))
        {
            return Some(Doubt {
                range: second.range(),
                proposal: Some(rest.to_owned()),
            });
        }
        let start = proposal
            .as_deref()
            .and_then(|words| words.strip_suffix(second.words));
        Some(Doubt {
            range: first.range(),
            proposal: start.map(|start| format!("{start}{hyphen}")),
        })
    }

    /// The text between two spaces.
    fn words(&self, words: &str) -> Reading {
        if !words.contains(char::is_alphanumeric) {
            return if words.chars().all(|sign| ALONE.contains(&sign)) {
                Reading::Right
            } else {
                Reading::Wrong(Some(String::new()))
            };
        }
        if words.contains(STRAY) {
            let clean = words.replace(STRAY, "");
            return match self.words(&clean) {
                Reading::Wrong(Some(better)) => Reading::Wrong(Some(better)),
                Reading::Right | Reading::Wrong(None) => Reading::Wrong(Some(clean)),
            };
        }
        let mut better = String::with_capacity(words.len());
        let (mut is_wrong, mut is_better) = (false, false);
        for piece in pieces(words) {
            match self.piece(piece) {
                Reading::Right => better.push_str(piece),
                Reading::Wrong(proposal) => {
                    is_wrong = true;
                    is_better |= proposal.is_some();
                    better.push_str(proposal.as_deref().unwrap_or(piece));
                }
            }
        }
        if is_wrong {
            Reading::Wrong(is_better.then_some(better))
        } else {
            Reading::Right
        }
    }

    /// A word without signs, or the signs between two words.
    fn piece(&self, piece: &str) -> Reading {
        let digits = piece.chars().filter(char::is_ascii_digit).count();
        let length = piece.chars().count();
        if !piece.contains(char::is_alphanumeric) {
            return if is_note_sign(piece, length) {
                Reading::Wrong(None)
            } else {
                Reading::Right
            };
        }
        if digits == length {
            return Reading::Right;
        }
        if digits > 0 {
            return self.with_digits(piece, digits, length);
        }
        if length == 1 {
            return if piece == "l" {
                Reading::Wrong(Some("I".to_owned()))
            } else {
                Reading::Right
            };
        }
        let stem = piece.strip_suffix("’s").or(piece.strip_suffix("'s"));
        let stem = stem.unwrap_or(piece);
        let is_foreign = FOREIGN.contains(&piece);
        if is_foreign || (self.knows)(piece) || (self.knows)(stem) || is_roman(piece) {
            return Reading::Right;
        }
        if let Some(reading) = self.with_wrong_capitals(piece) {
            return reading;
        }
        let is_name = piece.starts_with(char::is_uppercase);
        let pairs = if is_name || length <= SHORT {
            USUAL_PAIRS
        } else {
            ALIKE.len()
        };
        if let Some(better) = self.alike(piece, &ALIKE[..pairs]) {
            return Reading::Wrong(Some(better));
        }
        if is_name {
            return Reading::Right;
        }
        if let Some(two) = self.two_words(piece) {
            return Reading::Wrong(Some(two));
        }
        if self.has_language {
            Reading::Wrong(None)
        } else {
            Reading::Right
        }
    }

    fn with_digits(&self, piece: &str, digits: usize, length: usize) -> Reading {
        let after = piece.trim_start_matches(|sign: char| sign.is_ascii_digit());
        if AFTER_NUMBER.contains(&after) {
            return Reading::Right;
        }
        if 2 * digits >= length
            && let Some(number) = exchanged(piece, &DIGITS, |sign| sign.is_ascii_digit())
        {
            return Reading::Wrong(Some(number));
        }
        let word = exchanged(piece, &LETTERS, char::is_alphabetic);
        match word.filter(|word| (self.knows)(word)) {
            Some(word) => Reading::Wrong(Some(word)),
            None if length > 3 => Reading::Wrong(None),
            None => Reading::Right,
        }
    }

    /// A capital in the middle of a word, such as "tHe".
    fn with_wrong_capitals(&self, piece: &str) -> Option<Reading> {
        let mut signs = piece.chars();
        let first = signs.next()?;
        let rest = signs.as_str();
        let is_all_large = !piece.contains(char::is_lowercase);
        let is_name = ["Mc", "Mac", "De", "La", "Le", "Du", "O’", "O'", "D’", "D'"]
            .iter()
            .any(|start| piece.starts_with(start));
        if is_all_large || is_name || !rest.contains(char::is_uppercase) {
            return None;
        }
        let small = format!("{first}{}", rest.to_lowercase());
        let found = (self.knows)(&small).then_some(small);
        Some(Reading::Wrong(found.or_else(|| self.alike(piece, &ALIKE))))
    }

    /// The first word of the dictionary that has one pair of letters exchanged, at one place or
    /// at all places.
    fn alike(&self, piece: &str, pairs: &[(&str, &str)]) -> Option<String> {
        pairs.iter().find_map(|(read, meant)| {
            let places: Vec<usize> = piece.match_indices(read).map(|(at, _)| at).collect();
            let one = places.iter().map(|at| {
                let (start, end) = (&piece[..*at], &piece[at + read.len()..]);
                format!("{start}{meant}{end}")
            });
            let all = (places.len() > 1).then(|| piece.replace(read, meant));
            one.chain(all).find(|word| (self.knows)(word))
        })
    }

    /// Two words without the space between them, such as "ofthe".
    fn two_words(&self, piece: &str) -> Option<String> {
        let is_small = |word: &str| SMALL_WORDS.contains(&word);
        let is_word = |word: &str| is_small(word) || (word.len() > SHORT && (self.knows)(word));
        let mut places = piece.char_indices().map(|(at, _)| at);
        places.find_map(|at| {
            let (first, second) = piece.split_at(at);
            let are_two =
                (is_small(first) || is_small(second)) && is_word(first) && is_word(second);
            are_two.then(|| format!("{first} {second}"))
        })
    }
}

/// The small number of a footnote often becomes signs such as `*”’`.
fn is_note_sign(signs: &str, length: usize) -> bool {
    let has = |kinds: &[char]| signs.contains(kinds);
    length > 2 && has(&['*', '°', '"', '©', '®']) && has(&['”', '’', '“', '‘', '\'', '*'])
}

/// The words, and the signs between them. An apostrophe between two letters is in the word.
fn pieces(words: &str) -> Vec<&str> {
    let is_letter = |sign: char| sign.is_alphanumeric();
    let mut found: Vec<&str> = Vec::new();
    let mut start = 0;
    let mut before = None;
    for (at, sign) in words.char_indices() {
        let is_apostrophe = matches!(sign, '’' | '\'');
        let is_between =
            before == Some(true) && words[at + sign.len_utf8()..].starts_with(is_letter);
        let kind = is_letter(sign) || (is_apostrophe && is_between);
        if before.is_some_and(|before| before != kind) {
            found.push(&words[start..at]);
            start = at;
        }
        before = Some(kind);
    }
    found.push(&words[start..]);
    found
}

/// The text with other signs for its look-alikes, if each sign is then of the wanted kind.
fn exchanged(
    piece: &str,
    pairs: &[(char, char)],
    is_wanted: impl Fn(char) -> bool,
) -> Option<String> {
    piece
        .chars()
        .map(|sign| {
            if is_wanted(sign) {
                return Some(sign);
            }
            let pair = pairs.iter().find(|(read, _)| *read == sign);
            pair.map(|(_, meant)| *meant)
        })
        .collect()
}

fn is_roman(piece: &str) -> bool {
    piece.chars().all(|sign| {
        matches!(
            sign.to_ascii_lowercase(),
            'i' | 'v' | 'x' | 'l' | 'c' | 'd' | 'm'
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_in_another_language_is_not_known() {
        let knows = |word: &str| ["the", "wick", "flame"].contains(&word);

        assert!(knows_language("The wick and the flame", knows));
        assert!(!knows_language("la cera sube por la mecha", knows));
        assert!(knows_language("XII. 1804", knows), "a page without words");
    }

    const WORDS: &str = "a the wick of candle draws melted wax upward it was first made in by hand \
                         and flame kept its shape modern printer ignorance impression close soon \
                         book so to be not put that hot into molds when is cold";

    /// Each doubtful word with its proposal, or with a question mark.
    fn found(text: &str) -> Vec<String> {
        let knows = |word: &str| {
            let mut words = WORDS.split_whitespace();
            words.any(|known| known == word.to_lowercase())
        };
        let doubts = doubts(text, knows);
        let words = doubts.into_iter().map(|doubt| {
            let proposal = doubt.proposal.unwrap_or_else(|| "?".to_owned());
            format!("{} → {proposal}", &text[doubt.range])
        });
        words.collect()
    }

    #[test]
    fn a_page_without_an_error_has_no_doubt() {
        let text = "“The wick of a candle,” it was first made in 1861 (vol. iv) by hand — by Ann \
                    Brandt’s printer, p. 12a, in the 1860s.";

        assert_eq!(
            found(&text.replace("vol. ", "").replace("p. ", "")),
            [""; 0]
        );
    }

    #[test]
    fn letters_that_look_alike_have_a_proposal() {
        assert_eq!(
            found("The wick draws the rnelted wax, and the flarne kept its sbape."),
            ["rnelted → melted", "flarne → flame", "sbape. → shape.",]
        );
    }

    #[test]
    fn a_letter_in_a_number_and_a_digit_in_a_word_have_a_proposal() {
        assert_eq!(
            found("It was made in l861 by hand, so c1ose to the book."),
            ["l861 → 1861", "c1ose → close"]
        );
    }

    #[test]
    fn dirt_on_the_paper_goes_away() {
        assert_eq!(
            found("The wick | of a candle ~ draws ^the wax."),
            ["| → ", "~ → ", "^the → the",]
        );
    }

    #[test]
    fn two_words_without_a_space_have_a_proposal() {
        assert_eq!(found("The wick ofthe candle."), ["ofthe → of the"]);
    }

    #[test]
    fn a_word_that_no_dictionary_has_is_doubtful() {
        assert_eq!(found("The wick is xqvbt when cold."), ["xqvbt → ?"]);
    }

    #[test]
    fn a_name_is_doubtful_only_with_a_proposal() {
        assert_eq!(
            found("The printer Zoltan made the book in Tblisi."),
            [""; 0]
        );
        assert_eq!(found("Tbe wick is hot."), ["Tbe → The"]);
    }

    #[test]
    fn a_word_can_go_on_in_the_next_line() {
        assert_eq!(found("It was the igno-\nrance of the printer."), [""; 0]);
        assert_eq!(
            found("It was the igno-\nrartce of the printer."),
            ["igno- → ?"]
        );
        assert_eq!(
            found("It was the irnpres-\nsion of the book."),
            ["irnpres- → impres-"]
        );
        assert_eq!(
            found("It was the impres-\nston of the book."),
            ["ston → sion"]
        );
    }

    #[test]
    fn a_hyphen_that_the_program_did_not_see_has_a_proposal() {
        assert_eq!(
            found("It was the impres\nsion of the book, and the igno:\nrance of it."),
            ["impres → impres-", "igno: → igno-"]
        );
    }

    #[test]
    fn the_first_part_of_a_word_at_the_end_of_the_page_is_right() {
        assert_eq!(found("It was the impres-"), [""; 0]);
        assert_eq!(found("It was the impres-\n\nThe wick"), [""; 0]);
    }

    #[test]
    fn a_page_in_a_different_language_has_few_doubts() {
        let text = "Der Docht einer Kerze zieht das geschmolzene Wachs nach oben, und die Flarnme \
                    | bleibt ruhig.";

        assert_eq!(found(text), ["| → "]);
    }

    #[test]
    fn the_signs_in_place_of_a_footnote_number_are_doubtful() {
        assert_eq!(found("The wick is hot.*”’"), ["hot.*”’ → ?"]);
    }
}
