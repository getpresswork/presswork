use std::ops::Range;
use std::path::Path;

use iced::advanced::text::Span;
use presswork_data::Format;
use presswork_ui::color::Colors;
use typst_syntax::{LinkedNode, SyntaxNode, parse, parse_code, parse_math};

use crate::highlight::{Language, Style, parts_of, parts_of_typst};
use crate::layout::{color, font_of};

/// The parts of a text for reading, with the colors that they have in the editor.
/// `language` is the name after the backticks of a block in Markdown.
#[must_use]
pub fn example_spans<'a, Link>(
    text: &'a str,
    language: &str,
    colors: &Colors,
) -> Vec<Span<'a, Link>> {
    let parts = parts(text, language);
    let parts = parts.into_iter().map(|(range, style)| {
        Span::new(&text[range])
            .color(color(colors, style.role))
            .font(font_of(style))
    });
    parts.collect()
}

fn parts(text: &str, language: &str) -> Vec<(Range<usize>, Style)> {
    let typst = |root: SyntaxNode| parts_of_typst(&LinkedNode::new(&root), 0..text.len());
    match language {
        "typ" | "typst" => typst(parse(text)),
        "typc" => typst(parse_code(text)),
        "typm" => typst(parse_math(text)),
        "py" | "python" => parts_of(Language::Python, text),
        _ => match Format::of(Path::new(&format!("example.{language}"))) {
            Some(format) => parts_of(Language::Data(format), text),
            None => vec![(0..text.len(), Style::default())],
        },
    }
}

#[cfg(test)]
mod tests {
    use presswork_ui::color::{DARK, LIGHT};

    use super::*;

    fn color_of(text: &str, language: &str, word: &str) -> Option<iced::Color> {
        let spans: Vec<Span<'_, ()>> = example_spans(text, language, &LIGHT);
        let whole: String = spans.iter().map(|span| span.text.as_ref()).collect();
        assert_eq!(whole, text);
        spans
            .iter()
            .find(|span| span.text.contains(word))
            .and_then(|span| span.color)
    }

    #[test]
    fn an_example_in_typst_has_the_colors_of_the_editor() {
        let text = "#set footnote(numbering: \"*\")\n\nFootnotes:\n#footnote[Star]";

        assert_eq!(color_of(text, "typ", "set"), Some(LIGHT.editor.keyword));
        assert_eq!(
            color_of(text, "typ", "footnote"),
            Some(LIGHT.editor.function)
        );
        assert_eq!(color_of(text, "typ", "\"*\""), Some(LIGHT.editor.string));
        assert_eq!(color_of(text, "typ", "Footnotes"), Some(LIGHT.ink));
    }

    #[test]
    fn code_and_formulas_need_no_number_sign() {
        assert_eq!(
            color_of("let a = 1", "typc", "let"),
            Some(LIGHT.editor.keyword)
        );
        assert_eq!(
            color_of("a \"b\"", "typm", "\"b\""),
            Some(LIGHT.editor.string)
        );
    }

    #[test]
    fn python_and_data_have_their_own_colors() {
        assert_eq!(
            color_of("def f(): pass", "python", "def"),
            Some(LIGHT.editor.keyword)
        );
        assert_eq!(
            color_of("a = \"b\"", "toml", "\"b\""),
            Some(LIGHT.editor.string)
        );
        assert_eq!(color_of("a: 1", "yaml", "1"), Some(LIGHT.editor.number));
    }

    #[test]
    fn a_text_in_another_language_has_the_color_of_ink() {
        for language in ["", "sh", "a/b"] {
            assert_eq!(color_of("let a = 1", language, "let"), Some(LIGHT.ink));
        }
    }

    #[test]
    fn the_colors_follow_the_theme() {
        let spans: Vec<Span<'_, ()>> = example_spans("#set text(red)", "typ", &DARK);

        assert!(
            spans
                .iter()
                .any(|span| span.color == Some(DARK.editor.keyword))
        );
    }
}
