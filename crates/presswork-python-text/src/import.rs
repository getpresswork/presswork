//! Adds an import to a Python file.

use ruff_python_ast::{Expr, PySourceType, Stmt};
use ruff_python_parser::parse_unchecked_source;
use ruff_text_size::Ranged;

/// The text that adds an import, and its place in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    pub place: usize,
    pub text: String,
}

/// Gives the change for `from module import name`, or nothing if the file has this import.
#[must_use]
pub fn import_of(text: &str, module: &str, name: &str) -> Option<Import> {
    let parsed = parse_unchecked_source(text, PySourceType::Python);
    let body = &parsed.syntax().body;
    let mut same = None;
    let mut last = None;
    for statement in body {
        match statement {
            Stmt::ImportFrom(import) => {
                last = Some(import.end());
                let is_same = import.module.as_deref() == Some(module) && import.level == 0;
                if !is_same {
                    continue;
                }
                let is_known = |alias: &ruff_python_ast::Alias| {
                    alias.asname.is_none() && [name, "*"].contains(&alias.name.as_str())
                };
                if import.names.iter().any(is_known) {
                    return None;
                }
                same = import.names.last().map(Ranged::end);
            }
            Stmt::Import(import) => last = Some(import.end()),
            _ => {}
        }
    }
    if let Some(end) = same {
        return Some(Import {
            place: end.to_usize(),
            text: format!(", {name}"),
        });
    }
    let line = format!("from {module} import {name}");
    let docstring = body.first().filter(|first| is_text(first)).map(Ranged::end);
    let (end, gap) = match (last, docstring) {
        (Some(end), _) => (end.to_usize(), ""),
        (None, Some(end)) => (end.to_usize(), "\n"),
        (None, None) => {
            let gap = if text.trim().is_empty() { "" } else { "\n\n" };
            return Some(Import {
                place: 0,
                text: format!("{line}\n{gap}"),
            });
        }
    };
    // A comment can follow on the same line.
    let end = text[end..].find('\n').map_or(text.len(), |line| end + line);
    Some(Import {
        place: end,
        text: format!("\n{gap}{line}"),
    })
}

fn is_text(statement: &Stmt) -> bool {
    matches!(statement, Stmt::Expr(statement) if matches!(*statement.value, Expr::StringLiteral(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn added(text: &str) -> Option<String> {
        let import = import_of(text, "presswork", "typst")?;
        let mut text = text.to_owned();
        text.insert_str(import.place, &import.text);
        Some(text)
    }

    #[test]
    fn a_name_goes_to_the_import_of_its_module() {
        assert_eq!(
            added("from presswork import Layout\n\na = 1\n").unwrap(),
            "from presswork import Layout, typst\n\na = 1\n"
        );
        assert_eq!(
            added("from presswork import (\n    MM,\n    Layout,\n)\n").unwrap(),
            "from presswork import (\n    MM,\n    Layout, typst,\n)\n"
        );
    }

    #[test]
    fn a_new_import_follows_the_others() {
        assert_eq!(
            added("\"\"\"Tests.\"\"\"\n\nimport json  # Good ink\n\na = 1\n").unwrap(),
            "\"\"\"Tests.\"\"\"\n\nimport json  # Good ink\nfrom presswork import typst\n\na = 1\n"
        );
    }

    #[test]
    fn the_first_import_follows_the_words_about_the_file() {
        assert_eq!(
            added("\"\"\"Tests.\"\"\"\n\n\na = 1\n").unwrap(),
            "\"\"\"Tests.\"\"\"\n\nfrom presswork import typst\n\n\na = 1\n"
        );
        assert_eq!(
            added("a = 1\n").unwrap(),
            "from presswork import typst\n\n\na = 1\n"
        );
        assert_eq!(added("").unwrap(), "from presswork import typst\n");
    }

    #[test]
    fn a_file_with_the_import_does_not_change() {
        assert_eq!(added("from presswork import MM, typst\n"), None);
        assert_eq!(added("from presswork import *\n"), None);
    }

    #[test]
    fn a_name_of_a_different_module_is_not_the_same() {
        assert_eq!(
            added("from other import typst").unwrap(),
            "from other import typst\nfrom presswork import typst"
        );
    }
}
