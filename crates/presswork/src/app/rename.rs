use std::collections::BTreeSet;
use std::ops::Range;
use std::path::PathBuf;

use iced::Task;
use iced::widget::operation;
use presswork_editor::Action;
use presswork_text::Position;
use presswork_typst::{LabelPlace, label_places};

use super::{App, EDITOR, Message};
use crate::i18n::FluentArgs;
use crate::rename_dialog::{self, NAME_INPUT, RenameDialog};
use crate::workspace::Workspace;

impl App {
    pub(super) fn start_rename(&mut self) -> Task<Message> {
        if !self.edits_typst() {
            self.notice = Some(self.localizer.text("design-needs-typst"));
            return Task::none();
        }
        let text = self.editor.document().buffer().text();
        let cursor = self.cursor().offset();
        let Some(name) = label_at(&text, cursor) else {
            self.notice = Some(self.localizer.text("rename-needs-label"));
            return Task::none();
        };
        let mut taken = BTreeSet::new();
        let (mut places, mut files, mut defined) = (0, 0, false);
        for (_, found) in self.labels_of_all_files() {
            let count = found.iter().filter(|place| place.name == name).count();
            places += count;
            files += usize::from(count > 0);
            defined |= found
                .iter()
                .any(|place| place.defines && place.name == name);
            taken.extend(
                found
                    .into_iter()
                    .filter(|place| place.defines)
                    .map(|place| place.name),
            );
        }
        if !defined {
            let mut args = FluentArgs::new();
            args.set("name", name);
            self.notice = Some(self.localizer.format("rename-citation", &args));
            return Task::none();
        }
        self.dialogs.rename = Some(RenameDialog::new(name, places, files, taken));
        let workspace = self.select_workspace(Workspace::Write);
        Task::batch([
            workspace,
            operation::focus(NAME_INPUT),
            operation::select_all(NAME_INPUT),
        ])
    }

    pub(super) fn rename_message(&mut self, message: rename_dialog::Message) -> Task<Message> {
        let Some(dialog) = &mut self.dialogs.rename else {
            return Task::none();
        };
        let names = match message {
            rename_dialog::Message::Name(name) => {
                dialog.set_name(name);
                return Task::none();
            }
            rename_dialog::Message::Save => match dialog.names() {
                Some(names) => Some(names),
                None => return Task::none(),
            },
            rename_dialog::Message::Cancel => None,
        };
        self.dialogs.rename = None;
        let renamed = names.map_or_else(Task::none, |(old, new)| self.rename_label(&old, &new));
        Task::batch([renamed, operation::focus(EDITOR)])
    }

    fn rename_label(&mut self, old: &str, new: &str) -> Task<Message> {
        let root = self
            .project
            .as_ref()
            .map(|project| project.root().to_path_buf());
        self.follow_disk();
        for (file, places) in self.labels_of_all_files() {
            let edits: Vec<(Range<usize>, String)> = places
                .into_iter()
                .filter(|place| place.name == old)
                .map(|place| (place.range, new.to_owned()))
                .collect();
            if edits.is_empty() {
                continue;
            }
            let (Some(root), Some(file)) = (&root, file) else {
                let edits = edits
                    .into_iter()
                    .map(|(range, words)| {
                        let range = Position::new(range.start)..Position::new(range.end);
                        (range, words)
                    })
                    .collect();
                return self.edit(Action::ReplaceAll(edits));
            };
            if let Some(problem) = self.edit_project_ranges(root, &file, edits) {
                self.notice = Some(problem);
                break;
            }
        }
        tracing::info!("Label renamed");
        self.request_compile()
    }

    fn labels_of_all_files(&self) -> Vec<(Option<PathBuf>, Vec<LabelPlace>)> {
        let Some(project) = &self.project else {
            let text = self.editor.document().buffer().text();
            return vec![(None, label_places(&text))];
        };
        project
            .files()
            .iter()
            .filter(|file| file.extension().is_some_and(|extension| extension == "typ"))
            .filter_map(|file| {
                let text = self.project_text(project.root(), file)?;
                Some((Some(file.clone()), label_places(&text)))
            })
            .collect()
    }
}

pub(super) fn label_at(text: &str, cursor: usize) -> Option<String> {
    label_places(text)
        .into_iter()
        .find(|place| place.range.start <= cursor + 1 && cursor <= place.range.end + 1)
        .map(|place| place.name)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::super::send;
    use super::*;

    const MAIN: &str = "= Paper <paper>\n#include \"two.typ\"\nSee @paper and @moxon.\n";

    fn opened() -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"The Book\"\n",
        )
        .unwrap();
        fs::write(folder.path().join("main.typ"), MAIN).unwrap();
        fs::write(
            folder.path().join("two.typ"),
            "== Ink <ink>\nAs @paper[Chapter] shows, #ref(<paper>).\n",
        )
        .unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        (app, folder)
    }

    fn rename_at(app: &mut App, offset: usize) {
        send(
            app,
            Message::Editor(Action::MoveTo {
                position: Position::new(offset),
                extend: false,
                goal: None,
            }),
        );
        send(app, Message::MenuItem(crate::menu::Item::RenameLabel));
    }

    fn text(app: &App) -> String {
        app.editor.document().buffer().to_string()
    }

    #[test]
    fn a_label_changes_in_all_files_with_its_references() {
        let (mut app, folder) = opened();
        let reference = MAIN.find("@paper").unwrap() + 3;
        rename_at(&mut app, reference);
        assert!(app.dialogs.rename.is_some());

        send(
            &mut app,
            Message::Rename(rename_dialog::Message::Name("stock".to_owned())),
        );
        send(&mut app, Message::Rename(rename_dialog::Message::Save));

        assert!(app.dialogs.rename.is_none());
        assert_eq!(
            text(&app),
            "= Paper <stock>\n#include \"two.typ\"\nSee @stock and @moxon.\n"
        );
        assert_eq!(
            &*app
                .project_text(folder.path(), Path::new("two.typ"))
                .unwrap(),
            "== Ink <ink>\nAs @stock[Chapter] shows, #ref(<stock>).\n"
        );
        assert_eq!(app.notice, None);
    }

    #[test]
    fn a_used_name_stays_in_the_dialog_and_escape_closes_it() {
        let (mut app, _folder) = opened();
        rename_at(&mut app, 10);

        send(
            &mut app,
            Message::Rename(rename_dialog::Message::Name("ink".to_owned())),
        );
        send(&mut app, Message::Rename(rename_dialog::Message::Save));
        assert!(app.dialogs.rename.is_some());

        send(&mut app, Message::Escape);
        assert!(app.dialogs.rename.is_none());
        assert_eq!(text(&app), MAIN);
    }

    #[test]
    fn a_citation_and_plain_text_have_no_label_to_rename() {
        let (mut app, _folder) = opened();
        rename_at(&mut app, MAIN.find("@moxon").unwrap() + 2);
        assert!(app.dialogs.rename.is_none());
        assert_eq!(
            app.notice.as_deref(),
            Some("moxon is a citation key. Change it in the library or in the bibliography file.")
        );

        rename_at(&mut app, 3);
        assert!(app.dialogs.rename.is_none());
        assert!(
            app.notice
                .as_deref()
                .is_some_and(|notice| notice.starts_with("Put the cursor"))
        );
    }

    #[test]
    fn a_label_of_the_scratchpad_changes_in_the_editor() {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(&mut app, Message::Editor(Action::SelectAll));
        send(
            &mut app,
            Message::Editor(Action::Insert("= One <one>\n@one".to_owned())),
        );
        rename_at(&mut app, 8);

        send(
            &mut app,
            Message::Rename(rename_dialog::Message::Name("two".to_owned())),
        );
        send(&mut app, Message::Rename(rename_dialog::Message::Save));

        assert_eq!(text(&app), "= One <two>\n@two");
    }
}
