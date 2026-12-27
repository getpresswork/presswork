use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use presswork_editor::Editor;
use presswork_text::Buffer;
use presswork_typst::changed_pages;
use serde::{Deserialize, Serialize};

use crate::versions::{local_file, write_local};

const LOCKS: &str = "page-locks.json";
const EXPORTS: &str = "exported-pages.json";

/// The text of an open file at the start of a compilation.
#[derive(Debug, Clone)]
pub(crate) struct OpenText {
    pub(crate) file: PathBuf,
    pub(crate) editor: u64,
    /// The number of changes that did not come from this editor.
    pub(crate) arrived: u64,
    pub(crate) text: Buffer,
}

impl OpenText {
    pub(crate) fn of(file: &Path, editor: &Editor) -> Self {
        Self {
            file: file.to_path_buf(),
            editor: editor.id(),
            arrived: editor.arrived(),
            text: editor.document().buffer().clone(),
        }
    }

    /// A different text of the same file stays, because the file changed on the disk.
    pub(crate) fn join(self, texts: &mut Vec<Self>) {
        match texts.iter_mut().find(|old| old.file == self.file) {
            Some(old) if old.text == self.text => *old = self,
            Some(_) => {}
            None => texts.push(self),
        }
    }
}

/// The pages that must stay as they are, and what the last edit did to them.
#[derive(Debug, Default)]
pub(crate) struct PageLocks {
    locked: BTreeMap<usize, u128>,
    pages: Vec<u128>,
    edited: Vec<usize>,
    /// The changed pages that a notice told about.
    told: BTreeSet<usize>,
    /// The texts of the last compilation in which each locked page was correct.
    intact: Option<Vec<OpenText>>,
}

#[derive(Serialize, Deserialize)]
struct Record {
    pages: BTreeMap<usize, String>,
}

#[derive(Default, Serialize, Deserialize)]
struct Exported {
    profiles: BTreeMap<String, Vec<String>>,
}

impl PageLocks {
    pub(crate) fn load(root: &Path) -> Self {
        let record: Option<Record> = read(root, LOCKS);
        let locked = record.map_or_else(BTreeMap::new, |record| {
            record
                .pages
                .into_iter()
                .filter_map(|(number, print)| Some((number.checked_sub(1)?, parsed(&print)?)))
                .collect()
        });
        Self {
            locked,
            ..Self::default()
        }
    }

    pub(crate) fn save(&self, root: &Path) -> io::Result<()> {
        let pages = self
            .locked
            .iter()
            .map(|(page, print)| (page + 1, written(*print)))
            .collect();
        write(root, LOCKS, &Record { pages })
    }

    pub(crate) fn page_count(&self) -> usize {
        self.pages.len()
    }

    pub(crate) fn pages(&self) -> &[u128] {
        &self.pages
    }

    pub(crate) fn locked(&self) -> Vec<usize> {
        self.locked.keys().copied().collect()
    }

    /// The pages that the last edit changed.
    pub(crate) fn edited(&self) -> &[usize] {
        &self.edited
    }

    /// The locked pages that are not the same as at the time of the lock.
    pub(crate) fn changed(&self) -> Vec<usize> {
        if self.pages.is_empty() {
            return Vec::new();
        }
        self.locked
            .iter()
            .filter(|(page, print)| self.pages.get(**page) != Some(*print))
            .map(|(page, _)| *page)
            .collect()
    }

    pub(crate) fn lock(&mut self, pages: &[usize], texts: Option<Vec<OpenText>>) {
        for page in pages {
            if let Some(print) = self.pages.get(*page) {
                self.locked.insert(*page, *print);
            } else {
                self.locked.remove(page);
            }
        }
        self.settle(texts);
    }

    pub(crate) fn unlock(&mut self, pages: &[usize], texts: Option<Vec<OpenText>>) {
        self.locked.retain(|page, _| !pages.contains(page));
        self.settle(texts);
    }

    fn settle(&mut self, texts: Option<Vec<OpenText>>) {
        if self.changed().is_empty() {
            self.told.clear();
            if texts.is_some() {
                self.intact = texts;
            }
        }
    }

    /// Compares the new pages with the pages before them and with the locks. The
    /// result is `true` if a notice must tell about a page.
    pub(crate) fn follow(&mut self, pages: Vec<u128>, texts: Option<Vec<OpenText>>) -> bool {
        if !self.pages.is_empty() && self.pages != pages {
            self.edited = changed_pages(&self.pages, &pages);
        }
        self.pages = pages;
        let changed: BTreeSet<usize> = self.changed().into_iter().collect();
        self.settle(texts);
        let tells = !changed.is_subset(&self.told);
        if tells {
            self.told = changed;
        }
        tells
    }

    pub(crate) fn intact(&self) -> Option<&[OpenText]> {
        self.intact.as_deref()
    }

    /// The text of a file at the time that it opens is the text in the pages.
    pub(crate) fn opened(&mut self, text: OpenText) {
        if let Some(texts) = &mut self.intact {
            text.join(texts);
        }
    }
}

/// The pages of the last complete export of each profile.
#[derive(Debug, Default)]
pub(crate) struct ExportedPages(BTreeMap<String, Vec<u128>>);

impl ExportedPages {
    pub(crate) fn load(root: &Path) -> Self {
        let exported: Exported = read(root, EXPORTS).unwrap_or_default();
        Self(
            exported
                .profiles
                .into_iter()
                .filter_map(|(name, pages)| {
                    let pages: Option<Vec<u128>> =
                        pages.iter().map(|print| parsed(print)).collect();
                    Some((name, pages?))
                })
                .collect(),
        )
    }

    pub(crate) fn of(&self, profile: &str) -> Option<&[u128]> {
        self.0.get(profile).map(Vec::as_slice)
    }

    pub(crate) fn keep(&mut self, root: &Path, profile: &str, pages: Vec<u128>) -> io::Result<()> {
        self.0.insert(profile.to_owned(), pages);
        let profiles = self
            .0
            .iter()
            .map(|(name, pages)| (name.clone(), pages.iter().copied().map(written).collect()))
            .collect();
        write(root, EXPORTS, &Exported { profiles })
    }
}

fn read<T: for<'a> Deserialize<'a>>(root: &Path, name: &str) -> Option<T> {
    let text = fs::read_to_string(local_file(root, name)).ok()?;
    match serde_json::from_str(&text) {
        Ok(record) => Some(record),
        Err(error) => {
            tracing::warn!(%error, name, "The file with the pages was not read");
            None
        }
    }
}

fn write(root: &Path, name: &str, record: &impl Serialize) -> io::Result<()> {
    write_local(root, name, &serde_json::to_string(record)?)
}

fn written(print: u128) -> String {
    format!("{print:032x}")
}

fn parsed(print: &str) -> Option<u128> {
    u128::from_str_radix(print, 16).ok()
}

/// Reads page numbers such as `1-48, 52`. The result has the index of each page.
pub(crate) fn parse_pages(text: &str, count: usize) -> Option<Vec<usize>> {
    let mut pages = BTreeSet::new();
    for part in text
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let (first, last) = part.split_once(['-', '–']).unwrap_or((part, part));
        let first: usize = first.trim().parse().ok()?;
        let last: usize = last.trim().parse().ok()?;
        if first == 0 || first > last || last > count {
            return None;
        }
        pages.extend(first - 1..last);
    }
    (!pages.is_empty()).then(|| pages.into_iter().collect())
}

/// Writes the numbers of sorted pages, for example `12, 14–16`.
pub(crate) fn page_numbers(pages: &[usize]) -> String {
    let mut parts: Vec<(usize, usize)> = Vec::new();
    for page in pages {
        match parts.last_mut() {
            Some((_, last)) if *last + 1 == *page => *last = *page,
            _ => parts.push((*page, *page)),
        }
    }
    let parts: Vec<String> = parts
        .into_iter()
        .map(|(first, last)| match last - first {
            0 => (first + 1).to_string(),
            1 => format!("{}, {}", first + 1, last + 1),
            _ => format!("{}–{}", first + 1, last + 1),
        })
        .collect();
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(words: &str) -> Vec<OpenText> {
        vec![OpenText {
            file: PathBuf::from("main.typ"),
            editor: 1,
            arrived: 0,
            text: Buffer::from(words),
        }]
    }

    fn intact(locks: &PageLocks) -> Option<String> {
        Some(locks.intact()?.first()?.text.to_string())
    }

    #[test]
    fn a_file_that_opens_joins_the_texts_and_an_old_text_stays() {
        let file = Path::new("one.typ");
        let mut texts = Vec::new();
        OpenText::of(file, &Editor::new("One")).join(&mut texts);
        let again = Editor::new("One");
        OpenText::of(file, &again).join(&mut texts);
        assert_eq!(texts.len(), 1);
        assert_eq!(texts[0].editor, again.id());

        OpenText::of(file, &Editor::new("Two")).join(&mut texts);

        assert_eq!(texts[0].text.to_string(), "One");
        assert_eq!(texts[0].editor, again.id());
    }

    #[test]
    fn page_numbers_can_be_read_and_written() {
        for (written, pages, shown) in [
            ("1", vec![0], "1"),
            (" 2 - 4, 7", vec![1, 2, 3, 6], "2–4, 7"),
            ("3,1–2,", vec![0, 1, 2], "1–3"),
            ("5, 6", vec![4, 5], "5, 6"),
        ] {
            assert_eq!(parse_pages(written, 8), Some(pages.clone()), "{written}");
            assert_eq!(page_numbers(&pages), shown);
        }
        for wrong in ["", " , ", "0", "4-2", "8-9", "one", "1-2-3", "-3"] {
            assert_eq!(parse_pages(wrong, 8), None, "{wrong}");
        }
    }

    #[test]
    fn the_last_edit_has_its_pages() {
        let mut locks = PageLocks::default();
        assert!(!locks.follow(vec![1, 2, 3], None));
        assert_eq!(page_numbers(locks.edited()), "");

        assert!(!locks.follow(vec![1, 5, 3, 4], None));
        assert_eq!(locks.edited(), [1, 3]);
        assert!(!locks.follow(vec![1, 5, 3, 4], None));

        assert_eq!(locks.edited(), [1, 3]);
    }

    #[test]
    fn a_changed_locked_page_is_told_one_time() {
        let mut locks = PageLocks::default();
        locks.follow(vec![1, 2, 3], Some(text("a")));
        locks.lock(&[0, 1, 2], Some(text("a")));

        assert!(locks.follow(vec![1, 9, 3], Some(text("b"))));
        assert_eq!(locks.changed(), [1]);
        assert!(!locks.follow(vec![1, 8, 3], Some(text("c"))));
        assert!(locks.follow(vec![1, 8, 7], Some(text("d"))));
        assert_eq!(intact(&locks).as_deref(), Some("a"));

        assert!(!locks.follow(vec![1, 2, 3], Some(text("e"))));
        assert_eq!(intact(&locks).as_deref(), Some("e"));
        assert!(locks.follow(vec![1, 9, 3], None));
    }

    #[test]
    fn a_locked_page_that_does_not_exist_any_more_is_changed() {
        let mut locks = PageLocks::default();
        locks.follow(vec![1, 2], None);
        locks.lock(&[1], None);

        assert!(locks.follow(vec![1], None));

        assert_eq!(locks.changed(), [1]);
        locks.lock(&[1], None);
        assert_eq!(page_numbers(&locks.locked()), "");
    }

    #[test]
    fn a_new_lock_accepts_the_page_as_it_is() {
        let mut locks = PageLocks::default();
        locks.follow(vec![1, 2], None);
        locks.lock(&[0, 1], None);
        locks.follow(vec![1, 9], None);

        locks.lock(&[1], Some(text("now")));

        assert_eq!(page_numbers(&locks.changed()), "");
        assert_eq!(intact(&locks).as_deref(), Some("now"));
        locks.unlock(&[0], None);
        assert_eq!(locks.locked(), [1]);
    }

    #[test]
    fn the_locks_stay_in_the_project_folder() {
        let folder = tempfile::tempdir().unwrap();
        let mut locks = PageLocks::default();
        locks.follow(vec![1, u128::MAX], None);
        locks.lock(&[1], None);

        locks.save(folder.path()).unwrap();
        let mut loaded = PageLocks::load(folder.path());

        assert_eq!(loaded.locked(), [1]);
        assert_eq!(page_numbers(&loaded.changed()), "");
        assert!(!loaded.follow(vec![1, u128::MAX], None));
        assert!(loaded.follow(vec![1, 2], None));
        let rules = fs::read_to_string(folder.path().join(".presswork/.gitignore")).unwrap();
        assert_eq!(rules, "*\n");
    }

    #[test]
    fn the_pages_of_an_export_stay_in_the_project_folder() {
        let folder = tempfile::tempdir().unwrap();
        let mut exported = ExportedPages::load(folder.path());
        assert_eq!(exported.of("print"), None);

        exported.keep(folder.path(), "print", vec![7, 8]).unwrap();

        let loaded = ExportedPages::load(folder.path());
        assert_eq!(loaded.of("print"), Some([7, 8].as_slice()));
        assert_eq!(loaded.of("web"), None);
    }

    #[test]
    fn a_damaged_file_has_no_locks() {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir(folder.path().join(".presswork")).unwrap();
        fs::write(folder.path().join(".presswork").join(LOCKS), "{").unwrap();

        assert_eq!(page_numbers(&PageLocks::load(folder.path()).locked()), "");
    }
}
