use std::collections::HashMap;
use std::fs;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

use presswork_editor::Editor;

use crate::{recovery, sidecar};

pub(crate) const PAUSE: Duration = Duration::from_secs(1);
pub(crate) const TICK: Duration = Duration::from_millis(250);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Wait,
    Keep,
    Save,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Disk {
    Same,
    Changed,
    Unreadable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hold {
    Failed(u64),
    Changed,
}

#[derive(Debug, Default)]
pub(crate) struct Autosave {
    disk: HashMap<u64, Option<u64>>,
    held: HashMap<u64, Hold>,
    versions: Vec<(u64, u64)>,
    changed: Option<Instant>,
    kept: Option<Instant>,
}

impl Autosave {
    pub(crate) fn tick(&mut self, versions: Vec<(u64, u64)>, now: Instant) -> Step {
        if self.versions == versions {
            let quiet = self
                .changed
                .is_some_and(|changed| now.duration_since(changed) >= PAUSE);
            if quiet {
                return Step::Save;
            }
        } else {
            self.versions = versions;
            self.changed = Some(now);
        }
        let kept = *self.kept.get_or_insert(now);
        if now.duration_since(kept) < recovery::PAUSE {
            return Step::Wait;
        }
        self.kept = Some(now);
        Step::Keep
    }

    pub(crate) fn read(&mut self, editor: &Editor, text: &str) {
        self.disk.insert(editor.id(), Some(mark(text.as_bytes())));
    }

    pub(crate) fn meet(&mut self, editor: &Editor, path: &Path) {
        if !self.disk.contains_key(&editor.id()) {
            self.look(editor, path);
        }
    }

    pub(crate) fn look(&mut self, editor: &Editor, path: &Path) {
        if let Ok(found) = on_disk(path) {
            self.disk.insert(editor.id(), found);
        }
    }

    pub(crate) fn wrote(&mut self, editor: &Editor) {
        let document = editor.document();
        let text = sidecar::file_text(&document.buffer().to_string(), document.suggestions());
        self.read(editor, &text);
        self.held.remove(&editor.id());
    }

    pub(crate) fn took(&mut self, editor: &Editor, text: &str) {
        self.read(editor, text);
        self.held.remove(&editor.id());
    }

    pub(crate) fn follow(&mut self, editor: &Editor, saved: u64) {
        if editor.revision() == saved {
            self.wrote(editor);
        }
    }

    pub(crate) fn compare(&self, editor: &Editor, path: &Path) -> Disk {
        match on_disk(path) {
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "The file on the disk was not read");
                Disk::Unreadable
            }
            Ok(found)
                if self
                    .disk
                    .get(&editor.id())
                    .is_some_and(|known| *known != found) =>
            {
                Disk::Changed
            }
            Ok(_) => Disk::Same,
        }
    }

    pub(crate) fn may_save(&self, editor: &Editor, again: bool) -> bool {
        match self.held.get(&editor.id()) {
            None => true,
            Some(Hold::Failed(revision)) => again || *revision != editor.revision(),
            Some(Hold::Changed) => false,
        }
    }

    pub(crate) fn waits(&self, editor: &Editor) -> bool {
        self.held.get(&editor.id()) == Some(&Hold::Changed)
    }

    pub(crate) fn is_held(&self, editor: &Editor) -> bool {
        self.held.contains_key(&editor.id())
    }

    pub(crate) fn fail(&mut self, editor: &Editor) -> bool {
        let hold = Hold::Failed(editor.revision());
        !matches!(self.held.insert(editor.id(), hold), Some(Hold::Failed(_)))
    }

    pub(crate) fn stop(&mut self, editor: &Editor) -> bool {
        self.held.insert(editor.id(), Hold::Changed) != Some(Hold::Changed)
    }

    pub(crate) fn keep_only(&mut self, open: &[u64]) {
        self.disk.retain(|id, _| open.contains(id));
        self.held.retain(|id, _| open.contains(id));
    }
}

fn mark(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

fn on_disk(path: &Path) -> io::Result<Option<u64>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(mark(&bytes))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use presswork_editor::Action;

    use super::*;

    fn typed(editor: &mut Editor, text: &str) {
        editor
            .perform(Action::Insert(text.to_owned()), Instant::now())
            .unwrap();
    }

    #[test]
    fn the_text_is_saved_one_second_after_the_last_change() {
        let mut autosave = Autosave::default();
        let start = Instant::now();
        let half = PAUSE / 2;

        assert_eq!(autosave.tick(vec![(1, 1)], start), Step::Wait);
        assert_eq!(autosave.tick(vec![(1, 1)], start + half), Step::Wait);
        assert_eq!(autosave.tick(vec![(1, 2)], start + half), Step::Wait);
        assert_eq!(autosave.tick(vec![(1, 2)], start + PAUSE), Step::Wait);
        assert_eq!(
            autosave.tick(vec![(1, 2)], start + half + PAUSE),
            Step::Save
        );
    }

    #[test]
    fn text_that_changes_without_a_pause_goes_into_the_recovery_copy() {
        let mut autosave = Autosave::default();
        let start = Instant::now();
        assert_eq!(autosave.tick(vec![(1, 1)], start), Step::Wait);

        let later = start + recovery::PAUSE;

        assert_eq!(autosave.tick(vec![(1, 2)], later), Step::Keep);
        assert_eq!(autosave.tick(vec![(1, 3)], later + TICK), Step::Wait);
    }

    #[test]
    fn a_change_of_another_program_is_found_on_the_disk() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("main.typ");
        fs::write(&path, "= Book").unwrap();
        let editor = Editor::new("= Book");
        let mut autosave = Autosave::default();
        autosave.read(&editor, "= Book");
        assert_eq!(autosave.compare(&editor, &path), Disk::Same);

        fs::write(&path, "= Another book").unwrap();
        assert_eq!(autosave.compare(&editor, &path), Disk::Changed);
        fs::remove_file(&path).unwrap();
        assert_eq!(autosave.compare(&editor, &path), Disk::Changed);
        fs::create_dir(&path).unwrap();
        assert_ne!(autosave.compare(&editor, &path), Disk::Same);
    }

    #[test]
    fn the_text_that_presswork_wrote_is_not_a_change_of_another_program() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("main.typ");
        let mut editor = Editor::new("= Book");
        let mut autosave = Autosave::default();
        autosave.read(&editor, "= Book");
        typed(&mut editor, "x");
        fs::write(&path, "x= Book").unwrap();

        autosave.follow(&editor, 0);
        assert_eq!(autosave.compare(&editor, &path), Disk::Changed);
        autosave.follow(&editor, editor.revision());

        assert_eq!(autosave.compare(&editor, &path), Disk::Same);
    }

    #[test]
    fn a_problem_is_told_one_time_until_the_file_is_saved() {
        let mut editor = Editor::new("= Book");
        let mut autosave = Autosave::default();
        typed(&mut editor, "x");

        assert!(autosave.fail(&editor));
        assert!(!autosave.may_save(&editor, false));
        assert!(autosave.may_save(&editor, true));
        typed(&mut editor, "y");
        assert!(autosave.may_save(&editor, false));
        assert!(!autosave.fail(&editor));

        autosave.wrote(&editor);
        assert!(!autosave.is_held(&editor));
        assert!(autosave.fail(&editor));
    }

    #[test]
    fn a_file_that_another_program_changed_waits_for_a_person() {
        let mut editor = Editor::new("= Book");
        let mut autosave = Autosave::default();

        assert!(autosave.stop(&editor));
        assert!(!autosave.stop(&editor));
        typed(&mut editor, "x");
        assert!(!autosave.may_save(&editor, true));
        autosave.keep_only(&[editor.id()]);
        assert!(autosave.is_held(&editor));

        autosave.wrote(&editor);
        assert!(autosave.may_save(&editor, false));
    }
}
