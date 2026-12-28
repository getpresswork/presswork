use crate::Format;
use crate::assist::step;
use crate::{line_end, line_start};

/// The spaces before the next line, if the line of the offset starts a table of
/// YAML.
#[must_use]
pub fn indent_after(format: Format, text: &str, offset: usize) -> Option<String> {
    let line = text.get(line_start(text, offset)..offset)?;
    let is_open = line.trim_end().ends_with(':')
        && !line.trim_start().starts_with('#')
        && line_end(text, offset) == offset;
    if format != Format::Yaml || !is_open {
        return None;
    }
    // The key after the mark of an item starts the table, not the mark.
    let column = line.len() - line.trim_start_matches([' ', '-']).len();
    Some(" ".repeat(column + step(text)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn indent(text: &str) -> Option<usize> {
        let offset = text.find('|')?;
        indent_after(Format::Yaml, &text.replace('|', ""), offset).map(|spaces| spaces.len())
    }

    #[test]
    fn a_line_with_only_a_key_starts_a_table() {
        assert_eq!(indent("a:|"), Some(2));
        assert_eq!(indent("a:\n    b:|\nc: 1"), Some(8));
        assert_eq!(indent("a:\n  - b:|"), Some(6));
    }

    #[test]
    fn a_line_with_a_value_does_not_start_a_table() {
        assert_eq!(indent("a: 1|"), None);
        assert_eq!(indent("a:| 1"), None);
        assert_eq!(indent("# a:|"), None);
        assert_eq!(indent_after(Format::Toml, "a:", 2), None);
    }
}
