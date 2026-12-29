use std::ops::Range;
use std::path::Path;

use iced::Task;
use presswork_editor::{Action, CompletionItem, CompletionList, Labels};
use presswork_text::{Position, line_replacements};
use presswork_typst::{SourceCheck, formatted};

use super::{App, EditMode, ListCommand, Message};
use crate::design_dialog::difference;
use crate::i18n::FluentArgs;
use crate::toolchain_panel::sentence;

impl App {
    pub(super) fn format_file(&mut self) -> Task<Message> {
        if !self.edits_typst() && !self.edits_python() {
            self.notice = Some(self.localizer.text("format-other-file"));
            return Task::none();
        }
        let document = self.editor.document();
        // The text of a suggestion to delete is still in the file.
        if self.edit_mode == EditMode::Suggest || !document.suggestions().is_empty() {
            self.notice = Some(self.localizer.text("format-suggestions"));
            return Task::none();
        }
        let text = document.buffer().to_string();
        let formatted = if self.edits_python() {
            self.formatted_python(&text)
        } else {
            formatted(&text)
        };
        let Some(formatted) = formatted else {
            self.notice = Some(self.localizer.text("format-error"));
            return Task::none();
        };
        let edits = format_edits(&text, &formatted);
        if edits.is_empty() {
            self.notice = Some(self.localizer.text("format-same"));
            return Task::none();
        }
        self.write_in_editor(Action::ReplaceAll(edits))
    }

    /// Shows the correction of a problem in the Typst source, and the command that
    /// stops its check.
    pub(super) fn show_source_choices(
        &mut self,
        range: &Range<usize>,
        check: SourceCheck,
        text: Option<String>,
    ) {
        let mut items: Vec<CompletionItem> = text
            .into_iter()
            .map(|text| CompletionItem {
                label: self
                    .localizer
                    .text(&format!("source-correct-{}", check.name())),
                detail: None,
                select: text.len()..text.len(),
                text,
            })
            .collect();
        self.commands = Vec::new();
        if self.project.is_some() {
            items.push(CompletionItem {
                label: self.localizer.text("source-ignore"),
                detail: Some(self.localizer.text("source-ignore-detail")),
                text: String::new(),
                select: 0..0,
            });
            self.commands.push(ListCommand::IgnoreCheck(check));
        }
        if items.is_empty() {
            self.show_no_corrections();
            return;
        }
        self.help.completions = Some(CompletionList {
            from: Position::new(range.start),
            to: Some(Position::new(range.end)),
            items,
            labels: Labels::Words,
            selected: 0,
        });
        self.help.is_explicit = false;
    }

    pub(super) fn ignore_check(&mut self, check: SourceCheck) -> Task<Message> {
        if self.server_project.is_some() {
            self.keep_server_files();
        }
        let manifest = Path::new(presswork_project::MANIFEST);
        if self.changed_files().iter().any(|file| file == manifest) {
            self.notice = Some(self.localizer.text("source-ignore-unsaved"));
            return Task::none();
        }
        let Some(project) = &mut self.project else {
            return Task::none();
        };
        if let Err(error) = project.ignore_check(check.name()) {
            tracing::warn!(%error, "The source check was not ignored");
            let mut args = FluentArgs::new();
            args.set("error", sentence(&error.to_string()));
            self.notice = Some(self.localizer.format("source-ignore-error", &args));
            return Task::none();
        }
        Task::batch([self.manifest_written(), self.proofread()])
    }
}

/// Each edit has only the characters that change, so the cursor keeps its place.
fn format_edits(text: &str, formatted: &str) -> Vec<(Range<Position>, String)> {
    line_replacements(text, formatted)
        .into_iter()
        .filter_map(|(lines, new)| {
            let (range, new) = difference(&text[lines.clone()], &new)?;
            let start = lines.start + range.start;
            let end = lines.start + range.end;
            Some((Position::new(start)..Position::new(end), new))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use presswork_editor::{Editor, MarkKind};
    use presswork_typst::SourceRange;

    use super::super::readiness::Check;
    use super::super::send;
    use super::*;
    use crate::menu::Item;

    const MAIN: &str = "#let spare = 1\nOne #footnote[A] word.\n";

    fn app(text: &str) -> App {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        app.editor = Editor::new(text);
        app
    }

    fn opened(main: &str) -> (App, tempfile::TempDir) {
        opened_with("[project]\nname = \"The Book\"\n", main)
    }

    fn opened_with(manifest: &str, main: &str) -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("presswork.toml"), manifest).unwrap();
        fs::write(folder.path().join("main.typ"), main).unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        check(&mut app);
        (app, folder)
    }

    fn check(app: &mut App) {
        app.compile_now();
        app.proofread_now();
    }

    fn text_of(app: &App) -> String {
        app.editor.document().buffer().to_string()
    }

    fn move_to(app: &mut App, offset: usize) {
        send(
            app,
            Message::Editor(Action::MoveTo {
                position: Position::new(offset),
                extend: false,
                goal: None,
            }),
        );
    }

    fn choose(app: &mut App, label: &str) {
        app.correct_now();
        let list = app.help.completions.as_ref().expect("the list is open");
        let index = list
            .items
            .iter()
            .position(|item| item.label == label)
            .expect("the list has the item");
        send(
            app,
            Message::Complete(presswork_editor::CompletionEvent::Choose(index)),
        );
    }

    #[test]
    fn the_format_changes_the_file_and_one_undo_brings_it_back() {
        let text = "#let  a=1\nText stays.\n#rect( width:1pt )\n";
        let mut app = app(text);
        move_to(&mut app, text.find("stays").unwrap());

        send(&mut app, Message::MenuItem(Item::Format));

        assert_eq!(
            text_of(&app),
            "#let a = 1\nText stays.\n#rect(width: 1pt)\n"
        );
        let cursor = app.cursor().offset();
        assert!(text_of(&app)[cursor..].starts_with("stays."));
        send(&mut app, Message::Editor(Action::Undo));
        assert_eq!(text_of(&app), text);
        assert_eq!(app.notice, None);
    }

    #[test]
    fn a_file_that_cannot_change_tells_why() {
        for (text, notice) in [
            ("#let a = (1,\n", "format-error"),
            ("#let a = 1\n", "format-same"),
        ] {
            let mut app = app(text);
            send(&mut app, Message::MenuItem(Item::Format));
            assert_eq!(app.notice, Some(app.localizer.text(notice)));
            assert_eq!(text_of(&app), text);
        }
    }

    #[test]
    fn a_file_with_suggestions_keeps_its_format() {
        let mut app = app("#let  a=1\n");
        app.suggest_as("Ada");

        send(&mut app, Message::MenuItem(Item::Format));

        assert_eq!(app.notice, Some(app.localizer.text("format-suggestions")));
        assert_eq!(text_of(&app), "#let  a=1\n");
    }

    #[test]
    fn a_table_of_data_gets_no_format() {
        let (mut app, folder) = opened("Text.\n");
        fs::write(folder.path().join("data.csv"), "a,  b\n").unwrap();
        send(
            &mut app,
            Message::Files(crate::file_panel::Message::Open("data.csv".into())),
        );

        send(&mut app, Message::MenuItem(Item::Format));

        assert_eq!(app.notice, Some(app.localizer.text("format-other-file")));
    }

    #[test]
    fn a_source_problem_has_a_mark_and_a_count() {
        let (mut app, _folder) = opened(MAIN);

        let styles = app
            .marks()
            .into_iter()
            .filter(|mark| mark.kind == MarkKind::Style)
            .count();
        assert_eq!(styles, 2);
        assert!(app.open_checks().contains(&(Check::Source, 2)));
        assert_eq!(
            app.proofreader.source_problems()[0].source,
            SourceRange::Main(5..10)
        );

        send(&mut app, Message::ShowCheck(Check::Source));
        assert_eq!(app.editor.selected_text(), "spare");
    }

    #[test]
    fn a_correction_removes_the_space_before_a_footnote() {
        let (mut app, _folder) = opened(MAIN);
        move_to(&mut app, MAIN.find(" #footnote").unwrap());
        let label = app.localizer.text("source-correct-space-before-footnote");

        choose(&mut app, &label);

        assert_eq!(text_of(&app), "#let spare = 1\nOne#footnote[A] word.\n");
    }

    #[test]
    fn the_project_can_stop_a_check() {
        let (mut app, folder) = opened(MAIN);
        move_to(&mut app, 6);
        let label = app.localizer.text("source-ignore");

        choose(&mut app, &label);
        check(&mut app);

        let manifest = fs::read_to_string(folder.path().join("presswork.toml")).unwrap();
        assert!(manifest.ends_with("[source]\nignore = [\"unused-variable\"]\n"));
        assert!(app.open_checks().contains(&(Check::Source, 1)));
    }

    #[test]
    fn a_check_that_the_project_uses_can_stop_again() {
        let settings = "[project]\nname = \"Book\"\n\n[source]\nuse = [\"hyphen-as-dash\"]\n";
        let (mut app, folder) = opened_with(settings, "The ink - it was old - dried.");
        assert!(app.open_checks().contains(&(Check::Source, 2)));

        let _ = app.ignore_check(SourceCheck::HyphenAsDash);
        check(&mut app);

        let changed = fs::read_to_string(folder.path().join("presswork.toml")).unwrap();
        assert!(changed.ends_with("[source]\nuse = []\n"));
        assert!(
            app.open_checks()
                .iter()
                .all(|(check, _)| *check != Check::Source)
        );
    }

    #[test]
    fn a_change_that_is_not_saved_keeps_the_manifest() {
        let (mut app, folder) = opened(MAIN);
        send(
            &mut app,
            Message::Files(crate::file_panel::Message::Open("presswork.toml".into())),
        );
        send(
            &mut app,
            Message::Editor(Action::Insert("# A\n".to_owned())),
        );

        let _ = app.ignore_check(SourceCheck::UnusedVariable);

        assert_eq!(
            app.notice,
            Some(app.localizer.text("source-ignore-unsaved"))
        );
        let manifest = fs::read_to_string(folder.path().join("presswork.toml")).unwrap();
        assert!(!manifest.contains("ignore"));
    }

    #[test]
    fn a_text_without_a_project_has_only_corrections() {
        let mut app = app(MAIN);
        check(&mut app);
        move_to(&mut app, 6);

        app.correct_now();

        assert!(app.help.completions.is_none());
    }

    #[test]
    fn each_check_has_its_texts() {
        let app = app("");
        for check in SourceCheck::ALL {
            let id = format!("source-{}", check.name());
            assert_ne!(app.localizer.text(&id), id);
        }
        for check in [
            SourceCheck::HeadingWithoutSpace,
            SourceCheck::SpaceBeforeFootnote,
            SourceCheck::LostCharacter,
            SourceCheck::LostLabel,
            SourceCheck::CommentInText,
            SourceCheck::AccidentalList,
            SourceCheck::QuotesInString,
            SourceCheck::ApostropheAtStart,
            SourceCheck::SpaceFromFunction,
            SourceCheck::RepeatedSupplement,
            SourceCheck::TypedReference,
            SourceCheck::TypedHeadingNumber,
            SourceCheck::HyphenAsDash,
            SourceCheck::SpaceBeforeUnit,
        ] {
            let id = format!("source-correct-{}", check.name());
            assert_ne!(app.localizer.text(&id), id);
        }
        for id in [
            "source-ignore",
            "source-ignore-detail",
            "source-ignore-error",
            "source-ignore-unsaved",
            "format-suggestions",
            "format-error",
            "format-same",
            "readiness-source",
        ] {
            assert_ne!(app.localizer.text(id), id);
        }
    }
}
