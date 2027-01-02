//! The corrections of the recognized text of the scans in a project.

use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, value};

/// The file in the project folder that keeps the corrections.
pub const SCAN_FIXES: &str = "scan-fixes.toml";

const HEADER: &str =
    "# The corrections of the recognized text of the scans. Presswork writes this file.\n";
const LIST: &str = "fix";

/// Different words for a part of the text that a program recognized on a page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanFix {
    /// The PDF file in the project folder, with `/` between the folders.
    pub file: String,
    /// The number of the page in the file. The first page is 1.
    pub page: u32,
    /// The place of the old words in the recognized text of the page.
    pub start: u32,
    pub was: String,
    /// The same words if a person compared them with the scan.
    pub words: String,
}

impl ScanFix {
    fn read(table: &Table) -> Option<Self> {
        let words = |key: &str| table.get(key)?.as_str().map(str::to_owned);
        let number = |key: &str| u32::try_from(table.get(key)?.as_integer()?).ok();
        Some(Self {
            file: words("file")?,
            page: number("page").filter(|page| *page > 0)?,
            start: number("start").unwrap_or_default(),
            was: words("was").filter(|was| !was.is_empty())?,
            words: words("words")?,
        })
    }

    fn table(&self) -> Table {
        let mut table = Table::new();
        table.insert("file", value(&self.file));
        table.insert("page", value(i64::from(self.page)));
        table.insert("start", value(i64::from(self.start)));
        table.insert("was", value(&self.was));
        table.insert("words", value(&self.words));
        table
    }

    /// If the two corrections are for some of the same letters.
    fn meets(&self, other: &Self) -> bool {
        let end = |fix: &Self| u64::from(fix.start) + fix.was.len() as u64;
        self.file == other.file
            && self.page == other.page
            && u64::from(self.start) < end(other)
            && u64::from(other.start) < end(self)
    }
}

/// The corrections in the text of the file. An entry that is not complete does not count.
#[must_use]
pub fn scan_fixes(text: &str) -> Vec<ScanFix> {
    let Ok(document) = text.parse::<DocumentMut>() else {
        return Vec::new();
    };
    let list = document.get(LIST).and_then(Item::as_array_of_tables);
    list.into_iter()
        .flatten()
        .filter_map(ScanFix::read)
        .collect()
}

/// The text of the file with a new correction. It replaces the corrections for the same letters.
/// `None` if the text is not correct TOML.
#[must_use]
pub fn with_scan_fix(text: &str, fix: &ScanFix) -> Option<String> {
    change(text, fix, true)
}

/// The text of the file without the corrections for these letters, so that the page has the
/// recognized words again. `None` if the text is not correct TOML.
#[must_use]
pub fn without_scan_fix(text: &str, fix: &ScanFix) -> Option<String> {
    change(text, fix, false)
}

fn change(text: &str, fix: &ScanFix, adds: bool) -> Option<String> {
    let mut document: DocumentMut = text.parse().ok()?;
    if document.get(LIST).is_none() {
        document.insert(LIST, Item::ArrayOfTables(ArrayOfTables::new()));
    }
    let list = document.get_mut(LIST)?.as_array_of_tables_mut()?;
    list.retain(|table| ScanFix::read(table).is_none_or(|known| !known.meets(fix)));
    if adds {
        list.push(fix.table());
    }
    let text = document.to_string();
    let text = text.trim_start();
    if text.is_empty() || text.starts_with('#') {
        return Some(text.to_owned());
    }
    Some(format!("{HEADER}\n{text}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(page: u32, start: u32, was: &str, words: &str) -> ScanFix {
        ScanFix {
            file: "sources/scan.pdf".to_owned(),
            page,
            start,
            was: was.to_owned(),
            words: words.to_owned(),
        }
    }

    #[test]
    fn a_new_correction_goes_to_the_end_of_the_file() {
        let first = fix(1, 19, "rnelted", "melted");
        let second = fix(2, 4, "wiek", "wick");

        let text = with_scan_fix("", &first).unwrap();
        let text = with_scan_fix(&text, &second).unwrap();

        assert_eq!(scan_fixes(&text), [first, second]);
        assert_eq!(text.matches(HEADER).count(), 1);
        assert!(text.starts_with(HEADER), "{text}");
    }

    #[test]
    fn a_correction_replaces_the_one_for_the_same_letters() {
        let text = with_scan_fix("", &fix(1, 19, "rnelted", "malted")).unwrap();
        let text = with_scan_fix(&text, &fix(1, 40, "tbe", "the")).unwrap();
        let better = fix(1, 19, "rnelted wax", "melted wax");

        let text = with_scan_fix(&text, &better).unwrap();

        assert_eq!(scan_fixes(&text), [fix(1, 40, "tbe", "the"), better]);
    }

    #[test]
    fn a_correction_can_go_away() {
        let first = fix(1, 19, "rnelted", "melted");
        let text = with_scan_fix("", &first).unwrap();

        let text = without_scan_fix(&text, &first).unwrap();

        assert_eq!(scan_fixes(&text), []);
    }

    #[test]
    fn an_entry_that_is_not_complete_does_not_count() {
        let text = "[[fix]]\nfile = \"a.pdf\"\npage = 0\nwas = \"x\"\nwords = \"y\"\n\n\
                    [[fix]]\npage = 1\n";

        assert_eq!(scan_fixes(text), []);
        assert_eq!(scan_fixes("[[fix"), []);
        assert_eq!(with_scan_fix("[[fix", &fix(1, 0, "a", "b")), None);
    }

    #[test]
    fn the_words_can_have_quotation_marks_and_line_ends() {
        let fix = fix(3, 7, "a \"wiek\"\nof", "a “wick”\nof");

        let text = with_scan_fix("", &fix).unwrap();

        assert_eq!(scan_fixes(&text), [fix]);
    }
}
