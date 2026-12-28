use std::ops::Range;

use typst::syntax::ast;
use typst::syntax::{LinkedNode, Side, Source, SyntaxKind};

use super::{Found, SourceCheck};

/// The words that start with an apostrophe in English.
const SHORT_WORDS: [&str; 6] = ["tis", "twas", "em", "til", "cause", "n"];
const UNITS: [&str; 26] = [
    "mm", "cm", "m", "km", "µm", "nm", "mg", "g", "kg", "ml", "Hz", "kHz", "MHz", "GHz", "kW",
    "kWh", "KB", "MB", "GB", "TB", "dpi", "ppi", "pt", "px", "km/h", "mph",
];
/// The end of a line of a paragraph is near this length in most files.
const LONG_LINE: usize = 40;
/// The marks of a comment that is a note of the writer.
const NOTES: [&str; 4] = ["TODO", "FIXME", "NOTE", "XXX"];
const LAST_MONTH: u32 = 12;

/// One node of a text and the nodes next to it, also the spaces.
struct Place<'a, 'n> {
    before: &'n [LinkedNode<'a>],
    node: &'n LinkedNode<'a>,
    after: &'n [LinkedNode<'a>],
}

impl<'a> Place<'a, '_> {
    fn text_before(&self) -> Option<&str> {
        self.before.last().and_then(text_of)
    }

    fn text_after(&self) -> Option<&str> {
        self.after.first().and_then(text_of)
    }

    fn starts(&self) -> bool {
        self.before
            .last()
            .is_none_or(|before| matches!(before.kind(), SyntaxKind::Space | SyntaxKind::Parbreak))
    }

    /// The source of the node.
    fn source(&self) -> String {
        self.node.get().full_text().to_string()
    }

    fn found(&self, check: SourceCheck, name: &str, correction: String) -> Found {
        Found {
            check,
            name: name.to_owned(),
            range: self.node.range(),
            correction: Some(correction),
        }
    }

    /// The nearest node that is not a space in the same line.
    fn in_line<'s>(
        mut nodes: impl Iterator<Item = &'s LinkedNode<'a>>,
    ) -> Option<&'s LinkedNode<'a>>
    where
        'a: 's,
    {
        let first = nodes.next()?;
        if first.kind() == SyntaxKind::Space && !first.leaf_text().contains('\n') {
            return nodes.next();
        }
        Some(first)
    }
}

/// Finds the characters that the markup of Typst reads in a way that a writer
/// does not expect. `nodes` are all the parts of one text.
pub(super) fn check(nodes: &[LinkedNode<'_>], in_item: bool, found: &mut Vec<Found>) {
    for (index, node) in nodes.iter().enumerate() {
        let place = Place {
            before: &nodes[..index],
            node,
            after: &nodes[index + 1..],
        };
        match node.kind() {
            SyntaxKind::Int | SyntaxKind::Float => found.extend(number(&place)),
            SyntaxKind::Shorthand => found.extend(tilde(&place)),
            SyntaxKind::Equation => found.extend(money(&place)),
            SyntaxKind::Strong | SyntaxKind::Emph => found.extend(marks(&place)),
            SyntaxKind::LineComment | SyntaxKind::BlockComment => found.extend(comment(&place)),
            SyntaxKind::ListItem | SyntaxKind::EnumItem | SyntaxKind::TermItem if !in_item => {
                found.extend(item(&place));
            }
            SyntaxKind::SmartQuote => found.extend(apostrophe(&place)),
            SyntaxKind::Text => {
                found.extend(dash(&place));
                found.extend(units(node));
            }
            _ => {}
        }
    }
}

/// Whether a label stands between two words of a sentence. The document shows
/// nothing there.
pub(super) fn is_label_in_text(label: &LinkedNode<'_>) -> bool {
    let Some(parent) = label.parent() else {
        return false;
    };
    let nodes: Vec<LinkedNode<'_>> = parent.children().collect();
    let Some(index) = nodes.iter().position(|node| node.range() == label.range()) else {
        return false;
    };
    let before = Place::in_line(nodes[..index].iter().rev());
    let after = Place::in_line(nodes[index + 1..].iter());
    before.is_some_and(|node| text_of(node).is_some())
        && after.is_some_and(|node| text_of(node).is_some_and(starts_with_letter))
}

/// Finds the strings that become a text of the document. Typst does not change
/// the quotation marks and the hyphens in them.
pub(super) fn check_call(node: &LinkedNode<'_>, found: &mut Vec<Found>) {
    let Some(call) = node.cast::<ast::FuncCall<'_>>() else {
        return;
    };
    let name = match call.callee() {
        ast::Expr::Ident(name) => name.as_str(),
        _ => "",
    };
    let takes_text = matches!(
        name,
        "heading" | "strong" | "emph" | "footnote" | "quote" | "smallcaps" | "highlight"
    );
    for argument in call.args().items() {
        let value = match argument {
            ast::Arg::Pos(value) if takes_text => value,
            ast::Arg::Named(named) if is_text_argument(name, named.name().as_str()) => named.expr(),
            _ => continue,
        };
        let ast::Expr::Str(string) = value else {
            continue;
        };
        let text = string.get();
        if !["'", "\"", "--", "..."]
            .iter()
            .any(|sign| text.contains(sign))
        {
            continue;
        }
        if let Some(place) = node.find(ast::AstNode::span(string)) {
            found.push(Found {
                check: SourceCheck::QuotesInString,
                name: text.to_string(),
                range: place.range(),
                correction: as_content(&text),
            });
        }
    }
}

fn is_text_argument(function: &str, argument: &str) -> bool {
    match argument {
        "caption" => true,
        "attribution" => function == "quote",
        "title" => matches!(function, "outline" | "bibliography"),
        _ => false,
    }
}

/// The text of a string as content in square brackets.
fn as_content(text: &str) -> Option<String> {
    // Typst makes a link of an address in content.
    if text.contains("://") || text.contains('\n') {
        return None;
    }
    let mut content = String::from("[");
    for (index, character) in text.char_indices() {
        let is_sign = "\\*_#$@<>`[]~".contains(character)
            || (index == 0 && "-+=/".contains(character))
            || text[index..].starts_with("//")
            || text[index..].starts_with("/*");
        if is_sign {
            content.push('\\');
        }
        content.push(character);
    }
    content.push(']');
    Some(content)
}

fn text_of<'n>(node: &'n LinkedNode<'_>) -> Option<&'n str> {
    (node.kind() == SyntaxKind::Text).then(|| node.leaf_text().as_str())
}

fn starts_with_letter(text: &str) -> bool {
    text.starts_with(char::is_alphanumeric)
}

fn starts_with_digit(text: &str) -> bool {
    text.starts_with(|character: char| character.is_ascii_digit())
}

/// `#1` shows only 1.
fn number(place: &Place<'_, '_>) -> Option<Found> {
    let hash = place
        .before
        .last()
        .filter(|node| node.kind() == SyntaxKind::Hash)?;
    let source = place.source();
    let mut found = place.found(SourceCheck::LostCharacter, "#", format!("\\#{source}"));
    found.range.start = hash.range().start;
    Some(found)
}

/// `~50` shows a space before 50.
fn tilde(place: &Place<'_, '_>) -> Option<Found> {
    let after = place.text_after()?;
    let opens = place
        .text_before()
        .is_some_and(|text| text.ends_with(['(', '–', '—']));
    if place.source() != "~" || !starts_with_digit(after) || !(place.starts() || opens) {
        return None;
    }
    let digits = after
        .find(|character: char| !character.is_ascii_digit())
        .unwrap_or(after.len());
    let number = &after[..digits];
    let mut found = place.found(SourceCheck::LostCharacter, "~", format!("\\~{number}"));
    found.range.end += digits;
    Some(found)
}

/// Whether a place is in a formula that is the text between two prices.
pub(crate) fn is_in_price(source: &Source, place: &Range<usize>) -> bool {
    let root = LinkedNode::new(source.root());
    let mut node = root.leaf_at(place.start, Side::After);
    while let Some(inner) = node {
        node = inner.parent().cloned();
        let Some(outer) = node
            .as_ref()
            .filter(|_| inner.kind() == SyntaxKind::Equation)
        else {
            continue;
        };
        let nodes: Vec<LinkedNode<'_>> = outer.children().collect();
        return nodes
            .iter()
            .position(|node| node.range() == inner.range())
            .is_some_and(|index| {
                money(&Place {
                    before: &nodes[..index],
                    node: &nodes[index],
                    after: &nodes[index + 1..],
                })
                .is_some()
            });
    }
    false
}

/// `$5 or $10` shows a formula.
fn money(place: &Place<'_, '_>) -> Option<Found> {
    let source = place.source();
    let inner = source.strip_prefix('$')?.strip_suffix('$')?;
    let ends_open = inner.ends_with(|last: char| last.is_whitespace() || "-–/(".contains(last));
    if !starts_with_digit(inner) || !ends_open || !place.text_after().is_some_and(starts_with_digit)
    {
        return None;
    }
    Some(place.found(SourceCheck::LostCharacter, "$", format!("\\${inner}\\$")))
}

/// `5 * 3 * 2` shows a strong 3 without the stars.
fn marks(place: &Place<'_, '_>) -> Option<Found> {
    let source = place.source();
    let mut characters = source.chars();
    let (mark, _) = (characters.next()?, characters.next_back()?);
    let inner = characters.as_str();
    if !inner.starts_with(' ') || !inner.ends_with(' ') || inner.trim().is_empty() {
        return None;
    }
    let correction = format!("\\{mark}{inner}\\{mark}");
    Some(place.found(SourceCheck::LostCharacter, &mark.to_string(), correction))
}

/// `books//ink` does not show the text after the signs.
fn comment(place: &Place<'_, '_>) -> Option<Found> {
    let source = place.source();
    let (sign, text) = source.split_at_checked(2)?;
    let is_lost = if sign == "/*" {
        let folder = place.text_before().is_some_and(|text| !text.is_empty());
        !source.ends_with("*/") || (folder && text.starts_with('.'))
    } else {
        starts_with_letter(text)
            && !NOTES.iter().any(|note| text.starts_with(note))
            && place
                .text_before()
                .is_some_and(|before| before.ends_with(|last: char| last.is_alphanumeric()))
    };
    if !is_lost {
        return None;
    }
    let mut found = place.found(
        SourceCheck::CommentInText,
        sign,
        format!("/\\{}", &sign[1..]),
    );
    found.range.end = found.range.start + sign.len();
    Some(found)
}

/// A line of a paragraph that starts with `1984.` or `-` becomes a list item.
fn item(place: &Place<'_, '_>) -> Option<Found> {
    let [.., text, space] = place.before else {
        return None;
    };
    let line = text_of(text)?;
    if space.kind() != SyntaxKind::Space {
        return None;
    }
    let source = place.source();
    let marker = place
        .node
        .children()
        .next()
        .map(|marker| marker.leaf_text().to_string())?;
    let number = marker.trim_end_matches('.').parse::<u64>().ok();
    let by_accident = if let Some(number) = number {
        number > 1 && !line.ends_with(':')
    } else {
        let is_alone = !place
            .after
            .iter()
            .find(|node| !matches!(node.kind(), SyntaxKind::Space | SyntaxKind::Parbreak))
            .is_some_and(|next| next.kind() == place.node.kind());
        let goes_on = line.ends_with(|last: char| last.is_alphanumeric() || last == ',');
        is_alone && goes_on && (line.chars().count() >= LONG_LINE || source[1..].contains(" - "))
    };
    if !by_accident {
        return None;
    }
    let correction = marker
        .strip_suffix('.')
        .map_or_else(|| format!("\\{marker}"), |number| format!("{number}\\."));
    let mut found = place.found(SourceCheck::AccidentalList, &marker, correction);
    found.range.end = found.range.start + marker.len();
    Some(found)
}

/// Typst shows the first sign of `'90s` as an opening quotation mark.
fn apostrophe(place: &Place<'_, '_>) -> Option<Found> {
    if place.source() != "'" || !place.starts() {
        return None;
    }
    let text = place.text_after()?;
    let word = text
        .find(|character: char| !character.is_alphanumeric())
        .map_or(text, |end| &text[..end]);
    if word == "n"
        && place
            .after
            .get(1)
            .is_some_and(|node| node.leaf_text() == "'")
    {
        let mut found = place.found(SourceCheck::ApostropheAtStart, "'n'", "’n’".to_owned());
        found.range.end = place.after[1].range().end;
        return Some(found);
    }
    let digits = word.trim_end_matches('s');
    let is_year = digits.len() == 2 && digits.chars().all(|digit| digit.is_ascii_digit());
    let is_short = SHORT_WORDS.contains(&word) && word != "n";
    if !(is_year || is_short) || has_closing_mark(place.after) {
        return None;
    }
    Some(place.found(
        SourceCheck::ApostropheAtStart,
        &format!("'{word}"),
        "’".to_owned(),
    ))
}

/// Whether a quotation in single marks can end after this place.
fn has_closing_mark(after: &[LinkedNode<'_>]) -> bool {
    after
        .windows(3)
        .take_while(|nodes| nodes[0].kind() != SyntaxKind::Parbreak)
        .any(|nodes| {
            nodes[1].kind() == SyntaxKind::SmartQuote
                && nodes[1].leaf_text() == "'"
                && !nodes[0].kind().is_trivia()
                && text_of(&nodes[0]) != Some("n")
                && !text_of(&nodes[2]).is_some_and(starts_with_letter)
        })
        || after
            .last()
            .is_some_and(|node| node.kind() == SyntaxKind::SmartQuote && node.leaf_text() == "'")
}

/// A hyphen between two years, or between two parts of a sentence.
fn dash(place: &Place<'_, '_>) -> Vec<Found> {
    let text = place.node.leaf_text().as_str();
    let start = place.node.range().start;
    let hyphen = |at: usize| Found {
        check: SourceCheck::HyphenAsDash,
        name: "-".to_owned(),
        range: start + at..start + at + 1,
        correction: Some("--".to_owned()),
    };
    if text == "-" {
        let [.., word, before] = place.before else {
            return Vec::new();
        };
        let [after, next, ..] = place.after else {
            return Vec::new();
        };
        let is_line = |node: &LinkedNode<'_>| node.kind() == SyntaxKind::Space;
        let is_difference = text_of(word)
            .is_some_and(|word| word.ends_with(|last: char| last.is_ascii_digit()))
            && text_of(next).is_some_and(starts_with_digit);
        if is_line(before) && is_line(after) && !before.leaf_text().contains('\n') && !is_difference
        {
            return vec![hyphen(0)];
        }
        return Vec::new();
    }
    words(text)
        .filter_map(|(at, word)| {
            let (from, to) = word.split_once('-')?;
            is_range(from, to).then(|| hyphen(at + from.len()))
        })
        .collect()
}

fn is_range(from: &str, to: &str) -> bool {
    let number = |text: &str| {
        let is_number = (1..=4).contains(&text.len())
            && text.chars().all(|character| character.is_ascii_digit());
        is_number.then(|| text.parse::<u32>().ok()).flatten()
    };
    let (Some(first), Some(last)) = (number(from), number(to)) else {
        return false;
    };
    let is_month = from.len() == 4 && to.len() == 2 && last <= LAST_MONTH;
    (first < last || to.len() < from.len()) && !is_month
}

/// Each word with its place, without the signs around it.
fn words(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let signs = |character: char| !character.is_alphanumeric();
    let mut from = 0;
    text.split(' ').map(move |part| {
        let start = from + part.len() - part.trim_start_matches(signs).len();
        from += part.len() + 1;
        (start, part.trim_matches(signs))
    })
}

/// A line can end between a number and its unit.
fn units(node: &LinkedNode<'_>) -> Vec<Found> {
    let text = node.leaf_text().as_str();
    let start = node.range().start;
    let words: Vec<(usize, &str)> = words(text).collect();
    words
        .windows(2)
        .filter(|pair| {
            let [(at, number), (unit_at, unit)] = pair else {
                return false;
            };
            starts_with_digit(number)
                && number.ends_with(|last: char| last.is_ascii_digit())
                && UNITS.contains(unit)
                && at + number.len() + 1 == *unit_at
        })
        .map(|pair| {
            let (at, number) = pair[0];
            let space = start + at + number.len();
            Found {
                check: SourceCheck::SpaceBeforeUnit,
                name: format!("{number} {}", pair[1].1),
                range: space - number.len()..space + 1 + pair[1].1.len(),
                correction: Some(format!("{number}~{}", pair[1].1)),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::SourceCheck::{
        AccidentalList, ApostropheAtStart, CommentInText, HyphenAsDash, LostCharacter, LostLabel,
        QuotesInString, SpaceBeforeUnit,
    };
    use super::super::tests::{corrected, places};

    const NONE: [&str; 0] = [];

    #[test]
    fn the_characters_that_the_page_does_not_show_get_a_backslash() {
        for (text, expected) in [
            ("We are #1 in print.", r"We are \#1 in print."),
            ("It took ~50 years.", r"It took \~50 years."),
            ("Some (~50) years.", r"Some (\~50) years."),
            ("It costs $5 or $10 today.", r"It costs \$5 or \$10 today."),
            ("It costs $5-$10 today.", r"It costs \$5-\$10 today."),
            ("Use 5 * 3 * 2 plates.", r"Use 5 \* 3 \* 2 plates."),
            ("Use a _ b _ c.", r"Use a \_ b \_ c."),
        ] {
            assert_eq!(corrected(LostCharacter, text), expected);
            assert_eq!(places(LostCharacter, expected), NONE, "{expected}");
        }
    }

    #[test]
    fn markup_that_a_writer_wants_is_correct() {
        let text = "#let n = 3\n#n and *strong* and _ink_ and 10~cm and $x^2$ or $5 x$ 7.\n\
                    #(1 + 2) and `#1 ~50 $5 or $10`";
        assert_eq!(places(LostCharacter, text), NONE);
    }

    #[test]
    fn a_label_between_two_words_is_lost() {
        assert_eq!(
            corrected(LostLabel, "Write to <author> and wait."),
            r"Write to \<author> and wait."
        );
    }

    #[test]
    fn a_label_at_the_end_or_with_a_use_is_correct() {
        let text = "Write to <author> and wait. #link(<author>)[Here]\n\n\
                    The end of a paragraph. <end>\n\n= One <one>\nText";
        assert_eq!(places(LostLabel, text), NONE);
    }

    #[test]
    fn two_slashes_in_a_word_start_a_comment() {
        assert_eq!(
            corrected(CommentInText, "The path is books//ink and more."),
            r"The path is books/\/ink and more."
        );
        assert_eq!(
            corrected(CommentInText, "All types/*.pdf files.\n\nMore."),
            "All types/\\*.pdf files.\n\nMore."
        );
    }

    #[test]
    fn a_comment_of_the_writer_is_correct() {
        let text = "Ink. // The first part\nInk//TODO more\nPress/* the old one */ and\n\
                    https://a.org//b\n// All of it";
        assert_eq!(places(CommentInText, text), NONE);
    }

    #[test]
    fn a_line_of_a_paragraph_does_not_become_a_list() {
        for (text, expected) in [
            (
                "He was born in\n1984. It was cold.",
                "He was born in\n1984\\. It was cold.",
            ),
            (
                "The two parts\n- ink and paper - are here.",
                "The two parts\n\\- ink and paper - are here.",
            ),
            (
                "The text of this long line goes on and on and\n+ then stops.",
                "The text of this long line goes on and on and\n\\+ then stops.",
            ),
        ] {
            assert_eq!(corrected(AccidentalList, text), expected);
        }
    }

    #[test]
    fn a_list_is_correct() {
        let text = "Bring these things with you to the first lecture\n- ink\n- paper\n\n\
                    Then do this:\n2. Print\n\n- One\n  - Two\n\n1. A\n2. B\n\nText.\n- One";
        assert_eq!(places(AccidentalList, text), NONE);
    }

    #[test]
    fn a_caption_in_a_string_gets_square_brackets() {
        let text = r#"#figure(rect(), caption: "The author's \"plate\" -- #1")
#heading("It's *new*")"#;
        assert_eq!(
            corrected(QuotesInString, text),
            r#"#figure(rect(), caption: [The author's "plate" -- \#1])
#heading([It's \*new\*])"#
        );
    }

    #[test]
    fn a_string_without_signs_or_for_a_function_is_correct() {
        let text = "#figure(rect(), caption: \"Plate\")\n#text(\"it's\")\n\
                    #set document(title: \"The author's plate\")";
        assert_eq!(places(QuotesInString, text), NONE);
    }

    #[test]
    fn an_apostrophe_at_the_start_of_a_word_is_not_a_quotation_mark() {
        assert_eq!(
            corrected(
                ApostropheAtStart,
                "The '90s and rock 'n' roll. 'tis so in '68."
            ),
            "The ’90s and rock ’n’ roll. ’tis so in ’68."
        );
    }

    #[test]
    fn a_quotation_in_single_marks_is_correct() {
        let text = "He said 'ink' and '90 plates' and 'tis the season' to them.";
        assert_eq!(places(ApostropheAtStart, text), NONE);
    }

    #[test]
    fn a_hyphen_between_years_or_parts_becomes_a_dash() {
        assert_eq!(
            corrected(
                HyphenAsDash,
                "From 1990-1995 and pages 10-20, the ink - it was old - dried."
            ),
            "From 1990--1995 and pages 10--20, the ink -- it was old -- dried."
        );
    }

    #[test]
    fn a_hyphen_in_a_date_or_a_word_is_correct() {
        let text = "On 2026-12-24 and in 2026-12, a well-known COVID-19 test, 5 - 3, a 3-2 \
                    win, and 978-0-306.";
        assert_eq!(places(HyphenAsDash, text), NONE);
    }

    #[test]
    fn a_unit_stays_with_its_number() {
        assert_eq!(
            corrected(SpaceBeforeUnit, "A page of 148 mm, 2.5 kg, and 3 plates."),
            "A page of 148~mm, 2.5~kg, and 3 plates."
        );
    }
}
