use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::sync::Arc;

use typst::model::Numbering;
use typst_layout::{Page, PagedDocument};

/// The number of each page as a person sees it. A page without a printed number
/// has its place in the file in brackets, for example `[3]`, but only if other
/// pages have a printed number.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageNames(Arc<[String]>);

impl PageNames {
    #[must_use]
    pub fn of(document: &PagedDocument) -> Self {
        let printed: Vec<_> = document.pages().iter().map(printed_number).collect();
        Self::from_numbers(&printed)
    }

    fn from_numbers(printed: &[Option<String>]) -> Self {
        if printed.iter().all(Option::is_none) {
            return Self::default();
        }
        let mut counts: HashMap<&str, usize> = HashMap::new();
        for number in printed.iter().flatten() {
            *counts.entry(number).or_default() += 1;
        }
        let names = printed.iter().enumerate().map(|(index, number)| {
            let place = index + 1;
            match number {
                Some(number) if counts[number.as_str()] == 1 => number.clone(),
                Some(number) => format!("{number} [{place}]"),
                None => format!("[{place}]"),
            }
        });
        Self(names.collect())
    }

    /// The name of a page. The first page has the index 0.
    #[must_use]
    pub fn name(&self, page: usize) -> String {
        self.0
            .get(page)
            .cloned()
            .unwrap_or_else(|| (page + 1).to_string())
    }

    /// The names of sorted pages, for example `12, 14–16`.
    #[must_use]
    pub fn list(&self, pages: &[usize]) -> String {
        let mut parts: Vec<(usize, usize)> = Vec::new();
        for page in pages {
            match parts.last_mut() {
                Some((_, last)) if *last + 1 == *page => *last = *page,
                _ => parts.push((*page, *page)),
            }
        }
        let mut text = String::new();
        for (first, last) in parts {
            if !text.is_empty() {
                text.push_str(", ");
            }
            text.push_str(&self.name(first));
            let link = match last - first {
                0 => continue,
                1 => ", ",
                _ => "–",
            };
            let _ = write!(text, "{link}{}", self.name(last));
        }
        text
    }

    /// The pages in a text such as `[1]–[4], 1-48, 52`, or nothing if a name is not
    /// in the document, which has `count` pages.
    #[must_use]
    pub fn parse(&self, text: &str, count: usize) -> Option<Vec<usize>> {
        let mut pages = BTreeSet::new();
        for part in text
            .split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
        {
            let (first, last) = self.range(part, count)?;
            pages.extend(first..=last);
        }
        (!pages.is_empty()).then(|| pages.into_iter().collect())
    }

    fn range(&self, part: &str, count: usize) -> Option<(usize, usize)> {
        // A name can have a hyphen itself, for example `A-1`.
        if let Some(page) = self.find(part, count) {
            return Some((page, page));
        }
        part.match_indices(['-', '–']).find_map(|(at, dash)| {
            let first = self.find(&part[..at], count)?;
            let last = self.find(&part[at + dash.len()..], count)?;
            (first <= last).then_some((first, last))
        })
    }

    fn find(&self, name: &str, count: usize) -> Option<usize> {
        let name = name.trim();
        let place = |name: &str| {
            let place: usize = name.parse().ok()?;
            place.checked_sub(1).filter(|page| *page < count)
        };
        if self.0.is_empty() {
            return place(name);
        }
        let exact = |name: &str| {
            let page = self.0.iter().position(|known| known == name)?;
            (page < count).then_some(page)
        };
        exact(name).or_else(|| exact(&format!("[{name}]")))
    }
}

fn printed_number(page: &Page) -> Option<String> {
    match page.numbering.as_ref()? {
        Numbering::Pattern(pattern) => {
            let number = pattern.apply(None, &[page.number]).ok()?;
            let number = number.trim_matches(|character: char| !character.is_alphanumeric());
            (!number.is_empty()).then(|| number.to_owned())
        }
        Numbering::Func(_) => Some(page.number.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    use super::*;
    use crate::{Fonts, World, analyze};

    fn names(numbers: &[&str]) -> PageNames {
        let numbers: Vec<Option<String>> = numbers
            .iter()
            .map(|number| (!number.is_empty()).then(|| (*number).to_owned()))
            .collect();
        PageNames::from_numbers(&numbers)
    }

    fn all(names: &PageNames, count: usize) -> Vec<String> {
        (0..count).map(|page| names.name(page)).collect()
    }

    #[test]
    fn a_page_has_the_number_that_it_prints() {
        let text = "Title\n#pagebreak()\n#set page(numbering: \"i\")\nPreface\n\
                    #pagebreak()\n#set page(numbering: \"— 1 —\")\n#counter(page).update(1)\nOne\n\
                    #pagebreak()\nTwo";
        let world = World::open(
            Arc::new(Fonts::embedded()),
            None,
            PathBuf::new(),
            Path::new("main.typ"),
        );

        let analysis = analyze(&Mutex::new(world), text).analysis.unwrap();

        assert_eq!(all(analysis.page_names(), 4), ["[1]", "ii", "1", "2"]);
    }

    #[test]
    fn a_document_without_printed_numbers_counts_its_pages() {
        assert_eq!(all(&names(&["", "", ""]), 3), ["1", "2", "3"]);
        assert_eq!(all(&PageNames::default(), 2), ["1", "2"]);
    }

    #[test]
    fn two_pages_with_one_number_have_their_place_in_the_file() {
        assert_eq!(all(&names(&["1", "2", "1"]), 3), ["1 [1]", "2", "1 [3]"]);
    }

    #[test]
    fn a_list_joins_the_pages_that_follow_each_other() {
        let plain = PageNames::default();
        assert_eq!(plain.list(&[0, 1, 4, 6, 7, 8]), "1, 2, 5, 7–9");
        assert_eq!(plain.list(&[]), "");

        let book = names(&["", "", "", "1", "2", "3"]);
        assert_eq!(book.list(&[0, 1, 2, 4]), "[1]–[3], 2");
    }

    #[test]
    fn a_list_of_names_gives_the_pages_again() {
        let book = names(&["", "", "i", "ii", "1", "2", "A-1", "A-2"]);

        for (text, pages) in [
            ("1-2", vec![4, 5]),
            ("[1]–ii, 2", vec![0, 1, 2, 3, 5]),
            ("A-1", vec![6]),
            ("2 - A-2", vec![5, 6, 7]),
            (" 1 ,", vec![4]),
        ] {
            assert_eq!(book.parse(text, 8), Some(pages.clone()), "{text}");
            assert_eq!(book.parse(&book.list(&pages), 8), Some(pages), "{text}");
        }
        for wrong in ["", "3", "2-1", "1-9", "iii", "one", "0"] {
            assert_eq!(book.parse(wrong, 8), None, "{wrong}");
        }
    }

    #[test]
    fn a_page_without_a_printed_number_is_found_without_the_brackets() {
        assert_eq!(names(&["", "", "", "1"]).parse("3", 4), Some(vec![2]));
        assert_eq!(PageNames::default().parse("2-3", 2), None);
    }
}
