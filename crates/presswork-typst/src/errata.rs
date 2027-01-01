//! The errata sheet of a printed book: a short list of its mistakes, for a loose sheet in the
//! copies or for a website.

use std::fmt::Write as _;
use std::sync::{Arc, LazyLock};

use typst::syntax::{SyntaxKind, SyntaxNode, parse};
use typst_layout::PagedDocument;

use crate::clock::today;
use crate::export::{ExportError, ExportSettings, Format, export};
use crate::fonts::Fonts;
use crate::paths::quoted;
use crate::render::PageSize;
use crate::stack::with_stack;
use crate::world::World;

/// The size of A5, if the book has no pages.
const SMALL_PAGE: (f32, f32) = (419.53, 595.28);
const SHEET: &str = include_str!("errata.typ");

static FONTS: LazyLock<Arc<Fonts>> = LazyLock::new(|| Arc::new(Fonts::embedded()));

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Erratum {
    pub page: String,
    pub words: String,
    pub correction: String,
}

#[derive(Debug, Clone, Default)]
pub struct ErrataSheet {
    pub title: String,
    pub book: String,
    /// The titles of the columns: the page, the words in the book, and the correction.
    pub columns: [String; 3],
    pub rows: Vec<Erratum>,
    /// The language of the sheet, for example `en`.
    pub language: String,
    /// The size of the book, so that the sheet can go into it.
    pub size: Option<PageSize>,
}

impl ErrataSheet {
    /// # Errors
    ///
    /// Returns the faults of the PDF export.
    pub fn pdf(&self) -> Result<Vec<u8>, ExportError> {
        let document = self.typeset().ok_or(ExportError::NoPages)?;
        let settings = ExportSettings {
            format: Format::Pdf,
            standards: Vec::new(),
            print_profile: None,
            pixel_per_pt: 1.0,
            date: today(),
            pages: None,
        };
        let files = export(&document, &settings)?;
        files.into_iter().next().ok_or(ExportError::NoPages)
    }

    fn typeset(&self) -> Option<PagedDocument> {
        let mut world = World::new(Arc::clone(&FONTS), today());
        world.set_main_text(&self.source());
        let compiled = with_stack(|| typst::compile::<PagedDocument>(&world));
        compiled.output.ok()
    }

    fn source(&self) -> String {
        let (width, height) = self
            .size
            .map_or(SMALL_PAGE, |size| (size.width, size.height));
        let mut source = String::new();
        for (name, words) in [
            ("title", &self.title),
            ("book", &self.book),
            ("language", &self.language),
        ] {
            let _ = writeln!(source, "#let {name} = {}", quoted(words));
        }
        let _ = writeln!(source, "#let size = ({width}pt, {height}pt)");
        let [page, words, correction] = &self.columns;
        let _ = writeln!(source, "#let columns = {}", row(page, words, correction));
        source.push_str("#let rows = (\n");
        for erratum in &self.rows {
            let words = plain_words(&erratum.words);
            let _ = writeln!(
                source,
                "  {},",
                row(&erratum.page, &words, &erratum.correction)
            );
        }
        source.push_str(")\n");
        source.push_str(SHEET);
        source
    }
}

fn row(page: &str, words: &str, correction: &str) -> String {
    format!(
        "({}, {}, {})",
        quoted(page),
        quoted(words),
        quoted(correction)
    )
}

/// The words of a source as a reader sees them, without the marks of the markup.
#[must_use]
pub fn plain_words(markup: &str) -> String {
    let mut words = String::new();
    collect(&parse(markup), &mut words);
    let words: Vec<&str> = words.split_whitespace().collect();
    words.join(" ")
}

fn collect(node: &SyntaxNode, words: &mut String) {
    match node.kind() {
        SyntaxKind::Text | SyntaxKind::SmartQuote => words.push_str(node.leaf_text()),
        SyntaxKind::Str => words.push_str(node.leaf_text().trim_matches('"')),
        SyntaxKind::Shorthand => words.push_str(match node.leaf_text().as_str() {
            "---" => "—",
            "--" => "–",
            "..." => "…",
            "~" => "\u{a0}",
            other => other,
        }),
        SyntaxKind::Escape => words.push_str(node.leaf_text().trim_start_matches('\\')),
        SyntaxKind::Space | SyntaxKind::Parbreak | SyntaxKind::Linebreak => words.push(' '),
        SyntaxKind::Label | SyntaxKind::Ref | SyntaxKind::LineComment => {}
        _ => node.children().for_each(|child| collect(child, words)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(count: usize) -> ErrataSheet {
        ErrataSheet {
            title: "Errata".to_owned(),
            book: "Candle Making".to_owned(),
            columns: ["Page", "In the book", "Correction"].map(str::to_owned),
            rows: (0..count)
                .map(|number| Erratum {
                    page: number.to_string(),
                    words: "the the *wick*".to_owned(),
                    correction: "Delete one \"the\" \\ #here".to_owned(),
                })
                .collect(),
            language: "en".to_owned(),
            size: None,
        }
    }

    #[test]
    fn a_short_sheet_is_one_page_with_the_size_of_the_book() {
        let mut sheet = sheet(3);
        let small = sheet.typeset().unwrap();
        assert_eq!(small.pages().len(), 1);
        assert_eq!(small.pages()[0].frame.width().to_pt().round(), 420.0);

        sheet.size = Some(PageSize {
            width: 300.0,
            height: 500.0,
            ..PageSize::default()
        });

        let page = sheet.typeset().unwrap().pages()[0].frame.size();
        assert_eq!((page.x.to_pt(), page.y.to_pt()), (300.0, 500.0));
    }

    #[test]
    fn a_long_sheet_has_more_pages() {
        assert!(sheet(80).typeset().unwrap().pages().len() > 1);
    }

    #[test]
    fn the_sheet_is_a_pdf_file() {
        assert!(sheet(2).pdf().unwrap().starts_with(b"%PDF-"));
    }

    #[test]
    fn an_entry_without_words_or_page_has_no_fault() {
        let mut sheet = sheet(1);
        sheet.rows = vec![Erratum {
            correction: "A larger picture.".to_owned(),
            ..Erratum::default()
        }];

        assert!(sheet.typeset().is_some());
    }

    #[test]
    fn a_reader_sees_the_words_without_the_marks_of_the_markup() {
        for (markup, words) in [
            ("the the wick", "the the wick"),
            ("a *bold* and _soft_\nword", "a bold and soft word"),
            ("5\\$ for 1--2 \"candles\"", "5$ for 1–2 \"candles\""),
            ("see @wax <here> now", "see now"),
            ("#emph[tallow] candle", "tallow candle"),
        ] {
            assert_eq!(plain_words(markup), words, "{markup}");
        }
    }
}
