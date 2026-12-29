/// The first paragraph of a documentation text, in one line.
pub(crate) fn summary(docs: &str) -> Option<String> {
    let lines = docs.trim().lines().map(str::trim);
    let words: Vec<&str> = lines.take_while(|line| !line.is_empty()).collect();
    (!words.is_empty()).then(|| plain(&words.join(" ")))
}

/// What the documentation says about one parameter, in the style of Google.
pub(crate) fn argument(docs: &str, name: &str) -> Option<String> {
    let indent = |line: &str| line.len() - line.trim_start().len();
    let mut lines = docs
        .lines()
        .skip_while(|line| !matches!(line.trim(), "Args:" | "Arguments:" | "Parameters:"));
    let section = indent(lines.next()?);
    let mut lines = lines
        .take_while(|line| line.trim().is_empty() || indent(line) > section)
        .filter(|line| !line.trim().is_empty())
        .peekable();
    let step = indent(lines.peek()?);
    let mut words = Vec::new();
    for line in lines {
        if indent(line) > step {
            if !words.is_empty() {
                words.push(line.trim());
            }
            continue;
        }
        if !words.is_empty() {
            break;
        }
        let (head, text) = line.trim().split_once(':')?;
        // A type can be in parentheses after the name.
        let head = head.split([' ', '(']).next().unwrap_or_default();
        if head.trim_start_matches('*') == name {
            words.push(text.trim());
        }
    }
    let words = words.join(" ");
    (!words.is_empty()).then(|| plain(&words))
}

/// The signs around code are for a page that can show code in a different font.
fn plain(words: &str) -> String {
    words.replace('`', "")
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOCS: &str = "Find a line\n    with the words.\n\n    More.\n\n    Args:\n        words: The words\n            of the line.\n        *part (str): The part.\n\n    Returns:\n        The line.\n    ";

    #[test]
    fn the_summary_is_the_first_paragraph() {
        assert_eq!(
            summary(DOCS).as_deref(),
            Some("Find a line with the words.")
        );
        assert_eq!(summary("Use `None`.").as_deref(), Some("Use None."));
        assert_eq!(summary("  \n"), None);
    }

    #[test]
    fn a_parameter_has_the_text_after_its_name() {
        assert_eq!(
            argument(DOCS, "words").as_deref(),
            Some("The words of the line.")
        );
        assert_eq!(argument(DOCS, "part").as_deref(), Some("The part."));
        assert_eq!(argument(DOCS, "Returns"), None);
        assert_eq!(argument("Find a line.", "words"), None);
    }
}
