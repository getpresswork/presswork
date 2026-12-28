use std::path::{Path, PathBuf};

use iced::Task;
use iced::widget::operation;
use presswork_editor::Action;
use presswork_text::Position;

use super::{App, EDITOR, Message};
use crate::clipboard_image::Pasted;
use crate::files;
use crate::image_dialog::{self, CAPTION_INPUT, ImageDialog};
use crate::workspace::Workspace;

impl App {
    pub(super) fn pick_image(&mut self) -> Task<Message> {
        let Some(project) = &self.project else {
            return self.tell("image-needs-project");
        };
        let title = self.localizer.text("image-pick");
        let folder = project.root().to_path_buf();
        Task::perform(image_dialog::pick(title, folder), |picked| {
            Message::Image(image_dialog::Message::Picked(picked))
        })
    }

    pub(super) fn paste_other(&self) -> Task<Message> {
        let read = self.opener.clipboard;
        Task::perform(
            async move { tokio::task::spawn_blocking(read).await.ok().flatten() },
            |found| Message::Image(image_dialog::Message::Pasted(found)),
        )
    }

    fn open_image(&mut self, source: Pasted) -> Task<Message> {
        if self.project.is_none() {
            return self.tell("image-needs-project");
        }
        if !self.edits_typst() {
            return self.tell("design-needs-typst");
        }
        let shown = self.select_workspace(Workspace::Write);
        self.dialogs.image = Some(ImageDialog::new(source));
        Task::batch([shown, operation::focus(CAPTION_INPUT)])
    }

    pub(super) fn file_dropped(&mut self, file: PathBuf) -> Task<Message> {
        if file.is_dir() {
            return self.open_recent(file);
        }
        if image_dialog::is_image(&file) {
            return self.open_image(Pasted::File(file));
        }
        if self.project.is_none() {
            return self.tell("image-needs-project");
        }
        self.add_files(Path::new(""), &[file])
    }

    pub(super) fn image_message(&mut self, message: image_dialog::Message) -> Task<Message> {
        match message {
            image_dialog::Message::Picked(None) | image_dialog::Message::Pasted(None) => {
                Task::none()
            }
            image_dialog::Message::Picked(Some(file)) => self.open_image(Pasted::File(file)),
            image_dialog::Message::Pasted(Some(Pasted::File(file))) if file.is_dir() => {
                Task::none()
            }
            image_dialog::Message::Pasted(Some(Pasted::File(file))) => self.file_dropped(file),
            image_dialog::Message::Pasted(Some(image)) => self.open_image(image),
            image_dialog::Message::Insert => self.insert_image(),
            image_dialog::Message::Cancel => {
                self.dialogs.image = None;
                operation::focus(EDITOR)
            }
            message => {
                if let Some(dialog) = &mut self.dialogs.image {
                    dialog.update(message);
                }
                Task::none()
            }
        }
    }

    fn insert_image(&mut self) -> Task<Message> {
        let (Some(dialog), Some(project)) = (&mut self.dialogs.image, &self.project) else {
            return Task::none();
        };
        if !dialog.is_ready() {
            return Task::none();
        }
        let root = project.root().to_path_buf();
        let open = self
            .file
            .clone()
            .unwrap_or_else(|| project.manifest().main.clone());
        let (file, is_new) = match dialog.place(&root) {
            Ok(placed) => placed,
            Err(error) => {
                let words = files::file_error_text(&self.localizer, error, &dialog.name());
                dialog.refuse(words);
                return Task::none();
            }
        };
        let image = dialog.placed(file.clone());
        self.dialogs.image = None;
        let sent = if is_new {
            tracing::info!(path = %file.display(), "Image added");
            self.refresh_files();
            self.add_to_server(&root, &file)
        } else {
            Task::none()
        };
        let text = self.editor.document().buffer().to_string();
        let cursor = self.cursor();
        let code = image.source(&text, &open, cursor.offset());
        let end = code.trim_end().len();
        let edited = self.edit(Action::Replace {
            range: Position::new(cursor.offset())..cursor,
            text: code,
            select: end..end,
        });
        Task::batch([sent, edited, operation::focus(EDITOR)])
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::send;
    use super::*;
    use crate::menu::Item;

    fn opened(text: &str) -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"The Book\"\n",
        )
        .unwrap();
        fs::write(folder.path().join("main.typ"), text).unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        (app, folder)
    }

    fn dropped(app: &mut App, file: PathBuf) {
        let window = app.main_window;
        send(app, Message::FileDropped(window, file));
    }

    fn image(app: &mut App, message: image_dialog::Message) {
        send(app, Message::Image(message));
    }

    fn text_of(app: &App) -> String {
        app.editor.document().buffer().to_string()
    }

    #[test]
    fn a_dropped_image_goes_into_the_project_and_the_text() {
        let (mut app, folder) = opened("");
        let outside = tempfile::tempdir().unwrap();
        let photo = outside.path().join("cat.png");
        fs::write(&photo, [1, 2]).unwrap();

        dropped(&mut app, photo.clone());
        assert!(app.dialogs.image.is_some());
        let caption = image_dialog::Message::Caption("The cat".to_owned());
        image(&mut app, caption);
        image(&mut app, image_dialog::Message::Insert);

        assert!(app.dialogs.image.is_none());
        assert_eq!(
            text_of(&app),
            "#figure(\n  image(\"images/cat.png\"),\n  caption: [The cat],\n)\n"
        );
        assert_eq!(
            fs::read(folder.path().join("images").join("cat.png")).unwrap(),
            [1, 2]
        );
        let project = app.project.as_ref().unwrap();
        let added = Path::new("images").join("cat.png");
        assert!(project.files().contains(&added));

        fs::write(&photo, [3]).unwrap();
        dropped(&mut app, photo);
        image(&mut app, image_dialog::Message::Insert);
        assert!(text_of(&app).contains("#image(\"images/cat-2.png\")"));
    }

    #[test]
    fn an_image_of_the_clipboard_goes_into_the_project() {
        let (mut app, folder) = opened("");
        app.opener.clipboard = || Some(Pasted::Image([7, 8].into()));

        let runtime = tokio::runtime::Runtime::new().unwrap();
        let _guard = runtime.enter();
        for message in crate::testing::run_task(app.update(Message::PasteOther)) {
            send(&mut app, message);
        }
        image(&mut app, image_dialog::Message::Insert);

        assert_eq!(text_of(&app), "#image(\"images/pasted-image.png\")\n");
        let pasted = folder.path().join("images").join("pasted-image.png");
        assert_eq!(fs::read(pasted).unwrap(), [7, 8]);
    }

    #[test]
    fn a_file_of_the_clipboard_works_as_a_dropped_file() {
        let (mut app, folder) = opened("");
        let outside = tempfile::tempdir().unwrap();
        let photo = outside.path().join("cat.png");
        fs::write(&photo, [1]).unwrap();
        let pasted =
            |file: &Path| image_dialog::Message::Pasted(Some(Pasted::File(file.to_path_buf())));

        image(&mut app, image_dialog::Message::Pasted(None));
        image(&mut app, pasted(outside.path()));
        assert!(app.dialogs.image.is_none());
        assert_eq!(app.project.as_ref().unwrap().root(), folder.path());
        image(&mut app, pasted(&photo));

        assert!(app.dialogs.image.is_some());
    }

    #[test]
    fn an_image_of_the_project_stays_where_it_is() {
        let (mut app, folder) = opened("Text.");
        let inside = folder.path().join("dot.svg");
        fs::write(&inside, "<svg/>").unwrap();

        image(&mut app, image_dialog::Message::Picked(Some(inside)));
        image(&mut app, image_dialog::Message::Insert);

        assert!(text_of(&app).starts_with("#image(\"dot.svg\")"));
        assert!(!folder.path().join("images").exists());
    }

    #[test]
    fn an_image_that_is_gone_shows_the_problem_in_the_dialog() {
        let (mut app, _folder) = opened("Text.");
        dropped(&mut app, PathBuf::from("no-folder").join("cat.png"));

        image(&mut app, image_dialog::Message::Insert);
        assert!(app.dialogs.image.is_some());
        assert_eq!(text_of(&app), "Text.");
        let _ = app.escape();

        assert!(app.dialogs.image.is_none());
        image(&mut app, image_dialog::Message::Insert);
        image(&mut app, image_dialog::Message::Picked(None));
        assert_eq!(text_of(&app), "Text.");
    }

    #[test]
    fn a_folder_opens_and_a_different_file_goes_into_the_project() {
        let (mut app, folder) = opened("Text.");
        let (_other, project) = opened("Other.");
        let outside = tempfile::tempdir().unwrap();
        let list = outside.path().join("refs.bib");
        fs::write(&list, "% Works").unwrap();

        dropped(&mut app, list);
        assert!(folder.path().join("refs.bib").is_file());
        dropped(&mut app, project.path().to_path_buf());

        assert_eq!(text_of(&app), "Other.");
    }

    #[test]
    fn a_text_without_a_project_takes_no_image() {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        let words = "Open a project first. Then Presswork can put the image into its folder.";

        send(&mut app, Message::MenuItem(Item::Image));
        assert_eq!(app.notice.as_deref(), Some(words));
        for name in ["cat.png", "refs.bib"] {
            app.notice = None;
            dropped(&mut app, PathBuf::from(name));
            assert_eq!(app.notice.as_deref(), Some(words), "{name}");
        }

        app.notice = None;
        let other = iced::window::Id::unique();
        send(&mut app, Message::FileDropped(other, "cat.png".into()));
        assert_eq!(app.notice, None);
    }
}
