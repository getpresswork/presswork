//! Files in TOML and YAML, such as `presswork.toml` and a bibliography.

use std::ops::Range;
use std::path::Path;

use presswork_data::{Format, Key, Outline, ProblemKind, Suggestions, describe, problems, suggest};
use presswork_editor::{CompletionItem, CompletionList, Labels, Mark, MarkKind};
use presswork_language::{STYLE_KEYS, style_problems};
use presswork_library::{BIBLIOGRAPHY_KEYS, bibliography_problems, is_bibliography};
use presswork_project::{
    HOUSE_STYLE, MANIFEST, MANIFEST_KEYS, ManifestProblem, ManifestProblemKind, manifest_problems,
};
use presswork_python::module_of;
use presswork_python_text::{Habit, HabitKind};
use presswork_text::Position;

use crate::book_details;
use crate::export_form;
use crate::i18n::{FluentArgs, Localizer};
use crate::local_bibliography;
use crate::toolchain_panel::sentence;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Manifest,
    HouseStyle,
    Bibliography,
    Json,
    /// Presswork knows only the format of the file.
    Other,
}

#[derive(Debug)]
pub(crate) struct DataFile {
    format: Format,
    kind: Kind,
    outline: Outline,
}

impl DataFile {
    /// The parts of a file in the project folder, if its format is TOML or YAML.
    pub(crate) fn read(path: &Path, text: &str) -> Option<Self> {
        let format = Format::of(path)?;
        let outline = format.outline(text);
        let is_json = || {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("json"))
        };
        let kind = if path == Path::new(MANIFEST) {
            Kind::Manifest
        } else if path == Path::new(HOUSE_STYLE) {
            Kind::HouseStyle
        } else if is_json() {
            Kind::Json
        } else if path == Path::new(local_bibliography::FILE)
            || (format == Format::Yaml && is_bibliography(text, &outline))
        {
            Kind::Bibliography
        } else {
            Kind::Other
        };
        Some(Self {
            format,
            kind,
            outline,
        })
    }

    pub(crate) fn has_works(&self) -> bool {
        self.kind == Kind::Bibliography
    }

    fn keys(&self) -> &'static [Key] {
        match self.kind {
            Kind::Manifest => &MANIFEST_KEYS,
            Kind::HouseStyle => &STYLE_KEYS,
            Kind::Bibliography => &BIBLIOGRAPHY_KEYS,
            Kind::Json | Kind::Other => &[],
        }
    }

    pub(crate) fn problems(&self, text: &str) -> Vec<Problem> {
        let found = match self.kind {
            Kind::Manifest => {
                let found = manifest_problems(text, &self.outline).into_iter();
                return found.map(Problem::from).collect();
            }
            Kind::HouseStyle => style_problems(text, &self.outline),
            Kind::Bibliography => bibliography_problems(text, &self.outline),
            Kind::Other => problems(self.format, text),
            // The YAML parser accepts more than JSON, so it finds wrong places.
            Kind::Json => Vec::new(),
        };
        let found = found.into_iter().map(ManifestProblem::from);
        found.map(Problem::from).collect()
    }

    /// The identifier of the text that describes what the key at the offset does.
    pub(crate) fn text_at(&self, offset: usize) -> Option<&'static str> {
        describe(self.keys(), &self.outline, offset).map(|(_, key)| key.text)
    }

    /// The names and the values that are possible at the offset. If the author
    /// did not ask for them, a list opens only for a value or after a letter.
    pub(crate) fn suggestions(
        &self,
        text: &str,
        offset: usize,
        is_explicit: bool,
        localizer: &Localizer,
    ) -> Option<CompletionList> {
        let Suggestions {
            from,
            is_value,
            items,
        } = suggest(self.format, self.keys(), text, offset)?;
        if !is_explicit && !is_value && from == offset {
            return None;
        }
        Some(CompletionList {
            from: Position::new(from),
            to: None,
            items: items
                .into_iter()
                .map(|item| CompletionItem {
                    label: item.label.to_owned(),
                    detail: item.text.map(|id| localizer.text(id)),
                    select: item.cursor..item.cursor,
                    text: item.insert,
                })
                .collect(),
            labels: Labels::Code,
            selected: 0,
        })
    }
}

/// The problems in the file of the editor.
#[derive(Debug, Default)]
pub(crate) struct Checks {
    /// The editor and the revision that Presswork checks or checked.
    version: Option<(u64, u64)>,
    /// Another file changed, so the same text can have other problems.
    is_old: bool,
    text: String,
    problems: Vec<Problem>,
}

/// A problem in a file that is not Typst text.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Problem {
    pub(crate) range: Range<usize>,
    pub(crate) kind: FileProblemKind,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FileProblemKind {
    Data(ManifestProblemKind),
    /// The words of the type checker.
    Python {
        text: String,
        is_error: bool,
        /// The module and the name of the import that this file does not have.
        import: Option<(&'static str, String)>,
    },
    /// A part of a Python file that has the form of Typst, and its text in Python.
    Habit(HabitKind, Option<String>),
}

/// A change that removes the problem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FileCorrection {
    Text(Range<usize>, String),
    Import { module: &'static str, name: String },
}

impl From<ManifestProblem> for Problem {
    fn from(problem: ManifestProblem) -> Self {
        Self {
            range: problem.range,
            kind: FileProblemKind::Data(problem.kind),
        }
    }
}

impl From<Habit> for Problem {
    fn from(habit: Habit) -> Self {
        Self {
            range: habit.range,
            kind: FileProblemKind::Habit(habit.kind, habit.text),
        }
    }
}

/// The problems of a Python file. The type checker does not understand the form of Typst, so its
/// words about the same line do not help.
pub(crate) fn python_problems(
    text: &str,
    found: Vec<presswork_python_ide::Problem>,
) -> Vec<Problem> {
    let habits = presswork_python_text::habits(text);
    let line_of = |range: &Range<usize>| text[..range.start].matches('\n').count();
    let lines: Vec<usize> = habits.iter().map(|habit| line_of(&habit.range)).collect();
    let found = found
        .into_iter()
        .filter(|problem| !lines.contains(&line_of(&problem.range)))
        .map(|problem| {
            let name = problem
                .is_unknown_name
                .then(|| &text[problem.range.clone()]);
            let import = name.and_then(|name| Some((module_of(name)?, name.to_owned())));
            Problem {
                range: problem.range,
                kind: FileProblemKind::Python {
                    text: problem.text,
                    is_error: problem.is_error,
                    import,
                },
            }
        });
    let mut problems: Vec<Problem> = habits.into_iter().map(Problem::from).chain(found).collect();
    problems.sort_by_key(|problem| problem.range.start);
    problems
}

impl Checks {
    /// The marks stay until the answer of the next check.
    pub(crate) fn expire(&mut self) {
        self.is_old = true;
    }

    pub(crate) fn is_of(&self, version: (u64, u64)) -> bool {
        !self.is_old && self.version == Some(version)
    }

    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Until the check of the new text ends, the old marks move with the text.
    /// Without them, all marks go out and come back at each key.
    pub(crate) fn start(&mut self, version: (u64, u64), text: &str) {
        if self.version.is_some_and(|(editor, _)| editor == version.0) {
            if self.text != text {
                move_with_text(&mut self.problems, &self.text, text);
            }
        } else {
            self.problems.clear();
        }
        self.version = Some(version);
        self.is_old = false;
        text.clone_into(&mut self.text);
    }

    pub(crate) fn finish(&mut self, version: (u64, u64), problems: Vec<Problem>) {
        if self.version == Some(version) {
            self.problems = problems;
        }
    }

    pub(crate) fn marks(&self) -> impl Iterator<Item = Mark> + '_ {
        self.problems.iter().map(|problem| Mark {
            range: Position::new(problem.range.start)..Position::new(problem.range.end),
            kind: if problem.kind.is_error() {
                MarkKind::Error
            } else {
                MarkKind::Warning
            },
        })
    }

    pub(crate) fn text_at(&self, offset: usize, localizer: &Localizer) -> Option<String> {
        self.problems
            .iter()
            .find(|problem| problem.range.contains(&offset))
            .map(|problem| problem.kind.text(localizer))
    }

    /// The correction for the cursor. The cursor can also be at the end of the problem.
    pub(crate) fn correction_at(&self, offset: usize) -> Option<FileCorrection> {
        let is_at = |range: &Range<usize>| (range.start..=range.end).contains(&offset);
        self.problems
            .iter()
            .find_map(|problem| match &problem.kind {
                _ if !is_at(&problem.range) => None,
                FileProblemKind::Habit(_, text) => {
                    Some(FileCorrection::Text(problem.range.clone(), text.clone()?))
                }
                FileProblemKind::Python { import, .. } => {
                    let (module, name) = import.clone()?;
                    Some(FileCorrection::Import { module, name })
                }
                FileProblemKind::Data(_) => None,
            })
    }
}

/// Moves the problems that the change does not touch, and drops the others.
fn move_with_text(problems: &mut Vec<Problem>, old: &str, new: &str) {
    let same = |(old, new): &(u8, u8)| old == new;
    let start = old.bytes().zip(new.bytes()).take_while(same).count();
    let (old_rest, new_rest) = (&old.as_bytes()[start..], &new.as_bytes()[start..]);
    let after = old_rest.iter().rev().zip(new_rest.iter().rev());
    let end = old.len() - after.take_while(|(old, new)| old == new).count();
    problems.retain_mut(|problem| {
        let is_after = problem.range.start > end;
        if is_after {
            let place = |at: usize| at + new.len() - old.len();
            problem.range = place(problem.range.start)..place(problem.range.end);
        }
        is_after || problem.range.end < start
    });
}

impl FileProblemKind {
    fn is_error(&self) -> bool {
        match self {
            Self::Data(kind) => is_error(kind),
            Self::Python { is_error, .. } => *is_error,
            Self::Habit(..) => true,
        }
    }

    fn text(&self, localizer: &Localizer) -> String {
        match self {
            Self::Data(kind) => problem_text(kind, localizer),
            Self::Python { text, .. } => sentence(text),
            Self::Habit(kind, text) => habit_text(*kind, text.as_deref(), localizer),
        }
    }
}

/// Presswork can use a file with an unknown key.
fn is_error(problem: &ManifestProblemKind) -> bool {
    matches!(
        problem,
        ManifestProblemKind::Data(ProblemKind::Invalid(_)) | ManifestProblemKind::Profile(_)
    )
}

fn habit_text(kind: HabitKind, text: Option<&str>, localizer: &Localizer) -> String {
    let id = match kind {
        HabitKind::Unit => "habit-unit",
        HabitKind::Argument => "habit-argument",
        HabitKind::Value => "habit-value",
        HabitKind::Dictionary => "habit-dictionary",
        HabitKind::Content => "habit-content",
        HabitKind::Let => "habit-let",
        HabitKind::Comment => "habit-comment",
        HabitKind::Block => "habit-block",
    };
    let mut args = FluentArgs::new();
    args.set("text", text.unwrap_or_default());
    localizer.format(id, &args)
}

fn problem_text(problem: &ManifestProblemKind, localizer: &Localizer) -> String {
    match problem {
        ManifestProblemKind::Data(ProblemKind::Invalid(message)) => sentence(message),
        ManifestProblemKind::Data(ProblemKind::UnknownKey { name, similar }) => {
            let mut args = FluentArgs::new();
            args.set("name", name.as_str());
            let Some(similar) = similar else {
                return localizer.format("data-unknown-key", &args);
            };
            args.set("similar", *similar);
            localizer.format("data-unknown-key-similar", &args)
        }
        ManifestProblemKind::Profile(problem) => localizer.text(export_form::problem_id(*problem)),
        ManifestProblemKind::Publication(problem) => {
            book_details::problem_words(*problem, localizer, str::to_owned)
        }
    }
}

#[cfg(test)]
mod tests {
    use presswork_data::Shape;
    use presswork_typst::SourceCheck;

    use super::*;

    fn read(path: &str, text: &str) -> DataFile {
        DataFile::read(Path::new(path), text).unwrap()
    }

    fn marked(path: &str, text: &str) -> Vec<(String, MarkKind, String)> {
        let localizer = Localizer::english();
        let mut checks = Checks::default();
        checks.start((1, 2), text);
        checks.finish((1, 2), read(path, text).problems(text));
        checks
            .marks()
            .map(|mark| {
                let start = mark.range.start.offset();
                (
                    text[start..mark.range.end.offset()].to_owned(),
                    mark.kind,
                    checks.text_at(start, &localizer).unwrap_or_default(),
                )
            })
            .collect()
    }

    #[test]
    fn each_file_has_its_keys() {
        let text =
            |path: &str, text: &str, key: &str| read(path, text).text_at(text.find(key).unwrap());

        assert_eq!(
            text("presswork.toml", "[project]\nmain = \"a.typ\"\n", "main"),
            Some("key-project-main")
        );
        assert_eq!(
            text("presswork-style.toml", "[[rule]]\ntext = \"a\"\n", "text"),
            Some("key-rule-text")
        );
        assert_eq!(
            text("library.yml", "a:\n  title: B\n", "title"),
            Some("key-work-title")
        );
        assert_eq!(
            text("works.yaml", "a:\n  type: book\n", "type"),
            Some("key-work-type")
        );
        assert_eq!(text("data.yml", "a:\n  type: 1\n", "type"), None);
        assert_eq!(text("part/presswork.toml", "[project]\n", "project"), None);
        assert!(DataFile::read(Path::new("main.typ"), "").is_none());
    }

    #[test]
    fn a_problem_has_a_mark_and_a_text() {
        assert_eq!(
            marked(
                "presswork.toml",
                "[project]\nname = \"A\"\nmian = 1\nfoo = 2\n"
            ),
            [
                (
                    "mian".to_owned(),
                    MarkKind::Warning,
                    "Presswork does not know the key “mian”. The key “main” is similar.".to_owned()
                ),
                (
                    "foo".to_owned(),
                    MarkKind::Warning,
                    "Presswork does not know the key “foo”.".to_owned()
                ),
            ]
        );
        assert_eq!(
            marked("numbers.toml", "a = \n"),
            [(
                "a =".to_owned(),
                MarkKind::Error,
                "Key with no value.".to_owned()
            )]
        );
        assert_eq!(
            marked(
                "presswork.toml",
                "[project]\nname = \"A\"\n[[export]]\nname = \"b\"\nmax-ink = 20\n[publication]\nisbn = \"1\"\n"
            )
            .into_iter()
            .map(|(place, kind, _)| (place, kind))
            .collect::<Vec<_>>(),
            [
                ("20".to_owned(), MarkKind::Error),
                ("\"1\"".to_owned(), MarkKind::Warning),
            ]
        );
    }

    #[test]
    fn json_gets_colors_and_no_marks() {
        assert_eq!(marked("data.json", "{\n\t\"a\": 1\n}\n"), []);
    }

    fn places(checks: &Checks) -> Vec<usize> {
        checks
            .marks()
            .map(|mark| mark.range.start.offset())
            .collect()
    }

    #[test]
    fn a_late_answer_is_not_for_the_new_text() {
        let text = "a = \n";
        let problems = || read("a.toml", text).problems(text);
        let mut checks = Checks::default();
        checks.start((1, 2), "a = 1\n");
        checks.start((1, 3), text);

        checks.finish((1, 2), problems());
        assert_eq!(places(&checks), <[usize; 0]>::default());

        checks.finish((1, 3), problems());
        assert_eq!(places(&checks), [0]);
    }

    #[test]
    fn the_marks_move_with_the_text_until_the_next_check() {
        let text = "[a]\nb =\nc = 1\n[d]\ne =\n";
        let mut checks = Checks::default();
        checks.start((1, 1), text);
        checks.finish((1, 1), read("a.toml", text).problems(text));
        assert_eq!(places(&checks), [4, 18]);

        checks.start((1, 2), &text.replace("c = 1", "c = 123"));
        assert_eq!(places(&checks), [4, 20]);

        checks.start((1, 3), &text.replace("c = 1", ""));
        assert_eq!(places(&checks), [4, 13]);

        checks.start((1, 4), &text.replace("c = 1", "").replace("b =", "b = 1"));
        assert_eq!(places(&checks), [15]);

        checks.start((2, 1), text);
        assert_eq!(places(&checks), <[usize; 0]>::default());
    }

    fn list(text: &str, is_explicit: bool) -> Option<Vec<String>> {
        let offset = text.find('|')?;
        let text = text.replace('|', "");
        read("presswork.toml", &text)
            .suggestions(&text, offset, is_explicit, &Localizer::english())
            .map(|list| list.items.into_iter().map(|item| item.label).collect())
    }

    #[test]
    fn a_list_opens_alone_only_for_a_value_or_after_a_letter() {
        let names = |names: &[&str]| Some(names.iter().map(|name| (*name).to_owned()).collect());

        assert_eq!(list("[pages]\n|", false), None);
        assert_eq!(list("[pages]\n|", true), names(&["room-after-italics"]));
        assert_eq!(list("[pages]\nr|", false), names(&["room-after-italics"]));
        assert_eq!(
            list("[pages]\nroom-after-italics = |", false),
            names(&["true", "false"])
        );
    }

    fn each_key(keys: &'static [Key], depth: usize, check: &mut impl FnMut(&'static Key)) {
        for key in keys {
            check(key);
            if depth > 0 {
                each_key(key.keys, depth - 1, check);
            }
        }
    }

    #[test]
    fn each_key_has_a_text() {
        let localizer = Localizer::english();
        for keys in [&MANIFEST_KEYS[..], &STYLE_KEYS, &BIBLIOGRAPHY_KEYS] {
            each_key(keys, 3, &mut |key| {
                assert_ne!(localizer.text(key.text), key.text);
                assert!(
                    key.keys.is_empty() || key.shape != Shape::Plain,
                    "{}",
                    key.name
                );
            });
        }
    }

    #[test]
    fn each_source_check_is_a_value() {
        let values = |text: &str| {
            let mut found = Vec::new();
            each_key(&MANIFEST_KEYS, 1, &mut |key| {
                if key.text == text {
                    found = key.values.to_vec();
                }
            });
            found
        };
        let names = |all: bool| -> Vec<&str> {
            SourceCheck::ALL
                .iter()
                .filter(|check| all || !check.is_on_at_first())
                .map(|check| check.name())
                .collect()
        };

        assert_eq!(values("key-source-ignore"), names(true));
        assert_eq!(values("key-source-use"), names(false));
    }
}
