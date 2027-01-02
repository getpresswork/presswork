//! International Standard Book Numbers: the check digit, and the numbers of a publisher.

use std::collections::BTreeMap;

const DIGITS: usize = 13;
/// The numbers after a prefix with 8 digits are 10,000.
/// An ISBN has the parts 978, region, publisher, title, and check digit.
const TITLE_PART: usize = 4;
const SHORTEST_PREFIX: usize = 8;
const LONGEST_PREFIX: usize = 11;

/// The largest number of ISBNs in one text.
pub const MAX_NUMBERS: usize = 10_000;

/// One ISBN with 13 digits. The order is the order of the digits.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Isbn {
    digits: String,
    text: String,
}

impl Isbn {
    /// Accepts digits, hyphens, and spaces. The check digit must be correct.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let digits = digits_of(text)?;
        let is_valid = digits.len() == DIGITS
            && has_book_prefix(&digits)
            && digits.ends_with(check_digit(&digits[..DIGITS - 1]));
        is_valid.then(|| Self {
            digits,
            text: text.to_owned(),
        })
    }

    /// The 13 digits without hyphens.
    #[must_use]
    pub fn digits(&self) -> &str {
        &self.digits
    }

    /// The number with the hyphens of its source.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

#[must_use]
pub fn is_isbn(text: &str) -> bool {
    Isbn::parse(text).is_some()
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NumbersError {
    #[error("the text contains no ISBN")]
    Nothing,
    #[error("{0} is not an ISBN")]
    Wrong(String),
    #[error("the text contains more than {MAX_NUMBERS} ISBNs")]
    TooMany,
}

/// Finds the ISBNs in a list that a person pasted, for example from the file of an ISBN agency.
///
/// A prefix with 8 to 11 digits stands for all its numbers, because an agency assigns a prefix to
/// a publisher. Words and other columns of the list have no effect.
///
/// # Errors
///
/// If the text contains no ISBN, too many of them, or a number with a wrong check digit.
pub fn read_numbers(text: &str) -> Result<Vec<Isbn>, NumbersError> {
    let mut found = BTreeMap::new();
    for line in text.lines().map(str::trim) {
        let mut add = |numbers: Vec<Isbn>| {
            for isbn in numbers {
                found.entry(isbn.digits.clone()).or_insert(isbn);
            }
        };
        if let Some(numbers) = numbers_of(line) {
            add(numbers);
        } else {
            for part in line.split([' ', '\t', ',', ';', '"']) {
                match numbers_of(part) {
                    Some(numbers) => add(numbers),
                    None if has_book_prefix(part) => {
                        return Err(NumbersError::Wrong(part.to_owned()));
                    }
                    None => {}
                }
            }
        }
        if found.len() > MAX_NUMBERS {
            return Err(NumbersError::TooMany);
        }
    }
    if found.is_empty() {
        return Err(NumbersError::Nothing);
    }
    Ok(found.into_values().collect())
}

fn numbers_of(text: &str) -> Option<Vec<Isbn>> {
    Isbn::parse(text)
        .map(|isbn| vec![isbn])
        .or_else(|| numbers_after(text))
}

fn numbers_after(prefix: &str) -> Option<Vec<Isbn>> {
    let prefix = prefix.trim_matches(['-', ' ']);
    let digits = digits_of(prefix)?;
    let is_prefix =
        (SHORTEST_PREFIX..=LONGEST_PREFIX).contains(&digits.len()) && has_book_prefix(&digits);
    if !is_prefix {
        return None;
    }
    let hyphen = ['-', ' ']
        .into_iter()
        .find(|hyphen| prefix.contains(*hyphen))
        .map_or_else(String::new, String::from);
    let is_in_title = !hyphen.is_empty() && prefix.split(hyphen.as_str()).count() >= TITLE_PART;
    let before_title = if is_in_title { "" } else { hyphen.as_str() };
    let width = DIGITS - 1 - digits.len();
    let count = 10_usize.pow(u32::try_from(width).ok()?);
    let numbers = (0..count).map(|number| {
        let title = format!("{number:0width$}");
        let start = format!("{digits}{title}");
        let check = check_digit(&start);
        Isbn {
            digits: format!("{start}{check}"),
            text: format!("{prefix}{before_title}{title}{hyphen}{check}"),
        }
    });
    Some(numbers.collect())
}

fn has_book_prefix(text: &str) -> bool {
    text.starts_with("978") || text.starts_with("979")
}

fn digits_of(text: &str) -> Option<String> {
    let is_written = text
        .chars()
        .all(|character| character.is_ascii_digit() || matches!(character, '-' | ' '));
    is_written.then(|| text.chars().filter(char::is_ascii_digit).collect())
}

fn check_digit(digits: &str) -> char {
    let sum: u32 = digits
        .chars()
        .filter_map(|digit| digit.to_digit(10))
        .zip([1, 3].into_iter().cycle())
        .map(|(digit, weight)| digit * weight)
        .sum();
    char::from_digit((10 - sum % 10) % 10, 10).unwrap_or('0')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(numbers: &[Isbn]) -> Vec<&str> {
        numbers.iter().map(Isbn::text).collect()
    }

    #[test]
    fn an_isbn_has_a_correct_check_digit() {
        assert!(is_isbn("978-3-16-148410-0"));
        assert!(is_isbn(" 9791034304257 "));
        assert!(!is_isbn("978-3-16-148410-1"));
        assert!(!is_isbn("5901234123457"));
        assert!(!is_isbn("0-306-40615-2"));
        assert!(!is_isbn("ISBN 978-3-16-148410-0"));
        assert!(!is_isbn(""));
    }

    #[test]
    fn an_isbn_keeps_its_hyphens() {
        let isbn = Isbn::parse(" 978-3-16-148410-0 ").unwrap();

        assert_eq!(isbn.digits(), "9783161484100");
        assert_eq!(isbn.text(), "978-3-16-148410-0");
    }

    #[test]
    fn a_list_of_an_agency_gives_its_numbers_in_order() {
        let list = "ISBN;Status;Date\n978-3-16-148411-7;free;2026-12-30\n\n\"978-3-16-148410-0\",used\n9783161484100\n978 0 306 40615 7\n";

        let numbers = read_numbers(list).unwrap();

        assert_eq!(
            texts(&numbers),
            [
                "978 0 306 40615 7",
                "978-3-16-148410-0",
                "978-3-16-148411-7"
            ]
        );
    }

    #[test]
    fn a_prefix_that_ends_with_the_publisher_gets_a_hyphen_before_the_title() {
        let numbers = read_numbers("979-10-343").unwrap();

        assert_eq!(numbers[425].text(), "979-10-343-0425-7");
    }

    #[test]
    fn a_prefix_gives_all_its_numbers() {
        let numbers = read_numbers("978-3-16-14841-").unwrap();

        assert_eq!(numbers.len(), 10);
        assert_eq!(numbers[0].text(), "978-3-16-148410-0");
        assert_eq!(numbers[1].digits(), "9783161484117");
        assert!(numbers.iter().all(|isbn| is_isbn(isbn.text())));
        assert_eq!(read_numbers("97831614").unwrap().len(), 10_000);
        assert_eq!(
            read_numbers("9783161484").unwrap()[7].text(),
            "9783161484070"
        );
    }

    #[test]
    fn a_text_without_correct_numbers_gives_the_reason() {
        let wrong = |text: &str| read_numbers(text).unwrap_err();

        assert_eq!(wrong(""), NumbersError::Nothing);
        assert_eq!(wrong("0-306-40615-2"), NumbersError::Nothing);
        assert_eq!(
            wrong("978-3-16-148410-0\n978-3-16-148410-1"),
            NumbersError::Wrong("978-3-16-148410-1".to_owned())
        );
        assert_eq!(wrong("978-3-1"), NumbersError::Wrong("978-3-1".to_owned()));
        assert_eq!(wrong("97831614\n97831615"), NumbersError::TooMany);
    }
}
