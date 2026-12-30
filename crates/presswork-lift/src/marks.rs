//! The marks in the text of a cell, such as `<i>`.

use presswork_typst::markup_text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Bold,
    Italic,
    SmallCapitals,
    Raised,
    Lowered,
}

impl Mark {
    const ALL: [(&'static str, Self); 5] = [
        ("b", Self::Bold),
        ("i", Self::Italic),
        ("sc", Self::SmallCapitals),
        ("sup", Self::Raised),
        ("sub", Self::Lowered),
    ];

    fn function(self) -> &'static str {
        match self {
            Self::Bold => "strong",
            Self::Italic => "emph",
            Self::SmallCapitals => "smallcaps",
            Self::Raised => "super",
            Self::Lowered => "sub",
        }
    }
}

enum Part<'a> {
    Text(&'a str),
    Start(Mark),
    End(Mark),
}

/// Splits the text at its marks. All other angle brackets are text.
fn parts(text: &str) -> Vec<Part<'_>> {
    let mut parts = Vec::new();
    let (mut start, mut at) = (0, 0);
    while let Some(found) = text[at..].find('<') {
        let open = at + found;
        at = open + 1;
        let Some(length) = text[at..].find('>') else {
            break;
        };
        let name = &text[at..at + length];
        let (name, is_end) = match name.strip_prefix('/') {
            Some(name) => (name, true),
            None => (name, false),
        };
        let known = Mark::ALL.into_iter().find(|(known, _)| *known == name);
        let Some((_, mark)) = known else {
            continue;
        };
        if start < open {
            parts.push(Part::Text(&text[start..open]));
        }
        parts.push(if is_end {
            Part::End(mark)
        } else {
            Part::Start(mark)
        });
        at += length + 1;
        start = at;
    }
    if start < text.len() {
        parts.push(Part::Text(&text[start..]));
    }
    parts
}

/// The text without its marks.
#[must_use]
pub fn plain(text: &str) -> String {
    let texts = parts(text).into_iter().filter_map(|part| match part {
        Part::Text(text) => Some(text),
        _ => None,
    });
    texts.collect()
}

/// The text as Typst markup. A mark without its end goes to the end of the text.
pub(crate) fn markup(text: &str) -> String {
    let mut markup = String::new();
    let mut open: Vec<Mark> = Vec::new();
    for part in parts(text.trim()) {
        match part {
            Part::Text(text) => markup.push_str(&markup_text(text)),
            Part::Start(mark) if !open.contains(&mark) => {
                markup.push('#');
                markup.push_str(mark.function());
                markup.push('[');
                open.push(mark);
            }
            Part::End(mark) if open.last() == Some(&mark) => {
                markup.push(']');
                open.pop();
            }
            Part::Start(_) | Part::End(_) => {}
        }
    }
    markup.extend(open.iter().map(|_| ']'));
    markup
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_become_functions_of_typst() {
        for (text, code) in [
            ("Paper weight", "Paper weight"),
            ("<b>Total</b>", "#strong[Total]"),
            ("90 g/m<sup>2</sup>", "90 g/m#super[2]"),
            (
                "<i>Field <b>Notes</b></i> a",
                "#emph[Field #strong[Notes]] a",
            ),
            ("<sc>Ann</sc>, H<sub>2</sub>O", "#smallcaps[Ann], H#sub[2]O"),
            ("$5 & #3", "\\$5 & \\#3"),
            ("a < b > c <u>d</u>", "a \\< b \\> c \\<u\\>d\\</u\\>"),
            ("<i>open", "#emph[open]"),
            ("closed</i>", "closed"),
            ("<b><i>mixed</b> up</i>", "#strong[#emph[mixed up]]"),
            ("<b><b>twice</b></b>", "#strong[twice]"),
            ("", ""),
        ] {
            assert_eq!(markup(text), code);
        }
    }

    #[test]
    fn the_plain_text_has_no_marks() {
        assert_eq!(plain("<i>m</i><sup>2</sup> < 3 <u>"), "m2 < 3 <u>");
        assert_eq!(plain("no end <"), "no end <");
    }
}
