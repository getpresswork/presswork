use std::collections::HashSet;
use std::ops::Range;

use presswork_api::QuotationState;

const PAGE_WORDS: [&str; 16] = [
    "p", "pp", "page", "pages", "pag", "pág", "pagg", "s", "seite", "seiten", "str", "side", "sid",
    "с", "стр", "стор",
];
const SHORTEST_PART: usize = 2;
const SHORTEST_NEAR: usize = 4;
const SHORTEST_SPLIT: usize = 6;
const PAGE_END: usize = 1200;
const PAGE_START: usize = 300;
const SHINGLE: usize = 2;
const LONGEST_TEXT: usize = 4000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageText {
    pub label: String,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comparison {
    pub state: QuotationState,
    pub page: Option<usize>,
    pub text: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Same(String),
    Quoted(String),
    Printed(String),
}

#[derive(Debug, PartialEq, Eq)]
struct Cited {
    first: String,
    last: String,
    more: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Found {
    Exact(usize),
    Near(usize, String),
}

impl Found {
    fn page(&self) -> usize {
        match self {
            Self::Exact(page) | Self::Near(page, _) => *page,
        }
    }
}

#[derive(Debug)]
struct Page {
    letters: String,
    text: String,
    words: Vec<Word>,
}

#[derive(Debug)]
struct Word {
    letters: String,
    range: Range<usize>,
}

#[derive(Debug)]
pub struct EditionText {
    labels: Vec<String>,
    pages: Vec<Page>,
}

impl EditionText {
    #[must_use]
    pub fn new(pages: Vec<PageText>) -> Self {
        let (labels, pages) = pages
            .into_iter()
            .map(|page| {
                let text = joined_lines(&page.text);
                let page_text = Page {
                    letters: letters(&text),
                    words: words(&text),
                    text,
                };
                (page.label, page_text)
            })
            .unzip();
        Self { labels, pages }
    }

    #[must_use]
    pub fn compare(&self, quotation: &str, citation: Option<&str>) -> Comparison {
        if self.pages.iter().all(|page| page.letters.is_empty()) {
            return Comparison {
                state: QuotationState::NoText,
                page: None,
                text: None,
            };
        }
        let window = citation
            .and_then(cited)
            .map(|cited| self.window(&cited).unwrap_or(0..0));
        let mut found = Vec::new();
        for part in parts(quotation) {
            let Some(part) = self.find(part, window.clone()) else {
                return Comparison {
                    state: QuotationState::NotFound,
                    page: None,
                    text: None,
                };
            };
            found.push(part);
        }
        let near: Vec<&str> = found
            .iter()
            .filter_map(|part| match part {
                Found::Near(_, text) => Some(text.as_str()),
                Found::Exact(_) => None,
            })
            .collect();
        let page = found.first().map(Found::page);
        let state = if found.is_empty() {
            QuotationState::NotFound
        } else if !near.is_empty() {
            QuotationState::OtherWords
        } else if window
            .is_some_and(|window| found.iter().any(|part| !window.contains(&part.page())))
        {
            QuotationState::OtherPage
        } else {
            QuotationState::Correct
        };
        Comparison {
            state,
            page,
            text: (!near.is_empty()).then(|| near.join(" … ")),
        }
    }

    fn window(&self, cited: &Cited) -> Option<Range<usize>> {
        let place = |label: &str| {
            self.labels
                .iter()
                .position(|known| known.eq_ignore_ascii_case(label))
        };
        let start = place(&cited.first)?;
        let end = place(&cited.last)
            .filter(|end| *end >= start)
            .unwrap_or(start);
        Some(start..(end + 1 + cited.more).min(self.pages.len()))
    }

    fn find(&self, part: &str, window: Option<Range<usize>>) -> Option<Found> {
        let sought = letters(part);
        let all = 0..self.pages.len();
        let places = [window.clone().unwrap_or(0..0), all];
        let page = places
            .iter()
            .find_map(|pages| self.on_one_page(&sought, pages.clone()))
            .or_else(|| {
                places
                    .iter()
                    .find_map(|pages| self.on_two_pages(&sought, pages.clone()))
            });
        if let Some(page) = page {
            return Some(Found::Exact(page));
        }
        let sought = words(part);
        window
            .and_then(|window| self.near(&sought, window.start..window.end + 1))
            .or_else(|| {
                let best = self.likely_page(&sought)?;
                self.near(&sought, best.saturating_sub(1)..best + 2)
            })
    }

    fn on_one_page(&self, sought: &str, pages: Range<usize>) -> Option<usize> {
        pages
            .into_iter()
            .find(|page| self.pages[*page].letters.contains(sought))
    }

    fn on_two_pages(&self, sought: &str, pages: Range<usize>) -> Option<usize> {
        pages.into_iter().find(|page| self.runs_over(sought, *page))
    }

    fn runs_over(&self, sought: &str, page: usize) -> bool {
        let Some(next) = self.pages.get(page + 1) else {
            return false;
        };
        let letters = &self.pages[page].letters;
        let ends: Vec<usize> = sought
            .char_indices()
            .map(|(place, _)| place)
            .skip(SHORTEST_SPLIT)
            .collect();
        let longest = ends.partition_point(|end| letters.contains(&sought[..*end]));
        let Some(end) = longest.checked_sub(1).map(|place| ends[place]) else {
            return false;
        };
        let (head, tail) = sought.split_at(end);
        letters
            .rfind(head)
            .is_some_and(|start| letters.len() - start - head.len() <= PAGE_END)
            && next
                .letters
                .find(tail)
                .is_some_and(|start| start <= PAGE_START)
    }

    fn likely_page(&self, sought: &[Word]) -> Option<usize> {
        let shingles: HashSet<[&str; SHINGLE]> = shingles(sought).collect();
        self.pages
            .iter()
            .enumerate()
            .map(|(place, page)| {
                let shared = shingles_of(page)
                    .filter(|shingle| shingles.contains(shingle))
                    .count();
                (shared, place)
            })
            .filter(|(shared, _)| *shared > 0)
            .max_by_key(|(shared, place)| (*shared, std::cmp::Reverse(*place)))
            .map(|(_, place)| place)
    }

    fn near(&self, sought: &[Word], window: Range<usize>) -> Option<Found> {
        if sought.len() < SHORTEST_NEAR {
            return None;
        }
        let window = window.start..window.end.min(self.pages.len());
        let text: Vec<(usize, &Word)> = window
            .flat_map(|page| self.pages[page].words.iter().map(move |word| (page, word)))
            .collect();
        let place = align(sought, &text)?;
        let found = &text[place];
        let (page, _) = found.first()?;
        Some(Found::Near(*page, self.text_of(found)))
    }

    fn text_of(&self, words: &[(usize, &Word)]) -> String {
        let mut pieces = Vec::new();
        for of_page in words.chunk_by(|(one, _), (other, _)| one == other) {
            if let (Some((page, first)), Some((_, last))) = (of_page.first(), of_page.last()) {
                pieces.push(&self.pages[*page].text[first.range.start..last.range.end]);
            }
        }
        pieces
            .iter()
            .flat_map(|piece| piece.split_whitespace())
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(LONGEST_TEXT)
            .collect()
    }
}

fn shingles(words: &[Word]) -> impl Iterator<Item = [&str; SHINGLE]> {
    words
        .windows(SHINGLE)
        .map(|window| [window[0].letters.as_str(), window[1].letters.as_str()])
}

fn shingles_of(page: &Page) -> impl Iterator<Item = [&str; SHINGLE]> {
    shingles(&page.words)
}

fn align(sought: &[Word], text: &[(usize, &Word)]) -> Option<Range<usize>> {
    let mut row: Vec<(usize, usize)> = (0..=sought.len()).map(|cost| (cost, 0)).collect();
    let ends_same = |word: &Word| {
        sought
            .last()
            .is_some_and(|last| last.letters == word.letters)
    };
    let mut best: Option<(usize, Range<usize>)> = None;
    for (place, (_, word)) in text.iter().enumerate() {
        let mut diagonal = row[0];
        row[0] = (0, place + 1);
        for (index, wanted) in sought.iter().enumerate() {
            let change = usize::from(wanted.letters != word.letters);
            let cheapest = [
                (diagonal.0 + change, diagonal.1),
                (row[index].0 + 1, row[index].1),
                (row[index + 1].0 + 1, row[index + 1].1),
            ]
            .into_iter()
            .min_by_key(|(cost, _)| *cost)
            .unwrap_or(diagonal);
            diagonal = row[index + 1];
            row[index + 1] = cheapest;
        }
        let (cost, start) = row[sought.len()];
        let better = best.as_ref().is_none_or(|(lowest, range)| {
            cost < *lowest || (cost == *lowest && start == range.start && ends_same(word))
        });
        if better {
            best = Some((cost, start..place + 1));
        }
    }
    best.filter(|(cost, range)| cost * 5 <= sought.len() * 2 && !range.is_empty())
        .map(|(_, range)| range)
}

fn parts(quotation: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut rest = quotation;
    while let Some((start, end)) = omission(rest) {
        parts.push(&rest[..start]);
        rest = &rest[end..];
    }
    parts.push(rest);
    parts.retain(|part| letters(part).chars().count() >= SHORTEST_PART);
    parts
}

fn omission(text: &str) -> Option<(usize, usize)> {
    let dots = ["…", "...", ". . ."]
        .into_iter()
        .filter_map(|dots| Some((text.find(dots)?, dots.len())))
        .min()
        .map(|(start, length)| (start, start + length));
    let brackets = text
        .find('[')
        .and_then(|start| Some((start, start + text[start..].find(']')? + 1)));
    [dots, brackets].into_iter().flatten().min()
}

#[must_use]
pub fn differences(quotation: &str, printed: &str) -> Vec<Piece> {
    let quoted: Vec<&str> = quotation.split_whitespace().collect();
    let printed: Vec<&str> = printed.split_whitespace().collect();
    let same = |one: usize, other: usize| letters(quoted[one]) == letters(printed[other]);
    let mut longest = vec![vec![0_usize; printed.len() + 1]; quoted.len() + 1];
    for one in (0..quoted.len()).rev() {
        for other in (0..printed.len()).rev() {
            longest[one][other] = if same(one, other) {
                longest[one + 1][other + 1] + 1
            } else {
                longest[one + 1][other].max(longest[one][other + 1])
            };
        }
    }
    let mut pieces = Vec::new();
    let (mut one, mut other) = (0, 0);
    while one < quoted.len() || other < printed.len() {
        if one < quoted.len() && other < printed.len() && same(one, other) {
            add_word(&mut pieces, Piece::Same(quoted[one].to_owned()));
            one += 1;
            other += 1;
        } else if one < quoted.len()
            && (other == printed.len() || longest[one + 1][other] >= longest[one][other + 1])
        {
            add_word(&mut pieces, Piece::Quoted(quoted[one].to_owned()));
            one += 1;
        } else {
            add_word(&mut pieces, Piece::Printed(printed[other].to_owned()));
            other += 1;
        }
    }
    pieces
}

fn add_word(pieces: &mut Vec<Piece>, word: Piece) {
    match (pieces.last_mut(), &word) {
        (Some(Piece::Same(text)), Piece::Same(word))
        | (Some(Piece::Quoted(text)), Piece::Quoted(word))
        | (Some(Piece::Printed(text)), Piece::Printed(word)) => {
            text.push(' ');
            text.push_str(word);
        }
        _ => pieces.push(word),
    }
}

#[must_use]
pub fn page_citation(citation: Option<&str>, label: &str) -> String {
    let word: String = citation
        .and_then(|citation| {
            citation
                .split([',', ';'])
                .map(str::trim)
                .find(|segment| cited_in(segment).is_some())
        })
        .map_or_else(String::new, |segment| {
            segment
                .chars()
                .take_while(|character| character.is_alphabetic())
                .collect()
        });
    match word.as_str() {
        "" if citation.is_some_and(|citation| cited(citation).is_some()) => label.to_owned(),
        "" | "p" | "pp" => format!("p. {label}"),
        word if PAGE_WORDS.contains(&word.to_lowercase().as_str()) => {
            let mark = if word.chars().count() > 3 { "" } else { "." };
            format!("{word}{mark} {label}")
        }
        _ => label.to_owned(),
    }
}

fn cited(citation: &str) -> Option<Cited> {
    citation
        .split([',', ';'])
        .find_map(|segment| cited_in(segment.trim()))
}

fn cited_in(segment: &str) -> Option<Cited> {
    let word: String = segment
        .chars()
        .take_while(|character| character.is_alphabetic())
        .collect();
    let rest = segment[word.len()..]
        .trim_start_matches(|character: char| character == '.' || character.is_whitespace());
    let pages = if PAGE_WORDS.contains(&word.to_lowercase().as_str()) && !rest.is_empty() {
        rest
    } else {
        segment
    };
    let pages = pages.trim_end_matches('.');
    let (pages, more) = if pages.starts_with(|first: char| first.is_ascii_digit()) {
        let without = pages.trim_end_matches('f');
        (without.trim_end(), following(pages.len() - without.len()))
    } else {
        (pages, 0)
    };
    let mut ends = pages
        .split(['-', '–', '—'])
        .map(str::trim)
        .filter(|label| is_page_label(label));
    let first = ends.next()?;
    let last = ends
        .next()
        .map_or_else(|| first.to_owned(), |last| full_end(first, last));
    Some(Cited {
        first: first.to_owned(),
        last,
        more,
    })
}

fn following(marks: usize) -> usize {
    match marks {
        0 | 1 => marks,
        _ => 3,
    }
}

fn full_end(first: &str, last: &str) -> String {
    let digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    if digits(first) && digits(last) && last.len() < first.len() {
        format!("{}{last}", &first[..first.len() - last.len()])
    } else {
        last.to_owned()
    }
}

fn is_page_label(label: &str) -> bool {
    !label.is_empty()
        && (label.bytes().all(|byte| byte.is_ascii_digit())
            || label
                .to_ascii_lowercase()
                .bytes()
                .all(|byte| b"ivxlcdm".contains(&byte)))
}

fn letters(text: &str) -> String {
    let mut letters = String::with_capacity(text.len());
    for character in text.chars() {
        push_letter(character, &mut letters);
    }
    letters
}

fn joined_lines(text: &str) -> String {
    let mut joined = String::with_capacity(text.len());
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        let starts_small = lines.peek().is_some_and(|next| {
            next.trim_start()
                .starts_with(|first: char| first.is_lowercase())
        });
        let line = line.trim_end();
        match line.strip_suffix(['-', '\u{ad}']) {
            Some(start) if starts_small => {
                joined.push_str(start);
                if let Some(next) = lines.peek_mut() {
                    *next = next.trim_start();
                }
            }
            _ => {
                joined.push_str(line);
                joined.push('\n');
            }
        }
    }
    joined
}

fn words(text: &str) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::new();
    let mut open = false;
    for (place, character) in text.char_indices() {
        if character.is_alphanumeric() {
            let end = place + character.len_utf8();
            match words.last_mut() {
                Some(word) if open => {
                    push_letter(character, &mut word.letters);
                    word.range.end = end;
                }
                _ => {
                    let mut letters = String::new();
                    push_letter(character, &mut letters);
                    words.push(Word {
                        letters,
                        range: place..end,
                    });
                }
            }
            open = true;
        } else if !is_combining(character) && !matches!(character, '\'' | '’' | '\u{ad}') {
            open = false;
        }
    }
    words
}

fn is_combining(character: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&character)
}

fn push_letter(character: char, letters: &mut String) {
    if !character.is_alphanumeric() {
        return;
    }
    if let Some(expanded) = ligature(character) {
        letters.push_str(expanded);
        return;
    }
    letters.extend(character.to_lowercase().filter_map(plain));
}

fn ligature(character: char) -> Option<&'static str> {
    Some(match character {
        'ﬀ' => "ff",
        'ﬁ' => "fi",
        'ﬂ' => "fl",
        'ﬃ' => "ffi",
        'ﬄ' => "ffl",
        'ﬅ' | 'ﬆ' => "st",
        'ß' | 'ẞ' => "ss",
        'æ' | 'Æ' => "ae",
        'œ' | 'Œ' => "oe",
        _ => return None,
    })
}

fn plain(character: char) -> Option<char> {
    Some(match character {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'ď' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' => 'i',
        'ľ' | 'ĺ' | 'ļ' => 'l',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ŕ' | 'ř' | 'ŗ' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' | 'ș' | 'ſ' => 's',
        'ť' | 'ţ' | 'ț' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'ý' | 'ÿ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        'й' => 'и',
        'ё' => 'е',
        other if is_combining(other) => return None,
        other => other,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edition() -> EditionText {
        let page = |label: &str, text: &str| PageText {
            label: label.to_owned(),
            text: text.to_owned(),
        };
        EditionText::new(vec![
            page("iii", "Preface. The ﬁrst printers were also type founders."),
            page(
                "1",
                "Good books start with good paper. The weight, the grain, and the color of the \
                 paper change how the type looks on the page. Test each pa-\nper with the ink.",
            ),
            page(
                "2",
                "The ink must dry before you fold the sheets. A press that is too warm dries the \
                 ink before it goes",
            ),
            page(
                "3",
                "FIELD NOTES 3\ninto the paper. Clean the type after each day.",
            ),
            page("4", "Café owners print their own menus."),
        ])
    }

    fn compare(quotation: &str, citation: &str) -> (QuotationState, Option<usize>, Option<String>) {
        let citation = (!citation.is_empty()).then_some(citation);
        let found = edition().compare(quotation, citation);
        (found.state, found.page, found.text)
    }

    #[test]
    fn a_quotation_on_its_page_is_correct() {
        assert_eq!(
            compare("Good books start with good paper.", "p. 1"),
            (QuotationState::Correct, Some(1), None)
        );
        assert_eq!(
            compare("Good books start with good paper.", ""),
            (QuotationState::Correct, Some(1), None)
        );
    }

    #[test]
    fn small_differences_in_the_form_of_the_text_do_not_count() {
        for (quotation, citation) in [
            ("good books start\nwith  good paper", "1"),
            ("Test each paper with the ink", "p. 1"),
            ("The first printers", "p. III"),
            ("Cafe owners print", "S. 4"),
            ("Cafe\u{301} owners print", "S. 4"),
        ] {
            assert_eq!(
                compare(quotation, citation).0,
                QuotationState::Correct,
                "{quotation}"
            );
        }
    }

    #[test]
    fn a_quotation_with_omissions_and_additions_is_correct_if_each_part_is_there() {
        assert_eq!(
            compare("[G]ood books … good paper. The weight […] change", "p. 1").0,
            QuotationState::Correct
        );
        assert_eq!(
            compare("Good books ... never start", "p. 1").0,
            QuotationState::NotFound
        );
    }

    #[test]
    fn a_quotation_can_run_over_to_the_next_page() {
        assert_eq!(
            compare("dries the ink before it goes into the paper", "p. 2"),
            (QuotationState::Correct, Some(2), None)
        );
        assert_eq!(
            compare("dries the ink before it goes into the paper", "pp. 2–3").0,
            QuotationState::Correct
        );
        assert_eq!(
            compare("Clean the type after each day", "p. 2").0,
            QuotationState::OtherPage
        );
        assert_eq!(
            compare("Clean the type after each day", "p. 2f.").0,
            QuotationState::Correct
        );
    }

    #[test]
    fn a_quotation_from_a_different_page_tells_the_page() {
        assert_eq!(
            compare("The ink must dry before you fold", "p. 1"),
            (QuotationState::OtherPage, Some(2), None)
        );
        assert_eq!(
            compare("The ink must dry before you fold", "p. 99"),
            (QuotationState::OtherPage, Some(2), None)
        );
    }

    #[test]
    fn a_quotation_with_different_words_gives_the_text_of_the_page() {
        assert_eq!(
            compare("The ink should dry before you fold the sheets", "p. 2"),
            (
                QuotationState::OtherWords,
                Some(2),
                Some("The ink must dry before you fold the sheets".to_owned())
            )
        );
        assert_eq!(
            compare("Good books always start with paper", ""),
            (
                QuotationState::OtherWords,
                Some(1),
                Some("Good books start with good paper".to_owned())
            )
        );
        assert_eq!(
            compare("The ink should dry before you fold the sheets", "p. 4").1,
            Some(2)
        );
        assert_eq!(
            compare("Test each paper with much ink before", "p. 1").2,
            Some("Test each paper with the ink".to_owned())
        );
    }

    #[test]
    fn the_differences_show_the_words_of_the_quotation_and_of_the_page() {
        let (same, quoted, printed) = (
            |text: &str| Piece::Same(text.to_owned()),
            |text: &str| Piece::Quoted(text.to_owned()),
            |text: &str| Piece::Printed(text.to_owned()),
        );

        assert_eq!(
            differences("The ink should dry, soon", "the ink must dry before"),
            [
                same("The ink"),
                quoted("should"),
                printed("must"),
                same("dry,"),
                quoted("soon"),
                printed("before"),
            ]
        );
        assert_eq!(
            differences("one two three", "one three four five"),
            [
                same("one"),
                quoted("two"),
                same("three"),
                printed("four five")
            ]
        );
        assert_eq!(differences("", ""), []);
    }

    #[test]
    fn a_text_that_is_not_in_the_edition_is_not_found() {
        assert_eq!(
            compare("Nobody expects a completely different sentence", "p. 1").0,
            QuotationState::NotFound
        );
        assert_eq!(compare("purple", "p. 1").0, QuotationState::NotFound);
        assert_eq!(compare("", "p. 1").0, QuotationState::NotFound);
    }

    #[test]
    fn an_edition_without_text_has_nothing_to_compare() {
        let scans = EditionText::new(vec![PageText {
            label: "1".to_owned(),
            text: " \n".to_owned(),
        }]);

        assert_eq!(scans.compare("Good", None).state, QuotationState::NoText);
        assert_eq!(
            EditionText::new(Vec::new()).compare("Good", None).state,
            QuotationState::NoText
        );
    }

    #[test]
    fn a_new_page_keeps_the_form_of_the_citation() {
        for (citation, new) in [
            (None, "p. 14"),
            (Some("p. 12"), "p. 14"),
            (Some("pp. 12–13"), "p. 14"),
            (Some("S. 12"), "S. 14"),
            (Some("page 12"), "page 14"),
            (Some("12"), "14"),
            (Some("xii"), "14"),
            (Some("vol. 2, p. 12"), "p. 14"),
        ] {
            assert_eq!(page_citation(citation, "14"), new, "{citation:?}");
        }
    }

    #[test]
    fn a_citation_gives_its_pages() {
        for (citation, first, last, more) in [
            ("12", "12", "12", 0),
            ("p. 12", "12", "12", 0),
            ("p.\u{a0}12", "12", "12", 0),
            ("pp. 12–13", "12", "13", 0),
            ("pp. 112-13", "112", "113", 0),
            ("S. 12f.", "12", "12", 1),
            ("12 ff", "12", "12", 3),
            ("iii", "iii", "iii", 0),
            ("p. xiv", "xiv", "xiv", 0),
            ("vol. 2, p. 14", "14", "14", 0),
            ("p. 14, n. 3", "14", "14", 0),
            ("с. 5", "5", "5", 0),
        ] {
            assert_eq!(
                cited(citation),
                Some(Cited {
                    first: first.to_owned(),
                    last: last.to_owned(),
                    more,
                }),
                "{citation}"
            );
        }
        for citation in ["", "ch. 3", "vol. 2", "passim"] {
            assert_eq!(cited(citation), None, "{citation}");
        }
    }
}
