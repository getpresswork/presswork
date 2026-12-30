use std::ops::Range;

use presswork_data::{Format, TokenKind};
use presswork_python_text::{Python, TokenKind as PythonKind};
use typst_syntax::{LinkedNode, Source, Tag};

use crate::editor::Editor;
use crate::fold::{self, Region};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Comment,
    Keyword,
    Function,
    String,
    Number,
    Heading,
    Operator,
    Reference,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Style {
    pub role: Option<Role>,
    pub bold: bool,
    pub italic: bool,
}

impl Style {
    fn apply(&mut self, tag: Tag) {
        let role = match tag {
            Tag::Strong | Tag::ListTerm => {
                self.bold = true;
                None
            }
            Tag::Heading => {
                self.bold = true;
                Some(Role::Heading)
            }
            Tag::Emph => {
                self.italic = true;
                None
            }
            Tag::Comment => {
                self.italic = true;
                Some(Role::Comment)
            }
            Tag::Keyword | Tag::ListMarker => Some(Role::Keyword),
            Tag::Function => Some(Role::Function),
            Tag::String | Tag::Raw => Some(Role::String),
            Tag::Number | Tag::MathDelimiter => Some(Role::Number),
            Tag::Punctuation | Tag::Operator | Tag::MathOperator | Tag::MathGroupingParens => {
                Some(Role::Operator)
            }
            Tag::Escape | Tag::Link | Tag::Label | Tag::Ref | Tag::Interpolated => {
                Some(Role::Reference)
            }
            Tag::Error => Some(Role::Error),
        };
        if role.is_some() {
            self.role = role;
        }
    }

    fn of_python(kind: PythonKind) -> Self {
        let role = match kind {
            PythonKind::Comment => Role::Comment,
            PythonKind::Keyword => Role::Keyword,
            PythonKind::Function => Role::Function,
            PythonKind::Decorator => Role::Reference,
            PythonKind::Text => Role::String,
            PythonKind::Number => Role::Number,
            PythonKind::Mark => Role::Operator,
            PythonKind::Error => Role::Error,
        };
        Self {
            role: Some(role),
            bold: false,
            italic: kind == PythonKind::Comment,
        }
    }

    fn of(kind: TokenKind) -> Self {
        let role = match kind {
            TokenKind::Comment => Role::Comment,
            TokenKind::Key => Role::Function,
            TokenKind::Header | TokenKind::Constant => Role::Keyword,
            TokenKind::Text => Role::String,
            TokenKind::Number => Role::Number,
            TokenKind::Mark => Role::Operator,
            TokenKind::Link => Role::Reference,
        };
        Self {
            role: Some(role),
            bold: kind == TokenKind::Header,
            italic: kind == TokenKind::Comment,
        }
    }
}

/// The language of a file that has no Typst text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Data(Format),
    Python,
    /// A text without colors.
    Plain,
}

/// The parts of the text of an editor, in Typst or in another language.
#[derive(Debug)]
pub struct Highlighter {
    source: Source,
    other: Option<Other>,
    version: Option<(u64, u64)>,
}

#[derive(Debug)]
struct Other {
    language: Language,
    /// The colored parts in the order of the text.
    parts: Vec<(Range<usize>, Style)>,
    regions: Vec<Region>,
}

impl Default for Highlighter {
    fn default() -> Self {
        Self {
            source: Source::detached(""),
            other: None,
            version: None,
        }
    }
}

impl Highlighter {
    pub(crate) fn set_language(&mut self, language: Option<Language>) {
        if self.language() != language {
            self.version = None;
            self.other = language.map(|language| Other::new(language, ""));
        }
    }

    /// The language of the text, if it is not Typst.
    pub(crate) fn language(&self) -> Option<Language> {
        self.other.as_ref().map(|other| other.language)
    }

    /// The editor and its revision whose text has these colors.
    pub(crate) fn version(&self) -> Option<(u64, u64)> {
        self.version
    }

    /// Reads the text of the editor. Gives the range of the new text that can have other
    /// colors than before. This is the full text if the text before was not the same file.
    pub fn sync(&mut self, editor: &Editor) -> Range<usize> {
        let version = Some((editor.id(), editor.revision()));
        if self.version == version {
            return 0..0;
        }
        let is_same_file = self.version.is_some_and(|(id, _)| id == editor.id());
        let text = editor.document().buffer().text();
        self.version = version;
        if let Some(other) = &mut self.other {
            *other = Other::new(other.language, &text);
            return 0..text.len();
        }
        let changed = self.source.replace(&text);
        if is_same_file { changed } else { 0..text.len() }
    }

    pub(crate) fn regions(&self) -> Vec<Region> {
        match &self.other {
            Some(other) => other.regions.clone(),
            None => fold::regions(&self.source),
        }
    }

    #[must_use]
    pub fn spans(&self, range: Range<usize>) -> Vec<(Range<usize>, Style)> {
        if let Some(other) = &self.other {
            return other.spans(&range);
        }
        parts_of_typst(&LinkedNode::new(self.source.root()), range)
    }
}

pub(crate) fn parts_of_typst(
    root: &LinkedNode<'_>,
    range: Range<usize>,
) -> Vec<(Range<usize>, Style)> {
    let mut spans = Vec::new();
    collect(root, &range, Style::default(), &mut spans);
    spans
}

pub(crate) fn parts_of(language: Language, text: &str) -> Vec<(Range<usize>, Style)> {
    Other::new(language, text).spans(&(0..text.len()))
}

impl Other {
    fn new(language: Language, text: &str) -> Self {
        let (parts, folds): (Vec<_>, _) = match language {
            Language::Data(format) => {
                let outline = format.outline(text);
                let folds = format.folds(text, &outline);
                let tokens = outline.tokens.into_iter();
                let parts = tokens.map(|token| (token.range, Style::of(token.kind)));
                (parts.collect(), folds)
            }
            Language::Python => {
                let Python { tokens, folds } = Python::new(text);
                let tokens = tokens.into_iter();
                let parts = tokens.map(|token| (token.range, Style::of_python(token.kind)));
                (parts.collect(), folds)
            }
            Language::Plain => (Vec::new(), Vec::new()),
        };
        Self {
            language,
            parts,
            regions: fold::regions_of_lines(text, &folds),
        }
    }

    fn spans(&self, range: &Range<usize>) -> Vec<(Range<usize>, Style)> {
        let mut spans = Vec::new();
        let mut end = range.start;
        for (part, style) in &self.parts {
            let start = part.start.max(end);
            let stop = part.end.min(range.end);
            if start >= stop {
                continue;
            }
            if end < start {
                spans.push((end..start, Style::default()));
            }
            spans.push((start..stop, *style));
            end = stop;
        }
        if end < range.end {
            spans.push((end..range.end, Style::default()));
        }
        spans
    }
}

fn collect(
    node: &LinkedNode<'_>,
    range: &Range<usize>,
    inherited: Style,
    spans: &mut Vec<(Range<usize>, Style)>,
) {
    let node_range = node.range();
    if node_range.end <= range.start || node_range.start >= range.end {
        return;
    }
    let mut style = inherited;
    if let Some(tag) = typst_syntax::highlight(node) {
        style.apply(tag);
    }
    let mut children = node.children().peekable();
    if children.peek().is_some() {
        for child in children {
            collect(&child, range, style, spans);
        }
        return;
    }
    let start = node_range.start.max(range.start);
    let end = node_range.end.min(range.end);
    match spans.last_mut() {
        Some((last, last_style)) if *last_style == style && last.end == start => last.end = end,
        _ => spans.push((start..end, style)),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::action::Action;

    fn highlighter(text: &str) -> Highlighter {
        let mut highlighter = Highlighter::default();
        highlighter.sync(&Editor::new(text));
        highlighter
    }

    fn style_at(text: &str, needle: &str) -> Style {
        let offset = text.find(needle).unwrap();
        highlighter(text)
            .spans(0..text.len())
            .into_iter()
            .find(|(range, _)| range.contains(&offset))
            .map(|(_, style)| style)
            .unwrap()
    }

    fn role_at(text: &str, needle: &str) -> Option<Role> {
        style_at(text, needle).role
    }

    #[test]
    fn code_gets_the_roles_of_its_parts() {
        let text = "#let size = text(1em, \"a\")";

        assert_eq!(role_at(text, "let"), Some(Role::Keyword));
        assert_eq!(role_at(text, "text"), Some(Role::Function));
        assert_eq!(role_at(text, "1em"), Some(Role::Number));
        assert_eq!(role_at(text, "\"a\""), Some(Role::String));
        assert_eq!(role_at(text, "("), Some(Role::Operator));
    }

    #[test]
    fn comments_are_quiet_and_italic() {
        let style = style_at("Text // note", "note");

        assert_eq!(style.role, Some(Role::Comment));
        assert!(style.italic);
    }

    #[test]
    fn markup_gets_bold_and_italic_styles() {
        assert!(style_at("*strong*", "strong").bold);
        assert!(style_at("_emphasis_", "emphasis").italic);
        assert!(style_at("= Title", "Title").bold);
        assert_eq!(role_at("= Title", "Title"), Some(Role::Heading));
        assert_eq!(role_at("*strong*", "strong"), None);

        let both = style_at("*a _b_*", "b_");
        assert!(both.bold && both.italic);
    }

    #[test]
    fn labels_and_references_get_the_reference_role() {
        assert_eq!(role_at("See @intro.", "@intro"), Some(Role::Reference));
        assert_eq!(role_at("= Intro <intro>", "<intro>"), Some(Role::Reference));
    }

    #[test]
    fn plain_text_has_no_style() {
        assert_eq!(style_at("Plain words.", "words"), Style::default());
    }

    #[test]
    fn spans_cover_exactly_the_requested_range() {
        let text = "= A\n*b* c";
        let spans = highlighter(text).spans(4..9);

        assert_eq!(spans.first().map(|(range, _)| range.start), Some(4));
        assert_eq!(spans.last().map(|(range, _)| range.end), Some(9));
        for pair in spans.windows(2) {
            assert_eq!(pair[0].0.end, pair[1].0.start);
        }
    }

    #[test]
    fn a_data_file_has_the_colors_of_its_format() {
        let text = "# A\n[a]\nb = 1\n";
        let mut highlighter = Highlighter::default();
        highlighter.set_language(Some(Language::Data(Format::Toml)));
        highlighter.sync(&Editor::new(text));
        let roles: Vec<(&str, Option<Role>)> = highlighter
            .spans(2..text.len())
            .into_iter()
            .map(|(range, style)| (&text[range], style.role))
            .collect();

        assert_eq!(
            roles,
            [
                ("A", Some(Role::Comment)),
                ("\n", None),
                ("[a]", Some(Role::Keyword)),
                ("\n", None),
                ("b", Some(Role::Function)),
                (" ", None),
                ("=", Some(Role::Operator)),
                (" ", None),
                ("1", Some(Role::Number)),
                ("\n", None),
            ]
        );
    }

    #[test]
    fn a_new_format_reads_the_text_again() {
        let editor = Editor::new("a: *b*");
        let mut highlighter = Highlighter::default();
        highlighter.sync(&editor);
        assert!(highlighter.spans(3..6).iter().any(|(_, style)| style.bold));

        highlighter.set_language(Some(Language::Data(Format::Yaml)));
        highlighter.sync(&editor);

        assert!(!highlighter.spans(3..6).iter().any(|(_, style)| style.bold));
    }

    #[test]
    fn a_python_file_has_its_colors_and_folds() {
        let text = "def test():\n    # A\n    return 1\n";
        let mut highlighter = Highlighter::default();
        highlighter.set_language(Some(Language::Python));
        highlighter.sync(&Editor::new(text));
        let roles: Vec<(&str, Option<Role>)> = highlighter
            .spans(0..text.len())
            .into_iter()
            .map(|(range, style)| (&text[range], style.role))
            .filter(|(_, role)| role.is_some_and(|role| role != Role::Operator))
            .collect();

        assert_eq!(
            roles,
            [
                ("def", Some(Role::Keyword)),
                ("test", Some(Role::Function)),
                ("# A", Some(Role::Comment)),
                ("return", Some(Role::Keyword)),
                ("1", Some(Role::Number)),
            ]
        );
        assert_eq!(highlighter.regions().len(), 1);
    }

    #[test]
    fn the_highlighter_follows_the_editor() {
        let mut editor = Editor::new("#let x = ");
        let mut highlighter = Highlighter::default();
        highlighter.sync(&editor);

        editor
            .perform(
                Action::Move {
                    motion: crate::action::Motion::DocumentEnd,
                    extend: false,
                },
                Instant::now(),
            )
            .unwrap();
        editor
            .perform(Action::Insert("2".to_owned()), Instant::now())
            .unwrap();
        highlighter.sync(&editor);

        let spans = highlighter.spans(9..10);
        assert_eq!(
            spans.first().and_then(|(_, style)| style.role),
            Some(Role::Number)
        );
    }
}
