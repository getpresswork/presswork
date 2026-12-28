use std::fs;
use std::path::Path;

use ruff_formatter::printer::LineEnding;
use ruff_formatter::{IndentStyle, IndentWidth, LineWidth};
use ruff_python_formatter::{PyFormatOptions, QuoteStyle, format_module_source};
use toml_edit::{DocumentMut, Item, Table};

use crate::STACK_SIZE;

/// Gives the text in the style of Ruff. The project can have its own settings for Ruff.
/// A text with a syntax error gives nothing.
#[must_use]
pub fn formatted(root: &Path, file: &Path, text: &str) -> Option<String> {
    std::thread::scope(|scope| {
        // A long expression needs much of the stack.
        let work = std::thread::Builder::new().stack_size(STACK_SIZE);
        let work = work.spawn_scoped(scope, || write(root, file, text));
        work.ok()?.join().ok().flatten()
    })
}

fn write(root: &Path, file: &Path, text: &str) -> Option<String> {
    let line_ending = if text.contains("\r\n") {
        LineEnding::CarriageReturnLineFeed
    } else {
        LineEnding::LineFeed
    };
    let options = settings(root, file)
        .map_or_else(PyFormatOptions::default, |settings| options(&settings))
        .with_line_ending(line_ending);
    match format_module_source(text, options) {
        Ok(printed) => Some(printed.as_code().to_owned()),
        Err(error) => {
            tracing::debug!(%error, "The Python file was not formatted");
            None
        }
    }
}

/// The settings of the folder that is nearest to the file.
fn settings(root: &Path, file: &Path) -> Option<Table> {
    let folders = file.parent()?.ancestors();
    folders.map(|folder| root.join(folder)).find_map(|folder| {
        let read = |name: &str| {
            let text = fs::read_to_string(folder.join(name)).ok()?;
            text.parse::<DocumentMut>().ok()
        };
        let own = read(".ruff.toml").or_else(|| read("ruff.toml"));
        let own = own.map(|document| document.as_table().clone());
        own.or_else(|| {
            let project = read("pyproject.toml")?;
            project.get("tool")?.get("ruff")?.as_table().cloned()
        })
    })
}

fn options(settings: &Table) -> PyFormatOptions {
    let number = |name: &str| settings.get(name).and_then(Item::as_integer);
    let word = |name: &str| settings.get("format")?.get(name)?.as_str();
    let mut options = PyFormatOptions::default();
    let width = number("line-length").and_then(|width| u16::try_from(width).ok());
    if let Some(width) = width.and_then(|width| LineWidth::try_from(width).ok()) {
        options = options.with_line_width(width);
    }
    let indent = number("indent-width").and_then(|width| u8::try_from(width).ok());
    if let Some(width) = indent.and_then(|width| IndentWidth::try_from(width).ok()) {
        options = options.with_indent_width(width);
    }
    if word("indent-style") == Some("tab") {
        options = options.with_indent_style(IndentStyle::Tab);
    }
    match word("quote-style") {
        Some("single") => options.with_quote_style(QuoteStyle::Single),
        Some("preserve") => options.with_quote_style(QuoteStyle::Preserve),
        _ => options,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn format(files: &[(&str, &str)], text: &str) -> Option<String> {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir(folder.path().join("tests")).unwrap();
        for (name, text) in files {
            fs::write(folder.path().join(name), text).unwrap();
        }
        formatted(folder.path(), Path::new("tests/test_book.py"), text)
    }

    #[test]
    fn a_file_gets_the_style_of_ruff() {
        assert_eq!(format(&[], "a = 'b'").as_deref(), Some("a = \"b\"\n"));
        assert_eq!(
            format(&[], "a=1\r\nb=2\r\n").as_deref(),
            Some("a = 1\r\nb = 2\r\n")
        );
    }

    #[test]
    fn a_file_with_a_syntax_error_does_not_change() {
        assert_eq!(format(&[], "def f(:"), None);
    }

    #[test]
    fn the_settings_of_the_project_apply() {
        let long = format!("a = [{}]\n", ["\"paper\""; 10].join(", "));
        assert!(long.len() > 88);
        assert_ne!(format(&[], &long), Some(long.clone()));

        let project =
            "[tool.ruff]\nline-length = 100\n\n[tool.ruff.format]\nquote-style = \"single\"\n";
        assert_eq!(
            format(&[("pyproject.toml", project)], &long),
            Some(long.replace('"', "'"))
        );
    }

    #[test]
    fn the_nearest_settings_are_before_the_others() {
        let files = [
            ("ruff.toml", "[format]\nquote-style = \"single\"\n"),
            ("tests/ruff.toml", "[format]\nindent-style = \"tab\"\n"),
        ];

        assert_eq!(
            format(&files, "if a:\n    b = \"c\"\n").as_deref(),
            Some("if a:\n\tb = \"c\"\n")
        );
    }
}
