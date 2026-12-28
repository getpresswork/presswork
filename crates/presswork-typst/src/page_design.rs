use std::ops::Range;

use typst::syntax::ast::{self, AstNode as _};
use typst::syntax::{LinkedNode, SyntaxKind, SyntaxNode, parse, parse_code};

const MARGIN: &str = "margin";
const MARGIN_KEYS: [(&str, &[usize]); 9] = [
    ("rest", &[0, 1, 2, 3]),
    ("y", &[0, 1]),
    ("x", &[2, 3]),
    ("top", &[0]),
    ("bottom", &[1]),
    ("inside", &[2]),
    ("left", &[2]),
    ("outside", &[3]),
    ("right", &[3]),
];
const CHAPTER_HEAD: &str = "context {
    let chapters = query(heading.where(level: 1))
    let page = here().page()
    if chapters.all(it => it.location().page() != page) {
      let before = chapters.filter(it => it.location().page() < page)
      if before.len() > 0 { align(center, emph(before.last().body)) }
    }
  }";
const BOOK_HEAD: &str = "context {
    let chapters = query(heading.where(level: 1))
    let page = here().page()
    if chapters.all(it => it.location().page() != page) {
      let before = chapters.filter(it => it.location().page() < page)
      if calc.even(page) {
        align(left, emph(document.title))
      } else if before.len() > 0 {
        align(right, emph(before.last().body))
      }
    }
  }";
pub const RUNNING_HEADS: [&str; 2] = ["chapter", "book"];
const QUOTES: [char; 2] = ['\\', '"'];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignField {
    Title,
    Paper,
    MarginTop,
    MarginBottom,
    MarginInside,
    MarginOutside,
    Columns,
    PageNumbers,
    RunningHead,
    Font,
    TextSize,
    Language,
    Justify,
    Leading,
    FirstLineIndent,
    HeadingNumbers,
    ListMarker,
    ListIndent,
    ItemNumbers,
    ItemIndent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesignValue {
    Unset,
    Set(String),
    Code,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Length,
    LengthOrRatio,
    Count,
    Switch,
    Head,
    Marker,
}

impl DesignField {
    pub const ALL: [Self; 20] = [
        Self::Title,
        Self::Paper,
        Self::MarginTop,
        Self::MarginBottom,
        Self::MarginInside,
        Self::MarginOutside,
        Self::Columns,
        Self::PageNumbers,
        Self::RunningHead,
        Self::Font,
        Self::TextSize,
        Self::Language,
        Self::Justify,
        Self::Leading,
        Self::FirstLineIndent,
        Self::HeadingNumbers,
        Self::ListMarker,
        Self::ListIndent,
        Self::ItemNumbers,
        Self::ItemIndent,
    ];
    const SIDES: [Self; 4] = [
        Self::MarginTop,
        Self::MarginBottom,
        Self::MarginInside,
        Self::MarginOutside,
    ];

    fn place(self) -> (&'static str, &'static str, Kind) {
        match self {
            Self::Title => ("document", "title", Kind::Text),
            Self::Paper => ("page", "paper", Kind::Text),
            Self::MarginTop | Self::MarginBottom | Self::MarginInside | Self::MarginOutside => {
                ("page", MARGIN, Kind::LengthOrRatio)
            }
            Self::Columns => ("page", "columns", Kind::Count),
            Self::PageNumbers => ("page", "numbering", Kind::Text),
            Self::RunningHead => ("page", "header", Kind::Head),
            Self::Font => ("text", "font", Kind::Text),
            Self::TextSize => ("text", "size", Kind::Length),
            Self::Language => ("text", "lang", Kind::Text),
            Self::Justify => ("par", "justify", Kind::Switch),
            Self::Leading => ("par", "leading", Kind::Length),
            Self::FirstLineIndent => ("par", "first-line-indent", Kind::Length),
            Self::HeadingNumbers => ("heading", "numbering", Kind::Text),
            Self::ListMarker => ("list", "marker", Kind::Marker),
            Self::ListIndent => ("list", "indent", Kind::Length),
            Self::ItemNumbers => ("enum", "numbering", Kind::Text),
            Self::ItemIndent => ("enum", "indent", Kind::Length),
        }
    }

    fn side(self) -> Option<usize> {
        Self::SIDES.iter().position(|side| *side == self)
    }

    /// The value that a person wrote, as Typst writes it: `3 cm` is `3cm`. A value that
    /// the field cannot have gives nothing.
    #[must_use]
    pub fn read(self, written: &str) -> Option<String> {
        let kind = self.place().2;
        match kind {
            Kind::Text | Kind::Marker => Some(written.to_owned()),
            Kind::Head => RUNNING_HEADS.contains(&written).then(|| written.to_owned()),
            _ => kind.read(&without_space(written)),
        }
    }
}

/// Removes the spaces around a value, and the space between a number and its unit.
fn without_space(value: &str) -> String {
    let value = value.trim();
    match value.split_once(char::is_whitespace) {
        Some((number, unit)) if !unit.trim_start().starts_with(|c: char| c.is_ascii_digit()) => {
            format!("{number}{}", unit.trim_start())
        }
        _ => value.to_owned(),
    }
}

impl Kind {
    fn read(self, code: &str) -> Option<String> {
        let node = single(code)?;
        match self {
            Self::Text => ast::Str::from_untyped(&node).map(|text| text.get().to_string()),
            Self::Length => (node.kind() == SyntaxKind::Numeric
                && !code.ends_with("fr")
                && !code.ends_with('%'))
            .then(|| code.to_owned()),
            Self::LengthOrRatio => (node.kind() == SyntaxKind::Numeric && !code.ends_with("fr"))
                .then(|| code.to_owned()),
            Self::Count => (node.kind() == SyntaxKind::Int && code != "0").then(|| code.to_owned()),
            Self::Marker if node.kind() == SyntaxKind::ContentBlock => {
                let marker = code.strip_prefix('[')?.strip_suffix(']')?;
                let content = parse(marker);
                let is_text = content
                    .children()
                    .all(|node| node.kind() == SyntaxKind::Text);
                (is_text && !marker.is_empty()).then(|| marker.to_owned())
            }
            Self::Marker => Self::Text.read(code),
            Self::Head => RUNNING_HEADS
                .into_iter()
                .find(|name| words(head(name)) == words(code))
                .map(str::to_owned),
            Self::Switch => (node.kind() == SyntaxKind::Bool).then(|| code.to_owned()),
        }
    }

    fn write(self, value: &str) -> String {
        if self == Self::Head {
            return head(value).to_owned();
        }
        if !matches!(self, Self::Text | Self::Marker) {
            return value.to_owned();
        }
        let mut code = String::from("\"");
        for character in value.chars() {
            if QUOTES.contains(&character) {
                code.push('\\');
            }
            code.push(character);
        }
        code.push('"');
        code
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Margins {
    sides: [Option<String>; 4],
    left_and_right: bool,
}

impl Margins {
    fn read(code: &str) -> Option<Self> {
        let node = single(code)?;
        if node.kind() == SyntaxKind::Auto {
            return Some(Self::default());
        }
        if node.kind() != SyntaxKind::Dict {
            let all = Kind::LengthOrRatio.read(code)?;
            return Some(Self {
                sides: std::array::from_fn(|_| Some(all.clone())),
                left_and_right: false,
            });
        }
        let mut entries = Vec::new();
        let root = parse_code(code);
        let dict = LinkedNode::new(&root).children().next()?;
        for child in dict.children() {
            match child.kind() {
                SyntaxKind::LeftParen
                | SyntaxKind::RightParen
                | SyntaxKind::Comma
                | SyntaxKind::Space => {}
                SyntaxKind::Named => {
                    let name = child.children().next()?;
                    let value = child.children().next_back()?;
                    let value = Kind::LengthOrRatio.read(&code[value.range()])?;
                    entries.push((&code[name.range()], value));
                }
                _ => return None,
            }
        }
        let mut margins = Self::default();
        let mut known = 0;
        for (name, sides) in MARGIN_KEYS {
            let Some((_, value)) = entries.iter().find(|entry| entry.0 == name) else {
                continue;
            };
            known += 1;
            margins.left_and_right |= matches!(name, "left" | "right");
            for side in sides {
                margins.sides[*side] = Some(value.clone());
            }
        }
        (known == entries.len()).then_some(margins)
    }

    fn write(&self) -> Option<String> {
        let [top, bottom, inside, outside] = &self.sides;
        if self.sides.iter().all(Option::is_none) {
            return None;
        }
        if top == bottom && inside == outside {
            if top == inside {
                return top.clone();
            }
            return Some(dictionary(&[("x", inside), ("y", top)]));
        }
        let (inner, outer) = if self.left_and_right {
            ("left", "right")
        } else {
            ("inside", "outside")
        };
        Some(dictionary(&[
            ("top", top),
            ("bottom", bottom),
            (inner, inside),
            (outer, outside),
        ]))
    }
}

fn head(name: &str) -> &'static str {
    if name == "book" {
        BOOK_HEAD
    } else {
        CHAPTER_HEAD
    }
}

fn words(code: &str) -> Vec<&str> {
    code.split_whitespace().collect()
}

fn dictionary(entries: &[(&str, &Option<String>)]) -> String {
    let entries: Vec<String> = entries
        .iter()
        .filter_map(|(name, value)| value.as_ref().map(|value| format!("{name}: {value}")))
        .collect();
    format!("({})", entries.join(", "))
}

fn single(code: &str) -> Option<SyntaxNode> {
    let root = parse_code(code);
    let mut children = root.children();
    let first = children.next()?.clone();
    (children.next().is_none() && root.errors_and_warnings().0.is_empty()).then_some(first)
}

#[derive(Debug)]
struct Argument {
    name: Option<String>,
    range: Range<usize>,
    value: Range<usize>,
}

#[derive(Debug)]
struct Rule {
    name: String,
    range: Range<usize>,
    list: Range<usize>,
    arguments: Vec<Argument>,
}

impl Rule {
    fn argument(&self, name: &str) -> Option<&Argument> {
        self.arguments
            .iter()
            .find(|argument| argument.name.as_deref().unwrap_or("paper") == name)
    }
}

struct Preamble {
    rules: Vec<Rule>,
    end: usize,
}

impl Preamble {
    fn read(text: &str) -> Self {
        let root = parse(text);
        let mut preamble = Self {
            rules: Vec::new(),
            end: 0,
        };
        for node in LinkedNode::new(&root).children() {
            match node.kind() {
                SyntaxKind::SetRule => {
                    preamble.end = node.range().end;
                    preamble.rules.extend(rule(&node, text));
                }
                SyntaxKind::ModuleImport => preamble.end = node.range().end,
                SyntaxKind::LetBinding
                | SyntaxKind::ShowRule
                | SyntaxKind::Shebang
                | SyntaxKind::LineComment
                | SyntaxKind::BlockComment
                | SyntaxKind::Space
                | SyntaxKind::Parbreak
                | SyntaxKind::Hash
                | SyntaxKind::Semicolon => {}
                _ => break,
            }
        }
        preamble
    }

    fn find(&self, rule: &str, argument: &str) -> Option<(&Rule, &Argument)> {
        self.rules
            .iter()
            .rev()
            .filter(|found| found.name == rule)
            .find_map(|found| Some((found, found.argument(argument)?)))
    }
}

fn rule(node: &LinkedNode<'_>, text: &str) -> Option<Rule> {
    if node.children().any(|child| child.kind() == SyntaxKind::If) {
        return None;
    }
    let name = node
        .children()
        .find(|child| child.kind() == SyntaxKind::Ident)?;
    let list = node
        .children()
        .find(|child| child.kind() == SyntaxKind::Args)?;
    let arguments = list
        .children()
        .filter_map(|child| match child.kind() {
            SyntaxKind::Named => Some(Argument {
                name: Some(text[child.children().next()?.range()].to_owned()),
                range: child.range(),
                value: child.children().next_back()?.range(),
            }),
            SyntaxKind::Str => Some(Argument {
                name: None,
                range: child.range(),
                value: child.range(),
            }),
            _ => None,
        })
        .collect();
    Some(Rule {
        name: text[name.range()].to_owned(),
        range: node.range(),
        list: list.range(),
        arguments,
    })
}

#[must_use]
pub fn page_design(text: &str) -> Vec<(DesignField, DesignValue)> {
    let preamble = Preamble::read(text);
    DesignField::ALL
        .into_iter()
        .map(|field| (field, value(field, &preamble, text)))
        .collect()
}

fn value(field: DesignField, preamble: &Preamble, text: &str) -> DesignValue {
    let (rule, name, kind) = field.place();
    let Some((_, argument)) = preamble.find(rule, name) else {
        return DesignValue::Unset;
    };
    let code = &text[argument.value.clone()];
    let value = match field.side() {
        Some(side) => match Margins::read(code) {
            Some(margins) => match &margins.sides[side] {
                Some(value) => Some(value.clone()),
                None => return DesignValue::Unset,
            },
            None => None,
        },
        None => kind.read(code),
    };
    value.map_or(DesignValue::Code, DesignValue::Set)
}

#[must_use]
pub fn with_page_design(text: &str, changes: &[(DesignField, Option<String>)]) -> String {
    let mut text = text.to_owned();
    for (field, value) in changes {
        let (rule, name, kind) = field.place();
        let code = match field.side() {
            Some(side) => {
                let preamble = Preamble::read(&text);
                let mut margins = preamble
                    .find(rule, name)
                    .and_then(|(_, argument)| Margins::read(&text[argument.value.clone()]))
                    .unwrap_or_default();
                margins.sides[side].clone_from(value);
                margins.write()
            }
            None => value.as_deref().map(|value| kind.write(value)),
        };
        set_argument(&mut text, rule, name, code.as_deref());
    }
    text
}

fn set_argument(text: &mut String, rule: &str, name: &str, code: Option<&str>) {
    let preamble = Preamble::read(text);
    let Some(code) = code else {
        if let Some((rule, argument)) = preamble.find(rule, name) {
            let range = removal(text, rule, argument);
            text.replace_range(range, "");
        }
        return;
    };
    if let Some((_, argument)) = preamble.find(rule, name) {
        text.replace_range(argument.value.clone(), code);
        return;
    }
    let argument = format!("{name}: {code}");
    if let Some(found) = preamble.rules.iter().rev().find(|found| found.name == rule) {
        if let Some(last) = found.arguments.last() {
            text.insert_str(last.range.end, &format!(", {argument}"));
        } else {
            let start = found.list.start + 1;
            let is_empty = text[start..found.list.end - 1].trim().is_empty();
            let comma = if is_empty { "" } else { ", " };
            text.insert_str(start, &format!("{argument}{comma}"));
        }
        return;
    }
    let line = format!("#set {rule}({argument})");
    if preamble.end == 0 {
        text.insert_str(0, &format!("{line}\n"));
    } else {
        text.insert_str(preamble.end, &format!("\n{line}"));
    }
}

fn removal(text: &str, rule: &Rule, argument: &Argument) -> Range<usize> {
    let inside = rule.list.start + 1..rule.list.end - 1;
    let before = text[inside.start..argument.range.start].trim();
    let after = text[argument.range.end..inside.end].trim_matches([',', ' ', '\n', '\r', '\t']);
    if before.is_empty() && after.is_empty() {
        let start = rule.range.start - 1;
        let end = rule.range.end;
        let line_end = text[end..]
            .starts_with("\r\n")
            .then_some(2)
            .or_else(|| text[end..].starts_with('\n').then_some(1));
        return start..end + line_end.unwrap_or(0);
    }
    let rest = &text[argument.range.end..inside.end];
    let next = rest.trim_start_matches([',', ' ', '\n', '\r', '\t']);
    if next.is_empty() {
        let kept = text[..argument.range.start].trim_end_matches([',', ' ', '\n', '\r', '\t']);
        return kept.len()..argument.range.end;
    }
    argument.range.start..argument.range.end + (rest.len() - next.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::example::render_example;

    const BOOK: &str = "// The book\n#import \"style.typ\": *\n#set page(paper: \"a5\", margin: (x: 1.8cm, y: 2cm), numbering: \"1\")\n#set text(font: \"Libertinus Serif\", size: 10.5pt, lang: \"en\")\n#set par(justify: true)\n\n= One\n#set text(size: 8pt)\n";

    fn get(text: &str, field: DesignField) -> DesignValue {
        page_design(text)
            .into_iter()
            .find(|(found, _)| *found == field)
            .unwrap()
            .1
    }

    fn set(value: &str) -> DesignValue {
        DesignValue::Set(value.to_owned())
    }

    fn with(text: &str, field: DesignField, value: &str) -> String {
        with_page_design(text, &[(field, Some(value.to_owned()))])
    }

    fn without(text: &str, field: DesignField) -> String {
        with_page_design(text, &[(field, None)])
    }

    #[test]
    fn the_set_rules_before_the_content_give_the_design() {
        for (field, value) in [
            (DesignField::Paper, set("a5")),
            (DesignField::MarginTop, set("2cm")),
            (DesignField::MarginBottom, set("2cm")),
            (DesignField::MarginInside, set("1.8cm")),
            (DesignField::MarginOutside, set("1.8cm")),
            (DesignField::Columns, DesignValue::Unset),
            (DesignField::PageNumbers, set("1")),
            (DesignField::Font, set("Libertinus Serif")),
            (DesignField::TextSize, set("10.5pt")),
            (DesignField::Language, set("en")),
            (DesignField::Justify, set("true")),
            (DesignField::Leading, DesignValue::Unset),
            (DesignField::FirstLineIndent, DesignValue::Unset),
            (DesignField::HeadingNumbers, DesignValue::Unset),
        ] {
            assert_eq!(get(BOOK, field), value, "{field:?}");
        }
    }

    #[test]
    fn a_value_that_is_not_simple_is_code() {
        for (rule, field) in [
            ("text(font: (\"A\", \"B\"))", DesignField::Font),
            ("text(size: 1em + 2pt)", DesignField::TextSize),
            ("page(margin: (x: wide))", DesignField::MarginTop),
            ("page(margin: (middle: 1cm))", DesignField::MarginTop),
            ("page(columns: count)", DesignField::Columns),
            ("heading(numbering: none)", DesignField::HeadingNumbers),
            (
                "par(first-line-indent: (amount: 1em, all: true))",
                DesignField::FirstLineIndent,
            ),
        ] {
            assert_eq!(
                get(&format!("#set {rule}"), field),
                DesignValue::Code,
                "{rule}"
            );
        }
    }

    #[test]
    fn the_paper_can_stand_without_its_name() {
        let text = "#set page(\"us-letter\")\n";

        assert_eq!(get(text, DesignField::Paper), set("us-letter"));
        assert_eq!(with(text, DesignField::Paper, "a4"), "#set page(\"a4\")\n");
    }

    #[test]
    fn a_rule_with_a_condition_is_not_the_design() {
        let text = "#set text(size: 9pt) if small\n";

        assert_eq!(get(text, DesignField::TextSize), DesignValue::Unset);
    }

    #[test]
    fn a_change_replaces_only_its_value() {
        assert_eq!(
            with(BOOK, DesignField::TextSize, "11pt"),
            BOOK.replace("10.5pt", "11pt")
        );
        assert_eq!(
            with(BOOK, DesignField::MarginInside, "2.5cm"),
            BOOK.replace(
                "(x: 1.8cm, y: 2cm)",
                "(top: 2cm, bottom: 2cm, inside: 2.5cm, outside: 1.8cm)"
            )
        );
        assert_eq!(
            with(BOOK, DesignField::Font, "A \"B\" \\ C"),
            BOOK.replace("Libertinus Serif", "A \\\"B\\\" \\\\ C")
        );
    }

    #[test]
    fn a_new_value_goes_into_its_rule_or_makes_the_rule() {
        assert_eq!(
            with(BOOK, DesignField::Leading, "0.8em"),
            BOOK.replace("justify: true", "justify: true, leading: 0.8em")
        );
        assert_eq!(
            with(BOOK, DesignField::HeadingNumbers, "1.1"),
            BOOK.replace(
                "justify: true)",
                "justify: true)\n#set heading(numbering: \"1.1\")"
            )
        );
        assert_eq!(
            with("= One\n", DesignField::Paper, "a5"),
            "#set page(paper: \"a5\")\n= One\n"
        );
        assert_eq!(
            with("#set page()\nText", DesignField::Columns, "2"),
            "#set page(columns: 2)\nText"
        );
        assert_eq!(
            with("#set par(..rules)", DesignField::Leading, "1em"),
            "#set par(leading: 1em, ..rules)"
        );
    }

    #[test]
    fn a_value_that_goes_away_leaves_correct_code() {
        assert_eq!(
            without(BOOK, DesignField::Paper),
            BOOK.replace("paper: \"a5\", ", "")
        );
        assert_eq!(
            without(BOOK, DesignField::PageNumbers),
            BOOK.replace(", numbering: \"1\"", "")
        );
        assert_eq!(
            without(BOOK, DesignField::Justify),
            BOOK.replace("#set par(justify: true)\n", "")
        );
        assert_eq!(without(BOOK, DesignField::Columns), BOOK);
        assert_eq!(
            without(
                "#set page(\n  paper: \"a5\",\n  columns: 2,\n)",
                DesignField::Columns
            ),
            "#set page(\n  paper: \"a5\",\n)"
        );
    }

    #[test]
    fn a_running_head_shows_only_on_pages_without_a_new_chapter() {
        let text = "#set document(title: \"Field Notes\")\n#set page(width: 8cm, height: 4cm)\n= One\n#pagebreak()\nText\n#pagebreak()\nMore";
        let plain = render_example(text, 1.0).unwrap();

        for name in RUNNING_HEADS {
            let source = with(text, DesignField::RunningHead, name);
            let pages = render_example(&source, 1.0).unwrap();

            assert_eq!(get(&source, DesignField::RunningHead), set(name));
            assert!(pages[0] == plain[0], "{name}");
            assert!(pages[1] != plain[1], "{name}");
            assert!(pages[2] != plain[2], "{name}");
            assert_eq!(without(&source, DesignField::RunningHead), text);
        }
    }

    #[test]
    fn a_book_without_a_title_has_a_correct_running_head() {
        let source = with(
            "= One\n#pagebreak()\nText",
            DesignField::RunningHead,
            "book",
        );

        assert!(render_example(&source, 1.0).is_some());
        assert_eq!(
            get("#set page(header: [Draft])", DesignField::RunningHead),
            DesignValue::Code
        );
    }

    #[test]
    fn list_styles_change_the_lists() {
        let text = "- One\n- Two\n\n+ Three\n+ Four\n";
        let plain = render_example(text, 1.0).unwrap();

        for (field, value) in [
            (DesignField::ListMarker, "–"),
            (DesignField::ListIndent, "1em"),
            (DesignField::ItemNumbers, "a)"),
            (DesignField::ItemIndent, "1em"),
        ] {
            let source = with(text, field, value);

            assert_eq!(get(&source, field), set(value));
            assert!(render_example(&source, 1.0).unwrap() != plain, "{field:?}");
            assert_eq!(without(&source, field), text);
        }
    }

    #[test]
    fn a_marker_can_be_content_with_only_text() {
        for (marker, value) in [
            ("[–]", set("–")),
            ("\"*\"", set("*")),
            ("[*a*]", DesignValue::Code),
            ("([•], [–])", DesignValue::Code),
        ] {
            let source = format!("#set list(marker: {marker})");

            assert_eq!(get(&source, DesignField::ListMarker), value, "{marker}");
        }
    }

    #[test]
    fn equal_margins_are_one_length() {
        let sides = DesignField::SIDES.map(|side| (side, Some("2cm".to_owned())));

        assert_eq!(with_page_design("", &sides), "#set page(margin: 2cm)\n");
        assert_eq!(
            with(
                "#set page(margin: (left: 1cm, rest: 2cm))",
                DesignField::MarginTop,
                "3cm"
            ),
            "#set page(margin: (top: 3cm, bottom: 2cm, left: 1cm, right: 2cm))"
        );
        assert_eq!(
            get("#set page(margin: auto)", DesignField::MarginTop),
            DesignValue::Unset
        );
    }

    #[test]
    fn a_field_accepts_only_its_kind_of_value() {
        for (field, right) in [
            (DesignField::TextSize, "11pt"),
            (DesignField::MarginTop, "10%"),
            (DesignField::Columns, "2"),
            (DesignField::Justify, "false"),
            (DesignField::Font, "Any \"name\""),
        ] {
            assert_eq!(field.read(right).as_deref(), Some(right), "{field:?}");
        }
        for (field, wrong) in [
            (DesignField::TextSize, "11"),
            (DesignField::TextSize, "50%"),
            (DesignField::MarginTop, "1fr"),
            (DesignField::MarginTop, "1 2cm"),
            (DesignField::Columns, "0"),
            (DesignField::Columns, "two"),
        ] {
            assert_eq!(field.read(wrong), None, "{field:?} {wrong}");
        }
    }

    #[test]
    fn a_length_can_have_spaces_around_its_number_and_its_unit() {
        for (field, written, value) in [
            (DesignField::MarginTop, "3 cm", "3cm"),
            (DesignField::MarginTop, " 10 % ", "10%"),
            (DesignField::TextSize, "10.5  pt", "10.5pt"),
            (DesignField::Columns, " 2 ", "2"),
        ] {
            assert_eq!(field.read(written).as_deref(), Some(value));
        }
    }
}
