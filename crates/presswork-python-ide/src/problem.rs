use std::ops::Range;
use std::path::Path;

use ruff_db::diagnostic::{DiagnosticId, Severity};
use ty_python_semantic::Db as _;

use crate::Engine;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub range: Range<usize>,
    /// The words of the type checker, in English.
    pub text: String,
    pub is_error: bool,
    /// The file uses a name that it does not define or import.
    pub is_unknown_name: bool,
}

impl Engine {
    /// The problems of a file in the order of its text.
    #[must_use]
    pub fn problems(&self, file: &Path) -> Vec<Problem> {
        let Some(file) = self.file(file) else {
            return Vec::new();
        };
        let mut problems: Vec<Problem> = self
            .db
            .check_file(file)
            .iter()
            .filter(|found| found.severity() >= Severity::Warning)
            // Before the setup, each import of a package is a problem.
            .filter(|found| self.has_environment || !is_lint(found.id(), "import-not-found"))
            .filter_map(|found| {
                let range = found.primary_span()?.range()?;
                Some(Problem {
                    range: range.start().to_usize()..range.end().to_usize(),
                    text: found.concise_message().to_string(),
                    is_error: found.severity() >= Severity::Error,
                    is_unknown_name: is_lint(found.id(), "unresolved-reference"),
                })
            })
            .collect();
        problems.sort_by_key(|problem| (problem.range.start, problem.range.end));
        problems
    }
}

fn is_lint(id: DiagnosticId, lint: &str) -> bool {
    matches!(id, DiagnosticId::Lint(name) if name.as_str() == lint)
}

#[cfg(test)]
mod tests {
    use crate::testing::Book;

    fn problems(book: &Book, text: &str) -> Vec<(String, String)> {
        let found = book.engine(text).problems(Book::file());
        found
            .into_iter()
            .map(|problem| (text[problem.range].to_owned(), problem.text))
            .collect()
    }

    #[test]
    fn a_wrong_name_has_its_place_and_its_words() {
        let text = "from presswork import Layout\n\n\ndef test(book: Layout) -> None:\n    book.lin(\"A\")\n    pag\n";

        assert_eq!(
            problems(&Book::new(), text),
            [
                (
                    "book.lin".to_owned(),
                    "Object of type `Layout` has no attribute `lin`".to_owned()
                ),
                (
                    "pag".to_owned(),
                    "Name `pag` used when not defined".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn a_wrong_parameter_of_typst_is_a_problem_before_the_test_runs() {
        let text = "from presswork import typst\n\ntypst.table(\"Ink\", colums=2)\n";

        assert_eq!(
            problems(&Book::new(), text),
            [(
                "colums=2".to_owned(),
                "Argument `colums` does not match any known parameter of `table.__init__`"
                    .to_owned()
            )]
        );
    }

    #[test]
    fn a_name_without_an_import_is_unknown() {
        let book = Book::new();
        let unknown = |text: &str| -> Vec<bool> {
            let found = book.engine(text).problems(Book::file());
            found
                .iter()
                .map(|problem| problem.is_unknown_name)
                .collect()
        };

        assert_eq!(unknown("typst.par(\"Ink\")\n"), [true]);
        assert_eq!(unknown("import json\njson.ink\n"), [false]);
    }

    #[test]
    fn a_text_that_is_not_complete_has_a_problem() {
        let found = problems(&Book::new(), "def test(:\n    pass\n");

        assert_ne!(found.len(), 0);
    }

    #[test]
    fn an_import_is_a_problem_only_with_an_environment() {
        let book = Book::new();
        assert_eq!(problems(&book, "import pytest\n"), []);

        book.add_environment();
        assert_eq!(
            problems(&book, "import pytest\n"),
            [(
                "pytest".to_owned(),
                "Cannot resolve imported module `pytest`".to_owned()
            )]
        );
    }
}
