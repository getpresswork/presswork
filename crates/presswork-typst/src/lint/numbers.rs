use std::collections::HashMap;
use std::ops::Range;

use typst::foundations::{Content, NativeElement as _, Packed, StyleChain};
use typst::introspection::{Introspector as _, Location, Tag};
use typst::layout::{Frame, FrameItem};
use typst::model::{FigureCaption, FigureElem, HeadingElem, RefElem, Refable as _};
use typst::syntax::ast;
use typst::syntax::{LinkedNode, Span, SyntaxKind};
use typst_layout::PagedDocument;

use super::layout::called;
use super::{File, Found, LabelUse, SourceCheck};

/// A place in the source that is a problem only if the document has the
/// numbers for it.
pub(super) enum Candidate {
    /// A reference after a word, for example `Figure @press`.
    AfterWord {
        word: String,
        range: Range<usize>,
        reference: Span,
    },
    /// A number after a word, for example `Figure 3`.
    Typed {
        word: String,
        number: String,
        range: Range<usize>,
    },
    /// A show rule for headings that uses only their text.
    HeadingRule {
        name: String,
        level: Option<usize>,
        range: Range<usize>,
    },
}

pub(super) fn candidates(nodes: &[LinkedNode<'_>], is_citation: bool) -> Vec<Candidate> {
    let mut found = Vec::new();
    for (index, node) in nodes.iter().enumerate() {
        match node.kind() {
            SyntaxKind::Ref if node.children().count() == 1 => {
                if let [.., text, space] = &nodes[..index]
                    && text.kind() == SyntaxKind::Text
                    && is_gap(space)
                    && let Some((at, word)) = last_word(text.leaf_text())
                {
                    found.push(Candidate::AfterWord {
                        word: word.to_owned(),
                        range: text.range().start + at..space.range().end,
                        reference: node.span(),
                    });
                }
            }
            SyntaxKind::Text if !is_citation => typed(&nodes[..index], node, &mut found),
            _ => {}
        }
    }
    found
}

fn is_gap(node: &LinkedNode<'_>) -> bool {
    node.kind() == SyntaxKind::Space
        || (node.kind() == SyntaxKind::Shorthand && node.leaf_text() == "~")
}

fn last_word(text: &str) -> Option<(usize, &str)> {
    let start = text
        .char_indices()
        .rev()
        .find(|(_, character)| !character.is_alphabetic() && *character != '.')
        .map_or(0, |(at, character)| at + character.len_utf8());
    let word = &text[start..];
    word.starts_with(char::is_alphabetic)
        .then_some((start, word))
}

fn typed(before: &[LinkedNode<'_>], node: &LinkedNode<'_>, found: &mut Vec<Candidate>) {
    let text = node.leaf_text().as_str();
    let start = node.range().start;
    let starts = std::iter::once(0).chain(text.match_indices(' ').map(|(at, _)| at + 1));
    for at in starts {
        let length = text[at..]
            .find(|character: char| !character.is_ascii_digit() && character != '.')
            .unwrap_or(text.len() - at);
        let number = text[at..at + length].trim_end_matches('.');
        if !number.starts_with(|first: char| first.is_ascii_digit()) {
            continue;
        }
        let after = &text[at + number.len()..];
        // The number belongs to a different work, or it is a part of a word.
        if after.starts_with(" of ")
            || after.starts_with(" in ")
            || after.starts_with(|next: char| next.is_alphanumeric() || next == '-')
        {
            continue;
        }
        let word = if at > 0 {
            last_word(&text[..at - 1]).map(|(from, word)| (start + from, word.to_owned()))
        } else if let [.., previous, gap] = before
            && previous.kind() == SyntaxKind::Text
            && is_gap(gap)
        {
            last_word(previous.leaf_text())
                .map(|(from, word)| (previous.range().start + from, word.to_owned()))
        } else {
            None
        };
        if let Some((from, word)) = word {
            found.push(Candidate::Typed {
                word,
                number: number.to_owned(),
                range: from..start + at + number.len(),
            });
        }
    }
}

/// Finds a rule such as `show heading: it => strong(it.body)`.
pub(super) fn heading_rule(node: &LinkedNode<'_>) -> Option<Candidate> {
    let rule = node.cast::<ast::ShowRule<'_>>()?;
    let level = match rule.selector()? {
        ast::Expr::Ident(name) if name.as_str() == "heading" => None,
        ast::Expr::FuncCall(call) => Some(heading_level(call)?),
        _ => return None,
    };
    let ast::Expr::Closure(closure) = rule.transform() else {
        return None;
    };
    let Some(ast::Param::Pos(ast::Pattern::Normal(ast::Expr::Ident(item)))) =
        closure.params().children().next()
    else {
        return None;
    };
    let body = node.find(ast::AstNode::span(closure.body()))?;
    let mut uses = Uses::default();
    uses.see(&body, item.as_str());
    if !uses.body || uses.all {
        return None;
    }
    Some(Candidate::HeadingRule {
        name: format!("{}.body", item.as_str()),
        level,
        range: uses.place?,
    })
}

fn heading_level(call: ast::FuncCall<'_>) -> Option<usize> {
    let ast::Expr::FieldAccess(access) = call.callee() else {
        return None;
    };
    let is_heading =
        matches!(access.target(), ast::Expr::Ident(name) if name.as_str() == "heading");
    if !is_heading || access.field().as_str() != "where" {
        return None;
    }
    call.args().items().find_map(|argument| match argument {
        ast::Arg::Named(named) if named.name().as_str() == "level" => match named.expr() {
            ast::Expr::Int(level) => usize::try_from(level.get()).ok(),
            _ => None,
        },
        _ => None,
    })
}

/// How the function of a show rule uses its heading.
#[derive(Default)]
struct Uses {
    body: bool,
    all: bool,
    place: Option<Range<usize>>,
}

impl Uses {
    fn see(&mut self, node: &LinkedNode<'_>, item: &str) {
        if let Some(access) = node.cast::<ast::FieldAccess<'_>>()
            && matches!(access.target(), ast::Expr::Ident(name) if name.as_str() == item)
        {
            match access.field().as_str() {
                "body" => {
                    self.body = true;
                    self.place.get_or_insert(node.range());
                }
                "numbering" => self.all = true,
                _ => {}
            }
            return;
        }
        let is_number = called(node) == Some("counter") || called(node) == Some("numbering");
        self.all |= is_number || (node.kind() == SyntaxKind::Ident && node.leaf_text() == item);
        for child in node.children() {
            self.see(&child, item);
        }
    }
}

/// The text of the references and the captions as the pages show it.
#[derive(Default)]
struct Shown {
    references: HashMap<Span, String>,
    captions: HashMap<Location, String>,
    open: Vec<(Location, Target)>,
}

enum Target {
    Reference(Span),
    Caption(Location),
}

impl Shown {
    fn of(document: &PagedDocument) -> Self {
        let mut shown = Self::default();
        for page in document.pages() {
            shown.see(&page.frame);
        }
        shown
    }

    fn see(&mut self, frame: &Frame) {
        for (_, item) in frame.items() {
            match item {
                FrameItem::Group(group) => self.see(&group.frame),
                FrameItem::Tag(Tag::Start(content, _)) => self.start(content),
                FrameItem::Tag(Tag::End(location, ..)) => {
                    self.open.retain(|(open, _)| open != location);
                }
                FrameItem::Text(text) => {
                    for (_, target) in &self.open {
                        let shown = match target {
                            Target::Reference(span) => self.references.entry(*span).or_default(),
                            Target::Caption(figure) => self.captions.entry(*figure).or_default(),
                        };
                        shown.push_str(&text.text);
                    }
                }
                FrameItem::Shape(..) | FrameItem::Image(..) | FrameItem::Link(..) => {}
            }
        }
    }

    fn start(&mut self, content: &Content) {
        let Some(location) = content.location() else {
            return;
        };
        if content.is::<RefElem>() {
            let is_first = !self.references.contains_key(&content.span());
            if is_first {
                self.open
                    .push((location, Target::Reference(content.span())));
            }
        } else if let Some(caption) = content.to_packed::<FigureCaption>()
            && let Some(Some(figure)) = caption.figure_location
        {
            self.open.push((location, Target::Caption(figure)));
        }
    }
}

/// A figure or a heading with its word and its number, for example "Figure" and
/// "3.2".
struct Numbered {
    word: String,
    number: String,
    label: Option<String>,
}

fn numbered(document: &PagedDocument, shown: &Shown) -> Vec<Numbered> {
    let introspector = document.introspector();
    let label = |element: &Content| {
        element
            .label()
            .filter(|label| introspector.label_count(*label) == 1)
            .map(|label| label.resolve().to_string())
    };
    let mut found = Vec::new();
    for element in introspector.query(&FigureElem::ELEM.select()) {
        let Some(figure) = element.to_packed::<FigureElem>() else {
            continue;
        };
        let caption = element
            .location()
            .and_then(|location| shown.captions.get(&location));
        let word = figure.supplement().plain_text().to_string();
        let number = caption.and_then(|caption| {
            let rest = caption.strip_prefix(word.as_str())?.trim_start();
            let end = rest
                .find(|character: char| !character.is_ascii_digit() && character != '.')
                .unwrap_or(rest.len());
            Some(rest[..end].trim_end_matches('.').to_owned())
        });
        if let Some(number) = number.filter(|number| !number.is_empty() && !word.is_empty()) {
            found.push(Numbered {
                word,
                number,
                label: label(&element),
            });
        }
    }
    for element in introspector.query(&HeadingElem::ELEM.select()) {
        if let Some(heading) = element.to_packed::<HeadingElem>()
            && let Some(numbers) = numbers_of(heading)
        {
            found.push(Numbered {
                word: heading.supplement().plain_text().to_string(),
                number: numbers.trim_end_matches('.').to_owned(),
                label: label(&element),
            });
        }
    }
    found
}

/// A numbering can show nothing for some levels.
fn numbers_of(heading: &Packed<HeadingElem>) -> Option<&str> {
    let numbers = heading.numbers.as_deref()?;
    (!numbers.trim().is_empty()).then_some(numbers)
}

/// Whether a typed word is the word of a figure or a heading. It can be short, as
/// in "Fig.", or plural.
fn is_same_word(typed: &str, word: &str) -> bool {
    let (typed, word) = (typed.to_lowercase(), word.to_lowercase());
    if word.is_empty() {
        return false;
    }
    match typed.strip_suffix('.') {
        Some(short) => short.chars().count() > 1 && word.starts_with(short),
        None => typed == word || typed.strip_suffix('s') == Some(word.as_str()),
    }
}

/// `candidates` has the places of each file.
pub(super) fn problems(
    files: &[File],
    candidates: Vec<(usize, Candidate)>,
    document: &PagedDocument,
    labels: &LabelUse,
) -> Vec<(usize, Found)> {
    let needs_text = candidates
        .iter()
        .any(|(_, candidate)| !matches!(candidate, Candidate::HeadingRule { .. }));
    let shown = if needs_text {
        Shown::of(document)
    } else {
        Shown::default()
    };
    let numbered = numbered(document, &shown);
    let mut found = Vec::new();
    for (file, candidate) in candidates {
        let problem = match candidate {
            Candidate::AfterWord {
                word,
                range,
                reference,
            } => {
                let first = shown
                    .references
                    .get(&reference)
                    .and_then(|text| text.split(char::is_whitespace).next());
                first
                    .filter(|first| is_same_word(&word, first))
                    .map(|_| Found {
                        check: SourceCheck::RepeatedSupplement,
                        name: word.clone(),
                        range,
                        correction: Some(String::new()),
                    })
            }
            Candidate::Typed {
                word,
                number,
                range,
            } => numbered
                .iter()
                .find(|item| item.number == number && is_same_word(&word, &item.word))
                .map(|item| Found {
                    check: SourceCheck::TypedReference,
                    name: format!("{word} {number}"),
                    range,
                    correction: item.label.as_ref().map(|label| format!("@{label}")),
                }),
            Candidate::HeadingRule { name, level, range } => has_numbered_heading(document, level)
                .then_some(Found {
                    check: SourceCheck::RuleWithoutNumber,
                    name,
                    range,
                    correction: None,
                }),
        };
        found.extend(problem.map(|problem| (file, problem)));
    }
    found.extend(typed_heading_numbers(files, document));
    found.extend(figures_without_caption(files, document, labels));
    found
}

fn has_numbered_heading(document: &PagedDocument, level: Option<usize>) -> bool {
    document
        .introspector()
        .query(&HeadingElem::ELEM.select())
        .iter()
        .filter_map(Content::to_packed::<HeadingElem>)
        .any(|heading| {
            let own = heading.resolve_level(StyleChain::default()).get();
            numbers_of(heading).is_some() && level.is_none_or(|level| level == own)
        })
}

/// The range of an element in its file of the project.
fn place(files: &[File], span: Span) -> Option<(usize, Range<usize>)> {
    let id = span.id()?;
    let file = files.iter().position(|file| file.source.id() == id)?;
    let node = LinkedNode::new(files[file].source.root()).find(span)?;
    Some((file, node.range()))
}

fn typed_heading_numbers(files: &[File], document: &PagedDocument) -> Vec<(usize, Found)> {
    let mut found = Vec::new();
    for element in document.introspector().query(&HeadingElem::ELEM.select()) {
        let numbers = element.to_packed::<HeadingElem>().and_then(numbers_of);
        let (Some(numbers), Some((file, range))) = (numbers, place(files, element.span())) else {
            continue;
        };
        let source = &files[file].source.text()[range.clone()];
        let title = source.trim_start_matches('=').trim_start_matches(' ');
        if !source.starts_with('=') {
            continue;
        }
        let start = range.start + source.len() - title.len();
        if let Some(length) = typed_number(title, numbers) {
            let end = start + title.len() - title[length..].trim_start().len();
            found.push((
                file,
                Found {
                    check: SourceCheck::TypedHeadingNumber,
                    name: title[..length].to_owned(),
                    range: start..end,
                    correction: Some(String::new()),
                },
            ));
        }
    }
    found
}

/// The length of a number at the start of a title. A year is not such a number.
fn typed_number(title: &str, numbers: &str) -> Option<usize> {
    let length = title.find(' ')?;
    let typed = title[..length].trim_end_matches(['.', ')']);
    let is_number = !typed.is_empty()
        && typed.split('.').all(|part| {
            (1..=2).contains(&part.len()) && part.chars().all(|digit| digit.is_ascii_digit())
        });
    let has_sign = typed.len() < length || typed.contains('.');
    (is_number && (has_sign || typed == numbers.trim_end_matches('.'))).then_some(length)
}

fn figures_without_caption(
    files: &[File],
    document: &PagedDocument,
    labels: &LabelUse,
) -> Vec<(usize, Found)> {
    const NAME: &str = "figure";
    let elements = document.introspector().query(&FigureElem::ELEM.select());
    let figures: Vec<_> = elements
        .iter()
        .filter_map(Content::to_packed::<FigureElem>)
        .filter(|figure| figure.numbering().is_some())
        .collect();
    let has_caption = |figure: &Packed<FigureElem>| {
        figure
            .caption
            .get_ref(StyleChain::default())
            .as_ref()
            .is_some()
    };
    let mut found: Vec<(usize, Found)> = Vec::new();
    for (index, figure) in figures.iter().enumerate() {
        let is_used = figure
            .label()
            .is_some_and(|label| labels.is_used(&label.resolve()));
        let moves_a_number = figures[index + 1..]
            .iter()
            .any(|next| has_caption(next) && next.counter() == figure.counter());
        if has_caption(figure) || is_used || !moves_a_number {
            continue;
        }
        let Some((file, range)) = place(files, figure.span()) else {
            continue;
        };
        let is_call = files[file].source.text()[range.clone()].starts_with(NAME);
        let range = if is_call {
            range.start..range.start + NAME.len()
        } else {
            range
        };
        if found
            .iter()
            .any(|(other, problem)| *other == file && problem.range == range)
        {
            continue;
        }
        found.push((
            file,
            Found {
                check: SourceCheck::FigureWithoutCaption,
                name: NAME.to_owned(),
                range,
                correction: None,
            },
        ));
    }
    found
}

#[cfg(test)]
mod tests {
    use super::super::SourceCheck::{
        FigureWithoutCaption, RepeatedSupplement, RuleWithoutNumber, TypedHeadingNumber,
        TypedReference,
    };
    use super::super::tests::{corrected, places};

    const NONE: [&str; 0] = [];
    const PLATE: &str = "\n#figure(rect(), caption: [Plate]) <plate>\n";

    #[test]
    fn a_reference_gives_the_word_itself() {
        let text = format!("See Figure @plate, fig.~@plate, and Figures @plate.{PLATE}");
        assert_eq!(
            corrected(RepeatedSupplement, &text),
            format!("See @plate, @plate, and @plate.{PLATE}")
        );
    }

    #[test]
    fn a_reference_that_shows_only_a_number_is_correct() {
        for rule in [
            "#set ref(supplement: none)\n",
            "#show ref: it => [3]\n",
            "#set figure(supplement: none)\n",
        ] {
            let text = format!("{rule}See Figure @plate.{PLATE}");
            assert_eq!(places(RepeatedSupplement, &text), NONE, "{rule}");
        }
        let text = format!("See Figure @plate[] and the @plate.{PLATE}");
        assert_eq!(places(RepeatedSupplement, &text), NONE);
    }

    #[test]
    fn a_typed_number_of_a_figure_becomes_a_reference() {
        let text = format!(
            "#set heading(numbering: \"1.1\")\n= Ink <ink>\n\
             See Figure 1, Fig.~1, and Section 1.{PLATE}"
        );
        assert_eq!(
            corrected(TypedReference, &text),
            format!(
                "#set heading(numbering: \"1.1\")\n= Ink <ink>\n\
                 See @plate, @plate, and @ink.{PLATE}"
            )
        );
    }

    #[test]
    fn a_number_of_a_different_work_is_correct() {
        let text = format!(
            "See Figure 7, Figure 1 of Smith, Figure 12, and @doe[Figure 1].{PLATE}\
             #bibliography(bytes(\"doe:\\n  type: book\\n  title: T\\n  author: Doe, J\"))"
        );
        assert_eq!(places(TypedReference, &text), NONE);
    }

    #[test]
    fn a_figure_without_a_caption_moves_the_next_number() {
        let text = format!("#figure(rect()){PLATE}#figure(rect())");
        assert_eq!(places(FigureWithoutCaption, &text), ["figure"]);
    }

    #[test]
    fn a_figure_that_does_not_count_or_has_a_reference_is_correct() {
        for figure in [
            "#figure(rect(), numbering: none)",
            "#figure(table[A])",
            "#figure(rect()) <first>\nSee @first.",
        ] {
            let text = format!("{figure}{PLATE}");
            assert_eq!(places(FigureWithoutCaption, &text), NONE, "{figure}");
        }
    }

    #[test]
    fn a_typed_number_of_a_heading_goes_away() {
        assert_eq!(
            corrected(
                TypedHeadingNumber,
                "#set heading(numbering: \"1.1\")\n= 1. Ink\n== 1.1 Red\n= 2 Paper"
            ),
            "#set heading(numbering: \"1.1\")\n= Ink\n== Red\n= Paper"
        );
    }

    #[test]
    fn a_year_or_a_heading_without_numbers_is_correct() {
        for text in [
            "= 1. Ink\nText.",
            "#set heading(numbering: \"1.1\")\n= 1984 was cold\n= 12 plates",
        ] {
            assert_eq!(places(TypedHeadingNumber, text), NONE, "{text}");
        }
    }

    #[test]
    fn a_rule_that_shows_only_the_text_of_a_heading_loses_the_number() {
        let text = "#set heading(numbering: \"1.\")\n\
                    #show heading: it => text(red, it.body)\n= Ink";
        assert_eq!(places(RuleWithoutNumber, text), ["it.body"]);
    }

    #[test]
    fn a_rule_that_keeps_or_does_not_need_the_number_is_correct() {
        for rule in [
            "#show heading: it => { set text(red); it }",
            "#show heading: it => [#counter(heading).display() #it.body]",
            "#show heading.where(level: 3): it => text(red, it.body)",
        ] {
            let text = format!("#set heading(numbering: \"1.\")\n{rule}\n= Ink");
            assert_eq!(places(RuleWithoutNumber, &text), NONE, "{rule}");
        }
        for text in [
            "#show heading: it => text(red, it.body)\n= Ink",
            "#set heading(numbering: (..n) => if n.pos().len() == 1 [1])\n\
             #show heading.where(level: 2): it => text(red, it.body)\n== Ink",
        ] {
            assert_eq!(places(RuleWithoutNumber, text), NONE, "{text}");
        }
    }
}
