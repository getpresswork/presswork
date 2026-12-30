use std::ops::Range;

use typst::syntax::{LinkedNode, SyntaxKind, ast};

use crate::ide::Analysis;
use crate::outline::SourceRange;

const INLINE: [&str; 8] = [
    "emph",
    "strong",
    "text",
    "smallcaps",
    "underline",
    "highlight",
    "box",
    "smartquote",
];
const BETWEEN: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuotedText {
    pub key: String,
    pub citation: Option<String>,
    pub text: String,
    pub source: SourceRange,
    pub citation_text: String,
    pub citation_source: SourceRange,
}

#[derive(Debug, Clone)]
struct Cite {
    key: String,
    supplement: Option<String>,
    range: Range<usize>,
}

#[derive(Debug)]
enum Atom {
    Letter(char, Range<usize>),
    Straight(Range<usize>),
    Citation(Cite),
    Quotation(String, Option<Cite>, Range<usize>),
    End,
}

impl Atom {
    fn range(&self) -> Option<&Range<usize>> {
        match self {
            Self::Letter(_, range) | Self::Straight(range) | Self::Quotation(_, _, range) => {
                Some(range)
            }
            Self::Citation(cite) => Some(&cite.range),
            Self::End => None,
        }
    }
}

struct Found {
    text: String,
    cite: Cite,
    range: Range<usize>,
}

impl Analysis {
    #[must_use]
    pub fn quotations(&self) -> Vec<QuotedText> {
        let mut quotations = Vec::new();
        for prose in self.prose() {
            for found in quotations_in(&LinkedNode::new(prose.source.root())) {
                let citation_text = prose.source.text()[found.cite.range.clone()].to_owned();
                let (Some(source), Some(citation_source)) = (
                    prose.source_range(found.range),
                    prose.source_range(found.cite.range),
                ) else {
                    continue;
                };
                quotations.push(QuotedText {
                    key: found.cite.key,
                    citation: found.cite.supplement,
                    text: found.text,
                    source,
                    citation_text,
                    citation_source,
                });
            }
        }
        quotations
    }
}

fn quotations_in(root: &LinkedNode<'_>) -> Vec<Found> {
    let mut streams = Vec::new();
    stream(root, &mut streams);
    let mut found: Vec<Found> = streams.iter().flat_map(|atoms| scan(atoms)).collect();
    found.sort_by_key(|found| found.range.start);
    found
}

fn stream(markup: &LinkedNode<'_>, streams: &mut Vec<Vec<Atom>>) {
    let mut atoms = Vec::new();
    inline(markup, &mut atoms, streams);
    streams.push(atoms);
}

fn nested(node: &LinkedNode<'_>, streams: &mut Vec<Vec<Atom>>) {
    for child in node.children() {
        if child.kind() == SyntaxKind::Markup {
            stream(&child, streams);
        } else {
            nested(&child, streams);
        }
    }
}

fn inline(node: &LinkedNode<'_>, atoms: &mut Vec<Atom>, streams: &mut Vec<Vec<Atom>>) {
    for child in node.children() {
        let range = child.range();
        match child.kind() {
            SyntaxKind::Text | SyntaxKind::Link => {
                for (place, letter) in child.leaf_text().char_indices() {
                    let start = range.start + place;
                    atoms.push(Atom::Letter(letter, start..start + letter.len_utf8()));
                }
            }
            SyntaxKind::Space | SyntaxKind::Linebreak => atoms.push(Atom::Letter(' ', range)),
            SyntaxKind::Escape => {
                if let Some(escape) = child.cast::<ast::Escape<'_>>() {
                    atoms.push(Atom::Letter(escape.get(), range));
                }
            }
            SyntaxKind::Shorthand => {
                if let Some(shorthand) = child.cast::<ast::Shorthand<'_>>() {
                    atoms.push(Atom::Letter(shorthand.get(), range));
                }
            }
            SyntaxKind::SmartQuote if child.leaf_text() == "\"" => {
                atoms.push(Atom::Straight(range));
            }
            SyntaxKind::SmartQuote => atoms.push(Atom::Letter('’', range)),
            SyntaxKind::Strong
            | SyntaxKind::Emph
            | SyntaxKind::Markup
            | SyntaxKind::ContentBlock => inline(&child, atoms, streams),
            SyntaxKind::Ref => atoms.extend(reference(&child).map(Atom::Citation)),
            SyntaxKind::FuncCall => call(&child, atoms, streams),
            SyntaxKind::Parbreak => atoms.push(Atom::End),
            SyntaxKind::Heading
            | SyntaxKind::ListItem
            | SyntaxKind::EnumItem
            | SyntaxKind::TermItem => {
                atoms.push(Atom::End);
                nested(&child, streams);
            }
            _ => nested(&child, streams),
        }
    }
}

fn call(node: &LinkedNode<'_>, atoms: &mut Vec<Atom>, streams: &mut Vec<Vec<Atom>>) {
    let name = node
        .children()
        .next()
        .filter(|callee| callee.kind() == SyntaxKind::Ident);
    let arguments = node
        .children()
        .find(|child| child.kind() == SyntaxKind::Args);
    let (Some(name), Some(arguments)) = (name, arguments) else {
        nested(node, streams);
        return;
    };
    match name.leaf_text().as_str() {
        "quote" => atoms.extend(quote(node, &arguments)),
        "cite" => atoms.extend(citation(node, &arguments).map(Atom::Citation)),
        name if INLINE.contains(&name) => {
            for argument in arguments.children() {
                if argument.kind() == SyntaxKind::ContentBlock {
                    inline(&argument, atoms, streams);
                }
            }
        }
        _ => nested(node, streams),
    }
}

fn quote(node: &LinkedNode<'_>, arguments: &LinkedNode<'_>) -> Option<Atom> {
    let body = arguments
        .children()
        .rfind(|argument| matches!(argument.kind(), SyntaxKind::Str | SyntaxKind::ContentBlock))?;
    let inside = atoms_of(&body);
    let attribution = named(arguments, "attribution").and_then(|value| {
        if value.kind() == SyntaxKind::Label {
            return cite_of_label(&value, value.range());
        }
        first_citation(&atoms_of(&value))
    });
    Some(Atom::Quotation(
        text_of(&body, &inside),
        attribution.or_else(|| first_citation(&inside)),
        node.range(),
    ))
}

fn citation(node: &LinkedNode<'_>, arguments: &LinkedNode<'_>) -> Option<Cite> {
    let label = arguments
        .children()
        .find(|argument| argument.kind() == SyntaxKind::Label)?;
    let supplement = named(arguments, "supplement")
        .map(|value| text_of(&value, &atoms_of(&value)))
        .filter(|text| !text.is_empty());
    Some(Cite {
        supplement,
        ..cite_of_label(&label, node.range())?
    })
}

fn cite_of_label(label: &LinkedNode<'_>, range: Range<usize>) -> Option<Cite> {
    let label = label.cast::<ast::Label<'_>>()?;
    Some(Cite {
        key: label.get().to_owned(),
        supplement: None,
        range,
    })
}

fn reference(node: &LinkedNode<'_>) -> Option<Cite> {
    let reference = node.cast::<ast::Ref<'_>>()?;
    let supplement = node
        .children()
        .find(|child| child.kind() == SyntaxKind::ContentBlock)
        .map(|block| plain_text(&atoms_of(&block)))
        .filter(|text| !text.is_empty());
    Some(Cite {
        key: reference.target().to_owned(),
        supplement,
        range: node.range(),
    })
}

fn named<'a>(arguments: &LinkedNode<'a>, name: &str) -> Option<LinkedNode<'a>> {
    let argument = arguments.children().find(|argument| {
        argument.kind() == SyntaxKind::Named
            && argument
                .children()
                .next()
                .is_some_and(|key| key.leaf_text() == name)
    })?;
    argument.children().next_back()
}

fn atoms_of(node: &LinkedNode<'_>) -> Vec<Atom> {
    let mut atoms = Vec::new();
    inline(node, &mut atoms, &mut Vec::new());
    atoms
}

fn first_citation(atoms: &[Atom]) -> Option<Cite> {
    atoms.iter().find_map(|atom| match atom {
        Atom::Citation(cite) => Some(cite.clone()),
        _ => None,
    })
}

fn text_of(node: &LinkedNode<'_>, atoms: &[Atom]) -> String {
    node.cast::<ast::Str<'_>>()
        .map_or_else(|| plain_text(atoms), |text| tidy(&text.get()))
}

fn plain_text(atoms: &[Atom]) -> String {
    let mut text = String::new();
    for atom in atoms {
        match atom {
            Atom::Letter(letter, _) => text.push(*letter),
            Atom::Straight(_) => text.push('"'),
            Atom::Quotation(quoted, ..) => text.push_str(quoted),
            Atom::End => text.push(' '),
            Atom::Citation(_) => {}
        }
    }
    tidy(&text)
}

fn tidy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn scan(atoms: &[Atom]) -> Vec<Found> {
    let mut found = Vec::new();
    let mut place = 0;
    while let Some(atom) = atoms.get(place) {
        let rest = &atoms[place + 1..];
        place += 1;
        if let Atom::Quotation(text, cite, range) = atom {
            if let Some(cite) = cite.clone().or_else(|| citation_after(rest)) {
                add(&mut found, text.clone(), cite, range.clone());
            }
            continue;
        }
        let Some(length) = closing(atom, rest) else {
            continue;
        };
        place += length + 1;
        let range = atom.range().zip(rest[length].range());
        if let (Some((start, end)), Some(cite)) = (range, citation_after(&rest[length + 1..])) {
            let text = plain_text(&rest[..length]);
            add(&mut found, text, cite, start.start..end.end);
        }
    }
    found
}

fn add(found: &mut Vec<Found>, text: String, cite: Cite, range: Range<usize>) {
    if text.chars().any(char::is_alphanumeric) {
        found.push(Found { text, cite, range });
    }
}

fn closing(opening: &Atom, atoms: &[Atom]) -> Option<usize> {
    let closes = |atom: &Atom| match (opening, atom) {
        (Atom::Straight(_), Atom::Straight(_)) => true,
        (Atom::Letter(open, _), Atom::Letter(close, _)) => matches!(
            (open, close),
            ('“', '”') | ('„', '“' | '”') | ('«', '»') | ('»', '«')
        ),
        _ => false,
    };
    atoms
        .iter()
        .take_while(|atom| !matches!(atom, Atom::End))
        .position(closes)
}

fn citation_after(atoms: &[Atom]) -> Option<Cite> {
    for atom in atoms.iter().take(BETWEEN) {
        match atom {
            Atom::Citation(cite) => return Some(cite.clone()),
            Atom::Letter(letter, _) if letter.is_whitespace() || ".,;:!?()–—".contains(*letter) =>
                {}
            _ => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    use typst::foundations::Datetime;

    use super::*;
    use crate::fonts::Fonts;
    use crate::job::analyze;
    use crate::world::World;

    fn quotations(files: &[(&str, &str)]) -> Vec<QuotedText> {
        let folder = tempfile::tempdir().unwrap();
        for (path, text) in files {
            std::fs::write(folder.path().join(path), text).unwrap();
        }
        std::fs::write(
            folder.path().join("library.yml"),
            "moxon:\n  type: book\n  title: Mechanick Exercises\n  author: Moxon, Joseph\n  \
             date: 1683\n",
        )
        .unwrap();
        let world = Mutex::new(World::open(
            Arc::new(Fonts::embedded()),
            Datetime::from_ymd(2026, 11, 20),
            folder.path().to_path_buf(),
            Path::new("main.typ"),
        ));
        analyze(&world, files[0].1).analysis.unwrap().quotations()
    }

    fn found(text: &str) -> Vec<(String, Option<String>)> {
        let text = format!("{text}\n\n#bibliography(\"library.yml\")\n");
        quotations(&[("main.typ", &text)])
            .into_iter()
            .map(|quotation| {
                assert_eq!(quotation.key, "moxon");
                (quotation.text, quotation.citation)
            })
            .collect()
    }

    fn one(text: &str, citation: Option<&str>) -> Vec<(String, Option<String>)> {
        vec![(text.to_owned(), citation.map(str::to_owned))]
    }

    #[test]
    fn text_in_quotation_marks_before_a_citation_is_a_quotation() {
        for (source, citation) in [
            ("He writes \"Good paper\" @moxon[p. 12].", Some("p. 12")),
            ("He writes “Good paper” @moxon[p. 12].", Some("p. 12")),
            ("Er schreibt „Good paper“ (@moxon[S. 12]).", Some("S. 12")),
            ("Il écrit «~Good paper~» @moxon.", None),
            (
                "He writes \"Good paper.\" @moxon[pp. 12--13]",
                Some("pp. 12–13"),
            ),
            ("He writes \"Good _paper_\", @moxon.", None),
            (
                "He writes \"Good paper\" #cite(<moxon>, supplement: [p. 12]).",
                Some("p. 12"),
            ),
        ] {
            let quoted: Vec<_> = found(source)
                .into_iter()
                .map(|(text, citation)| (text.trim_end_matches('.').to_owned(), citation))
                .collect();
            assert_eq!(quoted, one("Good paper", citation), "{source}");
        }
    }

    #[test]
    fn a_quote_element_takes_its_attribution_or_the_citation_after_it() {
        for source in [
            "#quote(\"Good \\\"paper\\\"\") @moxon[p. 12]",
            "#quote[Good \"paper\"] @moxon[p. 12]",
            "#quote(block: true, attribution: [Moxon, @moxon[p. 12]])[Good \"paper\"]",
            "#quote(block: true)[Good \"paper\" @moxon[p. 12]]",
        ] {
            assert_eq!(
                found(source),
                one("Good \"paper\"", Some("p. 12")),
                "{source}"
            );
        }
        assert_eq!(
            found("#quote(block: true, attribution: <moxon>)[Good paper]"),
            one("Good paper", None)
        );
    }

    #[test]
    fn quotation_marks_without_a_citation_are_not_quotations() {
        for source in [
            "The \"good\" paper costs more, as @moxon writes.",
            "The \"good\n\npaper\" @moxon",
            "The paper of @moxon is \"good\".",
            "`\"good\"` @moxon",
        ] {
            assert_eq!(found(source), [], "{source}");
        }
    }

    #[test]
    fn quotations_in_notes_lists_and_emphasis_are_found() {
        assert_eq!(
            found("Text.#footnote[See \"Good paper\" @moxon[p. 1].]\n- \"Good ink\" @moxon[p. 2]"),
            [
                ("Good paper".to_owned(), Some("p. 1".to_owned())),
                ("Good ink".to_owned(), Some("p. 2".to_owned())),
            ]
        );
        assert_eq!(
            found("_He writes \"Good #emph[old] paper\" @moxon[p. 1]_"),
            one("Good old paper", Some("p. 1"))
        );
    }

    #[test]
    fn a_quotation_knows_its_place_and_the_place_of_its_citation() {
        let main = "#include \"one.typ\"\n#bibliography(\"library.yml\")\n";
        let chapter = "He writes \"Good\n paper\" @moxon[p. 12].";

        let found = quotations(&[("main.typ", main), ("one.typ", chapter)]);

        assert_eq!(found.len(), 1);
        assert_eq!(found[0].text, "Good paper");
        assert_eq!(
            found[0].source,
            SourceRange::File(PathBuf::from("one.typ"), 10..23)
        );
        assert_eq!(&chapter[10..23], "\"Good\n paper\"");
        assert_eq!(
            found[0].citation_source,
            SourceRange::File(PathBuf::from("one.typ"), 24..37)
        );
        assert_eq!(&chapter[24..37], "@moxon[p. 12]");
        assert_eq!(found[0].citation_text, "@moxon[p. 12]");
    }
}
