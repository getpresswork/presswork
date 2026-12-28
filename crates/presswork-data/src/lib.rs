//! The colors, the structure, and the known keys of TOML and YAML files.
//!
//! The author sees these files in the editor while they are incomplete, so
//! each function also gives a result for text that has errors.

mod assist;
mod line;
mod outline;
mod problem;
mod schema;
mod toml;
mod yaml;

use std::ops::Range;
use std::path::Path;

pub use assist::{Suggestion, Suggestions, describe, suggest};
pub use line::indent_after;
pub use outline::{Entry, Outline, Token, TokenKind};
pub use problem::{
    Problem, ProblemKind, problems, unknown_keys, with_unknown_keys, without_long_list,
};
pub use schema::{ANY_NAME, Key, Shape, find};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    Toml,
    Yaml,
}

impl Format {
    /// The format of a file with this name. Each JSON text is also YAML.
    #[must_use]
    pub fn of(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?.to_ascii_lowercase();
        match extension.as_str() {
            "toml" => Some(Self::Toml),
            "yml" | "yaml" | "json" => Some(Self::Yaml),
            _ => None,
        }
    }

    #[must_use]
    pub fn outline(self, text: &str) -> Outline {
        match self {
            Self::Toml => toml::outline(text),
            Self::Yaml => yaml::outline(text),
        }
    }

    /// The first and the last line of each part that the editor can fold.
    #[must_use]
    pub fn folds(self, text: &str, outline: &Outline) -> Vec<(usize, usize)> {
        match self {
            Self::Toml => toml::folds(text, outline),
            Self::Yaml => yaml::folds(text, outline),
        }
    }
}

/// The start of the line that has the offset.
fn line_start(text: &str, offset: usize) -> usize {
    text[..offset].rfind('\n').map_or(0, |end| end + 1)
}

/// The end of the line that has the offset, without the line break.
fn line_end(text: &str, offset: usize) -> usize {
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |end| offset + end);
    if text[offset..end].ends_with('\r') {
        end - 1
    } else {
        end
    }
}

fn is_blank(text: &str, range: Range<usize>) -> bool {
    text[range].trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_a_file_gives_its_format() {
        let format = |name: &str| Format::of(Path::new(name));

        assert_eq!(format("presswork.toml"), Some(Format::Toml));
        assert_eq!(format("data/works.YML"), Some(Format::Yaml));
        assert_eq!(format("works.yaml"), Some(Format::Yaml));
        assert_eq!(format("results.json"), Some(Format::Yaml));
        assert_eq!(format("main.typ"), None);
        assert_eq!(format("yml"), None);
    }

    #[test]
    fn a_line_ends_before_its_line_break() {
        let text = "one\r\ntwo\nthree";

        assert_eq!((line_start(text, 6), line_end(text, 6)), (5, 8));
        assert_eq!((line_start(text, 1), line_end(text, 1)), (0, 3));
        assert_eq!((line_start(text, 14), line_end(text, 14)), (9, 14));
    }
}
