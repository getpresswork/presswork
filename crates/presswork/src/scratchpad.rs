use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use presswork_editor::Editor;
use presswork_project::{read_kept_text, write_kept_text};

use crate::disk::{self, Disk};

pub(crate) const SAMPLE: &str = include_str!("../samples/scratch.typ");
const FILE: &str = "scratchpad.typ";

#[derive(Debug, Default)]
pub(crate) struct Scratchpad {
    file: Option<PathBuf>,
    kept: Option<(u64, u64)>,
    disk: Arc<Disk<Copy>>,
}

#[derive(Debug)]
struct Copy {
    file: PathBuf,
    text: Arc<str>,
}

impl disk::Kept for Copy {
    fn write(&self) -> io::Result<()> {
        write_kept_text(&self.file, &self.text)
    }
}

impl Scratchpad {
    pub(crate) fn new(file: Option<PathBuf>) -> Self {
        Self {
            file,
            ..Self::default()
        }
    }

    pub(crate) fn text(&self) -> String {
        self.file
            .as_deref()
            .and_then(read_kept_text)
            .unwrap_or_else(|| SAMPLE.to_owned())
    }

    pub(crate) fn is_kept(&self) -> bool {
        self.file.is_some()
    }

    /// Gives the file to a different window. The newest text is then on the disk.
    pub(crate) fn release(&mut self) -> Option<PathBuf> {
        self.disk.finish();
        self.kept = None;
        self.file.take()
    }

    pub(crate) fn mark_kept(&mut self, editor: &Editor) {
        self.kept = Some((editor.id(), editor.revision()));
    }

    /// Keeps the text without a wait for the disk, because a person can type in a text of
    /// 16,000 lines. If the disk is slower than the edits, it gets only the newest text.
    pub(crate) fn keep_soon(&mut self, editor: &Editor) {
        if let Some(copy) = self.changed(editor) {
            Disk::write_soon(&self.disk, copy);
        }
    }

    /// Keeps the text now.
    pub(crate) fn keep(&mut self, editor: &Editor) {
        if let Some(copy) = self.changed(editor) {
            // The disk writes a warning for an error.
            let _ = self.disk.write(&self.disk.number(copy));
        }
        self.disk.finish();
    }

    fn changed(&mut self, editor: &Editor) -> Option<Copy> {
        let file = self.file.as_ref()?;
        let mark = (editor.id(), editor.revision());
        if self.kept == Some(mark) {
            return None;
        }
        self.kept = Some(mark);
        Some(Copy {
            file: file.clone(),
            text: editor.document().buffer().text(),
        })
    }
}

#[cfg(test)]
impl Scratchpad {
    /// Waits for the thread that writes.
    pub(crate) fn settle(&self) {
        self.disk.settle();
    }
}

pub(crate) fn scratchpad_file() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|folders| folders.data_dir().join(FILE))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn a_released_scratchpad_writes_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let mut scratchpad = Scratchpad::new(Some(file.clone()));
        assert!(scratchpad.is_kept());

        assert_eq!(scratchpad.release(), Some(file.clone()));
        scratchpad.keep(&Editor::new("Other text"));

        assert!(!scratchpad.is_kept());
        assert!(!file.exists());
    }

    #[test]
    fn a_new_scratchpad_shows_the_sample() {
        let folder = tempfile::tempdir().unwrap();

        let scratchpad = Scratchpad::new(Some(folder.path().join(FILE)));

        assert_eq!(scratchpad.text(), SAMPLE);
    }

    #[test]
    fn the_scratchpad_keeps_the_text_of_the_editor() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("data").join(FILE);
        let mut scratchpad = Scratchpad::new(Some(file.clone()));

        scratchpad.keep(&Editor::new("= Idea"));

        assert_eq!(fs::read_to_string(&file).unwrap(), "= Idea");
        assert_eq!(Scratchpad::new(Some(file)).text(), "= Idea");
    }

    #[test]
    fn an_editor_without_changes_is_not_written_again() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let mut scratchpad = Scratchpad::new(Some(file.clone()));
        let editor = Editor::new("= Idea");
        scratchpad.keep(&editor);
        fs::remove_file(&file).unwrap();

        scratchpad.keep(&editor);

        assert!(!file.exists());
    }

    #[test]
    fn an_edit_goes_to_the_disk_without_a_wait() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let mut scratchpad = Scratchpad::new(Some(file.clone()));

        scratchpad.keep_soon(&Editor::new("= Idea"));
        scratchpad.settle();

        assert_eq!(fs::read_to_string(&file).unwrap(), "= Idea");
    }

    #[test]
    fn a_release_waits_for_the_newest_text() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let mut scratchpad = Scratchpad::new(Some(file.clone()));
        for text in ["a", "ab", "abc", "abcd"] {
            scratchpad.keep_soon(&Editor::new(text));
        }

        assert_eq!(scratchpad.release(), Some(file.clone()));

        assert_eq!(fs::read_to_string(&file).unwrap(), "abcd");
    }

    #[test]
    fn without_a_file_nothing_is_written() {
        let mut scratchpad = Scratchpad::default();

        scratchpad.keep(&Editor::new("= Idea"));

        assert_eq!(scratchpad.text(), SAMPLE);
    }
}
