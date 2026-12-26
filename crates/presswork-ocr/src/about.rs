use std::sync::Arc;

use hayro_interpret::hayro_syntax::Pdf;

use crate::labels::text_string;

const PROGRAM_NAMES: [&str; 3] = ["Microsoft Word - ", "Microsoft PowerPoint - ", "Untitled"];
const FILE_ENDINGS: [&str; 11] = [
    ".doc", ".docx", ".dvi", ".indd", ".odt", ".pdf", ".ppt", ".pptx", ".qxd", ".rtf", ".tex",
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct About {
    pub title: Option<String>,
    pub creators: Vec<String>,
}

#[must_use]
pub fn about(pdf: Arc<Vec<u8>>) -> About {
    let Ok(pdf) = Pdf::new(pdf) else {
        return About::default();
    };
    let metadata = pdf.metadata();
    let words = |bytes: &Option<Vec<u8>>| bytes.as_deref().map_or_else(Default::default, line);
    About {
        title: Some(words(&metadata.title)).filter(|title| is_title(title)),
        creators: creators(&words(&metadata.author)),
    }
}

fn line(bytes: &[u8]) -> String {
    text_string(bytes)
        .replace('\0', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_title(title: &str) -> bool {
    let small = title.to_lowercase();
    !title.is_empty()
        && !PROGRAM_NAMES
            .iter()
            .any(|name| small.starts_with(&name.to_lowercase()))
        && !FILE_ENDINGS.iter().any(|ending| small.ends_with(ending))
}

fn creators(authors: &str) -> Vec<String> {
    if authors.contains(';') {
        return authors.split(';').filter_map(creator).collect();
    }
    let authors = authors.replace(" and ", ", ").replace(" & ", ", ");
    let parts: Vec<&str> = authors.split(',').map(str::trim).collect();
    if parts.len() == 2 && parts.iter().any(|part| !part.contains(' ')) {
        return creator(&authors).into_iter().collect();
    }
    parts.into_iter().filter_map(creator).collect()
}

fn creator(name: &str) -> Option<String> {
    let name = name.trim();
    let words: Vec<&str> = name.split(' ').collect();
    match words.as_slice() {
        [given @ .., family] if (1..=2).contains(&given.len()) && !name.contains(',') => {
            Some(format!("{family}, {}", given.join(" ")))
        }
        [login] if !login.contains(char::is_uppercase) => None,
        _ => Some(name.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{lines, pdf, pdf_about};

    fn written(title: &str, author: &str) -> About {
        about(Arc::new(pdf_about(title.as_bytes(), author.as_bytes())))
    }

    #[test]
    fn a_file_tells_its_title_and_its_author() {
        assert_eq!(
            written("What Is  Art?", "Leo Tolstoy"),
            About {
                title: Some("What Is Art?".to_owned()),
                creators: vec!["Tolstoy, Leo".to_owned()],
            }
        );
    }

    #[test]
    fn a_title_can_have_all_letters() {
        let mut title = vec![0xFE, 0xFF];
        for unit in "Война и мир".encode_utf16() {
            title.extend(unit.to_be_bytes());
        }

        assert_eq!(
            about(Arc::new(pdf_about(&title, b""))).title.as_deref(),
            Some("Война и мир")
        );
    }

    #[test]
    fn the_name_of_a_program_or_a_file_is_not_a_title() {
        for title in [
            "",
            "  ",
            "untitled",
            "Untitled-3",
            "Microsoft Word - Chapter 2",
            "book final.INDD",
        ] {
            assert_eq!(written(title, "").title, None, "{title}");
        }
    }

    #[test]
    fn a_file_without_data_and_a_file_that_is_not_a_pdf_tell_nothing() {
        assert_eq!(about(Arc::new(pdf(&[lines(&["Text."])]))), About::default());
        assert_eq!(about(Arc::new(vec![0; 10])), About::default());
    }

    #[test]
    fn the_authors_become_a_list_with_the_family_name_first() {
        for (authors, list) in [
            ("Tolstoy, Leo", vec!["Tolstoy, Leo"]),
            (
                "Leo Tolstoy, Louise Maude",
                vec!["Tolstoy, Leo", "Maude, Louise"],
            ),
            (
                "Leo Tolstoy and Louise Maude",
                vec!["Tolstoy, Leo", "Maude, Louise"],
            ),
            (
                "Tolstoy, Leo; Louise Maude;",
                vec!["Tolstoy, Leo", "Maude, Louise"],
            ),
            ("Ursula K. Le Guin", vec!["Ursula K. Le Guin"]),
            ("Plato", vec!["Plato"]),
            ("jsmith", vec![]),
            ("", vec![]),
        ] {
            assert_eq!(creators(authors), list, "{authors}");
        }
    }
}
