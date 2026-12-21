use std::ops::Range;
use std::path::Path;

use presswork_editor::{Editor, Highlighter, Role};

pub(crate) const FILE: &str = "library.yml";
const FUNCTION: &str = "bibliography";

#[cfg(test)]
const TEXT_IDS: [&str; 4] = [
    "library-cite-needs-document",
    "library-cite-no-work",
    "library-cite-unreadable",
    "library-cite-add-file",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Call {
    Missing,
    Complete,
    Add(Range<usize>, String),
    Unknown,
}

#[derive(Debug, Clone, Copy)]
struct Token<'a> {
    text: &'a str,
    start: usize,
    role: Option<Role>,
}

impl Token<'_> {
    fn is_mark(&self, mark: &str) -> bool {
        self.role == Some(Role::Operator) && self.text == mark
    }

    fn is_keyword(&self, word: &str) -> bool {
        self.role == Some(Role::Keyword) && self.text.trim_start_matches('#') == word
    }

    fn names_function(&self) -> bool {
        self.role == Some(Role::Function) && self.text.trim_start_matches('#') == FUNCTION
    }

    fn literal(&self) -> Option<&str> {
        if self.role != Some(Role::String) {
            return None;
        }
        self.text.strip_prefix('"')?.strip_suffix('"')
    }

    fn end(&self) -> usize {
        self.start + self.text.len()
    }
}

pub(crate) fn call_in(text: &str, file: &Path) -> Call {
    let tokens = tokens(text);
    let mut found = Call::Missing;
    for (index, token) in tokens.iter().enumerate() {
        let defines = index
            .checked_sub(1)
            .and_then(|before| tokens.get(before))
            .is_some_and(|before| before.is_keyword("set") || before.is_keyword("let"));
        let calls =
            token.names_function() && tokens.get(index + 1).is_some_and(|next| next.is_mark("("));
        if defines || !calls {
            continue;
        }
        let call = read_call(&tokens[index + 2..], file);
        if call == Call::Complete {
            return call;
        }
        if found == Call::Missing {
            found = call;
        }
    }
    found
}

pub(crate) fn new_call(file: &Path) -> String {
    format!("\n#{FUNCTION}(\"{}\")\n", path_from(file))
}

fn path_from(file: &Path) -> String {
    let folders = file.components().count().saturating_sub(1);
    format!("{}{FILE}", "../".repeat(folders))
}

fn tokens(text: &str) -> Vec<Token<'_>> {
    let mut highlighter = Highlighter::default();
    highlighter.sync(&Editor::new(text));
    let mut tokens = Vec::new();
    for (range, style) in highlighter.spans(0..text.len()) {
        let part = &text[range.clone()];
        let role = style.role;
        if role == Some(Role::Comment) {
            continue;
        }
        if role == Some(Role::Operator) {
            tokens.extend(part.char_indices().map(|(offset, character)| Token {
                text: &part[offset..offset + character.len_utf8()],
                start: range.start + offset,
                role,
            }));
            continue;
        }
        let word = part.trim();
        if !word.is_empty() {
            let space = part.len() - part.trim_start().len();
            tokens.push(Token {
                text: word,
                start: range.start + space,
                role,
            });
        }
    }
    tokens
}

fn read_call(tokens: &[Token<'_>], file: &Path) -> Call {
    let Some((arguments, _)) = arguments(tokens) else {
        return Call::Unknown;
    };
    let source = arguments
        .into_iter()
        .find(|argument| argument.get(1).is_none_or(|token| !token.is_mark(":")));
    source.map_or(Call::Unknown, |source| read_source(source, file))
}

fn read_source(source: &[Token<'_>], file: &Path) -> Call {
    let path = path_from(file);
    if let [token] = source {
        return match token.literal() {
            Some(literal) if names_library(literal, &path) => Call::Complete,
            Some(_) => Call::Add(
                token.start..token.end(),
                format!("({}, \"{path}\")", token.text),
            ),
            None => Call::Unknown,
        };
    }
    let Some((items, end)) = source
        .split_first()
        .filter(|(first, _)| first.is_mark("("))
        .and_then(|(_, rest)| arguments(rest))
    else {
        return Call::Unknown;
    };
    if end + 2 != source.len() {
        return Call::Unknown;
    }
    let mut last = None;
    for item in items {
        let [token] = item else {
            return Call::Unknown;
        };
        match token.literal() {
            Some(literal) if names_library(literal, &path) => return Call::Complete,
            Some(_) => last = Some(token.end()),
            None => return Call::Unknown,
        }
    }
    last.map_or(Call::Unknown, |end| {
        Call::Add(end..end, format!(", \"{path}\""))
    })
}

fn names_library(literal: &str, path: &str) -> bool {
    literal.trim_start_matches("./") == path || literal.strip_prefix('/') == Some(FILE)
}

fn arguments<'t, 'a>(tokens: &'t [Token<'a>]) -> Option<(Vec<&'t [Token<'a>]>, usize)> {
    let mut open = vec![")"];
    let mut start = 0;
    let mut found = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if token.role != Some(Role::Operator) {
            continue;
        }
        match token.text {
            "(" => open.push(")"),
            "[" => open.push("]"),
            "{" => open.push("}"),
            ")" | "]" | "}" => {
                if open.pop() != Some(token.text) {
                    return None;
                }
                if open.is_empty() {
                    found.push(&tokens[start..index]);
                    found.retain(|argument| !argument.is_empty());
                    return Some((found, index));
                }
            }
            "," if open.len() == 1 => {
                found.push(&tokens[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed(text: &str, file: &str) -> Option<String> {
        match call_in(text, Path::new(file)) {
            Call::Add(range, words) => {
                let mut text = text.to_owned();
                text.replace_range(range, &words);
                assert_eq!(call_in(&text, Path::new(file)), Call::Complete, "{text}");
                Some(text)
            }
            _ => None,
        }
    }

    fn call(text: &str) -> Call {
        call_in(text, Path::new("main.typ"))
    }

    #[test]
    fn each_text_of_the_local_citations_is_in_english() {
        let localizer = crate::i18n::Localizer::english();
        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id);
        }
    }

    #[test]
    fn a_call_with_one_file_gets_the_library_and_keeps_its_arguments() {
        for (before, after) in [
            (
                "#bibliography(\"refs.bib\")",
                "#bibliography((\"refs.bib\", \"library.yml\"))",
            ),
            (
                "= A\n#bibliography(title: [Works (all)], \"refs.bib\", style: \"apa\")\nEnd",
                "= A\n#bibliography(title: [Works (all)], (\"refs.bib\", \"library.yml\"), style: \"apa\")\nEnd",
            ),
            (
                "#{ bibliography( \"refs.bib\" /* old */, full: true) }",
                "#{ bibliography( (\"refs.bib\", \"library.yml\") /* old */, full: true) }",
            ),
        ] {
            assert_eq!(changed(before, "main.typ").as_deref(), Some(after));
        }
    }

    #[test]
    fn a_call_with_a_list_of_files_gets_the_library_at_the_end_of_the_list() {
        for (before, after) in [
            (
                "#bibliography((\"a.bib\", \"b.yml\"), title: none)",
                "#bibliography((\"a.bib\", \"b.yml\", \"library.yml\"), title: none)",
            ),
            (
                "#bibliography((\n  \"a.bib\",\n))",
                "#bibliography((\n  \"a.bib\", \"library.yml\",\n))",
            ),
            (
                "#bibliography((\"a.bib\"))",
                "#bibliography((\"a.bib\", \"library.yml\"))",
            ),
        ] {
            assert_eq!(changed(before, "main.typ").as_deref(), Some(after));
        }
    }

    #[test]
    fn a_file_in_a_folder_gets_the_path_to_the_library_of_the_project() {
        assert_eq!(
            changed("#bibliography(\"refs.bib\")", "back/matter.typ").as_deref(),
            Some("#bibliography((\"refs.bib\", \"../library.yml\"))")
        );
        assert_eq!(
            new_call(Path::new("back/matter.typ")),
            "\n#bibliography(\"../library.yml\")\n"
        );
        assert_eq!(
            new_call(Path::new("main.typ")),
            "\n#bibliography(\"library.yml\")\n"
        );
    }

    #[test]
    fn a_call_that_has_the_library_is_complete() {
        for text in [
            "#bibliography(\"library.yml\")",
            "#bibliography(\"./library.yml\", title: none)",
            "#bibliography((\"refs.bib\", \"/library.yml\"))",
        ] {
            assert_eq!(call(text), Call::Complete, "{text}");
        }
    }

    #[test]
    fn a_call_with_code_for_its_files_is_unknown() {
        for text in [
            "#bibliography(files)",
            "#bibliography(..arguments)",
            "#bibliography()",
            "#bibliography(title: none)",
            "#bibliography(\"refs\" + \".bib\")",
            "#bibliography((\"a.bib\", other))",
            "#bibliography((\"a.bib\",) + others)",
            "#bibliography(read(\"refs.bib\"))",
        ] {
            assert_eq!(call(text), Call::Unknown, "{text}");
        }
    }

    #[test]
    fn words_that_are_not_a_call_do_not_count() {
        for text in [
            "",
            "The bibliography(\"refs.bib\") is a word.",
            "// #bibliography(\"refs.bib\")",
            "`#bibliography(\"refs.bib\")`",
            "#set bibliography(style: \"apa\")",
            "#show bibliography: set text(size: 9pt)",
            "#let bibliography(path) = path",
            "#my-bibliography(\"refs.bib\")",
        ] {
            assert_eq!(call(text), Call::Missing, "{text}");
        }
    }
}
