//! Adds an example of a test to a Python file, with words from the book.

use std::ops::Range;

use presswork_python::Example;
use presswork_python_text::import_of;
use presswork_typst::{Analysis, LabelKind};

/// A longer heading can go across two lines of the page.
const MOST_LETTERS: usize = 40;

/// Words of the book for the examples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BookWords {
    /// A heading and its page number.
    heading: (String, String),
    /// A label and its page number.
    label: (String, String),
}

impl Default for BookWords {
    fn default() -> Self {
        let words = |words: &str| (words.to_owned(), "1".to_owned());
        Self {
            heading: words("Words of the heading"),
            label: words("label"),
        }
    }
}

impl BookWords {
    pub(crate) fn of(analysis: &Analysis) -> Self {
        let mut words = Self::default();
        let headings = analysis.outline();
        let is_clear = |title: &str| {
            let same = headings.iter().filter(|other| other.title.contains(title));
            !title.is_empty() && title.chars().count() <= MOST_LETTERS && same.count() == 1
        };
        let heading = headings
            .iter()
            .filter(|heading| is_clear(&heading.title))
            .min_by_key(|heading| heading.level);
        if let Some(heading) = heading {
            let page = heading.page.clone().unwrap_or_default();
            words.heading = (heading.title.clone(), page);
        }
        let labels = analysis.labels();
        let label = labels.iter().min_by_key(|label| match label.kind {
            LabelKind::Figure => 0,
            LabelKind::Table => 1,
            LabelKind::Listing | LabelKind::Equation | LabelKind::Other => 2,
            LabelKind::Heading => 3,
        });
        if let Some(label) = label {
            words.label = (label.name.clone(), label.page.clone().unwrap_or_default());
        }
        words
    }
}

/// A Python file with a new test.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Added {
    pub(crate) text: String,
    /// The first value that the author changes.
    pub(crate) value: Range<usize>,
}

pub(crate) fn add(file: &str, example: &Example, words: &BookWords) -> Added {
    let mut text = file.to_owned();
    for (module, name) in &example.imports {
        if let Some(import) = import_of(&text, module, name) {
            text.insert_str(import.place, &import.text);
        }
    }
    text.truncate(text.trim_end().len());
    if !text.is_empty() {
        text.push_str("\n\n\n");
    }
    let start = text.len();
    let name = free_name(file, example.name);
    let function = example
        .text
        .replacen(example.name, &name, 1)
        // The longer word comes first.
        .replace("LABEL PAGE", &in_quotes(&words.label.1, '"'))
        .replace("LABEL", &in_quotes(&words.label.0, '"'))
        .replace("HEADING", &in_quotes(&words.heading.0, '"'))
        .replace("PAGE", &in_quotes(&words.heading.1, '"'));
    text.push_str(&function);
    text.push('\n');
    let body = function.find('\n').unwrap_or_default();
    let value = first_value(&function[body..]).map_or(4..4 + name.len(), |value| {
        body + value.start..body + value.end
    });
    Added {
        text,
        value: start + value.start..start + value.end,
    }
}

/// The name of the test, with a number if the file has a test with this name.
fn free_name(file: &str, name: &str) -> String {
    let mut free = name.to_owned();
    let mut number = 1;
    while file.contains(&format!("def {free}(")) {
        number += 1;
        free = format!("{name}_{number}");
    }
    free
}

/// The words as they are in a text of Python with this quotation mark.
pub(crate) fn in_quotes(words: &str, quote: char) -> String {
    words
        .replace('\\', "\\\\")
        .replace(quote, &format!("\\{quote}"))
}

/// The first words, if a line of the page possibly cannot hold all of them.
pub(crate) fn short_words(words: &str) -> &str {
    let Some((end, _)) = words.char_indices().nth(MOST_LETTERS) else {
        return words;
    };
    let end = words[..=end].rfind(' ').unwrap_or(end);
    words[..end].trim_end()
}

/// The first text in quotation marks, or the first number.
fn first_value(body: &str) -> Option<Range<usize>> {
    if let Some(start) = body.find('"') {
        let length = body[start + 1..].find('"')?;
        return Some(start + 1..start + 1 + length);
    }
    let start = body.find(|sign: char| sign.is_ascii_digit())?;
    let rest = &body[start..];
    let length = rest.find(|sign: char| !sign.is_ascii_digit());
    Some(start..start + length.unwrap_or(rest.len()))
}

#[cfg(test)]
mod tests {
    use presswork_python::examples;

    use super::*;
    use crate::i18n::Localizer;

    fn example(name: &str) -> Example {
        let folder = tempfile::tempdir().unwrap();
        let mut found = examples(folder.path()).into_iter();
        found.find(|example| example.name == name).unwrap()
    }

    fn words() -> BookWords {
        BookWords {
            heading: ("The \"Flame\"".to_owned(), "7".to_owned()),
            label: ("plate".to_owned(), "12".to_owned()),
        }
    }

    #[test]
    fn an_example_goes_to_the_end_with_words_of_the_book() {
        let file = "from presswork import Recorded\n\n\ndef test_a() -> None:\n    pass\n\n";

        let added = add(file, &example("test_the_heading_is_on_its_page"), &words());

        assert_eq!(
            added.text,
            "from presswork import Recorded, Layout\n\n\ndef test_a() -> None:\n    pass\n\n\n\
             def test_the_heading_is_on_its_page(book: Layout) -> None:\n    \
             heading = book.line(\"The \\\"Flame\\\"\", part=\"heading\")\n    \
             assert heading.page.label == \"7\"\n"
        );
    }

    #[test]
    fn the_first_value_is_ready_for_a_change() {
        let value = |name: &str| {
            let added = add("", &example(name), &words());
            added.text[added.value].to_owned()
        };

        assert_eq!(value("test_the_figure_is_on_its_page"), "plate");
        assert_eq!(value("test_the_pages_fill_complete_sheets"), "16");
        assert_eq!(value("test_no_line_goes_into_the_margin"), "1");
    }

    #[test]
    fn the_same_example_can_be_in_a_file_two_times() {
        let example = example("test_the_figure_is_on_its_page");
        let first = add("", &example, &words()).text;

        let second = add(&first, &example, &words()).text;

        assert!(second.starts_with(first.trim_end()));
        assert!(second.contains("def test_the_figure_is_on_its_page_2(book: Layout)"));
    }

    #[test]
    fn an_empty_file_starts_with_the_imports() {
        let added = add(
            "",
            &example("test_the_pages_fill_complete_sheets"),
            &words(),
        );

        assert!(
            added
                .text
                .starts_with("from presswork import Layout\n\n\ndef test_the_pages")
        );
    }

    #[test]
    fn each_example_has_its_words_in_the_list() {
        let folder = tempfile::tempdir().unwrap();
        let localizer = Localizer::english();
        let mut found = examples(folder.path());
        std::fs::write(folder.path().join("typst.toml"), "").unwrap();
        found.extend(examples(folder.path()));

        for example in found {
            let id = crate::test_panel::example_id(&example);
            assert_ne!(localizer.text(&id), id);
        }
    }
}
