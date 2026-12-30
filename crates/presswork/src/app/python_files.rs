use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use iced::Task;
use presswork_editor::{Action, CompletionItem, CompletionList, Hint, Labels, Language};
use presswork_python::{environment, write_package};
use presswork_python_ide::{
    Completions, Definition, Engine, Param, Project, STACK_SIZE, Signature, Tooltip,
};
use presswork_python_text::{Search, import_of};
use presswork_text::Position;
use presswork_typst::LabelTarget;

use super::hints::{call_parts, shown_params};
use super::{App, ListCommand, Message};
use crate::assist;
use crate::data_file::{FileCorrection, python_problems};
use crate::i18n::FluentArgs;

/// The problems of a half-written line must not show while the author types.
const PAUSE: Duration = Duration::from_millis(400);

/// The answers of the Python engine.
#[derive(Debug, Clone)]
pub(crate) enum PythonMessage {
    Completions {
        revision: u64,
        offset: usize,
        is_explicit: bool,
        found: Option<Completions>,
    },
    /// The labels of the book for a text that finds one.
    Labels {
        revision: u64,
        offset: usize,
        is_explicit: bool,
        search: Search,
        found: Vec<LabelTarget>,
    },
    Hint {
        revision: u64,
        offset: usize,
        found: Option<Signature>,
    },
    Tooltip {
        position: Position,
        revision: u64,
        found: Option<Tooltip>,
    },
    Definition {
        revision: u64,
        found: Option<Definition>,
    },
}

impl App {
    /// The open file, if it is a Python file.
    fn python_file(&self) -> Option<&Path> {
        self.active_file().filter(|path| is_python(path))
    }

    pub(super) fn edits_python(&self) -> bool {
        self.python_file().is_some()
    }

    /// The language of the open file, if it is not Typst.
    pub(super) fn language(&self) -> Option<Language> {
        if self.edits_python() {
            return Some(Language::Python);
        }
        self.data_format().map(Language::Data)
    }

    pub(super) fn set_python_indent(&mut self) {
        if self.edits_python() {
            let text = self.editor.document().buffer().text();
            self.editor.set_indent(presswork_python_text::step(&text));
        }
    }

    /// The text of each open Python file, because the files on the disk can be older.
    fn python_texts(&self, file: &Path, text: Arc<str>) -> Vec<(PathBuf, Arc<str>)> {
        self.others
            .iter()
            .filter(|(path, _)| is_python(path))
            .map(|(path, open)| (path.clone(), open.editor.document().buffer().text()))
            .chain([(file.to_path_buf(), text)])
            .collect()
    }

    /// Asks the engine a question about the open file. The offset is a place in the
    /// editor.
    fn ask_python<T: Send + 'static, Q>(
        &self,
        offset: usize,
        question: Q,
    ) -> Option<impl Future<Output = Option<T>> + Send + use<T, Q>>
    where
        Q: FnOnce(&mut Engine, &Path, usize) -> Option<T> + Send + 'static,
    {
        let file = self.python_file()?.to_path_buf();
        let root = self.project.as_ref()?.root().to_path_buf();
        let (text, map) = self.compile_text();
        let texts = self.python_texts(&file, text);
        let offset = map.to_compiled(offset);
        let folder = self.python_package_folder();
        let service = self.beside.python.clone();
        let thread = std::thread::Builder::new()
            .name("editor-help".to_owned())
            .stack_size(STACK_SIZE);
        Some(assist::run_on(thread, move || {
            let installed = folder.as_ref().map(|folder| environment(folder, &root));
            let package = folder.and_then(|folder| {
                write_package(&folder)
                    .inspect_err(|error| {
                        tracing::warn!(%error, "The Python package was not written");
                    })
                    .ok()
            });
            let project = Project::new(&root, package, installed);
            let ask = |engine: &mut Engine| question(engine, &file, offset);
            match service.ask(project, &texts, ask) {
                Ok(answer) => answer,
                Err(error) => {
                    tracing::warn!(%error, "The Python engine did not start");
                    None
                }
            }
        }))
    }

    pub(super) fn request_python_completions(&self, is_explicit: bool) -> Task<Message> {
        let revision = self.editor.revision();
        let offset = self.cursor().offset();
        let answer = self.ask_python(offset, move |engine, file, offset| {
            engine.completions(file, offset, is_explicit)
        });
        perform(answer, move |found| PythonMessage::Completions {
            revision,
            offset,
            is_explicit,
            found,
        })
    }

    pub(super) fn request_python_hint(&self) -> Task<Message> {
        let revision = self.editor.revision();
        let offset = self.cursor().offset();
        let answer = self.ask_python(offset, |engine, file, offset| {
            engine.signature(file, offset)
        });
        perform(answer, move |found| PythonMessage::Hint {
            revision,
            offset,
            found,
        })
    }

    pub(super) fn request_python_tooltip(&self, position: Position) -> Task<Message> {
        let revision = self.editor.revision();
        let answer = self.ask_python(position.offset(), |engine, file, offset| {
            engine.tooltip(file, offset)
        });
        perform(answer, move |found| PythonMessage::Tooltip {
            position,
            revision,
            found,
        })
    }

    pub(super) fn find_python_definition(&self, position: Position) -> Task<Message> {
        let revision = self.editor.revision();
        let answer = self.ask_python(position.offset(), |engine, file, offset| {
            engine.refresh();
            engine.definition(file, offset)
        });
        perform(answer, move |found| PythonMessage::Definition {
            revision,
            found,
        })
    }

    /// Checks the open Python file after a pause in the typing.
    pub(super) fn check_python_file(&mut self) -> Task<Message> {
        let version = (self.editor.id(), self.editor.revision());
        if self.beside.data.is_of(version) {
            return Task::none();
        }
        let Some(answer) = self.ask_python(0, |engine, file, _| {
            engine.refresh();
            Some(engine.problems(file))
        }) else {
            return Task::none();
        };
        let text = self.editor.document().buffer().text();
        self.beside.data.start(version, &text);
        let (compiled, map) = self.compile_text();
        let check = async move {
            tokio::time::sleep(PAUSE).await;
            python_problems(&compiled, answer.await.unwrap_or_default())
        };
        let (check, handle) = Task::perform(check, move |problems| Message::DataChecked {
            version,
            problems: problems
                .into_iter()
                .map(|mut problem| {
                    problem.range = map.range_to_editor(problem.range);
                    problem
                })
                .collect(),
        })
        .abortable();
        // A new check stops the one that waits.
        self.beside.python_check = Some(handle.abort_on_drop());
        check
    }

    /// Shows the correction of the problem at the cursor. Gives false if there is none.
    pub(super) fn show_file_correction(&mut self) -> bool {
        let Some(correction) = self.beside.data.correction_at(self.cursor().offset()) else {
            return false;
        };
        let revision = self.editor.revision();
        match correction {
            FileCorrection::Text(range, text) => {
                self.corrections_found(revision, range, vec![text], None);
            }
            FileCorrection::Import { module, name } => {
                let text = self.editor.document().buffer().text();
                let Some(import) = import_of(&text, module, &name) else {
                    return false;
                };
                let mut args = FluentArgs::new();
                args.set("name", name);
                self.commands = vec![ListCommand::Insert(import.place, import.text)];
                self.help.completions = Some(CompletionList {
                    from: self.cursor(),
                    to: Some(self.cursor()),
                    items: vec![CompletionItem {
                        label: self.localizer.format("python-import", &args),
                        detail: None,
                        text: String::new(),
                        select: 0..0,
                    }],
                    labels: Labels::Words,
                    selected: 0,
                });
                self.help.is_explicit = false;
            }
        }
        true
    }

    /// Frees the memory of the engine when no Python file is open.
    pub(super) fn stop_python(&mut self) {
        if !self.edits_python() && !self.others.keys().any(|path| is_python(path)) {
            self.beside.python_check = None;
            self.beside.python.stop();
        }
    }

    pub(super) fn python_message(&mut self, message: PythonMessage) -> Task<Message> {
        match message {
            PythonMessage::Completions {
                revision,
                offset,
                is_explicit,
                found,
            } => {
                if revision == self.editor.revision() && offset == self.cursor().offset() {
                    self.help.completions = found.map(|found| self.python_list(found));
                    self.help.is_explicit = is_explicit && self.help.completions.is_some();
                }
            }
            PythonMessage::Labels {
                revision,
                offset,
                is_explicit,
                search,
                found,
            } => {
                if revision == self.editor.revision() && offset == self.cursor().offset() {
                    self.show_book_words(search, found, is_explicit);
                }
            }
            PythonMessage::Hint {
                revision,
                offset,
                found,
            } => {
                let hint = found.map(|signature| {
                    let map = self.preview_map();
                    let open = map.to_editor(signature.open, true);
                    let start = map.to_editor(signature.argument, true);
                    (open, hint(&signature, self.cursor(), Position::new(start)))
                });
                self.show_found_hint(revision, offset, hint);
            }
            PythonMessage::Tooltip {
                position,
                revision,
                found,
            } => {
                if self.help.hovered == Some(position) && revision == self.editor.revision() {
                    self.help.tooltip = found.and_then(|found| tooltip(position, found));
                }
            }
            PythonMessage::Definition { revision, found } => {
                if revision == self.editor.revision() {
                    return self.show_python_definition(found);
                }
            }
        }
        Task::none()
    }

    fn show_python_definition(&mut self, found: Option<Definition>) -> Task<Message> {
        match found {
            Some(Definition::File(path, range)) => self.open_definition(&path, range),
            Some(Definition::Outside(name)) => {
                let mut args = FluentArgs::new();
                args.set("name", name);
                self.report(self.localizer.format("definition-in-python", &args));
                Task::none()
            }
            None => Task::none(),
        }
    }

    fn python_list(&self, found: Completions) -> CompletionList {
        let from = self.preview_map().to_editor(found.from, true);
        CompletionList {
            from: Position::new(from.min(self.cursor().offset())),
            to: None,
            items: found
                .items
                .into_iter()
                .map(|item| CompletionItem {
                    label: item.label,
                    detail: item.detail,
                    select: item.text.len()..item.text.len(),
                    text: item.text,
                })
                .collect(),
            labels: Labels::Code,
            selected: 0,
        }
    }

    /// The text of the open Python file in the style of Ruff.
    pub(super) fn formatted_python(&self, text: &str) -> Option<String> {
        let root = self.project.as_ref()?.root();
        presswork_python_ide::formatted(root, self.python_file()?, text)
    }

    /// The spaces before a new line at the end of a line of Python.
    pub(super) fn python_newline(&self) -> Option<Action> {
        self.python_file()?;
        let text = self.editor.document().buffer().text();
        let spaces = presswork_python_text::indent_after(&text, self.cursor().offset())?;
        Some(Action::Insert(format!("\n{spaces}")))
    }
}

pub(super) fn is_python(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "py" || extension == "pyi")
}

pub(super) fn perform<T: Send + 'static>(
    answer: Option<impl Future<Output = Option<T>> + Send + 'static>,
    message: impl Fn(Option<T>) -> PythonMessage + Send + 'static,
) -> Task<Message> {
    answer.map_or_else(Task::none, |answer| {
        Task::perform(answer, move |found| Message::Python(message(found)))
    })
}

fn tooltip(position: Position, found: Tooltip) -> Option<presswork_editor::Tooltip> {
    let (text, code, docs) = match (found.code, found.docs) {
        (Some(code), docs) => (code, true, docs),
        (None, docs) => (docs?, false, None),
    };
    Some(presswork_editor::Tooltip {
        position,
        text,
        code,
        docs,
    })
}

fn hint(signature: &Signature, line: Position, start: Position) -> Hint {
    let current = signature.current;
    let shown = shown_params(signature.params.len(), current, |index| {
        signature.params[index].default.is_none()
    });
    let words = shown.iter().map(|index| {
        let words = param_text(&signature.params[*index]);
        (words, current == Some(*index))
    });
    let is_short = shown.len() < signature.params.len();
    let param = current.and_then(|index| signature.params.get(index));
    Hint {
        line,
        start,
        parts: call_parts(&signature.name, words.collect(), is_short),
        values: param.and_then(|param| {
            let types = param.types.as_ref()?;
            Some(format!("{}: {types}", param.name))
        }),
        docs: param.and_then(|param| param.docs.clone()),
    }
}

fn param_text(param: &Param) -> String {
    match &param.default {
        Some(default) => format!("{}={default}", param.name),
        None => param.name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use presswork_editor::{CompletionEvent, Editor, MarkKind, VimKey};

    use super::super::data_files::tests::{app, labels, text, type_text};
    use super::super::send;
    use super::super::tests::move_to;
    use super::*;
    use crate::menu::Item;
    use crate::testing::run_task;

    const FILE: &str = "one.py";
    const ADD: &str = "def add(first: int, second: int = 2) -> int:\n    \"\"\"Add two numbers.\"\"\"\n    return first + second\n\n\n";

    /// Gives the messages of the task to the app.
    fn finish(app: &mut App, task: Task<Message>) {
        for message in run_task(task) {
            send(app, message);
        }
    }

    fn opened(text: &str) -> (App, tempfile::TempDir) {
        let (mut app, folder) = app(FILE, text);
        let check = check(&mut app);
        finish(&mut app, check);
        (app, folder)
    }

    /// The check of the text as it is, because `send` drops the task of a check.
    fn check(app: &mut App) -> Task<Message> {
        app.beside.data.clear();
        app.check_file()
    }

    /// Types the text, and waits for the help after it.
    fn typed(app: &mut App, text: &str) {
        type_text(app, text);
        app.help_now(true, false);
    }

    fn hint_words(app: &App) -> Option<String> {
        let (_, hint) = app.help.hint.as_ref()?;
        Some(hint.parts.iter().map(|part| part.text.as_str()).collect())
    }

    #[test]
    fn typing_after_a_period_shows_the_names_of_the_value() {
        let (mut app, _folder) = opened("title = \"Ink\"\ntitle|");

        typed(&mut app, ".");
        typed(&mut app, "upp");
        assert_eq!(labels(&app), ["upper"]);

        send(&mut app, Message::Complete(CompletionEvent::Accept));

        assert_eq!(text(&app), "title = \"Ink\"\ntitle.upper|");
    }

    #[test]
    fn a_name_of_another_open_file_shows_before_a_save() {
        let (mut app, folder) = opened("import two\ntwo.|");
        fs::write(folder.path().join("two.py"), "").unwrap();
        app.refresh_files();
        assert!(app.open_file(Path::new("two.py")));
        type_text(&mut app, "paper = 1\n");
        assert!(app.open_file(Path::new(FILE)));
        let end = app.editor.document().buffer().len();
        send(&mut app, move_to(end));

        typed(&mut app, "pap");

        assert_eq!(labels(&app), ["paper"]);
    }

    #[test]
    fn a_call_shows_its_parameters() {
        let (mut app, _folder) = opened(&format!("{ADD}add|"));

        typed(&mut app, "(");

        assert_eq!(hint_words(&app).as_deref(), Some("add(first, second=2)"));
        let (_, hint) = app.help.hint.as_ref().unwrap();
        assert_eq!(hint.values.as_deref(), Some("first: int"));
    }

    #[test]
    fn a_name_shows_its_type_and_its_docs() {
        let (mut app, _folder) = opened(&format!("{ADD}add(1)|"));

        let task = app.update(Message::Hover(Some(Position::new(ADD.len() + 1))));
        finish(&mut app, task);

        let tooltip = app.help.tooltip.unwrap();
        assert_eq!(tooltip.text, "def add(first: int, second: int = 2) -> int");
        assert!(tooltip.code);
        assert_eq!(tooltip.docs.as_deref(), Some("Add two numbers."));
    }

    #[test]
    fn a_definition_opens_its_file() {
        let (mut app, folder) = opened("from two import paper\npaper|");
        fs::write(folder.path().join("two.py"), "ink = 1\npaper = 2\n").unwrap();
        app.refresh_files();

        let task = app.update(Message::Definition(Position::new(24)));
        finish(&mut app, task);

        assert_eq!(app.active_file(), Some(Path::new("two.py")));
        let selected = app.editor.document().selection().primary();
        assert_eq!(selected.start().offset()..selected.end().offset(), 8..13);
    }

    #[test]
    fn a_name_of_python_tells_where_it_is() {
        let (mut app, _folder) = opened("print(1)|");

        let task = app.update(Message::Definition(Position::new(2)));
        finish(&mut app, task);

        assert_eq!(
            app.shown_notice(),
            Some("print is part of Python or of an installed package.")
        );
    }

    #[test]
    fn a_problem_has_a_mark_and_its_text() {
        let (mut app, _folder) = opened("a = missing|\n");

        let marks = app.marks();
        let marks: Vec<_> = marks
            .iter()
            .map(|mark| {
                (
                    mark.range.start.offset()..mark.range.end.offset(),
                    mark.kind,
                )
            })
            .collect();
        assert_eq!(marks, [(4..11, MarkKind::Error)]);

        send(&mut app, Message::Hover(Some(Position::new(6))));

        assert_eq!(
            app.help.tooltip.unwrap().text,
            "Name `missing` used when not defined."
        );
    }

    /// The words at the cursor and the corrections, after the check of the file.
    fn help_at_cursor(app: &mut App) -> (Option<String>, Vec<String>) {
        let task = check(app);
        finish(app, task);
        let words = app.data_tip(app.cursor().offset());
        let _ = app.request_corrections();
        (words, labels(app).into_iter().map(str::to_owned).collect())
    }

    #[test]
    fn a_length_of_typst_has_a_correction() {
        let (mut app, _folder) = opened("from presswork.typst import cm\n\nassert 3 > 2|cm\n");

        let (words, corrections) = help_at_cursor(&mut app);
        assert_eq!(words.as_deref(), Some("Python has no units. Write cm(2)."));
        assert_eq!(corrections, ["cm(2)"]);
        assert_eq!(app.marks().len(), 1);

        send(&mut app, Message::Complete(CompletionEvent::Accept));
        assert_eq!(
            text(&app),
            "from presswork.typst import cm\n\nassert 3 > cm(2)|\n"
        );
    }

    #[test]
    fn a_name_of_presswork_has_its_import_as_the_correction() {
        let (mut app, _folder) = opened("import json\n\n\na = typ|st.par(\"Ink\")\n");

        let (words, corrections) = help_at_cursor(&mut app);
        assert_eq!(
            words.as_deref(),
            Some("Name `typst` used when not defined.")
        );
        assert_eq!(corrections, ["Import typst"]);

        send(&mut app, Message::Complete(CompletionEvent::Accept));
        assert_eq!(
            text(&app),
            "import json\nfrom presswork import typst\n\n\na = typ|st.par(\"Ink\")\n"
        );
    }

    #[test]
    fn a_block_in_braces_has_words_but_no_correction() {
        let (mut app, _folder) = opened("if 1 |{\n    a = 1\n}\n");

        let (words, corrections) = help_at_cursor(&mut app);

        assert!(
            words
                .unwrap()
                .starts_with("Python has no { } around a block.")
        );
        assert_eq!(corrections, Vec::<String>::new());
    }

    #[test]
    fn a_new_file_starts_a_new_check() {
        let (mut app, folder) = opened("import two\ntwo.paper|\n");
        fs::write(folder.path().join("two.py"), "ink = 1\n").unwrap();
        assert_eq!(app.marks().len(), 0);

        app.refresh_files();
        let task = app.check_file();
        finish(&mut app, task);

        assert_eq!(app.marks().len(), 1);
    }

    #[test]
    fn a_new_check_stops_the_one_that_waits() {
        let (mut app, _folder) = opened("a = 1|\n");
        let first = check(&mut app);
        let second = check(&mut app);

        assert_eq!(run_task(first).len(), 0);
        assert_eq!(run_task(second).len(), 1);
    }

    #[test]
    fn format_writes_the_style_of_ruff() {
        let (mut app, _folder) = opened("a=1|\n");

        send(&mut app, Message::MenuItem(Item::Format));
        assert_eq!(app.editor.document().buffer().to_string(), "a = 1\n");

        send(&mut app, Message::MenuItem(Item::Format));
        assert_eq!(
            app.shown_notice(),
            Some("The file already has the standard format.")
        );
    }

    #[test]
    fn the_first_tests_have_the_standard_format() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("presswork.toml"), "").unwrap();
        let package = "[package]\nname = \"ink\"\nversion = \"0.1.0\"\n";
        fs::write(folder.path().join("typst.toml"), package).unwrap();
        let files = presswork_python::new_files(folder.path());
        let tests: Vec<_> = files.iter().filter(|(path, _)| is_python(path)).collect();

        assert_eq!(tests.len(), 2);
        for (path, text) in tests {
            let formatted = presswork_python_ide::formatted(folder.path(), path, text);
            assert_eq!(formatted.as_ref(), Some(text), "{}", path.display());
        }
    }

    #[test]
    fn a_file_with_a_syntax_error_keeps_its_format() {
        let (mut app, _folder) = opened("a=(|\n");

        send(&mut app, Message::MenuItem(Item::Format));

        assert_eq!(app.editor.document().buffer().to_string(), "a=(\n");
    }

    #[test]
    fn a_line_after_a_colon_starts_a_block() {
        let (mut app, _folder) = opened("if a:|");

        send(&mut app, Message::Editor(Action::Newline));

        assert_eq!(text(&app), "if a:\n    |");
    }

    #[test]
    fn tab_adds_the_step_of_the_file() {
        for (before, after) in [("|", "    |"), ("if a:\n  b\n|", "if a:\n  b\n  |")] {
            let (mut app, _folder) = opened(before);

            send(&mut app, Message::Editor(Action::Indent { out: false }));

            assert_eq!(text(&app), after);
        }
    }

    #[test]
    fn vim_moves_a_line_by_the_step_of_the_file() {
        let (mut app, _folder) = opened("a|");
        send(&mut app, Message::MenuItem(Item::Vim));

        for _ in 0..2 {
            let key = VimKey::Character {
                typed: '>',
                latin: '>',
            };
            send(&mut app, Message::Vim(key));
        }

        assert_eq!(app.editor.document().buffer().to_string(), "    a");
    }

    #[test]
    fn a_typst_file_has_no_python() {
        let (mut app, _folder) = opened("a = 1|");
        assert_eq!(app.language(), Some(Language::Python));

        assert!(app.open_file(Path::new("main.typ")));
        app.editor = Editor::new("a = missing");
        let task = check(&mut app);

        assert_eq!(app.language(), None);
        assert_eq!(run_task(task).len(), 0);
    }
}
